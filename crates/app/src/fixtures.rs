//! Données **fictives** pour la maquette et le développement. Aucun montant réel.

use evoli_core::{Cents, Compte, Date, Locatif, Nature, Portefeuille, Releve};

struct Alea(u64);
impl Alea {
    fn uniforme(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Approximation gaussienne centrée réduite.
    fn normale(&mut self) -> f64 {
        (0..6).map(|_| self.uniforme()).sum::<f64>() - 3.0
    }
}

fn c(x: f64) -> Cents {
    Cents((x * 100.0).round() as i64)
}

pub fn portefeuille() -> Portefeuille {
    let debut = Date::ymd(2024, 12, 1);
    let mut p = Portefeuille::default();
    let mut add = |id, nom: &str, etab: &str, nature, f: &dyn Fn(&mut Compte)| {
        let mut cpt = Compte::new(id, nom, etab, nature, debut);
        f(&mut cpt);
        p.comptes.push(cpt);
    };
    // Foyer imaginaire : un exemple de chaque nature de compte pour montrer toute l'interface.
    add(1, "Compte courant", "Banque Exemple", Nature::CompteCourant, &|_| {});
    add(2, "Livret A", "Banque Exemple", Nature::LivretA, &|_| {});
    add(3, "Livret projets", "Banque Exemple", Nature::Livret, &|_| {});
    add(
        4,
        "Assurance vie Horizon",
        "Assureur Exemple",
        Nature::AssuranceVie,
        &|c| {
            c.versement_programme = Cents::euros(100);
        },
    );
    add(
        5,
        "Assurance vie Socle",
        "Mutuelle Exemple",
        Nature::AssuranceVie,
        &|c| {
            c.versement_programme = Cents::euros(150);
            c.note = "Fonds euros et unités de compte".into();
        },
    );
    add(6, "PEA", "Courtier Exemple", Nature::Pea, &|_| {});
    add(7, "Compte-titres", "Courtier Exemple", Nature::CompteTitres, &|c| {
        c.versement_programme = Cents::euros(50);
    });
    add(
        8,
        "Plan d'épargne entreprise",
        "Société Exemple",
        Nature::EpargneSalariale,
        &|_| {},
    );
    add(9, "Studio loué", "Pleine propriété", Nature::Immobilier, &|_| {});
    add(10, "Chalet", "Nue-propriété", Nature::NuePropriete, &|c| {
        c.quote_part = 2_500;
        c.usufruitiers = vec![Date::ymd(1945, 1, 1)];
    });
    add(11, "Prêt à un ami", "Camille", Nature::Creance, &|c| {
        c.note = "Remboursement mensuel".into();
    });
    add(
        12,
        "Avance à une association",
        "Association Exemple",
        Nature::Creance,
        &|_| {},
    );

    let mut r = Alea(0x5EED_EF01_1234_ABCD);
    let (mut livret_a, mut livret): (f64, f64) = (9_000.0, 2_500.0);
    let (mut horizon, mut socle, mut pea, mut titres) = (5_000.0, 7_500.0, 11_000.0, 2_000.0);
    let mut part_pee = 25.0;
    let parts_pee = 200.0;
    let mut ami = 0.0;

    let mut d = Date::fin_de_mois(2025, 1);
    let fin = Date::fin_de_mois(2026, 11);
    let mut premier = true;
    while d <= fin {
        let mut rel = |id, v: f64, verse: f64| p.releves.push(Releve::new(id, d, c(v), c(verse)));
        // Épargne du mois répartie depuis le salaire.
        let epargne = 700.0 + 150.0 * r.normale();
        let (v_horizon, v_socle, v_titres) = if premier { (0.0, 0.0, 0.0) } else { (100.0, 150.0, 50.0) };
        let vers_livret = (epargne - v_horizon - v_socle - v_titres).max(0.0);
        let courant = (2_000.0 + 300.0 * r.normale()).max(800.0);
        let place_a = (22_950.0 - livret_a).clamp(0.0, vers_livret);
        livret_a += place_a + livret_a * 0.024 / 12.0;
        livret += vers_livret - place_a + livret * 0.015 / 12.0;
        horizon = horizon * (1.0 + 0.008 + 0.035 * r.normale()) + v_horizon;
        socle = socle * (1.0 + 0.004 + 0.012 * r.normale()) + v_socle;
        pea *= 1.0 + 0.007 + 0.03 * r.normale();
        titres = titres * (1.0 + 0.009 + 0.04 * r.normale()) + v_titres;
        part_pee *= 1.0 + 0.006 + 0.045 * r.normale();

        rel(1, courant, 0.0);
        rel(2, livret_a, 0.0);
        rel(3, livret, 0.0);
        rel(4, horizon, if premier { 0.0 } else { v_horizon });
        let mut releve_socle = Releve::new(5, d, c(socle), c(v_socle));
        releve_socle.fonds_euros = Some(c(socle * 0.35));
        p.releves.push(releve_socle);
        p.releves.push(Releve::new(6, d, c(pea), Cents::ZERO));
        p.releves
            .push(Releve::new(7, d, c(titres), c(if premier { 0.0 } else { v_titres })));
        p.releves.push(Releve::new(8, d, c(parts_pee * part_pee), Cents::ZERO));

        // Valeurs rares : immobilier réestimé chaque janvier, créances au fil de l'eau.
        if d.mois == 1 {
            let bien = if d.annee == 2025 { 120_000.0 } else { 123_000.0 };
            p.releves.push(Releve::new(9, d, c(bien), Cents::ZERO));
            let np = if d.annee == 2025 { 200_000.0 } else { 204_000.0 };
            p.releves.push(Releve::new(10, d, c(np), Cents::ZERO));
        }
        if d == Date::fin_de_mois(2025, 3) {
            ami = 2_400.0;
            p.releves.push(Releve::new(11, d, c(ami), Cents::ZERO));
        } else if ami > 0.0 && d >= Date::fin_de_mois(2025, 9) {
            ami -= 100.0;
            p.releves.push(Releve::new(11, d, c(ami), Cents::ZERO));
        }
        if d == Date::fin_de_mois(2025, 6) {
            p.releves.push(Releve::new(12, d, c(1_000.0), Cents::ZERO));
        }
        premier = false;
        d = d.fin_mois_suivant();
    }
    for r in &mut p.releves {
        r.origine = if r.compte == 4 {
            evoli_core::Origine::Programme
        } else {
            evoli_core::Origine::Confirme
        };
    }
    p.locatif.push(Locatif {
        compte: 9,
        annee: 2025,
        loyers: c(6_600.0),
        charges: c(1_800.0),
    });
    p
}
