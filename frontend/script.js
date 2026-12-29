const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const body = document.body;

/* ---------- Tauri-Bruecke (echte Seiten) ---------- */
// Schlanke eigene Bruecke: Tauris fertiges Skript (42 KB) wuerde sonst in jede besuchte Seite eingebaut.
const TI = window.__TAURI_INTERNALS__;
const TAURI = TI && {
  core: { invoke: (cmd, args) => TI.invoke(cmd, args) },
  event: { listen: (event, cb) => TI.invoke('plugin:event|listen', { event, target: { kind: 'Any' }, handler: TI.transformCallback(cb) }) },
  win: cmd => TI.invoke('plugin:window|' + cmd, { label: 'main' })
};
const REAL = !!TAURI;                       // true = in der Tauri-App, false = reine Browser-Vorschau
if (REAL) body.classList.add('real');
const invoke = REAL ? TAURI.core.invoke : async () => {};
let cmdQueue = Promise.resolve();            // alle Webview-Befehle laufen nacheinander
const enqueue = fn => (cmdQueue = cmdQueue.then(fn).catch(err => { console.warn('tauri:', err); toast('Fehler: ' + (err && err.message || err), true); }));

/* ---------- Icons ---------- */
const P = {
  plus: 'M5 5h14v14H5zM12 8v8M8 12h8', win: 'M4 6h16v12H4zM4 10h16',
  incog: 'M3 11h18M6 11l1.500-6h9L18 11M8 18a2.500 2.500 0 1 0 0-.01M16 18a2.500 2.500 0 1 0 0-.01M10.500 17h3',
  tor: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM12 11a1 1 0 1 0 0 2 1 1 0 0 0 0-2z',
  spark: 'M12 3l2 6 6 2-6 2-2 6-2-6-6-2 6-2z', wallet: 'M4 7h15a1 1 0 0 1 1 1v10H5a1 1 0 0 1-1-1zM4 7l12-3v3M16 13h2',
  shield: 'M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z', side: 'M4 5h16v14H4zM14 5v14',
  key: 'M8 14a4 4 0 1 1 3.500-6H21v3h-2v2h-3v-2h-4.500A4 4 0 0 1 8 14z', hist: 'M4 12a8 8 0 1 0 2.500-5.800M4 4v4h4M12 8v4l3 2',
  book: 'M6 4h12v16l-6-4-6 4z', dl: 'M12 4v11M7 11l5 5 5-5M5 20h14', puzzle: 'M9 4h4v3a2 2 0 1 0 0 4h-4zM13 11h4v4h-3a2 2 0 1 0-4 0H6v-4h3',
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1', pin: 'M9 4h6l-1 6 3 3H7l3-3zM12 13v7', snd: 'M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 0 1 0 6', mute: 'M4 9v6h4l5 4V5L8 9zM17 9l5 6M22 9l-5 6',
  trash: 'M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13', zoom: 'M10 4a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15 15l5 5M8 10h4M10 8v4',
  print: 'M7 9V4h10v5M7 17H4v-7h16v7h-3M7 14h10v6H7z', find: 'M10 4a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15 15l5 5',
  save: 'M5 4h12l3 3v13H5zM8 4v5h7M8 20v-6h8v6', tools: 'M14 6l4 4-8 8H6v-4zM13 7l-2-2', help: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9.500 9.500a2.500 2.500 0 1 1 3.500 2.300c-.7.4-1 .9-1 1.700M12 17v.01',
  gear: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2 2M16.400 16.400l2 2M18.400 5.600l-2 2M7.600 16.400l-2 2',
  x: 'M6 6l12 12M18 6L6 18', chev: 'M9 5l7 7-7 7', full: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5',
  start: 'M5 19c0-8 6-14 14-14 0 8-6 14-14 14zM9 15l-2 4 4-2', paint: 'M12 3a9 9 0 1 0 0 18c1.500 0 2-1 1.500-2s0-2 1.500-2h2a3 3 0 0 0 3-3 9 9 0 0 0-8-11z',
  content: 'M4 5h16v14H4zM8 9h8M8 13h8', lock: 'M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3', sync: 'M4 12a8 8 0 0 1 14-5M20 4v4h-4M20 12a8 8 0 0 1-14 5M4 20v-4h4',
  list: 'M4 6h2M9 6h11M4 12h2M9 12h11M4 18h2M9 18h11', lang: 'M4 6h9M8 4v2M6 6c0 4 3 7 7 8M12 6c0 4-3 7-7 8M14 20l4-10 4 10M15.500 17h5',
  access: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM7 10h10M12 10v4M10 19l2-5 2 5', reset: 'M5 12a7 7 0 1 0 2-5M5 4v4h4',
  ext: 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6', loc: 'M12 21s6-5.500 6-11a6 6 0 1 0-12 0c0 5.500 6 11 6 11zM12 8a2 2 0 1 0 0 4 2 2 0 0 0 0-4z',
  card: 'M3 6h18v12H3zM3 10h18', mail: 'M4 6h16v12H4zM4 7l8 6 8-6'
};
const ic = (k, cls = '') => `<svg class="ic ${cls}" viewBox="0 0 24 24"><path d="${P[k]}"/></svg>`;

/* ---------- Toast ---------- */
let toastT;
function toast(msg, raw, ms) {
  const t = $('#toast'); t.textContent = raw ? msg : msg + ' – folgt bald'; t.classList.add('show');
  clearTimeout(toastT); toastT = setTimeout(() => t.classList.remove('show'), ms || (raw ? 9000 : 1800));
}
document.addEventListener('click', e => { const t = e.target.closest('[data-toast]'); if (t) { closePopups(); toast(t.dataset.toast); } });

/* ---------- Navigation / Verlauf ---------- */
let hist = [{ view: 'newtab' }]; let hi = 0;
let privateMode = false, torKind = 'tor';
const shields = {};          // host -> an/aus
let shieldsGlobal = { count: true };

