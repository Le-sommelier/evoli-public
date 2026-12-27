use evoli_core::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Pret {
    pub nom: String,
    pub debut: Date,
    pub capital: f64,
    pub taux: f64,
    pub duree: u32,
}
impl Pret {
    pub fn restant(&self, d: Date) -> f64 {
        let k = self.debut.mois_jusqua(d);
        if d < self.debut || k >= self.duree as i32 {
            return 0.;
        }
        let i = self.taux / 1200.;
        let n = self.duree as i32;
        if i == 0. {
            self.capital * (n - k) as f64 / n as f64
        } else {
            let f = (1. + i).powi(n);
            self.capital * (f - (1. + i).powi(k)) / (f - 1.)
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Position {
    pub date: String,
    pub compte: String,
    pub titre: String,
    pub montant: Cents,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profil {
    pub variantes: Vec<(String, f64, f64)>,
    pub colonnes: [usize; 4],
    pub entete: bool,
    pub reperes: Vec<(String, String, f64)>,
    pub style: usize,
    pub evolutions: bool,
    pub detail: bool,
    pub repartition: bool,
    pub graphique: bool,
    pub objectifs: Vec<(String, f64)>,
    pub evenements: BTreeMap<String, String>,
    pub disponibilite: BTreeMap<String, usize>,
    pub brut: f64,
    pub ratio: f64,
    pub net: f64,
    pub prime: f64,
    pub depenses: f64,
    pub pension: f64,
    pub age: u32,
    pub retraite: u32,
    pub epargne: f64,
    pub suivre_plans: Option<bool>,
    pub rendement: f64,
    pub inflation: f64,
    pub horizon: u32,
    pub projet: f64,
    pub supplement: f64,
    pub volatilite: f64,
    pub prets: Vec<Pret>,
    pub titres: Vec<Position>,
    pub verrou: bool,
    pub rappel: u32,
}
impl Default for Profil {
    fn default() -> Self {
        Self {
            variantes: vec![],
            colonnes: [1, 2, 3, 4],
            entete: false,
            reperes: vec![],
            style: 0,
            evolutions: false,
            detail: false,
            repartition: true,
            graphique: true,
            objectifs: vec![],
            evenements: Default::default(),
            disponibilite: Default::default(),
            brut: 0.,
            ratio: 77.,
            net: 0.,
            prime: 0.,
            depenses: 0.,
            pension: 0.,
            age: 40,
            retraite: 64,
            epargne: 0.,
            suivre_plans: None,
            rendement: 4.,
            inflation: 2.,
            horizon: 15,
            projet: 0.,
            supplement: 0.,
            volatilite: 12.,
            prets: vec![],
            titres: vec![],
            verrou: false,
            rappel: 0,
        }
    }
}
pub fn euros(x: f64) -> Cents {
    Cents((x * 100.).round() as i64)
}
pub fn ident(c: &Compte) -> String {
    format!("{}:{}", c.id, c.ouvert_le)
}
impl Profil {
    pub fn dette(&self, d: Date) -> Cents {
        self.prets.iter().map(|p| euros(p.restant(d))).sum()
    }
    pub fn total(&self, p: &Portefeuille, d: Date) -> Cents {
        p.etat_au(d).total - self.dette(d)
    }
    pub fn disponible(&self, c: &Compte) -> usize {
        self.disponibilite
            .get(&ident(c))
            .copied()
            .unwrap_or(if c.nature.famille() == Famille::Liquidites {
                0
            } else {
                4
            })
    }
    pub fn revenu(&self) -> f64 {
        if self.net > 0. {
            self.net
        } else {
            self.brut * self.ratio / 1200.
        }
    }
}
#[derive(Default)]
pub struct Session {
    pub fichier_initial: Option<std::path::PathBuf>,
    pub feuilles: Option<crate::classeur::Tables>,
    pub naissances: [String; 2],
    pub profil_sauve: bool,
    pub bilan_mois: Option<(String, String, Vec<String>)>,
    pub remonter: usize,
    pub periode: usize,
    pub filtre_actifs: usize,
    pub ajout: Option<crate::classeur::Tables>,
    pub depuis: usize,
    pub fin: usize,
    pub mode: usize,
    pub regles: String,
    pub annee: i32,
    pub import: String,
    pub avis: String,
    pub restauration: Option<i64>,
    pub chemin: String,
    pub pret: Option<Pret>,
    pub date_pret: String,
    pub simulation: Option<[f64; 3]>,
    pub cache: Vec<u64>,
    pub masque: bool,
    pub attente: bool,
    pub jour: u32,
    pub dernier: f64,
    pub ferme: bool,
    pub palette: Option<(usize, bool)>,
}
