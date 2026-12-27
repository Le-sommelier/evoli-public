//! Tableau de bord : patrimoine total, évolution, répartition, épargne et performance, comptes.

use egui::{vec2, Align2, RichText, Sense, Ui};
use evoli_core::money::fr_pourcent;
use evoli_core::{Cents, Date, Etat, Famille};

use super::*;
use crate::charts;
use crate::theme::{self, Tokens};
use crate::{Evoli, Page};

fn reculer(mut d: Date, mois: u32) -> Date {
    for _ in 0..mois {
        d = d.fin_mois_precedent();
    }
    d
}

/// Accueil quand rien n'est encore saisi.
fn accueil(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    entete(
        ui,
        t,
        "Bienvenue dans Evoli",
        "Votre patrimoine, mois après mois",
        |_| {},
    );
    carte_pleine(ui, t, |ui| {
        titre_carte(ui, t, "Pour commencer", "");
        ui.add_space(8.0);
        for (i, etape) in [
            "Créez vos comptes : livrets, assurances vie, PEA, compte-titres, épargne salariale.",
            "Ajoutez vos biens immobiliers (quote-part, nue-propriété) et vos créances.",
            "Dans Données, importez vos anciens relevés depuis Excel ou un fichier CSV.",
            "Chaque mois, indiquez vos soldes. Les versements connus permettent de calculer les gains.",
        ]
        .iter()
        .enumerate()
        {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}", i + 1))
                        .font(theme::bold(15.0))
                        .color(t.accent),
                );
                ui.label(RichText::new(*etape).font(theme::regular(14.0)).color(t.text));
            });
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if bouton_principal(ui, t, "Créer mon premier compte", true).clicked() {
                app.page = Page::Comptes;
                app.editeur = Some(super::editeur::Editeur::nouveau(
                    evoli_core::Nature::CompteCourant,
                    app.aujourdhui,
                ));
            }
        });
    });
}

