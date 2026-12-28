//! Chrome-Erweiterungen: Aus dem Chrome Web Store installieren (Link oder ID), entpacken und in WebView2
//! laden (`AddBrowserExtension`). WebView2 fuehrt Hintergrundskripte und Content-Skripte aus,
//! zeigt aber keine Toolbar-Popups der Erweiterungen an.
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct ExtInfo {
    id: String,
    name: String,
    version: String,
    description: String,
    icon: Option<String>,
    enabled: bool,
    /// Was die Erweiterung darf, in Worten
    permissions: Vec<String>,
}

/// Web-Store-ID -> ID in WebView2 (dort aus dem Ordnerpfad berechnet, deshalb verschieden).
static LOADED: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

const OFF_FILE: &str = "ext_off.json";
fn switched_off(app: &AppHandle) -> HashSet<String> {
    crate::shields::data_dir(app).and_then(|d| fs::read_to_string(d.join(OFF_FILE)).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Berechtigungen aus dem Manifest, wie Chrome sie vor der Installation nennt.
fn permissions(m: &serde_json::Value) -> Vec<String> {
    let strs = |v: &serde_json::Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect() };
    let perms = strs(&m["permissions"]);
    let mut hosts: Vec<String> = strs(&m["host_permissions"]);
    hosts.extend(perms.iter().filter(|p| p.contains("://") || *p == "<all_urls>").cloned());
    for c in m["content_scripts"].as_array().into_iter().flatten() {
        hosts.extend(strs(&c["matches"]));
    }
    let mut out = Vec::new();
    let all = |h: &String| h == "<all_urls>" || h.split_once("://").is_some_and(|(_, r)| r.starts_with("*/") || r == "*");
    if hosts.iter().any(all) {
        out.push("Alle deine Daten auf allen Websites lesen und ändern".to_string());
    } else if !hosts.is_empty() {
        let mut names: Vec<String> = hosts.iter().filter_map(|h| h.split_once("://")).map(|(_, r)| r.split('/').next().unwrap_or(r).trim_start_matches("*.").to_string()).collect();
        names.sort();
        names.dedup();
        let more = names.len().saturating_sub(3);
        names.truncate(3);
        out.push(format!("Deine Daten auf {}{} lesen und ändern", names.join(", "), if more > 0 { format!(" und {more} weiteren Websites") } else { String::new() }));
    }
    for (p, t) in [
        ("history", "Deinen Browserverlauf lesen und ändern"),
        ("tabs", "Sehen, welche Seiten du öffnest"),
        ("webNavigation", "Sehen, welche Seiten du öffnest"),
        ("bookmarks", "Deine Lesezeichen lesen und ändern"),
        ("downloads", "Deine Downloads verwalten"),
        ("cookies", "Cookies lesen und ändern"),
        ("clipboardRead", "Die Zwischenablage lesen"),
        ("geolocation", "Deinen Standort ermitteln"),
        ("notifications", "Benachrichtigungen anzeigen"),
        ("nativeMessaging", "Mit Programmen auf deinem Rechner sprechen"),
        ("proxy", "Deine Internetverbindung umleiten"),
        ("debugger", "Auf die Entwicklerschnittstelle zugreifen"),
        ("management", "Andere Erweiterungen verwalten"),
        ("privacy", "Datenschutz-Einstellungen ändern"),
        ("declarativeNetRequest", "Inhalte auf Seiten blockieren"),
        ("webRequest", "Netzwerkanfragen mitlesen"),
    ] {
        if perms.iter().any(|x| x == p) && !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    }
    out
}

fn ext_dir(app: &AppHandle) -> Option<PathBuf> {
    let d = crate::shields::data_dir(app)?.join("extensions");
    fs::create_dir_all(&d).ok()?;
    Some(d)
}

/// Eine Web-Store-ID besteht aus genau 32 Buchstaben a-p.
fn find_id(s: &str) -> Option<String> {
    let b = s.to_ascii_lowercase().into_bytes();
    let ok = |c: &u8| (b'a'..=b'p').contains(c);
    let mut i = 0;
    while i + 32 <= b.len() {
        if b[i..i + 32].iter().all(ok) && (i == 0 || !ok(&b[i - 1])) && (i + 32 == b.len() || !ok(&b[i + 32])) {
            return Some(String::from_utf8_lossy(&b[i..i + 32]).to_string());
        }
        i += 1;
    }
    None
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| (b'a'..=b'p').contains(&c))
}

fn read_json(p: &Path) -> Option<serde_json::Value> {
    let t = fs::read_to_string(p).ok()?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()
}

