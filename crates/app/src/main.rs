//! Evoli — suivi de patrimoine personnel.
//!
//! Données :
//! - `--data <dossier>` : base `patrimoine.db` dans ce dossier ;
//! - `--demo` : données fictives en mémoire, rien n'est enregistré ;
//! - sans option, l'app installée (release) utilise `~/Library/Application Support/Evoli/`. Une version de
//!   développement refuse de démarrer sans `--data` ou `--demo`, pour ne jamais toucher aux
//!   vraies données par accident.
//!
//! Autres options : `--page tableau|releve|comptes|immobilier|creances|reglages`,
//! `--theme clair|sombre`, `--screenshot fichier.png` (capture puis quitte),
//! `--editeur <id|nouveau>` (ouvre l'éditeur, pour les captures).

mod charts;
mod classeur;
mod evolutions;
mod fixtures;
mod mac;
mod profil;
mod screens;
mod theme;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{vec2, Align2, Color32, Rect, Sense, Shape};
use evoli_core::{CompteId, Date, Portefeuille};
use evoli_store::Store;

use theme::Tokens;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Tableau,
    Releve,
    Comptes,
    Immobilier,
    Creances,
    Analyse,
    Objectifs,
    Simulation,
    Bilan,
    Import,
    Profil,
    Reglages,
}

impl Page {
    const TOUTES: [Page; 11] = [
        Page::Tableau,
        Page::Releve,
        Page::Comptes,
        Page::Immobilier,
        Page::Creances,
        Page::Analyse,
        Page::Objectifs,
        Page::Simulation,
        Page::Bilan,
        Page::Import,
        Page::Profil,
    ];
    fn libelle(self) -> &'static str {
        match self {
            Page::Tableau => "Vue d’ensemble",
            Page::Releve => "Relevé du mois",
            Page::Comptes => "Comptes",
            Page::Immobilier => "Immobilier",
            Page::Creances => "Créances",
            Page::Analyse => "Évolution",
            Page::Objectifs => "Objectifs",
            Page::Simulation => "Simulations",
            Page::Bilan => "Bilans",
            Page::Import => "Données",
            Page::Profil => "Mon profil",
            Page::Reglages => "Réglages",
        }
    }
    fn depuis(s: &str) -> Option<Page> {
        Some(match s {
            "tableau" | "dashboard" => Page::Tableau,
            "releve" => Page::Releve,
            "comptes" => Page::Comptes,
            "immobilier" => Page::Immobilier,
            "creances" => Page::Creances,
            "analyse" => Page::Analyse,
            "objectifs" => Page::Objectifs,
            "simulation" => Page::Simulation,
            "bilan" => Page::Bilan,
            "import" => Page::Import,
            "profil" => Page::Profil,
            "reglages" => Page::Reglages,
            _ => return None,
        })
    }
}

struct Capture {
    chemin: PathBuf,
    images: u32,
    demandee: bool,
    fini: Arc<Mutex<Option<Result<(), String>>>>,
}

pub struct Evoli {
    profil: profil::Profil,
    session: profil::Session,
    pub p: Portefeuille,
    pub page: Page,
    pub aujourdhui: Date,
    brouillons: std::collections::BTreeMap<Date, screens::releve::Saisie>,
    pub saisie: Option<screens::releve::Saisie>,
    pub message: Option<(String, f64)>,
    capture: Option<Capture>,
    /// Icône source (carré recadré) et sa version réduite à l'échelle exacte de l'écran.
    portraits: std::collections::HashMap<evolutions::Compagnon, Option<egui::TextureHandle>>,
    resolution: u32,

    /// Polices et thème installés dans le contexte (sinon : au premier affichage).
    theme_pret: bool,
    /// Décalage de défilement imposé (captures d'écran).
    pub defilement: Option<f32>,
    store: Option<Store>,
    pub demo: bool,
    /// Problème d'ouverture ou d'enregistrement, affiché en permanence.
    pub erreur_stockage: Option<String>,
    pub editeur: Option<screens::editeur::Editeur>,
    /// Comptes masqués dans le graphique par compte.
    pub masques: std::collections::HashSet<CompteId>,
}

