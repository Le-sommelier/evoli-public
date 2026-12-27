//! Frontière native. Le callback PDF est synchrone et les octets sont copiés avant le retour.
use std::ffi::{c_char, CString};
unsafe extern "C" {
    fn ev_pdf(
        year: i32,
        text: *const c_char,
        receive: extern "C" fn(*mut std::ffi::c_void, *const u8, usize),
        handle: *mut std::ffi::c_void,
    );
    fn ev_auth(start: i32) -> i32;
    fn ev_notif(day: i32, done: i32) -> i32;
}
pub fn pdf(y: i32, text: &str) -> Result<Vec<u8>, String> {
    let s = CString::new(text).map_err(|_| "Texte invalide")?;
    if text.lines().count() < 3 {
        return Err("Bilan incomplet".into());
    }
    let mut data = vec![];
    extern "C" fn receive(out: *mut std::ffi::c_void, p: *const u8, len: usize) {
        if !p.is_null() && len > 0 {
            unsafe { (*out.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(p, len)) }
        }
    }
    unsafe { ev_pdf(y, s.as_ptr(), receive, (&mut data as *mut Vec<u8>).cast()) }
    if data.starts_with(b"%PDF") {
        Ok(data)
    } else {
        Err("Impossible de générer le bilan".into())
    }
}
pub fn auth(start: bool) -> i32 {
    unsafe { ev_auth(start as i32) }
}
pub fn notif(day: i32, done: bool) -> i32 {
    unsafe { ev_notif(day, done as i32) }
}

#[test]
fn bilan_pdf() {
    let fichier = pdf(
        2026,
        "Du 31/01 au 30/11\nPatrimoine net   100 €\nVariation   +5 €\nMars    +3 €",
    )
    .unwrap();
    assert!(fichier.len() > 1000 && fichier.windows(5).any(|s| s == b"%%EOF"));
}

pub fn choisir(dossier: bool) -> Option<String> {
    unsafe extern "C" {
        fn ev_choix(folder: i32, dest: *mut c_char, cap: usize) -> i32;
    }
    let mut buffer = [0; 4096];
    if unsafe { ev_choix(dossier as i32, buffer.as_mut_ptr(), buffer.len()) } == 0 {
        return None;
    }
    Some(
        unsafe { std::ffi::CStr::from_ptr(buffer.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    )
}
