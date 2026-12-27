use super::*;
use crate::{charts, profil::*, Evoli, Page};
use evoli_core::*;
fn montant(ui: &mut Ui, nom: &str, x: &mut f64) {
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(x)
                .range(0.0..=1_000_000_000.)
                .speed(10.)
                .max_decimals(2)
                .suffix(" €"),
        );
        ui.label(nom);
    });
}
fn taux(ui: &mut Ui, nom: &str, x: &mut f64, lo: f64, hi: f64) {
    ui.add(egui::Slider::new(x, lo..=hi).suffix(" %").max_decimals(2).text(nom));
}
fn metrique(ui: &mut Ui, t: &Tokens, nom: &str, valeur: String) {
    surtitre(ui, t, nom);
    ui.label(RichText::new(valeur).font(theme::bold(25.)).color(t.text));
}
fn ligne(ui: &mut Ui, t: &Tokens, nom: &str, texte: String) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::hover());
    let p = ui.painter_at(r);
    p.with_clip_rect(Rect::from_min_max(r.min, r.max - vec2(165., 0.)))
        .text(r.left_center(), Align2::LEFT_CENTER, nom, theme::regular(14.), t.text);
    p.text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        texte,
        theme::medium(14.),
        t.text,
    );
}
pub(super) fn financier(p: &Portefeuille, d: Date) -> Cents {
    p.comptes
        .iter()
        .filter(|c| super::par_compte::inclure(c, 2))
        .filter_map(|c| p.valeur_au(c, d))
        .sum()
}
fn profil(app: &mut Evoli, ui: &mut Ui, t: &Tokens, d: Date) {
    entete(
        ui,
        t,
        "Mon profil",
        "Ces paramètres facultatifs évitent de ressaisir les mêmes informations chaque mois.",
        |_| {},
    );
    let pr = &mut app.profil;
    let mut dep = pr.depenses;
    deux_cartes(
        ui,
        t,
        0.5,
        340.,
        |ui| {
            titre_carte(
                ui,
                t,
                "Revenus",
                "Estimation avant prélèvement à la source, sur douze mois.",
            );
            montant(ui, "Brut annuel hors primes", &mut pr.brut);
            taux(ui, "Part nette estimée", &mut pr.ratio, 40., 100.);
            montant(ui, "Net mensuel réel (0 = estimation)", &mut pr.net);
            montant(ui, "Primes nettes annuelles", &mut pr.prime);
            metrique(
                ui,
                t,
                "Net mensuel moyen, primes incluses",
                euros(
                    (if pr.net > 0. {
                        pr.net
                    } else {
                        pr.brut * pr.ratio / 1200.
                    }) + pr.prime / 12.,
                )
                .fr(),
            );
            ui.label(
                "Le coefficient est une hypothèse ajustable. Pour le calibrer, utilisez votre bulletin de salaire.",
            );
        },
        |ui| {
            titre_carte(ui, t, "Train de vie", "Pour estimer votre autonomie financière.");
            montant(ui, "Dépenses mensuelles", &mut dep);
            ui.add(egui::Slider::new(&mut pr.age, 18..=99).text("Âge actuel"));
            ui.add(egui::Slider::new(&mut pr.retraite, 40..=90).text("Début de la retraite"));
            montant(ui, "Pension mensuelle nette", &mut pr.pension);
            ui.label("Indiquez les dépenses et la pension en euros d’aujourd’hui.");
        },
    );
    pr.depenses = dep;
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Disponibilité",
            "Délai estimé pour mobiliser chaque actif. À vérifier lors du premier paramétrage.",
        );
        for c in app.p.comptes.iter().filter(|c| c.est_ouvert_au(d)) {
            let mut delai = pr.disponible(c);
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([185., 28.], egui::Label::new(&c.nom).truncate());
                for (i, s) in ["24 h", "7 jours", "3 mois", "Au-delà", "Indisponible"]
                    .iter()
                    .enumerate()
                {
                    ui.selectable_value(&mut delai, i, *s);
                }
            });
            if delai != pr.disponible(c) {
                pr.disponibilite.insert(ident(c), delai);
            }
        }
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Emprunts",
            "Mensualités constantes, hors assurance. Le capital restant dû est déduit des actifs.",
        );
        let mut retirer = None;
        for (i, p) in pr.prets.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}    ·    {} au {}",
                    p.nom,
                    euros(p.restant(d)).fr(),
                    d.fr_court()
                ));
                if ui.button("Retirer").clicked() {
                    retirer = Some(i);
                }
            });
        }
        if let Some(i) = retirer {
            pr.prets.remove(i);
        }
        if let Some(p) = &mut app.session.pret {
            ui.text_edit_singleline(&mut p.nom);
            ui.horizontal(|ui| {
                ui.label("Début");
                ui.text_edit_singleline(&mut app.session.date_pret);
            });
            montant(ui, "Capital initial", &mut p.capital);
            taux(ui, "Taux annuel", &mut p.taux, 0., 20.);
            ui.add(egui::Slider::new(&mut p.duree, 1..=480).text("Durée en mois"));
            if let Some(date) = Date::parse_fr(&app.session.date_pret).filter(|d| (1900..=2200).contains(&d.annee)) {
                p.debut = date;
                if bouton_principal(ui, t, "Ajouter l’emprunt", !p.nom.trim().is_empty() && p.capital > 0.).clicked()
                {
                    pr.prets.push(p.clone());
                    app.session.pret = None;
                }
            } else {
                ui.label("Date attendue au format JJ/MM/AAAA.");
            }
        } else if ui.button("Nouvel emprunt").clicked() {
            app.session.date_pret = d.fr_court();
            app.session.pret = Some(Pret {
                nom: "Prêt immobilier".into(),
                debut: d,
                capital: 0.,
                taux: 3.,
                duree: 240,
            });
        }
    });
}
fn reperes(app: &mut Evoli, ui: &mut Ui, t: &Tokens, d: Date) {
    ui.add_space(16.);
    let net = app.profil.total(&app.p, d);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Repères statistiques",
            "Utilisez un patrimoine net comparable. Une statistique par ménage ne décrit pas une personne seule.",
        );
        let mut retirer = None;
        for (i, (source, groupe, v)) in app.profil.reperes.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(source)
                            .hint_text("Source, année")
                            .desired_width(170.),
                    );
                    ui.add(
                        egui::TextEdit::singleline(groupe)
                            .hint_text("Population, indicateur")
                            .desired_width(215.),
                    );
                    montant(ui, "Repère", v);
                    if ui.button("Retirer").clicked() {
                        retirer = Some(i);
                    }
                });
                if *v > 0. && !source.is_empty() && !groupe.is_empty() {
                    ui.label(format!(
                        "Écart par rapport au repère : {}",
                        (net - euros(*v)).fr_signe()
                    ));
                }
            });
        }
        if let Some(i) = retirer {
            app.profil.reperes.remove(i);
        }
        if ui.button("Ajouter un repère daté").clicked() {
            app.profil.reperes.push((String::new(), String::new(), 0.));
        }
    });
}
pub(super) fn dates(p: &Portefeuille, fin: Date) -> Vec<Date> {
    p.releves
        .iter()
        .filter(|r| r.date <= fin)
        .map(|r| Date::fin_de_mois(r.date.annee, r.date.mois))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}
