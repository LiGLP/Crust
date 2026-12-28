//! Ereignisse einer Seite, die Tauri nicht weitergibt (WebView2): Adresswechsel ohne Neuladen
//! (YouTube, GitHub ...), erfolgreich geladene Seiten fuer den Verlauf und die Suche auf der Seite.
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    },
};

use tauri::{AppHandle, Emitter};
use webview2_com::{
    take_pwstr, DocumentTitleChangedEventHandler, NavigationCompletedEventHandler,
    ContainsFullScreenElementChangedEventHandler, NewWindowRequestedEventHandler,
    SourceChangedEventHandler,
    FindActiveMatchIndexChangedEventHandler, FindMatchCountChangedEventHandler, FindStartCompletedHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment15, ICoreWebView2Find, ICoreWebView2_28},
};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};

use crate::history::{now_ms, History};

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
                if !by_user.as_bool() {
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