fn relief(ui: &mut Ui, t: &Tokens, total: Cents, delta: Option<Cents>, partiel: bool, actifs: Cents, dispo: Cents) {
    use egui::{pos2, Color32, Shape};
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 185.), Sense::hover());
    let p = ui.painter_at(r);
    let point = |u: f32, v: f32| pos2(r.left() + r.width() * u, r.top() + r.height() * v);
    p.rect_filled(r, 19., t.hero);
    let blanc = Color32::WHITE;
    let brume = Color32::from_white_alpha(172);
    let nuit = t.hero == theme::teinte(0x2d2559) || t.hero == theme::teinte(0x332b69);
    let glace = t.hero == theme::teinte(0x172749) || t.hero == theme::teinte(0x142b55);
    let or = theme::teinte(if nuit {
        0xf6e8ff
    } else if glace {
        0xc3eeff
    } else {
        0xffda97
    });
    // Relief décoratif indépendant des données.
    for j in (1..=4).rev() {
        p.circle_filled(point(0.868, 0.35), 20. + j as f32 * 11., Color32::from_white_alpha(9));
    }
    p.circle_filled(point(0.868, 0.35), 21., or);
    if nuit {
        p.circle_filled(point(0.879, 0.31), 19., t.hero);
    }
    if glace {
        for (x, y, w) in [(0.915, 0.38, 0.078), (0.80, 0.26, 0.099), (0.958, 0.48, 0.04)] {
            p.add(Shape::convex_polygon(
                vec![point(x - w, 0.73), point(x, y), point(x + w, 0.73)],
                Color32::from_white_alpha(29),
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![point(x, y), point(x + w, 0.73), point(x + 0.009, 0.73)],
                Color32::from_white_alpha(26),
                Stroke::NONE,
            ));
        }
    }
    for j in 0..4 {
        let mut mesh = egui::epaint::Mesh::default();
        for k in 0..=160 {
            let u = k as f32 / 160.;
            let y = 0.93 - 0.47 * u
                + 0.125 * j as f32
                + (u * 12. + j as f32 * 2.).sin() * 0.10
                + (u * 30. + j as f32).sin() * 0.035;
            let col = Color32::from_white_alpha((u * 50.) as u8);
            mesh.colored_vertex(point(0.49 + 0.505 * u, y.min(0.96)), col);
            mesh.colored_vertex(point(0.49 + 0.505 * u, 0.96), Color32::TRANSPARENT);
            let i = k * 2;
            if k > 0 {
                mesh.add_triangle(i - 2, i - 1, i);
                mesh.add_triangle(i - 1, i, i + 1);
            }
        }
        p.add(Shape::mesh(mesh));
    }
    for (x, y) in [(0.66, 0.31), (0.73, 0.17), (0.95, 0.23), (0.78, 0.39)] {
        let a = point(x, y);
        for v in [vec2(0., 3.5), vec2(2.5, 0.)] {
            p.line_segment([a - v, a + v], Stroke::new(1.1, or));
        }
    }
    if !glace && !nuit {
        for (x, y, h) in [
            (0.904, 0.85, 0.20),
            (0.93, 0.82, 0.31),
            (0.956, 0.81, 0.22),
            (0.759, 0.87, 0.14),
            (0.775, 0.86, 0.18),
        ] {
            for j in 0..3 {
                let b = y - h * (j as f32) * 0.28;
                let w = h * (0.066 - 0.012 * j as f32);
                p.add(Shape::convex_polygon(
                    vec![point(x - w, b), point(x, b - 0.48 * h), point(x + w, b)],
                    t.hero,
                    Stroke::NONE,
                ));
            }
        }
    }
    let label = |x, y, s: &str, f, c| {
        p.text(r.min + vec2(x, y), Align2::LEFT_CENTER, s, f, c);
    };
    label(27., 32., "PATRIMOINE NET", theme::medium(12.), brume);
    label(25., 83., &total.fr_euros(), theme::bold(43.), blanc);
    label(
        27.,
        143.,
        &delta
            .map(|v| {
                format!(
                    "{}  ·  {}",
                    v.fr_signe(),
                    if partiel { "périmètre commun" } else { "sur le mois" }
                )
            })
            .unwrap_or("Comparaison indisponible".into()),
        theme::medium(16.),
        or,
    );
    let x = r.width() * 0.43;
    label(x, 39., "TOTAL DES ACTIFS", theme::medium(11.), brume);
    label(x, 68., &actifs.fr_euros(), theme::bold(21.), blanc);
    label(x, 115., "DISPONIBLE SOUS 7 JOURS", theme::medium(11.), brume);
    label(x, 144., &dispo.fr_euros(), theme::bold(21.), blanc);
}
pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    let dernier = app.mois_reference();
    let Some(premier) = app.p.premier_mois() else {
        accueil(app, ui, t);
        return;
    };
    let dates = super::atelier::dates(&app.p, dernier);
    app.session.remonter = app.session.remonter.min(dates.len().saturating_sub(1));
    let d = dates.iter().rev().nth(app.session.remonter).copied().unwrap_or(dernier);
    let complet = app.p.complet(d);
    let courant = app.mois_courant();
    let n = app.p.releves_manquants(courant).len();
    let info = if d != dernier {
        format!(
            "Retour en {}   ·   Les soldes affichés sont ceux de cette période.",
            d.mois_annee()
        )
    } else if !complet {
        format!("{} · Relevé partiel, certains soldes manquent", d.mois_annee())
    } else if n > 0 {
        format!(
            "{}   ·   {} {} à saisir en {}",
            d.mois_annee(),
            n,
            if n == 1 { "solde" } else { "soldes" },
            courant.mois_annee()
        )
    } else {
        format!("Situation de {}   ·   Relevé à jour", d.mois_annee())
    };
    entete(ui, t, "Vue d’ensemble", &info, |ui| {
        if dates.len() > 1 {
            if bouton_secondaire(ui, t, "›").on_hover_text("Relevé suivant").clicked() {
                app.session.remonter = app.session.remonter.saturating_sub(1);
            }
            if bouton_secondaire(ui, t, "‹")
                .on_hover_text("Relevé précédent")
                .clicked()
            {
                app.session.remonter = (app.session.remonter + 1).min(dates.len() - 1);
            }
        }
        if d != dernier {
            if bouton_principal(ui, t, "Revenir au présent", true).clicked() {
                app.session.remonter = 0;
            }
        } else if bouton_principal(
            ui,
            t,
            if n > 0 {
                "Saisir mes soldes  ›"
            } else {
                "Revoir le relevé"
            },
            true,
        )
        .clicked()
        {
            app.page = Page::Releve;
        }
    });
    let etat = app.p.etat_au(d);
    let net = etat.total - app.profil.dette(d);
    let a = d.fin_mois_precedent();
    let delta = (complet && app.p.complet(a)).then(|| net - app.profil.total(&app.p, a));
    let dispo = etat
        .lignes
        .iter()
        .filter(|l| app.p.compte(l.compte).is_some_and(|c| app.profil.disponible(c) <= 1))
        .map(|l| l.valeur)
        .sum();
    let ecart = delta.or_else(|| {
        if dates.contains(&a) {
            super::atelier::comparable(&app.p, &app.profil, a, d)
        } else {
            None
        }
    });
    relief(ui, t, net, ecart, delta.is_none(), etat.total, dispo);
    ui.add_space(18.);
    let debut = reculer(d, [11, 5, 23, 359][app.session.periode]).max(premier);
    let serie = app.p.serie_mensuelle(debut, d);
    let mut periode = app.session.periode;
    let mut filtre = app.session.filtre_actifs;
    let graphe = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            titre_carte(ui, t, "Évolution nette", "");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (i, s) in [(3, "30 ans"), (2, "2 ans"), (0, "1 an"), (1, "6 m")] {
                    ui.selectable_value(&mut periode, i, s);
                }
            });
        });
        super::par_compte::filtre(ui, &mut filtre);
        let labels: Vec<_> = serie.iter().map(|m| m.date.mois_court()).collect();
        let ok: Vec<_> = serie.iter().map(|m| app.p.complet(m.date)).collect();
        let net = charts::Serie {
            libelle: ["Patrimoine net", "Immobilier", "Finances"][filtre].into(),
            couleur: t.accent,
            valeurs: serie
                .iter()
                .map(|m| {
                    if filtre == 0 {
                        Some(m.etat.total - app.profil.dette(m.date))
                    } else {
                        let mut l = m
                            .etat
                            .lignes
                            .iter()
                            .filter(|l| {
                                app.p
                                    .compte(l.compte)
                                    .is_some_and(|c| super::par_compte::inclure(c, filtre))
                            })
                            .peekable();
                        l.peek()?;
                        Some(l.map(|l| l.valeur).sum())
                    }
                })
                .collect(),
        };
        let infos = serie
            .iter()
            .map(|m| {
                let lignes: Vec<_> = m
                    .etat
                    .lignes
                    .iter()
                    .filter(|l| {
                        app.p
                            .compte(l.compte)
                            .is_some_and(|c| super::par_compte::inclure(c, filtre))
                    })
                    .collect();
                let report = lignes.iter().filter(|l| l.age_mois > 0).count();
                let estim = lignes
                    .iter()
                    .filter(|l| {
                        app.p
                            .dernier_releve(l.compte, m.date)
                            .is_some_and(|r| r.origine == evoli_core::Origine::Reconstitue)
                    })
                    .count();
                format!(
                    "{} valeurs · {} reports · {} reconstitutions",
                    lignes.len(),
                    report,
                    estim
                )
            })
            .collect();
        charts::colonnes(ui, t, &labels, &[net], 154., &ok, &[infos]);
        if ok.contains(&false) {
            ui.label("Mois atténués · derniers soldes connus, comptes sans valeur exclus.");
        }
    };
    if app.profil.repartition && ui.available_width() > 930. {
        deux_cartes(ui, t, 0.55, 295., graphe, |ui| carte_repartition(ui, t, &etat));
    } else {
        carte_pleine(ui, t, graphe);
        if app.profil.repartition {
            ui.add_space(14.);
            carte_pleine(ui, t, |ui| carte_repartition(ui, t, &etat));
        }
    }
    app.session.periode = periode;
    app.session.filtre_actifs = filtre;
    ui.add_space(18.);
    let page = std::cell::Cell::new(None);
    deux_cartes(
        ui,
        t,
        0.55,
        165.,
        |ui| {
            surtitre(ui, t, "Ce qui a changé");
            if dates.contains(&a) {
                let mut ecarts: Vec<_> = app
                    .p
                    .comptes
                    .iter()
                    .filter_map(|c| {
                        let v = super::atelier::ecart(&app.p, c, a, d)?;
                        let label = if matches!(
                            c.nature,
                            evoli_core::Nature::Immobilier | evoli_core::Nature::NuePropriete
                        ) {
                            format!("{} · réévaluation", c.nom)
                        } else {
                            c.nom.clone()
                        };
                        Some((label, v))
                    })
                    .collect();
                ecarts.sort_by_key(|(_, v)| std::cmp::Reverse(v.0.unsigned_abs()));
                if delta.is_none() {
                    ui.label("Soldes comparables uniquement · historique partiel");
                }
                if ecarts.iter().all(|(_, v)| v.0 == 0) {
                    ui.label("Aucune variation comparable.");
                }
                for (nom, v) in ecarts.into_iter().filter(|(_, v)| v.0 != 0).take(2) {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
                    cellule(ui, r, 0., Align2::LEFT_CENTER, &nom, theme::medium(14.), t.text);
                    cellule(
                        ui,
                        r,
                        r.width(),
                        Align2::RIGHT_CENTER,
                        &v.fr_signe(),
                        theme::bold(15.),
                        if v.0 < 0 { t.negatif } else { t.positif },
                    );
                }
            } else {
                ui.label("Deux mois consécutifs sont nécessaires pour comparer les soldes.");
            }
            if ui.link("Comparer deux dates  ›").clicked() {
                page.set(Some(Page::Analyse));
            }
        },
        |ui| {
            let pas = if net.0 >= 10000000 { 50000 } else { 10000 };
            let seuil = (net.0.max(0) / (pas * 100) + 1) * pas;
            surtitre(ui, t, "Prochain palier");
            ui.label(RichText::new(Cents::euros(seuil).fr_euros()).font(theme::bold(24.)));
            ui.add(
                egui::ProgressBar::new((net.0 as f32 / (seuil * 100) as f32).max(0.))
                    .fill(t.accent)
                    .desired_height(7.),
            );
            if ui
                .link(format!("Encore {}  ›", (Cents::euros(seuil) - net).fr_euros()))
                .clicked()
            {
                page.set(Some(Page::Objectifs));
            }
        },
    );
    if let Some(page) = page.get() {
        app.page = page;
    }
    ui.add_space(18.);
    if dates.len() > 1 {
        carte_pleine(ui, t, |ui| {
            let mut k = dates.len() - 1 - app.session.remonter;
            ui.horizontal(|ui| {
                let lbl = ui.label("Parcourir les mois");
                ui.spacing_mut().slider_width = (ui.available_width() - 190.).max(130.);
                ui.add(egui::Slider::new(&mut k, 0..=dates.len() - 1).show_value(false))
                    .labelled_by(lbl.id);
                ui.label(dates[k].mois_annee());
            });
            app.session.remonter = dates.len() - 1 - k;
            if let Some(note) = app.profil.evenements.get(&d.to_string()) {
                ui.label(note);
            }
        });
        ui.add_space(16.);
    }
    if app.profil.graphique {
        carte_pleine(ui, t, |ui| super::par_compte::show(app, ui, t, &serie));
    }
    if app.profil.detail {
        ui.add_space(18.);
        carte_pleine(ui, t, |ui| {
            if let Some(c) = tableau_comptes(app, ui, t, &etat).and_then(|id| app.p.compte(id)) {
                app.editeur = Some(super::editeur::Editeur::depuis(c, app.aujourdhui));
            }
        });
    }
}
fn carte_repartition(ui: &mut Ui, t: &Tokens, etat: &Etat) {
    titre_carte(ui, t, "Répartition", "Par grande famille");
    ui.add_space(14.0);
    let parts: Vec<(Famille, Cents)> = etat.par_famille.iter().copied().filter(|(_, c)| c.0 > 0).collect();
    let total = parts.iter().map(|(_, v)| v.0 as f64).sum::<f64>().max(1.);
    ui.horizontal_top(|ui| {
        let anneau: Vec<_> = parts.iter().map(|(f, c)| (t.famille(*f), c.0 as f64)).collect();
        let k = format!("{} k€", (total / 100_000.0).round() as i64);
        charts::anneau(ui, t, &anneau, 121.0, &k, "actifs positifs");
        ui.add_space(18.0);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            for (f, c) in &parts {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.left_center() + vec2(5.0, 0.0), 4.5, t.famille(*f));
                cellule(
                    ui,
                    rect,
                    16.0,
                    Align2::LEFT_CENTER,
                    f.libelle(),
                    theme::regular(12.5),
                    t.text,
                );
                let pct = (c.0 as f64 / total * 100.0).round() as i64;
                cellule(
                    ui,
                    rect,
                    rect.width(),
                    Align2::RIGHT_CENTER,
                    &format!("{pct} %"),
                    theme::medium(13.0),
                    t.text_dim,
                );
            }
        });
    });
}

