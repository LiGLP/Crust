//! Crust Shields – Nachbau von Brave Shields in Rust.
//!
//! So arbeitet Brave (aus dem Shields-Panel und adblock-rust abgeleitet), und so machen wir es auch:
//!   * Jede Seite hat Einstellungen: Hauptschalter, Tracker/Anzeigen (aggressiv / standard / erlauben),
//!     Cookies (Drittanbieter / alle / erlauben), Fingerprinting, HTTPS-Upgrade.
//!   * Die Filter-Engine ist `adblock` von Brave (EasyList-Syntax). Jede Unteranfrage einer Seite wird
//!     vor dem Laden geprueft; Treffer werden mit einer leeren Antwort ersetzt und gezaehlt.
//!   * "Standard" blockiert nur Drittanbieter-Anfragen, "Aggressiv" auch Anfragen der Seite selbst.
//!   * http:// wird auf https:// hochgestuft; klappt das nicht, geht es (im Standard-Modus) zurueck auf http.
//!   * Pro Tab gibt es einen Zaehler, der ans UI gemeldet wird (Event `shield-event`).
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use adblock::{lists::ParseOptions, request::Request, Engine, FilterSet};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, Url};

/// Kleine Liste, die sofort und offline gilt.
const BUILTIN: &str = include_str!("builtin.txt");
/// Grosse Listen: werden im Hintergrund geladen und zwischengespeichert.
const LISTS: [(&str, &str); 2] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt"),
];
const MAX_AGE: Duration = Duration::from_secs(3 * 24 * 3600);
const MAX_HOSTS: usize = 200;

// ---------------------------------------------------------------- Einstellungen

/// Zahlenwerte wie in Brave: bei `ads` und `fingerprint` 0 = aggressiv, 1 = standard, 2 = erlauben;
/// `cookies`: 0 = Drittanbieter, 1 = alle, 2 = erlauben; `https`: 0 = strikt, 1 = standard, 2 = aus.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteSettings {
    pub enabled: bool,
    pub ads: u8,
    pub cookies: u8,
    pub https: u8,
    pub fingerprint: u8,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self { enabled: true, ads: 1, cookies: 0, https: 1, fingerprint: 1 }
    }
}

/// Teil-Aenderung vom UI.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Patch {
    enabled: Option<bool>,
    ads: Option<u8>,
    cookies: Option<u8>,
    https: Option<u8>,
    fingerprint: Option<u8>,
}

