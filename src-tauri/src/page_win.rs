//! Ereignisse einer Seite, die Tauri nicht weitergibt (WebView2): Adresswechsel ohne Neuladen
//! (YouTube, GitHub ...) und erfolgreich geladene Seiten fuer den Verlauf.
use std::{cell::Cell, rc::Rc, sync::Arc};

use tauri::{AppHandle, Emitter};
use webview2_com::{
    take_pwstr, DocumentTitleChangedEventHandler, NavigationCompletedEventHandler,
    SourceChangedEventHandler,
};
use windows::core::{BOOL, PWSTR};

use crate::history::History;

unsafe fn text(get: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if get(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
}

pub fn attach(webview: &tauri::Webview, id: u32, hist: Arc<History>, app: AppHandle) {
    let _ = webview.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let mut token = 0i64;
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
