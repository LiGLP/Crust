//! Popups (Shield, Menue ...) gehoeren zur Crust-Oberflaeche. Die Webview einer Seite liegt aber darueber
//! und wuerde sie verdecken. Frueher wurde die Seite deshalb ausgeblendet; jetzt stanzen wir stattdessen
//! genau dort ein Loch in die Seiten-Webview, wo ein Popup steht. So bleibt die echte Seite sichtbar.
//!
//! Technik: `SetWindowRgn` auf dem Container-Fenster der Webview (Gesamtflaeche minus abgerundete Rechtecke).
//! Das Loch laesst auch Mausklicks zur darunterliegenden Oberflaeche durch.
#![cfg(windows)]

use tauri::webview::PlatformWebview;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, ScreenToClient, SetWindowRgn, HGDIOBJ, RGN_DIFF},
    UI::WindowsAndMessaging::{GetParent, GetWindowRect},
};

/// Ein Loch in logischen Pixeln (relativ zum Fenster-Inhalt) mit Eckenradius.
#[derive(Clone, Copy)]
pub struct Hole {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

pub fn apply(pw: PlatformWebview, scale: f64, holes: &[Hole]) {
    unsafe {
        let mut hwnd = HWND::default();
        if pw.controller().ParentWindow(&mut hwnd).is_err() || hwnd.0.is_null() {
            return;
        }
        if holes.is_empty() {
            let _ = SetWindowRgn(hwnd, None, true);
            return;
        }
        // Ursprung des Container-Fensters im Inhaltsbereich des Hauptfensters
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() {
            return;
        }
        let mut origin = POINT { x: rc.left, y: rc.top };
        if let Ok(parent) = GetParent(hwnd) {
            let _ = ScreenToClient(parent, &mut origin);
        }
        // grosse Grundflaeche, damit eine spaeter vergroesserte Webview nicht abgeschnitten wird
        let region = CreateRectRgn(0, 0, 32_000, 32_000);
        for h in holes {
            let l = (h.x * scale).floor() as i32 - origin.x;
            let t = (h.y * scale).floor() as i32 - origin.y;
            let r = ((h.x + h.w) * scale).ceil() as i32 - origin.x;
            let b = ((h.y + h.h) * scale).ceil() as i32 - origin.y;
            let d = (h.r * 2.0 * scale).round() as i32;
            let hole = CreateRoundRectRgn(l, t, r + 1, b + 1, d, d);
            let _ = CombineRgn(Some(region), Some(region), Some(hole), RGN_DIFF);
            let _ = DeleteObject(HGDIOBJ(hole.0));
        }
        // Windows besitzt die Region nach diesem Aufruf
        let _ = SetWindowRgn(hwnd, Some(region), true);
    }
}
