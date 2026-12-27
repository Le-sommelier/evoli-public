//! Première feuille tabulaire. Pas de macros, de formules exécutées ni de fichiers extraits sur disque.
use evoli_core::*;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use xml::reader::XmlEvent;
const MAX: u64 = 12_000_000;
fn extraire(path: &Path, nom: &str) -> Result<Vec<u8>, String> {
    let mut enfant = Command::new("/usr/bin/unzip")
        .env_clear()
        .arg("-p")
        .arg(path)
        .arg(nom)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut bytes = vec![];
    let lecture = enfant.stdout.take().unwrap().take(MAX + 1).read_to_end(&mut bytes);
    if bytes.len() as u64 > MAX {
        let _ = enfant.kill();
    }
    let etat = enfant.wait().map_err(|e| e.to_string())?;
    if !etat.success() || lecture.is_err() || bytes.windows(9).any(|s| s == b"<!DOCTYPE") {
        return Err("Feuille Excel absente, trop grande ou non prise en charge.".into());
    }
    Ok(bytes)
}
fn chaines(data: &[u8]) -> Result<Vec<String>, String> {
    let mut v = vec![];
    let mut txt = String::new();
    let mut actif = false;
    for event in xml::EventReader::new(data) {
        match event.map_err(|e| e.to_string())? {
            XmlEvent::StartElement { name, .. } if name.local_name == "t" => actif = true,
            XmlEvent::Characters(s) if actif => txt += &s,
            XmlEvent::EndElement { name } if name.local_name == "t" => actif = false,
            XmlEvent::EndElement { name } if name.local_name == "si" => v.push(std::mem::take(&mut txt)),
            _ => (),
        }
    }
    Ok(v)
}
pub fn lire(path: &Path) -> Result<String, String> {
    if !path.is_absolute() {
        return Err("Chemin absolu requis.".into());
    }
    let sheet = extraire(path, "xl/worksheets/sheet1.xml")?;
    let strs = extraire(path, "xl/sharedStrings.xml")
        .and_then(|b| chaines(&b))
        .unwrap_or_default();
    decoder(&sheet, &strs, false)
}
fn decoder(sheet: &[u8], strs: &[String], cache: bool) -> Result<String, String> {
    let mut res = String::new();
    let mut row = vec![];
    let mut kind = String::new();
    let mut txt = String::new();
    let mut actif = false;
    for event in xml::EventReader::new(sheet) {
        match event.map_err(|e| e.to_string())? {
            XmlEvent::StartElement { name, attributes, .. } if name.local_name == "c" => {
                let attr = |k: &str| {
                    attributes
                        .iter()
                        .find(|a| a.name.local_name == k)
                        .map(|a| a.value.as_str())
                        .unwrap_or("")
                };
                let col = attr("r")
                    .bytes()
                    .take_while(u8::is_ascii_uppercase)
                    .take(4)
                    .fold(0usize, |x, b| x * 26 + (b - 64) as usize);
                if col > 64 {
                    return Err("Limitez la feuille à 64 colonnes.".into());
                }
                while row.len() + 1 < col {
                    row.push(String::new());
                }
                kind = attr("t").to_string();
                txt.clear();
            }
            XmlEvent::StartElement { name, .. } if matches!(name.local_name.as_str(), "v" | "t") => actif = true,
            XmlEvent::StartElement { name, .. } if !cache && name.local_name == "f" => {
                return Err("La feuille contient des formules. Collez les valeurs seules dans Evoli.".into())
            }
            XmlEvent::Characters(s) if actif => txt += &s,
            XmlEvent::EndElement { name } if matches!(name.local_name.as_str(), "v" | "t") => actif = false,
            XmlEvent::EndElement { name } if name.local_name == "c" => {
                if kind == "s" {
                    txt = strs
                        .get(txt.parse::<usize>().map_err(|_| "Cellule invalide")?)
                        .ok_or("Texte Excel introuvable")?
                        .clone();
                }
                if txt.contains(['\n', '\r', '\t']) || txt.len() > 4096 || row.len() >= 64 {
                    return Err("Cellule trop longue, multiligne ou hors plage.".into());
                }
                row.push(std::mem::take(&mut txt));
            }
            XmlEvent::EndElement { name } if name.local_name == "row" => {
                if !row.is_empty() {
                    res += &row.join("\t");
                    res.push('\n');
                    row.clear();
                }
                if res.len() > 5_000_000 {
                    return Err("Table trop volumineuse.".into());
                }
            }
            _ => (),
        }
    }
    Ok(res)
}
// Le conteneur ZIP est écrit sans compression, pour les cinq parties fixes du classeur.
fn zip(parties: &[(&str, &str)]) -> Vec<u8> {
    let mut out = vec![];
    let mut table = vec![];
    let u16le = |v: &mut Vec<u8>, n: usize| v.extend((n as u16).to_le_bytes());
    let u32le = |v: &mut Vec<u8>, n: usize| v.extend((n as u32).to_le_bytes());
    for (nom, xml) in parties {
        let offset = out.len();
        let mut commun = vec![];
        for x in [20, 0, 0, 0, 33] {
            u16le(&mut commun, x)
        }
        for x in [crc32fast::hash(xml.as_bytes()) as usize, xml.len(), xml.len()] {
            u32le(&mut commun, x)
        }
        u16le(&mut commun, nom.len());
        u16le(&mut commun, 0);
        out.extend(b"PK\x03\x04");
        out.extend(&commun);
        out.extend(nom.as_bytes());
        out.extend(xml.as_bytes());
        table.extend(b"PK\x01\x02");
        u16le(&mut table, 20);
        table.extend(&commun);
        table.extend([0; 10]);
        u32le(&mut table, offset);
        table.extend(nom.as_bytes());
    }
    let off = out.len();
    out.extend(&table);
    out.extend(b"PK\x05\x06");
    out.extend([0; 4]);
    for _ in 0..2 {
        u16le(&mut out, parties.len())
    }
    u32le(&mut out, table.len());
    u32le(&mut out, off);
    u16le(&mut out, 0);
    out
}
pub fn ecrire(p: &Portefeuille) -> Vec<u8> {
    let ns = "http://schemas.openxmlformats.org";
    let types = format!(
        r#"<Types xmlns="{ns}/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#
    );
    let rel = |type_: &str, dest: &str| {
        format!(
            r#"<Relationships xmlns="{ns}/package/2006/relationships"><Relationship Id="rId1" Type="{ns}/officeDocument/2006/relationships/{type_}" Target="{dest}"/></Relationships>"#
        )
    };
    let livre = format!(
        r#"<workbook xmlns="{ns}/spreadsheetml/2006/main" xmlns:r="{ns}/officeDocument/2006/relationships"><sheets><sheet name="Relevés" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let mut feuille = format!(
        r#"<worksheet xmlns="{ns}/spreadsheetml/2006/main"><cols><col min="1" max="5" width="20" customWidth="1"/></cols><sheetData>"#
    );
    let texte = |v: &str| format!(r#"<c t="inlineStr"><is><t>{v}</t></is></c>"#);
    let num = |x: Cents| format!("<c><v>{:.2}</v></c>", x.0 as f64 / 100.);
    feuille += "<row>";
    for h in ["Date", "Compte", "Solde", "Versement", "Origine"] {
        feuille += &texte(h)
    }
    feuille += "</row>";
    for r in &p.releves {
        feuille += "<row>";
        feuille += &texte(&r.date.to_string());
        feuille += &texte(&format!("#{}", r.compte));
        feuille += &num(r.valeur);
        if r.origine == Origine::Inconnue && r.verse.0 == 0 {
            feuille += "<c/>"
        } else {
            feuille += &num(r.verse)
        }
        feuille += &texte(match r.origine {
            Origine::Programme => "prévu",
            Origine::Inconnue => "inconnu",
            Origine::Confirme => "saisi",
            Origine::Reconstitue => "reconstitué",
            Origine::Deduit => "déduit",
        });
        feuille += "</row>";
    }
    feuille += "</sheetData></worksheet>";
    zip(&[
        ("[Content_Types].xml", &types),
        ("_rels/.rels", &rel("officeDocument", "xl/workbook.xml")),
        ("xl/workbook.xml", &livre),
        ("xl/_rels/workbook.xml.rels", &rel("worksheet", "worksheets/sheet1.xml")),
        ("xl/worksheets/sheet1.xml", &feuille),
    ])
}

pub type Tables = std::collections::BTreeMap<String, String>;
pub fn complet(path: &Path) -> Result<Tables, String> {
    if !path.is_absolute() || !path.metadata().is_ok_and(|m| m.is_file() && m.len() < 5_000_000) {
        return Err("Classeur absent ou trop grand.".into());
    }
    let mut liens = Tables::new();
    let mut noms = Vec::new();
    for (f, tag, a, b) in [
        ("xl/_rels/workbook.xml.rels", "Relationship", "Id", "Target"),
        ("xl/workbook.xml", "sheet", "name", "id"),
    ] {
        let data = extraire(path, f)?;
        for e in xml::EventReader::new(&data[..]) {
            if let XmlEvent::StartElement { name, attributes, .. } = e.map_err(|e| e.to_string())? {
                let attr = |k: &str| {
                    attributes
                        .iter()
                        .find(|x| x.name.local_name == k)
                        .map(|x| x.value.clone())
                        .unwrap_or_default()
                };
                if name.local_name == "workbookPr" && matches!(attr("date1904").as_str(), "1" | "true") {
                    return Err("Calendrier 1904 non pris en charge".into());
                }
                if name.local_name != tag {
                    continue;
                }
                if tag == "sheet" {
                    noms.push((attr(a), attr(b)))
                } else {
                    liens.insert(attr(a), attr(b));
                }
            }
        }
    }
    if noms.len() > 24 {
        return Err("Trop de feuilles".into());
    }
    let strs = extraire(path, "xl/sharedStrings.xml")
        .and_then(|b| chaines(&b))
        .unwrap_or_default();
    let mut tables = Tables::new();
    let mut taille = 0;
    for (nom, id) in noms {
        let rel = liens.get(&id).ok_or("Feuille non référencée")?;
        let cible = rel.strip_prefix("/xl/").unwrap_or(rel);
        if !cible
            .strip_prefix("worksheets/sheet")
            .and_then(|s| s.strip_suffix(".xml"))
            .is_some_and(|s| s.parse::<u32>().is_ok())
        {
            return Err("Référence de feuille invalide".into());
        }
        let content = extraire(path, &format!("xl/{cible}"))?;
        taille += content.len();
        if taille > 24_000_000 || tables.contains_key(&nom) {
            return Err("Classeur trop grand ou feuille en double".into());
        }
        let t = decoder(&content, &strs, !matches!(nom.as_str(), "Comptes" | "Relevés"))
            .map_err(|e| format!("{nom} · {e}"))?;
        tables.insert(nom, t);
    }
    Ok(tables)
}
