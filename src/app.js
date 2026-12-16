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
 if(page===3)step(2);
 wait("");$("alert").textContent=message;$("alert").hidden=false;
 $("alert").scrollIntoView({block:"nearest"});
}
function wait(message){
 loading=!!message;
 $("editor").querySelector("fieldset").disabled=loading;
 $("progress").textContent=message;
 if(message)$("progress").scrollIntoView({block:"nearest"});
}
let page=0,token="",verified=false,baseTitle="",children=[];
const nested=()=>$("list").childElementCount>1||$("nest").checked;
const selected=()=>[...$("list").children].map(item=>{
 const [a,b]=item.querySelectorAll("input");return {Alias:nested()?a.value.trim():"",Path:b.value.trim()};
});
const folderTitle=path=>path.split(/[\\/]/).filter(Boolean).pop()?.replaceAll(":","")||"Kök";
const destination=(letter,alias)=>letter+":\\"+alias;
$("nest").onchange=check;
function step(n){
 page=n;token="";resetError();wait("");
 document.body.dataset.page=n;
 ["login","choose","summary"].forEach((id,i)=>{
  $(id).hidden=n!==i+1;
  const li=$("steps").children[i];
  li.classList.toggle("done",i+1<n);
  if(i+1===n)li.setAttribute("aria-current","step");else li.removeAttribute("aria-current");
 });
 $("heading").textContent=[null,baseTitle,"Klasör ve harf seç","Diski kontrol et"][n];
 document.querySelector("main").scrollTop=0;
 if(n===2)check();
}
function home(){
 $("editor").hidden=true;$("home").hidden=false;$("password").value="";
 resetError();wait("");editing=null;page=0;token="";verified=false;
 document.body.dataset.page=0;
}
function auth(){
 $("method").textContent=keyMode?"Parola kullan":"SSH anahtarı kullan";
 $("secretLabel").textContent=keyMode?"Anahtar parolası":"Parola";
 $("keyrow").hidden=!keyMode;
 $("file").textContent=key;
 $("password").required=!keyMode&&!editing&&!verified;
 $("password").placeholder=verified?"Bu bağlantı için doğrulandı":editing?"Değiştirmeyeceksen boş bırak":keyMode?"Varsa anahtar parolan":"SSH parolan";
}
function map(path,alias){
 const item=el("div","","mapping");
 function field(text,val){
  const label=el("label",text),input=el("input");
  input.value=val;input.required=true;input.spellcheck=false;input.oninput=check;
  label.append(input);item.append(label);return input;
 }
 const name=field("Klasör adı",alias||(path?folderTitle(path):""));
 const dir=field("Uzak yol",path);dir.placeholder="/srv veya C:/Veri";
 item.append(button("Çıkar",()=>{item.remove();if(!$("list").childElementCount)$("nest").checked=false;check()},"danger"));
 $("list").append(item);check();
 if(page===2){
  item.scrollIntoView({block:"nearest"});
  $("ro").scrollIntoView({block:"nearest"});
 }
 if(!path){
  let custom=false;name.addEventListener("input",()=>{custom=true});
  dir.addEventListener("input",()=>{
   if(!custom)name.value=folderTitle(dir.value.trim());
   check();
  });
  dir.focus();
 }
}
function check(){
 const folders=selected();
 $("count").textContent=folders.length?folders.length+" klasör seçildi":"Henüz klasör seçilmedi";
 const letter=$("letter").value;
 const named=nested();
 $("layout").hidden=!folders.length;
 $("nestRow").hidden=folders.length!==1;
 for(const item of $("list").children){
  item.classList.toggle("direct",!named);
  const label=item.firstElementChild;
  label.hidden=!named;
  label.querySelector("input").disabled=!named;
 }
 const root=letter?destination(letter,""):"disk";
 $("layoutHint").textContent=folders.length>1
  ?"Her klasör diskte ayrı görünür. Karışmamaları için adları farklı olmalı."
  :named?(letter&&folders[0]?.Alias?"Dosyaların açılacağı yer: "+root+folders[0].Alias:"Alt klasör için bir ad seç.")
  :letter?"Dosyalar doğrudan "+root+" içinde görünecek.":"Dosyalar doğrudan diskte görünecek.";
 let reason="";
 if($("letter").options.length===1)reason="Boş sürücü harfi yok. Önce bir harf boşalt.";
 else if(!letter)reason="Bir sürücü harfi seç.";
 else if(!folders.length)reason="Bağlamak istediğin klasörü seç.";
 else if(folders.some(f=>!f.Path))reason="Uzak klasörün tam yolunu gir.";
 else if(named&&folders.some(f=>!f.Alias))reason="Her alt klasöre bir ad ver.";
 else if(new Set(folders.map(f=>f.Alias.toLowerCase())).size!==folders.length)reason="Klasör adlarını farklı seç.";
 $("needed").textContent=reason;
 $("review").disabled=!!reason;
 const paths=new Set(folders.map(f=>f.Path));
 $("add").disabled=paths.has(current)||!current||$("location").value!==current;
 $("add").textContent=paths.has(current)?"✓ Bu klasör seçildi":"Bu klasörü seç";
 for(const b of $("dirs").querySelectorAll("[data-path]")){
  const on=paths.has(b.dataset.path);
  b.classList.toggle("selected",on);b.disabled=on;b.textContent=on?"✓":"＋";
 }
}
function edit(p=null,reuse=false){
 if(!p)send("new");
 $("home").hidden=true;$("editor").hidden=false;$("login").reset();
 editing=p;key=p?.key||"";keyMode=!!key;verified=false;current="";children=[];
 $("cancel").hidden=false;
 $("cancel").textContent=rows.length?"Vazgeç":"Sıfırla";
 baseTitle=reuse?"Aynı sunucudan ekle":p?"Diski düzenle":"Sunucuya bağlan";
 $("intro").textContent=reuse?"Kayıtlı SSH bilgilerin hazır. Sonraki adımda yeni diski seç.":p?"Bilgilerini doğrula, sonra klasörleri ve harfi düzenle.":"Windows veya Linux bilgisayarının SSH bilgilerini gir.";
 $("host").value=p?.host||"";$("name").value=p?.name||"";
 $("user").value=p?.user||"";$("ro").checked=!!p?.ro;
 $("port").value=p?.port||22;
 $("password").type="password";$("reveal").textContent="Göster";
 $("letter").replaceChildren(new Option("Harf seç…",""));
 for(const l of [...new Set((p?.letter||"")+free)].sort())$("letter").add(new Option(l+":",l));
 $("letter").value=p?.letter||"";
 $("more").open=false;
 $("nest").checked=p?.folders?.length===1&&!!p.folders[0].Alias;
 $("list").replaceChildren(); for(const f of p?.folders||[])map(f.Path,f.Alias);
 $("parsed").textContent=p?.port&&p.port!==22?"SSH portu "+p.port:"kullanıcı@sunucu:port biçiminde de yapıştırabilirsin.";
 auth();step(1);$("host").focus();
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
 $("parsed").textContent=+$("port").value===22?"SSH üzerinden bağlanacak.":"SSH portu "+$("port").value+" · Özel SSH portundan değiştirebilirsin.";
}
for(const field of ["host","user","port"]){
 $(field).addEventListener("input",()=>{
  if(verified||editing){
   verified=false;$("password").value="";$("list").replaceChildren();
   $("password").required=!keyMode;
   $("password").placeholder=keyMode?"Varsa anahtar parolan":"Yeni bağlantının SSH parolasını gir";
  }
 });
}
$("host").onchange=split;
$("host").onpaste=()=>setTimeout(split,0);
$("method").onclick=()=>{verified=false;keyMode=!keyMode;key="";$("password").value="";auth()};
$("pick").onclick=()=>send("key");
$("reveal").onclick=()=>{
 const hidden=$("password").type==="password";
 $("password").type=hidden?"text":"password";$("reveal").textContent=hidden?"Gizle":"Göster";
};

