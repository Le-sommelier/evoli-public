//! Éditeur de compte (fenêtre modale) : création, modification, historique des valeurs,
//! loyers, clôture et suppression. Sert pour tous les types : livrets, placements, biens
//! immobiliers, créances.

use egui::{vec2, Align, Align2, RichText, Sense, Stroke, Ui};
use evoli_core::money::fr_pourcent;
use evoli_core::{Cents, Compte, CompteId, Date, Locatif, Nature, Releve};

use super::*;
use crate::theme::{self, Tokens};
use crate::Evoli;

pub struct Editeur {
    pub id: Option<CompteId>,
    nom: String,
    etablissement: String,
    nature: Nature,
    ouvert: String,
    quote: String,
    versement: String,
    usufruitiers: [String; 2],
    part_premier: String,
    note: String,
    // Création : première valeur.
    init_date: String,
    init_valeur: String,
    // Modification : nouvelle valeur datée.
    nv_date: String,
    nv_valeur: String,
    nv_verse: String,
    nv_fonds: String,
    // Loyers.
    loc_annee: String,
    loc_loyers: String,
    loc_charges: String,
    clos: String,
    confirmer_suppression: bool,
    erreur: Option<String>,
}

fn montant(c: Cents) -> String {
    c.fr().trim_end_matches(" €").to_owned()
}

impl Editeur {
    pub fn nouveau(nature: Nature, aujourdhui: Date) -> Editeur {
        Editeur {
            id: None,
            nom: String::new(),
            etablissement: String::new(),
            nature,
            ouvert: aujourdhui.fr_court(),
            quote: "100".into(),
            versement: String::new(),
            usufruitiers: Default::default(),
            part_premier: String::new(),
            note: String::new(),
            init_date: aujourdhui.fr_court(),
            init_valeur: String::new(),
            nv_date: aujourdhui.fr_court(),
            nv_valeur: String::new(),
            nv_verse: String::new(),
            nv_fonds: String::new(),
            loc_annee: (aujourdhui.annee - 1).to_string(),
            loc_loyers: String::new(),
            loc_charges: String::new(),
            clos: aujourdhui.fr_court(),
            confirmer_suppression: false,
            erreur: None,
        }
    }

    pub fn depuis(c: &Compte, aujourdhui: Date) -> Editeur {
        let mut e = Editeur::nouveau(c.nature, aujourdhui);
        e.id = Some(c.id);
        e.nom = c.nom.clone();
        e.etablissement = c.etablissement.clone();
        e.ouvert = c.ouvert_le.fr_court();
        e.quote = fr_pourcent(c.quote_part as i64)
            .trim_end_matches(" %")
            .trim_end_matches(",0")
            .to_owned();
        e.versement = if c.versement_programme.0 != 0 {
            montant(c.versement_programme)
        } else {
            String::new()
        };
        for (i, d) in c.usufruitiers.iter().take(2).enumerate() {
            e.usufruitiers[i] = d.fr_court();
        }
        if let Some(w) = c.part_premier {
            e.part_premier = format!("{},{:02}", w / 100, w % 100);
        }
        e.note = c.note.clone();
        if let Some(d) = c.clos_le {
            e.clos = d.fr_court();
        }
        e
    }

    #[cfg(test)]
    pub fn forcer_nature(&mut self, n: Nature) {
        self.nature = n;
    }

    #[cfg(test)]
    pub fn etat(&self) -> String {
        format!(
            "erreur={:?} nom={:?} quote={:?} init={:?}/{:?} confirmer={}",
            self.erreur, self.nom, self.quote, self.init_date, self.init_valeur, self.confirmer_suppression
        )
    }