pub(super) fn ecart(p: &Portefeuille, c: &Compte, a: Date, b: Date) -> Option<Cents> {
    let valeur = |d: Date| {
        if !c.est_ouvert_au(d) {
            return None;
        }
        if c.nature.releve_mensuel() && p.dernier_releve(c.id, d)?.date.mois_jusqua(d) != 0 {
            return None;
        }
        p.valeur_au(c, d)
    };
    Some(valeur(b)? - valeur(a)?)
}
pub(super) fn comparable(p: &Portefeuille, pr: &Profil, a: Date, b: Date) -> Option<Cents> {
    let mut v = p.comptes.iter().filter_map(|c| ecart(p, c, a, b)).peekable();
    v.peek()?;
    Some(v.sum::<Cents>() + pr.dette(a) - pr.dette(b))
}
fn analyse(app: &mut Evoli, ui: &mut Ui, t: &Tokens, d: Date) {
    entete(
        ui,
        t,
        "Évolution",
        "Dernières valeurs connues. Les écarts comparent les comptes renseignés aux deux dates.",
        |_| {},
    );
    let ds = dates(&app.p, d);
    let n = ds.len();
    if n < 2 {
        ui.label("Renseignez au moins deux mois pour comparer les soldes.");
        return;
    }
    app.session.fin = app.session.fin.min(n - 2);
    let mut j = n - 1 - app.session.fin;
    let mut i = (j - 1).saturating_sub(app.session.depuis);
    carte_pleine(ui, t, |ui| {
        ui.horizontal(|ui| {
            let du = ui.label("Du");
            ui.add(egui::Slider::new(&mut i, 0..=j - 1).show_value(false))
                .labelled_by(du.id);
            ui.label(ds[i].mois_annee());
            let au = ui.label("au");
            ui.add(egui::Slider::new(&mut j, i + 1..=n - 1).show_value(false))
                .labelled_by(au.id);
            ui.label(ds[j].mois_annee());
        });
        ui.horizontal_wrapped(|ui| {
            for (txt, v) in [
                ("Dernier mois", 1),
                ("Six mois", 6),
                ("Un an", 12),
                ("Tout l’historique", 10000),
            ] {
                if ui.button(txt).clicked() {
                    j = n - 1;
                    i = ds.iter().rposition(|a| a.mois_jusqua(d) >= v).unwrap_or(0);
                }
            }
        });
    });
    app.session.fin = n - 1 - j;
    app.session.depuis = j - 1 - i;
    let (a, b) = (ds[i], ds[j]);
    let exhaustif = a.mois_jusqua(b) as usize == j - i && ds[i..=j].iter().all(|&m| app.p.complet(m));
    for c in app.p.comptes.iter().filter(|c| c.nature == Nature::EpargneSalariale) {
        let mut h = app.p.historique(c.id);
        h.retain(|r| r.date <= b);
        h.reverse();
        if h.len() < 2 || !h.iter().any(|r| r.origine == Origine::Reconstitue) {
            continue;
        }
        let debut = h[0];
        let dernier = h.last().unwrap();
        carte_pleine(ui, t, |ui| {
            ui.heading(format!("{} · historique au {}", c.nom, dernier.date.fr_court()));
            ui.label("≈ Valorisation reconstituée aux dates disponibles. Les dividendes réinvestis restent inclus dans la performance.");
            if h[1..].iter().all(|r| r.origine != Origine::Inconnue) {
                let apports: Cents = h[1..].iter().map(|r| r.verse).sum();
                let gain = dernier.valeur - debut.valeur - apports;
                ui.label(format!(
                    "Depuis le {} · départ ≈ {} · apports nets {} · dernière valeur {} · gain estimé {}",
                    debut.date.fr_court(),
                    debut.valeur.fr(),
                    apports.fr(),
                    dernier.valeur.fr(),
                    gain.fr_signe()
                ));
            }
            ui.collapsing("Valorisations et gains cumulés", |ui| {
                let mut cumul = Some(Cents::ZERO);
                for (i, r) in h.iter().enumerate() {
                    if i > 0 {
                        cumul = cumul.and_then(|v| (r.origine != Origine::Inconnue).then_some(v + r.verse));
                    }
                    ligne(
                        ui,
                        t,
                        &format!(
                            "{}  ·  {}{}  ·  gain estimé",
                            r.date.fr_court(),
                            if r.origine == Origine::Reconstitue { "≈ " } else { "" },
                            r.valeur.fr()
                        ),
                        cumul
                            .map(|v| (r.valeur - debut.valeur - v).fr_signe())
                            .unwrap_or("—".into()),
                    );
                }
            });
        });
    }
    let pr = &mut app.profil;
    let va = pr.total(&app.p, a);
    let vb = pr.total(&app.p, b);
    ui.add_space(14.);
    carte_pleine(ui, t, |ui| {
        ui.columns(3, |u| {
            metrique(&mut u[0], t, &a.mois_annee(), va.fr_euros());
            metrique(&mut u[1], t, &b.mois_annee(), vb.fr_euros());
            metrique(
                &mut u[2],
                t,
                "À périmètre commun",
                comparable(&app.p, pr, a, b).map(|v| v.fr_signe()).unwrap_or("—".into()),
            );
        });
        if !exhaustif {
            ui.colored_label(
                t.alerte,
                "Historique partiel · les totaux reprennent les derniers soldes connus. Les premières valeurs et soldes mensuels manquants sont exclus de la variation.",
            );
        }
        let placements: Vec<_> = app
            .p
            .comptes
            .iter()
            .filter(|c| {
                c.nature.est_placement() && c.nature.releve_mensuel() && (c.est_ouvert_au(a) || c.est_ouvert_au(b))
            })
            .collect();
        let calculable = placements.iter().all(|c| {
            c.est_ouvert_au(b)
                && app.p.valeur_au(c, a).is_some()
                && !app
                    .p
                    .releves
                    .iter()
                    .any(|r| r.compte == c.id && a < r.date && r.date <= b && r.origine == Origine::Inconnue)
        });
        if exhaustif && calculable && !placements.is_empty() && a.mois_jusqua(b) as usize == j - i {
            let gain: Cents = placements
                .iter()
                .map(|c| {
                    app.p.valeur_au(c, b).unwrap_or_default()
                        - app.p.valeur_au(c, a).unwrap_or_default()
                        - app.p.verse_entre(c, a, b)
                })
                .sum();
            let estime = app.p.releves.iter().any(|r| {
                r.date > a
                    && r.date <= b
                    && matches!(r.origine, Origine::Programme | Origine::Reconstitue | Origine::Deduit)
            });
            ui.label(format!(
                "Gain des placements financiers{} : {}   ·   Autres variations nettes : {}",
                if estime { " (estimation)" } else { "" },
                gain.fr_signe(),
                (vb - va - gain).fr_signe()
            ));
        }
        if exhaustif && ds[..j].iter().all(|&m| pr.total(&app.p, m) < vb) {
            puce(ui, "Plus haut niveau observé à cette date", t.accent_soft, t.accent);
        }
        let mut evol: Vec<_> = app
            .p
            .comptes
            .iter()
            .filter_map(|c| {
                let v = ecart(&app.p, c, a, b);
                if v.is_none() {
                    if let Some(val) = app.p.valeur_au(c, b).filter(|_| c.est_ouvert_au(b)) {
                        let info = if app.p.dernier_releve(c.id, b).is_some_and(|r| r.date.mois_jusqua(b) > 0) {
                            "solde reporté"
                        } else if app.p.dernier_releve(c.id, a).is_none() {
                            "première valeur"
                        } else {
                            "sans comparaison"
                        };
                        ligne(ui, t, &format!("{} · {info}", c.nom), val.fr());
                    } else if app.p.valeur_au(c, a).is_some() {
                        ligne(ui, t, &format!("{} · sans solde final", c.nom), "—".into());
                    }
                }
                v.map(|x| (c, x))
            })
            .collect();
        evol.sort_by_key(|(_, x)| std::cmp::Reverse(x.0.unsigned_abs()));
        for (c, x) in evol {
            let mut lib = c.nom.clone();
            if matches!(c.nature, Nature::Immobilier | Nature::NuePropriete) && x.0 != 0 {
                lib += " · réévaluation";
                if let Some(r) = app.p.dernier_releve(c.id, a) {
                    lib += &format!(" depuis le {}", r.date.fr_court());
                }
            }
            if c.nature.est_placement()
                && c.nature.releve_mensuel()
                && c.est_ouvert_au(b)
                && app.p.valeur_au(c, a).is_some()
            {
                let flux: Vec<_> = app
                    .p
                    .releves
                    .iter()
                    .filter(|r| r.compte == c.id && r.date > a && r.date <= b)
                    .collect();
                if !exhaustif
                    || flux.is_empty()
                    || flux.iter().any(|r| r.origine == Origine::Inconnue)
                    || a.mois_jusqua(b) as usize > j - i
                {
                    lib += "   ·   gain indéterminé";
                } else {
                    let v = app.p.verse_entre(c, a, b);
                    lib += &format!(
                        "   ·   versements {}   ·   gain {}{}",
                        v.fr_signe(),
                        if flux
                            .iter()
                            .any(|r| matches!(r.origine, Origine::Programme | Origine::Reconstitue | Origine::Deduit))
                        {
                            "estimé "
                        } else {
                            ""
                        },
                        (x - v).fr_signe()
                    );
                }
            }
            ligne(ui, t, &lib, x.fr_signe());
        }
        if !pr.prets.is_empty() {
            ligne(
                ui,
                t,
                "Évolution de la dette, effet sur le patrimoine",
                (pr.dette(a) - pr.dette(b)).fr_signe(),
            );
        }
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(ui, t, "Journal", "Une note facultative, liée au mois d’arrivée.");
        let note = pr.evenements.entry(b.to_string()).or_default();
        ui.add(
            egui::TextEdit::singleline(note)
                .desired_width(600.)
                .hint_text("Un déménagement, une prime, un nouveau projet…"),
        );
        if note.is_empty() {
            pr.evenements.remove(&b.to_string());
        }
        for (date, note) in &pr.evenements {
            ui.label(format!("{date}   ·   {note}"));
        }
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Détail des placements",
            "Dernière composition observée au mois sélectionné. Aucune valeur n’est extrapolée.",
        );
        let mut regroupement = std::collections::BTreeMap::<(String, String), (Cents, usize)>::new();
        for c in app
            .p
            .comptes
            .iter()
            .filter(|c| c.nature.est_placement() && c.nature.releve_mensuel() && c.est_ouvert_au(b))
        {
            let id = ident(c);
            let obs = pr
                .titres
                .iter()
                .filter(|r| r.compte == id && r.date <= b.to_string())
                .map(|r| &r.date)
                .max();
            if let Some(dt) = obs {
                let ancien = app.p.dernier_releve(c.id, b).is_some_and(|r| r.date.to_string() > *dt);
                for v in pr.titres.iter().filter(|r| r.compte == id && r.date == *dt) {
                    let entry = regroupement.entry((dt.clone(), v.titre.to_uppercase())).or_default();
                    entry.0 += v.montant;
                    entry.1 += 1;
                }
                ui.collapsing(
                    format!("{} · {dt}{}", c.nom, if ancien { " · à actualiser" } else { "" }),
                    |ui| {
                        for v in pr.titres.iter().filter(|r| r.compte == id && r.date == *dt) {
                            ligne(ui, t, &v.titre, v.montant.fr());
                        }
                    },
                );
            } else {
                ui.label(format!("{}    ·    composition non renseignée", c.nom));
            }
        }
        for ((dt, titre), (v, n)) in regroupement {
            if n > 1 {
                ligne(ui, t, &format!("{titre} · {n} comptes au {dt}"), v.fr());
            }
        }
    });
}
fn trajectoire(initial: f64, mensuel: f64, taux: f64, n: u32) -> f64 {
    let i = (1. + taux / 100.).powf(1. / 12.) - 1.;
    if i.abs() < 1e-10 {
        return initial + mensuel * n as f64;
    }
    let f = (1. + i).powi(n as i32);
    initial * f + mensuel * (f - 1.) / i
}
fn distribution(initial: f64, pr: &Profil, epargne: f64) -> [f64; 3] {
    // Échantillon reproductible de rendements lognormaux, flux en fin de mois.
    let mut seed = 124597u64;
    let mut u = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed as f64 + 1.) / (u64::MAX as f64 + 1.)
    };
    let vol = pr.volatilite / 100.;
    let mu = (1. + pr.rendement / 100.).ln() - vol * vol / 2.;
    let mut v = Vec::new();
    for _ in 0..2000 {
        let mut x = initial;
        for _ in 0..pr.horizon {
            let z = (-2. * u().ln()).sqrt() * (std::f64::consts::TAU * u()).cos();
            let facteur = (mu + vol * z).exp();
            x = x * facteur + trajectoire(0., epargne, (facteur - 1.) * 100., 12);
        }
        v.push(x);
    }
    v.sort_by(f64::total_cmp);
    [v[200], v[1000], v[1800]]
}
fn plans(p: &Portefeuille, d: Date) -> impl Iterator<Item = &Compte> {
    p.comptes.iter().filter(move |c| {
        c.est_ouvert_au(d) && c.nature.est_placement() && c.nature.releve_mensuel() && c.versement_programme.0 != 0
    })
}
fn mensuel(pr: &Profil, total: Cents) -> f64 {
    if pr.suivre_plans.unwrap_or(pr.epargne == 0.) {
        total.0 as f64 / 100.
    } else {
        pr.epargne
    }
}
fn simulation(app: &mut Evoli, ui: &mut Ui, t: &Tokens, d: Date) {
    entete(
        ui,
        t,
        "Simulations",
        "Comptes bancaires et placements financiers. Les hypothèses de simulation restent séparées des relevés.",
        |_| {},
    );
    let capital = financier(&app.p, d);
    let initial = capital.0 as f64 / 100.;
    let date_plans = app.aujourdhui;
    let total: Cents = plans(&app.p, date_plans).map(|c| c.versement_programme).sum();
    let detail = plans(&app.p, date_plans)
        .map(|c| format!("{}  {}", c.nom, c.versement_programme.fr()))
        .collect::<Vec<_>>()
        .join("   ·   ");
    ui.label(format!(
        "Capital de départ   {}    ·    Versements programmés   {} / mois",
        capital.fr(),
        total.fr()
    ));
    if !detail.is_empty() {
        ui.label(detail);
    }
    ui.add_space(12.);
    let pr = &mut app.profil;
    let mut projet = pr.projet;
    let mut supp = pr.supplement;
    let mut horizon = pr.horizon;
    deux_cartes(
        ui,
        t,
        0.50,
        228.,
        |ui| {
            titre_carte(
                ui,
                t,
                "Trajectoire de référence",
                "Hypothèses constantes, hors frais et fiscalité.",
            );
            let mut suivre = pr.suivre_plans.unwrap_or(pr.epargne == 0.);
            if ui.checkbox(&mut suivre, "Suivre les versements programmés").changed() {
                if !suivre {
                    pr.epargne = total.0 as f64 / 100.;
                }
                pr.suivre_plans = Some(suivre);
            }
            if suivre {
                ui.label(format!("Épargne mensuelle   {}", total.fr()));
            } else {
                montant(ui, "Épargne mensuelle", &mut pr.epargne);
            }
            taux(ui, "Rendement annuel", &mut pr.rendement, -10., 15.);
            taux(ui, "Inflation annuelle", &mut pr.inflation, 0., 10.);
        },
        |ui| {
            titre_carte(
                ui,
                t,
                "Et si…",
                "Modifiez votre mise de départ ou votre effort d’épargne.",
            );
            montant(ui, "Dépense immédiate", &mut projet);
            ui.add(
                egui::Slider::new(&mut supp, -5000.0..=5000.)
                    .text("Écart mensuel")
                    .suffix(" €"),
            );
            ui.add(egui::Slider::new(&mut horizon, 1..=50).text("Horizon").suffix(" ans"));
        },
    );
    let epargne = mensuel(pr, total);
    pr.projet = projet;
    pr.supplement = supp;
    pr.horizon = horizon;
    if projet > initial || epargne + supp < 0. {
        ui.colored_label(
            t.alerte,
            "Réduisez la dépense ou ajustez l’épargne pour éviter un capital ou un versement négatif.",
        );
        return;
    }
    let f = |an: u32, alternative: bool| {
        let (x, m) = if alternative {
            (initial - projet, epargne + supp)
        } else {
            (initial, epargne)
        };
        euros(trajectoire(x, m, pr.rendement, an * 12))
    };
    let a = f(horizon, false);
    let b = f(horizon, true);
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        ui.columns(3, |u| {
            metrique(&mut u[0], t, "Référence", a.fr_euros());
            metrique(&mut u[1], t, "Avec le projet", b.fr_euros());
            metrique(&mut u[2], t, "Écart à terme", (b - a).fr_signe());
        });
        let labels: Vec<_> = (0..=horizon).map(|i| (d.annee + i as i32).to_string()).collect();
        let series: Vec<_> = [
            ("Référence", t.accent, false),
            ("Projet", theme::teinte(if t.dark { 0xe1bda0 } else { 0x9e6843 }), true),
        ]
        .iter()
        .map(|&(s, c, alt)| charts::Serie {
            libelle: s.into(),
            couleur: c,
            valeurs: (0..=horizon).map(|i| Some(f(i, alt))).collect(),
        })
        .collect();
        charts::lignes(ui, t, &labels, &series, 192.);
        ui.horizontal_wrapped(|ui| {
            for s in &series {
                charts::pastille(ui, s.couleur);
                ui.label(&s.libelle);
            }
            ui.label(format!(
                "Projet en euros d’aujourd’hui : {}",
                euros(b.0 as f64 / 100. / (1. + pr.inflation / 100.).powi(horizon as i32)).fr_euros()
            ));
        });
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(ui,t,"Mes variantes","Chaque variante conserve sa dépense initiale et son écart d’épargne. Horizon et rendement restent communs.");
        if ui.button("Mémoriser ce projet").clicked() {
            pr.variantes
                .push((format!("Projet {}", pr.variantes.len() + 1), pr.projet, pr.supplement));
        }
        let mut retirer = None;
        for (i, (nom, cout, ecart)) in pr.variantes.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(nom).desired_width(155.));
                    ui.label(format!(
                        "{} au départ · {} par mois",
                        euros(*cout).fr_euros(),
                        euros(*ecart).fr_signe()
                    ));
                    if *cout <= initial && epargne + *ecart >= 0. {
                        ui.strong(
                            euros(trajectoire(
                                initial - *cout,
                                epargne + *ecart,
                                pr.rendement,
                                horizon * 12,
                            ))
                            .fr_euros(),
                        );
                    } else {
                        ui.label("À revoir");
                    }
                    if ui.button("Charger").clicked() {
                        pr.projet = *cout;
                        pr.supplement = *ecart;
                    }
                    if ui.button("Retirer").clicked() {
                        retirer = Some(i);
                    }
                });
            });
        }
        if let Some(i) = retirer {
            pr.variantes.remove(i);
        }
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Une fourchette plutôt qu’un chiffre",
            "2 000 trajectoires de référence · hypothèses lognormales indépendantes par année, lissées par mois.",
        );
        taux(ui, "Volatilité annuelle", &mut pr.volatilite, 0., 45.);
        let key = vec![
            initial.to_bits(),
            epargne.to_bits(),
            pr.rendement.to_bits(),
            pr.volatilite.to_bits(),
            horizon as u64,
        ];
        if key != app.session.cache {
            app.session.simulation = None;
        }
        if ui.button("Simuler les trajectoires").clicked() {
            app.session.cache = key;
            app.session.simulation = Some(distribution(initial, pr, epargne));
        }
        if let Some(v) = app.session.simulation {
            ui.label(format!(
                "10ᵉ percentile : {}    ·    Médiane : {}    ·    90ᵉ percentile : {}",
                euros(v[0]).fr_euros(),
                euros(v[1]).fr_euros(),
                euros(v[2]).fr_euros()
            ));
        }
    });
}
fn objectifs(app: &mut Evoli, ui: &mut Ui, t: &Tokens, d: Date) {
    let capital = financier(&app.p, d);
    let epargne = mensuel(
        &app.profil,
        plans(&app.p, app.aujourdhui).map(|c| c.versement_programme).sum(),
    );
    let pr = &mut app.profil;
    let x = capital.0 as f64 / 100.;
    entete(
        ui,
        t,
        "Objectifs",
        "Chaque projet est comparé au même capital financier. Les montants ne sont pas réservés.",
        |ui| {
            if bouton_principal(ui, t, "Nouvel objectif", true).clicked() {
                pr.objectifs.push(("Mon projet".into(), 10000.));
            }
        },
    );
    if pr.objectifs.is_empty() {
        ui.label(format!(
            "Capital financier suivi · {}. Créez un objectif pour suivre sa progression.",
            capital.fr()
        ));
    }
    let mut retire = None;
    for (i, (nom, but)) in pr.objectifs.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            carte_pleine(ui, t, |ui| {
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(nom);
                    montant(ui, "Cible", but);
                    if ui.button("Retirer").clicked() {
                        retire = Some(i);
                    }
                });
                if *but > 0. {
                    ui.add(
                        egui::ProgressBar::new((x / *but).clamp(0., 1.) as f32)
                            .fill(t.accent)
                            .desired_height(12.),
                    );
                    let nb = (0..=600).find(|n| trajectoire(x, epargne, pr.rendement, *n) >= *but);
                    let txt = match nb {
                        Some(0) => "Objectif atteint".into(),
                        Some(n) => {
                            let mut fin = d;
                            for _ in 0..n {
                                fin = fin.fin_mois_suivant();
                            }
                            format!(
                                "Encore {}  ·  cible estimée en {}",
                                euros(*but - x).fr_euros(),
                                fin.mois_annee()
                            )
                        }
                        None => "Cible non atteinte en 50 ans selon vos hypothèses".into(),
                    };
                    ui.label(format!("{txt}   ·   hypothèses de l’onglet Simulations"));
                }
            });
        });
        ui.add_space(16.);
    }
    if let Some(i) = retire {
        pr.objectifs.remove(i);
    }
    let disponible: Cents = app
        .p
        .comptes
        .iter()
        .filter(|c| pr.disponible(c) <= 1)
        .filter_map(|c| app.p.valeur_au(c, d))
        .sum();
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Autonomie financière",
            "Ordres de grandeur à dépenses constantes, sans rendement ni fiscalité.",
        );
        if pr.depenses > 0. {
            ui.columns(2, |u| {
                metrique(
                    &mut u[0],
                    t,
                    "Disponibilités sous sept jours",
                    format!("{:.1} mois", disponible.0 as f64 / 100. / pr.depenses).replace('.', ","),
                );
                metrique(
                    &mut u[1],
                    t,
                    "Capital financier",
                    format!("{:.1} ans", x / (pr.depenses * 12.)).replace('.', ","),
                );
            });
            ligne(
                ui,
                t,
                "Dépenses jusqu’à la retraite, en euros constants",
                euros(pr.retraite.saturating_sub(pr.age) as f64 * 12. * pr.depenses).fr_euros(),
            );
            ligne(
                ui,
                t,
                "Besoin mensuel après pension",
                euros((pr.depenses - pr.pension).max(0.)).fr_euros(),
            );
            if pr.revenu() > 0. {
                ligne(
                    ui,
                    t,
                    "Épargne prévue / revenu net moyen avant impôt",
                    format!("{:.1} %", 100. * epargne / (pr.revenu() + pr.prime / 12.)).replace('.', ","),
                );
            }
        } else {
            ui.label("Indiquez vos dépenses dans Mon profil pour estimer votre autonomie.");
        }
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(
            ui,
            t,
            "Paliers du patrimoine net",
            "Première observation au-dessus de chaque seuil.",
        );
        let s: Vec<_> = dates(&app.p, d).iter().map(|&m| (m, pr.total(&app.p, m))).collect();
        for v in [
            10000, 25000, 50000, 100000, 150000, 200000, 250000, 300000, 400000, 500000, 750000, 1000000, 1500000,
            2000000,
        ] {
            let seuil = Cents::euros(v);
            if let Some((date, _)) = s.iter().find(|(_, x)| *x >= seuil) {
                ligne(ui, t, &seuil.fr_euros(), date.mois_annee());
            } else {
                ligne(ui, t, &seuil.fr_euros(), "À venir".into());
                break;
            }
        }
    });
}
fn bilan(app: &mut Evoli, ui: &mut Ui, t: &Tokens, d: Date) {
    let ds = dates(&app.p, d);
    if app.session.annee == 0 {
        app.session.annee = d.annee;
    }
    entete(
        ui,
        t,
        "Bilans",
        "Derniers soldes connus. Les variations portent sur les comptes comparables et incluent les réévaluations.",
        |ui| {
            egui::ComboBox::from_id_salt("annee")
                .selected_text(app.session.annee.to_string())
                .show_ui(ui, |ui| {
                    for a in ds.iter().map(|v| v.annee).collect::<std::collections::BTreeSet<_>>() {
                        ui.selectable_value(&mut app.session.annee, a, a.to_string());
                    }
                });
        },
    );
    let y = app.session.annee;
    let mois: Vec<_> = ds.iter().copied().filter(|m| m.annee == y).collect();
    let Some(&fin) = mois.last() else {
        ui.label("Aucun relevé cette année.");
        return;
    };
    let precedent = Date::fin_de_mois(y - 1, 12);
    let debut = if ds.contains(&precedent) { precedent } else { mois[0] };
    let net = |m| app.profil.total(&app.p, m);
    let difference = |a, b| comparable(&app.p, &app.profil, a, b).filter(|_| a != b);
    let variation = difference(debut, fin).map(|v| v.fr_signe()).unwrap_or("—".into());
    let mut resume = vec![
        format!("Du {} au {}", debut.fr_court(), fin.fr_court()),
        format!("Patrimoine net   {}", net(fin).fr_euros()),
        format!("Variation à périmètre commun   {variation}"),
        "Derniers soldes connus. Les premières valeurs sont exclues des variations.".to_string(),
    ];
    let mut ecarts = vec![];
    for &m in &mois {
        let a = m.fin_mois_precedent();
        if ds.contains(&a) {
            if let Some(v) = difference(a, m) {
                ecarts.push((m, v));
            }
        }
    }
    carte_pleine(ui, t, |ui| {
        ui.columns(3, |u| {
            metrique(&mut u[0], t, &debut.mois_annee(), net(debut).fr_euros());
            metrique(&mut u[1], t, &fin.mois_annee(), net(fin).fr_euros());
            metrique(&mut u[2], t, "À périmètre commun", variation.clone());
        });
        ui.label(format!(
            "{} mois complets sur {} mois renseignés. Les mois absents restent vides.",
            mois.iter().filter(|&&m| app.p.complet(m)).count(),
            mois.len()
        ));
        if let Some((m, x)) = ecarts.iter().max_by_key(|e| e.1) {
            ui.label(format!(
                "Variation mensuelle la plus élevée en {} ({})",
                m.mois_annee(),
                x.fr_signe()
            ));
        }
        let pts: Vec<_> = ecarts.iter().map(|(m, x)| (m.mois_court(), *x, Cents::ZERO)).collect();
        if !pts.is_empty() {
            charts::barres_variation(ui, t, &pts, 174.);
        }
    });
    ui.add_space(16.);
    carte_pleine(ui, t, |ui| {
        titre_carte(ui, t, "Mois par mois", "Patrimoine net et variation mensuelle");
        for m in mois {
            let delta = ecarts
                .iter()
                .find(|(x, _)| *x == m)
                .map(|(_, x)| x.fr_signe())
                .unwrap_or("—".into());
            let texte = format!(
                "{}{}     ·     {}",
                m.mois_annee(),
                if app.p.complet(m) { "" } else { " · partiel" },
                net(m).fr_euros()
            );
            ligne(ui, t, &texte, delta.clone());
            resume.push(format!("{texte}     {delta}"));
            if let Some(note) = app.profil.evenements.get(&m.to_string()) {
                ui.label(note);
                resume.push(note.clone());
            }
        }
    });
    ui.add_space(10.);
    ui.horizontal(|ui| {
        if ui.button("Dossier…").clicked() {
            if let Some(p) = crate::mac::choisir(true) {
                app.session.chemin = p;
            }
        }
        ui.add(
            egui::TextEdit::singleline(&mut app.session.chemin)
                .desired_width(300.)
                .hint_text("Dossier local de destination"),
        );
        if ui.button("Exporter le bilan PDF").clicked() {
            match crate::mac::pdf(y, &resume.join("\n")) {
                Ok(bytes) => super::donnees::exporter(app, &format!("bilan-{y}.pdf"), &bytes),
                Err(e) => app.session.avis = e,
            }
        }
    });
    ui.label(&app.session.avis);
}
pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    let d = app.mois_reference();
    if app.page == Page::Profil {
        profil(app, ui, t, d);
        return;
    }
    if !app.p.complet(d) {
        ui.colored_label(
            t.alerte,
            "Données partielles · calculs sur les derniers soldes connus uniquement.",
        );
    }
    match app.page {
        Page::Analyse => analyse(app, ui, t, d),
        Page::Simulation => simulation(app, ui, t, d),
        Page::Objectifs => {
            objectifs(app, ui, t, d);
            reperes(app, ui, t, d);
        }
        Page::Bilan => bilan(app, ui, t, d),
        _ => (),
    }
}