/// Liste des comptes groupés par famille (réutilisée par l'écran Comptes).
/// Renvoie le compte cliqué.
pub fn tableau_comptes(app: &Evoli, ui: &mut Ui, t: &Tokens, etat: &Etat) -> Option<evoli_core::CompteId> {
    let mut clic = None;
    for f in Famille::TOUTES {
        let lignes: Vec<_> = etat
            .lignes
            .iter()
            .filter(|l| app.p.compte(l.compte).is_some_and(|c| c.nature.famille() == f))
            .collect();
        if lignes.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.left_center() + vec2(5.0, 0.0), 4.5, t.famille(f));
        cellule(
            ui,
            rect,
            18.0,
            Align2::LEFT_CENTER,
            f.libelle(),
            theme::bold(14.0),
            t.text,
        );
        cellule(
            ui,
            rect,
            rect.width(),
            Align2::RIGHT_CENTER,
            &etat.famille(f).fr_euros(),
            theme::bold(14.0),
            t.text,
        );
        for l in lignes {
            let Some(c) = app.p.compte(l.compte) else {
                continue;
            };
            filet(ui, t);
            let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
            let nom = c.nom.clone();
            rep.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &nom));
            if rep.clicked() {
                clic = Some(c.id);
            }
            if rep.hovered() {
                ui.painter().rect_filled(rect, 6.0, t.grille.gamma_multiply(0.6));
            }
            let w = rect.width();
            cellule(
                ui,
                rect.translate(vec2(0.0, -8.0)),
                18.0,
                Align2::LEFT_CENTER,
                &c.nom,
                theme::medium(14.0),
                t.text,
            );
            let mut sous = c.etablissement.clone();
            if c.quote_part != 10_000 {
                sous.push_str(&format!(" · quote-part {}", fr_pourcent(c.quote_part as i64)));
            }
            cellule(
                ui,
                rect.translate(vec2(0.0, 10.0)),
                18.0,
                Align2::LEFT_CENTER,
                &sous,
                theme::regular(12.0),
                t.text_dim,
            );
            let (date_txt, couleur) = if l.est_ancienne() {
                (format!("estimé en {}", l.date_releve.mois_annee()), t.alerte)
            } else if l.age_mois > 0 {
                (format!("relevé de {}", l.date_releve.mois_annee()), t.text_faint)
            } else {
                (format!("au {}", l.date_releve.longue()), t.text_faint)
            };
            cellule(
                ui,
                rect,
                w * 0.62,
                Align2::LEFT_CENTER,
                &date_txt,
                theme::regular(12.5),
                couleur,
            );
            cellule(
                ui,
                rect,
                w - 4.0,
                Align2::RIGHT_CENTER,
                &l.valeur.fr_euros(),
                theme::medium(14.5),
                t.text,
            );
        }
    }
    clic
}
