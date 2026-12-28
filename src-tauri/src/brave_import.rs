//! Import aus Brave: Lesezeichen, Verlauf, Passwoerter und Cookies (= angemeldete Sitzungen).
//!
//! Brave speichert (wie Chrome) seine Daten in SQLite-Dateien. Wir lesen Kopien davon (Brave darf offen bleiben),
//! entschluesseln Passwoerter und Cookies mit dem Windows-Benutzerschluessel (DPAPI) + AES-GCM und schreiben alles in
//! Crusts eigenen Datenordner. Passwoerter werden dort wieder mit DPAPI geschuetzt. Nichts verlaesst den Rechner.
//! Cookies mit "v20"-Verschluesselung (App-Bound) kann nur Brave selbst lesen, die ueberspringen wir.
#![cfg(windows)]

use std::{
    ffi::{c_char, c_int, c_void, CString},
    fs,
    path::{Path, PathBuf},
    ptr::null_mut,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::*,
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    },
};

// ================================================================ Mini-SQLite ueber winsqlite3.dll (in Windows enthalten)

type Open = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type Prepare = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type Step = unsafe extern "C" fn(*mut c_void) -> c_int;
type ColText = unsafe extern "C" fn(*mut c_void, c_int) -> *const u8;
type ColBytes = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ColInt = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
type Done = unsafe extern "C" fn(*mut c_void) -> c_int;

struct Sql {
    open: Open,
    prepare: Prepare,
    step: Step,
    text: ColText,
    blob: ColText,
    bytes: ColBytes,
    int: ColInt,
    finalize: Done,
    close: Done,
}

fn sql() -> Result<Sql, String> {
    unsafe {
        let lib = LoadLibraryW(w!("winsqlite3.dll")).map_err(|_| "winsqlite3.dll fehlt in Windows".to_string())?;
        macro_rules! f {
            ($n:literal) => {
                std::mem::transmute(GetProcAddress(lib, windows::core::s!($n)).ok_or(concat!("SQLite-Funktion fehlt: ", $n))?)
            };
        }
        Ok(Sql {
            open: f!("sqlite3_open_v2"),
            prepare: f!("sqlite3_prepare_v2"),
            step: f!("sqlite3_step"),
            text: f!("sqlite3_column_text"),
            blob: f!("sqlite3_column_blob"),
            bytes: f!("sqlite3_column_bytes"),
            int: f!("sqlite3_column_int64"),
            finalize: f!("sqlite3_finalize"),
            close: f!("sqlite3_close"),
        })
    }
}

enum Cell {
    Text(String),
    Blob(Vec<u8>),
    Int(i64),
}
impl Cell {
    fn s(&self) -> String {
        match self {
            Cell::Text(t) => t.clone(),
            Cell::Blob(b) => String::from_utf8_lossy(b).to_string(),
            Cell::Int(i) => i.to_string(),
        }
    }
    fn i(&self) -> i64 {
        match self {
            Cell::Int(i) => *i,
            Cell::Text(t) => t.parse().unwrap_or(0),
            _ => 0,
        }
    }
    fn b(&self) -> Vec<u8> {
        match self {
            Cell::Blob(b) => b.clone(),
            Cell::Text(t) => t.clone().into_bytes(),
            _ => vec![],
        }
    }
}

