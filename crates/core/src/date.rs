//! Date calendaire minimale (pas de fuseau, pas d'heure).

use std::fmt;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub annee: i32,
    pub mois: u32,
    pub jour: u32,
}

const MOIS_FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const MOIS_COURT: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc.",
];

impl Date {
    /// Construit une date valide, sinon `None`.
    pub fn new(annee: i32, mois: u32, jour: u32) -> Option<Date> {
        if !(1..=12).contains(&mois) || jour == 0 || jour > jours_dans_mois(annee, mois) {
            return None;
        }
        Some(Date { annee, mois, jour })
    }

    /// Date construite sans contrôle — à n'utiliser qu'avec des constantes connues valides.
    pub const fn ymd(annee: i32, mois: u32, jour: u32) -> Date {
        Date { annee, mois, jour }
    }

    /// Dernier jour du mois.
    pub fn fin_de_mois(annee: i32, mois: u32) -> Date {
        Date {
            annee,
            mois,
            jour: jours_dans_mois(annee, mois),
        }
    }

    /// Fin du mois suivant.
    pub fn fin_mois_suivant(self) -> Date {
        let (a, m) = if self.mois == 12 {
            (self.annee + 1, 1)
        } else {
            (self.annee, self.mois + 1)
        };
        Date::fin_de_mois(a, m)
    }

    /// Fin du mois précédent.
    pub fn fin_mois_precedent(self) -> Date {
        let (a, m) = if self.mois == 1 {
            (self.annee - 1, 12)
        } else {
            (self.annee, self.mois - 1)
        };
        Date::fin_de_mois(a, m)
    }

    /// Âge en années révolues à la date `a`.
    pub fn age_au(self, a: Date) -> u32 {
        let mut age = a.annee - self.annee;
        if (a.mois, a.jour) < (self.mois, self.jour) {
            age -= 1;
        }
        age.max(0) as u32
    }

    /// Écart en mois calendaires (le jour est ignoré : janvier → juin = 5).
    pub fn mois_jusqua(self, fin: Date) -> i32 {
        (fin.annee - self.annee) * 12 + fin.mois as i32 - self.mois as i32
    }

    /// « décembre 2026 »
    pub fn mois_annee(self) -> String {
        format!("{} {}", MOIS_FR[self.mois as usize - 1], self.annee)
    }

    /// « déc. 26 »
    pub fn mois_court(self) -> String {
        format!("{} {:02}", MOIS_COURT[self.mois as usize - 1], self.annee % 100)
    }

    /// « 5 décembre 2026 »
    pub fn longue(self) -> String {
        format!("{} {} {}", self.jour, MOIS_FR[self.mois as usize - 1], self.annee)
    }

    /// « 05/12/2026 »
    pub fn fr_court(self) -> String {
        format!("{:02}/{:02}/{:04}", self.jour, self.mois, self.annee)
    }

    /// Lit « JJ/MM/AAAA » (ou « J/M/AAAA ») et, à défaut, « AAAA-MM-JJ ».
    pub fn parse_fr(s: &str) -> Option<Date> {
        let s = s.trim();
        if s.contains('-') {
            return Date::parse_iso(s);
        }
        let mut it = s.split(['/', '.']);
        let j = it.next()?.trim().parse().ok()?;
        let m = it.next()?.trim().parse().ok()?;
        let a: i32 = it.next()?.trim().parse().ok()?;
        if it.next().is_some() || a < 1900 {
            return None;
        }
        Date::new(a, m, j)
    }

    /// Lit « AAAA-MM-JJ ».
    pub fn parse_iso(s: &str) -> Option<Date> {
        let mut it = s.trim().split('-');
        let a = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let j = it.next()?.parse().ok()?;
        if it.next().is_some() {
            return None;
        }
        Date::new(a, m, j)
    }
}

fn bissextile(a: i32) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

fn jours_dans_mois(a: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if bissextile(a) => 29,
        2 => 28,
        _ => 0,
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.annee, self.mois, self.jour)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_revolu() {
        let n = Date::ymd(1955, 6, 15);
        assert_eq!(n.age_au(Date::ymd(2026, 6, 14)), 70);
        assert_eq!(n.age_au(Date::ymd(2026, 6, 15)), 71);
    }

    #[test]
    fn fins_de_mois() {
        assert_eq!(Date::ymd(2024, 1, 31).fin_mois_suivant(), Date::ymd(2024, 2, 29));
        assert_eq!(Date::ymd(2026, 12, 31).fin_mois_suivant(), Date::ymd(2027, 1, 31));
        assert_eq!(Date::ymd(2026, 1, 31).fin_mois_precedent(), Date::ymd(2025, 12, 31));
    }

    #[test]
    fn saisie_francaise() {
        assert_eq!(Date::parse_fr("05/12/2026"), Some(Date::ymd(2026, 12, 5)));
        assert_eq!(Date::parse_fr("5/2/2024"), Some(Date::ymd(2024, 2, 5)));
        assert_eq!(Date::parse_fr("2026-12-05"), Some(Date::ymd(2026, 12, 5)));
        assert_eq!(Date::parse_fr("31/02/2026"), None);
        assert_eq!(Date::parse_fr("12/2026"), None);
        assert_eq!(Date::parse_fr("05/12/26"), None);
        assert_eq!(Date::ymd(2026, 3, 1).fr_court(), "01/03/2026");
    }

    #[test]
    fn validation_et_iso() {
        assert!(Date::new(2025, 2, 29).is_none());
        assert_eq!(Date::parse_iso("2024-02-29"), Some(Date::ymd(2024, 2, 29)));
        assert_eq!(Date::ymd(2026, 3, 1).to_string(), "2026-03-01");
        assert_eq!(Date::ymd(2026, 12, 5).mois_annee(), "décembre 2026");
    }
}