    /// Lit le formulaire ; `Err` = message pour l'utilisateur.
    fn compte(&self, id: CompteId, existant: Option<&Compte>) -> Result<Compte, String> {
        let nom = self.nom.trim();
        if nom.is_empty() {
            return Err("Donnez un nom au compte.".into());
        }
        let ouvert = Date::parse_fr(&self.ouvert).ok_or("Date d'ouverture illisible (JJ/MM/AAAA).")?;
        let quote = Cents::parse_fr(&self.quote).ok_or("Quote-part illisible (ex. 50 ou 33,33).")?;
        if quote.0 <= 0 || quote.0 > 10_000 {
            return Err("La quote-part doit être comprise entre 0 et 100 %.".into());
        }
        let versement = if self.versement.trim().is_empty() {
            Cents::ZERO
        } else {
            Cents::parse_fr(&self.versement).ok_or("Versement programmé illisible.")?
        };
        let mut usufruitiers = Vec::new();
        if self.nature == Nature::NuePropriete {
            for u in &self.usufruitiers {
                if !u.trim().is_empty() {
                    usufruitiers
                        .push(Date::parse_fr(u).ok_or("Date de naissance d'usufruitier illisible (JJ/MM/AAAA).")?);
                }
            }
            if usufruitiers.is_empty() {
                return Err("Indiquez la date de naissance d'au moins un usufruitier.".into());
            }
        }
        Ok(Compte {
            id,
            nom: nom.to_owned(),
            etablissement: self.etablissement.trim().to_owned(),
            nature: self.nature,
            quote_part: quote.0 as u32,
            ouvert_le: ouvert,
            clos_le: existant.and_then(|c| c.clos_le),
            versement_programme: if a_des_versements(self.nature) {
                versement
            } else {
                Cents::ZERO
            },
            part_premier: if self.nature != Nature::NuePropriete || self.part_premier.trim().is_empty() {
                None
            } else {
                if usufruitiers.len() != 2 {
                    return Err("La répartition nécessite deux dates de naissance.".into());
                }
                Some(
                    Cents::parse_fr(&self.part_premier)
                        .filter(|x| (0..=10000).contains(&x.0))
                        .ok_or("Part du premier usufruitier attendue entre 0 et 100 %.")?
                        .0 as u32,
                )
            },
            usufruitiers,
            note: self.note.trim().to_owned(),
        })
    }
}

/// Placements financiers qui reçoivent des versements (pas l'immobilier).
fn a_des_versements(n: Nature) -> bool {
    n.est_placement() && !matches!(n, Nature::Immobilier | Nature::NuePropriete)
}

fn libelle_valeur(n: Nature) -> &'static str {
    match n {
        Nature::Creance => "Montant restant dû",
        Nature::Immobilier | Nature::NuePropriete => "Valeur du bien entier",
        _ => "Valeur",
    }
}

enum Action {
    Aucune,
    Fermer,
    Enregistrer,
    AjouterValeur,
    SupprimerValeur(Date),
    AjouterLoyers,
    SupprimerLoyers(i32),
    Cloturer,
    Rouvrir,
    Supprimer,
}

/// Rangée « libellé : champ ».
fn champ(ui: &mut Ui, t: &Tokens, libelle: &str, texte: &mut String, indice: &str, largeur: f32) {
    ui.horizontal(|ui| {
        let lbl = ui
            .allocate_ui_with_layout(vec2(190.0, 34.0), egui::Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(vec2(190.0, 34.0));
                ui.label(RichText::new(libelle).font(theme::regular(13.5)).color(t.text_dim))
            })
            .inner;
        saisie(ui, t, texte, indice, largeur).labelled_by(lbl.id);
    });
}

fn saisie(ui: &mut Ui, t: &Tokens, texte: &mut String, indice: &str, largeur: f32) -> egui::Response {
    egui::Frame::new()
        .fill(t.field)
        .stroke(Stroke::new(1.0, t.field_border))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 0))
        .show(ui, |ui| {
            let rep = ui.add(
                egui::TextEdit::singleline(texte)
                    .align(Align2::LEFT_CENTER)
                    .min_size(vec2(0.0, 32.0))
                    .hint_text(RichText::new(indice).color(t.text_faint))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(largeur),
            );
            let indice = indice.to_owned();
            rep.widget_info(move || egui::WidgetInfo::labeled(egui::Role::TextInput, true, &indice));
            rep
        })
        .inner
}

