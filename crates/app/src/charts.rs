//! Graphiques dessinés à la main (pas de dépendance de tracé) : courbe en aire, anneau, barres.

use egui::epaint::{PathShape, PathStroke};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui};
use evoli_core::Cents;

use crate::theme::{self, Tokens};

/// Graduation « ronde » pour un axe (1, 2, 2,5 ou 5 × 10^n).
fn pas_rond(etendue: f64, cibles: f64) -> f64 {
    let brut = (etendue / cibles).max(1.0);
    let p = 10f64.powf(brut.log10().floor());
    for m in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if m * p >= brut {
            return m * p;
        }
    }
    10.0 * p
}

fn k_euros(v: f64) -> String {
    if v.abs() >= 1_000_000.0 {
        format!("{:.1} M€", v / 1_000_000.0).replace('.', ",")
    } else if v.abs() >= 1_000.0 {
        format!("{:.0} k€", v / 1_000.0)
    } else {
        format!("{v:.0} €")
    }
}

/// Anneau de répartition.
pub fn anneau(ui: &mut Ui, t: &Tokens, parts: &[(Color32, f64)], diametre: f32, centre_haut: &str, centre_bas: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(diametre, diametre), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    let r_ext = diametre / 2.0 - 2.0;
    let r_int = r_ext * 0.72;
    let total: f64 = parts.iter().map(|(_, v)| v.max(0.0)).sum();
    if total <= 0.0 {
        return;
    }
    let ecart = 0.025f32;
    let mut a0 = -std::f32::consts::FRAC_PI_2;
    for &(col, v) in parts {
        if v <= 0.0 {
            continue;
        }
        let balayage = (v / total) as f32 * std::f32::consts::TAU;
        let (d, f) = (a0 + ecart / 2.0, a0 + balayage - ecart / 2.0);
        if f > d {
            // Arc tracé comme un trait épais : egui l'anticrénèle (un maillage brut ne l'est pas).
            let n = ((f - d) * 60.0).ceil().max(2.0) as usize;
            let r_mil = (r_ext + r_int) / 2.0;
            let points: Vec<Pos2> = (0..=n)
                .map(|k| {
                    let a = d + (f - d) * k as f32 / n as f32;
                    c + vec2(a.cos(), a.sin()) * r_mil
                })
                .collect();
            p.add(PathShape::line(points, PathStroke::new(r_ext - r_int, col)));
        }
        a0 += balayage;
    }
    p.text(
        c - vec2(0.0, 9.0),
        Align2::CENTER_CENTER,
        centre_haut,
        theme::bold(18.0),
        t.text,
    );
    p.text(
        c + vec2(0.0, 13.0),
        Align2::CENTER_CENTER,
        centre_bas,
        theme::regular(11.0),
        t.text_dim,
    );
}

