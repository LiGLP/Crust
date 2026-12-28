// Anmeldeformular ausfuellen, siehe brave_import.rs (password_fill)
(()=>{try{
if(window.top!==window||location.hostname.replace(/^www\./,'')!==__HOST__)return;
const seen=e=>!e.disabled&&!e.readOnly&&e.getClientRects().length>0;
const pw=[...document.querySelectorAll('input[type=password]')].find(e=>seen(e)&&e.autocomplete!=='new-password');
const text=[...document.querySelectorAll('input')].filter(e=>/^(text|email|tel|)$/.test(e.getAttribute('type')||'')&&seen(e));
const before=pw?text.filter(e=>pw.compareDocumentPosition(e)&2&&(!pw.form||e.form===pw.form)).pop():null;
const user=before||text.find(e=>/user|mail|login|konto|name/i.test(e.name+e.id+e.autocomplete));
const set=(e,v)=>{if(!e||!v)return;e.focus();Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);
e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}))};
set(user,__USER__);set(pw,__PASS__);
}catch(e){}})();
