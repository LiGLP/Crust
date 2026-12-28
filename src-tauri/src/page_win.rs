//! Ereignisse einer Seite, die Tauri nicht weitergibt (WebView2): Adresswechsel ohne Neuladen
//! (YouTube, GitHub ...), erfolgreich geladene Seiten fuer den Verlauf und die Suche auf der Seite.
use std::{cell::Cell, rc::Rc, sync::Arc};

use tauri::{AppHandle, Emitter};
use webview2_com::{
    take_pwstr, DocumentTitleChangedEventHandler, NavigationCompletedEventHandler,
    SourceChangedEventHandler,
    FindActiveMatchIndexChangedEventHandler, FindMatchCountChangedEventHandler, FindStartCompletedHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment15, ICoreWebView2Find, ICoreWebView2_28},
};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};

use crate::history::History;

unsafe fn text(get: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if get(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
}

pub fn attach(webview: &tauri::Webview, id: u32, hist: Arc<History>, app: AppHandle) {
    let _ = webview.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let mut token = 0i64;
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
