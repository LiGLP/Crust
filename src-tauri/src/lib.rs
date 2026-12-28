//! Crust – Tab-Webviews.
//!
//! Das UI (Tab-Leiste, Menues, Einstellungen ...) ist die Haupt-Webview aus `../frontend`.
//! Jede echte Webseite laeuft in einer eigenen Kind-Webview (`tab-<id>`), die genau ueber
//! dem Inhaltsbereich des UIs liegt. Speicher sparen:
//!   * Webviews werden erst beim ersten Seitenaufruf erzeugt (Neuer Tab / Einstellungen = 0 MB extra),
//!   * nicht sichtbare Tabs werden vom UI geschlossen ("schlafen") und bei Bedarf neu geladen,
//!   * es ist immer hoechstens eine Webview sichtbar.
mod brave_import;
mod downloads;
mod extensions;
mod history;
mod icons;
#[cfg(windows)]
mod keys_win;
#[cfg(windows)]
mod page_win;
mod prefs;
#[cfg(windows)]
mod shell_win;
#[cfg(windows)]
mod win_clip;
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

/// Adresse, mit der Windows Crust gestartet hat (einmal abholen).
struct StartUrl(Mutex<Option<String>>);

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

/// Gerade sichtbare Tab-Webview.
#[derive(Default)]
struct Shown(Mutex<Option<String>>);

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
    downloads: State<'_, Arc<downloads::Downloads>>,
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
    // Erst fertig einrichten, dann laden: so sehen die Shields auch die allerersten Anfragen
    let wv = match app.get_webview(&label(id)) {
        Some(wv) => {
            place(&wv, b);
            wv
        }
        None => create_tab(&app, shields.inner().clone(), downloads.inner().clone(), id, b)?,
    };
    wv.navigate(url).map_err(|e| e.to_string())
}

/// Webview schon beim Tippen der Adresse anlegen (unsichtbar): die Seite erscheint dann schneller.
#[tauri::command]
async fn tab_prepare(
    app: AppHandle,
    layout: State<'_, Layout>,
    shields: State<'_, Arc<Shields>>,
    downloads: State<'_, Arc<downloads::Downloads>>,
    id: u32,
) -> Result<(), String> {
    if app.get_webview(&label(id)).is_none() {
        let b = *layout.0.lock().unwrap();
        let away = Bounds { x: -20000.0, ..b };
        let wv = create_tab(&app, shields.inner().clone(), downloads.inner().clone(), id, away)?;
        let _ = wv.hide();
    }
    Ok(())
}

