//! Comptes, relevés et agrégats (patrimoine total, répartition, épargne nouvelle, performance).
//!
//! Règles (voir `docs/decisions.md`) :
//! - un relevé donne la valeur d'un compte à une date ; sans nouveau relevé, la dernière valeur
//!   connue est reprise ;
//! - `verse` = argent net entré dans le compte depuis le relevé précédent (négatif pour un
//!   retrait) ; il sépare l'épargne de la performance ;
//! - performance d'un placement = Δ valeur − versements nets ; les comptes non placés
//!   (liquidités, créances) n'ont pas de performance ;
//! - épargne nouvelle = Δ patrimoine total − performance totale. Un virement entre deux comptes,
//!   ou le remboursement d'une créance, est donc neutre ;
//! - valeurs saisies à 100 % (bien entier, pleine propriété) ; Evoli applique la quote-part et,
//!   pour la nue-propriété, le barème de l'article 669 du CGI.

use crate::bareme::part_nue_propriete_au;
use crate::{Cents, Date};

pub type CompteId = u32;

/// Grandes familles du dashboard.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Famille {
    Liquidites,
    AssuranceVie,
    Actions,
    EpargneSalariale,
    Immobilier,
    Creances,
}

impl Famille {
    pub const TOUTES: [Famille; 6] = [
        Famille::Liquidites,
        Famille::AssuranceVie,
        Famille::Actions,
        Famille::EpargneSalariale,
        Famille::Immobilier,
        Famille::Creances,
    ];

    pub fn libelle(self) -> &'static str {
        match self {
            Famille::Liquidites => "Liquidités",
            Famille::AssuranceVie => "Assurance vie",
            Famille::Actions => "Actions",
            Famille::EpargneSalariale => "Épargne salariale",
            Famille::Immobilier => "Immobilier",
            Famille::Creances => "Créances",
        }
    }
}

/// Nature d'un compte.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Nature {
    CompteCourant,
    LivretA,
    Livret,
    AssuranceVie,
    Pea,
    CompteTitres,
    EpargneSalariale,
    /// Pleine propriété (éventuellement en indivision, éventuellement louée).
    Immobilier,
    NuePropriete,
    Creance,
    Autre,
}

impl Nature {
    pub const TOUTES: [Nature; 11] = [
        Nature::CompteCourant,
        Nature::LivretA,
        Nature::Livret,
        Nature::AssuranceVie,
        Nature::Pea,
        Nature::CompteTitres,
        Nature::EpargneSalariale,
        Nature::Immobilier,
        Nature::NuePropriete,
        Nature::Creance,
        Nature::Autre,
    ];

    pub fn famille(self) -> Famille {
        match self {
            Nature::CompteCourant | Nature::LivretA | Nature::Livret | Nature::Autre => Famille::Liquidites,
            Nature::AssuranceVie => Famille::AssuranceVie,
            Nature::Pea | Nature::CompteTitres => Famille::Actions,
            Nature::EpargneSalariale => Famille::EpargneSalariale,
            Nature::Immobilier | Nature::NuePropriete => Famille::Immobilier,
            Nature::Creance => Famille::Creances,
        }
    }