fn bouton_danger(ui: &mut Ui, t: &Tokens, texte: &str) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(texte.to_owned(), theme::medium(13.5), t.negatif);
    let (rect, rep) = ui.allocate_exact_size(galley.size() + vec2(28.0, 14.0), Sense::click());
    if rep.hovered() {
        ui.painter().rect_filled(rect, 9.0, t.negatif.gamma_multiply(0.12));
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, t.negatif);
    rep.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, texte));
    rep.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn show(app: &mut Evoli, ctx: &egui::Context, t: &Tokens) {
    let Some(mut e) = app.editeur.take() else { return };
    let existant = e.id.and_then(|id| app.p.compte(id)).cloned();
    let mut action = Action::Aucune;

    let modal = egui::Modal::new(egui::Id::unique("editeur-compte"))
        .backdrop_color(egui::Color32::from_black_alpha(90))
        .frame(
            egui::Frame::new()
                .fill(t.card)
                .stroke(Stroke::new(1.0, t.card_border))
                .corner_radius(16.0)
                .inner_margin(egui::Margin::same(26)),
        )
        .show(ctx, |ui| {
            ui.set_width(640.0);
            let titre = match &existant {
                Some(c) => c.nom.clone(),
                None => "Nouveau compte".into(),
            };
            ui.label(RichText::new(titre).font(theme::bold(22.0)).color(t.text));
            if let Some(c) = &existant {
                let mut sous = c.nature.libelle().to_owned();
                if let Some(d) = c.clos_le {
                    sous.push_str(&format!(" · clos le {}", d.longue()));
                }
                ui.label(RichText::new(sous).font(theme::regular(13.0)).color(t.text_dim));
            }
            ui.add_space(14.0);

            let hauteur = (ctx.content_rect().height() - 220.0).max(300.0);
            egui::ScrollArea::vertical()
                .max_height(hauteur)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    surtitre(ui, t, "Informations");
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(190.0, 34.0),
                            egui::Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_size(vec2(190.0, 34.0));
                                ui.label(RichText::new("Type").font(theme::regular(13.5)).color(t.text_dim));
                            },
                        );
                        egui::ComboBox::from_id_salt("nature")
                            .selected_text(e.nature.libelle())
                            .width(260.0)
                            .show_ui(ui, |ui| {
                                for n in Nature::TOUTES {
                                    ui.selectable_value(&mut e.nature, n, n.libelle());
                                }
                            });
                    });
                    let (nom_lbl, nom_indice, etab_lbl, etab_indice) = match e.nature {
                        Nature::Creance => ("Intitulé", "ex. Prêt à un ami", "Débiteur", "ex. un ami"),
                        Nature::Immobilier | Nature::NuePropriete => {
                            ("Nom du bien", "ex. Appartement Lyon", "Détention", "ex. indivision")
                        }
                        _ => ("Nom", "ex. Livret A", "Établissement", "ex. Ma banque"),
                    };
                    champ(ui, t, nom_lbl, &mut e.nom, nom_indice, 380.0);
                    champ(ui, t, etab_lbl, &mut e.etablissement, etab_indice, 380.0);
                    let ouvert_lbl = if e.nature == Nature::Creance {
                        "Prêté le"
                    } else {
                        "Ouvert le"
                    };
                    champ(ui, t, ouvert_lbl, &mut e.ouvert, "JJ/MM/AAAA", 140.0);
                    champ(ui, t, "Quote-part (%)", &mut e.quote, "100", 80.0);
                    if a_des_versements(e.nature) {
                        champ(ui, t, "Versement mensuel (€)", &mut e.versement, "facultatif", 140.0);
                    }
                    if e.nature == Nature::NuePropriete {
                        let [u1, u2] = &mut e.usufruitiers;
                        champ(ui, t, "Usufruitier 1 · né le", u1, "JJ/MM/AAAA", 140.0);
                        champ(ui, t, "Usufruitier 2 · né le", u2, "facultatif", 140.0);
                        champ(
                            ui,
                            t,
                            "Part du premier usufruit (%)",
                            &mut e.part_premier,
                            "commun si vide",
                            145.,
                        );
                        ui.label("Le solde revient au second. Laissez vide pour un usufruit commun.");
                    }
                    let note_indice = if e.nature == Nature::Creance {
                        "ex. remboursé à la vente du bien"
                    } else {
                        "facultatif"
                    };
                    champ(ui, t, "Note", &mut e.note, note_indice, 380.0);

                    if existant.is_none() {
                        ui.add_space(14.0);
                        surtitre(ui, t, "Première valeur");
                        ui.add_space(4.0);
                        champ(ui, t, "À la date du", &mut e.init_date, "JJ/MM/AAAA", 140.0);
                        champ(ui, t, libelle_valeur(e.nature), &mut e.init_valeur, "ex. 12 500", 160.0);
                        ui.label(
                            RichText::new(
                                "Les valeurs passées s'ajoutent ensuite une à une dans l'historique du compte.",
                            )
                            .font(theme::regular(12.5))
                            .color(t.text_faint),
                        );
                    }

                    if let Some(c) = &existant {
                        historique(app, ui, t, &mut e, c, &mut action);
                        if c.nature == Nature::Immobilier {
                            loyers(app, ui, t, &mut e, c, &mut action);
                        }
                        ui.add_space(16.0);
                        surtitre(ui, t, "Clôture et suppression");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if c.clos_le.is_some() {
                                if bouton_secondaire(ui, t, "Rouvrir le compte").clicked() {
                                    action = Action::Rouvrir;
                                }
                            } else {
                                saisie(ui, t, &mut e.clos, "date de clôture", 110.0);
                                if bouton_secondaire(ui, t, "Clôturer à cette date").clicked() {
                                    action = Action::Cloturer;
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if e.confirmer_suppression {
                                    if bouton_danger(ui, t, "Oui, tout supprimer").clicked() {
                                        action = Action::Supprimer;
                                    }
                                } else if bouton_danger(ui, t, "Supprimer…").clicked() {
                                    e.confirmer_suppression = true;
                                }
                            });
                        });
                        let aide = if e.confirmer_suppression {
                            "Le compte et tout son historique seront effacés définitivement."
                        } else {
                            "Clôturer garde l'historique dans les graphiques ; supprimer l'efface définitivement."
                        };
                        let couleur = if e.confirmer_suppression {
                            t.negatif
                        } else {
                            t.text_faint
                        };
                        ui.label(RichText::new(aide).font(theme::regular(12.0)).color(couleur));
                    }
                });

            ui.add_space(14.0);
            if let Some(err) = &e.erreur {
                ui.label(RichText::new(err).font(theme::medium(13.5)).color(t.negatif));
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let libelle = if existant.is_some() {
                        "Enregistrer"
                    } else {
                        "Créer le compte"
                    };
                    if bouton_principal(ui, t, libelle, true).clicked() {
                        action = Action::Enregistrer;
                    }
                    if bouton_secondaire(ui, t, "Fermer").clicked() {
                        action = Action::Fermer;
                    }
                });
            });
        });
    if modal.should_close() && matches!(action, Action::Aucune) {
        action = Action::Fermer;
    }

    let mut garder_ouvert = true;
    if !matches!(action, Action::Aucune) {
        e.erreur = None;
    }
    match action {
        Action::Aucune => {}
        Action::Fermer => garder_ouvert = false,
        Action::Enregistrer => {
            let id = e.id.unwrap_or_else(|| app.p.nouvel_id());
            match e.compte(id, existant.as_ref()) {
                Err(m) => e.erreur = Some(m),
                Ok(c) => {
                    // Première valeur, à la création seulement.
                    let premiere = if existant.is_none() && !e.init_valeur.trim().is_empty() {
                        match (Date::parse_fr(&e.init_date), Cents::parse_fr(&e.init_valeur)) {
                            (Some(d), Some(v)) => Ok(Some(Releve::new(id, d, v, Cents::ZERO))),
                            _ => Err("Première valeur illisible (date JJ/MM/AAAA, montant 1 234,56)."),
                        }
                    } else {
                        Ok(None)
                    };
                    match premiere {
                        Err(m) => e.erreur = Some(m.into()),
                        Ok(premiere) => {
                            let nom = c.nom.clone();
                            match app.p.compte_mut(id) {
                                Some(x) => *x = c,
                                None => app.p.comptes.push(c),
                            }
                            if let Some(r) = premiere {
                                app.p.enregistrer_releve(r);
                            }
                            app.enregistrer();
                            app.saisie = None;
                            app.toast(ctx, format!("« {nom} » enregistré"));
                            garder_ouvert = false;
                        }
                    }
                }
            }
        }
        Action::AjouterValeur => {
            if let Some(c) = &existant {
                let d = Date::parse_fr(&e.nv_date);
                let v = Cents::parse_fr(&e.nv_valeur);
                let verse = if e.nv_verse.trim().is_empty() {
                    Some(Cents::ZERO)
                } else {
                    Cents::parse_fr(&e.nv_verse)
                };
                let fonds = if e.nv_fonds.trim().is_empty() {
                    Some(None)
                } else {
                    Cents::parse_fr(&e.nv_fonds).map(Some)
                };
                match (d, v, verse, fonds) {
                    (Some(d), Some(v), Some(verse), Some(fonds)) => {
                        let mut r = Releve::new(c.id, d, v, verse);
                        if !e.nv_verse.trim().is_empty() {
                            r.origine = evoli_core::Origine::Confirme;
                        }
                        r.fonds_euros = fonds;
                        app.p.enregistrer_releve(r);
                        app.enregistrer();
                        app.saisie = None;
                        e.nv_valeur.clear();
                        e.nv_verse.clear();
                        e.nv_fonds.clear();
                    }
                    _ => e.erreur = Some("Valeur illisible : date JJ/MM/AAAA et montants comme 1 234,56.".into()),
                }
            }
        }
        Action::SupprimerValeur(d) => {
            if let Some(c) = &existant {
                app.p.supprimer_releve(c.id, d);
                app.enregistrer();
                app.saisie = None;
            }
        }
        Action::AjouterLoyers => {
            if let Some(c) = &existant {
                let annee = e
                    .loc_annee
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|a| (1950..=2200).contains(a));
                let charges = if e.loc_charges.trim().is_empty() {
                    Some(Cents::ZERO)
                } else {
                    Cents::parse_fr(&e.loc_charges)
                };
                match (annee, Cents::parse_fr(&e.loc_loyers), charges) {
                    (Some(annee), Some(loyers), Some(charges)) => {
                        app.p.enregistrer_locatif(Locatif {
                            compte: c.id,
                            annee,
                            loyers,
                            charges,
                        });
                        app.enregistrer();
                        e.loc_loyers.clear();
                        e.loc_charges.clear();
                    }
                    _ => e.erreur = Some("Loyers illisibles : année sur 4 chiffres et montants comme 12 000.".into()),
                }
            }
        }
        Action::SupprimerLoyers(annee) => {
            if let Some(c) = &existant {
                app.p.locatif.retain(|l| !(l.compte == c.id && l.annee == annee));
                app.enregistrer();
            }
        }
        Action::Cloturer => match (existant.as_ref(), Date::parse_fr(&e.clos)) {
            (Some(c), Some(d)) => {
                if let Some(x) = app.p.compte_mut(c.id) {
                    x.clos_le = Some(d);
                }
                app.enregistrer();
                app.saisie = None;
                app.toast(ctx, format!("« {} » clôturé", c.nom));
            }
            _ => e.erreur = Some("Date de clôture illisible (JJ/MM/AAAA).".into()),
        },
        Action::Rouvrir => {
            if let Some(c) = &existant {
                if let Some(x) = app.p.compte_mut(c.id) {
                    x.clos_le = None;
                }
                app.enregistrer();
                app.saisie = None;
            }
        }
        Action::Supprimer => {
            if let Some(c) = &existant {
                app.p.supprimer_compte(c.id);
                app.masques.remove(&c.id);
                app.enregistrer();
                app.saisie = None;
                app.toast(ctx, format!("« {} » supprimé", c.nom));
                garder_ouvert = false;
            }
        }
    }
    if garder_ouvert {
        app.editeur = Some(e);
    }
}

