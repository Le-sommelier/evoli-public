//! Comptes : la liste complète, ouverts et clos.

use egui::{vec2, Align2, Sense, Ui};
use evoli_core::money::fr_pourcent;

use super::editeur::Editeur;
use super::*;
use crate::theme::{self, Tokens};
use crate::Evoli;

pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    let reference = app.mois_reference();
    let etat = app.p.etat_au(reference);
    let ouverts = app.p.comptes.iter().filter(|c| c.est_ouvert_au(reference)).count();
    let mut ouvrir: Option<Editeur> = None;
    entete(
        ui,
        t,
        "Comptes",
        &format!("{ouverts} comptes ouverts · valeurs au {}", reference.longue()),
        |ui| {
            if bouton_principal(ui, t, "Ajouter un compte", true).clicked() {
                ouvrir = Some(Editeur::nouveau(evoli_core::Nature::CompteCourant, app.aujourdhui));
            }
        },
    );
    if app.p.comptes.is_empty() {
        carte_pleine(ui, t, |ui| {
            titre_carte(
                ui,
                t,
                "Aucun compte",
                "Commencez par « Ajouter un compte » : choisissez le type, le nom et une première valeur.",
            );
        });
        if let Some(e) = ouvrir {
            app.editeur = Some(e);
        }
        return;
    }
    if !etat.lignes.is_empty() {
        let mut clic = None;
        carte_pleine(ui, t, |ui| clic = super::tableau::tableau_comptes(app, ui, t, &etat));
        if let Some(c) = clic.and_then(|id| app.p.compte(id)) {
            ouvrir = Some(Editeur::depuis(c, app.aujourdhui));
        }
        ui.add_space(20.0);
    }
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Tous les comptes",
            "Y compris clos ou sans valeur · cliquez pour modifier",
        );
        ui.add_space(8.0);
        for c in &app.p.comptes {
            filet(ui, t);
            let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            if rep.hovered() {
                ui.painter().rect_filled(rect, 6.0, t.grille.gamma_multiply(0.6));
            }
            let nom = c.nom.clone();
            rep.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &nom));
            if rep.clicked() {
                ouvrir = Some(Editeur::depuis(c, app.aujourdhui));
            }
            let w = rect.width();
            cellule(ui, rect, 0.0, Align2::LEFT_CENTER, &c.nom, theme::medium(13.5), t.text);
            cellule(
                ui,
                rect,
                w * 0.30,
                Align2::LEFT_CENTER,
                c.nature.libelle(),
                theme::regular(13.0),
                t.text_dim,
            );
            cellule(
                ui,
                rect,
                w * 0.50,
                Align2::LEFT_CENTER,
                &fr_pourcent(c.quote_part as i64),
                theme::regular(13.0),
                t.text_dim,
            );
            let vp = if c.versement_programme.0 != 0 {
                format!("{} / mois", c.versement_programme.fr_euros())
            } else {
                "—".into()
            };
            cellule(
                ui,
                rect,
                w * 0.64,
                Align2::LEFT_CENTER,
                &vp,
                theme::regular(13.0),
                t.text_dim,
            );
            let statut = match c.clos_le {
                Some(d) => format!("clos le {}", d.longue()),
                None => "ouvert".into(),
            };
            cellule(
                ui,
                rect,
                w,
                Align2::RIGHT_CENTER,
                &statut,
                theme::regular(12.5),
                t.text_faint,
            );
        }
    });
    if let Some(e) = ouvrir {
        app.editeur = Some(e);
    }
}
