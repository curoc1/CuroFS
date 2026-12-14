"use strict";
const $=id=>document.getElementById(id);
const send=(action,data={})=>window.chrome.webview.postMessage({action,...data});
function el(tag,text="",cls=""){
 const e=document.createElement(tag); e.textContent=text; e.className=cls; return e;
}
function button(text,click,cls=""){
 const b=el("button",text,cls); b.type="button"; b.onclick=click; return b;
}
let rows=[],free="",editing=null,key="",keyMode=false,current="",loading=false,last="";
function resetError(){$("alert").hidden=true;}
function error(message){
 wait("");$("alert").textContent=message;$("alert").hidden=false;
 $("alert").scrollIntoView({block:"nearest"});
}
function wait(message){
 loading=!!message;
 $("editor").querySelector("fieldset").disabled=loading;
 $("progress").textContent=message;
 if(message)$("progress").scrollIntoView({block:"nearest"});
}
function home(){
 $("editor").hidden=true;$("home").hidden=false;$("password").value="";
 resetError(); wait("");editing=null;
}
function auth(){
 $("method").textContent=keyMode?"Parola kullan":"SSH anahtarı kullan";
 $("secretLabel").textContent=keyMode?"Anahtar parolası":"Parola";
 $("keyrow").hidden=!keyMode;
 $("file").textContent=key;
 $("password").required=!keyMode&&!editing;
 $("password").placeholder=editing?"Değiştirmeyeceksen boş bırak":keyMode?"Varsa anahtar parolan":"SSH parolan";
}
function map(path,alias){
 const item=el("div","","mapping");
 function field(text,val){
  const label=el("label",text),input=el("input");
  input.value=val;input.required=true;input.spellcheck=false;
  label.append(input);item.append(label);return input;
 }
 const name=field("Görünen ad",alias);
 const dir=field("Uzak yol",path);dir.placeholder="/srv veya C:/Veri";
 item.append(button("Çıkar",()=>item.remove(),"danger"));
 $("list").append(item);
 if(!path)name.focus();
}
function edit(p=null,reuse=false){
 if(!p)send("new");
 $("home").hidden=true;$("editor").hidden=false;$("editor").reset();
 resetError();wait("");editing=p;key=p?.key||"";keyMode=!!key;
 $("cancel").hidden=!rows.length;
 $("heading").textContent=reuse?"Aynı sunucudan disk ekle":p?"Diski düzenle":rows.length?"Disk ekle":"Disk bağla";
 $("intro").textContent=reuse?"Kayıtlı SSH bilgilerin hazır. Yeni disk için klasör seçebilirsin.":p?"Kaydedince disk yeniden bağlanır.":"Windows veya Linux bilgisayarının SSH bilgilerini gir.";
 $("host").value=p?.host||"";$("name").value=p?.name||"";
 $("user").value=p?.user||"";$("ro").checked=!!p?.ro;
 $("port").value=p?.port||22;
 $("password").type="password";$("reveal").textContent="Göster";
 $("letter").replaceChildren(new Option("Otomatik",""));
 for(const l of (p?.letter||"")+free)$("letter").add(new Option(l+":",l));
 $("letter").value=p?.letter||"";
 $("more").open=!!p;$("picker").hidden=true;
 $("list").replaceChildren(); for(const f of p?.folders||[])map(f.Path,f.Alias);
 $("parsed").textContent="kullanıcı@sunucu:port biçiminde de yapıştırabilirsin.";
 auth();$("host").focus();
}
function split(){
 const cmd=$("host").value.trim().match(/^ssh\s+(?:-p\s*(\d+)\s+)?([^\s]+)(?:\s+-p\s*(\d+))?$/);
 if(cmd&&!cmd[2].startsWith("-")&&!(cmd[1]&&cmd[3])){
  $("host").value=cmd[2];
  $("port").value=cmd[1]||cmd[3]||22;
 }
 const raw=$("host").value.trim();
 const match=raw.match(/^(?:sftp:\/\/|ssh:\/\/)?(?:([^:@/]+)@)?(\[[\da-fA-F:]+\]|[\w.-]+)(?::(\d+))?\/?$/);
 if(!match)return;
 const [,user,host,port]=match;
 if(user)$("user").value=user;
 if(port)$("port").value=port;
 $("host").value=host;
 $("parsed").textContent=+$("port").value===22?"SSH üzerinden bağlanacak.":"SSH portu "+$("port").value+" · Diğer seçeneklerden değiştirebilirsin.";
}
$("host").onchange=split;
$("host").onpaste=()=>setTimeout(split,0);
$("method").onclick=()=>{keyMode=!keyMode;key="";$("password").value="";auth()};
$("pick").onclick=()=>send("key");
$("reveal").onclick=()=>{
 const hidden=$("password").type==="password";
 $("password").type=hidden?"text":"password";$("reveal").textContent=hidden?"Gizle":"Göster";
};
function submit(action,path=""){
 if(loading)return;
 split(); resetError();
 if(keyMode&&!key){error("Önce SSH özel anahtar dosyanı seç.");return}
 if(!$("editor").reportValidity())return;
 const data={path,key,ro:$("ro").checked,folders:[...$("list").children].map(item=>{
 const [a,b]=item.querySelectorAll("input");return {Alias:a.value.trim(),Path:b.value.trim()};
 })};
 for(const id of ["host","user","port","name","letter","password"])data[id]=$(id).value;
 wait(action==="browse"?"Klasörler alınıyor…":"Sunucuya bağlanılıyor…");
 send(action,data);
}
$("editor").onsubmit=e=>{e.preventDefault();submit("save")};
$("browse").onclick=()=>submit("browse");
$("manual").onclick=()=>map("","");
$("up").onclick=()=>submit("browse",current.replace(/\/?[^/]+\/?$/,"")||"/");
$("add").onclick=()=>{
 const name=current.split("/").filter(Boolean).pop()?.replaceAll(":","")||"Kök";
 map(current,name);$("picker").hidden=true;
};
function listing({path,children}){
 $("password").value="";$("password").required=false;$("password").placeholder="Bu bağlantı için doğrulandı";
 wait("");current=path;$("picker").hidden=false;
 $("location").textContent=path;$("up").disabled=path==="/";
 $("dirs").replaceChildren();
 for(const n of children)$("dirs").append(button("›  "+n,()=>submit("browse",current.replace(/\/$/,"")+"/"+n)));
 if(!children.length)$("dirs").append(el("small","Alt klasör yok."));
 $("picker").scrollIntoView({block:"nearest"});
}
$("new").onclick=()=>edit();
$("cancel").onclick=()=>{send("cancel");home()};
$("help").onclick=()=>$("guide").showModal();
$("got").onclick=()=>$("guide").close();
$("exit").onclick=()=>send("exit");
function render(d){
 rows=d.rows;free=d.free;
 const signature=JSON.stringify(rows);
 if(last===signature)return;
 last=signature;$("cards").replaceChildren();
 for(const p of rows){
 const card=el("article"),title=el("header"),buttons=el("div","","buttons");
 const status=p.busy?"İşlem sürüyor…":p.active?(p.offline?"Erişim kesildi":"Bağlı"):p.auto?(p.retry?"Bekliyor":"Bağlanamadı"):"Ayrıldı";
 title.append(el("span",p.letter+":","badge"),el("h3",p.name),el("span",status,"status "+(status==="Bağlı"?"ok":"")));
 card.append(title,el("p",p.user+"@"+p.host+(p.port===22?"":" · "+p.port)+" · "+p.folders.length+" klasör"+(p.ro?" · Salt okunur":"")));
 if(p.error)card.append(el("div",p.error+(p.retry?" Bir dakika içinde tekrar denenecek.":""),"error"));
 if(p.active&&p.offline)card.append(el("div","Uzak klasörlere ulaşılamıyor. Disk korunuyor ve erişim yeniden kontrol edilecek.","error"));
 const act=(label,action,cls)=>buttons.append(button(label,()=>{resetError();send(action,{id:p.id})},cls));
 if(!p.busy){
 if(p.active){if(!p.offline)act("Dosyaları aç","open","primary");act("Ayır","pause");}
 else{
 act(p.auto?"Tekrar dene":"Bağla","connect","primary");
 if(p.auto)act("Ayır","pause");
 act("Düzenle","edit");act("Kaydı kaldır","forget","danger");
 }
 }
 const more=el("details");more.append(el("summary","Klasörler ve yeni disk"));
 for(const f of p.folders)more.append(el("small",f.Alias+"   →   "+f.Path));
 if(!p.busy)more.append(button("Aynı sunucudan disk ekle",()=>send("reuse",{id:p.id}),"link"));
 card.append(buttons,more);
 if(!p.auto)card.append(el("small","Tekrar bağlayana kadar bu disk kapalı kalır."));
 $("cards").append(card);
 }
}
window.chrome.webview.addEventListener("message",({data:d})=>{
 switch(d.type){
 case "state":render(d);break;
 case "ready":rows.length?home():edit();break;
 case "reuse":edit({...rows.find(p=>p.id===d.id),letter:"",name:"",folders:[]},true);break;
 case "edit":edit(rows.find(p=>p.id===d.id));break;
 case "key":key=d.path;$("password").value="";auth();break;
 case "listing":listing(d);break;
 case "error":error(d.message);break;
 case "saved":home();break;

 }
});
send("ready");
