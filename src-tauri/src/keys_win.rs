//! Tastenkuerzel, waehrend eine Webseite den Fokus hat: WebView2 meldet Kombinationen vor der Seite,
//! Crust fuehrt sie in der Oberflaeche aus. Normale Eingaben werden weder gemeldet noch gelesen.
use tauri::{AppHandle, Emitter, Manager};
use std::sync::atomic::{AtomicBool, Ordering};
use webview2_com::{AcceleratorKeyPressedEventHandler, FocusChangedEventHandler, Microsoft::Web::WebView2::Win32::*};

/// Hatte zuletzt die Oberflaeche die Tastatur (true) oder die sichtbare Seite (false)?
static UI_FOCUS: AtomicBool = AtomicBool::new(true);

pub fn watch_focus(webview: &tauri::Webview) {
    let is_ui = webview.label() == "ui";
    let _ = webview.with_webview(move |pw| unsafe {
        let mut token = 0i64;
        let _ = pw.controller().add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                UI_FOCUS.store(is_ui, Ordering::Relaxed);
                Ok(())
            })),
            &mut token,
        );
    });
}

/// Fokus setzen und sofort merken: die Meldung von WebView2 kommt erst spaeter.
pub fn focus(wv: &tauri::Webview) {
    UI_FOCUS.store(wv.label() == "ui", Ordering::Relaxed);
    let _ = wv.set_focus();
}

/// Fenster kommt nach vorn (z. B. Alt+Tab): Tastatur wieder dorthin, wo sie war.
/// Nur wenn der Fokus wirklich auf dem leeren Hauptfenster liegt; beim Hereinklicken entscheidet der Klick.
pub fn restore_focus(window: &tauri::Window, shown: Option<String>) {
    let on_window = window.hwnd().is_ok_and(|h| unsafe { GetFocus() } == h.0 as isize);
    if !on_window || down(0x01) || down(0x02) {
        return;
    }
    let target = if UI_FOCUS.load(Ordering::Relaxed) { None } else { shown };
    if let Some(wv) = window.app_handle().get_webview(target.as_deref().unwrap_or("ui")) {
        let _ = wv.set_focus();
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetKeyState(key: i32) -> i16;
    fn GetFocus() -> isize;
}
fn down(key: i32) -> bool {
    unsafe { GetKeyState(key) < 0 }
}

/// Name des Kuerzels wie in script.js (`runShortcut`). Alt+Strg ist AltGr (@, €, \ ...) und bleibt der Seite.
fn name_of(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<&'static str> {
    if alt {
        return match (ctrl, shift, vk) {
            (false, false, 0x25) => Some("back"),
            (false, false, 0x27) => Some("forward"),
            _ => None,
        };
    }
    if !ctrl {
        return (vk == 0x74).then_some("reload"); // F5
    }
    const DIGITS: [&str; 9] = ["tab1", "tab2", "tab3", "tab4", "tab5", "tab6", "tab7", "tab8", "tab9"];
    Some(match (vk, shift) {
        (0x09, false) => "nexttab",
        (0x09, true) => "prevtab",
        (0x31..=0x39, false) => DIGITS[(vk - 0x31) as usize],
        (0x54, false) => "newtab",      // T
        (0x57, false) => "closetab",    // W
        (0x4C, false) => "address",     // L
        (0x48, false) => "history",     // H
        (0x4A, false) => "downloads",   // J
        (0x4E, false) => "newwin",      // N
        (0x4E, true) => "incog",
        (0x52, false) => "reload",      // R
        (0x44, false) => "bookmark",    // D
        _ => return None,
    })
}

pub fn attach(webview: &tauri::Webview, app: AppHandle) {
    watch_focus(webview);
    let _ = webview.with_webview(move |pw| unsafe {
        let mut token = 0i64;
        let _ = pw.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
                args.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    return Ok(());
                }
                let mut vk = 0u32;
                args.VirtualKey(&mut vk)?;
                let Some(name) = name_of(vk, down(0x11), down(0x10), down(0x12)) else { return Ok(()) };
                args.SetHandled(true)?;
                let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                args.PhysicalKeyStatus(&mut status)?;
                // Gedrueckt gehalten: nicht reihenweise Tabs oeffnen oder schliessen
                if status.WasKeyDown.as_bool() && !matches!(name, "nexttab" | "prevtab") {
                    return Ok(());
                }
                if matches!(name, "newtab" | "address") {
                    if let Some(ui) = app.get_webview("ui") {
                        focus(&ui);
                    }
                }
                let _ = app.emit_to("ui", "shortcut", name);
                Ok(())
            })),
            &mut token,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn kuerzel() {
        assert_eq!(name_of(0x54, true, false, false), Some("newtab"));
        assert_eq!(name_of(0x33, true, false, false), Some("tab3"));
        assert_eq!(name_of(0x25, false, false, true), Some("back"));
        // AltGr, normales Tippen und Kopieren/Einfuegen gehoeren der Seite
        assert_eq!(name_of(0x51, true, false, true), None);
        assert_eq!(name_of(0x54, false, false, false), None);
        for vk in [0x41, 0x43, 0x56, 0x58, 0x5A] {
            assert_eq!(name_of(vk, true, false, false), None);
        }
    }
}