const LOCAL_ADDR = /^(localhost|\d{1,3}(\.\d{1,3}){3})(:\d{1,5})?(\/.*)?$/i;
function hostOf(v) {
  v = v.trim(); if (LOCAL_ADDR.test(v)) return v.split(/[:\/]/)[0].toLowerCase();
  if (/^([\w-]+\.)+[a-z]{2,}(:\d{1,5})?(\/.*)?$/i.test(v) || /^https?:\/\//i.test(v))
    return v.replace(/^https?:\/\//i, '').replace(/^www\./i, '').split('/')[0].toLowerCase();
  return null;
}
function blockedFor(host) { if (REAL) { const sh = active && active.shield; return sh && sh.host === host ? sh.total : 0; } let h = 0; for (const c of host) h = (h * 31 + c.charCodeAt(0)) >>> 0; return 3 + (h % 12); }

function render(state, fromPage) {             // fromPage: die Seite hat sich selbst geaendert, Getipptes in der Adresszeile bleibt stehen
  const prev = body.dataset.view;
  body.dataset.view = state.view;
  body.classList.toggle('private', privateMode);
  const url = $('#urlInput'), chip = $('#urlChip'), ico = $('#urlSearchIco');
  chip.hidden = state.view !== 'settings'; ico.style.display = state.view === 'settings' ? 'none' : '';
  if (!(fromPage && document.activeElement === url)) url.value = state.view === 'site' ? (state.url ? (L.fullUrl ? state.url : state.url.replace(/^https?:\/\//, '').replace(/\/$/, '')) : state.host) : state.view === 'settings' ? 'crust://settings' + (state.page && state.page !== 'start' ? '/' + (state.page === 'schutz' ? 'shields' : state.page) : '') : '';
  $('#btnTorPill').hidden = !privateMode;
  $('#btnBack').disabled = hi === 0; $('#btnFwd').disabled = hi >= hist.length - 1;
  document.title = state.view === 'site' ? (state.title || state.host) + ' – Crust' : state.view === 'settings' ? 'Einstellungen – Crust' : privateMode ? 'Neuer privater Tab' : 'Neuer Tab – Crust';
  updateShield(state, prev); updateMark(); updateKey(); drawMarksBar();
  if (state.view === 'settings') renderSettings(state.page || 'start');
  if (state.view === 'site') {
    $('#siteHost').textContent = state.host; $('#siteFav').textContent = state.host[0].toUpperCase();
    $('#siteBlocked').textContent = blockedFor(state.host);
    if (REAL) $('#siteSub').textContent = 'Seite wird geladen…'; else $('#siteSub').textContent = state.query ? `Suchergebnisse für „${state.query}“ · simulierte Webseite` : 'Simulierte Webseite · hier würde der Inhalt stehen';
  }
  if (state.view === 'private') startTor();
  if (state.view === 'newtab') { resetSearch(); if (typeof loadStats === 'function') loadStats(); }
  renderTabs();
  syncContent();
}
function go(state) { hist.splice(hi + 1); hist.push(state); hi++; render(state); closePopups(); }
$('#btnBack').onclick = () => { if (hi > 0) render(hist[--hi]); };
$('#btnFwd').onclick = () => { if (hi < hist.length - 1) render(hist[++hi]); };
$('#btnReload').onclick = () => { if (REAL && hist[hi].view === 'site' && active.live) { setLoading(active, false); void document.body.offsetWidth; setLoading(active, true); enqueue(() => invoke('tab_reload', { id: active.id })); } else render(hist[hi]); };
const homeState = () => ({ view: privateMode ? 'private' : 'newtab' });

function navigate(value) {
  const v = value.trim(); if (!v) return;
  const host = hostOf(v);
  if (REAL) {
    if (active && active.private) { toast('Privates Surfen'); return; }   // ohne Backend nicht sicher moeglich
    const url = host ? (/^https?:\/\//i.test(v) ? v : (LOCAL_ADDR.test(v) ? 'http://' : 'https://') + v) : searchUrl(v);
    let u; try { u = new URL(url); } catch { toast('Ungültige Adresse'); return; }
    go({ view: 'site', host: u.hostname.replace(/^www\./, ''), url, query: host ? undefined : v });
    return;
  }
  if (host) go({ view: 'site', host });
  else go({ view: 'site', host: 'suche.crust', query: v });
}
$('#urlForm').addEventListener('submit', e => { e.preventDefault(); closeSug(); if ($('#urlInput').value.startsWith('crust://')) return; navigate($('#urlInput').value); });
$('#urlInput').addEventListener('focus', e => e.target.select());

/* ---------- Crust Shield-Icon ---------- */
function updateShield(state, prev) {
  const sh = $('#shieldBtn'), on = state.view === 'site';
  const enabled = on ? (REAL ? !(active && active.shield && active.shield.host === state.host && active.shield.enabled === false) : shields[state.host] !== false) : false;
  sh.classList.toggle('on', on && enabled); sh.classList.toggle('off', on && !enabled);
  const badge = $('#shieldBadge'); badge.textContent = on ? blockedFor(state.host) : 0;
  badge.style.display = shieldsGlobal.count && on && blockedFor(state.host) > 0 ? '' : 'none';
  if (on && prev !== 'site') { sh.classList.remove('snap'); void sh.offsetWidth; sh.classList.add('snap'); if (blockedFor(state.host) > 0) countUp(badge, blockedFor(state.host)); }
  else if (!on && prev === 'site') { sh.classList.remove('snap'); sh.classList.remove('release'); void sh.offsetWidth; sh.classList.add('release'); }
}
function countUp(el, n) { let i = 0; const t = setInterval(() => { el.textContent = Math.min(++i, n); if (i >= n) clearInterval(t); }, 70); }

/* ---------- Lesezeichen ---------- */
const markKey = u => u.split('#')[0].replace(/\/+$/, '');
let markList = [];
const marks = new Set();                     // Adressen aller Lesezeichen, damit der Knopf sofort stimmt
const markUrl = () => { const s = hist[hi]; return REAL && s.view === 'site' && s.url && !privateMode ? s.url : null; };
function updateMark() {
  const b = $('#btnMark'), u = markUrl(), on = !!u && marks.has(markKey(u));
  b.disabled = !u; b.setAttribute('aria-pressed', on); b.title = privateMode ? 'In privaten Tabs nicht verfügbar' : on ? 'Lesezeichen entfernen (Strg+D)' : 'Lesezeichen hinzufügen (Strg+D)';
}
async function toggleMark() {
  const url = markUrl(); if (!url) return;
  try {
    const on = await invoke('bookmark_toggle', { url, title: hist[hi].title || hist[hi].host });
    marks[on ? 'add' : 'delete'](markKey(url)); updateMark(); loadMarks();
    toast(on ? 'Lesezeichen gespeichert' : 'Lesezeichen entfernt', true, 1800);
  } catch (e) { toast(String(e), true); }
}
async function loadMarks() {
  try { const l = markList = (await invoke('bookmarks_list')) || []; marks.clear(); l.forEach(b => marks.add(markKey(b.url))); markSeq++; drawMarksBar(); } catch (e) { console.warn(e); }
  updateMark();
}
$('#btnMark').onclick = toggleMark;

/* ---------- Vorschlaege aus Verlauf und Lesezeichen (nichts davon verlaesst den Rechner) ---------- */
const sugBox = $('#pSug'), urlIn = $('#urlInput');
let sugItems = [], sugSel = -1, sugRun = 0, sugTimer;
const bare = u => u.replace(/^https?:\/\/(www\.)?/, '');
function closeSug() { clearTimeout(sugTimer); sugRun++; if (sugBox.classList.contains('open')) { sugBox.classList.remove('open'); syncContent(); } }
async function suggest() {
  const q = urlIn.value.trim().toLowerCase(), run = ++sugRun;
  if (!REAL || !L.suggest || privateMode || q.length < 2) return closeSug();
  let list; try { list = await invoke('history_list', { query: q, limit: 200 }); } catch { return; }
  if (run !== sugRun || document.activeElement !== urlIn) return;
  const seen = new Set(), key = bare(q);
  const all = markList.filter(b => /^https?:/.test(b.url) && (b.title + ' ' + b.url).toLowerCase().includes(q)).map(b => ({ ...b, mark: true, visits: 5 })).concat(list);
  const score = x => { const u = bare(x.url).toLowerCase(); return (u.startsWith(key) ? 1e6 : u.split('/')[0].includes(key) ? 1e5 : 0) + (x.mark ? 500 : 0) + Math.min(x.visits, 999) - Math.min(u.length, 200) / 1000; };
  sugItems = all.map(x => [score(x), x]).sort((a, b) => b[0] - a[0]).map(x => x[1]).filter(x => { const k = markKey(x.url); return !seen.has(k) && seen.add(k); }).slice(0, 6);
  if (!sugItems.length) return closeSug();
  sugSel = -1; sugBox.innerHTML = sugItems.map((x, i) => `<button type="button" role="option" data-i="${i}">${ic(x.mark ? 'book' : 'hist')}<b>${escHtml(x.title || bare(x.url))}</b><small>${escHtml(bare(x.url))}</small></button>`).join('');
  const r = $('#urlForm').getBoundingClientRect(); sugBox.style.left = r.left + 'px'; sugBox.style.width = r.width + 'px';
  $$('.popup.open').forEach(p => p !== sugBox && p.classList.remove('open')); sugBox.classList.add('open'); syncContent();
}
function pickSug(i) { const x = sugItems[i]; closeSug(); if (x) { urlIn.blur(); navigate(x.url); } }
urlIn.addEventListener('input', () => { clearTimeout(sugTimer); sugTimer = setTimeout(suggest, 90); });
urlIn.addEventListener('blur', closeSug);
urlIn.addEventListener('keydown', e => {
  if (!sugBox.classList.contains('open')) return;
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault(); const n = sugItems.length + 1; sugSel = (sugSel + 1 + (e.key === 'ArrowDown' ? 1 : n - 1)) % n - 1;
    [...sugBox.children].forEach((b, i) => b.classList.toggle('sel', i === sugSel));
  } else if (e.key === 'Enter' && sugSel >= 0) { e.preventDefault(); pickSug(sugSel); }
  else if (e.key === 'Escape') { e.stopPropagation(); closeSug(); }
});
sugBox.addEventListener('mousedown', e => { e.preventDefault(); const b = e.target.closest('[data-i]'); if (b) pickSug(+b.dataset.i); });

/* ---------- Popups ---------- */
function closePopups() { if (askDone) askDone(false); $$('.popup.open').forEach(p => p.classList.remove('open')); $('#pSub').classList.remove('open'); syncContent(); }
function openPopup(id, anchor) {
  const was = $('#' + id).classList.contains('open'); closePopups(); if (was) return;
  const p = $('#' + id);
  if (id === 'pShield') fillShield();
  if (id === 'pExt') { extMsg(''); loadExtensions(); }
  if (id === 'pDl') renderDownloads();
  if (id === 'pMenu') showZoom();
  const r = anchor.getBoundingClientRect();
  const right = Math.max(10, innerWidth - r.right - (anchor.classList.contains('shield') ? 150 : 8));
  p.style.right = right + 'px'; p.classList.add('open'); syncContent();
}
$$('[data-popup]').forEach(b => b.addEventListener('click', e => { e.stopPropagation(); openPopup(b.dataset.popup, b); }));
$$('[data-close]').forEach(b => b.addEventListener('click', closePopups));
document.addEventListener('mousedown', e => { if (!e.target.closest('.popup') && !e.target.closest('[data-popup]')) closePopups(); });

/* Shield-Popup */
function fillShield() {
  const st = hist[hi], site = st.view === 'site';
  $('#shHost').textContent = site ? st.host : 'Keine Website';
  if (REAL) { fillShieldReal(st, site); return; }
  $('#shState').innerHTML = site ? (shields[st.host] === false ? 'Shields ist <b>deaktiviert</b>.' : 'Für diese Website ist Shields <b>aktiviert</b>.') : 'Öffne eine Website, um Shields zu nutzen.';
  const sw = $('#shSwitch'); sw.disabled = !site; sw.checked = site ? shields[st.host] !== false : false;
  $('#shCount').textContent = site && shields[st.host] !== false ? blockedFor(st.host) : 0;
}
$('#shSwitch').addEventListener('change', e => {
  const st = hist[hi]; if (st.view !== 'site') return;
  if (REAL) { shieldPatch({ enabled: e.target.checked }); const b = $('#shieldBtn'); b.classList.remove('snap'); void b.offsetWidth; b.classList.add('snap'); return; }
  shields[st.host] = e.target.checked; updateShield(st, 'site'); fillShield();
  const sh = $('#shieldBtn'); sh.classList.remove('snap'); void sh.offsetWidth; sh.classList.add('snap');
});
/* Echte Shields (Rust): Werte holen, anzeigen, aendern */
const escHtml = t => String(t).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const SH_SELECTS = [['shAds', 'ads'], ['shCookies', 'cookies'], ['shFp', 'fingerprint'], ['shHttps', 'https']];
let shInfo = null, shieldsCfg = { ads: 1, cookies: 0, https: 1, fingerprint: 1 };
function paintShield(info, st) {
  shInfo = info; const s = info.settings;
  $('#shState').innerHTML = !info.ready ? 'Filterlisten werden geladen…' : s.enabled ? 'Für diese Website ist Shields <b>aktiviert</b>.' : 'Shields ist <b>deaktiviert</b>.';
  const sw = $('#shSwitch'); sw.disabled = false; sw.checked = s.enabled;
  $('#shCount').textContent = s.enabled ? info.stats.total : 0;
  SH_SELECTS.forEach(([id, key]) => { const el = $('#' + id); el.value = String(s[key]); el.disabled = !s.enabled; });
  const extra = [];
  if (info.stats.upgrades.length) extra.push(`<li><b>Auf HTTPS hochgestuft</b><span>${info.stats.upgrades.length}</span></li>`);
  if (info.stats.cookies) extra.push(`<li><b>Cookies aus Anfragen entfernt</b><span>${info.stats.cookies}</span></li>`);
  $('#shList').innerHTML = extra.join('') + info.stats.blocked.map(b => `<li><b>${escHtml(b.host)}</b><span>${b.count}</span></li>`).join('');
}
async function fillShieldReal(st, site) {
  if (!site || !active) {
    $('#shState').textContent = 'Öffne eine Website, um Shields zu nutzen.'; $('#shCount').textContent = '0'; $('#shList').innerHTML = '';
    const sw = $('#shSwitch'); sw.checked = false; sw.disabled = true; SH_SELECTS.forEach(([id]) => { $('#' + id).disabled = true; });
    return;
  }
  try { paintShield(await invoke('shields_get', { host: st.host, tab: active.id }), st); } catch (e) { toast('Shields: ' + e, true); }
}
async function shieldPatch(patch) {
  const st = hist[hi]; if (!REAL || st.view !== 'site' || !active) return;
  try {
    const info = await invoke('shields_site', { host: st.host, tab: active.id, patch });
    active.shield = info.stats; setLoading(active, true);      // die Seite wird mit den neuen Regeln neu geladen
    paintShield(info, st); updateShield(st, st.view);
  } catch (e) { toast('Shields: ' + e, true); }
}
SH_SELECTS.forEach(([id, key]) => $('#' + id).addEventListener('change', e => shieldPatch({ [key]: +e.target.value })));
function onShieldEvent(p) {
  const t = tabs.find(x => x.id === p.id); if (!t) return; t.shield = p;
  if (t !== active) return;
  const st = hist[hi]; updateShield(st, st.view);
  if ($('#pShield').classList.contains('open') && shInfo && st.view === 'site') { shInfo.stats = p; paintShield(shInfo, st); }
}
const setGlobal = patch => invoke('shields_global', { patch }).then(i => { shieldsCfg = i.global; }).catch(e => toast('Shields: ' + e, true));
$('#shAdv').onclick = () => { $('#shAdv').classList.toggle('open'); $('#shAdvBody').classList.toggle('open'); };
$('#shMore').onclick = e => { e.preventDefault(); go({ view: 'settings', page: 'schutz' }); };

/* ---------- Hauptmenü ---------- */
const item = (icon, label, key = '', opts = '') => `<button class="m-item" ${opts}>${ic(icon)}<span>${label}</span>${key ? `<kbd>${key}</kbd>` : ''}</button>`;
const subItem = (icon, label, key = '', opts = '') => `<button class="m-item" ${opts}>${icon ? ic(icon) : ''}<span>${label}</span>${key ? `<kbd>${key}</kbd>` : ''}</button>`;
$('#pMenu').innerHTML = `
  ${item('plus', 'Neuer Tab', 'Strg+T', 'data-act="newtab"')}
  ${item('win', 'Neues Fenster', 'Strg+N', 'data-act="newwin"')}
  ${item('incog', 'Neues Inkognito-Fenster', 'Strg+Umschalttaste+N', 'data-act="incog"')}
  ${item('tor', 'Neues privates Fenster mit Tor', 'Umschalttaste+Alt+N', 'data-act="tor"')}
  <hr>
  ${item('wallet', 'Wallet', '', 'data-toast="Wallet"')}
  <hr>
  <div class="seg">${ic('side')}<span>Seitenleiste</span><div class="seg-btns" id="sideSeg"><button data-s="an">An</button><button data-s="auto">Automatisch ausblenden</button><button data-s="aus" class="on">Aus</button></div></div>
  <hr>
  ${item('key', 'Passwörter und Autofill', '', 'data-sub="autofill"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('hist', 'Verlauf', '', 'data-sub="verlauf"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('book', 'Lesezeichen und Listen', '', 'data-sub="marks"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('dl', 'Downloads', 'Strg+J', 'data-act="dl"')}
  ${item('puzzle', 'Erweiterungen', '', 'data-act="ext"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('trash', 'Browserdaten löschen…', 'Strg+Umschalttaste+Entf', 'data-act="clear"')}
  <hr>
  <div class="zoom">${ic('zoom')}<span>Zoomen</span><button class="zb" data-z="-">−</button><span class="val" id="zVal">100 %</span><button class="zb" data-z="+">+</button><button class="zb full" data-act="fullscreen" aria-label="Vollbild (F11)">${ic('full')}</button></div>
  <hr>
  ${item('print', 'Drucken…', 'Strg+P', 'data-act="print"')}
  ${item('find', 'Auf Seite suchen…', 'Strg+F', 'data-act="find"')}
  ${item('save', 'Speichern und teilen', '', 'data-toast="Speichern"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('tools', 'Weitere Tools', '', 'data-toast="Weitere Tools"').replace('</button>', ic('chev', 'arr') + '</button>')}
  <hr>
  ${item('help', 'Hilfe', '', 'data-toast="Hilfe"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('gear', 'Einstellungen', '', 'data-act="settings"')}
  ${item('x', 'Beenden', '', 'data-act="quit"')}`;

const SUB = {
  autofill: subItem('key', 'Passwörter', '', 'data-go="autofill"') + subItem('sync', 'Aus Brave importieren', '', 'data-go="import"'),
  verlauf: () => subItem('hist', 'Verlaufsseite öffnen', 'Strg+H', 'data-go="verlauf"') + '<hr><h5>Zuletzt geschlossene Tabs</h5>' +
    (closedTabs.length ? closedTabs.map((c, i) => `<button class="m-item" data-reopen="${i}"><i class="fav">${escHtml(c.e.host.charAt(0).toUpperCase())}</i><span>${escHtml(c.e.title || c.e.host)}</span>${i ? '' : '<kbd>Strg+Umschalt+T</kbd>'}</button>`).join('') : '<div class="dim">Keine geschlossenen Tabs</div>'),
  marks: subItem('book', 'Alle Lesezeichen anzeigen', '', 'data-go="lesezeichen"')
};
const sub = $('#pSub');
$$('#pMenu [data-sub]').forEach(b => b.addEventListener('mouseenter', () => {
  const m = $('#pMenu'), mr = m.getBoundingClientRect(), br = b.getBoundingClientRect();
  const html = SUB[b.dataset.sub]; sub.innerHTML = typeof html === 'function' ? html() : html;
  sub.style.width = b.dataset.sub === 'verlauf' ? '480px' : '280px';
  sub.style.right = (innerWidth - mr.left + 6) + 'px';
  sub.style.top = Math.max(50, Math.min(br.top - 8, innerHeight - 20 - 360)) + 'px';
  sub.classList.add('open'); syncContent(); $$('#pMenu .m-item').forEach(x => x.classList.remove('hot')); b.classList.add('hot');
}));
sub.addEventListener('click', e => { const o = e.target.closest('[data-reopen]'); if (o) { closePopups(); return reopenTab(+o.dataset.reopen); } const b = e.target.closest('[data-go]'); if (b) go({ view: 'settings', page: b.dataset.go }); });
$$('#pMenu .m-item:not([data-sub])').forEach(b => b.addEventListener('mouseenter', () => { sub.classList.remove('open'); $$('#pMenu .m-item').forEach(x => x.classList.remove('hot')); }));

$('#pMenu').addEventListener('click', e => {
  const b = e.target.closest('[data-act]'); if (!b) return;
  const a = b.dataset.act;
  if (a === 'newtab') { closePopups(); newTab(); }
  else if (a === 'newwin') { closePopups(); newTab(); }
  else if (a === 'incog' || a === 'tor') { closePopups(); newTab({ private: true, torKind: a }); }
  else if (a === 'print') printPage();
  else if (a === 'find') openFind();
  else if (a === 'clear') openClear();
  else if (a === 'fullscreen') setFullscreen(!body.classList.contains('fs'));
  else if (a === 'quit') $('#wClose').click();
  else if (a === 'settings') go({ view: 'settings', page: 'start' });
  else if (a === 'dl') { closePopups(); setTimeout(() => openPopup('pDl', $('[data-popup=pDl]')), 30); }
  else if (a === 'ext') { closePopups(); setTimeout(() => openPopup('pExt', $('[data-popup=pExt]')), 30); }
});
/* Seitenleiste + Zoom */
$('#sideSeg').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return;
  $$('#sideSeg button').forEach(x => x.classList.toggle('on', x === b)); body.classList.toggle('side', b.dataset.s !== 'aus');
});
$('#btnSide').onclick = () => { body.classList.toggle('side'); $$('#sideSeg button').forEach(x => x.classList.toggle('on', x.dataset.s === (body.classList.contains('side') ? 'an' : 'aus'))); };
/* Zoom: bei Webseiten je Host gemerkt, sonst fuer die eigenen Seiten (Einstellungen) */
const ZOOMS = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];
let zoom = 100, siteZoom = {};
try { siteZoom = JSON.parse(localStorage.getItem('crust.zoom.v1')) || {}; } catch {}
const onRealSite = () => REAL && !active.private && hist[hi].view === 'site';
const zoomNow = () => onRealSite() ? siteZoom[hist[hi].host] || L.zoom : zoom;
function showZoom() { $('#zVal').textContent = zoomNow() + ' %'; }
function applyZoom(t, host) {                 // nur melden, wenn sich fuer diese Webview etwas aendert
  const z = siteZoom[host] || L.zoom; if (!t.live || (t.zoom || 100) === z) return;
  t.zoom = z; enqueue(() => invoke('tab_zoom', { id: t.id, factor: z / 100 }));
}
function setZoom(dir) {                       // 1 groesser, -1 kleiner, 0 zuruecksetzen
  const cur = zoomNow(), base = onRealSite() ? L.zoom : 100, z = !dir ? base : dir > 0 ? ZOOMS.find(x => x > cur) || cur : [...ZOOMS].reverse().find(x => x < cur) || cur;
  if (onRealSite()) {
    const host = hist[hi].host; if (z === base) delete siteZoom[host]; else siteZoom[host] = z;
    localStorage.setItem('crust.zoom.v1', JSON.stringify(siteZoom)); applyZoom(active, host);
  } else { zoom = z; ['siteInner', 'setContent'].forEach(id => $('#' + id).style.zoom = z / 100); }
  showZoom(); if (!$('#pMenu').classList.contains('open')) toast('Zoom ' + z + ' %', true, 1200);
}
$('#pMenu').addEventListener('click', e => { const z = e.target.closest('[data-z]'); if (z) setZoom(z.dataset.z === '+' ? 1 : -1); });

/* Suche auf der Seite: sucht WebView2 selbst, hier ist nur die Leiste */
const findBar = $('#find'), findIn = $('#findIn');
let findTab = null, findUrl, findTimer;
const findCall = (term, back = false, open = true) => { const id = findTab; if (id != null) enqueue(() => invoke('tab_find', { id, term, back, open })); };
function openFind() {
  if (!onRealSite()) return;
  closePopups(); findTab = active.id; findUrl = hist[hi].url; findBar.hidden = false; findIn.focus(); findIn.select(); syncContent();
  runFind();
}
function runFind() { clearTimeout(findTimer); if (!findIn.value) { $('#findCount').textContent = ''; findBar.classList.remove('none'); } findCall(findIn.value); }
function stepFind(back) { if (findBar.hidden) return openFind(); if (findIn.value) findCall(null, back); }
function closeFind() {
  if (findBar.hidden) return; clearTimeout(findTimer);
  findBar.hidden = true; findCall('', false, false); findTab = null; syncContent();
}
findIn.addEventListener('input', () => { clearTimeout(findTimer); findTimer = setTimeout(runFind, 120); });
findBar.addEventListener('submit', e => { e.preventDefault(); stepFind(false); });
findBar.addEventListener('keydown', e => { if (e.key === 'Escape') closeFind(); else if (e.key === 'Enter' && e.shiftKey) { e.preventDefault(); stepFind(true); } });
$('#findPrev').onclick = () => stepFind(true); $('#findX').onclick = closeFind;
function onFindState(p) {
  if (p.id !== findTab || !findIn.value) return;
  $('#findCount').textContent = p.count < 0 ? 'Nicht verfügbar' : p.count ? `${Math.max(1, p.index)} von ${p.count}` : 'Keine Treffer';
  findBar.classList.toggle('none', p.count <= 0);
}

/* ---------- Neuer Tab: Suche ---------- */
const nt = $('#v-newtab'), sForm = $('#searchForm'), sIn = $('#searchInput');
function resetSearch() { nt.classList.remove('searching'); sIn.value = ''; }
sForm.addEventListener('click', () => sIn.focus());
sIn.addEventListener('focus', () => nt.classList.add('searching'));
sIn.addEventListener('blur', () => setTimeout(() => { if (document.activeElement !== sIn && !sIn.value.trim()) nt.classList.remove('searching'); }, 120));
document.addEventListener('keydown', e => { if (e.key === 'Escape') { closePopups(); sIn.blur(); resetSearch(); } });
nt.addEventListener('mousedown', e => { if (!sForm.contains(e.target)) { sIn.blur(); resetSearch(); } });
sForm.addEventListener('submit', e => { e.preventDefault(); navigate(sIn.value); });

/* Statistik: echte Werte aus dem Rust-Backend (seit der Installation, auf der Platte gespeichert) */
const shown = { blocked: 0, bytes: 0, ms: 0 };
function animateNum(el, from, to, fmt) {
  if (from === to) { el.textContent = fmt(to); return; }
  const t0 = performance.now();
  (function tick(t) { const p = Math.min((t - t0) / 1100, 1); el.textContent = fmt(from + (to - from) * (1 - Math.pow(1 - p, 4))); if (p < 1) requestAnimationFrame(tick); })(t0);
}
const nf = (dec = 0) => n => n.toLocaleString('de-DE', { minimumFractionDigits: dec, maximumFractionDigits: dec });
function bytesUnit(b) { return b >= 1e9 ? ['GB', 1e9, 2] : b >= 1e6 ? ['MB', 1e6, 1] : ['KB', 1e3, 0]; }
function timeUnit(ms) { return ms >= 3600e3 ? ['Stunden', 3600e3, 1] : ms >= 60e3 ? ['Min.', 60e3, 0] : ['Sek.', 1e3, 0]; }
async function loadStats() {
  let st = null;
  try { st = REAL ? await invoke('stats_get') : null; } catch (e) { console.warn('stats:', e); }
  st = st || { blocked: 0, bytes: 0, ms: 0 };
  const bu = bytesUnit(st.bytes), tu = timeUnit(st.ms);
  $('#stBytesU').textContent = bu[0]; $('#stTimeU').textContent = tu[0];
  animateNum($('#stBlocked'), shown.blocked, st.blocked, nf(0));
  animateNum($('#stBytes'), shown.bytes / bu[1], st.bytes / bu[1], nf(bu[2]));
  animateNum($('#stTime'), shown.ms / tu[1], st.ms / tu[1], nf(tu[2]));
  Object.assign(shown, st);
}
loadStats();

/* Favoriten: selbst anlegen, bearbeiten, loeschen; Favicons holt das Rust-Backend direkt von der Seite */
const TILE_KEY = 'crust.tiles.v1', MAX_TILES = 10;
const DEFAULT_TILES = [['https://liglp.com', 'LiGLP'], ['https://claude.ai', 'Claude'], ['https://www.youtube.com', 'YouTube'], ['https://www.cloudflare.com', 'Cloudflare'], ['https://soundcloud.com', 'SoundCloud'], ['https://discord.com', 'Discord']].map(([url, title]) => ({ url, title }));
let tiles = (() => {
  try { const t = JSON.parse(localStorage.getItem(TILE_KEY)); if (Array.isArray(t)) return t.filter(x => x && typeof x.url === 'string').slice(0, MAX_TILES); } catch {}
  return DEFAULT_TILES.map(x => ({ ...x }));
})();
const saveTiles = () => { try { localStorage.setItem(TILE_KEY, JSON.stringify(tiles)); } catch {} };
const tileHost = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; } };
function tileName(host) {
  const p = host.split('.'); let n = p.length > 1 ? p[p.length - 2] : p[0];
  if (p.length > 2 && n.length <= 3 && p[p.length - 1].length <= 3) n = p[p.length - 3];
  return n.charAt(0).toUpperCase() + n.slice(1);
}
function normalizeUrl(v) {
  v = v.trim(); if (!v) return null;
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(v)) v = 'https://' + v;
  let u; try { u = new URL(v); } catch { return null; }
  if (!/^https?:$/.test(u.protocol) || !(u.hostname.includes('.') || u.hostname === 'localhost')) return null;
  return u.href;
}
const iconCache = new Map();
function getIcon(host) {
  if (!iconCache.has(host)) iconCache.set(host, (REAL ? invoke('favicon_get', { host }).catch(() => null) : Promise.resolve('https://' + host + '/favicon.ico')));
  return iconCache.get(host);
}
const hue = h => { let x = 7; for (const c of h) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x % 360; };
const SVG_X = '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg>';
const SVG_EDIT = '<svg viewBox="0 0 24 24"><path d="M4 20h4L19 9l-4-4L4 16zM13.500 6.500l4 4"/></svg>';
function renderTiles() {
  const box = $('#shortcuts');
  box.innerHTML = tiles.map((t, i) => {
    const host = tileHost(t.url) || t.url, label = t.title || tileName(host);
    return `<a class="tile" data-i="${i}" href="${escHtml(t.url)}" title="${escHtml(t.url)}"><span class="tile-ico" style="background:hsl(${hue(host)} 48% 40%)"><b>${escHtml(label.charAt(0).toUpperCase())}</b></span><span class="tl">${escHtml(label)}</span><button type="button" class="t-act t-e" aria-label="Bearbeiten" title="Bearbeiten">${SVG_EDIT}</button><button type="button" class="t-act t-x" aria-label="Entfernen" title="Entfernen">${SVG_X}</button></a>`;
  }).join('') + (tiles.length < MAX_TILES ? '<a class="tile add" id="tileAdd" href="#" title="Favorit hinzufügen"><span class="tile-ico"><svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg></span><span class="tl">Hinzufügen</span></a>' : '');
  $$('.tile[data-i]', box).forEach(el => {
    const host = tileHost(tiles[+el.dataset.i].url); if (!host) return;
    getIcon(host).then(d => {
      if (!d || !el.isConnected) return;
      const ico = $('.tile-ico', el), img = new Image(); img.alt = ''; img.referrerPolicy = 'no-referrer';
      img.onload = () => { if (!el.isConnected) return; ico.classList.add('light'); if (img.naturalWidth >= 96 && !d.startsWith('data:image/svg')) ico.classList.add('photo'); ico.appendChild(img); };
      img.src = d;
    });
  });
}
const tileDlg = $('#tileDlg'); let tileEdit = -1;
function openTileDlg(i) {
  tileEdit = i; $('#tileDlgTitle').textContent = i >= 0 ? 'Favorit bearbeiten' : 'Favorit hinzufügen';
  $('#tileName').value = i >= 0 ? tiles[i].title || '' : ''; $('#tileUrl').value = i >= 0 ? tiles[i].url : ''; $('#tileErr').hidden = true;
  tileDlg.hidden = false; setTimeout(() => $('#tileUrl').focus(), 30);
}
const closeTileDlg = () => { tileDlg.hidden = true; };
$('#shortcuts').addEventListener('click', e => {
  const tile = e.target.closest('.tile'); if (!tile) return;
  e.preventDefault();
  if (tile.id === 'tileAdd') { openTileDlg(-1); return; }
  const i = +tile.dataset.i;
  if (e.target.closest('.t-x')) { tiles.splice(i, 1); saveTiles(); renderTiles(); return; }
  if (e.target.closest('.t-e')) { openTileDlg(i); return; }
  navigate(tiles[i].url);
});
$('#tileCancel').onclick = closeTileDlg;
tileDlg.addEventListener('mousedown', e => { if (e.target === tileDlg) closeTileDlg(); });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && !tileDlg.hidden) closeTileDlg(); });
$('#tileForm').addEventListener('submit', e => {
  e.preventDefault();
  const url = normalizeUrl($('#tileUrl').value), title = $('#tileName').value.trim();
  if (!url) { const er = $('#tileErr'); er.textContent = 'Das ist keine gültige Adresse (z. B. github.com).'; er.hidden = false; return; }
  if (tileEdit >= 0) tiles[tileEdit] = { url, title }; else if (tiles.length < MAX_TILES) tiles.push({ url, title });
  saveTiles(); closeTileDlg(); renderTiles();
});
renderTiles();

