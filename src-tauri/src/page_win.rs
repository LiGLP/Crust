//! Ereignisse einer Seite, die Tauri nicht weitergibt (WebView2): Adresswechsel ohne Neuladen
//! (YouTube, GitHub ...), erfolgreich geladene Seiten fuer den Verlauf und die Suche auf der Seite.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    },
};

use tauri::{AppHandle, Emitter, Manager};
use webview2_com::{
    take_pwstr, DocumentTitleChangedEventHandler, NavigationCompletedEventHandler,
    BytesReceivedChangedEventHandler, ClearBrowsingDataCompletedHandler, DownloadStartingEventHandler, StateChangedEventHandler,
    IsDocumentPlayingAudioChangedEventHandler,
    ContainsFullScreenElementChangedEventHandler, NewWindowRequestedEventHandler,
    SourceChangedEventHandler, PermissionRequestedEventHandler, SetPermissionStateCompletedHandler,
    GetNonDefaultPermissionSettingsCompletedHandler, GetCookiesCompletedHandler,
    FindActiveMatchIndexChangedEventHandler, FindMatchCountChangedEventHandler, FindStartCompletedHandler,
    Microsoft::Web::WebView2::Win32::*,
};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};

use crate::{
    downloads::Downloads,
    history::{now_ms, History},
};

thread_local! {
    /// Laufende Downloads (nur im UI-Thread, COM-Objekte).
    static RUNNING: RefCell<HashMap<u64, ICoreWebView2DownloadOperation>> = RefCell::new(HashMap::new());
}

pub fn cancel_download(id: u64) {
    let op = RUNNING.with(|r| r.borrow().get(&id).cloned());
    if let Some(op) = op {
        let _ = unsafe { op.Cancel() };
    }
}

/// Websitedaten und/oder Cache des Profils loeschen, ab `start` (Sekunden seit 1970) oder ganz.
pub async fn clear_profile(ui: &tauri::Webview, cookies: bool, cache: bool, start: Option<f64>) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    ui.with_webview(move |pw| unsafe {
        let mut kinds = 0;
        if cookies {
            kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0;
        }
        if cache {
            kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0;
        }
        let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(kinds);
        let done = tx.clone();
        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |r| {
            let _ = done.send(r.map_err(|e| e.to_string()));
            Ok(())
        }));
        let run = || -> windows::core::Result<()> {
            let p = pw.controller().CoreWebView2()?.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?;
            match start {
                Some(s) => p.ClearBrowsingDataInTimeRange(kinds, s, now_ms() as f64 / 1000.0 + 1.0, &handler),
                None => p.ClearBrowsingData(kinds, &handler),
            }
        };
        if let Err(e) = run() {
            let _ = tx.send(Err(e.to_string()));
        }
    })
    .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(std::time::Duration::from_secs(60)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| "Das Löschen dauert zu lange.".to_string())?
}

/// Letzter Klick mit der mittleren Maustaste auf einer Seite: der Link gehoert in einen Hintergrund-Tab.
pub static MIDDLE_CLICK: AtomicI64 = AtomicI64::new(0);

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
}