/// Rangée d'historique avec une croix de suppression au survol.
fn rangee_supprimable(
    ui: &mut Ui,
    t: &Tokens,
    cle: (&str, CompteId, i64),
    contenu: impl FnOnce(&Ui, egui::Rect),
) -> bool {
    let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    if rep.hovered() {
        ui.painter().rect_filled(rect, 6.0, t.grille);
    }
    contenu(ui, rect);
    let croix = egui::Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), vec2(24.0, 24.0));
    let rc = ui.interact(croix, ui.scope_id().with(cle), Sense::click());
    if rep.hovered() || rc.hovered() {
        let couleur = if rc.hovered() { t.negatif } else { t.text_faint };
        ui.painter()
            .text(croix.center(), Align2::CENTER_CENTER, "×", theme::medium(18.0), couleur);
    }
    rc.on_hover_text("Supprimer").clicked()
}

fn historique(app: &Evoli, ui: &mut Ui, t: &Tokens, e: &mut Editeur, c: &Compte, action: &mut Action) {
    ui.add_space(16.0);
    surtitre(ui, t, "Historique des valeurs");
    ui.add_space(4.0);
    let versements = a_des_versements(c.nature);
    ui.horizontal_wrapped(|ui| {
        saisie(ui, t, &mut e.nv_date, "JJ/MM/AAAA", 92.0);
        saisie(ui, t, &mut e.nv_valeur, libelle_valeur(c.nature), 150.0);
        if versements {
            saisie(ui, t, &mut e.nv_verse, "versé (facultatif)", 120.0);
        }
        if c.nature == Nature::AssuranceVie {
            saisie(ui, t, &mut e.nv_fonds, "dont fonds euros", 120.0);
        }
        if bouton_secondaire(ui, t, "Ajouter").clicked() {
            *action = Action::AjouterValeur;
        }
    });
    let aide = match c.nature {
        Nature::Creance => "Un remboursement = une nouvelle valeur, plus basse, du montant restant dû.",
        Nature::Immobilier | Nature::NuePropriete => {
            "Une nouvelle estimation du bien entier ; Evoli applique votre quote-part."
        }
        _ => "Une même date remplace la valeur déjà saisie ce jour-là.",
    };
    ui.label(RichText::new(aide).font(theme::regular(12.0)).color(t.text_faint));
    ui.add_space(10.0);
    let hist = app.p.historique(c.id);
    if hist.is_empty() {
        ui.label(
            RichText::new("Aucune valeur pour l'instant.")
                .font(theme::regular(13.0))
                .color(t.text_faint),
        );
    }
    for r in hist.iter().take(60) {
        let cle = (
            "valeur",
            c.id,
            (r.date.annee as i64) * 10_000 + (r.date.mois as i64) * 100 + r.date.jour as i64,
        );
        let supprimer = rangee_supprimable(ui, t, cle, |ui, rect| {
            cellule(
                ui,
                rect,
                6.0,
                Align2::LEFT_CENTER,
                &format!(
                    "{}{}",
                    r.date.fr_court(),
                    if r.origine == evoli_core::Origine::Reconstitue {
                        " ≈"
                    } else {
                        ""
                    }
                ),
                theme::regular(13.0),
                t.text_dim,
            );
            cellule(
                ui,
                rect,
                270.0,
                Align2::RIGHT_CENTER,
                &r.valeur.fr(),
                theme::medium(13.5),
                t.text,
            );
            if versements && r.verse.0 != 0 {
                cellule(
                    ui,
                    rect,
                    300.0,
                    Align2::LEFT_CENTER,
                    &format!("versé {}", r.verse.fr_signe()),
                    theme::regular(12.5),
                    t.text_faint,
                );
            }
        });
        if supprimer {
            *action = Action::SupprimerValeur(r.date);
        }
    }
    if hist.len() > 60 {
        ui.label(
            RichText::new(format!("… et {} valeurs plus anciennes", hist.len() - 60))
                .font(theme::regular(12.5))
                .color(t.text_faint),
        );
    }
}