/* ---------- Downloads (echt: Rust speichert die Liste, Dateien liegen im Downloads-Ordner) ---------- */
let dlItems = [];
const fmtSize = b => b >= 1e9 ? (b / 1e9).toLocaleString('de-DE', { maximumFractionDigits: 2 }) + ' GB' : b >= 1e6 ? (b / 1e6).toLocaleString('de-DE', { maximumFractionDigits: 1 }) + ' MB' : Math.max(1, Math.round(b / 1e3)).toLocaleString('de-DE') + ' KB';
function ago(t) {
  const s = Math.max(0, (Date.now() - t) / 1000);
  if (s < 60) return 'gerade eben'; if (s < 3600) return `vor ${Math.floor(s / 60)} Min.`; if (s < 86400) return `vor ${Math.floor(s / 3600)} Std.`; return `vor ${Math.floor(s / 86400)} Tagen`;
}
const dlKind = n => { const e = (n.split('.').pop() || '').toLowerCase(); return /^(png|gif|webp|svg|bmp|ico)$/.test(e) ? 'img' : /^(jpe?g)$/.test(e) ? 'jpg' : /^(zip|rar|7z|gz|tar)$/.test(e) ? 'zip' : 'crust'; };
const dlPct = i => i.total ? Math.min(100, i.bytes / i.total * 100).toFixed(1) : 0;
const dlText = i => !i.bytes ? 'Wird heruntergeladen…' : i.total ? `${fmtSize(i.bytes)} von ${fmtSize(i.total)}` : fmtSize(i.bytes) + ' geladen';
function onDownloadProgress([id, bytes, total]) {      // nur Text und Balken anfassen, nicht die Liste neu bauen
  const i = dlItems.find(x => x.id === id), li = $(`#dlList li[data-id="${id}"]`); if (!i || i.state !== 'running') return;
  i.bytes = bytes; i.total = total; if (!li) return;
  li.querySelector('small').textContent = dlText(i);
  const bar = li.querySelector('.dl-bar'); if (bar) { bar.classList.toggle('known', !!total); bar.style.setProperty('--p', dlPct(i) + '%'); }
}
function renderDownloads() {
  $('#dlList').innerHTML = dlItems.length ? dlItems.map(i => `<li data-id="${i.id}" class="${i.state}"><i class="f ${dlKind(i.name)}"></i><div><b title="${escHtml(i.name)}">${escHtml(i.name)}</b><small>${i.state === 'running' ? dlText(i) : i.state === 'canceled' ? 'Abgebrochen' : i.state === 'failed' ? 'Fehlgeschlagen' : fmtSize(i.bytes) + ' • ' + ago(i.time)}</small>${i.state === 'running' ? `<div class="dl-bar ${i.total ? 'known' : ''}" style="--p:${dlPct(i)}%"></div>` : ''}</div>${i.state === 'running' ? '<button class="dl-show" data-stop title="Abbrechen" aria-label="Download abbrechen"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>' : ''}${i.state === 'done' ? '<button class="dl-show" data-show title="Im Ordner anzeigen"><svg viewBox="0 0 24 24"><path d="M3 7h7l2 2h9v10H3z"/></svg></button>' : ''}</li>`).join('') : '<li class="dl-empty">Noch keine Downloads.</li>';
  $('#dlClear').hidden = !dlItems.length;
}
function onDownload(it) {
  const k = dlItems.findIndex(x => x.id === it.id);
  if (k >= 0) dlItems[k] = it; else dlItems.unshift(it);
  renderDownloads();
  if (it.state === 'running' && L.dlPopup && !askDone && !$('#pDl').classList.contains('open')) { closePopups(); openPopup('pDl', $('[data-popup=pDl]')); }
}
$('#dlList').addEventListener('click', e => {
  const li = e.target.closest('li[data-id]'); if (!li) return;
  if (e.target.closest('[data-stop]')) { invoke('download_cancel', { id: +li.dataset.id }).catch(err => toast(String(err), true)); return; }
  const id = +li.dataset.id, it = dlItems.find(x => x.id === id); if (!it || it.state !== 'done') return;
  invoke(e.target.closest('[data-show]') ? 'download_reveal' : 'download_open', { id }).catch(err => toast(String(err), true));
});
$('#dlClear').onclick = () => { dlItems = dlItems.filter(i => i.state === 'running'); renderDownloads(); invoke('downloads_clear').catch(() => {}); };
if (REAL) invoke('downloads_list').then(l => { dlItems = l || []; renderDownloads(); }).catch(() => {}); else renderDownloads();

/* ---------- Chrome-Erweiterungen (Installation aus dem Web Store, Rust entpackt und laedt sie) ---------- */
let extensions = [];
const extIcon = x => `<span class="ext-ico">${x.icon ? `<img src="${x.icon}" alt="">` : escHtml(x.name.charAt(0).toUpperCase())}</span>`;
async function loadExtensions() {
  try { extensions = REAL ? (await invoke('ext_list')) || [] : []; } catch (e) { console.warn(e); }
  $('#extList').innerHTML = extensions.length ? extensions.map(x => `<li data-id="${x.id}" class="${x.enabled ? '' : 'off'}">${extIcon(x)}<span class="ext-meta"><b title="${escHtml(x.description)}">${escHtml(x.name)}</b><small>${x.enabled ? 'Aktiv' : 'Ausgeschaltet'}</small></span></li>`).join('') : '<li class="ext-empty">Noch keine Erweiterungen installiert.</li>';
  drawExtGrid();
}
function drawExtGrid() {                       // Karten wie auf brave://extensions
  const g = $('#extGrid'); if (!g) return;
  g.innerHTML = extensions.length ? extensions.map(x => `<article class="ext-card ${x.enabled ? '' : 'off'}" data-id="${x.id}"><div class="ext-top">${extIcon(x)}<div><b>${escHtml(x.name)}</b> <small>${escHtml(x.version)}</small><p>${escHtml(x.description)}</p></div></div>
    <ul class="ext-perm" hidden>${x.permissions.length ? x.permissions.map(p => `<li>${escHtml(p)}</li>`).join('') : '<li>Keine besonderen Berechtigungen</li>'}<li class="id">ID: ${x.id}</li></ul>
    <div class="ext-foot"><button class="btn-sec small" data-more aria-expanded="false">Details</button><button class="btn-sec small" data-rm>Entfernen</button><label class="switch"><input type="checkbox" data-ext="${x.id}" aria-label="${escHtml(x.name)} aktiv" ${x.enabled ? 'checked' : ''}><i></i></label></div></article>`).join('') : '<p class="ph">Noch keine Erweiterungen installiert. Im Chrome Web Store findest du sie und fügst sie mit „Zu Crust hinzufügen“ hinzu.</p>';
}
const extMsg = (t, ok) => { const m = $('#extMsg'); m.textContent = t || ''; m.hidden = !t; m.classList.toggle('ok', !!ok); };
function openStore() { closePopups(); if (hist[hi].view !== 'newtab') newTab(); navigate('https://chromewebstore.google.com/category/extensions?hl=de'); }

/* Rueckfrage oben im Fenster, wie bei Brave. Wegklicken = Abbrechen. */
let askDone = null;
function extAsk(x, title, yes, perms) {
  closePopups(); const p = $('#pAsk');
  p.innerHTML = `<div class="ask-head">${extIcon(x)}<h3 id="askTitle">${title}</h3></div>${perms ? `<div class="ask-body">${x.permissions.length ? '<p>Sie darf:</p><ul>' + x.permissions.map(t => `<li>${escHtml(t)}</li>`).join('') + '</ul>' : '<p>Sie braucht keine besonderen Berechtigungen.</p>'}</div>` : ''}<div class="dlg-btns"><button type="button" data-no>Abbrechen</button><button type="button" class="primary" data-yes>${yes}</button></div>`;
  p.classList.add('open'); syncContent(); setTimeout(() => { const n = $('[data-no]', p); if (n) n.focus(); }, 30);
  return new Promise(r => { askDone = v => { askDone = null; r(v); }; });
}
$('#pAsk').addEventListener('click', e => { const y = e.target.closest('[data-yes]'), n = e.target.closest('[data-no]'); if (!y && !n) return; const d = askDone; askDone = null; closePopups(); d?.(!!y); });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && askDone) closePopups(); });