/// Barres empilées épargne nouvelle / performance, une par mois.
pub fn barres_variation(ui: &mut Ui, t: &Tokens, mois: &[(String, Cents, Cents)], hauteur: f32) {
    let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), hauteur), Sense::hover());
    if mois.is_empty() {
        return;
    }
    let p = ui.painter_at(rect.expand(4.0));
    let zone = Rect::from_min_max(rect.min + vec2(52.0, 6.0), rect.max - vec2(4.0, 22.0));
    let e = |c: Cents| c.0 as f64 / 100.0;
    let mut hi: f64 = 0.0;
    let mut lo: f64 = 0.0;
    for &(_, ep, perf) in mois {
        let (pos, neg) = [e(ep), e(perf)]
            .iter()
            .fold((0.0, 0.0), |(a, b), &v| if v >= 0.0 { (a + v, b) } else { (a, b + v) });
        hi = hi.max(pos);
        lo = lo.min(neg);
    }
    let pas = pas_rond((hi - lo).max(1.0), 4.0);
    hi = (hi / pas).ceil() * pas;
    lo = (lo / pas).floor() * pas;
    let y = |v: f64| zone.bottom() - ((v - lo) / (hi - lo).max(0.001)) as f32 * zone.height();
    let mut g = lo;
    while g <= hi + 0.5 {
        let col = if g.abs() < 0.5 { t.text_faint } else { t.grille };
        p.line_segment(
            [pos2(zone.left(), y(g)), pos2(zone.right(), y(g))],
            Stroke::new(1.0, col),
        );
        p.text(
            pos2(zone.left() - 10.0, y(g)),
            Align2::RIGHT_CENTER,
            k_euros(g),
            theme::regular(11.0),
            t.text_faint,
        );
        g += pas;
    }
    let n = mois.len() as f32;
    let largeur = zone.width() / n;
    let barre = (largeur * 0.56).min(26.0);
    let couleur_perf = |v: f64| if v >= 0.0 { t.positif } else { t.negatif };
    let survol = rep
        .hover_pos()
        .filter(|h| zone.contains(*h))
        .map(|h| ((h.x - zone.left()) / largeur) as usize);
    for (i, (lbl, ep, perf)) in mois.iter().enumerate() {
        let cx = zone.left() + largeur * (i as f32 + 0.5);
        let (mut haut, mut bas) = (0.0, 0.0);
        for (v, col) in [(e(*ep), t.accent), (e(*perf), couleur_perf(e(*perf)))] {
            let (a, b) = if v >= 0.0 {
                let r = (haut, haut + v);
                haut += v;
                r
            } else {
                let r = (bas + v, bas);
                bas += v;
                r
            };
            let r = Rect::from_x_y_ranges(cx - barre / 2.0..=cx + barre / 2.0, y(b)..=y(a));
            let alpha = if survol.is_some_and(|s| s != i) { 0.45 } else { 1.0 };
            p.rect_filled(r, 3.0, col.gamma_multiply(alpha));
        }
        if i % 2 == (mois.len() - 1) % 2 {
            p.text(
                pos2(cx, zone.bottom() + 6.0),
                Align2::CENTER_TOP,
                lbl,
                theme::regular(11.0),
                t.text_faint,
            );
        }
    }
    if let Some(i) = survol.filter(|&i| i < mois.len()) {
        let (lbl, ep, _) = &mois[i];
        let txt = format!("{lbl}   variation {}", ep.fr_signe());
        let galley = p.layout_no_wrap(txt, theme::medium(12.0), t.text);
        let w = galley.size().x + 20.0;
        let cx = zone.left() + largeur * (i as f32 + 0.5);
        let bx = Rect::from_min_size(
            pos2((cx - w / 2.0).clamp(rect.left(), rect.right() - w), zone.top()),
            vec2(w, 26.0),
        );
        p.rect_filled(bx, 8.0, t.card);
        p.rect_stroke(bx, 8.0, Stroke::new(1.0, t.card_border), egui::StrokeKind::Inside);
        p.galley(bx.center() - galley.size() / 2.0, galley, t.text);
    }
}

/// Pastille de couleur (légendes).
pub fn pastille(ui: &mut Ui, col: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, col);
}

/// Une série du graphique multi-lignes : libellé, couleur, valeur par point (None = pas de donnée).
pub struct Serie {
    pub libelle: String,
    pub couleur: Color32,
    pub valeurs: Vec<Option<Cents>>,
}

