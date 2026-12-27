//! Montants en centimes et formatage à la française.

use std::fmt;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Montant en centimes d'euro.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cents(pub i64);

/// Séparateur des milliers. U+00A0 (espace insécable) : toujours présent dans les polices,
/// contrairement à U+202F.
const MILLIERS: char = '\u{a0}';

impl Cents {
    pub const ZERO: Cents = Cents(0);

    pub fn euros(e: i64) -> Cents {
        Cents(e * 100)
    }

    /// Applique une part exprimée en points de base (10 000 = 100 %), arrondie au centime.
    pub fn part(self, points_de_base: u32) -> Cents {
        Cents(div_arrondi(self.0 as i128 * points_de_base as i128, 10_000))
    }

    /// Lit une saisie française : « 1 234,56 », « 1234.5 », « -12 », « 3 000 € ».
    pub fn parse_fr(s: &str) -> Option<Cents> {
        let t: String = s
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '€' && *c != '\u{a0}' && *c != '\u{202f}')
            .map(|c| {
                if c == ',' {
                    '.'
                } else if c == '−' {
                    '-'
                } else {
                    c
                }
            })
            .collect();
        if t.is_empty() {
            return None;
        }
        let (negatif, t) = match t.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, t.as_str()),
        };
        let (ent, dec) = t.split_once('.').unwrap_or((t, ""));
        if ent.is_empty() && dec.is_empty()
            || !ent.chars().all(|c| c.is_ascii_digit())
            || !dec.chars().all(|c| c.is_ascii_digit())
            || dec.len() > 2
        {
            return None;
        }
        let e: i64 = if ent.is_empty() { 0 } else { ent.parse().ok()? };
        let c: i64 = match dec.len() {
            0 => 0,
            1 => dec.parse::<i64>().ok()? * 10,
            _ => dec.parse().ok()?,
        };
        let v = e.checked_mul(100)?.checked_add(c)?;
        Some(Cents(if negatif { -v } else { v }))
    }

    pub fn abs(self) -> Cents {
        Cents(self.0.abs())
    }

    /// « 1 234,56 € »
    pub fn fr(self) -> String {
        format!("{} €", self.fr_nombre(true))
    }

    /// « 1 235 € » (arrondi à l'euro).
    pub fn fr_euros(self) -> String {
        format!("{} €", self.fr_nombre(false))
    }

    /// « +1 235 € » / « −1 235 € »
    pub fn fr_signe(self) -> String {
        let signe = if self.0 > 0 {
            "+"
        } else if self.0 < 0 {
            "−"
        } else {
            ""
        };
        format!("{signe}{} €", self.abs().fr_nombre(false))
    }

    fn fr_nombre(self, centimes: bool) -> String {
        let negatif = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let (entier, cts) = if centimes {
            (abs / 100, Some(abs % 100))
        } else {
            ((abs + 50) / 100, None)
        };
        let chiffres = entier.to_string();
        let mut s = String::new();
        for (i, c) in chiffres.chars().enumerate() {
            if i > 0 && (chiffres.len() - i) % 3 == 0 {
                s.push(MILLIERS);
            }
            s.push(c);
        }
        if let Some(c) = cts {
            s.push_str(&format!(",{c:02}"));
        }
        if negatif && (entier > 0 || cts.unwrap_or(0) > 0) {
            s.insert(0, '−');
        }
        s
    }
}

/// Division entière arrondie au plus proche (demi vers l'extérieur).
pub(crate) fn div_arrondi(n: i128, d: i128) -> i64 {
    let q = if n >= 0 { (n + d / 2) / d } else { (n - d / 2) / d };
    q as i64
}

/// Pourcentage en points de base → « 12,3 % ».
pub fn fr_pourcent(points_de_base: i64) -> String {
    let signe = if points_de_base < 0 { "−" } else { "" };
    let a = points_de_base.unsigned_abs();
    let dixiemes = (a + 5) / 10;
    format!("{signe}{},{} %", dixiemes / 10, dixiemes % 10)
}

impl Add for Cents {
    type Output = Cents;
    fn add(self, o: Cents) -> Cents {
        Cents(self.0 + o.0)
    }
}
impl Sub for Cents {
    type Output = Cents;
    fn sub(self, o: Cents) -> Cents {
        Cents(self.0 - o.0)
    }
}
impl Neg for Cents {
    type Output = Cents;
    fn neg(self) -> Cents {
        Cents(-self.0)
    }
}
impl AddAssign for Cents {
    fn add_assign(&mut self, o: Cents) {
        self.0 += o.0
    }
}
impl SubAssign for Cents {
    fn sub_assign(&mut self, o: Cents) {
        self.0 -= o.0
    }
}
impl std::iter::Sum for Cents {
    fn sum<I: Iterator<Item = Cents>>(it: I) -> Cents {
        Cents(it.map(|c| c.0).sum())
    }
}
impl fmt::Display for Cents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.fr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formate_a_la_francaise() {
        assert_eq!(Cents(12_345_678).fr(), "123\u{a0}456,78 €");
        assert_eq!(Cents(5).fr(), "0,05 €");
        assert_eq!(Cents(-100_000).fr(), "−1\u{a0}000,00 €");
        assert_eq!(Cents(123_450).fr_euros(), "1\u{a0}235 €");
        assert_eq!(Cents(999).fr_euros(), "10 €");
        assert_eq!(Cents(-49).fr_euros(), "0 €");
    }

    #[test]
    fn signe() {
        assert_eq!(Cents(150_000).fr_signe(), "+1\u{a0}500 €");
        assert_eq!(Cents(-150_000).fr_signe(), "−1\u{a0}500 €");
        assert_eq!(Cents(0).fr_signe(), "0 €");
    }

    #[test]
    fn part_arrondie() {
        assert_eq!(Cents(100_001).part(5_000), Cents(50_001)); // 50 000,5 → 50 001
        assert_eq!(Cents(30_000_000).part(3_333), Cents(9_999_000));
        assert_eq!(Cents(-3).part(5_000), Cents(-2));
        assert_eq!(Cents(42).part(10_000), Cents(42));
    }

    #[test]
    fn saisie_francaise() {
        assert_eq!(Cents::parse_fr("1 234,56"), Some(Cents(123_456)));
        assert_eq!(Cents::parse_fr("1\u{a0}234,5 €"), Some(Cents(123_450)));
        assert_eq!(Cents::parse_fr("1234.5"), Some(Cents(123_450)));
        assert_eq!(Cents::parse_fr("−12"), Some(Cents(-1_200)));
        assert_eq!(Cents::parse_fr(",5"), Some(Cents(50)));
        assert_eq!(Cents::parse_fr(""), None);
        assert_eq!(Cents::parse_fr("12,345"), None);
        assert_eq!(Cents::parse_fr("1.2.3"), None);
        assert_eq!(Cents::parse_fr("abc"), None);
        assert_eq!(Cents::parse_fr("-"), None);
    }

    #[test]
    fn pourcent() {
        assert_eq!(fr_pourcent(1234), "12,3 %");
        assert_eq!(fr_pourcent(-56), "−0,6 %");
        assert_eq!(fr_pourcent(0), "0,0 %");
    }
}