/// Fuehrt `query` auf einer Kopie der Datenbank aus. `kinds`: pro Spalte 't' Text, 'b' Blob, 'i' Zahl.
fn query(db: &Path, tmp: &Path, query: &str, kinds: &str) -> Result<Vec<Vec<Cell>>, String> {
    let copy = tmp.join(format!("{}.copy", db.file_name().and_then(|n| n.to_str()).unwrap_or("db")));
    fs::copy(db, &copy).map_err(|e| format!("{} lässt sich nicht lesen ({e}). Schließe Brave und versuche es noch einmal.", db.display()))?;
    for ext in ["-wal", "-journal"] {
        let mut src = db.as_os_str().to_owned();
        src.push(ext);
        let mut dst = copy.as_os_str().to_owned();
        dst.push(ext);
        if Path::new(&src).exists() {
            let _ = fs::copy(&src, &dst);
        }
    }
    let s = sql()?;
    let path = CString::new(copy.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let q = CString::new(query).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    unsafe {
        let mut h: *mut c_void = null_mut();
        if (s.open)(path.as_ptr(), &mut h, 1, std::ptr::null()) != 0 {
            return Err("Datenbank lässt sich nicht öffnen".into());
        }
        let mut st: *mut c_void = null_mut();
        if (s.prepare)(h, q.as_ptr(), -1, &mut st, null_mut()) != 0 {
            (s.close)(h);
            return Err("Datenbank hat ein unerwartetes Format".into());
        }
        while (s.step)(st) == 100 {
            let mut row = Vec::new();
            for (i, k) in kinds.chars().enumerate() {
                let i = i as c_int;
                row.push(match k {
                    'i' => Cell::Int((s.int)(st, i)),
                    'b' => {
                        let n = (s.bytes)(st, i) as usize;
                        let p = (s.blob)(st, i);
                        Cell::Blob(if p.is_null() || n == 0 { vec![] } else { std::slice::from_raw_parts(p, n).to_vec() })
                    }
                    _ => {
                        let n = (s.bytes)(st, i) as usize;
                        let p = (s.text)(st, i);
                        Cell::Text(if p.is_null() { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).to_string() })
                    }
                });
            }
            rows.push(row);
        }
        (s.finalize)(st);
        (s.close)(h);
    }
    for ext in ["", "-wal", "-journal"] {
        let mut p = copy.as_os_str().to_owned();
        p.push(ext);
        let _ = fs::remove_file(p);
    }
    Ok(rows)
}

// ================================================================ Krypto (DPAPI + AES-GCM ueber Windows CNG)

fn b64d(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

fn b64e(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, 0, &mut out).ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut c_void)));
        Some(v)
    }
}

fn dpapi_protect(data: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, None, None, None, None, 0, &mut out).ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut c_void)));
        Some(v)
    }
}

/// AES-256-GCM: `blob` = nonce(12) + chiffrat + tag(16).
fn aes_gcm_open(key: &[u8], blob: &[u8]) -> Option<Vec<u8>> {
    if key.len() != 32 || blob.len() < 12 + 16 {
        return None;
    }
    let (nonce, rest) = blob.split_at(12);
    let (ct, tag) = rest.split_at(rest.len() - 16);
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_AES_ALGORITHM, PCWSTR::null(), BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)).is_err() {
            return None;
        }
        let mode: Vec<u8> = "ChainingModeGCM\0".encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let mut result = None;
        if BCryptSetProperty(alg.into(), BCRYPT_CHAINING_MODE, &mode, 0).is_ok() {
            let mut k = BCRYPT_KEY_HANDLE::default();
            if BCryptGenerateSymmetricKey(alg, &mut k, None, key, 0).is_ok() {
                let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
                    cbSize: std::mem::size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
                    dwInfoVersion: 1,
                    pbNonce: nonce.as_ptr() as *mut u8,
                    cbNonce: nonce.len() as u32,
                    pbTag: tag.as_ptr() as *mut u8,
                    cbTag: tag.len() as u32,
                    ..Default::default()
                };
                let mut out = vec![0u8; ct.len()];
                let mut n = 0u32;
                let st = BCryptDecrypt(k, Some(ct), Some(&info as *const _ as *const c_void), None, Some(&mut out), &mut n, BCRYPT_FLAGS(0));
                if st.is_ok() {
                    out.truncate(n as usize);
                    result = Some(out);
                }
                let _ = BCryptDestroyKey(k);
            }
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        result
    }
}

