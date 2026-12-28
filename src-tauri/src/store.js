// Chrome Web Store in Crust: Googles Knopf wird oben neben dem Namen durch "Zu Crust hinzufügen" ersetzt, wie Brave es macht.
(()=>{try{
if(window.top!==window||location.hostname!=='chromewebstore.google.com')return;
const post=m=>{try{chrome.webview.postMessage(m)}catch(e){}};
const LABEL=/^(hinzufügen|zu chrome hinzufügen|aus chrome entfernen|add to chrome|remove from chrome|get|holen|abrufen|installieren|install)$/i;
let btn,label,have=false,forId='';
const idOf=()=>{const m=location.pathname.match(/\/detail\/(?:[^/]+\/)?([a-p]{32})/);return m&&m[1]};
const paint=busy=>{if(!btn)return;btn.disabled=!!busy;btn.style.opacity=busy?'.7':'';label.textContent=busy||(have?'Aus Crust entfernen':'Zu Crust hinzufügen');btn.setAttribute('aria-label',label.textContent)};
function own(){                                   // Googles Knopf im Kopfbereich suchen und durch unseren ersetzen
  for(let box=document.querySelector('main h1, h1'),i=0;box&&i<5;i++,box=box.parentElement){
    const g=[...box.querySelectorAll('button')].find(b=>b.dataset.crust!=='1'&&b.offsetParent&&LABEL.test(b.innerText.trim()));
    if(!g)continue;
    const c=getComputedStyle(g);
    btn=document.createElement('button');btn.dataset.crust='1';btn.type='button';label=document.createElement('span');btn.appendChild(label);
    btn.style.cssText='display:inline-flex;align-items:center;justify-content:center;border:0;cursor:pointer;white-space:nowrap;background:#0b57d0;color:#fff;font:'+c.font+';letter-spacing:'+c.letterSpacing+';height:'+c.height+';padding:0 24px;border-radius:999px';
    btn.addEventListener('click',e=>{e.preventDefault();e.stopPropagation();const id=idOf();if(id)post('crust-ext-'+(have?'remove':'add')+':'+id)},true);
    g.style.setProperty('display','none','important');g.after(btn);return true;
  }
}
window.__crustExt=(id,has,busy)=>{if(id!==idOf())return;have=has;paint(busy)};
const look=()=>{const id=idOf();if(!id){btn=null;forId='';return}
  if(btn&&btn.isConnected&&btn.offsetParent&&id===forId)return;
  if(btn){btn.remove();btn=null}
  if(own()){forId=id;have=false;paint('');post('crust-ext-state:'+id)}};
let t;const soon=()=>{clearTimeout(t);t=setTimeout(look,60)};
const go=()=>{look();new MutationObserver(soon).observe(document.documentElement,{childList:true,subtree:true})};
document.readyState==='loading'?addEventListener('DOMContentLoaded',go):go();
}catch(e){}})();
