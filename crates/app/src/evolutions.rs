//! Les neuf identités partagent les mêmes niveaux de contraste et la même hiérarchie.
use super::{theme::teinte, Page, Tokens};
use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Compagnon {
    Evoli,
    Voltali,
    Aquali,
    Phyllali,
    Pyroli,
    Noctali,
    Givrali,
    Mentali,
    Nymphali,
}
use Compagnon::*;
impl Page {
    pub fn compagnon(self) -> Compagnon {
        match self {
            Self::Tableau | Self::Profil | Self::Reglages => Evoli,
            Self::Releve | Self::Import => Voltali,
            Self::Comptes => Aquali,
            Self::Immobilier => Phyllali,
            Self::Creances => Pyroli,
            Self::Analyse => Noctali,
            Self::Objectifs => Givrali,
            Self::Simulation => Mentali,
            Self::Bilan => Nymphali,
        }
    }
}
fn melange(a: Color32, b: Color32, p: u32) -> Color32 {
    let c = |i: usize| ((a[i] as u32 * (100 - p) + b[i] as u32 * p + 50) / 100) as u8;
    Color32::from_rgb(c(0), c(1), c(2))
}
impl Compagnon {
    /// Image personnelle facultative, par exemple `mentali.png`.
    pub fn fichier(self) -> String {
        format!("{}.png", self.nom().to_lowercase().replace('é', "e"))
    }
    pub fn nom(self) -> &'static str {
        match self {
            Evoli => "Évoli",
            Voltali => "Voltali",
            Aquali => "Aquali",
            Phyllali => "Phyllali",
            Pyroli => "Pyroli",
            Noctali => "Noctali",
            Givrali => "Givrali",
            Mentali => "Mentali",
            Nymphali => "Nymphali",
        }
    }
    pub fn habiller(self, t: &mut Tokens) {
        // Papier, encre, accent sur fond clair, accent sur fond sombre.
        let (papier, encre, jour, nuit) = match self {
            Evoli => (0xecd9c4, 0x443630, 0x80563c, 0xdec0a2),
            Voltali => (0xf1e4bf, 0x423b2c, 0x775c23, 0xe2cc94),
            Aquali => (0xcbdfe9, 0x293d50, 0x386281, 0xa9cbde),
            Phyllali => (0xd8e4cd, 0x314335, 0x446848, 0xb7d2ab),
            Pyroli => (0xefd6ca, 0x4c3730, 0x924e39, 0xe8b5a0),
            Noctali => (0xd1d7e6, 0x2b3146, 0x505878, 0xdec898),
            Givrali => (0xcde7e8, 0x263e43, 0x316873, 0xaad7da),
            Mentali => (0xe1d6ed, 0x3e344f, 0x71548a, 0xd1bce4),
            Nymphali => (0xefd7e2, 0x483641, 0x884e69, 0xe5b7cd),
        };
        let papier = teinte(papier);
        let encre = teinte(encre);
        let blanc = Color32::WHITE;
        let noir = teinte(0x121418);
        let nuance = |j, n| {
            if t.dark {
                melange(noir, encre, n)
            } else {
                melange(blanc, papier, j)
            }
        };
        t.bg = nuance(24, 22);
        t.sidebar = nuance(47, 39);
        t.card = nuance(6, 61);
        t.card_border = if t.dark {
            melange(t.card, papier, 15)
        } else {
            melange(t.bg, encre, 12)
        };
        t.field = t.bg;
        t.grille = t.card_border;
        t.field_border = melange(t.card_border, if t.dark { papier } else { encre }, 10);
        t.text = if t.dark {
            melange(blanc, papier, 32)
        } else {
            melange(encre, noir, 24)
        };
        t.text_dim = melange(t.text, t.card, 26);
        t.text_faint = t.text_dim;
        t.accent = teinte(if t.dark { nuit } else { jour });
        t.accent_soft = melange(t.card, t.accent, if t.dark { 15 } else { 11 });
        t.nav_actif = t.card;
        t.hero = melange(encre, teinte(jour), 35);
        t.positif = teinte(if t.dark { 0xa6d5bd } else { 0x366950 });
        t.negatif = teinte(if t.dark { 0xe7b3b0 } else { 0x93494e });
    }
}

