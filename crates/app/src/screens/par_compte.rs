//! Évolution de chaque compte, colonnes empilées.
//! Un clic sur la légende masque ou réaffiche un compte.

use egui::{vec2, Color32, Sense, Stroke, Ui};
use evoli_core::PointMensuel;

use super::*;
use crate::charts::{self, Serie};
use crate::theme::{self, Tokens};
use crate::Evoli;

/// Couleurs distinctes, dans l'esprit de la palette (attribuées dans l'ordre des comptes).
fn couleur(t: &Tokens, i: usize) -> Color32 {
    const CLAIR: [(u8, u8, u8); 16] = [
        (0xD7, 0x9E, 0x66),
        (0x7E, 0xA6, 0xC4),
        (0x6E, 0x9B, 0x78),
        (0xE5, 0x8F, 0x7A),
        (0xA6, 0x72, 0x4C),
        (0x8E, 0x6F, 0xA6),
        (0xC9, 0xA2, 0x4A),
        (0x5A, 0xA7, 0xA0),
        (0x43, 0x2F, 0x23),
        (0xC2, 0x68, 0x4C),
        (0x9A, 0x9A, 0xA4),
        (0xB5, 0x8D, 0xB0),
        (0x4C, 0x93, 0xCF),
        (0x7B, 0xAC, 0x88),
        (0xCC, 0x86, 0x96),
        (0xA6, 0xAB, 0xCE),
    ];
    let (r, g, b) = CLAIR[i % CLAIR.len()];
    if t.dark && (r, g, b) == (0x43, 0x2F, 0x23) {
        return Color32::from_rgb(0xF3, 0xE6, 0xD2);
    }
    Color32::from_rgb(r, g, b)
}

pub(super) fn inclure(c: &evoli_core::Compte, filtre: usize) -> bool {
    use evoli_core::Nature::*;
    match filtre {
        1 => matches!(c.nature, Immobilier | NuePropriete),
        2 => matches!(
            c.nature,
            CompteCourant | Livret | LivretA | AssuranceVie | CompteTitres | Pea | EpargneSalariale
        ),
        _ => true,
    }
}
pub(super) fn filtre(ui: &mut Ui, choix: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (i, nom) in ["Tout", "Immobilier", "Finances"].iter().enumerate() {
            ui.selectable_value(choix, i, *nom);
        }
    });
}
pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens, serie: &[PointMensuel]) {
    titre_carte(
        ui,
        t,
        "Évolution par compte",
        "Dernières valeurs connues · mois partiels en teinte atténuée · cliquez pour masquer un compte",
    );
    filtre(ui, &mut app.session.filtre_actifs);
    ui.add_space(8.0);
    let etiquettes: Vec<String> = serie.iter().map(|p| p.date.mois_court()).collect();
    let mut toutes = Vec::new();
    for (i, c) in app.p.comptes.iter().enumerate() {
        if !inclure(c, app.session.filtre_actifs) {
            continue;
        }
        let valeurs: Vec<_> = serie
            .iter()
            .map(|p| p.etat.lignes.iter().find(|l| l.compte == c.id).map(|l| l.valeur))
            .collect();
        if valeurs.iter().all(|v| v.is_none()) {
            continue;
        }
        toutes.push((
            c.id,
            Serie {
                libelle: c.nom.clone(),
                couleur: couleur(t, i),
                valeurs,
            },
        ));
    }
    let visibles: Vec<Serie> = toutes
        .iter()
        .filter(|(id, _)| !app.masques.contains(id))
        .map(|(_, s)| Serie {
            libelle: s.libelle.clone(),
            couleur: s.couleur,
            valeurs: s.valeurs.clone(),
        })
        .collect();
    let complets: Vec<_> = serie.iter().map(|m| app.p.complet(m.date)).collect();
    let mut visibles = visibles;
    visibles.sort_by_key(|s| std::cmp::Reverse(s.valeurs.iter().flatten().map(|x| x.0.unsigned_abs()).max()));
    let notes: Vec<Vec<String>> = visibles
        .iter()
        .map(|s| {
            let id = toutes
                .iter()
                .find(|(_, v)| v.couleur == s.couleur && v.libelle == s.libelle)
                .unwrap()
                .0;
            serie
                .iter()
                .map(|m| {
                    if let Some(r) = app.p.dernier_releve(id, m.date) {
                        let estime = r.origine == evoli_core::Origine::Reconstitue;
                        let ancien = r.date.mois_jusqua(m.date) > 0;
                        format!(
                            "{}{}",
                            if estime { "≈ " } else { "" },
                            if ancien {
                                format!("Report {}", r.date.fr_court())
                            } else {
                                r.date.fr_court()
                            }
                        )
                    } else {
                        String::new()
                    }
                })
                .collect()
        })
        .collect();
    charts::colonnes(ui, t, &etiquettes, &visibles, 300.0, &complets, &notes);
    ui.label("≈ Valeur reconstituée   ·   La date indique le dernier relevé");
    ui.add_space(10.0);

    // Légende cliquable.
    let mut basculer = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (id, s) in &toutes {
            let masque = app.masques.contains(id);
            let galley = ui
                .painter()
                .layout_no_wrap(s.libelle.clone(), theme::regular(12.5), t.text);
            let (rect, rep) = ui.allocate_exact_size(vec2(galley.size().x + 34.0, 26.0), Sense::click());
            let fond = if rep.hovered() { t.accent_soft } else { t.field };
            ui.painter().rect_filled(rect, 13.0, fond);
            ui.painter()
                .rect_stroke(rect, 13.0, Stroke::new(1.0, t.field_border), egui::StrokeKind::Inside);
            let pastille = if masque {
                t.text_faint.gamma_multiply(0.5)
            } else {
                s.couleur
            };
            ui.painter()
                .circle_filled(rect.left_center() + vec2(14.0, 0.0), 4.5, pastille);
            let encre = if masque { t.text_faint } else { t.text };
            ui.painter()
                .galley(rect.left_center() + vec2(24.0, -galley.size().y / 2.0), galley, encre);
            if rep.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                basculer = Some(*id);
            }
        }
        if !app.masques.is_empty() && bouton_secondaire(ui, t, "Tout afficher").clicked() {
            app.masques.clear();
        }
    });
    if let Some(id) = basculer {
        if !app.masques.remove(&id) {
            app.masques.insert(id);
        }
    }
}