/// Côté du logo dans la barre latérale, en points.
const LOGO_PX: f32 = 54.0;

pub enum Source {
    Demo,
    Dossier(PathBuf),
}

impl Evoli {
    fn new(
        cc: &eframe::CreationContext<'_>,
        source: Source,
        capture: Option<PathBuf>,
        page: Page,
        theme_force: Option<egui::Theme>,
    ) -> Self {
        theme::appliquer(&cc.egui_ctx);
        if let Some(th) = theme_force {
            cc.egui_ctx.set_theme(th);
        }
        let mut app = Evoli::construire(source, page);
        app.theme_pret = true;
        if !app.demo
            && capture.is_none()
            && app.store.is_some()
            && app.p.comptes.is_empty()
            && !std::env::args().any(|a| a == "--data" || a == "--page")
        {
            if let Some(path) = std::env::current_exe()
                .ok()
                .and_then(|p| p.ancestors().nth(4).map(|d| d.join("Evoli.xlsx")))
                .filter(|p| p.is_file())
            {
                app.page = Page::Import;
                app.session.mode = 4;
                app.session.fichier_initial = Some(path);
            }
        }
        if !app.demo && app.profil.rappel > 0 {
            mac::notif(app.profil.rappel as i32, app.p.complet(app.mois_courant()));
        }
        app.capture = capture.map(|chemin| Capture {
            chemin,
            images: 0,
            demandee: false,
            fini: Default::default(),
        });
        app
    }

    /// État initial, sans contexte graphique (utilisé aussi par les tests d'interface).
    pub fn construire(source: Source, page: Page) -> Self {
        let (p, store, erreur_stockage, demo) = match source {
            Source::Demo => (fixtures::portefeuille(), None, None, true),
            Source::Dossier(dir) => {
                #[cfg(not(test))]
                let ouverture = Store::ouvrir_local(&dir, &horodatage());
                #[cfg(test)]
                let ouverture = Store::ouvrir_avec_cle(&dir, [8; 32], Some(&horodatage()));
                match ouverture.and_then(|s| s.charger().map(|p| (p, s))) {
                    Ok((p, s)) => (p, Some(s), None, false),
                    Err(e) => (
                        Portefeuille::default(),
                        None,
                        Some(format!("Sauvegarde ou ouverture impossible ({}) : {e}", dir.display())),
                        false,
                    ),
                }
            }
        };
        let mut profil = profil::Profil::default();
        let mut erreur_stockage = erreur_stockage;
        if let Some(st) = &store {
            match st.lire("profil") {
                Ok(Some(v)) => match serde_json::from_str(&v) {
                    Ok(x) => profil = x,
                    Err(_) => erreur_stockage = Some("Profil illisible. Vérifiez la sauvegarde.".into()),
                },
                Err(e) => erreur_stockage = Some(e.to_string()),
                _ => (),
            }
        }
        let (p, store) = if erreur_stockage.is_some() {
            (Portefeuille::default(), None)
        } else {
            (p, store)
        };
        if demo {
            profil.evolutions = true;
            profil.projet = 5000.;
            profil.supplement = 100.;
            profil.epargne = 600.;
            profil.depenses = 1600.;
            profil.brut = 36000.;
            profil.objectifs.push(("Capital financier".into(), 100000.));
        }
        Evoli {
            session: profil::Session {
                ferme: profil.verrou,
                jour: profil.rappel,
                ..Default::default()
            },
            profil,
            store,
            demo,
            erreur_stockage,
            editeur: None,
            masques: Default::default(),
            p,
            page,
            aujourdhui: aujourdhui(),
            brouillons: Default::default(),
            saisie: None,
            message: None,
            capture: None,
            portraits: Default::default(),
            resolution: 0,
            theme_pret: false,
            defilement: None,
        }
    }

