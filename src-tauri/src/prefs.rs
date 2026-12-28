//! Einstellungen, die das Backend braucht (prefs.json). Reine Oberflaechen-Einstellungen bleiben im UI.
//! Manche gelten sofort, andere sind Startoptionen der Browser-Engine und brauchen einen Neustart.
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub javascript: bool,
    pub popups: bool,
    /// Cookies einer Website loeschen, sobald ihr letzter Tab zugeht
    pub forget: bool,
    /// 0 = wie Windows, 1 = hell, 2 = dunkel
    pub scheme: u8,
    // Berechtigungen: true = Website darf fragen, false = immer blockieren
    pub ask_location: bool,
    pub ask_camera: bool,
    pub ask_microphone: bool,
    pub ask_notifications: bool,
    pub ask_clipboard: bool,
    pub save_passwords: bool,
    pub form_fill: bool,
    pub download_dir: String,
    // Shields
    pub social_facebook: bool,
    pub social_x: bool,
    pub list_german: bool,
    pub list_cookie: bool,
    pub filters: String,
    // erst nach Neustart
    pub smartscreen: bool,
    pub gpu: bool,
    pub force_dark: bool,
    pub lang: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            javascript: true,
            popups: false,
            forget: false,
            scheme: 0,
            ask_location: true,
            ask_camera: true,
            ask_microphone: true,
            ask_notifications: true,
            ask_clipboard: true,
            save_passwords: false,
            form_fill: true,
            download_dir: String::new(),
            social_facebook: true,
            social_x: true,
            list_german: false,
            list_cookie: false,
            filters: String::new(),
            smartscreen: false,
            gpu: true,
            force_dark: false,
            lang: String::new(),
        }
    }
}

const FILE: &str = "prefs.json";
const LANGS: [&str; 10] = ["de", "en", "fr", "es", "it", "nl", "pl", "pt", "tr", "uk"];

impl Prefs {
    /// Startoptionen fuer WebView2. Muessen in allen Webviews gleich sein, deshalb zaehlt der Stand beim Start.
    fn browser_args(&self) -> String {
        // msWebOOUI, msPdfOOUI: Voreinstellung von wry (kein Edge-Minimenue)
        let mut a = String::from("--disable-features=msWebOOUI,msPdfOOUI");
        if !self.smartscreen {
            a.push_str(",msSmartScreenProtection");
        }
        if self.force_dark {
            a.push_str(" --enable-features=WebContentsForceDark");
        }
        if !self.gpu {
            a.push_str(" --disable-gpu");
        }
        if LANGS.contains(&self.lang.as_str()) {
            let list = if self.lang == "en" { "en-US,en".to_string() } else { format!("{},en-US,en", self.lang) };
            a.push_str(&format!(" --accept-lang={list}"));
        }
        a
    }

    fn merged(&self, patch: &serde_json::Value) -> Result<Self, String> {
        let mut v = serde_json::to_value(self).map_err(|e| e.to_string())?;
        let map = v.as_object_mut().ok_or("Einstellungen beschädigt")?;
        for (k, x) in patch.as_object().ok_or("ungültige Einstellung")? {
            if !map.contains_key(k) {
                return Err(format!("unbekannte Einstellung: {k}"));
            }
            map.insert(k.clone(), x.clone());
        }
        let p: Self = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if p.scheme > 2 || !(p.lang.is_empty() || LANGS.contains(&p.lang.as_str())) {
            return Err("ungültiger Wert".into());
        }
        if !p.download_dir.is_empty() && !std::path::Path::new(&p.download_dir).is_dir() {
            return Err("Diesen Ordner gibt es nicht.".into());
        }
        Ok(p)
    }

    /// Eigene Filterregeln als Text (leer = keine zweite Filter-Engine noetig).
    pub fn extra_rules(&self) -> String {
        let mut t = String::new();
        if !self.social_facebook {
            for h in ["facebook.com", "facebook.net", "fbcdn.net"] {
                t.push_str(&format!("||{h}^$third-party,domain=~facebook.com|~facebook.net|~messenger.com|~instagram.com|~whatsapp.com\n"));
            }
        }
        if !self.social_x {
            for h in ["platform.twitter.com", "platform.x.com", "syndication.twitter.com", "cdn.syndication.twimg.com"] {
                t.push_str(&format!("||{h}^$third-party,domain=~x.com|~twitter.com\n"));
            }
        }
        t.push_str(&self.filters);
        t
    }
}

pub struct Store {
    now: RwLock<Prefs>,
    args: String,
}

