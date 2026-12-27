//! `cargo run -p evoli-icone -- <svg> <dossier de sortie>` : PNG 1024 + `Evoli.icns`.

use std::path::Path;

use resvg::{tiny_skia, usvg};

fn rendre(tree: &usvg::Tree, taille: u32, chemin: &Path) -> Result<(), String> {
    let mut pixmap = tiny_skia::Pixmap::new(taille, taille).ok_or("taille invalide")?;
    let echelle = taille as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(echelle, echelle),
        &mut pixmap.as_mut(),
    );
    pixmap.save_png(chemin).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let (svg, sortie) = match (args.get(1), args.get(2)) {
        (Some(s), Some(o)) => (Path::new(s), Path::new(o)),
        _ => return Err("usage : evoli-icone <icone.svg> <dossier>".into()),
    };
    let data = std::fs::read(svg).map_err(|e| e.to_string())?;

    // Les images référencées par le SVG sont cherchées à côté de lui.
    let options = usvg::Options {
        resources_dir: svg.parent().map(|p| p.to_path_buf()),
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(&data, &options).map_err(|e| e.to_string())?;
    let iconset = sortie.join("Evoli.iconset");
    std::fs::create_dir_all(&iconset).map_err(|e| e.to_string())?;
    for base in [16u32, 32, 128, 256, 512] {
        rendre(&tree, base, &iconset.join(format!("icon_{base}x{base}.png")))?;
        rendre(&tree, base * 2, &iconset.join(format!("icon_{base}x{base}@2x.png")))?;
    }
    rendre(&tree, 1024, &sortie.join("icone-1024.png"))?;
    // Conteneur ICNS à représentations PNG. Fonctionne également sans session graphique.
    let mut icns = b"icns\0\0\0\0".to_vec();
    for (tag, base, retina) in [
        ("icp4", 16, false),
        ("ic11", 16, true),
        ("icp5", 32, false),
        ("ic12", 32, true),
        ("ic07", 128, false),
        ("ic13", 128, true),
        ("ic08", 256, false),
        ("ic14", 256, true),
        ("ic09", 512, false),
        ("ic10", 512, true),
    ] {
        let suffixe = if retina { "@2x" } else { "" };
        let png = std::fs::read(iconset.join(format!("icon_{base}x{base}{suffixe}.png"))).map_err(|e| e.to_string())?;
        icns.extend_from_slice(tag.as_bytes());
        icns.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        icns.extend_from_slice(&png);
    }
    let longueur = (icns.len() as u32).to_be_bytes();
    icns[4..8].copy_from_slice(&longueur);
    std::fs::write(sortie.join("Evoli.icns"), icns).map_err(|e| e.to_string())?;
    eprintln!("icône générée dans {}", sortie.display());
    Ok(())
}
