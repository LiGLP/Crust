//! Verlauf: besuchte Seiten, nur lokal gespeichert und abschaltbar. Der aus Brave importierte Verlauf
//! liegt getrennt in history.json und wird erst beim Anzeigen dazugemischt.
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::brave_import::HistoryItem;

const MAX: usize = 5000;
/// Dieselbe Seite innerhalb dieser Zeit zaehlt als ein Besuch (Neuladen, Weiterleitungen).
const SAME_VISIT_MS: i64 = 60_000;

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Data {
    enabled: bool,
    /// neueste zuletzt
    items: Vec<HistoryItem>,
}
impl Default for Data {
    fn default() -> Self {
        Self { enabled: true, items: Vec::new() }
    }
}

impl Data {
    fn visit(&mut self, url: &str, title: &str, now: i64) -> bool {
        if !self.enabled || !(url.starts_with("http://") || url.starts_with("https://")) {
            return false;
        }
        let mut it = match self.items.iter().rposition(|h| h.url == url) {
            Some(i) => self.items.remove(i),
            None => HistoryItem { url: url.into(), title: String::new(), visits: 0, last: 0 },
        };
        if now - it.last > SAME_VISIT_MS {
            it.visits += 1;
        }
        it.last = now;
        if !title.is_empty() {
            it.title = title.into();
        }
        self.items.push(it);
        if self.items.len() > MAX {
            let extra = self.items.len() - MAX;
            self.items.drain(..extra);
        }
        true
    }

    fn retitle(&mut self, url: &str, title: &str) -> bool {
        match self.items.iter_mut().rev().take(50).find(|h| h.url == url) {
            Some(h) if !title.is_empty() && h.title != title => {
                h.title = title.into();
                true
            }
            _ => false,
        }
    }
}

pub struct History {
    data: Mutex<Data>,
    path: Option<PathBuf>,
    pending: Mutex<bool>,
    writing: Mutex<()>,
    /// history.json, beim ersten Gebrauch gelesen
    imported: Mutex<Option<Vec<HistoryItem>>>,
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl History {
    pub fn new(app: &AppHandle) -> Arc<Self> {
        let path = crate::shields::data_dir(app).map(|d| d.join("visits.json"));
        let data = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Arc::new(Self { data: Mutex::new(data), path, pending: Mutex::new(false), writing: Mutex::new(()), imported: Mutex::new(None) })
    }

    pub fn visit(self: &Arc<Self>, url: &str, title: &str) {
        if self.data.lock().unwrap().visit(url, title, now_ms()) {
            self.save_soon();
        }
    }

    pub fn retitle(self: &Arc<Self>, url: &str, title: &str) {
        if self.data.lock().unwrap().retitle(url, title) {
            self.save_soon();
        }
    }

    pub fn reload_imported(&self) {
        *self.imported.lock().unwrap() = None;
    }

    /// Besuche ab `since` (ms) loeschen, auch aus dem importierten Verlauf.
    fn forget_since(&self, app: &AppHandle, since: i64) -> Result<(), String> {
        self.data.lock().unwrap().items.retain(|h| h.last < since);
        self.save();
        self.reload_imported();
        let mut old = crate::brave_import::imported_history(app);
        let n = old.len();
        old.retain(|h| h.last < since);
        if old.len() != n {
            crate::brave_import::store(app, "history.json", &old)?;
        }
        Ok(())
    }

    /// Hoechstens alle 2 s schreiben, nie im UI-Thread.
    fn save_soon(self: &Arc<Self>) {
        if std::mem::replace(&mut *self.pending.lock().unwrap(), true) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            *me.pending.lock().unwrap() = false;
            me.save();
        });
    }

    pub fn save(&self) {
        let Some(p) = &self.path else { return };
        // Beim Schreiben ist nur `writing` gesperrt: Besuche melden sich im UI-Thread, der nie auf die Platte warten soll
        let _one = self.writing.lock().unwrap();
        let text = serde_json::to_string(&*self.data.lock().unwrap());
        let tmp = p.with_extension("part");
        if let Ok(t) = text {
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }
}

/// Eigene und importierte Besuche zusammenfuehren, neueste zuerst.
fn merged(own: &[HistoryItem], imported: &[HistoryItem], query: &str, limit: usize) -> Vec<HistoryItem> {
    let q = query.trim().to_lowercase();
    let mut by_url: HashMap<String, HistoryItem> = HashMap::new();
    for h in imported.iter().chain(own) {
        if !q.is_empty() && !h.url.to_lowercase().contains(&q) && !h.title.to_lowercase().contains(&q) {
            continue;
        }
        by_url
            .entry(h.url.clone())
            .and_modify(|o| {
                o.visits += h.visits;
                if h.last >= o.last {
                    o.last = h.last;
                    if !h.title.is_empty() {
                        o.title = h.title.clone();
                    }
                }
            })
            .or_insert_with(|| h.clone());
    }
    let mut v: Vec<HistoryItem> = by_url.into_values().collect();
    v.sort_by(|a, b| b.last.cmp(&a.last));
    v.truncate(limit);
    v
}

