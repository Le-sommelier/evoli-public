//! Jetons de design d'Evoli : palette tirée de l'icône (fauve, brun, chocolat, crème), polices Avenir Next.
//!
//! Chaque écran lit ses couleurs dans
//! [`Tokens`], jamais de couleur en dur.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Theme, Visuals};
use evoli_core::Famille;

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub hero: Color32,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_border: Color32,
    pub field: Color32,
    pub field_border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub positif: Color32,
    pub negatif: Color32,
    pub alerte: Color32,
    pub alerte_soft: Color32,
    pub grille: Color32,
    pub nav_actif: Color32,
    pub dark: bool,
}

pub const LIGHT: Tokens = Tokens {
    hero: Color32::BLACK,
    bg: Color32::from_rgb(0xFA, 0xF3, 0xE8),
    sidebar: Color32::from_rgb(0xF3, 0xE6, 0xD2),
    card: Color32::from_rgb(0xFF, 0xFC, 0xF7),
    card_border: Color32::from_rgb(0xED, 0xDD, 0xC8),
    field: Color32::from_rgb(0xFB, 0xF5, 0xEC),
    field_border: Color32::from_rgb(0xE2, 0xCD, 0xB2),
    text: Color32::from_rgb(0x43, 0x2F, 0x23),
    text_dim: Color32::from_rgb(0x8A, 0x6C, 0x55),
    text_faint: Color32::from_rgb(0xB7, 0x9C, 0x82),
    accent: Color32::from_rgb(0xB8, 0x77, 0x3F),
    accent_soft: Color32::from_rgb(0xF7, 0xE5, 0xCE),
    positif: Color32::from_rgb(0x5E, 0x8C, 0x5F),
    negatif: Color32::from_rgb(0xC2, 0x5A, 0x4C),
    alerte: Color32::from_rgb(0xA6, 0x72, 0x4C),
    alerte_soft: Color32::from_rgb(0xF6, 0xE3, 0xCB),
    grille: Color32::from_rgb(0xF1, 0xE5, 0xD5),
    nav_actif: Color32::from_rgb(0xFF, 0xFC, 0xF7),
    dark: false,
};

pub const DARK: Tokens = Tokens {
    hero: Color32::BLACK,
    bg: Color32::from_rgb(0x1C, 0x15, 0x11),
    sidebar: Color32::from_rgb(0x23, 0x1A, 0x14),
    card: Color32::from_rgb(0x2A, 0x20, 0x1A),
    card_border: Color32::from_rgb(0x3A, 0x2C, 0x22),
    field: Color32::from_rgb(0x21, 0x19, 0x13),
    field_border: Color32::from_rgb(0x4A, 0x39, 0x2C),
    text: Color32::from_rgb(0xFA, 0xF1, 0xE2),
    text_dim: Color32::from_rgb(0xC8, 0xAE, 0x93),
    text_faint: Color32::from_rgb(0x8A, 0x72, 0x5E),
    accent: Color32::from_rgb(0xD7, 0x9E, 0x66),
    accent_soft: Color32::from_rgb(0x43, 0x30, 0x1F),
    positif: Color32::from_rgb(0x8D, 0xBB, 0x8A),
    negatif: Color32::from_rgb(0xE5, 0x8F, 0x7A),
    alerte: Color32::from_rgb(0xD7, 0x9E, 0x66),
    alerte_soft: Color32::from_rgb(0x3A, 0x2A, 0x1C),
    grille: Color32::from_rgb(0x33, 0x27, 0x1F),
    nav_actif: Color32::from_rgb(0x2F, 0x24, 0x1C),
    dark: true,
};

impl Tokens {
    pub fn of(ctx: &egui::Context) -> Tokens {
        match ctx.theme() {
            Theme::Dark => DARK,
            Theme::Light => LIGHT,
        }
    }

    /// Couleur d'une famille, cohérente dans tous les graphiques.
    pub fn famille(&self, f: Famille) -> Color32 {
        match f {
            Famille::Liquidites => teinte(0x79b5a6),
            Famille::AssuranceVie => teinte(0xd4b37e),
            Famille::Actions => teinte(0x819fc7),
            Famille::EpargneSalariale => teinte(0xb29ac9),
            Famille::Immobilier => {
                if self.dark {
                    teinte(0xc9b29f)
                } else {
                    teinte(0x876651)
                }
            }
            Famille::Creances => teinte(0xd78f85),
        }
    }
}

pub const RAYON_CARTE: u8 = 14;

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Charge Avenir Next depuis macOS (aucune police embarquée). Sans le fichier, on garde les
/// polices par défaut d'egui.
pub fn installer_polices(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let defaut = fonts.families[&FontFamily::Proportional].clone();
    let faces = [("regular", 7u32), ("medium", 5), ("bold", 2)];
    let avenir = std::fs::read("/System/Library/Fonts/Avenir Next.ttc").ok();
    for (nom, index) in faces {
        let mut liste: Vec<String> = Vec::new();
        if let Some(octets) = &avenir {
            let mut fd = FontData::from_owned(octets.clone());
            fd.index = index;
            let cle = format!("avenir-{nom}");
            fonts.font_data.insert(cle.clone(), Arc::new(fd));
            liste.push(cle);
        }
        liste.extend(defaut.iter().cloned());
        let famille = if nom == "regular" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(nom.into())
        };
        fonts.families.insert(famille, liste);
    }
    ctx.set_fonts(fonts);
}