let extBusy = false;
async function extInstall(input, tab) {
  if (extBusy) return toast('Es wird schon eine Erweiterung vorbereitet', true, 2500); extBusy = true;
  const say = busy => tab != null && invoke('ext_page_state', { tab, id: input, busy }).catch(() => {});
  try {
    say('Wird geprüft…'); const x = await invoke('ext_prepare', { input });
    if (await extAsk(x, `„${escHtml(x.name)}“ hinzufügen?`, 'Erweiterung hinzufügen', true)) {
      say('Wird hinzugefügt…'); await invoke('ext_commit', { id: x.id }); await loadExtensions();
      toast(`„${x.name}“ ist jetzt aktiv. Lade offene Seiten neu.`, true, 4500);
    } else await invoke('ext_discard', { id: x.id });
  } finally { extBusy = false; say(''); }
}
async function extRemove(id, name, tab) {
  const x = extensions.find(e => e.id === id) || { id, name: name || 'Erweiterung', permissions: [] };
  if (!await extAsk(x, `„${escHtml(x.name)}“ entfernen?`, 'Entfernen')) return;
  try { await invoke('ext_remove', { id }); toast(`„${x.name}“ ist entfernt`, true, 2500); } catch (err) { toast(String(err), true); }
  await loadExtensions(); if (tab != null) invoke('ext_page_state', { tab, id, busy: '' }).catch(() => {});
}
/* Alle neu holen; will eine Erweiterung mehr duerfen als bisher, wird gefragt */
async function updateExtensions() {
  if (extBusy) return; extBusy = true; const m = t => { const e = $('#extUpdMsg'); if (e) e.textContent = t; }; let n = 0, bad = 0;
  for (const x of [...extensions]) {
    m(`Prüft „${x.name}“…`);
    try {
      const y = await invoke('ext_prepare', { input: x.id });
      const ok = y.version !== x.version && (y.permissions.every(p => x.permissions.includes(p)) || await extAsk(y, `„${escHtml(y.name)}“ braucht neue Berechtigungen`, 'Aktualisieren', true));
      if (ok) { await invoke('ext_commit', { id: y.id }); n++; } else await invoke('ext_discard', { id: y.id });
    } catch { bad++; }
  }
  extBusy = false; await loadExtensions(); m((n ? `${n} aktualisiert` : 'Alles aktuell') + (bad ? `, ${bad} nicht erreichbar` : '') + '.');
}
$('#extAdd').addEventListener('submit', async e => {
  e.preventDefault(); const v = $('#extInput').value.trim(); if (!v) return;
  const btn = $('#extBtn'); btn.disabled = true; btn.textContent = 'Lädt…'; extMsg('');
  try { await extInstall(v); $('#extInput').value = ''; } catch (err) { extMsg(String(err)); }
  btn.disabled = false; btn.textContent = 'Hinzufügen';
});
$('#extStore').onclick = openStore;
$('#extManage').onclick = () => go({ view: 'settings', page: 'erw' });
loadExtensions();

/* ---------- Einstellungen ---------- */
const NAV = [['start', 'start', 'Start'], ['darstellung', 'paint', 'Darstellung'], ['inhalte', 'content', 'Inhalte'], ['schutz', 'shield', 'Schutz'],
  ['privacy', 'lock', 'Datenschutz und Sicherheit'], ['suche', 'find', 'Suchmaschine'], ['erw', 'puzzle', 'Erweiterungen'], '-',
  ['import', 'sync', 'Aus Brave importieren'], ['verlauf', 'hist', 'Verlauf'], ['lesezeichen', 'book', 'Lesezeichen'],
  ['autofill', 'key', 'Autofill und Passwörter'], ['sprachen', 'lang', 'Sprachen'], ['downloads', 'dl', 'Downloads'], ['access', 'access', 'Bedienungshilfen'], ['system', 'gear', 'System'], ['reset', 'reset', 'Einstellungen zurücksetzen']];
$('#setNav').innerHTML = NAV.map(n => n === '-' ? '<hr>' : `<button data-p="${n[0]}">${ic(n[1])}${n[2]}</button>`).join('');
$('#setNav').addEventListener('click', e => { const b = e.target.closest('[data-p]'); if (b) go({ view: 'settings', page: b.dataset.p }); });

/* Einstellungen des Backends (Rust: prefs.rs). Reine Oberflaechen-Einstellungen stehen in L. */
let PV = { restart: false, download_dir: '', prefs: { javascript: true, popups: false, forget: false, scheme: 0, ask_location: true, ask_camera: true, ask_microphone: true, ask_notifications: true, ask_clipboard: true, save_passwords: false, form_fill: true, social_facebook: true, social_x: true, list_german: false, list_cookie: false, filters: '', smartscreen: false, gpu: true, force_dark: false, lang: '' } };
async function setPref(patch) {
  try { PV = await invoke('prefs_set', { patch }) || PV; showRestart(); return true; } catch (e) { toast(String(e), true); return false; }
}
const rerenderSettings = () => { if (hist[hi] && hist[hi].view === 'settings') renderSettings(hist[hi].page || 'start', true); };
function showRestart() { const r = $('#setRestart'); if (r) r.hidden = !PV.restart; }

const sw = (attr, label, desc, on) => `<div class="s-row"><div>${label}${desc ? `<small>${desc}</small>` : ''}</div><label class="switch"><input type="checkbox" ${attr} aria-label="${label}" ${on ? 'checked' : ''}><i></i></label></div>`;
const tog = (id, label, desc, on = true) => sw(`data-t="${id}"`, label, desc, on);
const ptog = (key, label, desc = '') => sw(`data-pk="${key}"`, label, desc, PV.prefs[key]);
const ltog = (key, label, desc = '') => sw(`data-l="${key}"`, label, desc, L[key]);
const pick = (attr, label, desc, cur, opts) => `<div class="s-row"><div>${label}${desc ? `<small>${desc}</small>` : ''}</div><select class="s-native" ${attr} aria-label="${label}">${opts.map(o => `<option value="${escHtml(o[0])}" ${String(cur) === String(o[0]) ? 'selected' : ''}>${o[1]}</option>`).join('')}</select></div>`;
const gsel = (label, key, opts) => pick(`data-g="${key}"`, label, '', shieldsCfg[key], opts);
const psel = (key, label, desc, opts) => pick(`data-pk="${key}"`, label, desc, PV.prefs[key], opts);
const lsel = (key, label, desc, opts) => pick(`data-l="${key}"`, label, desc, L[key], opts);
const btnRow = (label, desc, id, text) => `<div class="s-row"><div>${label}${desc ? `<small>${desc}</small>` : ''}</div><button class="btn-sec" id="${id}">${text}</button></div>`;
const askSel = (key, label) => pick(`data-ask="${key}"`, label, '', PV.prefs[key] ? 1 : 0, [[1, 'Nachfragen'], [0, 'Immer blockieren']]);
const toggleState = { history: true };
const ZOOM_OPTS = [75, 80, 90, 100, 110, 125, 150, 175, 200].map(z => [z, z + ' %']);
let startMode = ['new', 'url'].includes(localStorage.getItem('crust.start')) ? localStorage.getItem('crust.start') : 'last';
const PAGES = {
  start: () => `<h2>Start</h2>
    <div class="s-card">
      <div class="s-row"><div>Standardbrowser<small id="defMsg">Wird geprüft…</small></div><button class="btn-sec" id="defGo">Als Standard festlegen</button></div>
      <div class="s-row click" data-go="import"><div>Aus Brave importieren<small>Lesezeichen, Verlauf, Erweiterungen, offene Tabs und Passwörter</small></div>${ic('chev', 'go')}</div>
      <div class="s-row" style="display:block;padding-bottom:0"><div>Beim Start</div>
        ${[['new', 'Seite „Neuer Tab“ öffnen'], ['last', 'Zuletzt angesehene Seiten öffnen'], ['url', 'Bestimmte Seiten öffnen']].map(r => `<div class="radio ${startMode === r[0] ? 'on' : ''}" data-r="${r[0]}" role="radio" tabindex="0" aria-checked="${startMode === r[0]}"><i></i>${r[1]}</div>`).join('')}</div>
      <div class="s-row" id="startUrlRow" ${startMode === 'url' ? '' : 'hidden'}><textarea class="s-input" data-l="startUrls" rows="3" placeholder="Eine Adresse pro Zeile" aria-label="Seiten beim Start" spellcheck="false">${escHtml(L.startUrls)}</textarea></div></div>
    <h2>Neuer-Tab-Seite</h2>
    <div class="s-card">
      ${lsel('bg', 'Hintergrund', '', [['crust', 'Crust-Foto'], ['plain', 'Dunkel, ohne Bild'], ['own', 'Eigenes Bild']])}
      <div class="s-row" id="bgRow" ${L.bg === 'own' ? '' : 'hidden'}><div>Eigenes Bild<small>Bleibt auf diesem Rechner</small></div><button class="btn-sec" id="bgPick">Bild wählen…</button><input type="file" id="bgFile" accept="image/*" hidden></div>
      ${ltog('ntTiles', 'Favoriten anzeigen')}${ltog('ntStats', 'Statistiken anzeigen')}</div>`,
  darstellung: () => `<h2>Darstellung</h2>
    <div class="s-card">
      ${psel('scheme', 'Farbschema der Websites', 'Gilt für Websites, die ein helles und ein dunkles Design haben', [[0, 'Wie Windows'], [1, 'Hell'], [2, 'Dunkel']])}
      <div class="s-row"><div>Akzentfarbe</div><div class="swatches">${ACCENTS.map(a => `<button data-acc="${a[0]}" class="${L.accent === a[0] ? 'on' : ''}" style="--c:${a[1]}" title="${a[3]}" aria-label="${a[3]}"></button>`).join('')}</div></div></div>
    <h2>Symbolleiste</h2>
    <div class="s-card">
      ${ltog('home', 'Startseiten-Knopf anzeigen')}
      ${lsel('bar', 'Lesezeichenleiste', '', [['never', 'Nie'], ['newtab', 'Nur auf der Neuer-Tab-Seite'], ['always', 'Immer']])}
      ${ltog('fullUrl', 'Vollständige Adressen anzeigen', 'Mit https:// am Anfang')}
      ${ltog('count', 'Anzahl blockierter Elemente am Schutz-Symbol anzeigen')}</div>`,
  inhalte: () => `<h2>Inhalte</h2>
    <div class="s-card">
      ${lsel('zoom', 'Standard-Zoom für Websites', 'Der Zoom einzelner Websites bleibt erhalten', ZOOM_OPTS)}
      ${ptog('javascript', 'JavaScript erlauben', 'Ohne JavaScript funktionieren viele Websites nicht. Gilt nach dem Neuladen.')}
      ${ptog('popups', 'Pop-ups ohne Klick erlauben', 'Aus: Websites dürfen neue Fenster nur öffnen, wenn du klickst')}</div>
    <h2>Berechtigungen für Websites</h2>
    <div class="s-card">${askSel('ask_location', 'Standort')}${askSel('ask_camera', 'Kamera')}${askSel('ask_microphone', 'Mikrofon')}${askSel('ask_notifications', 'Benachrichtigungen')}${askSel('ask_clipboard', 'Zwischenablage lesen')}</div>`,
  schutz: () => `<h2>Schutz</h2>
    <div class="s-card"><div class="s-desc"><p>Diese Einstellungen gelten für alle Websites. Ausnahmen für eine einzelne Website stellst du über das Krabben-Symbol in der Adresszeile ein, sie haben Vorrang.</p></div>
      ${gsel('Tracker und Anzeigen blockieren', 'ads', [[1, 'Standard'], [0, 'Aggressiv'], [2, 'Alle erlauben']])}
      ${gsel('Fingerprinting blockieren', 'fingerprint', [[1, 'Standard'], [0, 'Aggressiv'], [2, 'Aus']])}
      ${gsel('Cookies blockieren', 'cookies', [[0, 'Drittanbieter-Cookies'], [1, 'Alle Cookies'], [2, 'Alle erlauben']])}
      ${gsel('Verbindungen auf HTTPS umstellen', 'https', [[1, 'Standard'], [0, 'Strikt'], [2, 'Aus']])}
      ${ptog('forget', 'Cookies beim Schließen vergessen', 'Löscht die Cookies einer Website, sobald du ihren letzten Tab schließt')}</div>
    <h2>Social Media</h2>
    <div class="s-card">${ptog('social_facebook', 'Facebook-Anmeldung und eingebettete Beiträge erlauben')}${ptog('social_x', 'Eingebettete Beiträge von X erlauben')}</div>
    <h2>Filterlisten</h2>
    <div class="s-card">
      <div class="s-row"><div>EasyList und EasyPrivacy<small>Immer aktiv, wird alle drei Tage aktualisiert</small></div></div>
      ${ptog('list_german', 'EasyList Germany', 'Zusätzliche Regeln für deutsche Websites')}
      ${ptog('list_cookie', 'Cookie-Hinweise', 'Blendet auf vielen Websites die Cookie-Banner aus')}
      <div class="s-row" style="display:block"><div>Eigene Filter<small>Eine Regel pro Zeile, z. B. <code>||werbung.example^</code> zum Blockieren oder <code>@@||shop.example^</code> zum Erlauben</small></div>
        <textarea class="s-input mono" id="filters" rows="5" spellcheck="false" aria-label="Eigene Filter">${escHtml(PV.prefs.filters)}</textarea><button class="btn-sec" id="filtersSave" style="margin-top:10px">Filter speichern</button></div></div>`,
  privacy: () => `<h2>Datenschutz und Sicherheit</h2>
    <div class="s-card">${tog('history', 'Verlauf speichern', 'Besuchte Seiten werden nur auf diesem Rechner gespeichert. Private Tabs nie.', toggleState.history)}<div class="s-row"><div>Browserdaten löschen<small>Verlauf, Cookies, Cache und mehr</small></div><button class="btn-sec" id="clearOpen">Löschen…</button></div>
      ${ptog('smartscreen', 'Vor gefährlichen Websites und Downloads warnen', 'Microsoft SmartScreen. Dafür werden Adressen zur Prüfung an Microsoft gesendet. Gilt nach einem Neustart.')}</div>
    <h2>Schutz und Berechtigungen</h2>
    <div class="s-card"><div class="s-row click" data-go="schutz"><div>Werbung, Tracker und Cookies</div>${ic('chev', 'go')}</div><div class="s-row click" data-go="inhalte"><div>Kamera, Mikrofon, Standort und mehr</div>${ic('chev', 'go')}</div></div>`,
  suche: () => `<h2>Suchmaschine</h2>
    <div class="s-card">${lsel('engine', 'Suchmaschine in der Adresszeile', '', Object.entries(ENGINES).map(([k, v]) => [k, v[0]]).concat([['own', 'Eigene…']]))}
      <div class="s-row" id="engRow" ${L.engine === 'own' ? '' : 'hidden'}><div style="flex:1">Eigene Suchadresse<small><code>%s</code> steht für den Suchbegriff</small><input class="s-input" id="engUrl" value="${escHtml(L.engineUrl)}" placeholder="https://suche.example/?q=%s" spellcheck="false" aria-label="Eigene Suchadresse" style="margin-top:8px"><small class="err" id="engErr" hidden></small></div></div>
      ${ltog('suggest', 'Vorschläge beim Tippen', 'Aus Verlauf und Lesezeichen. Nichts davon wird gesendet.')}</div>`,
  erw: () => `<h2>Erweiterungen</h2>
    <div class="ext-tools"><button class="btn-pri" data-store>Chrome Web Store öffnen</button><button class="btn-sec" id="extUpd">Aktualisieren</button><span id="extUpdMsg" role="status"></span></div>
    <div class="ext-grid" id="extGrid"></div>
    <p class="ph" style="padding:14px 4px">Das Fenster, das Erweiterungen in Chrome neben der Adresszeile öffnen, kann Crust noch nicht anzeigen. Hintergrund- und Seitenskripte laufen.</p>`,
  import: () => `<h2>Aus Brave importieren</h2><div class="s-card" id="impBox"><div class="s-row">Suche Brave…</div></div><div id="impResult"></div>
    <h2>Passwörter aus Brave</h2>${pwSteps()}`,
  verlauf: () => `<h2>Verlauf</h2><div class="s-card"><div class="s-row"><input id="histQ" class="s-input" type="search" placeholder="Verlauf durchsuchen" spellcheck="false"></div><ul class="data-list" id="histList"></ul></div>`,
  lesezeichen: () => `<h2>Lesezeichen</h2><div class="s-card"><div class="s-row"><input id="bmQ" class="s-input" type="search" placeholder="Lesezeichen durchsuchen" spellcheck="false"></div><ul class="data-list" id="bmList"></ul></div>`,
  autofill: () => `<h2>Autofill</h2>
    <div class="s-card">${ptog('form_fill', 'Formulare ausfüllen', 'Merkt sich Eingaben wie Name und Adresse und schlägt sie wieder vor')}
      ${ptog('save_passwords', 'Speichern neuer Passwörter anbieten', 'Diese Passwörter verwaltet die Browser-Engine. Sie stehen nicht in der Liste unten.')}</div>
    <h2>Gespeicherte Passwörter</h2>
    <div class="s-card"><div class="s-desc"><p>Mit deinem Windows-Konto verschlüsselt auf diesem Rechner. Auf der passenden Website erscheint in der Adresszeile ein Schlüssel, der das Formular ausfüllt.</p></div><ul class="data-list" id="pwList"></ul></div>
    <h2>Passwörter importieren</h2>${pwSteps()}`,
  sprachen: () => `<h2>Sprachen</h2>
    <div class="s-card">${psel('lang', 'Bevorzugte Sprache für Websites', 'Gilt nach einem Neustart', [['', 'Wie Windows'], ['de', 'Deutsch'], ['en', 'Englisch'], ['fr', 'Französisch'], ['es', 'Spanisch'], ['it', 'Italienisch'], ['nl', 'Niederländisch'], ['pl', 'Polnisch'], ['pt', 'Portugiesisch'], ['tr', 'Türkisch'], ['uk', 'Ukrainisch']])}
      <div class="s-row"><div>Sprache von Crust</div><span class="dimtxt">Deutsch</span></div></div>`,
  downloads: () => `<h2>Downloads</h2>
    <div class="s-card"><div class="s-row"><div style="min-width:0">Speicherort<small class="path">${escHtml(PV.download_dir)}</small></div><button class="btn-sec" id="dlDir">Ändern…</button></div>
      ${ltog('dlPopup', 'Downloads beim Start eines Downloads anzeigen')}
      ${btnRow('Downloadliste', 'Heruntergeladene Dateien bleiben erhalten', 'dlWipe', 'Liste leeren')}</div>`,
  access: () => `<h2>Bedienungshilfen</h2>
    <div class="s-card">${ltog('calm', 'Animationen reduzieren')}
      ${lsel('zoom', 'Standard-Zoom für Websites', '', ZOOM_OPTS)}
      ${ptog('force_dark', 'Dunkles Design auf allen Websites erzwingen', 'Kann einzelne Seiten falsch darstellen. Gilt nach einem Neustart.')}</div>`,
  system: () => `<h2>Leistung</h2>
    <div class="s-card">
      ${lsel('sleep', 'Ungenutzte Tabs schlafen legen', 'Spart Arbeitsspeicher. Tabs mit Ton oder Downloads bleiben wach.', [[1, 'nach 1 Minute'], [3, 'nach 3 Minuten'], [10, 'nach 10 Minuten'], [30, 'nach 30 Minuten'], [0, 'nie']])}
      ${lsel('maxLive', 'Hintergrund-Tabs im Speicher halten', '', [[1, 'höchstens 1'], [3, 'höchstens 3'], [6, 'höchstens 6'], [12, 'höchstens 12'], [0, 'unbegrenzt']])}
      ${ptog('gpu', 'Hardwarebeschleunigung verwenden', 'Gilt nach einem Neustart')}</div>
    <h2>Über Crust</h2>
    <div class="s-card">
      <div class="s-row"><div>Version<small id="abVer"></small></div><button class="btn-sec" id="updGo">Nach Updates suchen</button></div>
      ${btnRow('Datenordner', '<span class="path" id="abDir"></span>', 'abOpen', 'Öffnen')}
      ${btnRow('Crust neu starten', 'Offene Tabs kommen wieder, wenn das unter „Start“ so eingestellt ist', 'restartGo', 'Neu starten')}</div>`,
  reset: () => `<h2>Einstellungen zurücksetzen</h2>
    <div class="s-card"><div class="s-desc"><p>Setzt alle Einstellungen auf den Stand nach der Installation zurück, auch Schutz, Filter, Zoom und Hintergrund.</p><p>Lesezeichen, Verlauf, Passwörter, Favoriten, Erweiterungen und offene Tabs bleiben.</p></div>
      <div class="s-row"><div id="resetMsg">Das lässt sich nicht rückgängig machen.</div><button class="btn-sec danger" id="resetGo">Zurücksetzen</button></div></div>`
};
const pwSteps = () => `<div class="s-card pw-steps"><div class="s-desc"><p>Brave verschlüsselt Passwörter so, dass nur Brave selbst sie lesen kann. Mit Braves eigenem Export klappt es trotzdem:</p></div>
  <ol><li>Diese Adresse in Brave öffnen: <code>brave://password-manager/settings</code> <button class="btn-sec small" data-copy="brave://password-manager/settings">Kopieren</button></li>
  <li>Dort „Passwörter exportieren“ wählen und die Datei unter Downloads speichern.</li>
  <li><span class="csv-box">Crust findet die Datei hier von selbst.</span></li></ol>
  <div class="s-row"><div class="pw-msg" role="status">Datei liegt woanders?</div><button class="btn-sec" data-csvpick>Datei wählen…</button><input type="file" class="csv-file" accept=".csv,text/csv" hidden></div></div>`;

