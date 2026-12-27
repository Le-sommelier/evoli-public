use super::*;
use crate::{classeur::Tables, profil::Profil};
use evoli_store::Store;

/// Les deux colonnes facultatives de la donation suivent l’ordre des dates saisies.
fn droits(p: &mut Portefeuille, f: &Tables) -> Result<usize, String> {
    let Some(t) = f.get("Donation") else {
        return Ok(0);
    };
    let mut lignes = t.lines();
    let h: Vec<_> = lignes.next().unwrap_or("").split('\t').collect();
    if h.get(6) != Some(&"Usufruit 1") {
        return Ok(0);
    }
    if h.get(7) != Some(&"Usufruit 2") {
        return Err("Seconde part manquante".into());
    }
    let mut n = 0;
    for l in lignes.take_while(|l| !l.trim().is_empty()) {
        let v: Vec<_> = l.split('\t').collect();
        let Some(c) = p
            .comptes
            .iter_mut()
            .find(|c| c.nature == Nature::NuePropriete && c.nom == v[0])
        else {
            continue;
        };
        let part = |i: usize| {
            v.get(i)
                .and_then(|x| x.parse::<f64>().ok())
                .filter(|x| (0.0..=1.0).contains(x))
                .map(|x| (x * 10000.).round() as u32)
                .ok_or("Fraction d’usufruit invalide")
        };
        let w = part(6)?;
        if w + part(7)? != 10000 || c.usufruitiers.len() != 2 {
            return Err("Vérifiez les deux parts et les deux dates".into());
        }
        if c.part_premier.is_some_and(|x| x != w) {
            return Err("Répartition déjà renseignée et différente".into());
        }
        if c.part_premier.is_none() {
            c.part_premier = Some(w);
            n += 1;
        }
        let r = p
            .releves
            .iter()
            .find(|r| r.compte == c.id && r.date == c.ouvert_le)
            .ok_or("Valeur à la donation absente")?;
        if evoli_core::portefeuille::valeur_quote_part(c, r, c.ouvert_le) != montant(v[4])? {
            return Err(format!(
                "{} · écart avec l’acte. Vérifiez les dates et l’ordre des usufruitiers.",
                c.nom
            ));
        }
    }
    Ok(n)
}
fn plan(f: &Tables, base: &Profil, parents: &[String; 2], fin: Date) -> Result<(Portefeuille, Profil), String> {
    let mut p = Portefeuille::default();
    let mut profil = base.clone();
    if !profil.titres.is_empty() {
        return Err("Le profil comporte déjà des positions.".into());
    }
    let table = |k: &str| f.get(k).ok_or_else(|| format!("Feuille absente · {k}"));
    let mut noms = BTreeSet::new();
    let comptes = table("Comptes")?;
    if !comptes.starts_with("Compte\tType\tÉtablissement\tDébut retenu")
        || !table("Relevés")?.starts_with("Date\tCompte\tSolde")
    {
        return Err("En-têtes Comptes ou Relevés incompatibles.".into());
    }
    for line in comptes.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let v: Vec<_> = line.split('\t').map(str::trim).collect();
        if v.len() < 4 || v[0].is_empty() || v[0].starts_with('#') || !noms.insert(v[0].to_lowercase()) {
            return Err("Compte incomplet ou en double.".into());
        }
        let n = Nature::TOUTES
            .into_iter()
            .find(|x| x.libelle() == v[1])
            .ok_or_else(|| format!("Type inconnu · {}", v[1]))?;
        let mut c = Compte::new(p.nouvel_id(), v[0], v[2], n, date(v[3])?);
        c.note = v.get(5).unwrap_or(&"").to_string();
        if let Some(m) = v.get(4).filter(|m| !m.is_empty()) {
            c.versement_programme = montant(m)?;
        }
        if matches!(n, Nature::Immobilier | Nature::NuePropriete) {
            let feuille = if n == Nature::Immobilier {
                "Patrimoine"
            } else {
                "Donation"
            };
            let part = table(feuille)?
                .lines()
                .skip(1)
                .take_while(|l| !l.trim().is_empty())
                .find_map(|l| {
                    let mut r = l.split('\t');
                    if r.next() == Some(v[0]) {
                        r.nth(1)
                    } else {
                        None
                    }
                })
                .and_then(|x| x.parse::<f64>().ok())
                .filter(|x| *x > 0. && *x <= 1.)
                .ok_or_else(|| format!("Quote-part absente · {}", v[0]))?;
            c.quote_part = (part * 10000.).round() as u32;
            if n == Nature::NuePropriete {
                for s in parents {
                    let d = Date::parse_fr(s.trim())
                        .filter(|d| *d < c.ouvert_le && d.annee >= 1900)
                        .ok_or("Renseignez les deux dates de naissance des usufruitiers (JJ/MM/AAAA).")?;
                    c.usufruitiers.push(d);
                }
            }
        }
        p.comptes.push(c);
    }
    let (mut p, n, dup) = preparer(&p, table("Relevés")?, "", fin)?;
    droits(&mut p, f)?;
    if n == 0 || dup != 0 {
        return Err("Relevés absents ou en double".into());
    }
    if let Some(t) = f.get("Titres") {
        let mut data = String::new();
        for l in t
            .lines()
            .skip(1)
            .take_while(|s| !s.starts_with("Hors espèces"))
            .filter(|s| !s.trim().is_empty())
        {
            data += &l.split('\t').take(4).collect::<Vec<_>>().join("\t");
            data.push('\n');
        }
        profil.titres = positions(&p, &data, fin)?;
    }
    if let Some(t) = f.get("Revenus") {
        for l in t.lines() {
            let v: Vec<_> = l.split('\t').collect();
            if v.get(1) == Some(&"Salaire fixe") {
                let brut = montant(v.get(2).ok_or("Salaire manquant")?)?.0 as f64 / 100.;
                if profil.brut != 0. && profil.brut != brut {
                    return Err("Salaire existant différent.".into());
                }
                profil.brut = brut;
            }
        }
    }
    Ok((p, profil))
}