impl Patch {
    fn apply(&self, s: &mut SiteSettings) {
        if let Some(v) = self.enabled {
            s.enabled = v;
        }
        if let Some(v) = self.ads {
            s.ads = v.min(2);
        }
        if let Some(v) = self.cookies {
            s.cookies = v.min(2);
        }
        if let Some(v) = self.https {
            s.https = v.min(2);
        }
        if let Some(v) = self.fingerprint {
            s.fingerprint = v.min(2);
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    global: SiteSettings,
    sites: HashMap<String, SiteSettings>,
}

// ---------------------------------------------------------------- Zaehler pro Tab

#[derive(Default)]
struct TabStats {
    page: String,
    host: String,
    finished: bool,
    total: u32,
    cookies: u32,
    blocked: HashMap<String, u32>,
    upgrades: Vec<String>,
}

#[derive(Clone, Serialize)]
pub struct HostCount {
    host: String,
    count: u32,
}

#[derive(Clone, Serialize)]
pub struct StatsPayload {
    id: u32,
    host: String,
    enabled: bool,
    total: u32,
    cookies: u32,
    upgrades: Vec<String>,
    blocked: Vec<HostCount>,
}

#[derive(Serialize)]
pub struct Info {
    settings: SiteSettings,
    global: SiteSettings,
    custom: bool,
    ready: bool,
    rules: &'static str,
    stats: StatsPayload,
}

struct Upgrade {
    http: String,
    at: Instant,
    tries: u8,
}

pub enum Decision {
    Allow,
    Block,
    StripCookies,
}

// ---------------------------------------------------------------- Hilfsfunktionen

pub fn host_of(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    let h = u.host_str()?.to_ascii_lowercase();
    Some(h.strip_prefix("www.").map(str::to_string).unwrap_or(h))
}

fn strip_scheme(url: &str) -> &str {
    url.split_once("://").map(|x| x.1).unwrap_or(url)
}

fn is_local_host(h: &str) -> bool {
    h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".lan")
        || h.ends_with(".test")
        || h.ends_with(".internal")
        || h.parse::<std::net::IpAddr>().is_ok()
        || !h.contains('.')
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub(crate) fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    let d = match std::env::var_os("CRUST_DATA_DIR") {
        Some(p) => PathBuf::from(p),
        None => app.path().app_data_dir().ok()?,
    };
    fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn build_engine(texts: Vec<String>) -> Engine {
    let mut set = FilterSet::new(false);
    for t in texts {
        set.add_filter_list(t, ParseOptions::default());
    }
    Engine::new_with_filter_set(set)
}

/// Laedt eine Liste mit dem in Windows eingebauten `curl.exe` (keine zusaetzliche Bibliothek noetig).
fn download(url: &str, to: &PathBuf) -> bool {
    let tmp = to.with_extension("part");
    let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    cmd.args(["-fsSL", "--max-time", "90", "--retry", "2", "-o"]).arg(&tmp).arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    if ok && fs::rename(&tmp, to).is_ok() {
        true
    } else {
        let _ = fs::remove_file(&tmp);
        false
    }
}

fn is_stale(p: &PathBuf) -> bool {
    match fs::metadata(p).and_then(|m| m.modified()) {
        Ok(t) => t.elapsed().map(|e| e > MAX_AGE).unwrap_or(true),
        Err(_) => true,
    }
}

// ---------------------------------------------------------------- Zustand

pub struct Shields {
    engine: RwLock<Option<Engine>>,
    /// Eigene Regeln und Zusatzlisten, nur vorhanden wenn eingestellt
    extra: RwLock<Option<Engine>>,
    ready: RwLock<&'static str>,
    global: RwLock<SiteSettings>,
    sites: RwLock<HashMap<String, SiteSettings>>,
    tabs: Mutex<HashMap<u32, TabStats>>,
    upgrades: Mutex<HashMap<u32, Upgrade>>,
    no_upgrade: Mutex<std::collections::HashSet<String>>,
    last_emit: AtomicU64,
    store: Option<PathBuf>,
    // Lebenslange Statistik fuer die Startseite
    life: Mutex<Life>,
    life_dirty: AtomicBool,
    life_saved: AtomicU64,
    life_store: Option<PathBuf>,
}

/// Gesamtzahlen seit der Installation (Startseite "Statistiken").
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Life {
    pub blocked: u64,
    pub bytes: u64,
    pub ms: u64,
}

/// Grobe Schaetzung, wie viel Daten ein blockiertes Element gekostet haette (wie Brave schaetzt auch Crust nur).
fn est_bytes(kind: &str) -> u64 {
    match kind {
        "script" => 60_000,
        "image" => 35_000,
        "media" => 400_000,
        "stylesheet" => 20_000,
        "sub_frame" | "subdocument" => 80_000,
        "xmlhttprequest" | "xhr" => 8_000,
        "ping" | "beacon" => 1_000,
        _ => 10_000,
    }
}
/// Geschaetzte Wartezeit pro blockiertem Element (Netzwerk + Auswertung).
const EST_MS_PER_BLOCK: u64 = 50;

impl Shields {
    pub fn new(app: &AppHandle) -> Arc<Self> {
        let store = data_dir(app).map(|d| d.join("shields.json"));
        let life_store = data_dir(app).map(|d| d.join("stats.json"));
        let life: Life = life_store
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let saved: Saved = store
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Arc::new(Self {
            engine: RwLock::new(None),
            extra: RwLock::new(None),
            ready: RwLock::new("keine"),
            global: RwLock::new(saved.global),
            sites: RwLock::new(saved.sites),
            tabs: Mutex::new(HashMap::new()),
            upgrades: Mutex::new(HashMap::new()),
            no_upgrade: Mutex::new(Default::default()),
            last_emit: AtomicU64::new(0),
            store,
            life: Mutex::new(life),
            life_dirty: AtomicBool::new(false),
            life_saved: AtomicU64::new(now_ms()),
            life_store,
        })
    }

    fn save(&self) {
        let Some(p) = &self.store else { return };
        let saved = Saved { global: *self.global.read().unwrap(), sites: self.sites.read().unwrap().clone() };
        if let Ok(t) = serde_json::to_string_pretty(&saved) {
            let _ = fs::write(p, t);
        }
    }

    pub fn global(&self) -> SiteSettings {
        *self.global.read().unwrap()
    }

    pub fn settings_for(&self, host: &str) -> SiteSettings {
        self.sites.read().unwrap().get(host).copied().unwrap_or_else(|| self.global())
    }

    fn set_engine(&self, e: Engine, what: &'static str) {
        *self.engine.write().unwrap() = Some(e);
        *self.ready.write().unwrap() = what;
    }

    // ------------------------------------------------------------ Entscheidungen

    /// Unteranfrage (Bild, Skript, XHR ...) einer Seite. `page` ist die Adresse der Seite im Tab.
    pub fn decide_resource(&self, tab: u32, page: &str, url: &str, kind: &str) -> Decision {
        let Some(page_host) = host_of(page) else { return Decision::Allow };
        let s = self.settings_for(&page_host);
        if !s.enabled || !url.starts_with("http") {
            return Decision::Allow;
        }
        let mut third: Option<bool> = None;
        if s.ads != 2 {
            if let Some(engine) = self.engine.read().unwrap().as_ref() {
                if let Ok(req) = Request::new(url, page, kind, "GET") {
                    third = Some(req.is_third_party);
                    let res = engine.check_network_request(&req);
                    // Standard: nur Drittanbieter. Aggressiv: auch Anfragen der Seite selbst.
                    let mut block = res.should_block() && (s.ads == 0 || req.is_third_party);
                    // Eigene Regeln gelten immer, auch ihre Ausnahmen (@@)
                    if let Some(extra) = self.extra.read().unwrap().as_ref() {
                        let own = extra.check_network_request_subset(&req, false, true);
                        block = own.exception.is_none() && (block || own.should_block());
                    }
                    if block {
                        self.record_block(tab, url, kind);
                        return Decision::Block;
                    }
                }
            }
        }
        if s.cookies != 2 {
            let third = third.unwrap_or_else(|| {
                let h = host_of(url).unwrap_or_default();
                h != page_host && !h.ends_with(&format!(".{page_host}"))
            });
            if s.cookies == 1 || third {
                return Decision::StripCookies;
            }
        }
        Decision::Allow
    }

    fn count_life(&self, kind: &str) {
        {
            let mut l = self.life.lock().unwrap();
            l.blocked += 1;
            l.bytes += est_bytes(kind);
            l.ms += EST_MS_PER_BLOCK;
        }
        self.life_dirty.store(true, Ordering::Relaxed);
        // hoechstens alle 15 s auf die Platte schreiben
        if now_ms().saturating_sub(self.life_saved.load(Ordering::Relaxed)) > 15_000 {
            self.flush_life();
        }
    }

    /// Schreibt die Statistik, falls sich etwas geaendert hat.
    pub fn flush_life(&self) {
        if !self.life_dirty.swap(false, Ordering::Relaxed) {
            return;
        }
        self.life_saved.store(now_ms(), Ordering::Relaxed);
        let Some(p) = &self.life_store else { return };
        let l = *self.life.lock().unwrap();
        // nicht im UI-Thread auf die Platte warten
        static WRITING: Mutex<()> = Mutex::new(());
        if let Ok(t) = serde_json::to_string(&l) {
            let p = p.clone();
            std::thread::spawn(move || {
                let _one = WRITING.lock();
                let _ = fs::write(p, t);
            });
        }
    }

    fn record_block(&self, tab: u32, url: &str, kind: &str) {
        self.count_life(kind);
        let host = host_of(url).unwrap_or_else(|| "?".into());
        let mut tabs = self.tabs.lock().unwrap();
        let st = tabs.entry(tab).or_default();
        st.total += 1;
        if st.blocked.len() < MAX_HOSTS || st.blocked.contains_key(&host) {
            *st.blocked.entry(host).or_insert(0) += 1;
        }
    }

    pub fn cookie_stripped(&self, tab: u32) {
        let mut tabs = self.tabs.lock().unwrap();
        tabs.entry(tab).or_default().cookies += 1;
    }

    /// Dokument-Anfrage mit http://: gibt die https://-Adresse zurueck, falls hochgestuft werden soll.
    pub fn https_target(&self, tab: u32, url: &str) -> Option<String> {
        let rest = url.strip_prefix("http://")?;
        let u = Url::parse(url).ok()?;
        if u.port().is_some() {
            return None;
        }
        let host = host_of(url)?;
        if is_local_host(&host) {
            return None;
        }
        let s = self.settings_for(&host);
        if !s.enabled || s.https == 2 {
            return None;
        }
        if s.https == 1 && self.no_upgrade.lock().unwrap().contains(&host) {
            return None;
        }
        let https = format!("https://{rest}");
        let mut ups = self.upgrades.lock().unwrap();
        let tries = match ups.get(&tab) {
            Some(u) if u.http == url && u.at.elapsed() < Duration::from_secs(15) => u.tries + 1,
            _ => 1,
        };
        if tries > 2 {
            // Der Server leitet immer wieder auf http zurueck: nicht weiter hochstufen.
            self.no_upgrade.lock().unwrap().insert(host);
            ups.remove(&tab);
            return None;
        }
        ups.insert(tab, Upgrade { http: url.to_string(), at: Instant::now(), tries });
        drop(ups);
        self.tabs.lock().unwrap().entry(tab).or_default().upgrades.push(host);
        Some(https)
    }

    /// Eine Navigation ist gelungen: Merker loeschen.
    pub fn navigation_ok(&self, tab: u32) {
        self.upgrades.lock().unwrap().remove(&tab);
    }

    /// Eine Navigation ist gescheitert. Falls sie hochgestuft war: http-Adresse fuer den Rueckfall.
    pub fn upgrade_failed(&self, tab: u32) -> Option<String> {
        let up = self.upgrades.lock().unwrap().remove(&tab)?;
        if up.at.elapsed() > Duration::from_secs(30) {
            return None;
        }
        let host = host_of(&up.http)?;
        if self.settings_for(&host).https != 1 {
            return None; // strikt: Fehler anzeigen statt zurueckfallen
        }
        self.no_upgrade.lock().unwrap().insert(host);
        Some(up.http)
    }

    /// CSS, das Anzeigen-Platzhalter dieser Seite ausblendet (nur seitenspezifische Regeln).
    pub fn cosmetic_css(&self, page: &str) -> Option<String> {
        let host = host_of(page)?;
        let s = self.settings_for(&host);
        if !s.enabled || s.ads == 2 {
            return None;
        }
        let guard = self.engine.read().unwrap();
        let mut hide = guard.as_ref()?.url_cosmetic_resources(page).hide_selectors;
        if let Some(extra) = self.extra.read().unwrap().as_ref() {
            hide.extend(extra.url_cosmetic_resources(page).hide_selectors);
        }
        if hide.is_empty() {
            return None;
        }
        Some(hide.iter().map(|s| format!("{s}{{display:none!important}}")).collect::<Vec<_>>().join("\n"))
    }

    // ------------------------------------------------------------ Zaehler / Ereignisse

    /// Seite beginnt zu laden: Zaehler zuruecksetzen (nicht bei Weiterleitungen und Hochstufungen).
    pub fn page_started(&self, tab: u32, url: &str) {
        let mut tabs = self.tabs.lock().unwrap();
        let st = tabs.entry(tab).or_default();
        if st.finished || strip_scheme(&st.page) != strip_scheme(url) {
            *st = TabStats { page: url.to_string(), host: host_of(url).unwrap_or_default(), ..Default::default() };
        } else {
            st.page = url.to_string();
        }
    }

    pub fn page_finished(&self, tab: u32) {
        self.flush_life();
        if let Some(st) = self.tabs.lock().unwrap().get_mut(&tab) {
            st.finished = true;
        }
    }

    pub fn forget_tab(&self, tab: u32) {
        self.flush_life();
        self.tabs.lock().unwrap().remove(&tab);
        self.upgrades.lock().unwrap().remove(&tab);
    }

    pub fn payload(&self, tab: u32) -> StatsPayload {
        let tabs = self.tabs.lock().unwrap();
        let empty = TabStats::default();
        let st = tabs.get(&tab).unwrap_or(&empty);
        let mut blocked: Vec<HostCount> =
            st.blocked.iter().map(|(h, c)| HostCount { host: h.clone(), count: *c }).collect();
        blocked.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.host.cmp(&b.host)));
        blocked.truncate(12);
        let enabled = self.settings_for(&st.host).enabled;
        StatsPayload {
            id: tab,
            host: st.host.clone(),
            enabled,
            total: st.total,
            cookies: st.cookies,
            upgrades: st.upgrades.clone(),
            blocked,
        }
    }

