//! Un montant à vérifier par compte. Les brouillons restent séparés des observations.
use super::*;
use crate::{Evoli, Page};
use evoli_core::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
pub struct Saisie {
    pub mois: Date,
    lignes: Vec<Ligne>,
}
#[derive(Serialize, Deserialize, PartialEq, Clone)]
struct Ligne {
    id: CompteId,
    nom: String,
    valeur: String,
    verse: String,
    origine: Origine,
    initial: Option<Releve>,
    avant: Option<Releve>,
    modifie: bool,
}
fn nombre(v: Cents) -> String {
    v.fr().trim_end_matches(" €").to_owned()
}
fn cle(d: Date) -> String {
    format!("brouillon/{d}")
}
impl Saisie {
    pub fn nouvelle(p: &Portefeuille, mois: Date) -> Self {
        let lignes = p
            .comptes
            .iter()
            .filter(|c| c.nature.releve_mensuel() && c.est_ouvert_au(mois))
            .map(|c| {
                let initial = p.dernier_releve(c.id, mois).filter(|r| r.date == mois).cloned();
                let avant = p
                    .dernier_releve(c.id, Date::ymd(mois.annee, mois.mois, mois.jour - 1))
                    .cloned();
                let programme = c.nature.est_placement()
                    && c.versement_programme != Cents::ZERO
                    && avant.as_ref().is_some_and(|r| {
                        r.date <= mois.fin_mois_precedent() && r.date > mois.fin_mois_precedent().fin_mois_precedent()
                    });
                let (verse, origine) = if let Some(r) = &initial {
                    (
                        if r.origine == Origine::Inconnue && r.verse.0 == 0 {
                            String::new()
                        } else {
                            nombre(r.verse)
                        },
                        r.origine,
                    )
                } else if programme {
                    (nombre(c.versement_programme), Origine::Programme)
                } else {
                    (String::new(), Origine::Inconnue)
                };
                Ligne {
                    id: c.id,
                    nom: c.nom.clone(),
                    valeur: initial.as_ref().map(|r| nombre(r.valeur)).unwrap_or_default(),
                    verse,
                    origine,
                    initial,
                    avant,
                    modifie: false,
                }
            })
            .collect();
        Self { mois, lignes }
    }
    fn ouvrir(app: &Evoli, d: Date) -> Self {
        let mut s = Self::nouvelle(&app.p, d);
        if let Some(mut ancien) = app.brouillons.get(&d).cloned().or_else(|| {
            app.store
                .as_ref()?
                .lire(&cle(d))
                .ok()
                .flatten()
                .and_then(|v| serde_json::from_str::<Self>(&v).ok())
        }) {
            for l in &mut s.lignes {
                if let Some(i) = ancien.lignes.iter().position(|a| {
                    a.id == l.id && a.nom == l.nom && a.initial == l.initial && a.avant == l.avant && a.modifie
                }) {
                    *l = ancien.lignes.remove(i);
                }
            }
        }
        s
    }
    fn appliquer(&self, p: &Portefeuille) -> Option<Portefeuille> {
        let mut q = p.clone();
        for l in &self.lignes {
            if !l.modifie && l.initial.is_some() {
                continue;
            }
            let v = Cents::parse_fr(&l.valeur)?;
            let verse = if l.verse.trim().is_empty() {
                Cents::ZERO
            } else {
                Cents::parse_fr(&l.verse)?
            };
            if v.0.unsigned_abs() > 100_000_000_000_000 || verse.0.unsigned_abs() > 100_000_000_000_000 {
                return None;
            }
            let mut r = l.initial.clone().unwrap_or(Releve::new(l.id, self.mois, v, verse));
            r.valeur = v;
            r.verse = verse;
            r.origine = l.origine;
            q.enregistrer_releve(r);
        }
        Some(q)
    }
}
pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    let courant = app.mois_courant();
    let mut s = app.saisie.take().unwrap_or_else(|| Saisie::ouvrir(app, courant));
    let avant = s.clone();
    let d = s.mois;
    let mut cible = None;
    entete(
        ui,
        t,
        &format!("Relevé de {}", d.mois_annee()),
        "Saisissez un solde ou reprenez le dernier montant avec le bouton à sa gauche.",
        |ui| {
            if d < courant && bouton_secondaire(ui, t, "Suivant  ›").clicked() {
                cible = Some(d.fin_mois_suivant());
            }
            if bouton_secondaire(ui, t, "‹  Précédent").clicked() {
                cible = Some(d.fin_mois_precedent());
            }
        },
    );
    let total = s.lignes.len();
    if total == 0 {
        ui.label("Aucun compte à mettre à jour pour ce mois.");
    } else {
        let nb = s.lignes.iter().filter(|l| Cents::parse_fr(&l.valeur).is_some()).count();
        ui.horizontal(|ui| {
            puce(
                ui,
                &format!("{nb} / {total} soldes renseignés"),
                t.accent_soft,
                t.accent,
            );
            let total: Cents = app
                .p
                .comptes
                .iter()
                .filter(|c| c.est_ouvert_au(d) && c.nature.est_placement() && c.nature.releve_mensuel())
                .map(|c| c.versement_programme)
                .sum();
            ui.label(format!("Versements programmés · {} / mois", total.fr_euros()));
        });
        ui.label("Versement net = dépôts − retraits depuis le dernier solde. Un relevé déjà saisi ce mois-ci suspend le préremplissage pour éviter un doublon.");
        ui.add_space(12.);
        carte_pleine(ui, t, |ui| {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, 24.), Sense::hover());
            for (x, label) in [
                (0., "COMPTE"),
                (0.31, "DERNIÈRE VALEUR"),
                (0.50, "SOLDE DE FIN DE MOIS"),
                (0.74, "VERSEMENT NET"),
            ] {
                cellule(ui, r, w * x, Align2::LEFT_CENTER, label, theme::medium(11.), t.text_dim);
            }
            for (i, l) in s.lignes.iter_mut().enumerate() {
                let Some(c) = app.p.compte(l.id) else {
                    continue;
                };
                filet(ui, t);
                let (r, _) = ui.allocate_exact_size(vec2(w, 56.), Sense::hover());
                let x = |v: f32| r.left() + v * w;
                let zone = |v: f32, largeur: f32| {
                    Rect::from_min_size(egui::pos2(x(v), r.center().y - 16.), vec2(w * largeur, 32.))
                };
                let a = l.avant.as_ref();
                let val = Cents::parse_fr(&l.valeur);
                ui.painter().circle_filled(
                    r.left_center() + vec2(5., 0.),
                    4.,
                    if val.is_some() { t.positif } else { t.field_border },
                );
                cellule(
                    ui,
                    r.translate(vec2(0., -8.)),
                    16.,
                    Align2::LEFT_CENTER,
                    &c.nom,
                    theme::medium(14.),
                    t.text,
                );
                let detail = if let Some(b) = a {
                    format!("{} · {}", c.etablissement, b.date.fr_court())
                } else {
                    c.etablissement.clone()
                };
                cellule(
                    ui,
                    r.translate(vec2(0., 10.)),
                    16.,
                    Align2::LEFT_CENTER,
                    &detail,
                    theme::regular(11.5),
                    t.text_dim,
                );
                if let Some(last) = a {
                    if ui
                        .put(zone(0.31, 0.17), egui::Button::new(format!("{}  ›", last.valeur.fr())))
                        .on_hover_text("Confirmer ce même solde")
                        .clicked()
                    {
                        l.valeur = nombre(last.valeur);
                        l.modifie = true;
                    }
                }
                let id = egui::Id::unique(("solde", d, i));
                let rep = ui.put(
                    zone(0.50, 0.21),
                    egui::TextEdit::singleline(&mut l.valeur)
                        .id(id)
                        .hint_text("Montant en €")
                        .margin(egui::Margin::symmetric(10, 6)),
                );
                let rep = rep.accessible_name(format!("Solde de {}", c.nom));
                if rep.changed() {
                    l.modifie = true;
                }
                if rep.lost_focus() && ui.input(|j| j.key_pressed(egui::Key::Enter)) && i + 1 < total {
                    ui.memory_mut(|m| m.request_focus(egui::Id::unique(("solde", d, i + 1))));
                }
                if let (Some(a), Some(b)) = (a, Cents::parse_fr(&l.valeur)) {
                    if (b.0 as i128 - a.valeur.0 as i128).abs() > (a.valeur.0 as i128).abs().max(100_000) * 2 {
                        ui.painter().rect_stroke(
                            zone(0.50, 0.21),
                            6.,
                            Stroke::new(1.5, t.alerte),
                            egui::StrokeKind::Inside,
                        );
                        rep.clone()
                            .on_hover_text("Écart inhabituel. Vérifiez le montant avant de valider.");
                    }
                }
                if !l.valeur.is_empty() && Cents::parse_fr(&l.valeur).is_none() {
                    rep.highlight();
                    ui.painter().rect_stroke(
                        zone(0.50, 0.21),
                        6.,
                        Stroke::new(1., t.negatif),
                        egui::StrokeKind::Inside,
                    );
                }
                if c.nature.est_placement() {
                    if ui
                        .put(
                            zone(0.74, 0.12),
                            egui::TextEdit::singleline(&mut l.verse)
                                .hint_text(if a.is_some_and(|r| r.date.mois_jusqua(d) == 0) {
                                    "Complément ?"
                                } else {
                                    "Inconnu"
                                })
                                .margin(egui::Margin::symmetric(6, 6)),
                        )
                        .accessible_name(format!("Versement de {}", c.nom))
                        .changed()
                    {
                        l.origine = if l.verse.trim().is_empty() {
                            Origine::Inconnue
                        } else {
                            Origine::Confirme
                        };
                        l.modifie = true;
                    }
                    let txt = match l.origine {
                        Origine::Reconstitue => "Reconstitué",
                        Origine::Deduit => "Déduit",
                        Origine::Programme => "Prévu",
                        Origine::Confirme => "Saisi",
                        _ => "À préciser",
                    };
                    cellule(
                        ui,
                        r.translate(vec2(0., if c.versement_programme.0 != 0 { -9. } else { 0. })),
                        w * 0.88,
                        Align2::LEFT_CENTER,
                        txt,
                        theme::regular(11.5),
                        t.text_dim,
                    );
                    if c.versement_programme.0 != 0 {
                        ui.put(
                            zone(0.88, 0.12).translate(vec2(0., 10.)),
                            egui::Label::new(
                                egui::RichText::new(format!("{} / mois", c.versement_programme.fr_euros()))
                                    .size(11.5)
                                    .color(t.accent),
                            )
                            .truncate(),
                        );
                    }
                }
            }
        });
        ui.add_space(12.);
        let q = s.appliquer(&app.p);
        let mut ok = false;
        ui.horizontal(|ui| {
            if let Some(q) = &q {
                ui.label(
                    RichText::new(format!("Total des actifs   {}", q.etat_au(d).total.fr()))
                        .font(theme::bold(19.))
                        .color(t.text),
                );
            } else {
                ui.label("Renseignez chaque solde au format 1 234,56 €.");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ok = bouton_principal(
                    ui,
                    t,
                    "Valider le relevé",
                    q.is_some() && s.lignes.iter().any(|l| l.modifie),
                )
                .clicked();
            });
        });
        ui.label("En cas de relevé intermédiaire, indiquez uniquement les versements effectués depuis cette date. Saisissez 0 si aucun versement n’a eu lieu.");
        if ok {
            if let Some(q) = q {
                let nouveau = !app.p.complet(d);
                if app.publier(q, Some(&cle(d))) {
                    app.session.bilan_mois = if nouveau && app.profil.evolutions && app.p.complet(d) {
                        Some(resume(app, d))
                    } else {
                        None
                    };
                    app.brouillons.remove(&d);
                    app.toast(ui.ctx(), format!("Relevé de {} validé", d.mois_annee()));
                    app.defilement = Some(0.);
                    app.page = Page::Tableau;
                    return;
                }
            }
        }
    }
    if avant != s {
        app.brouillons.insert(d, s.clone());
        if let Some(store) = &mut app.store {
            if let Err(e) = store.ecrire(&cle(d), &serde_json::to_string(&s).unwrap()) {
                app.erreur_stockage = Some(format!("Brouillon non enregistré : {e}"));
            }
        }
    }
    app.saisie = Some(if let Some(m) = cible { Saisie::ouvrir(app, m) } else { s });
}

