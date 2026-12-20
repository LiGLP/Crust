const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const body = document.body;

/* ---------- Tauri-Bruecke (echte Seiten) ---------- */
const TAURI = window.__TAURI__;
const REAL = !!TAURI;                       // true = in der Tauri-App, false = reine Browser-Vorschau
if (REAL) body.classList.add('real');
const invoke = REAL ? TAURI.core.invoke : async () => {};
let cmdQueue = Promise.resolve();            // alle Webview-Befehle laufen nacheinander
const enqueue = fn => (cmdQueue = cmdQueue.then(fn).catch(err => { console.warn('tauri:', err); toast('Fehler: ' + (err && err.message || err), true); }));
const SLEEP_MS = 3 * 60 * 1000;              // Hintergrund-Tabs nach 3 Min. schlafen legen (Speicher freigeben)
const MAX_LIVE_BG = 3;                       // maximal so viele Hintergrund-Tabs gleichzeitig geladen

/* ---------- Icons ---------- */
const P = {
  plus: 'M5 5h14v14H5zM12 8v8M8 12h8', win: 'M4 6h16v12H4zM4 10h16',
  incog: 'M3 11h18M6 11l1.500-6h9L18 11M8 18a2.500 2.500 0 1 0 0-.01M16 18a2.500 2.500 0 1 0 0-.01M10.500 17h3',
  tor: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM12 11a1 1 0 1 0 0 2 1 1 0 0 0 0-2z',
  spark: 'M12 3l2 6 6 2-6 2-2 6-2-6-6-2 6-2z', wallet: 'M4 7h15a1 1 0 0 1 1 1v10H5a1 1 0 0 1-1-1zM4 7l12-3v3M16 13h2',
  shield: 'M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z', side: 'M4 5h16v14H4zM14 5v14',
  key: 'M8 14a4 4 0 1 1 3.500-6H21v3h-2v2h-3v-2h-4.500A4 4 0 0 1 8 14z', hist: 'M4 12a8 8 0 1 0 2.500-5.800M4 4v4h4M12 8v4l3 2',
  book: 'M6 4h12v16l-6-4-6 4z', dl: 'M12 4v11M7 11l5 5 5-5M5 20h14', puzzle: 'M9 4h4v3a2 2 0 1 0 0 4h-4zM13 11h4v4h-3a2 2 0 1 0-4 0H6v-4h3',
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
function toast(msg, raw) {
  const t = $('#toast'); t.textContent = raw ? msg : msg + ' – folgt bald'; t.classList.add('show');
  clearTimeout(toastT); toastT = setTimeout(() => t.classList.remove('show'), raw ? 9000 : 1800);
}
document.addEventListener('click', e => { const t = e.target.closest('[data-toast]'); if (t) { closePopups(); toast(t.dataset.toast); } });

/* ---------- Navigation / Verlauf ---------- */
let hist = [{ view: 'newtab' }]; let hi = 0;
let privateMode = false, torKind = 'tor';
const shields = {};          // host -> an/aus
let shieldsGlobal = { count: true };

function hostOf(v) {
  v = v.trim();
  if (/^([\w-]+\.)+[a-z]{2,}(\/.*)?$/i.test(v) || /^https?:\/\//i.test(v))
    return v.replace(/^https?:\/\//i, '').replace(/^www\./i, '').split('/')[0].toLowerCase();
  return null;
}
function blockedFor(host) { if (REAL) { const sh = active && active.shield; return sh && sh.host === host ? sh.total : 0; } let h = 0; for (const c of host) h = (h * 31 + c.charCodeAt(0)) >>> 0; return 3 + (h % 12); }

function render(state) {
  const prev = body.dataset.view;
  body.dataset.view = state.view;
  body.classList.toggle('private', privateMode);
  const url = $('#urlInput'), chip = $('#urlChip'), ico = $('#urlSearchIco');
  chip.hidden = state.view !== 'settings'; ico.style.display = state.view === 'settings' ? 'none' : '';
  url.value = state.view === 'site' ? (state.url ? state.url.replace(/^https?:\/\//, '').replace(/\/$/, '') : state.host) : state.view === 'settings' ? 'crust://settings' + (state.page && state.page !== 'start' ? '/' + (state.page === 'schutz' ? 'shields' : state.page) : '') : '';
  $('#btnTorPill').hidden = !privateMode;
  $('#btnBack').disabled = hi === 0; $('#btnFwd').disabled = hi >= hist.length - 1;
  document.title = state.view === 'site' ? (state.title || state.host) + ' – Crust' : state.view === 'settings' ? 'Einstellungen – Crust' : privateMode ? 'Neuer privater Tab' : 'Neuer Tab – Crust';
  updateShield(state, prev);
  if (state.view === 'settings') renderSettings(state.page || 'start');
  if (state.view === 'site') {
    $('#siteHost').textContent = state.host; $('#siteFav').textContent = state.host[0].toUpperCase();
    $('#siteBlocked').textContent = blockedFor(state.host);
    if (REAL) $('#siteSub').textContent = 'Seite wird geladen…'; else $('#siteSub').textContent = state.query ? `Suchergebnisse für „${state.query}“ · simulierte Webseite` : 'Simulierte Webseite · hier würde der Inhalt stehen';
  }
  if (state.view === 'private') startTor();
  if (state.view === 'newtab') { resetSearch(); }
  renderTabs();
  syncContent();
}
function go(state) { hist.splice(hi + 1); hist.push(state); hi++; render(state); closePopups(); }
$('#btnBack').onclick = () => { if (hi > 0) render(hist[--hi]); };
$('#btnFwd').onclick = () => { if (hi < hist.length - 1) render(hist[++hi]); };
$('#btnReload').onclick = () => { if (REAL && hist[hi].view === 'site' && active.live) enqueue(() => invoke('tab_reload', { id: active.id })); else render(hist[hi]); };
const homeState = () => ({ view: privateMode ? 'private' : 'newtab' });

function navigate(value) {
  const v = value.trim(); if (!v) return;
  const host = hostOf(v);
  if (REAL) {
    if (active && active.private) { toast('Privates Surfen'); return; }   // ohne Backend nicht sicher moeglich
    const url = host ? (/^https?:\/\//i.test(v) ? v : 'https://' + v) : 'https://duckduckgo.com/?q=' + encodeURIComponent(v);
    let u; try { u = new URL(url); } catch { toast('Ungültige Adresse'); return; }
    go({ view: 'site', host: u.hostname.replace(/^www\./, ''), url, query: host ? undefined : v });
    return;
  }
  if (host) go({ view: 'site', host });
  else go({ view: 'site', host: 'suche.crust', query: v });
}
$('#urlForm').addEventListener('submit', e => { e.preventDefault(); if ($('#urlInput').value.startsWith('crust://')) return; navigate($('#urlInput').value); });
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

/* ---------- Popups ---------- */
function closePopups() { $$('.popup.open').forEach(p => p.classList.remove('open')); $('#pSub').classList.remove('open'); syncContent(); }
function openPopup(id, anchor) {
  const was = $('#' + id).classList.contains('open'); closePopups(); if (was) return;
  const p = $('#' + id);
  if (id === 'pShield') fillShield();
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
  ${item('trash', 'Browserdaten löschen…', 'Strg+Umschalttaste+Entf', 'data-toast="Browserdaten löschen"')}
  <hr>
  <div class="zoom">${ic('zoom')}<span>Zoomen</span><button class="zb" data-z="-">−</button><span class="val" id="zVal">100 %</span><button class="zb" data-z="+">+</button><button class="zb full" data-toast="Vollbild">${ic('full')}</button></div>
  <hr>
  ${item('print', 'Drucken…', 'Strg+P', 'data-toast="Drucken"')}
  ${item('find', 'Suchen und bearbeiten', '', 'data-toast="Suchen"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('save', 'Speichern und teilen', '', 'data-toast="Speichern"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('tools', 'Weitere Tools', '', 'data-toast="Weitere Tools"').replace('</button>', ic('chev', 'arr') + '</button>')}
  <hr>
  ${item('help', 'Hilfe', '', 'data-toast="Hilfe"').replace('</button>', ic('chev', 'arr') + '</button>')}
  ${item('gear', 'Einstellungen', '', 'data-act="settings"')}
  ${item('x', 'Beenden', '', 'data-toast="Beenden"')}`;

const SUB = {
  autofill: subItem('key', 'Passwortmanager') + subItem('mail', 'E-Mail-Aliase') + subItem('card', 'Zahlungen') + subItem('loc', 'Kontaktdaten'),
  verlauf: subItem('hist', 'Verlaufsseite öffnen', 'Strg+H') + '<hr><h5>Zuletzt geöffnete Tabs</h5>' +
    ['Rust-Browser Namensideen – Gemini|b', 'crust – Crust Search|o', 'Abstrakter dunkler Hintergrund mit fließenden weißen Linien – Unsplash|g', 'humvee – Crust Search|o', 'm4a1 – Crust Search|o', 'glock 17 – Crust Search|o']
      .map(s => { const [t, c] = s.split('|'); return `<button class="m-item"><i class="fav ${c}"></i><span>${t}</span></button>`; }).join('') +
    '<hr><h5>Meine Geräte</h5><div class="dim">' + ic('win') + 'Keine Tabs von anderen Geräten</div>',
  marks: subItem('book', 'Alle Lesezeichen anzeigen') + subItem('list', 'Leseliste')
};
const sub = $('#pSub');
$$('#pMenu [data-sub]').forEach(b => b.addEventListener('mouseenter', () => {
  const m = $('#pMenu'), mr = m.getBoundingClientRect(), br = b.getBoundingClientRect();
  sub.innerHTML = SUB[b.dataset.sub];
  sub.style.width = b.dataset.sub === 'verlauf' ? '480px' : '280px';
  sub.style.right = (innerWidth - mr.left + 6) + 'px';
  sub.style.top = Math.max(50, Math.min(br.top - 8, innerHeight - 20 - 360)) + 'px';
  sub.classList.add('open'); $$('#pMenu .m-item').forEach(x => x.classList.remove('hot')); b.classList.add('hot');
}));
$$('#pMenu .m-item:not([data-sub])').forEach(b => b.addEventListener('mouseenter', () => { sub.classList.remove('open'); $$('#pMenu .m-item').forEach(x => x.classList.remove('hot')); }));

$('#pMenu').addEventListener('click', e => {
  const b = e.target.closest('[data-act]'); if (!b) return;
  const a = b.dataset.act;
  if (a === 'newtab') { closePopups(); newTab(); }
  else if (a === 'newwin') { closePopups(); newTab(); }
  else if (a === 'incog' || a === 'tor') { closePopups(); newTab({ private: true, torKind: a }); }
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
let zoom = 100;
$('#pMenu').addEventListener('click', e => {
  const z = e.target.closest('[data-z]'); if (!z) return;
  zoom = Math.max(50, Math.min(200, zoom + (z.dataset.z === '+' ? 10 : -10)));
  $('#zVal').textContent = zoom + ' %'; ['siteInner', 'setContent'].forEach(id => $('#' + id).style.zoom = zoom / 100);
});

/* ---------- Neuer Tab: Suche ---------- */
const nt = $('#v-newtab'), sForm = $('#searchForm'), sIn = $('#searchInput');
function resetSearch() { nt.classList.remove('searching'); sIn.value = ''; }
sForm.addEventListener('click', () => sIn.focus());
sIn.addEventListener('focus', () => nt.classList.add('searching'));
sIn.addEventListener('blur', () => setTimeout(() => { if (document.activeElement !== sIn && !sIn.value.trim()) nt.classList.remove('searching'); }, 120));
document.addEventListener('keydown', e => { if (e.key === 'Escape') { closePopups(); sIn.blur(); resetSearch(); } });
nt.addEventListener('mousedown', e => { if (!sForm.contains(e.target)) { sIn.blur(); resetSearch(); } });
sForm.addEventListener('submit', e => { e.preventDefault(); navigate(sIn.value); });

/* Statistik */
$$('[data-count]').forEach(el => {
  const target = parseFloat(el.dataset.count), dec = +el.dataset.dec;
  const fmt = n => n.toLocaleString('de-DE', { minimumFractionDigits: dec, maximumFractionDigits: dec });
  const t0 = performance.now();
  (function tick(t) { const p = Math.min((t - t0) / 1400, 1); el.textContent = fmt(target * (1 - Math.pow(1 - p, 4))); if (p < 1) requestAnimationFrame(tick); })(t0);
});

/* ---------- Einstellungen ---------- */
const NAV = [['start', 'start', 'Start'], ['darstellung', 'paint', 'Darstellung'], ['inhalte', 'content', 'Inhalte'], ['schutz', 'shield', 'Schutz'],
  ['privacy', 'lock', 'Datenschutz und Sicherheit'], ['web3', 'wallet', 'Web3'], ['sync', 'sync', 'Sync'], ['suche', 'find', 'Suchmaschine'], ['erw', 'puzzle', 'Erweiterungen'], '-',
  ['autofill', 'list', 'Autofill und Passwörter'], ['sprachen', 'lang', 'Sprachen'], ['downloads', 'dl', 'Downloads'], ['access', 'access', 'Bedienungshilfen'], ['system', 'gear', 'System'], ['reset', 'reset', 'Einstellungen zurücksetzen']];
$('#setNav').innerHTML = NAV.map(n => n === '-' ? '<hr>' : `<button data-p="${n[0]}">${ic(n[1])}${n[2]}</button>`).join('');
$('#setNav').addEventListener('click', e => { const b = e.target.closest('[data-p]'); if (b) go({ view: 'settings', page: b.dataset.p }); });

const tog = (id, label, desc, on = true) => `<div class="s-row"><div>${label}${desc ? `<small>${desc}</small>` : ''}</div><label class="switch"><input type="checkbox" data-t="${id}" ${on ? 'checked' : ''}><i></i></label></div>`;
const sel = (label, v) => `<div class="s-row"><div>${label}</div><div class="s-select">${v}${ic('chev').replace('<svg class="ic "', '<svg style="width:14px;transform:rotate(90deg)" class="ic"')}</div></div>`;
const gsel = (label, key, opts) => `<div class="s-row"><div>${label}</div><select class="s-native" data-g="${key}">${opts.map(o => `<option value="${o[0]}" ${shieldsCfg[key] === o[0] ? 'selected' : ''}>${o[1]}</option>`).join('')}</select></div>`;
const toggleState = { count: true, js: false, fp: true, cookies: true, forget: false, contact: true, fb: true, tw: true };
let startMode = 'last', ntShows = 'Instrumententafel';
const PAGES = {
  start: () => `
    <div class="s-card"><div class="s-top"><img src="crust.png" alt=""><div><b>Melden Sie sich an oder erstellen Sie ein Crust-Konto</b>Mit einem Crust-Konto können Sie Ihre E-Mail-Aliase erstellen und verwalten. <a href="#" style="color:#9aa0ff">Mehr erfahren</a></div><button class="btn-pri" data-toast="Anmelden">Loslegen</button></div>
      <div class="s-row click" data-toast="Profilname"><div>Profilname und -symbol</div>${ic('chev', 'go')}</div>
      <div class="s-row click" data-toast="Import"><div>Lesezeichen und Einstellungen importieren</div>${ic('chev', 'go')}</div>
      <div class="s-row"><div>Crust ist dein Standardbrowser</div></div>
      <div class="s-row"><div>Crust ist bereits angeheftet.</div></div>
      <div class="s-row" style="display:block;padding-bottom:0"><div>Beim Start</div>
        ${[['new', 'Seite „Neuer Tab“ öffnen'], ['last', 'Zuletzt angesehene Seiten öffnen'], ['custom', 'Bestimmte Seite oder Seiten öffnen']].map(r => `<div class="radio ${startMode === r[0] ? 'on' : ''}" data-r="${r[0]}"><i></i>${r[1]}</div>`).join('')}</div></div>
    <h2>Neuer-Tab-Seite</h2>
    <div class="s-card">${sel('Neue Tab-Seite zeigt', ntShows)}<div class="s-row click" data-toast="Neue Tab-Seite anpassen"><div>Neue Tab-Seite anpassen</div>${ic('ext', 'go')}</div></div>`,
  schutz: () => `
    <h2>Schutz</h2>
    <div class="s-card"><div class="s-desc"><b style="font-size:14px">Werbung und Tracker blockieren</b><p style="margin-top:10px">Dies sind die Standardeinstellungen für den Schutz. Sie gelten für alle Websites, sofern Sie nicht im Schutz-Menü auf einer bestimmten Website Änderungen vornehmen. Wenn Sie die folgenden Einstellungen ändern, hat dies keine Auswirkung auf die Einstellungen die Sie auf bestimmten Websites bereits gemacht haben</p><p>Dadurch werden die meisten Anzeigen auf Websites blockiert.</p></div>
      ${tog('count', 'Zahl der blockierten Elemente auf dem Schutz-Icon anzeigen', '', toggleState.count)}
      ${REAL ? gsel('Tracker &amp; Anzeigenblockierung', 'ads', [[1, 'Standard'], [0, 'Aggressiv'], [2, 'Alle erlauben']]) : sel('Tracker &amp; Anzeigenblockierung', 'Standard')}
      ${tog('js', 'JavaScript blockieren', '', toggleState.js)}
      ${tog('fp', 'Fingerprinting blockieren', '', toggleState.fp)}
      ${REAL ? gsel('Cookies blockieren', 'cookies', [[0, 'Drittanbieter-Cookies blockieren'], [1, 'Alle Cookies blockieren'], [2, 'Alle Cookies erlauben']]) + gsel('HTTPS-Upgrade', 'https', [[1, 'Standard'], [0, 'Strikt'], [2, 'Aus']]) : sel('Cookies blockieren', 'Drittanbieter-Cookies blockieren')}
      ${tog('forget', 'Vergiss mich, wenn ich diese Seite schließe', 'Löscht Cookies und andere Seitendaten, wenn Sie eine Seite schließen', toggleState.forget)}
      ${tog('contact', 'Kontaktinformationen für zukünftige Meldungen von defekten Websites speichern', 'Wenn du Kontaktinformationen angibst, werden diese für zukünftige Meldungen gespeichert.', toggleState.contact)}
      <div class="s-row click" data-toast="Inhaltsfilterung"><div>Inhaltsfilterung<small>Aktivieren Sie benutzerdefinierte Filter, die regionale und sprachspezifische Tracker und Belästigungen blockieren.</small></div>${ic('chev', 'go')}</div></div>
    <h2>Social-Media-Sperrung</h2>
    <div class="s-card">${tog('fb', 'Facebook-Anmeldungen und eingebettete Posts erlauben', '', toggleState.fb)}${tog('tw', 'Eingebettete Tweets von X (ehemals Twitter) erlauben', '', toggleState.tw)}</div>`
};
function renderSettings(page) {
  $$('#setNav button').forEach(b => b.classList.toggle('on', b.dataset.p === page));
  const c = $('#setContent'); c.style.animation = 'none'; void c.offsetWidth; c.style.animation = '';
  c.innerHTML = PAGES[page] ? PAGES[page]() : `<h2>${NAV.find(n => n[0] === page)[2]}</h2><p class="ph">Diese Einstellungen folgen noch.</p>`;
  c.style.zoom = zoom / 100;
}
$('#setContent').addEventListener('change', e => {
  const g = e.target.dataset.g; if (g) { if (REAL) setGlobal({ [g]: +e.target.value }); return; }
  const t = e.target.dataset.t; if (!t) return; toggleState[t] = e.target.checked;
  if (t === 'fp' && REAL) setGlobal({ fingerprint: e.target.checked ? 1 : 2 });
  if (t === 'count') { shieldsGlobal.count = e.target.checked; updateShield(hist[hi], hist[hi].view); }
});
$('#setContent').addEventListener('click', e => {
  const r = e.target.closest('[data-r]'); if (r) { startMode = r.dataset.r; $$('.radio').forEach(x => x.classList.toggle('on', x === r)); }
});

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


/* ---------- Tabs ---------- */
let tabs = [], active = null, tabSeq = 0, enterId = 0;
function newTab(opts = {}) {
  const t = { id: ++tabSeq, hist: [{ view: opts.private ? 'private' : 'newtab' }], hi: 0, private: !!opts.private, torKind: opts.torKind || 'tor', torDone: false };
  const at = tabs.indexOf(active);
  tabs.splice(at < 0 ? tabs.length : at + 1, 0, t); enterId = t.id; switchTab(t);
}
function switchTab(t) {
  if (active) { active.hi = hi; }
  if (active) active.lastActive = Date.now();
  active = t; t.lastActive = Date.now(); hist = t.hist; hi = t.hi; privateMode = t.private; torKind = t.torKind;
  clearInterval(torT); closePopups(); render(hist[hi]);
}
function closeTab(t) {
  const i = tabs.indexOf(t); if (i < 0) return;
  const el = $(`.tab[data-id="${t.id}"]`);
  const finish = () => {
    tabs.splice(i, 1); clearInterval(torT);
    if (t.live) { t.live = false; enqueue(() => invoke('tab_close', { id: t.id })); }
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
  $('#tabs').innerHTML = tabs.map(t => {
    const i = tabInfo(t);
    return `<div class="tab ${t === active ? 'on' : ''} ${REAL && !t.live && t !== active && t.hist[t.hi].view === 'site' ? 'sleep' : ''} ${t.private ? 'priv' : ''} ${t.id === enterId ? 'enter' : ''}" data-id="${t.id}" title="${i.title}">
      ${i.fav ? `<i class="tfav ${favOK.has(i.icon) ? 'has' : ''}">${i.fav}${i.icon ? `<img src="${i.icon}" alt="" referrerpolicy="no-referrer" onload="favLoaded(this)" onerror="this.remove()">` : ''}</i>` : '<i class="tfav crab-f"></i>'}<span class="ttitle">${i.title}</span><button class="tclose" aria-label="Tab schließen">✕</button></div>`;
  }).join('');
  enterId = 0;
}
$('#tabs').addEventListener('mousedown', e => {
  const el = e.target.closest('.tab'); if (!el) return;
  const t = tabs.find(x => x.id == el.dataset.id);
  if (e.target.closest('.tclose') || e.button === 1) { e.preventDefault(); closeTab(t); }
  else if (t !== active) switchTab(t);
});
$('#btnNewTab').onclick = () => newTab(active && active.private ? { private: true, torKind: active.torKind } : {});
document.addEventListener('keydown', e => {
  if (!e.ctrlKey) return;
  if (e.key === 't') { e.preventDefault(); newTab(); }
  else if (e.key === 'w') { e.preventDefault(); closeTab(active); }
  else if (e.key === 'Tab') { e.preventDefault(); const i = tabs.indexOf(active); switchTab(tabs[(i + (e.shiftKey ? tabs.length - 1 : 1)) % tabs.length]); }
});

/* Fenster-Steuerung (nur in Tauri) */
if (window.__TAURI__) {
  const w = window.__TAURI__.window.getCurrentWindow();
  $('#winctl').hidden = false; body.classList.add('tauri');
  $('#wMin').onclick = () => w.minimize(); $('#wMax').onclick = () => w.toggleMaximize(); $('#wClose').onclick = () => w.close();
}

/* ---------- Echte Seiten: Content-Webviews ---------- */
let lastShown;                       // zuletzt angezeigte Webview-ID (undefined = unbekannt)
let layoutQueued = false;
function stageRect() { const r = $('#stage').getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; }
function syncLayout() {
  if (!REAL || layoutQueued) return; layoutQueued = true;
  requestAnimationFrame(() => { layoutQueued = false; const r = stageRect(); enqueue(() => invoke('tab_layout', r)); });
}
function ensureLive(t, st) {
  if (!t.live) {
    t.live = true; t.liveUrl = st.url; t.navAt = Date.now(); lastShown = undefined; setLoading(t, true);
    const r = stageRect(); enqueue(() => invoke('tab_open', { id: t.id, url: st.url, ...r }));
  } else if (t.liveUrl !== st.url) {
    t.liveUrl = st.url; t.navAt = Date.now(); setLoading(t, true);
    enqueue(() => invoke('tab_navigate', { id: t.id, url: st.url }));
  }
}
function setLoading(t, v) { t.loading = v; if (t === active) body.classList.toggle('loading', v); }
function syncContent() {
  if (REAL && active) body.classList.toggle('loading', !!active.loading && hist[hi].view === 'site');
  if (!REAL || !active) return;
  const st = hist[hi], onSite = st.view === 'site' && !active.private;
  if (onSite) ensureLive(active, st);
  else if (active.live) { active.live = false; active.liveUrl = null; enqueue(() => invoke('tab_close', { id: active.id })); lastShown = undefined; }
  const want = onSite && !$$('.popup.open').length ? active.id : null;   // Popups liegen unter der Webview -> Seite kurz ausblenden
  if (want !== lastShown) { lastShown = want; enqueue(() => invoke('tab_show', { id: want })); }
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
  t.liveUrl = p.url;
  if (Date.now() - (t.navAt || 0) < 2500) { s.url = p.url; s.host = host; s.title = undefined; }   // Weiterleitung: Eintrag ersetzen
  else { t.hist.splice(idx + 1); t.hist.push({ view: 'site', host, url: p.url }); if (isA) hi++; else t.hi++; }
  if (isA) render(hist[hi]); else renderTabs();
}
if (REAL) {
  TAURI.event.listen('tab-event', e => onTabEvent(e.payload));
  TAURI.event.listen('shield-event', e => onShieldEvent(e.payload));
  TAURI.event.listen('shield-ready', () => { if ($('#pShield').classList.contains('open')) fillShield(); });
  invoke('shields_global', { patch: {} }).then(i => { shieldsCfg = i.global; toggleState.fp = i.global.fingerprint !== 2; }).catch(() => {});
  addEventListener('resize', syncLayout);
  new ResizeObserver(syncLayout).observe($('#stage'));
  /* Speicher sparen: Hintergrund-Tabs schlafen legen */
  setInterval(() => {
    const live = tabs.filter(t => t.live && t !== active).sort((a, b) => a.lastActive - b.lastActive);
    live.forEach((t, i) => {
      if (Date.now() - (t.lastActive || 0) > SLEEP_MS || live.length - i > MAX_LIVE_BG) {
        t.live = false; t.liveUrl = null; enqueue(() => invoke('tab_close', { id: t.id }));
      }
    });
    renderTabs();
  }, 30000);
}

newTab();