/// `__MSG_name__` aus `_locales` aufloesen.
fn localized(dir: &Path, manifest: &serde_json::Value, s: &str) -> String {
    let Some(key) = s.strip_prefix("__MSG_").and_then(|k| k.strip_suffix("__")) else { return s.to_string() };
    let def = manifest["default_locale"].as_str().unwrap_or("en");
    for loc in [def, "en", "en_US", "de"] {
        if let Some(m) = read_json(&dir.join("_locales").join(loc).join("messages.json")) {
            if let Some(obj) = m.as_object() {
                if let Some(v) = obj.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v["message"].as_str()) {
                    return v.to_string();
                }
            }
        }
    }
    key.to_string()
}

/// Name einer entpackten Erweiterung, `None` bei Designs.
pub fn name_of(dir: &Path) -> Option<String> {
    let m = read_json(&dir.join("manifest.json"))?;
    (!m["theme"].is_object()).then(|| localized(dir, &m, m["name"].as_str().unwrap_or("?")))
}

fn info(id: &str, dir: &Path) -> Option<ExtInfo> {
    // Manche Pakete haben einen Unterordner; wir haben ihn beim Entpacken nach oben geholt.
    let m = read_json(&dir.join("manifest.json"))?;
    let name = localized(dir, &m, m["name"].as_str().unwrap_or(id));
    let description = localized(dir, &m, m["description"].as_str().unwrap_or(""));
    let mut icon = None;
    for cand in [m["icons"].as_object(), m["action"]["default_icon"].as_object(), m["browser_action"]["default_icon"].as_object()].into_iter().flatten() {
        let mut best: Option<(u32, String)> = None;
        for (k, v) in cand {
            if let (Ok(n), Some(f)) = (k.parse::<u32>(), v.as_str()) {
                if best.as_ref().map(|b| n > b.0 && n <= 128 || b.0 > 128 && n < b.0).unwrap_or(true) {
                    best = Some((n, f.to_string()));
                }
            }
        }
        if let Some((_, f)) = best {
            let p = dir.join(f.trim_start_matches('/'));
            if p.starts_with(dir) {
                if let Ok(bytes) = fs::read(&p) {
                    icon = crate::icons::to_data_url(&bytes);
                }
            }
        }
        if icon.is_some() {
            break;
        }
    }
    Some(ExtInfo { id: id.to_string(), name, version: m["version"].as_str().unwrap_or("").to_string(), description, icon, enabled: true, permissions: permissions(&m) })
}