/// Plusieurs courbes sur un même axe, avec survol listant les valeurs du mois.
/// Colonnes divergentes. Les soldes négatifs restent sous la ligne zéro.
pub fn colonnes(
    ui: &mut Ui,
    t: &Tokens,
    labels: &[String],
    series: &[Serie],
    hauteur: f32,
    complets: &[bool],
    notes: &[Vec<String>],
) {
    let n = labels.len();
    if n == 0 || series.is_empty() {
        ui.label("Aucune série visible.");
        return;
    }
    let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), hauteur), Sense::hover());
    if rect.width() < 110. {
        return;
    }
    let p = ui.painter_at(rect);
    let zone = Rect::from_min_max(rect.min + vec2(57., 12.), rect.max - vec2(19., 26.));
    let largeur = zone.width() / n as f32;
    let x = |i: usize| zone.left() + (i as f32 + 0.5) * largeur;
    let bornes: Vec<_> = (0..n).map(|i| pile(series, i)).collect();
    let haut = bornes.iter().map(|b| b.1 .0).max().unwrap_or(0) as f64 / 100.;
    let bas = bornes.iter().map(|b| b.0 .0).min().unwrap_or(0) as f64 / 100.;
    let pas = pas_rond(haut - bas, 4.);
    let lo = (bas / pas).floor() * pas;
    let hi = ((haut / pas).ceil() * pas).max(lo + pas);
    let y = |v: f64| zone.bottom() - ((v - lo) / (hi - lo)) as f32 * zone.height();
    let mut g = lo;
    while g <= hi + 0.01 {
        p.line_segment(
            [pos2(zone.left(), y(g)), pos2(zone.right(), y(g))],
            Stroke::new(1., if g == 0. { t.text_faint } else { t.grille }),
        );
        p.text(
            pos2(zone.left() - 8., y(g)),
            Align2::RIGHT_CENTER,
            k_euros(g),
            theme::regular(11.),
            t.text_dim,
        );
        g += pas;
    }
    let hover = rep
        .hover_pos()
        .filter(|h| zone.contains(*h))
        .map(|h| (((h.x - zone.left()) / largeur) as usize).min(n - 1));
    let mut actif = None;
    let stride = (64. / largeur).ceil().max(1.) as usize;
    let demi = (largeur * 0.37).min(48.);
    for (i, label) in labels.iter().enumerate() {
        let mut bases = [0i64; 2];
        for (k, s) in series.iter().enumerate() {
            let Some(v) = s.valeurs[i] else { continue };
            let base = &mut bases[usize::from(v.0 >= 0)];
            let a = y(*base as f64 / 100.);
            *base += v.0;
            let b = y(*base as f64 / 100.);
            if hover == Some(i) && rep.hover_pos().is_some_and(|h| h.y >= a.min(b) && h.y <= a.max(b)) {
                actif = Some(k);
            }
            let couleur = if hover == Some(i) || complets[i] {
                s.couleur
            } else {
                s.couleur.gamma_multiply(0.72)
            };
            p.rect_filled(
                Rect::from_two_pos(pos2(x(i) - demi, a), pos2(x(i) + demi, b)),
                0.,
                couleur,
            );
        }
        if (n - 1 - i).is_multiple_of(stride) {
            p.text(
                pos2(x(i).min(rect.right() - 25.), zone.bottom() + 7.),
                Align2::CENTER_TOP,
                label,
                theme::regular(11.),
                t.text_dim,
            );
        }
    }
    if let Some(i) = hover {
        egui::Tooltip::for_widget(&rep).at_pointer().show(|ui| {
            ui.set_min_width(295.);
            ui.strong(format!(
                "{} · {}",
                labels[i],
                if complets[i] { "À jour" } else { "Partiel" }
            ));
            if series.iter().all(|s| s.valeurs[i].is_none()) {
                ui.label("Aucune valeur connue");
                return;
            }
            ui.label(format!(
                "{}   {}",
                if series.len() == 1 {
                    series[0].libelle.as_str()
                } else {
                    "Total visible"
                },
                (bornes[i].0 + bornes[i].1).fr()
            ));
            if series.len() == 1 {
                ui.label(&notes[0][i]);
                return;
            }
            ui.separator();
            for (k, s) in series.iter().enumerate().rev() {
                if let Some(v) = s.valeurs[i] {
                    ui.horizontal(|ui| {
                        pastille(ui, s.couleur);
                        if actif == Some(k) {
                            ui.strong(&s.libelle);
                        } else {
                            ui.label(&s.libelle);
                        }
                        ui.small(&notes[k][i]);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(v.fr());
                        });
                    });
                }
            }
        });
    }
}
fn pile(series: &[Serie], i: usize) -> (Cents, Cents) {
    series
        .iter()
        .filter_map(|s| s.valeurs[i])
        .fold((Cents::ZERO, Cents::ZERO), |(a, b), v| {
            if v.0 < 0 {
                (a + v, b)
            } else {
                (a, b + v)
            }
        })
}