// Petits portraits vectoriels tracés à la résolution de l’écran.
impl Compagnon {
    pub fn portrait(self, ui: &mut egui::Ui, size: f32, t: &Tokens) {
        use egui::{vec2, Color32, Shape, Stroke};
        let (r, response) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
        response.on_hover_text(self.nom());
        let p = ui.painter();
        let k = size / 100.;
        let pt = |x: f32, y: f32| r.min + vec2(x, y) * k;
        let (fur, ear, ruff) = match self {
            Evoli => (0xc59061, 0x56372e, 0xffebce),
            Voltali => (0xeac364, 0x594942, 0xfffbef),
            Aquali => (0x83c1d2, 0xf4e6bb, 0xfff2d6),
            Phyllali => (0xf3dba7, 0x70aa81, 0xd4dda0),
            Pyroli => (0xe68c65, 0x6a4440, 0xffdf9f),
            Noctali => (0x3c4355, 0x303443, 0xf3d582),
            Givrali => (0xb4e3e7, 0x508598, 0x79bac6),
            Mentali => (0xd4b9e2, 0x80648d, 0xc7a3d8),
            Nymphali => (0xfff5df, 0x7d9eca, 0xe89bb5),
        };
        let (fur, ear, ruff) = (teinte(fur), teinte(ear), teinte(ruff));
        let ink = teinte(0x413744);
        let line = Stroke::new(1.55 * k, ink);
        p.rect_filled(
            r,
            size * 0.23,
            melange(teinte(0xfffaf2), if t.dark { fur } else { t.sidebar }, 18),
        );
        let poly = |v: &[(i32, i32)], col: Color32, border: bool| {
            p.add(Shape::convex_polygon(
                {
                    let mut pts: Vec<_> = v.iter().map(|&(x, y)| pt(x as f32, y as f32)).collect();
                    // Les sommets sont adoucis avant la tessellation des petites icônes.
                    for _ in 0..2 {
                        let a = if v.len() > 6 { 0.25 } else { 0.085 };
                        pts = pts
                            .iter()
                            .zip(pts.iter().cycle().skip(1))
                            .flat_map(|(&p, &q)| [p.lerp(q, a), p.lerp(q, 1. - a)])
                            .collect();
                    }
                    pts
                },
                col,
                if border { line } else { Stroke::NONE },
            ));
        };
        let disc = |x, y, d, c| {
            p.circle_filled(pt(x, y), d * k, c);
        };
        for side in [-1, 1] {
            let mirror = |x: i32| 50 + side * (x - 50);
            let part =
                |v: &[(i32, i32)], col, b| poly(&v.iter().map(|&(x, y)| (mirror(x), y)).collect::<Vec<_>>(), col, b);
            let x = |a| mirror(a) as f32;
            part(
                &[(50, 64), (84, 66), (74, 81), (50, 92)],
                if self == Noctali { fur } else { ruff },
                true,
            );
            match self {
                Aquali => {
                    part(&[(61, 38), (91, 17), (86, 38), (92, 52), (72, 57)], ear, true);
                    part(&[(67, 44), (87, 26), (76, 46)], teinte(0xd0b88e), false);
                }
                Phyllali => {
                    part(&[(60, 43), (66, 23), (87, 6), (90, 27), (83, 42), (72, 50)], ear, true);
                    part(&[(68, 45), (86, 15), (76, 42)], teinte(0x43836b), false);
                }
                _ => {
                    let outer = if self == Nymphali { ruff } else { fur };
                    part(&[(56, 38), (68, 20), (90, 7), (88, 29), (76, 50)], outer, true);
                    part(&[(62, 38), (73, 24), (85, 15), (82, 31), (73, 44)], ear, false);
                    if self == Noctali {
                        part(&[(69, 20), (77, 15), (88, 24), (86, 32)], ruff, false);
                    }
                    if self == Givrali {
                        part(&[(72, 17), (90, 7), (88, 25)], ear, false);
                    }
                }
            }
            if matches!(self, Voltali | Mentali | Pyroli) {
                part(&[(69, 49), (93, 43), (73, 66)], fur, true);
            }
            if self == Voltali {
                part(&[(70, 56), (92, 62), (68, 73)], fur, true);
            }
            if self == Givrali {
                part(&[(68, 42), (80, 43), (88, 81), (77, 89), (69, 68)], ear, true);
            }
            if self == Nymphali {
                disc(x(73), 39., 9., ruff);
                disc(x(73), 39., 5., teinte(0xffedf0));
            }
        }
        poly(
            &[
                (24, 47),
                (37, 35),
                (63, 35),
                (76, 47),
                (80, 64),
                (69, 75),
                (50, 81),
                (31, 75),
                (20, 64),
            ],
            fur,
            true,
        );
        match self {
            Noctali => {
                disc(50., 46., 9., ruff);
                disc(50., 46., 5., fur);
            }
            Mentali => {
                disc(50., 46., 6., ink);
                disc(50., 46., 4.7, teinte(0xc35878));
                disc(49., 44., 1.7, Color32::WHITE);
            }
            Givrali => {
                poly(&[(23, 46), (36, 31), (64, 31), (77, 46), (50, 55)], ruff, true);
                poly(&[(39, 35), (50, 28), (61, 35), (50, 49)], ear, false);
            }
            Aquali => poly(&[(37, 36), (50, 12), (62, 36)], teinte(0x416481), true),
            Phyllali => poly(&[(43, 39), (45, 24), (62, 15), (55, 34)], ear, true),
            Pyroli => {
                disc(50., 33., 13., ruff);
                poly(&[(39, 33), (42, 11), (60, 29)], ruff, false);
            }
            Voltali => poly(&[(37, 37), (50, 19), (58, 38)], fur, false),
            Nymphali => {
                disc(31., 38., 8., ruff);
                disc(22., 31., 7., ruff);
                disc(27., 35., 4., Color32::WHITE);
            }
            _ => {}
        }
        for x in [36., 64.] {
            let iris = match self {
                Noctali => teinte(0xd77969),
                Nymphali | Givrali => teinte(0x4c87a9),
                Mentali => teinte(0x69527d),
                _ => teinte(0x674a40),
            };
            p.add(Shape::ellipse_filled(pt(x, 59.), vec2(5.2, 8.) * k, teinte(0x252031)));
            disc(x, 62., 3.5, iris);
            disc(x - 1., 55.5, 2.1, Color32::WHITE);
        }
        let nose = if self == Noctali { teinte(0xe5d6c6) } else { ink };
        poly(&[(47, 65), (53, 65), (50, 68)], nose, false);
        p.add(Shape::line(
            vec![pt(44., 70.), pt(47., 71.), pt(50., 69.), pt(53., 71.), pt(56., 70.)],
            Stroke::new(1.65 * k, nose),
        ));
    }
}

#[test]
fn contraste_et_couleurs_stables() {
    fn luminance(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    for base in [crate::theme::LIGHT, crate::theme::DARK] {
        let mut noms = std::collections::HashSet::new();
        for page in Page::TOUTES {
            let mut t = base;
            page.compagnon().habiller(&mut t);
            noms.insert(page.compagnon().nom());
            for fond in [t.card, t.bg, t.sidebar] {
                for fg in [t.text, t.text_dim, t.accent] {
                    let (a, b) = (luminance(fond), luminance(fg));
                    assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5, "{page:?} {fg:?} {fond:?}");
                }
            }
            assert_eq!(
                t.famille(evoli_core::Famille::Immobilier),
                base.famille(evoli_core::Famille::Immobilier)
            );
        }
        assert_eq!(noms.len(), 9);
    }
}