fn loyers(app: &Evoli, ui: &mut Ui, t: &Tokens, e: &mut Editeur, c: &Compte, action: &mut Action) {
    ui.add_space(16.0);
    surtitre(ui, t, "Loyers et charges (bien entier, par an)");
    ui.add_space(4.0);
    let mut lignes: Vec<&Locatif> = app.p.locatif.iter().filter(|l| l.compte == c.id).collect();
    lignes.sort_by_key(|l| std::cmp::Reverse(l.annee));
    for l in lignes {
        let supprimer = rangee_supprimable(ui, t, ("loyers", c.id, l.annee as i64), |ui, rect| {
            cellule(
                ui,
                rect,
                6.0,
                Align2::LEFT_CENTER,
                &l.annee.to_string(),
                theme::regular(13.0),
                t.text_dim,
            );
            cellule(
                ui,
                rect,
                90.0,
                Align2::LEFT_CENTER,
                &format!("loyers {}", l.loyers.fr_euros()),
                theme::medium(13.5),
                t.text,
            );
            cellule(
                ui,
                rect,
                300.0,
                Align2::LEFT_CENTER,
                &format!("charges {}", l.charges.fr_euros()),
                theme::regular(13.0),
                t.text_dim,
            );
        });
        if supprimer {
            *action = Action::SupprimerLoyers(l.annee);
        }
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        saisie(ui, t, &mut e.loc_annee, "année", 56.0);
        saisie(ui, t, &mut e.loc_loyers, "loyers encaissés", 130.0);
        saisie(ui, t, &mut e.loc_charges, "charges", 110.0);
        if bouton_secondaire(ui, t, "Ajouter").clicked() {
            *action = Action::AjouterLoyers;
        }
    });
}