/* Datenseiten der Einstellungen (echte Daten aus dem Rust-Backend) */
const fmtDay = t => t ? new Date(t).toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' }) : '';
const hostLabel = u => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return u; } };
const dataRow = (url, title, sub, extra = '') => `<li data-url="${escHtml(url)}"><b>${escHtml(title || hostLabel(url))}</b><small>${escHtml(sub || url)}</small>${extra}</li>`;
/* Passwort-Export finden: solange die Seite offen ist, alle 3 s nachsehen */
let csvTimer;
function watchCsv(after) {
  clearInterval(csvTimer); if (!REAL) return;
  const msg = t => { const m = $('.pw-msg'); if (m) m.textContent = t; };
  const look = async () => {
    const box = $('.csv-box'); if (!box) return clearInterval(csvTimer);
    if (body.dataset.view !== 'settings' || box.dataset.busy) return;
    let l = []; try { l = await invoke('csv_find') || []; } catch {}
    const key = l.join('|'); if (box.dataset.key === key) return; box.dataset.key = key;
    box.innerHTML = l.length ? l.map(p => `Gefunden: <b>${escHtml(p.split(/[\\/]/).pop())}</b> <button class="btn-pri small" data-take="${escHtml(p)}">Importieren und Datei löschen</button>`).join('<br>') : 'Crust findet die Datei hier von selbst.';
  };
  look(); csvTimer = setInterval(look, 3000);
  $('.pw-steps').onclick = async e => {
    const c = e.target.closest('[data-copy]'), t = e.target.closest('[data-take]');
    if (c) { try { await navigator.clipboard.writeText(c.dataset.copy); c.textContent = 'Kopiert'; } catch { toast('Kopieren ging nicht', true, 2500); } }
    if (e.target.closest('[data-csvpick]')) $('.csv-file').click();
    if (t) {
      t.disabled = true;
      try { const n = await invoke('csv_take', { path: t.dataset.take }); msg(n ? `${n} Passwörter importiert, die Datei ist gelöscht.` : 'In der Datei stehen keine Passwörter.'); loadLogins(); after?.(); } catch (err) { msg(String(err)); }
      look();
    }
  };
  $('.csv-file').onchange = async e => { const f = e.target.files[0]; e.target.value = ''; if (!f) return;
    try { const n = await invoke('import_passwords_csv', { text: await f.text() }); msg(`${n} Passwörter importiert. Lösche die Datei „${f.name}“ jetzt, sie enthält die Passwörter im Klartext.`); loadLogins(); after?.(); } catch (err) { msg(String(err)); } };
}
const AFTER = {
  async start() {
    const m = $('#defMsg'), b = $('#defGo'), draw = async () => { const on = REAL && await invoke('default_browser_get').catch(() => false); if (!m.isConnected) return; m.textContent = on ? 'Crust ist dein Standardbrowser.' : 'Crust ist nicht dein Standardbrowser.'; b.hidden = on; };
    b.onclick = async () => { try { await invoke('default_browser_set'); m.textContent = 'Wähle in den Windows-Einstellungen Crust als Webbrowser aus.'; addEventListener('focus', draw, { once: true }); } catch (e) { toast(String(e), true); } };
    $('#bgPick').onclick = () => $('#bgFile').click();
    $('#bgFile').onchange = e => { const f = e.target.files[0]; e.target.value = ''; if (f) ownBackground(f); };
    draw();
  },
  async schutz() {
    $('#filtersSave').onclick = async () => { if (await setPref({ filters: $('#filters').value })) toast('Filter gespeichert. Sie gelten für neu geladene Seiten.', true, 2500); };
  },
  async suche() {
    const save = () => { const v = $('#engUrl').value.trim(), ok = v.includes('%s') && normalizeUrl(v.replace('%s', 'x')), er = $('#engErr'); er.hidden = !!ok; er.textContent = 'Die Adresse muss mit https:// beginnen und %s enthalten.'; if (ok) setLocal('engineUrl', v); };
    $('#engUrl').onchange = save;
  },
  async erw() {
    $('#extGrid').onclick = async e => {
      const c = e.target.closest('[data-id]'); if (!c) return;
      if (e.target.closest('[data-rm]')) return extRemove(c.dataset.id, $('b', c).textContent);
      if (e.target.closest('[data-more]')) { const p = $('.ext-perm', c); p.hidden = !p.hidden; e.target.closest('[data-more]').setAttribute('aria-expanded', !p.hidden); }
    };
    $('#extUpd').onclick = updateExtensions;
    drawExtGrid();
  },
  async import() {
    const box = $('#impBox'); let profiles = [];
    try { profiles = REAL ? (await invoke('import_detect')) || [] : []; } catch (e) { box.innerHTML = `<div class="s-row">${escHtml(e)}</div>`; return; }
    watchCsv(); if (!box.isConnected) return;
    if (!profiles.length) { box.innerHTML = '<div class="s-row">Brave wurde auf diesem Rechner nicht gefunden.</div>'; return; }
    const chk = (v, label, desc, on = true, off = false) => `<label class="imp-chk ${off ? 'off' : ''}"><input type="checkbox" value="${v}" ${on && !off ? 'checked' : ''} ${off ? 'disabled' : ''}><span>${label}<small>${desc}</small></span></label>`;
    const draw = () => {
      const p = profiles.find(x => x.dir === ($('#impProfile') || {}).value) || profiles[0], ex = p.extensions || [];
      box.innerHTML = `${profiles.length > 1 ? `<div class="s-row"><div>Profil</div><select id="impProfile" class="s-native">${profiles.map(x => `<option value="${escHtml(x.dir)}" ${x === p ? 'selected' : ''}>${escHtml(x.name)}</option>`).join('')}</select></div>` : ''}
        ${p.running ? '<div class="s-row warn"><div>Brave läuft gerade<small>Offene Tabs gibt Brave erst frei, wenn es ganz beendet ist.</small></div><button class="btn-sec" id="impAgain">Erneut prüfen</button></div>' : ''}
        <div class="s-row"><div class="imp-list">
          ${chk('bookmarks', 'Lesezeichen', 'Deine Lesezeichen in Crust bleiben erhalten')}
          ${chk('history', 'Verlauf', 'Für Vorschläge in der Adresszeile')}
          ${chk('extensions', 'Erweiterungen', ex.length ? escHtml(ex.map(x => x.name).join(', ')) + '. Sie bekommen dieselben Berechtigungen wie in Brave.' : 'In diesem Profil sind keine installiert', true, !ex.length)}
          ${chk('tabs', 'Offene Tabs', p.running ? 'Beende dafür Brave' : 'Laden erst, wenn du sie anklickst', true, p.running)}
          ${chk('passwords', 'Passwörter', 'Nur ältere, die Brave noch freigibt. Für alle anderen gibt es unten eine Anleitung.')}
          ${chk('cookies', 'Anmeldungen (Cookies)', p.running ? 'Beende dafür Brave' : 'Aktuelle Brave-Versionen geben sie nicht heraus. Dann meldest du dich in Crust neu an.', false, p.running)}
        </div></div>
        <div class="s-row"><small>Alles bleibt auf diesem Rechner. Brave wird nicht verändert.</small><button class="btn-pri" id="impGo">Importieren</button></div>`;
      if ($('#impProfile')) $('#impProfile').onchange = draw;
      if ($('#impAgain')) $('#impAgain').onclick = async () => { profiles = await invoke('import_detect'); draw(); };
      $('#impGo').onclick = () => runImport(p);
    };
    draw();
  },
  async verlauf() {
    const draw = async () => { const l = REAL ? await invoke('history_list', { query: $('#histQ').value, limit: 200 }) : [];
      $('#histList').innerHTML = l.length ? l.map(h => dataRow(h.url, h.title, hostLabel(h.url) + ' • ' + fmtDay(h.last))).join('') : '<li class="dl-empty">Keine Einträge.</li>'; };
    let t; $('#histQ').oninput = () => { clearTimeout(t); t = setTimeout(draw, 200); }; draw();
  },
  async lesezeichen() {
    await loadMarks(); const box = $('#bmList'); if (!box) return;
    const draw = () => { const q = $('#bmQ').value.trim().toLowerCase(), l = markList.filter(b => (b.title + ' ' + b.url + ' ' + b.folder).toLowerCase().includes(q)).slice(0, 500);
      box.innerHTML = l.length ? l.map(b => dataRow(b.url, b.title, (b.folder ? b.folder + ' • ' : '') + hostLabel(b.url), '<button class="pw-show" data-unmark>Entfernen</button>')).join('') : `<li class="dl-empty">${q ? 'Nichts gefunden.' : 'Keine Lesezeichen. Speichere eine Seite mit Strg+D oder importiere sie aus Brave.'}</li>`; };
    $('#bmQ').oninput = draw; draw();
    box.onclick = async e => { if (!e.target.closest('[data-unmark]')) return; e.stopPropagation();
      try { await invoke('bookmark_toggle', { url: e.target.closest('li').dataset.url, title: '' }); await loadMarks(); draw(); } catch (err) { toast(String(err), true); } };
  },
  async autofill() {
    const draw = async () => { await loadLogins(); const box = $('#pwList'); if (!box) return;
      box.innerHTML = logins.length ? logins.map(p => `<li data-pw="${p.index}"><b>${escHtml(hostLabel(p.origin))}</b><small>${escHtml(p.user)}</small><span class="pw-val"></span><span class="pw-btns"><button class="pw-show" data-see>Anzeigen</button><button class="pw-show" data-del>Löschen</button></span></li>`).join('') : '<li class="dl-empty">Noch keine Passwörter gespeichert.</li>'; };
    $('#pwList').onclick = async e => { const li = e.target.closest('li[data-pw]'); if (!li) return;
      const v = $('.pw-val', li), see = e.target.closest('[data-see]'), del = e.target.closest('[data-del]'), it = logins.find(x => x.index === +li.dataset.pw);
      if (del) { if (!del.dataset.sure) { del.dataset.sure = 1; del.textContent = 'Wirklich?'; setTimeout(() => { delete del.dataset.sure; del.textContent = 'Löschen'; }, 3000); return; }
        try { await invoke('password_delete', { index: it.index, origin: it.origin, user: it.user }); } catch (err) { toast(String(err), true); } return draw(); }
      if (!see) return;
      if (v.textContent) { v.textContent = ''; see.textContent = 'Anzeigen'; return; }
      try { v.textContent = await invoke('password_reveal', { index: it.index }); see.textContent = 'Verbergen'; setTimeout(() => { v.textContent = ''; see.textContent = 'Anzeigen'; }, 15000); } catch (err) { toast(String(err), true); } };
    watchCsv(draw); draw();
  },
  async downloads() {
    $('#dlDir').onclick = async () => { try { const d = await invoke('pick_folder'); if (d && await setPref({ download_dir: d })) rerenderSettings(); } catch (e) { toast(String(e), true); } };
    $('#dlWipe').onclick = () => { $('#dlClear').click(); toast('Downloadliste geleert', true, 2000); };
  },
  async system() {
    $('#restartGo').onclick = restartApp; $('#abOpen').onclick = () => invoke('open_data_dir').catch(e => toast(String(e), true));
    const a = REAL ? await invoke('app_about') : { version: '', engine: '', data_dir: '' }; if (!$('#abVer')) return;
    $('#abVer').textContent = `Crust ${a.version} • WebView2 ${a.engine}`; $('#abDir').textContent = a.data_dir;
    $('#updGo').onclick = async () => { const b = $('#updGo'), m = $('#abVer'); b.disabled = true; m.textContent = 'Fragt bei GitHub nach…';
      try { const v = await invoke('update_check'), n = s => s.split('.').map(Number), [x, y] = [n(v), n(a.version)], newer = x.some((q, i) => q > (y[i] || 0) && x.slice(0, i).every((r, j) => r === (y[j] || 0)));
        m.textContent = newer ? `Version ${v} ist da, installiert ist ${a.version}.` : `Crust ${a.version} ist aktuell.`;
        if (newer) { b.textContent = 'Herunterladen'; b.onclick = () => openLink(active.id, 'https://github.com/LiGLP/Crust/releases/latest', false); } } catch (e) { m.textContent = String(e); }
      b.disabled = false; };
  },
  async reset() {
    $('#resetGo').onclick = async () => { const b = $('#resetGo'); if (!b.dataset.sure) { b.dataset.sure = 1; b.textContent = 'Wirklich zurücksetzen?'; return; }
      if (!await setPref(null)) return;
      await setGlobal({ enabled: true, ads: 1, cookies: 0, https: 1, fingerprint: 1 }); await invoke('history_enabled', { set: true }); toggleState.history = true;
      ['crust.start', 'crust.bg', 'crust.zoom.v1', PREF_KEY].forEach(k => localStorage.removeItem(k)); startMode = 'last'; siteZoom = {}; Object.assign(L, LOCAL_DEFAULTS); applyLocal(); tabs.forEach(t => t.live && applyZoom(t, t.hist[t === active ? hi : t.hi].host));
      b.disabled = true; b.textContent = 'Erledigt'; $('#resetMsg').textContent = 'Alle Einstellungen sind zurückgesetzt.'; };
  }
};
async function restartApp() { saveSession(); await cmdQueue; invoke('app_restart').catch(e => toast(String(e), true)); }

