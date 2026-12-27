//! SQLite en mémoire. Seules les enveloppes authentifiées sont écrites sur disque.
use super::*;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
};
const MAGIC: &[u8] = b"EVOLI001";
const SQLITE: &[u8] = b"SQLite format 3\0";
unsafe extern "C" {
    fn evoli_key(create: i32, dst: *mut u8) -> i32;
    fn evoli_gcm(seal: i32, key: *const u8, src: *const u8, n: usize, dst: *mut u8, capacity: usize) -> i32;
}
pub struct Cle(pub [u8; 32]);
impl Drop for Cle {
    fn drop(&mut self) {
        for octet in &mut self.0 {
            unsafe { std::ptr::write_volatile(octet, 0) }
        }
    }
}
impl Cle {
    pub fn trousseau(creer: bool) -> Resultat<Self> {
        let mut cle = Self([0; 32]);
        // Le pont Swift écrit exactement 32 octets en cas de succès.
        let code = unsafe { evoli_key(creer.into(), cle.0.as_mut_ptr()) };
        if code != 0 {
            return Err(Erreur(format!(
                "Clé Evoli inaccessible dans le Trousseau ({code}). Restaurez la clé d’origine avant de continuer."
            )));
        }
        Ok(cle)
    }
    pub fn traiter(&self, source: &[u8], chiffrer: bool) -> Resultat<Vec<u8>> {
        let taille = if chiffrer {
            source.len().checked_add(36)
        } else {
            source.len().checked_sub(36)
        }
        .ok_or_else(|| Erreur("Taille de coffre invalide".into()))?;
        let mut dst = vec![0; taille];
        // Tampons distincts, longueurs validées des deux côtés du pont.
        let code = unsafe {
            evoli_gcm(
                chiffrer.into(),
                self.0.as_ptr(),
                source.as_ptr(),
                source.len(),
                dst.as_mut_ptr(),
                taille,
            )
        };
        if code != 0 {
            return Err(Erreur(
                "Clé incorrecte ou fichier endommagé. Ouverture interrompue.".into(),
            ));
        }
        Ok(dst)
    }
}
pub fn verrou(dir: &Path) -> Resultat<File> {
    fs::create_dir_all(dir)?;
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(".evoli.lock"))?;
    f.lock()?;
    Ok(f)
}
pub fn lire(path: &Path) -> Resultat<Vec<u8>> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(Erreur("Lien symbolique refusé".into()));
    }
    for ext in ["db-wal", "db-shm", "db-journal"] {
        if path.with_extension(ext).try_exists()? {
            return Err(Erreur(
                "Journal SQLite présent. Fermez l’ancienne version et vérifiez la base avant migration.".into(),
            ));
        }
    }
    Ok(fs::read(path)?)
}
pub fn memoire(data: &[u8]) -> Resultat<Connection> {
    let mut conn = Connection::open_in_memory()?;
    if !data.is_empty() {
        conn.deserialize_read_exact(rusqlite::MAIN_DB, data, data.len(), false)?;
    }
    conn.execute_batch(
        "PRAGMA temp_store=MEMORY; PRAGMA journal_mode=MEMORY; PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;",
    )?;
    Ok(conn)
}
pub fn verifier(data: &[u8]) -> Resultat<()> {
    if !data.starts_with(SQLITE) {
        return Err(Erreur("Format de base inconnu".into()));
    }
    let conn = memoire(data)?;
    let etat: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if etat != "ok" {
        return Err(Erreur("Base SQLite endommagée".into()));
    }
    conn.prepare("SELECT id FROM comptes LIMIT 0")?;
    conn.prepare("SELECT compte FROM releves LIMIT 0")?;
    Ok(())
}
pub fn ecrire(path: &Path, data: &[u8], remplacer: bool) -> Resultat<()> {
    if !data.starts_with(MAGIC) {
        return Err(Erreur("Écriture non chiffrée refusée".into()));
    }
    let tmp = path.with_extension(format!("db.{}.tmp", std::process::id()));
    let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    let resultat = (|| -> Resultat<()> {
        f.write_all(data)?;
        f.sync_all()?;
        if remplacer {
            fs::rename(&tmp, path)?;
        } else {
            fs::hard_link(&tmp, path)?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    resultat
}
fn copies(dir: &Path) -> Resultat<Vec<PathBuf>> {
    let dest = dir.join(DOSSIER_SAUVEGARDES);
    if !dest.try_exists()? {
        return Ok(vec![]);
    }
    if fs::symlink_metadata(&dest)?.file_type().is_symlink() {
        return Err(Erreur("Dossier de sauvegarde invalide".into()));
    }
    let mut liste = vec![];
    for e in fs::read_dir(dest)? {
        let p = e?.path();
        if p.file_name()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.starts_with("patrimoine_") && x.ends_with(".db"))
        {
            liste.push(p)
        }
    }
    liste.sort();
    Ok(liste)
}
pub fn cle_locale(dir: &Path) -> Resultat<Cle> {
    let base = dir.join(NOM_BASE);
    let mut fichiers = copies(dir)?;
    if base.try_exists()? {
        fichiers.push(base)
    }
    let mut creer = true;
    for f in fichiers {
        if !lire(&f)?.starts_with(SQLITE) {
            creer = false;
            break;
        }
    }
    Cle::trousseau(creer)
}
pub fn preparer(dir: &Path, cle: &Cle, backup: Option<(&str, usize)>) -> Resultat<Option<(Vec<u8>, Vec<u8>)>> {
    let base = dir.join(NOM_BASE);
    let mut copies = copies(dir)?;
    let mut etat = None;
    if base.try_exists()? {
        let bytes = lire(&base)?;
        let clair = if bytes.starts_with(SQLITE) {
            bytes.clone()
        } else {
            cle.traiter(&bytes, false)?
        };
        verifier(&clair)?;
        etat = Some((bytes, clair));
    }
    // Une conversion interrompue peut reprendre fichier par fichier.
    for p in &copies {
        let bytes = lire(p)?;
        if bytes.starts_with(SQLITE) {
            verifier(&bytes)?;
            let scelle = cle.traiter(&bytes, true)?;
            if cle.traiter(&scelle, false)? != bytes {
                return Err(Erreur("Conversion interrompue".into()));
            }
            ecrire(p, &scelle, true)?;
        } else if !bytes.starts_with(MAGIC) {
            return Err(Erreur("Sauvegarde inconnue".into()));
        }
    }
    if let Some((_, clair)) = &etat {
        if let Some((date, garder)) = backup {
            let dest = dir.join(DOSSIER_SAUVEGARDES);
            fs::create_dir_all(&dest)?;
            let mut cible = dest.join(format!("patrimoine_{date}.db"));
            let mut i = 0;
            while cible.try_exists()? {
                i += 1;
                cible = dest.join(format!("patrimoine_{date}_{i:04}.db"));
            }
            let chiffre = cle.traiter(clair, true)?;
            ecrire(&cible, &chiffre, false)?;
            if cle.traiter(&lire(&cible)?, false)? != *clair {
                return Err(Erreur("Copie non vérifiée".into()));
            }
            while copies.len() >= garder.max(1) {
                fs::remove_file(copies.remove(0))?;
            }
        }
    }
    Ok(etat)
}