/// Wert aus einer Brave-Datenbank entschluesseln. `None` = nicht moeglich (z. B. v20 / App-Bound).
fn decrypt(key: &Option<Vec<u8>>, blob: &[u8]) -> Option<Vec<u8>> {
    if blob.len() > 3 && (&blob[..3] == b"v10" || &blob[..3] == b"v11") {
        return aes_gcm_open(key.as_ref()?, &blob[3..]);
    }
    if blob.len() > 3 && &blob[..3] == b"v20" {
        return None;
    }
    dpapi_unprotect(blob)
}

fn master_key(user_data: &Path) -> Option<Vec<u8>> {
    let t = fs::read_to_string(user_data.join("Local State")).ok()?;
    let j: serde_json::Value = serde_json::from_str(&t).ok()?;
    let enc = b64d(j["os_crypt"]["encrypted_key"].as_str()?);
    dpapi_unprotect(enc.strip_prefix(b"DPAPI")?)
}

// ================================================================ Ablage in Crust

#[derive(Serialize, Deserialize, Clone)]
pub struct Bookmark {
    title: String,
    url: String,
    folder: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct HistoryItem {
    url: String,
    title: String,
    visits: i64,
    last: i64,
}
#[derive(Serialize, Deserialize, Clone)]
struct Login {
    origin: String,
    user: String,
    pw: String, // DPAPI-geschuetzt, Base64
}
#[derive(Serialize)]
pub struct LoginView {
    index: usize,
    origin: String,
    user: String,
}

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    crate::shields::data_dir(app).ok_or_else(|| "Kein Datenordner".to_string())
}
fn load<T: for<'de> Deserialize<'de>>(app: &AppHandle, name: &str) -> Vec<T> {
    dir(app).ok().and_then(|d| fs::read_to_string(d.join(name)).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
fn store<T: Serialize>(app: &AppHandle, name: &str, v: &T) -> Result<(), String> {
    // erst daneben schreiben, dann tauschen: ein Absturz mittendrin zerstoert die alte Datei nicht
    let path = dir(app)?.join(name);
    let tmp = path.with_extension("part");
    fs::write(&tmp, serde_json::to_string(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Lesen, aendern und schreiben der Lesezeichen nie gleichzeitig.
static MARKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Gleiche Seite trotz Anker oder Schraegstrich am Ende (wie `markKey` in script.js).
fn mark_key(url: &str) -> &str {
    url.split('#').next().unwrap_or(url).trim_end_matches('/')
}

/// Importierte Lesezeichen ergaenzen; in Crust angelegte bleiben erhalten.
fn merge_marks(old: Vec<Bookmark>, new: &[Bookmark]) -> Vec<Bookmark> {
    let known: std::collections::HashSet<&str> = new.iter().map(|b| mark_key(&b.url)).collect();
    let mut out: Vec<Bookmark> = old.into_iter().filter(|b| !known.contains(mark_key(&b.url))).collect();
    out.extend_from_slice(new);
    out
}

/// Stern: Lesezeichen anlegen oder entfernen. Antwort: ist die Seite jetzt ein Lesezeichen?
#[tauri::command]
pub async fn bookmark_toggle(app: AppHandle, url: String, title: String) -> Result<bool, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("Diese Seite kann kein Lesezeichen sein.".into());
    }
    let _guard = MARKS.lock().unwrap();
    let mut v: Vec<Bookmark> = load(&app, "bookmarks.json");
    let before = v.len();
    v.retain(|b| mark_key(&b.url) != mark_key(&url));
    let added = v.len() == before;
    if added {
        v.insert(0, Bookmark { title, url, folder: String::new() });
    }
    store(&app, "bookmarks.json", &v)?;
    Ok(added)
}

// ================================================================ Befehle

#[derive(Serialize)]
pub struct Profile {
    dir: String,
    name: String,
}

fn brave_root() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("BraveSoftware").join("Brave-Browser").join("User Data");
    p.is_dir().then_some(p)
}

#[tauri::command]
pub async fn import_detect() -> Result<Vec<Profile>, String> {
    let Some(root) = brave_root() else { return Ok(vec![]) };
    let names: serde_json::Value = fs::read_to_string(root.join("Local State")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut out = vec![];
    for e in fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
        let d = e.file_name().to_string_lossy().to_string();
        if (d == "Default" || d.starts_with("Profile ")) && e.path().join("History").exists() || e.path().join("Bookmarks").exists() && d.starts_with("Profile") {
            let name = names["profile"]["info_cache"][&d]["name"].as_str().unwrap_or(&d).to_string();
            out.push(Profile { dir: d, name });
        }
    }
    out.sort_by(|a, b| a.dir.cmp(&b.dir));
    Ok(out)
}

#[derive(Serialize, Default)]
pub struct Report {
    bookmarks: usize,
    history: usize,
    passwords: usize,
    cookies: usize,
    skipped: usize,
    errors: Vec<String>,
}

fn walk_bookmarks(n: &serde_json::Value, folder: &str, out: &mut Vec<Bookmark>) {
    match n["type"].as_str() {
        Some("url") => {
            if let Some(u) = n["url"].as_str().filter(|u| u.starts_with("http")) {
                out.push(Bookmark { title: n["name"].as_str().unwrap_or(u).to_string(), url: u.to_string(), folder: folder.to_string() });
            }
        }
        Some("folder") => {
            let name = n["name"].as_str().unwrap_or("");
            let f = if folder.is_empty() { name.to_string() } else { format!("{folder} / {name}") };
            for c in n["children"].as_array().into_iter().flatten() {
                walk_bookmarks(c, &f, out);
            }
        }
        _ => {}
    }
}

struct CookieRow {
    host: String,
    name: String,
    value: String,
    path: String,
    expires: f64,
    secure: bool,
    http_only: bool,
    same_site: i64,
}

#[tauri::command]
pub async fn import_brave(app: AppHandle, profile: String, what: Vec<String>) -> Result<Report, String> {
    if !(profile == "Default" || profile.starts_with("Profile ")) || profile.contains(['/', '\\', '.']) {
        return Err("ungültiges Profil".into());
    }
    let root = brave_root().ok_or("Brave wurde nicht gefunden.")?;
    let a = app.clone();
    let (report, cookies) = tauri::async_runtime::spawn_blocking(move || run_import(&a, &root, &profile, &what)).await.map_err(|e| e.to_string())?;
    // Cookies in die Webview-Sitzung einspielen (gemeinsames Profil aller Tabs)
    if !cookies.is_empty() {
        if let Some(ui) = app.get_webview("ui") {
            let _ = ui.with_webview(move |pw| unsafe { inject_cookies(&pw, &cookies) });
        }
    }
    Ok(report)
}

fn run_import(app: &AppHandle, root: &Path, profile: &str, what: &[String]) -> (Report, Vec<CookieRow>) {
    let mut rep = Report::default();
    let mut cookies = Vec::new();
    let p = root.join(profile);
    let want = |k: &str| what.iter().any(|w| w == k);
    let tmp = std::env::temp_dir();
    let key = master_key(root);

    if want("bookmarks") {
        match fs::read_to_string(p.join("Bookmarks")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
            Some(j) => {
                let mut v = Vec::new();
                for (_, root_node) in j["roots"].as_object().into_iter().flatten() {
                    if root_node.is_object() {
                        walk_bookmarks(root_node, "", &mut v);
                    }
                }
                rep.bookmarks = v.len();
                let _guard = MARKS.lock().unwrap();
                let v = merge_marks(load(app, "bookmarks.json"), &v);
                if let Err(e) = store(app, "bookmarks.json", &v) {
                    rep.errors.push(e);
                }
            }
            None => rep.errors.push("Lesezeichen nicht gefunden".into()),
        }
    }
    if want("history") {
        match query(&p.join("History"), &tmp, "SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT 30000", "ttii") {
            Ok(rows) => {
                let v: Vec<HistoryItem> = rows
                    .iter()
                    .filter(|r| r[0].s().starts_with("http"))
                    .map(|r| HistoryItem { url: r[0].s(), title: r[1].s(), visits: r[2].i(), last: r[3].i() / 1000 - 11_644_473_600_000 })
                    .collect();
                rep.history = v.len();
                if let Err(e) = store(app, "history.json", &v) {
                    rep.errors.push(e);
                }
            }
            Err(e) => rep.errors.push(format!("Verlauf: {e}")),
        }
    }
    if want("passwords") {
        match query(&p.join("Login Data"), &tmp, "SELECT origin_url, username_value, password_value FROM logins WHERE blacklisted_by_user = 0", "tbb") {
            Ok(rows) => {
                let mut v: Vec<Login> = Vec::new();
                for r in rows {
                    match decrypt(&key, &r[2].b()).and_then(|pw| dpapi_protect(&pw)) {
                        Some(enc) => v.push(Login { origin: r[0].s(), user: String::from_utf8_lossy(&r[1].b()).to_string(), pw: b64e(&enc) }),
                        None => rep.skipped += 1,
                    }
                }
                rep.passwords = v.len();
                if let Err(e) = store(app, "passwords.json", &v) {
                    rep.errors.push(e);
                }
            }
            Err(e) => rep.errors.push(format!("Passwörter: {e}")),
        }
    }
    if want("cookies") {
        let db = [p.join("Network").join("Cookies"), p.join("Cookies")].into_iter().find(|f| f.exists());
        match db {
            None => rep.errors.push("Cookies: Datei nicht gefunden".into()),
            Some(db) => match query(&db, &tmp, "SELECT host_key, name, encrypted_value, path, expires_utc, is_secure, is_httponly, samesite, value FROM cookies", "tbtiiiiit") {
                Ok(rows) => {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
                    for r in rows {
                        let enc = r[2].b();
                        let value = if enc.is_empty() { Some(r[8].s()) } else { decrypt(&key, &enc).map(|b| {
                            // Neuere Chromium-Versionen stellen dem Wert einen 32-Byte-Hash der Domain voran
                            let s = if b.len() > 32 && !b[..32].iter().all(|c| c.is_ascii_graphic()) { &b[32..] } else { &b[..] };
                            String::from_utf8_lossy(s).to_string()
                        }) };
                        let Some(value) = value else { rep.skipped += 1; continue };
                        let exp = r[4].i();
                        let expires = if exp == 0 { -1.0 } else { exp as f64 / 1e6 - 11_644_473_600.0 };
                        if expires > 0.0 && expires < now {
                            continue;
                        }
                        cookies.push(CookieRow { host: r[0].s(), name: r[1].s(), value, path: r[3].s(), expires, secure: r[5].i() != 0, http_only: r[6].i() != 0, same_site: r[7].i() });
                    }
                    rep.cookies = cookies.len();
                }
                Err(e) => rep.errors.push(format!("Cookies: {e}")),
            },
        }
    }
    (rep, cookies)
}

unsafe fn inject_cookies(pw: &tauri::webview::PlatformWebview, cookies: &[CookieRow]) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::{Interface, HSTRING};
    unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let Ok(c2) = core.cast::<ICoreWebView2_2>() else { return };
        let Ok(cm) = c2.CookieManager() else { return };
        for c in cookies {
            let Ok(ck) = cm.CreateCookie(&HSTRING::from(c.name.as_str()), &HSTRING::from(c.value.as_str()), &HSTRING::from(c.host.as_str()), &HSTRING::from(c.path.as_str())) else { continue };
            if c.expires > 0.0 {
                let _ = ck.SetExpires(c.expires);
            }
            let _ = ck.SetIsSecure(c.secure);
            let _ = ck.SetIsHttpOnly(c.http_only);
            let _ = ck.SetSameSite(match c.same_site {
                0 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
                2 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
                _ => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
            });
            let _ = cm.AddOrUpdateCookie(&ck);
        }
    }
}

