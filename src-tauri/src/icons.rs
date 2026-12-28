//! Echte Favicons fuer die Favoriten der Startseite.
//!
//! Wir fragen nur die Seite selbst, nie einen Drittanbieter (Google/DuckDuckGo-Dienste wuerden erfahren,
//! welche Seiten du favorisierst):
//!   1. Startseite laden und die `<link rel="icon" | "apple-touch-icon">`-Eintraege lesen,
//!   2. das groesste brauchbare Symbol laden (sonst `/favicon.ico`),
//!   3. am Dateikopf pruefen, dass es wirklich ein Bild ist (keine HTML-Fehlerseite),
//!   4. als `data:`-Adresse zurueckgeben und auf der Platte zwischenspeichern.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use tauri::{AppHandle, Manager};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
const HIT_TTL: Duration = Duration::from_secs(14 * 24 * 3600);
const MISS_TTL: Duration = Duration::from_secs(24 * 3600);

fn cache_dir(app: &AppHandle) -> Option<PathBuf> {
    let base = match std::env::var_os("CRUST_DATA_DIR") {
        Some(p) => PathBuf::from(p),
        None => app.path().app_data_dir().ok()?,
    };
    let d = base.join("favicons");
    fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn curl() -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.args(["-sL", "--max-time", "8", "--connect-timeout", "5", "--max-redirs", "5", "-A", UA]);
    c
}