/* Import: eine Kategorie nach der anderen, mit klarem Ergebnis je Zeile */
async function runImport(p) {
  const what = $$('.imp-list input:checked').map(i => i.value), out = $('#impResult'), b = $('#impGo'); if (!what.length) return;
  const rows = new Map(), num = n => n.toLocaleString('de-DE'), NAMES = { bookmarks: 'Lesezeichen', history: 'Verlauf', extensions: 'Erweiterungen', tabs: 'Offene Tabs', passwords: 'Passwörter', cookies: 'Anmeldungen' };
  const put = (k, text, state = 'ok') => { rows.set(k, [text, state]); out.innerHTML = `<div class="s-card imp-res" role="status">${[...rows].map(([r, [t, s]]) => `<div class="s-row ${s}"><div>${NAMES[r]}</div><small>${escHtml(t)}</small></div>`).join('')}</div>`; };
  b.disabled = true; b.textContent = 'Importiert…';
  for (const k of what) {
    put(k, 'läuft…', 'run');
    if (k === 'extensions') {
      let n = 0; const bad = [];
      for (const x of p.extensions) {
        put(k, `${n + bad.length + 1} von ${p.extensions.length}: ${x.name}`, 'run');
        try { const i = await invoke('ext_prepare', { input: x.id }); await invoke('ext_commit', { id: i.id }); n++; } catch { bad.push(x.name); }
      }
      loadExtensions(); put(k, `${n} installiert` + (bad.length ? `. Nicht im Chrome Web Store verfügbar: ${bad.join(', ')}` : ''), bad.length ? 'warn' : 'ok'); continue;
    }
    try {
      const r = await invoke('import_brave', { profile: p.dir, what: [k] });
      if (r.errors.length) put(k, r.errors.map(e => e.replace(/^[^:]{3,14}: /, '')).join(' '), 'warn');
      else if (k === 'bookmarks') { loadMarks(); put(k, num(r.bookmarks) + ' übernommen'); }
      else if (k === 'history') put(k, num(r.history) + ' Einträge übernommen');
      else if (k === 'tabs') { const n = addTabs(r.tabs); put(k, n ? num(n) + ' geöffnet, sie laden beim Anklicken' : 'Keine neuen Tabs'); }
      else if (k === 'passwords') { loadLogins(); const lk = r.locked_passwords; put(k, [r.passwords && num(r.passwords) + ' übernommen', lk && num(lk) + ' gibt Brave nur über den Export unten heraus'].filter(Boolean).join(', ') || 'Keine gespeichert', lk ? 'warn' : 'ok'); }
      else put(k, r.cookies ? num(r.cookies) + ' übernommen' + (r.locked_cookies ? `, ${num(r.locked_cookies)} gibt Brave nicht heraus` : '') : 'Brave gibt sie nicht heraus. Melde dich in Crust neu an.', r.cookies ? 'ok' : 'warn');
    } catch (e) { put(k, String(e), 'warn'); }
  }
  b.disabled = false; b.textContent = 'Erneut importieren';
}
function addTabs(list) {
  const have = new Set(tabs.map(t => t.hist[t === active ? hi : t.hi].url).filter(Boolean).map(markKey)); let n = 0;
  for (const x of list) {
    let host; try { host = new URL(x.url).hostname.replace(/^www\./, ''); } catch { continue; }
    const e = cleanEntry({ view: 'site', host, url: x.url, title: x.title || undefined, pinned: x.pinned }); if (!e || have.has(markKey(x.url))) continue;
    have.add(markKey(x.url)); tabs.push(sleepingTab(e)); n++;
  }
  renderTabs(); return n;
}

/* Suche ueber alle Einstellungsseiten */
function searchSettings(q) {
  const c = $('#setContent'); q = q.trim().toLowerCase(); if (!q) return rerenderSettings();
  $$('#setNav button').forEach(b => b.classList.remove('on'));
  let html = '';
  for (const n of NAV) {
    if (n === '-') continue;
    const tmp = document.createElement('div'); tmp.innerHTML = PAGES[n[0]]();
    // Zeilen, die ohne ihre Seite funktionieren, direkt zeigen, sonst nur den Weg dorthin
    const rows = $$('.s-row', tmp).filter(r => r.textContent.toLowerCase().includes(q)), live = rows.filter(r => !r.hidden && $('[data-pk],[data-l],[data-g],[data-t],[data-ask]', r) && !$('textarea', r));
    if (!rows.length && !n[2].toLowerCase().includes(q)) continue;
    html += `<h2>${n[2]}</h2><div class="s-card">${live.map(r => r.outerHTML).join('')}<div class="s-row click" data-go="${n[0]}"><div>Alles unter „${n[2]}“ anzeigen</div>${ic('chev', 'go')}</div></div>`;
  }
  c.innerHTML = html || '<p class="ph">Keine passende Einstellung gefunden.</p>';
}
$('#setSearch').addEventListener('input', e => searchSettings(e.target.value));
$('#setSearch').addEventListener('keydown', e => { if (e.key === 'Escape') { e.target.value = ''; rerenderSettings(); } });

function renderSettings(page, quiet) {
  if (!PAGES[page]) page = 'start';
  $$('#setNav button').forEach(b => { const on = b.dataset.p === page; b.classList.toggle('on', on); on ? b.setAttribute('aria-current', 'page') : b.removeAttribute('aria-current'); });
  const c = $('#setContent'); $('#setSearch').value = ''; clearInterval(csvTimer);
  if (!quiet) { c.style.animation = 'none'; void c.offsetWidth; c.style.animation = ''; $('.set-main').scrollTop = 0; }
  c.innerHTML = PAGES[page](); c.style.zoom = zoom / 100; showRestart();
  if (AFTER[page]) AFTER[page]().catch(e => console.warn(e));
}
$('#setRestartGo').onclick = restartApp;
$('#setContent').addEventListener('change', async e => {
  const d = e.target.dataset, on = e.target.checked, box = e.target.type === 'checkbox';
  if (d.g) { if (REAL) setGlobal({ [d.g]: +e.target.value }); return; }
  if (d.ask) return void setPref({ [d.ask]: e.target.value === '1' });
  if (d.pk) { const old = PV.prefs[d.pk], v = box ? on : typeof old === 'number' ? +e.target.value : e.target.value; if (!await setPref({ [d.pk]: v })) { if (box) e.target.checked = old; else e.target.value = old; } return; }
  if (d.l) { setLocal(d.l, box ? on : typeof LOCAL_DEFAULTS[d.l] === 'number' ? +e.target.value : e.target.value); if (d.l === 'bg' && $('#bgRow')) $('#bgRow').hidden = L.bg !== 'own'; if (d.l === 'engine' && $('#engRow')) $('#engRow').hidden = L.engine !== 'own'; return; }
  if (d.ext) { try { await invoke('ext_enable', { id: d.ext, on }); loadExtensions(); } catch (err) { e.target.checked = !on; toast(String(err), true); } return; }
  if (d.t === 'history') { toggleState.history = on; if (REAL) invoke('history_enabled', { set: on }).catch(err => toast(String(err), true)); }
});
$('#setContent').addEventListener('click', e => {
  const go_ = e.target.closest('[data-go]'); if (go_) { go({ view: 'settings', page: go_.dataset.go }); return; }
  if (e.target.closest('[data-store]')) return openStore();
  const dli = e.target.closest('.data-list li[data-url]'); if (dli && !e.target.closest('button')) { navigate(dli.dataset.url); return; }
  if (e.target.closest('#clearOpen')) return openClear();
  const acc = e.target.closest('[data-acc]'); if (acc) { setLocal('accent', acc.dataset.acc); $$('.swatches button').forEach(x => x.classList.toggle('on', x === acc)); return; }
  const r = e.target.closest('[data-r]'); if (r) pickStart(r);
});
$('#setContent').addEventListener('keydown', e => { const r = e.target.closest('[data-r]'); if (r && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); pickStart(r); } });
function pickStart(r) { startMode = r.dataset.r; localStorage.setItem('crust.start', startMode); $$('.radio').forEach(x => { x.classList.toggle('on', x === r); x.setAttribute('aria-checked', x === r); }); $('#startUrlRow').hidden = startMode !== 'url'; }
if (REAL) invoke('prefs_get').then(v => { PV = v; rerenderSettings(); showRestart(); }).catch(e => console.warn(e));

/* ---------- Privates Fenster (Tor) ---------- */
let torT = null, torP = 0;
const TOR_STEPS = ['Loading networkstatus consensus', 'Loading authority certificates', 'Bootstrapping relay descriptors', 'Establishing a Tor circuit', 'Connected to the Tor network'];
function startTor() {
  const tor = torKind === 'tor';
  $('#privTitle').textContent = tor ? 'Tor-Fenster' : 'Privates Fenster';
  $('#privInput').placeholder = 'Das Internet privat durchsuchen';
  const box = $('#torStatus'); clearInterval(torT);
  if (active && active.torDone) { box.classList.add('done'); return; }
  if (!tor) { box.style.display = 'none'; return; }
  box.style.display = ''; box.classList.remove('done'); torP = 0;
  torT = setInterval(() => {
    torP = Math.min(100, torP + 2 + Math.random() * 5 | 0);
    $('#torTitle').textContent = 'Tor-Dienst wird initialisiert ' + torP + '%';
    $('#torSub').textContent = TOR_STEPS[Math.min(4, Math.floor(torP / 25))];
    $('#torBar').style.width = torP + '%';
    if (torP >= 100) { clearInterval(torT); if (active) active.torDone = true; $('#torTitle').textContent = 'Mit Tor verbunden'; setTimeout(() => box.classList.add('done'), 900); }
  }, 140);
}
$('#privForm').addEventListener('submit', e => { e.preventDefault(); navigate($('#privInput').value); });
$('#privClose').onclick = () => closeTab(active);
$('#btnTorPill').onclick = () => toast('Tor-Status');


/* ---------- Einstellungen der Oberflaeche (nur hier gebraucht, gelten sofort) ---------- */
const PREF_KEY = 'crust.prefs.v1';
const LOCAL_DEFAULTS = { engine: 'ddg', engineUrl: '', suggest: true, home: false, bar: 'never', fullUrl: false, count: true, accent: 'crust', calm: false, zoom: 100, sleep: 3, maxLive: 3, bg: 'crust', ntTiles: true, ntStats: true, startUrls: '', dlPopup: true };
const L = { ...LOCAL_DEFAULTS };
try { const s = JSON.parse(localStorage.getItem(PREF_KEY)) || {}; for (const k in LOCAL_DEFAULTS) if (typeof s[k] === typeof LOCAL_DEFAULTS[k]) L[k] = s[k]; } catch {}
const ENGINES = { ddg: ['DuckDuckGo', 'https://duckduckgo.com/?q=%s'], brave: ['Brave Search', 'https://search.brave.com/search?q=%s'], google: ['Google', 'https://www.google.com/search?q=%s'], startpage: ['Startpage', 'https://www.startpage.com/sp/search?query=%s'], ecosia: ['Ecosia', 'https://www.ecosia.org/search?q=%s'], qwant: ['Qwant', 'https://www.qwant.com/?q=%s'], bing: ['Bing', 'https://www.bing.com/search?q=%s'] };
const searchUrl = q => ((L.engine === 'own' && L.engineUrl) || (ENGINES[L.engine] || ENGINES.ddg)[1]).replace('%s', () => encodeURIComponent(q));
// Name, Grundfarbe, helle Variante, Bezeichnung
const ACCENTS = [['crust', '#6b5ce7', '#8f86ff', 'Violett'], ['blue', '#2f6fdb', '#6ea3ff', 'Blau'], ['teal', '#0f8a80', '#4fc7bc', 'Türkis'], ['green', '#2f8f4e', '#6bcb8a', 'Grün'], ['orange', '#d2571f', '#ff8a57', 'Orange'], ['pink', '#c23a78', '#f57fb1', 'Pink']];
function setLocal(k, v) { L[k] = v; try { localStorage.setItem(PREF_KEY, JSON.stringify(L)); } catch {} applyLocal(k); }
function applyLocal(k) {
  const r = document.documentElement.style, a = ACCENTS.find(x => x[0] === L.accent);
  if (a && a[0] !== 'crust') { r.setProperty('--accent', a[1]); r.setProperty('--accent-b', a[1]); r.setProperty('--accent-l', a[2]); } else ['--accent', '--accent-b', '--accent-l'].forEach(p => r.removeProperty(p));
  body.classList.toggle('calm', L.calm); body.classList.toggle('no-tiles', !L.ntTiles); body.classList.toggle('no-stats', !L.ntStats);
  let own = null; try { own = L.bg === 'own' && localStorage.getItem('crust.bg'); } catch {}
  body.dataset.bg = L.bg === 'own' ? (own ? 'own' : 'crust') : L.bg; $('#bg').style.backgroundImage = own ? `url("${own}")` : '';
  $('#btnHome').hidden = !L.home; shieldsGlobal.count = L.count;
  if (k === 'zoom') tabs.forEach(t => { const s = t.hist[t === active ? hi : t.hi]; if (s.view === 'site') applyZoom(t, s.host); });
  if (k === 'fullUrl' || k === 'count') { const s = hist[hi]; updateShield(s, s.view); }
  drawMarksBar();
}
/* Eigenes Hintergrundbild: verkleinert speichern, damit der Start schnell bleibt */
async function ownBackground(file) {
  try {
    const img = await createImageBitmap(file), s = Math.min(1, 1920 / img.width, 1200 / img.height), c = document.createElement('canvas');
    c.width = Math.round(img.width * s); c.height = Math.round(img.height * s); c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
    localStorage.setItem('crust.bg', c.toDataURL('image/jpeg', .82)); setLocal('bg', 'own'); toast('Hintergrund gespeichert', true, 2000);
  } catch { toast('Dieses Bild lässt sich nicht verwenden.', true, 4000); }
}
/* Lesezeichenleiste */
function drawMarksBar() {
  const bar = $('#marksBar'), v = body.dataset.view, on = L.bar === 'always' || (L.bar === 'newtab' && v === 'newtab');
  if (bar.hidden === !on && bar.dataset.n === String(markSeq)) return;
  bar.hidden = !on; body.classList.toggle('bar', on); if (!on) return;
  bar.dataset.n = markSeq;
  bar.innerHTML = markList.length ? markList.slice(0, 40).map((b, i) => `<button data-m="${i}" title="${escHtml(b.title)}\n${escHtml(b.url)}"><i class="tfav">${escHtml((tileHost(b.url) || '?')[0].toUpperCase())}</i><span>${escHtml(b.title || tileHost(b.url))}</span></button>`).join('') : '<small>Speichere Seiten mit Strg+D, dann stehen sie hier.</small>';
  $$('button', bar).slice(0, 25).forEach(b => { const h = tileHost(markList[+b.dataset.m].url); if (h) getIcon(h).then(d => { if (!d || !b.isConnected) return; const img = new Image(); img.alt = ''; img.onload = () => { $('.tfav', b).classList.add('has'); $('.tfav', b).appendChild(img); }; img.src = d; }); });
}
let markSeq = 0;
$('#marksBar').addEventListener('mousedown', e => { if (e.button === 1) e.preventDefault(); });
$('#marksBar').addEventListener('click', e => { const b = e.target.closest('[data-m]'); if (b) { const m = markList[+b.dataset.m]; if (e.ctrlKey) openLink(active.id, m.url, true); else navigate(m.url); } });
$('#marksBar').addEventListener('auxclick', e => { const b = e.target.closest('[data-m]'); if (b && e.button === 1) openLink(active.id, markList[+b.dataset.m].url, true); });
$('#btnHome').onclick = () => go(homeState());