fn appliquer(st: &mut Store, p: &Portefeuille, profil: &Profil, f: &Tables) -> Result<String, String> {
    let a = serde_json::to_string(profil).map_err(|e| e.to_string())?;
    let b = serde_json::to_string(f).map_err(|e| e.to_string())?;
    let dir = st.chemin().parent().ok_or("Dossier absent")?.join("archives");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::horodatage();
    st.archive_verifiee(&dir.join(format!("avant-{stamp}.db")))
        .map_err(|e| format!("Import annulé · {e}"))?;
    if st.charger().map_err(|e| e.to_string())?.comptes.is_empty() {
        st.importer_vide(p, &a, &b)
    } else {
        st.completer(p, &a, &b)
    }
    .map_err(|e| e.to_string())?;
    let check = || -> Result<(), evoli_store::Erreur> {
        st.archive_verifiee(&dir.join(format!("apres-{stamp}.db")))?;
        let mut q = st.charger()?;
        let mut attendu = p.clone();
        for x in [&mut q, &mut attendu] {
            x.releves.sort_by_key(|r| (r.compte, r.date));
        }
        if q != attendu || st.lire("profil")?.as_ref() != Some(&a) || st.lire("classeur_import")?.as_ref() != Some(&b) {
            return Err(evoli_store::Erreur("Données différentes à la relecture".into()));
        }
        Ok(())
    };
    Ok(match check() {
        Ok(()) => "Import terminé. Soldes relus et sauvegardes chiffrées vérifiées avant et après import.".into(),
        Err(e) => {
            format!("Import enregistré. Échec du contrôle final · {e}. Ne relancez pas l’import.")
        }
    })
}
fn complement(p: &Portefeuille, f: &Tables, fin: Date) -> Result<(Portefeuille, usize, usize), String> {
    let mut q = p.clone();
    q.releves.clear();
    let (src, _, dup) = preparer(&q, f.get("Relevés").ok_or("Feuille Relevés absente")?, "", fin)?;
    if dup != 0 {
        return Err("Doublon dans le classeur".into());
    }
    let mut q = p.clone();
    let mut nb = 0;
    let mut flux = 0;
    for r in src.releves {
        if let Some(old) = q.releves.iter_mut().find(|x| x.compte == r.compte && x.date == r.date) {
            if old.valeur != r.valeur || old.verse != r.verse {
                return Err(format!("Conflit le {}", r.date));
            }
            if old.origine == Origine::Inconnue && r.origine == Origine::Deduit {
                old.origine = r.origine;
                flux += 1;
            }
        } else {
            if r.origine != Origine::Reconstitue || p.dernier_releve(r.compte, fin).is_none_or(|v| v.date <= r.date) {
                return Err("Seuls les relevés historiques reconstitués sont admis.".into());
            }
            q.enregistrer_releve(r);
            nb += 1;
        }
    }
    droits(&mut q, f)?;
    Ok((q, nb, flux))
}
pub fn show(app: &mut Evoli, ui: &mut Ui, t: &Tokens, fin: Date) {
    if app.store.is_none() || app.erreur_stockage.is_some() {
        ui.label("Base personnelle requise.");
        return;
    }
    if !app.p.comptes.is_empty() {
        if app.session.feuilles.is_none() {
            if let Ok(Some(s)) = app.store.as_ref().unwrap().lire("classeur_import") {
                app.session.feuilles = serde_json::from_str(&s).ok();
            }
        }
        ui.label("Compléter les soldes historiques sans modifier les valeurs existantes.");
        if let Some(path) = std::env::current_exe()
            .ok()
            .and_then(|p| p.ancestors().nth(4).map(|d| d.join("Evoli.xlsx")))
            .filter(|p| p.is_file())
        {
            if ui.button("Comparer avec Evoli.xlsx").clicked() {
                app.session.avis.clear();
                app.session.ajout = match crate::classeur::complet(&path) {
                    Ok(f) => Some(f),
                    Err(e) => {
                        app.session.avis = e;
                        None
                    }
                };
            }
        }
        if let Some(f) = &app.session.ajout {
            match complement(&app.p, f, fin) {
                Err(e) => {
                    ui.colored_label(t.alerte, e);
                }
                Ok((q, n, k)) => {
                    let changes = q
                        .comptes
                        .iter()
                        .zip(&app.p.comptes)
                        .filter(|(a, b)| a.part_premier != b.part_premier)
                        .count();
                    for (c, old) in q
                        .comptes
                        .iter()
                        .zip(&app.p.comptes)
                        .filter(|(a, b)| a.part_premier != b.part_premier)
                    {
                        ui.label(format!(
                            "{} · acte {} · suivi {} → {}",
                            c.nom,
                            q.valeur_au(c, c.ouvert_le).unwrap().fr(),
                            app.p.valeur_au(old, fin).unwrap_or_default().fr(),
                            q.valeur_au(c, fin).unwrap_or_default().fr()
                        ));
                    }
                    ui.label(format!(
                        "{n} soldes reconstitués · {k} flux déduits · {changes} répartitions · total {}",
                        q.etat_au(fin).total.fr()
                    ));
                    for c in &q.comptes {
                        let h = q.historique(c.id);
                        let ajout = h.len() - app.p.historique(c.id).len();
                        if ajout > 0 {
                            ui.label(format!(
                                "{} · {} dates ajoutées depuis le {}",
                                c.nom,
                                ajout,
                                h.last().unwrap().date.fr_court()
                            ));
                        }
                    }
                    if bouton_principal(ui, t, "Appliquer les modifications vérifiées", n + k + changes > 0).clicked()
                    {
                        let mut tables = app.session.feuilles.clone().unwrap_or_default();
                        for nom in ["Relevés", "Comptes", "Donation"] {
                            if let Some(v) = f.get(nom) {
                                tables.insert(nom.into(), v.clone());
                            }
                        }
                        match appliquer(app.store.as_mut().unwrap(), &q, &app.profil, &tables) {
                            Err(e) => app.session.avis = e,
                            Ok(msg) => {
                                app.p = q;
                                app.saisie = None;
                                app.session.feuilles = Some(tables);
                                app.session.ajout = None;
                                app.session.avis = msg;
                            }
                        }
                    }
                }
            }
        }
    } else {
        titre_carte(
            ui,
            t,
            "Initialiser mon patrimoine",
            "Un seul classeur Excel · Comptes et relevés obligatoires. Aucun compte à créer au préalable.",
        );
        let mut path = app.session.fichier_initial.take();
        if ui.button("Choisir un classeur…").clicked() {
            path = crate::mac::choisir(false).map(Into::into);
        }
        if let Some(path) = path {
            app.session.avis.clear();
            app.session.feuilles = match crate::classeur::complet(&path) {
                Ok(f) => Some(f),
                Err(e) => {
                    app.session.avis = e;
                    None
                }
            };
        }
        if let Some(f) = &app.session.feuilles {
            if f.get("Comptes").is_some_and(|s| s.contains("\tNue-propriété\t")) {
                ui.label("Dates de naissance dans l’ordre des colonnes Usufruit 1 et Usufruit 2");
                ui.horizontal_wrapped(|ui| {
                    for s in &mut app.session.naissances {
                        ui.add(
                            egui::TextEdit::singleline(s)
                                .desired_width(140.)
                                .hint_text("JJ/MM/AAAA"),
                        );
                    }
                });
            }
            match plan(f, &app.profil, &app.session.naissances, fin) {
                Err(e) => {
                    ui.colored_label(t.alerte, e);
                }
                Ok((p, profil)) => {
                    ui.heading(format!("{}  ·  {}", p.etat_au(fin).total.fr(), fin.fr_court()));
                    ui.label(format!(
                        "{} feuilles   ·   {} comptes et biens   ·   {} relevés   ·   {} positions",
                        f.len(),
                        p.comptes.len(),
                        p.releves.len(),
                        profil.titres.len()
                    ));
                    for c in &p.comptes {
                        if p.dernier_releve(c.id, fin).is_none() {
                            ui.colored_label(t.alerte, format!("{} · solde manquant, exclu du total", c.nom));
                        }
                    }
                    ui.collapsing("Vérifier les montants retenus", |ui| {
                        for c in &p.comptes {
                            ui.label(format!(
                                "{}   ·   {}",
                                c.nom,
                                p.valeur_au(c, fin).map(|v| v.fr()).unwrap_or("—".into())
                            ));
                        }
                    });
                    ui.label("Les opérations détaillées et hypothèses restent consultables ci-dessous. Seuls les relevés alimentent les soldes. Deux copies chiffrées seront vérifiées dans le dossier archives.");
                    if bouton_principal(ui, t, "Importer tout le classeur", true).clicked() {
                        match appliquer(app.store.as_mut().unwrap(), &p, &profil, f) {
                            Err(e) => app.session.avis = e,
                            Ok(msg) => {
                                app.p = p;
                                app.profil = profil;
                                app.session.profil_sauve = true;
                                app.session.avis = msg;
                                app.saisie = None;
                                app.session.naissances = Default::default();
                                app.session.remonter = 0;
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(f) = &app.session.feuilles {
        ui.separator();
        ui.label("Feuilles de référence · valeurs enregistrées dans le classeur");
        for (nom, s) in f {
            ui.collapsing(nom, |ui| {
                egui::ScrollArea::both().id_salt(nom).max_height(280.).show(ui, |ui| {
                    for l in s.lines().filter(|l| !l.trim().is_empty()) {
                        let mut cells: Vec<_> = l.split('\t').map(String::from).collect();
                        if s.starts_with("Date") {
                            if let Ok(d) = date(&cells[0]) {
                                cells[0] = d.fr_court();
                            }
                        }
                        ui.label(cells.join("   ·   "));
                    }
                });
            });
        }
    }
}

#[test]
fn repartition_verifiee_et_persistante() {
    let a = Date::ymd(2020, 1, 1);
    let b = Date::ymd(2021, 1, 1);
    let mut p = Portefeuille::default();
    let mut c = Compte::new(1, "Test", "", Nature::NuePropriete, a);
    c.usufruitiers = vec![Date::ymd(1949, 1, 1), Date::ymd(1960, 1, 1)];
    c.quote_part = 5000;
    p.comptes.push(c);
    p.enregistrer_releve(Releve::new(1, a, Cents::euros(20000), Cents::ZERO));
    let mut f = Tables::new();
    let donnees =
        "Bien\tValeur\tPart\tPP\tNP\tSuivi\tUsufruit 1\tUsufruit 2\nTest\t20000\t0.5\t10000\t5500\t\t0.25\t0.75";
    f.insert("Donation".into(), donnees.into());
    let mut q = p.clone();
    assert_eq!(droits(&mut q, &f), Ok(1));
    assert_eq!(droits(&mut q, &f), Ok(0));
    assert_eq!(q.etat_au(a).total, Cents::euros(5500));
    assert_eq!(q.etat_au(b).total, Cents::euros(6250));
    let mut inverse = p.clone();
    inverse.comptes[0].usufruitiers.reverse();
    assert!(droits(&mut inverse, &f).is_err());
    let dir = std::env::temp_dir().join(format!("evoli-droits-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut st = Store::ouvrir_avec_cle(&dir, [7; 32], None).unwrap();
    st.valider(&p, None).unwrap();
    let msg = appliquer(&mut st, &q, &Profil::default(), &f).unwrap();
    assert!(msg.starts_with("Import terminé"));
    drop(st);
    let st = Store::ouvrir_avec_cle(&dir, [7; 32], None).unwrap();
    assert_eq!(st.charger().unwrap(), q);
    drop(st);
    std::fs::remove_dir_all(dir).unwrap();
}