    /// L'icône de l'app pour l'identité générale. Pour chaque rubrique, l'image personnelle si elle
    /// existe, sinon le compagnon vectoriel. Les captures n'utilisent jamais les images personnelles.
    fn portrait(&mut self, ui: &mut egui::Ui, t: &Tokens, c: evolutions::Compagnon) {
        let cote = (LOGO_PX * ui.ctx().pixels_per_point()).round().max(1.) as u32;
        if cote != self.resolution {
            self.portraits.clear();
            self.resolution = cote;
        }
        let principal = c == evolutions::Compagnon::Evoli;
        let capture = self.capture.is_some();
        let tex = self.portraits.entry(c).or_insert_with(|| {
            let source = if principal {
                let i = icone_de_l_app()?;
                let src = image::RgbaImage::from_raw(i.width, i.height, i.rgba)?;
                let m = i.width * 100 / 1024;
                image::imageops::crop_imm(&src, m, m, i.width - 2 * m, i.height - 2 * m).to_image()
            } else if capture {
                return None;
            } else {
                image::open(dossier_compagnons()?.join(c.fichier())).ok()?.into_rgba8()
            };
            // Les images qui ne sont pas carrées gardent leurs proportions.
            let (l, h) = source.dimensions();
            let grand = l.max(h);
            let mut carre = image::RgbaImage::new(grand, grand);
            image::imageops::overlay(&mut carre, &source, ((grand - l) / 2).into(), ((grand - h) / 2).into());
            let petit = image::imageops::resize(&carre, cote, cote, image::imageops::FilterType::Lanczos3);
            let img = egui::ColorImage::from_rgba_unmultiplied([cote as usize, cote as usize], petit.as_raw());
            Some(ui.ctx().load_texture(c.nom(), img, egui::TextureOptions::LINEAR))
        });
        let Some(tex) = tex else {
            c.portrait(ui, LOGO_PX, t);
            return;
        };
        let (r, rep) = ui.allocate_exact_size(vec2(LOGO_PX, LOGO_PX), Sense::hover());
        let mut zone = r;
        if !principal {
            ui.painter().rect_filled(r, 12., theme::teinte(0xfaf5ed));
            zone = r.shrink(2.);
        }
        ui.painter().image(
            tex.id(),
            zone,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        rep.on_hover_text(c.nom());
    }

    /// Enregistre le portefeuille (sauf en démo). En cas d'échec, l'erreur reste affichée.
    fn publier(&mut self, q: Portefeuille, cle: Option<&str>) -> bool {
        if !self.demo {
            let res = self
                .store
                .as_mut()
                .ok_or_else(|| evoli_store::Erreur("Base indisponible".into()))
                .and_then(|st| st.valider(&q, cle));
            if let Err(e) = res {
                self.message = None;
                self.erreur_stockage = Some(format!("Enregistrement impossible : {e}"));
                return false;
            }
            self.erreur_stockage = None;
        }
        self.p = q;
        self.saisie = None;
        self.session.remonter = 0;
        if !self.demo && self.profil.rappel > 0 {
            mac::notif(self.profil.rappel as i32, self.p.complet(self.mois_courant()));
        }
        true
    }
    pub fn enregistrer(&mut self) {
        if !self.publier(self.p.clone(), None) {
            if let Some(p) = self.store.as_ref().and_then(|s| s.charger().ok()) {
                self.p = p;
            }
        }
    }
    pub fn chemin_base(&self) -> Option<&std::path::Path> {
        self.store.as_ref().map(|s| s.chemin())
    }

    pub fn toast(&mut self, ctx: &egui::Context, texte: impl Into<String>) {
        if self.erreur_stockage.is_some() {
            return;
        }
        let fin = ctx.input(|i| i.time) + 3.0;
        self.message = Some((texte.into(), fin));
    }

    /// Fin du mois en cours.
    pub fn mois_courant(&self) -> Date {
        Date::fin_de_mois(self.aujourdhui.annee, self.aujourdhui.mois)
    }

    /// Fin du dernier mois saisi (référence du tableau de bord).
    pub fn mois_reference(&self) -> Date {
        let fin = self.mois_courant();
        self.p
            .reference(fin)
            .or_else(|| {
                self.p
                    .releves
                    .iter()
                    .filter(|r| r.date <= fin)
                    .map(|r| Date::fin_de_mois(r.date.annee, r.date.mois))
                    .max()
            })
            .unwrap_or(fin)
    }

    fn barre_laterale(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let c = if self.profil.evolutions {
                self.page.compagnon()
            } else {
                evolutions::Compagnon::Evoli
            };
            self.portrait(ui, t, c);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.label(egui::RichText::new("Evoli").font(theme::bold(22.)).color(t.text));
                if self.profil.evolutions && c != evolutions::Compagnon::Evoli {
                    ui.label(egui::RichText::new(c.nom()).font(theme::medium(13.)).color(t.accent));
                }
            });
        });
        ui.add_space(14.0);
        let manquants = self.p.releves_manquants(self.mois_courant()).len();
        for page in Page::TOUTES {
            if matches!(page, Page::Tableau | Page::Analyse | Page::Import) {
                ui.add_space(4.);
                screens::surtitre(
                    ui,
                    t,
                    match page {
                        Page::Tableau => "Patrimoine",
                        Page::Analyse => "Perspectives",
                        _ => "Préférences",
                    },
                );
            }
            self.entree_nav(ui, t, page, if page == Page::Releve { manquants } else { 0 });
            ui.add_space(2.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(8.0);
            if ui.small_button("Masquer  ·  Maj + Cmd + H").clicked() {
                self.session.masque = true;
            }
            if self.demo {
                egui::Frame::new()
                    .fill(t.alerte_soft)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Démo · données fictives")
                                .font(theme::medium(11.5))
                                .color(t.alerte),
                        );
                    });
                ui.add_space(10.0);
            }
            self.entree_nav(ui, t, Page::Reglages, 0);
        });
    }

    fn entree_nav(&mut self, ui: &mut egui::Ui, t: &Tokens, page: Page, pastille: usize) {
        {
            let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), Sense::click());
            let actif = self.page == page;
            if actif || rep.hovered() {
                ui.painter().rect_filled(
                    rect,
                    9.0,
                    if actif {
                        t.nav_actif
                    } else {
                        t.nav_actif.gamma_multiply(0.5)
                    },
                );
            }
            if actif {
                let barre = Rect::from_min_size(rect.min + vec2(0.0, 10.0), vec2(3.0, 18.0));
                ui.painter().rect_filled(barre, 2.0, t.accent);
            }
            let couleur = if actif { t.text } else { t.text_dim };
            let police = if actif {
                theme::medium(14.5)
            } else {
                theme::regular(14.5)
            };
            pictogramme(
                ui.painter(),
                page,
                rect.left_center() + vec2(23., 0.),
                if actif { t.accent } else { t.text_dim },
            );
            ui.painter().text(
                rect.left_center() + vec2(42.0, 0.0),
                Align2::LEFT_CENTER,
                page.libelle(),
                police,
                couleur,
            );
            if pastille > 0 {
                let c = rect.right_center() - vec2(20.0, 0.0);
                ui.painter().circle_filled(c, 10.0, t.accent);
                ui.painter().text(
                    c,
                    Align2::CENTER_CENTER,
                    pastille.to_string(),
                    theme::bold(11.5),
                    if t.dark { t.bg } else { Color32::WHITE },
                );
            }
            rep.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, page.libelle()));
            if rep.clicked() {
                self.page = page;
                self.session.bilan_mois = None;
                ui.ctx().request_repaint();
                self.session.avis.clear();
            }
        }
    }

    fn capturer(&mut self, ctx: &egui::Context) {
        let Some(c) = self.capture.as_mut() else { return };
        ctx.request_repaint();
        if let Some(res) = c.fini.lock().ok().and_then(|mut f| f.take()) {
            match res {
                Ok(()) => eprintln!("capture enregistrée : {}", c.chemin.display()),
                Err(e) => eprintln!("capture impossible : {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        c.images += 1;
        if c.images >= 30 && !c.demandee {
            c.demandee = true;
            let (chemin, fini, ctx2) = (c.chemin.clone(), c.fini.clone(), ctx.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                move |img| {
                    let res = enregistrer_png(&chemin, &img);
                    if let Ok(mut f) = fini.lock() {
                        *f = Some(res);
                    }
                    ctx2.request_repaint();
                },
            )));
        }
    }

    fn afficher_toast(&mut self, ctx: &egui::Context, t: &Tokens) {
        let Some((txt, fin)) = self.message.clone() else { return };
        if ctx.input(|i| i.time) > fin {
            self.message = None;
            return;
        }
        ctx.request_repaint();
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(116.0, -28.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(t.text)
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::symmetric(18, 10))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(txt).font(theme::medium(13.5)).color(t.bg));
                    });
            });
    }
}