    pub fn libelle(self) -> &'static str {
        match self {
            Nature::CompteCourant => "Compte courant",
            Nature::LivretA => "Livret A",
            Nature::Livret => "Livret d'épargne",
            Nature::AssuranceVie => "Assurance vie",
            Nature::Pea => "PEA",
            Nature::CompteTitres => "Compte-titres",
            Nature::EpargneSalariale => "Épargne salariale",
            Nature::Immobilier => "Immobilier",
            Nature::NuePropriete => "Nue-propriété",
            Nature::Creance => "Créance",
            Nature::Autre => "Autre",
        }
    }

    /// Le compte a-t-il une performance propre (valeur qui varie hors versements) ?
    pub fn est_placement(self) -> bool {
        matches!(
            self,
            Nature::AssuranceVie
                | Nature::Pea
                | Nature::CompteTitres
                | Nature::EpargneSalariale
                | Nature::Immobilier
                | Nature::NuePropriete
        )
    }

    /// Faut-il un relevé chaque mois ? (L'immobilier et les créances changent rarement.)
    pub fn releve_mensuel(self) -> bool {
        !matches!(self, Nature::Immobilier | Nature::NuePropriete | Nature::Creance)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Compte {
    pub id: CompteId,
    pub nom: String,
    pub etablissement: String,
    pub nature: Nature,
    /// Quote-part détenue, en points de base (10 000 = 100 %).
    pub quote_part: u32,
    pub ouvert_le: Date,
    pub clos_le: Option<Date>,
    /// Versement mensuel programmé, pré-rempli dans le relevé.
    pub versement_programme: Cents,
    /// Dates de naissance des usufruitiers (nue-propriété uniquement).
    pub usufruitiers: Vec<Date>,
    /// Fraction du bien grevée par le premier usufruit (le reste par le second).
    /// None conserve le régime commun des anciens comptes.
    #[serde(default)]
    pub part_premier: Option<u32>,
    /// Texte libre : débiteur et échéance d'une créance, adresse d'un bien…
    pub note: String,
}

impl Compte {
    pub fn new(id: CompteId, nom: &str, etablissement: &str, nature: Nature, ouvert_le: Date) -> Self {
        Compte {
            id,
            nom: nom.into(),
            etablissement: etablissement.into(),
            nature,
            quote_part: 10_000,
            ouvert_le,
            clos_le: None,
            versement_programme: Cents::ZERO,
            usufruitiers: Vec::new(),
            part_premier: None,
            note: String::new(),
        }
    }

    /// Coefficient pondéré, en cent-millionièmes pour préserver les décimales de l’acte.
    pub fn coefficient_np(&self, d: Date) -> u64 {
        match (self.part_premier, self.usufruitiers.as_slice()) {
            (Some(w), [a, b]) if w <= 10000 => {
                let taux = |n: Date| crate::bareme::part_nue_propriete(n.age_au(d)) as u64;
                taux(*a) * u64::from(w) + taux(*b) * u64::from(10000 - w)
            }
            _ => u64::from(part_nue_propriete_au(&self.usufruitiers, d)) * 10000,
        }
    }

    pub fn est_ouvert_au(&self, d: Date) -> bool {
        self.ouvert_le <= d && self.clos_le.is_none_or(|c| d < c)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Releve {
    /// Origine du flux, distincte de la valeur observée.
    #[serde(default)]
    pub origine: Origine,
    pub compte: CompteId,
    pub date: Date,
    /// Valeur à 100 % (bien entier, pleine propriété).
    pub valeur: Cents,
    /// Versements nets depuis le relevé précédent, à 100 %.
    pub verse: Cents,
    /// Part en fonds euros (assurance vie), facultative.
    pub fonds_euros: Option<Cents>,
    /// Valeur de la quote-part forcée à la main (remplace quote-part et barème).
    pub valeur_forcee: Option<Cents>,
}

impl Releve {
    pub fn new(compte: CompteId, date: Date, valeur: Cents, verse: Cents) -> Self {
        Releve {
            origine: Origine::Inconnue,
            compte,
            date,
            valeur,
            verse,
            fonds_euros: None,
            valeur_forcee: None,
        }
    }
}

/// Loyers et charges d'une année pour un bien, à 100 %.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Locatif {
    pub compte: CompteId,
    pub annee: i32,
    pub loyers: Cents,
    pub charges: Cents,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Portefeuille {
    pub comptes: Vec<Compte>,
    pub releves: Vec<Releve>,
    pub locatif: Vec<Locatif>,
}

/// Valeur d'un compte dans un état du patrimoine.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct LigneEtat {
    pub compte: CompteId,
    pub valeur: Cents,
    pub date_releve: Date,
    /// Ancienneté du relevé utilisé, en mois.
    pub age_mois: i32,
}

impl LigneEtat {
    /// Valeur de plus de 12 mois : à réestimer.
    pub fn est_ancienne(&self) -> bool {
        self.age_mois > 12
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Etat {
    pub date: Date,
    pub total: Cents,
    pub par_famille: Vec<(Famille, Cents)>,
    pub lignes: Vec<LigneEtat>,
}

impl Etat {
    pub fn famille(&self, f: Famille) -> Cents {
        self.par_famille
            .iter()
            .find(|(g, _)| *g == f)
            .map(|(_, c)| *c)
            .unwrap_or_default()
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variation {
    pub avant: Cents,
    pub apres: Cents,
    pub performance: Cents,
    pub epargne: Cents,
}

impl Variation {
    pub fn delta(&self) -> Cents {
        self.apres - self.avant
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct PointMensuel {
    pub date: Date,
    pub etat: Etat,
    pub variation: Variation,
}

impl Portefeuille {
    pub fn compte(&self, id: CompteId) -> Option<&Compte> {
        self.comptes.iter().find(|c| c.id == id)
    }

    pub fn compte_mut(&mut self, id: CompteId) -> Option<&mut Compte> {
        self.comptes.iter_mut().find(|c| c.id == id)
    }

    /// Prochain identifiant libre.
    pub fn nouvel_id(&self) -> CompteId {
        self.comptes.iter().map(|c| c.id).max().unwrap_or(0) + 1
    }

    /// Enregistre un relevé ; remplace celui du même compte à la même date.
    pub fn enregistrer_releve(&mut self, r: Releve) {
        self.releves.retain(|x| !(x.compte == r.compte && x.date == r.date));
        self.releves.push(r);
    }

    pub fn supprimer_releve(&mut self, compte: CompteId, date: Date) {
        self.releves.retain(|x| !(x.compte == compte && x.date == date));
    }

    /// Supprime un compte et tout son historique.
    pub fn supprimer_compte(&mut self, id: CompteId) {
        self.comptes.retain(|c| c.id != id);
        self.releves.retain(|r| r.compte != id);
        self.locatif.retain(|l| l.compte != id);
    }

    /// Enregistre loyers et charges d'une année ; remplace l'existant.
    pub fn enregistrer_locatif(&mut self, l: Locatif) {
        self.locatif.retain(|x| !(x.compte == l.compte && x.annee == l.annee));
        self.locatif.push(l);
    }

    /// Relevés d'un compte, du plus récent au plus ancien.
    pub fn historique(&self, id: CompteId) -> Vec<&Releve> {
        let mut v: Vec<&Releve> = self.releves.iter().filter(|r| r.compte == id).collect();
        v.sort_by_key(|r| std::cmp::Reverse(r.date));
        v
    }

    /// Dernier relevé d'un compte à la date `d` incluse.
    pub fn dernier_releve(&self, id: CompteId, d: Date) -> Option<&Releve> {
        self.releves
            .iter()
            .filter(|r| r.compte == id && r.date <= d)
            .max_by_key(|r| r.date)
    }

    /// Valeur de la quote-part d'un compte à la date `d`.
    /// `None` si le compte n'existe pas encore ou n'a aucun relevé ; zéro s'il est clos.
    pub fn valeur_au(&self, compte: &Compte, d: Date) -> Option<Cents> {
        if d < compte.ouvert_le {
            return None;
        }
        if compte.clos_le.is_some_and(|c| c <= d) {
            return Some(Cents::ZERO);
        }
        let r = self.dernier_releve(compte.id, d)?;
        Some(valeur_quote_part(compte, r, d))
    }

    /// Versements nets (quote-part) d'un compte sur l'intervalle `]a, b]`.
    pub fn verse_entre(&self, compte: &Compte, a: Date, b: Date) -> Cents {
        self.releves
            .iter()
            .filter(|r| r.compte == compte.id && a < r.date && r.date <= b)
            .map(|r| r.verse.part(compte.quote_part))
            .sum()
    }

    pub fn etat_au(&self, d: Date) -> Etat {
        let mut lignes = Vec::new();
        for c in &self.comptes {
            if !c.est_ouvert_au(d) {
                continue;
            }
            if let (Some(v), Some(r)) = (self.valeur_au(c, d), self.dernier_releve(c.id, d)) {
                lignes.push(LigneEtat {
                    compte: c.id,
                    valeur: v,
                    date_releve: r.date,
                    age_mois: r.date.mois_jusqua(d),
                });
            }
        }
        let par_famille = Famille::TOUTES
            .iter()
            .map(|&f| {
                let s = lignes
                    .iter()
                    .filter(|l| self.compte(l.compte).is_some_and(|c| c.nature.famille() == f))
                    .map(|l| l.valeur)
                    .sum();
                (f, s)
            })
            .collect();
        Etat {
            date: d,
            total: lignes.iter().map(|l| l.valeur).sum(),
            par_famille,
            lignes,
        }
    }

    /// Variation du patrimoine entre `a` (exclu) et `b` (inclus).
    pub fn variation(&self, a: Date, b: Date) -> Variation {
        let mut avant = Cents::ZERO;
        let mut apres = Cents::ZERO;
        let mut performance = Cents::ZERO;
        for c in &self.comptes {
            let va = self.valeur_au(c, a);
            let vb = self.valeur_au(c, b);
            avant += va.unwrap_or_default();
            apres += vb.unwrap_or_default();
            if !c.nature.est_placement() {
                continue;
            }
            match (va, vb) {
                (Some(va), Some(vb)) => performance += vb - va - self.verse_entre(c, a, b),
                // Premier relevé dans l'intervalle : la valeur initiale est un apport, pas une
                // performance. On ne compte que ce qui suit le premier relevé.
                (None, Some(vb)) => {
                    if let Some(premier) = self.premier_releve_apres(c.id, a, b) {
                        let v0 = valeur_quote_part(c, premier, premier.date);
                        performance += vb - v0 - self.verse_entre(c, premier.date, b);
                    }
                }
                _ => {}
            }
        }
        Variation {
            avant,
            apres,
            performance,
            epargne: apres - avant - performance,
        }
    }

    fn premier_releve_apres(&self, id: CompteId, a: Date, b: Date) -> Option<&Releve> {
        self.releves
            .iter()
            .filter(|r| r.compte == id && a < r.date && r.date <= b)
            .min_by_key(|r| r.date)
    }

    /// Premier mois couvert par au moins un relevé.
    pub fn premier_mois(&self) -> Option<Date> {
        self.releves
            .iter()
            .map(|r| r.date)
            .min()
            .map(|d| Date::fin_de_mois(d.annee, d.mois))
    }

    /// Un point par fin de mois, de `debut` à `fin` inclus.
    pub fn serie_mensuelle(&self, debut: Date, fin: Date) -> Vec<PointMensuel> {
        let mut out = Vec::new();
        let mut d = Date::fin_de_mois(debut.annee, debut.mois);
        let fin = Date::fin_de_mois(fin.annee, fin.mois);
        while d <= fin {
            out.push(PointMensuel {
                date: d,
                etat: self.etat_au(d),
                variation: self.variation(d.fin_mois_precedent(), d),
            });
            d = d.fin_mois_suivant();
        }
        out
    }

    /// Comptes qui attendent encore leur relevé du mois de `d`.
    pub fn releves_manquants(&self, d: Date) -> Vec<CompteId> {
        let debut = Date::ymd(d.annee, d.mois, 1);
        self.comptes
            .iter()
            .filter(|c| c.nature.releve_mensuel() && c.est_ouvert_au(d))
            .filter(|c| {
                !self
                    .releves
                    .iter()
                    .any(|r| r.compte == c.id && debut <= r.date && r.date <= d)
            })
            .map(|c| c.id)
            .collect()
    }

    /// Rendement locatif d'une année sur la quote-part : (brut, net) en points de base.
    pub fn rendement_locatif(&self, id: CompteId, annee: i32) -> Option<(i64, i64)> {
        let c = self.compte(id)?;
        let l = self.locatif.iter().find(|l| l.compte == id && l.annee == annee)?;
        let valeur = self.valeur_au(c, Date::ymd(annee, 12, 31))?;
        if valeur.0 <= 0 {
            return None;
        }
        let loyers = l.loyers.part(c.quote_part).0 as i128;
        let net = (l.loyers - l.charges).part(c.quote_part).0 as i128;
        let v = valeur.0 as i128;
        Some(((loyers * 10_000 / v) as i64, (net * 10_000 / v) as i64))
    }
}

/// Valeur de la quote-part pour un relevé, appréciée à la date `d` (barème pour la nue-propriété).
pub fn valeur_quote_part(compte: &Compte, r: &Releve, d: Date) -> Cents {
    if let Some(v) = r.valeur_forcee {
        return v;
    }
    let pleine = r.valeur.part(compte.quote_part);
    match compte.nature {
        Nature::NuePropriete => Cents(crate::money::div_arrondi(
            i128::from(pleine.0) * i128::from(compte.coefficient_np(d)),
            100_000_000,
        )),
        _ => pleine,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(a: i32, m: u32, j: u32) -> Date {
        Date::ymd(a, m, j)
    }
    fn e(x: i64) -> Cents {
        Cents::euros(x)
    }

    fn base() -> Portefeuille {
        let mut p = Portefeuille::default();
        p.comptes.push(Compte::new(
            1,
            "Compte courant",
            "Banque",
            Nature::CompteCourant,
            d(2020, 1, 1),
        ));
        p.comptes.push(Compte::new(
            2,
            "Assurance vie",
            "Assureur",
            Nature::AssuranceVie,
            d(2020, 1, 1),
        ));
        p.releves.push(Releve::new(1, d(2026, 1, 31), e(5_000), Cents::ZERO));
        p.releves.push(Releve::new(2, d(2026, 1, 31), e(10_000), Cents::ZERO));
        p
    }

    #[test]
    fn virement_vers_un_placement_est_neutre() {
        let mut p = base();
        // 1 000 € passent du courant vers l'AV, qui gagne en plus 200 € de performance.
        p.releves.push(Releve::new(1, d(2026, 2, 28), e(4_000), Cents::ZERO));
        p.releves.push(Releve::new(2, d(2026, 2, 28), e(11_200), e(1_000)));
        let v = p.variation(d(2026, 1, 31), d(2026, 2, 28));
        assert_eq!(v.delta(), e(200));
        assert_eq!(v.performance, e(200));
        assert_eq!(v.epargne, Cents::ZERO);
    }

    #[test]
    fn salaire_epargne_compte_en_epargne_nouvelle() {
        let mut p = base();
        p.releves.push(Releve::new(1, d(2026, 2, 28), e(6_500), Cents::ZERO));
        p.releves.push(Releve::new(2, d(2026, 2, 28), e(9_900), Cents::ZERO));
        let v = p.variation(d(2026, 1, 31), d(2026, 2, 28));
        assert_eq!(v.performance, e(-100));
        assert_eq!(v.epargne, e(1_500));
    }

    #[test]
    fn remboursement_de_creance_est_neutre() {
        let mut p = base();
        p.comptes
            .push(Compte::new(3, "Prêt", "Ami", Nature::Creance, d(2025, 6, 1)));
        p.releves.push(Releve::new(3, d(2026, 1, 31), e(3_000), Cents::ZERO));
        p.releves.push(Releve::new(3, d(2026, 2, 28), e(2_000), Cents::ZERO));
        p.releves.push(Releve::new(1, d(2026, 2, 28), e(6_000), Cents::ZERO));
        p.releves.push(Releve::new(2, d(2026, 2, 28), e(10_000), Cents::ZERO));
        let v = p.variation(d(2026, 1, 31), d(2026, 2, 28));
        assert_eq!(v.delta(), Cents::ZERO);
        assert_eq!(v.epargne, Cents::ZERO);
        assert_eq!(v.performance, Cents::ZERO);
    }

    #[test]
    fn la_derniere_valeur_est_reportee_et_datee() {
        let p = base();
        let etat = p.etat_au(d(2027, 6, 30));
        assert_eq!(etat.total, e(15_000));
        assert!(etat.lignes.iter().all(|l| l.age_mois == 17 && l.est_ancienne()));
        assert_eq!(etat.famille(Famille::AssuranceVie), e(10_000));
    }

    #[test]
    fn compte_clos_garde_son_historique() {
        let mut p = base();
        p.comptes
            .push(Compte::new(4, "PEA", "Bourso", Nature::Pea, d(2020, 1, 1)));
        p.releves.push(Releve::new(4, d(2026, 1, 31), e(8_000), Cents::ZERO));
        // Clôture : 8 000 € retirés vers le compte courant.
        p.releves.push(Releve::new(4, d(2026, 2, 28), Cents::ZERO, e(-8_000)));
        p.releves.push(Releve::new(1, d(2026, 2, 28), e(13_000), Cents::ZERO));
        p.releves.push(Releve::new(2, d(2026, 2, 28), e(10_000), Cents::ZERO));
        p.comptes[2].clos_le = Some(d(2026, 2, 28));
        assert_eq!(p.etat_au(d(2026, 1, 31)).famille(Famille::Actions), e(8_000));
        assert_eq!(p.etat_au(d(2026, 3, 31)).famille(Famille::Actions), Cents::ZERO);
        let v = p.variation(d(2026, 1, 31), d(2026, 2, 28));
        assert_eq!(
            (v.delta(), v.performance, v.epargne),
            (Cents::ZERO, Cents::ZERO, Cents::ZERO)
        );
        assert!(!p.releves_manquants(d(2026, 3, 31)).contains(&4));
    }

    #[test]
    fn quote_part_et_nue_propriete() {
        let mut p = Portefeuille::default();
        let mut bien = Compte::new(5, "Maison", "Indivision", Nature::Immobilier, d(2020, 1, 1));
        bien.quote_part = 5_000;
        let mut np = Compte::new(6, "Appartement", "Démembrement", Nature::NuePropriete, d(2020, 1, 1));
        np.quote_part = 5_000;
        np.usufruitiers = vec![d(1950, 3, 1), d(1956, 9, 20)];
        p.comptes.extend([bien, np]);
        p.releves.push(Releve::new(5, d(2026, 6, 30), e(400_000), Cents::ZERO));
        p.releves.push(Releve::new(6, d(2026, 6, 30), e(500_000), Cents::ZERO));
        // Nue-propriété : 500 000 × 50 % × 60 % (mère 69 ans).
        assert_eq!(p.etat_au(d(2026, 6, 30)).total, e(200_000 + 150_000));
        // Sans nouveau relevé, la mère a 71 ans en septembre 2027 : 70 %.
        assert_eq!(
            p.etat_au(d(2027, 9, 30)).famille(Famille::Immobilier),
            e(200_000 + 175_000)
        );
        // Ce gain de barème est de la performance, pas de l'épargne.
        let v = p.variation(d(2027, 8, 31), d(2027, 9, 30));
        assert_eq!((v.performance, v.epargne), (e(25_000), Cents::ZERO));
    }

    #[test]
    fn valeur_forcee_remplace_le_calcul() {
        let mut p = Portefeuille::default();
        let mut np = Compte::new(6, "Appartement", "Démembrement", Nature::NuePropriete, d(2020, 1, 1));
        np.usufruitiers = vec![d(1956, 9, 20)];
        p.comptes.push(np);
        let mut r = Releve::new(6, d(2026, 6, 30), e(500_000), Cents::ZERO);
        r.valeur_forcee = Some(e(123_456));
        p.releves.push(r);
        assert_eq!(p.etat_au(d(2026, 6, 30)).total, e(123_456));
    }

    #[test]
    fn premier_releve_est_un_apport() {
        let mut p = base();
        p.comptes.push(Compte::new(
            7,
            "Compte-titres",
            "Courtier",
            Nature::CompteTitres,
            d(2026, 2, 10),
        ));
        p.releves.push(Releve::new(7, d(2026, 2, 28), e(2_000), Cents::ZERO));
        p.releves.push(Releve::new(1, d(2026, 2, 28), e(3_000), Cents::ZERO));
        p.releves.push(Releve::new(2, d(2026, 2, 28), e(10_000), Cents::ZERO));
        let v = p.variation(d(2026, 1, 31), d(2026, 2, 28));
        assert_eq!(v.performance, Cents::ZERO);
        assert_eq!(v.epargne, Cents::ZERO);
    }

    #[test]
    fn rendement_locatif_sur_la_quote_part() {
        let mut p = Portefeuille::default();
        let mut bien = Compte::new(5, "Studio", "Indivision", Nature::Immobilier, d(2020, 1, 1));
        bien.quote_part = 5_000;
        p.comptes.push(bien);
        p.releves.push(Releve::new(5, d(2026, 1, 31), e(200_000), Cents::ZERO));
        p.locatif.push(Locatif {
            compte: 5,
            annee: 2026,
            loyers: e(9_600),
            charges: e(2_400),
        });
        // Part : 100 000 € ; loyers 4 800 € → 4,8 % ; net 3 600 € → 3,6 %.
        assert_eq!(p.rendement_locatif(5, 2026), Some((480, 360)));
    }

    #[test]
    fn edition_du_portefeuille() {
        let mut p = base();
        assert_eq!(p.nouvel_id(), 3);
        p.enregistrer_releve(Releve::new(1, d(2026, 1, 31), e(4_000), Cents::ZERO));
        assert_eq!(p.historique(1).len(), 1);
        assert_eq!(p.historique(1)[0].valeur, e(4_000));
        p.enregistrer_locatif(Locatif {
            compte: 2,
            annee: 2025,
            loyers: e(1),
            charges: e(0),
        });
        p.enregistrer_locatif(Locatif {
            compte: 2,
            annee: 2025,
            loyers: e(2),
            charges: e(0),
        });
        assert_eq!(p.locatif.len(), 1);
        p.supprimer_compte(2);
        assert!(p.compte(2).is_none() && p.historique(2).is_empty() && p.locatif.is_empty());
        p.supprimer_releve(1, d(2026, 1, 31));
        assert!(p.historique(1).is_empty());
    }

    #[test]
    fn releves_manquants_ignore_immobilier_et_creances() {
        let mut p = base();
        p.comptes
            .push(Compte::new(3, "Prêt", "Famille", Nature::Creance, d(2025, 1, 1)));
        p.releves.push(Releve::new(1, d(2026, 2, 3), e(1), Cents::ZERO));
        assert_eq!(p.releves_manquants(d(2026, 2, 28)), vec![2]);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Origine {
    #[default]
    Inconnue,
    Programme,
    Confirme,
    /// Valorisation reconstituée, flux externes tirés du journal.
    Reconstitue,
    /// Valeur observée, flux déduit du journal.
    Deduit,
}

impl Portefeuille {
    pub fn complet(&self, d: Date) -> bool {
        self.releves
            .iter()
            .any(|r| r.date > d.fin_mois_precedent() && r.date <= d)
            && self.releves_manquants(d).is_empty()
    }

    pub fn reference(&self, fin: Date) -> Option<Date> {
        let dates: std::collections::BTreeSet<_> = self
            .releves
            .iter()
            .filter(|r| r.date <= fin)
            .map(|r| Date::fin_de_mois(r.date.annee, r.date.mois))
            .collect();
        dates.into_iter().rev().find(|&d| self.complet(d))
    }
}
