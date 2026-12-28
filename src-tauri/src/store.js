// Chrome Web Store in Crust: Auf Detailseiten erscheint "In Crust installieren" (der Original-Knopf geht nur in Chrome).
(()=>{try{
if(window.top!==window||location.hostname!=='chromewebstore.google.com')return;
const post=m=>{try{chrome.webview.postMessage(m)}catch(e){}};
let btn;
const idOf=()=>{const m=location.pathname.match(/\/detail\/[^/]+\/([a-p]{32})/);return m&&m[1]};
const reset=()=>{if(!btn)return;btn.disabled=false;btn.textContent='In Crust installieren';btn.style.background='#6b5ce7'};
function mk(){
  btn=document.createElement('button');btn.id='__crust_ext';
  btn.style.cssText='position:fixed;right:24px;bottom:24px;z-index:2147483647;padding:12px 20px;border:0;border-radius:999px;background:#6b5ce7;color:#fff;font:600 14px system-ui,Segoe UI,sans-serif;box-shadow:0 6px 24px rgba(0,0,0,.35);cursor:pointer';
  btn.textContent='In Crust installieren';
  btn.onclick=()=>{const id=idOf();if(!id)return;btn.disabled=true;btn.textContent='Wird installiert…';post('crust-ext:'+id)};
  document.documentElement.appendChild(btn);
}
window.__crustExt=(ok,msg)=>{if(!btn)return;btn.disabled=false;btn.textContent=ok?'✓ Installiert und aktiv':'Fehlgeschlagen: '+msg;btn.style.background=ok?'#2e9e5b':'#c0392b';setTimeout(reset,5000)};
setInterval(()=>{const id=idOf();if(id){if(!btn||!btn.isConnected)mk();btn.style.display='block'}else if(btn)btn.style.display='none'},500);
}catch(e){}})();