#[test]
fn projection_flux_en_fin_de_mois_et_percentiles() {
    for taux in [-10., 0., 4., 12.] {
        let mut attendu = 25000.;
        for _ in 0..360 {
            attendu = attendu * (1.0_f64 + taux / 100.).powf(1. / 12.) + 350.;
        }
        assert!((trajectoire(25000., 350., taux, 360) - attendu).abs() < 0.005);
    }
    let p = Profil {
        horizon: 30,
        volatilite: 12.,
        epargne: 350.,
        ..Default::default()
    };
    let a = distribution(25000., &p, p.epargne);
    assert_eq!(a, distribution(25000., &p, p.epargne));
    assert!(a[0] < a[1] && a[1] < a[2] && a[2].is_finite());
}

#[test]
fn historique_partiel_et_premiere_valeur() {
    let mut p = Portefeuille::default();
    let a = Date::ymd(2024, 1, 31);
    let b = Date::ymd(2024, 2, 29);
    for id in 1..=4 {
        p.comptes.push(Compte::new(
            id,
            "Test",
            "",
            if id == 4 { Nature::Immobilier } else { Nature::Livret },
            a,
        ));
    }
    for (id, d, v) in [(1, a, 40), (1, b, 50), (2, b, 1000), (3, a, 100), (4, a, 600)] {
        p.enregistrer_releve(Releve::new(id, d, Cents(v), Cents::ZERO));
    }
    assert_eq!(dates(&p, b), vec![a, b]);
    assert!(!p.complet(a) && !p.complet(b));
    assert_eq!(ecart(&p, &p.comptes[1], a, b), None);
    assert_eq!(ecart(&p, &p.comptes[2], a, b), None);
    assert_eq!(ecart(&p, &p.comptes[3], a, b), Some(Cents::ZERO));
    assert_eq!(comparable(&p, &Profil::default(), a, b), Some(Cents(10)));
}