unsafe fn text(get: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if get(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
}

pub fn attach(webview: &tauri::Webview, id: u32, hist: Arc<History>, app: AppHandle) {
    let _ = webview.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let mut token = 0i64;
        // Links, die ein neues Fenster wollen: als Tab oeffnen. Fenster mit eigener Groesse (Anmeldung
        // ueber Google & Co.) bleiben echte Fenster, sie muessen mit der Seite sprechen koennen.
        let a = app.clone();
        let _ = core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut by_user = BOOL(0);
                args.IsUserInitiated(&mut by_user)?;
                if !by_user.as_bool() && !crate::prefs::get(&a).popups {
                    args.SetHandled(true)?; // Pop-up ohne Klick
                    let _ = a.emit_to("ui", "popup-blocked", id);
                    return Ok(());
                }
                let mut sized = BOOL(0);
                if let Ok(f) = args.WindowFeatures() {
                    f.HasSize(&mut sized)?;
                }
                let url = text(|p| args.Uri(p));
                let web = crate::parse_web_url(&url).is_ok();
                if (sized.as_bool() && web) || url.starts_with("about:blank") {
                    return args.SetHandled(false); // wry verwirft neue Fenster sonst
                }
                args.SetHandled(true)?;
                if !web {
                    return Ok(());
                }
                let ctrl = GetAsyncKeyState(0x11) < 0 && GetAsyncKeyState(0x10) >= 0;
                let background = ctrl || now_ms() - MIDDLE_CLICK.load(Ordering::Relaxed) < 1500;
                let _ = a.emit_to("ui", "open-tab", (id, url, background));
                Ok(())
            })),
            &mut token,
        );
        // Downloads: Ziel und Listeneintrag setzt `on_download` (lib.rs) kurz vorher, hier kommen
        // Fortschritt, Ende und Abbrechen dazu.
        if let Ok(c4) = core.cast::<ICoreWebView2_4>() {
            let a = app.clone();
            let _ = c4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let dl = a.state::<Arc<Downloads>>().inner().clone();
                    let Some(item) = dl.id_of(&text(|p| args.ResultFilePath(p))) else { return Ok(()) };
                    let op = args.DownloadOperation()?;
                    RUNNING.with(|r| r.borrow_mut().insert(item, op.clone()));
                    let mut token = 0i64;
                    let (d, a1, last) = (dl.clone(), a.clone(), Cell::new(0i64));
                    op.add_BytesReceivedChanged(
                        &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                            let Some(op) = op else { return Ok(()) };
                            if now_ms() - last.get() < 250 {
                                return Ok(());
                            }
                            last.set(now_ms());
                            let (mut got, mut total) = (0i64, 0i64);
                            op.BytesReceived(&mut got)?;
                            op.TotalBytesToReceive(&mut total)?;
                            d.progress(&a1, item, got.max(0) as u64, total.max(0) as u64);
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    let a2 = a.clone();
                    op.add_StateChanged(
                        &StateChangedEventHandler::create(Box::new(move |op, _| {
                            let Some(op) = op else { return Ok(()) };
                            let (mut state, mut why) = Default::default();
                            op.State(&mut state)?;
                            op.InterruptReason(&mut why)?;
                            let state = match (state, why) {
                                (COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS, _) => return Ok(()),
                                (COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, _) => "done",
                                (_, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED) => "canceled",
                                _ => "failed",
                            };
                            RUNNING.with(|r| r.borrow_mut().remove(&item));
                            dl.finish(&a2, item, state);
                            Ok(())
                        })),
                        &mut token,
                    )
                })),
                &mut token,
            );
        }
        // Berechtigungen: in den Einstellungen blockierte Arten gar nicht erst fragen
        let a = app.clone();
        let _ = core.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PERMISSION_KIND(0);
                args.PermissionKind(&mut kind)?;
                if blocked_kinds(&crate::prefs::get(&a)).contains(&kind) {
                    if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                        a3.SetSavesInProfile(false)?; // gilt nur, solange es so eingestellt ist
                    }
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                }
                Ok(())
            })),
            &mut token,
        );
        // Ton: Lautsprecher am Tab, und Tabs mit Ton gehen nicht schlafen
        if let Ok(c8) = core.cast::<ICoreWebView2_8>() {
            let a = app.clone();
            let _ = c8.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |wv, _| {
                    let Some(wv) = wv else { return Ok(()) };
                    let mut on = BOOL(0);
                    wv.cast::<ICoreWebView2_8>()?.IsDocumentPlayingAudio(&mut on)?;
                    let _ = a.emit_to("ui", "tab-audio", (id, on.as_bool()));
                    Ok(())
                })),
                &mut token,
            );
        }
        // Vollbild-Video: das Fenster zieht mit
        let a = app.clone();
        let _ = core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |wv, _| {
                let Some(wv) = wv else { return Ok(()) };
                let mut on = BOOL(0);
                wv.ContainsFullScreenElement(&mut on)?;
                let _ = a.emit_to("ui", "page-fullscreen", (id, on.as_bool()));
                Ok(())
            })),
            &mut token,
        );
        if let Ok(find) = core.cast::<ICoreWebView2_28>().and_then(|c| c.Find()) {
            let (a, b) = (app.clone(), app.clone());
            let _ = find.add_MatchCountChanged(
                &FindMatchCountChangedEventHandler::create(Box::new(move |f, _| {
                    if let Some(f) = f { report(&a, id, &f) }
                    Ok(())
                })),
                &mut token,
            );
            let _ = find.add_ActiveMatchIndexChanged(
                &FindActiveMatchIndexChangedEventHandler::create(Box::new(move |f, _| {
                    if let Some(f) = f { report(&b, id, &f) }
                    Ok(())
                })),
                &mut token,
            );
        }
        // Adresse wechselte im selben Dokument: der naechste Titel gehoert zu einer neuen Unterseite
        let same_doc = Rc::new(Cell::new(false));

        let (flag, a) = (same_doc.clone(), app);
        let _ = core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |wv, args| {
                let (Some(wv), Some(args)) = (wv, args) else { return Ok(()) };
                let mut new_doc = BOOL(0);
                args.IsNewDocument(&mut new_doc)?;
                flag.set(!new_doc.as_bool());
                if !new_doc.as_bool() {
                    let url = text(|p| wv.Source(p));
                    let _ = a.emit_to("ui", "tab-url", (id, url));
                }
                Ok(())
            })),
            &mut token,
        );

        let (flag, h) = (same_doc, hist.clone());
        let _ = core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |wv, _| {
                let Some(wv) = wv else { return Ok(()) };
                let (url, title) = (text(|p| wv.Source(p)), text(|p| wv.DocumentTitle(p)));
                if flag.take() {
                    h.visit(&url, &title);
                } else {
                    h.retitle(&url, &title);
                }
                Ok(())
            })),
            &mut token,
        );

        let _ = core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |wv, args| {
                let (Some(wv), Some(args)) = (wv, args) else { return Ok(()) };
                let mut ok = BOOL(0);
                args.IsSuccess(&mut ok)?;
                if ok.as_bool() {
                    hist.visit(&text(|p| wv.Source(p)), &text(|p| wv.DocumentTitle(p)));
                }
                Ok(())
            })),
            &mut token,
        );
    });
}