// ---------------------------------------------------------------- Listen fuer die Einstellungen

#[tauri::command]
pub async fn bookmarks_list(app: AppHandle) -> Result<Vec<Bookmark>, String> {
    Ok(load(&app, "bookmarks.json"))
}

#[tauri::command]
pub async fn history_list(app: AppHandle, query: String, limit: usize) -> Result<Vec<HistoryItem>, String> {
    let q = query.to_lowercase();
    let v: Vec<HistoryItem> = load(&app, "history.json");
    Ok(v.into_iter().filter(|h| q.is_empty() || h.url.to_lowercase().contains(&q) || h.title.to_lowercase().contains(&q)).take(limit.min(500)).collect())
}

#[tauri::command]
pub async fn passwords_list(app: AppHandle) -> Result<Vec<LoginView>, String> {
    let v: Vec<Login> = load(&app, "passwords.json");
    Ok(v.into_iter().enumerate().map(|(index, l)| LoginView { index, origin: l.origin, user: l.user }).collect())
}

/// Ein einzelnes Passwort auf ausdrueckliche Anfrage entschluesseln.
#[tauri::command]
pub async fn password_reveal(app: AppHandle, index: usize) -> Result<String, String> {
    let v: Vec<Login> = load(&app, "passwords.json");
    let l = v.get(index).ok_or("nicht gefunden")?;
    let pw = dpapi_unprotect(&b64d(&l.pw)).ok_or("Entschlüsselung fehlgeschlagen")?;
    Ok(String::from_utf8_lossy(&pw).to_string())
}