/// Holt `url` in eine Datei; gibt die endgueltige Adresse (nach Weiterleitungen) zurueck.
fn fetch(url: &str, to: &Path, max: u64) -> Option<String> {
    let out = curl()
        .args(["--max-filesize", &max.to_string(), "-f", "-o"])
        .arg(to)
        .args(["-w", "%{url_effective}"])
        .arg(url)
        .output()
        .ok()?;
    if !out.status.success() {
        let _ = fs::remove_file(to);
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

// ---------------------------------------------------------------- HTML lesen

struct Cand {
    href: String,
    score: u32,
}

/// Wert eines Attributs in einem `<link ...>`-Tag (Gross-/Kleinschreibung egal, mit oder ohne Anfuehrungszeichen).
fn attr(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = low[from..].find(name) {
        let at = from + i;
        let before_ok = at == 0 || low.as_bytes()[at - 1].is_ascii_whitespace() || low.as_bytes()[at - 1] == b'"' || low.as_bytes()[at - 1] == b'\'';
        let rest = &tag[at + name.len()..];
        let trimmed = rest.trim_start();
        if before_ok && trimmed.starts_with('=') {
            let v = trimmed[1..].trim_start();
            return Some(match v.chars().next() {
                Some(q @ ('"' | '\'')) => v[1..].split(q).next().unwrap_or("").to_string(),
                _ => v.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or("").to_string(),
            });
        }
        from = at + name.len();
    }
    None
}

fn candidates(html: &str) -> Vec<Cand> {
    let low = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = low[pos..].find("<link") {
        let start = pos + i;
        let end = low[start..].find('>').map(|e| start + e).unwrap_or(low.len());
        let tag = &html[start..end];
        pos = end.max(start + 5);
        let Some(rel) = attr(tag, "rel") else { continue };
        let rel = rel.to_ascii_lowercase();
        let tokens: Vec<&str> = rel.split_whitespace().collect();
        let apple = tokens.iter().any(|t| t.starts_with("apple-touch-icon"));
        if !(apple || tokens.contains(&"icon")) {
            continue; // z. B. mask-icon, stylesheet, preload ...
        }
        let Some(href) = attr(tag, "href").map(|h| h.replace("&amp;", "&")) else { continue };
        if href.is_empty() {
            continue;
        }
        let size = attr(tag, "sizes")
            .and_then(|s| s.split_whitespace().filter_map(|p| p.split(['x', 'X']).next()?.parse::<u32>().ok()).max());
        let is_svg = href.split(['?', '#']).next().map(|h| h.ends_with(".svg")).unwrap_or(false)
            || attr(tag, "type").map(|t| t.contains("svg")).unwrap_or(false);
        // 64-180 px sehen auf einer 56-px-Kachel am besten aus; viel Groesseres wird abgewertet.
        let score = match (size, is_svg, apple) {
            (Some(s), _, _) if (64..=200).contains(&s) => 1000 + s,
            (Some(s), _, _) if s > 200 => 700,
            (Some(s), _, _) => s * 4,
            (None, true, _) => 900,
            (None, false, true) => 1100, // apple-touch-icon ist normalerweise 180 px
            (None, false, false) => 16 * 4,
        };
        out.push(Cand { href, score });
    }
    out.sort_by(|a, b| b.score.cmp(&a.score));
    out
}

/// `href` relativ zur Seitenadresse `base` aufloesen.
fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.starts_with("data:") || href.starts_with("http://") || href.starts_with("https://") {
        return Some(href.to_string());
    }
    let scheme_end = base.find("://")?;
    let scheme = &base[..scheme_end];
    let after = &base[scheme_end + 3..];
    let host_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let origin = format!("{scheme}://{}", &after[..host_end]);
    if let Some(r) = href.strip_prefix("//") {
        return Some(format!("{scheme}://{r}"));
    }
    if href.starts_with('/') {
        return Some(format!("{origin}{href}"));
    }
    let path = after[host_end..].split(['?', '#']).next().unwrap_or("");
    let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    Some(format!("{origin}{dir}/{href}"))
}

fn origin_of(url: &str) -> Option<String> {
    let e = url.find("://")?;
    let after = &url[e + 3..];
    let h = after.find(['/', '?', '#']).unwrap_or(after.len());
    Some(format!("{}://{}", &url[..e], &after[..h]))
}

// ---------------------------------------------------------------- Bild pruefen und kodieren

fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if b.starts_with(&[0, 0, 1, 0]) {
        Some("image/x-icon")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF8") {
        Some("image/gif")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.len() > 12 && &b[4..8] == b"ftyp" && (&b[8..12] == b"avif" || &b[8..12] == b"avis") {
        Some("image/avif")
    } else {
        let head = String::from_utf8_lossy(&b[..b.len().min(600)]).to_ascii_lowercase();
        if head.contains("<svg") {
            Some("image/svg+xml")
        } else {
            None
        }
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

pub(crate) fn to_data_url(bytes: &[u8]) -> Option<String> {
    let mime = sniff(bytes)?;
    Some(format!("data:{mime};base64,{}", base64(bytes)))
}

fn load_icon(href: &str, tmp: &Path) -> Option<String> {
    if let Some(rest) = href.strip_prefix("data:") {
        // schon eingebettet (z. B. Base64-PNG im HTML)
        let (meta, data) = rest.split_once(',')?;
        return if meta.contains("image/") && data.len() < 400_000 { Some(href.to_string()) } else { None };
    }
    fetch(href, tmp, 600_000)?;
    let bytes = fs::read(tmp).ok()?;
    let _ = fs::remove_file(tmp);
    if bytes.len() < 60 {
        return None;
    }
    to_data_url(&bytes)
}

fn find_icon(host: &str, dir: &Path) -> Option<String> {
    let tmp = dir.join(format!("{host}.part"));
    let page = dir.join(format!("{host}.html"));
    let mut base = format!("https://{host}/");
    let mut list: Vec<String> = Vec::new();
    if let Some(eff) = fetch(&base, &page, 1_500_000).or_else(|| {
        base = format!("http://{host}/");
        fetch(&base, &page, 1_500_000)
    }) {
        if !eff.is_empty() {
            base = eff;
        }
        if let Ok(bytes) = fs::read(&page) {
            let html = String::from_utf8_lossy(&bytes[..bytes.len().min(400_000)]).to_string();
            list = candidates(&html).into_iter().filter_map(|c| resolve(&base, &c.href)).take(4).collect();
        }
    }
    let _ = fs::remove_file(&page);
    if let Some(o) = origin_of(&base) {
        list.push(format!("{o}/favicon.ico"));
    }
    let mut seen = std::collections::HashSet::new();
    for href in list {
        if !seen.insert(href.clone()) {
            continue;
        }
        if let Some(d) = load_icon(&href, &tmp) {
            return Some(d);
        }
    }
    let _ = fs::remove_file(&tmp);
    None
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') && !h.starts_with(['.', '-'])
}

fn fresh(p: &Path, ttl: Duration) -> bool {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|age| age < ttl)
        .unwrap_or(false)
}

/// Gibt eine `data:`-Adresse mit dem Favicon zurueck, oder `None`, wenn die Seite keins hat.
#[tauri::command]
pub async fn favicon_get(app: AppHandle, host: String) -> Result<Option<String>, String> {
    let host = host.trim().trim_start_matches("www.").to_ascii_lowercase();
    if !valid_host(&host) {
        return Err("ungueltiger Host".into());
    }
    let Some(dir) = cache_dir(&app) else { return Ok(None) };
    let hit = dir.join(format!("{host}.txt"));
    let miss = dir.join(format!("{host}.none"));
    if fresh(&hit, HIT_TTL) {
        return Ok(fs::read_to_string(&hit).ok());
    }
    if fresh(&miss, MISS_TTL) {
        return Ok(None);
    }
    let res = tauri::async_runtime::spawn_blocking(move || {
        // "www." zuerst probieren ist selten noetig: curl folgt Weiterleitungen
        match find_icon(&host, &dir) {
            Some(d) => {
                let _ = fs::write(&hit, &d);
                Some(d)
            }
            None => {
                let _ = fs::write(&miss, "");
                None
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_links() {
        let html = r#"<html><head><LINK rel="stylesheet" href="/a.css">
          <link rel="shortcut icon" href="/favicon-32.png" sizes="32x32">
          <link rel='apple-touch-icon' href='/touch.png'>
          <link rel="mask-icon" href="/mask.svg">
          <link href="https://cdn.x.com/i.svg" type="image/svg+xml" rel="icon"></head>"#;
        let c = candidates(html);
        let hrefs: Vec<&str> = c.iter().map(|c| c.href.as_str()).collect();
        assert_eq!(hrefs, vec!["/touch.png", "https://cdn.x.com/i.svg", "/favicon-32.png"]);
    }

    #[test]
    fn resolves() {
        assert_eq!(resolve("https://a.com/x/y.html", "/i.png").unwrap(), "https://a.com/i.png");
        assert_eq!(resolve("https://a.com/x/y.html", "i.png").unwrap(), "https://a.com/x/i.png");
        assert_eq!(resolve("https://a.com/", "//c.com/i.png").unwrap(), "https://c.com/i.png");
        assert_eq!(resolve("https://a.com", "i.png").unwrap(), "https://a.com/i.png");
    }

    #[test]
    fn base64_ok() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn rejects_html() {
        assert!(sniff(b"<!DOCTYPE html><html>").is_none());
        assert_eq!(sniff(&[0x89, b'P', b'N', b'G', 1, 2]), Some("image/png"));
    }
}