#[tauri::command]
pub async fn ext_list(app: AppHandle) -> Result<Vec<ExtInfo>, String> {
    let Some(root) = ext_dir(&app) else { return Ok(vec![]) };
    let mut out: Vec<ExtInfo> = fs::read_dir(&root)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            if valid_id(&id) { info(&id, &e.path()) } else { None }
        })
        .collect();
    let off = switched_off(&app);
    for x in &mut out {
        x.enabled = !off.contains(&x.id);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

fn curl() -> std::process::Command {
    let mut c = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn download_crx(id: &str, to: &Path) -> Result<(), String> {
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&os=win&arch=x64&os_arch=x86_64&nacl_arch=x86-64&prod=chromecrx&prodchannel=&prodversion=130.0.0.0&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
    );
    let ok = curl()
        .args(["-fsSL", "--max-time", "120", "--max-filesize", "80000000", "-o"])
        .arg(to)
        .arg(&url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok { Ok(()) } else { Err("Download fehlgeschlagen – gibt es diese ID im Chrome Web Store?".into()) }
}

/// CRX2/CRX3: Kopfzeile ueberspringen, dahinter liegt ein normales ZIP.
fn crx_to_zip(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < 16 || &bytes[..4] != b"Cr24" {
        return None;
    }
    let u32le = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as usize;
    let start = match u32le(4) {
        3 => 12 + u32le(8),
        2 => 16 + u32le(8) + u32le(12),
        _ => return None,
    };
    bytes.get(start..).filter(|z| z.starts_with(b"PK"))
}

fn unzip(zip: &Path, to: &Path) -> Result<(), String> {
    let tar = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("tar.exe")).unwrap_or_else(|| "tar".into());
    let mut c = std::process::Command::new(tar);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    // tar meldet auf manchen Laufwerken (exFAT) nur "Zeitstempel nicht setzbar" und liefert dann einen Fehlercode,
    // obwohl alles entpackt ist. Entscheidend ist deshalb, ob die manifest.json da ist.
    let status = c.arg("-xf").arg(zip).arg("-C").arg(to).status();
    if to.join("manifest.json").exists() || status.map(|s| s.success()).unwrap_or(false) { Ok(()) } else { Err("Entpacken fehlgeschlagen.".into()) }
}

fn unpack_blocking(app: &AppHandle, input: &str) -> Result<ExtInfo, String> {
    let id = find_id(input).ok_or("Keine Erweiterungs-ID gefunden. Füge den Link aus dem Chrome Web Store ein.")?;
    let root = ext_dir(app).ok_or("Kein Datenordner")?;
    let (crx, zip, tmp) = (root.join(format!("{id}.crx")), root.join(format!("{id}.zip")), root.join(format!("{id}.tmp")));
    let _ = fs::remove_dir_all(&tmp);
    let run = || -> Result<ExtInfo, String> {
        download_crx(&id, &crx)?;
        let bytes = fs::read(&crx).map_err(|e| e.to_string())?;
        fs::write(&zip, crx_to_zip(&bytes).ok_or("Das ist keine gültige Chrome-Erweiterung (.crx).")?).map_err(|e| e.to_string())?;
        fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        unzip(&zip, &tmp)?;
        let m = read_json(&tmp.join("manifest.json")).ok_or("In der Erweiterung fehlt die manifest.json.")?;
        if m["theme"].is_object() {
            return Err("Designs kann Crust nicht installieren, nur Erweiterungen.".into());
        }
        info(&id, &tmp).ok_or("Die Erweiterung ist beschädigt.".into())
    };
    let res = run();
    let _ = fs::remove_file(&crx);
    let _ = fs::remove_file(&zip);
    if res.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    res
}

/// Schritt 1: herunterladen und entpacken, noch nichts aktivieren. Liefert Name, Symbol und Berechtigungen.
#[tauri::command]
pub async fn ext_prepare(app: AppHandle, input: String) -> Result<ExtInfo, String> {
    tauri::async_runtime::spawn_blocking(move || unpack_blocking(&app, &input)).await.map_err(|e| e.to_string())?
}

/// Schritt 2, nach dem Ja des Menschen: uebernehmen und sofort laden.
#[tauri::command]
pub async fn ext_commit(app: AppHandle, id: String) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("ungültige ID".into());
    }
    let root = ext_dir(&app).ok_or("Kein Datenordner")?;
    let (tmp, dest) = (root.join(format!("{id}.tmp")), root.join(&id));
    if !tmp.join("manifest.json").exists() {
        return Err("Die Erweiterung ist nicht vorbereitet.".into());
    }
    if dest.exists() {
        fs::remove_dir_all(&dest).map_err(|e| e.to_string())?; // alte Version in unserem eigenen Ordner
    }
    fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if let Some(ui) = app.get_webview("ui") {
        let a = app.clone();
        let _ = ui.with_webview(move |pw| unsafe { load_one(&a, &pw, &dest, id) });
    }
    Ok(())
}

#[tauri::command]
pub async fn ext_discard(app: AppHandle, id: String) -> Result<(), String> {
    if valid_id(&id) {
        if let Some(root) = ext_dir(&app) {
            let _ = fs::remove_dir_all(root.join(format!("{id}.tmp")));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn ext_enable(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("ungültige ID".into());
    }
    let mut off = switched_off(&app);
    if on { off.remove(&id) } else { off.insert(id.clone()) };
    crate::brave_import::store(&app, OFF_FILE, &off)?;
    #[cfg(windows)]
    with_loaded(&app, &id, move |e| unsafe {
        use webview2_com::BrowserExtensionEnableCompletedHandler;
        let _ = e.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))));
    });
    Ok(())
}

#[tauri::command]
pub async fn ext_remove(app: AppHandle, id: String) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("ungültige ID".into());
    }
    #[cfg(windows)]
    with_loaded(&app, &id, |e| unsafe {
        use webview2_com::BrowserExtensionRemoveCompletedHandler;
        let _ = e.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(()))));
    });
    if let Some(m) = LOADED.lock().unwrap().as_mut() {
        m.remove(&id);
    }
    let mut off = switched_off(&app);
    if off.remove(&id) {
        crate::brave_import::store(&app, OFF_FILE, &off)?;
    }
    fs::remove_dir_all(ext_dir(&app).ok_or("Kein Datenordner")?.join(&id)).map_err(|e| e.to_string())
}