pub(crate) fn resume(app: &Evoli, d: Date) -> (String, String, Vec<String>) {
    let capital = super::atelier::financier(&app.p, d);
    let mut detail = format!("Capital financier  {}", capital.fr_euros());
    let mut buts = Vec::new();
    let avant = d.fin_mois_precedent();
    if app.p.complet(avant) {
        let precedent = super::atelier::financier(&app.p, avant);
        detail.push_str(&format!(
            "   ·   {} depuis {}",
            (capital - precedent).fr_signe(),
            avant.mois_annee()
        ));
        for (nom, cible) in &app.profil.objectifs {
            let seuil = crate::profil::euros(*cible);
            if seuil > Cents::ZERO && precedent < seuil && capital >= seuil {
                buts.push(nom.clone());
            }
        }
    }
    (format!("Relevé de {} terminé", d.mois_annee()), detail, buts)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Portefeuille {
        let mut p = Portefeuille::default();
        let mut c = Compte::new(1, "Contrat", "Test", Nature::AssuranceVie, Date::ymd(2020, 1, 1));
        c.versement_programme = Cents::euros(90);
        p.comptes.push(c);
        p.releves
            .push(Releve::new(1, Date::ymd(2025, 1, 31), Cents::euros(1000), Cents::ZERO));
        p
    }
    #[test]
    fn jamais_de_solde_implicite() {
        let p = base();
        let mut s = Saisie::nouvelle(&p, Date::ymd(2025, 2, 28));
        assert!(s.appliquer(&p).is_none());
        s.lignes[0].valeur = "1 100".into();
        s.lignes[0].modifie = true;
        let q = s.appliquer(&p).unwrap();
        assert_eq!(q.releves[1].origine, Origine::Programme);
        assert_eq!(
            q.variation(Date::ymd(2025, 1, 31), s.mois).performance,
            Cents::euros(10)
        );
    }
    #[test]
    fn conserver_les_releves_et_les_fonds() {
        let mut p = base();
        let d = Date::ymd(2025, 2, 28);
        let mut r = Releve::new(1, Date::ymd(2025, 2, 13), Cents::euros(1111), Cents::euros(90));
        r.fonds_euros = Some(Cents::euros(700));
        p.releves.push(r.clone());
        let mut s = Saisie::nouvelle(&p, d);
        assert!(s.lignes[0].verse.is_empty());
        s.lignes[0].valeur = "1100,12".into();
        s.lignes[0].modifie = true;
        let mut q = s.appliquer(&p).unwrap();
        assert_eq!(q.releves.len(), 3);
        assert_eq!(q.releves[1], r);
        q.releves[2].fonds_euros = r.fonds_euros;
        let mut s = Saisie::nouvelle(&q, d);
        s.lignes[0].valeur = "1200".into();
        s.lignes[0].modifie = true;
        assert_eq!(s.appliquer(&q).unwrap().releves[2].fonds_euros, r.fonds_euros);
    }
    #[test]
    fn mois_incomplet_ne_remplace_pas_le_dernier_mois_complet() {
        let mut p = base();
        p.comptes
            .push(Compte::new(2, "B", "", Nature::Livret, Date::ymd(2025, 2, 1)));
        p.releves
            .push(Releve::new(1, Date::ymd(2025, 2, 28), Cents::euros(800), Cents::ZERO));
        assert_eq!(p.reference(Date::ymd(2025, 6, 30)), Some(Date::ymd(2025, 1, 31)));
    }
    #[test]
    fn brouillon_repris_puis_efface() {
        let dir = std::env::temp_dir().join(format!("evoli-brouillon-{}", std::process::id()));
        let mut app = Evoli::construire(crate::Source::Dossier(dir.clone()), Page::Releve);
        let d = Date::ymd(2025, 2, 28);
        assert!(app.publier(base(), None));
        let mut s = Saisie::ouvrir(&app, d);
        s.lignes[0].valeur = "987".into();
        s.lignes[0].modifie = true;
        app.store
            .as_mut()
            .unwrap()
            .ecrire(&cle(d), &serde_json::to_string(&s).unwrap())
            .unwrap();
        drop(app);
        let mut app = Evoli::construire(crate::Source::Dossier(dir.clone()), Page::Releve);
        let s = Saisie::ouvrir(&app, d);
        assert_eq!(s.lignes[0].valeur, "987");
        assert!(app.publier(s.appliquer(&app.p).unwrap(), Some(&cle(d))));
        assert_eq!(app.store.as_ref().unwrap().lire(&cle(d)).unwrap(), None);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
