pub mod atelier;
pub mod donnees;
// Écrans d'Evoli et briques communes (titres, cartes, rangées).

pub mod comptes;
pub mod creances;
pub mod editeur;
pub mod immobilier;
pub mod par_compte;
pub mod reglages;
pub mod releve;
pub mod tableau;

use egui::{vec2, Align2, Color32, Rect, Response, RichText, Sense, Stroke, Ui};

use crate::theme::{self, Tokens};

/// Titre d'écran avec sous-titre, et un emplacement à droite.
pub fn entete(ui: &mut Ui, t: &Tokens, titre: &str, sous_titre: &str, droite: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(titre).font(theme::bold(28.0)).color(t.text));
            ui.add_space(-2.0);
            ui.label(RichText::new(sous_titre).font(theme::regular(14.0)).color(t.text_dim));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), droite);
    });
    ui.add_space(18.0);
}

/// Petit titre de carte en capitales espacées.
pub fn surtitre(ui: &mut Ui, t: &Tokens, s: &str) {
    ui.label(
        RichText::new(s.to_uppercase())
            .font(theme::medium(11.5))
            .color(t.text_dim)
            .extra_letter_spacing(0.8),
    );
}

pub fn titre_carte(ui: &mut Ui, t: &Tokens, titre: &str, sous: &str) {
    ui.label(RichText::new(titre).font(theme::bold(17.0)).color(t.text));
    if !sous.is_empty() {
        ui.add_space(-4.0);
        ui.label(RichText::new(sous).font(theme::regular(12.5)).color(t.text_dim));
    }
}

/// Bouton plein couleur caramel.
pub fn bouton_principal(ui: &mut Ui, t: &Tokens, texte: &str, actif: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(
        texte.to_owned(),
        theme::bold(14.0),
        if t.dark { t.bg } else { Color32::WHITE },
    );
    let taille = galley.size() + vec2(36.0, 18.0);
    let sens = if actif { Sense::click() } else { Sense::hover() };
    let (rect, rep) = ui.allocate_exact_size(taille, sens);
    let fond = if !actif {
        t.text_faint
    } else if rep.hovered() {
        t.accent.gamma_multiply(0.88)
    } else {
        t.accent
    };
    ui.painter().rect_filled(rect, 10.0, fond);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    rep.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, actif, texte));
    if actif {
        rep.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        rep
    }
}

/// Bouton discret (contour).
pub fn bouton_secondaire(ui: &mut Ui, t: &Tokens, texte: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(texte.to_owned(), theme::medium(13.5), t.text);
    let taille = galley.size() + vec2(28.0, 14.0);
    let (rect, rep) = ui.allocate_exact_size(taille, Sense::click());
    let fond = if rep.hovered() { t.accent_soft } else { t.card };
    ui.painter().rect_filled(rect, 9.0, fond);
    ui.painter()
        .rect_stroke(rect, 9.0, Stroke::new(1.0, t.field_border), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, t.text);
    rep.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, texte));
    rep.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Pastille de texte colorée (« +1 200 € ce mois »).
pub fn puce(ui: &mut Ui, texte: &str, fond: Color32, encre: Color32) {
    egui::Frame::new()
        .fill(fond)
        .corner_radius(20.0)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(texte).font(theme::medium(12.5)).color(encre));
        });
}

/// Deux cartes côte à côte, de même hauteur minimale.
pub fn deux_cartes(
    ui: &mut Ui,
    t: &Tokens,
    ratio: f32,
    hauteur: f32,
    gauche: impl FnOnce(&mut Ui),
    droite: impl FnOnce(&mut Ui),
) {
    let ecart = 20.0;
    let total = ui.available_width();
    let w1 = ((total - ecart) * ratio).floor();
    let w2 = total - ecart - w1;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = ecart;
        carte_largeur(ui, t, w1, hauteur, gauche);
        carte_largeur(ui, t, w2, hauteur, droite);
    });
}

pub fn carte_largeur(ui: &mut Ui, t: &Tokens, largeur: f32, hauteur: f32, contenu: impl FnOnce(&mut Ui)) {
    theme::carte(t).show(ui, |ui| {
        ui.set_width(largeur - 42.0);
        ui.set_min_height((hauteur - 42.0).max(0.0));
        ui.vertical(contenu);
    });
}

pub fn carte_pleine(ui: &mut Ui, t: &Tokens, contenu: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    carte_largeur(ui, t, w, 0.0, contenu);
}

/// Texte peint dans une colonne d'une rangée.
pub fn cellule(ui: &Ui, rect: Rect, x: f32, align: Align2, texte: &str, police: egui::FontId, couleur: Color32) {
    let pos = egui::pos2(rect.left() + x, rect.center().y);
    ui.painter().text(pos, align, texte, police, couleur);
}

/// Ligne de séparation fine.
pub fn filet(ui: &mut Ui, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, t.grille);
}
