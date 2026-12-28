//! Crust Shields, Windows-Teil: Haengt sich in WebView2 ein und prueft jede Anfrage einer Seite,
//! bevor sie das Netzwerk erreicht (`WebResourceRequested`) – so wie wry es fuer eigene Protokolle tut.
use std::sync::Arc;

use tauri::{webview::PlatformWebview, AppHandle};
use webview2_com::{
    take_pwstr, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
};
use windows::core::{BOOL, HSTRING, PWSTR};

use crate::shields::{Decision, Shields};

/// Muss auf jede Tab-Webview angewendet werden, direkt nach dem Erzeugen.
pub fn attach(webview: &tauri::Webview, id: u32, sh: Arc<Shields>, app: AppHandle) {
    let _ = webview.with_webview(move |pw| attach_inner(pw, id, sh, app));
}

fn kind_of(c: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    if c == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        "image"
    } else if c == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        "media"
    } else if c == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        "script"
    } else if c == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST || c == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH {
        "xmlhttprequest"
    } else if c == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING {
        "ping"
    } else {
        "other"
    }
}

fn attach_inner(pw: PlatformWebview, id: u32, sh: Arc<Shields>, app: AppHandle) {
    unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let env = pw.environment();

        // Nur Arten abfangen, in denen Werbung und Tracker stecken – Schriften und CSS laufen ungebremst.
        let all = HSTRING::from("*");
        for ctx in [
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER,
        ] {
            let _ = core.AddWebResourceRequestedFilter(&all, ctx);
        }
        // Dokumente nur fuer die HTTPS-Hochstufung: https-Seiten laden ohne diesen Umweg
        let _ = core.AddWebResourceRequestedFilter(&HSTRING::from("http://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT);

        // --- Klick auf die Seite: Popups der Oberflaeche schliessen
        let a_click = app.clone();
        let mut tok_msg = 0i64;
        let _ = core.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut p = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut p).is_ok() {
                        use tauri::{Emitter, Manager};
                        let msg = take_pwstr(p);
                        if msg == "crust-mid" {
                            crate::page_win::MIDDLE_CLICK.store(crate::history::now_ms(), std::sync::atomic::Ordering::Relaxed);
                        }
                        if msg == "crust-click" || msg == "crust-mid" {
                            let _ = a_click.emit_to("ui", "page-click", ());
                        } else if let Some(ext) = msg.strip_prefix("crust-ext:") {
                            // Installation nur von Nachrichten der Chrome-Web-Store-Seite selbst annehmen
                            let mut sp = PWSTR::null();
                            let from_store = args.Source(&mut sp).is_ok() && take_pwstr(sp).starts_with("https://chromewebstore.google.com/");
                            if from_store {
                                let (app2, ext) = (a_click.clone(), ext.to_string());
                                tauri::async_runtime::spawn(async move {
                                    let res = crate::extensions::ext_install(app2.clone(), ext).await;
                                    let (ok, text) = match &res {
                                        Ok(_) => (true, String::new()),
                                        Err(e) => (false, e.clone()),
                                    };
                                    if let Some(wv) = app2.get_webview(&crate::label(id)) {
                                        let lit = serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into());
                                        let _ = wv.eval(format!("window.__crustExt&&window.__crustExt({ok},{lit})"));
                                    }
                                    let _ = app2.emit_to("ui", "ext-installed", ok);
                                });
                            }
                        }
                    }
                }
                Ok(())
            })),
            &mut tok_msg,
        );

        // --- jede Anfrage pruefen
        let (s1, a1) = (sh.clone(), app.clone());
        let mut token = 0i64;
        let _ = core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                let (Some(wv), Some(args)) = (sender, args) else { return Ok(()) };
                {
                    let req = args.Request()?;
                    let mut p = PWSTR::null();
                    req.Uri(&mut p)?;
                    let uri = take_pwstr(p);
                    let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT(0);
                    args.ResourceContext(&mut ctx)?;

                    // Dokumente: nur http:// auf https:// hochstufen (Antwort 307 mit Ziel-Adresse)
                    if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                        if let Some(target) = s1.https_target(id, &uri) {
                            let headers = HSTRING::from(format!("Location: {target}\r\nCache-Control: no-store\r\n"));
                            let resp = env.CreateWebResourceResponse(
                                None,
                                307,
                                &HSTRING::from("Temporary Redirect"),
                                &headers,
                            )?;
                            args.SetResponse(&resp)?;
                            s1.emit(&a1, id, false);
                        }
                        return Ok(());
                    }

                    // Unteranfragen: Adresse der Seite im Tab holen und die Engine fragen
                    let mut sp = PWSTR::null();
                    wv.Source(&mut sp)?;
                    let page = take_pwstr(sp);
                    match s1.decide_resource(id, &page, &uri, kind_of(ctx)) {
                        Decision::Allow => {}
                        Decision::Block => {
                            let resp = env.CreateWebResourceResponse(
                                None,
                                403,
                                &HSTRING::from("Blocked by Crust Shields"),
                                &HSTRING::from("Content-Type: text/plain\r\n"),
                            )?;
                            args.SetResponse(&resp)?;
                            s1.emit(&a1, id, false);
                        }
                        Decision::StripCookies => {
                            let headers = req.Headers()?;
                            let name = HSTRING::from("Cookie");
                            let mut has = BOOL(0);
                            headers.Contains(&name, &mut has)?;
                            if has.as_bool() {
                                headers.RemoveHeader(&name)?;
                                s1.cookie_stripped(id);
                                s1.emit(&a1, id, false);
                            }
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        );

        // --- Hochstufung schlug fehl (Server kann kein https)? Dann zurueck auf http.
        let s2 = sh;
        let mut token2 = 0i64;
        let _ = core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let (Some(wv), Some(args)) = (sender, args) else { return Ok(()) };
                {
                    let mut ok = BOOL(0);
                    args.IsSuccess(&mut ok)?;
                    if ok.as_bool() {
                        s2.navigation_ok(id);
                    } else {
                        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS(0);
                        args.WebErrorStatus(&mut status)?;
                        if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                            if let Some(http) = s2.upgrade_failed(id) {
                                wv.Navigate(&HSTRING::from(http))?;
                            }
                        }
                    }
                }
                Ok(())
            })),
            &mut token2,
        );
    }
}
