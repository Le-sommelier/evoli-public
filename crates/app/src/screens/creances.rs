//! Créances : l'argent prêté à la famille, et ce qui en a été remboursé.

use egui::{vec2, RichText, Sense, Ui};
use evoli_core::{Cents, Nature};

use super::editeur::Editeur;
use super::*;
use crate::theme::{self, Tokens};
use crate::Evoli;

pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    let reference = app.mois_reference();
    let creances: Vec<_> = app
        .p
        .comptes
        .iter()
        .filter(|c| c.nature == Nature::Creance && c.est_ouvert_au(reference))
        .collect();
    let total: Cents = creances.iter().filter_map(|c| app.p.valeur_au(c, reference)).sum();
    let mut ouvrir: Option<Editeur> = None;
    entete(ui, t, "Créances", &format!("{} à recevoir", total.fr_euros()), |ui| {
        if bouton_principal(ui, t, "Ajouter une créance", true).clicked() {
            ouvrir = Some(Editeur::nouveau(Nature::Creance, app.aujourdhui));
        }
    });
    if creances.is_empty() {
        carte_pleine(ui, t, |ui| {
            titre_carte(
                ui,
                t,
                "Aucune créance",
                "L'argent prêté (à la famille par exemple) : le montant prêté, puis chaque remboursement.",
            );
        });
    }
    for c in creances {
        let mut historique: Vec<_> = app.p.releves.iter().filter(|r| r.compte == c.id).collect();
        historique.sort_by_key(|r| r.date);
        let Some(initial) = historique.first() else { continue };
        let reste = app.p.valeur_au(c, reference).unwrap_or_default();
        let rembourse = initial.valeur - reste;
        carte_pleine(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&c.nom).font(theme::bold(18.0)).color(t.text));
                    ui.label(
                        RichText::new(format!("Prêté en {} · {}", initial.date.mois_annee(), c.note))
                            .font(theme::regular(13.0))
                            .color(t.text_dim),
                    );
                });
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    if bouton_secondaire(ui, t, "Modifier · rembourser").clicked() {
                        ouvrir = Some(Editeur::depuis(c, app.aujourdhui));
                    }
                    ui.label(RichText::new("Reste dû").font(theme::regular(12.5)).color(t.text_dim));
                    ui.label(RichText::new(reste.fr_euros()).font(theme::bold(22.0)).color(t.text));
                });
            });
            ui.add_space(12.0);
            let ratio = if initial.valeur.0 > 0 {
                (rembourse.0 as f32 / initial.valeur.0 as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, t.grille);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(r.min, vec2(r.width() * ratio, r.height())),
                4.0,
                t.famille(evoli_core::Famille::Creances),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "{} remboursés sur {}",
                    rembourse.fr_euros(),
                    initial.valeur.fr_euros()
                ))
                .font(theme::regular(12.5))
                .color(t.text_dim),
            );
        });
        ui.add_space(18.0);
    }
    if let Some(e) = ouvrir {
        app.editeur = Some(e);
    }
}