impl eframe::App for Evoli {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.dessiner(ui);
    }
}

impl Evoli {
    /// Une image complète de l'interface.
    pub fn dessiner(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.theme_pret {
            // Les polices s'installent pour l'image suivante : on n'affiche rien d'ici là.
            theme::appliquer(&ctx);
            self.theme_pret = true;
            ctx.request_repaint();
            return;
        }
        if !self.demo && self.store.is_none() {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.heading("Ouverture interrompue");
                ui.label(self.erreur_stockage.as_deref().unwrap_or("Base indisponible"));
                ui.label("Aucune saisie possible. Vérifiez le dossier et les sauvegardes avant de relancer Evoli.");
            });
            return;
        }
        self.capturer(&ctx);
        let page_avant = self.page;
        let mut t = theme::palette(&ctx, self.profil.style.min(3));
        let style = if self.profil.evolutions {
            let c = self.page.compagnon();
            c.habiller(&mut t);
            4 + c as usize
        } else {
            self.profil.style.min(3)
        };
        if self.session.palette != Some((style, t.dark)) {
            theme::actualiser(&ctx, &t);
            self.session.palette = Some((style, t.dark));
        }
        if self.profil.verrou {
            let now = ctx.input(|i| i.time);
            if now - self.session.dernier >= 300. {
                self.session.ferme = true;
            }
            if self.session.ferme {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.add_space(190.);
                    ui.vertical_centered(|ui| {
                        self.portrait(ui, &t, evolutions::Compagnon::Evoli);
                        ui.heading("Evoli est verrouillé");
                        if !self.session.attente && ui.button("Déverrouiller avec macOS").clicked() {
                            mac::auth(true);
                            self.session.attente = true;
                        }
                        if self.session.attente {
                            match mac::auth(false) {
                                2 => {
                                    self.session.ferme = false;
                                    self.session.attente = false;
                                    self.session.dernier = now;
                                }
                                1 => {
                                    ui.label("Authentification en cours…");
                                }
                                _ => {
                                    self.session.attente = false;
                                }
                            }
                            ctx.request_repaint_after(std::time::Duration::from_millis(100));
                        }
                    });
                });
                return;
            }
            if ctx.input(|i| !i.events.is_empty()) {
                self.session.dernier = now;
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(5));
        }
        let ancien = matches!(
            self.page,
            Page::Profil | Page::Objectifs | Page::Simulation | Page::Import | Page::Analyse | Page::Reglages
        )
        .then(|| self.profil.clone());
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::H)) {
            self.session.masque = !self.session.masque;
        }
        if self.session.masque {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.add_space(200.);
                ui.vertical_centered(|ui| {
                    self.portrait(ui, &t, evolutions::Compagnon::Evoli);
                    ui.heading("Affichage masqué");
                    if ui.button("Afficher mes données   Maj + Cmd + H").clicked() {
                        self.session.masque = false;
                    }
                });
            });
            return;
        }
        egui::Panel::left("nav")
            .exact_size(232.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(t.sidebar).inner_margin(egui::Margin {
                left: 18,
                right: 14,
                top: 32,
                bottom: 16,
            }))
            .show(ui, |ui| self.barre_laterale(ui, &t));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(t.bg).inner_margin(egui::Margin {
                left: 32,
                right: 32,
                top: 28,
                bottom: 0,
            }))
            .show(ui, |ui| {
                if let Some(e) = self.erreur_stockage.clone() {
                    egui::Frame::new()
                        .fill(t.negatif.gamma_multiply(0.15))
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(egui::RichText::new(e).font(theme::medium(13.5)).color(t.negatif));
                        });
                    ui.add_space(12.0);
                }
                let mut zone = egui::ScrollArea::vertical()
                    .id_salt(self.page.libelle())
                    .auto_shrink([false, false]);
                if let Some(y) = if self.capture.is_some() {
                    self.defilement
                } else {
                    self.defilement.take()
                } {
                    zone = zone.vertical_scroll_offset(y);
                }
                zone.show(ui, |ui| {
                    if self.page == Page::Tableau && self.profil.evolutions {
                        if let Some((titre, detail, buts)) = self.session.bilan_mois.clone() {
                            screens::carte_pleine(ui, &t, |ui| {
                                ui.horizontal(|ui| {
                                    self.portrait(ui, &t, evolutions::Compagnon::Evoli);
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(titre).font(theme::bold(17.)).color(t.text));
                                        ui.label(detail);
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Fermer").clicked() {
                                            self.session.bilan_mois = None;
                                        }
                                    });
                                });
                                if !buts.is_empty() {
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        self.portrait(ui, &t, evolutions::Compagnon::Givrali);
                                        ui.vertical(|ui| {
                                            for but in buts {
                                                ui.label(
                                                    egui::RichText::new(format!("Objectif atteint · {but}"))
                                                        .color(t.accent)
                                                        .font(theme::medium(15.)),
                                                );
                                            }
                                        });
                                    });
                                }
                            });
                            ui.add_space(12.);
                        }
                    }
                    match self.page {
                        Page::Tableau => screens::tableau::show(self, ui, &t),
                        Page::Releve => screens::releve::show(self, ui, &t),
                        Page::Comptes => screens::comptes::show(self, ui, &t),
                        Page::Immobilier => screens::immobilier::show(self, ui, &t),
                        Page::Creances => screens::creances::show(self, ui, &t),
                        Page::Import => screens::donnees::show(self, ui, &t),
                        Page::Reglages => screens::reglages::show(self, ui, &t),
                        _ => screens::atelier::show(self, ui, &t),
                    }
                    ui.add_space(32.0);
                });
            });
        if self.editeur.is_some() {
            screens::editeur::show(self, &ctx, &t);
        }
        let deja_sauve = std::mem::take(&mut self.session.profil_sauve);
        if let Some(ancien) = ancien.filter(|v| !deja_sauve && *v != self.profil) {
            if let Some(st) = &mut self.store {
                if let Err(e) = st.ecrire("profil", &serde_json::to_string(&self.profil).unwrap()) {
                    self.erreur_stockage = Some(e.to_string());
                    self.profil = ancien;
                }
            }
        }
        if page_avant != self.page && self.profil.evolutions {
            ctx.request_discard("Synchroniser la palette et la page");
        }
        self.afficher_toast(&ctx, &t);
    }
}

