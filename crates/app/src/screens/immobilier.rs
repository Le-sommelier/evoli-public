//! Immobilier : pleine propriété (indivision, loyers) et nue-propriété (barème art. 669 CGI).

use egui::{RichText, Ui};

use evoli_core::money::fr_pourcent;
use evoli_core::Nature;

use super::editeur::Editeur;
use super::*;
use crate::theme::{self, Tokens};
use crate::Evoli;

pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    let reference = app.mois_reference();
    let biens: Vec<_> = app
        .p
        .comptes
        .iter()
        .filter(|c| matches!(c.nature, Nature::Immobilier | Nature::NuePropriete) && c.est_ouvert_au(reference))
        .collect();
    let total = biens
        .iter()
        .filter_map(|c| app.p.valeur_au(c, reference))
        .sum::<evoli_core::Cents>();
    let mut ouvrir: Option<Editeur> = None;
    entete(
        ui,
        t,
        "Immobilier",
        &format!("Votre part : {}", total.fr_euros()),
        |ui| {
            if bouton_principal(ui, t, "Ajouter un bien", true).clicked() {
                ouvrir = Some(Editeur::nouveau(Nature::Immobilier, app.aujourdhui));
            }
        },
    );
    if biens.is_empty() {
        carte_pleine(ui, t, |ui| {
            titre_carte(ui, t, "Aucun bien", "Pleine propriété (avec quote-part d'indivision et loyers) ou nue-propriété (avec les dates de naissance des usufruitiers).");
        });
    }

    for c in biens {
        let r = app.p.dernier_releve(c.id, reference).cloned();
        let part = app.p.valeur_au(c, reference).unwrap_or_default();
        carte_pleine(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    surtitre(ui, t, c.nature.libelle());
                    ui.label(RichText::new(&c.nom).font(theme::bold(19.0)).color(t.text));
                    ui.label(
                        RichText::new(&c.etablissement)
                            .font(theme::regular(13.0))
                            .color(t.text_dim),
                    );
                });
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    if bouton_secondaire(ui, t, "Modifier").clicked() {
                        ouvrir = Some(Editeur::depuis(c, app.aujourdhui));
                    }
                    ui.label(RichText::new("Votre part").font(theme::regular(12.5)).color(t.text_dim));
                    ui.label(RichText::new(part.fr_euros()).font(theme::bold(24.0)).color(t.text));
                });
            });
            ui.add_space(10.0);
            filet(ui, t);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let mut faits: Vec<(String, String)> = match &r {
                    Some(r) => vec![
                        ("Valeur du bien".into(), r.valeur.fr_euros()),
                        ("Estimée en".into(), r.date.mois_annee()),
                    ],
                    None => vec![("Valeur du bien".into(), "à estimer".into())],
                };
                faits.push(("Quote-part".into(), fr_pourcent(c.quote_part as i64)));
                if c.nature == Nature::NuePropriete {
                    let ages: Vec<String> = c
                        .usufruitiers
                        .iter()
                        .map(|n| format!("{} ans", n.age_au(reference)))
                        .collect();
                    faits.push(("Usufruitiers".into(), ages.join(" et ")));
                    if let Some(w) = c.part_premier {
                        faits.push((
                            "Répartition des droits".into(),
                            format!("{:.2} % / {:.2} %", w as f64 / 100., (10000 - w) as f64 / 100.).replace('.', ","),
                        ));
                    }
                    faits.push((
                        "Coefficient estimé".into(),
                        format!("{:.3} %", c.coefficient_np(reference) as f64 / 1e6).replace('.', ","),
                    ));
                }
                if c.nature == Nature::Immobilier {
                    let annee = reference.annee - 1;
                    if let Some((brut, net)) = app
                        .p
                        .rendement_locatif(c.id, annee)
                        .or_else(|| app.p.rendement_locatif(c.id, reference.annee))
                    {
                        faits.push((
                            format!("Rendement {annee}"),
                            format!("{} brut · {} net", fr_pourcent(brut), fr_pourcent(net)),
                        ));
                    }
                }
                for (k, v) in faits {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(k).font(theme::regular(12.5)).color(t.text_dim));
                        ui.label(RichText::new(v).font(theme::medium(14.5)).color(t.text));
                    });
                    ui.add_space(30.0);
                }
            });
        });
        ui.add_space(18.0);
    }
    if let Some(e) = ouvrir {
        app.editeur = Some(e);
    }
}
