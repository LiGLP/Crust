//! Chrome-Erweiterungen: Aus dem Chrome Web Store installieren (Link oder ID), entpacken und in WebView2
//! laden (`AddBrowserExtension`). WebView2 fuehrt Hintergrundskripte und Content-Skripte aus,
//! zeigt aber keine Toolbar-Popups der Erweiterungen an.
use std::{fs, path::{Path, PathBuf}};

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct ExtInfo {
    id: String,
    name: String,
    version: String,
    description: String,
    icon: Option<String>,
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

fn valid_id(id: &str) -> bool {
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
    Some(ExtInfo { id: id.to_string(), name, version: m["version"].as_str().unwrap_or("").to_string(), description, icon })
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

fn install_blocking(app: &AppHandle, input: &str) -> Result<(String, PathBuf), String> {
    let id = find_id(input).ok_or("Keine Erweiterungs-ID gefunden. Füge den Link aus dem Chrome Web Store ein.")?;
    let root = ext_dir(app).ok_or("Kein Datenordner")?;
    let crx = root.join(format!("{id}.crx"));
    let tmp = root.join(format!("{id}.tmp"));
    let _ = fs::remove_dir_all(&tmp);
    download_crx(&id, &crx)?;
    let bytes = fs::read(&crx).map_err(|e| e.to_string())?;
    let zip_bytes = crx_to_zip(&bytes).ok_or("Das ist keine gültige Chrome-Erweiterung (.crx).")?;
    let zip = root.join(format!("{id}.zip"));
    fs::write(&zip, zip_bytes).map_err(|e| e.to_string())?;
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let res = unzip(&zip, &tmp);
    let _ = fs::remove_file(&crx);
    let _ = fs::remove_file(&zip);
    if let Err(e) = res {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    if !tmp.join("manifest.json").exists() {
        let _ = fs::remove_dir_all(&tmp);
        return Err("In der Erweiterung fehlt die manifest.json.".into());
    }
    let dest = root.join(&id);
    let _ = fs::remove_dir_all(&dest); // alte Version derselben Erweiterung (liegt in unserem eigenen Ordner)
    fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok((id, dest))
}

#[tauri::command]
pub async fn ext_install(app: AppHandle, input: String) -> Result<String, String> {
    let a = app.clone();
    let (id, dest) = tauri::async_runtime::spawn_blocking(move || install_blocking(&a, &input)).await.map_err(|e| e.to_string())??;
    // sofort aktivieren
    #[cfg(windows)]
    if let Some(ui) = app.get_webview("ui") {
        let _ = ui.with_webview(move |pw| unsafe { load_one(&pw, &dest) });
    }
    #[cfg(not(windows))]
    let _ = dest;
    Ok(id)
}

#[tauri::command]
pub async fn ext_remove(app: AppHandle, id: String) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("ungültige ID".into());
    }
    let root = ext_dir(&app).ok_or("Kein Datenordner")?;
    fs::remove_dir_all(root.join(&id)).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- WebView2

#[cfg(windows)]
unsafe fn load_one(pw: &tauri::webview::PlatformWebview, dir: &Path) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler};
    use windows::core::{Interface, HSTRING};
    unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let Ok(c13) = core.cast::<ICoreWebView2_13>() else { return };
        let Ok(profile) = c13.Profile() else { return };
        let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else { return };
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = p7.AddBrowserExtension(&HSTRING::from(dir), &handler);
    }
}

/// Beim Start alle installierten Erweiterungen laden (ein kaputtes Paket stoppt die anderen nicht).
#[cfg(windows)]
pub fn load_all(app: &AppHandle, ui: &tauri::Webview) {
    let Some(root) = ext_dir(app) else { return };
    let dirs: Vec<PathBuf> = fs::read_dir(&root)
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.join("manifest.json").exists() && valid_id(&p.file_name().unwrap_or_default().to_string_lossy())).collect())
        .unwrap_or_default();
    if dirs.is_empty() {
        return;
    }
    let _ = ui.with_webview(move |pw| unsafe {
        for d in &dirs {
            load_one(&pw, d);
        }
    });
}
