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

/// Der Fokus ist auf dem leeren Hauptfenster gelandet (Alt+Tab, Tab versteckt ...):
/// Tastatur wieder dorthin, wo sie war. Beim Hereinklicken entscheidet der Klick.
fn restore_focus(app: &AppHandle) {
    if !(down(0x01) || down(0x02)) {
        give_focus(app);
    }
}

fn give_focus(app: &AppHandle) {
    let shown = app.state::<crate::Shown>().0.lock().unwrap().clone();
    let target = if UI_FOCUS.load(Ordering::Relaxed) { None } else { shown };
    if let Some(wv) = target.and_then(|l| app.get_webview(&l)).or_else(|| app.get_webview("ui")) {
        let _ = wv.set_focus();
    }
}

type SubclassProc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: isize, proc: SubclassProc, id: usize, data: usize) -> i32;
    fn DefSubclassProc(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
}

unsafe extern "system" fn on_window_message(hwnd: isize, msg: u32, w: usize, l: isize, _id: usize, app: usize) -> isize {
    const WM_SETFOCUS: u32 = 0x0007;
    const WM_SIZE: u32 = 0x0005;
    const SIZE_MINIMIZED: usize = 1;
    static MINIMIZED: AtomicBool = AtomicBool::new(false);

    let app: &'static AppHandle = unsafe { &*(app as *const AppHandle) };
    let r = unsafe { DefSubclassProc(hwnd, msg, w, l) };
    if msg == WM_SETFOCUS && unsafe { GetFocus() } == hwnd {
        restore_focus(app);
    }
    let min = w == SIZE_MINIMIZED;
    if msg == WM_SIZE && MINIMIZED.swap(min, Ordering::Relaxed) != min {
        // ausserhalb der Fensternachricht; es zaehlt der Stand beim Ausfuehren
        std::thread::spawn(move || {
            let min = MINIMIZED.load(Ordering::Relaxed);
            crate::set_minimized(app, min);
            if !min {
                give_focus(app);
            }
        });
    }
    r
}

/// Direkt am Fenster lauschen: Tauris `Focused` kommt nicht bei jedem dieser Wechsel.
pub fn watch_window(window: &tauri::Window) {
    if let Ok(hwnd) = window.hwnd() {
        // lebt so lange wie das Programm
        let app: &'static AppHandle = Box::leak(Box::new(window.app_handle().clone()));
        unsafe { SetWindowSubclass(hwnd.0 as isize, on_window_message, 0xC5, app as *const AppHandle as usize) };
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetKeyState(key: i32) -> i16;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetFocus() -> isize;
}
/// Der Zustand im eigenen Thread hinkt nach einem Fokuswechsel hinterher, deshalb zaehlt auch der echte.
fn down(key: i32) -> bool {
    unsafe { GetKeyState(key) < 0 || GetAsyncKeyState(key) < 0 }
}

/// Suchleiste offen: dann schliesst Esc sie auch von der Seite aus.
pub static FIND_OPEN: AtomicBool = AtomicBool::new(false);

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
        return match (vk, shift) {
            (0x74, _) => Some("reload"), // F5
            (0x72, false) => Some("findnext"), // F3
            (0x72, true) => Some("findprev"),
            (0x7A, _) => Some("fullscreen"), // F11
            (0x1B, _) if FIND_OPEN.load(Ordering::Relaxed) => Some("findclose"),
            _ => None,
        };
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
        (0x54, true) => "reopen",
        (0x2E, true) => "cleardata",    // Entf
        (0x44, false) => "bookmark",    // D
        (0x46, false) => "find",        // F
        (0x47, false) => "findnext",    // G
        (0x47, true) => "findprev",
        (0xBB | 0x6B, _) => "zoomin",   // +
        (0xBD | 0x6D, _) => "zoomout",  // -
        (0x30 | 0x60, false) => "zoomreset",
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
                if status.WasKeyDown.as_bool() && !matches!(name, "nexttab" | "prevtab" | "zoomin" | "zoomout" | "findnext" | "findprev") {
                    return Ok(());
                }
                if matches!(name, "newtab" | "address" | "find") {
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
        assert_eq!(name_of(0xBB, true, false, false), Some("zoomin"));
        assert_eq!(name_of(0x1B, false, false, false), None);
        // AltGr, normales Tippen und Kopieren/Einfuegen gehoeren der Seite
        assert_eq!(name_of(0x51, true, false, true), None);
        assert_eq!(name_of(0x54, false, false, false), None);
        for vk in [0x41, 0x43, 0x56, 0x58, 0x5A] {
            assert_eq!(name_of(vk, true, false, false), None);
        }
    }
}