/* Gespeicherte Passwoerter: Schluessel in der Adresszeile, wenn es fuer die Seite eines gibt */
let logins = [];
async function loadLogins() { try { logins = REAL ? await invoke('passwords_list') || [] : []; } catch (e) { console.warn(e); } updateKey(); }
const loginsHere = () => { const s = hist[hi]; return REAL && s.view === 'site' && s.url && !privateMode ? logins.filter(l => tileHost(l.origin) === s.host) : []; };
function updateKey() { $('#btnKey').hidden = !loginsHere().length; }
$('#btnKey').onclick = e => {
  e.preventDefault(); const l = loginsHere(); if (l.length === 1) return fillLogin(l[0].index);
  const p = $('#pKey'), r = $('#btnKey').getBoundingClientRect(), was = p.classList.contains('open'); closePopups(); if (was) return;
  p.innerHTML = l.map(x => `<button class="m-item" data-k="${x.index}">${ic('key')}<span>${escHtml(x.user || 'Ohne Benutzername')}</span></button>`).join('');
  p.style.right = Math.max(10, innerWidth - r.right - 20) + 'px'; p.classList.add('open'); syncContent();
};
$('#pKey').addEventListener('click', e => { const b = e.target.closest('[data-k]'); if (b) { closePopups(); fillLogin(+b.dataset.k); } });
const fillLogin = index => invoke('password_fill', { tab: active.id, index }).catch(e => toast(String(e), true, 4000));

/* ---------- Tabs ---------- */
let tabs = [], active = null, tabSeq = 0, enterId = 0;
function newTab(opts = {}) {
  const t = { id: ++tabSeq, hist: [{ view: opts.private ? 'private' : 'newtab' }], hi: 0, private: !!opts.private, torKind: opts.torKind || 'tor', torDone: false };
  const at = tabs.indexOf(active);
  tabs.splice(at < 0 ? tabs.length : at + 1, 0, t); enterId = t.id; switchTab(t);
}
/* Link in neuem Tab, direkt neben dem Ursprung; im Hintergrund laedt er schon, ohne den Tab zu wechseln */
function openLink(from, url, background) {
  let host; try { host = new URL(url).hostname.replace(/^www\./, ''); } catch { return; }
  const t = { ...takeSpare(), hist: [{ view: 'site', host, url }], hi: 0, private: false, torKind: 'tor', torDone: false, lastActive: Date.now() };
  let at = tabs.findIndex(x => x.id === from); while (at >= 0 && tabs[at + 1] && tabs[at + 1].from === from) at++;
  t.from = from; tabs.splice(at < 0 ? tabs.length : at + 1, 0, t); enterId = t.id;
  if (background) { ensureLive(t, t.hist[0]); syncContent(); renderTabs(); } else switchTab(t);
}
/* Vollbild: F11 oder ein Video auf der Seite */
let fsPage = null;
function setFullscreen(on) {
  if (!REAL || on === body.classList.contains('fs')) return;
  closePopups(); body.classList.toggle('fs', on); if (!on) fsPage = null;
  enqueue(() => invoke('win_fullscreen', { on })); syncLayout();
}
function switchTab(t) {
  if (fsPage != null && fsPage !== t.id) setFullscreen(false);
  if (active) { active.hi = hi; if (active !== t) dropPrepared(active); }
  if (active) active.lastActive = Date.now();
  active = t; t.lastActive = Date.now(); hist = t.hist; hi = t.hi; privateMode = t.private; torKind = t.torKind;
  clearInterval(torT); closePopups(); render(hist[hi]);
}
/* Sitzung: offene Tabs merken (nie private), geschlossene wieder oeffnen */
const SESSION_KEY = 'crust.session.v1', MAX_RESTORE = 200;
const closedTabs = [];                       // zuletzt geschlossen, neueste zuerst
let sessionTimer, sessionReady = false;
const cleanEntry = s => s && s.view === 'site' && typeof s.host === 'string' && /^https?:\/\//.test(s.url)
  ? { view: 'site', host: s.host, url: s.url, title: typeof s.title === 'string' ? s.title : undefined, pinned: s.pinned === true || undefined } : null;
const tabEntry = t => { const e = t.private ? null : cleanEntry(t.hist[t === active ? hi : t.hi]); if (e && t.pinned) e.pinned = true; return e; };
function saveSession() {
  clearTimeout(sessionTimer); if (!REAL || !sessionReady) return;
  const open = tabs.map(t => ({ t, e: tabEntry(t) })).filter(x => x.e), at = open.findIndex(x => x.t === active);
  try { localStorage.setItem(SESSION_KEY, JSON.stringify({ tabs: open.map(x => x.e), at })); } catch {}
}
const saveSessionSoon = () => { clearTimeout(sessionTimer); sessionTimer = setTimeout(saveSession, 400); };
function rememberClosed(t) {
  const e = tabEntry(t); if (!e) return;
  closedTabs.unshift({ e, at: tabs.indexOf(t) }); closedTabs.length = Math.min(closedTabs.length, 10);
}
const sleepingTab = ({ pinned, ...e }) => ({ pinned, id: ++tabSeq, hist: [{ view: 'newtab' }, e], hi: 1, private: false, torKind: 'tor', torDone: false, lastActive: 0 });
function reopenTab(i = 0) {
  const c = closedTabs.splice(i, 1)[0]; if (!c) return;
  const t = sleepingTab(c.e); tabs.splice(Math.min(Math.max(c.at, 0), tabs.length), 0, t); enterId = t.id; switchTab(t);
}
/* Beim Start: entweder alle Tabs (schlafend, nur der aktive laedt) oder als "zuletzt geschlossen" anbieten */
function restoreSession() {
  let s; try { s = JSON.parse(localStorage.getItem(SESSION_KEY)); } catch {}
  const list = (s && Array.isArray(s.tabs) ? s.tabs : []).map(cleanEntry), good = list.filter(Boolean);
  if (startMode === 'last' && good.length) {
    const want = list[s.at];
    good.slice(0, MAX_RESTORE).forEach(e => { const t = sleepingTab(e); tabs.push(t); if (e === want) active = t; });
    const t = active; active = null; sessionReady = true;
    if (t) switchTab(t); else newTab();
  } else {
    good.slice(0, 10).forEach(e => closedTabs.push({ e, at: 99 })); sessionReady = true;
    const urls = startMode === 'url' ? L.startUrls.split('\n').map(normalizeUrl).filter(Boolean).slice(0, 20) : [];
    urls.forEach(u => tabs.push(sleepingTab({ view: 'site', host: tileHost(u), url: u })));
    if (tabs.length) switchTab(tabs[0]); else newTab();
  }
}
/* Browserdaten loeschen */
const clearDlg = $('#clearDlg'), clearErr = m => { $('#clearErr').textContent = m || ''; $('#clearErr').hidden = !m; };
function openClear() {
  if (!REAL) return; closePopups();
  if (hist[hi].view === 'site' || privateMode) newTab();       // die offene Seite nicht verdraengen
  if (hist[hi].view !== 'settings' || hist[hi].page !== 'privacy') go({ view: 'settings', page: 'privacy' });
  clearErr(''); clearDlg.hidden = false; setTimeout(() => $('#clearRange').focus(), 30);
}
const closeClear = () => { if (!$('#clearGo').disabled) clearDlg.hidden = true; };
$('#clearCancel').onclick = closeClear;
clearDlg.addEventListener('mousedown', e => { if (e.target === clearDlg) closeClear(); });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && !clearDlg.hidden) closeClear(); });
$('#clearForm').addEventListener('submit', async e => {
  e.preventDefault(); const what = $$('#clearForm .chk input:checked').map(x => x.value), btn = $('#clearGo');
  if (!what.length) return clearErr('Wähle mindestens eine Kategorie.');
  btn.disabled = true; btn.textContent = 'Löscht…'; clearErr('');
  try {
    if (what.includes('history')) closedTabs.length = 0;
    saveSession(); const keep = { ...localStorage };
    await invoke('clear_data', { what, minutes: +$('#clearRange').value, uiState: JSON.stringify(keep) });
    if (what.includes('cookies')) { putBack(keep); await invoke('ui_backup', { done: true }); }
    if (what.includes('downloads')) { dlItems = (await invoke('downloads_list')) || []; renderDownloads(); }
    btn.disabled = false; closeClear(); toast('Browserdaten gelöscht', true, 2500);
  } catch (err) { clearErr(String(err)); }
  btn.disabled = false; btn.textContent = 'Daten löschen';
});
function putBack(o) { for (const [k, v] of Object.entries(o)) localStorage.setItem(k, v); }
function closeTab(t) {
  if (t.closing || !tabs.includes(t)) return; t.closing = true;   // zweimal Strg+W waehrend der Animation: nicht den Nachbarn treffen
  const el = $(`.tab[data-id="${t.id}"]`);
  rememberClosed(t);
  const finish = () => {
    const i = tabs.indexOf(t), s = t.hist[t === active ? hi : t.hi]; tabs.splice(i, 1); clearInterval(torT);
    if (PV.prefs.forget && s.view === 'site' && s.url && !tabs.some(x => x.hist[x === active ? hi : x.hi].host === s.host)) enqueue(() => invoke('forget_site', { url: s.url }));
    if (t.live) { t.live = false; enqueue(() => invoke('tab_close', { id: t.id })); } else dropPrepared(t);
    if (!tabs.length) { active = null; newTab(); return; }
    if (t === active) switchTab(tabs[Math.min(i, tabs.length - 1)]); else renderTabs();
  };
  if (el) { el.classList.add('closing'); setTimeout(finish, 160); } else finish();
}
const favOK = new Set();
window.favLoaded = img => { favOK.add(img.getAttribute('src')); img.parentNode.classList.add('has'); };
function tabInfo(t) {
  const s = t.hist[t === active ? hi : t.hi];
  if (s.view === 'site') {
    let icon = '';
    if (!t.private) { try { icon = (s.url ? new URL(s.url).origin : 'https://' + s.host) + '/favicon.ico'; } catch {} }
    return { title: s.title || (s.query ? s.query + ' – Suche' : s.host), fav: s.host[0].toUpperCase(), icon };
  }
  if (s.view === 'settings') return { title: 'Einstellungen', fav: '' };
  if (s.view === 'private') return { title: t.torKind === 'tor' ? 'Neuer Tor-Tab' : 'Neuer privater Tab', fav: '' };
  return { title: t.private ? 'Neuer privater Tab' : 'Neuer Tab', fav: '' };
}
function renderTabs() {
  if (active) active.hi = hi;
  tabs.sort((a, b) => !!b.pinned - !!a.pinned);      // angeheftete immer links
  saveSessionSoon();
  // Vorhandene Tabs nur aktualisieren statt neu zu bauen: sonst flackern Favicons und Titel beim Laden.
  // Titel kommen von fremden Seiten und werden deshalb nur als Text eingesetzt, nie als HTML.
  const box = $('#tabs'), old = new Map([...box.children].map(el => [el.dataset.id, el]));
  tabs.forEach((t, n) => {
    const i = tabInfo(t);
    let el = old.get(String(t.id));
    old.delete(String(t.id));
    if (!el) {
      el = document.createElement('div'); el.dataset.id = t.id; el.className = 'tab';
      el.innerHTML = '<i class="tfav"></i><span class="ttitle"></span><button class="tsnd" aria-label="Ton an oder aus"><svg viewBox="0 0 24 24"><path d="M4 9v6h4l5 4V5L8 9z"/><path class="snd-w" d="M17 9a4 4 0 0 1 0 6"/><path class="mute-x" d="M17 9l5 6M22 9l-5 6"/></svg></button><button class="tclose" aria-label="Tab schließen">✕</button>';
    }
    el.classList.toggle('on', t === active);
    el.classList.toggle('sleep', REAL && !t.live && t !== active && t.hist[t.hi].view === 'site');
    el.classList.toggle('priv', !!t.private); el.classList.toggle('pin', !!t.pinned);
    el.classList.toggle('snd', !!(t.live && t.audio || t.muted)); el.classList.toggle('muted', !!t.muted);
    if (t.id === enterId) el.classList.add('enter');
    if (el.title !== i.title) el.title = el.children[1].textContent = i.title;
    const key = i.fav + '|' + (i.icon || '');
    if (el.dataset.ico !== key) {
      el.dataset.ico = key;
      const ico = el.firstElementChild;
      ico.className = i.fav ? 'tfav' + (favOK.has(i.icon) ? ' has' : '') : 'tfav crab-f';
      ico.textContent = i.fav;
      if (i.icon) {
        const img = new Image();
        img.alt = ''; img.referrerPolicy = 'no-referrer';
        img.onload = () => favLoaded(img); img.onerror = () => img.remove();
        img.src = i.icon; ico.appendChild(img);
      }
    }
    if (box.children[n] !== el) box.insertBefore(el, box.children[n] || null);
  });
  old.forEach(el => el.remove());
  enterId = 0;
}
let drag = null;
$('#tabs').addEventListener('mousedown', e => {
  const el = e.target.closest('.tab'); if (!el) return;
  const t = tabs.find(x => x.id == el.dataset.id); if (!t) return;
  if (e.button === 1 || (e.button === 0 && e.target.closest('.tclose'))) { e.preventDefault(); closeTab(t); }
  else if (e.button === 0 && e.target.closest('.tsnd')) setMuted(t, !t.muted);
  else if (e.button === 0) { if (t !== active) switchTab(t); drag = { t, el, x: e.clientX, off: e.clientX - el.getBoundingClientRect().left, on: false }; }
});
/* Tabs mit der Maus verschieben: ab 5 px, angeheftete nur unter sich */
addEventListener('mousemove', e => {
  if (!drag) return; if (!(e.buttons & 1)) return endDrag();
  if (!drag.on) { if (Math.abs(e.clientX - drag.x) < 5) return; drag.on = true; drag.el.classList.remove('enter'); drag.el.classList.add('drag'); }
  const box = $('#tabs'), left = e.clientX - drag.off - box.getBoundingClientRect().left, w = drag.el.offsetWidth, mid = left + w / 2;
  const from = tabs.indexOf(drag.t); let to = from;
  while (to > 0 && !!tabs[to - 1].pinned === !!drag.t.pinned && mid < box.children[to - 1].offsetLeft - box.offsetLeft + w / 2) to--;
  if (to === from) while (to < tabs.length - 1 && !!tabs[to + 1].pinned === !!drag.t.pinned && mid > box.children[to + 1].offsetLeft - box.offsetLeft + w / 2) to++;
  if (to !== from) { tabs.splice(from, 1); tabs.splice(to, 0, drag.t); renderTabs(); }
  drag.el.style.transform = `translateX(${left - (drag.el.offsetLeft - box.offsetLeft)}px)`;
});
function endDrag() { if (drag) { drag.el.classList.remove('drag'); drag.el.style.transform = ''; drag = null; } }
addEventListener('mouseup', endDrag); addEventListener('blur', endDrag);

