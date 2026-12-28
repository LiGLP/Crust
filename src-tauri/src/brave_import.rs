//! Import aus Brave: Lesezeichen, Verlauf, Passwoerter und Cookies (= angemeldete Sitzungen).
//!
//! Brave speichert (wie Chrome) seine Daten in SQLite-Dateien. Wir lesen Kopien davon (Brave darf offen bleiben),
//! entschluesseln Passwoerter und Cookies mit dem Windows-Benutzerschluessel (DPAPI) + AES-GCM und schreiben alles in
//! Crusts eigenen Datenordner. Passwoerter werden dort wieder mit DPAPI geschuetzt. Nichts verlaesst den Rechner.
//! Was mit "v20" (App-Bound) verschluesselt ist, kann nur Brave selbst lesen. Das respektieren wir: Passwoerter
//! kommen dann ueber Braves eigenen CSV-Export (`csv_find`), Anmeldungen lassen sich nicht uebernehmen.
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

/// Raeumt die Arbeitskopien immer weg, auch nach einem Fehler.
struct TmpDir(PathBuf);
impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Fuehrt `query` auf einer Kopie der Datenbank aus. `kinds`: pro Spalte 't' Text, 'b' Blob, 'i' Zahl.
fn query(db: &Path, tmp: &Path, query: &str, kinds: &str) -> Result<Vec<Vec<Cell>>, String> {
    let copy = tmp.join(format!("{}.copy", db.file_name().and_then(|n| n.to_str()).unwrap_or("db")));
    fs::copy(db, &copy).map_err(|e| match e.raw_os_error() {
        Some(32 | 33) => "Brave hält die Datei geöffnet. Beende Brave ganz und versuche es noch einmal.".to_string(),
        _ => format!("Datei nicht lesbar ({e})."),
    })?;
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
        if (s.open)(path.as_ptr(), &mut h, 2, std::ptr::null()) != 0 {
            return Err("Datenbank lässt sich nicht öffnen".into());
        }
        let mut st: *mut c_void = null_mut();
        if (s.prepare)(h, q.as_ptr(), -1, &mut st, null_mut()) != 0 {
            (s.close)(h);
            return Err("Datenbank hat ein unerwartetes Format".into());
        }
        let mut rc = (s.step)(st);
        while rc == 100 {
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
            rc = (s.step)(st);
        }
        (s.finalize)(st);
        (s.close)(h);
        if rc != 101 && rows.is_empty() {
            return Err("Die Datenbank ist gerade in Benutzung. Beende Brave und versuche es noch einmal.".into());
        }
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
    pub url: String,
    pub title: String,
    pub visits: i64,
    pub last: i64,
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
pub fn store<T: Serialize>(app: &AppHandle, name: &str, v: &T) -> Result<(), String> {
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

static LOGINS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Gleiche Seite und gleicher Name: das neue Passwort gilt. Alles andere bleibt.
fn merge_logins(old: Vec<Login>, new: Vec<Login>) -> Vec<Login> {
    let mut out: Vec<Login> = old.into_iter().filter(|o| !new.iter().any(|n| n.origin == o.origin && n.user == o.user)).collect();
    out.extend(new);
    out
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
    /// Brave laeuft: Cookies und offene Tabs sind dann gesperrt
    running: bool,
    extensions: Vec<BraveExt>,
}

#[derive(Serialize)]
pub struct BraveExt {
    id: String,
    name: String,
}

fn brave_extensions(profile: &Path) -> Vec<BraveExt> {
    let mut out: Vec<BraveExt> = fs::read_dir(profile.join("Extensions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            if !crate::extensions::valid_id(&id) {
                return None;
            }
            // <ID>/<Version>/manifest.json, die neueste Version zaehlt
            let dir = fs::read_dir(e.path()).ok()?.flatten().map(|v| v.path()).filter(|v| v.join("manifest.json").exists()).max()?;
            let name = crate::extensions::name_of(&dir)?;
            Some(BraveExt { id, name })
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

fn brave_root() -> Option<PathBuf> {
    // CRUST_BRAVE_DIR: nachgebautes Profil fuer Tests
    if let Some(p) = std::env::var_os("CRUST_BRAVE_DIR") {
        return Some(PathBuf::from(p));
    }
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("BraveSoftware").join("Brave-Browser").join("User Data");
    p.is_dir().then_some(p)
}

#[tauri::command]
pub async fn import_detect() -> Result<Vec<Profile>, String> {
    let Some(root) = brave_root() else { return Ok(vec![]) };
    let names: serde_json::Value = fs::read_to_string(root.join("Local State")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // Solange Brave laeuft, haelt es diese Datei exklusiv offen
    let running = matches!(fs::File::open(root.join("lockfile")), Err(e) if e.kind() != std::io::ErrorKind::NotFound);
    let mut out = vec![];
    for e in fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
        let d = e.file_name().to_string_lossy().to_string();
        if (d == "Default" || d.starts_with("Profile ")) && e.path().join("History").exists() || e.path().join("Bookmarks").exists() && d.starts_with("Profile") {
            let name = names["profile"]["info_cache"][&d]["name"].as_str().unwrap_or(&d).to_string();
            out.push(Profile { extensions: brave_extensions(&e.path()), dir: d, name, running });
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
    /// Passwoerter bzw. Cookies, die nur Brave selbst entschluesseln darf
    locked_passwords: usize,
    locked_cookies: usize,
    tabs: Vec<OpenTab>,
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

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct OpenTab {
    url: String,
    title: String,
    pinned: bool,
}

/// Offene Tabs aus Braves Sitzungsdatei ("SNSS": Kopf, dann Befehle aus Laenge, Art und Inhalt).
fn parse_session(d: &[u8]) -> Vec<OpenTab> {
    #[derive(Default)]
    struct T {
        window: i32,
        order: i32,
        selected: i32,
        pinned: bool,
        nav: std::collections::BTreeMap<i32, (String, String)>,
    }
    let i32at = |b: &[u8], o: usize| b.get(o..o + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let mut tabs: std::collections::BTreeMap<i32, T> = Default::default();
    if d.get(..4) != Some(b"SNSS") {
        return vec![];
    }
    let mut p = 8;
    while let Some(len) = d.get(p..p + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize) {
        let Some(cmd) = d.get(p + 2..p + 2 + len).filter(|c| !c.is_empty()) else { break };
        p += 2 + len;
        let (kind, b) = (cmd[0], &cmd[1..]);
        let (Some(a0), a1) = (i32at(b, 0), i32at(b, 4)) else { continue };
        match (kind, a1) {
            (0, Some(tab)) => tabs.entry(tab).or_default().window = a0,
            (2, Some(i)) => tabs.entry(a0).or_default().order = i,
            (7, Some(i)) => tabs.entry(a0).or_default().selected = i,
            (12, _) => tabs.entry(a0).or_default().pinned = b.get(4) == Some(&1),
            (16, _) => {
                tabs.remove(&a0);
            }
            (17, _) => tabs.retain(|_, t| t.window != a0),
            (6, Some(tab)) => {
                // Pickle: Groesse, Tab, Position, Adresse (UTF-8), Titel (UTF-16), jeweils auf 4 Bytes aufgefuellt
                let read = || -> Option<(i32, String, String)> {
                    let index = i32at(b, 8)?;
                    let n = usize::try_from(i32at(b, 12)?).ok()?;
                    let url = String::from_utf8(b.get(16..16usize.checked_add(n)?)?.to_vec()).ok()?;
                    let o = 16 + n.div_ceil(4) * 4;
                    let m = usize::try_from(i32at(b, o)?).ok()?.min(4096);
                    let title: Vec<u16> = b.get(o + 4..o + 4 + m * 2)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    Some((index, url, String::from_utf16_lossy(&title)))
                };
                if let Some((i, url, title)) = read() {
                    tabs.entry(tab).or_default().nav.insert(i, (url, title));
                }
            }
            _ => {}
        }
    }
    let mut list: Vec<T> = tabs.into_values().collect();
    list.sort_by_key(|t| (t.window, t.order));
    list.into_iter()
        .filter_map(|mut t| {
            let (url, title) = t.nav.remove(&t.selected).or_else(|| t.nav.pop_last().map(|x| x.1))?;
            url.starts_with("http").then_some(OpenTab { url, title, pinned: t.pinned })
        })
        .collect()
}

/// Neueste Sitzungsdatei. Laeuft Brave, ist sie gesperrt; eine aeltere zu nehmen waere falsch.
fn open_tabs(profile: &Path) -> Result<Vec<OpenTab>, String> {
    let newest = fs::read_dir(profile.join("Sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Session_")))
        .max()
        .ok_or("Keine gespeicherte Sitzung gefunden.")?;
    let d = fs::read(newest).map_err(|_| "Beende Brave ganz, dann kann Crust die Tabs übernehmen.".to_string())?;
    Ok(parse_session(&d))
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
    let tmp = std::env::temp_dir().join(format!("crust-import-{}", std::process::id()));
    if let Err(e) = fs::create_dir_all(&tmp) {
        rep.errors.push(format!("Kein Platz für die Arbeitskopien ({e})."));
        return (rep, cookies);
    }
    let _clean = TmpDir(tmp.clone());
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
                // andere Profile und aeltere Importe behalten
                let v = {
                    let known: std::collections::HashSet<String> = v.iter().map(|h| h.url.clone()).collect();
                    let old: Vec<HistoryItem> = load(app, "history.json");
                    v.into_iter().chain(old.into_iter().filter(|h| !known.contains(&h.url))).take(60_000).collect::<Vec<_>>()
                };
                if let Err(e) = store(app, "history.json", &v).map(|_| app.state::<std::sync::Arc<crate::history::History>>().reload_imported()) {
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
                        None => rep.locked_passwords += 1,
                    }
                }
                rep.passwords = v.len();
                // Nie leer ueberschreiben: schon gespeicherte Passwoerter bleiben
                let _guard = LOGINS.lock().unwrap();
                let all = merge_logins(load(app, "passwords.json"), v);
                if rep.passwords > 0 {
                    if let Err(e) = store(app, "passwords.json", &all) {
                        rep.errors.push(e);
                    }
                }
            }
            Err(e) => rep.errors.push(format!("Passwörter: {e}")),
        }
    }
    if want("cookies") {
        let db = [p.join("Network").join("Cookies"), p.join("Cookies")].into_iter().find(|f| f.exists());
        match db {
            None => rep.errors.push("Cookies: Datei nicht gefunden".into()),
            Some(db) => match query(&db, &tmp, "SELECT host_key, name, encrypted_value, path, expires_utc, is_secure, is_httponly, samesite, value FROM cookies", "ttbtiiiit") {
                Ok(rows) => {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
                    for r in rows {
                        let enc = r[2].b();
                        let value = if enc.is_empty() { Some(r[8].s()) } else { decrypt(&key, &enc).map(|b| {
                            // Neuere Chromium-Versionen stellen dem Wert einen 32-Byte-Hash der Domain voran
                            let s = if b.len() > 32 && !b[..32].iter().all(|c| c.is_ascii_graphic()) { &b[32..] } else { &b[..] };
                            String::from_utf8_lossy(s).to_string()
                        }) };
                        let Some(value) = value else { rep.locked_cookies += 1; continue };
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
    if want("tabs") {
        match open_tabs(&p) {
            Ok(t) => rep.tabs = t,
            Err(e) => rep.errors.push(format!("Offene Tabs: {e}")),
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

pub fn imported_history(app: &AppHandle) -> Vec<HistoryItem> {
    load(app, "history.json")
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

fn csv_columns(head: &[String]) -> Option<(usize, usize, usize)> {
    let head: Vec<String> = head.iter().map(|h| h.trim().to_lowercase()).collect();
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.as_str()));
    Some((col(&["url", "origin", "origin_url"])?, col(&["username", "user", "login"])?, col(&["password"])?))
}

fn take_csv(app: &AppHandle, text: &str) -> Result<usize, String> {
    let rows = parse_csv(text);
    let (iu, iuser, ipw) = csv_columns(rows.first().ok_or("Die Datei ist leer.")?).ok_or("Das ist keine Passwort-CSV von Brave (Spalten url, username, password fehlen).")?;
    let mut new: Vec<Login> = Vec::new();
    for r in rows.iter().skip(1) {
        let (Some(o), Some(u), Some(p)) = (r.get(iu), r.get(iuser), r.get(ipw)) else { continue };
        if o.is_empty() || p.is_empty() {
            continue;
        }
        if let Some(enc) = dpapi_protect(p.as_bytes()) {
            new.retain(|l| !(&l.origin == o && &l.user == u));
            new.push(Login { origin: o.clone(), user: u.clone(), pw: b64e(&enc) });
        }
    }
    let n = new.len();
    let _guard = LOGINS.lock().unwrap();
    store(app, "passwords.json", &merge_logins(load(app, "passwords.json"), new))?;
    Ok(n)
}

#[tauri::command]
pub async fn import_passwords_csv(app: AppHandle, text: String) -> Result<usize, String> {
    take_csv(&app, &text)
}

/// Passwort-Exporte der letzten Stunde in Downloads, Desktop und Dokumente.
fn find_csv(app: &AppHandle) -> Vec<PathBuf> {
    let p = app.path();
    // CRUST_DOWNLOAD_DIR: Tests sehen nur ihren eigenen Ordner
    let dirs: Vec<PathBuf> = match std::env::var_os("CRUST_DOWNLOAD_DIR") {
        Some(d) => vec![d.into()],
        None => [p.download_dir(), p.desktop_dir(), p.document_dir()].into_iter().flatten().collect(),
    };
    let fresh = |f: &fs::DirEntry| f.metadata().ok().filter(|m| m.is_file() && m.len() < 20_000_000).and_then(|m| m.modified().ok()).is_some_and(|t| t.elapsed().map_or(true, |e| e.as_secs() < 3600));
    dirs.iter()
        .filter_map(|d| fs::read_dir(d).ok())
        .flat_map(|r| r.flatten())
        .filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) && fresh(f))
        .map(|f| f.path())
        .filter(|f| fs::read_to_string(f).is_ok_and(|t| t.lines().next().is_some_and(|l| csv_columns(parse_csv(l).first().map(Vec::as_slice).unwrap_or(&[])).is_some())))
        .collect()
}

#[tauri::command]
pub async fn csv_find(app: AppHandle) -> Result<Vec<String>, String> {
    Ok(find_csv(&app).iter().map(|p| p.to_string_lossy().to_string()).collect())
}

/// Gefundene Datei uebernehmen und danach loeschen (sie enthaelt alle Passwoerter im Klartext).
#[tauri::command]
pub async fn csv_take(app: AppHandle, path: String) -> Result<usize, String> {
    let file = find_csv(&app).into_iter().find(|p| p.to_string_lossy() == path).ok_or("Die Datei ist nicht mehr da.")?;
    let n = take_csv(&app, &fs::read_to_string(&file).map_err(|e| e.to_string())?)?;
    if n > 0 {
        fs::remove_file(&file).map_err(|e| format!("{n} Passwörter importiert, aber die Datei ließ sich nicht löschen ({e}). Lösche sie selbst."))?;
    }
    Ok(n)
}

#[tauri::command]
pub async fn password_delete(app: AppHandle, index: usize, origin: String, user: String) -> Result<(), String> {
    let _guard = LOGINS.lock().unwrap();
    let mut v: Vec<Login> = load(&app, "passwords.json");
    if !v.get(index).is_some_and(|l| l.origin == origin && l.user == user) {
        return Err("Die Liste hat sich geändert, bitte neu laden.".into());
    }
    v.remove(index);
    store(&app, "passwords.json", &v)
}

/// Darf dieses Passwort auf dieser Seite eingesetzt werden? Gleicher Host, und nie von https auf http.
fn same_site(origin: &str, page: &tauri::Url) -> bool {
    let Ok(o) = tauri::Url::parse(origin) else { return false };
    let host = |u: &tauri::Url| u.host_str().map(|h| h.trim_start_matches("www.").to_ascii_lowercase());
    host(&o).is_some() && host(&o) == host(page) && o.port_or_known_default() == page.port_or_known_default() && (page.scheme() == "https" || o.scheme() == "http")
}

/// Benutzername und Passwort in das Anmeldeformular der offenen Seite schreiben (nur auf Klick, nur gleiche Website).
#[tauri::command]
pub async fn password_fill(app: AppHandle, tab: u32, index: usize) -> Result<(), String> {
    let v: Vec<Login> = load(&app, "passwords.json");
    let l = v.get(index).ok_or("nicht gefunden")?;
    let wv = app.get_webview(&crate::label(tab)).ok_or("Die Seite ist nicht geladen.")?;
    if !same_site(&l.origin, &wv.url().map_err(|e| e.to_string())?) {
        return Err("Dieses Passwort gehört zu einer anderen Website.".into());
    }
    let pw = dpapi_unprotect(&b64d(&l.pw)).ok_or("Entschlüsselung fehlgeschlagen")?;
    let lit = |s: &str| serde_json::to_string(s).unwrap_or_default();
    // Die Adresse prueft das Skript noch einmal selbst: die Seite koennte gerade gewechselt haben
    let js = include_str!("fill.js").replace("__HOST__", &lit(tauri::Url::parse(&l.origin).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default().as_str()));
    let js = js.replacen("__USER__", &lit(&l.user), 1).replacen("__PASS__", &lit(&String::from_utf8_lossy(&pw)), 1);
    wv.eval(js).map_err(|e| e.to_string())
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

    fn l(origin: &str, user: &str, pw: &str) -> Login {
        Login { origin: origin.into(), user: user.into(), pw: pw.into() }
    }

    #[test]
    fn passwoerter_bleiben_beim_import() {
        let out = merge_logins(vec![l("a", "x", "alt"), l("b", "y", "bleibt")], vec![l("a", "x", "neu")]);
        let v: Vec<_> = out.iter().map(|l| (l.origin.as_str(), l.pw.as_str())).collect();
        assert_eq!(v, [("b", "bleibt"), ("a", "neu")]);
        assert_eq!(merge_logins(vec![l("a", "x", "alt")], vec![]).len(), 1);
    }

    #[test]
    fn passwort_nur_auf_derselben_website() {
        let ok = |o: &str, p: &str| same_site(o, &tauri::Url::parse(p).unwrap());
        assert!(ok("https://www.shop.example/login", "https://shop.example/anmelden"));
        assert!(!ok("https://shop.example/", "https://shop.example.evil.example/"));
        assert!(!ok("https://shop.example/", "https://evil.shop.example/"));
        assert!(!ok("https://shop.example/", "http://shop.example/"));
        assert!(!ok("https://shop.example/", "https://shop.example:8443/"));
    }

    #[test]
    fn sitzung_lesen() {
        fn cmd(out: &mut Vec<u8>, kind: u8, body: &[u8]) {
            out.extend(((body.len() + 1) as u16).to_le_bytes());
            out.push(kind);
            out.extend(body);
        }
        let two = |a: i32, b: i32| [a.to_le_bytes(), b.to_le_bytes()].concat();
        let nav = |tab: i32, i: i32, url: &str, title: &str| {
            let mut b = [0i32.to_le_bytes(), tab.to_le_bytes(), i.to_le_bytes(), (url.len() as i32).to_le_bytes()].concat();
            b.extend(url.as_bytes());
            b.resize(16 + url.len().div_ceil(4) * 4, 0);
            b.extend((title.encode_utf16().count() as i32).to_le_bytes());
            b.extend(title.encode_utf16().flat_map(|c| c.to_le_bytes()));
            b
        };
        let mut d = b"SNSS\x03\0\0\0".to_vec();
        for (tab, pos) in [(11, 1), (12, 0), (13, 2), (14, 3)] {
            cmd(&mut d, 0, &two(1, tab));
            cmd(&mut d, 2, &two(tab, pos));
        }
        cmd(&mut d, 6, &nav(11, 0, "https://a.example/", "Alt"));
        cmd(&mut d, 6, &nav(11, 1, "https://a.example/zwei", "Zwei ü"));
        cmd(&mut d, 7, &two(11, 1));
        cmd(&mut d, 6, &nav(12, 0, "https://b.example/", "B"));
        cmd(&mut d, 12, &[12, 0, 0, 0, 1]);
        cmd(&mut d, 6, &nav(13, 0, "https://zu.example/", "Zu"));
        cmd(&mut d, 16, &two(13, 0));
        cmd(&mut d, 6, &nav(14, 0, "chrome://settings/", "Intern"));
        d.extend([200, 0, 6]); // abgeschnittenes Ende
        let t = parse_session(&d);
        assert_eq!(t.iter().map(|t| (t.url.as_str(), t.title.as_str(), t.pinned)).collect::<Vec<_>>(), [("https://b.example/", "B", true), ("https://a.example/zwei", "Zwei ü", false)]);
        assert!(parse_session(b"kaputt").is_empty());
    }
}
