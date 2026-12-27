//! Barème fiscal de l'usufruit et de la nue-propriété (article 669 du CGI).
//!
//! La valeur de la nue-propriété est une fraction de la pleine propriété qui dépend de l'âge de
//! l'usufruitier (« moins de 21 ans révolus » … « plus de 91 ans révolus »).
//!
//! Sans ventilation explicite, le suivi conserve la convention du plus jeune.
//! Les droits ventilés sont pondérés dans Compte::coefficient_np.
//! La réversion éventuelle nécessite une mise à jour des droits en vigueur.

use crate::Date;

/// Part de la nue-propriété, en points de base (10 000 = pleine propriété), pour un âge donné.
pub fn part_nue_propriete(age_usufruitier: u32) -> u32 {
    // (âge limite exclu, part de l'usufruit en %)
    const TRANCHES: [(u32, u32); 8] = [
        (21, 90),
        (31, 80),
        (41, 70),
        (51, 60),
        (61, 50),
        (71, 40),
        (81, 30),
        (91, 20),
    ];
    let usufruit = TRANCHES
        .iter()
        .find(|(limite, _)| age_usufruitier < *limite)
        .map(|(_, u)| *u)
        .unwrap_or(10);
    (100 - usufruit) * 100
}

/// Part de la nue-propriété à une date, compte tenu de tous les usufruitiers vivants.
/// Sans usufruitier, la nue-propriété vaut la pleine propriété.
pub fn part_nue_propriete_au(usufruitiers: &[Date], date: Date) -> u32 {
    usufruitiers
        .iter()
        .map(|naissance| naissance.age_au(date))
        .min()
        .map(part_nue_propriete)
        .unwrap_or(10_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bornes_des_tranches() {
        assert_eq!(part_nue_propriete(0), 1_000);
        assert_eq!(part_nue_propriete(20), 1_000);
        assert_eq!(part_nue_propriete(21), 2_000);
        assert_eq!(part_nue_propriete(60), 5_000);
        assert_eq!(part_nue_propriete(61), 6_000);
        assert_eq!(part_nue_propriete(70), 6_000);
        assert_eq!(part_nue_propriete(71), 7_000);
        assert_eq!(part_nue_propriete(80), 7_000);
        assert_eq!(part_nue_propriete(81), 8_000);
        assert_eq!(part_nue_propriete(90), 8_000);
        assert_eq!(part_nue_propriete(91), 9_000);
        assert_eq!(part_nue_propriete(105), 9_000);
    }

    #[test]
    fn plus_jeune_des_usufruitiers() {
        let pere = Date::ymd(1950, 3, 1);
        let mere = Date::ymd(1956, 9, 20);
        // Au 2026-06-30 : père 76 ans, mère 69 ans → tranche de la mère (61-70) → 60 %.
        assert_eq!(part_nue_propriete_au(&[pere, mere], Date::ymd(2026, 6, 30)), 6_000);
        // La mère passe 70 → 71 ans au 2027-09-20 : la part monte à 70 %.
        assert_eq!(part_nue_propriete_au(&[pere, mere], Date::ymd(2027, 9, 19)), 6_000);
        assert_eq!(part_nue_propriete_au(&[pere, mere], Date::ymd(2027, 9, 20)), 7_000);
    }

    #[test]
    fn sans_usufruitier_pleine_propriete() {
        assert_eq!(part_nue_propriete_au(&[], Date::ymd(2026, 1, 1)), 10_000);
    }
}