fn enregistrer_png(chemin: &std::path::Path, img: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = img.size;
    let mut octets = Vec::with_capacity(w * h * 4);
    for px in &img.pixels {
        octets.extend_from_slice(&px.to_srgba_unmultiplied());
    }
    if let Some(dir) = chemin.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    image::save_buffer(chemin, &octets, w as u32, h as u32, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
}

fn secondes() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// « 2026-12-05_10-42-07 » (UTC), pour nommer les sauvegardes.
fn horodatage() -> String {
    let s = secondes();
    let j = s % 86_400;
    format!("{}_{:02}-{:02}-{:02}", aujourdhui(), j / 3600, j % 3600 / 60, j % 60)
}

/// Date du jour (UTC), sans dépendance calendaire (algorithme « civil from days »).
fn aujourdhui() -> Date {
    if let Ok(o) = std::process::Command::new("/bin/date").arg("+%F").output() {
        if let Some(d) = Date::parse_iso(&String::from_utf8_lossy(&o.stdout)) {
            return d;
        }
    }
    let secs = secondes();
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let jour = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mois = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let annee = (yoe + era * 400 + if mois <= 2 { 1 } else { 0 }) as i32;
    Date::ymd(annee, mois, jour)
}

/// Images personnelles : dans l'app construite, sinon `assets/perso` du dépôt en développement.
fn dossier_compagnons() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let parent = exe.parent()?;
    ["../Resources/compagnons", "../../assets/perso"]
        .into_iter()
        .map(|d| parent.join(d))
        .find(|d| d.is_dir())
}