    /// Meldet den Stand ans UI. Ohne `force` hoechstens alle 250 ms (Seiten mit hunderten Anfragen).
    pub fn emit(&self, app: &AppHandle, tab: u32, force: bool) {
        let now = now_ms();
        if !force && now.saturating_sub(self.last_emit.load(Ordering::Relaxed)) < 250 {
            return;
        }
        self.last_emit.store(now, Ordering::Relaxed);
        let _ = app.emit_to("ui", "shield-event", self.payload(tab));
    }

    fn info(&self, host: &str, tab: Option<u32>) -> Info {
        // Sperre nur kurz halten: payload() liest die Seiten-Einstellungen noch einmal.
        let (own, global) = (self.sites.read().unwrap().get(host).copied(), self.global());
        Info {
            settings: own.unwrap_or(global),
            global,
            custom: own.is_some(),
            ready: self.engine.read().unwrap().is_some(),
            rules: *self.ready.read().unwrap(),
            stats: self.payload(tab.unwrap_or(0)),
        }
    }
}

/// Baut die Engine im Hintergrund: erst die Mini-Liste (sofort), dann EasyList + EasyPrivacy.
pub fn spawn_loader(app: AppHandle, sh: Arc<Shields>) {
    let _ = std::thread::Builder::new().name("crust-shields-lists".into()).spawn(move || {
        sh.set_engine(build_engine(vec![BUILTIN.to_string()]), "eingebaut");
        let _ = app.emit_to("ui", "shield-ready", "eingebaut");
        let Some(dir) = data_dir(&app).map(|d| d.join("lists")) else { return };
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        const FULL: &str = "EasyList + EasyPrivacy";
        let cache = dir.join("engine.dat");
        // Fertig gebaute Engine vom letzten Start: spart das Auswerten von rund 100.000 Regeln
        let cached = load_cache(&cache, &dir);
        let had_cache = cached.is_some();
        if let Some(e) = cached {
            sh.set_engine(e, FULL);
            let _ = app.emit_to("ui", "shield-ready", FULL);
        }
        let mut updated = false;
        for (name, url) in LISTS {
            let path = dir.join(name);
            if is_stale(&path) {
                updated |= download(url, &path);
            }
        }
        if had_cache && !updated {
            return;
        }
        let mut texts = vec![BUILTIN.to_string()];
        texts.extend(LISTS.iter().filter_map(|(name, _)| fs::read_to_string(dir.join(name)).ok()));
        if texts.len() > 1 {
            let complete = texts.len() == LISTS.len() + 1;
            let engine = build_engine(texts);
            if complete {
                save_cache(&cache, &engine);
            }
            sh.set_engine(engine, FULL);
            let _ = app.emit_to("ui", "shield-ready", FULL);
        }
    });
}