/// Dem Knopf auf der Web-Store-Seite sagen, wie es steht. `busy`: Text, solange etwas laeuft.
pub fn tell_page(app: &AppHandle, tab: u32, id: &str, busy: &str) {
    let Some(wv) = app.get_webview(&crate::label(tab)) else { return };
    if !wv.url().is_ok_and(|u| u.host_str() == Some("chromewebstore.google.com")) {
        return;
    }
    let have = ext_dir(app).is_some_and(|d| d.join(id).join("manifest.json").exists());
    let lit = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into());
    let _ = wv.eval(format!("window.__crustExt&&window.__crustExt({},{have},{})", lit(id), lit(busy)));
}

#[tauri::command]
pub async fn ext_page_state(app: AppHandle, tab: u32, id: String, busy: String) -> Result<(), String> {
    if valid_id(&id) {
        tell_page(&app, tab, &id, &busy);
    }
    Ok(())
}

// ---------------------------------------------------------------- WebView2

#[cfg(windows)]
unsafe fn profile7(pw: &tauri::webview::PlatformWebview) -> windows::core::Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile7> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::Interface;
    unsafe { pw.controller().CoreWebView2()?.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile7>() }
}

#[cfg(windows)]
unsafe fn load_one(app: &AppHandle, pw: &tauri::webview::PlatformWebview, dir: &Path, id: String) {
    use webview2_com::{take_pwstr, BrowserExtensionEnableCompletedHandler, ProfileAddBrowserExtensionCompletedHandler};
    use windows::core::{HSTRING, PWSTR};
    unsafe {
        let Ok(p7) = profile7(pw) else { return };
        let app = app.clone();
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |_, ext| {
            let Some(ext) = ext else { return Ok(()) };
            let mut p = PWSTR::null();
            ext.Id(&mut p)?;
            LOADED.lock().unwrap().get_or_insert_default().insert(id.clone(), take_pwstr(p));
            // Erst jetzt nachsehen: waehrend des Ladens kann der Schalter umgelegt worden sein
            let on = !switched_off(&app).contains(&id);
            ext.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))))
        }));
        let _ = p7.AddBrowserExtension(&HSTRING::from(dir), &handler);
    }
}

/// Eine geladene Erweiterung in WebView2 suchen und etwas mit ihr tun.
#[cfg(windows)]
fn with_loaded(app: &AppHandle, id: &str, f: impl Fn(&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2BrowserExtension) + Send + 'static) {
    use webview2_com::{take_pwstr, ProfileGetBrowserExtensionsCompletedHandler};
    use windows::core::PWSTR;
    let Some(want) = LOADED.lock().unwrap().as_ref().and_then(|m| m.get(id).cloned()) else { return };
    let Some(ui) = app.get_webview("ui") else { return };
    let _ = ui.with_webview(move |pw| unsafe {
        let Ok(p7) = profile7(&pw) else { return };
        let _ = p7.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
            let Some(list) = list else { return Ok(()) };
            let mut n = 0;
            list.Count(&mut n)?;
            for i in 0..n {
                let e = list.GetValueAtIndex(i)?;
                let mut p = PWSTR::null();
                e.Id(&mut p)?;
                if take_pwstr(p) == want {
                    f(&e);
                }
            }
            Ok(())
        })));
    });
}

/// Beim Start alle installierten Erweiterungen laden (ein kaputtes Paket stoppt die anderen nicht).
#[cfg(windows)]
pub fn load_all(app: &AppHandle, ui: &tauri::Webview) {
    let Some(root) = ext_dir(app) else { return };
    let mut list: Vec<(PathBuf, String)> = Vec::new();
    for p in fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if valid_id(&name) && p.join("manifest.json").exists() {
            list.push((p, name));
        } else if name.ends_with(".tmp") {
            let _ = fs::remove_dir_all(&p); // nie bestaetigte Installation
        }
    }
    if list.is_empty() {
        return;
    }
    let app = app.clone();
    let _ = ui.with_webview(move |pw| unsafe {
        for (d, id) in list {
            load_one(&app, &pw, &d, id);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn berechtigungen_in_worten() {
        let p = permissions(&json!({"permissions": ["storage", "tabs", "webNavigation"], "host_permissions": ["<all_urls>"]}));
        assert_eq!(p, ["Alle deine Daten auf allen Websites lesen und ändern", "Sehen, welche Seiten du öffnest"]);
        let p = permissions(&json!({"permissions": ["https://*.a.example/*"], "content_scripts": [{"matches": ["*://b.example/*"]}]}));
        assert_eq!(p, ["Deine Daten auf a.example, b.example lesen und ändern"]);
        assert!(permissions(&json!({"permissions": ["storage"]})).is_empty());
        assert!(permissions(&json!({"permissions": ["*://*/*"]}))[0].starts_with("Alle deine Daten"));
    }
}