#[derive(Clone, serde::Serialize)]
struct FindState {
    id: u32,
    /// aktueller Treffer, ab 1; 0 = keiner
    index: i32,
    count: i32,
}

/// Suche auf der Seite. `term` = neue Suche (leer beendet sie), sonst zum naechsten/vorigen Treffer.
pub fn find(webview: &tauri::Webview, id: u32, term: Option<String>, back: bool, app: AppHandle) -> Result<(), String> {
    webview
        .with_webview(move |pw| unsafe {
            let run = || -> windows::core::Result<()> {
                let find = pw.controller().CoreWebView2()?.cast::<ICoreWebView2_28>()?.Find()?;
                let Some(term) = term else {
                    return if back { find.FindPrevious() } else { find.FindNext() };
                };
                find.Stop()?;
                if term.is_empty() {
                    return Ok(());
                }
                let opt = pw.environment().cast::<ICoreWebView2Environment15>()?.CreateFindOptions()?;
                opt.SetFindTerm(&HSTRING::from(term))?;
                opt.SetShouldHighlightAllMatches(true)?;
                opt.SetSuppressDefaultFindDialog(true)?;
                let f = find.clone();
                let a = app.clone();
                find.Start(&opt, &FindStartCompletedHandler::create(Box::new(move |_| { report(&a, id, &f); Ok(()) })))
            };
            if run().is_err() {
                // aeltere WebView2-Laufzeit ohne Such-Schnittstelle
                let _ = app.emit_to("ui", "find-state", FindState { id, index: 0, count: -1 });
            }
        })
        .map_err(|e| e.to_string())
}

unsafe fn report(app: &AppHandle, id: u32, f: &ICoreWebView2Find) {
    let (mut index, mut count) = (0, 0);
    let _ = f.ActiveMatchIndex(&mut index);
    let _ = f.MatchCount(&mut count);
    let _ = app.emit_to("ui", "find-state", FindState { id, index: index.max(0), count: count.max(0) });
}

pub fn mute(webview: &tauri::Webview, on: bool) -> Result<(), String> {
    webview
        .with_webview(move |pw| unsafe {
            let _ = pw.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_8>()?.SetIsMuted(on));
        })
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- Einstellungen anwenden

use crate::prefs::Prefs;

