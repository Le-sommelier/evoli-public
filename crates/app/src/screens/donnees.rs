//! Formats simples, réutilisables et locaux. Aucun accès réseau.
#[path = "complet.rs"]
mod complet;
use super::*;
use crate::{
    profil::{ident, Position},
    Evoli,
};
use evoli_core::*;
use std::collections::BTreeSet;

fn montant(s: &str) -> Result<Cents, String> {
    Cents::parse_fr(s)
        .filter(|v| v.0.unsigned_abs() <= 100_000_000_000_000)
        .ok_or_else(|| format!("Montant invalide : « {s} »"))
}
fn date(s: &str) -> Result<Date, String> {
    // Calendrier Excel 1900, après le 29 février fictif.
    if let Ok(n) = s.parse::<u32>() {
        if (61..=109574).contains(&n) {
            let mut days = n - 61;
            let (mut y, mut m) = (1900, 3);
            loop {
                let len = Date::fin_de_mois(y, m).jour;
                if days < len {
                    return Ok(Date::ymd(y, m, days + 1));
                }
                days -= len;
                m += 1;
                if m == 13 {
                    y += 1;
                    m = 1;
                }
            }
        }
    }
    Date::parse_fr(s)
        .filter(|d| (1900..=2200).contains(&d.annee))
        .ok_or_else(|| format!("Date invalide : « {s} »"))
}
fn compte<'a>(p: &'a Portefeuille, nom: &str) -> Result<&'a Compte, String> {
    let mut choix = p
        .comptes
        .iter()
        .filter(|c| c.nom.to_lowercase() == nom.to_lowercase() || format!("#{}", c.id) == nom);
    match (choix.next(), choix.next()) {
        (Some(c), None) => Ok(c),
        _ => Err(format!(
            "Compte inconnu ou ambigu : « {nom} ». Créez-le ou utilisez son numéro #id."
        )),
    }
}
fn lignes(s: &str) -> impl Iterator<Item = (usize, Vec<&str>)> {
    s.trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            let sep = if l.contains('\t') { '\t' } else { ';' };
            (
                i + 1,
                l.split(sep).map(|v| v.trim().trim_matches('"')).collect::<Vec<_>>(),
            )
        })
        .filter(|(_, v)| !v[0].eq_ignore_ascii_case("date"))
}
fn normaliser(s: &str, c: [usize; 4], entete: bool) -> Result<String, String> {
    if c == [1, 2, 3, 4] && !entete {
        return Ok(s.to_owned());
    }
    if c[..3].contains(&0)
        || c.iter().filter(|&&i| i > 0).collect::<BTreeSet<_>>().len() != c.iter().filter(|&&i| i > 0).count()
    {
        return Err("Choisissez des colonnes distinctes.".into());
    }
    let mut resultat = String::new();
    for (i, l) in s.lines().enumerate().skip(entete as usize) {
        if l.trim().is_empty() {
            continue;
        }
        let parts: Vec<_> = l.split(if l.contains('\t') { '\t' } else { ';' }).collect();
        let mut ligne = vec![];
        for (k, &j) in c.iter().enumerate() {
            if j == 0 {
                continue;
            }
            if k == 3 && j == 4 && parts.len() == 3 {
                continue;
            }
            ligne.push(
                *parts
                    .get(j - 1)
                    .ok_or_else(|| format!("Ligne {} : colonne {j} absente.", i + 1))?,
            );
        }
        if c == [1, 2, 3, 4] && parts.len() == 5 {
            ligne.push(parts[4]);
        }
        resultat += &ligne.join("\t");
        resultat.push('\n');
    }
    Ok(resultat)
}
fn preparer(p: &Portefeuille, s: &str, regles: &str, fin: Date) -> Result<(Portefeuille, usize, usize), String> {
    let mut q = p.clone();
    let mut periodes = vec![];
    for (i, v) in lignes(regles) {
        if v.len() != 4 {
            return Err(format!("Règle {i} : quatre colonnes attendues."));
        }
        let (a, b, c, x) = (date(v[0])?, date(v[1])?, compte(p, v[2])?, montant(v[3])?);
        if a > b || periodes.iter().any(|&(de, au, id, _)| id == c.id && a <= au && b >= de) {
            return Err(format!("Règle {i} : période inversée ou chevauchement."));
        }
        periodes.push((a, b, c.id, x));
    }
    let mut doublons = 0;
    let mut nouveaux = vec![];
    for (i, v) in lignes(s) {
        if v.len() == 5 && !matches!(v[4], "prévu" | "saisi" | "inconnu" | "reconstitué" | "déduit" | "") {
            return Err(format!("Ligne {i} : origine du versement inconnue."));
        }
        if !(3..=5).contains(&v.len()) {
            return Err(format!("Ligne {i} : de trois à cinq colonnes attendues."));
        }
        let d = date(v[0])?;
        let c = compte(p, v[1])?;
        if d > fin || !c.est_ouvert_au(d) {
            return Err(format!(
                "Ligne {i} : vérifiez la date et la période d’ouverture de « {} ».",
                c.nom
            ));
        }
        let mut r = Releve::new(c.id, d, montant(v[2])?, Cents::ZERO);
        if let Some(x) = v.get(3).filter(|s| !s.is_empty()) {
            r.verse = montant(x)?;
            r.origine = if v.get(4) == Some(&"reconstitué") {
                Origine::Reconstitue
            } else if v.get(4) == Some(&"déduit") {
                Origine::Deduit
            } else if v.get(4) == Some(&"prévu") {
                Origine::Programme
            } else if v.get(4) == Some(&"inconnu") {
                Origine::Inconnue
            } else {
                Origine::Confirme
            };
        }
        nouveaux.push((i, r));
    }
    nouveaux.sort_by_key(|(_, r)| r.date);
    let mut ajouts = 0;
    let mut index: std::collections::BTreeMap<_, _> = q
        .releves
        .iter()
        .enumerate()
        .map(|(i, r)| ((r.compte, r.date), i))
        .collect();
    for (i, mut r) in nouveaux {
        if r.origine == Origine::Inconnue && r.verse.0 == 0 {
            if let Some(&(_, _, _, v)) = periodes
                .iter()
                .find(|&&(a, b, id, _)| id == r.compte && a <= r.date && r.date <= b)
            {
                if q.dernier_releve(r.compte, r.date.fin_mois_precedent())
                    .is_some_and(|x| x.date.mois_jusqua(r.date) == 1)
                    && !q
                        .releves
                        .iter()
                        .any(|x| x.compte == r.compte && x.date < r.date && x.date.mois_jusqua(r.date) == 0)
                {
                    r.verse = v;
                    r.origine = Origine::Programme;
                }
            }
        }
        if let Some(&j) = index.get(&(r.compte, r.date)) {
            let old = &q.releves[j];
            if old.valeur == r.valeur
                && (r.origine == Origine::Inconnue || (old.verse == r.verse && old.origine == r.origine))
            {
                doublons += 1;
                continue;
            }
            return Err(format!(
                "Conflit ligne {i} : un relevé différent existe le {}. Aucun écrasement.",
                r.date.fr_court()
            ));
        }
        index.insert((r.compte, r.date), q.releves.len());
        q.releves.push(r);
        ajouts += 1;
    }
    Ok((q, ajouts, doublons))
}
fn positions(p: &Portefeuille, s: &str, fin: Date) -> Result<Vec<Position>, String> {
    let mut resultat = vec![];
    let mut vus = BTreeSet::new();
    for (i, v) in lignes(s) {
        if v.len() != 4 || v[2].is_empty() {
            return Err(format!("Ligne {i} : date, compte, titre et montant attendus."));
        }
        let (d, c) = (date(v[0])?, compte(p, v[1])?);
        if d > fin || !c.est_ouvert_au(d) || !vus.insert((d, c.id, v[2].to_lowercase())) {
            return Err(format!("Ligne {i} : doublon ou date hors période."));
        }
        resultat.push(Position {
            date: d.to_string(),
            compte: ident(c),
            titre: v[2].into(),
            montant: montant(v[3])?,
        });
    }
    Ok(resultat)
}
fn csv(p: &Portefeuille) -> String {
    let mut s = String::from("date;compte;valeur;versement;origine\n");
    for r in &p.releves {
        let x = if r.origine == Origine::Inconnue && r.verse == Cents::ZERO {
            String::new()
        } else {
            nombre(r.verse)
        };
        s += &format!(
            "{};#{};{};{};{}\n",
            r.date,
            r.compte,
            nombre(r.valeur),
            x,
            match r.origine {
                Origine::Programme => "prévu",
                Origine::Confirme => "saisi",
                Origine::Reconstitue => "reconstitué",
                Origine::Deduit => "déduit",
                _ => "inconnu",
            }
        );
    }
    s
}
fn nombre(v: Cents) -> String {
    v.fr().trim_end_matches(" €").replace('\u{a0}', "")
}
pub fn exporter(app: &mut Evoli, nom: &str, contenu: &[u8]) {
    use std::io::Write;
    let chemin = std::path::Path::new(app.session.chemin.trim());
    if !chemin.is_absolute() || !chemin.is_dir() {
        app.session.avis = "Choisissez un dossier local existant avec son chemin absolu.".into();
        return;
    }
    let cible = chemin.join(format!("evoli-{}-{nom}", crate::horodatage()));
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    app.session.avis = match options.write(true).create_new(true).open(&cible).and_then(|mut f| {
        f.write_all(contenu)?;
        f.sync_all()
    }) {
        Ok(()) => format!("Fichier créé : {}", cible.display()),
        Err(e) => format!("Export impossible : {e}"),
    };
}
pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens) {
    entete(
        ui,
        t,
        "Mes données",
        "Les imports restent sur ce Mac. Vérifiez l’aperçu avant de valider.",
        |_| {},
    );
    ui.horizontal_wrapped(|ui| {
        for (i, n) in ["Relevés", "Titres", "Historique", "Exports", "Classeur complet"]
            .iter()
            .enumerate()
        {
            if ui.selectable_value(&mut app.session.mode, i, *n).clicked() {
                app.session.import.clear();
                app.session.avis.clear();
                app.session.restauration = None;
            }
        }
    });
    ui.add_space(12.);
    let fin = app.mois_courant();
    match app.session.mode {
        4 => complet::show(app, ui, t, fin),
        0 | 1 => carte_pleine(ui, t, |ui| {
            let titres = app.session.mode == 1;
            titre_carte(ui,t,if titres{"Composition observée"}else{"Reprendre un historique"},"Collez un tableau Excel ou déposez un fichier Excel (.xlsx, feuille 1), CSV ou TSV. Séparateur : point-virgule ou tabulation.");
            ui.label(if titres{"Date · Compte · Titre ou ISIN · Valeur de la ligne en euros. Un instantané complet par compte et par date."}else{"Date · Compte · Solde · Versement net facultatif. Pour un bien, indiquez sa valeur entière."});
            ui.collapsing("Identifiants des comptes", |ui| {
                for c in &app.p.comptes {
                    ui.label(format!(
                        "#{}   {}    ·    depuis le {}",
                        c.id,
                        c.nom,
                        c.ouvert_le.fr_court()
                    ));
                }
            });
            let fichier = if ui.button("Choisir un fichier…").clicked() {
                crate::mac::choisir(false).map(std::path::PathBuf::from)
            } else {
                ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()))
            };
            if let Some(path) = fichier {
                app.session.import.clear();
                if matches!(path.extension().and_then(|v| v.to_str()), Some("csv" | "tsv" | "xlsx"))
                    && path.metadata().is_ok_and(|m| m.is_file() && m.len() < 5_000_000)
                {
                    let contenu = if path.extension().is_some_and(|x| x == "xlsx") {
                        crate::classeur::lire(&path)
                    } else {
                        std::fs::read_to_string(path).map_err(|e| e.to_string())
                    };
                    match contenu {
                        Ok(s) => {
                            app.session.import = s;
                            app.session.avis.clear()
                        }
                        Err(e) => app.session.avis = e.to_string(),
                    }
                } else {
                    app.session.avis = "Choisissez un fichier .xlsx, .csv ou .tsv de moins de 5 Mo.".into();
                }
            }
            egui::ScrollArea::vertical().max_height(190.).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut app.session.import)
                        .desired_width(f32::INFINITY)
                        .desired_rows(6)
                        .hint_text(if titres {
                            "31/01/2025;PEA;ETF Monde;1200,00"
                        } else {
                            "31/01/2025;Livret A;1200,00\n28/02/2025;PEA;3400,00;200"
                        }),
                );
            });
            if !titres {
                ui.collapsing("Ordre des colonnes · mémorisé sur ce Mac", |ui| {
                    ui.checkbox(&mut app.profil.entete, "Ignorer la première ligne");
                    ui.horizontal_wrapped(|ui| {
                        for (i, n) in ["Date", "Compte", "Solde", "Versement (0 si absent)"]
                            .iter()
                            .enumerate()
                        {
                            ui.label(*n);
                            ui.add(
                                egui::DragValue::new(&mut app.profil.colonnes[i])
                                    .range(if i == 3 { 0 } else { 1 }..=64),
                            );
                        }
                        if ui.button("Réinitialiser").clicked() {
                            app.profil.colonnes = [1, 2, 3, 4];
                            app.profil.entete = false;
                        }
                    });
                });
                ui.collapsing("Versements programmés sur une période",|ui|{
                    ui.label("Du · Au · Compte · Montant. Appliqué à partir du deuxième mois consécutif, sauf versement explicite.");
                    ui.add(egui::TextEdit::multiline(&mut app.session.regles).desired_width(f32::INFINITY).hint_text("01/01/2024;31/12/2025;PEA;200"));
                });
            }
            if titres && !app.profil.titres.is_empty() {
                ui.collapsing("Compositions enregistrées", |ui| {
                    let mut supprimer = None;
                    for (dt, id) in app
                        .profil
                        .titres
                        .iter()
                        .map(|r| (&r.date, &r.compte))
                        .collect::<BTreeSet<_>>()
                    {
                        if let Some(c) = app.p.comptes.iter().find(|c| ident(c) == *id) {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}    ·    {}", c.nom, dt));
                                if ui.button("Préparer une correction").clicked() {
                                    supprimer = Some((dt.clone(), id.clone(), c.id));
                                }
                            });
                        }
                    }
                    if let Some((dt, id, numero)) = supprimer {
                        app.session.import = app
                            .profil
                            .titres
                            .iter()
                            .filter(|v| v.date == dt && v.compte == id)
                            .map(|v| format!("{}\t#{}\t{}\t{}", v.date, numero, v.titre, nombre(v.montant)))
                            .collect::<Vec<_>>()
                            .join("\n");
                    }
                });
            }
            if app.session.import.trim().is_empty() {
                return;
            }
            if titres {
                match positions(&app.p, &app.session.import, fin) {
                    Ok(v) => {
                        let conflit = v.iter().any(|r| {
                            app.profil
                                .titres
                                .iter()
                                .any(|a| a.date == r.date && a.compte == r.compte)
                        });
                        let mut groupes = std::collections::BTreeMap::new();
                        for position in &v {
                            *groupes.entry((&position.date, &position.compte)).or_insert(Cents::ZERO) +=
                                position.montant;
                        }
                        for ((dt, id), somme) in groupes {
                            if let Some(c) = app.p.comptes.iter().find(|c| ident(c) == *id) {
                                ui.label(format!("{dt}    ·    {}    ·    {}", c.nom, somme.fr()));
                                if let Some(r) = app
                                    .p
                                    .releves
                                    .iter()
                                    .find(|r| r.compte == c.id && r.date.to_string() == *dt)
                                {
                                    if r.valeur != somme {
                                        ui.colored_label(
                                            t.alerte,
                                            format!(
                                                "Écart avec le solde : {}. Le solde sera conservé.",
                                                (somme - r.valeur).fr()
                                            ),
                                        );
                                    }
                                } else {
                                    ui.label("Aucun solde observé à cette date. La composition reste indépendante.");
                                }
                            }
                        }
                        if conflit {
                            ui.colored_label(t.alerte,"Remplacement intégral de chaque composition indiquée pour le même compte à la même date. Vérifiez toutes les lignes.");
                        }
                        if bouton_principal(
                            ui,
                            t,
                            if conflit {
                                "Remplacer les compositions indiquées"
                            } else {
                                "Ajouter les positions"
                            },
                            !v.is_empty(),
                        )
                        .clicked()
                        {
                            if conflit {
                                app.profil
                                    .titres
                                    .retain(|a| !v.iter().any(|r| r.date == a.date && r.compte == a.compte));
                            }
                            app.profil.titres.extend(v);
                            app.session.import.clear();
                            app.session.avis = "Composition ajoutée au profil.".into();
                        }
                    }
                    Err(e) => {
                        ui.colored_label(t.negatif, e);
                    }
                }
            } else {
                match normaliser(&app.session.import, app.profil.colonnes, app.profil.entete)
                    .and_then(|s| preparer(&app.p, &s, &app.session.regles, fin))
                {
                    Err(e) => {
                        ui.colored_label(t.negatif, e);
                    }
                    Ok((q, n, dupes)) => {
                        ui.label(format!("{n} nouveaux relevés · {dupes} doublons ignorés"));
                        for r in q.releves.iter().skip(app.p.releves.len()).take(5) {
                            ui.label(format!(
                                "{}     {}     {}",
                                r.date.fr_court(),
                                q.compte(r.compte).unwrap().nom,
                                r.valeur.fr()
                            ));
                        }
                        if bouton_principal(ui, t, "Importer les relevés", n > 0).clicked() && app.publier(q, None) {
                            app.session.import.clear();
                            app.session.avis = format!("{n} relevés ajoutés.");
                        }
                    }
                }
            }
        }),
        2 => {
            carte_pleine(ui, t, |ui| {
                titre_carte(ui,t,"Versions du portefeuille","Comptes, relevés et loyers uniquement. Une restauration conserve à son tour la version précédente.");
                let Some(st) = app.store.as_ref() else {
                    ui.label("Historique disponible avec une base locale.");
                    return;
                };
                if let Some(id) = app.session.restauration {
                    match st.revision(id) {
                        Ok(p) => {
                            ui.label(format!(
                                "Version {id} · {} comptes · {} relevés",
                                p.comptes.len(),
                                p.releves.len()
                            ));
                            if bouton_principal(ui, t, "Confirmer la restauration", true).clicked()
                                && app.publier(p, None)
                            {
                                app.session.restauration = None;
                                app.brouillons.clear();
                                app.session.avis = "Portefeuille restauré.".into();
                            }
                            if ui.button("Annuler").clicked() {
                                app.session.restauration = None;
                            }
                        }
                        Err(e) => {
                            ui.label(e.to_string());
                        }
                    }
                    return;
                }
                match st.versions() {
                    Ok(v) => {
                        for (id, d) in v {
                            if ui.button(format!("Version {id}   ·   {d} UTC     ›")).clicked() {
                                app.session.restauration = Some(id);
                            }
                        }
                    }
                    Err(e) => {
                        ui.label(e.to_string());
                    }
                }
            })
        }
        _ => carte_pleine(ui, t, |ui| {
            titre_carte(
                ui,
                t,
                "Exporter mes données",
                "Les exports CSV, Excel et PDF sont en clair. Seule l’archive intégrale est chiffrée.",
            );
            if ui.button("Choisir le dossier…").clicked() {
                if let Some(p) = crate::mac::choisir(true) {
                    app.session.chemin = p;
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut app.session.chemin)
                    .desired_width(610.)
                    .hint_text("Chemin absolu du dossier de destination"),
            );
            if ui.button("Classeur Excel (.xlsx)").clicked() {
                exporter(app, "releves.xlsx", &crate::classeur::ecrire(&app.p));
            }
            if ui.button("Relevés CSV").clicked() {
                exporter(app, "releves.csv", csv(&app.p).as_bytes());
            }
            if ui.button("Portefeuille et profil JSON").clicked() {
                let v = serde_json::to_vec_pretty(&(&app.p, &app.profil)).unwrap();
                exporter(app, "donnees.json", &v);
            }
            if let Some(store) = app
                .store
                .as_ref()
                .filter(|_| ui.button("Archive intégrale chiffrée").clicked())
            {
                let dest = std::path::Path::new(&app.session.chemin);
                if dest.is_absolute() && dest.is_dir() {
                    app.session.avis = match store.archive(&dest.join(format!("evoli-{}.db", crate::horodatage()))) {
                        Ok(()) => "Archive chiffrée créée. Conservez la clé du Trousseau séparément.".into(),
                        Err(e) => e.to_string(),
                    };
                } else {
                    app.session.avis = "Dossier invalide.".into();
                }
            }
        }),
    }
    if !app.session.avis.is_empty() && app.erreur_stockage.is_none() {
        ui.label(&app.session.avis);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Portefeuille {
        let mut p = Portefeuille::default();
        p.comptes
            .push(Compte::new(1, "PEA", "Exemple", Nature::Pea, Date::ymd(2020, 1, 1)));
        p
    }
    const FIN: Date = Date::ymd(2026, 12, 31);
    const TABLE: &str = "31/01/2025;PEA;1000\n28/02/2025;PEA;1210,50\n30/04/2025;PEA;1800;0";
    #[test]
    fn import_sans_doublon() {
        let (p, n, _) = preparer(&base(), TABLE, "01/01/2025;31/12/2025;PEA;200", FIN).unwrap();
        assert_eq!(n, 3);
        assert_eq!(p.releves[1].origine, Origine::Programme);
        assert_eq!(p.releves[2].origine, Origine::Confirme);
        assert!(!p.complet(Date::ymd(2025, 3, 31)));
        let (_, n, dup) = preparer(&p, TABLE, "", FIN).unwrap();
        assert_eq!((n, dup), (0, 3));
        assert!(preparer(&p, "31/01/2025;PEA;234", "", FIN).is_err());
        assert!(preparer(&p, "31/01/2025;???;4", "", FIN).is_err());
        assert_eq!(preparer(&base(), &csv(&p), "", FIN).unwrap().0, p);
    }
    #[test]
    fn classeur_aller_retour() {
        let (p, _, _) = preparer(&base(), TABLE, "01/01/2025;31/12/2025;PEA;200", FIN).unwrap();
        let path = std::env::temp_dir().join(format!("evoli-test-{}.xlsx", std::process::id()));
        std::fs::write(&path, crate::classeur::ecrire(&p)).unwrap();
        let s = crate::classeur::lire(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(preparer(&base(), &s, "", FIN).unwrap().0, p);
        assert_eq!(date("45658").unwrap(), Date::ymd(2025, 1, 1));
        assert_eq!(
            normaliser("Nom;Solde;Date\nPEA;100;45658", [3, 1, 2, 0], true).unwrap(),
            "45658\tPEA\t100\n"
        );
    }
    #[test]
    fn composition_sans_extrapolation() {
        let p = base();
        let s = "31/01/2025;PEA;MONDE;200";
        let v = positions(&p, s, FIN).unwrap();
        assert_eq!(v[0].montant, Cents::euros(200));
        assert!(positions(&p, &format!("{s}\n{s}"), FIN).is_err());
        assert!(p.releves.is_empty());
    }
}

#[test]
fn trente_ans_dix_comptes() {
    let mut p = Portefeuille::default();
    let mut s = String::new();
    let mut d = Date::fin_de_mois(1996, 1);
    for id in 1..=10 {
        p.comptes
            .push(Compte::new(id, &format!("Livret {id}"), "Test", Nature::Livret, d));
    }
    for _ in 0..360 {
        for id in 1..=10 {
            s += &format!("{d};#{id};1234,56\n");
        }
        d = d.fin_mois_suivant();
    }
    let start = std::time::Instant::now();
    let (q, n, _) = preparer(&p, &s, "", d).unwrap();
    let mois = super::atelier::dates(&q, d);
    eprintln!("Import et indexation de {n} relevés : {:?}", start.elapsed());
    assert_eq!(mois.len(), 360);
    assert_eq!(n, 3600);
    assert_eq!(q.etat_au(mois[359]).total, Cents(1_234_560));
}