impl Store {
    pub fn new(app: &AppHandle) -> Arc<Self> {
        let p: Prefs = crate::shields::data_dir(app)
            .and_then(|d| std::fs::read_to_string(d.join(FILE)).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Arc::new(Self { args: p.browser_args(), now: RwLock::new(p) })
    }
    pub fn get(&self) -> Prefs {
        self.now.read().unwrap().clone()
    }
    pub fn args(&self) -> &str {
        &self.args
    }
}

pub fn get(app: &AppHandle) -> Prefs {
    app.state::<Arc<Store>>().get()
}

#[derive(Serialize)]
pub struct View {
    prefs: Prefs,
    /// Eine Startoption hat sich geaendert
    restart: bool,
    download_dir: String,
}

fn view(app: &AppHandle, s: &Store) -> View {
    let prefs = s.get();
    let download_dir = crate::downloads::folder(app).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    View { restart: prefs.browser_args() != s.args, prefs, download_dir }
}

#[tauri::command]
pub async fn prefs_get(app: AppHandle, s: State<'_, Arc<Store>>) -> Result<View, String> {
    Ok(view(&app, &s))
}

/// Teil-Aenderung (`null` = alles zuruecksetzen).
#[tauri::command]
pub async fn prefs_set(app: AppHandle, s: State<'_, Arc<Store>>, patch: serde_json::Value) -> Result<View, String> {
    let (old, new) = {
        let mut now = s.now.write().unwrap();
        let new = if patch.is_null() { Prefs::default() } else { now.merged(&patch)? };
        crate::brave_import::store(&app, FILE, &new)?;
        (std::mem::replace(&mut *now, new.clone()), new)
    };
    if old.extra_rules() != new.extra_rules() || (old.list_german, old.list_cookie) != (new.list_german, new.list_cookie) {
        crate::shields::spawn_extra(app.clone());
    }
    #[cfg(windows)]
    {
        if let Some(ui) = app.get_webview("ui") {
            crate::page_win::apply_profile(&ui, &new);
            crate::page_win::reset_blocked(&ui, &old, &new);
        }
        for (name, wv) in app.webviews() {
            if name.starts_with(crate::PREFIX) {
                crate::page_win::apply_page(&wv, &new);
            }
        }
    }
    Ok(view(&app, &s))
}

#[tauri::command]
pub async fn app_restart(app: AppHandle) {
    app.state::<Arc<crate::history::History>>().save();
    #[cfg(windows)]
    let _ = app.run_on_main_thread(crate::shell_win::close_inbox);
    app.restart();
}

#[derive(Serialize)]
pub struct About {
    version: String,
    engine: String,
    data_dir: String,
}

#[tauri::command]
pub async fn app_about(app: AppHandle) -> Result<About, String> {
    Ok(About {
        version: app.package_info().version.to_string(),
        engine: tauri::webview_version().unwrap_or_default(),
        data_dir: crate::shields::data_dir(&app).map(|d| d.to_string_lossy().to_string()).unwrap_or_default(),
    })
}

/// Neueste Version auf GitHub (nur auf Knopfdruck).
#[tauri::command]
pub async fn update_check() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut c = std::process::Command::new("curl.exe");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        let o = c.args(["-fsSL", "--max-time", "15", "-A", "Crust", "https://api.github.com/repos/LiGLP/Crust/releases/latest"]).output().map_err(|e| e.to_string())?;
        let j: serde_json::Value = serde_json::from_slice(&o.stdout).map_err(|_| "GitHub ist gerade nicht erreichbar.".to_string())?;
        j["tag_name"].as_str().map(|t| t.trim_start_matches('v').to_string()).ok_or_else(|| "Keine Version gefunden.".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn aendern_und_pruefen() {
        let p = Prefs::default();
        assert!(!p.merged(&json!({"javascript": false})).unwrap().javascript);
        assert!(p.merged(&json!({"scheme": 9})).is_err());
        assert!(p.merged(&json!({"lang": "de --no-sandbox"})).is_err());
        assert!(p.merged(&json!({"gibtsnicht": 1})).is_err());
        assert!(p.merged(&json!({"javascript": "ja"})).is_err());
        assert!(p.merged(&json!({"download_dir": "Q:\\gibt\\es\\nicht"})).is_err());
    }

    #[test]
    fn startoptionen() {
        let mut p = Prefs::default();
        assert_eq!(p.browser_args(), "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection");
        p.smartscreen = true;
        p.lang = "fr".into();
        assert_eq!(p.browser_args(), "--disable-features=msWebOOUI,msPdfOOUI --accept-lang=fr,en-US,en");
        assert!(p.extra_rules().is_empty());
    }
}