#[tauri::command]
pub async fn history_list(app: AppHandle, hist: State<'_, Arc<History>>, query: String, limit: usize) -> Result<Vec<HistoryItem>, String> {
    let mut cache = hist.imported.lock().unwrap();
    let imported = cache.get_or_insert_with(|| crate::brave_import::imported_history(&app));
    let d = hist.data.lock().unwrap();
    Ok(merged(&d.items, imported, &query, limit.min(500)))
}

/// Aufzeichnung abfragen (`set` leer) oder umschalten.
#[tauri::command]
pub async fn history_enabled(hist: State<'_, Arc<History>>, set: Option<bool>) -> Result<bool, String> {
    if let Some(on) = set {
        hist.data.lock().unwrap().enabled = on;
        hist.save();
    }
    Ok(hist.data.lock().unwrap().enabled)
}

/// "Browserdaten loeschen". `minutes` = Zeitraum, 0 = alles. `ui_state` ist der lokale Speicher der Oberflaeche
/// (Favoriten, Sitzung ...): WebView2 loescht ihn mit den Websitedaten, script.js schreibt ihn danach zurueck.
/// Bis dahin liegt er als Datei bereit, damit auch ein Absturz nichts kostet.
#[tauri::command]
pub async fn clear_data(app: AppHandle, what: Vec<String>, minutes: i64, ui_state: String) -> Result<(), String> {
    let has = |k: &str| what.iter().any(|w| w == k);
    let since = if minutes > 0 { now_ms() - minutes * 60_000 } else { i64::MIN };
    if has("history") {
        app.state::<Arc<History>>().forget_since(&app, since)?;
    }
    if has("downloads") {
        app.state::<Arc<crate::downloads::Downloads>>().forget_since(since);
    }
    #[cfg(windows)]
    if has("cookies") || has("cache") {
        if has("cookies") {
            std::fs::write(backup_path(&app)?, ui_state).map_err(|e| e.to_string())?;
        }
        let ui = app.get_webview("ui").ok_or("Oberflaeche fehlt")?;
        let start = (minutes > 0).then_some(since as f64 / 1000.0);
        crate::page_win::clear_profile(&ui, has("cookies"), has("cache"), start).await?;
    }
    #[cfg(not(windows))]
    let _ = ui_state;
    Ok(())
}

fn backup_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::shields::data_dir(app).ok_or("Kein Datenordner")?.join("ui-backup.json"))
}

/// Sicherung des Oberflaechen-Speichers holen; `done` = zurueckgeschrieben, Datei entfernen.
#[tauri::command]
pub async fn ui_backup(app: AppHandle, done: bool) -> Result<Option<String>, String> {
    let p = backup_path(&app)?;
    if done {
        let _ = std::fs::remove_file(&p);
        return Ok(None);
    }
    Ok(std::fs::read_to_string(p).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn besuche_zaehlen() {
        let mut d = Data::default();
        assert!(d.visit("https://a.example/", "A", 1_000_000));
        d.visit("https://a.example/", "", 1_030_000); // Neuladen
        d.visit("https://b.example/", "B", 1_040_000);
        assert_eq!((d.items.len(), d.items[0].visits, d.items[0].title.as_str()), (2, 1, "A"));
        d.visit("https://a.example/", "A2", 2_000_000);
        assert_eq!((d.items[1].url.as_str(), d.items[1].visits, d.items[1].title.as_str()), ("https://a.example/", 2, "A2"));
        assert!(!d.visit("about:blank", "", 1));
        d.enabled = false;
        assert!(!d.visit("https://c.example/", "", 1));
    }

    #[test]
    fn mischen_ohne_doppelte() {
        let h = |u: &str, t: &str, last| HistoryItem { url: u.into(), title: t.into(), visits: 1, last };
        let v = merged(&[h("https://a.example/", "neu", 9)], &[h("https://a.example/", "alt", 1), h("https://b.example/", "B", 5)], "", 10);
        assert_eq!(v.iter().map(|x| (x.title.as_str(), x.visits)).collect::<Vec<_>>(), [("neu", 2), ("B", 1)]);
        assert_eq!(merged(&[h("https://a.example/", "Katze", 9)], &[], "KATZ", 10).len(), 1);
    }
}