#[test]
fn plans_actifs_et_derogation() {
    let d = Date::ymd(2025, 5, 10);
    let mut p = Portefeuille::default();
    for (i, nature) in [
        Nature::Pea,
        Nature::AssuranceVie,
        Nature::Autre,
        Nature::Immobilier,
        Nature::Pea,
    ]
    .into_iter()
    .enumerate()
    {
        let mut c = Compte::new(i as u32 + 1, "Test", "", nature, d);
        c.versement_programme = Cents(1234);
        if i == 4 {
            c.clos_le = Some(d);
        }
        p.releves.push(Releve::new(c.id, d, Cents(10000), Cents::ZERO));
        p.comptes.push(c);
    }
    let somme = || plans(&p, d).map(|c| c.versement_programme).sum();
    let mut profil = Profil::default();
    assert_eq!(mensuel(&profil, somme()), 24.68);
    assert_eq!(financier(&p, d), Cents(20000));
    profil.epargne = 77.;
    assert_eq!(mensuel(&profil, somme()), 77.);
    profil.suivre_plans = Some(true);
    assert_eq!(mensuel(&profil, somme()), 24.68);
    profil.suivre_plans = Some(false);
    profil.epargne = 0.;
    assert_eq!(mensuel(&profil, somme()), 0.);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interets_et_epargne() {
        assert_eq!(trajectoire(1000., 100., 0., 24), 3400.);
        assert!((trajectoire(1000., 0., 10., 12) - 1100.).abs() < 0.001);
        let pr = Profil {
            volatilite: 0.,
            epargne: 100.,
            ..Default::default()
        };
        let v = distribution(250., &pr, pr.epargne);
        assert_eq!(v[0], v[2]);
        assert!((v[1] - trajectoire(250., 100., pr.rendement, pr.horizon * 12)).abs() < 0.001);
    }
    #[test]
    fn pret_mensuel() {
        let mut p = Pret {
            nom: "A".into(),
            capital: 12000.,
            duree: 12,
            taux: 0.,
            debut: Date::ymd(2025, 1, 1),
        };
        assert_eq!(p.restant(Date::ymd(2025, 7, 1)), 6000.);
        p.taux = 4.;
        assert!(p.restant(Date::ymd(2025, 7, 1)) > 6000.);
        assert_eq!(p.restant(Date::ymd(2026, 1, 1)), 0.);
        assert_eq!(p.restant(Date::ymd(2024, 11, 1)), 0.);
    }
    #[test]
    fn salaire_ajustable() {
        let mut pr = Profil {
            brut: 60000.,
            ratio: 75.,
            ..Default::default()
        };
        assert_eq!(pr.revenu(), 3750.);
        pr.net = 3600.;
        assert_eq!(pr.revenu(), 3600.);
    }
}
