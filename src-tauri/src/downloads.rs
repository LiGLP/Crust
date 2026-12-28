//! Downloads: Dateien landen im Windows-Ordner "Downloads" (ohne doppelte Namen zu ueberschreiben),
//! die Liste wird gespeichert und im Downloads-Popup angezeigt.
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

const MAX_ITEMS: usize = 60;

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub url: String,
    pub bytes: u64,
    /// "running" | "done" | "failed" | "canceled"
    pub state: String,
    pub time: u64,
    /// erwartete Groesse, 0 = unbekannt
    #[serde(default)]
    pub total: u64,
    /// Tab, der herunterlaedt (darf solange nicht schlafen gehen)
    #[serde(default)]
    pub tab: u32,
}

pub struct Downloads {
    items: Mutex<Vec<Item>>,
    store: Option<PathBuf>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl Downloads {
    pub fn new(app: &AppHandle) -> Arc<Self> {
        let store = crate::shields::data_dir(app).map(|d| d.join("downloads.json"));
        let mut items: Vec<Item> = store
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        // Was beim letzten Beenden noch lief, ist abgebrochen
        for i in items.iter_mut().filter(|i| i.state == "running") {
            i.state = "failed".into();
        }
        Arc::new(Self { items: Mutex::new(items), store })
    }

    fn save(&self, items: &[Item]) {
        if let (Some(p), Ok(t)) = (&self.store, serde_json::to_string(items)) {
            let _ = fs::write(p, t);
        }
    }

    /// Zielpfad bestimmen: Downloads-Ordner, vorhandene Dateien bekommen " (1)", " (2)" ...
    pub fn start(&self, app: &AppHandle, tab: u32, url: &str, suggested: &Path) -> PathBuf {
        let dir = folder(app).or_else(|| suggested.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let _ = fs::create_dir_all(&dir);
        let raw = suggested.file_name().and_then(|n| n.to_str()).unwrap_or("download");
        // nur der reine Dateiname, keine Pfadtricks
        let name: String = raw.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        let mut path = dir.join(&name);
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("{stem} ({n}){ext}"));
            n += 1;
        }
        let item = Item {
            id: {
                let v = self.items.lock().unwrap();
                now_ms().max(v.iter().map(|i| i.id + 1).max().unwrap_or(0))
            },
            name: path.file_name().and_then(|n| n.to_str()).unwrap_or("download").to_string(),
            path: path.to_string_lossy().to_string(),
            url: url.to_string(),
            bytes: 0,
            state: "running".into(),
            time: now_ms(),
            total: 0,
            tab,
        };
        {
            let mut v = self.items.lock().unwrap();
            v.insert(0, item.clone());
            v.truncate(MAX_ITEMS);
            self.save(&v);
        }
        let _ = app.emit_to("ui", "download-event", item);
        path
    }

    /// Laufender Download mit diesem Zielpfad.
    pub fn id_of(&self, path: &str) -> Option<u64> {
        self.items.lock().unwrap().iter().find(|i| i.state == "running" && i.path == path).map(|i| i.id)
    }

    pub fn progress(&self, app: &AppHandle, id: u64, bytes: u64, total: u64) {
        if let Some(i) = self.items.lock().unwrap().iter_mut().find(|i| i.id == id && i.state == "running") {
            (i.bytes, i.total) = (bytes, total);
        }
        let _ = app.emit_to("ui", "download-progress", (id, bytes, total));
    }

    pub fn finish(&self, app: &AppHandle, id: u64, state: &str) {
        let mut v = self.items.lock().unwrap();
        let Some(it) = v.iter_mut().find(|i| i.id == id && i.state == "running") else { return };
        if state == "done" {
            it.bytes = fs::metadata(&it.path).map(|m| m.len()).unwrap_or(it.bytes);
        }
        it.state = state.into();
        let item = it.clone();
        self.save(&v);
        drop(v);
        let _ = app.emit_to("ui", "download-event", item);
    }

    /// Eintraege ab `since` (ms) aus der Liste nehmen, Dateien bleiben.
    pub fn forget_since(&self, since: i64) {
        let mut v = self.items.lock().unwrap();
        v.retain(|i| i.state == "running" || (i.time as i64) < since);
        self.save(&v);
    }

    fn find(&self, id: u64) -> Option<Item> {
        self.items.lock().unwrap().iter().find(|i| i.id == id).cloned()
    }
}

/// Zielordner: eingestellt, sonst der Downloads-Ordner. CRUST_DOWNLOAD_DIR: eigener Ordner fuer Tests.
pub fn folder(app: &AppHandle) -> Option<PathBuf> {
    let own = PathBuf::from(crate::prefs::get(app).download_dir);
    if own.is_dir() {
        return Some(own);
    }
    std::env::var_os("CRUST_DOWNLOAD_DIR").map(PathBuf::from).or_else(|| app.path().download_dir().ok())
}

fn explorer() -> std::process::Command {
    let c = std::process::Command::new("explorer.exe");
    c
}

#[tauri::command]
pub async fn downloads_list(dl: State<'_, Arc<Downloads>>) -> Result<Vec<Item>, String> {
    Ok(dl.items.lock().unwrap().clone())
}

/// Datei mit dem Standardprogramm oeffnen (nur Dateien aus unserer eigenen Liste).
#[tauri::command]
pub async fn download_open(dl: State<'_, Arc<Downloads>>, id: u64) -> Result<(), String> {
    let it = dl.find(id).ok_or("unbekannter Download")?;
    if !Path::new(&it.path).exists() {
        return Err("Die Datei wurde verschoben oder gelöscht.".into());
    }
    explorer().arg(&it.path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Im Explorer anzeigen.
#[tauri::command]
pub async fn download_reveal(dl: State<'_, Arc<Downloads>>, id: u64) -> Result<(), String> {
    let it = dl.find(id).ok_or("unbekannter Download")?;
    let mut c = explorer();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg(format!("/select,\"{}\"", it.path));
    }
    #[cfg(not(windows))]
    c.arg(&it.path);
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_cancel(app: AppHandle, id: u64) -> Result<(), String> {
    #[cfg(windows)]
    app.run_on_main_thread(move || crate::page_win::cancel_download(id)).map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    let _ = (app, id);
    Ok(())
}

/// Nur die Liste leeren, heruntergeladene Dateien bleiben unangetastet.
#[tauri::command]
pub async fn downloads_clear(dl: State<'_, Arc<Downloads>>) -> Result<(), String> {
    let mut v = dl.items.lock().unwrap();
    v.retain(|i| i.state == "running");
    dl.save(&v);
    Ok(())
}
