//! Crust und Windows: nur ein Fenster pro Profil (weitere Starts geben ihre Adresse ab), als Browser
//! anmelden, damit Windows Crust als Standardbrowser anbietet, und der Ordner-Dialog.
use std::cell::Cell;

use tauri::{AppHandle, Emitter, Manager};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

/// Adresse aus der Kommandozeile: Windows ruft den Standardbrowser mit dem Link als Argument auf.
pub fn url_arg(args: impl Iterator<Item = String>) -> Option<String> {
    args.skip(1).find(|a| crate::parse_web_url(a).is_ok())
}

/// Jedes Datenverzeichnis hat seinen eigenen Briefkasten.
fn inbox_name() -> HSTRING {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::env::var_os("CRUST_DATA_DIR").hash(&mut h);
    HSTRING::from(format!("CrustInbox-{:x}", h.finish()))
}

/// Laeuft Crust schon? Dann dort die Adresse oeffnen (oder nur das Fenster zeigen). `true` = erledigt.
pub fn hand_over(url: Option<&str>) -> bool {
    unsafe {
        let Ok(inbox) = FindWindowExW(Some(HWND_MESSAGE), None, &inbox_name(), PCWSTR::null()) else { return false };
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let text: Vec<u16> = url.unwrap_or("").encode_utf16().collect();
        let data = COPYDATASTRUCT { dwData: 1, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
        let mut answer = 0usize;
        SendMessageTimeoutW(inbox, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 5000, Some(&mut answer));
        answer == 1
    }
}

thread_local! {
    static INBOX: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static APP: std::cell::RefCell<Option<AppHandle>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn inbox_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg != WM_COPYDATA {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let d = &*(lp.0 as *const COPYDATASTRUCT);
        let text = if d.lpData.is_null() || d.cbData > 65536 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(d.lpData as *const u16, d.cbData as usize / 2)) };
        APP.with(|a| {
            let Some(app) = a.borrow().clone() else { return };
            if crate::parse_web_url(&text).is_ok() {
                let _ = app.emit_to("ui", "open-url", text);
            }
            // nicht innerhalb der fremden Nachricht am Fenster arbeiten
            std::thread::spawn(move || {
                if let Some(w) = app.get_window("main") {
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            });
        });
        LRESULT(1)
    }
}

/// Briefkasten aufstellen (im Hauptthread).
pub fn open_inbox(app: &AppHandle) {
    unsafe {
        let name = inbox_name();
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW { lpfnWndProc: Some(inbox_proc), hInstance: module.into(), lpszClassName: PCWSTR(name.as_ptr()), ..Default::default() };
        RegisterClassW(&class);
        if let Ok(h) = CreateWindowExW(Default::default(), &name, w!("Crust"), Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None) {
            INBOX.set(h);
            APP.with(|a| *a.borrow_mut() = Some(app.clone()));
        }
    }
}

/// Beim Beenden: ab jetzt soll ein neuer Start wirklich starten.
pub fn close_inbox() {
    let h = INBOX.replace(HWND::default());
    if !h.is_invalid() {
        let _ = unsafe { DestroyWindow(h) };
    }
}

// ---------------------------------------------------------------- Standardbrowser

fn reg_set(path: &str, name: &str, value: &str) -> Result<(), String> {
    let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32) };
    r.ok().map_err(|e| e.to_string())
}

fn reg_get(path: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut n)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

#[tauri::command]
pub async fn default_browser_get() -> bool {
    ["http", "https"].iter().all(|s| reg_get(&format!("Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\{s}\\UserChoice"), "ProgId").as_deref() == Some("CrustURL"))
}

/// Crust bei Windows als Browser anmelden und die Windows-Einstellung oeffnen. Auswaehlen kann nur der Mensch.
/// (Der Uninstaller entfernt diese Eintraege wieder, siehe installer.nsh.)
#[tauri::command]
pub async fn default_browser_set() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().to_string();
    let (icon, open) = (format!("{exe},0"), format!("\"{exe}\" \"%1\""));
    let client = "Software\\Clients\\StartMenuInternet\\Crust";
    let caps = format!("{client}\\Capabilities");
    for (path, name, value) in [
        ("Software\\Classes\\CrustURL".to_string(), "", "Crust"),
        ("Software\\Classes\\CrustURL".into(), "URL Protocol", ""),
        ("Software\\Classes\\CrustURL\\DefaultIcon".into(), "", &icon),
        ("Software\\Classes\\CrustURL\\shell\\open\\command".into(), "", &open),
        (client.into(), "", "Crust"),
        (format!("{client}\\DefaultIcon"), "", &icon),
        (format!("{client}\\shell\\open\\command"), "", &format!("\"{exe}\"")),
        (caps.clone(), "ApplicationName", "Crust"),
        (caps.clone(), "ApplicationDescription", "Schneller Browser mit eingebautem Schutz"),
        (caps.clone(), "ApplicationIcon", &icon),
        (format!("{caps}\\StartMenu"), "StartMenuInternet", "Crust"),
        (format!("{caps}\\URLAssociations"), "http", "CrustURL"),
        (format!("{caps}\\URLAssociations"), "https", "CrustURL"),
        ("Software\\RegisteredApplications".into(), "Crust", &caps),
    ] {
        reg_set(&path, name, value)?;
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    open_shell("ms-settings:defaultapps")
}

pub fn open_shell(what: &str) -> Result<(), String> {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err("Windows konnte das nicht öffnen.".into()) }
}

/// Datenordner von Crust im Explorer zeigen.
#[tauri::command]
pub async fn open_data_dir(app: AppHandle) -> Result<(), String> {
    open_shell(&crate::shields::data_dir(&app).ok_or("Kein Datenordner")?.to_string_lossy())
}

/// Ordner auswaehlen. `None` = abgebrochen.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let owner = app.get_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    // eigener Thread: der Dialog braucht COM im Einzel-Thread-Modus
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let run = || -> windows::core::Result<Option<String>> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            d.SetTitle(w!("Ordner für Downloads"))?;
            if d.Show(Some(HWND(owner as *mut _))).is_err() {
                return Ok(None);
            }
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            Ok(Some(s))
        };
        let r = run().map_err(|e| e.to_string());
        CoUninitialize();
        r
    })
    .join()
    .map_err(|_| "Dialog abgestürzt".to_string())?
}

#[cfg(test)]
mod tests {
    use super::url_arg;

    #[test]
    fn adresse_aus_kommandozeile() {
        let a = |v: &[&str]| url_arg(v.iter().map(|s| s.to_string()));
        assert_eq!(a(&["crust.exe", "https://a.example/x?y=1"]).as_deref(), Some("https://a.example/x?y=1"));
        assert_eq!(a(&["https://a.example/"]), None);
        assert_eq!(a(&["crust.exe", "file:///C:/x", "--flag", "javascript:alert(1)"]), None);
    }
}