/// Zusatzlisten, die man in den Einstellungen dazuschalten kann.
const GERMAN: (&str, &str) = ("german.txt", "https://easylist.to/easylistgermany/easylistgermany.txt");
const COOKIE: (&str, &str) = ("cookie.txt", "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt");

/// Zweite Engine aus eigenen Regeln und Zusatzlisten bauen (im Hintergrund, eine nach der anderen).
pub fn spawn_extra(app: AppHandle) {
    static ONE: Mutex<()> = Mutex::new(());
    let _ = std::thread::Builder::new().name("crust-shields-extra".into()).spawn(move || {
        let _one = ONE.lock();
        let p = crate::prefs::get(&app);
        let mut texts = vec![p.extra_rules()];
        if let Some(dir) = data_dir(&app).map(|d| d.join("lists")).filter(|d| fs::create_dir_all(d).is_ok()) {
            for ((name, url), on) in [(GERMAN, p.list_german), (COOKIE, p.list_cookie)] {
                let path = dir.join(name);
                if on && is_stale(&path) {
                    download(url, &path);
                }
                if on {
                    texts.extend(fs::read_to_string(&path).ok());
                }
            }
        }
        texts.retain(|t| !t.trim().is_empty());
        let engine = (!texts.is_empty()).then(|| build_engine(texts));
        *app.state::<Arc<Shields>>().extra.write().unwrap() = engine;
        let _ = app.emit_to("ui", "shield-ready", "eigene Regeln");
    });
}

