//! Parcours réels dans l'interface (clics et frappe simulés), sur une base temporaire.

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use evoli_core::{Cents, Nature};
use evoli_store::Store;

use crate::{Evoli, Page, Source};

fn dossier(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("evoli-ui-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn harnais(dir: &std::path::Path, page: Page) -> Harness<'static, Evoli> {
    let app = Evoli::construire(Source::Dossier(dir.to_path_buf()), page);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1320.0, 1500.0))
        .build_ui_state(|ui, app: &mut Evoli| app.dessiner(ui), app);
    h.run_steps(2);
    h
}

/// Remplace le contenu d'un champ, comme un utilisateur : clic, tout sélectionner, frappe.
fn saisir(h: &mut Harness<'static, Evoli>, libelle: &str, texte: &str) {
    h.get_by_label(libelle).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_label(libelle).type_text(texte);
    h.run_steps(1);
}

#[test]
fn creer_modifier_supprimer_un_compte() {
    let dir = dossier("crud");
    let mut h = harnais(&dir, Page::Comptes);
    assert!(h.state().p.comptes.is_empty(), "on part de zéro");

    // Création avec une première valeur.
    h.get_by_label("Ajouter un compte").click();
    h.run_steps(2);
    saisir(&mut h, "Nom", "Livret A");
    saisir(&mut h, "Établissement", "Ma banque");
    saisir(&mut h, "Valeur", "1 234,56");
    h.run_steps(1);
    h.get_by_label("Créer le compte").click();
    h.run_steps(3);
    {
        let app = h.state();
        assert!(
            app.editeur.is_none(),
            "l'éditeur se ferme : {:?}",
            app.editeur.as_ref().map(|e| e.etat())
        );
        assert_eq!(app.p.comptes.len(), 1);
        assert_eq!(app.p.comptes[0].nom, "Livret A");
        assert_eq!(app.p.historique(1)[0].valeur, Cents(123_456));
    }
    // Enregistré sur disque.
    let disque = Store::ouvrir_avec_cle(&dir, [8; 32], None).unwrap().charger().unwrap();
    assert_eq!(disque.comptes.len(), 1);
    assert_eq!(disque.releves.len(), 1);

    // Réouverture depuis la liste, ajout d'une valeur passée.
    h.get_all_by_label("Livret A").next().expect("rangée du compte").click();
    h.run_steps(2);
    assert!(h.state().editeur.is_some());
    saisir(&mut h, "JJ/MM/AAAA", "31/12/2025");
    saisir(&mut h, "Valeur", "1 000");
    h.run_steps(1);
    h.get_by_label("Ajouter").click();
    h.run_steps(2);
    assert_eq!(h.state().p.historique(1).len(), 2, "valeur passée ajoutée");

    // Suppression en deux temps.
    // Laisser la mise en page se stabiliser après l'ajout (survol, champs vidés).
    h.run_steps(4);
    h.get_by_label("Supprimer…").click();
    h.run_steps(2);
    h.get_by_label("Oui, tout supprimer").click();
    h.run_steps(2);
    assert!(h.state().p.comptes.is_empty());
    let disque = Store::ouvrir_avec_cle(&dir, [8; 32], None).unwrap().charger().unwrap();
    assert!(disque.comptes.is_empty() && disque.releves.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn creer_une_nue_propriete_exige_un_usufruitier() {
    let dir = dossier("np");
    let mut h = harnais(&dir, Page::Immobilier);
    h.get_by_label("Ajouter un bien").click();
    h.run_steps(2);
    // Passer le type à nue-propriété depuis l'état (la liste déroulante est testée à la main).
    if let Some(e) = h.state_mut().editeur.as_mut() {
        e.forcer_nature(Nature::NuePropriete);
    }
    h.run_steps(2);
    saisir(&mut h, "Nom du bien", "Maison familiale");
    saisir(&mut h, "Quote-part (%)", "50");
    h.run_steps(1);
    h.get_by_label("Créer le compte").click();
    h.run_steps(2);
    assert!(h.state().p.comptes.is_empty(), "refusé sans usufruitier");
    saisir(&mut h, "Usufruitier 1 · né le", "03/10/1955");
    saisir(&mut h, "Valeur du bien entier", "400 000");
    h.run_steps(1);
    h.get_by_label("Créer le compte").click();
    h.run_steps(3);
    let app = h.state();
    assert_eq!(app.p.comptes.len(), 1, "{:?}", app.editeur.as_ref().map(|e| e.etat()));
    let c = &app.p.comptes[0];
    assert_eq!(
        (c.nature, c.quote_part, c.usufruitiers.len()),
        (Nature::NuePropriete, 5_000, 1)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refus_stockage_est_visible_et_ne_modifie_pas_le_portefeuille() {
    let mut app = Evoli::construire(Source::Demo, Page::Releve);
    app.demo = false;
    let avant = app.p.clone();
    assert!(!app.publier(Default::default(), None));
    assert!(app.erreur_stockage.is_some() && app.message.is_none());
    assert_eq!(app.p, avant);
}
#[test]
fn navigation_tous_ecrans() {
    let app = Evoli::construire(Source::Demo, Page::Tableau);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1080., 750.))
        .build_ui_state(|ui, a: &mut Evoli| a.dessiner(ui), app);
    for page in Page::TOUTES.into_iter().chain([Page::Reglages]) {
        h.state_mut().page = page;
        h.run_steps(3);
        assert!(h.state().erreur_stockage.is_none());
    }
}

#[test]
fn saisie_mensuelle_puis_reouverture() {
    let dir = dossier("releve");
    let mut h = harnais(&dir, Page::Releve);
    let mut p = evoli_core::Portefeuille::default();
    let d = h.state().mois_courant();
    p.comptes.push(evoli_core::Compte::new(
        1,
        "Livret",
        "Banque",
        Nature::Livret,
        d.fin_mois_precedent(),
    ));
    p.enregistrer_releve(evoli_core::Releve::new(
        1,
        d.fin_mois_precedent(),
        Cents::euros(250),
        Cents::ZERO,
    ));
    assert!(h.state_mut().publier(p, None));
    h.run_steps(3);
    h.state_mut().profil.evolutions = true;
    h.state_mut().profil.objectifs = vec![
        ("Déjà atteint".into(), 200.),
        ("Voyage".into(), 315.21),
        ("Plus tard".into(), 400.),
    ];
    saisir(&mut h, "Solde de Livret", "315,21");
    h.run_steps(2);
    h.get_by_label("Valider le relevé").click();
    h.run_steps(3);
    assert_eq!(h.state().page, Page::Tableau);
    let (_, detail, buts) = h.state().session.bilan_mois.as_ref().unwrap();
    assert!(detail.contains("+65"));
    assert_eq!(buts, &["Voyage"]);
    h.get_by_label("Fermer").click();
    h.run_steps(2);
    assert!(h.state().session.bilan_mois.is_none());
    let p = Store::ouvrir_avec_cle(&dir, [8; 32], None).unwrap().charger().unwrap();
    assert_eq!(p.releves.len(), 2);
    assert_eq!(p.etat_au(d).total, Cents(31521));
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn identite_persistante_et_compatible() {
    let ancien: crate::profil::Profil = serde_json::from_str(r#"{"style":2}"#).unwrap();
    assert!(!ancien.evolutions);
    let dir = dossier("identite");
    let mut h = harnais(&dir, Page::Reglages);
    h.get_by_label("Espresso").click();
    h.run_steps(3);
    h.get_by_label("Évoli").click();
    h.run_steps(3);
    assert!(h.state().profil.evolutions);
    drop(h);
    let mut h = harnais(&dir, Page::Reglages);
    assert!(h.state().profil.evolutions);
    h.get_by_label("Classique").click();
    h.run_steps(3);
    assert!(!h.state().profil.evolutions);
    assert_eq!(h.state().profil.style, 1);
    drop(h);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn verrou_apres_cinq_minutes_sans_interaction() {
    let mut app = Evoli::construire(Source::Demo, Page::Tableau);
    app.profil.verrou = true;
    let ctx = egui::Context::default();
    for (time, ferme) in [(0., false), (1., false), (299.9, false), (300., true), (302., true)] {
        let mut sortie = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1320., 880.))),
                ..Default::default()
            },
            |ui| app.dessiner(ui),
        );
        // Aucun moteur de rendu ici : les textures sont ignorées volontairement.
        sortie.textures_delta.clear();
        assert_eq!(app.session.ferme, ferme, "t={time}");
    }
}
