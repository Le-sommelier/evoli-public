//! Réglages : apparence (automatique, clair, sombre). Le choix est retenu entre deux lancements.

use egui::{vec2, Align2, RichText, Sense, Stroke, ThemePreference, Ui};

use super::*;
use crate::theme::{self, Tokens};
use crate::Evoli;

pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    entete(ui, t, "Réglages", "Préférences de l'application", |_| {});
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Apparence",
            "Automatique suit le réglage clair ou sombre de macOS",
        );
        ui.add_space(14.0);
        let actuel = ui.ctx().options(|o| o.theme_preference);
        let choix = [
            (ThemePreference::System, "Automatique"),
            (ThemePreference::Light, "Clair"),
            (ThemePreference::Dark, "Sombre"),
        ];
        // Sélecteur segmenté.
        let largeur = 130.0;
        let (cadre, _) = ui.allocate_exact_size(vec2(largeur * 3.0 + 8.0, 40.0), Sense::hover());
        ui.painter().rect_filled(cadre, 11.0, t.field);
        ui.painter()
            .rect_stroke(cadre, 11.0, Stroke::new(1.0, t.field_border), egui::StrokeKind::Inside);
        for (i, (pref, libelle)) in choix.into_iter().enumerate() {
            let r = egui::Rect::from_min_size(cadre.min + vec2(4.0 + i as f32 * largeur, 4.0), vec2(largeur, 32.0));
            let rep = ui
                .interact(r, ui.scope_id().with(("theme", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let actif = actuel == pref;
            if actif {
                ui.painter().rect_filled(r, 8.0, t.card);
                ui.painter()
                    .rect_stroke(r, 8.0, Stroke::new(1.0, t.card_border), egui::StrokeKind::Inside);
            } else if rep.hovered() {
                ui.painter().rect_filled(r, 8.0, t.accent_soft);
            }
            let police = if actif {
                theme::medium(14.0)
            } else {
                theme::regular(14.0)
            };
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                libelle,
                police,
                if actif { t.text } else { t.text_dim },
            );
            if rep.clicked() {
                ui.ctx().set_theme(pref);
            }
        }
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.label("Identité visuelle");
            ui.selectable_value(&mut app.profil.evolutions, false, "Classique");
            ui.selectable_value(&mut app.profil.evolutions, true, "Évoli");
        });
        if app.profil.evolutions {
            ui.label("Le compagnon et les nuances changent selon la rubrique.");
        } else {
            ui.horizontal(|ui| {
                for (i, n) in theme::AMBIANCES.iter().enumerate() {
                    ui.selectable_value(&mut app.profil.style, i, *n);
                }
            });
        }
        ui.checkbox(&mut app.profil.repartition, "Afficher la répartition des actifs");
        ui.checkbox(&mut app.profil.graphique, "Afficher le graphique par compte");
        ui.checkbox(&mut app.profil.detail, "Développer la liste des comptes sur l’accueil");
        ui.label(
            RichText::new("Ce choix est retenu au prochain lancement.")
                .font(theme::regular(12.5))
                .color(t.text_faint),
        );
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Confidentialité et rappels",
            "Base et sauvegardes chiffrées avec la clé du Trousseau. Touch ID protège aussi l’affichage.",
        );
        if app.demo {
            ui.label("Le verrou macOS et les notifications sont désactivés dans la démo.");
            return;
        }
        if ui
            .checkbox(
                &mut app.profil.verrou,
                "Touch ID ou mot de passe du Mac au lancement et après cinq minutes d’inactivité",
            )
            .changed()
        {
            app.session.dernier = ui.input(|i| i.time);
        }
        if app.profil.verrou && ui.button("Verrouiller maintenant").clicked() {
            app.session.ferme = true;
        }
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut app.session.jour, 0..=28).text("Jour du rappel à 18 h (0 pour désactiver)"));
            if ui.button("Appliquer").clicked() {
                app.profil.rappel = app.session.jour;
                crate::mac::notif(app.profil.rappel as i32, app.p.complet(app.mois_courant()));
            }
        });
        match crate::mac::notif(-1, false) {
            1 => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                ui.label("Programmation en cours…");
            }
            2 => {
                ui.label("Rappel programmé sur ce Mac.");
            }
            -1 => {
                ui.label("Rappel indisponible. Vérifiez les autorisations de l’application dans macOS.");
            }
            _ => (),
        }
    });
    ui.add_space(20.0);
    carte_pleine(ui, t, |ui| {
        titre_carte(ui, t, "Données", "Un seul fichier, sur ce Mac uniquement");
        ui.add_space(10.0);
        let (txt, detail) = match app.chemin_base() {
            _ if app.demo => (
                "Mode démo : données fictives, rien n'est enregistré.".to_owned(),
                String::new(),
            ),
            Some(p) => (
                p.display().to_string(),
                "Une copie datée est faite à chaque ouverture dans le dossier « sauvegardes » (30 dernières gardées)."
                    .to_owned(),
            ),
            None => ("Aucune base ouverte.".to_owned(), String::new()),
        };
        ui.label(RichText::new(txt).font(theme::medium(13.5)).color(t.text));
        if !detail.is_empty() {
            ui.label(RichText::new(detail).font(theme::regular(12.5)).color(t.text_faint));
        }
    });
}
