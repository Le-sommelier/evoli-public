//! Aperçus hors écran, sur données fictives. Rastérisation CPU simplifiée des triangles egui.
use crate::*;
use egui::*;
#[test]
#[ignore]
fn planches() {
    for variante in ["pages", "fin-mois"] {
        for page in [
            Page::Tableau,
            Page::Analyse,
            Page::Simulation,
            Page::Objectifs,
            Page::Releve,
            Page::Immobilier,
            Page::Comptes,
            Page::Creances,
            Page::Bilan,
            Page::Reglages,
            Page::Profil,
            Page::Import,
        ] {
            if variante == "fin-mois" && page != Page::Tableau {
                continue;
            }
            for dark in [false, true] {
                let n = if dark { "sombre" } else { "clair" };
                let ctx = Context::default();
                let mut app = Evoli::construire(Source::Demo, page);
                app.profil.evolutions = true;
                let titre = if variante == "fin-mois" {
                    let d = app.mois_reference();
                    let id = app
                        .p
                        .comptes
                        .iter()
                        .find(|c| c.nature.releve_mensuel() && app.p.valeur_au(c, d).is_some())
                        .unwrap()
                        .id;
                    let nouveau = d.fin_mois_suivant();
                    let anciens: Vec<_> = app
                        .p
                        .comptes
                        .iter()
                        .filter(|c| c.nature.releve_mensuel())
                        .filter_map(|c| Some((c.id, app.p.valeur_au(c, d)?)))
                        .collect();
                    let objectif = anciens.iter().map(|(_, v)| v.0).sum::<i64>() as f64 / 100. + 1000.;
                    app.profil.objectifs = vec![("Mon projet".into(), objectif)];
                    for (i, v) in anciens {
                        let solde = if i == id { v + evoli_core::Cents::euros(1200) } else { v };
                        app.p
                            .enregistrer_releve(evoli_core::Releve::new(i, nouveau, solde, evoli_core::Cents::ZERO));
                    }
                    app.session.bilan_mois = Some(screens::releve::resume(&app, nouveau));
                    assert_eq!(app.session.bilan_mois.as_ref().unwrap().2.len(), 1);
                    "FinMois".to_string()
                } else {
                    format!("{page:?}")
                };
                ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
                let (w, h) = (1320, 880);
                let mut textures = std::collections::HashMap::<TextureId, ColorImage>::new();
                for j in 0..5 {
                    let mut out = ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                            time: Some(j as f64),
                            ..Default::default()
                        },
                        |ui| app.dessiner(ui),
                    );
                    for (id, updates) in std::mem::take(&mut out.textures_delta.set) {
                        for d in updates {
                            let ImageData::Color(img) = d.image;
                            if let Some([x, y]) = d.pos {
                                let tex = textures.get_mut(&id).unwrap();
                                for yy in 0..img.height() {
                                    for xx in 0..img.width() {
                                        tex[(x + xx, y + yy)] = img[(xx, yy)];
                                    }
                                }
                            } else {
                                textures.insert(id, (*img).clone());
                            }
                        }
                    }
                    out.textures_delta.clear();
                    if j < 4 {
                        continue;
                    }
                    if std::env::var_os("EVOLI_VERIFY_ART").is_some() {
                        assert!(app
                            .portraits
                            .get(&evolutions::Compagnon::Evoli)
                            .is_some_and(Option::is_some));
                    }
                    let mut pixels = vec![0u8; w * h * 3];
                    for prim in ctx.tessellate(out.shapes, 1.) {
                        let clip = prim.clip_rect;
                        let egui::epaint::Primitive::Mesh(m) = prim.primitive else {
                            continue;
                        };
                        let tex = &textures[&m.texture_id];
                        for tri in m.indices.as_chunks::<3>().0 {
                            let [a, b, c] = [0, 1, 2].map(|i| m.vertices[tri[i] as usize]);
                            let cross = |a: Vec2, b: Vec2| a.x * b.y - b.x * a.y;
                            let u = b.pos - a.pos;
                            let v = c.pos - a.pos;
                            let det = cross(u, v);
                            if det.abs() < 0.00001 {
                                continue;
                            }
                            let r = Rect::from_two_pos(a.pos, b.pos)
                                .union(Rect::from_min_max(c.pos, c.pos))
                                .intersect(clip);
                            for y in r.top() as usize..(r.bottom().ceil() as usize).min(h) {
                                for x in r.left() as usize..(r.right().ceil() as usize).min(w) {
                                    let q = pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                                    let s = cross(q, v) / det;
                                    let t = cross(u, q) / det;
                                    let l = 1. - s - t;
                                    if s < 0. || t < 0. || l < 0. {
                                        continue;
                                    }
                                    let uv = a.uv.to_vec2() * l + b.uv.to_vec2() * s + c.uv.to_vec2() * t;
                                    let col = tex[(
                                        (uv.x * tex.width() as f32) as usize % tex.width(),
                                        (uv.y * tex.height() as f32) as usize % tex.height(),
                                    )];
                                    let k = |i: usize| {
                                        (a.color[i] as f32 * l + b.color[i] as f32 * s + c.color[i] as f32 * t)
                                            * col[i] as f32
                                            / 255.
                                    };
                                    let al = 1. - k(3) / 255.;
                                    for i in 0..3 {
                                        let p = &mut pixels[(y * w + x) * 3 + i];
                                        *p = (k(i) + *p as f32 * al) as u8;
                                    }
                                }
                            }
                        }
                    }
                    image::save_buffer(
                        format!("../../target/evoli-{titre}-{n}.png"),
                        &pixels,
                        w as u32,
                        h as u32,
                        image::ColorType::Rgb8,
                    )
                    .unwrap();
                }
            }
        }
    }
}