/// Kennung am Dateianfang: aendert sich die eingebaute Liste oder die Crust-Version, wird neu gebaut.
fn cache_tag() -> [u8; 8] {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (BUILTIN, env!("CARGO_PKG_VERSION")).hash(&mut h);
    h.finish().to_le_bytes()
}

/// Gueltig nur, wenn alle Listen da sind und keine juenger ist als der Zwischenspeicher.
fn load_cache(cache: &PathBuf, dir: &std::path::Path) -> Option<Engine> {
    let made = fs::metadata(cache).ok()?.modified().ok()?;
    for (name, _) in LISTS {
        if fs::metadata(dir.join(name)).ok()?.modified().ok()? > made {
            return None;
        }
    }
    let raw = fs::read(cache).ok()?;
    let data = raw.strip_prefix(&cache_tag()[..])?;
    let mut e = Engine::new_with_filter_set(FilterSet::new(false));
    e.deserialize(data).ok()?; // Pruefsumme erkennt beschaedigte Dateien
    Some(e)
}

fn save_cache(cache: &PathBuf, engine: &Engine) {
    let mut out = cache_tag().to_vec();
    out.extend(engine.serialize());
    let tmp = cache.with_extension("part");
    if fs::write(&tmp, out).is_err() || fs::rename(&tmp, cache).is_err() {
        let _ = fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigene_regeln_und_ausnahmen() {
        let e = build_engine(vec!["||bad.example^\n@@||good.example^\n".into()]);
        let ask = |u: &str| {
            let r = Request::new(u, "https://page.example/", "script", "GET").unwrap();
            let b = e.check_network_request_subset(&r, false, true);
            (b.should_block(), b.exception.is_some())
        };
        assert_eq!(ask("https://bad.example/a.js"), (true, false));
        assert_eq!(ask("https://good.example/a.js"), (false, true)); // hebt auch EasyList auf
        assert_eq!(ask("https://other.example/a.js"), (false, false));
    }

    #[test]
    fn cache_liefert_gleiche_entscheidungen() {
        let dir = std::env::temp_dir().join(format!("crust-cache-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (name, _) in LISTS {
            fs::write(dir.join(name), "||ads.example^\n@@||ads.example/ok^\n").unwrap();
        }
        let fresh = build_engine(vec![BUILTIN.into(), "||ads.example^\n@@||ads.example/ok^\n".into()]);
        let cache = dir.join("engine.dat");
        assert!(load_cache(&cache, &dir).is_none());
        save_cache(&cache, &fresh);
        let loaded = load_cache(&cache, &dir).expect("Zwischenspeicher lesbar");
        for u in ["https://ads.example/a.js", "https://ads.example/ok/a.js", "https://good.example/a.js", "https://doubleclick.net/x.js"] {
            let r = Request::new(u, "https://page.example/", "script", "GET").unwrap();
            assert_eq!(fresh.check_network_request(&r).should_block(), loaded.check_network_request(&r).should_block(), "{u}");
        }
        let mut bad = fs::read(&cache).unwrap();
        let n = bad.len();
        bad[n - 3] ^= 0xff;
        fs::write(&cache, bad).unwrap();
        assert!(load_cache(&cache, &dir).is_none(), "beschaedigte Datei muss abgelehnt werden");
        let _ = fs::remove_dir_all(&dir);
    }
}

/// Skript fuer den Fingerprinting-Schutz mit eingesetztem Standardwert.
pub fn fp_script(sh: &Shields) -> String {
    let g = sh.global();
    let mode = if g.enabled { g.fingerprint } else { 2 };
    let mut js = include_str!("fp.js").replace("__CRUST_FP_DEFAULT__", &mode.to_string());
    // Klick auf die Seite an die Oberflaeche melden, damit offene Popups schliessen (WebView2-Nachricht)
    js.push_str(
        "\n;(()=>{try{if(window.top!==window)return;addEventListener('pointerdown',e=>{try{const a=e.target.closest&&e.target.closest('a[href]');chrome.webview.postMessage(e.button===1?(a?'crust-mid':'crust-click'):a&&e.button===0&&(e.ctrlKey||e.shiftKey||a.target==='_blank')?'crust-new':'crust-click')}catch(e){}},true)}catch(e){}})();",
    );
    js.push('\n');
    js.push_str(include_str!("store.js"));
    js
}

/// CSS-Ausblendung per Skript in die Seite bringen.
pub fn cosmetic_script(css: &str) -> String {
    let lit = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(()=>{{try{{const c={lit};let s=document.getElementById('__crust_hide');\
         if(!s){{s=document.createElement('style');s.id='__crust_hide';(document.head||document.documentElement).appendChild(s)}}\
         if(s.textContent!==c)s.textContent=c}}catch(e){{}}}})()"
    )
}

// ---------------------------------------------------------------- Befehle fuers UI

#[tauri::command]
pub async fn shields_get(sh: State<'_, Arc<Shields>>, host: String, tab: Option<u32>) -> Result<Info, String> {
    Ok(sh.info(&host, tab))
}

/// Einstellung fuer eine Seite aendern, Fingerprinting-Merker setzen und die Seite neu laden.
#[tauri::command]
pub async fn shields_site(
    app: AppHandle,
    sh: State<'_, Arc<Shields>>,
    host: String,
    tab: Option<u32>,
    patch: Patch,
) -> Result<Info, String> {
    {
        let mut cur = sh.settings_for(&host);
        patch.apply(&mut cur);
        sh.sites.write().unwrap().insert(host.clone(), cur);
        sh.save();
    }
    if let Some(id) = tab {
        if let Some(wv) = app.get_webview(&format!("tab-{id}")) {
            let s = sh.settings_for(&host);
            let fp = if s.enabled { s.fingerprint } else { 2 };
            let _ = wv.eval(format!("try{{localStorage.setItem('__crust_fp','{fp}')}}catch(e){{}}"));
            let _ = wv.eval("location.reload()");
        }
    }
    Ok(sh.info(&host, tab))
}

/// Standardwerte fuer alle Seiten (Einstellungen > Schutz).
#[tauri::command]
pub async fn shields_global(sh: State<'_, Arc<Shields>>, patch: Patch) -> Result<Info, String> {
    {
        let mut g = sh.global.write().unwrap();
        patch.apply(&mut g);
    }
    sh.save();
    Ok(sh.info("", None))
}

#[tauri::command]
pub async fn stats_get(sh: State<'_, Arc<Shields>>) -> Result<Life, String> {
    Ok(*sh.life.lock().unwrap())
}
