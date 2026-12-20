//! Crust – Tab-Webviews.
//!
//! Das UI (Tab-Leiste, Menues, Einstellungen ...) ist die Haupt-Webview aus `../frontend`.
//! Jede echte Webseite laeuft in einer eigenen Kind-Webview (`tab-<id>`), die genau ueber
//! dem Inhaltsbereich des UIs liegt. Speicher sparen:
//!   * Webviews werden erst beim ersten Seitenaufruf erzeugt (Neuer Tab / Einstellungen = 0 MB extra),
//!   * nicht sichtbare Tabs werden vom UI geschlossen ("schlafen") und bei Bedarf neu geladen,
//!   * es ist immer hoechstens eine Webview sichtbar.
mod shields;
#[cfg(windows)]
mod shields_win;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use shields::Shields;
use tauri::{
    webview::{PageLoadEvent, WebviewBuilder},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, Url, WebviewUrl,
};

const PREFIX: &str = "tab-";

#[derive(Default, Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Zuletzt vom UI gemeldeter Inhaltsbereich (logische Pixel).
#[derive(Default)]
struct Layout(Mutex<Bounds>);

#[derive(Clone, Serialize)]
struct TabEvent {
    id: u32,
    url: Option<String>,
    title: Option<String>,
    loading: Option<bool>,
}

fn label(id: u32) -> String {
    format!("{PREFIX}{id}")
}

/// Nur http(s) darf geladen werden.
fn parse_web_url(url: &str) -> Result<Url, String> {
    let u = Url::parse(url).map_err(|e| e.to_string())?;
    match u.scheme() {
        "http" | "https" => Ok(u),
        other => Err(format!("Schema nicht erlaubt: {other}")),
    }
}

fn place(wv: &tauri::Webview, b: Bounds) {
    let _ = wv.set_position(LogicalPosition::new(b.x, b.y));
    let _ = wv.set_size(LogicalSize::new(b.w.max(1.0), b.h.max(1.0)));
}

#[tauri::command]
async fn tab_open(
    app: AppHandle,
    layout: State<'_, Layout>,
    shields: State<'_, Arc<Shields>>,
    id: u32,
    url: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    let url = parse_web_url(&url)?;
    let b = Bounds { x, y, w, h };
    *layout.0.lock().unwrap() = b;

    if let Some(wv) = app.get_webview(&label(id)) {
        place(&wv, b);
        wv.navigate(url).map_err(|e| e.to_string())?;
        return Ok(());
    }

    let window = app.get_window("main").ok_or("Hauptfenster fehlt")?;

    let (a1, a2, a3) = (app.clone(), app.clone(), app.clone());
    let sh: Arc<Shields> = shields.inner().clone();
    let sh_page = sh.clone();
    let builder = WebviewBuilder::new(label(id), WebviewUrl::External(url))
        // Fingerprinting-Schutz laeuft vor jedem Seitenskript, auch in iframes
        .initialization_script_for_all_frames(shields::fp_script(&sh))
        // Nur Webseiten erlauben, keine file:/javascript:-Navigation
        .on_navigation(move |u| {
            let ok = matches!(u.scheme(), "http" | "https" | "about");
            if ok && u.scheme() != "about" {
                let _ = a1.emit(
                    "tab-event",
                    TabEvent { id, url: Some(u.to_string()), title: None, loading: None },
                );
            }
            ok
        })
        .on_page_load(move |wv, payload| {
            let loading = matches!(payload.event(), PageLoadEvent::Started);
            let url = payload.url().to_string();
            if loading {
                sh_page.page_started(id, &url);
            } else {
                sh_page.page_finished(id);
                // Anzeigen-Platzhalter dieser Seite ausblenden
                if let Some(css) = sh_page.cosmetic_css(&url) {
                    let _ = wv.eval(shields::cosmetic_script(&css));
                }
                sh_page.emit(&a2, id, true);
            }
            let _ = a2.emit("tab-event", TabEvent { id, url: Some(url), title: None, loading: Some(loading) });
        })
        .on_document_title_changed(move |_wv, title| {
            let _ = a3.emit("tab-event", TabEvent { id, url: None, title: Some(title), loading: None });
        });

    let _wv = window
        .add_child(builder, LogicalPosition::new(b.x, b.y), LogicalSize::new(b.w.max(1.0), b.h.max(1.0)))
        .map_err(|e| e.to_string())?;
    // Shields: Anfragen dieser Webview vor dem Laden pruefen (WebView2)
    #[cfg(windows)]
    shields_win::attach(&_wv, id, sh, app.clone());
    Ok(())
}

#[tauri::command]
async fn tab_navigate(app: AppHandle, id: u32, url: String) -> Result<(), String> {
    let url = parse_web_url(&url)?;
    if let Some(wv) = app.get_webview(&label(id)) {
        wv.navigate(url).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn tab_reload(app: AppHandle, id: u32) -> Result<(), String> {
    if let Some(wv) = app.get_webview(&label(id)) {
        wv.eval("location.reload()").map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Zeigt die Webview von `id` und versteckt alle anderen (`None` = alle verstecken).
#[tauri::command]
async fn tab_show(app: AppHandle, id: Option<u32>) -> Result<(), String> {
    let wanted = id.map(label);
    for (name, wv) in app.webviews() {
        if !name.starts_with(PREFIX) {
            continue;
        }
        if Some(&name) == wanted.as_ref() {
            let _ = wv.show();
        } else {
            let _ = wv.hide();
        }
    }
    Ok(())
}

#[tauri::command]
async fn tab_close(app: AppHandle, shields: State<'_, Arc<Shields>>, id: u32) -> Result<(), String> {
    shields.forget_tab(id);
    if let Some(wv) = app.get_webview(&label(id)) {
        wv.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Inhaltsbereich hat sich geaendert (Fenstergroesse, Seitenleiste ...).
#[tauri::command]
async fn tab_layout(
    app: AppHandle,
    layout: State<'_, Layout>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    let b = Bounds { x, y, w, h };
    *layout.0.lock().unwrap() = b;
    for (name, wv) in app.webviews() {
        if name.starts_with(PREFIX) {
            place(&wv, b);
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Layout::default())
        .setup(|app| {
            // Shields: Einstellungen laden, Filterlisten im Hintergrund bauen
            let sh = Shields::new(app.handle());
            app.manage(sh.clone());
            shields::spawn_loader(app.handle().clone(), sh);

            // Fenster ohne Webview + UI-Webview als Kind: so duerfen Tab-Webviews darueber liegen.
            let window = tauri::window::WindowBuilder::new(app, "main")
                .title("Crust")
                .inner_size(1280.0, 800.0)
                .min_inner_size(760.0, 520.0)
                .decorations(false)
                .center()
                .build()?;
            let size = window.inner_size()?;
            window.add_child(
                WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())).auto_resize(),
                LogicalPosition::new(0.0, 0.0),
                size,
            )?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tab_open,
            tab_navigate,
            tab_reload,
            tab_show,
            tab_close,
            tab_layout,
            shields::shields_get,
            shields::shields_site,
            shields::shields_global
        ])
        .run(tauri::generate_context!())
        .expect("Crust konnte nicht gestartet werden");
}