/// Leere Webview fuer einen Tab, fertig eingerichtet, aber noch ohne Seite und ohne Fokus.
fn create_tab(app: &AppHandle, sh: Arc<Shields>, dl: Arc<downloads::Downloads>, id: u32, b: Bounds) -> Result<tauri::Webview, String> {
    let window = app.get_window("main").ok_or("Hauptfenster fehlt")?;

    let (a1, a2, a3) = (app.clone(), app.clone(), app.clone());
    let a4 = app.clone();
    let sh_page = sh.clone();
    let store = app.state::<Arc<prefs::Store>>().inner().clone();
    let builder = WebviewBuilder::new(label(id), WebviewUrl::External(Url::parse("about:blank").unwrap()))
        .focused(false)
        .additional_browser_args(store.args())
        // Fingerprinting-Schutz laeuft vor jedem Seitenskript, auch in iframes
        .initialization_script_for_all_frames(shields::fp_script(&sh))
        .browser_extensions_enabled(true)
        // Downloads: in den Downloads-Ordner, Liste fuehren
        .on_download(move |_wv, ev| {
            // Fortschritt und Ende: page_win.rs
            if let tauri::webview::DownloadEvent::Requested { url, destination } = ev {
                *destination = dl.start(&a4, id, url.as_str(), destination);
            }
            true
        })
        // Nur Webseiten erlauben, keine file:/javascript:-Navigation
        .on_navigation(move |u| {
            let ok = matches!(u.scheme(), "http" | "https" | "about");
            if ok && u.scheme() != "about" {
                let _ = a1.emit(
                    "tab-event",
                    // Ladebalken sofort beim Klick starten, nicht erst wenn der Server antwortet
                    TabEvent { id, url: Some(u.to_string()), title: None, loading: Some(true) },
                );
            }
            ok
        })
        .on_page_load(move |wv, payload| {
            let loading = matches!(payload.event(), PageLoadEvent::Started);
            let url = payload.url().to_string();
            if url == "about:blank" {
                return;
            }
            if loading {
                sh_page.page_started(id, &url);
            } else {
                sh_page.page_finished(id);
                sh_page.emit(&a2, id, true);
            }
            // Anzeigen-Platzhalter schon beim ersten Inhalt ausblenden, sonst springt das Layout
            // am Ende des Ladens; beim Fertigwerden nochmal, falls die Seite den Stil entfernt hat.
            if let Some(css) = sh_page.cosmetic_css(&url) {
                let _ = wv.eval(shields::cosmetic_script(&css));
            }
            let _ = a2.emit("tab-event", TabEvent { id, url: Some(url), title: None, loading: Some(loading) });
        })
        .on_document_title_changed(move |_wv, title| {
            if title == "about:blank" {
                return;
            }
            let _ = a3.emit("tab-event", TabEvent { id, url: None, title: Some(title), loading: None });
        });

    let wv = window
        .add_child(builder, LogicalPosition::new(b.x, b.y), LogicalSize::new(b.w.max(1.0), b.h.max(1.0)))
        .map_err(|e| e.to_string())?;
    // Shields: Anfragen dieser Webview vor dem Laden pruefen (WebView2)
    #[cfg(windows)]
    {
        shields_win::attach(&wv, id, sh, app.clone());
        keys_win::attach(&wv, app.clone());
        page_win::attach(&wv, id, app.state::<Arc<history::History>>().inner().clone(), app.clone());
        page_win::apply_page(&wv, &store.get());
    }
    Ok(wv)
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
        // Natives Neuladen wirkt sofort, auch wenn das Skript der Seite gerade beschaeftigt ist
        #[cfg(windows)]
        wv.with_webview(|pw| unsafe {
            if let Ok(core) = pw.controller().CoreWebView2() {
                let _ = core.Reload();
            }
        })
        .map_err(|e| e.to_string())?;
        #[cfg(not(windows))]
        wv.eval("location.reload()").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn focus(wv: &tauri::Webview) {
    #[cfg(windows)]
    keys_win::focus(wv);
    #[cfg(not(windows))]
    let _ = wv.set_focus();
}

/// Zoom der Seite, 1.0 = 100 %.
#[tauri::command]
async fn tab_zoom(app: AppHandle, id: u32, factor: f64) -> Result<(), String> {
    match app.get_webview(&label(id)) {
        Some(wv) => wv.set_zoom(factor.clamp(0.25, 5.0)).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Suche auf der Seite, siehe `page_win::find`. `open` = Suchleiste sichtbar.
#[tauri::command]
async fn tab_find(app: AppHandle, id: u32, term: Option<String>, back: bool, open: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        keys_win::FIND_OPEN.store(open, std::sync::atomic::Ordering::Relaxed);
        if let Some(wv) = app.get_webview(&label(id)) {
            page_win::find(&wv, id, term, back, app.clone())?;
            if !open {
                focus(&wv);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (app, id, term, back, open);
    Ok(())
}

#[tauri::command]
async fn tab_mute(app: AppHandle, id: u32, on: bool) -> Result<(), String> {
    #[cfg(windows)]
    if let Some(wv) = app.get_webview(&label(id)) {
        return page_win::mute(&wv, on);
    }
    let _ = (app, id, on);
    Ok(())
}

#[tauri::command]
async fn start_url(s: State<'_, StartUrl>) -> Result<Option<String>, String> {
    Ok(s.0.lock().unwrap().take())
}

/// Vollbild des Fensters ein- oder ausschalten.
#[tauri::command]
async fn win_fullscreen(app: AppHandle, on: bool) -> Result<(), String> {
    app.get_window("main").ok_or("Hauptfenster fehlt")?.set_fullscreen(on).map_err(|e| e.to_string())
}

/// Minimiert: Oberflaeche und Seite pausieren (keine Animationen, kein Zeichnen) und Speicher freigeben,
/// beim Zurueckholen wieder normal. Hintergrund-Tabs bleiben immer sparsam.
#[cfg(windows)]
pub(crate) fn set_minimized(app: &AppHandle, min: bool) {
    let shown = app.state::<Shown>().0.lock().unwrap().clone();
    for (name, wv) in app.webviews() {
        if name == "ui" || Some(&name) == shown.as_ref() {
            save_memory(&wv, min);
            let _ = if min { wv.hide() } else { wv.show() };
        }
    }
}

/// Druckdialog der Seite.
#[tauri::command]
async fn tab_print(app: AppHandle, id: u32) -> Result<(), String> {
    match app.get_webview(&label(id)) {
        Some(wv) => wv.eval("window.print()").map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Zeigt die Webview von `id` und versteckt alle anderen (`None` = alle verstecken).
#[tauri::command]
async fn tab_show(app: AppHandle, shown: State<'_, Shown>, id: Option<u32>) -> Result<(), String> {
    let wanted = id.map(label);
    *shown.0.lock().unwrap() = wanted.clone();
    for (name, wv) in app.webviews() {
        if !name.starts_with(PREFIX) {
            continue;
        }
        if Some(&name) != wanted.as_ref() {
            let _ = wv.hide();
            save_memory(&wv, true);
        }
    }
    // Tastatur gehoert jetzt der sichtbaren Seite, ohne Seite der Oberflaeche
    if let Some(wv) = wanted.and_then(|w| app.get_webview(&w)) {
        save_memory(&wv, false);
        let _ = wv.show();
        focus(&wv);
    } else if let Some(ui) = app.get_webview("ui") {
        focus(&ui);
    }
    Ok(())
}

/// Unsichtbare Webviews geben Zwischenspeicher frei. Skripte, Musik und Downloads laufen normal weiter.
fn save_memory(wv: &tauri::Webview, low: bool) {
    #[cfg(windows)]
    let _ = wv.with_webview(move |pw| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows::core::Interface;
        if let Ok(core) = pw.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
            let _ = core.SetMemoryUsageTargetLevel(if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            });
        }
    });
    #[cfg(not(windows))]
    let _ = (wv, low);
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

#[derive(serde::Deserialize)]
struct HoleArg {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
}

/// Popups der Oberflaeche liegen scheinbar ueber der Seite: dafuer Loecher in alle Seiten-Webviews stanzen.
#[tauri::command]
async fn tab_holes(app: AppHandle, holes: Vec<HoleArg>) -> Result<(), String> {
    #[cfg(windows)]
    {
        let hs: Vec<win_clip::Hole> = holes
            .iter()
            .filter(|h| h.w > 0.0 && h.h > 0.0)
            .map(|h| win_clip::Hole { x: h.x, y: h.y, w: h.w, h: h.h, r: h.r })
            .collect();
        for (name, wv) in app.webviews() {
            if name.starts_with(PREFIX) {
                let scale = wv.window().scale_factor().unwrap_or(1.0);
                let hs = hs.clone();
                let _ = wv.with_webview(move |pw| win_clip::apply(pw, scale, &hs));
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (app, holes);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    let url = {
        let url = shell_win::url_arg(std::env::args());
        if shell_win::hand_over(url.as_deref()) {
            return; // Crust laeuft schon und hat die Adresse uebernommen
        }
        url
    };
    #[cfg(not(windows))]
    let url = None;
    tauri::Builder::default()
        .manage(StartUrl(Mutex::new(url)))
        .manage(Layout::default())
        .manage(Shown::default())
        .setup(|app| {
            // Shields: Einstellungen laden, Filterlisten im Hintergrund bauen
            let store = prefs::Store::new(app.handle());
            app.manage(store.clone());
            let sh = Shields::new(app.handle());
            app.manage(sh.clone());
            app.manage(downloads::Downloads::new(app.handle()));
            app.manage(history::History::new(app.handle()));
            shields::spawn_loader(app.handle().clone(), sh);
            shields::spawn_extra(app.handle().clone());

            // Fenster ohne Webview + UI-Webview als Kind: so duerfen Tab-Webviews darueber liegen.
            let window = tauri::window::WindowBuilder::new(app, "main")
                .title("Crust")
                .inner_size(1280.0, 800.0)
                .min_inner_size(760.0, 520.0)
                .decorations(false)
                .center()
                .build()?;
            let size = window.inner_size()?;
            // Direkt nach dem Schliessen neu gestartet, raeumt WebView2 das Profil manchmal noch auf
            // ("Ressource wird bereits verwendet"): kurz warten statt abstuerzen.
            let started = std::time::Instant::now();
            while let Err(e) = window.add_child(
                WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())).auto_resize().browser_extensions_enabled(true).additional_browser_args(store.args()),
                LogicalPosition::new(0.0, 0.0),
                size,
            ) {
                if started.elapsed().as_secs() >= 10 {
                    return Err(e.into());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            // Installierte Chrome-Erweiterungen laden
            #[cfg(windows)]
            if let Some(ui) = app.get_webview("ui") {
                keys_win::watch_focus(&ui);
                keys_win::watch_window(&window);
                extensions::load_all(app.handle(), &ui);
                page_win::apply_profile(&ui, &store.get());
                shell_win::open_inbox(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, ev| {
            if let tauri::WindowEvent::CloseRequested { .. } = ev {
                window.state::<Arc<history::History>>().save(); // letzte Besuche nicht verlieren
                #[cfg(windows)]
                shell_win::close_inbox();
            }
        })
        .invoke_handler(tauri::generate_handler![
            tab_open,
            tab_prepare,
            tab_navigate,
            tab_reload,
            tab_print,
            start_url,
            prefs::prefs_get,
            prefs::prefs_set,
            prefs::app_restart,
            prefs::app_about,
            prefs::update_check,
            shell_win::default_browser_get,
            shell_win::default_browser_set,
            shell_win::pick_folder,
            shell_win::open_data_dir,
            page_win::forget_site,
            tab_mute,
            win_fullscreen,
            tab_zoom,
            tab_find,
            tab_show,
            tab_close,
            tab_layout,
            tab_holes,
            shields::shields_get,
            shields::shields_site,
            shields::shields_global,
            shields::stats_get,
            icons::favicon_get,
            downloads::downloads_list,
            downloads::download_open,
            downloads::download_reveal,
            downloads::downloads_clear,
            downloads::download_cancel,
            history::clear_data,
            history::ui_backup,
            extensions::ext_list,
            extensions::ext_prepare,
            extensions::ext_commit,
            extensions::ext_discard,
            extensions::ext_enable,
            extensions::ext_page_state,
            extensions::ext_remove,
            brave_import::import_detect,
            brave_import::import_brave,
            brave_import::bookmarks_list,
            brave_import::bookmark_toggle,
            history::history_list,
            history::history_enabled,
            brave_import::passwords_list,
            brave_import::password_reveal,
            brave_import::import_passwords_csv,
            brave_import::csv_find,
            brave_import::csv_take,
            brave_import::password_fill,
            brave_import::password_delete
        ])
        .run(tauri::generate_context!())
        .expect("Crust konnte nicht gestartet werden");
}