// ---------------------------------------------------------------- Passwoerter per CSV (Brave: Einstellungen > Passwoerter > Exportieren)

fn parse_csv(t: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut q, mut it) = (false, t.trim_start_matches('\u{feff}').chars().peekable());
    while let Some(c) = it.next() {
        match (c, q) {
            ('"', true) if it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            ('"', _) => q = !q,
            (',', false) => row.push(std::mem::take(&mut cell)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

#[tauri::command]
pub async fn import_passwords_csv(app: AppHandle, text: String) -> Result<usize, String> {
    let rows = parse_csv(&text);
    let head: Vec<String> = rows.first().ok_or("Die Datei ist leer.")?.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.as_str()));
    let (iu, iuser, ipw) = (col(&["url", "origin", "origin_url"]), col(&["username", "user", "login"]), col(&["password"]));
    let (Some(iu), Some(iuser), Some(ipw)) = (iu, iuser, ipw) else { return Err("Das ist keine Passwort-CSV von Brave (Spalten url, username, password fehlen).".into()) };
    let mut v: Vec<Login> = load(&app, "passwords.json");
    let mut added = 0;
    for r in rows.iter().skip(1) {
        let (Some(o), Some(u), Some(p)) = (r.get(iu), r.get(iuser), r.get(ipw)) else { continue };
        if o.is_empty() || p.is_empty() || v.iter().any(|l| &l.origin == o && &l.user == u) {
            continue;
        }
        if let Some(enc) = dpapi_protect(p.as_bytes()) {
            v.push(Login { origin: o.clone(), user: u.clone(), pw: b64e(&enc) });
            added += 1;
        }
    }
    store(&app, "passwords.json", &v)?;
    Ok(added)
}

#[cfg(test)]
mod mark_tests {
    use super::*;
    fn b(url: &str) -> Bookmark {
        Bookmark { title: String::new(), url: url.into(), folder: String::new() }
    }

    #[test]
    fn import_behaelt_eigene_lesezeichen() {
        let out = merge_marks(vec![b("https://eigen.example/"), b("https://doppelt.example")], &[b("https://doppelt.example/#x"), b("https://neu.example/")]);
        let urls: Vec<&str> = out.iter().map(|b| b.url.as_str()).collect();
        assert_eq!(urls, ["https://eigen.example/", "https://doppelt.example/#x", "https://neu.example/"]);
    }
}