fn visuals(t: &Tokens) -> Visuals {
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.bg;
    v.window_fill = t.card;
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.grille;
    v.override_text_color = Some(t.text);
    v.hyperlink_color = t.accent;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.text_cursor.stroke = Stroke::new(2.0, t.accent);
    let r = CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.card_border);
    v.widgets.inactive.bg_fill = t.field;
    v.widgets.inactive.weak_bg_fill = t.field;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, t.field_border);
    v.widgets.hovered.bg_fill = t.accent_soft;
    v.widgets.hovered.weak_bg_fill = t.accent_soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, t.accent);
    v.widgets.active.bg_fill = t.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.5, t.accent);
    v
}

pub fn appliquer(ctx: &egui::Context) {
    installer_polices(ctx);
    ctx.set_visuals_of(Theme::Light, visuals(&LIGHT));
    ctx.set_visuals_of(Theme::Dark, visuals(&DARK));
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(egui::TextStyle::Body, regular(14.0));
        s.text_styles.insert(egui::TextStyle::Button, medium(14.0));
        s.text_styles.insert(egui::TextStyle::Small, regular(12.0));
        s.text_styles.insert(egui::TextStyle::Heading, bold(24.0));
    });
}

/// Carte arrondie avec ombre douce.
pub fn carte(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.card)
        .stroke(Stroke::new(1.0, t.card_border))
        .corner_radius(CornerRadius::same(RAYON_CARTE))
        .inner_margin(egui::Margin::same(20))
        .shadow(egui::Shadow {
            offset: [0, 2],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(if t.dark { 60 } else { 14 }),
        })
}

pub const AMBIANCES: [&str; 4] = ["Evergreen", "Espresso", "Obsidian", "Midnight"];
pub fn teinte(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn palette(ctx: &egui::Context, n: usize) -> Tokens {
    let dark = ctx.theme() == Theme::Dark;
    let mut t = if dark { DARK } else { LIGHT };
    let (a, b, c, d, e, f, g, h, i) = match (n, dark) {
        (1, false) => (
            0xf8f4ee, 0xefe8dd, 0xfffcf8, 0x382921, 0x785f50, 0x99512e, 0xf4e4d7, 0xe5dace, 0x42281f,
        ),
        (1, true) => (
            0x1d1816, 0x241d19, 0x302620, 0xfff3e6, 0xcab5a5, 0xf4b583, 0x493227, 0x493b31, 0x502f20,
        ),
        (2, false) => (
            0xf3f5f8, 0xe9edf4, 0xffffff, 0x172137, 0x56637b, 0x2454d4, 0xe1eaff, 0xdce3ec, 0x172749,
        ),
        (2, true) => (
            0x101217, 0x141820, 0x1c212c, 0xf3f7ff, 0xa6b1c8, 0x80aaff, 0x263552, 0x303847, 0x142b55,
        ),
        (3, false) => (
            0xf6f5fd, 0xeceaf8, 0xffffff, 0x201e40, 0x676285, 0x6651c0, 0xebe6ff, 0xe2e0ee, 0x2d2559,
        ),
        (3, true) => (
            0x121128, 0x191833, 0x211f40, 0xf3efff, 0xb9b4d8, 0xc3acff, 0x38305f, 0x373458, 0x332b69,
        ),
        (_, true) => (
            0x101c1b, 0x152321, 0x1b2c29, 0xf3f7f1, 0xabc4bd, 0x81d8bc, 0x22463e, 0x30443f, 0x16483d,
        ),
        _ => (
            0xf4f6f2, 0xe9efe9, 0xffffff, 0x17342e, 0x506b63, 0x126650, 0xdaf1e6, 0xdde7e0, 0x103f36,
        ),
    };
    t.bg = teinte(a);
    t.sidebar = teinte(b);
    t.card = teinte(c);
    t.text = teinte(d);
    t.text_dim = teinte(e);
    t.text_faint = t.text_dim;
    t.accent = teinte(f);
    t.accent_soft = teinte(g);
    t.card_border = teinte(h);
    t.grille = t.card_border;
    t.field = t.bg;
    t.field_border = t.card_border;
    t.nav_actif = t.card;
    t.alerte_soft = if dark { teinte(0x44392a) } else { teinte(0xffefd7) };
    t.alerte = if dark { teinte(0xffcb88) } else { teinte(0x874818) };
    t.positif = if dark { teinte(0x7ddfb7) } else { teinte(0x117056) };
    t.negatif = if dark { teinte(0xff9f9e) } else { teinte(0xa63649) };
    t.hero = teinte(i);
    t
}
pub fn actualiser(ctx: &egui::Context, t: &Tokens) {
    ctx.set_visuals(visuals(t));
}