/// Icône de la fenêtre et du Dock : `Contents/Resources/icone.png` quand l'app tourne depuis
/// le bundle, sinon le rendu de développement `target/icone/icone-1024.png`.
fn icone_de_l_app() -> Option<egui::IconData> {
    let exe = std::env::current_exe().ok()?;
    let candidats = [
        exe.parent()?.join("../Resources/icone.png"),
        exe.parent()?.join("../icone/icone-1024.png"),
    ];
    let octets = candidats.iter().find_map(|c| std::fs::read(c).ok())?;
    let img = image::load_from_memory(&octets).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let valeur = |nom: &str| {
        args.iter()
            .position(|a| a == nom)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let capture = valeur("--screenshot").map(PathBuf::from);
    let source = if cfg!(feature = "demo-only")
        || args.iter().any(|a| a == "--demo")
        || std::env::current_exe().ok().is_some_and(|p| p.ends_with("EvoliDemo"))
    {
        Source::Demo
    } else if let Some(d) = valeur("--data") {
        Source::Dossier(PathBuf::from(d))
    } else if cfg!(debug_assertions) {
        eprintln!("Version de développement : précisez --data <dossier> ou --demo (les vraies données ne sont jamais ouvertes par défaut).");
        std::process::exit(2);
    } else {
        match std::env::var_os("HOME") {
            Some(h) => Source::Dossier(PathBuf::from(h).join("Library/Application Support/Evoli")),
            None => {
                eprintln!("HOME introuvable : impossible de localiser ~/Library/Application Support/Evoli");
                std::process::exit(2);
            }
        }
    };
    let page = valeur("--page").and_then(|p| Page::depuis(&p)).unwrap_or(Page::Tableau);
    // Captures d'écran : ouvrir l'éditeur sur un compte (`--editeur 5`) ou un nouveau (`--editeur nouveau`).
    let editeur = valeur("--editeur");
    let theme_force = valeur("--theme").and_then(|t| match t.as_str() {
        "sombre" | "dark" => Some(egui::Theme::Dark),
        "clair" | "light" => Some(egui::Theme::Light),
        _ => None,
    });

    // `--taille 1320x1900` : fenêtre plus haute pour les captures.
    let taille = valeur("--taille")
        .and_then(|t| {
            t.split_once('x')
                .and_then(|(l, h)| Some([l.parse::<f32>().ok()?, h.parse::<f32>().ok()?]))
        })
        .unwrap_or([1320.0, 860.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Evoli")
        // Barre latérale sous les boutons de fenêtre, sans bande de titre (style macOS récent).
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_inner_size(taille)
        .with_min_inner_size([1080.0, 750.0]);
    if let Some(icone) = icone_de_l_app() {
        viewport = viewport.with_icon(icone);
    }
    if capture.is_some() {
        viewport = viewport.with_active(false);
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    if capture.is_some() {
        // Préférences propres à la capture, à côté de l'image : jamais celles de l'app réelle.
        options.persistence_path = capture.as_ref().map(|c| c.with_extension("prefs"));
    }
    #[cfg(target_os = "macos")]
    if capture.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native(
        "Evoli",
        options,
        Box::new(move |cc| {
            Ok({
                let mut app = Evoli::new(cc, source, capture, page, theme_force);
                if let Some(n) = valeur("--palette").and_then(|v| v.parse::<usize>().ok()) {
                    app.profil.evolutions = false;
                    app.profil.style = n.min(3);
                }
                app.defilement = valeur("--defiler").and_then(|v| v.parse().ok());
                if let Some(e) = editeur {
                    app.editeur = match e.parse::<CompteId>().ok().and_then(|id| app.p.compte(id)) {
                        Some(c) => Some(screens::editeur::Editeur::depuis(c, app.aujourdhui)),
                        None => Some(screens::editeur::Editeur::nouveau(
                            evoli_core::Nature::CompteCourant,
                            app.aujourdhui,
                        )),
                    };
                }
                Box::new(app)
            })
        }),
    )
}

#[cfg(test)]
mod tests_interface;

#[cfg(test)]
mod rendu;

fn pictogramme(p: &egui::Painter, page: Page, centre: egui::Pos2, c: Color32) {
    let st = egui::Stroke::new(1.45, c);
    let xy = |x: i8, y: i8| centre + vec2(x as f32, y as f32);
    let ligne = |pts: &[(i8, i8)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| xy(x, y)).collect(), st));
    };
    let cadre = |x, y, l, h| {
        p.rect_stroke(Rect::from_min_max(xy(x, y), xy(l, h)), 2., st, egui::StrokeKind::Middle);
    };
    let rond = |x, y, r| {
        p.circle_stroke(xy(x, y), r, st);
    };
    match page {
        Page::Tableau => {
            for x in [-7, 1] {
                for y in [-7, 1] {
                    cadre(x, y, x + 6, y + 6)
                }
            }
        }
        Page::Releve => {
            cadre(-7, -6, 7, 7);
            ligne(&[(-7, -2), (7, -2)]);
            for x in [-3, 3] {
                ligne(&[(x, -8), (x, -4)]);
            }
            ligne(&[(-3, 2), (-1, 4), (3, 0)]);
        }
        Page::Comptes => {
            cadre(-7, -5, 7, 6);
            ligne(&[(-7, -1), (7, -1)]);
            ligne(&[(-4, 3), (-1, 3)]);
        }
        Page::Immobilier => {
            ligne(&[(-8, 0), (0, -7), (8, 0)]);
            ligne(&[(-6, -1), (-6, 7), (-1, 7), (-1, 2), (2, 2), (2, 7), (6, 7), (6, -1)]);
        }
        Page::Creances => {
            ligne(&[(-7, -3), (7, -3), (3, -7)]);
            ligne(&[(7, 3), (-7, 3), (-3, 7)]);
        }
        Page::Analyse => {
            ligne(&[(-8, 5), (-3, 0), (0, 3), (7, -5)]);
            ligne(&[(2, -5), (7, -5), (7, 0)]);
        }
        Page::Objectifs => {
            rond(0, 0, 7.);
            rond(0, 0, 3.5);
            p.circle_filled(centre, 1., c);
        }
        Page::Simulation => {
            ligne(&[(-7, 6), (-2, 1), (3, -5), (7, -5)]);
            ligne(&[(-2, 1), (3, 5), (7, 5)]);
            rond(7, 5, 1.5);
            rond(7, -5, 1.5);
        }
        Page::Bilan => {
            for (x, h) in [(-5, 0), (0, -6), (5, -3)] {
                ligne(&[(x, 6), (x, h)]);
            }
        }
        Page::Import => {
            ligne(&[(-7, 2), (-7, 6), (7, 6), (7, 2)]);
            ligne(&[(0, -8), (0, 2)]);
            ligne(&[(-4, -2), (0, 2), (4, -2)]);
        }
        Page::Profil => {
            rond(0, -4, 3.);
            ligne(&[(-6, 7), (-6, 5), (-4, 2), (4, 2), (6, 5), (6, 7)]);
        }
        Page::Reglages => {
            for (y, x) in [(-5, -3), (0, 3), (5, -2)] {
                ligne(&[(-7, y), (x - 2, y)]);
                rond(x, y, 1.7);
                ligne(&[(x + 2, y), (7, y)]);
            }
        }
    }
}