function setMuted(t, on) { t.muted = on; if (t.live) enqueue(() => invoke('tab_mute', { id: t.id, on })); renderTabs(); }
function duplicateTab(t) {
  const s = t.hist[t === active ? hi : t.hi];
  if (s.view === 'site' && s.url) openLink(t.id, s.url, false); else newTab(t.private ? { private: true, torKind: t.torKind } : {});
}
let menuTab = null;
$('#tabs').addEventListener('contextmenu', e => {
  e.preventDefault(); const el = e.target.closest('.tab'), t = el && tabs.find(x => x.id == el.dataset.id); if (!t) return;
  closePopups(); menuTab = t; const at = tabs.indexOf(t), site = t.hist[t === active ? hi : t.hi].view === 'site', off = v => v ? 'disabled' : '';
  const others = tabs.some(x => x !== t && !x.pinned), right = tabs.slice(at + 1).some(x => !x.pinned);
  $('#pTab').innerHTML = item('copy', 'Duplizieren', '', 'data-t="dup"') + item('pin', t.pinned ? 'Loslösen' : 'Anheften', '', `data-t="pin" ${off(t.private)}`) +
    item(t.muted ? 'snd' : 'mute', t.muted ? 'Stummschaltung aufheben' : 'Stummschalten', '', `data-t="mute" ${off(!site)}`) + '<hr>' +
    item('x', 'Schließen', 'Strg+W', 'data-t="close"') + item('x', 'Andere Tabs schließen', '', `data-t="others" ${off(!others)}`) + item('x', 'Tabs rechts schließen', '', `data-t="right" ${off(!right)}`);
  $('#pTab').style.left = Math.min(e.clientX, innerWidth - 280) + 'px'; $('#pTab').style.top = '40px'; $('#pTab').classList.add('open'); syncContent();
});
$('#pTab').addEventListener('click', e => {
  const b = e.target.closest('[data-t]'), t = menuTab; if (!b || !tabs.includes(t)) return; closePopups();
  const at = tabs.indexOf(t), a = b.dataset.t;
  if (a === 'dup') duplicateTab(t); else if (a === 'pin') { t.pinned = !t.pinned; renderTabs(); } else if (a === 'mute') setMuted(t, !t.muted); else if (a === 'close') closeTab(t);
  else { const gone = tabs.filter((x, i) => x !== t && !x.pinned && (a === 'others' || i > at)); if (gone.includes(active)) switchTab(t); gone.forEach(closeTab); }
});
$('#btnNewTab').onclick = () => newTab(active && active.private ? { private: true, torKind: active.torKind } : {});
/* Tastenkuerzel: gelten in der Oberflaeche (keydown) und auf Webseiten (Rust meldet sie, siehe keys_win.rs) */
const stepTab = d => { const i = tabs.indexOf(active); switchTab(tabs[(i + d + tabs.length) % tabs.length]); };
const openVia = id => { closePopups(); setTimeout(() => openPopup(id, $(`[data-popup=${id}]`)), 30); };
const focusUrl = () => { closePopups(); const u = $('#urlInput'); u.focus(); u.select(); };
function printPage() { closePopups(); if (REAL && active.live && hist[hi].view === 'site') enqueue(() => invoke('tab_print', { id: active.id })); }
const SHORTCUTS = {
  newtab: () => { newTab(); focusUrl(); }, newwin: () => { newTab(); focusUrl(); }, incog: () => newTab({ private: true, torKind: 'incog' }),
  closetab: () => closeTab(active), nexttab: () => stepTab(1), prevtab: () => stepTab(-1),
  address: focusUrl, history: () => go({ view: 'settings', page: 'verlauf' }), downloads: () => openVia('pDl'),
  reload: () => $('#btnReload').click(), back: () => $('#btnBack').click(), forward: () => $('#btnFwd').click(), print: printPage, bookmark: toggleMark,
  fullscreen: () => setFullscreen(!body.classList.contains('fs')), reopen: () => reopenTab(), cleardata: openClear, find: openFind, findnext: () => stepFind(false), findprev: () => stepFind(true), findclose: closeFind,
  zoomin: () => setZoom(1), zoomout: () => setZoom(-1), zoomreset: () => setZoom(0)
};
function runShortcut(name) {
  const n = /^tab([1-9])$/.exec(name);
  if (n) { const t = n[1] === '9' ? tabs[tabs.length - 1] : tabs[n[1] - 1]; if (t && t !== active) switchTab(t); }
  else if (SHORTCUTS[name]) SHORTCUTS[name]();
}
const CTRL_KEYS = { t: 'newtab', w: 'closetab', l: 'address', h: 'history', j: 'downloads', n: 'newwin', r: 'reload', p: 'print', d: 'bookmark', f: 'find', g: 'findnext', '+': 'zoomin', '-': 'zoomout', 0: 'zoomreset', Tab: 'nexttab' };
const CTRL_SHIFT_KEYS = { n: 'incog', t: 'reopen', Delete: 'cleardata', g: 'findprev', '+': 'zoomin', Tab: 'prevtab' };
function shortcutOf(e) {
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  if (e.altKey) return e.ctrlKey || e.shiftKey ? null : { ArrowLeft: 'back', ArrowRight: 'forward' }[k];
  if (!e.ctrlKey) return k === 'F5' ? 'reload' : k === 'F11' ? 'fullscreen' : k === 'F3' ? (e.shiftKey ? 'findprev' : 'findnext') : null;
  if (e.shiftKey) return CTRL_SHIFT_KEYS[k];
  return /^[1-9]$/.test(k) ? 'tab' + k : CTRL_KEYS[k];
}
document.addEventListener('keydown', e => {
  const name = shortcutOf(e); if (!name) return;
  e.preventDefault(); if (e.repeat && !/^(next|prev)tab$|^zoom(in|out)$|^find(next|prev)$/.test(name)) return;
  runShortcut(name);
});

/* Fenster-Steuerung (nur in Tauri) */
if (REAL) {
  $('#winctl').hidden = false; body.classList.add('tauri');
  $('#wMin').onclick = () => TAURI.win('minimize'); $('#wMax').onclick = () => TAURI.win('toggle_maximize'); $('#wClose').onclick = () => { saveSession(); TAURI.win('close'); };
}

/* ---------- Echte Seiten: Content-Webviews ---------- */
let lastShown;                       // zuletzt angezeigte Webview-ID (undefined = unbekannt)
let layoutQueued = false;
function stageRect() { const r = $('#stage').getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; }
function syncLayout() {
  if (!REAL || layoutQueued) return; layoutQueued = true;
  requestAnimationFrame(() => { layoutQueued = false; const r = stageRect(); enqueue(() => invoke('tab_layout', r)); lastHoles = ''; syncContent(); });
}
/* Ist absehbar, dass gleich eine Seite geladen wird (Tippen, Zeigen auf einen Favoriten oder schlafenden Tab,
   Klick auf einen Link in neuem Tab), schon eine leere Webview anlegen: ihr Start ist der langsamste Teil. */
function prepareTab() { prepare(active); }
function prepare(t) {
  if (!REAL || !t || t.private || t.live || t.prepared || t.closing || t.hist[t === active ? hi : t.hi].view !== (t === active ? 'newtab' : 'site')) return;
  t.prepared = true; enqueue(() => invoke('tab_prepare', { id: t.id }));
}
let spare = null, spareTimer, intentTimer;   // spare: Webview fuer den naechsten Link in neuem Tab
function prepareSpare() {
  if (!REAL) return; clearTimeout(spareTimer); spareTimer = setTimeout(() => { dropPrepared(spare); spare = null; }, 3000);
  if (!spare) { spare = { id: ++tabSeq, prepared: true }; const { id } = spare; enqueue(() => invoke('tab_prepare', { id })); }
}
function takeSpare() { const s = spare; spare = null; clearTimeout(spareTimer); return s ? { id: s.id, prepared: true } : { id: ++tabSeq }; }
document.addEventListener('pointerover', e => {
  const el = e.target.closest('.tile[data-i], #marksBar [data-m], .tab'); clearTimeout(intentTimer); if (!el) return;
  intentTimer = setTimeout(() => {                      // nur wer verweilt, will wohl klicken
    const t = el.classList.contains('tab') ? tabs.find(x => x.id == el.dataset.id) : active; if (!t || t.prepared) return;
    prepare(t); if (t.prepared) setTimeout(() => { if (t !== active || !$('#searchInput').value && document.activeElement !== $('#urlInput')) dropPrepared(t); }, 10000);
  }, 50);
});
$('#marksBar').addEventListener('pointerdown', e => { if ((e.button === 1 || e.ctrlKey) && e.target.closest('[data-m]')) prepareSpare(); });
function dropPrepared(t) { if (t && t.prepared && !t.live) { t.prepared = false; enqueue(() => invoke('tab_close', { id: t.id })); } }
['#searchInput', '#urlInput'].forEach(s => $(s).addEventListener('input', prepareTab));
function ensureLive(t, st) {
  if (!t.live) {
    t.prepared = false;
    t.live = true; t.liveUrl = st.url; t.navAt = Date.now(); lastShown = undefined; setLoading(t, true);
    const r = stageRect(); enqueue(() => invoke('tab_open', { id: t.id, url: st.url, ...r }));
    t.zoom = 100; applyZoom(t, st.host); t.audio = false;
    if (t.muted) enqueue(() => invoke('tab_mute', { id: t.id, on: true }));
  } else if (t.liveUrl !== st.url) {
    t.liveUrl = st.url; t.navAt = Date.now(); setLoading(t, true);
    applyZoom(t, st.host); enqueue(() => invoke('tab_navigate', { id: t.id, url: st.url }));
  }
}
function setLoading(t, v) { t.loading = v; if (t === active) body.classList.toggle('loading', v); }
function syncContent() {
  if (REAL && active) body.classList.toggle('loading', !!active.loading && hist[hi].view === 'site');
  if (!REAL || !active) return;
  const st = hist[hi], onSite = st.view === 'site' && !active.private;
  if (onSite) ensureLive(active, st);
  else if (active.live) { active.live = false; active.liveUrl = null; enqueue(() => invoke('tab_close', { id: active.id })); lastShown = undefined; }
  if (!onSite && st.view !== 'newtab') dropPrepared(active);
  const want = onSite ? active.id : null;
  if (findTab != null && (want !== findTab || findUrl !== st.url)) return closeFind();   // andere Seite: Suche beenden
  if (want !== lastShown) { lastShown = want; enqueue(() => invoke('tab_show', { id: want })); }
  syncHoles(onSite);
}
/* Popups gehoeren zur Oberflaeche, die Seite liegt darueber: statt die Seite auszublenden, wird dort,
   wo ein Popup steht, ein Loch in die Seiten-Webview gestanzt (Rust: tab_holes). */
let lastHoles = '[]';
function popupHoles() {
  return $$('.popup.open, .findbar:not([hidden])').map(p => {
    let x = 0, y = 0, e = p; while (e) { x += e.offsetLeft; y += e.offsetTop; e = e.offsetParent; }   // ignoriert die Einblend-Animation
    return { x, y, w: p.offsetWidth, h: p.offsetHeight, r: parseFloat(getComputedStyle(p).borderTopLeftRadius) || 0 };
  });
}
function syncHoles(onSite = true) {
  if (!REAL) return;
  const key = JSON.stringify(onSite ? popupHoles() : []);
  if (key !== lastHoles) { lastHoles = key; enqueue(() => invoke('tab_holes', { holes: JSON.parse(key) })); }
  clearTimeout(syncHoles.t); syncHoles.t = setTimeout(() => { if (key !== '[]') syncHoles(onSite); }, 350);   // nach der Animation und bei Groessenaenderungen nachmessen
}
/* Ereignisse aus den Seiten: URL- und Titelaenderungen */
function onTabEvent(p) {
  const t = tabs.find(x => x.id === p.id); if (!t) return;
  const isA = t === active, idx = isA ? hi : t.hi, s = t.hist[idx];
  if (!s || s.view !== 'site') return;
  if (p.loading === true || p.loading === false) setLoading(t, p.loading);
  if (p.title != null) { s.title = p.title; if (isA) document.title = p.title + ' – Crust'; renderTabs(); return; }
  if (!p.url || p.url === s.url) return;
  let u; try { u = new URL(p.url); } catch { return; }
  if (!/^https?:$/.test(u.protocol)) return;
  const host = u.hostname.replace(/^www\./, '');
  t.liveUrl = p.url; applyZoom(t, host);
  if (p.same) {                              // nur die Adresse aenderte sich (Unterseite, Anker): Titel gilt weiter
    const quick = Date.now() - (t.sameAt || 0) < 1000; t.sameAt = Date.now();
    if (quick || Date.now() - (t.navAt || 0) < 2500) { s.url = p.url; s.host = host; }
    else { t.hist.splice(idx + 1); t.hist.push({ view: 'site', host, url: p.url, title: s.title }); if (isA) hi++; else t.hi++; }
    if (isA) render(hist[hi], true); else renderTabs();
    return;
  }
  if (Date.now() - (t.navAt || 0) < 2500) { s.url = p.url; s.host = host; s.title = undefined; }   // Weiterleitung: Eintrag ersetzen
  else { t.hist.splice(idx + 1); t.hist.push({ view: 'site', host, url: p.url }); if (isA) hi++; else t.hi++; }
  if (isA) render(hist[hi], true); else renderTabs();
}
if (REAL) {
  TAURI.event.listen('tab-event', e => onTabEvent(e.payload));
  TAURI.event.listen('tab-url', e => onTabEvent({ id: e.payload[0], url: e.payload[1], same: true }));
  TAURI.event.listen('tab-audio', e => { const t = tabs.find(x => x.id === e.payload[0]); if (t) { t.audio = e.payload[1]; renderTabs(); } });
  TAURI.event.listen('open-tab', e => openLink(...e.payload));
  TAURI.event.listen('popup-blocked', () => toast('Pop-up blockiert', true, 2500));
  TAURI.event.listen('page-fullscreen', e => {
    const [id, on] = e.payload;
    if (on && active.id === id && !body.classList.contains('fs')) { setFullscreen(true); fsPage = id; }
    else if (!on && fsPage === id) setFullscreen(false);
  });
  TAURI.event.listen('find-state', e => onFindState(e.payload));
  TAURI.event.listen('shield-event', e => onShieldEvent(e.payload));
  TAURI.event.listen('page-click', e => { if (e.payload) prepareSpare(); closePopups(); });
  TAURI.event.listen('shortcut', e => runShortcut(e.payload));
  TAURI.event.listen('ext-ask', e => { const [tab, what, id] = e.payload; if (what === 'remove') extRemove(id, '', tab); else extInstall(id, tab).catch(err => toast(String(err), true, 6000)); });
  TAURI.event.listen('open-url', e => openLink(active ? active.id : null, e.payload, false));   // Link aus einem anderen Programm
  TAURI.event.listen('download-progress', e => onDownloadProgress(e.payload));
  TAURI.event.listen('download-event', e => onDownload(e.payload));
  TAURI.event.listen('shield-ready', () => { if ($('#pShield').classList.contains('open')) fillShield(); });
  invoke('history_enabled', { set: null }).then(v => { toggleState.history = v; rerenderSettings(); }).catch(() => {});
  invoke('shields_global', { patch: {} }).then(i => { shieldsCfg = i.global; rerenderSettings(); }).catch(() => {});
  loadLogins();
  addEventListener('resize', syncLayout);
  new ResizeObserver(syncLayout).observe($('#stage'));
  /* Speicher sparen: Hintergrund-Tabs schlafen legen */
  setInterval(() => {
    const live = tabs.filter(t => t.live && t !== active && !(t.audio && !t.muted) && !dlItems.some(d => d.state === 'running' && d.tab === t.id)).sort((a, b) => a.lastActive - b.lastActive);
    live.forEach((t, i) => {
      if ((L.sleep && Date.now() - (t.lastActive || 0) > L.sleep * 60000) || (L.maxLive && live.length - i > L.maxLive)) {
        t.live = false; t.liveUrl = null; enqueue(() => invoke('tab_close', { id: t.id }));
      }
    });
    renderTabs();
  }, 30000);
}

// Absturz mitten im Loeschen: Favoriten und Sitzung aus der Sicherung holen
if (REAL && !localStorage.length) invoke('ui_backup', { done: false }).then(async b => {
  if (!b) return; sessionReady = false; clearTimeout(sessionTimer); putBack(JSON.parse(b)); await invoke('ui_backup', { done: true }); location.reload();
}).catch(e => console.warn(e));
if (REAL) {
  restoreSession(); addEventListener('pagehide', saveSession); loadMarks();
  invoke('start_url').then(u => { if (u) openLink(active.id, u, false); }).catch(() => {});
} else newTab();
applyLocal();