function browse(path){
 if(loading)return;
 if(page===1)split();
 resetError();
 if(keyMode&&!key){error("Önce SSH özel anahtar dosyanı seç.");return}
 if(page===1&&!$("login").reportValidity())return;
 const data={path,key};
 for(const id of ["host","user","port","password"])data[id]=$(id).value;
 wait("Klasörler alınıyor…");
 send("browse",data);
}
$("login").onsubmit=e=>{e.preventDefault();browse($("start").value.trim())};
$("jump").onsubmit=e=>{e.preventDefault();browse($("location").value.trim())};
$("location").oninput=check;
$("letter").onchange=check;
$("manual").onclick=()=>map("","");
$("root").onclick=()=>browse($("start").value.trim());
$("up").onclick=()=>browse(current.replace(/\/?[^/]+\/?$/,"")||"/");
function addPath(path){
 if(selected().some(f=>f.Path===path))return;
 const title=folderTitle(path);
 const names=new Set([...$("list").children].map(item=>item.querySelector("input").value.trim().toLowerCase()));
 let alias=title;
 for(let i=2;names.has(alias.toLowerCase());i++)alias=title+" "+i;
 map(path,alias);
}
$("add").onclick=()=>addPath(current);
function listing({path,children:items}){
 const initial=page===1;verified=true;
 $("password").value="";auth();
 wait("");current=path;children=items;
 $("location").value=path;$("up").disabled=path==="/";
 $("dirs").replaceChildren();
 const frag=document.createDocumentFragment();
 for(const n of children){
  const dir=current.replace(/\/$/,"")+"/"+n;
  const entry=el("div","","directory");
  const add=button("＋",()=>addPath(dir));
  add.dataset.path=dir;add.setAttribute("aria-label",n+" klasörünü seç");add.title="Klasörü ekle";
  entry.append(button("›  "+n,()=>browse(dir)),add);frag.append(entry);
 }
 $("dirs").append(frag);$("dirs").scrollTop=0;
 if(!children.length)$("dirs").append(el("small","Alt klasör yok. Bu klasörü seçebilirsin."));
 if(initial)step(2);else check();
}
$("back").onclick=()=>{send("back");step(1)};
$("revise").onclick=()=>{send("revise");step(2)};
$("review").onclick=()=>{
 if(page!==2||loading)return;
 check();if($("review").disabled)return;
 wait("Ayarlar kontrol ediliyor…");
 send("review",{name:$("name").value,letter:$("letter").value,ro:$("ro").checked,folders:selected()});
};
function summary(d){
 step(3);token=d.token;
 const box=$("receipt");
 box.replaceChildren(el("h3",d.name+" ("+d.letter+":)"),el("p",d.user+"@"+d.host+" · SSH "+d.port));
 for(const f of d.folders){
  const route=el("div","","route");
  route.append(el("span",f.Path),el("b","→ "+destination(d.letter,f.Alias)+(f.Alias?"":" (doğrudan)")));box.append(route);
 }
 $("access").textContent=d.ro?"Salt okunur. Dosyaları açabilirsin. Değişiklik yapılamaz.":"Okuma ve yazma açık. Burada değiştirdiğin veya sildiğin dosyalar sunucuda da değişir.";
 $("access").classList.toggle("readonly",d.ro);
 $("confirm").textContent=d.letter+": diskini bağla";
 // A second click on the previous step can land here on short screens.
 $("confirm").disabled=true;
 setTimeout(()=>{if(page===3 && token===d.token)$("confirm").disabled=false;},800);
 $("revise").focus({preventScroll:true});
}
$("confirm").onclick=()=>{
 if(page!==3||!token||loading||$("confirm").disabled)return;
 wait("Klasörler doğrulanıyor…");send("confirm",{token});token="";
};
$("new").onclick=()=>edit();
$("cancel").onclick=()=>{send("cancel");if(rows.length)home();else edit()};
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
 for(const f of p.folders)more.append(el("small",f.Path+"   →   "+destination(p.letter,f.Alias)));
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
 case "key":verified=false;key=d.path;$("password").value="";auth();break;
 case "listing":listing(d);break;
 case "review":summary(d);break;
 case "error":error(d.message);break;
 case "saved":home();break;

 }
});
send("ready");