pub fn lignes(ui: &mut Ui, t: &Tokens, etiquettes: &[String], series: &[Serie], hauteur: f32) {
    let (rect, rep) = ui.allocate_exact_size(vec2(ui.available_width(), hauteur), Sense::hover());
    let n = etiquettes.len();
    if n < 2 || series.is_empty() {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Pas encore assez de mois à afficher",
            theme::regular(13.0),
            t.text_faint,
        );
        return;
    }
    let p = ui.painter_at(rect.expand(4.0));
    let zone = Rect::from_min_max(rect.min + vec2(52.0, 8.0), rect.max - vec2(22.0, 24.0));
    let e = |c: Cents| c.0 as f64 / 100.0;
    let hi = series
        .iter()
        .flat_map(|s| s.valeurs.iter().flatten())
        .map(|c| e(*c))
        .fold(0.0f64, f64::max)
        .max(100.0);
    let lo = series
        .iter()
        .flat_map(|s| s.valeurs.iter().flatten())
        .map(|c| e(*c))
        .fold(0.0f64, f64::min);
    let pas = pas_rond(hi - lo, 4.0);
    let (lo, hi) = ((lo / pas).floor() * pas, (hi / pas).ceil() * pas);
    let y = |v: f64| zone.bottom() - ((v - lo) / (hi - lo).max(0.001)) as f32 * zone.height();
    let x = |i: usize| zone.left() + i as f32 / (n - 1) as f32 * zone.width();
    let mut g = lo;
    while g <= hi + 0.5 {
        p.line_segment(
            [pos2(zone.left(), y(g)), pos2(zone.right(), y(g))],
            Stroke::new(1.0, t.grille),
        );
        p.text(
            pos2(zone.left() - 10.0, y(g)),
            Align2::RIGHT_CENTER,
            k_euros(g),
            theme::regular(11.0),
            t.text_faint,
        );
        g += pas;
    }
    let pas_lbl = (n / 6).max(1);
    for (i, lbl) in etiquettes.iter().enumerate() {
        let dernier = i == n - 1;
        if (i % pas_lbl == 0 && (dernier || n - 1 - i >= pas_lbl)) || dernier {
            p.text(
                pos2(x(i), zone.bottom() + 8.0),
                Align2::CENTER_TOP,
                lbl,
                theme::regular(11.0),
                t.text_faint,
            );
        }
    }
    for s in series {
        // Tracé par morceaux continus (une absence de valeur coupe la ligne).
        let mut morceau: Vec<Pos2> = Vec::new();
        for (i, v) in s.valeurs.iter().enumerate() {
            match v {
                Some(v) => morceau.push(pos2(x(i), y(e(*v)))),
                None => {
                    if morceau.len() > 1 {
                        p.add(PathShape::line(
                            std::mem::take(&mut morceau),
                            PathStroke::new(2.0, s.couleur),
                        ));
                    }
                    morceau.clear();
                }
            }
        }
        match morceau.len() {
            0 => {}
            1 => {
                p.circle_filled(morceau[0], 3.0, s.couleur);
            }
            _ => {
                p.add(PathShape::line(morceau, PathStroke::new(2.0, s.couleur)));
            }
        }
    }
    if let Some(h) = rep.hover_pos().filter(|h| zone.expand(8.0).contains(*h)) {
        let i = (((h.x - zone.left()) / zone.width()) * (n - 1) as f32)
            .round()
            .clamp(0.0, (n - 1) as f32) as usize;
        p.line_segment(
            [pos2(x(i), zone.top()), pos2(x(i), zone.bottom())],
            Stroke::new(1.0, t.text_faint),
        );
        let mut presentes: Vec<(&Serie, Cents)> = series.iter().filter_map(|s| s.valeurs[i].map(|v| (s, v))).collect();
        presentes.sort_by_key(|(_, v)| std::cmp::Reverse(*v));
        for (s, v) in &presentes {
            p.circle(pos2(x(i), y(e(*v))), 4.0, t.card, Stroke::new(2.0, s.couleur));
        }
        let lignes: Vec<_> = presentes.iter().take(14).collect();
        let hauteur_ligne = 19.0;
        let w = 250.0;
        let h_box = 30.0 + hauteur_ligne * lignes.len() as f32;
        let bx_x = if x(i) + 16.0 + w < rect.right() {
            x(i) + 16.0
        } else {
            x(i) - 16.0 - w
        };
        let bx = Rect::from_min_size(pos2(bx_x, zone.top()), vec2(w, h_box));
        p.rect_filled(bx, 10.0, t.card);
        p.rect_stroke(bx, 10.0, Stroke::new(1.0, t.card_border), egui::StrokeKind::Inside);
        p.text(
            bx.min + vec2(12.0, 10.0),
            Align2::LEFT_TOP,
            &etiquettes[i],
            theme::bold(12.5),
            t.text,
        );
        for (k, (s, v)) in lignes.iter().enumerate() {
            let yy = bx.top() + 36.0 + k as f32 * hauteur_ligne;
            p.circle_filled(pos2(bx.left() + 16.0, yy), 4.0, s.couleur);
            let nom: String = s.libelle.chars().take(22).collect();
            p.text(
                pos2(bx.left() + 26.0, yy),
                Align2::LEFT_CENTER,
                nom,
                theme::regular(12.0),
                t.text_dim,
            );
            p.text(
                pos2(bx.right() - 12.0, yy),
                Align2::RIGHT_CENTER,
                v.fr_euros(),
                theme::medium(12.0),
                t.text,
            );
        }
    }
}

#[test]
fn colonnes_signe_et_absence() {
    let s = [Some(75), Some(-30), None, Some(12)].map(|x| Serie {
        libelle: String::new(),
        couleur: Color32::WHITE,
        valeurs: vec![x.map(Cents)],
    });
    assert_eq!(pile(&s, 0), (Cents(-30), Cents(87)));
}

#[test]
fn survol_immediat_des_colonnes() {
    use egui_kittest::{kittest::Queryable, Harness};
    let mut h = Harness::builder().with_size(vec2(780., 490.)).build_ui(|ui| {
        let t = Tokens::of(ui.ctx());
        let s = ["Compte test", "Livret test"].map(|nom| Serie {
            libelle: nom.to_string(),
            couleur: t.accent,
            valeurs: vec![Some(Cents(12000))],
        });
        colonnes(
            ui,
            &t,
            &["Mai".into()],
            &s,
            300.,
            &[true],
            &[vec!["Report".into()], vec!["Détail".into()]],
        );
    });
    h.run_steps(2);
    h.event(egui::Event::PointerMoved(pos2(400., 160.)));
    h.run_steps(3);
    h.get_by_label("Compte test");
    h.get_by_label("Livret test");
    h.get_by_label("Détail");
}
