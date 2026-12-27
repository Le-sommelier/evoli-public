//! Stockage d'Evoli : un fichier SQLite unique.
//!
//! Le portefeuille est petit (quelques dizaines de comptes, quelques milliers de relevés) :
//! il est chargé en entier au lancement et réécrit en entier, dans une transaction, à chaque
//! modification. Simple, et jamais d'état partiel.

mod coffre;
use std::path::{Path, PathBuf};

use evoli_core::{Cents, Compte, Date, Locatif, Nature, Portefeuille, Releve};
use rusqlite::{params, Connection};

pub const NOM_BASE: &str = "patrimoine.db";
pub const DOSSIER_SAUVEGARDES: &str = "sauvegardes";
const VERSION_SCHEMA: i64 = 2;

#[derive(Debug)]
pub struct Erreur(pub String);

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl From<rusqlite::Error> for Erreur {
    fn from(e: rusqlite::Error) -> Self {
        Erreur(e.to_string())
    }
}
impl From<std::io::Error> for Erreur {
    fn from(e: std::io::Error) -> Self {
        Erreur(e.to_string())
    }
}

pub type Resultat<T> = Result<T, Erreur>;

pub struct Store {
    conn: Connection,
    chemin: PathBuf,
    cle: coffre::Cle,
    image: Vec<u8>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS options (cle TEXT PRIMARY KEY, valeur TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS revisions (id INTEGER PRIMARY KEY, instant TEXT DEFAULT CURRENT_TIMESTAMP, contenu TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS comptes (
    id INTEGER PRIMARY KEY,
    nom TEXT NOT NULL,
    etablissement TEXT NOT NULL,
    nature TEXT NOT NULL,
    quote_part INTEGER NOT NULL,
    ouvert_le TEXT NOT NULL,
    clos_le TEXT,
    versement_programme INTEGER NOT NULL,
    usufruitiers TEXT NOT NULL,
    note TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS releves (
    compte INTEGER NOT NULL REFERENCES comptes(id),
    date TEXT NOT NULL,
    valeur INTEGER NOT NULL,
    verse INTEGER NOT NULL,
    fonds_euros INTEGER,
    valeur_forcee INTEGER,
    PRIMARY KEY (compte, date)
);
CREATE TABLE IF NOT EXISTS locatif (
    compte INTEGER NOT NULL REFERENCES comptes(id),
    annee INTEGER NOT NULL,
    loyers INTEGER NOT NULL,
    charges INTEGER NOT NULL,
    PRIMARY KEY (compte, annee)
);
";

pub fn nature_code(n: Nature) -> &'static str {
    match n {
        Nature::CompteCourant => "compte_courant",
        Nature::LivretA => "livret_a",
        Nature::Livret => "livret",
        Nature::AssuranceVie => "assurance_vie",
        Nature::Pea => "pea",
        Nature::CompteTitres => "compte_titres",
        Nature::EpargneSalariale => "epargne_salariale",
        Nature::Immobilier => "immobilier",
        Nature::NuePropriete => "nue_propriete",
        Nature::Creance => "creance",
        Nature::Autre => "autre",
    }
}

pub fn nature_depuis(code: &str) -> Option<Nature> {
    Nature::TOUTES.into_iter().find(|n| nature_code(*n) == code)
}

fn date(s: &str) -> rusqlite::Result<Date> {
    Date::parse_iso(s).ok_or_else(|| rusqlite::Error::InvalidParameterName(format!("date illisible : {s}")))
}

impl Store {
    pub fn ouvrir_local(dossier: &Path, date: &str) -> Resultat<Self> {
        let _lock = coffre::verrou(dossier)?;
        let cle = coffre::cle_locale(dossier)?;
        Self::ouvrir_interne(dossier, cle, Some((date, 30)))
    }
    #[cfg(test)]
    fn ouvrir(dossier: &Path) -> Resultat<Self> {
        Self::ouvrir_avec_cle(dossier, [8; 32], None)
    }
    #[doc(hidden)]
    pub fn ouvrir_avec_cle(dossier: &Path, cle: [u8; 32], date: Option<&str>) -> Resultat<Self> {
        let _lock = coffre::verrou(dossier)?;
        Self::ouvrir_interne(dossier, coffre::Cle(cle), date.map(|d| (d, 30)))
    }
    fn ouvrir_interne(dossier: &Path, cle: coffre::Cle, backup: Option<(&str, usize)>) -> Resultat<Self> {
        let chemin = dossier.join(NOM_BASE);
        let (mut image, clair) = coffre::preparer(dossier, &cle, backup)?.unwrap_or_default();
        let mut conn = coffre::memoire(&clair)?;
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v < VERSION_SCHEMA {
            conn.execute_batch("BEGIN IMMEDIATE")?;
            conn.execute_batch(SCHEMA)?;
            conn.execute_batch("ALTER TABLE releves ADD COLUMN origine INTEGER NOT NULL DEFAULT 0")?;

            conn.execute_batch(&format!("PRAGMA user_version = {VERSION_SCHEMA}; COMMIT;"))?;
        } else if v > VERSION_SCHEMA {
            return Err(Erreur(format!(
                "base créée par une version plus récente d'Evoli (schéma {v})"
            )));
        }
        if v < VERSION_SCHEMA || image.starts_with(b"SQLite") {
            let buffer = conn.serialize(rusqlite::MAIN_DB)?;
            let scelle = cle.traiter(&buffer, true)?;
            if cle.traiter(&scelle, false)?.as_slice() != &*buffer {
                return Err(Erreur("Vérification du coffre impossible".into()));
            }
            coffre::ecrire(&chemin, &scelle, !image.is_empty())?;
            image = scelle;
        }
        Ok(Self {
            conn,
            chemin,
            cle,
            image,
        })
    }

    /// Ne publie la nouvelle connexion qu’après remplacement atomique du fichier.
    fn modifier(&mut self, operation: impl FnOnce(&mut Connection) -> Resultat<()>) -> Resultat<()> {
        let _lock = coffre::verrou(self.chemin.parent().unwrap())?;
        let image = coffre::lire(&self.chemin)?;
        let mut conn = coffre::memoire(&self.cle.traiter(&image, false)?)?;
        if image != self.image {
            self.conn = conn;
            return Err(Erreur(
                "Une autre fenêtre a modifié la base. Fermez puis rouvrez Evoli.".into(),
            ));
        }
        operation(&mut conn)?;
        let chiffre = self.cle.traiter(&conn.serialize(rusqlite::MAIN_DB)?, true)?;
        coffre::ecrire(&self.chemin, &chiffre, true)?;
        self.image = chiffre;
        self.conn = conn;
        Ok(())
    }

    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    pub fn charger(&self) -> Resultat<Portefeuille> {
        let mut p = Portefeuille::default();
        let droits: std::collections::BTreeMap<u32, u32> =
            serde_json::from_str(&self.lire("parts_usufruit")?.unwrap_or_else(|| "{}".into()))
                .map_err(|e| Erreur(e.to_string()))?;
        if droits.values().any(|&v| v > 10000) {
            return Err(Erreur("Part d’usufruit invalide".into()));
        }
        let mut st = self.conn.prepare(
            "SELECT id, nom, etablissement, nature, quote_part, ouvert_le, clos_le, versement_programme, usufruitiers, note
             FROM comptes ORDER BY id",
        )?;
        let comptes = st.query_map([], |r| {
            let nature: String = r.get(3)?;
            let clos: Option<String> = r.get(6)?;
            let usu: String = r.get(8)?;
            Ok(Compte {
                id: r.get(0)?,
                part_premier: droits.get(&r.get::<_, u32>(0)?).copied(),
                nom: r.get(1)?,
                etablissement: r.get(2)?,
                nature: nature_depuis(&nature).unwrap_or(Nature::Autre),
                quote_part: r.get(4)?,
                ouvert_le: date(&r.get::<_, String>(5)?)?,
                clos_le: clos.as_deref().map(date).transpose()?,
                versement_programme: Cents(r.get(7)?),
                usufruitiers: usu
                    .split(';')
                    .filter(|s| !s.is_empty())
                    .map(date)
                    .collect::<Result<_, _>>()?,
                note: r.get(9)?,
            })
        })?;
        for c in comptes {
            p.comptes.push(c?);
        }
        let mut st = self
            .conn
            .prepare("SELECT compte, date, valeur, verse, fonds_euros, valeur_forcee, origine FROM releves")?;
        let releves = st.query_map([], |r| {
            Ok(Releve {
                origine: match r.get::<_, i64>(6)? {
                    1 => evoli_core::Origine::Programme,
                    2 => evoli_core::Origine::Confirme,
                    3 => evoli_core::Origine::Reconstitue,
                    4 => evoli_core::Origine::Deduit,
                    _ => evoli_core::Origine::Inconnue,
                },
                compte: r.get(0)?,
                date: date(&r.get::<_, String>(1)?)?,
                valeur: Cents(r.get(2)?),
                verse: Cents(r.get(3)?),
                fonds_euros: r.get::<_, Option<i64>>(4)?.map(Cents),
                valeur_forcee: r.get::<_, Option<i64>>(5)?.map(Cents),
            })
        })?;
        for r in releves {
            p.releves.push(r?);
        }
        let mut st = self
            .conn
            .prepare("SELECT compte, annee, loyers, charges FROM locatif")?;
        let loc = st.query_map([], |r| {
            Ok(Locatif {
                compte: r.get(0)?,
                annee: r.get(1)?,
                loyers: Cents(r.get(2)?),
                charges: Cents(r.get(3)?),
            })
        })?;
        for l in loc {
            p.locatif.push(l?);
        }
        Ok(p)
    }

    /// Réécrit tout le portefeuille dans une seule transaction.
    pub fn sauver(&mut self, p: &Portefeuille) -> Resultat<()> {
        self.valider(p, None)
    }
    pub fn lire(&self, cle: &str) -> Resultat<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row("SELECT valeur FROM options WHERE cle=?1", [cle], |r| r.get(0))
            .optional()?)
    }
    pub fn ecrire(&mut self, cle: &str, valeur: &str) -> Resultat<()> {
        self.modifier(|conn| {
            conn.execute("INSERT OR REPLACE INTO options VALUES (?1,?2)", params![cle, valeur])?;
            Ok(())
        })
    }
    pub fn versions(&self) -> Resultat<Vec<(i64, String)>> {
        let mut st = self.conn.prepare("SELECT id,instant FROM revisions ORDER BY id DESC")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
    pub fn revision(&self, id: i64) -> Resultat<Portefeuille> {
        let s: String = self
            .conn
            .query_row("SELECT contenu FROM revisions WHERE id=?1", [id], |r| r.get(0))?;
        serde_json::from_str(&s).map_err(|e| Erreur(e.to_string()))
    }
    pub fn valider(&mut self, p: &Portefeuille, brouillon: Option<&str>) -> Resultat<()> {
        self.valider_ensemble(p, brouillon, None)
    }
    pub fn archive_verifiee(&self, chemin: &Path) -> Resultat<()> {
        self.archive(chemin)?;
        let bytes = coffre::lire(chemin)?;
        if bytes != self.image {
            return Err(Erreur("Copie différente de la base".into()));
        }
        coffre::verifier(&self.cle.traiter(&bytes, false)?)
    }
    pub fn importer_vide(&mut self, p: &Portefeuille, profil: &str, feuilles: &str) -> Resultat<()> {
        let actuel = self.charger()?;
        if !actuel.comptes.is_empty()
            || !actuel.releves.is_empty()
            || !actuel.locatif.is_empty()
            || self.lire("classeur_import")?.is_some()
        {
            return Err(Erreur("Import initial réservé à une base vide.".into()));
        }
        self.valider_ensemble(p, None, Some((profil, feuilles)))
    }
    pub fn completer(&mut self, p: &Portefeuille, profil: &str, feuilles: &str) -> Resultat<()> {
        let ancien = self.charger()?;
        let mut attendus = ancien.comptes.clone();
        for (c, n) in attendus.iter_mut().zip(&p.comptes) {
            if c.nature == Nature::NuePropriete && c.part_premier.is_none() && c.usufruitiers.len() == 2 {
                c.part_premier = n.part_premier;
            }
        }
        if attendus != p.comptes
            || ancien.locatif != p.locatif
            || ancien.releves.iter().any(|r| {
                !p.releves.iter().any(|v| {
                    v == r
                        || (r.origine == evoli_core::Origine::Inconnue && v.origine == evoli_core::Origine::Deduit && {
                            let mut x = r.clone();
                            x.origine = v.origine;
                            &x == v
                        })
                })
            })
        {
            return Err(Erreur("Modification de données existantes refusée".into()));
        }
        self.valider_ensemble(p, None, Some((profil, feuilles)))
    }
    fn valider_ensemble(
        &mut self,
        p: &Portefeuille,
        brouillon: Option<&str>,
        import: Option<(&str, &str)>,
    ) -> Resultat<()> {
        let ancien = serde_json::to_string(&self.charger()?).map_err(|e| Erreur(e.to_string()))?;
        self.modifier(|conn|{
        let tx=conn.transaction()?;
        let droits:std::collections::BTreeMap<u32,u32>=p.comptes.iter().filter_map(|c|c.part_premier.map(|w|(c.id,w))).collect();
        if p.comptes.iter().any(|c|c.part_premier.is_some_and(|w|w>10000||c.nature!=Nature::NuePropriete||c.usufruitiers.len()!=2)){return Err(Erreur("Répartition des usufruits invalide".into()))}
        tx.execute("INSERT OR REPLACE INTO options(cle,valeur) VALUES ('parts_usufruit',?1)",[serde_json::to_string(&droits).map_err(|e|Erreur(e.to_string()))?])?;
        tx.execute("INSERT INTO revisions(contenu) VALUES (?1)", [ancien])?;
        if let Some((profil,feuilles))=import {
            tx.execute("INSERT OR REPLACE INTO options(cle,valeur) VALUES ('profil',?1)",[profil])?;
            tx.execute("INSERT OR REPLACE INTO options(cle,valeur) VALUES ('classeur_import',?1)",[feuilles])?;
        }
        if let Some(cle) = brouillon {
            tx.execute("DELETE FROM options WHERE cle=?1", [cle])?;
        }
        tx.execute_batch("DELETE FROM releves; DELETE FROM locatif; DELETE FROM comptes;")?;
        {
            let mut st = tx.prepare(
                "INSERT INTO comptes (id, nom, etablissement, nature, quote_part, ouvert_le, clos_le, versement_programme, usufruitiers, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for c in &p.comptes {
                let usu: Vec<String> = c.usufruitiers.iter().map(|d| d.to_string()).collect();
                st.execute(params![
                    c.id,
                    c.nom,
                    c.etablissement,
                    nature_code(c.nature),
                    c.quote_part,
                    c.ouvert_le.to_string(),
                    c.clos_le.map(|d| d.to_string()),
                    c.versement_programme.0,
                    usu.join(";"),
                    c.note
                ])?;
            }
            let mut st = tx.prepare(
                "INSERT INTO releves (compte, date, valeur, verse, fonds_euros, valeur_forcee, origine) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for r in &p.releves {
                st.execute(params![
                    r.compte,
                    r.date.to_string(),
                    r.valeur.0,
                    r.verse.0,
                    r.fonds_euros.map(|c| c.0),
                    r.valeur_forcee.map(|c| c.0),
                    r.origine as i64
                ])?;
            }
            let mut st = tx.prepare("INSERT INTO locatif (compte, annee, loyers, charges) VALUES (?1, ?2, ?3, ?4)")?;
            for l in &p.locatif {
                st.execute(params![l.compte, l.annee, l.loyers.0, l.charges.0])?;
            }
        }
        tx.commit()?;
        Ok(())})
    }
}

impl Store {
    pub fn archive(&self, chemin: &Path) -> Resultat<()> {
        if chemin.exists() {
            return Err(Erreur("Le fichier existe déjà.".into()));
        }
        coffre::ecrire(chemin, &self.image, false)
    }
}

#[test]
fn migrer_v1_et_annuler() {
    let dir = std::env::temp_dir().join(format!("evoli-migration-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let conn = Connection::open(dir.join(NOM_BASE)).unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn.execute_batch(
        "PRAGMA user_version=1;
    INSERT INTO comptes VALUES (1,'PEA','test','pea',10000,'2020-01-01',NULL,0,'','');
    INSERT INTO releves VALUES (1,'2024-01-01',12345,0,NULL,NULL);",
    )
    .unwrap();
    drop(conn);
    let mut st = Store::ouvrir(&dir).unwrap();
    let avant = st.charger().unwrap();
    assert_eq!(avant.releves[0].origine, evoli_core::Origine::Inconnue);
    st.sauver(&Portefeuille::default()).unwrap();
    assert_eq!(avant, st.revision(1).unwrap());
    st.sauver(&avant).unwrap();
    let mut invalide = avant.clone();
    invalide.releves.push(avant.releves[0].clone());
    assert!(st.sauver(&invalide).is_err());
    assert_eq!(st.versions().unwrap().len(), 2);
    assert_eq!(st.charger().unwrap(), avant);
    st.archive(&dir.join("copie.db")).unwrap();
    assert_eq!(
        coffre::memoire(
            &st.cle
                .traiter(&std::fs::read(dir.join("copie.db")).unwrap(), false)
                .unwrap()
        )
        .unwrap()
        .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
        .unwrap(),
        "ok"
    );
    drop(st);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn deux_fenetres_ne_peuvent_pas_ecraser_les_modifications() {
    let dir = std::env::temp_dir().join(format!("evoli-collision-{}", std::process::id()));
    let mut a = Store::ouvrir(&dir).unwrap();
    let mut b = Store::ouvrir(&dir).unwrap();
    let mut p = Portefeuille::default();
    p.comptes
        .push(Compte::new(1, "Livret", "", Nature::Livret, Date::ymd(2026, 1, 1)));
    a.sauver(&p).unwrap();
    assert!(b.sauver(&Portefeuille::default()).is_err());
    assert_eq!(b.charger().unwrap(), p);
    drop((a, b));
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(test)]
mod tests_coffre {
    use super::*;
    use std::fs;

    #[test]
    fn migration_copies_et_restauration() {
        let dir = std::env::temp_dir().join(format!("evoli-chiffre-{}", std::process::id()));
        let copies = dir.join(DOSSIER_SAUVEGARDES);
        fs::create_dir_all(&copies).unwrap();
        let base = dir.join(NOM_BASE);
        let ancien = copies.join("patrimoine_2025.db");
        let conn = Connection::open(&base).unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn.execute_batch("PRAGMA user_version=1; INSERT INTO options VALUES('profil','secret_fictif')")
            .unwrap();
        drop(conn);
        fs::copy(&base, &ancien).unwrap();
        let mut st = Store::ouvrir_avec_cle(&dir, [8; 32], Some("2026")).unwrap();
        assert_eq!(st.lire("profil").unwrap().unwrap(), "secret_fictif");
        st.ecrire("brouillon", "secret_fictif").unwrap();
        let archive = dir.join("archive.db");
        st.archive(&archive).unwrap();
        assert!(st.archive(&archive).is_err());
        let restauration = dir.join("restauration");
        fs::create_dir_all(&restauration).unwrap();
        for p in [base, ancien, copies.join("patrimoine_2026.db"), archive] {
            let bytes = fs::read(&p).unwrap();
            assert!(bytes.starts_with(b"EVOLI001"));
            assert!(!bytes.windows(13).any(|w| w == b"secret_fictif"));
            fs::copy(p, restauration.join(NOM_BASE)).unwrap();
            assert_eq!(
                Store::ouvrir(&restauration).unwrap().lire("profil").unwrap().unwrap(),
                "secret_fictif"
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn erreur_de_cle_ou_alteration_sans_ecrasement() {
        let dir = std::env::temp_dir().join(format!("evoli-integrite-{}", std::process::id()));
        let mut st = Store::ouvrir(&dir).unwrap();
        st.ecrire("profil", "exemple").unwrap();
        let base = dir.join(NOM_BASE);
        let mut bytes = fs::read(&base).unwrap();
        assert!(Store::ouvrir_avec_cle(&dir, [9; 32], Some("test")).is_err());
        assert_eq!(fs::read(&base).unwrap(), bytes);
        bytes[38] ^= 1;
        fs::write(&base, &bytes).unwrap();
        assert!(Store::ouvrir(&dir).is_err());
        assert!(st.ecrire("profil", "nouveau").is_err());
        assert_eq!(fs::read(&base).unwrap(), bytes);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn interruption_ecriture_conserve_etat() {
        let dir = std::env::temp_dir().join(format!("evoli-interruption-{}", std::process::id()));
        let mut st = Store::ouvrir(&dir).unwrap();
        st.ecrire("profil", "avant").unwrap();
        fs::write(dir.join(format!("patrimoine.db.{}.tmp", std::process::id())), b"").unwrap();
        assert!(st.ecrire("profil", "apres").is_err());
        for v in [st, Store::ouvrir(&dir).unwrap()] {
            assert_eq!(v.lire("profil").unwrap().unwrap(), "avant");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_temp(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("evoli-test-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn exemple() -> Portefeuille {
        let mut p = Portefeuille::default();
        let mut np = Compte::new(1, "Maison", "Démembrement", Nature::NuePropriete, Date::ymd(2020, 1, 1));
        np.quote_part = 5_000;
        np.usufruitiers = vec![Date::ymd(1950, 3, 1), Date::ymd(1956, 9, 20)];
        np.note = "note « accentuée »".into();
        let mut av = Compte::new(
            2,
            "Assurance vie",
            "Assureur",
            Nature::AssuranceVie,
            Date::ymd(2021, 5, 2),
        );
        av.versement_programme = Cents(20_000);
        av.clos_le = Some(Date::ymd(2026, 1, 31));
        p.comptes = vec![np, av];
        let mut r = Releve::new(1, Date::ymd(2025, 12, 31), Cents(40_000_000), Cents::ZERO);
        r.valeur_forcee = Some(Cents(12));
        p.releves.push(r);
        let mut r = Releve::new(2, Date::ymd(2025, 12, 31), Cents(123_456), Cents(-500));
        r.fonds_euros = Some(Cents(100));
        p.releves.push(r);
        p.locatif.push(Locatif {
            compte: 1,
            annee: 2025,
            loyers: Cents(1),
            charges: Cents(2),
        });
        p
    }

    fn trie(mut p: Portefeuille) -> Portefeuille {
        p.releves.sort_by_key(|r| (r.compte, r.date));
        p
    }

    #[test]
    fn aller_retour_complet() {
        let d = dossier_temp("aller-retour");
        let p = exemple();
        Store::ouvrir(&d).unwrap().sauver(&p).unwrap();
        let q = Store::ouvrir(&d).unwrap().charger().unwrap();
        assert_eq!(trie(q), trie(p));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sauver_remplace_tout() {
        let d = dossier_temp("remplace");
        let mut s = Store::ouvrir(&d).unwrap();
        s.sauver(&exemple()).unwrap();
        s.sauver(&Portefeuille::default()).unwrap();
        assert_eq!(s.charger().unwrap(), Portefeuille::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sauvegardes_tournantes() {
        let d = dossier_temp("sauvegardes");
        assert!(coffre::preparer(&d, &coffre::Cle([8; 32]), Some(("x", 3)))
            .unwrap()
            .is_none());
        Store::ouvrir(&d).unwrap().sauver(&exemple()).unwrap();
        for i in 0..5 {
            coffre::preparer(&d, &coffre::Cle([8; 32]), Some((&format!("2026-12-0{i}_10-00-00"), 3))).unwrap();
        }
        let mut noms: Vec<String> = std::fs::read_dir(d.join(DOSSIER_SAUVEGARDES))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        noms.sort();
        assert_eq!(noms.len(), 3);
        assert_eq!(noms[0], "patrimoine_2026-12-02_10-00-00.db");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn codes_de_nature_stables() {
        for n in Nature::TOUTES {
            assert_eq!(nature_depuis(nature_code(n)), Some(n));
        }
    }
}