fn blocked_kinds(p: &Prefs) -> Vec<COREWEBVIEW2_PERMISSION_KIND> {
    [
        (p.ask_location, COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION),
        (p.ask_camera, COREWEBVIEW2_PERMISSION_KIND_CAMERA),
        (p.ask_microphone, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE),
        (p.ask_notifications, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS),
        (p.ask_clipboard, COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ),
    ]
    .into_iter()
    .filter_map(|(ask, k)| (!ask).then_some(k))
    .collect()
}

unsafe fn set_scheme(core: &ICoreWebView2, scheme: u8) -> windows::core::Result<()> {
    unsafe {
        core.cast::<ICoreWebView2_13>()?.Profile()?.SetPreferredColorScheme(match scheme {
            1 => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
            2 => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
            _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
        })
    }
}

/// Je Webview: JavaScript an oder aus (wirkt ab der naechsten Seite). Das Farbschema gehoert zum Profil,
/// wry stellt es aber mit jedem neuen Tab zurueck.
pub fn apply_page(wv: &tauri::Webview, p: &Prefs) {
    let (js, scheme) = (p.javascript, p.scheme);
    let _ = wv.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let _ = core.Settings().and_then(|s| s.SetIsScriptEnabled(js));
        let _ = set_scheme(&core, scheme);
    });
}

/// Fuer das gemeinsame Profil aller Tabs: Farbschema, Passwoerter, Formulare.
pub fn apply_profile(ui: &tauri::Webview, p: &Prefs) {
    let (scheme, pw_save, forms) = (p.scheme, p.save_passwords, p.form_fill);
    let _ = ui.with_webview(move |pw| unsafe {
        let run = || -> windows::core::Result<()> {
            let core = pw.controller().CoreWebView2()?;
            set_scheme(&core, scheme)?;
            let p6 = core.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile6>()?;
            p6.SetIsPasswordAutosaveEnabled(pw_save)?;
            p6.SetIsGeneralAutofillEnabled(forms)
        };
        let _ = run();
    });
}

/// Neu blockierte Arten: auch schon erteilte Erlaubnisse zuruecknehmen.
pub fn reset_blocked(ui: &tauri::Webview, old: &Prefs, new: &Prefs) {
    let was = blocked_kinds(old);
    let kinds: Vec<_> = blocked_kinds(new).into_iter().filter(|k| !was.contains(k)).collect();
    if kinds.is_empty() {
        return;
    }
    let _ = ui.with_webview(move |pw| unsafe {
        let run = || -> windows::core::Result<()> {
            let p4 = pw.controller().CoreWebView2()?.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile4>()?;
            let p = p4.clone();
            p4.GetNonDefaultPermissionSettings(&GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, list| {
                let Some(list) = list else { return Ok(()) };
                let mut n = 0;
                list.Count(&mut n)?;
                for i in 0..n {
                    let s = list.GetValueAtIndex(i)?;
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND(0);
                    s.PermissionKind(&mut kind)?;
                    if kinds.contains(&kind) {
                        let origin = text(|o| s.PermissionOrigin(o));
                        p.SetPermissionState(kind, &HSTRING::from(origin), COREWEBVIEW2_PERMISSION_STATE_DEFAULT, &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))))?;
                    }
                }
                Ok(())
            })))
        };
        let _ = run();
    });
}

/// Letzter Tab einer Website geschlossen: ihre Cookies loeschen, wenn das so eingestellt ist.
#[tauri::command]
pub async fn forget_site(app: AppHandle, url: String) -> Result<(), String> {
    let url = crate::parse_web_url(&url)?.to_string();
    if !crate::prefs::get(&app).forget {
        return Ok(());
    }
    let ui = app.get_webview("ui").ok_or("Oberfläche fehlt")?;
    ui.with_webview(move |pw| unsafe {
        let run = || -> windows::core::Result<()> {
            let cm = pw.controller().CoreWebView2()?.cast::<ICoreWebView2_2>()?.CookieManager()?;
            let c = cm.clone();
            cm.GetCookies(&HSTRING::from(url), &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                let Some(list) = list else { return Ok(()) };
                let mut n = 0;
                list.Count(&mut n)?;
                for i in 0..n {
                    c.DeleteCookie(&list.GetValueAtIndex(i)?)?;
                }
                Ok(())
            })))
        };
        let _ = run();
    })
    .map_err(|e| e.to_string())
}
