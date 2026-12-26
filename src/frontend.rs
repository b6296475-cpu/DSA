// FRONTEND NPB NYELL - sumber Rust (v1.82).
//
// Sebelum v1.82 frontend web hidup sebagai file assets/index.html; kini
// SELURUH isinya menjadi konstanta Rust di bawah - satu-satunya sumber
// frontend bawaan di repo. Rantai build tidak berubah: build.rs
// mengekstrak string ini, mengompresnya menjadi gzip, lalu exe menanam
// hasil kompresi persis seperti v1.75 - halaman tetap tersaji
// byte-identik dan exe tetap ramping (frontend tidak membesarkan
// Bli.exe karena yang tertanam tetap versi gzip-nya).
//
// Konsekuensi: repo kini murni berbahasa Rust (statistik bahasa GitHub
// tidak lagi didominasi HTML) dan frontend bawaan mustahil terpisah
// dari kode hostnya.
//
// Yang memakai modul ini:
//   - build.rs          ekstrak + kompres gzip -> tertanam di exe
//   - apply-bridges     suntik jembatan native (idempoten)
//   - ekstrak-frontend  tulis index.html (untuk paket dist/)
//   - push-ke-github    baca npb-version -> dist/VERSION.txt
//   - tests/api.rs      bandingkan halaman tersaji dengan sumber
//
// Cara menyunting frontend: ubah langsung isi konstanta di bawah.
// JANGAN menambah string mentah dengan penanda yang sama di file ini -
// pengekstrak memakai kemunculan PERTAMA yang ia temukan.

use std::path::PathBuf;

/// Seluruh isi index.html bawaan - frontend aplikasi web NPB NYELL,
/// sudah memuat jembatan native v1.77/v1.78. Jangan disunting lewat
/// file lain; ini sumber tunggalnya.
pub const INDEX_HTML: &str = r####"<!DOCTYPE html>
<html lang="id">
<head>
<meta name="npb-version" content="v2.8">
<script id="npbNative">
/* NPB NYELL: jembatan file LANGSUNG ke folder data (aktif hanya di NPB NYELL.exe; di browser biasa tidak berbuat apa-apa).
   Meniru FileSystemDirectoryHandle sehingga seluruh kode aplikasi tetap sama, tanpa dialog izin. */
(function(){
  var q=null;try{q=new URLSearchParams(location.search).get("npb");}catch(e){}
  if(!q)return;
  var pp=q.split(":"),PORT=pp[0],TOKEN=pp[1],BASE="http://127.0.0.1:"+PORT;
  function mkErr(j,status){var e=new Error((j&&j.error)||("HTTP "+status));e.name=(j&&j.code)||"UnknownError";return e;}
  async function post(ep,body){
    var r;
    try{r=await fetch(BASE+"/api/"+ep,{method:"POST",headers:{"X-NPB-Token":TOKEN,"Content-Type":"application/json"},body:JSON.stringify(body||{})});}
    catch(e){var er=new Error("Layanan file lokal NPB NYELL tidak merespons. Tutup lalu buka lagi aplikasi.");er.name="NetworkError";throw er;}
    if(!r.ok){var t=await r.text(),j=null;try{j=JSON.parse(t);}catch(e){}throw mkErr(j,r.status);}
    return r;
  }
  async function pj(ep,body){return (await post(ep,body)).json();}
  function rel(parts){return parts.join("/");}
  function NFile(root,parts){this.kind="file";this.root=root;this.parts=parts;this.name=parts[parts.length-1];}
  NFile.prototype.getFile=async function(){
    var r=await post("fs/read",{root:this.root,path:rel(this.parts)});
    var b=await r.blob();return new File([b],this.name,{lastModified:Number(r.headers.get("X-Mtime"))||Date.now()});
  };
  NFile.prototype.createWritable=async function(opt){
    var self=this,parts=[],closed=false;
    if(opt&&opt.keepExistingData){try{parts.push(await (await self.getFile()).arrayBuffer());}catch(e){}}
    return {
      write:async function(d){if(d&&typeof d==="object"&&d.type==="write"&&"data" in d)d=d.data;parts.push(d);},
      seek:async function(){},truncate:async function(){},
      close:async function(){
        if(closed)return;closed=true;
        var r=await fetch(BASE+"/api/fs/write?root="+encodeURIComponent(self.root)+"&path="+encodeURIComponent(rel(self.parts)),{method:"PUT",headers:{"X-NPB-Token":TOKEN},body:new Blob(parts)});
        if(!r.ok){var t=await r.text(),j=null;try{j=JSON.parse(t);}catch(e){}throw mkErr(j,r.status);}
      },
      abort:async function(){closed=true;parts=[];}
    };
  };
  NFile.prototype.isSameEntry=async function(o){return !!o&&o.root===this.root&&rel(o.parts)===rel(this.parts);};
  NFile.prototype.queryPermission=async function(){return "granted";};
  NFile.prototype.requestPermission=async function(){return "granted";};
  function NDir(root,parts,name){this.kind="directory";this.root=root;this.parts=parts;this.name=name||parts[parts.length-1];}
  NDir.prototype._st=async function(n){return pj("fs/stat",{root:this.root,path:rel(this.parts.concat([n]))});};
  NDir.prototype.getDirectoryHandle=async function(n,opt){
    var s=await this._st(n);
    if(!s.exists){
      if(opt&&opt.create)await pj("fs/mkdir",{root:this.root,path:rel(this.parts.concat([n]))});
      else{var e=new Error("Folder tidak ada: "+n);e.name="NotFoundError";throw e;}
    }else if(s.kind!=="directory"){var e2=new Error(n+" bukan folder");e2.name="TypeMismatchError";throw e2;}
    return new NDir(this.root,this.parts.concat([n]),n);
  };
  NDir.prototype.getFileHandle=async function(n,opt){
    var s=await this._st(n);
    if(!s.exists){
      if(opt&&opt.create)await pj("fs/touch",{root:this.root,path:rel(this.parts.concat([n]))});
      else{var e=new Error("File tidak ada: "+n);e.name="NotFoundError";throw e;}
    }else if(s.kind!=="file"){var e2=new Error(n+" bukan file");e2.name="TypeMismatchError";throw e2;}
    return new NFile(this.root,this.parts.concat([n]));
  };
  NDir.prototype.removeEntry=async function(n,opt){await pj("fs/remove",{root:this.root,path:rel(this.parts.concat([n])),recursive:!!(opt&&opt.recursive)});};
  NDir.prototype._list=async function(){return pj("fs/list",{root:this.root,path:rel(this.parts)});};
  NDir.prototype.entries=function(){
    var self=this,items=null,i=0;
    var it={next:async function(){
      if(!items)items=await self._list();
      if(i>=items.length)return {done:true,value:undefined};
      var x=items[i++];
      return {done:false,value:[x.name,x.kind==="directory"?new NDir(self.root,self.parts.concat([x.name]),x.name):new NFile(self.root,self.parts.concat([x.name]))]};
    }};
    it[Symbol.asyncIterator]=function(){return it;};return it;
  };
  NDir.prototype.values=function(){var e=this.entries(),it={next:async function(){var r=await e.next();return r.done?r:{done:false,value:r.value[1]};}};it[Symbol.asyncIterator]=function(){return it;};return it;};
  NDir.prototype.keys=function(){var e=this.entries(),it={next:async function(){var r=await e.next();return r.done?r:{done:false,value:r.value[0]};}};it[Symbol.asyncIterator]=function(){return it;};return it;};
  NDir.prototype[Symbol.asyncIterator]=NDir.prototype.entries;
  NDir.prototype.isSameEntry=async function(o){return !!o&&o.root===this.root&&rel(o.parts)===rel(this.parts);};
  NDir.prototype.queryPermission=async function(){return "granted";};
  NDir.prototype.requestPermission=async function(){return "granted";};

  /* v1.21: simpan DULU pemilih folder ASLI bawaan WebView2/Chromium (Window.prototype)
     sebelum ditimpa baris di bawah — halaman memakainya sebagai PEMILIH CADANGAN
     bila dialog folder milik host gagal dibuka (komputer baru / 0x80004002). */
  /* v1.69: Chromium/WebView2 menaruh showDirectoryPicker sebagai properti MILIK window (Window.prototype kosong) —
     dulu dibaca dari prototype sehingga selalu null dan pemilih asli tidak pernah dipakai di exe. */
  try{var npk=(typeof window.showDirectoryPicker==="function")?window.showDirectoryPicker:((window.Window&&Window.prototype&&typeof Window.prototype.showDirectoryPicker==="function")?Window.prototype.showDirectoryPicker:null);window.__NPB_NATIVE_PICK=npk?npk.bind(window):null;}catch(eNP){window.__NPB_NATIVE_PICK=null;}
  /* pemilih folder bawaan Windows (id "jadwalsync-storage" = folder data utama, tersimpan permanen) */
  window.showDirectoryPicker=async function(opts){
    var main=!!(opts&&opts.id==="jadwalsync-storage");
    var r=await pj("pick",{purpose:main?"main":"src"});
    if(r.cancel){var e=new Error("Pemilihan folder dibatalkan");e.name="AbortError";throw e;}
    return new NDir(r.root,[],r.name);
  };
  window.__NPB={
    port:PORT,
    /* v1.16: cfgLoaded = penanda "jawaban folder tersimpan sudah diterima" —
       dipakai halaman login agar TIDAK menawarkan pemilih folder sebelum
       status folder sesungguhnya diketahui. */
    restoreMain:async function(){var c=await pj("config");window.__NPB.cfg=c;window.__NPB.cfgLoaded=true;return c.folder?new NDir("main",[],c.name):null;},
    release:async function(){await pj("release");},
    post:pj,log:function(level,msg){try{pj("log",{level:level,msg:String(msg).slice(0,2000)});}catch(e){}},
    /* v1.12: pemilih folder MILIK APLIKASI — dialog Windows dibuka oleh host
       NPB NYELL (endpoint /api/pick), BUKAN "browse for folder" milik browser.
       v1.89: purpose "custom" (folder SUMBER tab PERUBAHAN) diteruskan apa
       adanya — host membuka dialog sungguhan dan membalas root "custom<N>";
       "src" tetap folder aplikasi; selain itu -> "main". */
    pick:async function(purpose){
      var pv=(purpose==="src"||purpose==="custom")?purpose:"main";
      var r=await pj("pick",{purpose:pv});
      if(r&&r.cancel){var e=new Error("Pemilihan folder dibatalkan");e.name="AbortError";throw e;}
      return new NDir(r.root,[],r.name);
    }
  };
  var lastLog=0;
  window.addEventListener("error",function(ev){var t=Date.now();if(t-lastLog<500)return;lastLog=t;window.__NPB.log("error",(ev.message||"")+" @"+(ev.filename||"")+":"+(ev.lineno||""));});
  window.addEventListener("unhandledrejection",function(ev){var t=Date.now();if(t-lastLog<500)return;lastLog=t;var r=ev.reason;window.__NPB.log("promise",(r&&(r.stack||r.message))||String(r));});

  /* ---- tombol versi & pembaruan (pojok kanan atas) ---- */
  function esc(v){return String(v).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;");}
  function ui(){
    var st=document.createElement("style");
    st.textContent="#npbVer{position:fixed;top:6px;right:8px;z-index:99998;font:600 12px system-ui,sans-serif;background:#1f3b63;color:#fff;border:0;border-radius:14px;padding:5px 12px;cursor:pointer;opacity:.9}#npbVer:hover{opacity:1}"+
    "#npbBox,#npbSBox{position:fixed;inset:0;z-index:99999;background:rgba(0,0,0,.45);display:none;align-items:center;justify-content:center}#npbBox .c,#npbSBox .c{background:#fff;color:#111;border-radius:10px;padding:18px 20px;width:min(560px,92vw);max-height:86vh;overflow:auto;font:14px system-ui,sans-serif;box-shadow:0 10px 40px rgba(0,0,0,.4)}"+
    "#npbBox h3,#npbSBox h3{margin:0 0 8px}#npbBox button,#npbSBox button{font:600 13px system-ui;padding:6px 12px;border-radius:6px;border:1px solid #1f3b63;background:#1f3b63;color:#fff;cursor:pointer;margin:2px 4px 2px 0}#npbBox button.s,#npbSBox button.s{background:#fff;color:#1f3b63}#npbBox table,#npbSBox table{width:100%;border-collapse:collapse;margin:8px 0}#npbBox td,#npbSBox td{padding:4px 6px;border-bottom:1px solid #ddd;font-size:13px}#npbBox .m,#npbSBox .m{background:#eef4ff;border-radius:6px;padding:8px;margin:8px 0;white-space:pre-wrap}"+
    /* v1.94: dialog HAPUS CACHE (pilih folder yang TIDAK boleh dihapus)
       + notif progres persentase (kiri-bawah, di atas segalanya). */
    "#npbCacheDlg{position:fixed;inset:0;z-index:99999;background:rgba(0,0,0,.45);display:none;align-items:center;justify-content:center}"+
    "#npbCacheDlg .c{background:#fff;color:#111;border-radius:10px;padding:18px 20px;width:min(640px,94vw);max-height:88vh;overflow:auto;font:14px system-ui,sans-serif;box-shadow:0 10px 40px rgba(0,0,0,.4)}"+
    "#npbCacheDlg h3{margin:0 0 8px}#npbCacheDlg button{font:600 13px system-ui;padding:6px 12px;border-radius:6px;border:1px solid #1f3b63;background:#1f3b63;color:#fff;cursor:pointer;margin:2px 4px 2px 0}#npbCacheDlg button.s{background:#fff;color:#1f3b63}#npbCacheDlg button.bahaya{background:#a33;border-color:#a33}#npbCacheDlg .m{background:#eef4ff;border-radius:6px;padding:8px;margin:8px 0;white-space:pre-wrap}"+
    "#npbCacheDlg ul.daftar{list-style:none;margin:6px 0;padding:0;max-height:40vh;overflow:auto;border:1px solid #ddd;border-radius:6px}"+
    "#npbCacheDlg ul.daftar li{display:flex;align-items:center;gap:8px;padding:5px 8px;border-bottom:1px solid #eee;font-size:13px}"+
    "#npbCacheDlg ul.daftar li:last-child{border-bottom:0}"+
    "#npbCacheDlg .meta{color:#777;font-size:12px}"+
    "#npbCacheToast{position:fixed;bottom:14px;left:14px;z-index:1000002;background:#fff;color:#111;border-radius:12px;padding:12px 16px;width:min(440px,92vw);box-shadow:0 10px 40px rgba(0,0,0,.45);font:13px system-ui,sans-serif}"+
    "#npbCacheBar{height:8px;background:#e3e8f0;border-radius:4px;overflow:hidden;margin:6px 0 4px}#npbCacheBarIn{height:100%;background:#1f3b63;width:0%;transition:width .2s}"+
    /* v1.98: notif PEMBARUAN TERSEDIA (hasil cek otomatis saat aplikasi
       dibuka) — kecil, pojok kanan-bawah, tidak menghalangi apa pun. */
    "#npbGhToast{position:fixed;bottom:14px;right:14px;z-index:1000003;background:#1f3b63;color:#fff;border-radius:12px;padding:12px 16px;width:min(380px,92vw);box-shadow:0 10px 40px rgba(0,0,0,.45);font:600 13px system-ui,sans-serif;cursor:pointer;display:none}"+
    "#npbGhToast small{display:block;font-weight:400;opacity:.85;margin-top:2px}"+
    "#npbGhToast .x{position:absolute;top:4px;right:10px;background:none;border:0;color:#fff;font:700 15px system-ui;cursor:pointer;opacity:.7}";
    document.head.appendChild(st);
    var b=document.createElement("button");b.id="npbVer";b.textContent="NPB NYELL";b.title="Versi & pembaruan";document.body.appendChild(b);
    var box=document.createElement("div");box.id="npbBox";box.innerHTML='<div class="c"></div>';document.body.appendChild(box);
    var c=box.firstChild;
    function close(){box.style.display="none";}
    box.addEventListener("click",function(e){if(e.target===box)close();});
    /* v1.74: render(msg) tetap; render(null, html, after) = tampilan kustom
       (dipakai jendela pembaruan GitHub) + pembarang pascarender. */
    async function render(msg,html,after){
      var v;try{v=await pj("versions");}catch(e){c.innerHTML="<h3>Versi & pembaruan</h3><div class='m'>Gagal membaca: "+esc(e.message)+"</div><button class='s' id='npbX'>Tutup</button>";c.querySelector("#npbX").onclick=close;return;}
      b.textContent="NPB NYELL "+v.current;
      if(html){ /* tampilan kustom penuh (v1.74) */
        c.innerHTML=html+"<div style='text-align:right;margin-top:10px'><button class='s' id='npbX'>Tutup</button></div>";
        c.querySelector("#npbX").onclick=close;
        if(after)after(c);
        return;
      }
      var h="<h3>NPB NYELL — versi & pembaruan</h3><p>Versi aktif: <b>"+esc(v.current)+"</b>"+(v.custom?"":" (bawaan exe)")+"<br>Versi bawaan exe: "+esc(v.builtin)+"</p>";
      if(msg)h+="<div class='m'>"+esc(msg)+"</div>";
      h+="<p>Salin file pembaruan (.html / .zip) ke folder:<br><code>"+esc(v.updateDir)+"</code></p><button id='npbUp'>Pasang pembaruan sekarang</button>";
      /* v1.74: PEMBARUAN OTOMATIS DARI REPO GITHUB (permintaan: aplikasi
         mengambil pembaruan dari repo github) — kotak alamat + tombol cek. */
      var gr=(ghStore().repo)||"";
      h+="<h4 style='margin:14px 0 4px'>Pembaruan otomatis dari repo GitHub</h4>";
      h+="<div style='margin:4px 0'><input id='npbGhRepo' placeholder='mis. https://github.com/USER/Bli' value='"+esc(gr)+"' style='width:70%;padding:5px 8px;border:1px solid #bbb;border-radius:6px;font:13px system-ui'></div>";
      h+="<div style='margin:4px 0'><button class='s' id='npbGhCheck'>CEK PEMBARUAN GITHUB</button> <span style='font-size:12px;color:#555'>repo PUBLIC; versi dari dist/VERSION.txt; paket dari dist/Bli-update.zip</span></div>";
      /* v1.99: pintu manual ke pemeriksaan APLIKASI PENDUKUNG — spanduk
         deteksi otomatis hanya muncul saat ada alat BARU yang kurang, maka
         butuh tempat membukanya lagi kapan pun (cek ulang / pasang alat
         yang kurang lewat tombol PASANG SEKARANG). */
      h+="<div style='margin:4px 0'><button class='s' id='npbDetCek'>CEK APLIKASI PENDUKUNG</button> <span style='font-size:12px;color:#555'>WebView2 / VC++ Redist / Rust / Git</span></div>";
      h+="<h4 style='margin:14px 0 4px'>Kembalikan versi sebelumnya</h4>";
      if(!v.backups.length&&!v.custom)h+="<div>Belum ada cadangan versi.</div>";else{
        h+="<table>";
        v.backups.forEach(function(x){h+="<tr><td>"+esc(x.version)+"</td><td>"+esc(x.time)+"</td><td><button class='s' data-rb='"+esc(x.name)+"'>Kembalikan</button></td></tr>";});
        if(v.custom)h+="<tr><td colspan='2'>Versi bawaan exe ("+esc(v.builtin)+")</td><td><button class='s' data-rb='__bawaan__'>Kembalikan</button></td></tr>";
        h+="</table>";
      }
      /* v1.16: bagian & tombol "Batasi cadangan pembaruan" DIHAPUS —
         penghapusan cadangan terlama kini SEYAP otomatis setiap pembaruan
         terpasang; tidak ada lagi pemberitahuan maupun tombol manual. */
      h+="<div style='text-align:right;margin-top:10px'><button class='s' id='npbX'>Tutup</button></div>";
      c.innerHTML=h;
      c.querySelector("#npbX").onclick=close;
      c.querySelector("#npbUp").onclick=async function(){
        /* v1.87: persetujuan Telegram (TOMBOL APPROVE/REJECT — tanpa
           input kode) hanya menggerbangi OPERATOR. Admin yang login
           memasang pembaruan LANGSUNG (permintaan pemilik); operator:
           pesan ber-tombol dikirim otomatis ke Telegram pemilik,
           setelah APPROVE ditekan aplikasi memasang dan mulai ulang
           OTOMATIS. */
        var s=npbSess(),admin=!!(s&&s.r==="admin");
        if(!admin){
          var st=null;try{st=await pj("otp/status");}catch(eOtp){}
          if(st&&st.enabled){
            npbPanelPersetujuan(c,"Persetujuan Telegram — pembaruan dari folder update\\",
              "Pemasangan file pembaruan dari folder update\\ menunggu persetujuan pemilik: pesan ber-TOMBOL APPROVE/REJECT dikirim otomatis ke Telegram — tekan tombolnya, lalu aplikasi memasang pembaruan dan mulai ulang OTOMATIS.",
              {dari:v.current,ke:""},
              async function(){var r=await pj("update/apply",{role:(s&&s.r)||""});npbSelesaiPasang(r,null);});
            return;
          }
        }
        try{var r=await pj("update/apply",{role:(s&&s.r)||""});
          if(r.status==="installed"){
            /* v1.16: begitu pembaruan terpasang (cadangan versi lama otomatis
               tersimpan di folder backup), cadangan terlama LANGSUNG dihapus
               sampai tersisa 10 terbaru — SEYAP: tanpa pesan, tanpa dialog,
               tanpa konfirmasi, tanpa pemberitahuan apa pun. Bila exe masih
               lama (penghapusan butuh dialog folder), pembersihan dilewati
               diam-diam. */
            try{await window.npbPruneSilent();}catch(eP){}
            if(confirm("Pembaruan terpasang ("+r.oldVersion+" -> "+r.newVersion+").\nMulai ulang aplikasi sekarang?"))await pj("restart");
            else render("Terpasang: "+r.newVersion+". Berlaku setelah aplikasi dibuka ulang.");
          }
          else if(r.status==="rejected")render("Pembaruan DITOLAK: "+((r.rejected||[]).join("; ")||r.error||"")+" (file dipindah ke update\\ditolak)");
          else render("Tidak ada file pembaruan di folder update.");
        }catch(e){render("Gagal: "+e.message);}
      };
      Array.prototype.forEach.call(c.querySelectorAll("[data-rb]"),function(bt){bt.onclick=async function(){
        if(!confirm("Kembalikan ke versi ini? Aplikasi akan dimulai ulang (versi sekarang dicadangkan dulu)."))return;
        try{await pj("rollback",{name:bt.getAttribute("data-rb")});await pj("restart");}catch(e){render("Gagal: "+e.message);}
      };});
      /* v1.74: tombol CEK PEMBARUAN GITHUB */
      var gc=c.querySelector("#npbGhCheck");
      if(gc)gc.onclick=function(){ghCheck();};
      /* v1.99: tombol CEK APLIKASI PENDUKUNG — buka spanduk deteksi
         (paksa=true: pemeriksaan ulang + tampil apa pun hasilnya). */
      var dc=c.querySelector("#npbDetCek");
      if(dc)dc.onclick=function(){close();if(window.__NPB_DETEKSI_CEK__)window.__NPB_DETEKSI_CEK__();};
    }
    var NPB_KEEP=10;
    /* v1.16: inti pembatasan cadangan — SEYAP 100%. Dijalankan otomatis TEPAT
       SETELAH pembaruan terpasang (begitu cadangan versi lama tersimpan,
       cadangan terlama langsung dihapus sampai tersisa 10 terbaru).
       TANPA pesan, TANPA dialog folder, TANPA konfirmasi, TANPA pemberitahuan.
       Lokasi folder backup: di sebelah NPB NYELL.exe (folder aplikasi).
       Host v1.15 menjawab pick("src") dengan folder APLIKASI secara langsung,
       sehingga folder backup dijangkau lewat subjalur "backup/...". Bila host
       masih lama (dialog muncul sekali dan pengguna memilih folder backup),
       isi folder langsung dipakai — dua-duanya didukung di bawah.
       Menghapus cadangan versi (app-…) dan paket terpasang (update-terpasang-…)
       yang lebih lama sampai tersisa 10 terbaru; berkas lain tidak disentuh.
       Parameter dirPre (v1.16): hasil pick yang sudah diterima — dipakai
       npbPruneSilent agar penghapusan tidak membuka dialog. */
    window.npbPruneRun=async function(say,dirPre){
      var sebut=function(t){if(say)say(t);};
      if(!(window.__NPB&&window.__NPB.pick)){sebut("Hanya tersedia di dalam NPB NYELL.exe.");return null;}
      var dir=dirPre;
      if(!dir){
        try{dir=await window.__NPB.pick("src");}
        catch(e){sebut(e&&e.name==="AbortError"?"":"Dialog folder gagal dibuka.");return null;}
      }
      /* Tentukan lokasi isi folder backup: subjalur "backup" (exe v1.15 — root = folder aplikasi)
         atau root langsung (exe lama — root = folder backup pilihan pengguna). */
      var base="",items=null;
      var adaB=(x)=>{var nm=(x&&x.name)||"";return /^app-[0-9A-Za-z-]+$/.test(nm)||nm.indexOf("update-terpasang-")===0;};
      try{
        var st=await pj("fs/stat",{root:dir.root,path:"backup"});
        var rootItems=[];
        try{rootItems=await pj("fs/list",{root:dir.root,path:""});}catch(eL){}
        var adaRoot=rootItems.some(adaB);
        if(st&&st.exists&&st.kind==="directory"){
          var sub=await pj("fs/list",{root:dir.root,path:"backup"});
          var adaSub=sub.some(adaB);
          if(adaSub||!adaRoot){base="backup";items=sub;}
          else{items=rootItems;}
        }else{items=rootItems;}
      }catch(e){
        try{items=await pj("fs/list",{root:dir.root,path:""});}
        catch(e2){sebut("Gagal membaca folder backup: "+((e2&&e2.message)||e2));return null;}
      }
      var versi=[],paket=[],lain=0,i;
      for(i=0;i<items.length;i++){var nm=(items[i]&&items[i].name)||"";
        if(/^app-[0-9A-Za-z-]+$/.test(nm))versi.push(nm);
        else if(nm.indexOf("update-terpasang-")===0)paket.push(nm);
        else lain++;
      }
      if(!versi.length&&!paket.length){
        sebut(items.length?"Folder backup tidak berisi cadangan versi (folder app-… / file update-terpasang-…) — tidak ada yang dihapus.":"Folder backup masih kosong — belum ada cadangan. Tidak ada yang dihapus.");
        return {gone:0,gagal:0,lain:lain,msg:"Belum ada cadangan yang perlu dihapus."};
      }
      versi.sort();versi.reverse();   /* terbaru dulu (nama memuat tanggal-jam) */
      paket.sort();paket.reverse();
      var delV=versi.slice(NPB_KEEP),delP=paket.slice(NPB_KEEP);
      if(!delV.length&&!delP.length){
        sebut("Cadangan sudah "+NPB_KEEP+" atau kurang — tidak ada yang dihapus.");
        return {gone:0,gagal:0,lain:lain,msg:"Cadangan sudah "+NPB_KEEP+" atau kurang — tidak ada yang dihapus."};
      }
      sebut("Menghapus "+(delV.length+delP.length)+" cadangan terlama otomatis…");
      var gone=0,gagal=0;
      async function hapus(nm){try{await pj("fs/remove",{root:dir.root,path:base?base+"/"+nm:nm,recursive:true});gone++;}catch(e2){gagal++;}}
      for(i=0;i<delV.length;i++)await hapus(delV[i]);
      for(i=0;i<delP.length;i++)await hapus(delP[i]);
      var pesan="Cadangan dibatasi otomatis: "+gone+" item terlama dihapus (sisakan "+NPB_KEEP+" terbaru)"+(gagal?", "+gagal+" gagal dihapus — coba lagi nanti":"")+".";
      if(lain)pesan+=" ("+lain+" berkas lain tidak disentuh.)";
      sebut(pesan);
      return {gone:gone,gagal:gagal,lain:lain,msg:pesan};
    };
    /* v1.16: penghapusan cadangan SEYAP — dipakai otomatis setelah pembaruan
       terpasang. TANPA pemberitahuan, TANPA dialog. Bila exe masih lama
       (pemilihan folder masih membuka dialog Windows dan tidak selesai dalam
       2,5 detik), pembersihan DILEWATI diam-diam dan tidak dicoba lagi pada
       sesi ini — tidak ada dialog yang mengganggu, cadangan tetap aman dan
       pembersihan berjalan sendiri begitu exe v1.15+ dipasang. */
    var npbSilentPickOK=null;
    window.npbPruneSilent=async function(){
      if(!(window.__NPB&&window.__NPB.pick))return null;
      if(npbSilentPickOK===false)return null;
      var selesai=false,timer=null;
      var dir=await Promise.race([
        window.__NPB.pick("src").then(function(d){selesai=true;return d;}).catch(function(){selesai=true;return null;}),
        new Promise(function(res){timer=setTimeout(function(){if(!selesai)res(null);},2500);})
      ]);
      clearTimeout(timer);
      if(!dir){if(!selesai)npbSilentPickOK=false;return null;}
      npbSilentPickOK=true;
      try{return await window.npbPruneRun(null,dir);}catch(eP){return null;}
    };
    b.onclick=function(){box.style.display="flex";render();};
    pj("versions").then(function(v){b.textContent="NPB NYELL "+v.current;}).catch(function(){});

    /* ============ v1.83/v1.84: OTP TELEGRAM — PERSETUJUAN PEMBARUAN ========
       Permintaan pemilik: pembaruan versi aplikasi yang dipasang OPERATOR
       hanya boleh jalan setelah DISETUJUI lewat kode OTP yang masuk ke
       Telegram pemilik. Alur operator: ada pembaruan -> klik update ->
       panel OTP MINTA OTP -> kode dikirim ke Telegram pemilik ->
       masukkan 6 digit -> host memverifikasi -> aplikasi MENG-UPDATE
       DIRINYA SENDIRI dan mulai ulang OTOMATIS (tanpa konfirmasi tambahan).
       v1.84: ADMIN (sesi login role admin) TIDAK diminta OTP — memasang
       langsung. Dipakai oleh dua pintu: pemasangan manual (folder
       update\) dan pembaruan otomatis dari repo GitHub. Pembaruan
       operator tanpa OTP ditolak HOST (403) selama fitur aktif; panel
       pengaturan token bot + chat id kini hanya ada di jendela
       PENGATURAN (tombol khusus admin di menu AKUN). */
    function npbSess(){try{return JSON.parse(sessionStorage.getItem("npb_session_v1")||"null");}catch(e){return null;}}
    function npbUserLabel(){
      var s=npbSess();
      if(!s)return "(belum login)";
      return (s.n||s.u)+" ("+(s.r==="admin"?"admin":"operator")+")";
    }
    /* Hasil pemasangan (alur persetujuan tombol): begitu tombol APPROVE
       ditekan & terpasang, aplikasi memulai ulang SENDIRI — inti fitur
       "update otomatis setelah approve". */
    async function npbSelesaiPasang(r,say){
      if(r.status==="installed"){
        var pesan="Terpasang: "+r.oldVersion+" -> "+r.newVersion+(r.exeUpdated?" (host exe ikut diganti)":"");
        if(say)say(pesan+" \u2014 memulai ulang otomatis…");
        try{await window.npbPruneSilent();}catch(eP){}
        render(null,"<h3>Persetujuan diterima \u2014 pembaruan terpasang</h3><div class='m'>"+esc(pesan)+"\nAplikasi memulai ulang sendiri…</div>",function(){
          setTimeout(function(){try{pj("restart");}catch(e){}},600);
        });
      }else if(r.status==="rejected"){
        var a1="Pembaruan DITOLAK: "+((r.rejected||[]).join("; ")||r.error||"")+" (file dipindah ke update\\ditolak)";
        if(say)say(a1);
        render(a1);
      }else{
        if(say)say("Tidak ada file yang terpasang \u2014 periksa folder update\\ / isi repo / log aplikasi.");
        render("Tidak ada file pembaruan yang terpasang.");
      }
    }
    /* Panel persetujuan Telegram (satu untuk semua pintu pembaruan) —
       v1.87: TANPA INPUT KODE. Permintaan pemilik: "UNTUK OTP JANGAN
       DIBUAT INPUT, BUAT PESAN PADA TELEGRAM HANYA TOMBOL APPROVE/
       REJECT". Alur: panel terbuka -> pesan ber-TOMBOL APPROVE/REJECT
       DIKIRIM OTOMATIS ke Telegram pemilik -> panel hanya MENUNGGU
       (polling otp/status) -> pemilik menekan APPROVE -> pembaruan
       dipasang OTOMATIS + aplikasi mulai ulang; REJECT -> dibatalkan. */
    function npbPanelPersetujuan(box,judul,keterangan,ctx,aksiLanjut){
      var h="<h4 style='margin:14px 0 4px'>"+judul+"</h4><div class='m'>"+keterangan+"</div>";
      h+="<div id='npbOtpInfo' class='m' style='display:none'></div>";
      h+="<div style='display:flex;gap:6px;margin-top:8px;flex-wrap:wrap;align-items:center'>";
      h+="<button id='npbOtpUlang' class='s'>KIRIM ULANG KE TELEGRAM</button></div>";
      h+="<div style='text-align:right;margin-top:6px'><button class='s' id='npbOtpBatal'>Batal</button></div>";
      box.innerHTML=h;
      var info=box.querySelector("#npbOtpInfo");
      var ulang=box.querySelector("#npbOtpUlang");
      var timer=null,selesai=false;
      function say(t,ok){info.style.display="block";info.textContent=t;info.style.background=ok?"#e8f8ee":"#fdeaea";}
      function stop(){selesai=true;if(timer){clearInterval(timer);timer=null;}}
      function tolak(){say("DITOLAK pemilik lewat tombol REJECT di Telegram \u2014 pembaruan tidak dipasang.",false);stop();ulang.style.display="";}
      async function pantau(){
        try{
          var st=await pj("otp/status");
          if(selesai)return;
          if(st.pending&&st.status==="approved"){
            stop();say("DISETUJUI pemilik (tombol APPROVE) \u2014 memasang pembaruan…",true);
            aksiLanjut();
          }else if(st.pending&&st.status==="rejected"){tolak();}
          else if(!st.pending){stop();say("Persetujuan kedaluwarsa \u2014 klik KIRIM ULANG untuk minta lagi.",false);ulang.style.display="";}
        }catch(e){/* host lama tanpa status -> terus menunggu */}
      }
      async function kirim(){
        if(selesai)return;
        ulang.style.display="none";
        try{
          var r=await pj("otp/request",{user:npbUserLabel(),fromVersion:(ctx&&ctx.dari)||"",toVersion:(ctx&&ctx.ke)||""});
          say("Pesan ber-tombol APPROVE/REJECT dikirim ke Telegram "+(r.sentTo||"")+" \u2014 TIDAK ADA KODE untuk diketik: cukup tekan salah satu tombol di Telegram. Berlaku "+(r.expiresInSeconds||300)+" detik…",true);
          if(timer)clearInterval(timer);
          timer=setInterval(pantau,2000);
        }catch(e){
          say((e&&e.message)||String(e),false);
          ulang.style.display="";
        }
      }
      box.querySelector("#npbOtpBatal").onclick=function(){stop();render();};
      ulang.onclick=function(){kirim();};
      kirim();   /* pesan dikirim OTOMATIS begitu pintu pembaruan dibuka */
    }
    /* Pengaturan persetujuan Telegram (v1.84: jendela PENGATURAN
       tersendiri — tombol khusus ADMIN di menu AKUN; panel ini DIHAPUS
       dari jendela versi agar operator tidak melihat pengaturan sama
       sekali). Hanya ADMIN dapat menyimpan; host juga mengunci: permintaan
       non-admin ditolak 403, dan mengubah konfigurasi yang SUDAH aktif
       butuh persetujuan tombol APPROVE di Telegram (v1.87 — tanpa input
       kode; mencegah operator mematikan proteksi). */
    async function npbRenderOtp(el){
      var st;try{st=await pj("otp/status");}catch(e){el.innerHTML="<div class='m'>Gagal membaca status persetujuan: "+esc(e.message)+"</div>";return;}
      var s=npbSess(),admin=!!(s&&s.r==="admin");
      var h="";
      if(st.enabled){
        h+="<div class='m' style='background:#e8f8ee'>AKTIF \u2014 pembaruan operator menunggu tombol <b>APPROVE</b> di Telegram: chat <b>"+esc(st.chatId)+"</b>, bot <code>"+esc(st.botTokenMasked)+"</code>.</div>";
      }else{
        h+="<div class='m'>NONAKTIF \u2014 semua pengguna bisa memasang pembaruan tanpa persetujuan. Isi token bot &amp; chat id lalu SIMPAN.</div>";
      }
      h+="<div style='margin:6px 0 4px;font-size:12px;color:#555;line-height:1.5'>Cara: buat bot lewat <b>@BotFather</b>, ambil chat id dari <b>@userinfobot</b>, isi keduanya \u2192 SIMPAN \u2192 UJI KIRIM.</div>";
      if(admin){
        h+="<div style='display:flex;gap:6px;flex-wrap:wrap;align-items:center'>";
        h+="<input id='npbOtgTok' placeholder='token bot (mis. 123456:AAHx…)' style='flex:1 1 220px;padding:5px 8px;border:1px solid #bbb;border-radius:6px;font:13px system-ui'>";
        h+="<input id='npbOtgChat' placeholder='chat id (mis. 123456789)' style='width:180px;padding:5px 8px;border:1px solid #bbb;border-radius:6px;font:13px system-ui'>";
        h+="<button class='s' id='npbOtgSave'>SIMPAN</button><button class='s' id='npbOtgTest'>UJI KIRIM</button></div>";
        h+="<div id='npbOtgMsg' class='m' style='display:none'></div>";
      }else{
        h+="<div style='font-size:12px;color:#888'>Pengaturan hanya dapat diubah oleh ADMIN.</div>";
      }
      el.innerHTML=h;
      if(!admin)return;
      var msg=el.querySelector("#npbOtgMsg");
      function say(t,ok){msg.style.display="block";msg.textContent=t;msg.style.background=ok?"#e8f8ee":"#fdeaea";}
      var tokI=el.querySelector("#npbOtgTok"),chatI=el.querySelector("#npbOtgChat");
      if(st.botTokenMasked)tokI.placeholder=st.botTokenMasked+" (terpasang \u2014 isi baru untuk mengganti)";
      if(st.chatId)chatI.value=st.chatId;
      function simpan(){return pj("otp/config",{botToken:(tokI.value||"").trim(),chatId:(chatI.value||"").trim(),role:"admin"});}
      var simpanBtn=el.querySelector("#npbOtgSave"),setujuRow=null;
      /* v1.87: mengubah konfigurasi yang SUDAH aktif butuh tombol APPROVE
         di Telegram — TANPA input kode: klik MINTA PERSETUJUAN, host
         mengirim pesan ber-tombol; setelah APPROVE ditekan, host otomatis
         menyetujui klik SIMPAN LAGI berikutnya. */
      function mintaPersetujuan(){
        if(setujuRow)return;
        setujuRow=document.createElement("div");
        setujuRow.style.cssText="display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin-top:6px";
        setujuRow.innerHTML="<button class='s' id='npbOtgMinta'>MINTA PERSETUJUAN DI TELEGRAM</button>"+
          "<button id='npbOtgSimpan2'>SIMPAN LAGI</button>"+
          "<span style='font-size:12px;color:#555'>tekan APPROVE di Telegram, lalu SIMPAN LAGI</span>";
        el.appendChild(setujuRow);
        setujuRow.querySelector("#npbOtgMinta").onclick=async function(){
          var b=this;b.disabled=true;
          try{
            var rr=await pj("otp/request",{user:npbUserLabel(),fromVersion:"",toVersion:"PENGATURAN"});
            say("Pesan ber-tombol APPROVE/REJECT dikirim ke Telegram "+(rr.sentTo||"")+" \u2014 tekan APPROVE di sana, lalu klik SIMPAN LAGI.",true);
          }catch(e2){say((e2&&e2.message)||String(e2),false);}
          b.disabled=false;
        };
        setujuRow.querySelector("#npbOtgSimpan2").onclick=async function(){
          var b=this;b.disabled=true;
          try{
            var r2=await simpan();
            say(r2.enabled?"Tersimpan \u2014 persetujuan Telegram AKTIF.":"Tersimpan \u2014 persetujuan Telegram NONAKTIF.",true);
            setTimeout(function(){npbRenderOtp(el);},700);
          }catch(e3){
            var nm=(e3&&e3.name)||"";
            say(nm==="OtpPending"?"Masih menunggu \u2014 tekan tombol APPROVE di Telegram dulu, lalu SIMPAN LAGI.":((e3&&e3.message)||String(e3)),false);
            b.disabled=false;
          }
        };
      }
      simpanBtn.onclick=async function(){
        simpanBtn.disabled=true;simpanBtn.textContent="MENYIMPAN…";
        try{
          var r=await simpan();
          say(r.enabled?"Tersimpan \u2014 persetujuan Telegram AKTIF: pembaruan operator kini menunggu tombol APPROVE.":"Tersimpan \u2014 persetujuan Telegram NONAKTIF.",true);
          setTimeout(function(){npbRenderOtp(el);},700);
        }catch(e){
          var nama=(e&&e.name)||"";
          if(nama==="OtpRequired"||nama==="OtpPending"||nama==="OtpRejected"){
            say("Klik MINTA PERSETUJUAN, tekan APPROVE di Telegram, lalu SIMPAN LAGI.",false);
            mintaPersetujuan();
          }else{
            say((e&&e.message)||String(e),false);
          }
          simpanBtn.disabled=false;simpanBtn.textContent="SIMPAN";
        }
      };
      var testBtn=el.querySelector("#npbOtgTest");
      testBtn.onclick=async function(){
        testBtn.disabled=true;testBtn.textContent="MENGIRIM…";
        try{await pj("otp/test",{role:"admin"});say("Pesan uji terkirim (memakai konfigurasi TERSIMPAN) \u2014 cek Telegram Anda.",true);}
        catch(e){say("Gagal: "+((e&&e.message)||e),false);}
        testBtn.disabled=false;testBtn.textContent="UJI KIRIM";
      };
    }

    /* ============ v1.84: JENDELA PENGATURAN — KHUSUS ADMIN ============
       Permintaan pemilik: tampilan pengaturan token bot + user id (chat
       id) Telegram (dulu menempel di jendela versi, terlihat semua
       pengguna) DIHAPUS dari sana dan dipindah ke jendela PENGATURAN
       tersendiri yang hanya bisa dibuka lewat tombol PENGATURAN di menu
       AKUN — tombol itu hanya muncul untuk admin yang login, dan host
       juga menolak permintaan non-admin (403 AdminOnly). */
    var sBox=document.createElement("div");
    sBox.id="npbSBox";
    sBox.innerHTML="<div class='c'>"+
      "<h3>PENGATURAN \u2014 Persetujuan Telegram</h3>"+
      "<div style='font-size:12px;color:#555;margin:2px 0 6px'>Khusus ADMIN.</div>"+
      "<div id='npbOtpBox'></div>"+
      "<h3 style='margin-top:16px'>HAPUS CACHE</h3>"+
      "<div style='font-size:12px;color:#555;margin:2px 0 6px'>Khusus ADMIN. Centang yang TIDAK boleh dihapus \u2014 sisanya dihapus bersih.</div>"+
      "<div style='text-align:left;margin:6px 0'><button id='npbCacheCleanBtn'>HAPUS CACHE SEKARANG</button></div>"+
      "<div id='npbCacheOut' style='font-size:12px;color:#333;margin-top:6px;white-space:pre-wrap'></div>"+
      "<div style='text-align:right;margin-top:10px'><button class='s' id='npbSBoxX'>Tutup</button></div></div>";
    document.body.appendChild(sBox);
    function tutupS(){sBox.style.display="none";}
    sBox.addEventListener("click",function(e){if(e.target===sBox)tutupS();});
    try{document.getElementById("npbSBoxX").onclick=tutupS;}catch(eS){}
    /* ============ v1.94: HAPUS CACHE — buka folder data, pilih yang
       TIDAK boleh dihapus, sisanya dihapus bersih + NOTIF % ============
       Permintaan pemilik: "fitur hapus cache tidak berjalan seperti yang
       saya bayangkan \u2014 buat fitur tersebut membuka folder data yang
       sebelumnya dipilih lalu memilih folder manakah yang tidak boleh
       dihapus, untuk sisanya langsung hapus bersih saja; berikan notif
       nya juga jika program masih berjalan menghapus sampah berapa %
       proses berjalan".
       - Tombol membuka FOLDER DATA UTAMA yang sebelumnya dipilih
         (root "main" di config host) dan menampilkan isi foldernya
         sebagai daftar centang: YANG DICENTANG = TIDAK BOLEH DIHAPUS,
         yang tidak dicentang dihapus bersih beserta isinya.
       - Pembersihan berjalan di LATAR (thread host); NOTIF kiri-bawah
         menampilkan PERSENTASE yang maju per file (poll 300 ms ke
         /api/cache/progress) sampai SELESAI + ringkasan. */
    var cacheDlg=null,cacheToast=null,cacheTimer=null,cacheGagal=0;
    function cacheFmtByte(n){
      n=Number(n)||0;
      if(n>=1073741824)return (n/1073741824).toFixed(2)+" GB";
      if(n>=1048576)return (n/1048576).toFixed(1)+" MB";
      if(n>=1024)return Math.round(n/1024)+" KB";
      return n+" B";
    }
    function cacheTutupDlg(){if(cacheDlg)cacheDlg.style.display="none";}
    function cacheDlgKlikLuar(e){if(e.target===cacheDlg)cacheTutupDlg();}
    async function cacheBuka(){
      var s=npbSess();
      if(!s||s.r!=="admin"){alert("Hapus cache hanya dapat dibuka oleh ADMIN.");return;}
      if(!cacheDlg){cacheDlg=document.createElement("div");cacheDlg.id="npbCacheDlg";document.body.appendChild(cacheDlg);}
      cacheDlg.removeEventListener("click",cacheDlgKlikLuar);
      cacheDlg.addEventListener("click",cacheDlgKlikLuar);
      cacheDlg.style.display="flex";
      cacheDlg.innerHTML="<div class='c'><h3>HAPUS CACHE</h3><div class='m'>Membuka folder data yang sebelumnya dipilih\u2026</div></div>";
      var pv;
      try{pv=await pj("cache/preview",{role:"admin"});}
      catch(e){
        cacheDlg.innerHTML="<div class='c'><h3>HAPUS CACHE</h3><div class='m'>Gagal membaca folder data: "+esc((e&&e.message)||e)+"</div><div style='text-align:right'><button class='s' id='npbCacheX1'>Tutup</button></div></div>";
        try{cacheDlg.querySelector("#npbCacheX1").onclick=cacheTutupDlg;}catch(eX){}
        return;
      }
      var h="<div class='c'><h3>HAPUS CACHE \u2014 pilih yang TIDAK boleh dihapus</h3>";
      if(pv.ada){
        h+="<div style='font-size:12px;color:#555;margin:2px 0 6px'>Folder data: <b>"+esc(pv.folder)+"</b><br>Yang TIDAK dicentang akan <b>DIHAPUS PERMANEN</b>.</div>"+
          "<div style='margin:4px 0'><a href='#' id='npbCacheAll' style='font-size:12px'>centang semua</a> \u00b7 <a href='#' id='npbCacheNone' style='font-size:12px'>kosongkan semua</a> \u00b7 <span id='npbCacheSum' style='font-size:12px;color:#333'></span></div>"+
          "<ul class='daftar' id='npbCacheList'>";
        (pv.entri||[]).forEach(function(it){
          h+="<li><input type='checkbox' checked><span style='flex:1'>"+esc(it.nama)+"</span><span class='meta'>"+(it.jenis==="folder"?((it.file||0)+" file, "):"")+cacheFmtByte(it.byte)+"</span></li>";
        });
        h+="</ul>";
      }else{
        h+="<div class='m'>Belum ada folder data \u2014 pilih dulu di layar login. Sampah aplikasi tetap bisa dibersihkan di bawah.</div>";
      }
      h+="<label style='display:block;margin:10px 0 4px;font-size:13px'><input type='checkbox' id='npbCacheJunk' checked> Bersihkan juga sampah aplikasi (cadangan terbaru dipertahankan)</label>"+
        "<div class='m' style='background:#fff4f4'>Peringatan: yang tidak dicentang dihapus permanen.</div>"+
        "<div id='npbCacheOutD' style='font-size:12px;color:#333;margin-top:6px;white-space:pre-wrap'></div>"+
        "<div style='text-align:right;margin-top:10px'><button class='s' id='npbCacheBatal'>Batal</button> <button class='bahaya' id='npbCacheGo'>HAPUS</button></div></div>";
      cacheDlg.innerHTML=h;
      try{cacheDlg.querySelector("#npbCacheBatal").onclick=cacheTutupDlg;}catch(eB){}
      var sumEl=cacheDlg.querySelector("#npbCacheSum");
      function perbaruiSum(){
        var boxes=cacheDlg.querySelectorAll("#npbCacheList input[type=checkbox]");
        var lindung=0,hapus=0,byteH=0;
        (pv.entri||[]).forEach(function(it,i){
          var bx=boxes[i];
          if(bx&&bx.checked)lindung++;else{hapus++;byteH+=(it.byte||0);}
        });
        if(sumEl)sumEl.textContent="dilindungi "+lindung+" \u00b7 akan dihapus "+hapus+" ("+cacheFmtByte(byteH)+")";
        var go=cacheDlg.querySelector("#npbCacheGo");
        if(go)go.textContent=hapus?("HAPUS "+hapus+" ITEM YANG TIDAK DICENTANG"):"HAPUS SAMPAH APLIKASI";
      }
      var listEl=cacheDlg.querySelector("#npbCacheList");
      if(listEl)listEl.addEventListener("change",perbaruiSum);
      var allB=cacheDlg.querySelector("#npbCacheAll"),noneB=cacheDlg.querySelector("#npbCacheNone");
      if(allB)allB.onclick=function(e){e.preventDefault();cacheDlg.querySelectorAll("#npbCacheList input[type=checkbox]").forEach(function(bx){bx.checked=true;});perbaruiSum();};
      if(noneB)noneB.onclick=function(e){e.preventDefault();cacheDlg.querySelectorAll("#npbCacheList input[type=checkbox]").forEach(function(bx){bx.checked=false;});perbaruiSum();};
      perbaruiSum();
      var go=cacheDlg.querySelector("#npbCacheGo");
      if(go)go.onclick=async function(){
        var keep=[],hapusNama=[];
        var boxes=cacheDlg.querySelectorAll("#npbCacheList input[type=checkbox]");
        (pv.entri||[]).forEach(function(it,i){
          var bx=boxes[i];
          if(bx&&bx.checked)keep.push(it.nama);else hapusNama.push(it.nama);
        });
        var junkEl=cacheDlg.querySelector("#npbCacheJunk");
        var junk=!!(junkEl&&junkEl.checked);
        if(!hapusNama.length&&!junk){alert("Tidak ada yang dihapus: semua item dilindungi.");return;}
        var konfirm="Hapus sekarang?\n\n";
        if(hapusNama.length)konfirm+="DIHAPUS ("+hapusNama.length+" item):\n  - "+hapusNama.join("\n  - ")+"\n";
        konfirm+=junk?"\nTermasuk sampah aplikasi.":"\nSampah aplikasi tidak disertakan.";
        konfirm+="\n\nYang dihapus tidak bisa dikembalikan.";
        if(!confirm(konfirm))return;
        go.disabled=true;go.textContent="MEMULAI\u2026";
        try{
          await pj("cache/clean",{role:"admin",keep:keep,sampahAplikasi:junk});
          cacheTutupDlg();
          cacheNotifMulai();
        }catch(e){
          alert("Gagal memulai pembersihan: "+((e&&e.message)||e));
          go.disabled=false;perbaruiSum();
        }
      };
    }
    /* NOTIF progres \u2014 "jika program masih berjalan menghapus sampah,
       berapa % proses berjalan" (poll /api/cache/progress tiap 300 ms). */
    function cacheNotifMulai(){
      if(!cacheToast){cacheToast=document.createElement("div");cacheToast.id="npbCacheToast";document.body.appendChild(cacheToast);}
      cacheToast.style.display="block";
      cacheToast.innerHTML="<div style='font-weight:700;color:#1f3b63'>\u2699 MENGHAPUS SAMPAH\u2026</div>"+
        "<div id='npbCacheBar'><div id='npbCacheBarIn'></div></div>"+
        "<div id='npbCacheTeks' style='font-size:12px;color:#444'>0% \u2014 menyiapkan\u2026</div>";
      if(cacheTimer){clearInterval(cacheTimer);cacheTimer=null;}
      cacheGagal=0;
      cacheTimer=setInterval(cachePoll,300);
      cachePoll();
    }
    async function cachePoll(){
      if(!cacheToast)return;
      var j;
      try{j=await pj("cache/progress",{role:"admin"});cacheGagal=0;}
      catch(e){
        cacheGagal++;
        if(cacheGagal>30&&cacheTimer){clearInterval(cacheTimer);cacheTimer=null;}
        return;
      }
      var bar=cacheToast.querySelector("#npbCacheBarIn"),teks=cacheToast.querySelector("#npbCacheTeks");
      if(j&&j.jalan){
        var p=Math.max(0,Math.min(100,Number(j.persen)||0));
        if(bar)bar.style.width=p+"%";
        if(teks)teks.textContent=p+"% \u2014 "+(j.fase==="data"?"folder data":"sampah aplikasi")+(j.item?(" \u2014 "+j.item):"")+" \u00b7 "+(j.hapusFile||0)+" file, "+cacheFmtByte(j.bebasByte||0)+" dibebaskan"+(j.dilewati?(" \u00b7 "+j.dilewati+" dilewati"):"");
        return;
      }
      /* selesai \u2014 ringkasan + auto-tutup */
      if(cacheTimer){clearInterval(cacheTimer);cacheTimer=null;}
      var hasil=(j&&j.hasil)||{};
      var baris=[];
      (hasil.kategori||[]).forEach(function(k){
        if(!k.file&&!k.folder&&!k.dilewati)return;
        baris.push(k.nama+": "+(k.file||0)+" file"+(k.folder?(", "+k.folder+" folder"):"")+" ("+cacheFmtByte(k.byte||0)+")"+(k.dilewati?(" \u2014 "+k.dilewati+" terkunci dilewati"):""));
      });
      var ringkas="SELESAI \u2014 "+(hasil.totalFile||0)+" file, "+(hasil.totalFolder||0)+" folder, "+cacheFmtByte(hasil.totalByte||0)+" dibebaskan.";
      if(hasil.totalDilewati)ringkas+=" ("+hasil.totalDilewati+" file/folder terkunci dilewati \u2014 normal bila aplikasi sedang berjalan.)";
      cacheToast.innerHTML="<div style='font-weight:700;color:#2a8'>\u2713 SELESAI MENGHAPUS SAMPAH</div>"+
        "<div style='font-size:12px;color:#333;margin:4px 0'>"+esc(ringkas)+"</div>"+
        (baris.length?("<div style='font-size:11px;color:#777;white-space:pre-wrap'>"+esc(baris.join("\n"))+"</div>"):"")+
        "<div style='text-align:right;margin-top:6px'><button id='npbCacheTutup' style='font:600 12px system-ui;border:1px solid #bbb;background:#fff;color:#333;border-radius:7px;padding:5px 12px;cursor:pointer'>TUTUP</button></div>";
      var bt=cacheToast.querySelector("#npbCacheTutup");
      if(bt)bt.onclick=function(){cacheToast.style.display="none";};
      setTimeout(function(){if(cacheToast)cacheToast.style.display="none";},15000);
      var out=document.getElementById("npbCacheOut");
      if(out)out.textContent=ringkas+(baris.length?("\n"+baris.join("\n")):"");
    }
    var cacheBtn=document.getElementById("npbCacheCleanBtn");
    if(cacheBtn)cacheBtn.onclick=cacheBuka;
    window.npbOpenOtpSettings=function(){
      var s=npbSess();
      if(!s||s.r!=="admin"){alert("Pengaturan hanya dapat dibuka oleh ADMIN.");return;}
      sBox.style.display="flex";
      var ob=document.getElementById("npbOtpBox");
      if(ob)npbRenderOtp(ob);
    };

    /* ============ v1.74: PEMBARUAN OTOMATIS DARI REPO GITHUB ============
       (permintaan: "tolong perbaiki pada fitur update yang dimana
       aplikasi/program mengambil dari repo github")
       MASALAH v1.73 ke bawah: aplikasi tidak pernah MENGAMBIL pembaruan dari
       GitHub — pengguna harus mengunduh + menyalin file ke folder update\
       secara manual; alur push-ke-github.bat hanya membangun exe di Actions
       (artefak CI perlu login GitHub untuk diunduh).
       PENYELESAIAN: cek versi langsung dari repo GitHub, unduh paket zip,
       tulis ke folder update\, lalu pasang lewat "update/apply" yang
       sudah ada (cadangan + rollback tetap jalan).
       SALURAN UNDUH v1.96: unduhan pindah KE SISI HOST (endpoint
       "update/download") — host mengunci commit SHA lewat api.github.com
       (tanpa cache CDN), mengambil VERSION.txt + Bli-update.zip dari
       commit YANG SAMA, MEMVALIDASI versi di dalam zip sebelum menulis ke
       update\Bli-update.zip (cadangan raw/HEAD bila api.github.com
       dibatasi). Ini memperbaiki bug v1.95: frontend dulu mengunduh
       raw/HEAD/dist/Bli-update.zip sendiri — saat VERSION.txt sudah baru
       tetapi zip masih lama (CI belum selesai / cache CDN), zip basi
       ditulis mentah-mentah lalu DITOLAK host dengan pesan "versi sama
       dengan yang sedang aktif". Cek versi untuk tampilan tetap memakai
       raw/HEAD (CORS "*" aman utk WebView2 localhost). */
    var GH_KEYS="npbGhRepo",GH_STORE="npbGhState";
    function ghNorm(url){
      /* terima: https://github.com/USER/REPO(.git) / USER/REPO / nama repo saja */
      var s=String(url||"").trim();
      if(!s)return "";
      s=s.replace(/^git@github\.com:/i,"https://github.com/").replace(/\.git\/?$/i,"").replace(/\/+$/,"");
      var m=s.match(/github\.com\/([^\/\s?#]+)\/([^\/\s?#]+)/i);
      if(m)return (m[1]+"/"+m[2]).toLowerCase();
      if(/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(s))return s.toLowerCase();
      return "";
    }
    function ghStore(){
      try{return JSON.parse(localStorage.getItem(GH_KEYS)||"null")||{};}catch(e){return {};}
    }
    function ghSave(o){try{localStorage.setItem(GH_KEYS,JSON.stringify(o));}catch(e){}}
    /* bandingkan versi semver sederhana: v1.9 < v1.74; hasil >0 = a lebih baru */
    function ghVerCmp(a,b){
      var pa=String(a||"").replace(/^v/i,"").split(/[.]/),pb=String(b||"").replace(/^v/i,"").split(/[.]/);
      for(var i=0;i<Math.max(pa.length,pb.length);i++){
        var x=parseInt(pa[i],10)||0,y=parseInt(pb[i],10)||0;
        if(x!==y)return x-y;
      }
      return 0;
    }
    /* baca versi paket di repo (untuk tampilan): dist/VERSION.txt atau
       update/VERSION.txt — via raw/HEAD (cache:no-store). Unduhan paket
       sendiri kini di sisi host yang mengunci commit SHA (lihat
       ghUnduhPaket) sehingga tampilan dan paket tidak akan bentrok. */
    async function ghFetchRepoVer(repo){
      var paths=["dist/VERSION.txt","update/VERSION.txt"];
      for(var i=0;i<paths.length;i++){
        try{
          var r=await fetch("https://raw.githubusercontent.com/"+repo+"/HEAD/"+paths[i],{cache:"no-store"});
          if(r.ok){var t=(await r.text()).trim();if(/^v?\d+(\.\d+)*$/i.test(t))return {ver:t.replace(/^v/i,""),via:"raw"};}
        }catch(e){}
      }
      return null;
    }
    /* v1.98: cek versi lewat HOST (endpoint update/check) — kunci commit
       SHA lewat api.github.com sehingga versi SELALU segar (raw/HEAD bisa
       tersaji salinan lama dari cache CDN). Bila host exe masih versi
       lama (endpoint belum ada), jatuh kembali ke raw/HEAD frontend. */
    async function ghFetchVer(repo){
      try{
        var c=await pj("update/check",{repo:repo});
        if(c&&c.ok&&c.repoVersion)return {ver:String(c.repoVersion).replace(/^v/i,""),via:"host"};
      }catch(e){}
      return await ghFetchRepoVer(repo);
    }
    /* v1.98: notif kecil "PEMBARUAN TERSEDIA" (pojok kanan-bawah) hasil
       cek otomatis — klik = buka jendela versi; X / 60 detik = tutup. */
    var ghToastTimer=null;
    function ghToastTampil(ver){
      var t=document.getElementById("npbGhToast");
      if(!t){t=document.createElement("div");t.id="npbGhToast";document.body.appendChild(t);}
      t.innerHTML="&#11014; PEMBARUAN v"+esc(ver)+" TERSEDIA<small>Klik untuk membuka jendela pembaruan &amp; memasang</small><button class='x' title='Tutup notifikasi'>&times;</button>";
      t.style.display="block";
      t.onclick=function(ev){
        if(ev&&ev.target&&ev.target.className==="x"){t.style.display="none";return;}
        t.style.display="none";
        var vb=document.getElementById("npbVer");if(vb)vb.click();
      };
      if(ghToastTimer)clearTimeout(ghToastTimer);
      ghToastTimer=setTimeout(function(){t.style.display="none";},60000);
    }
    /* v1.98: CEK PEMBARUAN OTOMATIS saat aplikasi dibuka — pengguna tidak
       perlu menekan tombol apa pun untuk tahu ada versi baru (pemilik
       berkali-kali kena "aplikasi tidak mendeteksi versi terbaru").
       SENYAP: jalan ~6 detik setelah jendela versi siap, hanya bila repo
       pernah disimpan (npbGhRepo) DAN cek terakhir > 12 jam lalu (jaga
       jatah api.github.com 60 permintaan/jam per IP). Versi repo lebih
       baru -> notif PEMBARUAN TERSEDIA; sama/gagal -> TIDAK ada yang
       tampil (tidak pernah mengganggu pemakaian). */
    var GH_LAST="npbGhLastCheck",GH_JEDA=12*60*60*1000;
    async function ghAutoCheck(){
      var repo=ghNorm((ghStore().repo)||"");
      if(!repo)return;
      try{
        var last=parseInt(localStorage.getItem(GH_LAST)||"0",10)||0;
        if(Date.now()-last<GH_JEDA)return;
      }catch(e){}
      try{localStorage.setItem(GH_LAST,String(Date.now()));}catch(e){}
      try{
        var c=await pj("update/check",{repo:repo});
        if(c&&c.ok&&c.newer&&c.repoVersion)ghToastTampil(String(c.repoVersion).replace(/^v/i,""));
      }catch(e){/* senyap: cek otomatis tidak pernah mengganggu */}
    }
    /* v1.96: unduh + validasi paket pembaruan DI SISI HOST.
       Dulu frontend mengunduh raw/HEAD/dist/Bli-update.zip sendiri
       (dengan cadangan cdn.jsdelivr.net@HEAD yang sebenarnya bukan ref
       yang sah) — VERSION.txt bisa baru sementara zip masih lama sehingga
       paket basi dipasang lalu DITOLAK host ("versi sama dengan yang
       aktif"). Sekarang host yang mengunduh: kunci commit SHA lewat
       api.github.com (selalu segar), tarik VERSION.txt + zip dari commit
       YANG SAMA, periksa versi di dalam zip, baru tulis ke
       update\Bli-update.zip. Balasan: {version,size,via,sha}. */
    async function ghUnduhPaket(repo){
      return await pj("update/download",{repo:repo});
    }
    /* ----- cek versi GitHub + tawarkan pemasangan (v1.74) ----- */
    async function ghCheck(){
      var repo=ghNorm((ghStore().repo)||"");
      var inp=document.getElementById("npbGhRepo");
      if(inp){var iv=ghNorm(inp.value);if(iv)repo=iv;}
      if(!repo){render('Isi alamat repo GitHub dulu (mis. https://github.com/USER/Bli).');return;}
      var o=ghStore();o.repo=repo;ghSave(o);
      render("Memeriksa versi di repo "+repo+" ...");
      try{
        /* v1.98: cek lewat host dulu (SHA-pinned, selalu segar); fallback
           raw/HEAD frontend bila host masih versi lama. */
        var info=await ghFetchVer(repo);
        var cur="";
        try{var v=await pj("versions");cur=v.current;}catch(e){}
        if(!info){
          render('File versi tidak ditemukan di repo "'+repo+'". Pastikan: (1) repo PUBLIC (bukan private), (2) file <b>dist/VERSION.txt</b> (atau update/VERSION.txt) sudah di-push berisi nomor versi baru, mis. "1.74", (3) paket zip pembaruan ada di <b>dist/Bli-update.zip</b> (atau update/Bli-update.zip / Bli-update.zip). Alur unggah: jalankan push-ke-github.bat bila belum.');
          return;
        }
        var newer=ghVerCmp(info.ver,cur.replace(/^v/i,""))>0;
        var h="<h3>NPB NYELL — versi &amp; pembaruan</h3><div class='m'>";
        h+="Repo         : "+esc(repo)+"\n";
        h+="Versi repo   : "+esc(info.ver)+"\n";
        h+="Versi aktif  : "+esc(cur||"?")+"\n";
        h+=(newer?"STATUS: TERSEDIA pembaruan "+esc(info.ver)+" (lebih baru dari yang aktif).":"STATUS: SUDAH PALING BARU (aktif "+esc(cur||"?")+" &gt;= repo "+esc(info.ver)+").");
        h+="</div>";
        h+=newer?"<button id='npbGhPull'>⬇ UNDUH &amp; PASANG PEMBARUAN "+esc(info.ver)+"</button>":"<button class='s' id='npbGhPull'>Unduh paket repo (versi sama — host akan menolak bila nomor tidak naik)</button>";
        h+="<div id='npbGhMsg' class='m' style='display:none'></div>";
        render(null,h,function(c){
          var msg=c.querySelector("#npbGhMsg");
          function say(t){if(msg){msg.style.display="block";msg.textContent=t;}}
          var bt=c.querySelector("#npbGhPull");
          if(bt)bt.onclick=async function(){
            /* v1.87: persetujuan Telegram (TOMBOL — tanpa input kode) hanya
               untuk OPERATOR — admin memasang langsung tanpa persetujuan
               (permintaan pemilik). Operator: pesan ber-tombol APPROVE/
               REJECT dikirim otomatis ke Telegram pemilik -> setelah
               APPROVE ditekan: paket diunduh, dipasang, dan aplikasi
               mulai ulang OTOMATIS. */
            var sGh=npbSess(),adminGh=!!(sGh&&sGh.r==="admin");
            if(!adminGh){
              var st=null;try{st=await pj("otp/status");}catch(eOtp){}
              if(st&&st.enabled){
                npbPanelPersetujuan(c,"Persetujuan Telegram — pembaruan "+esc(info.ver)+" dari repo "+esc(repo),
                  "Pembaruan "+esc(info.ver)+" lebih baru dari versi aktif ("+esc(cur||"?")+"). Pesan ber-TOMBOL APPROVE/REJECT dikirim otomatis ke Telegram pemilik — setelah APPROVE ditekan: paket diunduh, dipasang, dan aplikasi mulai ulang OTOMATIS.",
                  {dari:cur,ke:info.ver},
                  async function(){
                    say("Mengunduh paket dari repo "+repo+" ... (host memeriksa versi paket)");
                    var d=await ghUnduhPaket(repo);
                    say("Paket "+d.version+" ("+Math.round(d.size/1024)+" KB) siap di update\\ — memasang ...");
                    var r=await pj("update/apply",{role:(sGh&&sGh.r)||""});
                    npbSelesaiPasang(r,say);
                  });
                return;
              }
            }
            bt.disabled=true;bt.textContent="Mengunduh ...";
            try{
              say("Mengunduh paket dari repo "+repo+" ... (host memeriksa versi paket)");
              var d=await ghUnduhPaket(repo);
              say("Paket "+d.version+" ("+Math.round(d.size/1024)+" KB) sudah di update\\Bli-update.zip. Memasang ...");
              var r=await pj("update/apply",{role:(sGh&&sGh.r)||""});
              if(r.status==="installed"){
                say("Terpasang: "+r.oldVersion+" -> "+r.newVersion+(r.exeUpdated?" (host exe ikut diganti)":""));
                try{await window.npbPruneSilent();}catch(eP){}
                if(confirm("Pembaruan dari GitHub terpasang ("+r.oldVersion+" -> "+r.newVersion+").\nMulai ulang aplikasi sekarang?"))await pj("restart");
                else render("Terpasang: "+r.newVersion+". Berlaku setelah aplikasi dibuka ulang.");
              }else if(r.status==="rejected"){
                say("Pembaruan DITOLAK: "+((r.rejected||[]).join("; ")||r.error||"")+" (file dipindah ke update\\ditolak)");
                bt.disabled=false;bt.textContent="COBA LAGI";
              }else{
                say("Tidak ada file yang terpasang — periksa isi repo (dist/Bli-update.zip) atau log aplikasi.");
                bt.disabled=false;bt.textContent="COBA LAGI";
              }
            }catch(e){say("Gagal: "+(e&&e.message||e));bt.disabled=false;bt.textContent="COBA LAGI";}
          };
        });
      }catch(e){render("Gagal memeriksa repo: "+(e&&e.message||e));}
    }
  }
  /* v1.98: selain memasang jendela versi (ui), jadwalkan CEK PEMBARUAN
     OTOMATIS ~6 detik setelah halaman siap — senyap, paling sering tiap
     12 jam, hanya bila repo GitHub pernah disimpan pengguna. */
  function uiBoot(){
    ui();
    setTimeout(function(){try{ghAutoCheck();}catch(e){}},6000);
  }
  if(document.readyState==="loading")document.addEventListener("DOMContentLoaded",uiBoot);else uiBoot();
})();
</script>
<script id="npbDeteksi">
/* ==================== NPB NYELL v1.99 — NOTIF DETEKSI SEKALI SAJA (LINTAS PEMBARUAN) + PASANG SEKARANG ====================
   Laporan pengguna: "setiap update notife tersebut muncul terus padahal
   sudah tersimpan di komputer riwayatnya, dan untuk install paksa jika
   tidak memiliki aplikasi yang dibutuhkan tidak bekerja / tidak mau
   menginstal otomatis". Perbaikan v1.99:
   - NOTIF SEKALI SAJA: spanduk deteksi kini hanya muncul bila ada alat
     BARU yang kurang (belum pernah dilaporkan). Setelah tampil, frontend
     memanggil /api/deteksi/ack — riwayat "sudah dibaca" TERSIMPAN di
     deteksi.json dan DIBAWA LINTAS PEMBARUAN APLIKASI, sehingga notif
     TIDAK muncul lagi setiap update / pembukaan untuk alat yang sama.
     (Dulu spanduk muncul kapan pun `!ok || !lengkap` — di PC tanpa
     rust/git berarti SETIAP pembukaan + setiap ganti versi.)
   - PEMASANGAN OTOMATIS YANG BENAR-BENAR JALAN: host kini menyalakan
     pemasangan otomatis SETIAP kali status dibaca untuk alat yang kurang
     (dulu hanya saat deteksi baru); upaya yang gagal diulang otomatis
     dengan jeda backoff (1 jam -> 24 jam, tersimpan di komputer).
   - TOMBOL PASANG SEKARANG: setiap alat yang kurang kini punya tombol
     pemasangan manual (dulu hanya "COBA PASANG LAGI" setelah gagal pada
     sesi berjalan — alat kurang dari simpanan tidak punya tombol sama
     sekali). Tombol manual tidak memakai jeda backoff.
   - TOMBOL CEK APLIKASI PENDUKUNG di jendela versi: membuka kembali
     spanduk deteksi kapan pun (pemeriksaan ulang paksa).

   ==================== (v1.86-v1.88 — deteksi aplikasi pendukung) ====================
   Permintaan pengguna (v1.88): "muncul keterangan ketika aplikasi dibuka
   di PC yang tidak punya aplikasi pendukung seperti rust dll, harusnya
   fitur deteksi dipakai untuk hal semacam ini" (galat sistem
   "VCRUNTIME140.dll / VCRUNTIME140_1.dll was not found"):
   - Bli.exe kini CRT-STATIS — exe MANDIRI, tidak butuh Visual C++
     Redistributable untuk START, sehingga fitur deteksi SELALU sempat
     berjalan di PC mana pun.
   - "Visual C++ Redistributable (x64)" masuk daftar deteksi + dipasang
     otomatis bila kurang (banyak aplikasi Windows lain membutuhkannya).
   Permintaan pengguna (v1.86): "tambahkan deteksi yang bisa memberi notif
   yang dimana mendeteksi apk" pendukung yang dibutuhkan program seperti
   rust, codejs atau semacamnya, saat dijalankan simpan deteksi pada
   komputer agar mendeteksi sekali saja jika sudah dideteksi tidak usah.
   tujuannya agar program tidak korup/error saat dijalankan.
   Permintaan lanjutan (v1.87): "UJI DULU PROGRAM YANG ADA DI REPO LALU
   SESUAIKAN DI REPO TERSEBUT MEMAKAI APA SAJA BARU SESUAIKAN PADA FITUR
   DETEKSI, DAN PADA SAAT DETEKSI ADA YANG BELUM TERPASANG PROGRAM
   OTOMATIS MEMASANGKANNYA":
   - Daftar alat disesuaikan dengan yang DIPAKAI repo (diuji dulu):
     WebView2 Runtime (WAJIB), Visual C++ Redistributable (x64, opsional
     sejak v1.88), Rust/cargo, Git. Node.js tidak dipakai repo mana pun —
     tidak dideteksi lagi.
   - Saat aplikasi dibuka, halaman memanggil /api/deteksi/status SEKALI;
     hasil TERSIMPAN di komputer (deteksi.json) — tidak diperiksa ulang.
   - PEMASANGAN OTOMATIS: bila ada alat belum terpasang, HOST otomatis
     mengunduh penginstal RESMI dan memasang senyap di thread latar
     (hanya di Windows). Notifikasi menampilkan progres
     (MEMASANG OTOMATIS… / TERPASANG OTOMATIS / GAGAL + tombol
     COBA PASANG LAGI). */
(function(){
  "use strict";
  if(window.__NPB_DETEKSI__)return;
  window.__NPB_DETEKSI__=true;
  function esc(v){return String(v==null?"":v).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");}
  function kotak(){return document.getElementById("npbDeteksiBox");}
  function tutup(){var b=kotak();if(b)b.remove();if(window.__npbDetPoll){clearInterval(window.__npbDetPoll);window.__npbDetPoll=null;}}
  function tampil(d){
    tutup();
    if(!d||!d.alat||!d.alat.length)return;
    var pas=d&&d.memasang||{};
    function infoPasang(id){
      var p=pas[id];
      if(!p)return null;
      if(p.status==="berjalan")return {teks:"MEMASANG OTOMATIS… (unduh penginstal resmi + pasang senyap)",warna:"#a80"};
      if(p.status==="selesai")return {teks:"TERPASANG OTOMATIS — "+(p.pesan||""),warna:"#2a8"};
      return {teks:"GAGAL: "+(p.pesan||"")+(!d.pasangOtomatis?"":" — tekan COBA PASANG LAGI"),warna:"#a33"};
    }
    var sedangBerjalan=false;
    for(var k in pas){if(pas[k]&&pas[k].status==="berjalan")sedangBerjalan=true;}
    var merah=!d.ok,kuning=d.ok&&!d.lengkap;
    var judul=merah?"⚠ APLIKASI PENDUKUNG WAJIB TIDAK LENGKAP":(kuning?"⚠ APLIKASI PENDUKUNG BELUM LENGKAP":"✓ APLIKASI PENDUKUNG LENGKAP");
    if(sedangBerjalan)judul="⚙ MEMASANG OTOMATIS APLIKASI PENDUKUNG…";
    var warna=sedangBerjalan?"#1f3b63":(merah?"#a33":(kuning?"#a80":"#2a8"));
    var h="<div style='font:600 12px system-ui;color:#888;margin:0 0 6px'>Deteksi "+(d.baru?"baru saja dijalankan":"dari simpanan komputer ini")+" — "+esc(d.waktu||"")+" · aplikasi v"+esc(String(d.versiApp||"").replace(/^v/,""))+"</div>";
    h+="<div style='max-height:42vh;overflow:auto'>";
    d.alat.forEach(function(a){
      var ip=infoPasang(a.id);
      var ikon=ip?"⚙":(a.ada?"✓":"✗"),warn=ip?"#1f3b63":(a.ada?"#2a8":"#a33");
      var statusTeks=ip?ip.teks:esc(a.ada?(a.versi||"terpasang"):"TIDAK terpasang");
      h+="<div style='margin:3px 0'><b style='color:"+warn+"'>"+ikon+"</b> <b>"+esc(a.nama)+"</b> — "+statusTeks+(a.wajib?" <span style='color:#a33;font-weight:700'>(WAJIB)</span>":"")+"</div>";
      if(!a.ada&&!ip)h+="<div style='font:11px system-ui;color:#777;margin:0 0 4px 18px;line-height:1.45'>"+esc(a.keterangan||"")+"</div>";
      /* v1.99: tombol PASANG SEKARANG untuk SETIAP alat yang kurang
         (dulu hanya "COBA PASANG LAGI" muncul bila ada upaya GAGAL pada
         sesi ini — alat yang kurang dari simpanan komputer tidak punya
         tombol apa pun: "install paksa tidak bekerja"). */
      if(!a.ada&&!ip&&d.pasangOtomatis)h+="<div style='margin:2px 0 6px 18px'><button data-pasang='"+esc(a.id)+"' style='font:600 11px system-ui;border:0;background:#1f3b63;color:#fff;border-radius:6px;padding:4px 10px;cursor:pointer'>PASANG SEKARANG</button></div>";
      if(ip&&ip.warna==="#a33")h+="<div style='margin:2px 0 6px 18px'><button data-pasang='"+esc(a.id)+"' style='font:600 11px system-ui;border:0;background:#a33;color:#fff;border-radius:6px;padding:4px 10px;cursor:pointer'>COBA PASANG LAGI</button></div>";
    });
    h+="</div>";
    h+="<div style='font:11px system-ui;color:#999;margin-top:6px;line-height:1.4'>Hasil deteksi TERSIMPAN di komputer ini — notifikasi hanya muncul SEKALI untuk alat yang BARU terdeteksi kurang (riwayat tersimpan &amp; dibawa lintas pembaruan aplikasi — tidak muncul terus setiap update)."+(d.pasangOtomatis?" Alat yang belum terpasang DIPASANG OTOMATIS oleh aplikasi (penginstal resmi, mode senyap; bila gagal diulang otomatis dengan jeda makin panjang).":" Pemasangan otomatis hanya berjalan di Windows.")+"</div>";
    var box=document.createElement("div");
    box.id="npbDeteksiBox";
    /* v1.86: kiri-bawah + z-index di atas gerbang login (#npbGate 999999) dan
       modal (999995/999990) agar notifikasi TERLIHAT & BISA DIKLIK sejak
       halaman login; kiri-bawah agar tidak menutup tombol TES FOLDER kanan-bawah
       (npbTesBtn/npbTesBox z-index 1000000). */
    box.style.cssText="position:fixed;bottom:14px;left:14px;z-index:1000001;background:#fff;color:#111;border-radius:12px;padding:14px 16px;width:min(440px,92vw);box-shadow:0 10px 40px rgba(0,0,0,.45);font:13px system-ui,sans-serif";
    box.innerHTML="<div style='font-weight:700;font-size:14px;color:"+warna+";margin-bottom:6px'>"+judul+"</div>"+h+
      "<div style='text-align:right;margin-top:8px'><button id='npbDetTutup' style='font:600 12px system-ui;border:1px solid #bbb;background:#fff;color:#333;border-radius:7px;padding:6px 12px;cursor:pointer'>TUTUP</button> <button id='npbDetUlang' style='font:600 12px system-ui;border:0;background:#1f3b63;color:#fff;border-radius:7px;padding:6px 12px;cursor:pointer'>CEK ULANG</button></div>";
    document.body.appendChild(box);
    box.querySelector("#npbDetTutup").onclick=tutup;
    box.querySelector("#npbDetUlang").onclick=function(){this.disabled=true;this.textContent="MEMERIKSA...";cek(true);};
    Array.prototype.forEach.call(box.querySelectorAll("[data-pasang]"),function(bt){
      bt.onclick=async function(){
        bt.disabled=true;bt.textContent="MEMULAI…";
        try{await window.__NPB.post("deteksi/pasang",{id:bt.getAttribute("data-pasang")});}
        catch(e){}
        setTimeout(function(){cek(true);},800);
      };
    });
    if(sedangBerjalan){
      /* pantau pemasangan otomatis sampai selesai (polling ringan) */
      if(window.__npbDetPoll)clearInterval(window.__npbDetPoll);
      window.__npbDetPoll=setInterval(async function(){
        if(!kotak()){clearInterval(window.__npbDetPoll);window.__npbDetPoll=null;return;}
        try{
          var d2=await window.__NPB.post("deteksi/status",{});
          if(!d2||!d2.alat)return;
          var masih=false;
          for(var k2 in (d2.memasang||{})){if(d2.memasang[k2]&&d2.memasang[k2].status==="berjalan")masih=true;}
          tampil(d2);
          if(!masih){clearInterval(window.__npbDetPoll);window.__npbDetPoll=null;}
        }catch(e){}
      },4000);
    }else if(!merah&&!kuning){setTimeout(function(){tutup();},9000);}   /* lengkap: tutup sendiri */
  }
  async function cek(paksa){
    try{
      var d=await window.__NPB.post("deteksi/status",{paksa:!!paksa});
      if(!d||!d.alat)return;
      var sedang=false;
      for(var k in (d.memasang||{})){if(d.memasang[k]&&d.memasang[k].status==="berjalan")sedang=true;}
      /* v1.99: host baru membalas kurangBaru (alat kurang yang belum
         pernah dilaporkan). Spanduk HANYA muncul bila ada alat BARU yang
         kurang — riwayat tersimpan di komputer dan DIBAWA LINTAS
         PEMBARUAN APLIKASI — atau sedang memasang / pengguna menekan
         CEK ULANG. TIDAK LAGI muncul terus di setiap update/pembukaan
         hanya karena ada alat opsional yang kurang (dulu: `!d.ok||
         !d.lengkap` selalu true di PC tanpa rust/git -> spanduk muncul
         terus). Host lama (exe belum v1.99): pakai perilaku lama. */
      var hostLama=!Array.isArray(d.kurangBaru);
      var kb=hostLama?[]:(d.kurangBaru||[]);
      var masalah=!d.ok||!d.lengkap;
      if(hostLama){
        if(!paksa&&!d.baru&&!masalah&&!sedang)return;
      }else if(!paksa&&!sedang&&kb.length===0){
        return;
      }
      tampil(d);
      /* v1.99: tandai "sudah dibaca" ke host (deteksi/ack) — pembukaan &
         pembaruan berikutnya tidak menampilkan notif yang sama lagi. */
      if(!hostLama&&kb.length){try{await window.__NPB.post("deteksi/ack",{ids:kb});}catch(e2){}}
    }catch(e){/* host lama tanpa endpoint deteksi: diam — aplikasi tetap jalan */}
  }
  function mulai(){
    if(!window.__NPB||!window.__NPB.post)return;   /* hanya di dalam aplikasi (exe) */
    cek(false);
  }
  /* v1.99: pintu manual — tombol "CEK APLIKASI PENDUKUNG" di jendela
     versi memanggil ini untuk membuka kembali pemeriksaan & notifikasi
     deteksi kapan pun (spanduk otomatis hanya muncul saat ada alat BARU
     yang kurang / pemasangan berjalan). */
  window.__NPB_DETEKSI_CEK__=function(){cek(true);};
  if(document.readyState==="loading")document.addEventListener("DOMContentLoaded",mulai);else mulai();
})();
</script>
<script id="npbLogin">
/* ==================== NPB NYELL v1.56 — LOKASI FOLDER DATA TERSIMPAN DI KOMPUTER MANA PUN ====================
   Permintaan pengguna: "untuk folder data yang di menu login tolong perbaiki —
   di komputer saya memang foldernya masih menyimpan alamat folder data,
   akan tetapi untuk komputer lain saya harus memilihnya terus saat open
   close (buat agar program menyimpan lokasi folder data di komputer atau
   di mana pun yang bisa diakses lagi meski di open close)".
   - RESTORE TANPA HOST (perbaikan inti): selama ini bila config host exe
     tidak mencatat folder (folder dipilih lewat dialog WebView2 yang tidak
     lewat host, exe lama, config host terhapus), aplikasi langsung menyatakan
     "belum dipilih" — pengguna di komputer itu HARUS memilih ulang setiap
     open/close. Kini restoreDataFolder JUGA memulihkan pilihan lama dari
     cadangan browser (IndexedDB settings/dataFolderHandle) BILA HOST KOSONG,
     jadi folder tetap tersambung otomatis di komputer mana pun.
   - IZIN AKSES OTOMATIS: bila folder teringat tetapi izinnya hangus setelah
     open/close (mekanisme keamanan browser), izin DIMINTAKAN OTOMATIS pada
     klik/tekan PERTAMA di halaman (klik mana pun, termasuk tombol MASUK) —
     tidak perlu memilih folder ulang, tidak perlu mencari tombol
     IZINKAN ULANG AKSES; tombol itu tetap ada sebagai cadangan.
   - ALAMAT TERSIMPAN TAMPIL: cermin localStorage "npbFolderPilihan" kini
     menyimpan juga ALAMAT (path) folder dari config host bila diketahui;
     kartu FOLDER DATA di login menampilkan "ALAMAT: <path>" saat terhubung
     dan "Pilihan sebelumnya: <nama> — alamat: <path>" saat belum tersambung,
     sehingga lokasi folder data selalu bisa dicari lagi di komputer mana pun.
   ==================== NPB NYELL v1.23 — FOLDER DATA PUNYA KOLOM SENDIRI DI HALAMAN LOGIN ====================
   Permintaan pengguna: "ganti fungsi fitur pilih folder data yang dimana ia
   dibuatkan kolom sendiri pada halaman login dan menyimpan pilihan folder
   data tersebut."
   - KOLOM SENDIRI (v1.23): bagian PILIH FOLDER DATA keluar dari dalam kartu
     login dan kini berdiri sebagai KOLOM TERPISAH di kanan kartu login
     (halaman login = dua kolom berdampingan; di layar sempit kolom folder
     otomatis turun ke bawah kartu login). Judul kolom: FOLDER DATA, berisi
     status folder + tombol PILIH FOLDER DATA / ALAMAT TETAP, serta kartu
     "PILIHAN TERSIMPAN".
   - PILIHAN DISIMPAN (v1.23): setiap folder data yang dipilih DISIMPAN di tiga
     tempat sekaligus — (1) config host NPB NYELL.exe (tersimpan permanen,
     disambungkan otomatis setiap aplikasi dibuka lewat restoreMain),
     (2) cadangan browser IndexedDB (settings/dataFolderHandle), dan
     (3) cermin baru localStorage "npbFolderPilihan" (nama + mode akses +
     tanggal simpan) sehingga kolom folder langsung menampilkan kartu
     "PILIHAN TERSIMPAN: <nama>" walau folder sedang tidak terjangkau.
     Melepas folder menghapus cermin; pilihan lama di host tetap dicoba
     disambungkan otomatis.
   - Teks status diperjelas: TERHUBUNG = pilihan tersimpan dan dipakai terus;
     LANGKAH 1 menyebut bahwa pilihan akan langsung disimpan.
   ==================== */
/* ==================== NPB NYELL v1.16 — FOLDER DATA DIMINTA SEKALI SAJA + TANPA PEMBERITAHUAN CADANGAN ====================

   FOLDER DATA SEKALI SAJA, LOGIN MENUNJUKKAN STATUS TERHUBUNG SAJA
   (v1.16 — permintaan pengguna):
   - Aplikasi hanya meminta PILIH FOLDER DATA SEKALI. Setiap kali aplikasi
     dibuka kembali, halaman login TIDAK lagi menawarkan pemilihan folder —
     cukup menampilkan status "FOLDER DATA: <nama> — TERHUBUNG".
   - Tombol PILIH FOLDER DATA baru muncul BILA folder TIDAK terhubung
     (belum pernah dipilih / folder jaringan putus / folder dipindah).
   - Tautan "ganti folder data…" pada status terhubung DIHAPUS, dan panel
     pemilih folder tidak lagi berkedip saat aplikasi baru dibuka (sebelum
     jawaban folder tersimpan datang, tampil "memeriksa…").

   PEMBERITAHUAN CADANGAN DIHAPUS — PENGHAPUSAN TETAP OTOMATIS & SENYAP
   (v1.16 — permintaan pengguna):
   - Pemberitahuan "cadangan pembaruan / cadangan terlama dihapus" DIHAPUS
     dari halaman login dan dari jendela versi (bagian + tombol "Batasi
     cadangan pembaruan" dihapus).
   - Penghapusan cadangan terlama (batas 10 terbaru) tetap berjalan OTOMATIS
     & SENYAP TEPAT SETELAH pembaruan terpasang — tanpa pesan, tanpa dialog,
     tanpa konfirmasi.
   - PENGHAPUSAN OTOMATIS SAAT APLIKASI DIBUKA DIHAPUS: tidak ada lagi
     pemanggilan pemilih folder saat aplikasi dibuka — inilah penyebab dialog
     folder muncul sendiri di halaman login pada exe lama. Kini saat dibuka,
     aplikasi TIDAK meminta folder apa pun (folder data tersambung otomatis;
     cadangan dibersihkan saat pembaruan berikutnya terpasang).

   ==================== (v1.22) ====================

   ROMBAK TOTAL PEMILIH FOLDER DATA (v1.22 — permintaan pengguna:
   "tetap tidak bisa tolong rombak saja pada pilih folder data yang dimana
   komputer baru akan langsung pilih folder data sekali dan tetap baru
   selanjutnya tetap memakai folder yang dipilih sebelumnya, dan untuk yang
   sudah memakai/sudah memilih folder data tidak usah tetapkan pilihan
   sebelumnya"):

   - SATU KLIK = SEMUA CARA DICABA OTOMATIS: tombol PILIH FOLDER DATA kini
     menjalankan rantai lengkap tanpa perlu mencari tombol cadangan:
     (1) dialog folder milik aplikasi (host /api/pick) 2x,
     (2) pemilih folder Windows bawaan WebView2/Chromium,
     (3) mode kompatibel <input webkitdirectory> — kini JUGA dipakai di
         dalam exe sebagai jalan terakhir (mode baca; hasil tetap tersimpan
         di cadangan browser). Tidak ada lagi jalan buntu: komputer dengan
         WebView2 lama yang tidak punya showDirectoryPicker pun tetap bisa
         menyambung folder. Tombol "PEMILIH WINDOWS (CADANGAN)" terpisah
         DIHAPUS — digantikan rantai otomatis ini.
   - KOMPUTER BARU = LANGKAH 1 DI KARTU LOGIN: bila belum ada folder
     tersimpan, kartu login menampilkan panel besar "LANGKAH 1 — SAMBUNGKAN
     FOLDER DATA (SEKALI SAJA)" dan tombol MASUK TERKUNCI sampai folder
     tersambung. Setelah tersambung, folder DIPAKAI TERUS (tersimpan
     permanen oleh host) — aplikasi tidak pernah menanyakan folder itu lagi.
   - KOMPUTER YANG SUDAH PUNYA FOLDER: panel hanya menampilkan status
     "TERHUBUNG" tanpa tombol pilih apa pun (tidak diganggu). Bila folder
     jaringan sedang tidak terjangkau: status "TERSIMPAN, MENUNGGU
     TERJANGKAU" + pencobaan ulang OTOMATIS tiap 8 detik tanpa memilih
     ulang; hanya ada tautan kecil "sambungkan folder lain" bila folder
     memang dipindah.
   - ANTI-GAGAL AWAL: bila host belum siap menjawab folder tersimpan,
     pembacaan diulang otomatis sampai 3x (jeda 0,7 detik); penjaga 3 detik
     tetap ada — panel tidak pernah terjebak "memeriksa…".

   ==================== (v1.21) ====================

   PEMILIH FOLDER DATA DI KOMPUTER BARU DIPERBAIKI (v1.21 — permintaan
   pengguna: "tolong perbaiki pada pilih folder data pada halaman login
   yang dimana ia saat komputer baru yang tidak pernah membuka dari awal
   tidak dapat memilih folder data"):
   - MASALAH 1 — panel FOLDER DATA di kartu login bisa terjebak di status
     "memeriksa…" SELAMANYA pada komputer baru (jawaban folder tersimpan
     dari host tidak pernah selesai, atau database cadangan browser gagal
     dibuka saat profil pertama dibuat), sehingga tombol PILIH FOLDER DATA
     TIDAK PERNAH MUNCUL. Kini ada penjaga 3 detik: bila jawaban tidak
     kunjung datang, dicoba ulang sekali otomatis, dan bila tetap tidak,
     status dipaksa selesai supaya tombol memilih folder SELALU tampil.
   - MASALAH 2 — dialog folder milik aplikasi (host /api/pick) pada
     sebagian komputer selalu gagal dibuka (log: "IFileOpenDialog gagal
     (0x80004002), memakai dialog lama"); pada komputer baru dialog lama
     bisa ikut gagal sehingga klik terasa mati. Kini bila dialog aplikasi
     gagal: (1) dicoba ulang otomatis sekali; (2) tombol cadangan
     "PEMILIH WINDOWS (CADANGAN)" muncul di kotak FOLDER DATA kartu login
     dan membuka pemilih folder Windows ASLI bawaan WebView2/Chromium
     (Window.prototype.showDirectoryPicker) yang TIDAK bergantung pada
     kode dialog host; (3) jalan terakhir: mode kompatibel
     <input webkitdirectory> yang didukung semua browser.
   - Menutup dialog tanpa memilih 2x berturut-turut pada komputer yang
     belum punya folder tersimpan juga menampilkan tombol cadangan itu.
   - Folder hasil pemilih cadangan tetap diuji (tulis+baca+hapus) dan
     disimpan ke cadangan browser; pada peluncuran berikutnya folder
     disambungkan lewat tombol IZINKAN ULANG AKSES — folder data tetap
     berfungsi penuh walaupun dialog host rusak di komputer tersebut.

   ==================== (v1.15) ====================

   TES FOLDER DI POJOK KANAN (v1.15 — permintaan pengguna):
   - Tombol TES FOLDER DIHAPUS dari bagian FOLDER DATA di kartu login dan
     menjadi tombol KECIL tetap di POJOK KANAN BAWAH layar (selalu ada, di
     halaman login maupun layar utama). Di halaman login hasil tes tampil
     di kotak FOLDER DATA; di layar utama hasil tampil di panel kecil
     pojok kanan yang bisa ditutup.

   PEMBATAS CADANGAN 100% OTOMATIS (v1.15 — permintaan pengguna):
   - Cadangan pembaruan tetap dibatasi 10 TERBARU, tetapi kini penghapusan
     cadangan terlama berjalan LANGSUNG: begitu pembaruan terpasang (yang
     juga otomatis menyimpan cadangan ke folder backup), maupun saat
     aplikasi dibuka dengan cadangan lebih dari 10 — TANPA dialog folder,
     TANPA konfirmasi, TANPA tombol manual.
   - Kuncinya: host (NPB NYELL.exe v1.15) kini menjawab permintaan folder
     update (purpose "src") dengan folder APLIKASI secara langsung — tidak
     ada lagi dialog yang menunggu pilihan; lokasi folder backup (di
     sebelah exe) ikut diketahui sistem update, sehingga penghapusan
     bekerja pada folder backup yang SAMA dengan tempat cadangan disimpan.
   - Kompatibel exe lama: bila host masih versi lama (dialog muncul),
     cukup pilih folder backup sekali — sisanya sama otomatis; ganti exe
     dengan versi baru agar seluruhnya tanpa dialog.
   - Tombol manual BATASI CADANGAN SEKARANG di jendela versi tetap ada
     (tanpa konfirmasi tambahan). [v1.16: tombol & bagian ini dihapus —
     penghapusan sepenuhnya otomatis senyap.]
   Gerbang login sebelum aplikasi dipakai. Peran ADMIN (semua fitur + kelola
   pengguna) dan OPERATOR (fitur proses, tanpa kelola pengguna).

   FITUR PILIH FOLDER DATA DARI JADWALSYNC.EXE (v1.11):
   - Pemilih folder BEBAS seperti aplikasi JadwalSync.exe: tombol
     PILIH FOLDER DATA membuka jendela folder Windows (folder apa pun boleh),
     tombol ALAMAT TETAP membuka pemilih dengan panduan menuju
       \\192.168.44.44\report\NPB TITIP
     (alamat tetap tetap direkomendasikan & ditampilkan di panel folder).
   - Folder pilihan tersimpan permanen oleh host: tersambung OTOMATIS
     setiap aplikasi dibuka + TES FOLDER otomatis (tulis+baca+hapus).
   - Mode kompatibel <input webkitdirectory> HANYA untuk browser biasa
     (tanpa aplikasi) — di dalam NPB NYELL.exe tidak pernah dipakai.

   PEMILIH FOLDER = MILIK APLIKASI SENDIRI (v1.12 — permintaan pengguna):
   - Di dalam NPB NYELL.exe, tombol PILIH FOLDER DATA, tombol ALAMAT TETAP,
     dan tombol "Pilih Folder" pada FOLDER SUMBER (Perubahan Frac/Kdsb/
     Minor/Line00) MEMANGGIL LANGSUNG dialog folder milik aplikasi (host
     /api/pick lewat window.__NPB.pick). "Browse for folder" milik browser
     (showDirectoryPicker web / <input webkitdirectory>) TIDAK dipanggil
     lagi di dalam aplikasi.
   - Bila dialog aplikasi gagal dibuka, aplikasi menampilkan pesan agar
     tombol diklik lagi atau aplikasi ditutup-lalu-dibuka — TIDAK berpindah
     ke dialog browser.
   - Folder yang terhubung DIPAKAI APA ADANYA (tidak ada lagi penolakan/
     penahanan tulisan seperti v1.10); bila beda dari alamat tetap, aplikasi
     hanya menampilkan catatan.

   PEMBATAS CADANGAN PEMBARUAN (v1.13 — permintaan pengguna):
   - Folder backup\ di sebelah NPB NYELL.exe (cadangan otomatis app-<tanggal-
     jam> setiap pembaruan) DIBATASI 10 CADANGAN TERBARU: bagian baru "Batasi
     cadangan pembaruan (10 terbaru)" pada jendela "NPB NYELL — versi &
     pembaruan" (tombol versi pojok kanan atas) memuat tombol
     BATASI CADANGAN SEKARANG yang menghapus cadangan versi (app-…) dan
     paket pembaruan terpasang (update-terpasang-…) yang lebih lama, sehingga
     folder backup tidak menumpuk.
   - Alur: klik tombol -> DIALOG FOLDER MILIK APLIKASI (host /api/pick —
     bukan "browse for folder" milik browser, konsisten v1.12) -> pilih
     folder `backup` di sebelah NPB NYELL.exe -> aplikasi mengurutkan
     cadangan dari terbaru dan menghapus sisanya melewati 10 (fs/remove
     recursive). Konfirmasi ditampilkan lebih dulu; batal = tidak ada yang
     dihapus; hanya entri app-… / update-terpasang-… yang disentuh — berkas
     lain di folder itu tidak disentuh.
   - Setelah pembaruan sukses terpasang, pesan pengingat mengarahkan ke
     tombol ini bila folder backup mulai menumpuk.

   FOLDER DATA DI HALAMAN LOGIN — SEKALI SELAMANYA (v1.14 — permintaan
   pengguna):
   - Pemilihan folder data kini HANYA diminta di HALAMAN LOGIN, dan hanya
     SEKALI selamanya: bagian baru "FOLDER DATA" pada kartu login memuat
     PILIH FOLDER DATA + ALAMAT TETAP + TES FOLDER selama belum ada folder
     tersimpan; setelah folder dipilih sekali, bagian itu menjadi status
     "TERHUBUNG (otomatis)" + TES FOLDER saja — pemilih folder tidak pernah
     diminta lagi (folder tersimpan permanen oleh host, tersambung otomatis
     setiap aplikasi dibuka).
   - Panel PILIH FOLDER DATA di layar utama DIHAPUS, tombol "Pilih Folder"
     pada FOLDER SUMBER (Frac/Kdsb/Minor) DIHAPUS, dan tombol PILIH FOLDER
     DATA / IZINKAN ULANG AKSES pada bar FOLDER PENYIMPANAN HASIL DIHAPUS —
     tidak ada lagi pemilih folder setelah login; TES FOLDER tetap ada di
     halaman login + UJI TULIS pada bar hasil tiap fitur.
   - PEMBATAS CADANGAN KINI OTOMATIS SAAT PEMBARUAN DIJALANKAN: begitu
     pembaruan terpasang dan cadangan lebih dari 10, aplikasi sendiri
     membuka dialog folder milik aplikasi (host /api/pick — bukan browse
     for folder browser) untuk memilih folder backup, lalu MENGHAPUS
     SENDIRI cadangan terlama sampai tersisa 10 terbaru — tanpa konfirmasi
     tambahan. Juga otomatis ditawarkan saat aplikasi dibuka bila cadangan
     masih lebih dari 10 (pita di halaman login). Tombol manual tetap ada.

   v2.3 — LAPORAN CETAK: EXPDISPLAY, EXPSTORAGE & LINEVIRTUAL punya folder sendiri
   (permintaan: "untuk hasil exp display, exp storage, line virtual dibuatkan
   folder sendiri ketika fitur di proses yang dimana nanti akan membuat folder
   sendiri bernama cetak"):
   - Saat fitur EXPDATE diproses: EXPDISPLAY.csv + EXPSTORAGE.csv kini JUGA
     ditulis ke FOLDER DATA\cetak\ (folder sendiri). Saat fitur KKSO diproses:
     LINEVIRTUAL.csv juga ditulis ke folder itu. Folder cetak dibuat OTOMATIS
     oleh aplikasi saat menyimpan — sebelumnya laporan hanya turun ke folder
     laporan\ (perilaku v1.92 itu tetap berjalan; semua laporan tetap lengkap
     di laporan\).
   - Folder cetak\ selalu berisi persis 3 laporan yang biasa dicetak:
     EXPDISPLAY, EXPSTORAGE (dari EXPDATE) + LINEVIRTUAL (dari KKSO).
   - Berlaku juga ketika tombol SIMPAN HASIL KE FOLDER DATA ditekan manual.

   v2.2 — PERUBAHAN MINOR/FRAC/KDSB: aplikasi TIDAK LAGI close sendiri saat proses
   (permintaan: "periksa pada fitur minor saat proses aplikasi tiba-tiba close
   sendiri"):
   - PENYEBAB: mesin native menahan SELURUH isi History_*.xlsx di memori sekaligus
     (baris tabel + String sheet XML + ZIP utuh + salinan di endpoint = ~4x ukuran
     file di RAM — 100 ribu baris = XLSX 253 MB = puncak RSS 1,1 GB; data lebih
     besar lagi = kehabisan memori -> OS membunuh proses -> jendela aplikasi
     tertutup sendiri di tengah proses; teruji ulang di mesin uji 4 GB: 300 ribu
     baris selalu mati tepat saat proses berjalan).
   - PERBAIKAN: History_*.xlsx kini ditulis STREAMING langsung ke file, baris demi
     baris (CRC dihitung bertahap, header ZIP ditambal setelah isi selesai) —
     memori tetap kecil berapa pun jumlah barisnya, dan byte file hasil EXACT
     sama seperti sebelumnya (golden-vector tetap sahih; ada uji baru yang
     membandingkan byte penulis streaming vs versi lama).
   - Endpoint /api/convert/perubahan tidak lagi membawa salinan XLSX utuh di
     balasan API (cukup path-nya); tabel/Perubahan CSV tetap ditulis endpoint
     seperti biasa. Mesin JS (mode browser/fallback) tidak berubah.

   v2.1 — SUMBER DATA: FOLDER SUMBER OTOMATIS MEMASUKI SUBFOLDER (permintaan: "perbaiki
   pada fitur sumber data ia tidak mengambil otomatis file masterdc"):
   - PENYEBAB: pemindaian folder sumber hanya memeriksa TINGKAT TERATAS (keputusan
     v1.71: "subfolder tidak dimasuki"), padahal di server jaringan file data
     sering ditaruh di subfolder (contoh nyata: T:\NPB TITIP\SUMBER_MASUK\
     MASTERDC.DBF di \\192.168.44.44\report). File itu cocok nama slot tetapi
     TIDAK PERNAH diambil otomatis — pengguna harus salin/naikkan file manual.
   - PERBAIKAN: pindai kini MENURUNI SEMUA subfolder sampai 8 tingkat (pengaman
     40.000 entri — perilaku sama dengan CARI OTOMATIS DATA SERVER sejak v1.48).
     File di subfolder diperlakukan seperti file di tingkat atas: masuk slot bila
     lebih baru, dibackup, dan file aslinya bisa dipindah ke BACKUP dari folder
     induknya. Laporan pengambilan kini menulis JALUR RELATIF file (mis.
     "MASTER DC ← NPB TITIP/SUMBER_MASUK/MASTERDC.DBF") supaya asal file terlihat.
   - Bila file senama ada di beberapa kedalaman: file TERBARU menang; bila sama
     baru, file di kedalaman paling DANGKAL yang dipilih.
   - Pengambilan lain tidak berubah: hanya file LEBIH BARU dari isi slot, file
     <1 menit terakhir dilewati (mungkin masih ditulis), TRNH BULANAN tetap
     manual, dan tombol LEPAS tetap tidak menghapus slot/backup.

   v1.80 — MESIN PERUBAHAN FRAC/KDSB/MINOR NATIVE DI HOST (Rust) + golden-vector
   (kelanjutan port mesin ke native: v1.77 line00, v1.78 kkso/dpd/expdate):
   - MESIN PERUBAHAN (api.processPerubahan JS: FRAC, KDSB, MINOR — port
     Python perubahan_frac/kdsb/minor.py) kini ADA VERSI RUST 1:1
     (src/perubahan.rs, ~2.000 baris) dan endpoint POST
     /api/convert/perubahan. Di dalam exe, tombol MULAI PROSES ketiga fitur
     (Frac/Kdsb/Minor) memanggil mesin host dulu (pola native-dulu); bila
     host tak merespons / folder bukan folder utama, halaman lanjut ke mesin
     JS yang tetap utuh (fallback tidak diubah). Hasil identik: log 10
     langkah, tabel data\*.csv ber-BOM, Perubahan *.csv ber-BOM, dan
     History_*.xlsx (penulis XLSX ZIP STORE dipindahkan ke Rust — byte-exact
     dengan buildXlsx JS, termasuk CRC-32 dan urutan entri ZIP).
   - QUIRK ASLI DIJAGA: kandidat kolom "DESKRIPSI" (E) memang tak pernah
     cocok dengan header file prdDD "diskripsi" (I) — deskripsi selalu dari
     Minor.csv / SUMBER DATA, persis mesin JS/Python sebelumnya.
   - GOLDEN-VECTOR BARU: tests/fixtures/golden-perubahan.json (7 skenario:
     frac auto/tanpa Minor.csv/sumber/awal bulan, kdsb, minor auto/custom)
     dibangkitkan dari mesin JS asli (tests/js/gen-golden-perubahan.js yang
     mengevaluasi blok index.html); uji Rust membandingkan log, statistik,
     CSV, dan XLSX byte-per-byte. CI kini meregenerasi 4 file golden.
   - TES: cargo test 64 (5 baru), test-api.sh 99 (13 baru).

   v1.79 — FILE UPLOAD KKSO & EXPDATE TERSIMPAN + STOR DARI SUMBER (permintaan:
   "file-file yang dibutuhkan pada fitur kkso dan expdate dibuat tetap menyimpan
   file yang pernah diupload sampai upload ulang terkecuali file-file yang
   mengambil dari sumber data, dan di fitur kkso dan expdate storage itu filenya
   sama saja seperti file stor yang ada di sumber data"):
   - KKSO — VIRTUAL.csv kini TERSIMPAN di penyimpanan aplikasi
     (IndexedDB "settings", kunci "kkso_kksoVir") sampai file
     lain di-upload: label input menunjukkan "tersimpan <tanggal> (pulih
     otomatis)" dan saat fitur dibuka file langsung terpasang kembali. Dulu
     keduanya hilang setiap aplikasi ditutup sehingga harus upload ulang.
     (v1.92: input ITEM00.csv dihapus dari fitur KKSO — laporan LINE00
     tidak lagi dihasilkan; hanya VIRTUAL.csv yang tersimpan.)
   - EXPDATE — input STORAGE kini mengambil file STOR dari slot SUMBER: file
     yang SAMA dengan yang dipakai KKSO (qty & lokasi storage, kolom PRDCD+QTY
     dibaca KKSO, lokasi+PRDCD+QTY+EXP_DATE dibaca EXPDATE). Diisi otomatis
     saat fitur dibuka / tombol AMBIL DARI SUMBER; upload manual di EXPDATE
     juga masuk slot STOR (aturan v1.58) sehingga kedua fitur selalu memakai
     file yang sama. File STOR berformat .DBF diberi pesan jelas (mesin
     expdate memerlukan STORAGE.csv).
   - PENGECUALIAN sesuai permintaan: file yang diambil dari sumber data (slot
     SUMBER) tidak disimpan ulang di fitur — slot SUMBER sudah permanen dan
     selalu memuat file terbaru; MSTXHG/LPP/DISP/MASTERDC/MINOR/STOR memang
     sudah permanen lewat slot SUMBER sejak v1.44/v1.58.

   v1.74 — PEMBARUAN OTOMATIS DARI REPO GITHUB (permintaan: "tolong perbaiki
   pada fitur update yang dimana aplikasi/program mengambil dari repo github"):
   - MASALAH: sebelumnya aplikasi TIDAK PERNAH mengambil pembaruan dari GitHub —
     pengguna harus mengunduh lalu menyalin file ke folder update\ secara manual;
     alur push-ke-github.bat hanya membangun exe di Actions (artefak CI perlu
     login GitHub untuk diunduh).
   - JENDELA VERSI (tombol NPB NYELL pojok kanan atas) kini memuat bagian baru
     "Pembaruan otomatis dari repo GitHub": kotak alamat repo (tersimpan di
     komputer ini) + tombol CEK PEMBARUAN GITHUB.
   - ALUR: cek versi dari dist/VERSION.txt di repo (raw.githubusercontent.com,
     CORS aman utk aplikasi lokal) -> bandingkan dgn versi aktif -> unduh
     paket dist/Bli-update.zip (fallback: update/Bli-update.zip,
     Bli-update.zip; cadangan server: cdn.jsdelivr.net) -> tulis otomatis ke
     folder update\ lewat jembatan fs host -> pasang lewat "update/apply"
     yang LAMA (cadangan menyeluruh + rollback + pembatas 10 cadangan tetap
     berjalan persis seperti pembaruan manual).
   - KETERANGAN JELAS TIAP LANGKAH: "Mengunduh paket dari repo ...", "Paket
     ditemukan: dist/Bli-update.zip (N KB)", "Paket sudah di update\
     Bli-update.zip. Memasang ...", "Terpasang: vX -> vY". Kesalahan
     ditampilkan apa adanya: repo tidak public, VERSION.txt tidak ada,
     paket zip tidak ditemukan, koneksi gagal, pembaruan ditolak host.
   - PEMBUAT PAKET: build.yml Actions kini otomatis membuat dist/VERSION.txt
     + dist/Bli-update.zip (index.html + Bli.exe + WebView2Loader.dll) di
     dalam repo, sehingga aplikasi bisa mengambilnya tanpa login.
   - Versi web naik v1.73 -> v1.74.

   v1.73 — SALIN FILE (permintaan: "untuk salin folder tolong dibuatkan mencari dengan
   inisial juga, berikan keterangan/notif jika file tidak ditemukan"):
   - CARI DENGAN INISIAL: kata kunci pendek (<4 huruf) otomatis juga dipadankan sebagai
     INISIAL nama file — spasi/tanda baca pada nama file diabaikan: "md" menemukan
     "MASTER DC.CSV" / "MasterDC.dbf", "hb" menemukan "HRGBELI2612.CSV", "mx"/"mh"
     menemukan "MSTXHG1.CSV", "tr" menemukan "TRNH20261115.DBF", "lp" menemukan
     "Lpp.csv". Kata kunci >=4 huruf tetap pencocokan mengandung biasa agar hasil
     tidak meledak tidak relevan. Digabung dengan v1.72: boleh beberapa kata kunci
     sekali jalan (mis. "md, hb, lp").
   - KETERANGAN/NOTIF TIDAK DITEMUKAN: setelah pencarian, tiap kata kunci dilaporkan —
     baris status "Ditemukan N file ... ⚠ TIDAK DITEMUKAN: 'xxx', 'yyy'." bila ada kata
     kunci yang tidak menemukan file apa pun; LOG AKTIVITAS mencatat "DITEMUKAN: 'x'
     (N file)" per kata kunci dan "⚠ TIDAK DITEMUKAN: 'x', 'y'" lengkap dengan saran
     (periksa ejaan/inisial, kosongkan Hari-H, tambah lokasi); baris keterangan tetap
     tampil di bawah tabel hasil (tidak hilang saat status berubah). Bila SEMUA kata
     kunci tidak menemukan apa pun: notifikasi besar "⚠ TIDAK ADA FILE YANG
     DITEMUKAN untuk 'x', 'y' ... Tidak ada file di lokasi tercentang yang namanya
     mengandung kata kunci/inisial itu" + daftar saran lengkap di status dan log.

   v1.72 — SUMBER DATA + SALIN FILE (permintaan: "perbaiki pada fitur sumber data yang
   dimana data diambil dengan nama file yang mendekati/inisial dan untuk salin file buat
   agar bisa mencari file lebih dari satu dan tidak selalu menanyakan ditaruh dimana
   file disimpan, satu kali saja pilih folder simpan"):
   - SUMBER DATA — FOLDER SUMBER OTOMATIS kini mengambil file dengan NAMA YANG MENDEKATI/
     INISIAL: file tidak harus berawalan nama slot — cukup MENGANDUNG nama/inisial slot
     di mana pun (mis. "LAPORAN MINOR 26.CSV" -> slot MINOR, "DATA MASTER DC.CSV" ->
     slot MASTER DC, "TRNH 20261115.DBF" -> slot TRNH), atau berawalan nama slot seperti
     sebelumnya (MINOR.CSV, HRGBELI2612.CSV). Kata lebih panjang tetap tidak salah
     tangkap (STOR tidak mengambil "STORE", DISP tidak mengambil "DISPLAY") dan
     ekstensi file tetap harus cocok slot. Bila beberapa slot cocok, nama slot terpanjang
     menang. Pemilihan file terbaru-per-slot tidak berubah (file lama tetap dipakai bila
     tidak ada yang lebih baru).
   - SALIN FILE — CARI LEBIH DARI SATU NAMA: kotak NAMA FILE YANG DICARI menerima
     BEBERAPA kata kunci sekaligus, dipisah koma / titik-koma (mis. "minor, lpp,
     hrgbeli"); file yang namanya mengandung salah satu kata kunci ditampilkan semua,
     diurutkan dari yang paling baru, lalu bisa dicentang sekaligus dan disalin
     sekaligus.
   - SALIN FILE — FOLDER TUJUAN DIPILIH SEKALI SAJA (tersimpan): folder tujuan penyimpanan
     kini DIPILIH SATU KALI lalu DIINGAT (penyimpanan aplikasi + nama folder). Semua
     salinan berikutnya — dalam sesi ini maupun setelah aplikasi dibuka ulang — langsung
     menulis ke folder itu TANPA ditanya lagi. Baris "FOLDER TUJUAN SIMPAN" di bagian
     HASIL PENCARIAN menampilkan folder yang aktif + tombol GANTI FOLDER TUJUAN bila
     ingin pindah; melepasnya bisa lewat tombol itu (pilih batal) atau GANTI FOLDER.
     Semua file tercentang tetap disalin SEKALIGUS ke folder tujuan yang sama; nama
     kembar diberi akhiran (1), (2), ... seperti biasa.

   v1.71 — SUMBER DATA: FOLDER SUMBER OTOMATIS:
   - Pilih SATU folder sumber di layar SUMBER DATA (sekali). Saat program dibuka (izin folder sudah ada, atau pada klik
     pertama) dan lewat AMBIL SEKARANG, file di folder itu dicocokkan dengan NAMA/INISIAL 8 slot (MINOR, LPP, HRGBELI,
     MSTXHG, DISP, MASTERDC, STOR, TRNH). Hanya file yang LEBIH BARU dari file slot yang diambil; tanpa file baru, file
     lama di slot tetap dipakai semua fitur.
   - File masuk slot (permanen, dikirim ke semua fitur) + BACKUP\<nama file>\<tanggal>\ di folder data. File asli
     DIPINDAHKAN (dihapus dari folder sumber) hanya setelah salinan slot dan backup terbukti utuh; tanpa itu asli tetap.
   - Hanya file di folder itu (subfolder tidak dimasuki); file yang baru berubah <1 menit dilewati (mungkin masih ditulis).
     [v2.1: subfolder KINI dimasuki — lihat catatan v2.1 di atas.]

   v1.70 — IZIN FOLDER TETAP SAMBUNG (folder data + folder server KKSO):
   - Izin folder pilihan WebView2/Chromium berlaku per sesi: hilang saat aplikasi ditutup (aturan platform, tidak bisa
     diubah dari halaman). Yang benar-benar permanen hanya folder yang dicatat exe.
   - Tombol SIMPAN PERMANEN (dialog aplikasi, dengan penjaga): folder dicatat exe, tanpa izin ulang tiap dibuka, sampai
     dipilih folder lain. Di sebagian komputer dialog ini menutup aplikasi — bila terjadi, tombol mati otomatis.
   - Saat dibuka: izin dicoba pulih TANPA klik (berhasil bila platform menyimpan izin); bila tidak, klik pertama di mana
     saja memulihkannya (tidak mengulang tiap klik bila ditolak). Hasilnya dicatat di error-log.txt ("IZIN folder ...").
   - KKSO: folder server diingat — klik berikutnya langsung dipakai sampai GANTI FOLDER (juga di Chrome/Edge biasa).

   v1.69 — PERBAIKAN "BACA SAJA" DI EXE (folder data tidak bisa menulis setelah exe dipindah / di komputer baru):
   - Penyebab: pemilih folder asli WebView2 dicari di Window.prototype, padahal Chromium menaruhnya sebagai properti
     window sendiri. Hasilnya selalu kosong, jadi di exe memilih folder SELALU jatuh ke mode kompatibel (baca saja).
     Folder lama tetap bisa menulis hanya karena sudah dicatat host exe. Chrome/Edge biasa tidak terpengaruh.
   - Kini pemilih asli dipakai lebih dulu (izin tulis diminta sekali). Bila gagal: sebabnya ditampilkan dan dicatat di
     error-log.txt exe; panel login menampilkan BACA SAJA + tombol COBA LAGI (MODE TULIS) dan DIALOG APLIKASI.
   - Folder data bebas di tempat lain (jaringan, drive lain) — tidak bergantung pada letak folder program.

   v1.68:
   - Sambung folder: halaman login menampilkan PERSEN + langkah yang sedang berjalan + detik. "TERHUBUNG" baru
     muncul setelah 100% (dulu muncul sebelum pemeriksaan selesai).
   - Lebih cepat: tes tulis, subfolder, simpan pilihan dan baca riwayat berjalan BERSAMAAN; BACA_DULU hanya
     ditulis bila belum ada; langkah yang macet dibatasi waktu (tidak menggantung).

   v1.67:
   - Akun tertanam di aplikasi HANYA: npb (admin, sandi 123). Akun admin bawaan lama dihapus dari aplikasi.
   - Halaman login: tombol PILIH ULANG FOLDER (folder data dapat dipilih lagi kapan pun). Pilihan baru yang
     berbeda dari folder catatan exe melepas catatan exe itu supaya tidak menimpa pilihan baru; akun diambil dari
     folder yang sedang dipakai halaman.

   AKUN DI KOMPUTER/IP LAIN (v1.66):
   - Dulu daftar akun hanya dibaca/ditulis lewat folder yang DICATAT exe; folder yang dipilih lewat
     pemilih Windows/mode kompatibel (sejak v1.25) diabaikan => akun tidak ikut ke komputer lain.
     Kini folder yang sedang tersambung di halaman ikut dipakai (mode kompatibel: baca saja).
   - Tombol MASUK mengambil daftar akun terbaru dari FOLDER DATA dulu (maks. 5 dtk) sebelum memeriksa sandi.
   - Pengguna yang dihapus kini ditandai {u, del:1, d} (batu nisan) — penghapusan ikut tersinkron; dulu komputer
     yang masih menyimpan akunnya menghidupkannya lagi saat sinkron (log: pengguna "1234" muncul lagi).
   - Akun tertanam di NPB_EMBED_USERS (garam+hash) tidak bisa dihapus dari layar PENGGUNA.
   - Isi NPB_EMBED_USERS ditanam dengan alat tanam_akun.py dari akun\pengguna.json; folder data tetap wajib dipilih.
   - Penggabungan akun kini berdasarkan ISI (rekaman terbaru menang, seri: penghapusan menang lalu hash terbesar), bukan
     jumlah/nomor revisi; stempel ubah selalu lebih baru dari rekaman yang digantikan (jam antar-PC bisa tidak sama).
   - Batas 5 dtk cek folder saat MASUK baru dihitung setelah dialog izin folder selesai.

   PERBAIKAN LOGIN PENGGUNA BARU (v1.11):
   - Dulu: menambah pengguna bisa "hilang" — file akun tertimpa daftar lama
     dari komputer lain (rev lebih tinggi) atau tulisan gagal senyap saat
     folder belum tersambung, sehingga pengguna baru tidak bisa login.
   - Kini daftar akun DIGABUNG saat sinkron: pengguna dari file folder akun
     dan pengguna komputer ini dua-duanya dipertahankan; untuk username
     sama, rekaman dengan tanggal perubahan terbaru yang menang.
   - Daftar akun mengikuti FOLDER DATA yang terhubung (akun\pengguna.json);
     kegagalan tulis kini SELALU diberitahu + pulih otomatis setelah folder
     tersambung (SIMPAN KE FOLDER / dorong otomatis saat aplikasi dibuka).

   SANDI BAWAAN APLIKASI TERSIMPAN DI DALAM APLIKASI (v1.9):
   - Konstanta NPB_EMBED_USERS di bawah ikut terpasang bersama aplikasi
     (index.html), jadi sandi bawaan SAMA di semua komputer tanpa
     bergantung pada folder data atau komputer tertentu.
   - Untuk setiap username: sandi di folder akun (hasil ganti) yang menang;
     bila di folder akun tidak ada, sandi bawaan aplikasi yang dipakai.
   - KELOLA PENGGUNA punya tombol "PAKAI SANDI BAWAAN" untuk mengosongkan
     daftar akun komputer ini (file akun ikut dihapus) sehingga sandi
     bawaan aplikasi kembali berlaku.
   - Migrasi otomatis: file lama data\pengguna.json (v1.2/v1.3) dipindah
     ke akun\pengguna.json saat pertama kali terbaca.
   - localStorage "npb_users_v1" hanya cadangan saat folder belum tersambung.
   Kata sandi disimpan sebagai SHA-256 ber-iterasi (3000x) + salt acak;
   layar login tidak pernah menampilkan kata sandi apa pun.
   Sesi di sessionStorage: aplikasi ditutup-buka = login lagi.
   ======================================================================== */
(function () {
  "use strict";
  if (window.__NPB_LOGIN__) return;
  window.__NPB_LOGIN__ = true;

  var LS_USERS = "npb_users_v1";
  var LS_REMEMBER = "npb_remember_u";
  var SS_SESS = "npb_session_v1";
  var ITER = 3000;

  /* ============ v1.9: SANDI LOGIN TERSIMPAN DI DALAM APLIKASI ============
     Akun bawaan ini ikut terpasang bersama file aplikasi, sehingga username
     & sandi bawaan SAMA di semua komputer. Bila sandi akun ini diganti di
     folder akun (FOLDER DATA\akun\pengguna.json), sandi di folder itulah
     yang berlaku; bila belum ada, sandi bawaan aplikasi yang dipakai.
     h = SHA-256 3000 iterasi + salt (format sama dengan penyimpanan folder). */
  /* v1.66: isi daftar ini dari akun\pengguna.json (hanya garam+hash, tanpa sandi asli) => komputer/IP baru
     langsung bisa login; FOLDER DATA tetap wajib dipilih. Akun tertanam tidak bisa dihapus dari layar PENGGUNA. */
  var NPB_EMBED_USERS = [ /*AKUN-TANAM-MULAI*/
    { u: "npb", n: "NPB", r: "admin",
      s: "06ecd75aee13d5f958ca6b306c1e1fca", h: "c5003c7d4c32e1333bd52b0032d5d2dbd1d51537ee6ae9a3f016e82d923f74dd", m: 0, d: "2026-12-14" }
  ]; /*AKUN-TANAM-SELESAI*/

  /* ---------------- util dasar ---------------- */
  function esc(v) {
    return String(v === null || v === undefined ? "" : v)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  }
  function $(id) { return document.getElementById(id); }
  function pad2(n) { return (n < 10 ? "0" : "") + n; }
  function today() {
    var d = new Date();
    return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate());
  }
  /* v1.66: tanggal + jam (format lama hanya tanggal tetap terbanding benar: "2026-12-13" < "2026-12-13 10:00:00") */
  function stamp() {
    var d = new Date();
    return today() + " " + pad2(d.getHours()) + ":" + pad2(d.getMinutes()) + ":" + pad2(d.getSeconds());
  }
  /* v1.66: stempel yang SELALU lebih baru dari `old` — jam antar-PC tidak sama; tanpa ini penghapusan/sandi baru dari
     PC yang jamnya tertinggal kalah saat digabung dan akun yang sudah dihapus tetap hidup */
  function stampAfter(old) {
    var s = stamp(), o = String(old || "");
    if (s > o) return s;
    var m = /^(\d{4})-(\d\d)-(\d\d)(?: (\d\d):(\d\d):(\d\d))?$/.exec(o);
    if (!m) return s;
    var t = new Date(+m[1], +m[2] - 1, +m[3], +(m[4] || 0), +(m[5] || 0), +(m[6] || 0) + 1);
    return t.getFullYear() + "-" + pad2(t.getMonth() + 1) + "-" + pad2(t.getDate()) + " " + pad2(t.getHours()) + ":" + pad2(t.getMinutes()) + ":" + pad2(t.getSeconds());
  }
  function audit(level, msg) {
    try { if (window.__NPB && window.__NPB.log) window.__NPB.log(level, msg); } catch (e) {}
  }

  /* ---------------- SHA-256 murni (tanpa dependensi) ---------------- */
  function utf8Bytes(str) {
    var out = [], i, c;
    for (i = 0; i < str.length; i++) {
      c = str.charCodeAt(i);
      if (c < 0x80) out.push(c);
      else if (c < 0x800) { out.push(0xc0 | (c >> 6), 0x80 | (c & 63)); }
      else if (c >= 0xd800 && c <= 0xdbff && i + 1 < str.length) {
        var c2 = str.charCodeAt(++i);
        var cp = 0x10000 + ((c - 0xd800) << 10) + (c2 - 0xdc00);
        out.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 63), 0x80 | ((cp >> 6) & 63), 0x80 | (cp & 63));
      } else { out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63)); }
    }
    return new Uint8Array(out);
  }
  var SHA_K = [
    0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
    0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
    0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
    0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
    0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
    0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
    0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
    0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
  function sha256Bytes(bytes) {
    var H = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    var l = bytes.length, total = Math.ceil((l + 9) / 64) * 64;
    var m = new Uint8Array(total);
    m.set(bytes); m[l] = 0x80;
    var bits = l * 8;
    m[total - 4] = (bits >>> 24) & 255; m[total - 3] = (bits >>> 16) & 255;
    m[total - 2] = (bits >>> 8) & 255;  m[total - 1] = bits & 255;
    var w = new Int32Array(64), i, j, t;
    for (var off = 0; off < total; off += 64) {
      for (i = 0; i < 16; i++) {
        j = off + i * 4;
        w[i] = (m[j] << 24) | (m[j + 1] << 16) | (m[j + 2] << 8) | m[j + 3];
      }
      for (i = 16; i < 64; i++) {
        var x = w[i - 15], y = w[i - 2];
        var s0 = ((x >>> 7) | (x << 25)) ^ ((x >>> 18) | (x << 14)) ^ (x >>> 3);
        var s1 = ((y >>> 17) | (y << 15)) ^ ((y >>> 19) | (y << 13)) ^ (y >>> 10);
        w[i] = (w[i - 16] + s0 + w[i - 7] + s1) | 0;
      }
      var a = H[0], b = H[1], c = H[2], d = H[3], e = H[4], f = H[5], g = H[6], h = H[7];
      for (i = 0; i < 64; i++) {
        var S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
        var ch = (e & f) ^ (~e & g);
        t = (h + S1 + ch + SHA_K[i] + w[i]) | 0;
        var S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
        var maj = (a & b) ^ (a & c) ^ (b & c);
        h = g; g = f; f = e; e = (d + t) | 0; d = c; c = b; b = a;
        a = (t + S0 + maj) | 0;
      }
      H[0] = (H[0] + a) | 0; H[1] = (H[1] + b) | 0; H[2] = (H[2] + c) | 0; H[3] = (H[3] + d) | 0;
      H[4] = (H[4] + e) | 0; H[5] = (H[5] + f) | 0; H[6] = (H[6] + g) | 0; H[7] = (H[7] + h) | 0;
    }
    var out = "";
    for (i = 0; i < 8; i++) {
      var v = H[i];
      for (j = 7; j >= 0; j--) { out += "0123456789abcdef".charAt((v >>> (j * 4)) & 15); }
    }
    return out;
  }
  function sha256Hex(str) { return sha256Bytes(utf8Bytes(String(str))); }
  function hashPw(salt, pw) {
    var h = sha256Hex(salt + "|" + pw);
    for (var i = 1; i < ITER; i++) h = sha256Hex(h);
    return h;
  }
  function makeSalt() {
    var s = "";
    try {
      var a = new Uint8Array(16);
      (window.crypto || window.msCrypto).getRandomValues(a);
      for (var i = 0; i < a.length; i++) s += ("0" + a[i].toString(16)).slice(-2);
    } catch (e) {
      for (var j = 0; j < 32; j++) s += "0123456789abcdef".charAt(Math.floor(Math.random() * 16));
    }
    return s;
  }

  /* ---------------- penyimpanan pengguna (ganda) ---------------- */
  var state = { rev: 0, users: [], src: "" };
  var akunWriteFailed = false; /* v1.11: true bila penulisan akun\pengguna.json terakhir GAGAL */
  var lastFileRev = -1; /* rev akun\pengguna.json (di folder data) terakhir yang terbaca */
  function parseStore(text) {
    try {
      var o = JSON.parse(text);
      if (o && typeof o === "object" && o.users && o.users.length) return o;
    } catch (e) {}
    return null;
  }
  function readLS() {
    try { return parseStore(localStorage.getItem(LS_USERS) || ""); } catch (e) { return null; }
  }
  var AKUN_DIR = "akun", AKUN_FILE = "pengguna.json", OLD_DIR = "data";

  /* ===== v1.11: ALAMAT TETAP (REKOMENDASI) — \\192.168.44.44\report\NPB TITIP =====
     Alamat ini direkomendasikan sebagai FOLDER DATA dan tampil di panel
     folder. Pemilih folder kini BEBAS (gaya JadwalSync.exe): folder apa pun
     yang dipilih dipakai aplikasi; bila folder terhubung berbeda dari alamat
     tetap, aplikasi hanya menampilkan catatan (tidak menolak folder).
     - Mode NPB NYELL.exe: pencocokan memakai path host
       (window.__NPB.cfg.folder dari endpoint "config").
     - Mode browser biasa (tanpa exe): pencocokan memakai nama folder. */
  window.NPB_FIXED_FOLDER = "\\\\192.168.44.44\\report\\NPB TITIP";
  window.NPB_FIXED_NAME = "NPB TITIP";
  window.npbFixedMatch = function (path, name) {
    var nrm = function (p) {
      return String(p || "").replace(/\//g, "\\").replace(/\\+$/, "")
        .replace(/^\s+|\s+$/g, "").toLowerCase();
    };
    if (path && nrm(path) === nrm(window.NPB_FIXED_FOLDER)) return "path";
    if (name && String(name).replace(/^\s+|\s+$/g, "").toLowerCase() === window.NPB_FIXED_NAME.toLowerCase()) return "name";
    return null;
  };
  /* v1.66: folder akun = folder yang sedang tersambung di halaman (v1.67: didahulukan, agar hasil PILIH ULANG FOLDER
     langsung dipakai) ATAU, bila belum ada, folder catatan exe (restoreMain).
     Dulu hanya jalur exe => akun di folder bersama tidak pernah terbaca/tertulis di komputer lain. */
  function akunDir() {
    try { if (dataFolderHandle) return Promise.resolve(dataFolderHandle); } catch (e) {}
    return (window.__NPB && window.__NPB.restoreMain)
      ? window.__NPB.restoreMain().catch(function () { return null; }) : Promise.resolve(null);
  }
  function akunReadFrom(dir, dname) {
    if (dir.fallback) { /* mode kompatibel: folder virtual, hanya bisa dibaca */
      var ff = dir.byPath.get(dir.name + "/" + dname + "/" + AKUN_FILE);
      return ff ? ff.text() : Promise.reject(new Error("tidak ada"));
    }
    return dir.getDirectoryHandle(dname).then(function (d) {
      return d.getFileHandle(AKUN_FILE).then(function (f) {
        return f.getFile().then(function (file) { return file.text(); });
      });
    });
  }
  var akunReadErr = ""; /* v1.66: alasan folder akun tak terbaca (bukan sekadar "belum ada file") — untuk pesan login gagal */
  function bridgeRead() {
    akunReadErr = "";
    return akunDir().then(function (dir) {
      if (!dir) return null;
      /* v1.11: daftar akun mengikuti FOLDER DATA yang terhubung */
      /* folder akun sendiri dulu; kalau belum ada, baca file lama data\ (v1.2/v1.3) */
      return akunReadFrom(dir, AKUN_DIR).then(function (t) {
        return { text: t, from: AKUN_DIR };
      }, function (e) {
        if (e && e.name && e.name !== "NotFoundError" && e.message !== "tidak ada") akunReadErr = e.name;
        return akunReadFrom(dir, OLD_DIR).then(function (t) {
          return { text: t, from: OLD_DIR };
        }, function () { return null; });
      });
    }).then(function (r) {
      if (!r || !r.text) return null;
      var o = parseStore(r.text);
      return o ? { rev: o.rev || 0, users: o.users, from: r.from } : null;
    }).catch(function () { return null; });
  }
  function bridgeWrite(text) {
    /* v1.11: hasil tulis DITERUSKAN. Dulu rantai .then(function(){return true;})
       membuang hasil langkah sebelumnya sehingga tulis ke folder yang tidak ada
       / gagal TETAP dianggap sukses — inilah sebab pengguna baru bisa hilang
       tanpa kabar. Kini false = folder tidak terhubung/gagal tulis. */
    return akunDir().then(function (dir) {
      if (!dir || dir.fallback) return false; /* mode kompatibel = hanya baca */
      /* v1.11: daftar akun mengikuti FOLDER DATA yang terhubung */
      return dir.getDirectoryHandle(AKUN_DIR, { create: true }).then(function (d) {
        return d.getFileHandle(AKUN_FILE, { create: true }).then(function (f) {
          return f.createWritable().then(function (w) {
            return w.write(text).then(function () { return w.close(); });
          });
        }).then(function () { return true; });
      });
    }).catch(function () { return false; });
  }
  function storeText() { return JSON.stringify({ rev: state.rev, users: state.users }); }
  function persist() {
    var text = storeText();
    try { localStorage.setItem(LS_USERS, text); } catch (e) {}
    /* v1.11: hasil tulis file akun dikembalikan & kegagalan dicatat supaya
       admin TAHU bila pengguna baru belum menyebar ke folder akun */
    return bridgeWrite(text).then(function (ok) {
      if (ok) { akunWriteFailed = false; state.src = "folder data (akun\\pengguna.json)"; lastFileRev = state.rev; }
      else { akunWriteFailed = true; }
      refreshSyncLine();
      return ok;
    });
  }

  /* ---------------- model pengguna ---------------- */
  /* v1.9: daftar gabungan = daftar folder/komputer ini + akun bawaan aplikasi */
  function mergedUsers() {
    var out = [], i, j, ada;
    for (i = 0; i < state.users.length; i++) if (!state.users[i].del) out.push(state.users[i]); /* v1.66: batu nisan bukan pengguna */
    for (i = 0; i < NPB_EMBED_USERS.length; i++) {
      ada = false;
      for (j = 0; j < out.length; j++) {
        if (String(out[j].u).toLowerCase() === String(NPB_EMBED_USERS[i].u).toLowerCase()) { ada = true; break; }
      }
      if (!ada) out.push(NPB_EMBED_USERS[i]);
    }
    return out;
  }
  /* v1.66: juga bila sudah punya salinan lokal (sandi diganti) — dihapus pun, sandi tertanam hidup lagi */
  function isEmbedded(u) {
    var k = String(u || "").toLowerCase(), i;
    for (i = 0; i < NPB_EMBED_USERS.length; i++) if (String(NPB_EMBED_USERS[i].u).toLowerCase() === k) return true;
    return false;
  }
  function findUser(u) {
    var k = String(u || "").trim().toLowerCase(), i;
    for (i = 0; i < state.users.length; i++) {
      if (String(state.users[i].u).toLowerCase() === k) {
        if (state.users[i].del) break; /* v1.66: sudah dihapus (akun tertanam tetap berlaku di bawah) */
        return state.users[i];
      }
    }
    /* v1.9: bila di folder akun belum ada -> pakai akun bawaan aplikasi */
    for (i = 0; i < NPB_EMBED_USERS.length; i++) {
      if (String(NPB_EMBED_USERS[i].u).toLowerCase() === k) return NPB_EMBED_USERS[i];
    }
    return null;
  }
  /* v1.9: sebelum mengubah data akun bawaan, pindahkan dulu salinannya ke
     daftar folder/komputer ini (konstanta di dalam aplikasi tidak diubah) */
  function ensureLocalUser(x) {
    var k = String(x.u).toLowerCase(), i;
    for (i = 0; i < state.users.length; i++) if (String(state.users[i].u).toLowerCase() === k && !state.users[i].del) return state.users[i];
    var c = { u: x.u, n: x.n, r: x.r, s: x.s, h: x.h, m: x.m, d: x.d };
    putRec(c);
    return c;
  }
  /* v1.66: ganti/tambah rekaman satu username (juga menimpa batu nisan "sudah dihapus") */
  function putRec(rec) {
    var k = String(rec.u).toLowerCase(), i, old = "";
    for (i = state.users.length - 1; i >= 0; i--) if (String(state.users[i].u).toLowerCase() === k) {
      if (String(state.users[i].d || "") > old) old = String(state.users[i].d || "");
      state.users.splice(i, 1);
    }
    if (old && String(rec.d || "") <= old) rec.d = stampAfter(old); /* rekaman pengganti harus lebih baru dari yang digantikan */
    state.users.push(rec);
  }
  function liveN() { return state.users.filter(function (x) { return !x.del; }).length; } /* batu nisan tidak dihitung */
  function countAdmins() {
    var n = 0, arr = mergedUsers();
    for (var i = 0; i < arr.length; i++) if (arr[i].r === "admin") n++;
    return n;
  }

  /* ---------------- sesi ---------------- */
  function readSess() {
    try { return JSON.parse(sessionStorage.getItem(SS_SESS) || "null"); } catch (e) { return null; }
  }
  function writeSess(s) { try { sessionStorage.setItem(SS_SESS, JSON.stringify(s)); } catch (e) {} }
  function clearSess() { try { sessionStorage.removeItem(SS_SESS); } catch (e) {} }
  function currentUser() {
    var s = readSess();
    return s ? findUser(s.u) : null;
  }

  /* ---------------- CSS ---------------- */
  var CSS = "" +
    "#npbGate{position:fixed;inset:0;z-index:999999;display:none;align-items:center;justify-content:center;" +
      "background:linear-gradient(160deg,#091321 0%,#0d1e36 55%,#123052 100%);font-family:Arial,sans-serif}" +
    /* v1.23: halaman login DUA KOLOM — kartu login (kiri) + KOLOM FOLDER DATA sendiri (kanan);
       di layar sempit kolom folder otomatis turun ke bawah kartu login */
    "#npbGate .npbWrap{display:flex;gap:16px;align-items:stretch;justify-content:center;flex-wrap:wrap;width:min(840px,94vw)}" +
    "#npbGate .npbCard{flex:1 1 330px;width:auto;max-width:400px;background:#14243a;border:1px solid #29415e;border-radius:14px;" +
      "padding:26px 24px 20px;box-shadow:0 18px 60px rgba(0,0,0,.55)}" +
    "#npbGate .npbSide{flex:1 1 330px;width:auto;max-width:400px;background:#14243a;border:1px solid #29415e;border-radius:14px;" +
      "padding:22px 22px 18px;box-shadow:0 18px 60px rgba(0,0,0,.55);text-align:left;display:flex;flex-direction:column}" +
    "#npbGate .npbSide #npbGFBody{flex:1 0 auto}" +
    "#npbGate .npbSideTtl{font-size:15px;letter-spacing:.5px;color:#eaf2fc;font-weight:bold;display:flex;align-items:center;gap:8px}" +
    "#npbGate .npbSideSub{font-size:12px;color:#9eb0c7;line-height:1.6;margin:8px 0 14px;padding-bottom:12px;border-bottom:1px solid #29415e}" +
    "#npbGate .npbSideSub b{color:#55d5ce}" +
    "#npbGate .npbGFSaved{margin-top:10px;padding:8px 10px;border-radius:8px;font-size:11px;color:#54d6a0;line-height:1.6;" +
      "background:rgba(84,214,160,.07);border:1px dashed rgba(84,214,160,.4);text-align:left}" +
    "#npbGate .npbLogo{display:block;width:235px;max-width:64vw;height:auto;margin:0 auto 12px;" +
      "filter:drop-shadow(0 8px 22px rgba(85,213,206,.16))}" +
    "#npbGate h1{font-size:22px;margin:0 0 2px;text-align:center;color:#eaf2fc}" +
    "#npbGate .npbSub{text-align:center;color:#9eb0c7;font-size:12.5px;margin:0 0 18px}" +
    "#npbGate label{display:block;font-size:11.5px;color:#9eb0c7;letter-spacing:.5px;margin:12px 0 5px;font-weight:bold}" +
    "#npbGate input{width:100%;padding:11px 12px;border-radius:9px;border:1px solid #29415e;background:#0c192a;" +
      "color:#eaf2fc;font-size:14px;outline:none}" +
    "#npbGate input:focus{border-color:#55d5ce}" +
    "#npbGate .npbBtnMasuk{width:100%;margin-top:18px;padding:12px;border:0;border-radius:9px;cursor:pointer;" +
      "background:linear-gradient(135deg,#59aaff,#55d5ce);color:#071321;font-size:14.5px;font-weight:bold;letter-spacing:1px}" +
    "#npbGate .npbBtnMasuk:hover{filter:brightness(1.08)}" +
    "#npbGate .npbBtnMasuk:disabled{opacity:.5;cursor:not-allowed;filter:grayscale(.55) brightness(.85)}" + /* v1.22 */
    "#npbGate .npbErr{display:none;margin-top:12px;padding:9px 11px;border-radius:8px;font-size:12.5px;" +
      "background:rgba(255,133,133,.09);color:#ff8585;border:1px solid rgba(255,133,133,.35)}" +
    "#npbGate .npbFoot{margin-top:16px;text-align:center;color:#7f92ab;font-size:11px;line-height:1.6}" +
    "#npbGate .npbFoot b{color:#9eb0c7}" +
    "#npbGate .npbForgot{display:block;margin:10px auto 0;background:none;border:0;color:#55d5ce;font-size:12px;cursor:pointer;text-decoration:underline;padding:4px;font-family:inherit}" +
    "#npbGate .npbForgot:hover{filter:brightness(1.25)}" +
    "#npbGate .npbFBox{display:none;margin-top:12px;padding:11px 12px;border:1px dashed #29415e;border-radius:10px;background:#0c192a;color:#9eb0c7;font-size:12px;line-height:1.7;text-align:left}" +
    "#npbGate .npbFBox b{color:#eaf2fc}" +
    "#npbGate .npbFBox .npbFTtl{color:#55d5ce;font-weight:bold;font-size:11.5px;letter-spacing:.5px;margin:0 0 6px}" +
    "#npbGate .npbGF{margin-top:14px;border:1px solid #29415e;border-radius:10px;background:#0c192a;padding:11px 12px;text-align:left}" +
    "#npbGate .npbGFTtl{font-size:11.5px;letter-spacing:.5px;color:#55d5ce;font-weight:bold;margin:0 0 6px}" +
    "#npbGate .npbGFHint{font-size:11.5px;color:#9eb0c7;line-height:1.6;margin:0 0 9px}" +
    "#npbGate .npbGFHint b{color:#eaf2fc}" +
    "#npbGate .npbGFBtns{display:flex;gap:6px;flex-wrap:wrap}" +
    "#npbGate .npbGFBtn{flex:1;min-width:88px;border:1px solid #29415e;background:#1d3252;color:#bcd7f5;border-radius:8px;" +
      "padding:8px 6px;font:bold 11px Arial,sans-serif;cursor:pointer}" +
    "#npbGate .npbGFBtn:hover{filter:brightness(1.2)}" +
    "#npbGate .npbGFBtn.npbGFMain{background:linear-gradient(135deg,#59aaff,#55d5ce);color:#071321;border:0}" +
    "#npbGate .npbGFOk{font-size:11.5px;color:#54d6a0;line-height:1.6;margin:0 0 8px}" +
    "#npbGate .npbGFOk b{color:#eaf2fc}" +
    "#npbGate .npbGFWarn{font-size:11.5px;color:#ffc46b;line-height:1.6;margin:0 0 8px}" +
    "#npbGate .npbPBar{height:9px;border-radius:6px;background:#1b2a3d;overflow:hidden;margin:2px 0 8px}" +
    "#npbGate .npbPBar i{display:block;height:100%;background:linear-gradient(90deg,#2fa8a1,#54d6a0);transition:width .25s}" +
    "#npbGate .npbGFGanti{display:block;background:none;border:0;color:#7f92ab;font-size:10.5px;cursor:pointer;" +
      "text-decoration:underline;padding:6px 0 0;font-family:Arial,sans-serif}" +
    "#npbGate .npbGFPrune{margin-top:9px;border:1px dashed rgba(255,196,107,.45);border-radius:8px;" +
      "background:rgba(255,196,107,.07);padding:8px 10px;font-size:11px;color:#ffc46b;line-height:1.55}" +
    "#npbGate .npbGFStat{margin-top:9px;font-size:11px;color:#9eb0c7;line-height:1.6;white-space:pre-wrap;text-align:left}" +
    /* v1.15: tombol TES FOLDER kecil tetap di POJOK KANAN BAWAH (selalu terlihat, login & layar utama) + panel hasilnya */
    "#npbTesBtn{position:fixed;right:8px;bottom:8px;z-index:1000000;background:#14243a;color:#bcd7f5;border:1px solid #29415e;border-radius:12px;padding:3px 10px;font:bold 10.5px Arial,sans-serif;cursor:pointer;opacity:.72;box-shadow:0 2px 10px rgba(0,0,0,.35)}" +
    "#npbTesBtn:hover{opacity:1;filter:brightness(1.25)}" +
    "#npbTesBox{position:fixed;right:8px;bottom:32px;z-index:1000000;display:none;width:min(440px,92vw);max-height:44vh;overflow:auto;background:#0c192a;border:1px solid #29415e;border-radius:10px;padding:10px 12px;font:11.5px Arial,sans-serif;color:#9eb0c7;line-height:1.6;white-space:pre-wrap;box-shadow:0 10px 40px rgba(0,0,0,.5);text-align:left}" +
    "#npbTesBox .npbTesTtl{color:#55d5ce;font-weight:bold;font-size:11.5px;letter-spacing:.5px;margin:0 0 6px}" +
    "#npbTesBox .npbTesX{float:right;background:none;border:0;color:#7f92ab;cursor:pointer;font:bold 13px Arial,sans-serif;padding:0 2px;margin-left:8px}" +
    "#npbTesBox .npbTesX:hover{color:#eaf2fc}" +
    "#npbChip{position:fixed;top:40px;right:8px;z-index:999990;display:none;align-items:center;gap:8px;" +
      "background:#14243a;border:1px solid #29415e;border-radius:22px;padding:6px 8px 6px 14px;font:12px Arial,sans-serif;" +
      "color:#eaf2fc;box-shadow:0 4px 18px rgba(0,0,0,.35)}" +
    "#npbChip .npbName{font-weight:bold}" +
    "#npbChip .npbRole{color:#55d5ce;font-size:11px}" +
    "#npbChip .npbWarn{color:#ffc46b;font-size:11px}" +
    "#npbChip button{border:0;border-radius:14px;padding:5px 11px;font:bold 11px Arial,sans-serif;cursor:pointer}" +
    "#npbChip .bSet{color:#d9f7e7;background:#16523f}" +
    "#npbChip .bUser{background:#2b5a8f;color:#fff}" +
    "#npbChip .bPw{color:#bcd7f5;background:#1d3252}" +
    "#npbChip .bOut{background:#5a2430;color:#ffb3b3}" +
    "#npbChip button:hover{filter:brightness(1.2)}" +
    ".npbModal{position:fixed;inset:0;z-index:999995;display:none;align-items:center;justify-content:center;" +
      "background:rgba(0,0,0,.55);font-family:Arial,sans-serif}" +
    ".npbModal .npbMCard{width:min(720px,94vw);max-height:84vh;overflow:auto;background:#14243a;color:#eaf2fc;" +
      "border:1px solid #29415e;border-radius:12px;padding:18px 20px;box-shadow:0 14px 50px rgba(0,0,0,.5)}" +
    ".npbModal h3{margin:0 0 4px;font-size:17px}" +
    ".npbModal .npbSub{color:#9eb0c7;font-size:12px;margin:0 0 12px}" +
    ".npbModal table{width:100%;border-collapse:collapse;margin:8px 0 4px}" +
    ".npbModal th{text-align:left;font-size:11px;color:#9eb0c7;letter-spacing:.5px;padding:6px 8px;border-bottom:1px solid #29415e}" +
    ".npbModal td{padding:7px 8px;border-bottom:1px solid #1c3350;font-size:13px;vertical-align:middle}" +
    ".npbModal td.npbAct{white-space:normal}" +
    ".npbModal td.npbAct button{display:inline-block;margin:2px 4px 2px 0}" +
    ".npbModal label{display:block;font-size:11.5px;color:#9eb0c7;margin:10px 0 4px;font-weight:bold}" +
    ".npbModal input,.npbModal select{width:100%;padding:9px 11px;border-radius:8px;border:1px solid #29415e;" +
      "background:#0c192a;color:#eaf2fc;font-size:13px;outline:none}" +
    ".npbModal .npbRow{display:flex;gap:10px}.npbModal .npbRow>div{flex:1}" +
    ".npbModal .npbBtns{margin-top:14px;text-align:right}" +
    ".npbModal button.npbPrim{background:linear-gradient(135deg,#59aaff,#55d5ce);color:#071321;border:0;" +
      "border-radius:8px;padding:9px 16px;font:bold 13px Arial,sans-serif;cursor:pointer}" +
    ".npbModal button.npbSec{background:#1d3252;color:#bcd7f5;border:1px solid #29415e;border-radius:8px;" +
      "padding:9px 14px;font:bold 12px Arial,sans-serif;cursor:pointer;margin-right:6px}" +
    ".npbModal button.npbMini{background:#1d3252;color:#bcd7f5;border:1px solid #29415e;border-radius:7px;" +
      "padding:4px 9px;font:bold 11px Arial,sans-serif;cursor:pointer}" +
    ".npbModal button.npbDel{background:#5a2430;color:#ffb3b3;border:1px solid #7a3542}" +
    ".npbModal button:disabled{opacity:.45;cursor:not-allowed}" +
    ".npbModal .npbWarnBox{background:rgba(255,196,107,.08);border:1px solid rgba(255,196,107,.4);color:#ffc46b;" +
      "border-radius:8px;padding:9px 11px;font-size:12.5px;margin-bottom:10px}" +
    ".npbModal .npbErr{display:none;margin-top:10px;padding:8px 10px;border-radius:8px;font-size:12.5px;" +
      "background:rgba(255,133,133,.09);color:#ff8585;border:1px solid rgba(255,133,133,.35)}" +
    ".npbModal .npbOk{display:none;margin-top:10px;padding:8px 10px;border-radius:8px;font-size:12.5px;" +
      "background:rgba(84,214,160,.09);color:#54d6a0;border:1px solid rgba(84,214,160,.35)}" +
    ".npbModal .npbSyncRow{display:flex;align-items:center;gap:8px;margin-top:12px;border-top:1px solid #29415e;padding-top:12px;flex-wrap:wrap}" +
    ".npbModal .npbSyncTxt{flex:1;min-width:220px;font-size:12px;color:#9eb0c7;line-height:1.5}";

  /* ---------------- markup & wiring ---------------- */
  var gate, chip, chipName, chipRole, chipWarn, btnUsers, btnSet, boxU, boxP;

  function buildUI() {
    var st = document.createElement("style");
    st.id = "npbLoginCss";
    st.textContent = CSS;
    document.head.appendChild(st);

    var appVersion = "v1.2";
    try {
      var meta = document.querySelector('meta[name="npb-version"]');
      if (meta && meta.content) appVersion = meta.content;
    } catch (e) {}

    gate = document.createElement("div");
    gate.id = "npbGate";
    gate.innerHTML =
      /* v1.23: halaman login DUA KOLOM — kartu login (kiri) + KOLOM FOLDER DATA sendiri (kanan) */
      '<div class="npbWrap">' +
        '<div class="npbCard">' +
        '<img class="npbLogo" alt="NPB NYELL" src="data:image/webp;base64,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">' +
        '<h1>NPB NYELL</h1>' +
        '<p class="npbSub">Masuk untuk melanjutkan &middot; ' + esc(appVersion) + '</p>' +
        '<form id="npbLForm" autocomplete="off">' +
          '<label>NAMA PENGGUNA</label>' +
          '<input id="npbLU" type="text" maxlength="40" placeholder="nama pengguna" spellcheck="false">' +
          '<label>KATA SANDI</label>' +
          '<input id="npbLP" type="password" maxlength="100" placeholder="&#8226;&#8226;&#8226;&#8226;&#8226;&#8226;&#8226;&#8226;">' +
          '<button type="submit" class="npbBtnMasuk">MASUK</button>' +
        '</form>' +
        '<div class="npbErr" id="npbLErr"></div>' +
        '<button type="button" class="npbForgot" id="npbLForgot">Lupa kata sandi?</button>' +
        '<div class="npbFBox" id="npbLForgotBox">' +
          '<div class="npbFTtl">LUPA KATA SANDI</div>' +
          '<b>1. Coba sandi bawaan aplikasi.</b><br>' +
          'Sandi bawaan tersimpan DI DALAM APLIKASI dan berlaku sama di semua komputer (selama sandi akun itu belum pernah diganti di folder akun).<br><br>' +
          '<b>2. Anda OPERATOR / bukan admin:</b><br>' +
          'Minta ADMIN mereset kata sandi Anda: admin masuk aplikasi &rarr; tombol PENGGUNA di kanan atas &rarr; pilih nama Anda &rarr; RESET SANDI. Saat login berikutnya Anda wajib membuat kata sandi baru.<br><br>' +
          '<b>3. Anda ADMIN dan sandi di folder akun yang terlupa:</b><br>' +
          'Masuk dari komputer yang masih bisa login &rarr; PENGGUNA &rarr; pilih nama Anda &rarr; RESET SANDI, atau tekan PAKAI SANDI BAWAAN untuk mengosongkan daftar akun di komputer &amp; folder akun itu sehingga sandi bawaan aplikasi kembali berlaku.<br><br>' +
          '<b>4. Tidak ada yang bisa masuk:</b><br>' +
          'Di FOLDER DATA aplikasi \u2014 alamat tetap yang direkomendasikan: <b>\\\\192.168.44.44\\report\\NPB TITIP</b> (buka lewat Windows Explorer di komputer mana pun) \u2014 salin dulu lalu ubah nama / hapus file <b>akun\\pengguna.json</b> (mis. menjadi pengguna-cadangan.json), kemudian buka ulang aplikasi &rarr; sandi bawaan yang tersimpan di dalam aplikasi kembali berlaku. Bila aplikasi komputer ini terhubung ke folder data lain, periksa juga file akun\\pengguna.json di folder itu. Daftar pengguna lama dapat dipulihkan lewat PENGGUNA &rarr; IMPOR FILE AKUN dari file cadangan.<br><br>' +
          'Untuk keamanan, aplikasi tidak dapat menampilkan atau mengirim kata sandi yang lupa.' +
        '</div>' +
        '<div class="npbFoot" id="npbLFoot"></div>' +
      '</div>' +
      /* v1.23: KOLOM FOLDER DATA — panel pilih folder data kini KOLOM SENDIRI di
         halaman login (di kanan kartu login), tidak lagi di dalam kartu login.
         Pilihan folder yang dipilih DISIMPAN (host + IndexedDB + cermin
         localStorage) dan dipakai otomatis setiap aplikasi dibuka. */
      '<div class="npbSide" id="npbGFolder">' +
        '<div class="npbSideTtl">\uD83D\uDCC1 FOLDER DATA</div>' +
        '<div class="npbSideSub">Kolom pilihan folder data &mdash; pilih <b>SEKALI</b>, pilihan <b>TERSIMPAN</b> dan dipakai otomatis setiap aplikasi dibuka.</div>' +
        '<div id="npbGFBody"></div>' +
        '<div class="npbGFStat" id="npbGFStat"></div>' +
      '</div>' +
    '</div>';
    document.body.appendChild(gate);
    /* v1.21: render bagian FOLDER DATA segera setelah kartu login dibangun —
       jangan biarkan kotak folder KOSONG sementara menunggu jawaban folder
       tersimpan dari host (komputer lambat / layanan lokal sibuk). */
    try{if(window.npbGateFolderRefresh)window.npbGateFolderRefresh();}catch(eGFr){}

    chip = document.createElement("div");
    chip.id = "npbChip";
    chip.innerHTML =
      '<span class="npbName" id="npbCName"></span>' +
      '<span class="npbRole" id="npbCRole"></span>' +
      '<span class="npbWarn" id="npbCWarn"></span>' +
      '<button class="bSet" id="npbCSet" title="Pengaturan (khusus admin)">PENGATURAN</button>' +
      '<button class="bUser" id="npbCUsers" title="Kelola pengguna (khusus admin)">PENGGUNA</button>' +
      '<button class="bPw" id="npbCPw" title="Ganti kata sandi sendiri">SANDI</button>' +
      '<button class="bOut" id="npbCOut" title="Keluar">KELUAR</button>';
    document.body.appendChild(chip);
    /* v1.15: TES FOLDER — tombol KECIL tetap di POJOK KANAN BAWAH (halaman login
       & layar utama) + panel hasil kecil yang bisa ditutup. Di halaman login,
       hasil tes juga otomatis tampil di kotak FOLDER DATA pada kartu login. */
    var tesBtn = document.createElement("button");
    tesBtn.id = "npbTesBtn"; tesBtn.type = "button";
    tesBtn.textContent = "TES FOLDER";
    tesBtn.title = "Tes folder data (tulis + baca + hapus) — klik untuk membuka hasil";
    tesBtn.onclick = function () { npbTesClick(); };
    document.body.appendChild(tesBtn);
    var tesBox = document.createElement("div");
    tesBox.id = "npbTesBox";
    tesBox.innerHTML =
      '<button type="button" class="npbTesX" id="npbTesX" title="Tutup">&#10005;</button>' +
      '<div class="npbTesTtl">TES FOLDER</div>' +
      '<div id="npbTesOut">Klik TES FOLDER untuk menguji folder data.</div>';
    document.body.appendChild(tesBox);
    try { document.getElementById("npbTesX").onclick = function () { tesBox.style.display = "none"; }; } catch (eT) {}

    boxU = document.createElement("div");
    boxU.className = "npbModal"; boxU.id = "npbUBox";
    boxU.innerHTML =
      '<div class="npbMCard">' +
        '<h3>KELOLA PENGGUNA</h3>' +
        '<p class="npbSub">SANDI BAWAAN APLIKASI TERSIMPAN DI DALAM APLIKASI dan berlaku sama di semua komputer. ' +
          'Sandi hasil ganti &amp; pengguna tambahan disimpan di file akun\\pengguna.json DI DALAM FOLDER DATA yang terhubung ' +
          '(alamat tetap yang direkomendasikan: \\\\192.168.44.44\\report\\NPB TITIP) — ' +
          'semua komputer yang memakai folder data yang sama otomatis memakai daftar pengguna yang sama, ' +
          'atau salin/impor file akun itu ke komputer lain. Admin: kelola pengguna. Operator: fitur proses.</p>' +
        '<table><thead><tr><th>NAMA</th><th>USERNAME</th><th>PERAN</th><th>AKSI</th></tr></thead>' +
        '<tbody id="npbUList"></tbody></table>' +
        '<div style="border-top:1px solid #29415e;margin-top:10px;padding-top:4px">' +
          '<b style="font-size:12.5px;color:#9eb0c7">TAMBAH PENGGUNA BARU</b>' +
          '<div class="npbRow">' +
            '<div><label>Nama lengkap</label><input id="npbUN" maxlength="40" placeholder="cth: Budi Santoso"></div>' +
            '<div><label>Username</label><input id="npbUU" maxlength="20" placeholder="cth: budi" spellcheck="false"></div>' +
          '</div>' +
          '<div class="npbRow">' +
            '<div><label>Kata sandi awal</label><input id="npbUP" type="password" maxlength="100" placeholder="min. 4 karakter"></div>' +
            '<div><label>Peran</label><select id="npbUR"><option value="operator">Operator</option><option value="admin">Admin</option></select></div>' +
          '</div>' +
          '<div class="npbBtns"><button class="npbPrim" id="npbUAdd">+ TAMBAH</button></div>' +
        '</div>' +
        '<div class="npbSyncRow"><span class="npbSyncTxt" id="npbUSyncStat">Memeriksa folder akun...</span>' +
          '<button class="npbSec" id="npbUPull" title="Ambil daftar pengguna dari akun\\pengguna.json di FOLDER DATA">TARIK DARI FOLDER</button>' +
          '<button class="npbSec" id="npbUPush" title="Simpan daftar pengguna ke akun\\pengguna.json di FOLDER DATA agar semua komputer memakai daftar yang sama">SIMPAN KE FOLDER</button>' +
          '<button class="npbSec" id="npbUImp" title="Ambil daftar pengguna dari file pengguna.json yang disalin manual (USB/email), tanpa folder jaringan">IMPOR FILE AKUN</button>' +
          '<button class="npbSec" id="npbUBase" title="Kosongkan daftar akun di komputer ini & folder akun, lalu kembali memakai sandi bawaan yang tersimpan di dalam aplikasi">PAKAI SANDI BAWAAN</button>' +
          '<input type="file" id="npbUImpFile" accept=".json,application/json" hidden></div>' +
        '<div class="npbErr" id="npbUErr"></div>' +
        '<div class="npbOk" id="npbUOk"></div>' +
        '<div class="npbBtns"><button class="npbSec" id="npbUClose">TUTUP</button></div>' +
      '</div>';
    document.body.appendChild(boxU);

    boxP = document.createElement("div");
    boxP.className = "npbModal"; boxP.id = "npbPBox";
    boxP.innerHTML =
      '<div class="npbMCard">' +
        '<h3>GANTI KATA SANDI</h3>' +
        '<p class="npbSub" id="npbPSub"></p>' +
        '<div class="npbWarnBox" id="npbPWarn" style="display:none">Kata sandi sementara ini wajib diganti sekarang.</div>' +
        '<label>Kata sandi saat ini</label><input id="npbPO" type="password" maxlength="100">' +
        '<label>Kata sandi baru</label><input id="npbPN" type="password" maxlength="100" placeholder="min. 4 karakter">' +
        '<label>Ulangi kata sandi baru</label><input id="npbPN2" type="password" maxlength="100">' +
        '<div class="npbBtns"><button class="npbPrim" id="npbPSave">SIMPAN</button> <button class="npbSec" id="npbPClose">TUTUP</button></div>' +
        '<div class="npbErr" id="npbPErr"></div>' +
        '<div class="npbOk" id="npbPOk"></div>' +
      '</div>';
    document.body.appendChild(boxP);

    /* wiring */
    $("npbLForm").addEventListener("submit", function (ev) { ev.preventDefault(); doLogin(); });
    $("npbLForgot").addEventListener("click", function () {
      var bx = $("npbLForgotBox");
      bx.style.display = bx.style.display === "block" ? "none" : "block";
      this.textContent = bx.style.display === "block" ? "Tutup petunjuk lupa kata sandi" : "Lupa kata sandi?";
    });
    $("npbCOut").addEventListener("click", doLogout);
    $("npbCPw").addEventListener("click", function () { openPw(false); });
    $("npbCUsers").addEventListener("click", openUsers);
    /* v1.84: PENGATURAN (menu AKUN) — jendela pengaturan OTP Telegram
       (token bot + chat id). Tombol HANYA untuk admin (disembunyikan di
       doUnlock untuk operator / browser biasa); host juga menolak
       permintaan non-admin. Tampilan UPDATE+OTP lama DIHAPUS. */
    var btnSetChip = $("npbCSet");
    if (btnSetChip) btnSetChip.addEventListener("click", function () {
      if (window.npbOpenOtpSettings) window.npbOpenOtpSettings();
      else alert("Pengaturan hanya tersedia di dalam aplikasi Bli (NPB NYELL).");
    });
    $("npbUClose").addEventListener("click", function () { boxU.style.display = "none"; });
    $("npbPClose").addEventListener("click", function () { boxP.style.display = "none"; });
    boxU.addEventListener("click", function (ev) { if (ev.target === boxU) boxU.style.display = "none"; });
    boxP.addEventListener("click", function (ev) { if (ev.target === boxP) boxP.style.display = "none"; });
    $("npbUAdd").addEventListener("click", addUser);
    $("npbUPull").addEventListener("click", pullUsers);
    $("npbUPush").addEventListener("click", pushUsers);
    $("npbUImp").addEventListener("click", function () { $("npbUImpFile").click(); });
    $("npbUImpFile").addEventListener("change", importUsers);
    $("npbUBase").addEventListener("click", useBuiltinUsers);
    $("npbPSave").addEventListener("click", savePassword);
  }

  function showErr(id, msg) {
    var el = $(id);
    if (!el) return;
    if (msg) { el.textContent = msg; el.style.display = "block"; }
    else { el.style.display = "none"; el.textContent = ""; }
  }
  function showOk(id, msg) {
    var el = $(id);
    if (!el) return;
    if (msg) { el.textContent = msg; el.style.display = "block"; }
    else { el.style.display = "none"; el.textContent = ""; }
  }

  /* ---------------- kunci / buka ---------------- */
  var lockUntil = 0, fails = 0, gateLocked = true, loginBusy = false;
  function doLock() {
    if (!gate) return;
    gateLocked = true;
    boxU.style.display = "none"; boxP.style.display = "none";
    chip.style.display = "none";
    gate.style.display = "flex";
    $("npbLP").value = "";
    showErr("npbLErr", "");
    try {
      var rem = localStorage.getItem(LS_REMEMBER) || "";
      $("npbLU").value = rem;
    } catch (e) {}
    /* v1.8: kata sandi bawaan tidak ditampilkan di layar login */
    $("npbLFoot").innerHTML = "NPB NYELL &middot; akses dilindungi kata sandi";
    setTimeout(function () { try { $("npbLU").focus(); } catch (e) {} }, 60);
  }
  function doUnlock() {
    if (!gate) return;
    gateLocked = false;
    gate.style.display = "none";
    var u = currentUser();
    if (!u) { doLock(); return; }
    chipName.textContent = u.n || u.u;
    chipRole.textContent = u.r === "admin" ? "Admin" : "Operator";
    chipWarn.textContent = u.m ? "\u26a0 wajib ganti sandi" : "";
    btnUsers.style.display = u.r === "admin" ? "" : "none";
    /* v1.84: tombol PENGATURAN (OTP Telegram) hanya untuk admin DAN hanya
       di dalam aplikasi (butuh jembatan host) — operator tidak pernah
       melihat pengaturan token bot / user id Telegram. */
    btnSet.style.display = (u.r === "admin" && window.__NPB) ? "" : "none";
    chip.style.display = "flex";
    if (u.m) setTimeout(function () { openPw(true); }, 350);
  }

  /* ---------------- login / logout ---------------- */
  function doLogin() {
    if (!gate) return;
    /* v1.22: komputer BARU wajib menyambungkan folder data dulu (sekali saja,
       LANGKAH 1 di kartu login); komputer yang sudah tersambung tidak
       terpengaruh sama sekali. */
    if (window.__npbFolderNeeded && window.__npbFolderNeeded()) {
      showErr("npbLErr", "Sambungkan FOLDER DATA dulu \u2014 klik LANGKAH 1: PILIH FOLDER DATA pada kotak folder di atas (cukup sekali; setelah itu aplikasi mengingatnya selamanya).");
      return;
    }
    /* v1.56: klik MASUK ikut menyambungkan ulang folder data — bila folder
       teringat tetapi izin aksesnya hangus setelah open/close, izin diminta
       di sini (klik MASUK = gerakan pengguna) TANPA memilih folder ulang. */
    var permP = Promise.resolve();
    try{if(!loginBusy&&window.__npbFolderRegrant&&dataFolderHandle&&!dataFolderHandle.fallback)permP=ensureFolderPermission(true).then(function(ok){if(ok)window.npbGateFolderRefresh();}).catch(function(){});}catch(eAR){}
    var uEl = $("npbLU"), pEl = $("npbLP");
    var u = (uEl.value || "").trim(), p = pEl.value || "";
    showErr("npbLErr", "");
    if (!u || !p) { showErr("npbLErr", "Nama pengguna dan kata sandi wajib diisi."); return; }
    var now = Date.now();
    if (now < lockUntil) {
      var sisa = Math.ceil((lockUntil - now) / 1000);
      showErr("npbLErr", "Terlalu banyak percobaan gagal. Coba lagi dalam " + sisa + " detik.");
      return;
    }
    if (loginBusy) return;
    loginBusy = true;
    var mb = document.querySelector("#npbGate .npbBtnMasuk");
    if (mb) { mb.disabled = true; mb.textContent = "MEMERIKSA..."; }
    /* v1.66: sandi diperiksa terhadap daftar akun TERBARU di FOLDER DATA (akun/sandi yang baru dibuat atau
       diganti di komputer lain langsung berlaku, yang dihapus/diganti tidak lagi diterima). Maks. 5 dtk
       menunggu folder; bila folder tak terjangkau, daftar akun komputer ini + akun tertanam yang dipakai. */
    var tunggu = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); }, synced = false;
    /* dialog izin folder maks. 30 dtk; batas 5 dtk baru dihitung SESUDAH izin selesai */
    Promise.race([permP, tunggu(30000)]).then(function () {
      return Promise.race([syncFromFolder().then(function () { synced = true; }), tunggu(5000)]);
    }).catch(function () {}).then(function () {
      loginBusy = false;
      if (mb) { mb.textContent = "MASUK"; mb.disabled = !!(window.__npbFolderNeeded && window.__npbFolderNeeded()); }
      uEl.value = u;
      var user = findUser(u);
      if (user && user.h === hashPw(user.s, p)) { loginOk(user); return; }
      fails++;
      audit("warn", "LOGIN GAGAL: " + u + (user ? " (sandi salah)" : " (user tidak ada)") + (akunReadErr ? " [folder akun: " + akunReadErr + "]" : (synced ? "" : " [folder akun belum terbaca]")));
      if (fails >= 5) {
        lockUntil = Date.now() + 30000; fails = 0;
        showErr("npbLErr", "Terlalu banyak percobaan gagal. Tunggu 30 detik lalu coba lagi.");
      } else {
        showErr("npbLErr", "Nama pengguna atau kata sandi salah. (" + fails + "/5)" +
          ((akunReadErr || !synced) ? " Folder data belum terbaca" + (akunReadErr ? " (" + akunReadErr + ")" : "") + " \u2014 cek izin/jaringan folder." : ""));
      }
      pEl.value = "";
    });
  }
  function loginOk(user) {
    fails = 0; lockUntil = 0;
    writeSess({ u: user.u, n: user.n, r: user.r, t: Date.now() });
    try { localStorage.setItem(LS_REMEMBER, user.u); } catch (e) {}
    audit("info", "LOGIN ok: " + user.u + " (" + user.r + ")");
    doUnlock();
  }
  function doLogout() {
    var u = currentUser();
    audit("info", "LOGOUT: " + (u ? u.u : "?"));
    clearSess();
    doLock();
  }

  /* ---------------- kelola pengguna (admin) ---------------- */
  function openUsers() {
    var me = currentUser();
    if (!me || me.r !== "admin") return;
    showErr("npbUErr", ""); showOk("npbUOk", "");
    renderUserTable();
    refreshSyncLine();
    boxU.style.display = "flex";
  }
  function renderUserTable() {
    var me = currentUser();
    var tb = $("npbUList");
    var html = "";
    var arr = mergedUsers();
    for (var i = 0; i < arr.length; i++) {
      var x = arr[i];
      var isSelf = me && x.u === me.u;
      var emb = isEmbedded(x.u);
      var lastAdmin = x.r === "admin" && countAdmins() <= 1;
      html += "<tr>" +
        "<td>" + esc(x.n) + (isSelf ? ' <span style="color:#55d5ce">(anda)</span>' : "") +
          (emb ? ' <span style="color:#9eb0c7">[bawaan]</span>' : "") + (x.m ? ' <span style="color:#ffc46b">\u26a0</span>' : "") + "</td>" +
        "<td>" + esc(x.u) + "</td>" +
        "<td>" + (x.r === "admin" ? "Admin" : "Operator") + "</td>" +
        '<td class="npbAct">' +
          '<button class="npbMini" data-rst="' + esc(x.u) + '">RESET SANDI</button>' +
          '<button class="npbMini npbDel" data-del="' + esc(x.u) + '"' +
            ((isSelf || lastAdmin || emb) ? " disabled title=\"" + (emb ? "Akun bawaan aplikasi tidak dapat dihapus" : "Tidak boleh dihapus") + "\"" : "") + ">HAPUS</button>" +
        "</td></tr>";
    }
    tb.innerHTML = html;
    var btns = tb.querySelectorAll("[data-rst]");
    for (var a = 0; a < btns.length; a++) {
      btns[a].addEventListener("click", function () { resetPassword(this.getAttribute("data-rst")); });
    }
    var dels = tb.querySelectorAll("[data-del]");
    for (var b = 0; b < dels.length; b++) {
      dels[b].addEventListener("click", function () { deleteUser(this.getAttribute("data-del")); });
    }
  }
  function addUser() {
    showErr("npbUErr", ""); showOk("npbUOk", "");
    var n = ($("npbUN").value || "").trim();
    var u = ($("npbUU").value || "").trim();
    var p = $("npbUP").value || "";
    var r = $("npbUR").value === "admin" ? "admin" : "operator";
    if (!n) { showErr("npbUErr", "Nama lengkap wajib diisi."); return; }
    if (!/^[A-Za-z0-9._-]{3,20}$/.test(u)) {
      showErr("npbUErr", "Username 3-20 karakter, hanya huruf/angka/titik/garis."); return;
    }
    if (findUser(u)) { showErr("npbUErr", "Username \"" + u + "\" sudah dipakai."); return; }
    if (p.length < 4) { showErr("npbUErr", "Kata sandi minimal 4 karakter."); return; }
    var s = makeSalt();
    putRec({ u: u, n: n, r: r, s: s, h: hashPw(s, p), m: 0, d: stamp() });
    state.rev++;
    audit("info", "USER tambah: " + u + " (" + r + ")");
    $("npbUN").value = ""; $("npbUU").value = ""; $("npbUP").value = "";
    renderUserTable();
    persist().then(function (ok) { /* v1.11: kegagalan tulis tidak senyap */
      if (ok) {
        showOk("npbUOk", "Pengguna \"" + u + "\" berhasil ditambahkan & disimpan ke akun\\pengguna.json di FOLDER DATA \u2014 berlaku juga di komputer lain yang memakai folder data yang sama.");
      } else {
        showOk("npbUOk", "Pengguna \"" + u + "\" berhasil ditambahkan di komputer ini.");
        showErr("npbUErr", "PERHATIAN: file akun\\pengguna.json di FOLDER DATA BELUM bisa ditulis (folder data belum tersambung). Pengguna baru baru bisa login di komputer lain setelah FOLDER DATA tersambung lalu klik SIMPAN KE FOLDER.");
      }
    });
  }
  function resetPassword(target) {
    var me = currentUser();
    if (!me || me.r !== "admin") return;
    var found = findUser(target);
    if (!found) return;
    var x = ensureLocalUser(found); /* v1.9: akun bawaan disalin ke daftar folder sebelum diubah */
    var np = prompt('Kata sandi baru untuk "' + target + '" (min. 4 karakter):', "");
    if (np === null) return;
    np = String(np);
    if (np.length < 4) { alertCp("Kata sandi minimal 4 karakter. Reset dibatalkan."); return; }
    x.s = makeSalt(); x.h = hashPw(x.s, np); x.m = 1; x.d = stampAfter(x.d); /* v1.11: tanggal ubah ikut tercatat */
    state.rev++;
    audit("warn", "USER reset sandi: " + target);
    renderUserTable();
    persist().then(function (ok) {
      showOk("npbUOk", "Kata sandi \"" + target + "\" direset. Wajib diganti lagi saat login berikutnya." +
        (ok ? "" : " (tersimpan di komputer ini dulu \u2014 file akun di FOLDER DATA belum bisa ditulis)"));
      if (!ok) showErr("npbUErr", "PERHATIAN: file akun\\pengguna.json di FOLDER DATA BELUM bisa ditulis (folder data belum tersambung). Reset baru berlaku di komputer lain setelah FOLDER DATA tersambung lalu klik SIMPAN KE FOLDER.");
    });
  }
  function deleteUser(target) {
    var me = currentUser();
    if (!me || me.r !== "admin") return;
    if (target === me.u) { alertCp("Tidak bisa menghapus akun Anda sendiri."); return; }
    if (isEmbedded(target)) { alertCp("Akun bawaan aplikasi tidak dapat dihapus."); return; }
    var x = findUser(target);
    if (!x) return;
    if (x.r === "admin" && countAdmins() <= 1) { alertCp("Minimal harus tersisa satu admin."); return; }
    if (!confirm('Hapus pengguna "' + target + '"?')) return;
    putRec({ u: x.u, del: 1, d: stamp() }); /* v1.66: batu nisan, bukan dibuang — supaya penghapusan ikut tersinkron */
    state.rev++; persist();
    audit("warn", "USER hapus: " + target);
    renderUserTable();
    showOk("npbUOk", "Pengguna \"" + target + "\" dihapus.");
  }

  /* ---------------- ganti kata sandi sendiri ---------------- */
  function openPw(isForced) {
    var me = currentUser();
    if (!me) return;
    showErr("npbPErr", ""); showOk("npbPOk", "");
    $("npbPO").value = ""; $("npbPN").value = ""; $("npbPN2").value = "";
    $("npbPSub").textContent = "Akun: " + (me.n || me.u) + " (" + me.u + ")";
    $("npbPWarn").style.display = me.m ? "block" : "none";
    boxP.style.display = "flex";
    try { $("npbPO").focus(); } catch (e) {}
  }
  function savePassword() {
    var me = currentUser();
    if (!me) return;
    me = ensureLocalUser(me); /* v1.9: sandi baru disimpan di folder akun komputer ini */
    showErr("npbPErr", ""); showOk("npbPOk", "");
    var o = $("npbPO").value || "", n = $("npbPN").value || "", n2 = $("npbPN2").value || "";
    if (me.h !== hashPw(me.s, o)) { showErr("npbPErr", "Kata sandi saat ini salah."); return; }
    if (n.length < 4) { showErr("npbPErr", "Kata sandi baru minimal 4 karakter."); return; }
    if (n === o) { showErr("npbPErr", "Kata sandi baru harus berbeda dari yang lama."); return; }
    if (n !== n2) { showErr("npbPErr", "Ulangi kata sandi tidak sama."); return; }
    me.s = makeSalt(); me.h = hashPw(me.s, n); me.m = 0; me.d = stampAfter(me.d); /* v1.11: tanggal ubah ikut tercatat */
    state.rev++;
    audit("info", "SANDI ganti: " + me.u);
    chipWarn.textContent = "";
    boxP.style.display = "none";
    persist().then(function (ok) {
      alertCp("Kata sandi berhasil diganti." + (ok ? "" :
        " Catatan: file akun di FOLDER DATA belum bisa ditulis (folder belum tersambung) \u2014 sandi baru baru berlaku di komputer lain setelah folder tersambung lalu klik SIMPAN KE FOLDER."));
    });
  }
  function alertCp(msg) { try { alert(msg); } catch (e) {} }

  /* ------------- folder akun sendiri + sinkron antar komputer (v1.4) ------------- */
  function syncText() {
    var file = lastFileRev >= 0
      ? "akun\\pengguna.json terbaca (rev " + lastFileRev + ")"
      : "akun\\pengguna.json belum terbaca (folder data belum tersambung?)";
    var warn = akunWriteFailed
      ? " \u00b7 \u26a0 tulisan terakhir ke file akun GAGAL (folder belum tersambung?) \u2014 sambungkan folder lalu klik SIMPAN KE FOLDER"
      : "";
    return "File akun: FOLDER DATA\\akun\\pengguna.json \u00b7 Sumber daftar: " + (state.src || "komputer ini") +
      " \u00b7 " + mergedUsers().length + " pengguna \u00b7 " + file + warn;
  }
  function refreshSyncLine() {
    try { var el = $("npbUSyncStat"); if (el) el.textContent = syncText(); } catch (e) {}
  }
  /* ===== v1.11: PENGGABUNGAN DAFTAR PENGGUNA (TIDAK ADA PENGGUNA YANG HILANG) =====
     mergeUserLists(base, extra): hasil = semua pengguna base + pengguna extra
     yang belum ada. Untuk username sama, rekaman dengan tanggal perubahan (d)
     terbaru yang dipakai — daftar lama dari komputer lain tidak lagi menimpa
     pengguna yang lebih baru. */
  function newerUser(a, b) {
    var da = String((a && a.d) || ""), db2 = String((b && b.d) || "");
    if (!da) return b;
    if (!db2) return a;
    if (db2 !== da) return db2 > da ? b : a;
    if (!!a.del !== !!b.del) return a.del ? a : b; /* v1.66: seri -> penghapusan menang */
    return String(b.h || "") > String(a.h || "") ? b : a; /* seri lain -> pilihan sama di semua komputer (tidak bolak-balik tulis) */
  }
  /* v1.66: bentuk baku daftar untuk membandingkan ISI (urutan baris/kunci tidak berpengaruh) */
  function canon(list) {
    return (list || []).map(function (x) {
      return [x.u, x.n, x.r, x.s, x.h, x.m ? 1 : 0, x.d, x.del ? 1 : 0].join("\u0001");
    }).sort().join("\u0002");
  }
  function mergeUserLists(base, extra) {
    var out = (base || []).slice(), i, j, found;
    for (i = 0; i < (extra || []).length; i++) {
      var x = extra[i]; found = -1;
      for (j = 0; j < out.length; j++) {
        if (String(out[j].u).toLowerCase() === String(x.u).toLowerCase()) { found = j; break; }
      }
      if (found < 0) out.push(x);
      else out[found] = newerUser(out[found], x);
    }
    return out;
  }
  function adoptFile(file, keepLocal) {
    var users = file.users || [], newRev = file.rev || 0, merged = 0;
    if (keepLocal && state.users && state.users.length) {
      var sebelum = users.length, isiFile = canon(users);
      users = mergeUserLists(users, state.users); /* v1.11: pengguna komputer ini jangan hilang */
      merged = users.length - sebelum;
      if (merged <= 0 && canon(users) !== isiFile) merged = 1; /* v1.66: rekaman lokal lebih baru (batu nisan/sandi baru) juga dikirim */
      if (merged > 0) newRev = Math.max(newRev, state.rev || 0) + 1;
    }
    state = { rev: newRev, users: users, src: "folder data (akun\\pengguna.json)" };
    lastFileRev = state.rev;
    try { localStorage.setItem(LS_USERS, JSON.stringify({ rev: state.rev, users: state.users })); } catch (e) {}
    if (merged > 0) {
      audit("warn", "SYNC: " + merged + " pengguna komputer ini digabung ke daftar folder akun (dijaga agar tidak hilang)");
      bridgeWrite(storeText());
    }
  }
  function syncFromFolder() {
    return bridgeRead().then(function (file) {
      if (file) {
        var frev = file.rev || 0;
        if (!state.users.length || frev > (state.rev || 0)) {
          /* file di folder lebih baru -> pakai itu, TAPI pengguna komputer ini
             yang tidak ada di file tetap dipertahankan (digabung) */
          var changed = JSON.stringify(state.users) !== JSON.stringify(file.users) || frev !== (state.rev || 0);
          adoptFile(file, true);
          if (changed) audit("info", "SYNC: daftar pengguna disamakan dengan akun\\pengguna.json (" + liveN() + " pengguna)");
          refreshAfterLoad();
          if (file.from === OLD_DIR) {
            /* daftar masih di file lama -> pindahkan ke folder akun (migrasi) */
            bridgeWrite(storeText()).then(function (ok) {
              if (ok) { state.src = "folder data (akun\\pengguna.json)"; lastFileRev = state.rev;
                        audit("info", "MIGRASI: daftar pengguna dipindah data\\pengguna.json ke akun\\pengguna.json");
                        refreshSyncLine(); }
            });
          }
        } else {
          /* v1.66: rev komputer ini >= rev file -> GABUNG berdasarkan ISI (bukan jumlah/rev): rekaman file yang lebih baru
             (batu nisan, sandi baru) menang atas salinan lokal; rekaman lokal yang belum ada di file dikirim ke file */
          var gabung = mergeUserLists(state.users, file.users || []);
          var isiG = canon(gabung);
          var bedaLokal = isiG !== canon(state.users);
          var perluTulis = isiG !== canon(file.users) || file.from === OLD_DIR;
          if (bedaLokal || perluTulis) {
            state.users = gabung;
            state.rev = Math.max(state.rev || 0, frev) + (perluTulis ? 1 : 0);
            try { localStorage.setItem(LS_USERS, storeText()); } catch (eLSg) {}
            if (bedaLokal) audit("info", "SYNC: daftar pengguna diperbarui dari file akun (" + liveN() + " pengguna)");
          }
          if (perluTulis) bridgeWrite(storeText()).then(function (ok) {
            if (ok) { akunWriteFailed = false; state.src = "folder data (akun\\pengguna.json)"; lastFileRev = state.rev;
                      if (file.from === OLD_DIR) audit("info", "MIGRASI: daftar pengguna dipindah data\\pengguna.json ke akun\\pengguna.json");
                      refreshSyncLine(); }
          });
        }
        if (lastFileRev < 0) lastFileRev = frev;
      }
      /* v1.9: folder TANPA file akun = pakai sandi bawaan aplikasi; daftar
         lokal tidak didorong otomatis (pakai tombol SIMPAN KE FOLDER bila
         memang ingin menyebarkan daftar komputer ini) */
      refreshSyncLine();
    });
  }
  function pullUsers() {
    showErr("npbUErr", ""); showOk("npbUOk", "");
    bridgeRead().then(function (file) {
      if (!file) { showErr("npbUErr", "Tidak bisa menarik: folder data belum tersambung atau akun\\pengguna.json belum ada di dalamnya."); return; }
      adoptFile(file, true); /* v1.11: pengguna komputer ini tidak dihapus */
      if (file.from === OLD_DIR) bridgeWrite(storeText());
      renderUserTable(); refreshSyncLine();
      showOk("npbUOk", "Daftar pengguna diambil dari folder data (" + liveN() + " pengguna).");
      audit("info", "SYNC tarik: " + liveN() + " pengguna dari folder data");
    });
  }
  function pushUsers() {
    showErr("npbUErr", ""); showOk("npbUOk", "");
    if (!state.users.length) { showErr("npbUErr", "Daftar akun komputer ini kosong - sandi bawaan aplikasi sedang berlaku, tidak ada yang perlu disimpan."); return; }
    state.rev = Math.max((state.rev || 0), (lastFileRev < 0 ? 0 : lastFileRev)) + 1;
    bridgeWrite(storeText()).then(function (ok) {
      if (!ok) { showErr("npbUErr", "Gagal menyimpan: folder data belum tersambung."); return; }
      state.src = "folder data (akun\\pengguna.json)"; lastFileRev = state.rev;
      try { localStorage.setItem(LS_USERS, storeText()); } catch (e) {}
      refreshSyncLine();
      showOk("npbUOk", "Daftar pengguna disimpan ke FOLDER DATA\\akun\\pengguna.json. Komputer lain akan memakai daftar ini.");
      audit("info", "SYNC simpan: " + liveN() + " pengguna ke akun\\pengguna.json");
    });
  }
  function importUsers(ev) {
    var f = ev.target && ev.target.files && ev.target.files[0];
    try { ev.target.value = ""; } catch (e) {}
    if (!f) return;
    showErr("npbUErr", ""); showOk("npbUOk", "");
    var rd = new FileReader();
    rd.onload = function () {
      var o = parseStore(String(rd.result || ""));
      if (!o) { showErr("npbUErr", "File tidak valid: harus JSON daftar pengguna hasil SIMPAN KE FOLDER / salinan akun\\pengguna.json."); return; }
      var newRev = Math.max(o.rev || 0, state.rev || 0, lastFileRev < 0 ? 0 : lastFileRev) + 1;
      state = { rev: newRev, users: o.users, src: "impor file (" + f.name + ")" };
      lastFileRev = -1;
      renderUserTable(); refreshSyncLine();
      persist().then(function (ok) { /* v1.11: kegagalan tulis tidak senyap */
        showOk("npbUOk", "Daftar pengguna diimpor dari \"" + f.name + "\" (" + liveN() + " pengguna)" +
          (ok ? " dan disimpan ke akun\\pengguna.json di FOLDER DATA."
              : " di komputer ini. PERHATIAN: FOLDER DATA belum tersambung \u2014 klik SIMPAN KE FOLDER setelah folder tersambung."));
      });
      audit("info", "SYNC impor: " + liveN() + " pengguna dari file " + f.name);
    };
    rd.onerror = function () { showErr("npbUErr", "Gagal membaca file."); };
    rd.readAsText(f);
  }
  /* v1.9: kembali memakai sandi bawaan aplikasi (kosongkan daftar akun lokal + folder) */
  function bridgeRemoveAkun() {
    return akunDir().then(function (dir) {
      if (!dir || dir.fallback) return false;
      /* v1.11: file akun di FOLDER DATA yang terhubung */
      return dir.getDirectoryHandle(AKUN_DIR).then(function (d) {
        return d.removeEntry(AKUN_FILE).then(function () { return true; });
      });
    }).then(function (r) { return r === true; }).catch(function () { return false; });
  }
  function useBuiltinUsers() {
    var me = currentUser();
    if (!me || me.r !== "admin") return;
    if (!confirm("Kosongkan daftar pengguna di komputer ini dan di folder akun (file akun\\pengguna.json dihapus), lalu kembali memakai sandi bawaan yang tersimpan di dalam aplikasi?")) return;
    state = { rev: 0, users: [], src: "" };
    lastFileRev = -1;
    try { localStorage.removeItem(LS_USERS); } catch (e) {}
    bridgeRemoveAkun().then(function (ok) {
      renderUserTable(); refreshSyncLine();
      showOk("npbUOk", ok
        ? "Daftar akun dikosongkan & file akun di folder dihapus. Sandi bawaan aplikasi kembali berlaku."
        : "Daftar akun komputer ini dikosongkan (folder akun tidak terjangkau). Sandi bawaan aplikasi kembali berlaku.");
      audit("warn", "AKUN: kembali ke sandi bawaan aplikasi");
    });
  }
  var hookDone = {};
  function hookFolderChanges() {
    /* setelah FOLDER DATA dipilih/dipulihkan/dilepas -> samakan daftar pengguna */
    ["pickDataFolderCore", "restoreDataFolder", "regrantFolder", "releaseDataFolder"].forEach(function (fn) {
      if (typeof window[fn] !== "function" || hookDone[fn]) return;
      hookDone[fn] = true;
      var orig = window[fn];
      window[fn] = function () {
        var r = orig.apply(this, arguments);
        Promise.resolve(r).then(function () {
          setTimeout(function () { try { syncFromFolder(); } catch (e) {} }, 400);
        }).catch(function () {});
        return r;
      };
    });
  }

  /* ---------------- init ---------------- */
  function refreshAfterLoad() {
    var s = readSess();
    if (s && findUser(s.u)) { doUnlock(); return; }
    if (gateLocked) { doLock(); }
    /* gerbang sudah tampil & belum ada sesi: biarkan apa adanya supaya
       ketikan pengguna tidak terhapus saat sinkron folder selesai */
  }
  function init() {
    buildUI();
    chipName = $("npbCName"); chipRole = $("npbCRole"); chipWarn = $("npbCWarn"); btnUsers = $("npbCUsers"); btnSet = $("npbCSet");
    var ls = readLS();
    if (ls) { state = ls; }
    refreshAfterLoad();          /* tampilkan gerbang dulu, sinkron folder akun menyusul */
    syncFromFolder().then(function () {
      /* v1.9: sandi bawaan aplikasi selalu tersedia dari dalam aplikasi;
         folder akun tidak ditanami akun apa pun sampai ada perubahan nyata */
      refreshAfterLoad();
      hookFolderChanges();
    });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();

  /* ---------------- hook uji ---------------- */
  window.NPBAuth = {
    version: "v1.22",
    isLocked: function () { return gate && gate.style.display !== "none"; },
    me: function () { var u = currentUser(); return u ? { u: u.u, n: u.n, r: u.r, m: !!u.m } : null; },
    userCount: liveN,
    users: function () {
      var out = [];
      for (var i = 0; i < state.users.length; i++) if (!state.users[i].del) out.push({ u: state.users[i].u, r: state.users[i].r });
      return out;
    },
    login: function (u, p) { return doLogin2(u, p); },
    logout: doLogout,
    openUsers: openUsers,
    changePw: function (o, n) { return forceChangePw(o, n); },
    addUserApi: function (n, u, p, r) { return apiAddUser(n, u, p, r); },
    delUserApi: function (t) { return apiDelUser(t); },
    syncInfo: function () { return { src: state.src, rev: state.rev, users: liveN(), lastFileRev: lastFileRev }; },
    pullUsers: pullUsers,
    pushUsers: pushUsers
  };
  function doLogin2(u, p) {
    var user = findUser(u);
    if (!user || user.h !== hashPw(user.s, p)) { audit("warn", "LOGIN GAGAL: " + u); return false; }
    writeSess({ u: user.u, n: user.n, r: user.r, t: Date.now() });
    audit("info", "LOGIN ok: " + user.u + " (" + user.r + ")");
    doUnlock();
    return true;
  }
  function forceChangePw(o, n) {
    var me = currentUser();
    if (!me) return false;
    me = ensureLocalUser(me); /* v1.9: sandi baru disimpan di folder akun komputer ini */
    if (me.h !== hashPw(me.s, o)) return false;
    if (!n || n.length < 4 || n === o) return false;
    me.s = makeSalt(); me.h = hashPw(me.s, n); me.m = 0; me.d = stampAfter(me.d);
    state.rev++; persist();
    audit("info", "SANDI ganti: " + me.u);
    chipWarn.textContent = "";
    return true;
  }
  function apiAddUser(n, u, p, r) {
    if (!/^[A-Za-z0-9._-]{3,20}$/.test(u) || findUser(u) || !p || p.length < 4) return false;
    var s = makeSalt();
    putRec({ u: u, n: n || u, r: r === "admin" ? "admin" : "operator", s: s, h: hashPw(s, p), m: 0, d: stamp() });
    state.rev++; persist();
    audit("info", "USER tambah: " + u + " (" + (r === "admin" ? "admin" : "operator") + ")");
    return true;
  }
  function apiDelUser(t) {
    var me = currentUser();
    if (!me || t === me.u) return false;
    var x = findUser(t);
    if (!x || isEmbedded(t)) return false;
    if (x.r === "admin" && countAdmins() <= 1) return false;
    putRec({ u: x.u, del: 1, d: stamp() });
    state.rev++; persist();
    audit("warn", "USER hapus: " + t);
    return true;
  }
})();
/* ================== AKHIR LOGIN NPB NYELL ================== */

</script>

<meta charset="UTF-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>NPB NYELL</title>
<link rel="icon" type="image/webp" href="data:image/webp;base64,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">
<style>
:root{--bg:#091321;--card:#14243a;--panel:#0c192a;--line:#29415e;--muted:#9eb0c7;--cyan:#55d5ce;--blue:#59aaff;--green:#54d6a0;--red:#ff8585}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:#eaf2fc;font:14px Arial,sans-serif}.container{max-width:1180px;margin:auto;padding:22px 15px}.header{display:flex;align-items:center;gap:12px;margin-bottom:22px}.logo{display:block;height:38px;width:auto;background:none;padding:0;border-radius:0}h1{font-size:29px;margin:5px 0}h2{font-size:19px;margin:0 0 12px}.muted{color:var(--muted);font-size:13px;line-height:1.5}.tabs{display:flex;gap:8px;margin:18px 0}.tab,button{border:0;border-radius:10px;padding:12px 16px;font-weight:bold;cursor:pointer}.tab{background:#263d5a;color:white}.tab.active,.primary{background:linear-gradient(135deg,var(--blue),var(--cyan));color:#071321}.secondary{background:#263d5a;color:white}.danger{background:#713744;color:white}button:disabled{opacity:.4;cursor:not-allowed}.card{background:var(--card);border:1px solid var(--line);border-radius:16px;padding:18px;margin-bottom:16px}.uploads{display:grid;grid-template-columns:1fr 1fr;gap:15px}.drop{display:block;background:var(--panel);border:2px dashed #456481;border-radius:12px;padding:25px 12px;text-align:center;cursor:pointer}.drop input{display:none}.filename{color:var(--cyan);font-size:12px;margin-top:8px;overflow-wrap:anywhere}.rules{display:flex;gap:8px;flex-wrap:wrap;margin:15px 0;align-items:center}.rule{background:#1b304b;padding:9px 12px;border-radius:9px;font-size:13px}.rule b{color:var(--cyan)}.stats{display:grid;grid-template-columns:repeat(4,1fr);gap:10px}.percentStats{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px;margin-top:14px}.percentCard{background:#0d1a2c;border:1px solid var(--line);padding:15px;border-radius:12px}.percentCard strong{display:block;font-size:30px;margin:5px 0}.percentCard span{color:var(--muted);font-size:12px}.percentTrack{height:9px;background:#263d5a;border-radius:20px;overflow:hidden;margin-top:10px}.percentTrack>div{height:100%;width:0;background:linear-gradient(90deg,var(--blue),var(--cyan));border-radius:20px;transition:width .3s}.stat{background:#0d1a2c;border:1px solid var(--line);padding:14px;border-radius:12px}.stat strong{display:block;font-size:25px}.stat span{color:var(--muted);font-size:12px}.cyan{color:var(--cyan)}.red{color:var(--red)}.green{color:var(--green)}.status{color:var(--muted);font-size:13px;margin:14px 0;white-space:pre-wrap}.tablewrap{overflow:auto;max-height:420px;border:1px solid var(--line);border-radius:10px;margin-top:12px}table{border-collapse:collapse;width:100%;min-width:650px;font-size:13px}th,td{padding:10px;border-bottom:1px solid var(--line);text-align:left}th{background:#1b304b;position:sticky;top:0}input[type=search]{width:100%;background:var(--panel);border:1px solid #456481;border-radius:10px;padding:12px;color:white;margin:10px 0}.hidden{display:none!important}.actions{display:flex;flex-wrap:wrap;gap:6px}.pill{display:inline-block;background:#1b304b;padding:5px 8px;border-radius:7px;color:var(--cyan);font-size:12px}.note{border-left:3px solid var(--cyan);padding:9px 12px;background:#0d1a2c;color:var(--muted);font-size:12px;margin-top:12px}.progress{height:7px;background:#263d5a;border-radius:10px;overflow:hidden;margin-top:10px}.progress>div{height:100%;width:0;background:linear-gradient(90deg,var(--blue),var(--cyan));transition:width .2s}.section{margin-top:15px}.dateInput,.dateSelect{background:var(--panel);color:white;border:1px solid #456481;border-radius:10px;padding:10px;font-family:Arial}select.dateSelect{max-width:250px}input[type=date]{color-scheme:dark}.small{font-size:12px;color:var(--muted)}@media(max-width:700px){.uploads{grid-template-columns:1fr}.stats{grid-template-columns:1fr 1fr}.percentStats{grid-template-columns:1fr}h1{font-size:24px}.container{padding:15px 11px}.tabs{flex-wrap:wrap}}
</style>
<style>
/* ====== FITUR CONVERT: LINE00 + PERUBAHAN MINOR/KDSB/FRAC (FINAL 10) ====== */
.cpPanel{background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:14px;margin-bottom:12px}
.cpPanel .cpTitle{font-size:13px;font-weight:bold;color:var(--cyan);letter-spacing:.6px;margin-bottom:10px}
.cpRow{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:8px}
.cpRow label{width:120px;font-weight:bold;font-size:13.5px;flex-shrink:0}
.cpPath{font-size:12.5px;color:var(--muted);word-break:break-all;flex:1;min-width:180px}
.cpStat{font-size:12.5px;color:var(--muted)}
.cpStat.ok{color:var(--green)}
.cpStat.err{color:var(--red)}
.cpStat.dim{color:var(--muted)}
.cpRow input[type=text],.cpRow input[type=date]{background:var(--panel);border:1px solid var(--line);color:#eaf2fb;border-radius:8px;padding:8px 10px;font:inherit;font-size:13.5px}
.cpBtn{background:var(--cyan);color:#071321;border:0;border-radius:8px;padding:7px 13px;font-weight:bold;cursor:pointer;font-size:12.5px}
.cpBtn:hover{filter:brightness(1.1)}
.cpBtn.red{background:var(--red);color:#210a0a}
.cpBigBtn{width:100%;padding:13px 16px;font-size:15px}
.cpBigBtn:disabled{opacity:.5;cursor:wait}
.cpProgWrap{display:flex;gap:8px;align-items:center;margin-top:10px;font-size:12px;color:var(--muted)}
.cpProg{flex:1;height:10px;background:var(--panel);border:1px solid var(--line);border-radius:999px;overflow:hidden}
.cpProg>div{height:100%;width:0;background:linear-gradient(90deg,var(--blue),var(--cyan));transition:width .25s}
.cpStepLbl{font-size:12px;color:var(--cyan);margin-top:6px;min-height:15px}
.cpLogWrap{max-height:320px;overflow:auto;background:#08111f;border:1px solid var(--line);border-radius:10px;padding:10px;margin-top:6px}
.cpLog{font-family:Consolas,Menlo,monospace;font-size:12px;line-height:1.55;color:#d7e4f5;white-space:pre-wrap;word-break:break-word}
.cpSummary{background:rgba(84,214,160,.08);border:1px solid var(--green);border-radius:12px;padding:12px 14px;margin-top:12px;font-size:13px;color:var(--green)}
.cpHint{color:var(--muted);font-size:12.5px;margin:0 0 12px;line-height:1.6}
.cpModal{display:none;position:fixed;inset:0;background:rgba(2,8,20,.72);z-index:9999;align-items:center;justify-content:center;padding:20px}
.cpModalBox{background:var(--card);border:1px solid var(--line);border-radius:16px;padding:20px;max-width:560px;width:100%;max-height:80vh;overflow:auto}
.cpModalBox h3{margin:0 0 12px;font-size:16px;color:var(--cyan)}
.cpModalBody{font-size:13.5px;line-height:1.65;color:#eaf2fb;white-space:normal}
#cpModalBtns{display:flex;gap:8px;margin-top:16px;justify-content:flex-end}
/* ===== v1.7: LAYAR MENU UTAMA (panel folder + grid kartu fitur) ===== */
#npbMenu{margin-top:2px}
#npbMenu .npbMenuHead{font-size:12.5px;color:#9eb0c7;margin:12px 2px;letter-spacing:.5px;font-weight:bold}
#npbMenuGrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(128px,1fr));gap:10px}
.npbFeat{position:relative;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:7px;min-height:92px;
  background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:12px 8px;
  cursor:pointer;text-align:center;color:#eaf2fc;font-family:inherit;
  transition:transform .12s ease,border-color .12s ease,box-shadow .12s ease}
.npbFeat:hover{transform:translateY(-2px);border-color:var(--cyan);box-shadow:0 6px 18px rgba(0,0,0,.45)}
.npbFeat .npbIco{width:36px;height:36px;border-radius:10px;display:flex;align-items:center;justify-content:center;
  font-size:20px;background:rgba(6,182,212,.12);border:1px solid rgba(6,182,212,.35)}
.npbFeat .npbNm{font-size:13px;font-weight:bold;letter-spacing:.3px;line-height:1.25}
#npbNavBar{display:flex;align-items:center;gap:12px;margin:2px 0 10px;flex-wrap:wrap}
#npbNavBar .npbCrumb{font-size:13px;color:#9eb0c7;font-weight:bold;letter-spacing:.5px}
/* ===== v2.0: HALAMAN UTAMA - brand NPB NYELL + judul G034 tampil menarik ===== */
.header .npbBrand{font-size:23px;font-weight:900;letter-spacing:1.6px;color:#eaf2fc;line-height:1.15}
.header .npbBrand .npbBrandNy{background:linear-gradient(90deg,var(--cyan) 0%,var(--blue) 100%);-webkit-background-clip:text;background-clip:text;-webkit-text-fill-color:transparent;color:transparent}
h1.npbHero{margin:8px 0 4px;display:flex;align-items:center;gap:14px;flex-wrap:wrap}
h1.npbHero .npbHeroT{font-size:36px;font-weight:900;letter-spacing:3.5px;background:linear-gradient(92deg,#f2fbff 0%,var(--cyan) 55%,var(--blue) 100%);-webkit-background-clip:text;background-clip:text;-webkit-text-fill-color:transparent;color:transparent;filter:drop-shadow(0 0 16px rgba(85,213,206,.30))}
.npbVerPill{display:inline-flex;align-items:center;gap:7px;vertical-align:middle;background:rgba(6,182,212,.10);border:1px solid rgba(85,213,206,.45);color:var(--cyan);font-size:12px;font-weight:700;letter-spacing:.8px;padding:5px 13px;border-radius:999px;box-shadow:0 0 16px rgba(85,213,206,.16)}
.npbVerPill::before{content:"";width:7px;height:7px;border-radius:50%;background:var(--cyan);box-shadow:0 0 8px var(--cyan);animation:npbVerPulse 2.4s ease-in-out infinite}
@keyframes npbVerPulse{0%,100%{opacity:1}50%{opacity:.35}}
@media(max-width:700px){h1.npbHero .npbHeroT{font-size:27px;letter-spacing:2px}}
</style>

</head>
<body>
<div class="container">
 <div class="header"><img class="logo" alt="NPB" src="data:image/webp;base64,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"><div class="npbBrand">NPB <span class="npbBrandNy">NYELL</span></div></div>
 <h1 class="npbHero"><span class="npbHeroT">G034</span><span class="pill npbVerPill" id="npbVerPill">VERSI v2.0</span></h1>
 <script>try{var npbVm=document.querySelector('meta[name="npb-version"]'),npbVp=document.getElementById("npbVerPill");if(npbVm&&npbVp&&npbVm.content)npbVp.textContent="VERSI "+npbVm.content;}catch(e){}</script>
 <div id="npbNavBar" class="hidden"><button class="secondary" id="npbBackMenu" onclick="npbShowMenu()">&#8962; MENU UTAMA</button><span class="npbCrumb" id="npbCrumb"></span></div>
 <!-- v1.14: panel PILIH FOLDER DATA pindah ke HALAMAN LOGIN (npbGFolder) — layar utama bebas pemilih folder -->
 <input id="folderDirInput" type="file" webkitdirectory class="hidden" aria-hidden="true" tabindex="-1" title="Mode kompatibel: pilih folder data">
 <div class="tabs hidden"><button class="tab" id="tabSalin" onclick="switchTab('salin')">📋 SALIN FILE</button><button class="tab" id="tabSchedule" onclick="switchTab('schedule')">🗓️ JADWAL</button><button class="tab" id="tabPbro" onclick="switchTab('pbro')">📦 PBRO</button><button class="tab" id="tabMonitoring" onclick="switchTab('monitoring')">🔎 MONITORING</button><button class="tab" id="tabCline00" onclick="switchTab('cline00')">📐 LINE00</button><button class="tab" id="tabPfrac" onclick="switchTab('pfrac')">🔢 FRAC</button><button class="tab" id="tabPkdsb" onclick="switchTab('pkdsb')">📝 KDSB</button><button class="tab" id="tabPminor" onclick="switchTab('pminor')">📊 MINOR</button><button class="tab" id="tabDpddup" onclick="switchTab('dpddup')">🔁 ID DPD DOUBLE</button><button class="tab" id="tabKkso" onclick="switchTab('kkso')">🏭 KKSO</button></div>

 <div id="npbMenu">
  <div class="npbMenuHead">PILIH FITUR</div>
  <div id="npbMenuGrid">
   <button class="npbFeat" id="npbFeatSumber" onclick="npbOpen('sumber')" style="border-color:var(--cyan)"><span class="npbIco">📥</span><span class="npbNm">SUMBER DATA</span></button>
   <button class="npbFeat" id="npbFeatSalin" onclick="npbOpen('salin')" style="border-color:var(--cyan)"><span class="npbIco">📋</span><span class="npbNm">SALIN FILE</span></button>
   <button class="npbFeat" id="npbFeatSchedule" onclick="npbOpen('schedule')"><span class="npbIco">🗓️</span><span class="npbNm">JADWAL</span></button>
   <button class="npbFeat" id="npbFeatPbro" onclick="npbOpen('pbro')"><span class="npbIco">📦</span><span class="npbNm">PBRO</span></button>
   <button class="npbFeat" id="npbFeatMonitoring" onclick="npbOpen('monitoring')"><span class="npbIco">🔎</span><span class="npbNm">MONITORING</span></button>
   <button class="npbFeat" id="npbFeatLine00" onclick="npbOpen('cline00')"><span class="npbIco">📐</span><span class="npbNm">LINE00</span></button>
   <button class="npbFeat" id="npbFeatFrac" onclick="npbOpen('pfrac')"><span class="npbIco">🔢</span><span class="npbNm">FRAC</span></button>
   <button class="npbFeat" id="npbFeatKdsb" onclick="npbOpen('pkdsb')"><span class="npbIco">📝</span><span class="npbNm">KDSB</span></button>
   <button class="npbFeat" id="npbFeatMinor" onclick="npbOpen('pminor')"><span class="npbIco">📊</span><span class="npbNm">MINOR</span></button>
   <button class="npbFeat" id="npbFeatDpddup" onclick="npbOpen('dpddup')"><span class="npbIco">🔁</span><span class="npbNm">ID DPD DOUBLE</span></button>
   <button class="npbFeat" id="npbFeatKkso" onclick="npbOpen('kkso')"><span class="npbIco">🏭</span><span class="npbNm">KKSO</span></button>
   <button class="npbFeat" id="npbFeatExpdate" onclick="npbOpen('expdate')"><span class="npbIco">⏳</span><span class="npbNm">EXPDATE</span></button>
   <button class="npbFeat" id="npbFeatItb" onclick="npbOpen('itb')" title="Deteksi stok stagnan (28/14/7/3 hari)"><span class="npbIco">&#10052;</span><span class="npbNm">ITEM TIDAK BERGERAK</span></button>
  </div>
 </div>

 <!-- v1.44: FITUR SUMBER DATA — 8 SLOT FILE PERMANEN (sesuai revisi: SLOT HANYA FILE) -->
 <!-- v1.45: panel DATA SERVER — salin HRGBELI, TRNH (sesuai tanggal) & MASTER DC dari folder server yang didaftarkan per NAMA SERVER; digabung jadi satu di layar SUMBER DATA -->
 <!-- v1.46: perbaikan dialog pilih folder server — mode kompatibel dibuka sinkron pada klik (anti "Tidak ada folder dipilih"), keterangan batal/0-file dipisah, klik ulang langsung jalan -->
 <!-- v1.48: CARI OTOMATIS — semua folder berbeda di server diperiksa otomatis (kedalaman 8 tingkat), file terbaik tiap jenis disalin langsung ke slot -->
 <!-- v1.47: pemilih folder 0 file (folder jaringan/ponsel) → klik sekali lagi membuka jendela PILIH FILE biasa (bisa masuk \\server\share) + tombol PILIH FILE SERVER -->
 <section id="sumberModule" class="hidden">
  <div class="card">
   <h2>📥 SUMBER DATA &mdash; 9 Slot File (Permanen)</h2>
   <div class="actions" style="margin:10px 0 8px">
    <button class="secondary" onclick="sumberRestoreFromFolder()" title="Isi ulang slot dari folder data">PULIHKAN DARI FOLDER</button>
    <button class="secondary" onclick="sumberRender()" title="Muat ulang tampilan slot &amp; riwayat">SEGARKAN TAMPILAN</button>
   </div>
   <span class="pill" id="sumberInfo">SUMBER: memuat...</span>
   <div class="status" id="sumberStatus">Pilih file untuk tiap slot.</div>
   <div class="cpPanel" id="sumberAutoPanel" style="margin-top:10px">
    <div class="cpTitle">FOLDER SUMBER OTOMATIS <span class="cpStat dim" id="sumberAutoName">belum ada folder</span></div>
    <div class="cpRow"><button class="cpBtn" id="sumberAutoPick" title="Pilih folder sumber sekali — file diambil otomatis sesuai nama slot, di folder itu MAUPUN semua subfoldernya (8 tingkat).">PILIH FOLDER SUMBER</button><button class="cpBtn" id="sumberAutoNow" disabled title="Pindai folder sumber + semua subfolder (8 tingkat), lalu ambil file yang lebih baru">AMBIL SEKARANG</button><button class="cpBtn red hidden" id="sumberAutoDel" title="Lepas folder sumber">LEPAS</button><label class="cpStat" style="width:auto;font-weight:normal"><input type="checkbox" id="sumberAutoOn" checked> otomatis saat dibuka</label><label class="cpStat" style="width:auto;font-weight:normal"><input type="checkbox" id="sumberAutoMove" checked> pindahkan file asli ke BACKUP</label></div>
    <div class="status" id="sumberAutoStatus" style="margin:6px 0 0;white-space:pre-line">Belum ada folder sumber.</div>
   </div>
   <div id="sumberGrid"></div>
   <input type="file" id="sumberPickInput" class="hidden" aria-hidden="true" tabindex="-1">
   <input type="file" id="sumberSrvDirInput" webkitdirectory class="hidden" aria-hidden="true" tabindex="-1" title="Mode kompatibel: pilih folder server">
   <input type="file" id="sumberSrvFileInput" multiple class="hidden" aria-hidden="true" tabindex="-1" title="Pilih file di folder server">
   <!-- v1.58: panel DATA SERVER & CARI OTOMATIS disembunyikan (penyederhanaan SUMBER DATA). Elemen dipertahankan karena daftar lokasi SALIN FILE memakai kode yang sama. -->
   <div class="cpPanel hidden" id="sumberServerPanel" style="margin-top:14px">
    <div class="cpTitle">DATA SERVER &mdash; SALIN HRGBELI &middot; TRNH (SESUAI TANGGAL) &middot; MASTER DC DARI SERVER</div>
    <div class="cpRow"><label style="min-width:210px">SERVER:</label><select id="sumberServerSel" class="dateSelect" style="min-width:240px;max-width:340px" onchange="sumberServerSelChange(this.value)" title="Pilih server tempat file disalin"></select><button class="cpBtn" onclick="sumberServerAdd()" title="Daftarkan server baru">＋ TAMBAH SERVER</button><button class="cpBtn" id="sumberServerEditBtn" onclick="sumberServerEdit()" title="Pilih ulang folder data server">GANTI FOLDER</button><button class="cpBtn" onclick="sumberServerFilePick()" title="Pilih file langsung di folder server">PILIH FILE SERVER</button><button class="cpBtn red" id="sumberServerDelBtn" onclick="sumberServerDel()" title="Hapus server dari daftar">HAPUS</button><button class="cpBtn" id="sumberServerAutoBtn" onclick="sumberSrvAuto()" title="Cari otomatis file terbaru di semua folder server">🔍 CARI OTOMATIS</button><button class="cpBtn" id="sumberServerScanBtn" onclick="sumberSrvScanUI()" title="Pindai folder server">SALIN DARI SERVER</button></div>
    <div class="cpRow hidden" id="sumberServerAddRow"><label style="min-width:210px">NAMA SERVER BARU:</label><input type="text" id="sumberServerName" class="dateInput" style="min-width:200px;max-width:280px" placeholder="mis. DC G034 / SERVER JKT" maxlength="60"><button class="cpBtn" onclick="sumberServerSave()">PILIH FOLDER &amp; SIMPAN</button><button class="cpBtn red" onclick="sumberServerCancel()">BATAL</button><span class="cpStat dim">Isi nama server, klik PILIH FOLDER &amp; SIMPAN.</span></div>
    <span class="pill" id="sumberSrvInfo">DATA SERVER: memuat...</span>
    <div id="sumberSrvScanPanel" class="hidden" style="margin-top:10px">
     <div class="cpRow"><label style="min-width:210px">TRNH SESUAI TANGGAL:</label><input type="date" id="sumberSrvDate" class="dateInput" onchange="sumberSrvRenderList()" title="Filter TRNH sesuai tanggal"><button class="cpBtn" onclick="sumberSrvScanUI()" title="Pindai ulang folder server">PINDAI ULANG</button><span class="cpStat dim">Kosongkan tanggal untuk menampilkan semua file TRNH.</span></div>
     <div class="tablewrap" style="max-height:300px"><table><thead><tr><th style="width:36px">✓</th><th>Jenis</th><th>File (jalur di folder server)</th><th>Ukuran</th><th>Tgl File</th></tr></thead><tbody id="sumberSrvListBody"><tr><td colspan="5">Belum dipindai — klik SALIN DARI SERVER.</td></tr></tbody></table></div>
     <div class="actions" style="margin:8px 0 4px"><button class="primary" onclick="sumberSrvToSlots()" title="Salin file tercentang ke slot SUMBER">📥 SALIN KE SUMBER (PERMANEN + BACKUP)</button><button class="secondary" onclick="sumberSrvToFolder()" title="Salin file tercentang ke folder pilihan">📁 SALIN KE FOLDER PILIHAN...</button></div>
    </div>
    <div class="status" id="sumberSrvStatus">Belum ada server terdaftar.</div>
   </div>
   <div class="cpPanel" style="margin-top:14px">
    <div class="cpTitle">RIWAYAT BACKUP UPLOAD</div>
    <div class="tablewrap" style="max-height:300px"><table><thead><tr><th>Waktu</th><th>Fitur</th><th>Slot</th><th>Nama File</th><th>Ukuran</th><th>Backup</th></tr></thead><tbody id="sumberLogBody"><tr><td colspan="6">Belum ada upload.</td></tr></tbody></table></div>
   </div>
  </div>
 </section>

 <section id="salinModule" class="hidden">
  <div class="card">
   <h2>📋 SALIN FILE &mdash; cari nama file, urut dari yang terbaru (Hari-H &amp; H-1), lalu salin</h2>
   <div class="cpPanel">
    <div class="cpTitle">1. LOKASI PENCARIAN</div>
    <div id="sfRoots" style="margin:6px 0"></div>
    <div class="cpRow"><label style="min-width:150px">NAMA LOKASI BARU:</label><input type="text" id="sfRootName" class="dateInput" style="min-width:220px;max-width:300px" placeholder="mis. T DATA HARIAN 2026 / Z" maxlength="60"><button class="cpBtn" onclick="sfAddRoot()" title="Pilih folder (mis. T:\16. DATA HARIAN\2026 atau Z:\) lalu simpan sebagai lokasi pencarian">＋ TAMBAH LOKASI (PILIH FOLDER)</button></div>
   </div>
   <div class="cpPanel" style="margin-top:10px">
    <div class="cpTitle">2. PENCARIAN</div>
    <div class="cpRow"><label style="min-width:150px">NAMA FILE YANG DICARI:</label><input type="text" id="sfQuery" class="dateInput" style="min-width:300px;max-width:460px" placeholder="mis. lpp, hrgbeli, minor — cukup nama depan, boleh beberapa dipisah koma/spasi" onkeydown="if(event.key==='Enter')sfSearch()"><button class="cpBtn" id="sfBtnSearch" onclick="sfSearch()">CARI FILE</button><button class="cpBtn red" id="sfBtnStop" onclick="sfStop()" disabled>BERHENTI</button></div>
    <div class="cpRow"><label style="min-width:150px">TANGGAL HARI-H:</label><input type="text" id="sfHariH" class="dateInput" style="width:130px" maxlength="10" placeholder="dd-mm-yyyy" title="Format 25-12-2026. Kosongkan untuk tidak membatasi tanggal."></div>
    <div class="cpRow"><label><input type="checkbox" id="sfSkipSys" checked> Lewati folder sistem &amp; program (Windows, Program Files, AppData, Recycle Bin, folder tersembunyi)</label></div>
    <div class="cpRow"><label><input type="checkbox" id="sfSkipLbl" checked> Lewati folder yang namanya mengandung 'NPB', 'G251', 'G288', 'Depo', atau 'IGR' (tidak dibuka)</label></div>
    <div class="cpRow"><label><input type="checkbox" id="sfLatest" checked> Tampilkan hanya file TERBARU per nama (versi lama dengan nama sama disembunyikan)</label></div>
    <div class="cpRow"><label style="min-width:150px">KEDALAMAN MAKS.:</label><input type="number" id="sfDepth" class="dateInput" style="width:80px" min="1" max="40" value="12"></div>
    <div class="status" id="sfStatus">Siap. Centang lokasi pencarian, ketik nama file, lalu klik CARI FILE.</div>
   </div>
   <div class="cpPanel" style="margin-top:10px">
    <div class="cpTitle">3. HASIL PENCARIAN <span class="pill" id="sfSelCount">0 dari 0 file dipilih untuk disalin</span></div>
    <div class="cpRow"><span class="cpStat" id="sfDestName" style="width:auto">FOLDER TUJUAN SIMPAN: belum dipilih</span><button class="cpBtn" id="sfBtnDest" onclick="sfPickDest()" title="Pilih folder tujuan penyimpanan SEKALI SAJA — folder ini diingat dan dipakai terus untuk semua salinan berikutnya di komputer ini. Ganti bila ingin memilih folder lain.">PILIH FOLDER TUJUAN</button></div>
    <div class="actions" style="margin:6px 0">
     <button class="secondary" onclick="sfSetAll(true)">PILIH SEMUA</button>
     <button class="secondary" onclick="sfSetAll(false)">KOSONGKAN PILIHAN</button>
     <button class="primary" id="sfBtnCopy" onclick="sfCopy()" disabled title="Salin SEMUA file yang tercentang sekaligus ke folder tujuan — hanya bertanya folder tujuan bila belum pernah dipilih (sekali saja)">💾 SIMPAN FILE YANG DIPILIH</button>
    </div>
    <div class="tablewrap" style="max-height:380px"><table><thead><tr><th style="width:36px">✓</th><th style="width:40px">No.</th><th>Nama file</th><th>Date Modified</th><th>Ukuran</th><th>Lokasi file</th></tr></thead><tbody id="sfBody"><tr><td colspan="6">Belum ada pencarian.</td></tr></tbody></table></div>
    <div id="sfQuerySummary" class="status" style="display:none;margin:6px 0 0;white-space:pre-line"></div>
   </div>
   <div class="cpPanel" style="margin-top:10px">
    <div class="cpTitle">LOG AKTIVITAS</div>
    <pre id="sfLog" style="max-height:200px;overflow:auto;font:12px Consolas,monospace;white-space:pre-wrap;margin:4px 0"></pre>
   </div>
  </div>
 </section>
 <section id="scheduleModule" class="hidden">
  <div class="card">
   <h2>Upload Data Jadwal</h2>
   <div class="uploads">
    <div><p>01. PLAN PICK</p><label class="drop">📊<br><b>Pilih PLAN PICK</b><input id="planFile" type="file" accept=".xlsx,.xls,.csv,.tsv"><div class="filename" id="planName">Belum dipilih</div></label></div>
    <div><p>02. JADWAL PENGIRIMAN</p><label class="drop">🗓️<br><b>Pilih jadwal</b><input id="scheduleFile" type="file" accept=".xlsx,.xls,.csv,.tsv"><div class="filename" id="scheduleName">Belum dipilih</div></label></div>
   </div>
   <div class="rules"><div class="rule">PLAN <b>1</b> = ALL</div><div class="rule">PLAN kosong = TDKPB</div><div class="rule">PLAN <b>T</b> = TDKPB</div></div>
   <div class="actions"><button class="primary" id="processScheduleBtn" onclick="processScheduleFiles()" disabled>PROSES JADWAL</button><input type="date" id="scheduleHistDate" class="dateInput" title="Tanggal riwayat untuk hasil ini (boleh diubah manual)"><button class="secondary" onclick="loadDated('schedule')" title="Muat hasil sesuai tanggal di kotak tanggal">MUAT TANGGAL INI</button><button class="danger" onclick="deleteDated('schedule')">HAPUS TANGGAL INI</button><button class="danger" onclick="deleteAllHistory('schedule')">HAPUS SEMUA RIWAYAT</button><select id="scheduleHistList" class="dateSelect" onchange="pickHistDate('schedule',this.value)"></select><button class="secondary" id="planCsvBtn" onclick="exportPlanUploadCSV()" disabled title="Unduh isi file PLAN PICK yang diupload, apa adanya">CSV PLAN (UPLOAD)</button><button class="secondary" id="scheduleCsvBtn" onclick="exportScheduleUploadCSV()" disabled title="Unduh isi file jadwal yang diupload, apa adanya">CSV JADWAL (UPLOAD)</button><button class="secondary" id="scheduleXlsxBtn" onclick="exportScheduleXLSX()" disabled>DOWNLOAD EXCEL</button></div>
   <span class="pill" id="scheduleHistInfo">Riwayat: -</span>
   <div class="progress"><div id="scheduleProgress"></div></div><div id="scheduleStatus" class="status">Silakan pilih kedua file.</div>
  </div>
  <div id="scheduleResults" class="hidden">
   <div class="card"><h2>Ringkasan Hasil Jadwal</h2><div class="stats">
    <div class="stat"><strong id="sMatched">0</strong><span>Toko cocok</span></div><div class="stat"><strong class="cyan" id="sChanged">0</strong><span>Jadwal diperbaiki</span></div><div class="stat"><strong class="red" id="sMissing">0</strong><span>Toko tidak ditemukan</span></div><div class="stat"><strong class="red" id="sUnknown">0</strong><span>PLAN tidak dikenali</span></div>
   </div><div class="percentStats">
    <div class="percentCard"><span>Persentase Kecocokan PLAN PICK vs Jadwal Upload</span><strong class="cyan" id="sFit">0%</strong><span id="sFitDesc">-</span><div class="percentTrack"><div id="sFitBar"></div></div></div>
   </div><div class="rules"><span class="pill" id="sUpdated">-</span></div></div>
   <div class="card"><h2>🔎 Daftar Toko Tidak Sesuai</h2><input type="search" id="searchMismatch" placeholder="Cari kode atau nama toko..." oninput="renderMismatch()"><div class="tablewrap"><table><thead><tr><th>Kode Toko</th><th>Nama Toko</th><th>Jumlah Selisih</th><th>Tanggal Berbeda</th></tr></thead><tbody id="mismatchBody"></tbody></table></div></div>
   <div class="card"><h2>Detail Perbedaan Jadwal</h2><input type="search" id="searchDetail" placeholder="Cari kode toko, nama, atau tanggal..." oninput="renderDetails()"><div class="tablewrap"><table><thead><tr><th>Kode Toko</th><th>Nama Toko</th><th>Tanggal</th><th>Jadwal Awal</th><th>Jadwal Baru</th></tr></thead><tbody id="detailBody"></tbody></table></div></div>
   <div class="card"><h2>⚠️ Toko Tidak Ditemukan di PLAN</h2><div class="tablewrap"><table><thead><tr><th>Kode Toko</th><th>Nama Toko</th><th>Jumlah Tanggal Terjadwal</th></tr></thead><tbody id="missingBody"></tbody></table></div></div>
   <div class="card"><h2>Nilai PLAN Tidak Dikenali</h2><div class="tablewrap"><table><thead><tr><th>Kode Toko</th><th>Nama Toko</th><th>Tanggal</th><th>Nilai PLAN</th></tr></thead><tbody id="unknownBody"></tbody></table></div></div>
  </div>
 </section>

 <section id="pbroModule" class="hidden">
  <div class="card"><h2>Upload Data PBRO</h2>
   <label class="drop">📦<br><b>Pilih File PBRO</b><input id="pbroFile" type="file" accept=".xlsx,.xls,.csv,.tsv"><div class="filename" id="pbroName">Belum dipilih</div></label>
   <div class="actions" style="margin-top:15px"><button class="primary" id="processPbroBtn" onclick="processPbroFile()" disabled>PROSES PBRO</button><input type="date" id="pbroHistDate" class="dateInput" title="Tanggal riwayat untuk hasil ini (boleh diubah manual)"><button class="secondary" onclick="loadDated('pbro')" title="Muat hasil sesuai tanggal di kotak tanggal">MUAT TANGGAL INI</button><button class="danger" onclick="deleteDated('pbro')">HAPUS TANGGAL INI</button><button class="danger" onclick="deleteAllHistory('pbro')">HAPUS SEMUA RIWAYAT</button><select id="pbroHistList" class="dateSelect" onchange="pickHistDate('pbro',this.value)"></select><button class="secondary" id="pbroCsvBtn" onclick="exportPbroUploadCSV()" disabled title="Unduh isi file PBRO yang diupload, apa adanya">CSV PBRO (UPLOAD)</button><button class="secondary" id="pbroFtCsvBtn" onclick="exportFtCSV()" disabled title="Unduh hasil perhitungan FT PROMOSI (bukan data upload)">CSV FT PROMOSI (HASIL)</button><button class="secondary" id="pbroXlsxBtn" onclick="exportPbroXLSX()" disabled>DOWNLOAD EXCEL (2 HASIL)</button></div>
   <span class="pill" id="pbroHistInfo">Riwayat: -</span>
   <div class="progress"><div id="pbroProgress"></div></div><div id="pbroStatus" class="status">Belum ada file dipilih.</div>
  </div>
  <div id="pbroResults" class="hidden">
   <div class="card"><h2>Hasil 1 — PBRO</h2><div class="stats">
    <div class="stat"><strong id="pTotalQty">0</strong><span>Total QTY</span></div><div class="stat"><strong id="pStoreCount">0</strong><span>Toko unik</span></div><div class="stat"><strong id="pAverage">0</strong><span>Rata-rata QTY/toko</span></div><div class="stat"><strong id="pRows">0</strong><span>Baris dihitung</span></div>
   </div><div class="rules"><span class="pill" id="pPrdcd">PRDCD unik: 0</span><span class="pill" id="pInvalid">QTY tidak valid: 0</span><span class="pill" id="pUpdated">-</span></div></div>
   <div class="card"><h2>Hasil 2 — FT PROMOSI (PIVOT PLU/PRDCD)</h2>
    <div class="stats">
     <div class="stat"><strong class="cyan" id="ftQty">0</strong><span>QTY (AVERAGE FT PROMOSI, DEPAN SAJA)</span></div><div class="stat"><strong id="ftItem">0</strong><span>ITEM (COUNT FT PROMOSI)</span></div><div class="stat"><strong id="ftTotalFt">0</strong><span>TOTAL FT PROMOSI (SUM)</span></div><div class="stat"><strong class="red" id="ftRemoved">0</strong><span>PLU/PRDCD FT=0 DIHAPUS</span></div>
    </div>
    <p class="note hidden" id="ftNote"></p>
   </div>
   <div class="card"><h2>🔎 Tabel Pencarian Hasil</h2>
    <div class="tabs" style="margin:2px 0 6px"><button type="button" class="tab active" id="tabSearchPbro" onclick="switchSearchTable('pbro')">Hasil 1 — PBRO</button><button type="button" class="tab" id="tabSearchFt" onclick="switchSearchTable('ft')">Hasil 2 — FT PROMOSI</button></div>
    <input type="search" id="searchUnified" placeholder="Cari toko..." oninput="renderSearchTable()">
    <div class="tablewrap"><table><thead id="searchUnifiedHead"><tr><th>No.</th><th>Toko</th><th>Total QTY</th><th>Jumlah Baris</th><th>PRDCD Unik</th></tr></thead><tbody id="searchUnifiedBody"></tbody></table></div>
   </div>
  </div>
 </section>
<div class="cpModal" id="cpModal">
  <div class="cpModalBox">
    <h3 id="cpModalTitle">Konfirmasi</h3>
    <div class="cpModalBody" id="cpModalBody"></div>
    <div id="cpModalBtns"></div>
  </div>
 </div>
<section id="cline00Module" class="hidden">
  <div class="card">
   <h2>📐 LINE00 — Pemetaan &amp; Analisa Line 00</h2>
   <div class="cpPanel">
    <div class="cpTitle">FILE INPUT</div>
    <div class="cpRow"><label>Minor.csv:</label><span class="cpPath" id="cp00MinorName">belum dipilih</span>
      <button class="cpBtn" id="cp00MinorBtn">Upload</button><input type="file" id="cp00MinorInput" accept=".csv" hidden>
      <span class="cpStat" id="cp00MinorStat"></span></div>
    <div class="cpRow"><label>Lpp.csv:</label><span class="cpPath" id="cp00LppName">belum dipilih</span>
      <button class="cpBtn" id="cp00LppBtn">Upload</button><input type="file" id="cp00LppInput" accept=".csv" hidden>
      <span class="cpStat" id="cp00LppStat"></span></div>
    <div class="cpRow"><label>hrgbeli.csv:</label><span class="cpPath" id="cp00HrgbeliName">belum dipilih</span>
      <button class="cpBtn" id="cp00HrgbeliBtn">Upload</button><input type="file" id="cp00HrgbeliInput" accept=".csv" hidden>
      <span class="cpStat" id="cp00HrgbeliStat"></span></div>
    <div class="cpRow"><label>pluline00.csv:</label><span class="cpStat dim" id="cp00PluStat">0 PLU tersimpan</span>
      <button class="cpBtn" onclick="cp00PluUpload()">Upload</button><input type="file" id="cp00PluInput" accept=".csv" hidden>
      <button class="cpBtn red" onclick="cp00PluClear()">Hapus semua</button></div>
    <div class="cpRow"><label>ketplu.csv:</label><span class="cpStat dim" id="cp00KetStat">0 PLU tersimpan</span>
      <button class="cpBtn" onclick="cp00KetUpload()">Upload</button><input type="file" id="cp00KetInput" accept=".csv" hidden>
      <button class="cpBtn red" onclick="cp00KetClear()">Hapus semua</button></div>
    <div class="cpRow"><label>SUMBER:</label><button class="cpBtn" onclick="sumberInjectFeature('cline00')" title="v1.44: ambil MINOR, LPP &amp; HRGBELI dari slot file SUMBER">📥 AMBIL DARI SUMBER</button>
      <span class="cpStat dim" id="sumberHintCline00"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpRow"><label>Tanggal Proses:</label><input type="text" id="cp00Tgl" size="10" placeholder="DD/MM/YYYY">
    </div>
    <button class="primary cpBigBtn" id="cp00Btn" onclick="cp00Start()">PROSES LINE00</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="cp00Bar"></div></div></div>
    <div class="cpStepLbl" id="cp00Step"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="cp00Log"></div></div>
   </div>
   <div class="cpSummary" id="cp00Summary" style="display:none"></div>
  </div>
 </section>
<section id="pfracModule" class="hidden">
  <div class="card">
   <h2>🔢 PERUBAHAN FRAC — Tren &amp; Deteksi Perubahan Frac</h2>
   <div class="cpPanel">
    <div class="cpTitle">FOLDER SUMBER</div>
    <div class="cpRow"><label>Folder:</label><span class="cpPath" id="cpFrFolder"></span>
      <button class="cpBtn" id="cpFrPick" title="v1.89: pilih folder sumber sendiri (mis. output\2611 atau folder prdDD.csv mana pun) — dialog folder asli aplikasi; di browser biasa memakai pilih folder unggahan">PILIH FOLDER</button>
      <button class="cpBtn" id="cpFrAuto">Auto (YYBLN)</button><input type="file" id="cpFrFolderInput" webkitdirectory hidden></div>
    <div class="cpRow"><span class="cpStat" id="cpFrFiles"></span></div>
    <div class="cpRow"><span class="cpStat dim" id="cpFrH" style="white-space:pre-wrap"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">FALLBACK DESKRIPSI (OPSIONAL)</div>
    <div class="cpRow"><label>Minor.csv:</label><span class="cpPath" id="cpFrMinorName">belum dipilih</span>
      <button class="cpBtn" id="cpFrMinorBtn">Upload</button><input type="file" id="cpFrMinorInput" accept=".csv" hidden>
      <span class="cpStat" id="cpFrMinorStat"></span></div>
    <div class="cpRow"><label>SUMBER:</label><button class="cpBtn" onclick="sumberInjectFeature('pfrac')" title="v1.44: ambil MINOR dari slot file SUMBER">📥 AMBIL DARI SUMBER</button>
      <span class="cpStat dim" id="sumberHintPfrac"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpRow"><label>Tanggal Proses:</label><input type="text" id="cpFrTgl" size="10" placeholder="DD/MM/YYYY">
    </div>
    <button class="primary cpBigBtn" id="cpFrBtn" onclick="cpFrStart()">PROSES PERUBAHAN FRAC</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="cpFrBar"></div></div></div>
    <div class="cpStepLbl" id="cpFrStep"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="cpFrLog"></div></div>
   </div>
   <div class="cpSummary" id="cpFrSummary" style="display:none"></div>
  </div>
 </section>
<section id="pkdsbModule" class="hidden">
  <div class="card">
   <h2>📝 PERUBAHAN KDSB — Tren KDSB Harian &amp; Analisa Perubahan</h2>
   <div class="cpPanel">
    <div class="cpTitle">FOLDER SUMBER</div>
    <div class="cpRow"><label>Folder:</label><span class="cpPath" id="cpKdFolder"></span>
      <button class="cpBtn" id="cpKdPick" title="v1.89: pilih folder sumber sendiri (mis. output\2611 atau folder prdDD.csv mana pun) — dialog folder asli aplikasi; di browser biasa memakai pilih folder unggahan">PILIH FOLDER</button>
      <button class="cpBtn" id="cpKdAuto">Auto (YYBLN)</button><input type="file" id="cpKdFolderInput" webkitdirectory hidden></div>
    <div class="cpRow"><span class="cpStat" id="cpKdFiles"></span></div>
    <div class="cpRow"><span class="cpStat dim" id="cpKdH" style="white-space:pre-wrap"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpRow"><label>Tanggal Proses:</label><input type="text" id="cpKdTgl" size="10" placeholder="DD/MM/YYYY">
    </div>
    <button class="primary cpBigBtn" id="cpKdBtn" onclick="cpKdStart()">PROSES PERUBAHAN KDSB</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="cpKdBar"></div></div></div>
    <div class="cpStepLbl" id="cpKdStep"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="cpKdLog"></div></div>
   </div>
   <div class="cpSummary" id="cpKdSummary" style="display:none"></div>
  </div>
 </section>
<section id="pminorModule" class="hidden">
  <div class="card">
   <h2>📊 PERUBAHAN MINOR — Tren Minor Toko Harian &amp; Analisa Perubahan</h2>
   <div class="cpPanel">
    <div class="cpTitle">FOLDER SUMBER</div>
    <div class="cpRow"><label>Folder:</label><span class="cpPath" id="cpMnFolder"></span>
      <button class="cpBtn" id="cpMnPick" title="v1.89: pilih folder sumber sendiri (mis. output\2611 atau folder prdDD.csv mana pun) — dialog folder asli aplikasi; di browser biasa memakai pilih folder unggahan">PILIH FOLDER</button>
      <button class="cpBtn" id="cpMnAuto">Auto (YYBLN)</button><input type="file" id="cpMnFolderInput" webkitdirectory hidden></div>
    <div class="cpRow"><span class="cpStat" id="cpMnFiles"></span></div>
    <div class="cpRow"><span class="cpStat dim" id="cpMnH" style="white-space:pre-wrap"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpRow"><label>Tanggal Proses:</label><input type="text" id="cpMnTgl" size="10" placeholder="DD/MM/YYYY">
    </div>
    <button class="primary cpBigBtn" id="cpMnBtn" onclick="cpMnStart()">PROSES PERUBAHAN MINOR</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="cpMnBar"></div></div></div>
    <div class="cpStepLbl" id="cpMnStep"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="cpMnLog"></div></div>
   </div>
   <div class="cpSummary" id="cpMnSummary" style="display:none"></div>
  </div>
 </section>
<section id="monitoringModule" class="hidden">

  <div class="card">
   <h2>🔎 Monitoring Kecocokan Data</h2>
   <div class="uploads">
    <div><p>01. DATA CANVAS (CSV)</p><label class="drop">📄<br><b>Pilih Data Canvas</b><input id="monitorCsvFile" type="file" accept=".csv,.tsv,.xlsx,.xlsm"><div class="filename" id="monitorCsvName">Belum dipilih</div></label></div>
    <div><p>02. DATA PEMBANDING (EXCEL/CSV)</p><label class="drop">📊<br><b>Pilih Data Pembanding</b><input id="monitorXlsxFile" type="file" accept=".xlsx,.xlsm,.csv,.tsv"><div class="filename" id="monitorXlsxName">Belum dipilih</div></label></div>
   </div>
   <div class="actions" style="margin-top:15px"><button class="primary" id="processMonitoringBtn" onclick="processMonitoringFiles()" disabled>PROSES MONITORING</button><input type="date" id="monitorHistDate" class="dateInput" title="Tanggal riwayat untuk hasil ini (boleh diubah manual)"><button class="secondary" onclick="loadDated('monitoring')" title="Muat hasil sesuai tanggal di kotak tanggal">MUAT TANGGAL INI</button><button class="danger" onclick="deleteDated('monitoring')">HAPUS TANGGAL INI</button><button class="danger" onclick="deleteAllHistory('monitoring')">HAPUS SEMUA RIWAYAT</button><select id="monitorHistList" class="dateSelect" onchange="pickHistDate('monitoring',this.value)"></select><button class="secondary" id="canvasCsvBtn" onclick="exportCanvasUploadCSV()" disabled title="Unduh isi file Canvas yang diupload, apa adanya">CSV CANVAS (UPLOAD)</button><button class="secondary" id="pembandingCsvBtn" onclick="exportPembandingUploadCSV()" disabled title="Unduh isi file Pembanding yang diupload, apa adanya">CSV PEMBANDING (UPLOAD)</button><button class="secondary" id="monitorXlsxExportBtn" onclick="exportMonitoringXLSX()" disabled>DOWNLOAD HASIL EXCEL</button></div>
   <span class="pill" id="monitorHistInfo">Riwayat: -</span>
   <div class="status" id="monitorStatus">Silakan pilih kedua file.</div>
  </div>
  <div id="monitorResults" class="hidden">
   <div class="card"><h2>Ringkasan Monitoring</h2><div class="stats">
    <div class="stat"><strong id="mTotal">0</strong><span>Total kombinasi data</span></div><div class="stat"><strong class="green" id="mMatch">0</strong><span>Semua cocok</span></div><div class="stat"><strong class="red" id="mDifferent">0</strong><span>QTY/CTN berbeda</span></div><div class="stat"><strong class="cyan" id="mMissing">0</strong><span>Hanya ada di satu file</span></div>
   </div><div class="rules"><span class="pill" id="mUpdated">-</span></div></div>
   <div class="card"><h2>Filter Hasil Monitoring</h2>
    <div class="uploads">
     <input type="search" id="mFilterNopick" placeholder="Filter NOPICK..." oninput="renderMonitoring()">
     <input type="search" id="mFilterPrdcd" placeholder="Filter PRDCD..." oninput="renderMonitoring()">
     <input type="search" id="mFilterToko" placeholder="Filter TOKO..." oninput="renderMonitoring()">
     <select id="mFilterStatus" onchange="renderMonitoring()" style="background:var(--panel);color:white;border:1px solid #456481;border-radius:10px;padding:12px"><option value="">Semua status</option><option value="COCOK">Semua cocok</option><option value="BERBEDA">QTY/CTN berbeda</option><option value="TIDAK ADA DI CANVAS">Tidak ada di Canvas</option><option value="TIDAK ADA DI PEMBANDING">Tidak ada di Pembanding</option></select>
    </div>
    <input type="search" id="mFilterAll" placeholder="Cari seluruh kolom..." oninput="renderMonitoring()">
    <div class="tablewrap"><table style="min-width:1050px"><thead><tr><th>NOPICK</th><th>PRDCD</th><th>TOKO</th><th>QTY Canvas</th><th>QTY Pembanding</th><th>CTN Canvas</th><th>CTN Pembanding</th><th>Status</th></tr></thead><tbody id="monitorBody"></tbody></table></div>
    
   </div>
  </div>
 </section>
<section id="dpddupModule" class="hidden">
  <div class="card">
   <h2>🔁 MONITORING ID DPD DOUBLE &mdash; per LINE</h2>
   <div class="uploads">
    <div><p>📄 FILE PLANOGRAM (CSV)</p><label class="drop">🔁<br><b>Pilih ListingPlanogram.csv</b><input id="dpddupCsvFile" type="file" accept=".csv,.tsv,.txt"><div class="filename" id="dpddupCsvName">Belum dipilih</div></label></div>
   </div>
   <div class="actions" style="margin-top:15px">
     <button class="primary" id="processDpddupBtn" onclick="cpDdStart()" disabled>PROSES MONITORING</button>
     <select id="dpddupLineFilter" class="dateSelect" onchange="cpDdRender()" title="Filter tampilan per LINE"><option value="">SEMUA LINE</option></select>
     <select id="dpddupStatusFilter" class="dateSelect" onchange="cpDdRender()" title="Filter status ID_DPD">
       <option value="BERMASALAH">HANYA BERMASALAH (DOUBLE/TIDAK URUT/GESER ID)</option><option value="DOUBLE">HANYA DOUBLE</option><option value="TIDAK URUT">HANYA TIDAK URUT</option><option value="GESER ID">HANYA GESER ID</option><option value="">SEMUA STATUS</option><option value="OK">HANYA OK</option><option value="KOSONG">HANYA KOSONG</option><option value="KOSONG_TANPA">HANYA KOSONG (TANPA LINE 90,91,92,93,95,96,99,00)</option>
     </select>
     <button class="secondary" id="dpddupCsvDupBtn" onclick="cpDdDownloadDup(false)" disabled title="Unduh semua baris BERMASALAH (DOUBLE/TIDAK URUT/GESER ID, semua LINE), urut LINE -> RAK -> SHELF -> CELL -> SUBCELL">CSV BERMASALAH</button>
     <button class="secondary" onclick="cpDdDownloadDup(true)" id="dpddupCsvDupLineBtn" disabled title="Unduh baris bermasalah hanya untuk LINE terpilih di filter, urut RAK -> SHELF -> CELL -> SUBCELL">CSV BERMASALAH (LINE TERPILIH)</button>
     <button class="secondary" id="dpddupCsvAllBtn" onclick="cpDdDownloadAll()" disabled title="Unduh semua baris urut LINE -> RAK -> SHELF -> CELL -> SUBCELL; ID_DPD kosong tetap kosong">CSV MONITORING (SEMUA BARIS)</button>
     <button class="secondary" id="dpddupCsvEmptyBtn" onclick="cpDdDownloadEmpty()" disabled title="v1.60: Unduh semua baris ID_DPD KOSONG dari SEMUA LINE kecuali LINE 90, 91, 92, 93, 95, 96, 99 & 00(0), urut LINE -> RAK -> SHELF -> CELL -> SUBCELL">CSV ID KOSONG (TANPA 90-93,95,96,99 & 00)</button>
   </div>
   <span class="pill" id="dpddupInfo">File: -</span>
   <div class="status" id="dpddupStatus">Silakan pilih file ListingPlanogram CSV.</div>
  </div>
  <div id="dpddupResults" class="hidden">
   <div class="card"><h2>Ringkasan Monitoring</h2><div class="stats">
    <div class="stat"><strong id="ddTotal">0</strong><span>Total Baris Diperiksa</span></div>
    <div class="stat"><strong id="ddSkip00">0</strong><span>Baris LINE 00 (dilewati)</span></div>
    <div class="stat"><strong class="green" id="ddFilled">0</strong><span>ID_DPD Terisi (diperiksa)</span></div>
    <div class="stat"><strong id="ddEmpty">0</strong><span>ID_DPD Kosong (tetap kosong)</span></div>
    <div class="stat"><strong id="ddEmptyExc">0</strong><span>ID DPD Kosong (tanpa LINE 90,91,92,93,95,96,99,00)</span></div>
    <div class="stat"><strong id="ddLines">0</strong><span>Jumlah LINE</span></div>
    <div class="stat"><strong class="red" id="ddDupIds">0</strong><span>ID_DPD Double</span></div>
    <div class="stat"><strong class="red" id="ddDupRows">0</strong><span>Baris Terlibat Double</span></div>
    <div class="stat"><strong class="red" id="ddUrut">0</strong><span>Baris ID Tidak Urut</span></div>
    <div class="stat"><strong class="red" id="ddShould">0</strong><span>Baris ID &ne; SEHARUSNYA</span></div>
    <div class="stat"><strong class="red" id="ddDupLines">0</strong><span>LINE Bermasalah (double/tidak urut)</span></div>
   </div></div>
   <div class="card"><h2>Ringkasan per LINE</h2>
     <div class="tablewrap" style="max-height:320px"><table><thead><tr><th>LINE</th><th>Total Baris</th><th>ID_DPD Terisi</th><th>ID_DPD Kosong</th><th>ID Terkecil</th><th>ID Terbesar</th><th>ID Double</th><th>Baris Double</th><th>Tidak Urut</th><th>ID &ne; Seharusnya</th><th>Saran Roling</th><th>Status</th></tr></thead><tbody id="dpddupLineBody"></tbody></table></div>
   </div>
   <div class="card"><h2>Hasil Monitoring &mdash; urut LINE &rarr; RAK &rarr; SHELF &rarr; CELL &rarr; SUBCELL (cek ID_DPD mengikuti urutan fisik)</h2>
     <input type="search" id="dpddupSearch" placeholder="Cari LINE, RAK, ID_DPD, PLU, NAMA..." oninput="cpDdRender()">
     <div class="tablewrap" style="max-height:520px"><table style="min-width:1500px"><thead><tr><th>LINE</th><th>RAK</th><th>SHELF</th><th>CELL</th><th>SUBCELL</th><th>ID_DPD</th><th>ID_DPD SEHARUSNYA</th><th>SARAN ROLING</th><th>STATUS</th><th>Muncul</th><th>PLU</th><th>NAMA</th><th>Baris File</th></tr></thead><tbody id="dpddupBody"></tbody></table></div>
   </div>
  </div>
 </section>
<section id="kksoModule" class="hidden">
  <div class="card">
   <h2>&#127981; KKSO &mdash; LINEVIRTUAL &amp; RESUME_VIR (port kkso.prg)</h2>
   <div class="cpPanel">
    <div class="cpTitle">FILE INPUT WAJIB</div>
    <div class="cpRow"><label>SUMBER:</label><button class="cpBtn" onclick="sumberInjectFeature('kkso')" title="v1.44: ambil MSTXHG, LPP, DISP, MASTER DC &amp; STOR dari slot file SUMBER">📥 AMBIL DARI SUMBER</button>
      <span class="cpStat dim" id="sumberHintKkso"></span></div>
    <div class="cpRow"><label>MSTXHG{bln}*.CSV:</label><span class="cpPath" id="kksoMstxName">belum dipilih</span>
      <button class="cpBtn" id="kksoMstxBtn">Upload</button><input type="file" id="kksoMstxInput" accept=".csv" multiple hidden>
      <span class="cpStat" id="kksoMstxStat"></span></div>
    <div class="cpRow"><label>LPP.csv:</label><span class="cpPath" id="kksoLppName">belum dipilih</span>
      <button class="cpBtn" id="kksoLppBtn">Upload</button><input type="file" id="kksoLppInput" accept=".csv" hidden>
      <span class="cpStat" id="kksoLppStat"></span></div>
    <div class="cpRow"><label>DISP.csv:</label><span class="cpPath" id="kksoDispName">belum dipilih</span>
      <button class="cpBtn" id="kksoDispBtn">Upload</button><input type="file" id="kksoDispInput" accept=".csv" hidden>
      <span class="cpStat" id="kksoDispStat"></span></div>
    <div class="cpRow"><label>MASTERDC (.DBF/.CSV):</label><span class="cpPath" id="kksoMdcName">belum dipilih</span>
      <button class="cpBtn" id="kksoMdcBtn">Upload</button><input type="file" id="kksoMdcInput" accept=".dbf,.csv" hidden>
      <span class="cpStat" id="kksoMdcStat"></span></div>
    <div class="cpRow"><label>VIRTUAL.csv:</label><span class="cpPath" id="kksoVirName">belum dipilih</span>
      <button class="cpBtn" id="kksoVirBtn">Upload</button><input type="file" id="kksoVirInput" accept=".csv" hidden>
      <span class="cpStat" id="kksoVirStat"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">FILE OPSIONAL</div>
    <div class="cpRow"><label>STOR (.DBF/.CSV):</label><span class="cpPath" id="kksoStorName">belum dipilih</span>
      <button class="cpBtn" id="kksoStorBtn">Upload</button><input type="file" id="kksoStorInput" accept=".dbf,.csv" hidden>
      <span class="cpStat" id="kksoStorStat"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">SALIN MSTXHG &amp; MASTERDC DARI SERVER</div>
    <div class="cpRow"><button class="cpBtn" id="kksoSalinBtn">PILIH FOLDER SERVER &amp; SALIN MSTXHG + MASTERDC</button><button class="cpBtn hidden" id="kksoSalinGanti" title="Pilih folder server lain">GANTI FOLDER</button>
      <input id="kksoSalinDirInput" type="file" webkitdirectory class="hidden" aria-hidden="true" tabindex="-1" title="Mode kompatibel: pilih folder sumber file KKSO">
      <span class="cpStat" id="kksoSalinSrc">folder: &mdash;</span></div>
    <div id="kksoSalinList"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">PARAMETER PROSES</div>
    <div class="cpRow"><label>Tanggal Proses:</label><input type="text" id="kksoTgl" size="10" placeholder="DD/MM/YYYY">
    </div>
    <button class="primary cpBigBtn" id="kksoBtn" onclick="kksoStart()">PROSES KKSO</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="kksoBar"></div></div></div>
    <div class="cpStepLbl" id="kksoStep"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="kksoLog"></div></div>
   </div>
   <div class="cpSummary" id="kksoSummary" style="display:none"></div>
  </div>
  <div id="kksoResults" class="hidden">
   <div class="card"><h2>Ringkasan KKSO</h2><div class="stats">
    <div class="stat"><strong id="kksoS1">0</strong><span>File MSTXHG diproses</span></div>
    <div class="stat"><strong id="kksoS2">0</strong><span>Baris mutasi RTYPE=Y G034</span></div>
    <div class="stat"><strong id="kksoS3">0</strong><span>PLU mutasi (NKL)</span></div>
    <div class="stat"><strong id="kksoS4">0</strong><span>SO awal (LPP)</span></div>
    <div class="stat"><strong class="cyan" id="kksoS5">0</strong><span>SO2 aktif (LT 00/99/blank dihapus)</span></div>
    <div class="stat"><strong class="red" id="kksoS6">0</strong><span>Penanda TYPE &gt;5 JT</span></div>
    <div class="stat"><strong class="cyan" id="kksoS8">0</strong><span>LINEVIRTUAL (baris virtual)</span></div>
    <div class="stat"><strong class="green" id="kksoS9">0</strong><span>RESUME_VIR (LT virtual)</span></div>
    <div class="stat"><strong id="kksoS10">0</strong><span>Lokasi unik VIRTUAL.csv</span></div>
   </div><div class="rules"><span class="pill" id="kksoPillInfo">-</span></div></div>
   <div class="card"><h2>Laporan HASIL &mdash; unduh CSV (jumlah baris dalam kurung)</h2>
    <div id="kksoDl" style="display:flex;flex-wrap:wrap;gap:8px;margin-top:6px"></div>
    <div style="margin-top:12px;display:flex;gap:8px;flex-wrap:wrap">
      <button class="secondary" onclick="kksoDownloadAll()" title="Unduh semua laporan CSV satu per satu">UNDUH SEMUA CSV</button>
      <button class="secondary" onclick="kksoSaveFolder()" title="Tulis ulang semua laporan ke FOLDER DATA\laporan\*.csv">SIMPAN HASIL KE FOLDER DATA</button>
    </div>
   </div>
   <div class="card"><h2>Preview Laporan</h2>
    <select id="kksoPrevSel" class="dateSelect" onchange="kksoRenderPrev()" style="max-width:520px"></select>
    <div class="tablewrap" style="max-height:520px;margin-top:8px"><table><thead id="kksoPrevHead"></thead><tbody id="kksoPrevBody"></tbody></table></div>
    <div class="status" id="kksoPrevInfo"></div>
   </div>
  </div>
 </section>
 <section id="expdateModule" class="hidden">
  <div class="card">
   <h2>&#9203; EXPDATE &mdash; Umur Exp STORAGE &amp; DISPLAY (port expdate.prg)</h2>
   <div class="cpPanel">
    <div class="cpTitle">FILE INPUT</div>
    <div class="cpRow"><label>SUMBER:</label><button class="cpBtn" onclick="sumberInjectFeature('expdate')" title="ambil LPP, DISP, MASTER DC &amp; STORAGE dari slot file SUMBER (STORAGE = file STOR yang sama dgn KKSO)">📥 AMBIL DARI SUMBER</button>
      <span class="cpStat dim" id="sumberHintExp"></span></div>
    <div class="cpRow"><label>LPP.csv:</label><span class="cpPath" id="expLppName">belum dipilih</span>
      <button class="cpBtn" id="expLppBtn">Upload</button><input type="file" id="expLppInput" accept=".csv" hidden>
      <span class="cpStat" id="expLppStat"></span></div>
    <div class="cpRow"><label>DISP.csv:</label><span class="cpPath" id="expDispName">belum dipilih</span>
      <button class="cpBtn" id="expDispBtn">Upload</button><input type="file" id="expDispInput" accept=".csv" hidden>
      <span class="cpStat" id="expDispStat"></span></div>
    <div class="cpRow"><label>STORAGE.csv:</label><span class="cpPath" id="expStoName">belum dipilih</span>
      <button class="cpBtn" id="expStoBtn">Upload</button><input type="file" id="expStoInput" accept=".csv" hidden>
      <span class="cpStat" id="expStoStat"></span></div>
    <div class="cpRow"><label>MASTERDC (.DBF/.CSV):</label><span class="cpPath" id="expMdcName">belum dipilih</span>
      <button class="cpBtn" id="expMdcBtn">Upload</button><input type="file" id="expMdcInput" accept=".dbf,.csv" hidden>
      <span class="cpStat" id="expMdcStat"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">FILE TETAP &mdash; upload sekali, tersimpan sampai diganti</div>
    <div class="cpRow"><label>UMUR.csv:</label><span class="cpPath" id="expUmurName">belum pernah diupload</span>
      <button class="cpBtn" id="expUmurBtn">Upload</button><input type="file" id="expUmurInput" accept=".csv" hidden>
      <span class="cpStat" id="expUmurStat"></span></div>
    <div class="cpRow"><label>PSPQ (.DBF/.CSV):</label><span class="cpPath" id="expPspqName">bawaan (tabel LT &rarr; ZONA)</span>
      <button class="cpBtn" id="expPspqBtn">Upload</button><input type="file" id="expPspqInput" accept=".dbf,.csv" hidden>
      <span class="cpStat" id="expPspqStat"></span></div>
    <div class="cpRow"><label>RM.csv:</label><span class="cpPath" id="expRmName">belum dipilih</span>
      <button class="cpBtn" id="expRmBtn">Upload</button><input type="file" id="expRmInput" accept=".csv,.txt" hidden>
      <span class="cpStat" id="expRmStat"></span></div>
    <div class="cpRow"><label>FOKUS.csv:</label><span class="cpPath" id="expFokName">belum dipilih</span>
      <button class="cpBtn" id="expFokBtn">Upload</button><input type="file" id="expFokInput" accept=".csv,.txt" hidden>
      <span class="cpStat" id="expFokStat"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">PARAMETER PROSES</div>
    <div class="cpRow"><label>Tanggal (DATE()):</label><input type="text" id="expTgl" size="10" placeholder="DD/MM/YYYY">
    </div>
    <button class="primary cpBigBtn" id="expBtn" onclick="expStart()">PROSES EXPDATE</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="expBar"></div></div></div>
    <div class="cpStepLbl" id="expStep"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="expLog"></div></div>
   </div>
   <div class="cpSummary" id="expSummary" style="display:none"></div>
  </div>
  <div id="expResults" class="hidden">
   <div class="card"><h2>Ringkasan EXPDATE</h2><div class="stats">
    <div class="stat"><strong id="expS1">0</strong><span>SO (LPP.csv)</span></div>
    <div class="stat"><strong id="expS2">0</strong><span>EXPE (UMUR.csv)</span></div>
    <div class="stat"><strong id="expS3">0</strong><span>STORA (STORAGE.csv)</span></div>
    <div class="stat"><strong id="expS4">0</strong><span>DISX (DISP.csv)</span></div>
    <div class="stat"><strong class="cyan" id="expS5">0</strong><span>ST setelah LPP&gt;0</span></div>
    <div class="stat"><strong class="cyan" id="expS6">0</strong><span>ST setelah FRAC&gt;0</span></div>
    <div class="stat"><strong class="green" id="expS7">0</strong><span>ST akhir (tanpa LT A1/B1)</span></div>
    <div class="stat"><strong class="red" id="expS8">0</strong><span>DISPLAY TDK FIFO (LPP&gt;0)</span></div>
   </div><div class="rules"><span class="pill" id="expPillInfo">-</span></div></div>
   <div class="card"><h2>Laporan HASIL &mdash; unduh CSV (jumlah baris dalam kurung)</h2>
    <div id="expDl" style="display:flex;flex-wrap:wrap;gap:8px;margin-top:6px"></div>
    <div style="margin-top:12px;display:flex;gap:8px;flex-wrap:wrap">
      <button class="secondary" onclick="expDownloadAll()">UNDUH SEMUA CSV</button>
      <button class="secondary" onclick="expSaveFolder()" title="Tulis ulang semua laporan ke FOLDER DATA\laporan\*.csv">SIMPAN HASIL KE FOLDER DATA</button>
    </div>
   </div>
   <div class="card"><h2>Banding dengan hasil FoxPro</h2>
    <div class="cpRow"><label>HASIL\*.DBF:</label><span class="cpPath" id="expCmpName">belum dipilih</span>
      <button class="cpBtn" id="expCmpBtn">Pilih file DBF</button><input type="file" id="expCmpInput" accept=".dbf" multiple hidden></div>
    <div id="expCmpOut"></div>
   </div>
   <div class="card"><h2>Preview Laporan</h2>
    <select id="expPrevSel" class="dateSelect" onchange="expRenderPrev()" style="max-width:520px"></select>
    <div class="tablewrap" style="max-height:520px;margin-top:8px"><table><thead id="expPrevHead"></thead><tbody id="expPrevBody"></tbody></table></div>
    <div class="status" id="expPrevInfo"></div>
   </div>
  </div>
 </section>

 <!-- v1.90: ITEM TIDAK BERGERAK — port modul Python item_tidak_bergerak.py
      (aplikasi lama); sesuai permintaan pemilik, mesin fitur ini MURNI RUST
      native di host (src/itb.rs, endpoint /api/itb/process) — tanpa mesin JS. -->
 <section id="itbModule" class="hidden">
  <div class="card">
   <h2>&#10052; ITEM TIDAK BERGERAK &mdash; Deteksi Stok Stagnan (Stuck 28/14/7/3 Hari)</h2>
   <div class="cpPanel">
    <div class="cpTitle">FILE INPUT</div>
    <div class="cpRow"><label>SUMBER:</label><button class="cpBtn" onclick="sumberInjectFeature('itb')" title="v1.93: hanya ambil TRNH HARIAN (TRNH1) &amp; MASTER DC dari slot file SUMBER — TRNH BULANAN (TRNH2) TIDAK diambil dari sumber (upload manual)">&#128229; AMBIL DARI SUMBER</button>
      <span class="cpStat dim" id="sumberHintItb"></span></div>
    <div class="cpRow"><label>TRNH HARIAN (TRNH1) &mdash; stok H-1 s.d H-6:</label><span class="cpPath" id="itbTrnh1Name">belum dipilih</span>
      <button class="cpBtn" id="itbTrnh1Btn">Upload</button><input type="file" id="itbTrnh1Input" accept=".csv,.dbf" hidden>
      <span class="cpStat" id="itbTrnh1Stat"></span></div>
    <div class="cpRow"><label>TRNH BULANAN (TRNH2) &mdash; stok H-7 s.d H-31:</label><span class="cpPath" id="itbTrnh2Name">belum dipilih</span>
      <button class="cpBtn" id="itbTrnh2Btn">Upload</button><input type="file" id="itbTrnh2Input" accept=".csv,.dbf" hidden>
      <span class="cpStat" id="itbTrnh2Stat"></span></div>
    <div class="cpRow"><label>MASTERDC (.DBF/.CSV):</label><span class="cpPath" id="itbMdcName">belum dipilih</span>
      <button class="cpBtn" id="itbMdcBtn">Upload</button><input type="file" id="itbMdcInput" accept=".dbf,.csv" hidden>
      <span class="cpStat" id="itbMdcStat"></span></div>
    <div class="cpRow"><label>KETPLU (plu,ket) &mdash; kolom depo:</label><span class="cpPath" id="itbKetName">belum dipilih</span>
      <button class="cpBtn" id="itbKetBtn">Upload</button><input type="file" id="itbKetInput" accept=".csv" hidden>
      <span class="cpStat" id="itbKetStat"></span></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">PROSES</div>
    <button class="primary cpBigBtn" id="itbBtn" onclick="itbStart()">PROSES ITEM TIDAK BERGERAK</button>
    <div class="cpProgWrap"><span>Progress:</span><div class="cpProg"><div id="itbBar"></div></div></div>
    <div class="cpStepLbl" id="itbStep"></div>
   </div>
   <div class="cpPanel">
    <div class="cpTitle">LOG PROSES</div>
    <div class="cpLogWrap"><div class="cpLog" id="itbLog"></div></div>
   </div>
   <div class="cpSummary" id="itbSummary" style="display:none"></div>
  </div>
  <div id="itbResults" class="hidden">
   <div class="card"><h2>Ringkasan ITEM TIDAK BERGERAK</h2><div class="stats">
    <div class="stat"><strong id="itbS1">0</strong><span>PLU di TRNH</span></div>
    <div class="stat"><strong class="cyan" id="itbS2">0</strong><span>PLU masuk laporan utama</span></div>
    <div class="stat"><strong class="red" id="itbS3">0</strong><span>Stuck 28 Hari</span></div>
    <div class="stat"><strong class="red" id="itbS4">0</strong><span>Stuck 14 Hari</span></div>
    <div class="stat"><strong class="cyan" id="itbS5">0</strong><span>Stuck 7 Hari</span></div>
    <div class="stat"><strong class="cyan" id="itbS6">0</strong><span>Stuck 3 Hari</span></div>
   </div><div class="rules"><span class="pill" id="itbPillInfo">-</span></div></div>
   <div class="card"><h2>Hasil &mdash; unduh CSV</h2>
    <div style="display:flex;flex-wrap:wrap;gap:8px;margin-top:6px">
      <button class="cpBtn" onclick="itbDownloadCsv('main')" title="12 kolom: prdcd,desc,frac,acost,ptag,stock06,stock04,gross,kriteria,jtd,lt,depo">&#11015; Item Tidak Bergerak.csv (laporan utama)</button>
      <button class="cpBtn" onclick="itbDownloadCsv('history')" title="41 kolom: semua PLU + stok 31 hari lengkap">&#11015; history_stock.csv (semua PLU)</button>
    </div>
    <div style="margin-top:12px;display:flex;gap:8px;flex-wrap:wrap">
      <button class="secondary" onclick="itbSaveFolder()" title="v2.5: laporan utama ke FOLDER DATA\ITEM TIDAK BERGERAK\ dan \laporan\, history_stock.csv hanya ke FOLDER DATA\output\">SIMPAN HASIL KE FOLDER DATA</button>
    </div>
   </div>
   <div class="card"><h2>Preview Laporan Utama</h2>
    <div class="tablewrap" style="max-height:520px;margin-top:8px"><table style="min-width:1050px"><thead id="itbPrevHead"></thead><tbody id="itbPrevBody"></tbody></table></div>
    <div class="status" id="itbPrevInfo"></div>
   </div>
  </div>
 </section>


</div>

<script>
/* PENGAWAS KOMPATIBILITAS — ES5 murni agar dapat berjalan bahkan di browser sangat lama.
   Bila script utama gagal dimuat (browser terlalu tua), muncul peringatan jelas berisi solusi. */
(function(){
 function tampil(){
  if(window.__JSO_OK__)return;
  var ua="";try{ua=navigator.userAgent||"(tidak diketahui)";}catch(e2){}
  var pesan="APLIKASI TIDAK DAPAT DIJALANKAN DI BROWSER INI.\n\n"+
   "Penyebab paling umum: browser di komputer ini terlalu lama (mis. Internet Explorer, Edge lama, Chrome lama, atau browser bawaan Windows lama), sehingga aplikasi mati total dan semua tombol tidak merespons.\n\n"+
   "SOLUSI DI KOMPUTER INI:\n"+
   "1. Pasang Google Chrome terbaru (google.com/chrome) atau Microsoft Edge terbaru.\n"+
   "2. Klik kanan file NPB NYELL -> Buka dengan -> Chrome/Edge yang baru dipasang.\n"+
   "3. Bila komputer tidak bisa memasang browser baru, coba Firefox terbaru (mozilla.org).\n"+
   "4. Untuk PILIH FOLDER DATA mode tulis penuh: gunakan Chrome/Edge terbaru di KOMPUTER (bukan ponsel).\n\n"+
   "Data Anda aman: hasil lama tetap tersimpan di folder Hasil_Proses dan dapat dibuka kembali setelah browser diperbarui.\n\n"+
   "Informasi browser (laporkan ke teknisi bila masih gagal):\n"+ua;
  try{alert(pesan);}catch(e3){}
  try{
   var st=document.getElementById("npbGFStat");
   if(st)st.textContent="⚠️ Browser komputer ini terlalu lama sehingga aplikasi tidak dapat dijalankan — pasang/perbarui Google Chrome atau Microsoft Edge, lalu buka kembali file ini dengan browser tersebut.";
   var b=document.createElement("div");
   b.style.cssText="margin:10px auto;max-width:1180px;padding:14px 16px;border:2px solid #ff8585;border-radius:12px;background:#3a1420;color:#ffe1e1;font:14px Arial,sans-serif;line-height:1.6";
   b.innerHTML="<b>⚠️ APLIKASI TIDAK BISA JALAN DI BROWSER INI</b><br>Browser terlalu lama. Solusi: pasang <b>Google Chrome</b> (google.com/chrome) atau <b>Microsoft Edge</b> terbaru, lalu klik kanan file Bli (Bli.exe) -> Buka dengan -> Chrome/Edge.<br><span style='opacity:.8'>Browser terdeteksi: "+ua+"</span>";
   var c=document.body?document.body.firstChild:null;
   if(document.body)document.body.insertBefore(b,c);
  }catch(e4){}
 }
 function mulai(){setTimeout(tampil,1500);}
 if(window.addEventListener)window.addEventListener("load",mulai,false);
 else if(window.attachEvent)window.attachEvent("onload",mulai);
})();
</script>
<script>
"use strict";
const DB_NAME="JadwalSyncOfflineDB", DB_VERSION=8; /* v1.43: +store sumber (slot file SUMBER) & sumberlog (riwayat backup upload) */
let db=null, dbOpening=null, idbAvailable=true;
let scheduleState={result:[],diff:[],mismatch:[],missing:[],unknown:[],stats:null,plan:[],source:[]};
let pbroState={raw:[],summary:[],stats:null,ftpromosi:{available:false,summary:[],stats:null}};
let monitoringState={rows:[],stats:null,raw1:[],raw2:[]};
let shownDate={schedule:null,pbro:null,monitoring:null};
const $=id=>document.getElementById(id);
const norm=v=>String(v==null?"":v).trim().toUpperCase().replace(/\s+/g," ");
const fmt=n=>Number(n||0).toLocaleString("id-ID",{maximumFractionDigits:2});
let sharedSyncWarning="", folderWriteWarning="";
function syncNote(){const w=[sharedSyncWarning,folderWriteWarning].filter(Boolean).join(" ");return w?" ⚠️ "+w:"";}
function setStatus(id,msg,progress){$(id).textContent=msg;if(progress!==undefined){let p=id==="scheduleStatus"?"scheduleProgress":"pbroProgress";$(p).style.width=progress+"%";}}
function setStatusModule(modul,msg,progress){if(modul==="monitoring"){$("monitorStatus").textContent=msg;}else setStatus(modul+"Status",msg,progress);}
function openDB(){
 if(!idbAvailable) return Promise.resolve(null);
 if(db && db.objectStoreNames.contains("schedule") && db.objectStoreNames.contains("pbro") && db.objectStoreNames.contains("settings") && db.objectStoreNames.contains("monitoring") && db.objectStoreNames.contains("sumber") && db.objectStoreNames.contains("sumberlog")) return Promise.resolve(db);
 if(dbOpening) return dbOpening;
 if(!("indexedDB" in window)){idbAvailable=false;return Promise.resolve(null);}
 dbOpening=new Promise((resolve,reject)=>{
  const req=indexedDB.open(DB_NAME,DB_VERSION);
  req.onupgradeneeded=()=>{const d=req.result;["schedule","pbro","settings","monitoring","sumber","sumberlog"].forEach(n=>{if(!d.objectStoreNames.contains(n))d.createObjectStore(n)});};
  req.onsuccess=()=>{db=req.result;db.onversionchange=()=>{db.close();db=null;};resolve(db);};
  req.onerror=()=>reject(req.error||new Error("Gagal membuka database lokal."));
  req.onblocked=()=>reject(new Error("Database sedang dipakai tab lain. Tutup tab NPB NYELL lain lalu coba lagi."));
 }).catch(e=>{console.warn("Penyimpanan lokal browser tidak tersedia:",e);idbAvailable=false;return null;}).finally(()=>{dbOpening=null;});
 return dbOpening;
}
/* Konfigurasi modul: store IndexedDB + subfolder per fitur (folder simpan dirapikan) */
const MODULES={schedule:{store:"schedule",folder:"JADWAL",label:"JADWAL",dateId:"scheduleHistDate",listId:"scheduleHistList",infoId:"scheduleHistInfo"},pbro:{store:"pbro",folder:"PBRO",label:"PBRO",dateId:"pbroHistDate",listId:"pbroHistList",infoId:"pbroHistInfo"},monitoring:{store:"monitoring",folder:"MONITORING",label:"MONITORING",dateId:"monitorHistDate",listId:"monitorHistList",infoId:"monitorHistInfo"}};

/* ===== LAPISAN FOLDER DATA (File System Access API) =====
   Struktur di folder pilihan pengguna (dipisah antar fitur):
   <folder>\Hasil_Proses\<MODUL>\<tanggal>.json      (hasil proses per tanggal)
   <folder>\Data_Diproses\<FITUR>\<tanggal>\<file>   (file sumber saat upload) */
let dataFolderHandle=null, fallbackArmed=false;
function folderAvailable(){return !!dataFolderHandle;}
/* Mode kompatibel (SEMUA browser): handle virtual hasil <input webkitdirectory>.
   Bisa MEMBACA riwayat Hasil_Proses dari folder; menulis ke folder tidak mungkin
   pada browser tanpa File System Access API, jadi hasil tetap disimpan di
   cadangan browser (IndexedDB) + unduhan CSV/EXCEL. */
function isFallbackFolder(){return !!(dataFolderHandle&&dataFolderHandle.fallback);}
function folderModeNote(){return " — tersimpan di cadangan browser (folder data mode baca, tanpa tulis).";}
function buildFallbackHandle(fileList){
 const byPath=new Map();let rootName="";
 for(const f of fileList){const rp=f.webkitRelativePath||f.name;if(!rootName)rootName=rp.split("/")[0];byPath.set(rp,f);}
 return{fallback:true,name:rootName||"Folder",byPath,size:byPath.size};
}
/* ===== v1.11: FOLDER DATA BEBAS (gaya JadwalSync.exe) =====
   Folder yang dipilih pengguna dipakai apa adanya — pemilih folder bebas,
   folder pilihan tersimpan permanen oleh host. Alamat tetap
   \\192.168.44.44\report\NPB TITIP tetap direkomendasikan: bila folder
   terhubung berbeda, aplikasi HANYA menampilkan catatan (fixedFolderSoftNote)
   — tidak ada lagi penolakan/penahanan tulisan seperti v1.10. */
let fixedFolderBad=null; /* v1.11: selalu null — tidak ada lagi folder yang ditolak */
let fixedFolderSoftNote="";
function fixedFolderPath(){try{return (window.__NPB&&window.__NPB.cfg&&window.__NPB.cfg.folder)||null;}catch(e){return null;}}
function evalFixedFolder(){
 fixedFolderBad=null;
 if(!dataFolderHandle){fixedFolderSoftNote="";return "";}
 const m=window.npbFixedMatch(fixedFolderPath(),dataFolderHandle.name);
 if(m){fixedFolderSoftNote="";return "";}
 fixedFolderSoftNote="catatan: folder \""+(dataFolderHandle.name||"?")+"\" berbeda dari alamat tetap yang direkomendasikan ("+window.NPB_FIXED_FOLDER+") — hasil disimpan ke folder ini";
 return "";
}
function fixedFolderNote(){
 const m=window.npbFixedMatch(fixedFolderPath(),dataFolderHandle&&dataFolderHandle.name);
 if(m==="name"&&fixedFolderPath())return "catatan: alamat tercatat \""+fixedFolderPath()+"\" beda tulisan dari alamat tetap (nama folder sama \""+window.NPB_FIXED_NAME+"\") — pastikan ini memang folder jaringan 192.168.44.44.";
 return "";
}
function folderPath(modul,part){return (dataFolderHandle.name||"")+"/Hasil_Proses/"+MODULES[modul].folder+"/"+part;}
async function ensureFolderPermission(allowPrompt){
 if(!dataFolderHandle)return false;
 if(dataFolderHandle.fallback){folderWriteWarning="";return false;}
 try{
  let p="prompt";
  try{p=await dataFolderHandle.queryPermission({mode:"readwrite"});}catch(e){p="denied";}
  if(p!=="granted"&&p==="prompt"&&allowPrompt!==false){try{p=await dataFolderHandle.requestPermission({mode:"readwrite"});}catch(e){p="denied";}}
  if(p==="granted"){window.__npbFolderRegrant=false;folderWriteWarning="";return true;}
  folderWriteWarning="Izin tulis folder belum aktif — klik IZINKAN ULANG AKSES atau PILIH FOLDER DATA. Hasil tetap tersimpan di browser.";
  return false;
 }catch(e){folderWriteWarning="Gagal memeriksa izin folder: "+folderErrText(e);return false;}
}
async function folderWriteDated(modul,date,rec){
 if(!dataFolderHandle)return false;
 if(dataFolderHandle.fallback)return false;
 if(fixedFolderBad){folderWriteWarning=fixedFolderBad;return false;} /* v1.10: hanya alamat tetap */
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Hasil_Proses",{create:true});
  const mdir=await root.getDirectoryHandle(MODULES[modul].folder,{create:true});
  const fh=await mdir.getFileHandle(date+".json",{create:true});
  const w=await fh.createWritable();
  await w.write(JSON.stringify(rec));
  await w.close();
  return true;
 }catch(e){
  folderWriteWarning="Gagal menulis ke folder data \""+(dataFolderHandle.name||"?")+"\": "+folderErrText(e)+". Hasil aman tersimpan di browser.";
  console.warn(folderWriteWarning);
  return false;
 }
}
async function folderReadDated(modul,date){
 if(!dataFolderHandle)return null;
 if(fixedFolderBad)return null; /* v1.10: hanya alamat tetap */
 if(dataFolderHandle.fallback){
  try{const f=dataFolderHandle.byPath.get(folderPath(modul,date+".json"));if(!f)return null;return JSON.parse(await f.text());}catch(e){return null;}
 }
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Hasil_Proses",{create:false});
  const mdir=await root.getDirectoryHandle(MODULES[modul].folder,{create:false});
  const fh=await mdir.getFileHandle(date+".json",{create:false});
  const file=await fh.getFile();
  return JSON.parse(await file.text());
 }catch(e){return null;}
}
async function folderDeleteDated(modul,date){
 if(!dataFolderHandle)return;
 if(dataFolderHandle.fallback)return;
 if(fixedFolderBad)return; /* v1.10: hanya alamat tetap */
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Hasil_Proses",{create:false});
  const mdir=await root.getDirectoryHandle(MODULES[modul].folder,{create:false});
  await mdir.removeEntry(date+".json");
 }catch(e){}
}
async function folderListDates(modul){
 const out=[];
 if(!dataFolderHandle)return out;
 if(fixedFolderBad)return out; /* v1.10: hanya alamat tetap */
 if(dataFolderHandle.fallback){
  const pre=folderPath(modul,"");
  for(const p of dataFolderHandle.byPath.keys()){if(p.indexOf(pre)===0){const m=/^(\d{4}-\d{2}-\d{2})\.json$/.exec(p.slice(pre.length));if(m)out.push(m[1]);}}
  return out;
 }
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Hasil_Proses",{create:false});
  const mdir=await root.getDirectoryHandle(MODULES[modul].folder,{create:false});
  for await(const entry of mdir.values()){const m=entry.name.match(/^(\d{4}-\d{2}-\d{2})\.json$/);if(m)out.push(m[1]);}
 }catch(e){}
 return out;
}
async function folderDeleteAllDated(modul){
 let n=0;
 if(!dataFolderHandle)return 0;
 if(fixedFolderBad)return 0; /* v1.10: hanya alamat tetap */
 if(dataFolderHandle.fallback)return 0;
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Hasil_Proses",{create:false});
  const mdir=await root.getDirectoryHandle(MODULES[modul].folder,{create:false});
  for await(const entry of mdir.values()){if(/^\d{4}-\d{2}-\d{2}\.json$/.test(entry.name)){try{await mdir.removeEntry(entry.name);n++;}catch(e){}}}
 }catch(e){}
 return n;
}
/* Peringatan otomatis bila file dibuka dari dalam ZIP / folder sementara Windows:
   folder data tidak akan bisa dipakai permanen dari lokasi sementara itu. */
function zipTempWarning(){
 let p="";try{p=decodeURIComponent(location.pathname||"");}catch(e){}
 return (/\.zip[\\/]/i.test(p)||/[\\/]Temp\d*[\\/]/i.test(p))?"\n\u26a0\ufe0f File ini dibuka dari dalam ZIP / folder sementara \u2014 EKSTRAK dulu seluruh ZIP ke komputer (klik kanan -> Extract All), lalu buka file .html hasil ekstrak, supaya folder data bisa dipakai permanen.":"";
}
/* v1.14: status folder tampil di HALAMAN LOGIN (bagian FOLDER DATA kartu login) */
var npbGFLastStat="";
function updateStorageStatus(baseMsg){
 let msg=baseMsg||"";
 if(dataFolderHandle) msg+=(msg?"\n":"")+(dataFolderHandle.fallback?"BACA SAJA: "+(dataFolderHandle.name||"Folder pilihan")+" \u2014 hasil baru tersimpan di cadangan browser, TIDAK di folder.":"Folder aktif: "+(dataFolderHandle.name||"Folder pilihan")+" · hasil di Hasil_Proses\\<Modul>\\<tanggal>.json · file sumber di Data_Diproses\\");
 else msg+=(msg?"\n":"")+"Folder belum dipilih: hasil hanya tersimpan di browser (cadangan).";
 if(folderWriteWarning) msg+="\n⚠️ "+folderWriteWarning;
 msg+=zipTempWarning();
 npbGFLastStat=msg;
 npbFolderPilihanWrite(); /* v1.23: pilihan folder data DISIMPAN (cermin localStorage) */
 try{var st=$("npbGFStat");if(st)st.textContent=msg;}catch(e0){}
 try{if(window.npbGateFolderRefresh)window.npbGateFolderRefresh();}catch(eR){}
 try{if(window.cpFolderChanged)window.cpFolderChanged();}catch(e){}
}
/* v1.16: bagian FOLDER DATA di HALAMAN LOGIN — pilih SEKALI, berlaku SELAMANYA
   (permintaan pengguna: "saat memakai aplikasi ia hanya meminta pilih folder
   sekali; ketika aplikasi dibuka kembali pada layer login tampilkan folder
   data terhubung saja; jika folder tidak terhubung baru mintalah pilih folder
   data kembali").
   - Folder tersimpan & terhubung -> tampil HANYA status "TERHUBUNG" — tanpa
     tombol, tanpa tawaran memilih folder, tanpa tautan "ganti folder".
   - Folder TIDAK terhubung (belum pernah dipilih / folder jaringan putus /
     folder dipindah / izin browser hangus) -> BARU tombol memilih folder
     ditampilkan.
   - Dalam NPB NYELL.exe, sebelum jawaban folder tersimpan datang dari host,
     tampil "memeriksa…" — BUKAN tawaran memilih folder, supaya panel pilih
     folder tidak berkedip setiap aplikasi dibuka.
   - Pemberitahuan cadangan pembaruan DIHAPUS dari sini (v1.16). */
function npbEscGF(v){return String(v==null?"":v).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");}
/* v1.22 ROMBAK: panel FOLDER DATA kartu login = MESIN STATUS sederhana:
   - komputer BARU (belum ada folder tersimpan) -> LANGKAH 1: sambungkan
     folder SEKALI (tombol MASUK terkunci sampai folder tersambung);
   - sudah tersambung -> status TERHUBUNG saja, TANPA tombol pilih (tidak
     pernah ditawari memilih lagi — pilihan lama tetap dipakai);
   - folder tersimpan sedang tak terjangkau -> TERSIMPAN, MENUNGGU
     TERJANGKAU + ulang otomatis tiap 8 detik (tanpa memilih ulang);
   - "memeriksa…" hanya sementara — penjaga 3 detik mencegah macet. */
window.__npbFolderNeeded=function(){return false;};
/* v1.23: PILIHAN FOLDER DATA DISIMPAN — setiap folder yang dipilih dicatat di
   TIGA tempat: (1) config host NPB NYELL.exe (tersimpan permanen, dipulihkan
   otomatis oleh restoreMain), (2) cadangan browser IndexedDB
   (settings/dataFolderHandle), dan (3) cermin localStorage "npbFolderPilihan"
   sehingga KOLOM FOLDER DATA di halaman login langsung menampilkan kartu
   "PILIHAN TERSIMPAN: <nama> (mode, tanggal)" — pilihan tidak hilang walau
   folder sedang tidak terjangkau. Melepas folder menghapus cermin. */
function npbFolderPilihanRead(){try{return JSON.parse(localStorage.getItem("npbFolderPilihan")||"null");}catch(e){return null;}}
/* v1.56: cermin kini JUGA menyimpan ALAMAT folder (path lengkap dari config
   host exe bila ada) supaya lokasi folder data selalu bisa ditampilkan lagi
   di halaman login pada komputer mana pun — meski aplikasi sudah open/close
   berkali-kali dan folder sedang tidak terjangkau. */
function npbFolderPilihanWrite(){try{
 if(dataFolderHandle&&dataFolderHandle.name){
  var cfgP="";try{cfgP=(window.__NPB&&window.__NPB.cfg&&window.__NPB.cfg.folder)||"";}catch(eC){cfgP="";}
  localStorage.setItem("npbFolderPilihan",JSON.stringify({name:dataFolderHandle.name,t:Date.now(),mode:dataFolderHandle.fallback?"mode baca":"baca+tulis",path:cfgP}));
 }
 else{var cfg0=(window.__NPB&&window.__NPB.cfg)||{};if(!cfg0.folder)localStorage.removeItem("npbFolderPilihan");}
}catch(e){}}
function npbFolderPilihanTgl(t){try{var d=new Date(t);if(isNaN(d.getTime()))return"";var p=function(n){return String(n).length<2?"0"+n:String(n);};return p(d.getDate())+"/"+p(d.getMonth()+1)+"/"+d.getFullYear()+" "+p(d.getHours())+":"+p(d.getMinutes());}catch(e){return"";}}
/* v1.68: PROGRES SAMBUNG FOLDER — persen = bobot langkah yang SUDAH selesai (bukan tebakan waktu); tampil langkah yang
   sedang berjalan + detik, jadi jelas masih bekerja atau sudah selesai. Langkah macet dibatasi waktu agar tidak menggantung. */
var npbProg=null,npbProgLast="";
function npbSec(ms,d){return (ms/1000).toFixed(d||0).replace(".",",");}
function npbProgStart(w){var P={t0:Date.now(),w:w,done:{},run:{},lambat:[],end:0};npbProg=P;npbProgLast="";try{window.npbGateFolderRefresh();}catch(e){}return P;}
function npbProgPct(){var P=npbProg,n=0;if(!P)return 0;for(var k in P.done)n+=P.w[k]||0;return Math.min(100,n);}
function npbProgRun(P,key,label,p,maxMs,hint){
 var t=Date.now();
 return new Promise(function(res,rej){
  var to=null;
  function fin(){delete P.run[key];P.done[key]=Date.now()-t;try{window.npbGateFolderRefresh();}catch(e1){}}
  P.run[key]={l:label,t:t,h:hint||""};
  try{window.npbGateFolderRefresh();}catch(e0){}
  to=setTimeout(function(){to=null;P.lambat.push(label);fin();res(undefined);},maxMs||30000); /* lewati; operasi aslinya tetap jalan di latar */
  Promise.resolve(p).then(function(v){if(to){clearTimeout(to);fin();}res(v);},function(e){if(to){clearTimeout(to);fin();}rej(e);});
 });
}
function npbProgStop(P,ok){
 if(!P||P.end)return;
 P.end=Date.now();
 var sek=npbSec(P.end-P.t0,1);
 if(npbProg===P)npbProgLast=ok?(P.lambat.length?"⚠️ Selesai ("+sek+" dtk), tetapi lambat: "+P.lambat.join(", "):"✓ 100% selesai ("+sek+" dtk)"):"";
 try{window.npbGateFolderRefresh();}catch(e){}
}
var npbGFRepick='<div class="npbGFBtns"><button type="button" class="npbGFBtn" onclick="pickDataFolder()">PILIH ULANG FOLDER</button></div>'; /* v1.67 */
/* v1.70: SIMPAN PERMANEN = dialog folder milik aplikasi (dicatat exe, tanpa izin ulang). Hanya tombol manual + penjaga v1.69. */
function npbGFPerm(){
 var npb=window.__NPB;
 if(!(npb&&npb.pick)||window.__npbHostPickBad||(dataFolderHandle&&dataFolderHandle.root==="main"))return "";
 return '<button type="button" class="npbGFBtn" title="Folder dicatat aplikasi: tanpa izin ulang tiap dibuka, sampai folder diganti. Di sebagian komputer dialog ini menutup aplikasi \u2014 bila terjadi, buka lagi (tombol ini mati otomatis)." onclick="npbRetryWrite({hostDialog:true})">SIMPAN PERMANEN</button>';
}
function npbGFPermBad(){return (window.__NPB&&window.__NPB.pick&&window.__npbHostPickBad)?'<div class="npbGFHint">SIMPAN PERMANEN mati: aplikasi pernah tertutup saat dialog dibuka.</div>':"";}
function npbGFRepickPerm(){return '<div class="npbGFBtns"><button type="button" class="npbGFBtn" onclick="pickDataFolder()">PILIH ULANG FOLDER</button>'+npbGFPerm()+'</div>'+npbGFPermBad();}
window.npbGateFolderRefresh=function(){
 var npb=window.__NPB;
 if(npb&&!window.__npbCfgWait)window.__npbCfgWait=Date.now();
 var body=$("npbGFBody");if(!body)return;
 var cfg=(npb&&npb.cfg)||{};
 var cfgDefinite=!!(npb&&npb.cfgLoaded&&npb.cfg); /* v1.22: "pasti" hanya bila host BENAR-BENAR menjawab (objek cfg ada) */
 var cfgReady=cfgDefinite||(!!npb&&!!window.__npbCfgWait&&Date.now()-window.__npbCfgWait>3000);
 var name=(dataFolderHandle&&dataFolderHandle.name)||cfg.name||"";
 var avail=cfg.available!==false;
 var regrant=!!window.__npbFolderRegrant;
 var h="";
 var state;
 var prog=!!(npbProg&&!npbProg.end&&dataFolderHandle);
 if(prog&&Date.now()-npbProg.t0>90000){npbProg.end=Date.now();prog=false;} /* pengaman: progres tidak pernah menggantung */
 if(dataFolderHandle){
  state=(cfg.folder&&cfg.available===false)?"wait":(dataFolderHandle.fallback?"baca":(regrant?"regrant":"ok"));
 }else if(cfg.folder){
  state="wait";
 }else if(npb&&!cfgReady){
  state="checking";
 }else{
  state="kosong";
 }
 if(prog)state="proses";
 if(state!=="wait")window.__npbW0=0;else if(!window.__npbW0)window.__npbW0=Date.now();
 var tick=(state==="proses"||state==="checking"||(state==="wait"&&avail)); /* detik berjalan: segarkan tiap 1 dtk (keadaan ini tanpa tombol) */
 if(tick&&!window.__npbTick)window.__npbTick=setInterval(function(){try{window.npbGateFolderRefresh();}catch(eT){}},1000);
 else if(!tick&&window.__npbTick){clearInterval(window.__npbTick);window.__npbTick=null;}
 var kunci=(state==="kosong"&&cfgDefinite&&!(npb&&npb.cfgFailed)); /* v1.22: host yang MATI tidak boleh mengunci MASUK */
 window.__npbFolderNeeded=function(){return kunci;};
 var masuk=document.querySelector("#npbGate .npbBtnMasuk");
 if(masuk){masuk.disabled=kunci;if(kunci)masuk.style.filter="grayscale(.55) brightness(.85)";else masuk.style.filter="";}
 if(state!=="wait"&&window.__npbWaitTimer){clearTimeout(window.__npbWaitTimer);window.__npbWaitTimer=null;}
 if(state==="proses"){
  var pc=npbProgPct(),cur=null,k0;
  for(k0 in npbProg.run){if(!cur||npbProg.run[k0].t<cur.t)cur=npbProg.run[k0];}
  var cs=cur?Math.round((Date.now()-cur.t)/1000):0;
  h+='<div class="npbGFTtl">\uD83D\uDCC1 '+npbEscGF(name||"folder")+' \u2014 MENYAMBUNGKAN '+pc+'%</div>';
  h+='<div class="npbPBar"><i style="width:'+pc+'%"></i></div>';
  h+='<div class="npbGFHint">'+npbEscGF(cur?cur.l+" \u2026 "+cs+" dtk"+(cs>=5&&cur.h?" \u2014 "+cur.h:""):"Menyelesaikan\u2026")+'</div>';
 }else if(state==="ok"){
  h+='<div class="npbGFTtl">\uD83D\uDCC1 '+npbEscGF(name||"folder tersimpan")+' \u2014 TERHUBUNG \u2713</div>';
  h+='<div class="npbGFOk">'+((dataFolderHandle&&dataFolderHandle.root==="main")?'\u2713 PERMANEN \u2014 dicatat aplikasi, tanpa izin ulang sampai folder diganti.':(npbProgLast?npbEscGF(npbProgLast)+' \u2014 dipakai otomatis tiap aplikasi dibuka.':'\u2713 Folder tersimpan \u2014 dipakai otomatis setiap aplikasi dibuka.'))+'</div>';
  if(folderWriteWarning)h+='<div class="npbGFWarn">\u26A0\uFE0F '+npbEscGF(String(folderWriteWarning).slice(0,140))+'</div>';
  var mir=null;try{mir=npbFolderPilihanRead();}catch(eM){}
  if(mir&&mir.name)h+='<div class="npbGFSaved">\uD83D\uDCBE PILIHAN TERSIMPAN: "'+npbEscGF(mir.name)+'" ('+npbEscGF(mir.mode||"baca+tulis")+(mir.t?", "+npbFolderPilihanTgl(mir.t):"")+")"+(mir.path?'<br>\uD83D\uDCC2 ALAMAT: '+npbEscGF(mir.path):"")+'</div>';
  h+=npbGFRepickPerm();
 }else if(state==="baca"){ /* v1.69: folder terhubung tetapi HANYA BACA — jangan tampil sebagai "TERHUBUNG ✓" */
  h+='<div class="npbGFTtl">\uD83D\uDCC1 '+npbEscGF(name||"folder")+' \u2014 BACA SAJA \u26A0\uFE0F</div>';
  h+='<div class="npbGFWarn">Hasil TIDAK bisa disimpan ke folder ini.'+(window.__npbPickWhy?' Sebab: '+npbEscGF(String(window.__npbPickWhy).slice(0,170)):'')+'</div>';
  h+='<div class="npbGFBtns"><button type="button" class="npbGFBtn npbGFMain" onclick="npbRetryWrite()">COBA LAGI (MODE TULIS)</button>'+((npb&&npb.pick&&!window.__npbHostPickBad)?'<button type="button" class="npbGFBtn" title="Dialog folder milik aplikasi (tersimpan permanen). Di sebagian komputer dapat menutup aplikasi." onclick="npbRetryWrite({hostDialog:true})">DIALOG APLIKASI</button>':'')+'</div>';
 }else if(state==="regrant"){
  h+='<div class="npbGFTtl">\uD83D\uDCC1 '+npbEscGF(name||"folder teringat")+'</div>';
  h+='<div class="npbGFWarn">Izin folder perlu diberikan ulang \u2014 klik di mana saja.'+(window.__NPB?'':' Di Chrome pilih "Allow on every visit" agar permanen.')+'</div>';
  h+='<div class="npbGFBtns"><button type="button" class="npbGFBtn npbGFMain" onclick="regrantFolder()">IZINKAN ULANG AKSES</button><button type="button" class="npbGFBtn" onclick="pickDataFolder()">PILIH ULANG FOLDER</button>'+npbGFPerm()+'</div>'+npbGFPermBad();
 }else if(state==="checking"){
  h+='<div class="npbGFTtl">\uD83D\uDCC1 Memeriksa folder tersimpan\u2026 '+Math.round((Date.now()-(window.__npbCfgWait||Date.now()))/1000)+' dtk</div>';
 }else if(state==="wait"){
  if(!window.__npbWaitTimer){
   window.__npbWaitTimer=setTimeout(async function(){
    window.__npbWaitTimer=null;
    try{
     if(window.__NPB&&window.__NPB.restoreMain){
      var h2=await window.__NPB.restoreMain();
      var c2=(window.__NPB&&window.__NPB.cfg)||{};
      if(h2)dataFolderHandle=h2;
      if(h2&&c2.available!==false)window.__npbFolderRegrant=false;
     }
    }catch(eW){}
    try{window.npbGateFolderRefresh();}catch(eW2){}
   },8000);
  }
  if(avail){
   h+='<div class="npbGFTtl">\uD83D\uDCC1 '+npbEscGF(name||"folder tersimpan")+' \u2014 menyambungkan\u2026 '+Math.round((Date.now()-window.__npbW0)/1000)+' dtk</div>';
  }else{
   h+='<div class="npbGFTtl">\uD83D\uDCC1 '+npbEscGF(name||"folder tersimpan")+' \u2014 TERSIMPAN, MENUNGGU TERJANGKAU</div>';
   h+='<div class="npbGFWarn">⚠️ Folder tidak terjangkau (jaringan putus / folder dipindah?) \u2014 dicoba ulang otomatis. Bila dipindah, pilih ulang.</div>';
   h+=npbGFRepick;
  }
 }else{
  h+='<div class="npbGFTtl">\uD83D\uDCC6 LANGKAH 1 \u2014 SAMBUNGKAN FOLDER DATA (SEKALI SAJA)</div>';
  h+='<div class="npbGFHint">Komputer ini belum punya folder data. Klik <b>SEKALI</b>, pilih folder \u2014 tersimpan otomatis. Direkomendasikan: <b>'+npbEscGF(window.NPB_FIXED_FOLDER||"")+'</b>.</div>';
  var mirK=null;try{mirK=npbFolderPilihanRead();}catch(eMK){}
  if(mirK&&mirK.name)h+='<div class="npbGFSaved">\uD83D\uDCBE Pilihan sebelumnya di komputer ini: "'+npbEscGF(mirK.name)+'"'+(mirK.path?' \u2014 alamat: '+npbEscGF(mirK.path):"")+' \u2014 pilih folder yang SAMA itu agar riwayat lama terbaca kembali.</div>';
  h+='<div class="npbGFBtns"><button type="button" class="npbGFBtn npbGFMain" onclick="pickDataFolder()">PILIH FOLDER DATA</button><button type="button" class="npbGFBtn" onclick="pickDataFolder({guide:true})">ALAMAT TETAP</button>'+npbGFPerm()+'</div>'+npbGFPermBad();
  if(kunci)h+='<div class="npbGFWarn">Tombol MASUK menyala otomatis setelah folder tersambung.</div>';
 }
 body.innerHTML=h;
};
window.npbGateFolderRefresh(); /* render pertama bagian FOLDER DATA */
/* v1.15: tombol kecil TES FOLDER di pojok kanan — di halaman login hasil tampil
   di kotak FOLDER DATA kartu login; di layar utama hasil tampil di panel kecil pojok kanan. */
window.npbTesClick=function(){
 var gate=document.getElementById("npbGate");
 var diLogin=!!(gate&&gate.style.display!=="none");
 if(diLogin){try{testDataFolder();}catch(e){}}
 else{
  var box=document.getElementById("npbTesBox");if(!box)return;
  if(box.style.display==="block"){box.style.display="none";return;}
  box.style.display="block";
  var out=document.getElementById("npbTesOut");if(out)out.textContent="Menguji folder\u2026";
  try{testDataFolder(out);}catch(e){if(out)out.textContent="Gagal menguji: "+((e&&e.message)||e);}
 }
};
function browserName(){
 const ua=navigator.userAgent||"";
 const dev=/(Android|iPhone|iPad|Mobile)/i.test(ua)?"ponsel":"komputer";
 if(/Edg\//.test(ua))return "Microsoft Edge ("+dev+")";
 if(/OPR\//.test(ua))return "Opera ("+dev+")";
 if(/Firefox\//.test(ua))return "Firefox ("+dev+")";
 if(/Chrome\//.test(ua))return "Chrome ("+dev+")";
 if(/Safari\//.test(ua))return "Safari ("+dev+")";
 return "Browser ini ("+dev+")";
}
/* Terjemahkan error File System Access API menjadi penyebab + saran yang bisa ditindaklanjuti */
function folderErrText(e){
 const n=(e&&e.name)||"",m=String((e&&(e.message||e))||"");
 if(n==="NotAllowedError"||/permission/i.test(m))return "izin akses folder ditolak/belum diberikan — klik IZINKAN ULANG AKSES, atau klik PILIH FOLDER DATA lalu pilih folder yang sama";
 if(n==="NotFoundError"||n==="TypeMismatchError")return "folder tidak ditemukan (mungkin dipindah/diubah nama/dihapus) — klik PILIH FOLDER DATA lalu pilih ulang lokasinya";
 if(n==="SecurityError")return "browser memblokir akses folder pada halaman ini — buka file dengan Chrome/Edge terbaru di komputer, jangan lewat mode Inkognito/privat";
 if(n==="NoModificationAllowedError"||/read.only/i.test(m))return "folder hanya-baca (read-only) — pilih folder lain yang bisa ditulis (misalnya di Documents atau D:\\)";
 if(n==="QuotaExceededError")return "ruang penyimpanan penuh — hapus berkas lama atau pilih folder lain";
 return m||n||"sebab tidak diketahui";
}
/* Tulis+baca+hapus file tes: bukti nyata folder benar-benar bisa dipakai menyimpan data */
async function writeFolderTestFile(handle){
 const fh=await handle.getFileHandle("TES_FOLDER_JADWALSYNC.txt",{create:true});
 const w=await fh.createWritable();
 const txt="Tes tulis folder NPB NYELL — "+new Date().toISOString();
 await w.write(txt);
 await w.close();
 const back=await (await fh.getFile()).text();
 try{await handle.removeEntry("TES_FOLDER_JADWALSYNC.txt");}catch(e){}
 if(back!==txt)throw new Error("File tes tidak terbaca kembali dengan isi yang benar.");
 return true;
}
function openFallbackFolderPicker(){
 try{$("folderDirInput").click();}
 catch(e){updateStorageStatus("Tidak dapat membuka pemilih folder: "+(e.message||e));}
}
/* v1.22 ROMBAK PEMILIH FOLDER — SATU klik mencoba SEMUA cara berurutan:
   (1) dialog folder MILIK APLIKASI (host /api/pick) — 2x, kecuali 2 batalan
       berturut-turut (tanda dialog tidak pernah muncul di komputer itu);
   (2) pemilih folder Windows bawaan WebView2/Chromium
       (Window.prototype.showDirectoryPicker — tidak bergantung dialog host);
   (3) mode kompatibel <input webkitdirectory> — didukung SEMUA versi
       WebView2/Chromium, kini juga dipakai di dalam exe sebagai jalan
       terakhir (mode baca; hasil tetap tersimpan di cadangan browser).
   Tidak ada lagi jalan buntu di komputer baru. */
/* v1.25 PERBAIKAN APLIKASI TERTUTUP SAAT PILIH FOLDER:
   Hindari dialog folder native milik host (/api/pick). Pada sebagian komputer,
   dialog tersebut dapat menjatuhkan proses NPB_NYELL.exe sebelum fallback aktif.
   Prioritas: dialog asli WebView2/Chromium, lalu input webkitdirectory.
   Handle folder native tetap disimpan ke IndexedDB pada alur di bawah. */
/* v1.69: sebab kegagalan pemilih folder — tampil di panel login / UJI TULIS / TES FOLDER dan dicatat ke error-log.txt exe */
function npbPickWhy(label,e){
 var t=e?((e.name||"Error")+": "+String(e.message||e).slice(0,140)):"";
 window.__npbPickWhy=label+(t?" ("+t+")":"");
 try{if(window.__NPB&&window.__NPB.log)window.__NPB.log("warn","PILIH FOLDER gagal: "+window.__npbPickWhy+" | "+String(navigator.userAgent||"").replace(/^.*(Edg\/[\d.]+).*$/,"$1").slice(0,40)+" | gerakan="+!!(navigator.userActivation&&navigator.userActivation.isActive));}catch(eL){}
}
async function npbPickChain(pOpts){
 var errs=[];
 var nat=window.__NPB_NATIVE_PICK||null;
 if(!nat){try{nat=(window.Window&&Window.prototype&&typeof Window.prototype.showDirectoryPicker==="function")?Window.prototype.showDirectoryPicker.bind(window):null;}catch(eN){nat=null;}}
 window.__npbPickWhy="";
 if(nat){
  var o=pOpts||{};
  for(var tr=0;tr<2;tr++){
   try{
    var h=await nat(o);
    window.__npbPickCancel=0;
    return h;
   }catch(e1){
    if(e1&&e1.name==="AbortError")throw e1;
    if(tr===0&&o.startIn){o=Object.assign({},o);delete o.startIn;continue;} /* startIn ditolak -> ulangi tanpa startIn */
    errs.push("pemilih folder Windows/WebView2: "+folderErrText(e1));
    npbPickWhy("pemilih folder WebView2 gagal",e1);
    break;
   }
  }
 }else{
  errs.push("pemilih folder asli tidak tersedia pada versi WebView2 ini");
  npbPickWhy("pemilih folder asli tidak ada di WebView2 ini");
 }
 /* Jangan memanggil __NPB.pick otomatis: dialog host dapat menjatuhkan EXE di sebagian komputer (v1.25);
    hanya lewat tombol DIALOG APLIKASI (npbHostPickSafe). Jalan terakhir: pemilih folder browser (baca saja). */
 var inp=null;
 try{inp=$("folderDirInput");}catch(e2){inp=null;}
 if(inp){
  window.__npbForceCompat=true;
  inp.click();
  return null;
 }
 var eE=new Error(errs.join(" · ")||"Pemilih folder tidak tersedia");
 eE.name="NotSupportedError";
 throw eE;
}
/* v1.67: folder BARU dipilih sementara exe masih mencatat folder lain (atau folder catatan tak terjangkau) ->
   lepas catatan exe; kalau tidak, setelah buka-tutup (atau penjaga "menunggu terjangkau" 8 dtk) folder lama menimpa pilihan baru. */
async function npbHostForget(newName){
 try{
  var c=window.__NPB&&window.__NPB.cfg;
  if(c&&c.folder&&(c.available===false||String(c.name||"").toLowerCase()!==String(newName||"").toLowerCase())){
   await window.__NPB.release();
   await window.__NPB.restoreMain(); /* segarkan cfg (folder kosong) */
   return true;
  }
 }catch(eHF){}
 return false;
}
async function npbPickHost(handle){
 if(handle&&handle.root==="main"){try{if(window.__NPB&&window.__NPB.restoreMain)await window.__NPB.restoreMain();}catch(eCfg0){}return;} /* v1.69: dipilih lewat dialog host — catatan exe sudah benar, jangan dilepas */
 var rel=await npbHostForget(handle.name);
 if(!rel){try{if(window.__NPB&&window.__NPB.restoreMain)await window.__NPB.restoreMain();}catch(eCfg){}} /* v1.11: segarkan cfg host agar alamat tercatat akurat */
}
/* v1.69: dialog folder MILIK APLIKASI (host /api/pick) — HANYA lewat tombol DIALOG APLIKASI (bukan otomatis).
   Folder yang dipilih dicatat permanen oleh exe (tanpa izin ulang tiap dibuka). PENJAGA: bila aplikasi tertutup
   saat dialog terbuka (kasus lama di sebagian komputer), dialog ini dimatikan di komputer itu. */
function npbHostTok(){try{return String(new URLSearchParams(location.search).get("npb")||"").split(":")[1]||"";}catch(e){return "";}}
async function npbHostGuardCheck(){
 var g=null;try{g=await dbGet("settings","hostPickGuard");}catch(eG){}
 var bad=!!(g&&(g.s==="rusak"||(g.s==="mulai"&&(g.tok!==npbHostTok()||Date.now()-(g.t||0)>600000))));
 if(bad&&g.s!=="rusak"){try{await dbPut("settings","hostPickGuard",{s:"rusak",t:Date.now()});}catch(eP){}}
 window.__npbHostPickBad=bad;
 try{window.npbGateFolderRefresh();}catch(eR){}
 return bad;
}
async function npbHostPickSafe(){
 var P=window.__NPB;
 if(!(P&&P.pick)){var e0=new Error("dialog aplikasi tidak tersedia di sini");e0.name="NotSupportedError";throw e0;}
 if(await npbHostGuardCheck()){var e1=new Error("dialog aplikasi dimatikan: aplikasi pernah tertutup saat dialog ini dibuka");e1.name="NotSupportedError";throw e1;}
 await dbPut("settings","hostPickGuard",{s:"mulai",tok:npbHostTok(),t:Date.now()});
 try{return await P.pick("main");}
 finally{try{await dbPut("settings","hostPickGuard",{s:"ok",t:Date.now()});}catch(eF){}}
}
try{if(window.__NPB&&window.__NPB.pick)npbHostGuardCheck();}catch(eHG){}
try{if(navigator.storage&&navigator.storage.persist)navigator.storage.persist().catch(function(){});}catch(eSP){} /* v1.70: pilihan folder di IndexedDB jangan dibuang browser */
/* v1.69: dipanggil dari tombol (gerakan pengguna): coba MODE TULIS lagi — tidak langsung ke mode kompatibel */
window.npbRetryWrite=function(o){window.__npbForceCompat=false;fallbackArmed=false;return pickDataFolder(o||{});};
async function pickDataFolder(opts){
 /* Pembungkus pengaman: kesalahan apa pun tidak boleh membuat tombol folder terasa mati. */
 try{await pickDataFolderCore(opts);}
 catch(eFatal){
  fallbackArmed=false;
  folderWriteWarning="Pemilihan folder gagal: "+folderErrText(eFatal);
  if(eFatal&&eFatal.name==="AbortError"){
   updateStorageStatus("Pemilihan folder dibatalkan \u2014 klik PILIH FOLDER DATA lagi bila perlu.");
   return;
  }
  if(opts&&opts.hostDialog){ /* v1.69: dialog aplikasi gagal/dimatikan — jangan paksa mode kompatibel */
   folderWriteWarning="";
   updateStorageStatus("Dialog aplikasi tidak dipakai: "+folderErrText(eFatal));
   try{window.npbGateFolderRefresh();}catch(eHD){}
   return;
  }
  /* v1.22: rantai lengkap sudah mencoba SEMUA cara dalam satu klik; bila
     tetap gagal, klik berikutnya langsung membuka mode kompatibel. */
  window.__npbForceCompat=true;
  try{window.npbGateFolderRefresh();}catch(eGR){}
  updateStorageStatus("Semua cara pemilihan folder gagal ("+folderErrText(eFatal)+"). Klik PILIH FOLDER DATA sekali LAGI \u2014 klik berikutnya langsung membuka MODE KOMPATIBEL (didukung semua versi WebView2/Chrome/Edge; riwayat tetap bisa dimuat, hasil tersimpan di cadangan browser).");
 }
}
async function pickDataFolderCore(opts){
 opts=opts||{};
 if(opts.guide)updateStorageStatus("Pemilih folder dibuka \u2014 masuk ke Network \u2192 192.168.44.44 \u2192 report \u2192 \"NPB TITIP\" lalu klik tombol pilih folder. (Boleh juga memilih folder lain.)");
 if((fallbackArmed||window.__npbForceCompat)&&!(window.__NPB&&window.__NPB.pick)){ /* browser biasa */
  fallbackArmed=false;window.__npbForceCompat=false;
  updateStorageStatus("Mode kompatibel dibuka: pilih folder data Anda pada jendela berikutnya — riwayat di folder tetap bisa dimuat, hasil tetap tersimpan otomatis di cadangan browser.");
  openFallbackFolderPicker();
  return;
 }
 if(window.__npbForceCompat){ /* v1.22 ROMBAK: di exe juga boleh — jalan terakhir agar komputer baru SELALU bisa menyambung folder */
  window.__npbForceCompat=false;
  updateStorageStatus("Mode kompatibel dibuka: pilih folder data Anda pada jendela berikutnya — riwayat Hasil_Proses di folder tetap bisa dimuat (mode baca), hasil tetap tersimpan otomatis di cadangan browser.");
  openFallbackFolderPicker();
  return;
 }
 if(!("showDirectoryPicker" in window)){
  /* Browser tanpa File System Access API (Firefox/Safari/ponsel/dll):
     langsung pakai mode kompatibel yang didukung SEMUA browser. */
  updateStorageStatus("Browser ini ("+browserName()+") tidak mendukung penulisan langsung ke folder. Mode kompatibel dibuka: pilih folder data Anda pada jendela berikutnya — riwayat Hasil_Proses di folder tetap bisa dimuat, dan hasil tetap tersimpan otomatis di cadangan browser.");
  openFallbackFolderPicker();
  return;
 }
 let handle=null,firstErr=null;
 const pOpts={id:"jadwalsync-storage"};
 if(window.__NPB)pOpts.mode="readwrite"; /* v1.69: exe — izin tulis diminta SEKALI saat memilih */
 if(opts.startIn&&(typeof FileSystemHandle==="undefined"||opts.startIn instanceof FileSystemHandle))pOpts.startIn=opts.startIn;
 if(opts.hostDialog&&window.__NPB&&window.__NPB.pick){ /* v1.69: tombol DIALOG APLIKASI (dengan penjaga) */
  handle=await npbHostPickSafe();
 }else if(window.__NPB&&window.__NPB.pick){ /* v1.22 ROMBAK: satu klik = semua cara dicoba otomatis */
  handle=await npbPickChain(pOpts);
  if(!handle){ /* mode kompatibel sudah dibuka; hasil menyusul lewat folderDirInput */
   updateStorageStatus("Pemilih folder WebView2 tidak bisa dipakai"+(window.__npbPickWhy?" ("+window.__npbPickWhy+")":"")+" \u2014 mode BACA SAJA dibuka: pilih folder pada jendela berikutnya. Mode tulis: klik COBA LAGI di panel login.");
   return;
  }
 }else
 try{handle=await window.showDirectoryPicker(pOpts);}
 catch(err){
  firstErr=err;
  if(err&&err.name==="AbortError"){updateStorageStatus("Pemilihan folder ditutup tanpa memilih folder — klik PILIH FOLDER DATA sekali lagi, lalu di jendela yang muncul masuk ke folder dan klik tombol Select Folder.");return;}
  if(pOpts.startIn){ /* startIn kadang ditolak browser — coba sekali lagi tanpa startIn */
   try{handle=await window.showDirectoryPicker({id:"jadwalsync-storage"});}
   catch(e2){
    firstErr=e2;
    if(e2&&e2.name==="AbortError"){updateStorageStatus("Pemilihan folder ditutup tanpa memilih folder — coba lagi.");return;}
    handle=null;
   }
  }
  if(!handle){
   /* Pemilih folder ada tetapi GAGAL dibuka (kebijakan/ekstensi/SecurityError)
      → mode kompatibel langsung dicoba di klik ini; bila browser menolak karena
        gesture habis, klik BERIKUTNYA pasti membukanya (fallbackArmed). */
   fallbackArmed=true;
   folderWriteWarning="Pemilih folder bawaan gagal dibuka ("+folderErrText(firstErr)+") — mode kompatibel dipakai.";
   updateStorageStatus("Pemilih folder bawaan gagal dibuka ("+folderErrText(firstErr)+"). MODE KOMPATIBEL AKTIF — bila jendela pemilih folder belum terbuka, klik PILIH FOLDER DATA sekali lagi untuk memilih folder (didukung semua browser; riwayat di folder tetap bisa dimuat).");
   try{openFallbackFolderPicker();}catch(eOpen){}
   return;
  }
 }
 dataFolderHandle=handle;
 window.__npbPickCancel=0;window.__npbForceCompat=false;window.__npbUseNativePick=false;window.__npbPickWhy=""; /* v1.22: folder tersambung — reset penanda gagal */
 folderWriteWarning="";
 /* v1.68: PROGRES — "TERHUBUNG" baru dinyatakan setelah semua langkah selesai; langkah berjalan BERSAMAAN (bukan berurutan) */
 const PG=npbProgStart({pilih:5,host:5,tulis:35,struktur:15,simpan:10,riwayat:30});
 PG.done.pilih=0;
 let selesai=false,errTulis=null;
 try{
  await npbProgRun(PG,"host","Memeriksa catatan folder",npbPickHost(handle),8000);
  evalFixedFolder(); /* v1.11: catatan alamat tetap saja — folder apa pun diterima */
  await Promise.all([
   npbProgRun(PG,"tulis","Tes tulis/baca/hapus",writeFolderTestFile(handle),30000,"bila muncul jendela izin browser, klik Izinkan").then(function(r){if(r===undefined)errTulis=new Error("tes tulis tidak selesai dalam 30 dtk (folder jaringan lambat / tidak merespons)");},function(e){errTulis=e;}),
   npbProgRun(PG,"struktur","Menyiapkan subfolder",npbPickStruktur(handle),20000).then(function(){},function(){}),
   npbProgRun(PG,"simpan","Menyimpan pilihan",npbPickSimpan(handle),10000).then(function(){},function(){}),
   npbProgRun(PG,"riwayat","Membaca riwayat",refreshHistoryUI(),30000).then(function(){},function(){})
  ]);
  if(errTulis)folderWriteWarning="Folder terpilih tetapi GAGAL tes tulis: "+folderErrText(errTulis)+". Hasil tetap tersimpan di browser — pilih folder lain yang bisa ditulis bila ingin tersimpan di folder.";
  fallbackArmed=false;
  window.__npbFolderRegrant=false;
  evalFixedFolder(); /* v1.11: catatan alamat tetap saja */
  selesai=true;
 }finally{npbProgStop(PG,selesai);}
 const wkt=" Waktu: catatan "+npbSec(PG.done.host||0,1)+"s · tulis "+npbSec(PG.done.tulis||0,1)+"s · subfolder "+npbSec(PG.done.struktur||0,1)+"s · simpan "+npbSec(PG.done.simpan||0,1)+"s · riwayat "+npbSec(PG.done.riwayat||0,1)+"s (berjalan bersamaan).";
 if(!errTulis){
  folderWriteWarning="";
  updateStorageStatus("✓ Folder data siap: \""+(handle.name||"Folder pilihan")+"\" — tes tulis+baca+hapus BERHASIL, folder ini terbukti bisa dipakai. Hasil berikutnya tersimpan ke Hasil_Proses\\<MODUL>\\<tanggal>.json dan file sumber ke Data_Diproses\\"+(fixedFolderSoftNote?" ("+fixedFolderSoftNote+")":"")+"."+wkt+" Bila suatu saat muncul error, klik TES FOLDER untuk diagnosis.");
 }else{
  updateStorageStatus("⚠️ Folder \""+(handle.name||"")+"\" tidak bisa ditulis — lihat peringatan. Hasil tetap aman di cadangan browser; klik PILIH FOLDER DATA untuk memilih folder lain."+wkt);
 }
}
/* v1.68: subfolder Hasil_Proses dibuat BERSAMAAN; petunjuk struktur ditulis hanya bila belum ada (menulis ulang tiap pilih = lambat di folder jaringan) dan tidak ditunggu */
async function npbPickStruktur(handle){
 const root=await handle.getDirectoryHandle("Hasil_Proses",{create:true});
 await Promise.all(Object.keys(MODULES).map(function(m){return root.getDirectoryHandle(MODULES[m].folder,{create:true});}));
 npbPickInfo(handle);
}
async function npbPickInfo(handle){
 try{await handle.getFileHandle("BACA_DULU_STRUKTUR_FOLDER.txt");return;}catch(e0){}
 try{
  const info=await handle.getFileHandle("BACA_DULU_STRUKTUR_FOLDER.txt",{create:true});
  const w=await info.createWritable();
  await w.write("NPB NYELL - STRUKTUR FOLDER DATA\n(alamat tetap yang direkomendasikan: \\\\192.168.44.44\\report\\NPB TITIP)\n\nHasil_Proses\\JADWAL\\<tanggal>.json     = hasil proses JADWAL per tanggal\nHasil_Proses\\PBRO\\<tanggal>.json       = hasil proses PBRO per tanggal (termasuk FT PROMOSI)\nHasil_Proses\\MONITORING\\<tanggal>.json = hasil proses MONITORING per tanggal\nData_Diproses\\<FITUR>\\<tanggal>\\<file> = file sumber yang dipakai saat upload (dipisah per fitur)\n\nHasil dimuat kembali lewat tombol MUAT TANGGAL INI di masing-masing modul.\nBila folder terasa tidak berfungsi, klik TES FOLDER di halaman login NPB NYELL.");
  await w.close();
 }catch(e){}
}
async function npbPickSimpan(handle){
 var nativeH=false;try{nativeH=(typeof FileSystemHandle!=="undefined")&&(handle instanceof FileSystemHandle);}catch(eI){} /* v1.69: NDir milik host dipulihkan lewat catatan exe, bukan IndexedDB */
 await Promise.all([dbPut("settings","dataFolderHandle",nativeH?handle:null).catch(function(){}),dbPut("settings","dataFolderFallback",null).catch(function(){})]);
}
/* v1.70: coba pulihkan izin folder TANPA klik — berhasil bila platform menyimpan izin (mis. Chrome "Allow on every visit");
   tanpa gerakan pengguna Chromium melempar SecurityError (diabaikan). Dibatasi 1,5 dtk supaya pembukaan aplikasi tidak menunggu dialog. */
async function npbSilentPerm(h,p0){
 var p=p0;
 if(p0==="prompt"){
  try{
   var rq=h.requestPermission({mode:"readwrite"});
   p=await Promise.race([rq,new Promise(function(r){setTimeout(function(){r("prompt");},1500);})]);
   rq.then(function(r){if(r==="granted"&&window.__npbFolderRegrant){window.__npbFolderRegrant=false;try{window.npbGateFolderRefresh();}catch(eN){}}},function(){});
  }catch(eQ){}
 }
 try{if(window.__NPB&&window.__NPB.log)window.__NPB.log("info","IZIN folder saat buka: "+p0+(p!==p0?" -> "+p+" (tanpa klik)":"")+" | "+String(navigator.userAgent||"").replace(/^.*(Edg\/[\d.]+).*$/,"$1").slice(0,40));}catch(eL){}
 return p;
}
async function restoreDataFolder(){
 if(window.__NPB){
  var hostFolder=null;
  try{
   const h=await window.__NPB.restoreMain();
   if(h){
    hostFolder=h;
    dataFolderHandle=h;
    window.__npbFolderRegrant=false;
    const c=window.__NPB.cfg||{};
    evalFixedFolder(); /* v1.11: catatan alamat tetap saja */
    if(c.available===false){
     folderWriteWarning="Folder data \""+(c.name||"?")+"\" tidak dapat diakses sekarang (folder jaringan putus / komputer sumber mati?). Coba lagi setelah jaringan hidup.";
     updateStorageStatus("");
    }else{
     const note=fixedFolderNote();
     folderWriteWarning="";
     /* v1.16: status singkat — halaman login hanya menampilkan folder terhubung */
     updateStorageStatus("✓ Folder data terhubung otomatis: \""+(h.name||c.name||"")+"\"."+(fixedFolderSoftNote?" "+fixedFolderSoftNote:""));
    }
   }
  }catch(e){console.warn("Folder data native gagal dipulihkan:",e);
   /* v1.22: host mungkin belum siap menjawab (komputer baru / aplikasi baru
      dibuka) — ULANGI pembacaan folder tersimpan sampai 3x sebelum menyerah,
      supaya komputer yang sudah punya folder TETAP tersambung otomatis. */
   window.__npbCfgTry=(window.__npbCfgTry||0)+1;
   if(window.__npbCfgTry<=3){setTimeout(function(){try{restoreDataFolder();}catch(eR){}},700);return;}
   else{try{if(window.__NPB){window.__NPB.cfgFailed=true;window.__NPB.cfgLoaded=true;}}catch(e2){}}
  }
  /* v1.56: FOLDER TERSIMPAN TETAP DIPULIHKAN WALAU HOST KOSONG — selama ini
     bila config host tidak mencatat folder (folder dipilih lewat dialog
     WebView2 yang tidak lewat host, exe lama, config host terhapus/gagal),
     aplikasi langsung menyatakan "belum dipilih" dan pengguna HARUS memilih
     ulang setiap open/close. Kini bila host tidak memberi folder, pilihan
     lama DIPULIHKAN dari cadangan browser (IndexedDB settings/
     dataFolderHandle) — folder tetap tersambung otomatis di komputer mana pun. */
  if(!hostFolder&&!dataFolderHandle){
   try{
    const hb=await dbGet("settings","dataFolderHandle");
    if(hb){
     dataFolderHandle=hb;
     let perm="granted";
     try{perm=await hb.queryPermission({mode:"readwrite"});}catch(eP){perm="prompt";}
     perm=await npbSilentPerm(hb,perm); /* v1.70 */
     if(perm!=="granted")window.__npbFolderRegrant=true;
     evalFixedFolder();
     folderWriteWarning="";
     updateStorageStatus(perm==="granted"
      ?"✓ Folder data terhubung otomatis dari PILIHAN TERSIMPAN browser: \""+(hb.name||"?")+"\" — tidak perlu memilih ulang."
      :"Folder teringat: \""+(hb.name||"?")+"\" — izin akses perlu diberikan ulang; klik di mana saja / tombol MASUK untuk menyambung ulang otomatis, atau klik IZINKAN ULANG AKSES.");
    }
   }catch(eDb){console.warn("Pulihkan folder dari cadangan browser gagal:",eDb);}
  }
  if(!dataFolderHandle){
   evalFixedFolder(); /* v1.11: belum ada folder tersimpan di host */
   folderWriteWarning="";
   /* v1.16: status singkat — login hanya menampilkan folder terhubung atau ajakan memilih bila belum ada */
   updateStorageStatus("Folder data belum dipilih — klik PILIH FOLDER DATA lalu pilih folder data Anda (direkomendasikan: "+window.NPB_FIXED_FOLDER+").");
  }
  return;
 }
 try{
  const handle=await dbGet("settings","dataFolderHandle");
  if(handle){
   dataFolderHandle=handle;
   evalFixedFolder(); /* v1.10: cek alamat tetap (browser: lewat nama folder) */
   let permission="prompt";
   try{permission=await handle.queryPermission({mode:"readwrite"});}catch(e){permission="denied";}
   permission=await npbSilentPerm(handle,permission); /* v1.70 */
   if(permission==="granted"){
    window.__npbFolderRegrant=false;
    updateStorageStatus("✓ Folder data terhubung kembali: "+(handle.name||"Folder pilihan")+". Data tersimpan di folder dapat dimuat lewat tombol MUAT TANGGAL INI.");
   }else{
    window.__npbFolderRegrant=true;
    updateStorageStatus("Folder teringat: "+(handle.name||"Folder pilihan")+". Izin akses perlu diberikan ulang setelah halaman dibuka kembali — klik IZINKAN ULANG AKSES (tombol PROSES juga otomatis meminta izin).");
   }
  }
 }catch(e){console.warn("Folder data belum dapat dipulihkan:",e);}
 if(!dataFolderHandle){
  let fbMsg="";
  try{
   const fb=await dbGet("settings","dataFolderFallback");
   if(fb&&fb.name)fbMsg="Folder data terakhir (mode baca): \""+fb.name+"\". Mode baca tidak tersimpan antar sesi — klik PILIH FOLDER DATA lalu pilih folder yang sama untuk menyambung ulang.";
  }catch(e2){}
  updateStorageStatus(fbMsg||""); /* v1.14: status folder selalu tampil di halaman login */
 }
}
/* v1.56: SAMBUNG ULANG OTOMATIS SAAT HALAMAN DIBUKA — bila folder teringat
   tetapi izin aksesnya hangus setelah aplikasi open/close (mekanisme keamanan
   browser: izin handle folder tidak otomatis aktif lagi di kunjungan baru),
   izin DIMINTAKAN OTOMATIS pada klik/tekan PERTAMA pengguna di halaman
   (klik tombol mana pun — termasuk MASUK — sudah memenuhi syarat gerakan
   pengguna), sehingga pengguna TIDAK PERLU MEMILIH FOLDER ULANG dan tidak
   perlu mencari tombol IZINKAN ULANG AKSES dulu. Bila browser menolak,
   tombol IZINKAN ULANG AKSES & PILIH FOLDER DATA tetap tersedia. */
(function(){
 var busy=false;
 function attempt(){
  if(busy)return;
  if(!window.__npbFolderRegrant||!dataFolderHandle||dataFolderHandle.fallback)return; /* belum perlu / restore belum selesai — gerakan tidak dikonsumsi */
  if(window.__npbRegrantT&&Date.now()-window.__npbRegrantT<60000)return; /* v1.70: baru ditolak — jangan menagih tiap klik (tombol IZINKAN ULANG AKSES tetap ada) */
  busy=true;
  ensureFolderPermission(true).then(function(ok){
   busy=false;
   try{if(window.__NPB&&window.__NPB.log)window.__NPB.log("info","IZIN folder via klik: "+(ok?"granted":"belum"));}catch(eL2){}
   if(!ok)window.__npbRegrantT=Date.now();
   if(ok){
    window.__npbFolderRegrant=false;folderWriteWarning="";
    updateStorageStatus("✓ Izin akses folder diberikan otomatis: \""+(dataFolderHandle.name||"?")+"\" — folder tersambung kembali tanpa memilih ulang.");
   }
   try{window.npbGateFolderRefresh();}catch(eR2){}
  }).catch(function(){busy=false;});
 }
 try{
  document.addEventListener("pointerdown",attempt,true);
  document.addEventListener("keydown",attempt,true);
 }catch(eA){}
})();

/* v1.11: nag/pemaksa pemilih folder DIHAPUS — folder bebas gaya JadwalSync.exe,
   alamat tetap cukup direkomendasikan (tombol ALAMAT TETAP + catatan). */
/* v1.10: TES FOLDER otomatis saat aplikasi dibuka (mode exe) */
async function autoFolderTest(){
 if(!window.__NPB)return;
 if(!dataFolderHandle||dataFolderHandle.fallback)return;
 if(fixedFolderBad)return;
 if(folderWriteWarning)return;
 try{
  await writeFolderTestFile(dataFolderHandle);
  evalFixedFolder(); /* v1.11: catatan alamat tetap */
  /* v1.16: status singkat */
  updateStorageStatus("✓ TES FOLDER otomatis BERHASIL (tulis+baca+hapus) di \""+(dataFolderHandle.name||"?")+"\" — folder data siap dipakai."+(fixedFolderSoftNote?" "+fixedFolderSoftNote:""));
 }catch(e){
  updateStorageStatus("⚠️ TES FOLDER otomatis GAGAL: "+folderErrText(e)+" — klik TES FOLDER untuk diagnosis.");
 }
}
async function regrantFolder(){
 if(!dataFolderHandle)return;
 if(dataFolderHandle.fallback){updateStorageStatus("Folder mode baca disambung ulang lewat pemilih folder — pilih folder yang sama.");openFallbackFolderPicker();return;}
 let permission="prompt";
 try{permission=await dataFolderHandle.queryPermission({mode:"readwrite"});}catch(e){permission="denied";}
 if(permission!=="granted"){try{permission=await dataFolderHandle.requestPermission({mode:"readwrite"});}catch(e){permission="denied";}}
 if(permission==="granted"){
  window.__npbFolderRegrant=false;
  folderWriteWarning="";
  updateStorageStatus("✓ Izin akses folder diberikan: \""+(dataFolderHandle.name||"Folder pilihan")+"\". PROSES/MUAT berikutnya menulis ke folder lagi.");
  refreshHistoryUI();
 }else{
  /* Fallback penting: sebagian browser (terutama untuk halaman file://) tidak mau
     menampilkan dialog izin — solusinya pilih ulang folder yang sama. */
  window.__npbFolderRegrant=true;
  updateStorageStatus("Permintaan izin otomatis ditolak oleh "+browserName()+". Membuka pemilih folder — pilih folder yang SAMA untuk menyambung ulang (selama ini data tetap aman di cadangan browser).");
  await pickDataFolder({startIn:dataFolderHandle});
 }
}
async function releaseDataFolder(){
 if(!confirm("Lepas folder data yang dipilih? Hasil berikutnya hanya tersimpan di browser (cadangan)."))return;
 dataFolderHandle=null;npbProgLast="";
 if(window.__NPB){try{await window.__NPB.release();}catch(e){}}
 try{await dbPut("settings","dataFolderHandle",null);}catch(e){}
 try{await dbPut("settings","dataFolderFallback",null);}catch(e){}
 window.__npbFolderRegrant=false;
 evalFixedFolder(); /* v1.11 */
 updateStorageStatus("Folder data dilepas. Klik PILIH FOLDER DATA lalu pilih folder data Anda (alamat tetap yang direkomendasikan: "+window.NPB_FIXED_FOLDER+").");
}
/* Mode kompatibel (semua browser): <input webkitdirectory> — folder terhubung
   untuk MEMBACA riwayat Hasil_Proses dari folder; hasil proses tetap disimpan
   di cadangan browser karena browser tanpa File System Access API tidak
   mengizinkan menulis ke folder komputer. */
$("folderDirInput").addEventListener("change",async e=>{
 const fl=e.target.files;
 if(!fl||!fl.length){e.target.value="";updateStorageStatus("Tidak ada folder yang dipilih — klik PILIH FOLDER DATA lalu pilih folder.");return;}
 dataFolderHandle=buildFallbackHandle(fl);npbProgLast="";
 await npbHostForget(dataFolderHandle.name);
 evalFixedFolder(); /* v1.11: catatan alamat tetap saja */
 e.target.value="";
 fallbackArmed=false;
 folderWriteWarning="";
 try{await dbPut("settings","dataFolderHandle",null);}catch(e2){}
 try{await dbPut("settings","dataFolderFallback",{name:dataFolderHandle.name});}catch(e2){}
 window.__npbFolderRegrant=false;
 let n=0;try{for(const m of Object.keys(MODULES))n+=(await folderListDates(m)).length;}catch(eScan){console.warn("Pemindaian riwayat folder gagal (folder tetap terhubung):",eScan);}
 updateStorageStatus("\u26A0\uFE0F BACA SAJA: \""+(dataFolderHandle.name||"Folder")+"\" \u2014 "+fmt(dataFolderHandle.size)+" file terbaca, "+n+" riwayat ditemukan. Hasil TIDAK tersimpan ke folder."+(window.__npbPickWhy?" Sebab: "+window.__npbPickWhy+".":"")+(window.__NPB?" Klik COBA LAGI (MODE TULIS) di panel login.":" Untuk menulis ke folder: buka dengan Chrome/Edge terbaru."));
 refreshHistoryUI();
});
function getProcessDateFolder(){
 const d=new Date();
 const y=d.getFullYear(),m=String(d.getMonth()+1).padStart(2,"0"),day=String(d.getDate()).padStart(2,"0");
 return `${y}-${m}-${day}`;
}
async function saveUploadedFile(file, feature){
 if(!dataFolderHandle||dataFolderHandle.fallback||fixedFolderBad) return null; /* v1.10: hanya alamat tetap */
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Data_Diproses",{create:true});
  const featureFolder=await root.getDirectoryHandle(feature,{create:true});
  const dateFolder=await featureFolder.getDirectoryHandle(getProcessDateFolder(),{create:true});
  const fh=await dateFolder.getFileHandle(file.name,{create:true});
  const writable=await fh.createWritable();
  await writable.write(file);
  await writable.close();
  return "Data_Diproses/"+feature+"/"+getProcessDateFolder()+"/"+file.name;
 }catch(e){
  folderWriteWarning="Gagal menyimpan file sumber ke folder data: "+folderErrText(e);
  console.warn(folderWriteWarning);
  return null;
 }
}
/* Penyimpanan browser (IndexedDB) = cadangan otomatis; folder data ditulis lewat saveDatedResult. */
async function dbPut(store,key,value){
 try{
  const d=await openDB();
  if(d){
   if(!d.objectStoreNames.contains(store)) throw new Error("Ruang penyimpanan "+store+" belum tersedia. Muat ulang aplikasi.");
   await new Promise((resolve,reject)=>{
    const tx=d.transaction(store,"readwrite");
    tx.objectStore(store).put(value,key);
    tx.oncomplete=()=>resolve();
    tx.onerror=()=>reject(tx.error||new Error("Gagal menyimpan data lokal."));
    tx.onabort=()=>reject(tx.error||new Error("Penyimpanan lokal dibatalkan."));
   });
  }
 }catch(e){
  sharedSyncWarning="Cadangan browser gagal: "+(e.message||e);
  console.warn(sharedSyncWarning);
 }
}
async function dbGet(store,key){
 const d=await openDB();
 if(!d) throw new Error("Penyimpanan lokal browser tidak tersedia.");
 if(!d.objectStoreNames.contains(store)) throw new Error("Ruang penyimpanan "+store+" belum tersedia. Muat ulang aplikasi.");
 return new Promise((resolve,reject)=>{const tx=d.transaction(store,"readonly"),r=tx.objectStore(store).get(key);r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error||new Error("Gagal membaca data."));tx.onerror=()=>reject(tx.error||new Error("Gagal membaca database."));});
}
async function dbDelete(store,key){
 const d=await openDB();
 if(!d) return;
 return new Promise((resolve,reject)=>{const tx=d.transaction(store,"readwrite");tx.objectStore(store).delete(key);tx.oncomplete=()=>resolve();tx.onerror=()=>reject(tx.error);});
}
/* ===== RIWAYAT HASIL PER TANGGAL (folder utama + browser cadangan) ===== */
async function saveDatedResult(modul,date,payload,allowPrompt){
 const rec={app:"JadwalSyncOffline",modul:MODULES[modul].folder,date:date,updated:new Date().toISOString(),data:payload};
 await dbPut(MODULES[modul].store,"date:"+date,rec);
 let ok=false;
 if(dataFolderHandle&&await ensureFolderPermission(allowPrompt===true)){ok=await folderWriteDated(modul,date,rec);}
 return ok;
}
async function loadDatedResult(modul,date){
 const fromFolder=await folderReadDated(modul,date);
 if(fromFolder&&fromFolder.data)return fromFolder.data;
 try{const rec=await dbGet(MODULES[modul].store,"date:"+date);if(rec&&rec.data)return rec.data;}catch(e){}
 return null;
}
async function deleteDatedResult(modul,date){
 await folderDeleteDated(modul,date);
 try{await dbDelete(MODULES[modul].store,"date:"+date);}catch(e){}
}
async function idbListDates(modul){
 const out=[];
 try{
  const d=await openDB();if(!d)return out;
  if(!d.objectStoreNames.contains(MODULES[modul].store))return out;
  await new Promise(resolve=>{
   const tx=d.transaction(MODULES[modul].store,"readonly");
   const rq=tx.objectStore(MODULES[modul].store).openCursor();
   rq.onsuccess=e=>{const c=e.target.result;if(c){if(String(c.key).indexOf("date:")===0)out.push(String(c.key).slice(5));c.continue();}else resolve();};
   rq.onerror=()=>resolve();
  });
 }catch(e){}
 return out;
}
async function listHistoryDates(modul){
 const [a,b]=await Promise.all([idbListDates(modul),folderListDates(modul)]);
 return [...new Set([...a,...b])].sort().reverse();
}
async function refreshHistoryUI(){
 await Promise.all(Object.keys(MODULES).map(async function(m){
  const M=MODULES[m];
  const dates=await listHistoryDates(m);
  const sel=$(M.listId);
  const prev=sel.value;
  sel.innerHTML="";
  const ph=document.createElement("option");
  ph.value="";
  ph.textContent=dates.length?("Riwayat tersimpan ("+dates.length+" tanggal) — pilih utk isi tanggal"):"Belum ada riwayat tersimpan";
  sel.appendChild(ph);
  dates.forEach(dt=>{const o=document.createElement("option");o.value=dt;o.textContent=dt;sel.appendChild(o);});
  if(prev&&dates.includes(prev))sel.value=prev;
  $(M.infoId).textContent="Riwayat "+M.label+": "+dates.length+" tanggal";
 }));
}
function pickHistDate(modul,val){if(val)$(MODULES[modul].dateId).value=val;}
function restoreModule(modul,rec,date,extraNote){
 const note=extraNote?" "+extraNote:"";
 shownDate[modul]=date;
 const savedAt=rec.updated?new Date(rec.updated).toLocaleString("id-ID"):"-";
 if(modul==="schedule"){
  const out={result:rec.result||[],diff:rec.diff||[],mismatch:rec.mismatch||[],missing:rec.missing||[],unknown:rec.unknown||[],stats:rec.stats||null};
  if(!out.stats&&rec.plan&&rec.source){const o=processSchedule(rec.plan,rec.source);out.result=o.result;out.diff=o.diff;out.mismatch=o.mismatch;out.missing=o.missing;out.unknown=o.unknown;out.stats=o.stats;}
  scheduleState={...out,plan:rec.plan||[],source:rec.source||[]};
  if(out.stats){showSchedule(out);setStatusModule(modul,"✓ Riwayat JADWAL tanggal "+date+" dimuat. Disimpan: "+savedAt+"."+note,100);}
  else setStatusModule(modul,"Riwayat tanggal "+date+" tidak lengkap (tidak ada stats).");
 }else if(modul==="pbro"){
  let out;
  if(rec.summary&&rec.summary.length&&rec.stats){out={summary:rec.summary,stats:rec.stats,ftpromosi:rec.ftpromosi||{available:false,summary:[],stats:null}};} /* hasil tersimpan langsung dipakai — tanpa hitung ulang raw agar buka halaman tetap cepat */
  else if(rec.raw&&rec.raw.length){out=processPbro(rec.raw);}
  else out={summary:[],stats:null,ftpromosi:{available:false,summary:[],stats:null}};
  /* Migrasi otomatis riwayat lama ke aturan FT PROMOSI PIVOT PLU/PRDCD — sekali saja, hasilnya ditulis kembali ke penyimpanan. */
  if(out.stats&&out.ftpromosi&&out.ftpromosi.stats&&out.ftpromosi.stats.mode!=="ftpivot4"){
   if(rec.raw&&rec.raw.length){
    try{out.ftpromosi=processPbro(rec.raw).ftpromosi;rec.ftpromosi=out.ftpromosi;dbPut(MODULES.pbro.store,"date:"+date,{app:"JadwalSyncOffline",modul:MODULES.pbro.folder,date:date,updated:new Date().toISOString(),data:rec});}catch(eM){}
   }else out.ftpromosi={available:false,summary:[],stats:null,legacy:true};
  }
  pbroState={raw:rec.raw||[],summary:out.summary,stats:out.stats,ftpromosi:out.ftpromosi};
  if(out.stats){const fst=out.ftpromosi&&out.ftpromosi.stats;showPbro(out);setStatusModule(modul,"✓ Riwayat PBRO tanggal "+date+" dimuat. Disimpan: "+savedAt+". FT PROMOSI: QTY "+fmt(fst?fst.qty:0)+", ITEM "+fmt(fst?fst.item:0)+"."+note,100);}
  else setStatusModule(modul,"Riwayat tanggal "+date+" tidak lengkap.");
 }else{
  monitoringState={rows:rec.rows||[],stats:rec.stats||null,raw1:rec.raw1||[],raw2:rec.raw2||[]};
  if(rec.stats)rec.stats.updated=savedAt;
  showMonitoring();
  $("monitorStatus").textContent="✓ Riwayat MONITORING tanggal "+date+" dimuat. Disimpan: "+savedAt+"."+note;
 }
}
function clearModuleView(modul){
 if(modul==="schedule"){$("scheduleResults").classList.add("hidden");scheduleState={result:[],diff:[],mismatch:[],missing:[],unknown:[],stats:null,plan:[],source:[]};$("scheduleXlsxBtn").disabled=true;}
 if(modul==="pbro"){$("pbroResults").classList.add("hidden");pbroState={raw:[],summary:[],stats:null,ftpromosi:{available:false,summary:[],stats:null}};$("pbroXlsxBtn").disabled=true;}
 if(modul==="monitoring"){$("monitorResults").classList.add("hidden");monitoringState={rows:[],stats:null,raw1:[],raw2:[]};$("monitorXlsxExportBtn").disabled=true;}
 updateCsvButtons();
 shownDate[modul]=null;
}
/* Ekspor otomatis saat data lama yang sudah diproses dimuat: hasil ditulis ulang
   ke cadangan browser dan ke folder data (bila izin folder aktif) tanpa dialog,
   menggantikan fitur ekspor JSON manual yang sudah dihapus. */
async function exportLoadedData(modul,date,payload){
 try{return await saveDatedResult(modul,date,payload,false);}catch(e){return false;}
}
function autoExportNote(ok){
 return ok?"✓ Data lama diekspor otomatis ke folder data dan cadangan browser."
         :(isFallbackFolder()?"✓ Data lama diekspor otomatis ke cadangan browser (folder mode baca — tanpa tulis)."
         :(folderAvailable()?"⚠️ Ekspor otomatis ke folder gagal — data tetap aman di cadangan browser.":"✓ Data lama diekspor otomatis ke cadangan browser (folder data belum dipilih)."));
}
async function loadDated(modul){
 const M=MODULES[modul];
 const date=$(M.dateId).value||getProcessDateFolder();
 try{
  const rec=await loadDatedResult(modul,date);
  if(!rec){setStatusModule(modul,"Tidak ada riwayat "+M.label+" untuk tanggal "+date+". Pilih tanggal dari daftar riwayat, atau proses data baru.");return;}
  const expOk=await exportLoadedData(modul,date,rec);
  restoreModule(modul,rec,date,autoExportNote(expOk));
 }catch(e){setStatusModule(modul,"Gagal memuat riwayat: "+(e.message||e));}
}
async function deleteDated(modul){
 const M=MODULES[modul];
 const date=$(M.dateId).value||getProcessDateFolder();
 if(!confirm("Hapus riwayat "+M.label+" tanggal "+date+" (folder data + cadangan browser)?"))return;
 await deleteDatedResult(modul,date);
 if(shownDate[modul]===date)clearModuleView(modul);
 await refreshHistoryUI();
 setStatusModule(modul,"Riwayat "+M.label+" tanggal "+date+" dihapus.",0);
}
async function deleteAllHistory(modul){
 const M=MODULES[modul];
 const dates=await listHistoryDates(modul);
 if(!dates.length){setStatusModule(modul,"Belum ada riwayat "+M.label+" untuk dihapus.");return;}
 if(!confirm("Hapus SEMUA riwayat "+M.label+" ("+dates.length+" tanggal: "+dates.slice(0,5).join(", ")+(dates.length>5?" ...":"")+")? Tindakan ini tidak bisa dibatalkan."))return;
 for(const dt of dates)await deleteDatedResult(modul,dt);
 clearModuleView(modul);
 await refreshHistoryUI();
 setStatusModule(modul,"Semua riwayat "+M.label+" ("+dates.length+" tanggal) berhasil dihapus.",0);
}
async function migrateLegacyData(){
 for(const m of Object.keys(MODULES)){
  try{
   const M=MODULES[m];
   const dates=await idbListDates(m);
   if(dates.length)continue;
   const old=await dbGet(M.store,"data");
   if(!old)continue;
   let date=getProcessDateFolder();
   const iso=old.updated||(old.stats&&old.stats.updated)||"";
   const parsed=new Date(iso);
   if(iso&&!isNaN(parsed))date=parsed.getFullYear()+"-"+String(parsed.getMonth()+1).padStart(2,"0")+"-"+String(parsed.getDate()).padStart(2,"0");
   let rec=old;
   if(m==="schedule"&&!old.stats&&old.plan&&old.source){const o=processSchedule(old.plan,old.source);rec={plan:old.plan,source:old.source,result:o.result,diff:o.diff,mismatch:o.mismatch,missing:o.missing,unknown:o.unknown,stats:o.stats,updated:old.updated||new Date().toISOString()};}
   if(m==="pbro"&&old.raw){const o=processPbro(old.raw);rec={raw:old.raw,summary:o.summary,stats:o.stats,ftpromosi:o.ftpromosi,updated:old.updated||new Date().toISOString()};}
   await saveDatedResult(m,date,rec,false);
   try{await dbDelete(M.store,"data");}catch(e){}
   console.warn("Riwayat lama "+M.label+" dimigrasi ke tanggal "+date);
  }catch(e){console.warn("Migrasi riwayat "+m+" dilewati:",e);}
 }
}
/* Muat otomatis data terakhir yang sudah diproses saat halaman dibuka (per modul). */
async function autoLoadLatest(){
 for(const m of Object.keys(MODULES)){
  try{
   const dates=await listHistoryDates(m);
   if(!dates.length)continue;
   const rec=await loadDatedResult(m,dates[0]);
   if(rec){const expOk=await exportLoadedData(m,dates[0],rec);restoreModule(m,rec,dates[0],autoExportNote(expOk));setStatusModule(m,"✓ Data sebelumnya "+MODULES[m].label+" tanggal "+dates[0]+" dimuat otomatis saat halaman dibuka dan diekspor ulang otomatis. Untuk tanggal lain: pilih pada daftar lalu klik MUAT TANGGAL INI.");}
   else setStatusModule(m,"Ditemukan "+dates.length+" tanggal riwayat "+MODULES[m].label+". Pilih tanggal lalu klik MUAT TANGGAL INI.");
  }catch(e){console.warn("Muat otomatis "+m+" dilewati:",e);}
 }
}
function switchTab(tab){["sumber","salin","schedule","pbro","monitoring","cline00","pfrac","pkdsb","pminor","dpddup","kkso","expdate","itb"].forEach(t=>{const m=$(t+"Module");if(m)m.classList.toggle("hidden",t!==tab);const tb=$("tab"+t.charAt(0).toUpperCase()+t.slice(1));if(tb)tb.classList.toggle("active",t===tab);});}
["planFile","scheduleFile","pbroFile"].forEach(id=>$(id).addEventListener("change",()=>{const f=$(id).files[0];const name=id==="planFile"?"planName":id==="scheduleFile"?"scheduleName":"pbroName";$(name).textContent=f?f.name:"Belum dipilih";if(id!=="pbroFile")$("processScheduleBtn").disabled=!($("planFile").files[0]&&$("scheduleFile").files[0]);else $("processPbroBtn").disabled=!f;}));
["monitorCsvFile","monitorXlsxFile"].forEach(id=>$(id).addEventListener("change",()=>{$(id==="monitorCsvFile"?"monitorCsvName":"monitorXlsxName").textContent=($(id).files[0]||{}).name||"Belum dipilih";$("processMonitoringBtn").disabled=!($("monitorCsvFile").files.length&&$("monitorXlsxFile").files.length);}));
/* PLANOGRAM: input file listener */
$("dpddupCsvFile").addEventListener("change",function(){var f=this.files[0];$("dpddupCsvName").textContent=f?f.name:"Belum dipilih";$("processDpddupBtn").disabled=!f;$("dpddupStatus").textContent=f?"File dipilih: "+f.name+". Klik PROSES MONITORING.":"Silakan pilih file ListingPlanogram CSV.";});

/* CSV reader with quoted fields — versi cepat berbasis indeks (slice per field, bukan gabung karakter)
   untuk file CSV ratusan ribu baris. Perilaku identik dengan versi lama. */
function parseCSV(text,delimiter){const rows=[];let row=[],fieldStart=0,i=0;const n=text.length;let quoted=false,quoteSeen=false,buf="";
 const endField=end=>{let f;if(quoteSeen){f=buf;buf="";if(end>fieldStart)f+=text.slice(fieldStart,end);}else f=text.slice(fieldStart,end);row.push(f);quoteSeen=false;fieldStart=end+1;};
 for(;i<n;i++){const c=text[i];
  if(quoted){if(c==='"'){if(text.charCodeAt(i+1)===34){buf+=text.slice(fieldStart,i+1);fieldStart=i+2;i++;}else{buf+=text.slice(fieldStart,i);quoted=false;fieldStart=i+1;}}}
  else if(c==='"'){buf+=text.slice(fieldStart,i);quoted=true;quoteSeen=true;fieldStart=i+1;}
  else if(c===delimiter)endField(i);
  else if(c==="\n"){let end=i;if(end>fieldStart&&text.charCodeAt(end-1)===13)end--;endField(end);rows.push(row);row=[];fieldStart=i+1;}
 }
 let end=n;if(end>fieldStart&&text.charCodeAt(end-1)===13)end--;endField(end);
 if(row.some(x=>x!==""))rows.push(row);
 return rows;}
async function readFileAll(file){const ext=file.name.toLowerCase().split(".").pop();if(ext==="csv"||ext==="tsv"||ext==="txt"){let text=await file.text();if(text.charCodeAt(0)===0xFEFF)text=text.slice(1);let nl=text.indexOf("\n");if(nl<0)nl=text.length;const first=text.slice(0,nl).replace(/\r$/,""),delim=ext==="tsv"?"\t":(first.split(";").length>first.split(",").length?";":",");return [{name:file.name,rows:parseCSV(text,delim)}];}if(ext==="xlsx"||ext==="xlsm"){return readXlsxSheets(await file.arrayBuffer());}if(ext==="xls")throw new Error("Format .xls lama belum didukung oleh pembaca offline ini. Silakan buka di Excel lalu Save As .xlsx atau CSV.");throw new Error("Format file tidak didukung. Gunakan .xlsx, .xlsm, .csv, atau .tsv.");}
/* pickSheet: pilih worksheet yang BENAR-BENAR berisi kolom wajib modul (validator),
   lalu antar sheet yang cocok diambil yang barisnya terbanyak. Ini memperbaiki kasus
   "tidak diproses / Kolom TOKO tidak ditemukan" pada file Excel yang punya sheet
   keterangan/cover dengan baris lebih banyak daripada sheet data. */
function pickSheet(book,validator){
 let best=null;
 for(const sh of book){let ok=false;try{ok=!!validator(sh.rows);}catch(e){ok=false;}if(ok&&(!best||sh.rows.length>best.rows.length))best=sh;}
 if(best)return{rows:best.rows,name:best.name,matched:true};
 let big=null;for(const sh of book){if(!big||sh.rows.length>big.rows.length)big=sh;}
 return{rows:big?big.rows:[],name:big?big.name:"",matched:false};
}
const planSheetOK=rows=>{const h=findHeader(rows,["TOKO","KODE_TOKO","KODE TOKO"]);return !!(h&&Object.keys(dayCols(rows[h.row])).length);};
const schedSheetOK=rows=>{const h=findHeader(rows,["KODE_TOKO","TOKO","KODE TOKO"]);return !!(h&&Object.keys(dayCols(rows[h.row])).length);};
const pbroSheetOK=rows=>!!(findHeader(rows,["TOKO","KODE_TOKO","KODE TOKO"])&&findHeader(rows,["PRDCD","KODE_PRDCD","KODE PRODUK","PLU","KODE PLU"])&&findHeader(rows,["QTY","QUANTITY","JUMLAH"]));
/* Validator monitoring MURAH: cukup periksa header di 30 baris pertama (dulu: monitoringRows
   memproses seluruh file dua kali — sekali di validator, sekali saat proses — memakan waktu 2x pada file besar) */
const ALIASES_MON={nopick:["NOPICK","NOPICKNO","NO PICK"],prdcd:["PRDCD","PLU"],toko:["TOKO"],qty:["QTY","QTYPB"],ctn:["CTN","CTNPB"]};
function monitorHeaderOK(rows){for(let r=0;r<Math.min(rows.length,30);r++){const h=(rows[r]||[]).map(cleanHeader),c={};for(const[k,names]of Object.entries(ALIASES_MON))c[k]=h.findIndex(x=>names.includes(x));if(["nopick","prdcd","toko","qty","ctn"].every(k=>c[k]>=0))return true;}return false;}
const monitorSheetOK=rows=>monitorHeaderOK(rows);
function sheetNames(book){return book.map(b=>b.name).join(", ")||"(tidak ada)";}

/* Minimal XLSX reader — CEPAT & HEMAT MEMORI (versi file besar):
   - ZIP dibaca tanpa menyalin data; setiap entry didekompresi HANYA saat dibutuhkan (lazy),
     jadi semua sheet tidak dibuka bersamaan di memori.
   - XML worksheet dibaca dengan tokenizer teks cepat (bukan DOMParser) — DOM parser memakan
     memori 10-20x ukuran file dan membuat tab macet/crash pada file besar.
   - Tetap membaca SEMUA worksheet; pemilihan sheet data dilakukan pickSheet() sesuai kolom wajib. */
const XDEC=new TextDecoder();
async function unzipXlsx(buffer){const bytes=new Uint8Array(buffer),dv=new DataView(buffer);let eocd=-1;for(let i=bytes.length-22;i>=Math.max(0,bytes.length-65558);i--)if(dv.getUint32(i,true)===0x06054b50){eocd=i;break;}if(eocd<0)throw new Error("Arsip XLSX tidak valid.");let pos=dv.getUint32(eocd+16,true),count=dv.getUint16(eocd+10,true),map=new Map();for(let i=0;i<count;i++){if(dv.getUint32(pos,true)!==0x02014b50)break;const method=dv.getUint16(pos+10,true),size=dv.getUint32(pos+20,true),nl=dv.getUint16(pos+28,true),el=dv.getUint16(pos+30,true),cl=dv.getUint16(pos+32,true),off=dv.getUint32(pos+42,true),name=XDEC.decode(bytes.subarray(pos+46,pos+46+nl)),ln=dv.getUint16(off+26,true),le=dv.getUint16(off+28,true),start=off+30+ln+le;map.set(name,{method,data:bytes.subarray(start,start+size)});pos+=46+nl+el+cl;}return map;}
async function inflateRaw(en){if(!en)return null;if(en.method===0)return en.data;if(en.method!==8)throw new Error("Metode kompresi XLSX tidak didukung.");const ds=new DecompressionStream("deflate-raw");return new Uint8Array(await new Response(new Blob([en.data]).stream().pipeThrough(ds)).arrayBuffer());}
function xmlUnescape(s){if(s.indexOf("&")<0)return s;return s.replace(/&(#x?[0-9A-Fa-f]+|[A-Za-z][A-Za-z0-9]*);/g,(m,g)=>{if(g.charCodeAt(0)===35){let n;if(g.length>1&&(g[1]==="x"||g[1]==="X"))n=parseInt(g.slice(2),16);else n=parseInt(g.slice(1),10);return n>0&&n<=0x10FFFF?String.fromCodePoint(n):"";}switch(g){case"amp":return"&";case"lt":return"<";case"gt":return">";case"quot":return"\"";case"apos":return"'";default:return m;}});}
const isTagNext=cc=>cc===62||cc===47||cc===32||cc===9||cc===10||cc===13; /* > / tab spasi newline */
function parseSharedStrings(bytes){const xml=XDEC.decode(bytes),out=[];let pos=0;
 while(true){let s=xml.indexOf("<si",pos);if(s<0)break;if(!isTagNext(xml.charCodeAt(s+3))){pos=s+3;continue;}
  let gt=xml.indexOf(">",s);if(gt<0)break;
  if(xml.charCodeAt(gt-1)===47){out.push("");pos=gt+1;continue;}
  let e=xml.indexOf("</si>",gt);if(e<0)break;pos=e+5;
  let str="",p=gt+1;
  while(true){let ts=xml.indexOf("<t",p);if(ts<0||ts>=e)break;if(!isTagNext(xml.charCodeAt(ts+2))){p=ts+2;continue;}
   let tg=xml.indexOf(">",ts);if(tg<0)break;
   if(xml.charCodeAt(tg-1)===47){p=tg+1;continue;}
   let te=xml.indexOf("</t>",tg);if(te<0||te>e)break;
   str+=xml.slice(tg+1,te);p=te+4;}
  out.push(xmlUnescape(str));}
 return out;}
function parseSheetXml(bytes,shared){
 const xml=XDEC.decode(bytes),rows=[];let pos=0;
 while(true){
  let rs=xml.indexOf("<row",pos);if(rs<0)break;
  if(!isTagNext(xml.charCodeAt(rs+4))){pos=rs+4;continue;}
  let gt=xml.indexOf(">",rs);if(gt<0)break;
  if(xml.charCodeAt(gt-1)===47){pos=gt+1;continue;}
  const innerEnd=xml.indexOf("</row",gt);if(innerEnd<0)break;
  let re=xml.indexOf(">",innerEnd);if(re<0)break;
  pos=re+1;
  const row=[];let has=false,expect=0,cp=gt+1;
  while(cp<innerEnd){
   let cs=xml.indexOf("<c",cp);if(cs<0||cs>=innerEnd)break;
   if(!isTagNext(xml.charCodeAt(cs+2))){cp=cs+2;continue;}
   let cgt=xml.indexOf(">",cs);if(cgt<0)break;
   const selfC=xml.charCodeAt(cgt-1)===47,attrEnd=selfC?cgt-1:cgt;
   let col=expect,type="",val="";
   if(attrEnd>cs+2){
    const attrS=xml.slice(cs+2,attrEnd);
    const rM=/\br="([A-Za-z]+)\d*"/.exec(attrS);if(rM)col=colIndex(rM[1]);
    const tM=/\bt="([a-zA-Z]+)"/.exec(attrS);if(tM)type=tM[1];
   }
   while(row.length<=col)row.push("");
   if(!selfC){
    if(type==="inlineStr"){
     let tp=cgt+1,iEnd=xml.indexOf("</is>",tp);if(iEnd<0||iEnd>innerEnd)iEnd=innerEnd;
     while(true){let ts=xml.indexOf("<t",tp);if(ts<0||ts>=iEnd)break;if(!isTagNext(xml.charCodeAt(ts+2))){tp=ts+2;continue;}
      let tg=xml.indexOf(">",ts);if(tg<0)break;
      if(xml.charCodeAt(tg-1)===47){tp=tg+1;continue;}
      let te=xml.indexOf("</t>",tg);if(te<0||te>iEnd)break;
      val+=xml.slice(tg+1,te);tp=te+4;}
    }else{
     const vS=xml.indexOf("<v",cgt);
     const cEnd=xml.indexOf("</c>",cgt);const lim=cEnd<0?innerEnd:cEnd;
     if(vS>=0&&vS<lim&&isTagNext(xml.charCodeAt(vS+2))){
      const vg=xml.indexOf(">",vS);
      if(vg>=0&&vg<lim&&xml.charCodeAt(vg-1)!==47){
       const vClose=xml.indexOf("</v>",vg);
       const e2=(vClose>=0&&vClose<=lim)?vClose:lim;
       if(e2>vg)val=xml.slice(vg+1,e2);
      }
     }
    }
   }
   if(val.indexOf("&")>=0)val=xmlUnescape(val);
   if(type==="s"){const n=Number(val);row[col]=(shared[n]==null?"":shared[n]);}
   else if(type==="b")row[col]=val==="1"?"TRUE":"FALSE";
   else row[col]=val;
   if(row[col]!=="")has=true;
   expect=col+1;cp=cgt+1;
  }
  if(has)rows.push(row);
 }
 return rows;
}
async function readXlsxSheets(buffer){
 if(typeof DecompressionStream==="undefined")throw new Error("Gunakan Chrome atau Edge terbaru untuk membaca XLSX offline.");
 const entries=await unzipXlsx(buffer);
 const dec=async n=>{try{return await inflateRaw(entries.get(n));}catch(e){return null;}};
 const sharedRaw=await dec("xl/sharedStrings.xml");
 const shared=sharedRaw?parseSharedStrings(sharedRaw):[];
 const wb=await dec("xl/workbook.xml");
 if(!wb)throw new Error("Struktur XLSX tidak valid.");
 const wdoc=new DOMParser().parseFromString(XDEC.decode(wb),"application/xml");
 const relMap=new Map();
 const rels=await dec("xl/_rels/workbook.xml.rels");
 if(rels){const rdoc=new DOMParser().parseFromString(XDEC.decode(rels),"application/xml");[...rdoc.getElementsByTagName("Relationship")].forEach(rel=>relMap.set(rel.getAttribute("Id"),rel.getAttribute("Target")));}
 const sheetEls=[...wdoc.getElementsByTagName("sheet")],sheets=[];
 sheetEls.forEach((se,i)=>{
  const rid=se.getAttribute("r:id")||se.getAttribute("id");let target=rid?(relMap.get(rid)||""):"";
  if(!target)target="worksheets/sheet"+(i+1)+".xml";
  target=target.replace(/^\/+/,"");
  if(!/^xl\//.test(target))target="xl/"+target;
  sheets.push({name:se.getAttribute("name")||("Sheet"+(i+1)),path:target});
 });
 if(!sheets.length)sheets.push({name:"Sheet1",path:"xl/worksheets/sheet1.xml"});
 const out=[];
 for(const sh of sheets){
  const raw=await dec(sh.path);if(!raw)continue;
  try{const rows=parseSheetXml(raw,shared);if(rows.length)out.push({name:sh.name,rows});}catch(e){}
  await new Promise(r=>setTimeout(r,0)); /* beri napas UI antar sheet besar */
 }
 if(!out.length)throw new Error("Semua worksheet kosong atau tidak terbaca.");
 return out;
}
function colIndex(letters){let n=0;for(const ch of letters)n=n*26+ch.charCodeAt(0)-64;return n-1;}

/* Core schedule processor (mendukung kolom tanggal 1-31) */
function findHeader(rows,names){const wanted=names.map(norm);for(let r=0;r<Math.min(rows.length,30);r++)for(let c=0;c<(rows[r]||[]).length;c++)if(wanted.includes(norm(rows[r][c])))return{row:r,col:c};return null;}
function dayCols(header){const o={};(header||[]).forEach((v,i)=>{const m=norm(v).match(/^(0?[1-9]|[12][0-9]|3[01])$/);if(m)o[Number(m[1])]=i;});return o;}
function planValue(v){const x=norm(v);if(x==="1")return"ALL";if(x===""||x==="T")return"TDKPB";return null;}
function processSchedule(planRows,scheduleRows){if(!planRows.length||!scheduleRows.length)throw Error("File PLAN PICK atau jadwal kosong.");const pc=findHeader(planRows,["TOKO","KODE_TOKO","KODE TOKO"]),sc=findHeader(scheduleRows,["KODE_TOKO","TOKO","KODE TOKO"]),sn=findHeader(scheduleRows,["NAMA_TOKO","NAMA TOKO","NAMA"]);if(!pc)throw Error("Kolom TOKO tidak ditemukan di PLAN PICK.");if(!sc)throw Error("Kolom KODE_TOKO tidak ditemukan di jadwal.");const pd=dayCols(planRows[pc.row]),sd=dayCols(scheduleRows[sc.row]);if(!Object.keys(pd).length||!Object.keys(sd).length)throw Error("Kolom tanggal 1–31 tidak ditemukan.");
 /* OPTIMASI file besar: kunci hari & norm() tidak dihitung berulang dalam loop */
 const sDayKeys=Object.keys(sd),pm=new Map();
 for(let r=pc.row+1;r<planRows.length;r++){const code=norm((planRows[r]||[])[pc.col]);if(code)pm.set(code,planRows[r]);}
 const result=[scheduleRows[sc.row].slice()],diff=[["KODE_TOKO","NAMA_TOKO","TANGGAL","JADWAL_AWAL","HASIL_FILTER"]],mm=new Map(),missing=new Map(),unknown=new Map();let matched=0,changed=0,unknownCount=0,comparable=0,correct=0,scheduled=0;
 for(let r=sc.row+1;r<scheduleRows.length;r++){
  const old=scheduleRows[r]||[],code=norm(old[sc.col]);if(!code)continue;
  const row=old.slice(),pr=pm.get(code),name=sn?old[sn.col]||"":old[sc.col+1]||"";
  if(!pr){if(!missing.has(code))missing.set(code,{code,name,dates:[]});for(let ki=0;ki<sDayKeys.length;ki++){const day=+sDayKeys[ki],col=sd[day],v=old[col];if(norm(v)!==""){scheduled++;missing.get(code).dates.push({day,value:v});}}result.push(row);continue;}
  matched++;
  for(let ki=0;ki<sDayKeys.length;ki++){const day=+sDayKeys[ki],scol=sd[day],pcol=pd[day];if(pcol===undefined)continue;const before=old[scol],next=planValue(pr[pcol]),nb=norm(before);if(nb!=="")scheduled++;if(next===null){unknownCount++;let u=unknown.get(code);if(!u){u={code,name,dates:[]};unknown.set(code,u);}u.dates.push({day,value:pr[pcol]});continue;}comparable++;const nn=norm(next);if(nb===nn)correct++;row[scol]=next;if(nb!==nn){changed++;diff.push([code,name,day,before,next]);let m2=mm.get(code);if(!m2){m2={code,name,dates:[]};mm.set(code,m2);}m2.dates.push({day,old:before,updated:next});}}
  result.push(row);}
 const mismatch=[...mm.values()].map(x=>({...x,count:x.dates.length,days:x.dates.map(d=>d.day).join(", ")}));return{result,diff,mismatch,missing:[...missing.values()],unknown:[...unknown.values()],stats:{matched,changed,missing:missing.size,unknown:unknownCount,comparable,correct,scheduled,fit:comparable?Math.round(Math.max(0,(comparable-changed))/comparable*100):0,filtered:comparable?Math.round(Math.max(0,(comparable-changed))/comparable*100):0,mismatchCells:changed}};}
async function processScheduleFiles(){
 sharedSyncWarning="";folderWriteWarning="";
 const pf=$("planFile").files[0],sf=$("scheduleFile").files[0];if(!pf||!sf)return;
 $("processScheduleBtn").disabled=true;
 try{
  if(folderAvailable())await ensureFolderPermission(true);
  setStatus("scheduleStatus","Membaca file...",10);
  const [pb,sb]=await Promise.all([readFileAll(pf),readFileAll(sf)]);
  setStatus("scheduleStatus","Menganalisis jadwal...",35);
  await new Promise(r=>setTimeout(r,20));
  const pk=pickSheet(pb,planSheetOK),sk=pickSheet(sb,schedSheetOK);
  if(!pk.matched||!sk.matched)throw Error("Kolom wajib tidak ditemukan. Worksheet diperiksa — PLAN PICK ["+sheetNames(pb)+"] harus berisi kolom TOKO + kolom tanggal 1\u201331; jadwal ["+sheetNames(sb)+"] harus berisi kolom KODE_TOKO + kolom tanggal 1\u201331.");
  const p=pk.rows,s=sk.rows;
  setStatus("scheduleStatus","Menghitung kecocokan PLAN vs jadwal (PLAN "+fmt(p.length)+" baris × jadwal "+fmt(s.length)+" baris)...",35);
  const out=processSchedule(p,s);
  setStatus("scheduleStatus","Proses berhasil. Menyimpan file sumber...",60);
  if(folderAvailable()){await Promise.all([saveUploadedFile(pf,"JADWAL"),saveUploadedFile(sf,"JADWAL")]);}
  setStatus("scheduleStatus","Menyimpan hasil ke riwayat...",85);
  const date=$("scheduleHistDate").value||getProcessDateFolder();
  const payload={plan:p,source:s,result:out.result,diff:out.diff,mismatch:out.mismatch,missing:out.missing,unknown:out.unknown,stats:out.stats,updated:new Date().toISOString()};
  const folderOk=await saveDatedResult("schedule",date,payload);
  shownDate.schedule=date;
  scheduleState={...out,plan:p,source:s};
  showSchedule(out);
  updateStorageStatus("");
  refreshHistoryUI();
  setStatus("scheduleStatus","✓ Proses berhasil. Hasil masuk riwayat JADWAL "+date+(folderOk?" — tersimpan di folder (Hasil_Proses\\JADWAL\\"+date+".json) dan browser.":(isFallbackFolder()?folderModeNote():" — tersimpan di browser saja (folder data belum aktif)."))+(folderAvailable()&&!isFallbackFolder()?" File sumber diarsipkan ke Data_Diproses\\JADWAL\\.":"")+syncNote(),100);
 }catch(e){setStatus("scheduleStatus","Proses gagal atau penyimpanan belum lengkap: "+(e.message||e));updateStorageStatus("");}
 finally{$("processScheduleBtn").disabled=false;}
}
function showSchedule(out){const s=out.stats;$("sMatched").textContent=fmt(s.matched);$("sChanged").textContent=fmt(s.changed);$("sMissing").textContent=fmt(s.missing);$("sUnknown").textContent=fmt(s.unknown);$("sFit").textContent=s.fit+"%";$("sFitBar").style.width=Math.max(0,Math.min(100,s.fit))+"%";$("sFitDesc").textContent=fmt(s.comparable)+" data dibandingkan − "+fmt(s.mismatchCells)+" data selisih = "+fmt(Math.max(0,s.comparable-s.mismatchCells))+" data cocok.";$("sUpdated").textContent="Diproses: "+new Date().toLocaleString("id-ID");$("scheduleResults").classList.remove("hidden");$("scheduleXlsxBtn").disabled=false;updateCsvButtons();renderMismatch();renderDetails();renderMissing();renderUnknown();}
/* Render tabel BATCH + BATAS TAMPILAN (file besar): membangun satu string HTML lalu satu kali
   innerHTML — jauh lebih cepat daripada appendChild per sel — dan menampilkan maksimal 2.000 baris
   agar halaman tidak macet. Ekspor CSV/Excel tetap memuat SEMUA baris. */
function escH(v){return String(v==null?"":v).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");}
function fillTable(id,list,cap,emptyMsg){const n=Math.min(list.length,cap);let html="";for(let i=0;i<n;i++){html+="<tr><td>"+list[i].map(escH).join("</td><td>")+"</td></tr>";}$(id).innerHTML=html||('<tr><td colspan="9">'+escH(emptyMsg||"Tidak ada data.")+"</td></tr>");}
function addRow(id,values){const tr=document.createElement("tr");values.forEach(v=>{const td=document.createElement("td");td.textContent=v==null?"":String(v);tr.appendChild(td)});$(id).appendChild(tr);}
const VIEW_CAP=2000;
function renderMismatch(){const q=$("searchMismatch").value.toLowerCase(),a=scheduleState.mismatch.filter(x=>(x.code+" "+x.name).toLowerCase().includes(q));fillTable("mismatchBody",a.map(x=>[x.code,x.name,x.count,x.days]),VIEW_CAP,"Tidak ada toko yang sesuai pencarian.");}
function renderDetails(){const q=$("searchDetail").value.toLowerCase(),f=[];for(const s of scheduleState.mismatch){for(const d of s.dates){const rowArr=[s.code,s.name,d.day,d.old===""?"(kosong)":d.old,d.updated];if(!q||rowArr.join(" ").toLowerCase().includes(q))f.push(rowArr);}}fillTable("detailBody",f,VIEW_CAP,"Tidak ada perbedaan.");}
function renderMissing(){fillTable("missingBody",scheduleState.missing.map(x=>[x.code,x.name,x.dates.length+" tanggal"]),VIEW_CAP,"Semua toko ditemukan.");}
function renderUnknown(){const a=[];for(const s of scheduleState.unknown){for(const d of s.dates)a.push([s.code,s.name,d.day,d.value]);}fillTable("unknownBody",a,VIEW_CAP,"Semua nilai PLAN dikenali.");}
function csvEscape(v){let s=String(v==null?"":v);return/[",\r\n;]/.test(s)?'"'+s.replace(/"/g,'""')+'"':s;}
function downloadBlob(blob,name){const url=URL.createObjectURL(blob),a=document.createElement("a");a.href=url;a.download=name;document.body.appendChild(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(url),1500);}
function exportCSVMatrix(rows,name){const csv="\uFEFF"+rows.map(r=>r.map(csvEscape).join(";")).join("\r\n");downloadBlob(new Blob([csv],{type:"text/csv;charset=utf-8"}),name);}
/* ===== DOWNLOAD CSV = DATA UPLOAD (apa adanya) · DOWNLOAD EXCEL = HASIL PROSES =====
   Permintaan pengguna: tombol CSV harus memberikan data yang diupload, bukan hasil olahan.
   Data sumber diambil dari state (ikut tersimpan di riwayat), jadi tetap bisa diunduh
   lagi setelah halaman dibuka ulang atau lewat MUAT TANGGAL INI. */
function updateCsvButtons(){
 $("planCsvBtn").disabled=!(scheduleState.plan&&scheduleState.plan.length);
 $("scheduleCsvBtn").disabled=!(scheduleState.source&&scheduleState.source.length);
 $("pbroCsvBtn").disabled=!(pbroState.raw&&pbroState.raw.length);
 $("pbroFtCsvBtn").disabled=!(((pbroState.ftpromosi||{}).summary||[]).length);
 $("canvasCsvBtn").disabled=!(monitoringState.raw1&&monitoringState.raw1.length);
 $("pembandingCsvBtn").disabled=!(monitoringState.raw2&&monitoringState.raw2.length);
}
function histTag(modul){return shownDate[modul]||getProcessDateFolder();}
function exportUploadCSV(modul,rows,label){
 if(!rows||!rows.length){alert("Data upload untuk CSV ini belum ada di memori/riwayat. PROSES ulang filenya atau klik MUAT TANGGAL INI, lalu unduh lagi.");return;}
 exportCSVMatrix(rows,label+"_"+histTag(modul)+".csv");
}
function exportPlanUploadCSV(){exportUploadCSV("schedule",scheduleState.plan,"UPLOAD_PLAN_PICK");}
function exportScheduleUploadCSV(){exportUploadCSV("schedule",scheduleState.source,"UPLOAD_JADWAL");}
function exportPbroUploadCSV(){exportUploadCSV("pbro",pbroState.raw,"UPLOAD_PBRO");}
function exportCanvasUploadCSV(){exportUploadCSV("monitoring",monitoringState.raw1,"UPLOAD_CANVAS");}
function exportPembandingUploadCSV(){exportUploadCSV("monitoring",monitoringState.raw2,"UPLOAD_PEMBANDING");}

/* Minimal XLSX writer (OOXML, ZIP store/no compression) — multi-sheet */
const enc=new TextEncoder();function xmlEsc(v){return String(v==null?"":v).replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;").replace(/'/g,"&apos;");}
function colName(n){let s="";while(n){let r=(n-1)%26;s=String.fromCharCode(65+r)+s;n=Math.floor((n-1)/26);}return s;}
/* crc32 berbasis tabel lookup — ekspor Excel file besar jauh lebih cepat daripada loop bit per byte */
const CRC_T=(()=>{const t=new Uint32Array(256);for(let n2=0;n2<256;n2++){let c=n2;for(let k=0;k<8;k++)c=(c&1)?0xEDB88320^(c>>>1):c>>>1;t[n2]=c;}return t;})();
function crc32(bytes){let c=-1;for(let i=0;i<bytes.length;i++)c=CRC_T[(c^bytes[i])&255]^(c>>>8);return(c^-1)>>>0;}
function u16(n){return[n&255,(n>>>8)&255]}function u32(n){return[n&255,(n>>>8)&255,(n>>>16)&255,(n>>>24)&255]}
function makeZip(files){let locals=[],centrals=[],offset=0;for(const [name,content] of Object.entries(files)){const nb=enc.encode(name),data=typeof content==="string"?enc.encode(content):content,crc=crc32(data),local=new Uint8Array([...u32(0x04034b50),...u16(20),...u16(0),...u16(0),...u16(0),...u16(0),...u32(crc),...u32(data.length),...u32(data.length),...u16(nb.length),...u16(0),...nb,...data]);locals.push(local);const central=new Uint8Array([...u32(0x02014b50),...u16(20),...u16(20),...u16(0),...u16(0),...u16(0),...u16(0),...u32(crc),...u32(data.length),...u32(data.length),...u16(nb.length),...u16(0),...u16(0),...u16(0),...u16(0),...u32(0),...u32(offset),...nb]);centrals.push(central);offset+=local.length;}const fileCount=Object.keys(files).length,centralSize=centrals.reduce((a,b)=>a+b.length,0),end=new Uint8Array([...u32(0x06054b50),...u16(0),...u16(0),...u16(fileCount),...u16(fileCount),...u32(centralSize),...u32(offset),...u16(0)]);return new Blob([...locals,...centrals,end],{type:"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"});}
function matrixToSheetXML(rows){let body="";rows.forEach((r,ri)=>{let cells="";r.forEach((v,ci)=>{if(v===null||v===undefined||v==="")return;const ref=colName(ci+1)+(ri+1);if(typeof v==="number"&&Number.isFinite(v))cells+=`<c r="${ref}"><v>${v}</v></c>`;else cells+=`<c r="${ref}" t="inlineStr"><is><t xml:space="preserve">${xmlEsc(v)}</t></is></c>`;});body+=`<row r="${ri+1}">${cells}</row>`;});return`<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>${body}</sheetData></worksheet>`;}
/* exportXLSX: menerima beberapa sheet sekaligus — dan memperbaiki bug .then() pada Blob */
function exportXLSX(name,sheets){
 const safe=s=>String(s||"Sheet").replace(/[\\\/\?\*\[\]:]/g,"_").slice(0,31);
 const ct='<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'+sheets.map((s,i)=>'<Override PartName="/xl/worksheets/sheet'+(i+1)+'.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>').join("")+'</Types>';
 const wb='<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>'+sheets.map((s,i)=>'<sheet name="'+xmlEsc(safe(s.name))+'" sheetId="'+(i+1)+'" r:id="rId'+(i+1)+'"/>').join("")+"</sheets></workbook>";
 const wbr='<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'+sheets.map((s,i)=>'<Relationship Id="rId'+(i+1)+'" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet'+(i+1)+'.xml"/>').join("")+"</Relationships>";
 const files={"[Content_Types].xml":ct,"_rels/.rels":'<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',"xl/workbook.xml":wb,"xl/_rels/workbook.xml.rels":wbr};
 sheets.forEach((s,i)=>{files["xl/worksheets/sheet"+(i+1)+".xml"]=matrixToSheetXML(s.rows);});
 downloadBlob(makeZip(files),name);
}
function exportScheduleXLSX(){if(scheduleState.result.length)exportXLSX("JADWAL_HASIL_FILTER.xlsx",[{name:"HASIL_FILTER",rows:scheduleState.result}]);}

/* ===== PBRO: Hasil 1 (PBRO, hasil awal dipertahankan) + Hasil 2 (FT PROMOSI) ===== */
function parseQty(v){if(typeof v==="number")return Number.isFinite(v)?v:0;let s=String(v==null?"":v).trim().replace(/\s/g,"").replace(/[^\d,.-]/g,"");if(!s||["-",".",","].includes(s))return 0;const dot=s.includes("."),comma=s.includes(",");if(dot&&comma){s=s.lastIndexOf(",")>s.lastIndexOf(".")?s.replace(/\./g,"").replace(",","."):s.replace(/,/g,"");}else if(comma){const p=s.split(",");s=p.length===2&&p[1].length<=2?p[0].replace(/\./g,"")+"."+p[1]:s.replace(/,/g,"");}else if(dot){const p=s.split(".");if(p.length>2||(p.length===2&&p[1].length===3))s=s.replace(/\./g,"");}const n=Number(s);return Number.isFinite(n)?n:0;}
function findFtColumn(rows){for(let r=0;r<Math.min(rows.length,30);r++){const h=(rows[r]||[]).map(cleanHeader);for(let c=0;c<h.length;c++){const x=h[c];if(x==="FTPROMOSI"||x==="FTPROMO"||x==="PROMOSI")return{row:r,col:c};}}return null;}
/* parseFt: parser khusus kolom FT PROMOSI. Berbeda dari parseQty (QTY boleh memakai
   titik ribuan, mis. "1.000" = seribu), pada kolom FT nilai desimal memakai titik/koma
   sebagai DESIMAL (contoh nyata: 0.638, 2.678, 3.27472 — bukan ribuan!). Aturan:
   - titik & koma bersamaan -> yang terakhir adalah desimal, yang lain ribuan (1.234,56 / 1,234.56)
   - beberapa titik/koma -> ribuan, dibuang (1.234.567)
   - satu titik ATAU satu koma -> DESIMAL (0.638 -> 0,638; 3,27472 -> 3,27472; 18.0 -> 18) */
function parseFt(v){if(typeof v==="number")return Number.isFinite(v)?v:0;let s=String(v==null?"":v).trim().replace(/\s/g,"").replace(/[^\d,.-]/g,"");if(!s||["-",".",","].includes(s))return 0;const dot=s.includes("."),comma=s.includes(",");if(dot&&comma){s=s.lastIndexOf(",")>s.lastIndexOf(".")?s.replace(/\./g,"").replace(",","."):s.replace(/,/g,"");}else if(dot){const p=s.split(".");if(p.length>2)s=s.replace(/\./g,"");}else if(comma){const p=s.split(",");if(p.length>2)s=s.replace(/,/g,"");else s=p[0]+"."+p[1];}const n=Number(s);return Number.isFinite(n)?n:0;}
/* processPbro menghitung:
   1) Hasil 1  = rekap QTY per TOKO (hasil awal, tetap dipertahankan, keterangan PBRO)
   2) Hasil 2  = FT PROMOSI (aturan pivot PLU/PRDCD):
                 a. Isi file di-PIVOT dahulu per PLU/PRDCD dengan nilai FT PROMOSI
                    di-JUMLAHKAN (SUM) — PLU/PRDCD yang sama di beberapa baris digabung;
                    baris GRAND TOTAL / SUBTOTAL / TOTAL pada file tidak diikutkan.
                 b. PLU/PRDCD yang tidak punya FT PROMOSI / jumlah FT=0 DIHAPUS dari
                    tabel detail dan tidak masuk perhitungan ITEM.
                 c. AVERAGE (untuk QTY) dihitung dari kolom FT PROMOSI hasil pivot
                    SETELAH PLU/PRDCD dengan FT=0 dihapus: semua angka yang tersisa
                    dirata-rata (TOTAL FT ÷ JUMLAH PLU TERSISA); baris GRAND TOTAL
                    tidak pernah ikut dihitung.
                 d. QTY  = AVERAGE tersebut, diambil bagian depannya saja (desimal dibuang).
                    ITEM = COUNT FT PROMOSI (jumlah PLU/PRDCD dengan FT≠0 pada pivot). */
function processPbro(rows){
 if(!rows.length)throw Error("File PBRO kosong.");
 const th=findHeader(rows,["TOKO","KODE_TOKO","KODE TOKO"]),ph=findHeader(rows,["PRDCD","KODE_PRDCD","KODE PRODUK","PLU","KODE PLU"]),qh=findHeader(rows,["QTY","QUANTITY","JUMLAH"]);
 if(!th)throw Error("Kolom TOKO tidak ditemukan.");
 if(!ph)throw Error("Kolom PRDCD/PLU tidak ditemukan.");
 if(!qh)throw Error("Kolom QTY tidak ditemukan.");
 const ftH=findFtColumn(rows);
 const start=Math.max(th.row,ph.row,qh.row),map=new Map(),prd=new Set(),ftMap=new Map();
 let total=0,count=0,invalid=0,ftRows0=0;
 for(let i=start+1;i<rows.length;i++){
  const r=rows[i]||[],t=String(r[th.col]==null?"":r[th.col]).trim(),p=String(r[ph.col]==null?"":r[ph.col]).trim(),raw=r[qh.col],rawText=String(raw==null?"":raw).trim();
  if(!t&&!p&&!rawText)continue;
  const q=parseQty(raw);
  if(ftH&&p){
   /* PIVOT Hasil 2: kelompokkan per PLU/PRDCD, nilai FT PROMOSI dijumlahkan (SUM).
      Baris GRAND TOTAL / SUBTOTAL / TOTAL tidak diikutkan agar tidak masuk average. */
   const ps=p.replace(/\s+/g,""),pU=ps.toUpperCase();
   if(!/^(GRAND|SUB)?TOTAL$/.test(pU)){
    const ft=parseFt(r[ftH.col]);
    if(ft===0)ftRows0++;
    const k=/^\d+$/.test(ps)?String(Number(ps)):pU;
    if(!ftMap.has(k))ftMap.set(k,{plu:p,ftSum:0});
    ftMap.get(k).ftSum+=ft;
   }
  }
  if(!t)continue;
  if(rawText!==""&&q===0)invalid++;
  total+=q;count++;
  if(p)prd.add(p);
  const key=norm(t);
  if(!map.has(key))map.set(key,{toko:t,totalQty:0,rows:0,products:new Set()});
  const x=map.get(key);x.totalQty+=q;x.rows++;if(p)x.products.add(p);
 }
 const summary=[...map.values()].map(x=>({toko:x.toko,totalQty:x.totalQty,rows:x.rows,uniquePrdcd:x.products.size})).sort((a,b)=>b.totalQty-a.totalQty||a.toko.localeCompare(b.toko));
 /* Hasil 2: PLU dengan jumlah FT=0 dihapus, lalu AVERAGE (untuk QTY) dihitung dari kolom
    FT PROMOSI hasil pivot yang tersisa (TOTAL FT ÷ JUMLAH PLU TERSISA) — tanpa baris GRAND TOTAL.
    ITEM = COUNT PLU/PRDCD tersisa. */
 const ftAll=[...ftMap.values()],ftAllN=ftAll.length,ftAllSum=ftAll.reduce((a,x)=>a+x.ftSum,0);
 const ftSummary=ftAll.filter(x=>x.ftSum!==0).map(x=>({plu:x.plu,ft:x.ftSum})).sort((a,b)=>b.ft-a.ft||String(a.plu).localeCompare(String(b.plu)));
 const ftQty=ftSummary.length,ftTotal=ftSummary.reduce((a,x)=>a+x.ft,0),ftAvg=ftQty?ftTotal/ftQty:0;
 const ftStats={pluTotal:ftAllN,allFt:ftAllSum,count:ftQty,totalFt:ftTotal,averageFt:ftAvg,qty:Math.trunc(ftAvg),item:ftQty,removedPlu:ftAllN-ftQty,removedRows:ftRows0,mode:"ftpivot4"};
 return{summary,stats:{totalQty:total,storeCount:map.size,averageQty:map.size?total/map.size:0,totalRows:count,uniquePrdcd:prd.size,invalidQtyRows:invalid},ftpromosi:{available:!!ftH,summary:ftSummary,stats:ftStats}};
}
function pbroMatrix(){return [["TOKO","TOTAL_QTY","JUMLAH_BARIS","PRDCD_UNIK"],...pbroState.summary.map(x=>[x.toko,x.totalQty,x.rows,x.uniquePrdcd])];}
function ftMatrix(){
 const f=pbroState.ftpromosi||{summary:[],stats:null};
 const st=f.stats||{pluTotal:0,count:0,qty:0,totalFt:0,averageFt:0,item:0,removedPlu:0,allFt:0};
 const rows=[["HASIL 2 - FT PROMOSI (PIVOT PLU/PRDCD, FT PROMOSI DIJUMLAHKAN; PLU FT=0 DIHAPUS)"],
  ["QTY (AVERAGE FT PROMOSI, DEPAN SAJA)",st.qty],
  ["ITEM (COUNT FT PROMOSI)",st.item],
  ["RATA-RATA FT PROMOSI (SETELAH FT=0 DIHAPUS, TANPA GRAND TOTAL)",Number(st.averageFt.toFixed(2))],
  ["TOTAL FT PROMOSI (PEMBILANG AVERAGE)",st.totalFt],
  ["JUMLAH PLU/PRDCD FT SELAIN 0 (PENYEBUT AVERAGE / ITEM)",st.item],
  ["PLU/PRDCD PIVOT SEBELUM HAPUS",st.pluTotal],
  ["PLU/PRDCD FT=0 DIHAPUS",st.removedPlu],
  [],
  ["PLU/PRDCD","FT PROMOSI (SUM)"]];
 f.summary.forEach(x=>rows.push([x.plu,x.ft]));
 if(f.summary.length)rows.push(["TOTAL FT PROMOSI",st.totalFt]);
 return rows;
}
function exportFtCSV(){if(((pbroState.ftpromosi||{}).summary||[]).length)exportCSVMatrix(ftMatrix(),"PBRO_FT_PROMOSI.csv");}
function exportPbroXLSX(){
 const sheets=[];
 if(pbroState.summary.length)sheets.push({name:"PBRO",rows:pbroMatrix()});
 if(((pbroState.ftpromosi||{}).summary||[]).length)sheets.push({name:"FT_PROMOSI",rows:ftMatrix()});
 if(sheets.length)exportXLSX("PBRO_HASIL.xlsx",sheets);
}
async function processPbroFile(){
 sharedSyncWarning="";folderWriteWarning="";
 const f=$("pbroFile").files[0];if(!f)return;
 $("processPbroBtn").disabled=true;
 try{
  if(folderAvailable())await ensureFolderPermission(true);
  setStatus("pbroStatus","Membaca file PBRO...",10);
  const book=await readFileAll(f);
  const pk=pickSheet(book,pbroSheetOK);
  if(!pk.matched)throw Error("Worksheet berisi kolom TOKO, PRDCD/PLU, dan QTY tidak ditemukan. Worksheet diperiksa: "+sheetNames(book)+".");
  const rows=pk.rows;
  setStatus("pbroStatus","Menghitung Hasil 1 (PBRO) dan Hasil 2 (FT PROMOSI) dari "+fmt(rows.length)+" baris...",40);
  await new Promise(r=>setTimeout(r,20));
  const out=processPbro(rows);
  setStatus("pbroStatus","Proses berhasil. Menyimpan file PBRO...",60);
  if(folderAvailable()){await saveUploadedFile(f,"PBRO");}
  setStatus("pbroStatus","Menyimpan hasil ke riwayat...",85);
  const date=$("pbroHistDate").value||getProcessDateFolder();
  const payload={raw:rows,summary:out.summary,stats:out.stats,ftpromosi:out.ftpromosi,updated:new Date().toISOString()};
  const folderOk=await saveDatedResult("pbro",date,payload);
  shownDate.pbro=date;
  pbroState={raw:rows,summary:out.summary,stats:out.stats,ftpromosi:out.ftpromosi};
  showPbro(out);
  updateStorageStatus("");
  refreshHistoryUI();
  setStatus("pbroStatus","✓ PBRO berhasil diproses. Hasil masuk riwayat PBRO "+date+(folderOk?" — tersimpan di folder (Hasil_Proses\\PBRO\\"+date+".json) dan browser.":(isFallbackFolder()?folderModeNote():" — tersimpan di browser saja (folder data belum aktif)."))+" FT PROMOSI: QTY "+fmt(out.ftpromosi.stats.qty)+" (average "+fmt(out.ftpromosi.stats.averageFt)+"), ITEM "+fmt(out.ftpromosi.stats.item)+" PLU/PRDCD.",100);
 }catch(e){setStatus("pbroStatus","Proses gagal atau penyimpanan belum lengkap: "+(e.message||e));updateStorageStatus("");}
 finally{$("processPbroBtn").disabled=false;}
}
function showPbro(out){
 const s=out.stats;
 $("pTotalQty").textContent=fmt(s.totalQty);$("pStoreCount").textContent=fmt(s.storeCount);$("pAverage").textContent=fmt(s.averageQty);$("pRows").textContent=fmt(s.totalRows);
 $("pPrdcd").textContent="PRDCD unik: "+fmt(s.uniquePrdcd);$("pInvalid").textContent="QTY tidak valid: "+fmt(s.invalidQtyRows);
 $("pUpdated").textContent="Diproses: "+new Date().toLocaleString("id-ID");
 const f=out.ftpromosi||{available:false,summary:[],stats:null};
 $("pbroResults").classList.remove("hidden");
 $("pbroXlsxBtn").disabled=!(pbroState.summary.length||(f.summary||[]).length);
 updateCsvButtons();
 renderFtStats(f);
 renderSearchTable();
}
function renderFtStats(f){
 const st=f.stats||{pluTotal:0,count:0,qty:0,totalFt:0,averageFt:0,item:0,removedPlu:0,allFt:0};
 $("ftQty").textContent=fmt(st.qty);$("ftItem").textContent=fmt(st.item);$("ftTotalFt").textContent=fmt(st.totalFt);$("ftRemoved").textContent=fmt(st.removedPlu);
 const note=$("ftNote");
 if(f.legacy){note.textContent="Hasil 2 (FT PROMOSI) tersimpan dengan format lama — PROSES ulang file PBRO untuk menghitung ulang dengan aturan pivot PLU/PRDCD.";note.classList.remove("hidden");}
 else if(!f.available){note.textContent="Kolom FT_PROMOSI tidak ditemukan pada file — Hasil 2 (FT PROMOSI) tidak dibuat. Pastikan file memiliki kolom FT_PROMOSI.";note.classList.remove("hidden");}
 else if(!st.qty){note.textContent="Tidak ada PLU/PRDCD dengan FT PROMOSI selain 0 — seluruh PLU/PRDCD tanpa FT PROMOSI sudah dihapus.";note.classList.remove("hidden");}
 else{note.textContent="";note.classList.add("hidden");}
}
let searchTableMode="pbro";
function switchSearchTable(m){searchTableMode=m;$("tabSearchPbro").classList.toggle("active",m==="pbro");$("tabSearchFt").classList.toggle("active",m==="ft");$("searchUnified").value="";$("searchUnified").placeholder=m==="pbro"?"Cari toko...":"Cari PLU/PRDCD...";$("searchUnifiedHead").innerHTML=m==="pbro"?"<tr><th>No.</th><th>Toko</th><th>Total QTY</th><th>Jumlah Baris</th><th>PRDCD Unik</th></tr>":"<tr><th>No.</th><th>PLU/PRDCD</th><th>FT PROMOSI (SUM)</th></tr>";renderSearchTable();}
function renderSearchTable(){
 if(searchTableMode==="ft"){const f=pbroState.ftpromosi||{summary:[],stats:null},st=f.stats||{totalFt:0},q=norm($("searchUnified").value),a=(f.summary||[]).filter(x=>norm(x.plu).includes(q));fillTable("searchUnifiedBody",a.map((x,i)=>[i+1,x.plu,fmt(x.ft)]),VIEW_CAP,"Tidak ada PLU/PRDCD yang cocok.");if(a.length){const tr=document.createElement("tr");tr.innerHTML='<td></td><td style="font-weight:bold;color:var(--cyan)">TOTAL FT PROMOSI (SEMUA PLU/PRDCD)</td><td style="font-weight:bold">'+escH(fmt(st.totalFt))+"</td>";$("searchUnifiedBody").appendChild(tr);}}
 else{const q=$("searchUnified").value.toLowerCase(),a=pbroState.summary.filter(x=>x.toko.toLowerCase().includes(q));fillTable("searchUnifiedBody",a.map((x,i)=>[i+1,x.toko,fmt(x.totalQty),fmt(x.rows),fmt(x.uniquePrdcd)]),VIEW_CAP,"Data tidak ditemukan.");}
}

/* Monitoring kecocokan data */
function cleanHeader(v){return norm(v).replace(/[^A-Z0-9]/g,"");}
function monitoringRows(rows,source){
 if(!rows||!rows.length)throw Error("File "+source+" kosong.");
 const aliases=ALIASES_MON;
 let headerRow=-1,map={};
 for(let r=0;r<Math.min(rows.length,30);r++){
  const h=(rows[r]||[]).map(cleanHeader),candidate={};
  for(const [k,names] of Object.entries(aliases))candidate[k]=h.findIndex(x=>names.includes(x));
  if(["nopick","prdcd","toko","qty","ctn"].every(k=>candidate[k]>=0)){headerRow=r;map=candidate;break;}
 }
 if(headerRow<0)throw Error("Kolom wajib tidak ditemukan pada file "+source+". Wajib: NOPICK, PRDCD/PLU, TOKO, QTY, CTN.");
 const out=[];
 for(let i=headerRow+1;i<rows.length;i++){
  const row=rows[i]||[],get=k=>String(row[map[k]]==null?"":row[map[k]]).trim();
  const nopick=norm(get("nopick")),prdcd=norm(get("prdcd")),toko=norm(get("toko"));
  if(!nopick&&!prdcd&&!toko)continue;
  if(!nopick||!prdcd||!toko)continue;
  out.push({nopick,prdcd,toko,qty:parseQty(get("qty")),ctn:parseQty(get("ctn"))});
 }
 return out;
}
function aggregateMonitoring(rows){
 const map=new Map();
 rows.forEach(r=>{const k=[r.nopick,r.prdcd,r.toko].join("|");if(!map.has(k))map.set(k,{...r,qty:0,ctn:0});const x=map.get(k);x.qty+=r.qty;x.ctn+=r.ctn;});
 return map;
}
async function processMonitoringFiles(){
 sharedSyncWarning="";folderWriteWarning="";
 const f1=$("monitorCsvFile").files[0],f2=$("monitorXlsxFile").files[0];if(!f1||!f2)return;
 const btn=$("processMonitoringBtn");btn.disabled=true;
 try{
  if(folderAvailable())await ensureFolderPermission(true);
  $("monitorStatus").textContent="Membaca dan mencocokkan data...";
  const b1=await readFileAll(f1),b2=await readFileAll(f2);
  const k1=pickSheet(b1,monitorSheetOK),k2=pickSheet(b2,monitorSheetOK);
  if(!k1.matched||!k2.matched)throw Error("Kolom wajib (NOPICK, PRDCD/PLU, TOKO, QTY, CTN) tidak ditemukan. Worksheet diperiksa \u2014 Canvas ["+sheetNames(b1)+"] dan Pembanding ["+sheetNames(b2)+"].");
  const raw1=k1.rows,raw2=k2.rows;
  $("monitorStatus").textContent="Mencocokkan Canvas ("+fmt(raw1.length)+" baris) dengan Pembanding ("+fmt(raw2.length)+" baris)...";
  await new Promise(r=>setTimeout(r,20));
  const a=aggregateMonitoring(monitoringRows(raw1,"Canvas")),b=aggregateMonitoring(monitoringRows(raw2,"Pembanding"));
  const keys=new Set([...a.keys(),...b.keys()]),result=[];
  keys.forEach(k=>{
   const x=a.get(k),y=b.get(k),z=x||y;let status;
   if(!x)status="TIDAK ADA DI CANVAS";else if(!y)status="TIDAK ADA DI PEMBANDING";
   else if(x.qty!==y.qty||x.ctn!==y.ctn)status="BERBEDA";else status="COCOK";
   result.push({nopick:z.nopick,prdcd:z.prdcd,toko:z.toko,qtyCanvas:x?x.qty:null,qtyPembanding:y?y.qty:null,ctnCanvas:x?x.ctn:null,ctnPembanding:y?y.ctn:null,status});
  });
  result.sort((x,y)=>x.nopick.localeCompare(y.nopick)||x.toko.localeCompare(y.toko)||x.prdcd.localeCompare(y.prdcd));
  let mMatch=0,mDiff=0,mMiss=0;for(const x of result){if(x.status==="COCOK")mMatch++;else if(x.status==="BERBEDA")mDiff++;else mMiss++;}
  monitoringState={rows:result,stats:{total:result.length,match:mMatch,different:mDiff,missing:mMiss,updated:new Date().toLocaleString("id-ID")},raw1:raw1,raw2:raw2};
  $("monitorStatus").textContent="Menyimpan hasil ke riwayat...";
  const date=$("monitorHistDate").value||getProcessDateFolder();
  const folderOk=await saveDatedResult("monitoring",date,{rows:monitoringState.rows,stats:monitoringState.stats,raw1:monitoringState.raw1,raw2:monitoringState.raw2,updated:new Date().toISOString()});
  shownDate.monitoring=date;
  if(folderAvailable()){await saveUploadedFile(f1,"MONITORING");await saveUploadedFile(f2,"MONITORING");}
  showMonitoring();updateStorageStatus("");
  refreshHistoryUI();
  $("monitorStatus").textContent="Monitoring berhasil diproses. "+fmt(result.length)+" kombinasi data diperiksa. Hasil masuk riwayat MONITORING tanggal "+date+(folderOk?" — tersimpan di folder (Hasil_Proses\\MONITORING\\"+date+".json) dan browser.":(isFallbackFolder()?folderModeNote():" — tersimpan di browser saja (folder data belum aktif)."))+syncNote();
 }catch(e){$("monitorStatus").textContent="Gagal memproses: "+e.message;updateStorageStatus("");}
 finally{btn.disabled=false;}
}
function showMonitoring(){
 const s=monitoringState.stats||{};$("monitorResults").classList.remove("hidden");
 $("mTotal").textContent=fmt(s.total);$("mMatch").textContent=fmt(s.match);$("mDifferent").textContent=fmt(s.different);$("mMissing").textContent=fmt(s.missing);$("mUpdated").textContent="Diproses: "+(s.updated||"-");
 ["mFilterNopick","mFilterPrdcd","mFilterToko","mFilterAll"].forEach(id=>$(id).value="");$("mFilterStatus").value="";
 $("monitorXlsxExportBtn").disabled=!monitoringState.rows.length;updateCsvButtons();renderMonitoring();
}
function renderMonitoring(){
 const n=norm($("mFilterNopick").value),p=norm($("mFilterPrdcd").value),t=norm($("mFilterToko").value),q=norm($("mFilterAll").value),st=$("mFilterStatus").value;
 const a=monitoringState.rows.filter(r=>(!n||r.nopick.includes(n))&&(!p||r.prdcd.includes(p))&&(!t||r.toko.includes(t))&&(!st||r.status===st)&&(!q||Object.values(r).join(" ").toUpperCase().includes(q)));
 fillTable("monitorBody",a.slice(0,VIEW_CAP).map(r=>[r.nopick,r.prdcd,r.toko,r.qtyCanvas==null?"-":fmt(r.qtyCanvas),r.qtyPembanding==null?"-":fmt(r.qtyPembanding),r.ctnCanvas==null?"-":fmt(r.ctnCanvas),r.ctnPembanding==null?"-":fmt(r.ctnPembanding),r.status]),VIEW_CAP,"Tidak ada hasil yang cocok.");
}
function monitoringMatrix(){return [["NOPICK","PRDCD","TOKO","QTY CANVAS","QTY PEMBANDING","CTN CANVAS","CTN PEMBANDING","STATUS"],...monitoringState.rows.map(r=>[r.nopick,r.prdcd,r.toko,(r.qtyCanvas==null?"":r.qtyCanvas),(r.qtyPembanding==null?"":r.qtyPembanding),(r.ctnCanvas==null?"":r.ctnCanvas),(r.ctnPembanding==null?"":r.ctnPembanding),r.status])];}
function exportMonitoringXLSX(){if(monitoringState.rows.length)exportXLSX("MONITORING_NPB_NYELL.xlsx",[{name:"Monitoring",rows:monitoringMatrix()}]);}

/* Diagnosis lengkap folder: izin, tulis, baca, hapus, struktur subfolder, daftar riwayat */
async function testDataFolder(sinkOut){
 /* v1.15: hasil bisa diarahkan ke elemen lain (panel TES FOLDER di layar utama) */
 const lines=[],el=(sinkOut||$("npbGFStat")||{textContent:""}); /* status di halaman login / panel pojok kanan */
 const say=(ok,msg)=>{lines.push((ok?"✓ ":"✗ ")+msg);el.textContent=lines.join("\n");};
 try{if(window.__NPB&&window.__NPB.restoreMain)await window.__NPB.restoreMain();}catch(eCfg){} /* v1.11: segarkan cfg host agar alamat tercatat akurat */
 say(true,"Alamat tetap yang direkomendasikan: "+window.NPB_FIXED_FOLDER);
 if(!dataFolderHandle){say(false,"Folder belum tersambung — klik PILIH FOLDER DATA lalu pilih folder data Anda (direkomendasikan: "+window.NPB_FIXED_FOLDER+").");el.textContent=lines.join("\n");return;}
 evalFixedFolder(); /* v1.11: catatan saja — folder bebas dites apa adanya */
 const cocok=!!window.npbFixedMatch(fixedFolderPath(),dataFolderHandle.name);
 say(true,"Folder terhubung: \""+(dataFolderHandle.name||"?")+"\" — "+(cocok?"COCOK dengan alamat tetap":"berbeda dari alamat tetap (hasil disimpan ke folder ini)")+(fixedFolderPath()?" (alamat tercatat: "+fixedFolderPath()+")":" (browser biasa: dicek lewat nama folder)")+(fixedFolderNote()?" — "+fixedFolderNote():""));
 if(dataFolderHandle.fallback){
  say(true,"Folder aktif (mode baca): \""+(dataFolderHandle.name||"?")+"\"");
  say(true,"File terbaca dari folder: "+fmt(dataFolderHandle.size));
  for(const m of Object.keys(MODULES)){const n=(await folderListDates(m)).length;say(true,"Riwayat "+MODULES[m].label+" di folder: "+n+" tanggal");}
  say(false,"BACA SAJA \u2014 hasil TIDAK tersimpan ke folder (tes tulis dilewati)."+(window.__npbPickWhy?" Sebab: "+window.__npbPickWhy+".":"")+(window.__NPB?" Pemilih asli WebView2: "+(window.__NPB_NATIVE_PICK?"ada":"TIDAK ada")+".":""));
  say(true,"\u2192 "+(window.__NPB?"Klik COBA LAGI (MODE TULIS) di panel login, atau PILIH FOLDER DATA lalu pilih folder yang sama.":"Buka dengan Chrome/Edge terbaru lalu klik PILIH FOLDER DATA."));
  folderWriteWarning="";
  el.textContent=lines.join("\n");
  return;
 }
 say(true,"Folder aktif: \""+(dataFolderHandle.name||"?")+"\"");
 let p="prompt";
 try{p=await dataFolderHandle.queryPermission({mode:"readwrite"});}catch(e){p="denied";}
 if(p!=="granted"){try{p=await dataFolderHandle.requestPermission({mode:"readwrite"});}catch(e){p="denied";}}
 if(p==="granted")say(true,"Izin baca+tulis: AKTIF");
 else{say(false,"Izin baca+tulis: BELUM AKTIF — klik IZINKAN ULANG AKSES. Bila tetap gagal, klik PILIH FOLDER DATA lalu pilih folder yang sama (sebagian browser tidak mengizinkan permintaan izin otomatis).");window.__npbFolderRegrant=true;return;}
 try{await writeFolderTestFile(dataFolderHandle);say(true,"Tes tulis + baca + hapus file (TES_FOLDER_JADWALSYNC.txt): BERHASIL");}
 catch(e){say(false,"Tes tulis GAGAL: "+folderErrText(e));folderWriteWarning="Tes folder gagal: "+folderErrText(e);return;}
 try{
  const root=await dataFolderHandle.getDirectoryHandle("Hasil_Proses",{create:true});
  for(const m of Object.keys(MODULES))await root.getDirectoryHandle(MODULES[m].folder,{create:true});
  say(true,"Struktur Hasil_Proses\\JADWAL|PBRO|MONITORING: SIAP");
 }catch(e){say(false,"Membuat struktur folder GAGAL: "+folderErrText(e));return;}
 try{const n=(await folderListDates("schedule")).length;say(true,"Membaca daftar riwayat di folder: BERHASIL ("+n+" tanggal JADWAL terbaca)");}
 catch(e){say(false,"Membaca folder riwayat GAGAL: "+folderErrText(e));}
 folderWriteWarning="";
 lines.push("→ TES FOLDER selesai: folder aktif \""+(dataFolderHandle.name||"?")+"\" "+(cocok?"adalah FOLDER DATA TETAP":"bukan alamat tetap (rekomendasi: "+window.NPB_FIXED_FOLDER+")")+". Bila file hasil tidak terlihat di folder, periksa antivirus atau sinkronisasi cloud (OneDrive/Google Drive) yang mungkin menahan file .json baru.");
 el.textContent=lines.join("\n");
}
/* Startup */
(function initBrowserSupport(){
 /* v1.14: panel folder ada di HALAMAN LOGIN — semua status lewat updateStorageStatus.
    JANGAN matikan tombolnya: PILIH FOLDER DATA di halaman login tetap berfungsi
    lewat mode kompatibel <input webkitdirectory> yang didukung semua browser (baca). */
 if(!window.__NPB&&!("showDirectoryPicker" in window)){
  updateStorageStatus("Browser ini ("+browserName()+") tidak mendukung penulisan langsung ke folder. Mode kompatibel (baca) dipakai: riwayat di folder tetap bisa dimuat, dan hasil selalu tersimpan otomatis di cadangan browser.");
 }
})();
openDB().then(async()=>{
 $("scheduleHistDate").value=getProcessDateFolder();
 $("pbroHistDate").value=getProcessDateFolder();
 $("monitorHistDate").value=getProcessDateFolder();
 try{await restoreDataFolder();}catch(e){}
 try{await migrateLegacyData();}catch(e){}
 try{await refreshHistoryUI();}catch(e){}
 try{await autoLoadLatest();}catch(e){}
 if(folderAvailable()&&!folderWriteWarning&&!fixedFolderBad)updateStorageStatus("");
 try{await autoFolderTest();}catch(e){} /* v1.10: TES FOLDER otomatis */
}).catch(e=>{console.warn(e);updateStorageStatus("Peringatan: penyimpanan cadangan browser tidak dapat dibuka.");/* v1.21: jangan biarkan panel folder terjebak "memeriksa…" */
 try{if(window.__NPB&&!window.__NPB.cfgLoaded)window.__NPB.cfgLoaded=true;window.npbGateFolderRefresh&&window.npbGateFolderRefresh();}catch(eDb){}});
/* v1.22: PENJAGA KOMPUTER BARU — jawaban folder tersimpan dari host harus
   selesai dalam 3 detik. Bila tidak: JANGAN menunggu selamanya — tandai
   selesai (belum pasti), tampilkan panel LANGKAH 1 dulu, lalu TETAP menunggu
   jawaban host di belakang; begitu jawaban datang panel disegarkan lagi
   (folder tersimpan -> langsung TERHUBUNG; host menjawab "belum ada folder"
   -> LANGKAH 1 tampil dan MASUK terkunci sampai folder disambungkan).
   Host yang MATI (jawaban gagal) tidak mengunci MASUK (penanda cfgFailed). */
setTimeout(async function(){
 try{
  var npb=window.__NPB;
  if(!npb||npb.cfgLoaded)return;
  var selesai=false;
  var balikan=(async function(){
   try{if(npb.restoreMain)await npb.restoreMain();}catch(eR1){try{npb.cfgFailed=true;}catch(eF){}}
   selesai=true;
  })();
  var lambat=await Promise.race([balikan,new Promise(function(res){setTimeout(function(){if(!selesai)res(true);},2000);})]);
  if(!npb.cfgLoaded)npb.cfgLoaded=true;
  try{window.npbGateFolderRefresh();}catch(eR2){}
  if(lambat){try{await balikan;}catch(eR3){}try{window.npbGateFolderRefresh();}catch(eR4){}}
 }catch(eW){}
},3000);
window.__JSO_OK__=true; /* penanda: script utama berhasil dimuat sampai akhir */
</script>
<script>
/* ================== FITUR CONVERT (FINAL 10) ==================
   Port 1:1 logika Python (modules/line00.py v7, perubahan_minor.py,
   perubahan_kdsb.py, perubahan_frac.py, modules/pathutil.py) ke
   JavaScript. Semua kode berawalan CP_/cp agar tidak bentrok dengan
   script utama. Error pada modul ini tidak mengganggu modul lain. */
var CP = (function () {
  var api = {};

  /* ---------- folder dasar = FOLDER DATA yang dipilih di panel atas ---------- */
  function mainHandle() { try { return (typeof dataFolderHandle !== "undefined") ? dataFolderHandle : null; } catch (e) { return null; } }
  function writableHandle(h) { return !!(h && !h.fallback && typeof h.getFileHandle === "function" && typeof h.getDirectoryHandle === "function"); }
  api._h = mainHandle; api._w = writableHandle;
  /* Akar jalur virtual: "[NamaFolder]". Semua jalur (update\, output\, data\) diterjemahkan
     ke handle folder yang dipilih pengguna - TIDAK ada lagi jalur D:\Program / unduhan. */
  Object.defineProperty(api, "baseDir", { get: function () {
    var h = mainHandle();
    return "[" + ((h && h.name) ? h.name : "FOLDER DATA BELUM DIPILIH") + "]";
  } });
  api.saveBase = function () {};
  function J() { var p = []; for (var i = 0; i < arguments.length; i++) { var s = String(arguments[i]); if (!s) continue; p.push(s.replace(/[\\/]+$/, "")); } return p.join("\\"); }
  api.updDir = function () { return J(api.baseDir, "update"); };
  api.outDir = function () { return J(api.baseDir, "output"); };
  api.dataDir = function () { return J(api.baseDir, "data"); };
  /* v1.92: satu folder laporan bersama untuk hasil KKSO, EXPDATE &
     PERUBAHAN minor/frac/kdsb — dibuat otomatis saat menyimpan */
  api.lapDir = function () { return J(api.baseDir, "laporan"); };

  /* ---------- util Python-like ---------- */
  function PStr(v) { return (v === null || v === undefined) ? "None" : String(v); } /* str(None) Python */
  function NStr(v) { return (v === null || v === undefined) ? "" : String(v); }     /* (x or "") Python */
  api.PStr = PStr; api.NStr = NStr;

  function tryFloat(s) {
    var t = String(s === null || s === undefined ? "" : s).trim();
    if (t === "") return null;
    if (/^[-+]?0[xXbBoO]/.test(t)) return null;
    var v = Number(t);
    return isNaN(v) ? null : v;
  }
  api.tryFloat = tryFloat;
  api.toNumber = function (s) { var v = tryFloat(s); return v === null ? 0.0 : v; };
  api.isInt = function (v) { return isFinite(v) && v === Math.trunc(v); };
  api.fmtLpp = function (s) {
    var v = api.toNumber(s);
    if (api.isInt(v)) return String(Math.trunc(v));
    return String(v);
  };
  api.normPlu = function (s) {
    if (s === null || s === undefined) return "";
    s = String(s).trim();
    if (/^\d+$/.test(s)) s = s.replace(/^0+/, "") || "0";
    return s.toLowerCase();
  };
  function num(n) { var s = String(Math.round(n)); return s.replace(/\B(?=(\d{3})+(?!\d))/g, "."); }
  api.num = num;

  api.findCol = function (headers, candidates) {
    var norm = {};
    for (var i = 0; i < headers.length; i++) {
      var h = headers[i];
      if (h === null || h === undefined) continue;
      norm[String(h).trim().toLowerCase()] = h;
    }
    for (var j = 0; j < candidates.length; j++) {
      var c = String(candidates[j]).trim().toLowerCase();
      if (Object.prototype.hasOwnProperty.call(norm, c)) return norm[c];
    }
    return null;
  };

  api.detectDelim = function (sample) {
    var firstLine = String(sample).split("\n")[0];
    var cands = [",", ";", "\t", "|"];
    var counts = {}, best, bestN, i;
    for (i = 0; i < cands.length; i++) counts[cands[i]] = firstLine.split(cands[i]).length - 1;
    best = cands[0]; bestN = counts[best];
    for (i = 1; i < cands.length; i++) if (counts[cands[i]] > bestN) { best = cands[i]; bestN = counts[cands[i]]; }
    if (bestN === 0) {
      for (i = 0; i < cands.length; i++) counts[cands[i]] = String(sample).split(cands[i]).length - 1;
      best = cands[0]; bestN = counts[best];
      for (i = 1; i < cands.length; i++) if (counts[cands[i]] > bestN) { best = cands[i]; bestN = counts[cands[i]]; }
      if (bestN === 0) return ",";
      return best;
    }
    return best;
  };

  /* csv.reader clone: quote di awal field, "" escape, newline dalam kutip,
     baris kosong -> [] (persis Python csv.reader default, strict=False) */
  api.parseCsv = function (text) {
    var delim = arguments.length > 1 && arguments[1] ? arguments[1] : ",";
    text = String(text);
    var rows = [], row = [], field = "", inQ = false, any = false;
    var n = text.length;
    for (var i = 0; i < n; i++) {
      var c = text.charAt(i);
      if (inQ) {
        if (c === '"') {
          if (text.charAt(i + 1) === '"') { field += '"'; i++; }
          else inQ = false;
        } else field += c;
        continue;
      }
      if (c === '"' && field === "") { inQ = true; any = true; continue; }
      if (c === delim) { row.push(field); field = ""; any = true; continue; }
      if (c === "\n" || c === "\r") {
        if (c === "\r" && text.charAt(i + 1) === "\n") i++;
        if (any || row.length > 0 || field !== "") { row.push(field); rows.push(row); }
        row = []; field = ""; any = false;
        continue;
      }
      field += c; any = true;
    }
    if (any || row.length > 0 || field !== "") { row.push(field); rows.push(row); }
    return rows;
  };

  /* csv.DictReader clone: skip baris kosong, short row -> null (restval) */
  api.parseCsvDict = function (text, delim) {
    var rows = api.parseCsv(text, delim);
    var i = 0;
    while (i < rows.length && rows[i].length === 0) i++;
    if (i >= rows.length) return null;
    var fn = rows[i]; i++;
    var out = [];
    for (; i < rows.length; i++) {
      var r = rows[i];
      if (r.length === 0) continue;
      var d = {};
      for (var k = 0; k < fn.length; k++) d[fn[k]] = (k < r.length) ? r[k] : null;
      out.push(d);
    }
    return { headers: fn.slice(), rows: out };
  };

  api.readCsvAuto = function (text, name) {
    var delim = api.detectDelim(String(text).slice(0, 8192));
    var parsed = api.parseCsvDict(text, delim);
    if (parsed === null) throw new Error("Tidak dapat membaca file " + name + ": Tidak ada header di " + name);
    return parsed;
  };

  /* ---------- penulis CSV (persis Python csv utf-8-sig + CRLF) ---------- */
  function csvField(v, delim) {
    v = (v === null || v === undefined) ? "" : String(v);
    if (v.indexOf(delim) >= 0 || v.indexOf('"') >= 0 || v.indexOf("\n") >= 0 || v.indexOf("\r") >= 0) {
      return '"' + v.replace(/"/g, '""') + '"';
    }
    return v;
  }
  api.csvLine = function (arr, delim) {
    delim = delim || ",";
    var out = [];
    for (var i = 0; i < arr.length; i++) out.push(csvField(arr[i], delim));
    return out.join(delim);
  };
  api.csvJoin = function (lines) { return lines.join("\r\n") + "\r\n"; };

  /* ---------- tanggal (pathutil) ---------- */
  api.parseTanggal = function (s) {
    var p = String(s || "").trim().split("/");
    if (p.length !== 3) return null;
    var d = parseInt(p[0], 10), m = parseInt(p[1], 10), y = parseInt(p[2], 10);
    if (isNaN(d) || isNaN(m) || isNaN(y)) return null;
    var dt = new Date(y, m - 1, d, 12, 0, 0);
    if (dt.getFullYear() !== y || dt.getMonth() !== m - 1 || dt.getDate() !== d) return null;
    return dt;
  };
  api.folderBulan = function (dt) {
    var y = dt.getFullYear() % 100, m = dt.getMonth() + 1;
    return (y < 10 ? "0" + y : "" + y) + (m < 10 ? "0" + m : "" + m);
  };
  api.kemarin = function (dt) { return new Date(dt.getFullYear(), dt.getMonth(), dt.getDate() - 1, 12, 0, 0); };
  api.fmtTgl = function (dt) {
    var d = dt.getDate(), m = dt.getMonth() + 1, y = dt.getFullYear();
    return (d < 10 ? "0" + d : "" + d) + "/" + (m < 10 ? "0" + m : "" + m) + "/" + y;
  };
  api.pathPrd = function (dt, baseDir) { return J(baseDir, api.folderBulan(dt), "prd" + (dt.getDate() < 10 ? "0" + dt.getDate() : "" + dt.getDate()) + ".csv"); };
  api.baseName = function (p) { var s = String(p).split(/[\\/]/); return s[s.length - 1] || p; };

  /* ---------- pembaca file (encoding persis read_csv_auto) ---------- */
  api.decodeBuf = function (buf) {
    try { return new TextDecoder("utf-8", { fatal: true }).decode(buf); }
    catch (e) { try { return new TextDecoder("windows-1252").decode(buf); } catch (e2) { return ""; } }
  };
  api.readFileText = function (file) {
    return new Promise(function (res, rej) {
      var fr = new FileReader();
      fr.onload = function () { res(api.decodeBuf(fr.result)); };
      fr.onerror = function () { rej(new Error("Gagal membaca file " + file.name)); };
      fr.readAsArrayBuffer(file);
    });
  };

  /* ---------- penyimpanan permanen pluline00 & ketplu ---------- */
  api.pluline00 = {};
  api.ketplu = {};
  api.loadPluline00Text = function (text) {
    var rows = api.parseCsv(text, api.detectDelim(String(text).slice(0, 8192)));
    if (!rows.length) return 0;
    var first = (rows[0] && rows[0].length) ? NStr(rows[0][0]).trim().toLowerCase() : "";
    var start = (first === "plu") ? 1 : 0, c = 0;
    for (var i = start; i < rows.length; i++) {
      var r = rows[i];
      if (!r || r.length === 0) continue;
      var raw = NStr(r[0]).trim();
      if (!raw) continue;
      var k = api.normPlu(raw);
      if (k && !(k in api.pluline00)) { api.pluline00[k] = raw; c++; }
    }
    return c;
  };
  api.loadKetpluText = function (text) {
    var parsed = api.parseCsvDict(text, api.detectDelim(String(text).slice(0, 8192)));
    if (!parsed) return 0;
    var pluCol = api.findCol(parsed.headers, ["PLU"]);
    var ketCol = api.findCol(parsed.headers, ["KETERANGAN", "KET"]);
    if (!pluCol || !ketCol) return 0;
    var c = 0;
    for (var i = 0; i < parsed.rows.length; i++) {
      var raw = NStr(parsed.rows[i][pluCol]).trim();
      if (!raw) continue;
      var k = api.normPlu(raw);
      var ket = NStr(parsed.rows[i][ketCol]).trim();
      if (k && !(k in api.ketplu)) { api.ketplu[k] = ket; c++; }
    }
    return c;
  };
  api.pluline00Text = function () {
    var lines = ["PLU"];
    for (var k in api.pluline00) lines.push(api.csvLine([api.pluline00[k]]));
    return api.csvJoin(lines);
  };
  api.ketpluText = function () {
    var lines = [api.csvLine(["PLU", "KETERANGAN"])];
    for (var k in api.ketplu) lines.push(api.csvLine([k, api.ketplu[k]]));
    return api.csvJoin(lines);
  };

  /* ---------- SUMBER DATA (pengganti modules/sumber_data.py) ---------- */
  /* Diisi otomatis saat upload Minor/Lpp/hrgbeli di modul LINE00. */
  api.sumber = { loaded: false, desc: {}, qty: {} };
  api.sumberFeedMinor = function (parsed) {
    var pluCol = api.findCol(parsed.headers, ["PLU"]);
    var descCol = api.findCol(parsed.headers, ["DESKRIPSI", "DESC", "DESCRIPTION", "DESC2"]);
    if (!pluCol) return;
    for (var i = 0; i < parsed.rows.length; i++) {
      var k = api.normPlu(parsed.rows[i][pluCol]);
      if (!k) continue;
      if (descCol) { var d = NStr(parsed.rows[i][descCol]).trim(); if (d && !(k in api.sumber.desc)) api.sumber.desc[k] = d; }
    }
  };
  api.sumberFeedLpp = function (parsed) {
    var pluCol = api.findCol(parsed.headers, ["PLU", "PRDCD", "PRD", "KODE"]);
    if (!pluCol) return;
    var totCol = api.findCol(parsed.headers, ["QTY_LPP", "TOTAL", "QTY", "LPP"]);
    var g34 = api.findCol(parsed.headers, ["G034"]), g39 = api.findCol(parsed.headers, ["G139"]), g51 = api.findCol(parsed.headers, ["G251"]);
    for (var i = 0; i < parsed.rows.length; i++) {
      var r = parsed.rows[i], k = api.normPlu(r[pluCol]);
      if (!k || (k in api.sumber.qty)) continue;
      var q = "";
      if (totCol) q = NStr(r[totCol]).trim();
      if (!q && g34) {
        function g(col) { if (!col) return 0.0; var v = NStr(r[col]).trim(); if (!v) return 0.0; return api.toNumber(v); }
        var tot = g(g34) + g(g39) + g(g51);
        q = api.isInt(tot) ? String(Math.trunc(tot)) : String(tot);
      }
      if (q) api.sumber.qty[k] = q;
    }
  };

  /* ==========================================================
     XLSX WRITER MINIMAL (menggantikan openpyxl, tanpa dependensi)
     Format: header tebal putih di fill #305496 center, freeze A2,
     lebar kolom = len(header)+2 (min 10) - persis _write_history_xlsx.
     Semua sel ditulis sebagai teks (openpyxl juga menyimpan string).
     ========================================================== */
  var CRC_TABLE = (function () {
    var t = new Uint32Array(256);
    for (var n = 0; n < 256; n++) {
      var c = n;
      for (var k = 0; k < 8; k++) c = (c & 1) ? (0xEDB88320 ^ (c >>> 1)) : (c >>> 1);
      t[n] = c >>> 0;
    }
    return t;
  })();
  function crc32(u8) {
    var c = 0xFFFFFFFF;
    for (var i = 0; i < u8.length; i++) c = CRC_TABLE[(c ^ u8[i]) & 0xFF] ^ (c >>> 8);
    return (c ^ 0xFFFFFFFF) >>> 0;
  }
  function zipStore(files) {
    var enc = new TextEncoder();
    var chunks = [], central = [], offset = 0;
    function u16(v) { return [v & 255, (v >> 8) & 255]; }
    function u32(v) { return [v & 255, (v >>> 8) & 255, (v >>> 16) & 255, (v >>> 24) & 255]; }
    for (var i = 0; i < files.length; i++) {
      var nameU8 = enc.encode(files[i].name);
      var data = files[i].data instanceof Uint8Array ? files[i].data : enc.encode(files[i].data);
      var crc = crc32(data);
      var local = [].concat(u32(0x04034b50), u16(20), u16(0x0800), u16(0), u16(0), u16(0x21), u32(crc), u32(data.length), u32(data.length), u16(nameU8.length), u16(0));
      chunks.push(new Uint8Array(local), nameU8, data);
      central.push({ name: nameU8, crc: crc, size: data.length, off: offset });
      offset += local.length + nameU8.length + data.length;
    }
    var cdStart = offset, cdLen = 0;
    for (var j = 0; j < central.length; j++) {
      var e = central[j];
      var hdr = [].concat(u32(0x02014b50), u16(20), u16(20), u16(0x0800), u16(0), u16(0), u16(0x21), u32(e.crc), u32(e.size), u32(e.size), u16(e.name.length), u16(0), u16(0), u16(0), u16(0), u32(0), u32(e.off));
      chunks.push(new Uint8Array(hdr), e.name);
      cdLen += hdr.length + e.name.length;
    }
    chunks.push(new Uint8Array([].concat(u32(0x06054b50), u16(0), u16(0), u16(central.length), u16(central.length), u32(cdLen), u32(cdStart), u16(0))));
    var total = 0;
    for (var x = 0; x < chunks.length; x++) total += chunks[x].length;
    var out = new Uint8Array(total), pos = 0;
    for (var y = 0; y < chunks.length; y++) { out.set(chunks[y], pos); pos += chunks[y].length; }
    return out;
  }
  function xmlEsc(s) {
    return String(s === null || s === undefined ? "" : s)
      .replace(/[\x00-\x08\x0B\x0C\x0E-\x1F]/g, "")
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  }
  function colLetter(i) { /* 0 -> A */
    var s = "";
    i++;
    while (i > 0) { var m = (i - 1) % 26; s = String.fromCharCode(65 + m) + s; i = Math.floor((i - 1) / 26); }
    return s;
  }
  api.buildXlsx = function (header, rows) {
    var enc = new TextEncoder();
    function cell(ref, val, styleIdx) {
      if (val === "" || val === null || val === undefined) return '<c r="' + ref + '"' + (styleIdx ? ' s="' + styleIdx + '"' : '') + '/>';
      return '<c r="' + ref + '"' + (styleIdx ? ' s="' + styleIdx + '"' : '') + ' t="inlineStr"><is><t xml:space="preserve">' + xmlEsc(val) + '</t></is></c>';
    }
    var sheet = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
      '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">' +
      '<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>' +
      '<cols>';
    for (var c = 0; c < header.length; c++) {
      var w = Math.max(String(header[c]).length + 2, 10);
      sheet += '<col min="' + (c + 1) + '" max="' + (c + 1) + '" width="' + w + '" customWidth="1"/>';
    }
    sheet += '</cols><sheetData>';
    sheet += '<row r="1" spans="1:' + header.length + '" ht="15.75" customHeight="1">';
    for (var h = 0; h < header.length; h++) sheet += cell(colLetter(h) + "1", header[h], 1);
    sheet += '</row>';
    for (var r = 0; r < rows.length; r++) {
      sheet += '<row r="' + (r + 2) + '" spans="1:' + header.length + '">';
      for (var d = 0; d < header.length; d++) {
        var v = (rows[r] && rows[r][d] !== undefined && rows[r][d] !== null) ? rows[r][d] : "";
        sheet += cell(colLetter(d) + (r + 2), v, 0);
      }
      sheet += '</row>';
    }
    sheet += '</sheetData></worksheet>';
    var files = [
      { name: "[Content_Types].xml", data: '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>' },
      { name: "_rels/.rels", data: '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>' },
      { name: "xl/workbook.xml", data: '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="History" sheetId="1" r:id="rId1"/></sheets></workbook>' },
      { name: "xl/_rels/workbook.xml.rels", data: '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>' },
      { name: "xl/styles.xml", data: '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><color rgb="FFFFFFFF"/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF305496"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf></cellXfs></styleSheet>' },
      { name: "xl/worksheets/sheet1.xml", data: sheet }
    ];
    return zipStore(files);
  };

  /* ---------- lapisan filesystem: FOLDER DATA (File System Access API) ---------- */
  api.fsReady = false;
  Object.defineProperty(api, "mode", { get: function () { return writableHandle(mainHandle()) ? "folder" : "browser"; } });
  api.initFs = function () { api.fsReady = (api.mode === "folder"); return api.fsReady; };
  var roots = {};   /* folder sumber tambahan (hasil "Pilih Folder" di tab Perubahan) */

  var IZIN_MSG = "Izin akses folder belum aktif - klik IZINKAN ULANG AKSES (atau PILIH FOLDER DATA lalu pilih folder yang sama).";
  function wrapErr(e) {
    if (e && e.name === "NotAllowedError") return new Error(IZIN_MSG);
    if (e && e.name === "NoModificationAllowedError") return new Error("Folder/file hanya-baca atau sedang dipakai program lain (tutup file Excel/CSV yang terbuka).");
    return e;
  }
  function rootFor(seg) {
    var m = mainHandle();
    if (writableHandle(m) && seg === api.baseDir) return m;
    return roots[seg] || null;
  }
  function resolve(p) {
    var parts = String(p).split(/[\\/]+/).filter(Boolean);
    var h = parts.length ? rootFor(parts[0]) : null;
    if (!h) throw new Error("Folder data belum dipilih / tidak dikenali (" + p + "). Klik PILIH FOLDER DATA di panel atas.");
    return { root: h, parts: parts.slice(1) };
  }
  async function walk(root, parts, create) {
    var cur = root;
    for (var i = 0; i < parts.length; i++) cur = await cur.getDirectoryHandle(parts[i], { create: !!create });
    return cur;
  }
  async function fsExists(p) {
    try {
      var r = resolve(p);
      if (!r.parts.length) return true;
      var dir = await walk(r.root, r.parts.slice(0, -1), false);
      var last = r.parts[r.parts.length - 1];
      try { await dir.getFileHandle(last); return true; } catch (e1) { if (e1 && e1.name === "NotAllowedError") throw e1; }
      try { await dir.getDirectoryHandle(last); return true; } catch (e2) { if (e2 && e2.name === "NotAllowedError") throw e2; }
      return false;
    } catch (e) {
      if (e && e.name === "NotAllowedError") throw wrapErr(e);
      return false;
    }
  }
  async function fsMkdirAll(p) {
    try { var r = resolve(p); await walk(r.root, r.parts, true); } catch (e) { throw wrapErr(e); }
  }
  async function writeAny(p, data) {
    try {
      var r = resolve(p);
      if (!r.parts.length) throw new Error("Jalur file tidak valid: " + p);
      var dir = await walk(r.root, r.parts.slice(0, -1), true);
      var fh = await dir.getFileHandle(r.parts[r.parts.length - 1], { create: true });
      var w = await fh.createWritable();
      try { await w.write(data); await w.close(); }
      catch (e) { try { await w.abort(); } catch (e2) {} throw e; }
      var f = await fh.getFile();   /* bukti: file benar-benar ada & berisi di folder */
      var expect = (typeof data === "string") ? data.length : (data.byteLength || data.length || 0);
      if (expect > 0 && f.size === 0) throw new Error("File tertulis kosong (0 byte): " + p);
    } catch (e) { throw wrapErr(e); }
  }
  async function fsWriteText(p, data) { await writeAny(p, data); }
  async function fsWriteBin(p, buf) {
    var u8 = (buf instanceof Uint8Array) ? buf : new Uint8Array(buf);
    await writeAny(p, u8);
  }
  async function fsReadText(p) {
    try {
      var r = resolve(p);
      var dir = await walk(r.root, r.parts.slice(0, -1), false);
      var fh = await dir.getFileHandle(r.parts[r.parts.length - 1]);
      var f = await fh.getFile();
      return api.decodeBuf(await f.arrayBuffer());
    } catch (e) { throw wrapErr(e); }
  }
  async function fsListDir(p) {
    try {
      var r = resolve(p);
      var dir = await walk(r.root, r.parts, false);
      var out = [], it = dir.values();
      for (;;) {
        var x = await it.next();
        if (x.done) break;
        out.push({ name: x.value.name, type: x.value.kind === "directory" ? "DIRECTORY" : "FILE" });
      }
      return out;
    } catch (e) { throw wrapErr(e); }
  }
  api.fs = { exists: fsExists, mkdirAll: fsMkdirAll, writeText: fsWriteText, writeBin: fsWriteBin, readText: fsReadText, listDir: fsListDir, roots: roots };

  /* Status folder data: {ok, msg}. prompt=true boleh memunculkan dialog izin (harus dari klik). */
  api.folderStatus = async function (prompt) {
    var h = mainHandle();
    if (!h) return { ok: false, kind: "none", msg: "Folder data BELUM dipilih, jadi hasil tidak bisa disimpan. Klik PILIH FOLDER DATA (panel atas atau panel di tab ini), pilih folder tujuan, lalu proses lagi." };
    if (!writableHandle(h)) return { ok: false, kind: "ro", msg: "Folder \"" + (h.name || "") + "\" mode BACA SAJA, tidak bisa menulis." + (window.__npbPickWhy ? " Sebab: " + String(window.__npbPickWhy).slice(0, 170) + "." : "") + " Klik COBA LAGI (MODE TULIS) di panel login, atau PILIH FOLDER DATA lalu pilih folder tujuan lagi." };
    var p = "prompt";
    try { p = await h.queryPermission({ mode: "readwrite" }); } catch (e) { p = "denied"; }
    if (p !== "granted" && prompt) { try { p = await h.requestPermission({ mode: "readwrite" }); } catch (e2) { p = "denied"; } }
    if (p !== "granted") return { ok: false, kind: "perm", msg: "Izin tulis ke folder \"" + (h.name || "") + "\" belum aktif. Klik IZINKAN ULANG AKSES (atau PILIH FOLDER DATA lalu pilih folder yang sama), lalu proses lagi." };
    return { ok: true, kind: "ok", msg: "Hasil disimpan ke folder: " + (h.name || "") };
  };
  function escH(v) { return String(v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }
  api.ensureFolderReady = async function () {
    var st0 = await api.folderStatus(true);
    if (!st0.ok && api.showModal) await api.showModal("Folder data belum siap", escH(st0.msg), [{ label: "OK", value: true, cls: "primary" }]);
    return st0.ok;
  };
  /* Uji tulis: buat file kecil di folder data, baca kembali, hapus. */
  api.testWrite = async function () {
    var s0 = await api.folderStatus(true);
    if (!s0.ok) { await api.showModal("UJI TULIS", escH(s0.msg), [{ label: "OK", value: true, cls: "primary" }]); return false; }
    var p = api.baseDir + "\\data\\TES_TULIS_JADWALSYNC.txt", txt = "Tes tulis NPB NYELL " + new Date().toISOString();
    try {
      await fsWriteText(p, txt);
      var back = await fsReadText(p);
      try { var r = resolve(p); var d = await walk(r.root, r.parts.slice(0, -1), false); await d.removeEntry(r.parts[r.parts.length - 1]); } catch (e0) {}
      if (back !== txt) throw new Error("Isi file tes tidak sama setelah dibaca kembali.");
      await api.showModal("UJI TULIS", "&#10003; BERHASIL. Folder <b>" + escH(mainHandle().name) + "</b> bisa ditulis dan dibaca. Hasil LINE00/FRAC/KDSB/MINOR akan masuk ke subfolder <b>update\\</b>, <b>output\\</b>, <b>data\\</b>, <b>laporan\\</b> di folder itu (bukan ke Unduhan).", [{ label: "OK", value: true, cls: "primary" }]);
      return true;
    } catch (e) {
      await api.showModal("UJI TULIS", "&#10007; GAGAL menulis ke folder: " + escH((e && e.message) || e), [{ label: "OK", value: true, cls: "primary" }]);
      return false;
    }
  };

  function download(name, data, mime) {
    var blob;
    if (data instanceof Uint8Array) blob = new Blob([data], { type: mime || "application/octet-stream" });
    else blob = new Blob([data], { type: mime || "text/csv;charset=utf-8" });
    var a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = name;
    document.body.appendChild(a);
    a.click();
    setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 400);
  }
  api.download = download;

  /* Simpan kumpulan file hasil ke FOLDER DATA yang dipilih pengguna.
     File teks diberi BOM UTF-8 (persis encoding="utf-8-sig" Python).
     TIDAK pernah diam-diam jatuh ke folder Unduhan: bila folder belum siap / gagal
     menulis, proses dihentikan dengan pesan jelas; unduhan hanya atas pilihan pengguna. */
  api.saveOutputs = async function (files, log) {
    var written = [], failed = [], i, f;
    function withBom(x) {
      if (x.bin) return x.data;
      var t = String(x.data);
      return (t.charCodeAt(0) === 0xFEFF) ? t : "\uFEFF" + t;
    }
    var ready = await api.folderStatus(true);
    if (!ready.ok) throw new Error(ready.msg);
    for (i = 0; i < files.length; i++) {
      f = files[i];
      try {
        if (f.bin) await fsWriteBin(f.path, f.data); else await fsWriteText(f.path, withBom(f));
        written.push(f.path);
        if (log) log("   \u2713 Tersimpan: " + f.path);
      } catch (e) {
        failed.push({ name: f.name, path: f.path, err: e, file: f });
        if (log) log("   \u2717 GAGAL simpan " + f.path + " (" + ((e && e.message) ? e.message : e) + ")");
      }
    }
    if (failed.length) {
      var daftar = failed.map(function (x) { return escH(x.path); }).join("<br>");
      var ans = await api.showModal("Sebagian file GAGAL disimpan ke folder",
        "File berikut tidak bisa ditulis ke folder data:<br><br>" + daftar + "<br><br>Penyebab umum: file sedang terbuka di Excel, izin folder, atau folder jaringan terputus. Unduh file yang gagal ke folder Unduhan sebagai cadangan?",
        [{ label: "Tidak", value: false, cls: "secondary" }, { label: "Unduh yang gagal", value: true, cls: "primary" }]);
      if (ans) for (i = 0; i < failed.length; i++) download(failed[i].name, withBom(failed[i].file), failed[i].file.mime);
      throw new Error(failed.length + " file gagal disimpan ke folder data: " + failed.map(function (x) { return x.name; }).join(", ") + ". Cek log untuk penyebabnya.");
    }
    return { written: written, failed: failed };
  };

  /* ---------- v1.77: mesin native LINE00 di host (Rust) ----------
     Dipakai bila halaman berjalan di dalam exe dan folder data utama cocok;
     hasil (log, ringkasan, isi file) identik dengan mesin JS (dijaga uji
     golden-vector). Balik null = host tak tersedia / exe lama / folder
     bukan folder utama -> pemanggil lanjut ke mesin JS di bawah. */
  api.processLine00Host = async function (env) {
    var q = null;
    try { q = new URLSearchParams(location.search).get("npb"); } catch (eQ) {}
    if (!q) return null;
    var pp = q.split(":"), BASE = "http://127.0.0.1:" + pp[0], TOKEN = pp[1];
    var h = api._h();
    if (!h || !api._w(h)) return null;
    var tgl = env.tanggal;
    var tanggalS = (tgl.getDate() < 10 ? "0" + tgl.getDate() : "" + tgl.getDate()) + "/" +
      (tgl.getMonth() + 1 < 10 ? "0" + (tgl.getMonth() + 1) : "" + (tgl.getMonth() + 1)) + "/" + tgl.getFullYear();
    var body = {
      minor: { name: env.minor.name, text: env.minor.text },
      lpp: { name: env.lpp.name, text: env.lpp.text },
      hrgbeli: { name: env.hrgbeli.name, text: env.hrgbeli.text },
      pluline00Text: env.pluline00Text || null,
      ketpluText: env.ketpluText || null,
      tanggal: tanggalS,
      folderName: (h && h.name) ? h.name : ""
    };
    var r;
    try {
      r = await fetch(BASE + "/api/convert/line00", {
        method: "POST",
        headers: { "X-NPB-Token": TOKEN, "Content-Type": "application/json" },
        body: JSON.stringify(body)
      });
    } catch (eNet) { return null; } /* host tak merespons -> mesin JS */
    if (r.status === 404) return null; /* exe lama tanpa mesin native */
    var j = null;
    try { j = await r.json(); } catch (eJson) {}
    if (j && j.fallback) return null; /* folder utama beda/tak ada -> mesin JS */
    var logLines = (j && j.log) ? j.log : [];
    for (var i = 0; i < logLines.length; i++) {
      var lineS = String(logLines[i]);
      env.log(lineS);
      if (env.progress) {
        var mSt = /^\[Step (\d+)\/14\]/.exec(lineS);
        if (mSt) env.progress(parseInt(mSt[1], 10), 14, lineS.replace(/^\[Step \d+\/14\] /, ""));
      }
    }
    if (!r.ok) {
      var msg = (j && j.error) ? j.error : ("HTTP " + r.status);
      throw new Error(msg);
    }
    return j.result;
  };

  /* ---------- v1.78: mesin native KKSO di host (Rust) ----------
     Pola sama dengan LINE00 v1.77: dipakai hanya di dalam exe; balik null
     = browser biasa / exe lama (404) / host tak merespons -> pemanggil
     lanjut ke mesin JS yang tetap utuh. Hasil (log, laporan, statistik,
     catatan) identik dengan mesin JS - dijaga uji golden-vector di host
     (tests/fixtures/golden-kkso.json). */
  function hostB64(buf) {
    var u8 = new Uint8Array(buf), s = "", CH = 0x8000;
    for (var i = 0; i < u8.length; i += CH) s += String.fromCharCode.apply(null, u8.subarray(i, i + CH));
    return btoa(s);
  }
  function hostTab(src) { /* {kind:"csv",text} / {kind:"dbf",buf} -> bentuk kawat JSON */
    if (!src) return null;
    if (src.kind === "dbf") return { kind: "dbf", b64: hostB64(src.buf) };
    return { kind: "csv", text: src.text };
  }
  function hostReplayLog(lines, opts, total) {
    var log = (opts && opts.log) || null, prog = (opts && opts.prog) || null, st = 0;
    for (var i = 0; i < lines.length; i++) {
      var lineS = String(lines[i]);
      if (log) log(lineS);
      if (prog && /^(TAHAP |Impor |Laporan |RM dan |FIFO dan |SELESAI|ZONA dari |KDSB\/FRAC|LPP dari )/.test(lineS)) { st++; prog(st, total, lineS); }
    }
  }
  function hostErr(j, status) { return new Error((j && j.error) ? j.error : ("HTTP " + status)); }
  api.processKksoHost = async function (inp, opts) {
    var q = null;
    try { q = new URLSearchParams(location.search).get("npb"); } catch (eQ) {}
    if (!q) return null;
    var pp = q.split(":"), BASE = "http://127.0.0.1:" + pp[0], TOKEN = pp[1];
    var body = { tanggal: inp.tanggal, lpp: inp.lpp, disp: inp.disp,
                 minor: inp.minor || null, item00: inp.item00 || null, virtual: inp.virtual || null, mstx: [] };
    for (var i = 0; i < (inp.mstx || []).length; i++) {
      body.mstx.push({ name: inp.mstx[i].name, text: inp.mstx[i].text, lastModified: inp.mstx[i].lastModified || null });
    }
    body.masterdc = hostTab(inp.masterdc);
    body.stor = hostTab(inp.stor);
    var r;
    try {
      r = await fetch(BASE + "/api/kkso/process", { method: "POST", headers: { "X-NPB-Token": TOKEN, "Content-Type": "application/json" }, body: JSON.stringify(body) });
    } catch (eNet) { return null; }
    if (r.status === 404) return null;
    var j = null;
    try { j = await r.json(); } catch (eJson) {}
    if (j && j.log) hostReplayLog(j.log, opts, 9);
    if (!r.ok) throw hostErr(j, r.status);
    return j.result;
  };
  /* ---------- v1.78: mesin native DPD DOUBLE di host (Rust) ----------
     status / ID_DPD SEHARUSNYA / SARAN ROLING dihitung host native; hasil
     identik mesin JS (uji golden-vector golden-dpddup.json). Baris hasil
     memuat rolingIdx/rolingType; pemanggil membangun objek mitra darinya. */
  api.processDpdHost = async function (text, fileName) {
    var q = null;
    try { q = new URLSearchParams(location.search).get("npb"); } catch (eQ) {}
    if (!q) return null;
    var pp = q.split(":"), BASE = "http://127.0.0.1:" + pp[0], TOKEN = pp[1];
    var r;
    try {
      r = await fetch(BASE + "/api/dpddup/process", { method: "POST", headers: { "X-NPB-Token": TOKEN, "Content-Type": "application/json" }, body: JSON.stringify({ name: fileName, text: text }) });
    } catch (eNet) { return null; }
    if (r.status === 404) return null;
    var j = null;
    try { j = await r.json(); } catch (eJson) {}
    if (!r.ok) throw hostErr(j, r.status);
    return j.result;
  };
  /* ---------- v1.78: mesin native EXPDATE di host (Rust) ----------
     8 laporan umur exp dihitung host native; hasil identik mesin JS (uji
     golden-vector golden-expdate.json). masterdc diteruskan sebagai record
     {PRDCD,KDSB,FRAC,CAT_COD} (hasil mdcRecords). */
  api.processExpdateHost = async function (inp, opts) {
    var q = null;
    try { q = new URLSearchParams(location.search).get("npb"); } catch (eQ) {}
    if (!q) return null;
    var pp = q.split(":"), BASE = "http://127.0.0.1:" + pp[0], TOKEN = pp[1];
    var body = { tanggal: inp.tanggal, lpp: inp.lpp, umur: inp.umur, storage: inp.storage, disp: inp.disp,
                 masterdc: inp.masterdc || [], pspq: inp.pspq || null, rm: inp.rm || null, fokus: inp.fokus || null };
    var r;
    try {
      r = await fetch(BASE + "/api/expdate/process", { method: "POST", headers: { "X-NPB-Token": TOKEN, "Content-Type": "application/json" }, body: JSON.stringify(body) });
    } catch (eNet) { return null; }
    if (r.status === 404) return null;
    var j = null;
    try { j = await r.json(); } catch (eJson) {}
    if (j && j.log) hostReplayLog(j.log, opts, 10);
    if (!r.ok) throw hostErr(j, r.status);
    return j.result;
  };

  /* ---------- v1.80: mesin native PERUBAHAN di host (Rust) ----------
     Pola LINE00 v1.77: dipakai hanya di dalam exe dengan folder data utama
     cocok; null = browser biasa / exe lama (404) / folder beda -> pemanggil
     lanjut ke mesin JS yang tetap utuh. Hasil (log, langkah, statistik,
     tabel CSV, hasil CSV, history XLSX) identik dengan mesin JS — dijaga
     uji golden-vector di host (tests/fixtures/golden-perubahan.json). */
  api.processPerubahanHost = async function (modKey, env) {
    var q = null;
    try { q = new URLSearchParams(location.search).get("npb"); } catch (eQ) {}
    if (!q) return null;
    var pp = q.split(":"), BASE = "http://127.0.0.1:" + pp[0], TOKEN = pp[1];
    var h = api._h();
    /* v1.89: cukup halaman punya folder terhubung (h); kesepakatan folder
       tetap diperiksa host (folderName vs folder utama). Dulu _w() menuntut
       handle bisa-tulis sehingga halaman mode kompatibel tidak pernah dicoba
       meski host bisa membaca foldernya langsung dari disk. */
    if (!h) return null;
    var tgl = env.tanggal;
    var tanggalS = (tgl.getDate() < 10 ? "0" + tgl.getDate() : "" + tgl.getDate()) + "/" +
      (tgl.getMonth() + 1 < 10 ? "0" + (tgl.getMonth() + 1) : "" + (tgl.getMonth() + 1)) + "/" + tgl.getFullYear();
    var body = {
      modKey: modKey,
      tanggal: tanggalS,
      folderName: (h && h.name) ? h.name : "",
      folderMode: env.folderMode || "auto",
      customRoot: env.customRoot || "",
      customRootKey: env.customRootKey || null,
      minorText: env.minorText || null,
      minorName: env.minorName || null,
      sumberDesc: (api.sumber.loaded && api.sumber.desc) ? api.sumber.desc : {},
      sumberQty: (api.sumber.loaded && api.sumber.qty) ? api.sumber.qty : {},
      sumberLoaded: !!api.sumber.loaded
    };
    var r;
    try {
      r = await fetch(BASE + "/api/convert/perubahan", {
        method: "POST",
        headers: { "X-NPB-Token": TOKEN, "Content-Type": "application/json" },
        body: JSON.stringify(body)
      });
    } catch (eNet) { return null; } /* host tak merespons -> mesin JS */
    if (r.status === 404) return null; /* exe lama tanpa mesin native */
    var j = null;
    try { j = await r.json(); } catch (eJson) {}
    if (j && j.fallback) return null; /* folder utama beda/tak ada -> mesin JS */
    var logLines = (j && j.log) ? j.log : [];
    for (var i = 0; i < logLines.length; i++) {
      var lineS = String(logLines[i]);
      env.log(lineS);
      if (env.progress) {
        var mSt = /^\[Step (\d+)\/10\]/.exec(lineS);
        if (mSt) env.progress(parseInt(mSt[1], 10), 10, lineS.replace(/^\[Step \d+\/10\] /, ""));
      }
    }
    if (!r.ok) {
      var msg = (j && j.error) ? j.error : ("HTTP " + r.status);
      throw new Error(msg);
    }
    return j.result;
  };

  return api;
})();
/* ================ AKHIR CORE CONVERT ================ */

</script>
<script>
/* ====== PROSES LINE00 (port 1:1 process_line00 v7) ====== */
CP.processLine00 = async function (env) {
  var api = CP;

  /* v1.77: di dalam exe, coba mesin native Rust dulu (identik hasil,
     jauh lebih cepat untuk file besar); null -> lanjut mesin JS di bawah
     (mode browser / exe lama / folder bukan folder utama). */
  try {
    var resHost = await api.processLine00Host(env);
    if (resHost) return resHost;
  } catch (eHost) { throw eHost; }
  var TOTAL = 14, t0 = Date.now();
  function secs() { return ((Date.now() - t0) / 1000).toFixed(1); }
  function step(n, label) {
    env.log("[Step " + n + "/" + TOTAL + "] " + label);
    if (env.progress) env.progress(n, TOTAL, label);
  }

  step(1, "Membaca Minor.csv...");
  var minor = api.readCsvAuto(env.minor.text, env.minor.name);
  env.log("   \u2713 " + api.num(minor.rows.length) + " baris (" + secs() + "s)");

  step(2, "Membaca Lpp.csv...");
  var lpp = api.readCsvAuto(env.lpp.text, env.lpp.name);
  env.log("   \u2713 " + api.num(lpp.rows.length) + " baris (" + secs() + "s)");

  step(3, "Membaca hrgbeli.csv...");
  var hrg = api.readCsvAuto(env.hrgbeli.text, env.hrgbeli.name);
  env.log("   \u2713 " + api.num(hrg.rows.length) + " baris (" + secs() + "s)");

  if (!lpp.rows.length) throw new Error("Lpp.csv kosong.");
  if (!minor.rows.length) throw new Error("Minor.csv kosong.");
  if (!hrg.rows.length) throw new Error("hrgbeli.csv kosong.");

  step(4, "Validasi kolom wajib...");
  var mH = minor.headers, lH = lpp.headers, hH = hrg.headers;
  var mPlu = api.findCol(mH, ["PLU", "PRDCD", "PRD", "KODE"]);
  var mPlan = api.findCol(mH, ["PLANOGRAM", "LOKASI", "LOK", "LT"]);
  var mType = api.findCol(mH, ["TYPE_RAK", "TYPERAK", "TYPE", "TIPE"]);
  var mFrac = api.findCol(mH, ["FRACTION", "FRAC"]);
  var mTok = api.findCol(mH, ["MINOR_TOKO", "MINORTOKO", "MTOKO", "MINOR"]);
  var lPlu = api.findCol(lH, ["PLU", "PRDCD", "PRD", "KODE"]);
  var lDesc = api.findCol(lH, ["DESC2", "DESKRIPSI", "DESC", "DESCRIPTION", "NAMA_BARANG", "NAMABARANG", "NAMA"]);
  var lPtag = api.findCol(lH, ["PTAG", "TAG", "PRICE_TAG", "PRICETAG"]);
  var lQty = api.findCol(lH, ["QTY_LPP", "TOTAL", "QTY", "LPP"]);
  var lG34 = api.findCol(lH, ["G034"]);
  var lG39 = api.findCol(lH, ["G139"]);
  var lG51 = api.findCol(lH, ["G251"]);
  var hPd = api.findCol(hH, ["PRDCD", "PLU", "PRD", "KODE"]);
  var hKdsb = api.findCol(hH, ["KDSB"]);
  var hFrac = api.findCol(hH, ["FRAC", "FRACTION"]);

  var missingMinor = [];
  if (!mPlu) missingMinor.push("PLU");
  if (!mPlan) missingMinor.push("PLANOGRAM");
  if (!mType) missingMinor.push("TYPE_RAK");
  var missingLpp = [];
  if (!lPlu) missingLpp.push("PLU");
  var missingHrg = [];
  if (!hPd) missingHrg.push("PRDCD");
  if (!hKdsb) missingHrg.push("KDSB");
  if (missingMinor.length) throw new Error("Minor.csv kekurangan kolom wajib: " + missingMinor.join(", "));
  if (missingLpp.length) throw new Error("Lpp.csv kekurangan kolom wajib: " + missingLpp.join(", "));
  if (missingHrg.length) throw new Error("hrgbeli.csv kekurangan kolom wajib: " + missingHrg.join(", "));

  if (!mFrac && !hFrac) {
    env.log("   [PERINGATAN] Kolom FRACTION/FRAC tidak ditemukan - FRAC akan kosong");
  } else {
    env.log("   Sumber FRAC: " + (mFrac ? "Minor.csv '" + mFrac + "'" : "hrgbeli.csv '" + hFrac + "'"));
  }
  if (mTok) env.log("   Sumber MINOR_TOKO: Minor.csv '" + mTok + "'");
  else env.log("   [PERINGATAN] Kolom MINOR_TOKO tidak ditemukan - minor_toko akan kosong");
  if (lDesc) env.log("   Sumber DESC LPP: '" + lDesc + "'");
  else env.log("   [PERINGATAN] Kolom DESC LPP tidak ditemukan - diskripsi dari Minor.csv saja");
  if (lPtag) env.log("   Sumber PTAG LPP: '" + lPtag + "'");
  else env.log("   [PERINGATAN] Kolom PTAG LPP tidak ditemukan - ptag akan kosong");
  var qtySrc = [];
  if (lQty) qtySrc.push("'" + lQty + "'");
  if (lG34) qtySrc.push("G034='" + lG34 + "'");
  if (qtySrc.length) {
    env.log("   Sumber QTY LPP: " + qtySrc.join(" + ") + ((lG34 && lQty) ? " (fallback G034+G139+G251 bila TOTAL kosong)" : ""));
  } else {
    env.log("   [PERINGATAN] Kolom QTY LPP tidak ditemukan - qty_lpp akan 0 (baris terhapus filter)");
  }
  env.log("   \u2713 Semua kolom wajib ditemukan");

  step(5, "Membangun kamus Minor (" + api.num(minor.rows.length) + " baris)...");
  var t5 = Date.now();
  var minorDict = {};
  for (var i = 0; i < minor.rows.length; i++) {
    var row = minor.rows[i];
    var plu = api.normPlu(row[mPlu]);
    if (!plu) continue;
    if (!(plu in minorDict)) {
      minorDict[plu] = {
        lokasi: mPlan ? api.PStr(row[mPlan]).trim() : "",
        type: mType ? api.PStr(row[mType]).trim() : "",
        frac: mFrac ? api.PStr(row[mFrac]).trim() : "",
        minor_toko: mTok ? api.PStr(row[mTok]).trim() : ""
      };
    }
  }
  env.log("   \u2713 " + api.num(Object.keys(minorDict).length) + " PLU unik (" + ((Date.now() - t5) / 1000).toFixed(1) + "s)");

  step(6, "Membangun kamus hrgbeli (" + api.num(hrg.rows.length) + " baris)...");
  var t6 = Date.now();
  var hrgDict = {};
  for (i = 0; i < hrg.rows.length; i++) {
    row = hrg.rows[i];
    plu = api.normPlu(row[hPd]);
    if (!plu) continue;
    var kdsbV = api.PStr(row[hKdsb]).trim();
    var fracH = hFrac ? api.PStr(row[hFrac]).trim() : "";
    if (!(plu in hrgDict)) hrgDict[plu] = { kdsb: kdsbV, frac: fracH };
    else {
      if (!hrgDict[plu].kdsb && kdsbV) hrgDict[plu].kdsb = kdsbV;
      if (!hrgDict[plu].frac && fracH) hrgDict[plu].frac = fracH;
    }
  }
  var kdsbTerisi = 0;
  for (var hk in hrgDict) if (hrgDict[hk].kdsb) kdsbTerisi++;
  env.log("   \u2713 " + api.num(Object.keys(hrgDict).length) + " PRDCD unik, " + api.num(kdsbTerisi) + " dengan KDSB (" + ((Date.now() - t6) / 1000).toFixed(1) + "s)");

  step(7, "Membangun kamus ketplu...");
  var ketDict = {};
  if (env.ketpluText) {
    try {
      var kp = api.parseCsvDict(env.ketpluText, api.detectDelim(env.ketpluText.slice(0, 8192)));
      if (kp && kp.headers) {
        var kpPlu = api.findCol(kp.headers, ["PLU"]);
        var kpKet = api.findCol(kp.headers, ["KETERANGAN", "KET"]);
        if (kpPlu && kpKet) {
          for (i = 0; i < kp.rows.length; i++) {
            var raw = api.NStr(kp.rows[i][kpPlu]).trim();
            if (!raw) continue;
            var km = api.normPlu(raw);
            var ket = api.NStr(kp.rows[i][kpKet]).trim();
            if (km && !(km in ketDict)) ketDict[km] = ket;
          }
        }
      }
      env.log("   \u2713 " + api.num(Object.keys(ketDict).length) + " PLU unik di ketplu");
    } catch (e) {
      env.log("   [PERINGATAN] Gagal baca ketplu.csv: " + e.message);
    }
  } else {
    env.log("   [PERINGATAN] ketplu.csv belum diupload - keterangan akan kosong");
  }

  step(8, "Membangun kamus pluline00...");
  var plulineDict = {};
  if (env.pluline00Text) {
    try {
      var pr = api.parseCsv(env.pluline00Text, api.detectDelim(env.pluline00Text.slice(0, 8192)));
      if (pr.length) {
        var fc = (pr[0] && pr[0].length) ? api.NStr(pr[0][0]).trim().toLowerCase() : "";
        var st = (fc === "plu") ? 1 : 0;
        for (i = st; i < pr.length; i++) {
          var rr = pr[i];
          if (!rr || rr.length === 0) continue;
          var praw = api.NStr(rr[0]).trim();
          if (!praw) continue;
          var pm = api.normPlu(praw);
          if (pm && !(pm in plulineDict)) plulineDict[pm] = praw;
        }
        env.log("   \u2713 " + api.num(Object.keys(plulineDict).length) + " PLU akan dikeluarkan");
      } else {
        env.log("   pluline00.csv kosong, tidak ada PLU yang dikeluarkan");
      }
    } catch (e) {
      env.log("   [PERINGATAN] Gagal baca pluline00.csv: " + e.message);
    }
  } else {
    env.log("   pluline00.csv belum diupload - tidak ada PLU yang dikeluarkan");
  }

  step(9, "LEFT JOIN LPP dengan Minor & hrgbeli (" + api.num(lpp.rows.length) + " baris)...");
  var t9 = Date.now();
  var prodmast = [], prddd = [];
  var pluUnik = {}, pluPrddd = {};
  var lokC = 0, lokT = 0, kdC = 0, kdT = 0, frC = 0, frT = 0, mtC = 0, mtT = 0;
  for (i = 0; i < lpp.rows.length; i++) {
    row = lpp.rows[i];
    var pluAsli = api.PStr(row[lPlu]).trim();
    plu = api.normPlu(pluAsli);
    var desc2 = lDesc ? api.PStr(row[lDesc]).trim() : "";
    var ptag = lPtag ? api.PStr(row[lPtag]).trim() : "";
    var qty = "";
    if (lQty) qty = api.PStr(row[lQty]).trim();
    if (!qty && lG34) {
      var g = function (col) { if (!col) return 0.0; var v = api.PStr(row[col]).trim(); if (!v) return 0.0; return api.toNumber(v); };
      var tot = g(lG34) + g(lG39) + g(lG51);
      qty = api.isInt(tot) ? String(Math.trunc(tot)) : String(tot);
    }
    pluUnik[plu] = 1;
    var mdata = minorDict[plu];
    var lokasi = "", tipe = "";
    if (mdata) { lokasi = mdata.lokasi; tipe = mdata.type; lokC++; } else { lokT++; }
    var hdata = hrgDict[plu] || { kdsb: "", frac: "" };
    var kdsb = hdata.kdsb;
    if (kdsb) kdC++; else kdT++;
    var frac = "";
    if (mdata && mdata.frac) frac = mdata.frac;
    if (!frac) frac = hdata.frac || "";
    if (frac) frC++; else frT++;
    var mtoko = "";
    if (mdata && mdata.minor_toko) { mtoko = mdata.minor_toko; mtC++; } else { mtT++; }
    prodmast.push({ plu: pluAsli, diskripsi: desc2, lokasi: lokasi, type: tipe, kdsb: kdsb, ptag: ptag, qty_lpp: qty });
    if (!(plu in pluPrddd)) {
      pluPrddd[plu] = 1;
      prddd.push({ plu: pluAsli, diskripsi: desc2, lokasi: lokasi, type: tipe, kdsb: kdsb, ptag: ptag, frac: frac, minor_toko: mtoko, qty_lpp: qty });
    }
  }
  env.log("   \u2713 " + api.num(prodmast.length) + " baris PRODMAST, " + api.num(prddd.length) + " baris prdDD (" + ((Date.now() - t9) / 1000).toFixed(1) + "s)");
  env.log("   Lokasi: " + api.num(lokC) + " cocok / " + api.num(lokT) + " tidak");
  env.log("   KDSB: " + api.num(kdC) + " cocok / " + api.num(kdT) + " tidak");
  env.log("   FRAC: " + api.num(frC) + " cocok / " + api.num(frT) + " tidak");
  env.log("   MINOR_TOKO: " + api.num(mtC) + " cocok / " + api.num(mtT) + " tidak");

  var PROD_COLS = ["plu", "diskripsi", "lokasi", "type", "kdsb", "ptag", "qty_lpp"];
  var PRD_COLS = ["plu", "diskripsi", "lokasi", "type", "kdsb", "ptag", "frac", "minor_toko", "qty_lpp"];
  var LINE_COLS = ["plu", "diskripsi", "lokasi", "type", "kdsb", "ptag", "qty_lpp", "keterangan"];

  step(10, "Menyimpan prodmast.csv + copy ke line00.csv...");
  var lines = [api.csvLine(PROD_COLS)];
  for (i = 0; i < prodmast.length; i++) {
    var p = prodmast[i];
    lines.push(api.csvLine([p.plu, p.diskripsi, p.lokasi, p.type, p.kdsb, p.ptag, p.qty_lpp]));
  }
  var prodmastCsv = api.csvJoin(lines);
  env.log("   \u2713 prodmast.csv: " + api.num(prodmast.length) + " baris");
  env.log("   \u2713 Copy ke line00.csv (akan difilter di step berikutnya)");

  step(11, "Filter line00.csv (type, qty_lpp, ptag, pluline00)...");
  var typeHapus = 0, qtyHapus = 0, ptagHapus = 0, pluHapus = 0, cleaned = [];
  for (i = 0; i < prodmast.length; i++) {
    p = prodmast[i];
    var tv = api.NStr(p.type).trim().toUpperCase();
    var pv = api.NStr(p.ptag).trim().toUpperCase();
    var qv = api.toNumber(p.qty_lpp);
    if (tv !== "TDKPICK") { typeHapus++; continue; }
    if (qv <= 0) { qtyHapus++; continue; }
    if (pv === "R" || pv === "N" || pv === "F") { ptagHapus++; continue; }
    if (api.normPlu(p.plu) in plulineDict) { pluHapus++; continue; }
    cleaned.push(p);
  }
  env.log("   Dihapus type!=TDKPICK: " + api.num(typeHapus) + " | qty<=0: " + api.num(qtyHapus) + " | ptag R/N/F: " + api.num(ptagHapus) + " | pluline00: " + api.num(pluHapus));
  env.log("   Sisa: " + api.num(cleaned.length) + " baris");

  step(12, "Tambah kolom keterangan dari ketplu...");
  var ketC = 0, ketT = 0;
  for (i = 0; i < cleaned.length; i++) {
    var km2 = api.normPlu(cleaned[i].plu);
    var kt = ketDict[km2] || "";
    if (kt) ketC++; else ketT++;
    cleaned[i].keterangan = kt;
  }
  env.log("   Keterangan: " + api.num(ketC) + " cocok / " + api.num(ketT) + " tidak");

  step(13, "Menyimpan line00.csv (8 kolom)...");
  lines = [api.csvLine(LINE_COLS)];
  for (i = 0; i < cleaned.length; i++) {
    p = cleaned[i];
    lines.push(api.csvLine([p.plu, p.diskripsi, p.lokasi, p.type, p.kdsb, p.ptag, p.qty_lpp, p.keterangan]));
  }
  var line00Csv = api.csvJoin(lines);
  env.log("   \u2713 line00.csv: " + api.num(cleaned.length) + " baris");

  var dd = env.tanggal.getDate(), ddS = (dd < 10 ? "0" + dd : "" + dd);
  var prdddName = "prd" + ddS + ".csv";
  var folderName = api.folderBulan(env.tanggal);
  step(14, "Menyimpan " + prdddName + " (9 kolom dengan FRAC + MINOR_TOKO) + copy ke folder YYMM...");
  lines = [api.csvLine(PRD_COLS)];
  for (i = 0; i < prddd.length; i++) {
    var q = prddd[i];
    lines.push(api.csvLine([q.plu, q.diskripsi, q.lokasi, q.type, q.kdsb, q.ptag, q.frac, q.minor_toko, q.qty_lpp]));
  }
  var prdddCsv = api.csvJoin(lines);
  env.log("   \u2713 " + prdddName + ": " + api.num(prddd.length) + " baris");
  env.log("   \u2713 Folder YYMM: " + api.outDir() + "\\" + folderName);
  env.log("   \u2713 Copy: " + api.outDir() + "\\" + folderName + "\\" + prdddName);

  var total = ((Date.now() - t0) / 1000).toFixed(1);
  env.log("");
  env.log("\u2705 Proses selesai dalam " + total + " detik!");

  var upd = api.updDir(), outd = api.outDir(), datd = api.dataDir();
  var filesUnique = [
    { name: "prodmast.csv", path: upd + "\\prodmast.csv", data: prodmastCsv },
    { name: prdddName, path: upd + "\\" + prdddName, data: prdddCsv },
    { name: "line00.csv", path: outd + "\\line00.csv", data: line00Csv },
    { name: folderName + "_" + prdddName, path: outd + "\\" + folderName + "\\" + prdddName, data: prdddCsv, virtual: true }
  ];
  var saved = await api.saveOutputs(filesUnique, env.log);

  return {
    jumlah_baris_prodmast: prodmast.length, prddd_baris: prddd.length,
    jumlah_plu_unik_lpp: Object.keys(pluUnik).length,
    lokasi_cocok: lokC, lokasi_tidak: lokT, kdsb_cocok: kdC, kdsb_tidak: kdT,
    frac_cocok: frC, frac_tidak: frT, minor_toko_cocok: mtC, minor_toko_tidak: mtT,
    type_hapus: typeHapus, qty_hapus: qtyHapus, ptag_hapus: ptagHapus, plu_dihapus: pluHapus,
    ket_cocok: ketC, ket_tidak: ketT, baris_akhir: cleaned.length,
    prddd_filename: prdddName, prddd_folder_name: folderName,
    total_time: total, saved: saved,
    files: {
      "prodmast.csv": prodmastCsv, "line00.csv": line00Csv,
      [prdddName]: prdddCsv, ["copy_" + folderName + "_" + prdddName]: prdddCsv
    }
  };
};

</script>
<script>
/* ====== PROSES PERUBAHAN MINOR / KDSB / FRAC (port 1:1) ====== */
(function () {
  var api = CP;

  /* ---------- pembanding (persis Python) ---------- */
  function normAll(s) { return api.NStr(s).split(/\s+/).join("").toLowerCase(); }
  api.fracEqual = function (a, b) {
    a = api.NStr(a).trim(); b = api.NStr(b).trim();
    if (!a && !b) return true;
    if (!a || !b) return false;
    var fa = api.tryFloat(a), fb = api.tryFloat(b);
    if (fa !== null && fb !== null) return fa === fb;
    return a === b;
  };
  api.kdsbEqual = function (a, b) { return normAll(a) === normAll(b); };
  api.minorEqual = function (a, b) {
    var fa = api.tryFloat(a), fb = api.tryFloat(b);
    if (fa !== null && fb !== null) return fa === fb;
    return normAll(a) === normAll(b);
  };
  api.isValidNumber = function (s) {
    if (s === null || s === undefined) return false;
    var t = String(s).trim();
    if (!t) return false;
    return api.tryFloat(t) !== null;
  };
  api.ketMinor = function (minorh, frac, typeVal) {
    if (!api.isValidNumber(minorh) || !api.isValidNumber(frac)) return "Perubahan Minor";
    var mn = api.tryFloat(minorh), fn = api.tryFloat(frac);
    var bulky = api.NStr(typeVal).trim().toUpperCase() === "BULKY_KARTON";
    if (!bulky) {
      if (mn < fn) return "Normal";
      if (mn === fn) return "Pindah Bulky Karton";
      return "Perubahan Minor";
    }
    if (mn < fn) return "Pindah Frac";
    return "Perubahan Minor";
  };

  /* ---------- konfigurasi per modul ---------- */
  var MODS = {
    frac: {
      judul: "PERUBAHAN FRAC", dayPrefix: "frac",
      tableBase: ["plu", "diskripsi", "lokasi", "type", "qty_lpp"],
      hasilBase: ["plu", "diskripsi", "lokasi", "type", "qty_lpp"],
      tableCsv: "frac.csv", hasilCsv: "Perubahan Frac.csv", historyXlsx: "History_Frac.xlsx",
      ketFixed: "Perubahan Frac", rules: false, descFallback: true, readLast: true,
      tableFmt: false, hasilFmt: false, ketFromLine00: true, detectOld: true,
      tabelLabel: "Frac"
    },
    kdsb: {
      judul: "PERUBAHAN KDSB", dayPrefix: "kdsb",
      tableBase: ["plu", "diskripsi", "ptag", "lokasi", "type", "lpp"],
      hasilBase: ["plu", "diskripsi", "ptag", "lokasi", "type", "lpp"],
      tableCsv: "kdsb.csv", hasilCsv: "Perubahan Kdsb.csv", historyXlsx: "History_kdsb.xlsx",
      ketFixed: "Perubahan Kdsb", rules: false, descFallback: false, readLast: false,
      tableFmt: false, hasilFmt: { lpp: true }, ketFromLine00: false, detectOld: false,
      tabelLabel: "KDSB"
    },
    minor: {
      judul: "PERUBAHAN MINOR", dayPrefix: "minor",
      tableBase: ["plu", "diskripsi", "ptag", "lokasi", "type", "lpp", "frac"],
      hasilBase: ["plu", "diskripsi", "ptag", "lokasi", "type", "lpp", "frac"],
      tableCsv: "minor.csv", hasilCsv: "Perubahan Minor.csv", historyXlsx: "History_minor.xlsx",
      ketFixed: null, rules: true, descFallback: false, readLast: false,
      tableFmt: { lpp: true, frac: true }, hasilFmt: { lpp: true, frac: true, days: true },
      ketFromLine00: false, detectOld: false,
      tabelLabel: "Minor"
    }
  };
  api.MODS = MODS;

  /* kolom wajib file H (kdsb & minor) */
  var KANDIDAT_H = {
    plu: ["plu"], diskripsi: ["diskripsi", "desc", "description", "deskripsi"],
    ptag: ["ptag"], lokasi: ["lokasi", "lok"], type: ["type", "tipe"],
    kdsb: ["kdsb"], minor: ["minor_toko", "minor", "minortoko"], frac: ["frac", "fraction"],
    qty_lpp: ["qty_lpp", "qty", "lpp", "qty_lpp"]
  };

  function dayCols(prefix) { var a = []; for (var d = 1; d <= 31; d++) a.push(prefix + (d < 10 ? "0" + d : "" + d)); return a; }
  function fmtNumMaybe(v) { return v === "" ? "" : api.fmtLpp(v); }
  function dd2(n) { return n < 10 ? "0" + n : "" + n; }

  api.processPerubahan = async function (modKey, env) {
    var cfg = MODS[modKey];
    var TOTAL = 10, tStart = Date.now();
    function secsSince(t) { return ((Date.now() - t) / 1000).toFixed(1); }
    function step(n, label) {
      env.log("[Step " + n + "/" + TOTAL + "] " + label);
      if (env.progress) env.progress(n, TOTAL, label);
    }
    var tanggal = env.tanggal;
    var h = tanggal.getDate();
    var hCol = cfg.dayPrefix + dd2(h);
    var prevDate = api.kemarin(tanggal);
    var prevDD = prevDate.getDate();
    var prevCol = cfg.dayPrefix + dd2(prevDD);
    var prevInPrevMonth = (prevDate.getMonth() !== tanggal.getMonth()) || (prevDate.getFullYear() !== tanggal.getFullYear());
    var outDir = api.outDir(), dataDir = api.dataDir(), lapDir = api.lapDir();

    var i, d, ddI, colName, fObj, meta, zkey;
    var filesReadCount = 0;
    var pluOrder = [], pluMeta = {};
    var getPrev = null;

    /* ====== STEP 1: folder sumber ====== */
    var yymm = api.folderBulan(tanggal);
    var folderH, srcFiles;
    if (env.folderMode === "custom" && env.customRoot) {
      folderH = env.customRoot;
      step(1, "Folder sumber [CUSTOM]: " + folderH);
      srcFiles = await env.source.listFlat(env.customRoot);
    } else {
      folderH = outDir + "\\" + yymm;
      step(1, "Folder sumber [AUTO YYBLN]: " + folderH);
      srcFiles = await env.source.listMonth(outDir, yymm);
    }
    if (!srcFiles) srcFiles = { exists: false, files: {} };
    if (srcFiles.exists === false) {
      throw new Error("Folder sumber tidak ditemukan: " + folderH + "\nJalankan proses LINE00 untuk tanggal di bulan/tanggal yang sesuai terlebih dahulu.");
    }
    if (cfg.detectOld) {
      env.log("   Folder sumber OK: " + folderH);
      env.log("   Memindai folder lama (YYDD) di " + outDir + " (timeout 5s)...");
      var lama = await env.source.detectOldFolders(outDir, tanggal);
      env.log("   Selesai memindai: " + (lama ? lama.length : 0) + " folder lama terdeteksi.");
      if (lama && lama.length) {
        for (i = 0; i < lama.length; i++) {
          env.log("Folder lama " + lama[i] + " terdeteksi, pindahkan file prdDD.csv ke " + yymm);
        }
      }
    }
    var prdFiles = srcFiles.files || {};
    var dds = Object.keys(prdFiles).map(Number).sort(function (a, b) { return a - b; });

    /* ====== STEP 2: cari file prdDD.csv ====== */
    step(2, "Mencari file prdDD.csv di " + api.baseName(folderH) + "...");
    if (!dds.length) {
      throw new Error("Tidak ada file prdDD.csv di folder: " + folderH + "\nJalankan proses LINE00 terlebih dahulu untuk menghasilkan file prdDD.csv.");
    }
    env.log("   \u2713 Ditemukan " + dds.length + " file: prd" + dd2(dds[0]) + ".csv .. prd" + dd2(dds[dds.length - 1]) + ".csv");
    var maxDD = dds[dds.length - 1];
    var missingDays = [];
    for (d = 1; d <= maxDD; d++) if (prdFiles[d] === undefined) missingDays.push(dd2(d));
    if (missingDays.length) env.log("   [INFO] Tanggal kosong (tidak ada file): " + missingDays.join(", "));
    if (!prevInPrevMonth && prdFiles[prevDD] === undefined) env.log("   [PERINGATAN] File H-1 (prd" + dd2(prevDD) + ".csv) tidak ada di folder - PLU yang punya nilai di H akan terlihat 'berubah'.");

    /* v1.66: file hari-H wajib ada (FRAC, KDSB, MINOR). Tanpa itu nilai H kosong dan SEMUA PLU salah dianggap "berubah". */
    function pathFileH() {
      return (env.folderMode === "custom" && env.customRoot) ? env.customRoot + "\\prd" + dd2(h) + ".csv" : api.pathPrd(tanggal, outDir);
    }
    function cekFileH(hPath) {
      if (prdFiles[h] !== undefined) return;
      var avail = dds.map(function (x) { return "prd" + dd2(x) + ".csv"; }).join(", ") || "(kosong)";
      throw new Error("File H (tanggal proses) tidak ditemukan: " + hPath + "\nFolder yang dicari: " + folderH + "\nFile tersedia di folder: " + avail + "\nSet tanggal proses ke tanggal yg punya file, atau jalankan proses LINE00 untuk tanggal " + api.fmtTgl(tanggal) + " terlebih dahulu.");
    }

    /* ============================================================
       CABANG FRAC (metadata dari file TERAKHIR)
       ============================================================ */
    if (cfg.readLast) {
      cekFileH(pathFileH());
      /* STEP 3: Minor.csv fallback deskripsi */
      var minorDescDict = {};
      if (env.minorText) {
        step(3, "Membaca Minor.csv untuk fallback deskripsi: " + (env.minorName || "Minor.csv") + "...");
        try {
          var mn = api.readCsvAuto(env.minorText, env.minorName || "Minor.csv");
          var mPlu = api.findCol(mn.headers, ["PLU"]);
          var mDesc = api.findCol(mn.headers, ["DESKRIPSI", "DESC", "DESCRIPTION", "DESC2"]);
          if (mPlu && mDesc) {
            for (var mi = 0; mi < mn.rows.length; mi++) {
              var mk = api.normPlu(mn.rows[mi][mPlu]);
              if (!mk) continue;
              var mv = api.PStr(mn.rows[mi][mDesc]).trim();
              if (mk && mv && !(mk in minorDescDict)) minorDescDict[mk] = mv;
            }
          }
          env.log("   \u2713 " + api.num(Object.keys(minorDescDict).length) + " deskripsi ditemukan di Minor.csv");
        } catch (e) {
          env.log("   [PERINGATAN] Gagal baca Minor.csv: " + e.message);
        }
      } else {
        step(3, "Minor.csv tidak di-upload - deskripsi akan diambil dari prdDD.csv saja");
        env.log("   [INFO] Bila deskripsi kosong, upload Minor.csv untuk fallback");
      }
      /* STEP 3b: SUMBER DATA */
      var sumberDesc = {}, sumberQty = {}, descFromSumber = 0, qtyFromSumber = 0;
      if (api.sumber.loaded) {
        sumberDesc = api.sumber.desc; sumberQty = api.sumber.qty;
        env.log("   \u2713 " + api.num(Object.keys(sumberDesc).length) + " desc + " + api.num(Object.keys(sumberQty).length) + " qty siap dari SUMBER DATA (fallback)");
      } else {
        env.log("   [INFO] SUMBER DATA belum lengkap - fallback desc/qty hanya dari Minor.csv");
      }

      /* STEP 4: file terakhir -> metadata PLU */
      var lastFile = prdFiles[maxDD];
      step(4, "Membaca file terakhir (prd" + dd2(maxDD) + ".csv) untuk daftar PLU & metadata...");
      var lastText = await lastFile.get();
      var last = api.readCsvAuto(lastText, lastFile.name);
      var lh = last.headers;
      var lFrac = api.findCol(lh, ["FRAC", "FRACTION"]);
      if (!lFrac) throw new Error("File prdDD.csv belum punya kolom frac, jalankan ulang proses Line00 untuk tanggal tersebut.\nFile: " + (lastFile.path || lastFile.name));
      if (!last.rows.length) throw new Error("File terakhir kosong: " + (lastFile.path || lastFile.name));
      var lPlu2 = api.findCol(lh, ["PLU"]);
      if (!lPlu2) throw new Error("Kolom PLU tidak ditemukan di file: " + (lastFile.path || lastFile.name));
      var lDesc2 = api.findCol(lh, ["DESKRIPSI", "DESC2", "DESC"]);
      var lLok = api.findCol(lh, ["LOKASI", "PLANOGRAM"]);
      var lType = api.findCol(lh, ["TYPE", "TYPE_RAK"]);
      var lQty2 = api.findCol(lh, ["QTY_LPP", "QTY"]);
      var descFromMinor = 0;
      for (i = 0; i < last.rows.length; i++) {
        var lrow = last.rows[i];
        var pluAsli = api.PStr(lrow[lPlu2]).trim();
        if (!pluAsli) continue;
        var key = api.normPlu(pluAsli);
        if (key in pluMeta) continue;
        var deskripsi = lDesc2 ? api.PStr(lrow[lDesc2]).trim() : "";
        if (!deskripsi && minorDescDict) {
          var md = minorDescDict[key] || "";
          if (md) { deskripsi = md; descFromMinor++; }
        }
        if (!deskripsi && sumberDesc) {
          var sd = sumberDesc[key] || "";
          if (sd) { deskripsi = sd; descFromSumber++; }
        }
        var qtyV = lQty2 ? api.PStr(lrow[lQty2]).trim() : "";
        if (!qtyV && sumberQty) {
          var sq = sumberQty[key];
          if (sq) {
            var fq = api.tryFloat(sq);
            if (fq !== null) qtyV = api.isInt(fq) ? String(Math.trunc(fq)) : String(fq);
            else qtyV = String(sq);
            qtyFromSumber++;
          }
        }
        pluMeta[key] = {
          plu: pluAsli,
          diskripsi: deskripsi,
          lokasi: lLok ? api.PStr(lrow[lLok]).trim() : "",
          type: lType ? api.PStr(lrow[lType]).trim() : "",
          qty_lpp: qtyV,
          keterangan: ""
        };
        pluOrder.push(key);
      }
      if (!pluOrder.length) throw new Error("Tidak ada baris PLU valid di file: " + (lastFile.path || lastFile.name));
      env.log("   \u2713 " + api.num(pluOrder.length) + " PLU unik di file terakhir");
      if (descFromMinor > 0) env.log("   \u2713 " + api.num(descFromMinor) + " deskripsi diisi dari Minor.csv (fallback)");
      if (descFromSumber > 0) env.log("   \u2713 " + api.num(descFromSumber) + " deskripsi diisi dari SUMBER DATA (fallback)");
      if (qtyFromSumber > 0) env.log("   \u2713 " + api.num(qtyFromSumber) + " qty_lpp diisi dari SUMBER DATA (fallback)");

      /* STEP 5: keterangan dari line00.csv */
      step(5, "Mengambil keterangan dari line00.csv...");
      var ketDict = await env.source.readLine00Ket();
      env.log("   \u2713 " + api.num(Object.keys(ketDict).length) + " keterangan ditemukan di line00.csv");
      for (var pk in pluMeta) if (pk in ketDict) pluMeta[pk].keterangan = ketDict[pk];

      /* STEP 6: isi frac01..frac31 (first-wins per kolom) */
      step(6, "Mengisi kolom frac01..frac31 dari tiap file prdDD.csv...");
      var t6 = Date.now();
      for (i = 0; i < dds.length; i++) {
        ddI = dds[i];
        colName = cfg.dayPrefix + dd2(ddI);
        fObj = prdFiles[ddI];
        var ftext;
        try { ftext = await fObj.get(); }
        catch (e) { env.log("   [PERINGATAN] Gagal baca " + fObj.name + ": " + e.message); continue; }
        var frows;
        try { frows = api.readCsvAuto(ftext, fObj.name); }
        catch (e) { env.log("   [PERINGATAN] Gagal baca " + fObj.name + ": " + e.message); continue; }
        if (!frows.rows.length) continue;
        var fh = frows.headers;
        var fp = api.findCol(fh, ["PLU"]);
        var ff = api.findCol(fh, ["FRAC", "FRACTION"]);
        if (!fp || !ff) { env.log("   [PERINGATAN] " + fObj.name + " tidak punya kolom PLU/FRAC - dilewati"); continue; }
        for (var fi = 0; fi < frows.rows.length; fi++) {
          var fr = frows.rows[fi];
          var fk = api.normPlu(fr[fp]);
          if (!fk) continue;
          if (fk in pluMeta) {
            var fval = api.PStr(fr[ff]).trim();
            if (!pluMeta[fk][colName]) pluMeta[fk][colName] = fval;
          }
        }
        filesReadCount++;
      }
      env.log("   \u2713 " + filesReadCount + " file dibaca, kolom frac terisi (" + secsSince(t6) + "s)");

      /* STEP 7: simpan tabel Frac (keterangan dari line00) */
      step(7, "Menyimpan tabel Frac ke " + dataDir + "\\frac.csv...");
      env.log("   \u2713 Tabel Frac: " + api.num(pluOrder.length) + " baris tersimpan");

      /* STEP 8: H-1 (selalu dari folder dasar via pathutil) */
      step(8, "Filter perubahan frac: h-1=" + prevCol + " vs h=" + hCol + "...");
      if (prevInPrevMonth) {
        var prevFolderName = api.folderBulan(prevDate);
        var prevPath = api.pathPrd(prevDate, outDir);
        env.log("   h=01 -> h-1 di bulan sebelumnya: " + prevFolderName + "/prd" + dd2(prevDD) + ".csv");
        var prevList = await env.source.listMonth(outDir, prevFolderName);
        if (!prevList || prevList.exists === false) throw new Error("Folder h-1 tidak ditemukan: " + outDir + "\\" + prevFolderName + "\nJalankan proses LINE00 untuk bulan sebelumnya terlebih dahulu.");
        var prevObj = prevList.files[prevDD];
        if (!prevObj) throw new Error("File h-1 tidak ditemukan: " + prevPath + "\nJalankan proses LINE00 untuk tanggal " + api.fmtTgl(prevDate) + " terlebih dahulu.");
        var prevText;
        try { prevText = await prevObj.get(); }
        catch (e) { throw new Error("Gagal baca file h-1 (" + prevPath + "): " + e.message); }
        var prevParsed = api.readCsvAuto(prevText, prevObj.name);
        if (!prevParsed.rows.length) throw new Error("File h-1 kosong: " + prevPath);
        var pp = api.findCol(prevParsed.headers, ["PLU"]);
        var pf = api.findCol(prevParsed.headers, ["FRAC", "FRACTION"]);
        if (!pp || !pf) throw new Error("File prdDD.csv belum punya kolom frac, jalankan ulang proses Line00 untuk tanggal tersebut.\nFile: " + prevPath);
        var prevDict = {};
        for (i = 0; i < prevParsed.rows.length; i++) {
          var prow = prevParsed.rows[i];
          var pk = api.normPlu(prow[pp]);
          if (!pk) continue;
          if (!(pk in prevDict)) prevDict[pk] = api.PStr(prow[pf]).trim();
        }
        getPrev = function (k) { return prevDict[k] || ""; };
      } else {
        getPrev = function (k) { return pluMeta[k] ? (pluMeta[k][prevCol] || "") : ""; };
      }
    } else {
      /* ============================================================
         CABANG KDSB / MINOR (metadata dari file H)
         ============================================================ */
      /* STEP 3: validasi file H */
      var hPath = pathFileH();
      step(3, "Memeriksa file H: " + api.baseName(hPath));
      cekFileH(hPath);

      /* STEP 4: baca file H */
      step(4, "Membaca file H untuk daftar PLU & metadata: " + api.baseName(hPath) + "...");
      var hText;
      try { hText = await prdFiles[h].get(); }
      catch (e) { throw new Error("Gagal membaca file H " + hPath + ": " + e.message); }
      var hParsed = api.readCsvAuto(hText, prdFiles[h].name);
      if (!hParsed.rows.length) throw new Error("File H kosong (tidak ada baris): " + hPath);
      var hh = hParsed.headers;
      var needKeys = modKey === "kdsb" ? ["plu", "diskripsi", "ptag", "lokasi", "type", "kdsb", "qty_lpp"]
                                        : ["plu", "diskripsi", "ptag", "lokasi", "type", "minor", "frac", "qty_lpp"];
      var colMap = {}, missingCols = [];
      for (var nk = 0; nk < needKeys.length; nk++) {
        var canonical = needKeys[nk];
        colMap[canonical] = api.findCol(hh, KANDIDAT_H[canonical]);
        if (colMap[canonical] === null) missingCols.push(canonical);
      }
      if (missingCols.length) {
        var saran = (missingCols.indexOf(modKey === "kdsb" ? "kdsb" : "minor") >= 0)
          ? "\nSaran: jalankan ulang proses Line00 untuk tanggal tersebut." : "";
        throw new Error("File H " + api.baseName(hPath) + " tidak punya kolom wajib: " + missingCols.join(", ") + "." + saran);
      }
      for (i = 0; i < hParsed.rows.length; i++) {
        var hrow = hParsed.rows[i];
        var hplu = api.NStr(hrow[colMap.plu]).trim();
        if (!hplu) continue;
        var hk2 = api.normPlu(hplu);
        if (hk2 in pluMeta) continue;
        pluMeta[hk2] = {
          plu: hplu,
          diskripsi: api.NStr(hrow[colMap.diskripsi]),
          ptag: api.NStr(hrow[colMap.ptag]),
          lokasi: api.NStr(hrow[colMap.lokasi]),
          type: api.NStr(hrow[colMap.type]),
          lpp: api.NStr(hrow[colMap.qty_lpp]),
          keterangan: ""
        };
        if (modKey === "minor") pluMeta[hk2].frac = api.NStr(hrow[colMap.frac]);
        pluOrder.push(hk2);
      }
      if (!pluOrder.length) throw new Error("Tidak ada baris PLU valid di file H: " + hPath);
      env.log("   \u2713 " + api.num(pluOrder.length) + " PLU unik di file H");

      /* STEP 5: isi kolom harian (last-wins) */
      step(5, "Mengisi kolom " + cfg.dayPrefix + "01.." + cfg.dayPrefix + "31 dari tiap file prdDD.csv...");
      var valCandidates = modKey === "kdsb" ? KANDIDAT_H.kdsb : KANDIDAT_H.minor;
      for (i = 0; i < dds.length; i++) {
        ddI = dds[i];
        colName = cfg.dayPrefix + dd2(ddI);
        fObj = prdFiles[ddI];
        var lookup = null;
        try {
          var lt = await fObj.get();
          var lrows = api.readCsvAuto(lt, fObj.name);
          if (lrows.rows.length) {
            var lph = lrows.headers;
            var lp = api.findCol(lph, KANDIDAT_H.plu);
            var lv = api.findCol(lph, valCandidates);
            var lf2 = modKey === "minor" ? api.findCol(lph, KANDIDAT_H.frac) : null;
            if (!lp || !lv) {
              env.log("   [PERINGATAN] " + fObj.name + " tidak punya kolom plu/" + (modKey === "kdsb" ? "kdsb" : "minor_toko") + " - " + colName + " dilewati. Bila kolom " + (modKey === "kdsb" ? "kdsb" : "minor_toko") + " tidak ada, jalankan ulang proses Line00 untuk tanggal tersebut.");
              lookup = null;
            } else {
              lookup = {};
              for (var li2 = 0; li2 < lrows.rows.length; li2++) {
                var lr = lrows.rows[li2];
                var lk = api.normPlu(lr[lp]);
                if (!lk || (lk in lookup)) continue;
                lookup[lk] = modKey === "minor"
                  ? [api.NStr(lr[lv]), (lf2 ? api.NStr(lr[lf2]) : "")]
                  : api.NStr(lr[lv]);
              }
            }
          } else lookup = {};
        } catch (e) {
          env.log("   [PERINGATAN] Gagal baca " + fObj.name + ": " + e.message);
          lookup = null;
        }
        if (lookup === null) {
          for (zkey in pluMeta) { if (pluMeta[zkey][colName] === undefined) pluMeta[zkey][colName] = ""; }
          continue;
        }
        filesReadCount++;
        for (zkey in pluMeta) {
          if (modKey === "minor") {
            var ent = lookup[zkey];
            pluMeta[zkey][colName] = ent ? ent[0] : "";
            if (ddI === h && ent) pluMeta[zkey].frac = ent.length > 1 ? ent[1] : "";
          } else {
            pluMeta[zkey][colName] = lookup[zkey] || "";
          }
        }
      }
      for (zkey in pluMeta) {
        for (d = 1; d <= 31; d++) {
          colName = cfg.dayPrefix + dd2(d);
          if (pluMeta[zkey][colName] === undefined) pluMeta[zkey][colName] = "";
        }
      }
      env.log("   \u2713 " + filesReadCount + " file dibaca, kolom " + cfg.dayPrefix + " terisi (" + secsSince(tStart) + "s)");

      /* STEP 6: simpan tabel (keterangan masih kosong - sama seperti Python) */
      step(6, "Menyimpan tabel " + cfg.tabelLabel + " ke " + dataDir + "\\" + cfg.tableCsv + "...");
      env.log("   \u2713 Tabel " + cfg.tabelLabel + ": " + api.num(pluOrder.length) + " baris tersimpan");

      /* STEP 7: H-1 */
      step(7, "Filter perubahan " + (modKey === "kdsb" ? "kdsb" : "minor") + ": h-1=" + prevCol + " vs h=" + hCol + "...");
      if (prevInPrevMonth) {
        var prevFolderName2 = api.folderBulan(prevDate);
        var prevPath2 = api.pathPrd(prevDate, outDir);
        env.log("   h=01 -> h-1 di bulan sebelumnya: " + prevFolderName2 + "/prd" + dd2(prevDD) + ".csv");
        if (!(await env.source.dirExists(outDir + "\\" + prevFolderName2))) throw new Error("Folder h-1 tidak ditemukan: " + outDir + "\\" + prevFolderName2 + "\nJalankan proses LINE00 untuk bulan sebelumnya terlebih dahulu.");
        var prevList2 = await env.source.listMonth(outDir, prevFolderName2);
        var prevObj2 = prevList2 && prevList2.files ? prevList2.files[prevDD] : null;
        if (!prevObj2) throw new Error("File h-1 tidak ditemukan: " + prevPath2 + "\nJalankan proses LINE00 untuk tanggal " + api.fmtTgl(prevDate) + " terlebih dahulu.");
        var prevText2;
        try { prevText2 = await prevObj2.get(); }
        catch (e) { throw new Error("Gagal baca file h-1 (" + prevPath2 + "): " + e.message); }
        var pp2 = api.readCsvAuto(prevText2, prevObj2.name);
        var pPlu = api.findCol(pp2.headers, KANDIDAT_H.plu);
        var pVal = api.findCol(pp2.headers, modKey === "kdsb" ? KANDIDAT_H.kdsb : KANDIDAT_H.minor);
        if (!pPlu || !pVal) throw new Error("File h-1 " + api.baseName(prevPath2) + " tidak punya kolom plu/" + (modKey === "kdsb" ? "kdsb" : "minor_toko") + ". Jalankan ulang proses Line00 untuk tanggal " + api.fmtTgl(prevDate) + ".");
        var prevDict2 = {};
        for (i = 0; i < pp2.rows.length; i++) {
          var pr2 = pp2.rows[i];
          var pk2 = api.normPlu(pr2[pPlu]);
          if (!pk2 || (pk2 in prevDict2)) continue;
          prevDict2[pk2] = api.NStr(pr2[pVal]);
        }
        getPrev = function (k) { return prevDict2[k] || ""; };
      } else {
        getPrev = function (k) { return pluMeta[k] ? (pluMeta[k][prevCol] || "") : ""; };
      }
    }

    /* ====== filter perubahan + baris final ====== */
    var equalFn = modKey === "frac" ? api.fracEqual : (modKey === "kdsb" ? api.kdsbEqual : api.minorEqual);
    var finalRows = [], sameCount = 0, tdkCount = 0;
    var ketBreakdown = { "Normal": 0, "Pindah Bulky Karton": 0, "Pindah Frac": 0, "Perubahan Minor": 0 };
    for (i = 0; i < pluOrder.length; i++) {
      var mkey = pluOrder[i];
      meta = pluMeta[mkey];
      var vH = meta[hCol] || "";
      var vPrev = getPrev(mkey);
      if (equalFn(vPrev, vH)) { sameCount++; continue; }
      var typeVal = api.NStr(meta.type).trim().toUpperCase();
      if (typeVal === "TDKPICK") { tdkCount++; continue; }
      var ket;
      if (cfg.rules) {
        ket = api.ketMinor(vH, meta.frac || "", meta.type);
        ketBreakdown[ket] = (ketBreakdown[ket] || 0) + 1;
      } else {
        ket = cfg.ketFixed;
      }
      var outRow = {};
      for (var b = 0; b < cfg.hasilBase.length; b++) {
        var bc = cfg.hasilBase[b];
        outRow[bc] = (bc === "frac") ? (meta.frac || "") : (meta[bc] !== undefined ? meta[bc] : "");
      }
      outRow[prevCol] = vPrev;
      outRow[hCol] = vH;
      outRow.keterangan = ket;
      finalRows.push(outRow);
    }
    if (modKey === "frac") {
      env.log("   Dihapus karena frac sama : " + api.num(sameCount));
      env.log("   Dihapus karena TDKPICK  : " + api.num(tdkCount));
      env.log("   Baris final perubahan   : " + api.num(finalRows.length));
    } else if (modKey === "kdsb") {
      env.log("   Dihapus karena kdsb sama: " + api.num(sameCount));
      env.log("   Dihapus karena TDKPICK  : " + api.num(tdkCount));
      env.log("   Baris final perubahan   : " + api.num(finalRows.length));
    } else {
      env.log("   Dihapus karena minor sama: " + api.num(sameCount));
      env.log("   Dihapus karena TDKPICK  : " + api.num(tdkCount));
      env.log("   Baris final perubahan   : " + api.num(finalRows.length));
      env.log("   Keterangan breakdown    : Normal=" + ketBreakdown["Normal"] + ", Pindah Bulky Karton=" + ketBreakdown["Pindah Bulky Karton"] + ", Pindah Frac=" + ketBreakdown["Pindah Frac"] + ", Lainnya=" + ketBreakdown["Perubahan Minor"]);
    }

    /* ====== STEP 9: simpan hasil CSV ====== */
    var hasilCols = cfg.hasilBase.concat([prevCol, hCol, "keterangan"]);
    var hasilLines = [api.csvLine(hasilCols)];
    for (i = 0; i < finalRows.length; i++) {
      var fr2 = {};
      for (var hc = 0; hc < hasilCols.length; hc++) fr2[hasilCols[hc]] = finalRows[i][hasilCols[hc]] !== undefined ? finalRows[i][hasilCols[hc]] : "";
      if (cfg.hasilFmt && cfg.hasilFmt.lpp) fr2.lpp = api.fmtLpp(fr2.lpp);
      if (cfg.hasilFmt && cfg.hasilFmt.frac) fr2.frac = fmtNumMaybe(fr2.frac);
      if (cfg.hasilFmt && cfg.hasilFmt.days) {
        fr2[prevCol] = fmtNumMaybe(fr2[prevCol]);
        fr2[hCol] = fmtNumMaybe(fr2[hCol]);
      }
      var arr = [];
      for (hc = 0; hc < hasilCols.length; hc++) arr.push(fr2[hasilCols[hc]]);
      hasilLines.push(api.csvLine(arr));
    }
    var hasilCsv = api.csvJoin(hasilLines);
    /* v1.92: laporan HASIL (Perubahan *.csv) disimpan ke FOLDER DATA\\laporan\\
       (satu folder bersama KKSO & EXPDATE); History_*.xlsx TETAP di output\\ */
    step(9, "Menyimpan " + lapDir + "\\" + cfg.hasilCsv + "...");
    env.log("   \u2713 Tersimpan: " + lapDir + "\\" + cfg.hasilCsv + " (" + api.num(finalRows.length) + " baris)");

    /* ====== tabel CSV (data\*.csv) - keterangan kondisi saat ini ====== */
    var tableCols = cfg.tableBase.concat(dayCols(cfg.dayPrefix), ["keterangan"]);
    var tableLines = [api.csvLine(tableCols)];
    for (i = 0; i < pluOrder.length; i++) {
      meta = pluMeta[pluOrder[i]];
      var tarr = [];
      for (var tc = 0; tc < tableCols.length; tc++) {
        var cn = tableCols[tc];
        var v = meta[cn];
        if (v === undefined || v === null) v = "";
        if (cfg.tableFmt) {
          if (cn === "lpp" && cfg.tableFmt.lpp) v = api.fmtLpp(v);
          if (cn === "frac" && cfg.tableFmt.frac) v = fmtNumMaybe(v);
        }
        tarr.push(v);
      }
      tableLines.push(api.csvLine(tarr));
    }
    var tableCsv = api.csvJoin(tableLines);

    /* ====== STEP 10: history xlsx (keterangan diisi utk kdsb/minor) ====== */
    if (modKey === "kdsb" || modKey === "minor") {
      for (i = 0; i < pluOrder.length; i++) {
        meta = pluMeta[pluOrder[i]];
        if (!equalFn(meta[hCol] || "", getPrev(pluOrder[i]))) {
          if (api.NStr(meta.type).trim().toUpperCase() !== "TDKPICK") {
            meta.keterangan = cfg.rules ? api.ketMinor(meta[hCol] || "", meta.frac || "", meta.type) : cfg.ketFixed;
          }
        }
      }
    }
    step(10, "Menyimpan history lengkap ke " + outDir + "\\" + cfg.historyXlsx + "...");
    var xrows = [];
    for (i = 0; i < pluOrder.length; i++) {
      meta = pluMeta[pluOrder[i]];
      var xr = [];
      for (var xc = 0; xc < tableCols.length; xc++) {
        cn = tableCols[xc];
        v = meta[cn];
        /* Python menulis xlsx dari plu_meta LANGSUNG (tanpa _fmt_number) */
        if (v === undefined || v === null) v = "";
        xr.push(v);
      }
      xrows.push(xr);
    }
    var xlsxBytes = api.buildXlsx(tableCols, xrows);
    env.log("   \u2713 Tersimpan: " + outDir + "\\" + cfg.historyXlsx + " (" + api.num(pluOrder.length) + " baris)");

    var total = secsSince(tStart);
    env.log("");
    env.log("\u2705 Proses selesai dalam " + total + " detik!");

    var outputs = [
      { name: cfg.tableCsv, path: dataDir + "\\" + cfg.tableCsv, data: tableCsv },
      { name: cfg.hasilCsv, path: lapDir + "\\" + cfg.hasilCsv, data: hasilCsv },
      { name: cfg.historyXlsx, path: outDir + "\\" + cfg.historyXlsx, data: xlsxBytes, bin: true, mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" }
    ];
    var saved = await api.saveOutputs(outputs, env.log);

    return {
      files_read: filesReadCount,
      missing_days: missingDays, plu_count: pluOrder.length,
      same_count: sameCount, tdkpick_count: tdkCount, final_count: finalRows.length,
      keterangan_breakdown: ketBreakdown,
      h_col: hCol, prev_col: prevCol, prev_in_prev_month: prevInPrevMonth,
      table_path: dataDir + "\\" + cfg.tableCsv,
      hasil_path: lapDir + "\\" + cfg.hasilCsv,
      history_path: outDir + "\\" + cfg.historyXlsx,
      total_time: total, saved: saved,
      files: {
        [cfg.tableCsv]: tableCsv, [cfg.hasilCsv]: hasilCsv,
        [cfg.historyXlsx]: xlsxBytes
      }
    };
  };
})();

</script>
<script>
/* ====== UI GLUE CONVERT (FINAL 10) ====== */
(function () {
  var api = CP;
  function $(id) { return document.getElementById(id); }
  function esc(v) { return String(v === null || v === undefined ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function pad(n) { return n < 10 ? "0" + n : "" + n; }
  function dd2(n) { return n < 10 ? "0" + n : "" + n; }
  var PRD_RE = /^prd(\d{2})\.csv$/i;

  var PREFIX = { line00: "cp00", frac: "cpFr", kdsb: "cpKd", minor: "cpMn" };
  var st = {
    line00: { minor: null, lpp: null, hrgbeli: null, running: false },
    frac: { custom: null, customRootKey: null, files: null, minor: null, running: false },
    kdsb: { custom: null, customRootKey: null, files: null, running: false },
    minor: { custom: null, customRootKey: null, files: null, running: false }
  };
  api.st = st;

  /* ---------- modal ---------- */
  api.showModal = function (title, html, buttons) {
    return new Promise(function (res) {
      $("cpModalTitle").textContent = title;
      $("cpModalBody").innerHTML = html;
      var box = $("cpModalBtns");
      box.innerHTML = "";
      buttons.forEach(function (b) {
        var el = document.createElement("button");
        el.className = b.cls || "secondary";
        el.textContent = b.label;
        el.onclick = function () { $("cpModal").style.display = "none"; res(b.value); };
        box.appendChild(el);
      });
      $("cpModal").style.display = "flex";
    });
  };
  function alertCp(msg) {
    api.showModal("Informasi", esc(msg).replace(/\n/g, "<br>"), [{ label: "OK", value: true, cls: "primary" }]);
  }
  api.alertCp = alertCp;

  /* ---------- log / progress / status ---------- */
  function mkLog(prefix) {
    return function (msg) {
      var el = $(prefix + "Log");
      if (!el) return;
      var d = new Date();
      var div = document.createElement("div");
      div.textContent = "[" + pad(d.getHours()) + ":" + pad(d.getMinutes()) + ":" + pad(d.getSeconds()) + "] " + msg;
      el.appendChild(div);
      el.scrollTop = el.scrollHeight;
    };
  }
  function mkProg(prefix) {
    return function (done, total, label) {
      var pct = Math.floor(done / total * 100);
      var bar = $(prefix + "Bar");
      if (bar) bar.style.width = pct + "%";
      var s = $(prefix + "Step");
      if (s) s.textContent = pct + "% - " + label;
    };
  }
  function clearLog(prefix) { var el = $(prefix + "Log"); if (el) el.innerHTML = ""; }
  function setStat(id, msg, cls) { var el = $(id); if (el) { el.textContent = msg; el.className = "cpStat" + (cls ? " " + cls : ""); } }
  function showSummary(prefix, lines) {
    var el = $(prefix + "Summary");
    if (!el) return;
    el.style.display = "block";
    el.innerHTML = lines.map(function (l) { return "<div>" + esc(l) + "</div>"; }).join("");
  }

  /* ---------- keterangan dari line00.csv ---------- */
  function ketFromLine00Text(text) {
    var out = {};
    try {
      var parsed = api.readCsvAuto(text, "line00.csv");
      var pluCol = api.findCol(parsed.headers, ["PLU"]);
      var ketCol = api.findCol(parsed.headers, ["KETERANGAN", "KET"]);
      if (!pluCol || !ketCol) return out;
      for (var i = 0; i < parsed.rows.length; i++) {
        var raw = api.NStr(parsed.rows[i][pluCol]).trim();
        if (!raw) continue;
        var k = api.normPlu(raw);
        var ket = api.NStr(parsed.rows[i][ketCol]).trim();
        if (k && !(k in out)) out[k] = ket;
      }
    } catch (e) {}
    return out;
  }

  /* ---------- sumber prdDD: EXE (filesystem) ---------- */
  function scanDirExe(dir) {
    return api.fs.listDir(dir).then(function (entries) {
      var files = {};
      var ps = [];
      for (var i = 0; i < entries.length; i++) {
        (function (e) {
          var name = e.name || "";
          if (e.type === "DIRECTORY") return;
          var m = PRD_RE.exec(name);
          if (!m) return;
          var dd = parseInt(m[1], 10);
          if (dd < 1 || dd > 31) return;
          var path = dir + "\\" + name;
          files[dd] = { name: name, path: path, get: function () { return api.fs.readText(path); } };
        })(entries[i]);
      }
      return files;
    });
  }
  function sourceExe() {
    return {
      kind: "exe",
      listMonth: async function (root, yymm) {
        var dir = root + "\\" + yymm;
        if (!(await api.fs.exists(dir))) return { exists: false, files: {} };
        return { exists: true, files: await scanDirExe(dir) };
      },
      listFlat: async function (dir) {
        if (!(await api.fs.exists(dir))) return { exists: false, files: {} };
        return { exists: true, files: await scanDirExe(dir) };
      },
      dirExists: async function (dir) { return await api.fs.exists(dir); },
      detectOldFolders: async function (outDir, tanggal) {
        try {
          var entries = await api.fs.listDir(outDir);
          var correct = api.folderBulan(tanggal), lama = [];
          for (var i = 0; i < entries.length; i++) {
            var e = entries[i];
            var name = e.name || "";
            if (!/^\d{4}$/.test(name) || name === correct) continue;
            if (e.type && e.type !== "DIRECTORY") continue;
            var back = parseInt(name.slice(2, 4), 10);
            if (back >= 1 && back <= 12) continue;
            lama.push(name);
          }
          return lama;
        } catch (e) { return []; }
      },
      readLine00Ket: async function () {
        var p = api.outDir() + "\\line00.csv";
        try {
          if (!(await api.fs.exists(p))) return {};
          return ketFromLine00Text(await api.fs.readText(p));
        } catch (e) { return {}; }
      }
    };
  }
  /* ---------- sumber prdDD: browser (input webkitdirectory) ---------- */
  function mkGetterFile(f) { return function () { return api.readFileText(f); }; }
  function sourceBrowser(fileList) {
    var files = Array.prototype.slice.call(fileList || []);
    return {
      kind: "browser",
      listMonth: async function (_root, yymm) {
        var found = {}, dirSeen = false;
        files.forEach(function (f) {
          var parts = (f.webkitRelativePath || f.name).split("/");
          if (parts.length >= 3 && parts[parts.length - 2] === yymm) {
            dirSeen = true;
            var m = PRD_RE.exec(parts[parts.length - 1]);
            if (m) {
              var dd = parseInt(m[1], 10);
              if (dd >= 1 && dd <= 31) found[dd] = { name: parts[parts.length - 1], get: mkGetterFile(f) };
            }
          }
        });
        return { exists: dirSeen, files: found };
      },
      listFlat: async function (dirLabel) {
        var found = {}, any = false;
        files.forEach(function (f) {
          var parts = (f.webkitRelativePath || f.name).split("/");
          if (parts.length === 2 && parts[0] === dirLabel) {
            any = true;
            var m = PRD_RE.exec(parts[1]);
            if (m) {
              var dd = parseInt(m[1], 10);
              if (dd >= 1 && dd <= 31) found[dd] = { name: parts[1], get: mkGetterFile(f) };
            }
          }
        });
        return { exists: any, files: found };
      },
      dirExists: async function (dirLabel) {
        var y = String(dirLabel).split(/[\\/]/).pop();
        var r = await this.listMonth("", y);
        return r.exists;
      },
      detectOldFolders: async function (_outDir, tanggal) {
        var correct = api.folderBulan(tanggal), lama = {}, seen = {};
        files.forEach(function (f) {
          var parts = (f.webkitRelativePath || f.name).split("/");
          if (parts.length >= 3) {
            var seg = parts[parts.length - 2];
            if (/^\d{4}$/.test(seg) && seg !== correct && !seen[seg]) {
              seen[seg] = 1;
              var back = parseInt(seg.slice(2, 4), 10);
              if (!(back >= 1 && back <= 12)) lama[seg] = 1;
            }
          }
        });
        return Object.keys(lama);
      },
      readLine00Ket: async function () {
        for (var i = 0; i < files.length; i++) {
          var parts = (files[i].webkitRelativePath || "").split("/");
          if (parts.length === 2 && parts[1] === "line00.csv") return ketFromLine00Text(await api.readFileText(files[i]));
        }
        return {};
      }
    };
  }
  function getSource(modKey) {
    if (st[modKey] && st[modKey].files) return sourceBrowser(st[modKey].files);
    if (api.mode === "folder") return sourceExe();
    return sourceBrowser(st[modKey].files || []);
  }

  /* ---------- update label folder + status H/H-1 ---------- */
  async function updateFolderUI(modKey) {
    var prefix = PREFIX[modKey];
    var s = st[modKey];
    var tgl = api.parseTanggal($(prefix + "Tgl").value);
    var labelEl = $(prefix + "Folder"), filesEl = $(prefix + "Files"), hEl = $(prefix + "H");
    if (!tgl) { if (labelEl) labelEl.textContent = ""; if (filesEl) filesEl.textContent = ""; if (hEl) hEl.textContent = ""; return; }
    var source = getSource(modKey);
    var custom = s.custom;
    var label, folderPath;
    if (custom) { label = "[CUSTOM] " + custom; folderPath = custom; }
    else { var y = api.folderBulan(tgl); folderPath = api.outDir() + "\\" + y; label = "[AUTO YYBLN] " + folderPath; }
    if (labelEl) labelEl.textContent = label;
    if (!filesEl) return;
    try {
      var list = custom ? await source.listFlat(custom) : await source.listMonth(api.outDir(), api.folderBulan(tgl));
      var dds = Object.keys((list && list.files) || {}).map(Number).sort(function (a, b) { return a - b; });
      if (dds.length) {
        var maxdd = dds[dds.length - 1], miss = [];
        for (var d = 1; d <= maxdd; d++) if (dds.indexOf(d) < 0) miss.push(dd2(d));
        var sum = "\u2713 " + dds.length + " file ditemukan (prd" + dd2(dds[0]) + "..prd" + dd2(maxdd) + ")";
        if (miss.length) sum += " | Tanggal kosong: " + miss.join(", ");
        filesEl.textContent = sum;
        filesEl.className = "cpStat";
      } else {
        filesEl.textContent = (list && list.exists) ? "\u2717 Tidak ada file prdDD.csv di folder" : "\u2717 Folder tidak ada - jalankan LINE00 dulu";
        filesEl.className = "cpStat err";
      }
    } catch (e) {
      filesEl.textContent = "\u2717 " + e.message;
      filesEl.className = "cpStat err";
    }
    if (hEl) {
      var prev = api.kemarin(tgl);
      var hPath = custom ? custom + "\\prd" + dd2(tgl.getDate()) + ".csv" : api.pathPrd(tgl, api.outDir());
      var h1Path;
      if (custom && api.folderBulan(prev) === api.folderBulan(tgl)) h1Path = custom + "\\prd" + dd2(prev.getDate()) + ".csv";
      else h1Path = api.pathPrd(prev, api.outDir());
      var hOk = false, h1Ok = false;
      try {
        if (source.kind === "exe") {
          hOk = await api.fs.exists(hPath);
          h1Ok = await api.fs.exists(h1Path);
        } else {
          var hl = custom ? await source.listFlat(custom) : await source.listMonth(api.outDir(), api.folderBulan(tgl));
          hOk = !!(hl.files && hl.files[tgl.getDate()]);
          if (custom && api.folderBulan(prev) === api.folderBulan(tgl)) h1Ok = !!(hl.files && hl.files[prev.getDate()]);
          else {
            var pl = await source.listMonth(api.outDir(), api.folderBulan(prev));
            h1Ok = !!(pl.files && pl.files[prev.getDate()]);
          }
        }
      } catch (e) {}
      hEl.textContent = "H  (" + api.fmtTgl(tgl) + "): " + (hOk ? "\u2713 ada" : "\u2717 tidak ada") + "  ->  " + hPath +
        "\nH-1(" + api.fmtTgl(prev) + "): " + (h1Ok ? "\u2713 ada" : "\u2717 tidak ada") + "  ->  " + h1Path;
    }
  }
  api.updateFolderUI = updateFolderUI;

  /* ---------- penyimpanan permanen pluline00/ketplu ---------- */
  function saveStores() {
    try {
      localStorage.setItem("js10_pluline00", api.pluline00Text());
      localStorage.setItem("js10_ketplu", api.ketpluText());
    } catch (e) {}
    if (api.mode === "folder") {
      api.fs.mkdirAll(api.dataDir()).then(function () {
        api.fs.writeText(api.dataDir() + "\\pluline00.csv", api.pluline00Text()).catch(function () {});
        api.fs.writeText(api.dataDir() + "\\ketplu.csv", api.ketpluText()).catch(function () {});
      }).catch(function () {});
    }
  }
  async function loadStores() {
    try {
      var p = localStorage.getItem("js10_pluline00");
      if (p) api.loadPluline00Text(p);
      var k = localStorage.getItem("js10_ketplu");
      if (k) api.loadKetpluText(k);
    } catch (e) {}
    if (api.mode === "folder") {
      try {
        var p1 = api.dataDir() + "\\pluline00.csv";
        if (await api.fs.exists(p1)) { api.pluline00 = {}; api.loadPluline00Text(await api.fs.readText(p1)); }
        var k1 = api.dataDir() + "\\ketplu.csv";
        if (await api.fs.exists(k1)) { api.ketplu = {}; api.loadKetpluText(await api.fs.readText(k1)); }
      } catch (e) {}
    }
    updateStoreCounts();
  }
  function updateStoreCounts() {
    setStat("cp00PluStat", Object.keys(api.pluline00).length + " PLU tersimpan", "dim");
    setStat("cp00KetStat", Object.keys(api.ketplu).length + " PLU tersimpan", "dim");
  }

  /* ---------- upload pluline00 / ketplu ---------- */
  async function uploadPluline00(file) {
    var text = await api.readFileText(file);
    var rows = api.parseCsv(text, api.detectDelim(text.slice(0, 8192)));
    if (!rows.length) { alertCp("File pluline00.csv kosong."); return; }
    var first = (rows[0] && rows[0].length) ? api.NStr(rows[0][0]).trim().toLowerCase() : "";
    var start = first === "plu" ? 1 : 0;
    var newDict = {};
    for (var i = start; i < rows.length; i++) {
      var r = rows[i];
      if (!r || !r.length) continue;
      var raw = api.NStr(r[0]).trim();
      if (!raw) continue;
      var k = api.normPlu(raw);
      if (k && !(k in newDict)) newDict[k] = raw;
    }
    var oldDict = api.pluline00;
    var finalDict, modeStr;
    if (Object.keys(oldDict).length && Object.keys(newDict).length) {
      var ans = await api.showModal("Pilih Mode",
        "Daftar lama: " + Object.keys(oldDict).length + " PLU<br>File baru  : " + Object.keys(newDict).length + " PLU<br><br>  TIMPA = ganti daftar lama<br>  GABUNG = tambahkan ke daftar lama (tanpa duplikat)<br>  BATAL = tidak jadi",
        [{ label: "Batal", value: null, cls: "secondary" }, { label: "Gabung", value: "gabung", cls: "secondary" }, { label: "Timpa", value: "timpa", cls: "primary" }]);
      if (ans === null) return;
      if (ans === "timpa") { finalDict = newDict; modeStr = "Timpa daftar lama"; }
      else {
        finalDict = {};
        for (var o in oldDict) finalDict[o] = oldDict[o];
        for (var n in newDict) finalDict[n] = newDict[n];
        modeStr = "Tambahkan ke daftar lama";
      }
    } else if (Object.keys(newDict).length) { finalDict = newDict; modeStr = "Simpan baru"; }
    else { alertCp("Tidak ada PLU di file upload."); return; }
    api.pluline00 = finalDict;
    saveStores(); updateStoreCounts();
    mkLog("cp00")("pluline00 " + modeStr + ": " + Object.keys(finalDict).length + " PLU tersimpan");
    alertCp("pluline00 " + modeStr + ".\nTotal: " + Object.keys(finalDict).length + " PLU");
  }
  async function uploadKetplu(file) {
    var text = await api.readFileText(file);
    var parsed = api.parseCsvDict(text, api.detectDelim(text.slice(0, 8192)));
    if (!parsed) { alertCp("File ketplu.csv tidak punya header."); return; }
    var pluCol = api.findCol(parsed.headers, ["PLU"]);
    var ketCol = api.findCol(parsed.headers, ["KETERANGAN", "KET"]);
    if (!pluCol) { alertCp("Kolom PLU tidak ditemukan di ketplu.csv."); return; }
    if (!ketCol) { alertCp("Kolom KETERANGAN tidak ditemukan di ketplu.csv."); return; }
    var newDict = {};
    for (var i = 0; i < parsed.rows.length; i++) {
      var raw = api.NStr(parsed.rows[i][pluCol]).trim();
      if (!raw) continue;
      var k = api.normPlu(raw);
      var ket = api.NStr(parsed.rows[i][ketCol]).trim();
      if (k && !(k in newDict)) newDict[k] = ket;
    }
    var oldDict = api.ketplu;
    var finalDict, modeStr;
    if (Object.keys(oldDict).length && Object.keys(newDict).length) {
      var ans = await api.showModal("Pilih Mode",
        "Daftar lama: " + Object.keys(oldDict).length + " PLU<br>File baru  : " + Object.keys(newDict).length + " PLU<br><br>  TIMPA = ganti daftar lama<br>  GABUNG = tambahkan/perbarui (PLU sama -> keterangan baru menimpa)<br>  BATAL = tidak jadi",
        [{ label: "Batal", value: null, cls: "secondary" }, { label: "Gabung", value: "gabung", cls: "secondary" }, { label: "Timpa", value: "timpa", cls: "primary" }]);
      if (ans === null) return;
      if (ans === "timpa") { finalDict = newDict; modeStr = "Timpa daftar lama"; }
      else {
        finalDict = {};
        for (var o in oldDict) finalDict[o] = oldDict[o];
        for (var n in newDict) finalDict[n] = newDict[n];
        modeStr = "Tambahkan/perbarui";
      }
    } else if (Object.keys(newDict).length) { finalDict = newDict; modeStr = "Simpan baru"; }
    else { alertCp("Tidak ada PLU di file upload."); return; }
    api.ketplu = finalDict;
    saveStores(); updateStoreCounts();
    mkLog("cp00")("ketplu " + modeStr + ": " + Object.keys(finalDict).length + " PLU tersimpan");
    alertCp("ketplu " + modeStr + ".\nTotal: " + Object.keys(finalDict).length + " PLU");
  }
  async function clearStores(which) {
    var store = which === "plu" ? api.pluline00 : api.ketplu;
    var n = Object.keys(store).length;
    if (!n) { alertCp(which === "plu" ? "Daftar pluline00 sudah kosong." : "Daftar ketplu sudah kosong."); return; }
    var ok = await api.showModal("Konfirmasi", "Hapus semua PLU di " + (which === "plu" ? "pluline00" : "ketplu") + " (" + n + " PLU)?",
      [{ label: "Batal", value: false, cls: "secondary" }, { label: "Hapus", value: true, cls: "danger" }]);
    if (!ok) return;
    if (which === "plu") api.pluline00 = {}; else api.ketplu = {};
    saveStores(); updateStoreCounts();
    mkLog("cp00")((which === "plu" ? "pluline00" : "ketplu") + " dikosongkan");
  }

  /* ---------- upload file input umum ---------- */
  function wireUpload(prefix, key, kind) {
    var input = $(prefix + key + "Input");
    var btn = $(prefix + key + "Btn");
    if (!input || !btn) return;
    btn.addEventListener("click", function () { input.click(); });
    input.addEventListener("change", async function () {
      var f = input.files && input.files[0];
      if (!f) return;
      try {
        var text = await api.readFileText(f);
        var parsed = api.readCsvAuto(text, f.name);
        var nm = $(prefix + key + "Name");
        if (nm) nm.textContent = f.name;
        if (kind === "line00") {
          st.line00[key.toLowerCase()] = { name: f.name, text: text };
          setStat(prefix + key + "Stat", "\u2713 " + api.num(parsed.rows.length) + " baris", "ok");
          /* SUMBER DATA feed */
          if (key === "Minor") api.sumberFeedMinor(parsed);
          if (key === "Lpp") api.sumberFeedLpp(parsed);
          if (api.sumber.desc && Object.keys(api.sumber.desc).length && api.sumber.qty && Object.keys(api.sumber.qty).length) api.sumber.loaded = true;
        } else {
          st.frac.minor = { name: f.name, text: text };
          var hasDesc = !!api.findCol(parsed.headers, ["DESKRIPSI", "DESC", "DESCRIPTION", "DESC2"]);
          setStat(prefix + key + "Stat", hasDesc ? ("\u2713 " + api.num(parsed.rows.length) + " baris - kolom deskripsi ditemukan") : ("\u26a0 " + api.num(parsed.rows.length) + " baris - kolom DESKRIPSI tidak ditemukan"), hasDesc ? "ok" : "err");
        }
      } catch (e) {
        setStat(prefix + key + "Stat", "\u2717 Error: " + e.message, "err");
      }
      input.value = "";
    });
  }

  /* ---------- folder pickers ---------- */
  function wireFolder(modKey) {
    var prefix = PREFIX[modKey];
    var pickBtn = $(prefix + "Pick");
    var autoBtn = $(prefix + "Auto");
    var input = $(prefix + "FolderInput");
    if (pickBtn) pickBtn.addEventListener("click", async function () {
      if (window.__NPB && window.__NPB.pick) { /* pemilih folder MILIK APLIKASI (bukan browse for folder browser) */
        try {
          /* v1.89: dialog SUMBER sungguhan (root "custom<N>"). Dulu tombol ini
             memanggil pick("src") yang membalas folder APLIKASI tanpa dialog —
             pengguna tidak pernah bisa memilih foldernya sendiri sehingga
             prdDD.csv tidak terbaca h-1/h walau filenya ada (laporan pengguna). */
          var h = await window.__NPB.pick("custom");
          var tag = "[SUMBER " + modKey.toUpperCase() + "] " + h.name;
          api.fs.roots[tag] = h;
          st[modKey].custom = tag; st[modKey].files = null;
          st[modKey].customRootKey = (h && h.root) || null;
          updateFolderUI(modKey);
        } catch (e) { if (!(e && e.name === "AbortError")) alertCp("Gagal pilih folder: " + (e.message || e)); }
      } else if (input) input.click();
    });
    if (input) input.addEventListener("change", function () {
      var fs = input.files;
      if (!fs || !fs.length) return;
      st[modKey].files = fs;
      st[modKey].custom = (fs[0].webkitRelativePath || "").split("/")[0] || null;
      st[modKey].customRootKey = null; /* upload browser: tanpa root host */
      updateFolderUI(modKey);
      input.value = "";
    });
    if (autoBtn) autoBtn.addEventListener("click", function () {
      st[modKey].custom = null;
      st[modKey].files = null;
      st[modKey].customRootKey = null; /* kembali ke AUTO YYBLN folder utama */
      updateFolderUI(modKey);
    });
    var tgl = $(prefix + "Tgl");
    if (tgl) tgl.addEventListener("input", function () { updateFolderUI(modKey); });
  }

  /* ---------- START: LINE00 ---------- */
  async function startLine00() {
    if (st.line00.running) return;
    var minor = st.line00.minor, lpp = st.line00.lpp, hrg = st.line00.hrgbeli;
    if (!minor) { alertCp("File Minor.csv belum dipilih atau tidak ditemukan."); return; }
    if (!lpp) { alertCp("File Lpp.csv belum dipilih atau tidak ditemukan."); return; }
    if (!hrg) { alertCp("File hrgbeli.csv belum dipilih atau tidak ditemukan."); return; }
    var tgl = api.parseTanggal($("cp00Tgl").value);
    if (!tgl) { alertCp("Tanggal tidak valid\nFormat: DD/MM/YYYY"); return; }
    var dd = dd2(tgl.getDate()), folderName = api.folderBulan(tgl);
    if (!(await api.ensureFolderReady())) return;
    var ok = await api.showModal("Konfirmasi",
      "Mulai proses LINE00?<br><br>Minor.csv: " + esc(minor.name) + "<br>Lpp.csv: " + esc(lpp.name) + "<br>hrgbeli.csv: " + esc(hrg.name) +
      "<br>Tanggal: " + esc(api.fmtTgl(tgl)) + "<br><br>Output:<br>- " + esc(api.updDir() + "\\prodmast.csv") + " (7 kolom)<br>- " +
      esc(api.updDir() + "\\prd" + dd + ".csv") + " (9 kolom: +frac +minor_toko)<br>- " +
      esc(api.outDir() + "\\line00.csv") + " (8 kolom + keterangan)<br>- " +
      esc(api.outDir() + "\\" + folderName + "\\prd" + dd + ".csv") + " (copy)",
      [{ label: "Batal", value: false, cls: "secondary" }, { label: "Mulai", value: true, cls: "primary" }]);
    if (!ok) return;
    st.line00.running = true;
    $("cp00Btn").disabled = true;
    $("cp00Bar").style.width = "0%";
    $("cp00Step").textContent = "Memulai...";
    clearLog("cp00");
    $("cp00Summary").style.display = "none";
    var log = mkLog("cp00"), prog = mkProg("cp00");
    try {
      var res = await api.processLine00({
        minor: minor, lpp: lpp, hrgbeli: hrg,
        pluline00Text: Object.keys(api.pluline00).length ? api.pluline00Text() : null,
        ketpluText: Object.keys(api.ketplu).length ? api.ketpluText() : null,
        tanggal: tgl, log: log, progress: prog
      });
      window.CP.lastLine00 = res;
      $("cp00Bar").style.width = "100%";
      $("cp00Step").textContent = "\u2713 Selesai";
      log("");
      log("=========================================");
      log("RINGKASAN HASIL");
      log("=========================================");
      log("Baris PRODMAST       : " + api.num(res.jumlah_baris_prodmast));
      log("Baris " + res.prddd_filename.padEnd(16) + ": " + api.num(res.prddd_baris));
      log("PLU unik di LPP      : " + api.num(res.jumlah_plu_unik_lpp));
      log("Lokasi cocok         : " + api.num(res.lokasi_cocok));
      log("Lokasi tidak cocok   : " + api.num(res.lokasi_tidak));
      log("KDSB cocok            : " + api.num(res.kdsb_cocok));
      log("KDSB tidak cocok     : " + api.num(res.kdsb_tidak));
      log("FRAC cocok           : " + api.num(res.frac_cocok));
      log("FRAC tidak cocok     : " + api.num(res.frac_tidak));
      log("MINOR_TOKO cocok     : " + api.num(res.minor_toko_cocok));
      log("MINOR_TOKO tidak    : " + api.num(res.minor_toko_tidak));
      log("Dihapus type != TDKP : " + api.num(res.type_hapus));
      log("Dihapus qty_lpp <= 0  : " + api.num(res.qty_hapus));
      log("Dihapus ptag R/N/F   : " + api.num(res.ptag_hapus));
      log("Dihapus PLU pluline00: " + api.num(res.plu_dihapus));
      log("Keterangan cocok     : " + api.num(res.ket_cocok));
      log("Keterangan tidak cocok: " + api.num(res.ket_tidak));
      log("Baris akhir line00   : " + api.num(res.baris_akhir));
      showSummary("cp00", [
        "Proses LINE00 selesai dalam " + res.total_time + " detik!",
        "Baris akhir di line00.csv: " + res.baris_akhir,
        res.prddd_filename + ": " + res.prddd_baris + " baris",
        "",
        "File tersimpan di:",
        "- " + api.updDir() + "\\prodmast.csv",
        "- " + api.outDir() + "\\line00.csv",
        "- " + api.updDir() + "\\" + res.prddd_filename,
        "- " + api.outDir() + "\\" + res.prddd_folder_name + "\\" + res.prddd_filename + " (copy)"
      ]);
    } catch (e) {
      st.line00.running = false;
      $("cp00Btn").disabled = false;
      $("cp00Bar").style.width = "0%";
      $("cp00Step").textContent = "\u2717 Error";
      log("ERROR: " + e.message);
      alertCp(e.message);
      return;
    }
    st.line00.running = false;
    $("cp00Btn").disabled = false;
  }

  /* ---------- START: PERUBAHAN ---------- */
  async function startPerubahan(modKey) {
    var s = st[modKey];
    if (s.running) return;
    var prefix = PREFIX[modKey];
    var cfg = api.MODS[modKey];
    var tgl = api.parseTanggal($(prefix + "Tgl").value);
    if (!tgl) { alertCp("Tanggal tidak valid.\nFormat: DD/MM/YYYY"); return; }
    if (!(await api.ensureFolderReady())) return;
    var folderLabel = s.custom ? "[CUSTOM] " + s.custom : "[AUTO YYBLN] " + api.outDir() + "\\" + api.folderBulan(tgl);
    var outInfo = cfg.hasilCsv + " + " + cfg.historyXlsx + " + " + cfg.tableCsv;
    var ok = await api.showModal("Konfirmasi",
      "Mulai proses " + cfg.judul + "?<br><br>Tanggal proses: " + esc(api.fmtTgl(tgl)) +
      "<br>Folder sumber: " + esc(folderLabel) +
      (modKey === "frac" ? ("<br>Minor.csv: " + (st.frac.minor ? "Ya (fallback deskripsi)" : "Tidak (pakai prdDD.csv saja)")) : "") +
      "<br><br>Output:<br>- " + esc(api.dataDir() + "\\" + cfg.tableCsv) + "<br>- " + esc(api.outDir() + "\\" + cfg.hasilCsv) + "<br>- " + esc(api.outDir() + "\\" + cfg.historyXlsx),
      [{ label: "Batal", value: false, cls: "secondary" }, { label: "Mulai", value: true, cls: "primary" }]);
    if (!ok) return;
    s.running = true;
    $(prefix + "Btn").disabled = true;
    $(prefix + "Bar").style.width = "0%";
    $(prefix + "Step").textContent = "Memulai...";
    clearLog(prefix);
    $(prefix + "Summary").style.display = "none";
    var log = mkLog(prefix), prog = mkProg(prefix);
    try {
      /* v1.80: mesin native PERUBAHAN (Rust) dicoba dulu di dalam exe;
         null -> lanjut mesin JS di bawah (browser biasa / exe lama) */
      var envP = {
        tanggal: tgl,
        folderMode: s.custom ? "custom" : "auto",
        customRoot: s.custom,
        customRootKey: s.customRootKey || null,
        minorText: modKey === "frac" && st.frac.minor ? st.frac.minor.text : null,
        minorName: modKey === "frac" && st.frac.minor ? st.frac.minor.name : null,
        source: getSource(modKey),
        log: log, progress: prog
      };
      /* v1.89: mesin native dicoba dulu kapan pun tersedia (prosesPerubahanHost
         memeriksa sendiri npb/host/folder — bila tak mempan ia balas null dan
         kita lanjut ke mesin JS; dulu gerbang api.mode memblokir halaman mode
         kompatibel padahal host bisa membaca folder utamanya). */
      var res = api.processPerubahanHost
        ? await api.processPerubahanHost(modKey, envP) : null;
      if (!res) res = await api.processPerubahan(modKey, envP);
      if (!window.CP.lastPerubahan) window.CP.lastPerubahan = {};
      window.CP.lastPerubahan[modKey] = res;
      $(prefix + "Bar").style.width = "100%";
      $(prefix + "Step").textContent = "\u2713 Selesai";
      var kb = res.keterangan_breakdown || {};
      showSummary(prefix, [
        "Proses " + cfg.judul + " selesai dalam " + res.total_time + " detik!",
        "File dibaca        : " + res.files_read,
        "PLU tabel          : " + res.plu_count,
        "Dihapus nilai sama : " + res.same_count,
        "Dihapus TDKPICK    : " + res.tdkpick_count,
        "Baris perubahan    : " + res.final_count
      ].concat(cfg.rules ? [
        "",
        "Keterangan breakdown:",
        "  - Normal             : " + (kb["Normal"] || 0),
        "  - Pindah Bulky Karton: " + (kb["Pindah Bulky Karton"] || 0),
        "  - Pindah Frac        : " + (kb["Pindah Frac"] || 0),
        "  - Lainnya            : " + (kb["Perubahan Minor"] || 0)
      ] : []).concat([
        "",
        "File tersimpan di:",
        "- " + res.table_path,
        "- " + res.hasil_path,
        "- " + res.history_path
      ]));
    } catch (e) {
      s.running = false;
      $(prefix + "Btn").disabled = false;
      $(prefix + "Bar").style.width = "0%";
      $(prefix + "Step").textContent = "\u2717 Gagal";
      log("ERROR: " + e.message);
      alertCp(e.message);
      return;
    }
    s.running = false;
    $(prefix + "Btn").disabled = false;
  }

  /* ---------- ekspos handler untuk onclick inline ---------- */
  window.cp00Start = startLine00;
  window.cpFrStart = function () { startPerubahan("frac"); };
  window.cpKdStart = function () { startPerubahan("kdsb"); };
  window.cpMnStart = function () { startPerubahan("minor"); };
  window.cp00PluUpload = function () { $("cp00PluInput").click(); };
  window.cp00KetUpload = function () { $("cp00KetInput").click(); };
  window.cp00PluClear = function () { clearStores("plu"); };
  window.cp00KetClear = function () { clearStores("ket"); };
  function updateAllFolders() { updateFolderUI("frac"); updateFolderUI("kdsb"); updateFolderUI("minor"); }

  /* ---------- init ---------- */
  function todayStr() {
    var d = new Date();
    return dd2(d.getDate()) + "/" + dd2(d.getMonth() + 1) + "/" + d.getFullYear();
  }
  /* ---------- bar FOLDER PENYIMPANAN HASIL di tiap tab convert ---------- */
  var BAR_SEC = ["cline00Module", "pfracModule", "pkdsbModule", "pminorModule"];
  function injectBars() {
    BAR_SEC.forEach(function (id) {
      var sec = $(id);
      if (!sec || sec.querySelector(".cpSaveBar")) return;
      /* v1.97: teks kecil .cpHint sudah dihapus dari layar (dibukukan ke
         CARA-KERJA-FITUR.txt) - bar penyimpanan kini disuntik tepat di
         bawah judul (h2) kartu fitur, posisinya sama seperti dulu. */
      var anchor = sec.querySelector(".cpHint") || sec.querySelector("h2");
      if (!anchor) return;
      anchor.insertAdjacentHTML("afterend",
        '<div class="cpPanel cpSaveBar"><div class="cpTitle">FOLDER PENYIMPANAN HASIL (dipilih sekali di halaman login — berlaku untuk semua fitur)</div>' +
        '<div class="cpRow"><span class="cpStat cpSaveStat" style="white-space:pre-wrap;flex:1"></span></div>' +
        '<div class="cpRow"><button class="cpBtn" data-act="test">UJI TULIS</button></div></div>');
    });
    document.addEventListener("click", function (ev) {
      var t = ev.target;
      if (!t || !t.getAttribute || !t.closest || !t.closest(".cpSaveBar")) return;
      var act = t.getAttribute("data-act");
      if (act === "test") { api.testWrite(); }
    });
  }
  var lastFolderKey = null;
  async function renderBars() {
    var s0 = await api.folderStatus(false), h = api._h(), txt, cls;
    if (s0.ok) { txt = "\u2713 Hasil disimpan ke folder: " + (h.name || "") + "\nSubfolder otomatis: update\\   output\\   data\\   laporan\\   (TIDAK ke folder Unduhan)"; cls = "ok"; }
    else { txt = "\u2717 " + s0.msg; cls = "err"; }
    var els = document.querySelectorAll(".cpSaveStat");
    for (var i = 0; i < els.length; i++) { els[i].textContent = txt; els[i].className = "cpStat cpSaveStat " + cls; }
    var key = (h ? h.name : "") + "|" + s0.kind;
    if (key !== lastFolderKey) { lastFolderKey = key; if (s0.ok) { try { await loadStores(); } catch (e) {} } updateAllFolders(); }
  }
  window.cpFolderChanged = function () { try { renderBars(); } catch (e) {} };

  api.uiInit = function () {
    injectBars();
    renderBars();
    ["cp00Tgl", "cpFrTgl", "cpKdTgl", "cpMnTgl"].forEach(function (id) { var el = $(id); if (el && !el.value) el.value = todayStr(); });
    wireUpload("cp00", "Minor", "line00");
    wireUpload("cp00", "Lpp", "line00");
    wireUpload("cp00", "Hrgbeli", "line00");
    wireUpload("cpFr", "Minor", "frac");
    ["frac", "kdsb", "minor"].forEach(function (m) { wireFolder(m); });
    var pluInput = $("cp00PluInput"), ketInput = $("cp00KetInput");
    if (pluInput) pluInput.addEventListener("change", async function () {
      var f = pluInput.files && pluInput.files[0];
      if (f) { try { await uploadPluline00(f); } catch (e) { alertCp("Gagal baca pluline00.csv:\n" + e.message); } }
      pluInput.value = "";
    });
    if (ketInput) ketInput.addEventListener("change", async function () {
      var f = ketInput.files && ketInput.files[0];
      if (f) { try { await uploadKetplu(f); } catch (e) { alertCp("Gagal baca ketplu.csv:\n" + e.message); } }
      ketInput.value = "";
    });
    loadStores();
    updateAllFolders();
    /* bungkus switchTab agar folder di-refresh saat tab perubahan dibuka */
    var origSwitch = window.switchTab;
    if (typeof origSwitch === "function") {
      window.switchTab = function (t) {
        try { return origSwitch.apply(this, arguments); }
        finally {
          if (t === "pfrac" || t === "pkdsb" || t === "pminor") {
            try { updateFolderUI({ pfrac: "frac", pkdsb: "kdsb", pminor: "minor" }[t]); } catch (e) {}
          }
        }
      };
    }
  };
})();

</script>
<script>
/* init fitur FINAL 10 */
try { CP.uiInit(); } catch (e) { try { console.warn('Init FINAL 10 dilewati:', e); } catch (e2) {} }
</script>
<script id="npbDpdDupModule">
/* ==================== NPB NYELL v1.31 — FITUR MONITORING ID DPD DOUBLE ====================
   Upload ListingPlanogram_*.csv lalu periksa ID_DPD PER LINE:
   1. Pemeriksaan dilakukan untuk setiap LINE secara terpisah (ID sama di LINE berbeda BUKAN double).
   2. LINE 00 tidak dibaca (v1.49) — seluruh baris ber-LINE "00" langsung dilewati.
   3. ID_DPD kosong TIDAK diberi nomor baru dan tetap kosong di hasil (status KOSONG).
   Revisi v1.51 (KOREKSI LOGIKA dari user — menggantikan revisi v1.50 yang salah):
   dasar urutan BUKAN ID_DPD, melainkan POSISI FISIK rak. Untuk setiap LINE:
   a. urutkan seluruh baris menurut RAK -> SHELF -> CELL -> SUBCELL TERKECIL -> TERBESAR
      (setiap kolom dibandingkan sebagai angka bila murni angka: 2 < 10 < 100);
   b. lalu ID_DPD dicek MENGIKUTI urutan fisik tersebut: ID_DPD setiap baris harus
      LEBIH BESAR dari ID_DPD baris terisi sebelumnya pada LINE yang sama;
   c. ID_DPD sama dengan ID lain di LINE yang sama -> status DOUBLE (semua barisnya);
   d. ID_DPD lebih kecil dari ID baris terisi sebelumnya -> status TIDAK URUT
      (ditampilkan beserta ID_DPD & posisi baris sebelumnya);
   e. ID_DPD kosong tetap kosong (KOSONG), tidak memutus rantai perbandingan;
   f. tabel hasil & semua CSV (BERMASALAH & MONITORING) urut LINE -> RAK -> SHELF ->
      CELL -> SUBCELL; ringkasan per LINE menampilkan jumlah TIDAK URUT per LINE.
   Revisi v1.52 (user: TAMBAHKAN HASIL LOGIKA TERSEBUT BERUPA ID DPD YANG SEHARUSNYA):
   g. kolom baru ID_DPD SEHARUSNYA pada tabel hasil & semua CSV: seluruh ID_DPD pada
      LINE diurutkan TERKECIL -> TERBESAR, lalu ditempatkan mengikuti urutan fisik
      RAK -> SHELF -> CELL -> SUBCELL (baris fisik ke-k mendapat ID terkecil ke-k);
   h. bila urutan file sudah benar, SEHARUSNYA = ID_DPD aktual (kolom jadi bukti);
      nilai berbeda (merah) = ID_DPD baris itu harus digeser/diubah;
   i. CSV BERMASALAH & filter "HANYA BERMASALAH" ikut menyertakan baris OK yang
      ID_DPD-nya harus digeser (SEHARUSNYA != ID_DPD) agar perbaikan lengkap;
   j. statistik baru: Baris ID != SEHARUSNYA (+ jumlah per LINE di ringkasan).
   Revisi v1.53 (user: ADA LINE YANG ID DPD NYA BENAR MALAH STATUS TIDAK URUT):
   k. pembanding lokasi & ID diganti NATURAL SORT: angka sebagai angka (2 < 10),
      kode alfanumerik potong per potongan (R2 < R10, 1A < 1B), desimal sebagai
      angka (1.5 < 2.5 < 10.5), nilai kosong dianggap TERKECIL (paling depan);
   l. baris di lokasi fisik yang SAMA (RAK-SHELF-CELL-SUBCELL identik) tidak
      disandingkan dalam rantai ID (urutan antar mereka tidak dinilai);
   m. PENGAMAN ANTI SALAH TANDAI: bila urutan baris pada FILE untuk LINE tsb sudah
      ID_DPD naik terus (antar lokasi berbeda), LINE dianggap BENAR — tanpa TIDAK
      URUT, SEHARUSNYA = ID_DPD aktual. Mencegah salah tandai ketika urutan file
      sudah benar tetapi sort lokasi menghasilkan urutan yang berbeda.
   Revisi v1.54 (user: PADA CSV MONITORING SEMUA BARIS YANG STATUS TIDAK SESUAI
   MALAH OK — DATA JADI TIDAK VALID; PERBAIKI AGAR VALID DGN CARA KERJA LOGIKA SISTEM):
   n. PENGAMAN fileOk v1.53 DIHAPUS: urutan baris pada FILE tidak lagi membenarkan
      LINE — ID_DPD hampir selalu diberikan mengikuti urutan baris file, jadi
      pengaman itu mematikan pemeriksaan (baris salah urut secara fisik ikut
      berstatus OK, CSV MONITORING tidak valid). Cek TIDAK URUT & SEHARUSNYA
      kembali MURNI mengikuti urutan fisik RAK->SHELF->CELL->SUBCELL semua LINE;
   o. pengecualian v1.53 TETAP berlaku: baris di lokasi fisik SAMA tidak
      disandingkan (urutan antar mereka tidak dinilai);
   p. STATUS BARU "GESER ID": baris yang ID_DPD-nya harus digeser (ID_DPD !=
      ID_DPD SEHARUSNYA) tetapi tidak merusak rantai naik berstatus GESER ID,
      BUKAN OK — tidak ada lagi baris bermasalah berstatus OK di CSV MONITORING;
   q. urutan status: DOUBLE > TIDAK URUT > GESER ID > OK; CSV BERMASALAH &
      filter HANYA BERMASALAH memuat ketiganya.
   Revisi v1.55 (user: PADA HASIL ID DPD YANG TIDAK SESUAI BERIKAN JUGA HASIL
   YANG DIMANA LINE, RAK, SHELF, DLL MANA YANG BENAR UNTUK DIROLLING — MIS.
   RAK 1 DAN 2 INI TIDAK SESUAI TAPI COCOK UNTUK DIROLLING):
   r. kolom baru SARAN ROLING (tabel & semua CSV, setelah ID_DPD SEHARUSNYA):
      untuk setiap baris yg ID_DPD != ID_DPD SEHARUSNYA, sistem mencari lokasi
      (LINE sama) yg SAAT INI memegang ID_DPD yg seharusnya ada di baris tsb —
      itulah MITRA ROLING-nya; saran berisi LINE & RAK/SHELF/CELL/SUBCELL
      mitra + jenis roling, sehingga user tahu lokasi mana yg saling ditukar;
   s. TUKAR = tukar langsung 2 lokasi: mitra juga membutuhkan ID baris ini,
      saling bertukar & keduanya langsung benar (mis. RAK 1 <-> RAK 2);
      PUTAR = ikut rantai putar ID antar 3+ lokasi (bukan tukar langsung);
      PERIKSA (jarang) = ID yg dibutuhkan sedang dipakai baris OK — indikasi
      DOUBLE, selesaikan dgn memberi ID baru;
   t. mitra dipilih dari pemegang ID yg dibutuhkan dgn prioritas: ikut salah
      urut & saling lengkap (TUKAR) > ikut salah urut (PUTAR) > lainnya;
      baris di lokasi fisik SAMA (RAK-SHELF-CELL-SUBCELL identik) & ID kosong
      tidak pernah diusulkan sbg mitra; status baris TIDAK berubah oleh saran;
   u. statistik baru: baris dgn saran roling + jumlah tukar langsung (kolom
      baru "Saran Roling" di ringkasan per LINE, info & pesan selesai proses).
   Revisi v1.56 (user: UNTUK HASIL REKOMENDASI ID DPD ROLLING BERIKAN
   LINE, RAK, SHELF SEPERTI INI SAJA 09.01.1.02 AGAR LEBIH MUDAH DICARI):
   w. teks SARAN ROLING kini memakai KODE LOKASI ringkas berupa nilai mentah
      LINE.RAK.SHELF.CELL(.SUBCELL) dipisah titik — persis gaya label rak
      (mis. 09.01.1.02) — mudah dibaca, disalin & dicari (Ctrl+F) di rak:
      TUKAR  : "ROLING 09.01.1.02 (TUKAR ID 3 ↔ 1 — tukar langsung, keduanya langsung benar)"
      PUTAR  : "ROLING 09.01.2.02 (PUTAR ID — ikut rantai putar ID ...)"
      PERIKSA: "ROLING 09.01.1.02 (PERIKSA — ID dibutuhkan sedang dipakai baris OK ...)"
      SUBCELL kosong tidak menambah segmen (kode jadi 4 angka, tanpa titik
      ganda); format tabel & kolom SARAN_ROLING semua CSV ikut berubah.
   Revisi v1.59 (user: TAMBAHKAN HASIL DARI FITUR ID DOUBLE — PILIHAN ID DPD
   KOSONG DARI SEMUA LINE KECUALI LINE 90,91,92,93,00(0)):
   x. pilihan baru pada filter status: "HANYA KOSONG (TANPA LINE 90,91,92,93,00)"
      — tabel hasil hanya menampilkan baris ID_DPD kosong dari LINE di luar
      90/91/92/93/00(0);
   y. tombol & CSV baru "CSV ID KOSONG (TANPA 90-93 & 00)": seluruh baris ID_DPD
      kosong dari SEMUA LINE KECUALI LINE 90, 91, 92, 93 & 00(0) — pencocokan
      LINE dinormalisasi angka (bentuk "00", "0" dsb. sama-sama dikecualikan);
      urut LINE -> RAK -> SHELF -> CELL -> SUBCELL, format kolom sama dengan
      CSV lain (+STATUS_DPD, ID_DPD_SEHARUSNYA, SARAN_ROLING, JML_DOUBLE,
      KET_URUT, BARIS_FILE);
   z. statistik baru: kartu & pesan jumlah ID_DPD kosong di luar LINE 90-93 & 00.
      Pengecualian HANYA berlaku pada pilihan ID KOSONG ini — LINE 90-93 & 00
      tetap diperiksa normal pada semua hasil lain (BERMASALAH, MONITORING,
      ringkasan per LINE, filter LINE).
   Revisi v1.60 (user: SKIP JUGA LINE 95,96,99):
   aa. daftar LINE yang dikecualikan dari pilihan ID DPD KOSONG diperluas menjadi
       90, 91, 92, 93, 95, 96, 99 & 00(0) (konstanta EXCL_KOSONG_LINES); teks
       pilihan filter, tombol CSV, kartu statistik & pesan selesai proses ikut
       diubah. Perilaku lain TIDAK berubah — LINE 95/96/99 tetap diperiksa
       normal di hasil lain (BERMASALAH, MONITORING, ringkasan per LINE).
   ======================================================================================== */
(function () {
  "use strict";
  if (window.__NPB_DPDDUP__) return;
  window.__NPB_DPDDUP__ = true;
  var $ = function (id) { return document.getElementById(id); };

  var state = {
    header: [],        /* header asli file */
    items: [],         /* hasil monitoring: {row, fileRow, line, id, key, status, count, note, pos, shouldId, shouldSame, shouldKobj, roling:{with,type}} urut LINE asc -> RAK -> SHELF -> CELL -> SUBCELL (urutan fisik) */
    lineStats: [],     /* ringkasan per LINE */
    fileName: "",
    stats: { total: 0, filled: 0, empty: 0, emptyExc: 0, lines: 0, dupIds: 0, dupRows: 0, dupLines: 0, urutRows: 0, urutLines: 0, badLines: 0, shouldRows: 0, shouldLines: 0, skip00: 0, rolingRows: 0, rolingTukar: 0 },
    ci: {}
  };

  function esc(v) { return String(v == null ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }

  function detectDelim(firstLine) {
    return firstLine.split(";").length > firstLine.split(",").length ? ";" : ",";
  }
  function parseText(text) {
    if (text.charCodeAt(0) === 0xFEFF) text = text.slice(1);
    var nl = text.indexOf("\n");
    var first = (nl < 0 ? text : text.slice(0, nl)).replace(/\r$/, "");
    var delim = detectDelim(first);
    if (typeof parseCSV === "function") return parseCSV(text, delim);
    var rows = [], row = [], field = "", quoted = false;
    for (var i = 0; i < text.length; i++) {
      var c = text[i];
      if (quoted) {
        if (c === '"') { if (text[i + 1] === '"') { field += '"'; i++; } else quoted = false; }
        else field += c;
      } else if (c === '"') quoted = true;
      else if (c === delim) { row.push(field); field = ""; }
      else if (c === "\n") {
        if (field.length && field.charCodeAt(field.length - 1) === 13) field = field.slice(0, -1);
        row.push(field); rows.push(row); row = []; field = "";
      } else field += c;
    }
    if (field !== "" || row.length) { row.push(field); rows.push(row); }
    return rows;
  }
  function findCol(header, names) {
    for (var j = 0; j < names.length; j++) {
      for (var i = 0; i < header.length; i++) {
        if (String(header[i] == null ? "" : header[i]).trim().toUpperCase() === names[j]) return i;
      }
    }
    return -1;
  }

  /* urutan LINE: angka dulu (sebagai angka), lalu huruf */
  function cmpLine(a, b) {
    var na = /^\d+$/.test(a), nb = /^\d+$/.test(b);
    if (na && nb) return parseInt(a, 10) - parseInt(b, 10);
    if (na !== nb) return na ? -1 : 1;
    a = a.toUpperCase(); b = b.toUpperCase();
    return a < b ? -1 : (a > b ? 1 : 0);
  }
  /* v1.59: LINE yang DIKECUALIKAN dari pilihan ID DPD KOSONG — permintaan user:
     semua LINE KECUALI 90, 91, 92, 93 & 00(0). Pencocokan LINE dinormalisasi
     angka ("90" = "090", "00" = "0"); LINE tidak murni angka tidak pernah
     dikecualikan. Pengecualian hanya berlaku pada pilihan ID KOSONG.
     v1.60: daftar diperluas — juga LINE 95, 96 & 99 (permintaan user). */
  var EXCL_KOSONG_LINES = [0, 90, 91, 92, 93, 95, 96, 99];   /* v1.60: LINE yang di-skip dari pilihan ID KOSONG */
  function exclLine(ln) {
    var s = String(ln == null ? "" : ln).trim();
    if (!/^\d+$/.test(s)) return false;
    return EXCL_KOSONG_LINES.indexOf(parseInt(s, 10)) !== -1;
  }
  /* kunci ID_DPD utk hitung double: angka murni dinormalisasi ("07" = "7") */
  function idKey(id) {
    if (/^\d+$/.test(id)) return { raw: id, num: true, n: parseInt(id, 10), k: "N" + parseInt(id, 10) };
    return { raw: id, num: false, n: 0, k: "T" + id.toUpperCase() };
  }
  /* v1.53: pembanding ID memakai urutan alami (angka sbg angka, kode alfanumerik) */
  function cmpId(a, b) { return cmpNat(a.raw, b.raw); }

  /* v1.53: pembanding ALAMI (natural sort) utk lokasi & ID — angka sebagai angka
     ("2" < "10"), kode alfanumerik potong per potongan ("R2" < "R10", "1A" < "1B"),
     desimal sebagai angka ("1.5" < "2.5" < "10.5"), nilai kosong = TERKECIL. */
  function natChunks(s) {
    var p = [], re = /\d+|\D+/g, m;
    while ((m = re.exec(s)) !== null) p.push(m[0]);
    return p;
  }
  function cmpNat(av, bv) {
    var a = String(av == null ? "" : av).trim(), b = String(bv == null ? "" : bv).trim();
    if (!a && !b) return 0;
    if (!a) return -1;                            /* kosong = terkecil (paling depan) */
    if (!b) return 1;
    var A = natChunks(a), B = natChunks(b), i, ca, cb, da, db, xa, xb;
    for (i = 0; i < A.length && i < B.length; i++) {
      ca = A[i]; cb = B[i];
      da = /^\d/.test(ca); db = /^\d/.test(cb);
      if (da && db) {
        xa = ca.replace(/^0+(?=\d)/, ""); xb = cb.replace(/^0+(?=\d)/, "");
        if (xa.length !== xb.length) return xa.length < xb.length ? -1 : 1;
        if (xa !== xb) return xa < xb ? -1 : 1;
      } else if (da !== db) {
        return da ? -1 : 1;                       /* angka dulu, lalu huruf */
      } else {
        ca = ca.toUpperCase(); cb = cb.toUpperCase();
        if (ca !== cb) return ca < cb ? -1 : 1;
      }
    }
    if (A.length !== B.length) return A.length < B.length ? -1 : 1;
    return 0;
  }
  /* posisi fisik: nilai mentah kolom (null = kolom tidak ada di header) */
  function posKey(v) { return String(v == null ? "" : v).trim(); }
  function cmpPos(a, b) {
    if (a == null && b == null) return 0;         /* kolom tidak ada di header */
    if (a == null) return 1;                      /* kolom tidak ada -> di belakang */
    if (b == null) return -1;
    return cmpNat(a, b);
  }
  /* v1.53: dua baris menempati lokasi fisik yang SAMA (keempat komponen sama) */
  function samePos(a, b) {
    return cmpPos(a.pos.rak, b.pos.rak) === 0 && cmpPos(a.pos.shelf, b.pos.shelf) === 0 &&
           cmpPos(a.pos.cell, b.pos.cell) === 0 && cmpPos(a.pos.sub, b.pos.sub) === 0;
  }
  /* urutan fisik dalam 1 LINE: RAK -> SHELF -> CELL -> SUBCELL terkecil -> terbesar, lalu baris file */
  function cmpPosItem(a, b) {
    var c = cmpPos(a.pos.rak, b.pos.rak); if (c) return c;
    c = cmpPos(a.pos.shelf, b.pos.shelf); if (c) return c;
    c = cmpPos(a.pos.cell, b.pos.cell); if (c) return c;
    c = cmpPos(a.pos.sub, b.pos.sub); if (c) return c;
    return (a.fileRow || 0) - (b.fileRow || 0);
  }
  function posText(ci, r, sep) {
    var parts = [];
    if (ci.rak >= 0) parts.push("RAK " + String(r[ci.rak] == null ? "" : r[ci.rak]).trim());
    if (ci.shelf >= 0) parts.push("SHELF " + String(r[ci.shelf] == null ? "" : r[ci.shelf]).trim());
    if (ci.cell >= 0) parts.push("CELL " + String(r[ci.cell] == null ? "" : r[ci.cell]).trim());
    if (ci.sub >= 0) parts.push("SUBCELL " + String(r[ci.sub] == null ? "" : r[ci.sub]).trim());
    return parts.join(sep || " ");
  }
  /* v1.56: KODE LOKASI ringkas "LINE.RAK.SHELF.CELL(.SUBCELL)" — nilai MENTAH
     kolom dipisah titik (mis. 09.01.1.02), persis gaya label rak agar lokasi
     mitra roling mudah dicari. SUBCELL kosong tidak menambah segmen; segmen
     kosong lain ikut terbuang agar tidak ada titik ganda. */
  function locCode(ci, r) {
    function seg(idx) { return idx >= 0 ? String(r[idx] == null ? "" : r[idx]).trim() : ""; }
    var parts = [seg(ci.line)];
    parts.push(seg(ci.rak));
    parts.push(seg(ci.shelf));
    parts.push(seg(ci.cell));
    if (ci.sub >= 0) parts.push(seg(ci.sub));
    return parts.filter(function (p) { return p !== ""; }).join(".");
  }

  function process(text, fileName) {
    var rows = parseText(text);
    if (!rows.length) throw new Error("File CSV kosong / tidak terbaca.");
    var header = rows[0].map(function (h) { return String(h == null ? "" : h).trim(); });
    var ci = {
      line: findCol(header, ["LINE"]), rak: findCol(header, ["RAK"]), shelf: findCol(header, ["SHELF"]),
      cell: findCol(header, ["CELL"]), sub: findCol(header, ["SUBCELL"]), plu: findCol(header, ["PLU", "KODE_PLU", "PLU_CODE"]),
      nama: findCol(header, ["NAMA"]), iddpd: findCol(header, ["ID_DPD", "IDDPD", "ID DPD"])
    };
    if (ci.line < 0 || ci.iddpd < 0) {
      throw new Error("Kolom wajib tidak ditemukan. Header harus memiliki LINE dan ID_DPD. Ditemukan: " + header.join(", "));
    }
    var byLine = {}, total = 0, skip00 = 0;
    for (var i = 1; i < rows.length; i++) {
      var r = rows[i].slice();
      var blank = true;
      for (var q = 0; q < r.length; q++) if (String(r[q] == null ? "" : r[q]).trim() !== "") { blank = false; break; }
      if (blank) continue;
      while (r.length < header.length) r.push("");
      var line = String(r[ci.line] == null ? "" : r[ci.line]).trim();
      if (line === "00") { skip00++; continue; }   /* v1.49: LINE 00 tidak dibaca — langsung dilewati */
      var id = String(r[ci.iddpd] == null ? "" : r[ci.iddpd]).trim();   /* hanya dibaca; TIDAK pernah diisi/diubah */
      var it = { row: r, fileRow: i + 1, line: line, id: id, status: "", count: 0, note: "",
                 pos: { rak: ci.rak >= 0 ? posKey(r[ci.rak]) : null, shelf: ci.shelf >= 0 ? posKey(r[ci.shelf]) : null,
                        cell: ci.cell >= 0 ? posKey(r[ci.cell]) : null, sub: ci.sub >= 0 ? posKey(r[ci.sub]) : null } };
      if (id !== "") { var k = idKey(id); it.kobj = k; it.key = k.k; }
      (byLine[line] = byLine[line] || []).push(it);
      total++;
    }
    var lines = Object.keys(byLine).sort(cmpLine);
    var items = [], lineStats = [];
    var st = { total: total, filled: 0, empty: 0, emptyExc: 0, lines: lines.length, dupIds: 0, dupRows: 0, dupLines: 0, urutRows: 0, urutLines: 0, badLines: 0, shouldRows: 0, shouldLines: 0, skip00: skip00, rolingRows: 0, rolingTukar: 0 };

    lines.forEach(function (ln) {
      var list = byLine[ln];
      /* v1.51: urutkan POSISI FISIK RAK -> SHELF -> CELL -> SUBCELL terkecil -> terbesar;
         semua baris (terisi maupun kosong) tetap di posisi fisiknya masing-masing */
      list.sort(cmpPosItem);
      list.forEach(function (x) { if (x.id === "") { x.status = "KOSONG"; x.count = 0; } });
      var filled = list.filter(function (x) { return x.id !== ""; });
      var empty = list.filter(function (x) { return x.id === ""; });
      var cnt = {};
      filled.forEach(function (x) { cnt[x.key] = (cnt[x.key] || 0) + 1; });
      var dupIds = 0, dupRows = 0, urut = 0, shouldDiff = 0, prev = null, minIt = null, maxIt = null, rolingRows = 0, rolingTukar = 0;
      Object.keys(cnt).forEach(function (k) { if (cnt[k] > 1) { dupIds++; dupRows += cnt[k]; } });
      /* v1.54: PENGAMAN fileOk v1.53 DIHAPUS — urutan baris pada FILE tidak lagi
         membenarkan LINE. ID_DPD hampir selalu diberikan mengikuti urutan baris
         file, jadi pengaman itu mematikan pemeriksaan: baris yang salah urut
         secara FISIK ikut berstatus OK dan CSV MONITORING menjadi tidak valid.
         Cek TIDAK URUT & SEHARUSNYA kembali MURNI mengikuti urutan fisik
         RAK -> SHELF -> CELL -> SUBCELL untuk semua LINE. */
      /* v1.51: cek ID_DPD MENGIKUTI urutan fisik — ID harus makin BESAR;
         sama = DOUBLE, lebih kecil dari baris terisi sebelumnya = TIDAK URUT;
         ID kosong tidak memutus rantai (perbandingan lompat ke ID terisi terakhir).
         v1.53: baris di lokasi fisik yang SAMA tidak disandingkan (pengaman yang
         tetap berlaku); v1.54: urutan fisik satu-satunya acuan */
      filled.forEach(function (x) {
        x.count = cnt[x.key];
        if (!minIt || cmpId(x.kobj, minIt.kobj) < 0) minIt = x;
        if (!maxIt || cmpId(x.kobj, maxIt.kobj) > 0) maxIt = x;
        if (cnt[x.key] > 1) { x.status = "DOUBLE"; }
        else if (prev && !samePos(prev, x) && cmpId(prev.kobj, x.kobj) > 0) {
          x.status = "TIDAK URUT"; urut++;
          x.note = "ID sebelumnya " + prev.id + " (" + posText(ci, prev.row) + ")";
        } else { x.status = "OK"; }
        prev = x;
      });
      /* v1.52: ID_DPD SEHARUSNYA — seluruh ID_DPD pada LINE diurutkan TERKECIL ->
         TERBESAR, lalu ditempatkan mengikuti urutan fisik (baris fisik ke-k mendapat
         ID terkecil ke-k). Bila urutan fisik sudah naik (urut === 0), SEHARUSNYA =
         ID_DPD aktual; berbeda (merah) = ID_DPD baris itu harus digeser/diubah.
         v1.53: baris di lokasi sama tertukar urutan tidak dianggap perlu digeser
         (rantai hanya dinilai antar lokasi BERBEDA).
         v1.54: penempatan hanya tergantung urut === 0 (tanpa pengaman fileOk);
         baris yang ID-nya harus digeser tapi tidak merusak rantai naik berstatus
         GESER ID — BUKAN OK — supaya CSV MONITORING tidak ada baris bermasalah
         yang berstatus OK (data valid menurut cara kerja logika sistem). */
      if (urut === 0) {
        filled.forEach(function (x) { x.shouldId = x.id; x.shouldSame = true; });
      } else {
        var sortedIds = filled.slice().sort(function (a, b) { return cmpId(a.kobj, b.kobj); });
        filled.forEach(function (x, k) {
          x.shouldId = sortedIds[k].id;
          x.shouldKobj = sortedIds[k].kobj;
          x.shouldSame = cmpId(x.kobj, sortedIds[k].kobj) === 0;
          if (!x.shouldSame) {
            shouldDiff++;
            if (x.status === "OK") { x.status = "GESER ID"; x.note = "ID_DPD perlu digeser agar sesuai urutan fisik"; }   /* v1.54: bukan OK */
          }
        });
        /* v1.55: SARAN ROLING — utk setiap baris yg ID_DPD != ID_DPD SEHARUSNYA,
           cari lokasi (LINE sama) yg SAAT INI memegang ID_DPD yg seharusnya ada
           di baris ini -> itulah mitra ROLING (tukar/putar ID antar lokasi fisik).
           TUKAR  = mitra juga membutuhkan ID baris ini (saling lengkap, tukar
                    langsung 2 lokasi -> keduanya langsung benar, mis. RAK 1 <-> RAK 2);
           PUTAR  = mitra butuh ID dari lokasi lain -> ikut rantai putar 3+ lokasi;
           PERIKSA = ID yg dibutuhkan dipakai baris berstatus OK (kasus DOUBLE).
           Mitra tidak pernah dari lokasi fisik SAMA & tidak pernah ID kosong. */
        filled.forEach(function (x) {
          if (x.id === "" || x.shouldSame !== false || !x.shouldKobj) return;
          var best = null, bestCls = 9;
          for (var pi = 0; pi < filled.length; pi++) {
            var p = filled[pi];
            if (p === x || p.id === "" || !p.kobj) continue;
            if (cmpId(p.kobj, x.shouldKobj) !== 0) continue;      /* p memegang ID yg dibutuhkan x */
            if (samePos(p, x)) continue;                          /* lokasi fisik sama — bukan roling */
            var cls = 2;
            if (p.shouldSame === false && p.shouldKobj && cmpId(p.shouldKobj, x.kobj) === 0) cls = 0;   /* TUKAR: saling lengkap */
            else if (p.shouldSame === false) cls = 1;             /* PUTAR: ikut rantai */
            if (cls < bestCls) { bestCls = cls; best = p; if (cls === 0) break; }
          }
          if (best) {
            x.roling = { with: best, type: bestCls === 0 ? "TUKAR" : (bestCls === 1 ? "PUTAR" : "PERIKSA") };
            rolingRows++;
            if (bestCls === 0) rolingTukar++;
          }
        });
      }
      lineStats.push({
        line: ln, rows: list.length, filled: filled.length, empty: empty.length,
        minId: minIt ? minIt.id : "", maxId: maxIt ? maxIt.id : "",
        dupIds: dupIds, dupRows: dupRows, urut: urut, should: shouldDiff, roling: rolingRows
      });
      st.filled += filled.length; st.empty += empty.length;
      if (!exclLine(ln)) st.emptyExc += empty.length;   /* v1.59/v1.60: ID kosong di luar LINE 90-93,95,96,99 & 00(0) */
      st.dupIds += dupIds; st.dupRows += dupRows; st.urutRows += urut;
      st.shouldRows += shouldDiff;
      st.rolingRows += rolingRows; st.rolingTukar += rolingTukar;
      if (dupIds) st.dupLines++;
      if (urut) st.urutLines++;
      if (shouldDiff) st.shouldLines++;
      if (dupIds || urut) st.badLines++;
      items = items.concat(list);
    });
    state.header = header; state.items = items; state.lineStats = lineStats;
    state.fileName = fileName; state.stats = st; state.ci = ci;
    return state;
  }

  function locText(it) {
    return posText(state.ci, it.row, " · ");
  }
  /* v1.56: teks SARAN ROLING memakai KODE LOKASI ringkas mitra (09.01.1.02 —
     permintaan user agar mudah dicari) + jenis roling & ID yg ditukar.
     Lokasi mitra = LINE & RAK/SHELF/CELL/SUBCELL yg saat ini memegang
     ID_DPD yg seharusnya ada di baris ini. */
  function rolingText(it) {
    if (!it.roling) return "";
    var p = it.roling.with;
    var code = locCode(state.ci, p.row);
    if (it.roling.type === "TUKAR") return "ROLING " + code + " (TUKAR ID " + it.id + " ↔ " + p.id + " — tukar langsung, keduanya langsung benar)";
    if (it.roling.type === "PUTAR") return "ROLING " + code + " (PUTAR ID — ikut rantai putar ID, ID yg dibutuhkan baris ini ada di lokasi tsb)";
    return "ROLING " + code + " (PERIKSA — ID dibutuhkan sedang dipakai baris OK, kemungkinan DOUBLE; beri ID baru pada salah satunya)";
  }

  function render() {
    var s = state.stats;
    $("ddTotal").textContent = s.total;
    $("ddSkip00").textContent = s.skip00 || 0;
    $("ddFilled").textContent = s.filled;
    $("ddEmpty").textContent = s.empty;
    $("ddEmptyExc").textContent = s.emptyExc || 0;   /* v1.59/v1.60: ID kosong tanpa LINE 90,91,92,93,95,96,99,00 */
    $("ddLines").textContent = s.lines;
    $("ddDupIds").textContent = s.dupIds;
    $("ddDupRows").textContent = s.dupRows;
    $("ddUrut").textContent = s.urutRows || 0;
    $("ddShould").textContent = s.shouldRows || 0;
    $("ddDupLines").textContent = s.badLines || 0;
    $("dpddupInfo").textContent = "File: " + state.fileName + "  ·  " + s.total + " baris diperiksa" + (s.skip00 ? "  ·  LINE 00 dilewati (" + s.skip00 + " baris)" : "") + "  ·  " + s.dupIds + " ID_DPD double pada " + s.dupLines + " LINE  ·  " + (s.urutRows || 0) + " ID_DPD tidak urut pada " + (s.urutLines || 0) + " LINE" + (s.shouldRows ? "  ·  " + s.shouldRows + " baris ID_DPD ≠ seharusnya" : "") + (s.rolingRows ? "  ·  saran roling: " + s.rolingRows + " baris (" + s.rolingTukar + " tukar langsung)" : "");

    var sel = $("dpddupLineFilter"), cur = sel.value;
    sel.innerHTML = '<option value="">SEMUA LINE</option>';
    state.lineStats.forEach(function (l) {
      var o = document.createElement("option");
      var warn = [];
      if (l.dupIds) warn.push(l.dupIds + " double");
      if (l.urut) warn.push(l.urut + " tidak urut");
      o.value = l.line; o.textContent = "LINE " + l.line + (warn.length ? "  (⚠ " + warn.join(", ") + ")" : "");
      sel.appendChild(o);
    });
    sel.value = cur || "";

    var lb = "";
    state.lineStats.forEach(function (l) {
      var badD = l.dupIds > 0, badU = l.urut > 0, bad = badD || badU;
      var stTxt = badD && badU ? "DOUBLE+TIDAK URUT" : (badD ? "DOUBLE" : (badU ? "TIDAK URUT" : "OK"));
      lb += "<tr><td>" + esc(l.line) + "</td><td>" + l.rows + "</td><td>" + l.filled + "</td><td>" + l.empty + "</td><td>" +
        esc(l.minId || "-") + "</td><td>" + esc(l.maxId || "-") + "</td><td class=\"" + (badD ? "red" : "") + "\">" + l.dupIds + "</td><td class=\"" + (badD ? "red" : "") + "\">" + l.dupRows + "</td><td class=\"" +
        (badU ? "red" : "") + "\">" + l.urut + "</td><td class=\"" +
        (l.should ? "red" : "") + "\">" + (l.should || 0) + "</td><td class=\"" +
        (l.roling ? "red" : "") + "\">" + (l.roling || 0) + "</td><td class=\"" +
        (bad ? "red" : "green") + "\"><b>" + stTxt + "</b></td></tr>";
    });
    $("dpddupLineBody").innerHTML = lb || '<tr><td colspan="12" class="small" style="text-align:center;padding:14px">Tidak ada data.</td></tr>';
    renderTable();
  }

  function renderTable() {
    var q = ($("dpddupSearch").value || "").toUpperCase().trim();
    var lf = $("dpddupLineFilter").value;
    var sf = $("dpddupStatusFilter").value;
    var ci = state.ci, MAX = 500, shown = 0, matched = 0, html = "";
    for (var i = 0; i < state.items.length; i++) {
      var it = state.items[i];
      if (lf && it.line !== lf) continue;
      if (sf) {
        if (sf === "BERMASALAH") { if (it.status !== "DOUBLE" && it.status !== "TIDAK URUT" && it.status !== "GESER ID" && it.shouldSame !== false) continue; }   /* v1.54: + status GESER ID */
        else if (sf === "KOSONG_TANPA") { if (it.status !== "KOSONG" || exclLine(it.line)) continue; }   /* v1.59/v1.60: hanya ID kosong, tanpa LINE 90,91,92,93,95,96,99,00 */
        else if (it.status !== sf) continue;
      }
      var r = it.row;
      if (q) {
        var hay = (it.line + " " + it.id + " " + (it.shouldId || "") + " " + it.status + " " + rolingText(it) + " " + (ci.plu >= 0 ? r[ci.plu] : "") + " " + (ci.nama >= 0 ? r[ci.nama] : "") + " " + locText(it)).toUpperCase();   /* v1.55: + saran roling */
        if (hay.indexOf(q) < 0) continue;
      }
      matched++;
      if (shown >= MAX) continue;
      var bad = it.status === "DOUBLE" || it.status === "TIDAK URUT" || it.status === "GESER ID";
      var cls = bad ? "red" : (it.status === "KOSONG" ? "small" : "green");
      var shCls = it.id === "" ? "small" : (it.shouldSame === false ? "red" : "green");   /* v1.52: merah = ID_DPD harus digeser */
      html += "<tr><td>" + esc(it.line) + "</td><td>" + esc(ci.rak >= 0 ? r[ci.rak] : "") + "</td><td>" + esc(ci.shelf >= 0 ? r[ci.shelf] : "") + "</td><td>" +
        esc(ci.cell >= 0 ? r[ci.cell] : "") + "</td><td>" + esc(ci.sub >= 0 ? r[ci.sub] : "") + "</td><td" + (bad ? " class=\"red\"" : "") + "><b>" + esc(it.id) +
        "</b></td><td class=\"" + shCls + "\"><b>" + esc(it.shouldId || "") + "</b></td><td" + (it.roling ? ">" : " class=\"small\">") + (it.roling ? esc(rolingText(it)) : "-") + "</td><td class=\"" + cls + "\"><b>" + it.status + "</b>" + (it.note ? '<div class="small">' + esc(it.note) + "</div>" : "") +   /* v1.55: + SARAN ROLING */
        "</td><td>" + (it.count > 1 ? it.count + "x" : "") + "</td><td>" + esc(ci.plu >= 0 ? r[ci.plu] : "") + "</td><td>" +
        esc(ci.nama >= 0 ? r[ci.nama] : "") + "</td><td>" + it.fileRow + "</td></tr>";
      shown++;
    }
    if (!html) html = '<tr><td colspan="13" class="small" style="text-align:center;padding:14px">Tidak ada baris yang cocok filter.</td></tr>';
    else if (matched > MAX) html += '<tr><td colspan="13" class="small" style="text-align:center;padding:8px">Menampilkan ' + MAX + " dari " + matched + " baris. Gunakan filter/pencarian atau unduh CSV untuk data lengkap.</td></tr>";
    $("dpddupBody").innerHTML = html;
  }

  function csvEsc(v) {
    var s = String(v == null ? "" : v);
    return /[",\r\n;]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s;
  }
  function download(rows, fname) {
    var head = state.header.concat(["STATUS_DPD", "ID_DPD_SEHARUSNYA", "SARAN_ROLING", "JML_DOUBLE", "KET_URUT", "BARIS_FILE"]);   /* v1.52: + ID_DPD_SEHARUSNYA; v1.55: + SARAN_ROLING */
    var out = head.map(csvEsc).join(",") + "\r\n";
    rows.forEach(function (it) {
      out += it.row.slice(0, state.header.length).concat([it.status, it.shouldId || "", rolingText(it), it.count > 1 ? it.count : "", it.note || "", it.fileRow]).map(csvEsc).join(",") + "\r\n";
    });
    var blob = new Blob(["\uFEFF" + out], { type: "text/csv;charset=utf-8" });
    var a = document.createElement("a");
    a.href = URL.createObjectURL(blob); a.download = fname;
    document.body.appendChild(a); a.click();
    setTimeout(function () { try { URL.revokeObjectURL(a.href); } catch (e) {} try { a.remove(); } catch (e2) {} }, 200);
  }
  function baseName() { return (state.fileName || "ListingPlanogram").replace(/\.[^.]+$/, ""); }
  /* v1.51: urutan HASIL (tabel, CSV BERMASALAH & CSV MONITORING):
     LINE naik (angka dulu, lalu huruf) -> POSISI FISIK RAK -> SHELF -> CELL -> SUBCELL
     terkecil -> terbesar (angka dibandingkan sebagai angka: 2 < 10 < 100) -> baris file.
     ID kosong tetap di posisi fisiknya (status KOSONG). */
  function sortRows(rows) {
    return rows.slice().sort(function (a, b) {
      var c = cmpLine(a.line, b.line);
      if (c) return c;
      return cmpPosItem(a, b);
    });
  }

  window.cpDdStart = async function () {
    var f = $("dpddupCsvFile").files[0];
    if (!f) { $("dpddupStatus").textContent = "Pilih file CSV planogram dulu."; return; }
    var btn = $("processDpddupBtn");
    btn.disabled = true; btn.textContent = "MEMPROSES...";
    try {
      $("dpddupStatus").textContent = "Membaca file: " + f.name;
      var text = await f.text();
      /* v1.78: di dalam exe, coba mesin native Rust dulu (status, ID_DPD
         SEHARUSNYA & saran roling dihitung host); null -> mesin JS.
         rolingIdx/rolingType dari host diubah jadi objek mitra agar seluruh
         render/CSV memakai jalur yang sama. */
      var st = null;
      try { st = (window.CP && window.CP.processDpdHost) ? await window.CP.processDpdHost(text, f.name) : null; } catch (eH) { throw eH; }
      if (st) {
        state.header = st.header; state.items = st.items; state.lineStats = st.lineStats;
        state.stats = st.stats; state.ci = st.ci; state.fileName = st.fileName;
        st.items.forEach(function (it) {
          it.roling = (it.rolingIdx >= 0 && st.items[it.rolingIdx]) ? { with: st.items[it.rolingIdx], type: it.rolingType } : null;
        });
      } else {
        process(text, f.name);
      }
      render();
      $("dpddupResults").classList.remove("hidden");
      var s = state.stats;
      var probs = [];
      if (s.dupIds) probs.push(s.dupIds + " ID_DPD double (" + s.dupRows + " baris) pada " + s.dupLines + " LINE");
      if (s.urutRows) probs.push(s.urutRows + " ID_DPD tidak urut urutan RAK/SHELF/CELL/SUBCELL pada " + s.urutLines + " LINE");
      $("dpddupStatus").textContent = "✓ Selesai. " + (probs.length
        ? "Ditemukan " + probs.join(" ; ") + ". "
        : "Semua ID_DPD sudah sesuai urutan RAK/SHELF/CELL/SUBCELL dan tidak ada double. ")
        + (s.shouldRows ? s.shouldRows + " baris ID_DPD-nya harus digeser/diubah — lihat kolom ID_DPD SEHARUSNYA. " : "")
        + (s.rolingRows ? "SARAN ROLING tersedia untuk " + s.rolingRows + " baris (" + s.rolingTukar + " tukar langsung) — lihat kolom SARAN ROLING. " : "")
        + (s.skip00 ? "LINE 00 dilewati (" + s.skip00 + " baris, tidak dibaca). " : "")
        + s.empty + " ID_DPD kosong dibiarkan kosong"
        + (s.emptyExc ? " (" + s.emptyExc + " di luar LINE 90/91/92/93/95/96/99/00 — lihat pilihan ID KOSONG & CSV ID KOSONG)" : "") + ".";
      $("dpddupCsvDupBtn").disabled = false;
      $("dpddupCsvDupLineBtn").disabled = false;
      $("dpddupCsvAllBtn").disabled = false;
      $("dpddupCsvEmptyBtn").disabled = false;   /* v1.59: CSV ID DPD KOSONG */
      $("dpddupSearch").value = "";
      $("dpddupStatusFilter").value = (s.dupIds || s.urutRows) ? "BERMASALAH" : "";
      renderTable();
    } catch (e) {
      $("dpddupStatus").textContent = "✗ Gagal: " + (e && e.message ? e.message : String(e));
      try { console.warn("DPD double error:", e); } catch (e2) {}
    } finally {
      btn.disabled = false; btn.textContent = "PROSES MONITORING";
    }
  };
  window.cpDdRender = renderTable;
  window.cpDdDownloadDup = function (filteredOnly) {
    var lf = $("dpddupLineFilter").value;
    var rows = state.items.filter(function (it) {
      return (it.status === "DOUBLE" || it.status === "TIDAK URUT" || it.status === "GESER ID" || it.shouldSame === false) && (!filteredOnly || !lf || it.line === lf);   /* v1.54: + status GESER ID */
    });
    if (!rows.length) { $("dpddupStatus").textContent = "Tidak ada baris BERMASALAH (DOUBLE/TIDAK URUT/GESER ID) untuk diunduh."; return; }
    rows = sortRows(rows);   /* v1.51: HASIL LINE BERMASALAH urut LINE -> RAK -> SHELF -> CELL -> SUBCELL */
    var fname = baseName() + "_ID_DPD_BERMASALAH" + (filteredOnly && lf ? "_LINE" + lf : "") + ".csv";
    download(rows, fname);
    $("dpddupStatus").textContent = "✓ CSV diunduh: " + fname + " (" + rows.length + " baris bermasalah + kolom ID_DPD_SEHARUSNYA, urut LINE & RAK/SHELF/CELL/SUBCELL terkecil-terbesar)";
  };
  window.cpDdDownloadAll = function () {
    if (!state.items.length) { $("dpddupStatus").textContent = "Belum ada hasil. Klik PROSES dulu."; return; }
    var fname = baseName() + "_MONITORING_ID_DPD.csv";
    download(sortRows(state.items), fname);   /* v1.51: urutan LINE -> RAK -> SHELF -> CELL -> SUBCELL, ID kosong tetap di posisi fisiknya */
    $("dpddupStatus").textContent = "✓ CSV monitoring diunduh: " + fname + " (" + state.items.length + " baris, urut LINE & RAK/SHELF/CELL/SUBCELL terkecil-terbesar, kolom ID_DPD_SEHARUSNYA disertakan, ID kosong tetap kosong)";
  };
  /* v1.59/v1.60: CSV ID DPD KOSONG (TANPA 90-93,95,96,99 & 00) — hasil baru dari
     fitur ID DOUBLE atas permintaan user: seluruh baris ID_DPD KOSONG dari SEMUA
     LINE KECUALI LINE 90, 91, 92, 93, 95, 96, 99 & 00(0). Urut & format kolom
     sama dengan CSV lain (LINE -> RAK -> SHELF -> CELL -> SUBCELL). Tidak
     terpengaruh filter LINE di layar (selalu "semua line kecuali 90,91,92,93,95,
     96,99,00"). */
  window.cpDdDownloadEmpty = function () {
    if (!state.items.length) { $("dpddupStatus").textContent = "Belum ada hasil. Klik PROSES dulu."; return; }
    var rows = state.items.filter(function (it) { return it.status === "KOSONG" && !exclLine(it.line); });
    if (!rows.length) { $("dpddupStatus").textContent = "Tidak ada ID_DPD kosong di luar LINE 90/91/92/93/95/96/99/00 untuk diunduh."; return; }
    rows = sortRows(rows);
    var fname = baseName() + "_ID_DPD_KOSONG.csv";
    download(rows, fname);
    $("dpddupStatus").textContent = "✓ CSV ID kosong diunduh: " + fname + " (" + rows.length + " baris ID_DPD kosong dari semua LINE kecuali 90/91/92/93/95/96/99/00, urut LINE & RAK/SHELF/CELL/SUBCELL)";
  };
  window.__NPB_DPDDUP_STATE__ = state;
})();
</script>

<script id="npbKksoModule">
/* ==================== NPB NYELL v1.92 — FITUR KKSO (2 LAPORAN) ====================
   Revisi v1.92 (permintaan pemilik: "hapus saja line 00 di fitur kkso"):
   laporan LINE00 (TDKPICK) DIHAPUS beserta input MINOR.CSV & ITEM00.CSV.
   Revisi v1.39: analisa ulang logika LINE00 -> replay 1:1 dgn run FoxPro 13/11.
   Perbaikan fidelity: cek tanggal file vs DATE() (hari ini), file MSTXHG
   terakhir utk NKL, SET EXACT OFF (prefix) + case-sensitive, potong lebar
   field DBF (PRDCD8/DESC2 32/PTAG 2/LOKASI 15/CAT_COD 8),
   urutan TYPE_ITEM 677/679/680/691.
   Revisi v1.38: fitur KKSO kini hanya menghasilkan laporan HASIL persis
   format folder D:\\KKSO\\HASIL hasil analisa kkso.prg:
   - LINEVIRTUAL  : 14 kolom, baris SO2 di lokasi VIRTUAL.csv dengan LPP>0
   - RESUME_VIR   : 3 kolom, rekap tag AKTIF / TDK AKTIF per LT virtual
   (v1.92: LINE00 13 kolom dihapus dari daftar ini.)
   Laporan lain (KKSO line pilihan, ROKOK, DIS_*, FRAC, BULKY_*, REVISI,
   XREVISI, RPBESAR, RQMAX, REVISI_JAM), arsip SL/RVS per jam lapor, input
   PSPQ/REVISI/MAX_DIS, JAM LAPOR dan input Line dihapus dari fitur ini.
   ======================================================================== */
/* ======================================================================
   KKSO CORE — port logika kkso.prg (FoxPro, DC G034) ke JavaScript.
   Dipakai oleh modul KKSO di NPB NYELL (app/index.html) dan bisa diuji
   langsung di Node.js dengan data asli.

   Revisi v1.92 — hanya 2 laporan HASIL (LINEVIRTUAL, RESUME_VIR); laporan
   LINE00 dihapus atas permintaan pemilik. Alur kkso.prg yang direplikasi
   (urutan persis):
   1. Validasi tanggal file MSTXHG{MM}*.CSV  (harus = tanggal proses)
   2. Import mutasi: APPEND FROM MSTXHG -> DELETE header -> filter
      RTYPE="Y" AND TOKO="G034" -> TOTAL ON PRDCD  = tabel NKL
   3. SO  dari LPP.CSV  (DIVISI,DEPT,KATEGORI,PRDCD,DESC2,PTAG,LPP,PLANO,PUTPICK,SELISIH)
      DISX/DISPLAY dari DISP.CSV (LOKASI = LINE.RAK.SHELF.CELL.SUBCELL)
      SO2 = SO + DISPLAY(LOKASI,LT,DIS) + STOR(QTY) + MASTERDC(ACOST,CAT_COD)
      SO2: DELETE LT 00/99/blank -> NKL join -> RUPIAH = LCOST*SELISIH
   4. TYPE ">5 JT" utk |RUPIAH|>100000; lalu DELETE SO2 LPP=0 AND PLANO=0
   5. (v1.92: TAHAP LINE00/TAHAP 9 dihapus)
   6. LINEVIRTUAL & RESUME_VIR dari VIRTUAL.CSV (kkso.prg baris 730-795)

   Catatan porting (didokumentasikan di laporan analisa):
   - BOM UTF-8 pada header CSV dibersihkan (bug asli "ï»¿ZONA").
   - Urutan RESUME_VIR mengikuti TOTAL ON LT (LT naik, sama dgn index FoxPro).
   ====================================================================== */
(function (root, factory) {
  if (typeof module === "object" && module.exports) module.exports = factory();
  else root.KKSOCORE = factory();
})(typeof self !== "undefined" ? self : this, function () {
  "use strict";

  /* ---------- util angka & string ---------- */
  function toNum(v) {
    if (v === null || v === undefined) return 0;
    var s = String(v).trim();
    if (s === "") return 0;
    var f = Number(s);
    return isNaN(f) ? 0 : f;
  }
  /* pembulatan ala DBF: N(d) menyimpan d desimal, N tanpa desimal = bulat */
  function r0(x) { return Math.round(Math.abs(x)) * (x < 0 ? -1 : 1); }
  function rd(x, d) {
    var f = Math.pow(10, d || 0);
    return Math.round(Math.abs(x) * f) / f * (x < 0 ? -1 : 1);
  }
  function sTrim(v) { return v === null || v === undefined ? "" : String(v).replace(/\s+$/, "").replace(/^\s+/, ""); }
  function numCsv(x, d) { /* angka utk CSV; selalu titik desimal */
    if (x === null || x === undefined || x === "") return "";
    var n = typeof x === "number" ? x : toNum(x);
    if (d) n = rd(n, d);
    return String(n);
  }

  /* ---------- CSV ---------- */
  function stripBom(text) {
    if (text.charCodeAt(0) === 0xFEFF) return text.slice(1);
    return text;
  }
  function detectDelim(firstLine) {
    return firstLine.split(";").length > firstLine.split(",").length ? ";" : ",";
  }
  function parseCsvRows(text) {
    text = stripBom(String(text));
    var nl = text.indexOf("\n");
    var first = nl < 0 ? text : text.slice(0, nl);
    var delim = detectDelim(first);
    var rows = [], row = [], field = "", inQ = false, n = text.length, i, c;
    for (i = 0; i < n; i++) {
      c = text.charAt(i);
      if (inQ) {
        if (c === '"') {
          if (text.charAt(i + 1) === '"') { field += '"'; i++; }
          else inQ = false;
        } else field += c;
      } else if (c === '"') inQ = true;
      else if (c === delim) { row.push(field); field = ""; }
      else if (c === "\n") {
        if (field.length && field.charCodeAt(field.length - 1) === 13) field = field.slice(0, -1);
        row.push(field); rows.push(row); row = []; field = "";
      } else field += c;
    }
    if (field !== "" || row.length) { if (field.charCodeAt(field.length - 1) === 13) field = field.slice(0, -1); row.push(field); rows.push(row); }
    /* buang baris benar2 kosong */
    return rows.filter(function (r) { return r.length > 1 || (r[0] !== undefined && String(r[0]).trim() !== ""); });
  }
  function normCol(h) { return sTrim(String(h === undefined || h === null ? "" : h)).replace(/^\uFEFF/, "").toUpperCase(); }
  function findCol(header, names) {
    var i, j;
    for (j = 0; j < names.length; j++) {
      for (i = 0; i < header.length; i++) {
        if (normCol(header[i]) === String(names[j]).toUpperCase()) return i;
      }
    }
    return -1;
  }
  function csvDict(text) {
    var rows = parseCsvRows(text);
    if (!rows.length) return { header: [], rows: [] };
    var header = rows[0].map(normCol);
    var out = [];
    for (var i = 1; i < rows.length; i++) {
      var r = rows[i], o = {};
      for (var c = 0; c < header.length; c++) o[header[c]] = c < r.length ? r[c] : "";
      out.push(o);
    }
    return { header: header, rows: out };
  }
  function csvJoin(header, rows) {
    function fld(v) {
      v = v === null || v === undefined ? "" : String(v);
      if (v.indexOf(",") >= 0 || v.indexOf('"') >= 0 || v.indexOf("\n") >= 0 || v.indexOf("\r") >= 0) return '"' + v.replace(/"/g, '""') + '"';
      return v;
    }
    var lines = [header.map(fld).join(",")];
    for (var i = 0; i < rows.length; i++) lines.push(rows[i].map(fld).join(","));
    return lines.join("\r\n") + "\r\n";
  }

  /* ---------- DBF (dBase III & Visual FoxPro, tipe C/N/F/I/B/D/L) ---------- */
  function parseDbf(bufIn) {
    var ab;
    if (bufIn instanceof ArrayBuffer) ab = bufIn;
    else { var v = bufIn; ab = v.buffer.slice(v.byteOffset, v.byteOffset + v.byteLength); }
    var u8 = new Uint8Array(ab), dv = new DataView(ab);
    var nRec = dv.getUint32(4, true), hSize = dv.getUint16(8, true), rSize = dv.getUint16(10, true);
    var fields = [], p = 32, name, i;
    while (p < hSize - 1 && u8[p] !== 0x0D) {
      name = "";
      for (i = 0; i < 11; i++) { if (u8[p + i] === 0) break; name += String.fromCharCode(u8[p + i]); }
      fields.push({ name: name.trim(), type: String.fromCharCode(u8[p + 11]), len: u8[p + 16], dec: u8[p + 17] });
      p += 32;
    }
    var dec = (typeof TextDecoder !== "undefined") ? new TextDecoder("windows-1252") : null;
    if (!dec) dec = { decode: function (a) { var s = ""; for (var i = 0; i < a.length; i++) s += String.fromCharCode(a[i]); return s; } };
    var recs = [], r, f, fd, o, raw, rec;
    for (r = 0; r < nRec; r++) {
      var base = hSize + r * rSize;
      if (base + rSize > u8.length) break;
      if (u8[base] === 0x2A) continue; /* terhapus */
      rec = {}; o = base + 1;
      for (f = 0; f < fields.length; f++) {
        fd = fields[f];
        if (fd.type === "I") { rec[fd.name] = dv.getInt32(o, true); o += 4; continue; }
        if (fd.type === "B") { rec[fd.name] = dv.getFloat64(o, true); o += 8; continue; }
        raw = dec.decode(u8.subarray(o, o + fd.len));
        o += fd.len;
        if (fd.type === "C") rec[fd.name] = raw.replace(/\s+$/, "");
        else if (fd.type === "N" || fd.type === "F") { var s = raw.trim(); rec[fd.name] = s === "" ? 0 : (parseFloat(s) || 0); }
        else rec[fd.name] = raw.trim();
      }
      recs.push(rec);
    }
    return { fields: fields, records: recs };
  }

  /* v1.66: spec = [[label, indeks kolom]]; indeks < 0 = kolom tidak ketemu (dicari lewat NAMA) */
  function hilang(spec) { var m = []; for (var q = 0; q < spec.length; q++) if (spec[q][1] < 0) m.push(spec[q][0]); return m; }

  /* ---------- peta join ala SET RELATION (kunci pertama menang) ---------- */
  function indexBy(list, keyFn) {
    var m = {};
    for (var i = 0; i < list.length; i++) {
      var k = keyFn(list[i]);
      if (k !== "" && k !== null && k !== undefined && !(k in m)) m[k] = list[i];
    }
    return m;
  }
  function firstMatches(list, pred) { /* REPLACE ALL ... FOR ... SET RELATION */
    return indexBy(list, pred);
  }

  /* ---------- konstanta laporan ---------- */

  /* ======================================================================
   kksoRun(inp, opt) — inp berisi teks/hasil parse semua file input.
   inp.tanggal "DD/MM/YYYY",
   inp.mstx = [{name, text, lastModified}...] file MSTXHG(MM)*.CSV,
   inp.lpp / inp.disp / inp.virtual = teks CSV,
   inp.masterdc / inp.stor = {kind:"dbf", buf} atau {kind:"csv", text}
   (v1.92: laporan LINE00 dihapus — inp.minor / inp.item00 tidak dibaca lagi)
   ====================================================================== */
  function kksoRun(inp, opt) {
    opt = opt || {};
    var log = opt.log || function () {};
    var prog = opt.prog || function () {};
    var STEP = opt.steps || 20;
    var st = 0;
    function step(label) { st++; prog(st, STEP, label); log(label); }

    /* ---- tanggal ---- */
    var ptg = String(inp.tanggal || "").trim().split("/");
    if (ptg.length !== 3) throw new Error("Tanggal proses harus format DD/MM/YYYY.");
    var d = parseInt(ptg[0], 10), m = parseInt(ptg[1], 10), y = parseInt(ptg[2], 10);
    if (isNaN(d) || isNaN(m) || isNaN(y) || m < 1 || m > 12 || d < 1 || d > 31) throw new Error("Tanggal proses tidak valid: " + inp.tanggal);
    var b = (m < 10 ? "0" + m : "" + m), h = (d < 10 ? "0" + d : "" + d);
    var tx = String(y).slice(-1);            /* digit terakhir tahun, ala kkso.prg */
    var dateKey = tx + b + h;                 /* penamaan file unduhan: 61114 dst */

    var stats = { tanggal: inp.tanggal, dateKey: dateKey };
    var notes = [];
    /* v1.66: kolom dicari lewat NAMA; bila tidak ada, nilainya jadi 0/kosong DIAM-DIAM. Sekarang diberi peringatan di log & ringkasan. */
    function warnCols(file, header, spec) {
      var miss = hilang(spec);
      if (!miss.length) return;
      var msg = file + " tidak punya kolom " + miss.join(", ") + " \u2014 nilainya dianggap kosong/0. Header terbaca: " + header.slice(0, 15).join(",") + (header.length > 15 ? ",\u2026" : "") + ".";
      notes.push("PERINGATAN: " + msg);
      log("[PERINGATAN] " + msg);
    }

    /* ==================================================================
       TAHAP 1 — validasi MSTXHG (ala ADIR + IF XTG#DATE() -> QUIT).
       kkso.prg: pola file = bulan TANGGAL PROSES, tapi cek tanggal FILE
       dibandingkan ke DATE() (HARI INI saat program dijalankan).
       ================================================================== */
    var TODAY = new Date();
    var td = TODAY.getDate(), tm = TODAY.getMonth() + 1, ty = TODAY.getFullYear();
    step("TAHAP 1: Validasi file MSTXHG" + b + "*.CSV");
    var mstxAll = inp.mstx || [];
    var mstxUse = [], mstxSkip = [], mstxWrongDate = [];
    for (var i = 0; i < mstxAll.length; i++) {
      var nm = String(mstxAll[i].name || "").toUpperCase();
      var mb = /^MSTXHG(\d{2})/.exec(nm);
      if (!mb) { mstxSkip.push(mstxAll[i].name); continue; }
      if (mb[1] !== b) { mstxSkip.push(mstxAll[i].name + " (bulan file " + mb[1] + " != " + b + ")"); continue; }
      mstxUse.push(mstxAll[i]);
      var mt = mstxAll[i].lastModified;
      if (mt) {
        var dt = new Date(mt);
        var fd = dt.getDate(), fm = dt.getMonth() + 1, fy = dt.getFullYear();
        if (!(fd === td && fm === tm && fy === ty)) mstxWrongDate.push(mstxAll[i].name + " (tanggal file " + (fd < 10 ? "0" + fd : fd) + "/" + (fm < 10 ? "0" + fm : fm) + "/" + fy + ")");
      }
    }
    /* urutan ala ADIR() FoxPro: abjad nama file */
    mstxUse.sort(function (a, c) {
      var xa = String(a.name || "").toUpperCase(), xc = String(c.name || "").toUpperCase();
      return xa < xc ? -1 : (xa > xc ? 1 : 0);
    });
    if (!mstxUse.length) throw new Error("Tidak ada file MSTXHG" + b + "*.CSV. HARAP UPDATE MSTXHG.CSV SESUAI TGL !!! (nama file: MSTXHG" + b + "xx.CSV)");
    if (mstxWrongDate.length) {
      throw new Error("DATA " + mstxWrongDate.join("; ") + " — HARAP UPDATE MSTXHG.CSV SESUAI TGL !!! (kkso.prg baris 64: IF XTG#DATE() -> file harus bertanggal HARI INI)");
    }
    stats.mstxFiles = mstxUse.length;

    /* ==================================================================
       TAHAP 2 — import mutasi -> NKL (RTYPE="Y" AND TOKO="G034")
       ================================================================== */
    step("TAHAP 2: Import mutasi G034 (RTYPE=Y) & agregasi NKL per PRDCD");
    /* kkso.prg baris 75-88: loop SEMUA file MSTXHG{b}*.CSV, tapi setiap iterasi
       COPY TO FCP yang SAMA (MSTXHG{b}.DBF) -> file TERAKHIR (urut abjad)
       yang dipakai untuk NKL. Karena itu di sini: pars semua, simpan hasil
       filter per file, dan yang terakhir menimpa yang sebelumnya. */
    var mutRows = [], mutBadDate = 0, mutFileCount = 0;
    var tglDbf = y + b + h; /* TANGGAL1 di DBF = YYYYMMDD */
    for (i = 0; i < mstxUse.length; i++) {
      var rowsThisFile = [];
      var mt2 = csvDict(mstxUse[i].text);
      var H = mt2.header;
      var cG = findCol(H, ["GUDANG"]), cR = findCol(H, ["RTYPE"]), cT = findCol(H, ["TOKO"]),
          cP = findCol(H, ["PRDCD"]), cQ = findCol(H, ["QTY"]), cTG = findCol(H, ["TANGGAL1"]);
      var mmH = hilang([["PRDCD", cP], ["QTY", cQ], ["RTYPE", cR], ["TOKO", cT]]);
      if (mmH.length) throw new Error("Kolom " + mmH.join("/") + " tidak ditemukan di " + mstxUse[i].name + ". Header terbaca: " + H.join(","));
      for (var j = 0; j < mt2.rows.length; j++) {
        var rr = mt2.rows[j];
        /* FoxPro: bandingkan apa adanya (case-sensitive) + SET EXACT OFF (prefix) */
        var gud = cG >= 0 ? sTrim(rr[H[cG]]) : "";
        if (gud.indexOf("GUDANG") === 0) continue;               /* DELETE ALL FOR GUDANG="GUDANG" */
        if (sTrim(rr[H[cR]]).indexOf("Y") !== 0) continue;       /* RTYPE="Y" (SET EXACT OFF) */
        if (sTrim(rr[H[cT]]).indexOf("G034") !== 0) continue;    /* TOKO="G034" (SET EXACT OFF) */
        var prd = sTrim(rr[H[cP]]).slice(0, 10);                 /* M_MSTX.PRDCD C(10) */
        if (!prd) continue;
        var qty = toNum(rr[H[cQ]]);
        var t1 = cTG >= 0 ? sTrim(rr[H[cTG]]) : "";
        var t1n = t1.replace(/\//g, "");
        var t1ymd = t1n.length === 8 ? t1n.slice(4) + t1n.slice(0, 2) + t1n.slice(2, 4) : t1n; /* MM/DD/YYYY -> YYYYMMDD */
        if (t1ymd && t1ymd !== tglDbf) mutBadDate++;
        rowsThisFile.push({ PRDCD: prd, QTY: qty, FILE: mstxUse[i].name });
      }
      mutRows = rowsThisFile;   /* file terakhir MENIMPA (COPY TO FCP yang sama) */
      mutFileCount++;
    }
    if (mutFileCount > 1) notes.push(mstxUse.length + " file MSTXHG" + b + "*.CSV diunggah — sesuai kkso.prg (COPY TO FCP yang sama tiap iterasi), hanya file TERAKHIR (" + (mutRows.length ? mutRows[0].FILE : "?") + ") yang menjadi sumber NKL.");
    var nklMap = {};
    for (i = 0; i < mutRows.length; i++) {
      var k2 = mutRows[i].PRDCD;
      nklMap[k2] = (nklMap[k2] || 0) + mutRows[i].QTY;
    }
    var nklRows = Object.keys(nklMap).sort().map(function (p2) { return { PRDCD: p2, QTY: rd(nklMap[p2], 3) }; });
    stats.mutRows = mutRows.length; stats.nklPlu = nklRows.length;
    if (mutBadDate) notes.push(mutBadDate + " baris mutasi bertanggal beda dari tanggal proses (tetap diproses).");

    /* ==================================================================
       TAHAP 3 — bangun SO2 dari 5 sumber
       ================================================================== */
    step("TAHAP 3a: SO dari LPP.CSV");
    var lpp = csvDict(inp.lpp || "");
    var cLpp = findCol(lpp.header, ["PLU", "PRDCD"]);
    var cLppD = findCol(lpp.header, ["DESC2"]), cLppT = findCol(lpp.header, ["PTAG"]),
        cLppQ = findCol(lpp.header, ["QTY_LPP", "LPP"]), cLppP = findCol(lpp.header, ["QTY_PLANO", "PLANO"]),
        cLppPP = findCol(lpp.header, ["PUTPICK"]), cLppS = findCol(lpp.header, ["SELISIH"]);
    if (cLpp < 0) throw new Error("LPP.CSV: kolom PLU tidak ditemukan. Header: " + lpp.header.join(","));
    warnCols("LPP.CSV", lpp.header, [["QTY_LPP/LPP", cLppQ], ["QTY_PLANO/PLANO", cLppP], ["SELISIH", cLppS], ["PTAG", cLppT]]);
    var so = [];
    for (i = 0; i < lpp.rows.length; i++) {
      var prd2 = sTrim(lpp.rows[i][lpp.header[cLpp]]);
      if (prd2 === "" || prd2 === "PLU") continue;   /* FOR PRDCD#" " AND PRDCD#"PLU" (case-sensitive ala FoxPro) */
      so.push({
        /* lebar field SO: PRDCD C(8), DESC2 C(32), PTAG C(2) — APPEND FROM CSV
           memotong apa adanya (kkso.prg baris 98) */
        PRDCD: prd2.slice(0, 8), DESC2: sTrim(cLppD >= 0 ? lpp.rows[i][lpp.header[cLppD]] : "").slice(0, 32),
        PTAG: sTrim(cLppT >= 0 ? lpp.rows[i][lpp.header[cLppT]] : "").slice(0, 2),
        LPP: r0(toNum(cLppQ >= 0 ? lpp.rows[i][lpp.header[cLppQ]] : 0)),
        PLANO: r0(toNum(cLppP >= 0 ? lpp.rows[i][lpp.header[cLppP]] : 0)),
        PUTPICK: r0(toNum(cLppPP >= 0 ? lpp.rows[i][lpp.header[cLppPP]] : 0)),
        SELISIH: r0(toNum(cLppS >= 0 ? lpp.rows[i][lpp.header[cLppS]] : 0))
      });
    }
    stats.soRows = so.length;
    if (!so.length) throw new Error("LPP.CSF kosong / tidak ada baris produk valid.");

    step("TAHAP 3b: DISPLAY dari DISP.CSV (lokasi rak)");
    var disp = csvDict(inp.disp || "");
    var H2 = disp.header;
    var cDl = findCol(H2, ["LINE"]), cDr = findCol(H2, ["RAK"]), cDs = findCol(H2, ["SHELF"]),
        cDc = findCol(H2, ["CELL"]), cDsc = findCol(H2, ["SUBCELL"]), cDp = findCol(H2, ["PLU", "PRDCD"]),
        cDq = findCol(H2, ["QTY"]);
    if (cDp < 0 || cDq < 0) throw new Error("DISP.CSV: kolom PLU/QTY tidak ditemukan. Header: " + H2.join(","));
    warnCols("DISP.CSV", H2, [["LINE", cDl], ["RAK", cDr], ["SHELF", cDs], ["CELL", cDc], ["SUBCELL", cDsc]]);
    var display = [];
    for (i = 0; i < disp.rows.length; i++) {
      var r3 = disp.rows[i], prd3 = sTrim(r3[H2[cDp]]);
      if (prd3 === "" || prd3 === "PLU") continue;
      /* lebar field DISX (kkso.prg baris 103): LINE C(2) RAK C(2) SHELF C(2)
         CELL C(3) SUBCELL C(2) PRDCD C(8) — nilai dipotong per field sebelum
         LOKASI = ALLTRIM(LINE)+"."+... dirakit, lalu LOKASI C(15) juga dipotong */
      var lok = (sTrim(cDl >= 0 ? r3[H2[cDl]] : "").slice(0, 2)) + "." + (sTrim(cDr >= 0 ? r3[H2[cDr]] : "").slice(0, 2)) + "." +
                (sTrim(cDs >= 0 ? r3[H2[cDs]] : "").slice(0, 2)) + "." + (sTrim(cDc >= 0 ? r3[H2[cDc]] : "").slice(0, 3)) + "." +
                (sTrim(cDsc >= 0 ? r3[H2[cDsc]] : "").slice(0, 2));
      display.push({ PRDCD: prd3.slice(0, 8), LOKASI: lok.slice(0, 15), QTY: r0(toNum(r3[H2[cDq]])) });
    }
    stats.displayRows = display.length;

    step("TAHAP 3c: MASTERDC (ACOST, CAT_COD, FRAC, LCOST)");
    var mdc = readMasterdc(inp.masterdc, warnCols);
    stats.masterdcRows = mdc.length;
    var mdcMap = indexBy(mdc, function (x) { return sTrim(x.PRDCD); });
    if (!mdc.length) throw new Error("MASTERDC kosong / tidak terbaca.");

    step("TAHAP 3d: STOR (qty storage) — opsional");
    var storMap = {};
    if (inp.stor) {
      var stRows = readStor(inp.stor, warnCols);
      storMap = indexBy(stRows, function (x) { return sTrim(x.PRDCD); });
      stats.storRows = stRows.length;
      notes.push("STOR: " + stRows.length + " baris diunggah (sumber lama D:\\KKSO\\STOR.DBF tidak di-rebuild oleh kkso.prg baru).");
    } else { stats.storRows = 0; notes.push("STOR.DBF tidak diunggah — kolom STOR = 0 (di FoxPro dari STOR.DBF lama)."); }

    step("TAHAP 3e: Gabung SO2 (5 sumber)");
    var dispMap = indexBy(display, function (x) { return x.PRDCD; });
    var so2 = so.map(function (r4) {
      var dd = dispMap[r4.PRDCD] || null;
      var md = mdcMap[r4.PRDCD] || null;
      var sv = storMap[r4.PRDCD] || null;
      var o = {
        /* SO2: CAT_COD C(8), ACOST N(10) -> CAT_COD dipotong 8, ACOST dibulatkan integer */
        PRDCD: r4.PRDCD, FRAC: 0, CAT_COD: md ? sTrim(md.CAT_COD).slice(0, 8) : "", ACOST: md ? r0(toNum(md.ACOST)) : 0,
        DIS: dd ? dd.QTY : 0, CTNDIS: 0,
        STOR: sv ? r0(toNum(sv.QTY)) : 0, CTNSTOR: 0,
        DESC2: r4.DESC2, LT: dd ? dd.LOKASI.slice(0, 2) : "", PTAG: r4.PTAG,
        LOKASI: dd ? dd.LOKASI : "", LPP: r4.LPP, CTNLPP: 0,
        PLANO: r4.PLANO, CTNPLANO: 0, PUTPICK: r4.PUTPICK, CTNPUTPICK: 0,
        SELISIH: r4.SELISIH, CTNSELISIH: 0, RUPIAH: 0, NKL: 0, TYPE: ""
      };
      return o;
    });
    stats.so2Rows = so2.length;

    step("TAHAP 3f: SO2 — hapus LT 00/99/blank, join NKL, RUPIAH");
    so2 = so2.filter(function (r) { return r.LT !== "00" && r.LT !== "99" && r.LT !== ""; });
    var nklIdx = indexBy(nklRows, function (x) { return x.PRDCD; });
    for (i = 0; i < so2.length; i++) {
      var r5 = so2[i];
      var nk = nklIdx[r5.PRDCD];
      if (nk) r5.NKL = r0(nk.QTY);
      var lc = mdcMap[r5.PRDCD] ? toNum(mdcMap[r5.PRDCD].LCOST) : 0;
      r5.RUPIAH = r0(lc * r5.SELISIH);
    }
    stats.so2RowsAktif = so2.length;

    step("TAHAP 4: Penanda TYPE >5 JT (|RUPIAH|>100.000)");
    for (i = 0; i < so2.length; i++) {
      if (so2[i].RUPIAH > 100000 || so2[i].RUPIAH < -100000) so2[i].TYPE = ">5 JT";
    }
    stats.typeRow = so2.filter(function (r) { return r.TYPE === ">5 JT"; }).length;

    step("TAHAP 5: DELETE SO2 LPP=0 & PLANO=0 (kkso.prg baris 306-307)");
    var rpt = {}; /* nama -> {header:[], rows:[[..]], count:n} */
    function put(name, header, rows, count) { rpt[name] = { header: header, rows: rows, count: count === undefined ? rows.length : count }; }
    /* SO2 DELETE LPP=0 AND PLANO=0 -> PACK (destroktif, persis kkso.prg) */
    var so2Before = so2.length;
    so2 = so2.filter(function (r) { return !(r.LPP === 0 && r.PLANO === 0); });
    stats.so2DelLppPlano = so2Before - so2.length;

    /* ---- TAHAP 10: VIRTUAL -> LINEVIRTUAL + RESUME_VIR ---- */
    /* v1.92: TAHAP 9 (laporan LINE00 / TDKPICK + pembacaan MINOR.CSV &
       ITEM00.CSV) dihapus dari fitur KKSO atas permintaan pemilik. */
    step("TAHAP 10: LINEVIRTUAL & RESUME_VIR (VIRTUAL.CSV)");
    if (inp.virtual) {
      var vt = csvDict(inp.virtual);
      var Hv = vt.header;
      var cVl = findCol(Hv, ["LOKASI"]);
      if (cVl < 0) cVl = 0;   /* VIRTUAL.CSV asli ber-header "TABLOK,JMLH" — FoxPro APPEND FROM pakai POSISI kolom, kolom pertama = lokasi */
      var vSet = {};
      for (i = 0; i < vt.rows.length; i++) {
        var vl = sTrim(cVl >= 0 ? vt.rows[i][Hv[cVl]] : "").slice(0, 15);   /* VIRTUAL.LOKASI C(15) */
        if (vl && vl.indexOf("TABLOK") !== 0) vSet[vl] = 1;   /* FOR LOKASI#"TABLOK" (case-sensitive, prefix) */
      }
      stats.virtualLok = Object.keys(vSet).length;
      var vrtl = so2.filter(function (r) { return vSet[r.LOKASI] && r.LPP > 0; });
      put("LINEVIRTUAL", ["PRDCD", "DIS", "STOR", "DESC2", "PTAG", "LT", "LOKASI", "LPP", "PLANO", "PUTPICK", "SELISIH", "RUPIAH", "NKL", "TYPE"],
        vrtl.map(function (r) { return [r.PRDCD, r.DIS, r.STOR, r.DESC2, r.PTAG, r.LT, r.LOKASI, r.LPP, r.PLANO, r.PUTPICK, r.SELISIH, r.RUPIAH, r.NKL, r.TYPE]; }));
      /* CTRL/VIR: rekap per LT tag aktif vs tidak */
      var ltMap = {};
      for (i = 0; i < vrtl.length; i++) {
        var v2 = vrtl[i];
        var lt2 = v2.LOKASI.slice(0, 2);
        /* CTRL: INLIST(ALLTRIM(PTAG),"E","D","S","L") — case-sensitive ala FoxPro */
        var ptd = sTrim(v2.PTAG);
        var act = (ptd === "" || ["E", "D", "S", "L"].indexOf(ptd) >= 0) ? "AKTIF" : "TDK";
        var e = ltMap[lt2] || (ltMap[lt2] = { AKTIF: 0, TDK: 0 });
        e[act]++;
      }
      var virRows = Object.keys(ltMap).sort().map(function (lt3) { return [lt3, ltMap[lt3].AKTIF, ltMap[lt3].TDK]; });
      put("RESUME_VIR", ["LT", "TAG_AKTF", "TDK_AKTF"], virRows);
    } else notes.push("VIRTUAL.CSV tidak diunggah — LINEVIRTUAL & RESUME_VIR dilewati.");

    step("SELESAI: " + Object.keys(rpt).length + " laporan dihasilkan (LINEVIRTUAL, RESUME_VIR)");

    return {
      reports: rpt,
      stats: stats,
      notes: notes,
      dateKey: dateKey, b: b, h: h, tx: tx,
      so2: so2
    };
  }

  /* ---------- pembaca file khusus ---------- */
  function readMasterdc(src, warnCols) {
    if (!src) return [];
    if (src.kind === "dbf") {
      var dbf = parseDbf(src.buf);
      if (warnCols) { var fn = dbf.fields.map(function (f) { return f.name.toUpperCase(); }); warnCols("MASTERDC.DBF", fn, ["PRDCD", "CAT_COD", "ACOST", "LCOST"].map(function (n) { return [n, fn.indexOf(n)]; })); }
      return dbf.records.map(function (r) {
        return { PRDCD: sTrim(r.PRDCD), DESC2: sTrim(r.DESC2), CAT_COD: sTrim(r.CAT_COD), ACOST: toNum(r.ACOST), LCOST: toNum(r.LCOST), FRAC: toNum(r.FRAC), LT: sTrim(r.LT) };
      });
    }
    var csv = csvDict(src.text);
    var H = csv.header;
    var cp = findCol(H, ["PRDCD", "PLU"]), cd = findCol(H, ["CAT_COD"]), ca = findCol(H, ["ACOST"]), cl = findCol(H, ["LCOST"]), cf = findCol(H, ["FRAC"]), clt = findCol(H, ["LT"]);
    if (warnCols) warnCols("MASTERDC.CSV", H, [["PRDCD/PLU", cp], ["CAT_COD", cd], ["ACOST", ca], ["LCOST", cl]]);
    return csv.rows.map(function (r) {
      return { PRDCD: sTrim(cp >= 0 ? r[H[cp]] : ""), DESC2: "", CAT_COD: sTrim(cd >= 0 ? r[H[cd]] : ""), ACOST: toNum(ca >= 0 ? r[H[ca]] : 0), LCOST: toNum(cl >= 0 ? r[H[cl]] : 0), FRAC: toNum(cf >= 0 ? r[H[cf]] : 0), LT: sTrim(clt >= 0 ? r[H[clt]] : "") };
    });
  }
  function readStor(src, warnCols) {
    if (!src) return [];
    if (src.kind === "dbf") {
      var sd = parseDbf(src.buf);
      if (warnCols) { var sf = sd.fields.map(function (f) { return f.name.toUpperCase(); }); warnCols("STOR.DBF", sf, ["PRDCD", "QTY"].map(function (n) { return [n, sf.indexOf(n)]; })); }
      return sd.records.map(function (r) { return { PRDCD: sTrim(r.PRDCD), QTY: toNum(r.QTY) }; });
    }
    var csv = csvDict(src.text);
    var H = csv.header;
    var cp = findCol(H, ["PRDCD", "PLU"]), cq = findCol(H, ["QTY", "QTY_IN_STORAGE"]);
    if (warnCols) warnCols("STOR.CSV", H, [["PRDCD/PLU", cp], ["QTY", cq]]);
    return csv.rows.map(function (r) { return { PRDCD: sTrim(cp >= 0 ? r[H[cp]] : ""), QTY: toNum(cq >= 0 ? r[H[cq]] : 0) }; });
  }

  return {
    kksoRun: kksoRun,
    parseDbf: parseDbf,
    parseCsvRows: parseCsvRows,
    csvDict: csvDict,
    csvJoin: csvJoin,
    readMasterdc: readMasterdc,
    readStor: readStor,
    toNum: toNum
  };
});


/* ==================== UI MODUL KKSO ==================== */
(function () {
  "use strict";
/* ==================== UI MODUL KKSO ==================== */
  var $ = function (id) { return document.getElementById(id); };
  var CP = (typeof window.CP === "object" && window.CP) ? window.CP : null;
  var CORE = window.KKSOCORE;

  var UP = {};          /* prefix -> File / File[] */
  var lastOut = null;   /* hasil pipeline terakhir */
  var running = false;

  var HASIL_ORDER = ["LINEVIRTUAL", "RESUME_VIR"];
  var HASIL_DESC = {
    LINEVIRTUAL: "Baris lokasi VIRTUAL (LPP>0) — 14 kolom HASIL\\LINEVIRTUAL.DBF",
    RESUME_VIR: "Rekap tag aktif per LT virtual — 3 kolom HASIL\\RESUME_VIR.DBF"
  };

  /* ---------- util ---------- */
  function esc(v) { return String(v == null ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function pad(n) { return n < 10 ? "0" + n : "" + n; }
  function log(msg) {
    var el = $("kksoLog"); if (!el) return;
    var d = new Date();
    var div = document.createElement("div");
    div.textContent = "[" + pad(d.getHours()) + ":" + pad(d.getMinutes()) + ":" + pad(d.getSeconds()) + "] " + msg;
    el.appendChild(div); el.scrollTop = el.scrollHeight;
  }
  function prog(done, total, label) {
    var pct = Math.floor(done / total * 100);
    var bar = $("kksoBar"); if (bar) bar.style.width = pct + "%";
    var s = $("kksoStep"); if (s) s.textContent = pct + "% - " + label;
  }
  function setTxt(id, v) { var el = $(id); if (el) el.textContent = v; }
  function showSummary(lines) {
    var el = $("kksoSummary"); if (!el) return;
    el.style.display = "block";
    el.innerHTML = lines.map(function (l) { return "<div>" + l + "</div>"; }).join("");
  }
  function modal(title, msgHtml) {
    if (CP && CP.showModal) CP.showModal(title, msgHtml, [{ label: "OK", value: true, cls: "primary" }]);
    else { try { alert(String(msgHtml).replace(/<br\s*\/?>/g, "\n").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">")); } catch (e) {} }
  }
  function download(name, data, mime) {
    var blob = (data instanceof Blob) ? data : new Blob([data], { type: mime || "text/csv;charset=utf-8" });
    var a = document.createElement("a");
    a.href = URL.createObjectURL(blob); a.download = name;
    document.body.appendChild(a); a.click();
    setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 400);
  }
  function todayDdMmYyyy() { var d = new Date(); return pad(d.getDate()) + "/" + pad(d.getMonth() + 1) + "/" + d.getFullYear(); }

  /* ---------- decode & baca file ---------- */
  function decodeBuf(buf) {
    try { return new TextDecoder("utf-8", { fatal: true }).decode(buf); }
    catch (e) { try { return new TextDecoder("windows-1252").decode(buf); } catch (e2) { return ""; } }
  }
  function readBuf(f) {
    if (f.arrayBuffer) return f.arrayBuffer();
    return new Promise(function (res, rej) {
      var fr = new FileReader();
      fr.onload = function () { res(fr.result); };
      fr.onerror = function () { rej(new Error("Gagal membaca file " + f.name)); };
      fr.readAsArrayBuffer(f);
    });
  }
  function readAsText(f) { return readBuf(f).then(decodeBuf); }
  function readAny(f) {
    var ext = (String(f.name).split(".").pop() || "").toLowerCase();
    if (ext === "dbf") return readBuf(f).then(function (buf) { return { kind: "dbf", buf: buf }; });
    return readAsText(f).then(function (t) { return { kind: "csv", text: t }; });
  }

  /* ---------- binding upload ---------- */
  function bindUp(prefix, multi) {
    var btn = $(prefix + "Btn"), inp = $(prefix + "Input"), name = $(prefix + "Name"), statEl = $(prefix + "Stat");
    if (!btn || !inp) return;
    btn.addEventListener("click", function () { inp.click(); });
    inp.addEventListener("change", function () {
      var fl = Array.prototype.slice.call(inp.files || []);
      if (!fl.length) return;
      UP[prefix] = multi ? fl : fl[0];
      var nm = multi
        ? (fl.length + " file: " + fl.slice(0, 2).map(function (f) { return f.name; }).join(", ") + (fl.length > 2 ? " +" + (fl.length - 2) + " lagi" : ""))
        : fl[0].name;
      name.textContent = nm;
      if (statEl) statEl.textContent = (fl[0].size / 1024).toFixed(0) + " KB";
      if (KKP[prefix] && !inp.__npbSumberSkip) { /* v1.79: VIRTUAL tersimpan; file dari slot SUMBER tidak disimpan ulang */
        kkpSave(prefix, fl).then(function () { if (statEl) statEl.textContent += " · tersimpan"; }).catch(function () {});
      }
    });
  }
  ["kksoMstx", "kksoLpp", "kksoDisp", "kksoMdc", "kksoStor", "kksoVir"].forEach(function (p, i) { bindUp(p, i === 0); });
  /* v1.92: input MINOR.csv & ITEM00.csv dihapus dari fitur KKSO (laporan
     LINE00 tidak lagi dihasilkan) */

  /* ---------- v1.79: VIRTUAL tersimpan sampai di-upload ulang ----------
     Input lain (MSTXHG, LPP, DISP, MASTERDC, STOR) sudah permanen lewat
     slot SUMBER (upload langsung masuk slot + diisi ulang otomatis saat fitur
     dibuka). VIRTUAL kini juga tersimpan di penyimpanan aplikasi
     (IndexedDB "settings", kunci "kkso_<prefix>") sampai file lain di-upload.
     (v1.92: ITEM00 tidak lagi dipakai — laporan LINE00 dihapus.) */
  var KKP = { kksoVir: 1 };
  var KKP_LIMIT = 64 * 1024 * 1024; /* sama dengan batas salinan slot SUMBER */
  function kkpSave(p, fl) {
    return new Promise(function (res) {
      var names = [], bufs = [], lm = [];
      var next = function (i) {
        if (i >= fl.length) {
          dbPut("settings", "kkso_" + p, { names: names, bufs: bufs, lm: lm, ts: Date.now() }).then(res, res);
          return;
        }
        if ((fl[i].size || 0) > KKP_LIMIT) { res(); return; } /* terlalu besar: jangan simpan */
        names.push(fl[i].name); lm.push(fl[i].lastModified || 0);
        readBuf(fl[i]).then(function (buf) { bufs.push(buf); next(i + 1); }, function () { res(); });
      };
      next(0);
    });
  }
  function kkpRestore(p, multi) {
    return dbGet("settings", "kkso_" + p).then(function (rec) {
      if (!rec || !rec.bufs || !rec.bufs.length || UP[p]) return;
      var fl = [];
      for (var i = 0; i < rec.bufs.length; i++) {
        try { fl.push(new File([rec.bufs[i]], rec.names[i] || ("file" + (i + 1)), { lastModified: (rec.lm && rec.lm[i]) || 0 })); } catch (e) { return; }
      }
      UP[p] = multi ? fl : fl[0];
      var nmEl = $(p + "Name"), stEl = $(p + "Stat");
      var nm = multi
        ? (fl.length + " file: " + fl.slice(0, 2).map(function (f) { return f.name; }).join(", ") + (fl.length > 2 ? " +" + (fl.length - 2) + " lagi" : ""))
        : fl[0].name;
      if (nmEl) nmEl.textContent = nm;
      if (stEl) stEl.textContent = "tersimpan " + new Date(rec.ts || Date.now()).toLocaleDateString("id-ID") + " (pulih otomatis)";
    }).catch(function () {});
  }
  ["kksoVir"].forEach(function (p) { kkpRestore(p, false); });

  /* ---------- (v1.40, dipersempit v1.41) SALIN MSTXHG + MASTERDC DARI SERVER ----------
     v1.41 (permintaan user): hanya 2 file yang disalin dari folder server —
     MSTXHG{bln Tanggal Proses}*.CSV yang bertanggal HARI INI (ala kkso.prg baris 64
     IF XTG#DATE() -> QUIT) dan MASTERDC saja. File lain (LPP, DISP, VIRTUAL,
     STOR) tetap di-upload manual lewat tombol Upload. */
  var SALIN_META = [
    { key: "kksoMstx", multi: true,  re: /^mstxhg\d{2}[^\\/]*\.csv$/i, label: "MSTXHG{bln}*.CSV (tanggal hari ini)", req: true },
    { key: "kksoMdc",  multi: false, re: /^masterdc\.(dbf|csv)$/i, label: "MASTERDC (.DBF/.CSV)", req: true, pref: "dbf" }
  ];
  var SALIN_MAX = 6000, SALIN_DEPTH = 3;

  function salinMonth() {
    var t = ($("kksoTgl").value || "").trim() || todayDdMmYyyy();
    var m = /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(t);
    return m ? ("0" + m[2]).slice(-2) : "?";
  }
  function salinFmtTgl(ms) {
    if (!ms) return "";
    var d = new Date(ms);
    return pad(d.getDate()) + "/" + pad(d.getMonth() + 1) + "/" + d.getFullYear();
  }
  function salinIsToday(ms) {
    if (!ms) return true;
    var d = new Date(ms), n = new Date();
    return d.getDate() === n.getDate() && d.getMonth() === n.getMonth() && d.getFullYear() === n.getFullYear();
  }
  function salinParent(path) {
    var p = String(path).split(/[\\/]/);
    return p.length > 1 ? p[p.length - 2].toLowerCase() : "";
  }
  /* entri harus punya .mtime (fallback: dari File; handle: load() dulu bila belum ada) */
  async function salinEnsureMtime(ents) {
    for (var i = 0; i < ents.length; i++) {
      if (ents[i].mtime === undefined || ents[i].mtime === null) {
        try { var f = await ents[i].load(); ents[i].mtime = f.lastModified; ents[i].size = f.size; }
        catch (eM) { ents[i].mtime = 0; }
      }
    }
  }
  /* prioritas satu nama file bila ditemukan di beberapa tempat:
     folder "download" (ala kkso.prg) > file terbaru > paling dangkal > path */
  function salinBetter(a, b) {
    var da = salinParent(a.path) === "download" ? 0 : 1, db = salinParent(b.path) === "download" ? 0 : 1;
    if (da !== db) return da < db;
    if ((b.mtime || 0) !== (a.mtime || 0)) return (a.mtime || 0) > (b.mtime || 0);
    if (a.depth !== b.depth) return a.depth < b.depth;
    return String(a.path) < String(b.path);
  }
  function salinDedupe(cands) {
    var map = {}, keys = [];
    for (var i = 0; i < cands.length; i++) {
      var k = cands[i].name.toUpperCase();
      if (!map[k]) { map[k] = cands[i]; keys.push(k); }
      else if (salinBetter(cands[i], map[k])) map[k] = cands[i];
    }
    keys.sort();
    return keys.map(function (k) { return map[k]; });
  }
  async function salinPickOne(cands) {
    await salinEnsureMtime(cands);
    var best = cands[0];
    for (var i = 1; i < cands.length; i++) if (salinBetter(cands[i], best)) best = cands[i];
    if (best === undefined) best = cands[0];
    return best;
  }
  /* pemindaian folder via handle (NDir di exe / FileSystemDirectoryHandle) */
  async function salinScanHandle(dir, prefix, depth, out, st) {
    if (depth > SALIN_DEPTH || st.n >= SALIN_MAX) return;
    var vals = dir.values();
    while (true) {
      var r = await vals.next();
      if (r.done) break;
      var ent = r.value;
      if (st.n >= SALIN_MAX) return;
      if (ent.kind === "directory") {
        var nm = String(ent.name || "").toLowerCase();
        if (nm === "$recycle.bin" || nm === "system volume information" || nm.charAt(0) === ".") continue;
        await salinScanHandle(ent, prefix ? prefix + "\\" + ent.name : ent.name, depth + 1, out, st);
      } else {
        st.n++;
        /* v1.42: indikator pindai — folder server besar tidak terasa macet */
        if (st.n % 200 === 0) setTxt("kksoSalinSrc", "memindai: " + st.n + " file ditemukan...");
        var nm2 = String(ent.name || ""), p2 = prefix ? prefix + "\\" + nm2 : nm2;
        out.push({
          name: nm2, path: p2, depth: depth,
          load: function (e3) { return function () { return e3.getFile(); }; }(ent)
        });
      }
    }
  }
  function salinLoadEntries(fl) {
    return fl.map(function (f) {
      var p = String(f.webkitRelativePath || f.name);
      return { name: f.name, path: p, depth: p.split("/").length - 1, mtime: f.lastModified, size: f.size,
               load: function () { return Promise.resolve(f); } };
    });
  }
  function salinAssign(meta, files) {
    UP[meta.key] = meta.multi ? files : files[0];
    var nm = meta.multi
      ? (files.length + " file: " + files.slice(0, 2).map(function (f) { return f.name; }).join(", ") + (files.length > 2 ? " +" + (files.length - 2) + " lagi" : ""))
      : files[0].name;
    setTxt(meta.key + "Name", nm);
    setTxt(meta.key + "Stat", (files[0].size / 1024).toFixed(0) + " KB");
  }
  async function salinRun(ents, srcLabel) {
    var bln = salinMonth();
    var rows = "", reqOk = 0, reqTot = 0, missing = [];
    for (var i = 0; i < SALIN_META.length; i++) {
      var meta = SALIN_META[i];
      if (meta.req) reqTot++;
      var cands = ents.filter(function (e) { return meta.re.test(e.name); });
      if (!cands.length) {
        missing.push(meta.label);
        rows += '<tr><td style="color:#b3261e">&#10007; TIDAK ADA</td><td>' + esc(meta.label) +
                '</td><td>&mdash;</td><td>&mdash;</td><td>&mdash;</td></tr>';
        continue;
      }
      var picks, files, paths, lainBln = [];
      if (meta.multi) {
        await salinEnsureMtime(cands);
        /* v1.41 "pindai sesuai hari": hanya file MSTXHG bulan Tanggal Proses yang
           disalin; file bulan lain hanya dilaporkan (ala pola ADIR MSTXHG{b}*.CSV) */
        for (var c2 = 0; c2 < cands.length; c2++) {
          var mbx = /^MSTXHG(\d{2})/.exec(String(cands[c2].name || "").toUpperCase());
          if (!(mbx && mbx[1] === bln)) lainBln.push(cands[c2]);
        }
        picks = salinDedupe(cands.filter(function (e) { return lainBln.indexOf(e) < 0; }));
        files = []; paths = [];
        for (var k = 0; k < picks.length; k++) { files.push(await picks[k].load()); paths.push(picks[k].path); }
      } else {
        var best = await salinPickOne(cands);
        picks = [best];
        files = [await best.load()]; paths = [best.path];
      }
      if (files.length) { salinAssign(meta, files); if (meta.req) reqOk++; }
      else if (meta.req) missing.push(meta.label);
      if (meta.multi) {
        for (var m2 = 0; m2 < files.length; m2++) {
          var bukanHariIni = !salinIsToday(files[m2].lastModified);
          rows += '<tr><td style="color:' + (bukanHariIni ? "#b3261e" : "#0a7d32") + '">&#10003; OK' +
                  (bukanHariIni ? " &mdash; TGL FILE BUKAN HARI INI (HARAP UPDATE DI SERVER, ala IF XTG#DATE() QUIT)" : " SESUAI HARI") +
                  '</td><td>' + esc(files[m2].name) + '</td><td>' + esc(paths[m2]) + '</td><td>' +
                  (files[m2].size / 1024).toFixed(0) + ' KB</td><td>' + salinFmtTgl(files[m2].lastModified) + '</td></tr>';
        }
        for (var m3 = 0; m3 < lainBln.length; m3++) {
          rows += '<tr><td style="color:#8a6d00">&#10007; bulan lain &mdash; tidak disalin</td><td>' + esc(lainBln[m3].name) +
                  '</td><td>' + esc(lainBln[m3].path) + '</td><td>' + ((lainBln[m3].size || 0) / 1024).toFixed(0) +
                  ' KB</td><td>' + salinFmtTgl(lainBln[m3].mtime) + '</td></tr>';
        }
        if (!files.length && bln !== "?") rows += '<tr><td style="color:#b3261e">&#10007; TIDAK ADA</td><td>MSTXHG' + esc(bln) +
            '*.CSV (bulan Tanggal Proses, bertanggal hari ini)</td><td>&mdash;</td><td>&mdash;</td><td>ganti Tanggal Proses / update file di server</td></tr>';
      } else {
        rows += '<tr><td style="color:#0a7d32">&#10003; OK</td><td>' + esc(files[0].name) + '</td><td>' + esc(paths[0]) + '</td><td>' +
                (files[0].size / 1024).toFixed(0) + ' KB</td><td>' + salinFmtTgl(files[0].lastModified) + '</td></tr>';
      }
    }
    setTxt("kksoSalinSrc", "folder: " + srcLabel);
    var h = '<div class="tablewrap" style="max-height:280px"><table><thead><tr><th>STATUS</th><th>FILE</th><th>SUMBER</th><th>UKURAN</th><th>TGL FILE</th></tr></thead><tbody>' + rows + '</tbody></table></div>';
    var el = $("kksoSalinList"); if (el) el.innerHTML = h;
    log("SALIN SERVER [" + srcLabel + "]: " + reqOk + "/" + reqTot + " terisi otomatis — MSTXHG" + bln + "*.CSV sesuai hari + MASTERDC saja; file lain tetap di-upload manual. Cek Tanggal Proses lalu klik PROSES KKSO.");
    if (missing.length) modal("Salin dari server — belum lengkap", "Yang tidak ditemukan di folder \"" + esc(srcLabel) + "\": " + missing.join("; ") + ". Lengkapi lewat tombol Upload manual, update file di server, atau pilih folder lain.");
  }
  /* v1.70: folder server DIINGAT (handle di IndexedDB) — klik berikutnya langsung memakai folder itu sampai GANTI FOLDER.
     Di exe: pemilih asli WebView2 (TIDAK pernah dialog host — v1.42). Di Chrome/Edge biasa: showDirectoryPicker milik browser. */
  function salinUi(name) {
    var b = $("kksoSalinBtn"), g = $("kksoSalinGanti");
    if (b) b.textContent = name ? "SALIN MSTXHG + MASTERDC DARI SERVER" : "PILIH FOLDER SERVER & SALIN MSTXHG + MASTERDC";
    if (g) g.classList.toggle("hidden", !name);
    if (name) setTxt("kksoSalinSrc", "folder: " + name + " (tersimpan)");
  }
  async function salinForget() { try { await dbPut("settings", "kksoServerHandle", null); } catch (e) {} salinUi(""); }
  async function salinGo(ganti) {
    if (!ganti) {
      var dir = null;
      try { dir = await dbGet("settings", "kksoServerHandle"); } catch (e0) { dir = null; }
      if (dir && dir.kind === "directory") {
        var p = "prompt";
        try { p = await dir.queryPermission({ mode: "read" }); } catch (e1) { p = "denied"; }
        if (p === "prompt") { try { p = await dir.requestPermission({ mode: "read" }); } catch (e2) { p = "denied"; } }
        if (p === "granted") {
          setTxt("kksoSalinSrc", "memindai folder...");
          try {
            var e3 = [], s3 = { n: 0 };
            await salinScanHandle(dir, "", 0, e3, s3);
            await salinRun(e3, dir.name || "folder tersimpan");
            salinUi(dir.name || "folder");
            return;
          } catch (e4) { log("Folder server tersimpan tidak bisa dibaca (" + (e4.message || e4) + ") — pilih folder lagi."); }
        }
        await salinForget(); /* izin ditolak / folder hilang: lupakan, lanjut memilih */
      }
    }
    var nat = null;
    try { nat = window.__NPB ? window.__NPB_NATIVE_PICK : (typeof window.showDirectoryPicker === "function" ? window.showDirectoryPicker.bind(window) : null); } catch (eN) { nat = null; }
    if (nat) {
      try {
        var d2 = await nat({ id: "kkso-server", mode: "read" });
        try { await dbPut("settings", "kksoServerHandle", d2); } catch (eS) {}
        setTxt("kksoSalinSrc", "memindai folder...");
        var ents = [], st = { n: 0 };
        await salinScanHandle(d2, "", 0, ents, st);
        await salinRun(ents, d2.name || "folder terpilih");
        salinUi(d2.name || "folder");
        return;
      } catch (e) {
        if (e && e.name === "AbortError") return; /* batal: diam */
        log("Pemilih folder Windows gagal (" + (e.message || e) + ") — memakai mode kompatibel.");
      }
    }
    var inp = $("kksoSalinDirInput");
    if (inp) { inp.click(); return; }
    log("Pemilih folder tidak tersedia di lingkungan ini.");
  }
  $("kksoSalinBtn").addEventListener("click", function () { salinGo(false); });
  $("kksoSalinGanti").addEventListener("click", function () { salinGo(true); });
  (async function () { try { var h0 = await dbGet("settings", "kksoServerHandle"); if (h0 && h0.kind === "directory") salinUi(h0.name || "folder"); } catch (e) {} })();
  $("kksoSalinDirInput").addEventListener("change", async function () {
    var fl = Array.prototype.slice.call(this.files || []);
    if (!fl.length) return;
    var top = (String(fl[0].webkitRelativePath || "").split("/")[0]) || "folder terpilih";
    await salinRun(salinLoadEntries(fl), top);
  });

  /* ---------- folder data (mirip cline00) ---------- */
  function J() {
    var p = [];
    for (var i = 0; i < arguments.length; i++) {
      var s = String(arguments[i]);
      if (!s) continue;
      p.push(s.replace(/[\\/]+$/, ""));
    }
    return p.join("\\");
  }
  function kksoDir() {
    /* v1.92: laporan KKSO disimpan ke FOLDER DATA\\laporan (satu folder bersama
       EXPDATE & PERUBAHAN minor/frac/kdsb — dibuat otomatis saat menyimpan) */
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "laporan"); } catch (e) {}
    return null;
  }

  /* ---------- (v1.38) arsip SL/RVS per jam lapor dihapus dari fitur KKSO ---------- */

  /* v2.3: folder CETAK — hasil LINEVIRTUAL dari fitur ini juga disalin ke
     folder sendiri "cetak" (dibuat otomatis saat proses), satu folder bersama
     EXPDISPLAY & EXPSTORAGE dari EXPDATE. */
  function cetakDir() {
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "cetak"); } catch (e) {}
    return null;
  }

  /* ---------- tulis laporan HASIL ke folder ---------- */
  async function writeHasilFolder(out) {
    var kd = kksoDir();
    if (!CP || !CP.saveOutputs || !kd) { log("Folder data tidak aktif — laporan hanya bisa diunduh (CSV)."); return false; }
    var cd = cetakDir(), cetak = [];
    var files = [];
    HASIL_ORDER.forEach(function (nm) {
      var rep = out.reports[nm];
      if (!rep) return;
      var csv = CORE.csvJoin(rep.header, rep.rows);
      files.push({ name: nm + ".csv", path: J(kd, nm + ".csv"), data: csv });
      /* v2.3: LINEVIRTUAL juga ke folder sendiri "cetak" */
      if (nm === "LINEVIRTUAL" && cd) cetak.push({ name: nm + ".csv", path: J(cd, nm + ".csv"), data: csv });
    });
    if (!files.length) { log("Tidak ada laporan HASIL untuk disimpan."); return false; }
    var r = await CP.saveOutputs(files.concat(cetak), log);
    log("✓ " + files.length + " laporan tersimpan ke " + kd);
    if (cetak.length) log("✓ " + cetak.length + " laporan CETAK tersimpan ke " + cd + " (folder sendiri \"cetak\", dibuat otomatis saat proses)");
    return true;
  }

  /* ---------- hasil & render ---------- */
  function repNames() {
    if (!lastOut) return [];
    return HASIL_ORDER.filter(function (n) { return lastOut.reports[n]; });
  }
  function repCsv(nm) {
    var rep = lastOut.reports[nm];
    return CORE.csvJoin(rep.header, rep.rows);
  }
  window.kksoDownloadCsv = function (nm) {
    if (!lastOut || !lastOut.reports[nm]) return;
    download("KKSO_" + nm + "_" + (lastOut.dateKey || "") + ".csv", repCsv(nm), "text/csv;charset=utf-8");
  };
  window.kksoDownloadAll = function () {
    if (!lastOut) return;
    var names = repNames(), i = 0;
    (function next() {
      if (i >= names.length) return;
      window.kksoDownloadCsv(names[i++]);
      setTimeout(next, 350);
    })();
  };
  window.kksoSaveFolder = async function () {
    if (!lastOut) return;
    try { await writeHasilFolder(lastOut); }
    catch (e) { log("✗ Gagal simpan ke folder: " + (e.message || e)); modal("Gagal simpan ke folder", esc(e.message || e)); }
  };
  window.kksoRenderPrev = function () {
    var sel = $("kksoPrevSel");
    var nm = sel.value;
    var head = $("kksoPrevHead"), body = $("kksoPrevBody"), info = $("kksoPrevInfo");
    head.innerHTML = ""; body.innerHTML = "";
    if (!lastOut || !nm || !lastOut.reports[nm]) { info.textContent = ""; return; }
    var rep = lastOut.reports[nm];
    head.innerHTML = "<tr>" + rep.header.map(function (h) { return "<th>" + esc(h) + "</th>"; }).join("") + "</tr>";
    var N = Math.min(rep.rows.length, 100);
    var html = "";
    for (var i = 0; i < N; i++) {
      html += "<tr>" + rep.rows[i].map(function (v) { return "<td>" + esc(v) + "</td>"; }).join("") + "</tr>";
    }
    body.innerHTML = html;
    info.textContent = "Menampilkan " + N + " dari " + rep.count + " baris — " + (HASIL_DESC[nm] || "") + ". Unduh CSV untuk isi penuh.";
  };
  function renderResults(out) {
    var s = out.stats;
    setTxt("kksoS1", s.mstxFiles || 0);
    setTxt("kksoS2", s.mutRows || 0);
    setTxt("kksoS3", s.nklPlu || 0);
    setTxt("kksoS4", s.soRows || 0);
    setTxt("kksoS5", s.so2RowsAktif || 0);
    setTxt("kksoS6", s.typeRow || 0);
    setTxt("kksoS8", out.reports.LINEVIRTUAL ? out.reports.LINEVIRTUAL.count : 0);
    setTxt("kksoS9", out.reports.RESUME_VIR ? out.reports.RESUME_VIR.count : 0);
    setTxt("kksoS10", s.virtualLok || 0);
    setTxt("kksoPillInfo", "Tanggal " + s.tanggal + " · 2 laporan HASIL (LINEVIRTUAL, RESUME_VIR) — tersimpan otomatis ke FOLDER DATA\\laporan\\ · LINEVIRTUAL juga ke FOLDER DATA\\cetak\\");
    /* tombol unduh */
    var dl = $("kksoDl"); dl.innerHTML = "";
    repNames().forEach(function (nm) {
      var rep = out.reports[nm];
      var b = document.createElement("button");
      b.className = "cpBtn";
      b.title = HASIL_DESC[nm] || "";
      b.innerHTML = "&#11015; " + esc(nm) + " (" + rep.count + ")";
      b.onclick = function () { window.kksoDownloadCsv(nm); };
      dl.appendChild(b);
    });
    /* preview select */
    var sel = $("kksoPrevSel");
    sel.innerHTML = "";
    repNames().forEach(function (nm) {
      var o = document.createElement("option");
      o.value = nm;
      o.textContent = nm + " — " + (HASIL_DESC[nm] || "") + " (" + out.reports[nm].count + " baris)";
      sel.appendChild(o);
    });
    window.kksoRenderPrev();
  }

  /* ---------- mulai proses ---------- */
  window.kksoStart = async function () {
    if (running) return;
    var need = [];
    if (!UP.kksoMstx || !(UP.kksoMstx.length)) need.push("MSTXHG{bln}*.CSV (pilih semua file mutasi)");
    if (!UP.kksoLpp) need.push("LPP.csv");
    if (!UP.kksoDisp) need.push("DISP.csv");
    if (!UP.kksoMdc) need.push("MASTERDC (.DBF atau .CSV)");
    if (!UP.kksoVir) need.push("VIRTUAL.csv (daftar lokasi virtual)");
    if (need.length) { modal("File belum lengkap", "File wajib belum dipilih:<br><br>" + need.map(function (x) { return "&bull; " + esc(x); }).join("<br>")); return; }

    var tgl = ($("kksoTgl").value || "").trim() || todayDdMmYyyy();
    $("kksoTgl").value = tgl;

    running = true;
    $("kksoBtn").disabled = true;
    $("kksoResults").classList.add("hidden");
    $("kksoLog").innerHTML = "";
    $("kksoBar").style.width = "0%";
    $("kksoSummary").style.display = "none";
    log("KKSO mulai — tanggal " + tgl + " (2 laporan: LINEVIRTUAL, RESUME_VIR).");
    var t0 = Date.now();
    try {
      prog(0, 9, "Membaca file input…");
      var mstx = [];
      for (var i = 0; i < UP.kksoMstx.length; i++) {
        mstx.push({ name: UP.kksoMstx[i].name, text: await readAsText(UP.kksoMstx[i]), lastModified: UP.kksoMstx[i].lastModified });
      }
      var inp = {
        tanggal: tgl, mstx: mstx,
        lpp: await readAsText(UP.kksoLpp),
        disp: await readAsText(UP.kksoDisp),
        masterdc: await readAny(UP.kksoMdc),
        stor: UP.kksoStor ? await readAny(UP.kksoStor) : null,
        virtual: UP.kksoVir ? await readAsText(UP.kksoVir) : null
      };

      /* v1.78: di dalam exe, coba mesin native Rust dulu (hasil identik
         mesin JS, jauh lebih cepat untuk file besar); null -> lanjut mesin
         JS di bawah (browser biasa / exe lama / host tak merespons). */
      var out = null;
      try { out = (CP && CP.processKksoHost) ? await CP.processKksoHost(inp, { log: log, prog: prog }) : null; } catch (eH) { throw eH; }
      if (!out) out = CORE.kksoRun(inp, { log: function (m) { log(m); }, prog: prog, steps: 8 });
      lastOut = out;
      renderResults(out);
      $("kksoResults").classList.remove("hidden");
      var secs = ((Date.now() - t0) / 1000).toFixed(1);
      var sumLines = [];
      sumLines.push("<b>KKSO selesai dalam " + secs + " detik.</b> SO awal " + out.stats.soRows + " PLU → SO2 aktif " + out.stats.so2RowsAktif + " → setelah DELETE LPP=0 &amp; PLANO=0: " + (out.stats.so2RowsAktif - (out.stats.so2DelLppPlano || 0)) + " baris.");
      sumLines.push("Mutasi G034: " + out.stats.mutRows + " baris dari " + out.stats.mstxFiles + " file MSTXHG → NKL " + out.stats.nklPlu + " PLU. Penanda &gt;5 JT: " + out.stats.typeRow + ". Lokasi virtual: " + (out.stats.virtualLok || 0) + ".");
      var repList = repNames().map(function (n) { return n + " (" + out.reports[n].count + ")"; });
      sumLines.push("Laporan HASIL (otomatis ke FOLDER DATA\\laporan\\ · LINEVIRTUAL juga ke FOLDER DATA\\cetak\\): " + esc(repList.join(", ")) + ".");
      if (out.notes.length) sumLines.push("Catatan: " + out.notes.map(function (n) { return esc(n); }).join(" "));
      showSummary(sumLines);
      try { await writeHasilFolder(out); } catch (eF) { log("Catatan: laporan tidak ditulis ke folder — " + (eF.message || eF) + ". Gunakan tombol SIMPAN HASIL KE FOLDER DATA / unduh CSV."); }
    } catch (e) {
      log("✗ GAGAL: " + (e.message || e));
      modal("KKSO berhenti", esc(e.message || e) + "<br><br><small>Perilaku ini meniru kkso.prg: validasi gagal = program berhenti (QUIT). Perbaiki file input lalu proses lagi.</small>");
    } finally {
      running = false;
      $("kksoBtn").disabled = false;
    }
  };

  /* default tanggal = hari ini */
  try { $("kksoTgl").value = todayDdMmYyyy(); } catch (e) {}

})();
</script>
<script id="npbExpdateModule">
/* ==================== NPB NYELL v1.62 — FITUR EXPDATE (port expdate.prg) ====================
   Umur exp STORAGE & DISPLAY: 8 laporan HASIL — EXPSTORAGE, EXPDISPLAY, REXPDATE, RDISEXPDATE,
   RM, EXPRM, FIFO, FOKUS_TDKFIFO (kolom & urutan sama dgn HASIL\*.DBF, ditulis sebagai CSV).
   Input: LPP, DISP, STORAGE, UMUR (+ MASTERDC, PSPQ bawaan, RM, FOKUS). LPP/DISP/MASTERDC/STORAGE dapat
   diambil dari slot SUMBER (STORAGE = file STOR yang sama dgn KKSO, v1.79); UMUR, PSPQ, RM, FOKUS
   tersimpan di penyimpanan aplikasi sampai diganti.
   Terverifikasi: tahap impor & aturan KETERANGAN identik dgn DBF run FoxPro asli (SO, EXPE, STORA, CEK).
   ============================================================================================== */
/* ======================================================================
   EXPDATE CORE — port logika expdate.prg (FoxPro) ke JavaScript.
   Dipakai modul EXPDATE di NPB NYELL dan bisa diuji langsung di Node.js.

   Alur expdate.prg yang direplikasi (urutan persis):
   1. SO     <- LPP.csv   (APPEND DELIMITED per POSISI kolom, potong lebar field)
      EXPE   <- UMUR.csv  (UMR/AXIST/TURNPJG dari "n BULAN" / "n HARI")
      STORA  <- STORAGE.csv (LOKASI = LINE.RAK.SHELF.CELL.SUBCELL, TIPE=STORAGE)
      DISX   <- DISP.csv + STORA  (TIPE=DISPLAY / STORAGE)  ->  ST
   2. ST: LT=LEFT(LOKASI,2); LPP dari SO (hapus LPP<=0); KDSB/FRAC/CAT_COD dari
      MASTERDC (hapus FRAC=0); CTN=QTY/FRAC; ED_STORAGE=(EXP_DATE-DATE())/30
   3. ZONA dari PSPQ (blank -> "00"); UMUR_EXIST/TPAJANG dari EXPE; PERSN
   4. KATEGORI / KETERANGAN / PENJELASAN (aturan berurutan), hapus LT A1 & B1
   5. HASIL: EXPSTORAGE, EXPDISPLAY, REXPDATE, RDISEXPDATE, RM, EXPRM,
      FIFO, FOKUS_TDKFIFO
   Semantik FoxPro yang dijaga: SET EXACT OFF (prefix), pembulatan ke desimal
   field (setengah menjauhi nol), kunci relasi pertama menang, tanggal kosong
   -> ED_STORAGE 0, SQL MIN(EXP_DATE) (tanggal kosong = paling kecil).
   ====================================================================== */
(function (root, factory) {
  if (typeof module === "object" && module.exports) module.exports = factory();
  else root.EXPDATECORE = factory();
})(typeof self !== "undefined" ? self : this, function () {
  "use strict";

  var PSPQ_DEFAULT = [["01","01"],["02","01"],["03","01"],["04","01"],["05","13"],["06","13"],["07","13"],["08","13"],["09","02"],["10","02"],["11","14"],["12","14"],["19","03"],["20","03"],["21","03"],["22","03"],["23","15"],["24","15"],["25","15"],["26","15"],["30","05"],["31","05"],["32","05"],["33","05"],["AA","08"],["AB","08"],["AC","08"],["AD","08"],["AE","16"],["AF","16"],["AG","16"],["AH","16"],["AI","07"],["AJ","07"],["AK","07"],["AL","07"],["AM","06"],["AN","06"],["AO","06"],["AP","06"],["BA","10"],["BB","10"],["BC","10"],["BD","10"],["BE","10"],["BF","10"],["BG","10"],["BH","11"],["BI","11"],["BJ","11"],["34","18"],["35","18"],["00","NR"],["99","NR"]];

  /* ---------- util ---------- */
  function rd(x, d) { /* pembulatan ke d desimal, setengah menjauhi nol (field N FoxPro) */
    if (!isFinite(x) || x === 0) return 0;
    var f = Math.pow(10, d || 0), s = x < 0 ? -1 : 1;
    return s * Math.floor(parseFloat((Math.abs(x) * f).toFixed(9)) + 0.5) / f;
  }
  var NUMRE = /^\s*([+-]?(?:\d+\.?\d*|\.\d+))/;
  function val(s) { var m = NUMRE.exec(s || ""); return m ? parseFloat(m[1]) : 0; } /* VAL() */
  function ch(s, n) { return (s || "").slice(0, n); }                              /* isi field C(n) */
  function rtrim(s) { return String(s === null || s === undefined ? "" : s).replace(/\s+$/, ""); }
  function pad(s, n) { s = String(s || ""); while (s.length < n) s += " "; return s.slice(0, n); }
  function starts(a, b) { return String(a).indexOf(b) === 0; }                     /* SET EXACT OFF: a = b */
  function blankKey(s) { return s === "" || s.charAt(0) === " "; }                 /* PRDCD = " " */
  function right(s, n, width) { s = pad(s, width); return s.slice(-n); }           /* RIGHT() pada field C(width) */
  function ddmmyyyy(s) { /* CTOD British -> "YYYYMMDD" ("" bila kosong/tidak valid) */
    var m = /^\s*(\d{1,2})\/(\d{1,2})\/(\d{4})\s*$/.exec(s || "");
    if (!m) return "";
    var d = +m[1], mo = +m[2], y = +m[3], t = new Date(Date.UTC(y, mo - 1, d));
    if (t.getUTCFullYear() !== y || t.getUTCMonth() !== mo - 1 || t.getUTCDate() !== d) return "";
    return String(y) + (mo < 10 ? "0" : "") + mo + (d < 10 ? "0" : "") + d;
  }
  function fmtDate(ymd) { return ymd ? ymd.slice(6) + "/" + ymd.slice(4, 6) + "/" + ymd.slice(0, 4) : ""; }
  function dayNo(ymd) { return Date.UTC(+ymd.slice(0, 4), +ymd.slice(4, 6) - 1, +ymd.slice(6)) / 86400000; }

  /* ---------- CSV (pemisah koma, kutip ganda, BOM dibuang) ---------- */
  function parseCsv(text) {
    text = String(text || "");
    if (text.charCodeAt(0) === 0xFEFF) text = text.slice(1);
    var rows = [], row = [], f = "", inQ = false, n = text.length, i, c;
    for (i = 0; i < n; i++) {
      c = text.charAt(i);
      if (inQ) {
        if (c === '"') { if (text.charAt(i + 1) === '"') { f += '"'; i++; } else inQ = false; }
        else f += c;
      } else if (c === '"' && f === "") inQ = true;
      else if (c === ",") { row.push(f); f = ""; }
      else if (c === "\n") { row.push(f); rows.push(row); row = []; f = ""; }
      else if (c !== "\r") f += c;
    }
    if (f !== "" || row.length) { row.push(f); rows.push(row); }
    return rows;
  }
  function csvJoin(header, rows) {
    function fld(v) {
      v = v === null || v === undefined ? "" : String(v);
      return /[",\r\n]/.test(v) ? '"' + v.replace(/"/g, '""') + '"' : v;
    }
    var out = [header.map(fld).join(",")];
    for (var i = 0; i < rows.length; i++) out.push(rows[i].map(fld).join(","));
    return out.join("\r\n") + "\r\n";
  }
  function col(r, i) { return i < r.length ? r[i] : ""; }

  /* ---------- tahap impor (expdate.prg baris 30-81) ---------- */
  function importSo(rows) {
    var out = [];
    rows.forEach(function (r) {
      var prd = ch(col(r, 3), 8);
      if (blankKey(prd) || starts(prd, "PLU")) return;
      out.push({ PRDCD: prd, LPP: rd(val(col(r, 6)), 0) });
    });
    return out;
  }
  function typeOf(s, width, word, lens) {
    for (var i = 0; i < lens.length; i++) if (starts(right(s, lens[i], width), word)) return true;
    return false;
  }
  function importExpe(rows) {
    var out = [];
    rows.forEach(function (r) {
      var prd = ch(col(r, 0), 8);
      if (blankKey(prd) || starts(prd, "PLU")) return;
      var U = ch(col(r, 2), 8), T = ch(col(r, 4), 15), type = "";
      if (type === "" && typeOf(U, 8, "BULAN", [5, 6])) type = "BULAN";
      if (type === "" && typeOf(U, 8, "HARI", [4, 5, 6])) type = "HARI";
      var umr = rd(val(U.slice(0, 3)), 0), expd = 0;
      if (type === "BULAN") expd = rd(umr * 30, 2);
      if (type === "HARI") expd = rd(umr, 2);
      var axist = rd(expd / 30, 2);
      var npj = rd(val(T.slice(0, 3)), 2), trn = 0;
      if (type === "BULAN") trn = rd(npj * 30, 2);
      if (type === "HARI") trn = rd(npj, 2);
      out.push({ PRDCD: prd, AXIST: axist, TURNPJG: rd(trn / 30, 2) });
    });
    return out;
  }
  function importLoc(rows, cell, qtyIdx, dateIdx, prdIdx, namaIdx, namaW, tipe) {
    /* STORA (cell=2) dan DISX (cell=3) — LOKASI = field bersambung tanpa ALLTRIM */
    var out = [];
    rows.forEach(function (r) {
      var prd = ch(col(r, prdIdx), 8);
      if (starts(prd, "PLU")) return;
      var loc = pad(ch(col(r, 0), 2), 2) + "." + pad(ch(col(r, 1), 2), 2) + "." + pad(ch(col(r, 2), 2), 2) + "." +
                pad(ch(col(r, 3), cell), cell) + "." + pad(ch(col(r, 4), 2), 2);
      out.push({ PRDCD: prd, NAMA: ch(col(r, namaIdx), namaW), TIPE: tipe, LOKASI: loc.slice(0, 15),
                 QTY: rd(val(col(r, qtyIdx)), 0), EXP_DATE: ddmmyyyy(col(r, dateIdx)) });
    });
    return out;
  }

  /* ---------- KETERANGAN / PENJELASAN (expdate.prg baris 157-173) ---------- */
  function classify(r) {
    var cat = r.CAT_COD, c1 = cat.charAt(0);
    var kat = (c1 === "1" || c1 === "6") ? "FOOD" : "NON FOOD";
    var P = r.PERSN, E = r.ED_STORAGE, T = r.TPAJANG, U = r.UMUR_EXIST, k = "";
    if (P >= 70 && P <= 150) k = "Normal";
    if (k === "" && E <= T + 2 && E > T) k = "Mendekati Exp";
    if (k === "" && U === 0) k = "Tidak ada Umur Produck";
    if (k === "" && E <= T) k = "EXPIRED";
    if (k === "" && P > 150 && P <= 230) k = "Di atas Umur Produck";
    if (k === "" && P > 230) k = "Tidak Wajar";
    if (k === "" && P <= 15) k = "Mendekati Exp";
    if (k === "" && T === 0) k = "Tidak ada Turun Pajang";
    if (k === "" && P > 15 && E > T) k = "Normal";
    var pj = "";
    if (starts(k, "Mendekati Exp")) pj = "Masalah";
    if (starts(k, "EXPIRED") && pj === "") pj = "Masalah";
    var catOk = !starts(cat, "10405") && !starts(cat, "10420");
    if (starts(k, "Di atas Umur Produck") && kat === "FOOD" && catOk) pj = "Masalah";
    if (starts(k, "Tidak Wajar") && kat === "FOOD" && catOk) pj = "Masalah";
    if (pj === "") pj = "Normal";
    return { KATEGORI: kat, KETERANGAN: k, PENJELASAN: pj };
  }

  /* ---------- kolom laporan ---------- */
  var COLS_EXP = ["PRDCD", "NAMA", "LOKASI", "QTY", "KDSB", "CTN", "EXP_DATE", "ED_STORAGE", "UMUR_EXIST", "TPAJANG", "KETERANGAN", "PENJELASAN"];
  var COLS_RM = ["PRDCD", "NAMA", "LPP", "ZONA", "LT", "TIPE", "LOKASI", "QTY", "KDSB", "FRAC", "CTN", "EXP_DATE", "ED_STORAGE", "UMUR_EXIST", "TPAJANG", "PERSN", "KETERANGAN", "PENJELASAN", "ITEM", "CAT_COD", "KATEGORI"];
  var COLS_FIFO = ["PRDCD", "NAMA", "LPP", "ZONA", "LT", "TIPE", "LOKASI", "QTY", "QST", "KDSB", "FRAC", "CTN", "EXP_DATE", "EXP_MIN", "LOKST", "ED_STORAGE", "UMUR_EXIST", "TPAJANG", "PERSN", "KET", "ITEM"];
  var COLS_RES = ["ZONA", "EXPIRED", "MINUMUR", "MAXUMUR", "NORMAL", "NOTPAJANG", "TDKUMUR", "NOWAJAR"];
  var RES_KET = ["EXPIRED", "Mendekati Exp", "Di atas Umur Produck", "Normal", "Tidak ada Turun Pajang", "Tidak ada Umur Produck", "Tidak Wajar"];
  var DEC2 = { CTN: 1, ED_STORAGE: 1, UMUR_EXIST: 1, TPAJANG: 1, PERSN: 1 };
  var DATES = { EXP_DATE: 1, EXP_MIN: 1 };

  function cell(r, c) {
    var v = r[c];
    if (DATES[c]) return fmtDate(v);
    if (DEC2[c]) return v.toFixed(2);
    if (typeof v === "number") return String(v);
    return rtrim(v);
  }
  function table(header, list) { return { header: header, rows: list.map(function (r) { return header.map(function (c) { return cell(r, c); }); }), count: list.length }; }

  /* ======================================================================
     expRun(inp, opt)
     inp.tanggal  "DD/MM/YYYY" = DATE() acuan ED_STORAGE
     inp.lpp / umur / storage / disp = teks CSV;  inp.rm / fokus = teks CSV atau null
     inp.masterdc = [{PRDCD,KDSB,FRAC,CAT_COD}]; inp.pspq = [[LT,ZONA],...] atau null (bawaan)
     ====================================================================== */
  function expRun(inp, opt) {
    opt = opt || {};
    var log = opt.log || function () {}, prog = opt.prog || function () {}, STEP = 10, st0 = 0;
    function step(label) { st0++; prog(st0, STEP, label); log(label); }
    var mt = /^\s*(\d{1,2})\/(\d{1,2})\/(\d{4})\s*$/.exec(inp.tanggal || "");
    var refYmd = mt ? ddmmyyyy(inp.tanggal) : "";
    if (!refYmd) throw new Error("Tanggal acuan harus DD/MM/YYYY yang valid.");
    var refDay = dayNo(refYmd);
    var stats = { tanggal: inp.tanggal }, notes = [];

    step("Impor LPP.csv -> SO");
    var so = importSo(parseCsv(inp.lpp)); stats.so = so.length;
    step("Impor UMUR.csv -> EXPE");
    var expe = importExpe(parseCsv(inp.umur)); stats.expe = expe.length;
    step("Impor STORAGE.csv -> STORA");
    var stora = importLoc(parseCsv(inp.storage), 2, 9, 14, 5, 6, 32, "STORAGE"); stats.stora = stora.length;
    step("Impor DISP.csv -> DISX, gabung STORA -> ST");
    var disx = importLoc(parseCsv(inp.disp), 3, 9, 12, 5, 6, 40, "DISPLAY"); stats.disp = disx.length;
    var st = disx.concat(stora).map(function (r) {
      return { PRDCD: r.PRDCD, NAMA: r.NAMA, TIPE: r.TIPE, LOKASI: r.LOKASI, QTY: r.QTY, EXP_DATE: r.EXP_DATE, LT: pad(r.LOKASI, 2).slice(0, 2) };
    });
    stats.stRaw = st.length;

    step("LPP dari SO (hapus LPP<=0)");
    var soMap = {};
    so.forEach(function (r) { var k = rtrim(r.PRDCD); if (!(k in soMap)) soMap[k] = r; });
    st = st.filter(function (r) { var m = soMap[rtrim(r.PRDCD)]; r.LPP = m ? m.LPP : 0; return r.LPP > 0; });
    stats.stLpp = st.length;

    step("KDSB/FRAC/CAT_COD dari MASTERDC (hapus FRAC=0)");
    var mdcMap = {};
    (inp.masterdc || []).forEach(function (r) { var k = rtrim(r.PRDCD); if (!(k in mdcMap)) mdcMap[k] = r; });
    st = st.filter(function (r) {
      var m = mdcMap[rtrim(r.PRDCD)];
      r.KDSB = m ? ch(rtrim(m.KDSB), 2) : "";
      r.FRAC = m ? rd(Number(m.FRAC) || 0, 0) : 0;
      r.CAT_COD = m ? ch(rtrim(m.CAT_COD), 6) : "";
      return r.FRAC !== 0;
    });
    st.forEach(function (r) {
      r.CTN = rd(r.QTY / r.FRAC, 2);
      r.ED_STORAGE = r.EXP_DATE ? rd((dayNo(r.EXP_DATE) - refDay) / 30, 2) : 0;
    });
    stats.stMdc = st.length;

    step("ZONA dari PSPQ, UMUR_EXIST/TPAJANG dari EXPE");
    var pspq = inp.pspq || PSPQ_DEFAULT, ltMap = {}, zset = {};
    pspq.forEach(function (p) {
      var k = pad(p[0], 2); if (!(k in ltMap)) ltMap[k] = p[1];
      zset[pad(p[1], 2)] = 1;
    });
    var zones = Object.keys(zset).sort();
    var expMap = {};
    expe.forEach(function (r) { var k = rtrim(r.PRDCD); if (!(k in expMap)) expMap[k] = r; });
    st.forEach(function (r) {
      var z = ltMap[pad(r.LT, 2)];
      r.ZONA = (z === undefined || rtrim(z) === "") ? "00" : pad(z, 2);
      var m = expMap[rtrim(r.PRDCD)];
      r.UMUR_EXIST = m ? m.AXIST : 0;
      r.TPAJANG = m ? m.TURNPJG : 0;
      r.PERSN = r.UMUR_EXIST > 0 ? rd(r.ED_STORAGE / r.UMUR_EXIST * 100, 2) : 0;
      var c = classify(r);
      r.KATEGORI = c.KATEGORI; r.KETERANGAN = c.KETERANGAN; r.PENJELASAN = c.PENJELASAN;
    });
    st = st.filter(function (r) { return !starts(r.LT, "A1") && !starts(r.LT, "B1"); });
    st.forEach(function (r) { r.ITEM = 1; });
    stats.st = st.length;

    step("Laporan EXPSTORAGE, EXPDISPLAY, REXPDATE, RDISEXPDATE");
    var rep = {};
    var isStor = function (r) { return starts(r.TIPE, "STORAGE"); };
    var isDisp = function (r) { return starts(r.TIPE, "DISPLAY"); };
    var dispFood = function (r) { return isDisp(r) && r.CAT_COD.charAt(0) === "1"; };
    rep.EXPSTORAGE = table(COLS_EXP, st.filter(isStor));
    rep.EXPDISPLAY = table(COLS_EXP, st.filter(dispFood));
    function resume(list) {
      var cnt = {};
      list.forEach(function (r) { var k = pad(r.ZONA, 2) + "|" + rtrim(r.KETERANGAN); cnt[k] = (cnt[k] || 0) + 1; });
      var rows = zones.map(function (z) {
        var zz = starts(z, "NR") ? "00" : z;
        return [zz].concat(RES_KET.map(function (kv) { return String(cnt[pad(zz, 2) + "|" + kv] || 0); }));
      });
      return { header: COLS_RES, rows: rows, count: rows.length };
    }
    rep.REXPDATE = resume(st.filter(function (r) { return isStor(r) && starts(r.PENJELASAN, "Masalah"); }));
    rep.RDISEXPDATE = resume(st.filter(dispFood));

    step("RM dan EXPRM");
    function keySet(text, skip) {
      var s = {}; if (!text) return s;
      parseCsv(text).forEach(function (r) { var v = ch(col(r, 0), 8); if (!(skip && starts(v, skip))) s[rtrim(v)] = 1; });
      return s;
    }
    var rm = keySet(inp.rm, "PRDCD");
    var rmRows = st.filter(function (r) { return rm[rtrim(r.PRDCD)] === 1 && !starts(r.ZONA, "NR") && starts(r.PENJELASAN, "Masalah"); });
    rep.RM = table(COLS_RM, rmRows);
    rep.EXPRM = resume(rmRows);
    if (!inp.rm) notes.push("RM.csv tidak diisi: laporan RM, EXPRM dan FIFO kosong.");

    step("FIFO dan FOKUS_TDKFIFO");
    var minDate = {}, firstQty = {}, firstLoc = {};
    stora.forEach(function (s) {
      var k = rtrim(s.PRDCD);
      if (!(k in firstQty)) firstQty[k] = s.QTY;
      var kd = k + "|" + s.EXP_DATE;
      if (!(kd in firstLoc)) firstLoc[kd] = s.LOKASI;
      if (blankKey(s.PRDCD)) return;
      if (!(k in minDate) || s.EXP_DATE < minDate[k]) minDate[k] = s.EXP_DATE;
    });
    var fifo = [];
    st.forEach(function (r) {
      if (!isDisp(r)) return;
      var k = rtrim(r.PRDCD), f = {};
      Object.keys(r).forEach(function (c) { f[c] = r[c]; });
      f.LOKASI = ch(r.LOKASI, 12);
      f.EXP_MIN = k in minDate ? minDate[k] : "";
      f.QST = k in firstQty ? firstQty[k] : 0;
      var lk = k + "|" + f.EXP_MIN;
      f.LOKST = lk in firstLoc ? firstLoc[lk] : "";
      f.KET = f.EXP_DATE > f.EXP_MIN ? "TDK FIFO" : "";
      fifo.push(f);
    });
    var tdk = function (f) { return starts(f.KET, "TDK FIFO") && f.QST > 0; };
    rep.FIFO = table(COLS_FIFO, fifo.filter(function (f) { return rm[rtrim(f.PRDCD)] === 1 && tdk(f); }));
    var fokus = keySet(inp.fokus, null);
    rep.FOKUS_TDKFIFO = table(COLS_FIFO, fifo.filter(function (f) { return fokus[rtrim(f.PRDCD)] === 1 && tdk(f); }));
    if (!inp.fokus) notes.push("FOKUS.csv tidak diisi: laporan FOKUS_TDKFIFO kosong.");
    stats.tdkFifo = fifo.filter(tdk).length;
    stats.zones = zones.length;
    return { reports: rep, stats: stats, notes: notes };
  }

  /* ======================================================================
     v1.66 — BANDING dengan hasil FoxPro. rep = {header, rows} (hasil aplikasi),
     dbf = {fields, records} (KKSOCORE.parseDbf dari HASIL\\*.DBF).
     Sel per sel: tanggal DD/MM/YYYY = YYYYMMDD, angka dibanding numerik, teks tanpa spasi kanan.
     ====================================================================== */
  function normYmd(v) {
    var s = String(v === null || v === undefined ? "" : v).trim(), m = /^(\d{2})\/(\d{2})\/(\d{4})$/.exec(s);
    return m ? m[3] + m[2] + m[1] : s;
  }
  function normCell(t, v) {
    if (t === "N" || t === "F" || t === "I" || t === "B") { var x = Number(v); return String(Math.round((isNaN(x) ? 0 : x) * 1e6) / 1e6); }
    if (t === "D") return normYmd(v);
    return rtrim(v);
  }
  function compareDbf(rep, dbf, opt) {
    var maxAll = (opt && opt.maxAll) || 2000, i, j;
    var fmap = {}, hset = {}, cols = [], onlyApp = [], onlyDbf = [];
    dbf.fields.forEach(function (f) { fmap[f.name.toUpperCase()] = f; });
    rep.header.forEach(function (c) { hset[c] = 1; (fmap[c] ? cols : onlyApp).push(c); });
    dbf.fields.forEach(function (f) { if (!hset[f.name.toUpperCase()]) onlyDbf.push(f.name); });
    var ai = cols.map(function (c) { return rep.header.indexOf(c); });
    var A = rep.rows.map(function (r) { return cols.map(function (c, q) { return normCell(fmap[c].type, r[ai[q]]); }); });
    var B = dbf.records.map(function (r) { return cols.map(function (c) { var f = fmap[c]; return normCell(f.type, r[f.name]); }); });
    var kc = cols.indexOf("PRDCD") >= 0 ? cols.indexOf("PRDCD") : cols.indexOf("ZONA");
    var n = Math.min(A.length, B.length), rowsDiff = 0, colDiff = {}, diffs = [];
    for (i = 0; i < n; i++) {
      var bad = false;
      for (j = 0; j < cols.length; j++) if (A[i][j] !== B[i][j]) {
        bad = true; colDiff[cols[j]] = (colDiff[cols[j]] || 0) + 1;
        if (diffs.length < maxAll) diffs.push({ baris: i + 1, kunci: kc >= 0 ? A[i][kc] : "", kolom: cols[j], app: A[i][j], foxpro: B[i][j] });
      }
      if (bad) rowsDiff++;
    }
    /* baris yang hanya ada di satu sisi (tidak peduli urutan) */
    var kA = A.map(function (r) { return r.join("\u0001"); }), kB = B.map(function (r) { return r.join("\u0001"); });
    var cA = {}, cB = {}, onlyInApp = [], onlyInDbf = [];
    kA.forEach(function (k) { cA[k] = (cA[k] || 0) + 1; });
    kB.forEach(function (k) { cB[k] = (cB[k] || 0) + 1; });
    kA.forEach(function (k, q) { if (cB[k] > 0) cB[k]--; else onlyInApp.push(q); });
    kB.forEach(function (k, q) { if (cA[k] > 0) cA[k]--; else onlyInDbf.push(q); });
    var struct = onlyApp.length + onlyDbf.length > 0;
    var status = (!struct && A.length === B.length && rowsDiff === 0) ? "SAMA"
      : (!struct && !onlyInApp.length && !onlyInDbf.length) ? "BEDA URUTAN" : "BEDA";
    function show(list, M) { return list.slice(0, maxAll).map(function (q) { return { baris: q + 1, isi: M[q].join(" | ") }; }); }
    return { nApp: A.length, nDbf: B.length, cols: cols, onlyApp: onlyApp, onlyDbf: onlyDbf, rowsDiff: rowsDiff, colDiff: colDiff, diffs: diffs,
             nOnlyApp: onlyInApp.length, nOnlyDbf: onlyInDbf.length, onlyInApp: show(onlyInApp, A), onlyInDbf: show(onlyInDbf, B), status: status };
  }

  return { expRun: expRun, parseCsv: parseCsv, csvJoin: csvJoin, classify: classify, rd: rd, val: val, compareDbf: compareDbf };
});

/* ==================== UI MODUL EXPDATE ==================== */
(function () {
  "use strict";
  var $ = function (id) { return document.getElementById(id); };
  var CP = (typeof window.CP === "object" && window.CP) ? window.CP : null;
  var CORE = window.EXPDATECORE, K = window.KKSOCORE;
  var UP = {};      /* kunci -> File (pilihan sesi ini) */
  var SAVED = {};   /* kunci -> {name, buf} (tersimpan di penyimpanan aplikasi) */
  var PERSIST = { Umur: 1, Pspq: 1, Rm: 1, Fok: 1 };
  var lastOut = null, running = false;
  var HASIL_ORDER = ["EXPSTORAGE", "EXPDISPLAY", "REXPDATE", "RDISEXPDATE", "RM", "EXPRM", "FIFO", "FOKUS_TDKFIFO"];
  var HASIL_DESC = {
    EXPSTORAGE: "Detail umur exp lokasi STORAGE", EXPDISPLAY: "Detail umur exp DISPLAY kategori 1xxxx",
    REXPDATE: "Resume per ZONA — STORAGE bermasalah", RDISEXPDATE: "Resume per ZONA — DISPLAY",
    RM: "Detail bermasalah khusus PLU di RM.csv", EXPRM: "Resume per ZONA — RM",
    FIFO: "DISPLAY tidak FIFO (PLU RM.csv)", FOKUS_TDKFIFO: "DISPLAY tidak FIFO (PLU FOKUS.csv)"
  };

  function esc(v) { return String(v == null ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function pad(n) { return n < 10 ? "0" + n : "" + n; }
  function J() { var p = []; for (var i = 0; i < arguments.length; i++) { var s = String(arguments[i]); if (s) p.push(s.replace(/[\\/]+$/, "")); } return p.join("\\"); }
  function log(msg) {
    var el = $("expLog"); if (!el) return;
    var d = new Date(), div = document.createElement("div");
    div.textContent = "[" + pad(d.getHours()) + ":" + pad(d.getMinutes()) + ":" + pad(d.getSeconds()) + "] " + msg;
    el.appendChild(div); el.scrollTop = el.scrollHeight;
  }
  function prog(done, total, label) {
    var pct = Math.floor(done / total * 100);
    $("expBar").style.width = pct + "%"; $("expStep").textContent = pct + "% - " + label;
  }
  function setTxt(id, v) { var el = $(id); if (el) el.textContent = v; }
  function modal(title, html) {
    if (CP && CP.showModal) CP.showModal(title, html, [{ label: "OK", value: true, cls: "primary" }]);
    else { try { alert(String(html).replace(/<br\s*\/?>/g, "\n").replace(/&[a-z]+;/g, " ")); } catch (e) {} }
  }
  function download(name, data) {
    var a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([data], { type: "text/csv;charset=utf-8" })); a.download = name;
    document.body.appendChild(a); a.click();
    setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 400);
  }
  function todayStr() { var d = new Date(); return pad(d.getDate()) + "/" + pad(d.getMonth() + 1) + "/" + d.getFullYear(); }
  function decodeBuf(buf) {
    try { return new TextDecoder("utf-8", { fatal: true }).decode(buf); }
    catch (e) { return new TextDecoder("windows-1252").decode(buf); }
  }
  function readBuf(f) {
    if (f.arrayBuffer) return f.arrayBuffer();
    return new Promise(function (res, rej) {
      var fr = new FileReader();
      fr.onload = function () { res(fr.result); };
      fr.onerror = function () { rej(new Error("Gagal membaca file " + f.name)); };
      fr.readAsArrayBuffer(f);
    });
  }

  /* ---------- upload; Umur/Pspq/Rm/Fok disimpan di penyimpanan aplikasi sampai diganti ---------- */
  function bind(k) {
    var btn = $("exp" + k + "Btn"), inp = $("exp" + k + "Input"), nm = $("exp" + k + "Name"), st = $("exp" + k + "Stat");
    if (!btn || !inp) return;
    btn.addEventListener("click", function () { inp.click(); });
    inp.addEventListener("change", function () {
      var f = inp.files && inp.files[0]; if (!f) return;
      UP[k] = f; nm.textContent = f.name; st.textContent = (f.size / 1024).toFixed(0) + " KB";
      if (!PERSIST[k]) return;
      readBuf(f).then(function (buf) {
        SAVED[k] = { name: f.name, buf: buf };
        return dbPut("settings", "expdate_" + k, { name: f.name, buf: buf, ts: Date.now() });
      }).then(function () { st.textContent += " · tersimpan"; }).catch(function () {});
    });
  }
  ["Lpp", "Disp", "Sto", "Umur", "Mdc", "Pspq", "Rm", "Fok"].forEach(bind);
  Object.keys(PERSIST).forEach(function (k) {
    try {
      dbGet("settings", "expdate_" + k).then(function (rec) {
        if (!rec || !rec.buf || UP[k]) return;
        SAVED[k] = { name: rec.name, buf: rec.buf };
        $("exp" + k + "Name").textContent = rec.name;
        $("exp" + k + "Stat").textContent = "tersimpan " + new Date(rec.ts).toLocaleDateString("id-ID");
      }).catch(function () {});
    } catch (e) {}
  });
  function source(k) { /* -> Promise<{name, buf}|null> */
    if (UP[k]) return readBuf(UP[k]).then(function (buf) { return { name: UP[k].name, buf: buf }; });
    return Promise.resolve(SAVED[k] || null);
  }

  /* ---------- MASTERDC & PSPQ (.DBF/.CSV) ---------- */
  function pick(o, names) { for (var i = 0; i < names.length; i++) if (names[i] in o) return o[names[i]]; return ""; }
  function tableRows(src, need, label) { /* -> array objek berkunci nama kolom (huruf besar) */
    if (/\.dbf$/i.test(src.name)) {
      var d = K.parseDbf(src.buf), have = d.fields.map(function (f) { return f.name.toUpperCase(); });
      need.forEach(function (n) { if (have.indexOf(n) < 0) throw new Error(label + ": kolom " + n + " tidak ada."); });
      return d.records;
    }
    var c = K.csvDict(decodeBuf(src.buf));
    need.forEach(function (n) { if (c.header.indexOf(n) < 0) throw new Error(label + ": kolom " + n + " tidak ada."); });
    return c.rows;
  }
  function mdcRecords(src) {
    return tableRows(src, ["PRDCD", "KDSB", "FRAC", "CAT_COD"], "MASTERDC").map(function (r) {
      return { PRDCD: String(pick(r, ["PRDCD"])), KDSB: String(pick(r, ["KDSB"])), FRAC: K.toNum(pick(r, ["FRAC"])), CAT_COD: String(pick(r, ["CAT_COD"])) };
    });
  }
  function pspqPairs(src) {
    return tableRows(src, ["LT", "ZONA"], "PSPQ").map(function (r) { return [String(r.LT), String(r.ZONA)]; });
  }

  /* ---------- hasil ---------- */
  function names() { return lastOut ? HASIL_ORDER.filter(function (n) { return lastOut.reports[n]; }) : []; }
  function csvOf(nm) { var r = lastOut.reports[nm]; return CORE.csvJoin(r.header, r.rows); }
  function ymd() { var t = lastOut.stats.tanggal.split("/"); return t[2] + t[1] + t[0]; }
  window.expDownloadCsv = function (nm) { if (lastOut && lastOut.reports[nm]) download("EXPDATE_" + nm + "_" + ymd() + ".csv", csvOf(nm)); };
  window.expDownloadAll = function () {
    var ns = names(), i = 0;
    (function next() { if (i < ns.length) { window.expDownloadCsv(ns[i++]); setTimeout(next, 350); } })();
  };
  function expDir() {
    /* v1.92: laporan EXPDATE disimpan ke FOLDER DATA\\laporan (satu folder
       bersama KKSO & PERUBAHAN minor/frac/kdsb — dibuat otomatis saat menyimpan) */
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "laporan"); } catch (e) {}
    return null;
  }
  /* v2.3: folder CETAK — hasil EXPDISPLAY & EXPSTORAGE dari fitur ini juga
     disalin ke folder sendiri "cetak" (dibuat otomatis saat proses), satu
     folder bersama LINEVIRTUAL dari KKSO. */
  function cetakDir() {
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "cetak"); } catch (e) {}
    return null;
  }
  async function writeHasil(out) {
    var ed = expDir();
    if (!CP || !CP.saveOutputs || !ed) { log("Folder data tidak aktif — laporan hanya bisa diunduh (CSV)."); return false; }
    var cd = cetakDir(), cetak = [];
    var files = names().map(function (nm) { return { name: nm + ".csv", path: J(ed, nm + ".csv"), data: csvOf(nm) }; });
    /* v2.3: EXPDISPLAY & EXPSTORAGE juga ke folder sendiri "cetak" */
    if (cd) ["EXPDISPLAY", "EXPSTORAGE"].forEach(function (nm) {
      var rep = out.reports[nm];
      if (!rep) return;
      cetak.push({ name: nm + ".csv", path: J(cd, nm + ".csv"), data: CORE.csvJoin(rep.header, rep.rows) });
    });
    var r = await CP.saveOutputs(files.concat(cetak), log);
    log("✓ " + files.length + " laporan tersimpan ke " + ed);
    if (cetak.length) log("✓ " + cetak.length + " laporan CETAK tersimpan ke " + cd + " (folder sendiri \"cetak\", dibuat otomatis saat proses)");
    return true;
  }
  window.expSaveFolder = async function () {
    if (!lastOut) return;
    try { await writeHasil(lastOut); } catch (e) { log("✗ Gagal simpan ke folder: " + (e.message || e)); modal("Gagal simpan ke folder", esc(e.message || e)); }
  };
  window.expRenderPrev = function () {
    var nm = $("expPrevSel").value, head = $("expPrevHead"), body = $("expPrevBody"), info = $("expPrevInfo");
    head.innerHTML = ""; body.innerHTML = ""; info.textContent = "";
    if (!lastOut || !nm || !lastOut.reports[nm]) return;
    var rep = lastOut.reports[nm], N = Math.min(rep.rows.length, 100), html = "", i;
    head.innerHTML = "<tr>" + rep.header.map(function (h) { return "<th>" + esc(h) + "</th>"; }).join("") + "</tr>";
    for (i = 0; i < N; i++) html += "<tr>" + rep.rows[i].map(function (v) { return "<td>" + esc(v) + "</td>"; }).join("") + "</tr>";
    body.innerHTML = html;
    info.textContent = "Menampilkan " + N + " dari " + rep.count + " baris. Unduh CSV untuk isi penuh.";
  };
  function renderResults(out) {
    var s = out.stats;
    [s.so, s.expe, s.stora, s.disp, s.stLpp, s.stMdc, s.st, s.tdkFifo].forEach(function (v, i) { setTxt("expS" + (i + 1), v); });
    setTxt("expPillInfo", "Tanggal acuan " + s.tanggal + " · 8 laporan HASIL — tersimpan otomatis ke FOLDER DATA\\laporan\\ · EXPDISPLAY & EXPSTORAGE juga ke FOLDER DATA\\cetak\\");
    var dl = $("expDl"), sel = $("expPrevSel"); dl.innerHTML = ""; sel.innerHTML = "";
    names().forEach(function (nm) {
      var rep = out.reports[nm], b = document.createElement("button"), o = document.createElement("option");
      b.className = "cpBtn"; b.title = HASIL_DESC[nm];
      b.innerHTML = "&#11015; " + esc(nm) + " (" + rep.count + ")";
      b.onclick = function () { window.expDownloadCsv(nm); };
      dl.appendChild(b);
      o.value = nm; o.textContent = nm + " — " + HASIL_DESC[nm] + " (" + rep.count + " baris)"; sel.appendChild(o);
    });
    window.expRenderPrev();
  }

  /* ---------- proses ---------- */
  window.expStart = async function () {
    if (running) return;
    var need = [];
    if (!UP.Lpp) need.push("LPP.csv");
    if (!UP.Disp) need.push("DISP.csv");
    if (!UP.Sto) need.push("STORAGE.csv");
    if (!UP.Umur && !SAVED.Umur) need.push("UMUR.csv");
    if (!UP.Mdc) need.push("MASTERDC (.DBF atau .CSV)");
    if (need.length) { modal("File belum lengkap", "File wajib belum dipilih:<br><br>" + need.map(function (x) { return "&bull; " + esc(x); }).join("<br>")); return; }
    var tgl = ($("expTgl").value || "").trim() || todayStr();
    $("expTgl").value = tgl;
    running = true; $("expBtn").disabled = true;
    $("expResults").classList.add("hidden"); $("expLog").innerHTML = ""; $("expBar").style.width = "0%"; $("expSummary").style.display = "none";
    cmpLast = null; $("expCmpOut").innerHTML = ""; setTxt("expCmpName", "belum dipilih");
    log("EXPDATE mulai — tanggal acuan " + tgl + ".");
    var t0 = Date.now();
    try {
      var lpp = await source("Lpp"), disp = await source("Disp"), sto = await source("Sto"), umur = await source("Umur"), mdc = await source("Mdc");
      var pspq = await source("Pspq"), rm = await source("Rm"), fok = await source("Fok");
      /* v1.79: STORAGE = file STOR dari slot SUMBER; berformat .DBF tidak bisa dibaca mesin expdate */
      if (sto && /\.dbf$/i.test(String(sto.name || ""))) throw new Error("STORAGE untuk EXPDATE harus CSV — file STOR dari SUMBER berformat .DBF tidak bisa dibaca mesin expdate. Upload versi CSV ke slot STOR di SUMBER DATA (file yang sama dipakai KKSO).");
      var inp = {
        tanggal: tgl, lpp: decodeBuf(lpp.buf), disp: decodeBuf(disp.buf), storage: decodeBuf(sto.buf), umur: decodeBuf(umur.buf),
        masterdc: mdcRecords(mdc), pspq: pspq ? pspqPairs(pspq) : null,
        rm: rm ? decodeBuf(rm.buf) : null, fokus: fok ? decodeBuf(fok.buf) : null
      };
      /* v1.78: di dalam exe, coba mesin native Rust dulu (8 laporan umur exp
         dihitung host, identik hasilnya - uji golden-vector); null -> mesin JS. */
      var out = null;
      try { out = (CP && CP.processExpdateHost) ? await CP.processExpdateHost(inp, { log: log, prog: prog }) : null; } catch (eH) { throw eH; }
      if (!out) out = CORE.expRun(inp, { log: log, prog: prog });
      lastOut = out; renderResults(out); $("expResults").classList.remove("hidden");
      var s = out.stats, el = $("expSummary"), lines = [];
      lines.push("<b>EXPDATE selesai dalam " + ((Date.now() - t0) / 1000).toFixed(1) + " detik.</b> Gabungan DISPLAY+STORAGE " + s.stRaw + " baris → LPP&gt;0: " + s.stLpp + " → FRAC&gt;0: " + s.stMdc + " → akhir " + s.st + ".");
      lines.push("Laporan: " + names().map(function (n) { return esc(n) + " (" + out.reports[n].count + ")"; }).join(", ") + ".");
      lines.push("Laporan CETAK: EXPDISPLAY & EXPSTORAGE otomatis juga disalin ke FOLDER DATA\\cetak\\.");
      if (out.notes.length) lines.push("Catatan: " + out.notes.map(esc).join(" "));
      el.style.display = "block"; el.innerHTML = lines.map(function (l) { return "<div>" + l + "</div>"; }).join("");
      try { await writeHasil(out); } catch (eF) { log("Catatan: laporan tidak ditulis ke folder — " + (eF.message || eF) + ". Gunakan SIMPAN HASIL KE FOLDER DATA / unduh CSV."); }
    } catch (e) {
      log("✗ GAGAL: " + (e.message || e));
      modal("EXPDATE berhenti", esc(e.message || e));
    } finally { running = false; $("expBtn").disabled = false; }
  };

  /* ---------- banding dengan hasil FoxPro (HASIL\*.DBF); nama file = nama laporan ---------- */
  var cmpLast = null;
  function renderCmp(res, skip) {
    var h = [], ok = res.filter(function (r) { return r.status === "SAMA"; }).length;
    h.push('<div class="status">' + ok + " dari " + res.length + " laporan SAMA persis." + (skip.length ? " Dilewati (nama file bukan laporan): " + esc(skip.join(", ")) : "") + "</div>");
    h.push('<div class="tablewrap"><table><thead><tr><th>LAPORAN</th><th>BARIS APP</th><th>BARIS FOXPRO</th><th>BARIS BEDA</th><th>HANYA DI APP</th><th>HANYA DI FOXPRO</th><th>STATUS</th></tr></thead><tbody>');
    res.forEach(function (r) {
      if (r.error) { h.push("<tr><td>" + esc(r.name) + '</td><td colspan="5">' + esc(r.error) + '</td><td class="red"><b>GAGAL BACA</b></td></tr>'); return; }
      h.push("<tr><td>" + esc(r.name) + "</td><td>" + r.nApp + "</td><td>" + r.nDbf + "</td><td>" + r.rowsDiff + "</td><td>" + r.nOnlyApp + "</td><td>" + r.nOnlyDbf +
        '</td><td class="' + (r.status === "SAMA" ? "green" : "red") + '"><b>' + r.status + "</b></td></tr>");
    });
    h.push("</tbody></table></div>");
    var anyDiff = false;
    res.forEach(function (r) {
      if (r.error || r.status === "SAMA") return;
      anyDiff = true;
      var d = [];
      if (r.onlyApp.length || r.onlyDbf.length) d.push("Kolom beda — hanya di app: " + (r.onlyApp.join(", ") || "-") + " · hanya di FoxPro: " + (r.onlyDbf.join(", ") || "-"));
      var cd = Object.keys(r.colDiff).map(function (c) { return c + " " + r.colDiff[c]; });
      if (cd.length) d.push("Sel beda per kolom: " + cd.join(", "));
      r.diffs.slice(0, 10).forEach(function (x) { d.push("baris " + x.baris + " [" + x.kunci + "] " + x.kolom + ": app=" + x.app + " · FoxPro=" + x.foxpro); });
      r.onlyInApp.slice(0, 5).forEach(function (x) { d.push("hanya di app, baris " + x.baris + ": " + x.isi); });
      r.onlyInDbf.slice(0, 5).forEach(function (x) { d.push("hanya di FoxPro, baris " + x.baris + ": " + x.isi); });
      h.push('<div class="status"><b>' + esc(r.name) + "</b>\n" + d.map(esc).join("\n") + "</div>");
    });
    if (anyDiff) h.push('<button class="secondary" onclick="expCmpDownload()">UNDUH PERBEDAAN (CSV)</button>');
    $("expCmpOut").innerHTML = h.join("");
  }
  async function expCompare(files) {
    if (!lastOut) { modal("Banding", "Proses EXPDATE dulu."); return; }
    var res = [], skip = [];
    for (var i = 0; i < files.length; i++) {
      var f = files[i], base = String(f.name).replace(/\.[^.]*$/, "").toUpperCase();
      if (HASIL_ORDER.indexOf(base) < 0 || !lastOut.reports[base]) { skip.push(f.name); continue; }
      try { var r = CORE.compareDbf(lastOut.reports[base], K.parseDbf(await readBuf(f))); r.name = base; res.push(r); }
      catch (e) { res.push({ name: base, error: e.message || String(e) }); }
    }
    res.sort(function (a, b) { return HASIL_ORDER.indexOf(a.name) - HASIL_ORDER.indexOf(b.name); });
    cmpLast = res; renderCmp(res, skip);
  }
  window.expCmpDownload = function () {
    if (!cmpLast) return;
    var rows = [];
    cmpLast.forEach(function (r) {
      if (r.error) return;
      r.diffs.forEach(function (x) { rows.push([r.name, "SEL BEDA", x.baris, x.kunci, x.kolom, x.app, x.foxpro]); });
      r.onlyInApp.forEach(function (x) { rows.push([r.name, "HANYA DI APP", x.baris, "", "", x.isi, ""]); });
      r.onlyInDbf.forEach(function (x) { rows.push([r.name, "HANYA DI FOXPRO", x.baris, "", "", "", x.isi]); });
    });
    download("EXPDATE_BANDING_FOXPRO_" + ymd() + ".csv", CORE.csvJoin(["LAPORAN", "JENIS", "BARIS", "KUNCI", "KOLOM", "APP", "FOXPRO"], rows));
  };
  (function () {
    var cb = $("expCmpBtn"), ci = $("expCmpInput");
    if (!cb || !ci) return;
    cb.addEventListener("click", function () { ci.click(); });
    ci.addEventListener("change", function () {
      var fs = Array.prototype.slice.call(ci.files || []); ci.value = "";
      if (!fs.length) return;
      setTxt("expCmpName", fs.map(function (f) { return f.name; }).join(", "));
      expCompare(fs);
    });
  })();

  try { $("expTgl").value = todayStr(); } catch (e) {}
})();
</script>
<script id="npbItbModule">
/* ==================== NPB NYELL v1.90 — FITUR ITEM TIDAK BERGERAK ====================
   Deteksi stok stagnan: Stuck 28/14/7/3 Hari (run stok sama mundur dari H-1).
   Input: TRNH HARIAN (TRNH1: STOCK01-06 = H-6..H-1 — diambil otomatis
   dari SUMBER setiap hari), TRNH BULANAN (TRNH2: STOCK07-31 = H-31..H-7
   — UPLOAD MANUAL, tidak diambil dari sumber; ingatkan update tiap akhir
   bulan), MASTERDC .DBF/.CSV (desc=DESC2/frac/acost/ptag/jtd/lt —
   lt masterdc MENANG, fallback LT TRNH1 bila kosong), ketplu (v2.6 —
   struktur plu,ket: kolom depo berisi NILAI KET, ket kosong -> Y, PLU
   tidak ada -> N; upload LANGSUNG di fitur ini, fallback penyimpanan
   permanen LINE00 api.ketplu/api.ketpluText). TGLUPD di TRNH1 ->
   tanggal proses; H-1 = TGLUPD-1 (kolom STOCK06), H-3 = TGLUPD-3 (STOCK04).
   Port modul Python item_tidak_bergerak.py (aplikasi lama). SESUAI PERMINTAAN
   PEMILIK ("memakai bahasa program rust") mesin fitur ini MURNI RUST native
   di host (src/itb.rs, endpoint /api/itb/process) — tidak ada mesin JS;
   di browser biasa (tanpa host) fitur menjelaskan bahwa aplikasi diperlukan.
   Keluaran: utama 12 kolom (prdcd,desc,frac,acost,ptag,stock06,stock04,gross,
   kriteria,jtd,lt,depo — hanya kriteria terisi & ptag != R; gross = acost *
   stock06) + history 41 kolom (SEMUA PLU, stock01-31 lengkap). v2.5: laporan
   utama "Item Tidak Bergerak.csv" ditulis ke FOLDER DATA\ITEM TIDAK BERGERAK\
   DAN JUGA ke FOLDER DATA\laporan\ (satu folder laporan bersama KKSO &
   EXPDATE); history_stock.csv HANYA ke FOLDER DATA\output\ — tidak lagi ke
   folder fitur (permintaan pemilik: "hasil proses item tidak bergerak
   dimasukkan juga ke laporan sedangkan history stock masukkan ke output
   saja"). Semua folder dibuat otomatis saat fitur diproses bila folder data
   aktif.
   ============================================================================================== */
(function () {
  "use strict";
  var $ = function (id) { return document.getElementById(id); };
  var CP = (typeof window.CP === "object" && window.CP) ? window.CP : null;
  var UP = {};          /* kunci -> File (pilihan sesi ini) */
  var lastOut = null, running = false;

  function esc(v) { return String(v == null ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function pad(n) { return n < 10 ? "0" + n : "" + n; }
  function J() { var p = []; for (var i = 0; i < arguments.length; i++) { var s = String(arguments[i]); if (s) p.push(s.replace(/[\\/]+$/, "")); } return p.join("\\"); }
  function log(msg) {
    var el = $("itbLog"); if (!el) return;
    var d = new Date(), div = document.createElement("div");
    div.textContent = "[" + pad(d.getHours()) + ":" + pad(d.getMinutes()) + ":" + pad(d.getSeconds()) + "] " + msg;
    el.appendChild(div); el.scrollTop = el.scrollHeight;
  }
  function prog(pct, label) { $("itbBar").style.width = pct + "%"; $("itbStep").textContent = pct + "% - " + label; }
  function setTxt(id, v) { var el = $(id); if (el) el.textContent = v; }
  function modal(title, html) {
    if (CP && CP.showModal) CP.showModal(title, html, [{ label: "OK", value: true, cls: "primary" }]);
    else { try { alert(String(html).replace(/<br\s*\/?>/g, "\n").replace(/&[a-z]+;/g, " ")); } catch (e) {} }
  }
  function download(name, data) {
    var a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([data], { type: "text/csv;charset=utf-8" })); a.download = name;
    document.body.appendChild(a); a.click();
    setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 400);
  }
  function decodeBuf(buf) {
    try { return new TextDecoder("utf-8", { fatal: true }).decode(buf); }
    catch (e) { return new TextDecoder("windows-1252").decode(buf); }
  }
  function readBuf(f) {
    if (f.arrayBuffer) return f.arrayBuffer();
    return new Promise(function (res, rej) {
      var fr = new FileReader();
      fr.onload = function () { res(fr.result); };
      fr.onerror = function () { rej(new Error("Gagal membaca file " + f.name)); };
      fr.readAsArrayBuffer(f);
    });
  }
  function hostB64(buf) {
    var u8 = new Uint8Array(buf), s = "", CH = 0x8000;
    for (var i = 0; i < u8.length; i += CH) s += String.fromCharCode.apply(null, u8.subarray(i, i + CH));
    return btoa(s);
  }

  /* ---------- upload TRNH1 / TRNH2 / MASTERDC ---------- */
  function bind(k) {
    var btn = $("itb" + k + "Btn"), inp = $("itb" + k + "Input"), nm = $("itb" + k + "Name"), st = $("itb" + k + "Stat");
    if (!btn || !inp) return;
    btn.addEventListener("click", function () { inp.click(); });
    inp.addEventListener("change", function () {
      var f = inp.files && inp.files[0]; if (!f) return;
      UP[k] = f; nm.textContent = f.name; st.textContent = (f.size / 1024).toFixed(0) + " KB";
    });
  }
  ["Trnh1", "Trnh2", "Mdc"].forEach(bind);

  /* ---------- ketplu (v2.6): upload LANGSUNG di fitur ini — struktur plu,ket.
     Kolom depo berisi NILAI KET dari ketplu (bukan lagi hanya Y/N); ket
     KOSONG -> "Y" (penanda keanggotaan); PLU tidak ada -> "N". Fallback
     bila belum ada upload sesi ini: penyimpanan permanen LINE00
     (api.ketplu / data\ketplu.csv). ---------- */
  function ketCount() { var n = 0; try { if (CP && CP.ketplu) for (var k in CP.ketplu) n++; } catch (e) {} return n; }
  var KETPLU = null; /* {text,count} teks ketplu upload sesi ini */
  function ketRefresh() {
    if (KETPLU) setTxt("itbKetStat", "upload: " + KETPLU.count + " PLU (plu,ket) — depo = nilai KET");
    else if (ketCount()) setTxt("itbKetStat", ketCount() + " PLU permanen LINE00 — depo = nilai KET");
    else setTxt("itbKetStat", "belum ada (depo semua N)");
  }
  ketRefresh();
  function ketPersist() {
    try { localStorage.setItem("js10_ketplu", CP.ketpluText()); } catch (e) {}
    try {
      if (CP && CP.mode === "folder" && CP.fs && CP.dataDir) {
        CP.fs.mkdirAll(CP.dataDir()).then(function () {
          CP.fs.writeText(CP.dataDir() + "\\ketplu.csv", CP.ketpluText()).catch(function () {});
        }).catch(function () {});
      }
    } catch (e) {}
  }
  async function ketUpload(file) {
    var buf = await readBuf(file), text = decodeBuf(buf);
    var parsed = (CP && CP.parseCsvDict) ? CP.parseCsvDict(text, CP.detectDelim(String(text).slice(0, 8192))) : null;
    if (!parsed) { modal("File ketplu tidak punya header", "File ketplu harus CSV berheader, struktur: <b>plu,ket</b>."); return; }
    var pluCol = CP.findCol(parsed.headers, ["PLU", "PRDCD"]);
    var ketCol = CP.findCol(parsed.headers, ["KET", "KETERANGAN"]);
    if (!pluCol) { modal("Kolom PLU tidak ada", "Header ketplu harus punya kolom <b>PLU</b> (struktur: plu,ket)."); return; }
    if (!ketCol) { modal("Kolom KET tidak ada", "Header ketplu harus punya kolom <b>KET</b> (struktur: plu,ket)."); return; }
    var dict = {}, n = 0;
    for (var i = 0; i < parsed.rows.length; i++) {
      var raw = CP.NStr(parsed.rows[i][pluCol]).trim();
      if (!raw) continue;
      var k = CP.normPlu(raw);
      var ket = CP.NStr(parsed.rows[i][ketCol]).trim();
      if (k && !(k in dict)) { dict[k] = ket; n++; }
    }
    if (!n) { modal("Tidak ada PLU", "Tidak ada baris PLU yang terbaca dari file ketplu."); return; }
    KETPLU = { text: text, count: n };
    setTxt("itbKetName", file.name);
    ketRefresh();
    log("ketplu upload: " + n + " PLU (struktur plu,ket) — kolom depo akan berisi nilai KET.");
    /* tawarkan simpan permanen ke data\ketplu.csv (LINE00) */
    try {
      if (CP && CP.ketplu) {
        var ans = await CP.showModal("Simpan ketplu permanen?",
          "Upload ketplu: " + n + " PLU.<br>Daftar lama (LINE00): " + ketCount() + " PLU.<br><br>TIMPA = ganti daftar permanen<br>GABUNG = tambah/perbarui<br>JANGAN = hanya dipakai proses sesi ini",
          [{ label: "Jangan", value: null, cls: "secondary" }, { label: "Gabung", value: "gabung", cls: "secondary" }, { label: "Timpa", value: "timpa", cls: "primary" }]);
        if (ans === "timpa" || ans === "gabung") {
          if (ans === "timpa") CP.ketplu = {};
          for (var a in dict) CP.ketplu[a] = dict[a];
          ketPersist();
          ketRefresh();
          log("ketplu tersimpan permanen (data\\ketplu.csv — " + ketCount() + " PLU).");
        }
      }
    } catch (e) {}
  }
  (function () {
    var btn = $("itbKetBtn"), inp = $("itbKetInput");
    if (!btn || !inp) return;
    btn.addEventListener("click", function () { inp.click(); });
    inp.addEventListener("change", function () {
      var f = inp.files && inp.files[0]; if (!f) return;
      Promise.resolve(ketUpload(f)).catch(function (e) { modal("Gagal baca ketplu.csv", esc(e.message || e)); });
      inp.value = "";
    });
  })();

  /* ---------- proses: mesin native Rust /api/itb/process ---------- */
  async function srcTab(k) {
    var f = UP[k];
    if (!f) return null;
    var buf = await readBuf(f);
    if (/\.dbf$/i.test(f.name || "")) return { kind: "dbf", b64: hostB64(buf) };
    return { kind: "csv", text: decodeBuf(buf) };
  }
  window.itbStart = async function () {
    if (running) return;
    var q = null;
    try { q = new URLSearchParams(location.search).get("npb"); } catch (e) {}
    if (!q) {
      modal("Perlu aplikasi (host)",
        "Fitur ITEM TIDAK BERGERAK memakai mesin native <b>Rust</b> di dalam aplikasi (Bli.exe / NPB NYELL.exe) sesuai permintaan pemilik fitur &mdash; tidak ada mesin JavaScript-nya.<br><br>Buka halaman ini lewat aplikasinya; di browser biasa fitur ini tidak tersedia.");
      return;
    }
    if (!UP.Trnh1 && !UP.Trnh2) {
      modal("File TRNH belum ada",
        "Upload minimal SATU file TRNH (boleh keduanya):<br><br>&bull; <b>TRNH HARIAN (TRNH1)</b> &mdash; stok H-1 s.d H-6 (kolom STOCK01-06) &mdash; diambil otomatis dari SUMBER setiap hari<br>&bull; <b>TRNH BULANAN (TRNH2)</b> &mdash; stok H-7 s.d H-31 (kolom STOCK07-31) &mdash; <b>UPLOAD MANUAL</b> (tidak diambil dari sumber; perbarui tiap akhir bulan)<br><br>File TRNH lengkap 31 hari juga bisa dipakai sendirian. TRNH HARIAN bisa diambil dari slot SUMBER DATA (tombol AMBIL DARI SUMBER); TRNH BULANAN hanya lewat tombol Upload di sini.");
      return;
    }
    running = true; $("itbBtn").disabled = true;
    $("itbResults").classList.add("hidden"); $("itbLog").innerHTML = ""; $("itbBar").style.width = "0%"; $("itbStep").textContent = "";
    log("ITEM TIDAK BERGERAK mulai — mesin native Rust (host).");
    var t0 = Date.now();
    try {
      log("ketplu: " + (KETPLU ? ("file upload sesi ini (" + KETPLU.count + " PLU, struktur plu,ket)") : (ketCount() ? ("penyimpanan permanen (" + ketCount() + " PLU)") : "belum ada — kolom depo semua N")));
      var body = {
        trnh1: await srcTab("Trnh1"),
        trnh2: await srcTab("Trnh2"),
        masterdc: await srcTab("Mdc"),
        ketplu: KETPLU ? KETPLU.text : (ketCount() ? CP.ketpluText() : null)
      };
      var pp = q.split(":"), BASE = "http://127.0.0.1:" + pp[0], TOKEN = pp[1];
      var r = await fetch(BASE + "/api/itb/process", { method: "POST", headers: { "X-NPB-Token": TOKEN, "Content-Type": "application/json" }, body: JSON.stringify(body) });
      var j = null;
      try { j = await r.json(); } catch (eJson) {}
      var lines = (j && j.log) ? j.log : [];
      for (var i = 0; i < lines.length; i++) {
        var lineS = String(lines[i]);
        log(lineS);
        var mSt = /^\[Step (\d+)\/6\]/.exec(lineS);
        if (mSt) prog(Math.floor(parseInt(mSt[1], 10) / 6 * 100), lineS.replace(/^\[Step \d+\/6\] /, ""));
      }
      if (!r.ok) throw new Error((j && j.error) ? j.error : ("HTTP " + r.status));
      prog(100, "selesai");
      lastOut = j.result;
      renderResults(lastOut);
      $("itbResults").classList.remove("hidden");
      var s = lastOut.stats, el = $("itbSummary"), ls = [];
      ls.push("<b>ITEM TIDAK BERGERAK selesai dalam " + ((Date.now() - t0) / 1000).toFixed(1) + " detik.</b> " + s.pluTotal + " PLU di TRNH &rarr; " + s.pluStuck + " PLU masuk laporan utama (dikeluarkan: " + s.excludedBlank + " kriteria kosong, " + s.excludedPtagR + " ptag R). Laporan utama tersimpan ke FOLDER DATA\\ITEM TIDAK BERGERAK\\ dan \\laporan\\; history_stock ke FOLDER DATA\\output\\.");
      if (lastOut.infoTgl) ls.push("Tanggal proses (TGLUPD) " + esc(lastOut.infoTgl.tglProses) + " &rarr; H-1 (stock06) = " + esc(lastOut.infoTgl.h1) + ", H-3 (stock04) = " + esc(lastOut.infoTgl.h3) + ".");
      el.style.display = "block"; el.innerHTML = ls.map(function (l) { return "<div>" + l + "</div>"; }).join("");
      try { await writeHasil(); } catch (eF) { log("Catatan: laporan tidak ditulis ke folder — " + (eF.message || eF) + ". Gunakan SIMPAN HASIL KE FOLDER DATA / unduh CSV."); }
    } catch (e) {
      log("\u2717 GAGAL: " + (e.message || e));
      modal("ITEM TIDAK BERGERAK berhenti", esc(e.message || e));
    } finally { running = false; $("itbBtn").disabled = false; }
  };

  /* ---------- hasil: statistik, unduh, preview, simpan folder ---------- */
  function parsePrev(csv, max) {
    var rows = (CP && CP.parseCsv) ? CP.parseCsv(String(csv || ""), ",") : String(csv || "").split(/\r?\n/);
    if (!rows || !rows.length) return null;
    return { head: rows[0], body: rows.slice(1, 1 + (max || 200)), count: rows.length - 1 };
  }
  window.itbDownloadCsv = function (which) {
    if (!lastOut) return;
    if (which === "history") download("history_stock.csv", "\uFEFF" + lastOut.historyCsv);
    else download("Item Tidak Bergerak.csv", "\uFEFF" + lastOut.mainCsv);
  };
  function itbDir() {
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "ITEM TIDAK BERGERAK"); } catch (e) {}
    return null;
  }
  /* v2.5: laporan utama JUGA ke FOLDER DATA\laporan\ (folder laporan bersama
     KKSO & EXPDATE); history_stock.csv HANYA ke FOLDER DATA\output\. */
  function lapDir() {
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "laporan"); } catch (e) {}
    return null;
  }
  function outDir() {
    try { if (CP && CP.baseDir && CP.baseDir.indexOf("[") === 0 && CP.baseDir.indexOf("BELUM DIPILIH") < 0) return J(CP.baseDir, "output"); } catch (e) {}
    return null;
  }
  async function writeHasil() {
    var ed = itbDir(), ld = lapDir(), od = outDir();
    if (!CP || !CP.saveOutputs || !ed) { log("Folder data tidak aktif — laporan hanya bisa diunduh (CSV)."); return false; }
    var files = [
      { name: "Item Tidak Bergerak.csv", path: J(ed, "Item Tidak Bergerak.csv"), data: lastOut.mainCsv }
    ];
    if (ld) files.push({ name: "Item Tidak Bergerak.csv", path: J(ld, "Item Tidak Bergerak.csv"), data: lastOut.mainCsv });
    if (od) files.push({ name: "history_stock.csv", path: J(od, "history_stock.csv"), data: lastOut.historyCsv });
    var r = await CP.saveOutputs(files, log);
    log("\u2713 " + r.written.length + " file tersimpan — laporan utama ke " + ed + (ld ? " dan " + ld : "") + ", history_stock ke " + (od || "output") + " (laporan utama juga masuk folder laporan; history hanya ke folder output — v2.5)");
    return true;
  }
  window.itbSaveFolder = async function () {
    if (!lastOut) return;
    try { await writeHasil(); } catch (e) { log("\u2717 Gagal simpan ke folder: " + (e.message || e)); modal("Gagal simpan ke folder", esc(e.message || e)); }
  };
  function renderResults(out) {
    var ns = out.nStuck || {};
    setTxt("itbS1", out.stats.pluTotal);
    setTxt("itbS2", out.stats.pluStuck);
    setTxt("itbS3", ns["Stuck 28 Hari"] || 0);
    setTxt("itbS4", ns["Stuck 14 Hari"] || 0);
    setTxt("itbS5", ns["Stuck 7 Hari"] || 0);
    setTxt("itbS6", ns["Stuck 3 Hari"] || 0);
    var it = out.infoTgl;
    setTxt("itbPillInfo", it ? ("Tanggal proses " + it.tglProses + " · H-1 = " + it.h1 + " (stock06) · H-3 = " + it.h3 + " (stock04)") : "TGLUPD tidak ada — mapping kolom tetap (stock06 = H-1, stock04 = H-3)");
    var p = parsePrev(out.mainCsv, 200), head = $("itbPrevHead"), body = $("itbPrevBody");
    if (head) head.innerHTML = "";
    if (body) body.innerHTML = "";
    if (p) {
      var h = "<tr>" + p.head.map(function (x) { return "<th>" + esc(x) + "</th>"; }).join("") + "</tr>", b = "";
      for (var i = 0; i < p.body.length; i++) b += "<tr>" + p.body[i].map(function (v) { return "<td>" + esc(v) + "</td>"; }).join("") + "</tr>";
      if (head) head.innerHTML = h;
      if (body) body.innerHTML = b;
      var hh = parsePrev(out.historyCsv, 0), nh = hh ? hh.count : 0;
      setTxt("itbPrevInfo", "Menampilkan " + p.body.length + " dari " + p.count + " baris laporan utama (12 kolom). History: " + nh + " PLU (41 kolom) — unduh CSV untuk isi penuh.");
    }
  }
})();
</script>
<script id="npbMenuNav">
/* ==================== NPB NYELL v1.7 — MENU UTAMA SATU-SATUNYA PINTU FITUR ====================
   Layar utama = panel FOLDER DATA + menu fitur (satu-satunya daftar fitur).
   Folder dipilih SEKALI di layar utama (tepat di bawah judul) dan dipakai
   bersama oleh SEMUA fitur. Klik kartu fitur = masuk layar proses
   (navbar kembali + section fitur). Bar tab / daftar fitur TIDAK
   ditampilkan lagi di layar proses — pindah fitur selalu lewat tombol
   "MENU UTAMA" lalu pilih kartu fitur lain.
   ======================================================================== */
(function () {
  "use strict";
  if (window.__NPB_MENU__) return;
  window.__NPB_MENU__ = true;
  var TABS = ["sumber", "salin", "schedule", "pbro", "monitoring", "cline00", "pfrac", "pkdsb", "pminor", "dpddup", "kkso", "expdate", "itb"]; /* v1.43: + sumber; v1.95: + itb — PERBAIKAN BUG BERANDA: layar ITEM TIDAK BERGERAK dulu tertinggal tampil di MENU UTAMA setelah menekan tombol kembali */
  var NAMA = { sumber: "SUMBER DATA", salin: "SALIN FILE", schedule: "JADWAL", pbro: "PBRO", monitoring: "MONITORING", cline00: "LINE00",
               pfrac: "FRAC", pkdsb: "KDSB", pminor: "MINOR", dpddup: "ID DPD DOUBLE", kkso: "KKSO", expdate: "EXPDATE", itb: "ITEM TIDAK BERGERAK" };
  function $(id) { return document.getElementById(id); }
  function npbFolderLabel() {
    try { if (typeof dataFolderHandle !== "undefined" && dataFolderHandle && dataFolderHandle.name) return dataFolderHandle.name + (dataFolderHandle.fallback ? " (BACA SAJA)" : ""); } catch (e) {}
    return "BELUM DIPILIH";
  }
  function chromeShow() {
    var nb = $("npbNavBar"); if (nb) nb.classList.remove("hidden");
    var tb = document.querySelector(".tabs"); if (tb) tb.classList.add("hidden"); /* v1.7: menu fitur hanya di MENU UTAMA */
    var mn = $("npbMenu"); if (mn) mn.classList.add("hidden");
  }
  function chromeHide() {
    var nb = $("npbNavBar"); if (nb) nb.classList.add("hidden");
    var tb = document.querySelector(".tabs"); if (tb) tb.classList.add("hidden");
    var mn = $("npbMenu"); if (mn) mn.classList.remove("hidden");
    TABS.forEach(function (t) { var m = $(t + "Module"); if (m) m.classList.add("hidden"); });
    /* v1.95: PENGAMAN BUG BERANDA — sapu SEMUA section fitur (id berakhiran "Module")
       agar TIDAK ADA layar fitur yang tertinggal tampil di MENU UTAMA saat kembali,
       termasuk fitur baru yang belum tercantum di daftar TABS. */
    try {
      var sm = document.querySelectorAll('section[id$="Module"]');
      for (var i = 0; i < sm.length; i++) sm[i].classList.add("hidden");
    } catch (e) {}
    try { window.scrollTo(0, 0); } catch (e) {}
  }
  window.npbOpen = function (tab) {
    chromeShow();
    try { if (typeof switchTab === "function") switchTab(tab); } catch (e) {}
    var cr = $("npbCrumb"); if (cr) cr.textContent = "FITUR: " + (NAMA[tab] || String(tab).toUpperCase()) + "   \u00B7   \uD83D\uDCC1 FOLDER DATA: " + npbFolderLabel();
    try { window.scrollTo(0, 0); } catch (e) {}
  };
  window.npbShowMenu = function () { chromeHide(); };
  function boot() { chromeHide(); }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot);
  else boot();
})();
/* ================== AKHIR LAYAR MENU UTAMA ================== */
</script>
<script id="npbSumberModule">
/* ==================== NPB NYELL v1.48 — FITUR SUMBER DATA (8 SLOT FILE PERMANEN + DATA SERVER) ====================
   TAMBAHAN v1.48 sesuai permintaan: CARI OTOMATIS — program MENCARI OTOMATIS file2 tersebut DI FOLDER YANG BERBEDA:
      - Tombol CARI OTOMATIS (satu klik): SEMUA folder & subfolder di server aktif diperiksa berurutan —
        bukan hanya folder yang dipilih; kedalaman sampai 8 TINGKAT (v1.45-v1.47 hanya 3), semua folder
        berbeda diperiksa (ada pengaman berhenti bila > 40000 entri agar folder raksasa tidak menggantung).
      - File terbaik tiap jenis dipilih & DISALIN LANGSUNG ke slot SUMBER tanpa centang manual:
        HRGBELI = file terbaru, MASTER DC = file terbaru, TRNH = file sesuai tanggal (kotak TRNH SESUAI
        TANGGAL; kosong = HARI INI; tanggal otomatis diisi ke kotak). v1.48: tanggal TRNH juga dicocokkan
        ke NAMA FOLDER di jalur (mis. ...\TRNH\20261115\...), tidak hanya nama file / tanggal file.
      - Jenis yang tidak ada di server aktif OTOMATIS dicari di server LAIN yang tersambung (folder berbeda /
        server berbeda). Laporan menyebut folder & server asal tiap file yang disalin (laporan multi-baris).
      - Pemindaian lama (SALIN DARI SERVER) ikut mendalam sampai 8 tingkat; salinan file dari SUBFOLDER
        diperbaiki: baca ulang lewat JALUR LENGKAP (dulu hanya file di folder utama yang bisa dibaca ulang).
   PERBAIKAN v1.47: "0 file terbaca" dari pemilih folder — kini ada JALAN PASTI:
      bila pemilih folder (asli maupun mode kompatibel <input webkitdirectory>) menghasilkan 0 file
      (umum di folder jaringan \\server\share atau di ponsel), klik tombolnya SEKALI LAGI dan jendela
      PILIH FILE BIASA (<input type="file" multiple>) terbuka otomatis — jendela file OS bisa masuk
      \\server\share; file yang dipilih dibungkus jadi handle folder virtual (buildServerFileHandle),
      HRGBELI / TRNH / MASTER DC dikenali otomatis. Tombol PILIH FILE SERVER tersedia selalu.
   PERBAIKAN v1.46: dialog pilih folder server — "Tidak ada folder dipilih" tidak muncul lagi tanpa sebab:
      mode kompatibel dibuka SINKRON pada klik pengguna (tidak sesudah await), event batal dipisah
      dari "0 file terbaca", keterangan menjelaskan penyebab + cara mengulang, keadaan menunggu folder
      dipertahankan agar klik ulang langsung jalan.
   TAMBAHAN v1.45 sesuai permintaan: DATA SERVER — salin file dari server (digabung jadi satu di layar SUMBER DATA):
      1 HRGBELI   2 TRNH (SESUAI TANGGAL)   3 MASTER DC
   - Daftarkan folder data di server per NAMA SERVER (folder jaringan \\server\share boleh) — handle folder
     disimpan permanen di penyimpanan aplikasi, sama seperti folder data.
   - SALIN DARI SERVER: folder server dipindai (semua folder & subfolder berbeda, sampai 8 tingkat — v1.48),
     file HRGBELI*, TRNH* & MASTERDC*
     (.csv/.dbf/.txt) ditampilkan + ukuran + tanggal file. TRNH bisa difilter SESUAI TANGGAL: dicocokkan
     ke angka tanggal di nama file (YYYYMMDD, DDMMYYYY, YYYY-MM-DD, DD-MM-YYYY, DDMMYY, YYMMDD) atau ke
     tanggal file bila nama tidak memuat tanggal.
   - SALIN KE SUMBER: file tercentang masuk slot SUMBER (HRGBELI / TRNH / MASTER DC) lewat saveSlot —
     PERMANEN + backup otomatis BACKUP\<nama file>\<tanggal>\ + SUMBER\<slot>\<tanggal>\.
   - SALIN KE FOLDER PILIHAN: file tercentang disalin apa adanya ke folder komputer yang dipilih saat itu.
   - Mode kompatibel (browser/exe tanpa pemilih folder langsung): folder server dipilih lewat
     <input webkitdirectory> (baca saja) — SALIN KE SUMBER tetap jalan; SALIN KE FOLDER PILIHAN tidak.
   REVISI v1.44 sesuai permintaan: SLOT HANYA FILE — slot SUMBER tetap 8 file:
       1 MINOR   2 LPP   3 HRGBELI   4 MSTXHG   5 DISP   6 MASTER DC   7 STOR   8 TRNH
   - SETIAP slot PERMANEN: file tetap terpasang (tersimpan di penyimpanan aplikasi) sampai Anda
     meng-upload penggantinya ke slot yang sama. Tutup/buka aplikasi tidak menghapus slot.
   - Semua fitur mengambil data dari slot ini (tombol AMBIL DARI SUMBER / otomatis saat fitur dibuka):
       MINOR     -> LINE00 (Minor.csv), FRAC (fallback deskripsi)
       LPP       -> LINE00 (Lpp.csv), KKSO (LPP.csv)
       HRGBELI   -> LINE00 (hrgbeli.csv)
       MSTXHG    -> KKSO (MSTXHG{bln}*.CSV, boleh beberapa file)
       DISP      -> KKSO (DISP.csv)
       MASTER DC -> KKSO (MASTERDC .DBF/.CSV)
       STOR      -> KKSO (STOR .DBF/.CSV)
       TRNH      -> slot cadangan: disimpan permanen & dibackup, siap dipakai fitur berikutnya
   - SETIAP upload dibackup ke folder data (bila folder data aktif & bisa ditulis):
       BACKUP\<nama file>\<tanggal upload>\<file>   <- dipisah per NAMA FILE, lalu per TANGGAL
       SUMBER\<slot>\<tanggal upload>\<file>        <- salinan slot aktif
       BACKUP\riwayat_backup.csv                    <- riwayat lengkap semua backup
       SUMBER\manifest.json                         <- daftar slot (untuk PULIHKAN DARI FOLDER)
   - Bila nama file sama sudah ada di folder tanggal yang sama, file backup diberi
     awalan jam (HHMMSS_) supaya tidak saling menimpa.
   - PERMANEN ganda: isi file (maks 64 MB/file) juga disalin ke penyimpanan aplikasi — bila
     referensi file rusak (file asli pindah/terhapus), slot otomatis diperbaiki dari salinan itu.
   - Slot lama v1.43 (per fitur) dimigrasi otomatis ke slot file baru saat aplikasi dibuka.
   ==================================================================================================== */
(function () {
  "use strict";
  if (window.__NPB_SUMBER__) return;
  window.__NPB_SUMBER__ = true;
  var $ = function (id) { return document.getElementById(id); };

  /* ---------- definisi slot file (REVISI v1.44: SLOT HANYA FILE; v1.90: 9 slot — TRNH1 + TRNH2) ---------- */
  var SLOTS = [
    { key: "minor",   no: 1, label: "MINOR",     folder: "MINOR",    hint: "Minor.csv",                         accept: ".csv",      use: ["LINE00", "FRAC"],          targets: [{ tab: "cline00", input: "cp00MinorInput" }, { tab: "pfrac", input: "cpFrMinorInput" }] },
    { key: "lpp",     no: 2, label: "LPP",       folder: "LPP",      hint: "Lpp.csv",                           accept: ".csv",      use: ["LINE00", "KKSO", "EXPDATE"], targets: [{ tab: "cline00", input: "cp00LppInput" }, { tab: "kkso", input: "kksoLppInput" }, { tab: "expdate", input: "expLppInput" }] },
    { key: "hrgbeli", no: 3, label: "HRGBELI",   folder: "HRGBELI",  hint: "hrgbeli.csv",                       accept: ".csv",      use: ["LINE00"],                 targets: [{ tab: "cline00", input: "cp00HrgbeliInput" }] },
    { key: "mstxhg",  no: 4, label: "MSTXHG",    folder: "MSTXHG",   hint: "MSTXHG*.CSV (boleh >1 file)", accept: ".csv", multi: true, use: ["KKSO"],     targets: [{ tab: "kkso", input: "kksoMstxInput" }] },
    { key: "disp",    no: 5, label: "DISP",      folder: "DISP",     hint: "DISP.csv",                         accept: ".csv",      use: ["KKSO", "EXPDATE"],         targets: [{ tab: "kkso", input: "kksoDispInput" }, { tab: "expdate", input: "expDispInput" }] },
    { key: "mdc",     no: 6, label: "MASTER DC", folder: "MASTERDC", hint: "MASTERDC (.DBF/.CSV)",              accept: ".dbf,.csv", use: ["KKSO", "EXPDATE", "ITEM TIDAK BERGERAK"], targets: [{ tab: "kkso", input: "kksoMdcInput" }, { tab: "expdate", input: "expMdcInput" }, { tab: "itb", input: "itbMdcInput" }] },
    { key: "stor",    no: 7, label: "STOR",      folder: "STOR",     hint: "STOR .DBF/.CSV",                   accept: ".dbf,.csv", use: ["KKSO", "EXPDATE"], targets: [{ tab: "kkso", input: "kksoStorInput" }, { tab: "expdate", input: "expStoInput" }] },
    { key: "trnh",    no: 8, label: "TRNH1",     folder: "TRNH1",    hint: "trnh1.csv (harian)",                accept: ".dbf,.csv", use: ["ITEM TIDAK BERGERAK"], targets: [{ tab: "itb", input: "itbTrnh1Input" }], alt: "TRNH" },
    /* v1.90: slot TRNH2 — pasangan TRNH1 untuk fitur ITEM TIDAK BERGERAK.
       v1.93: TRNH2 = TRNH BULANAN — manual:true berarti TIDAK PERNAH
       diambil otomatis dari folder sumber (autoMatch) dan TIDAK diisi
       tombol AMBIL DARI SUMBER; file masuk slot hanya lewat UPLOAD
       MANUAL pengguna di layar ITEM TIDAK BERGERAK (tersimpan permanen
       + backup, dipulihkan otomatis saat layar itu dibuka kembali). */
    { key: "trnh2",   no: 9, label: "TRNH2",     folder: "TRNH2",    hint: "trnh2.csv (bulanan — upload manual)", accept: ".dbf,.csv", use: ["ITEM TIDAK BERGERAK"], targets: [{ tab: "itb", input: "itbTrnh2Input" }], manual: true }
  ];
  var BY_KEY = {}; SLOTS.forEach(function (s) { BY_KEY[s.key] = s; });
  var FEAT_TITLE = { cline00: "LINE00", pfrac: "FRAC", kkso: "KKSO", expdate: "EXPDATE", itb: "ITEM TIDAK BERGERAK" };
  var HINT = { cline00: "sumberHintCline00", pfrac: "sumberHintPfrac", kkso: "sumberHintKkso", expdate: "sumberHintExp", itb: "sumberHintItb" };

  /* ---------- migrasi slot lama v1.43 -> slot file baru ---------- */
  var OLD_KEYS = ["sPlan", "sJadwal", "sPbro", "sCanvas", "sPemband", "sPlano", "s00Minor", "s00Lpp", "s00Hrg", "s00Plu", "s00Ket", "sFrMinor", "sKkMstx", "sKkLpp", "sKkDisp", "sKkMdc", "sKkMin", "sKkVir", "sKkStor", "sKkItm"];
  var MIGRATE = { minor: ["s00Minor", "sFrMinor", "sKkMin"], lpp: ["s00Lpp", "sKkLpp"], hrgbeli: ["s00Hrg"], mstxhg: ["sKkMstx"], disp: ["sKkDisp"], mdc: ["sKkMdc"], stor: ["sKkStor"], trnh: [] };

  var mem = {};        /* slotKey -> rec */
  var picking = null;  /* slotKey yang sedang memakai dialog pilih file */
  var BYTE_LIMIT = 64 * 1024 * 1024; /* salinan cadangan isi file di penyimpanan aplikasi, maks 64 MB per file */

  /* ---------- util ---------- */
  function escS(v) { return String(v == null ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function pad2(n) { return String(n).padStart(2, "0"); }
  function dateFolder() { var d = new Date(); return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()); }
  function timeTag() { var d = new Date(); return pad2(d.getHours()) + pad2(d.getMinutes()) + pad2(d.getSeconds()); }
  function fmtSize(n) { if (n === null || n === undefined) return "-"; if (n < 1024) return n + " B"; if (n < 1048576) return (n / 1024).toFixed(1) + " KB"; return (n / 1048576).toFixed(2) + " MB"; }
  function fmtWaktu(iso) { try { var s = new Date(iso).toLocaleString("id-ID"); return s; } catch (e) { return String(iso || "-"); } }
  function safeName(n) { return String(n || "file").replace(/[\\/:*?"<>|]/g, "_").trim() || "file"; }
  function folderRoot() { try { return (typeof dataFolderHandle !== "undefined") ? dataFolderHandle : null; } catch (e) { return null; } }

  /* ---------- IndexedDB ---------- */
  async function sget(key) { try { return await dbGet("sumber", key); } catch (e) { return null; } }
  async function sput(key, val) { try { await dbPut("sumber", key, val); } catch (e) {} }
  async function sdel(key) { try { await dbDelete("sumber", key); } catch (e) {} }
  var slogSeq = 0;
  async function slogAdd(entry) {
    try {
      var d = await openDB();
      if (!d || !d.objectStoreNames.contains("sumberlog")) return;
      /* store sumberlog tanpa key generator -> beri kunci eksplisit (waktu + urut) */
      await new Promise(function (res, rej) { var tx = d.transaction("sumberlog", "readwrite"); tx.objectStore("sumberlog").put(entry, Date.now() + "-" + (++slogSeq)); tx.oncomplete = function () { res(); }; tx.onerror = function () { rej(tx.error); }; });
    } catch (e) {}
  }
  async function slogAll() {
    try {
      var d = await openDB();
      if (!d || !d.objectStoreNames.contains("sumberlog")) return [];
      return await new Promise(function (res) {
        var out = [], tx = d.transaction("sumberlog", "readonly"), rq = tx.objectStore("sumberlog").openCursor(null, "prev");
        rq.onsuccess = function () { var c = rq.result; if (c) { out.push(c.value); if (out.length < 300) c.continue(); else res(out); } else res(out); };
        rq.onerror = function () { res(out); };
      });
    } catch (e) { return []; }
  }

  /* ---------- perbaikan permanen: cek file tersimpan, bila rusak rebuild dari salinan bytes ---------- */
  async function repairRec(rec) {
    if (!rec || !rec.files || !rec.files.length) return rec;
    var changed = false;
    for (var i = 0; i < rec.files.length; i++) {
      var f = rec.files[i], ok = true;
      try {
        if (!f || typeof f.slice !== "function") ok = false;
        else await f.slice(0, 1).arrayBuffer(); /* baca 1 byte: bukti file masih terbaca */
      } catch (e) { ok = false; }
      if (!ok) {
        var b = rec.bytes && rec.bytes[i];
        if (b) {
          try {
            rec.files[i] = new File([b], (f && f.name) || ("file" + (i + 1)), { lastModified: (f && f.lastModified) || Date.now() });
            changed = true; rec.repaired = true; rec.broken = false;
          } catch (e2) { rec.broken = true; }
        } else rec.broken = true;
      }
    }
    if (changed) await sput(rec.key, rec);
    return rec;
  }
  async function slotRec(key) {
    if (!mem[key]) {
      var r = await sget(key);
      if (r && r.files && r.files.length) { r.key = key; mem[key] = await repairRec(r); }
    }
    return mem[key] || null;
  }

  /* ---------- migrasi otomatis dari slot v1.43 ---------- */
  async function migrateOldSlots() {
    var moved = [];
    for (var k = 0; k < SLOTS.length; k++) {
      var s = SLOTS[k], olds = MIGRATE[s.key] || [];
      if (!olds.length) continue;
      var cur = await sget(s.key);
      if (cur && cur.files && cur.files.length) continue; /* slot baru sudah terisi — jangan timpa */
      var best = null;
      for (var i = 0; i < olds.length; i++) {
        var r = await sget(olds[i]);
        if (r && r.files && r.files.length && (!best || String(r.uploaded || "") > String(best.uploaded || ""))) best = r;
      }
      if (best) {
        best.key = s.key; best.feature = "sumber"; best.feat = "SUMBER"; best.folder = s.folder; best.label = s.label; best.multi = !!s.multi; best.migrasi = true;
        delete best.pulihkan;
        await sput(s.key, best);
        moved.push(s.label);
      }
    }
    for (var j = 0; j < OLD_KEYS.length; j++) await sdel(OLD_KEYS[j]);
    if (moved.length) {
      await slogAdd({ waktu: new Date().toISOString(), fitur: "SUMBER", slot: "MIGRASI v1.44", nama: moved.length + " slot lama dipindah ke slot file baru: " + moved.join(", "), jumlah: moved.length, ukuran: null, backup: "migrasi otomatis v1.43 -> v1.44" });
    }
    return moved.length;
  }

  /* ---------- tulis ke folder data (SUMBER + BACKUP + riwayat + manifest) ---------- */
  async function ensureWrite() {
    var root = folderRoot();
    if (!root || root.fallback) return null;
    try { if (typeof fixedFolderBad !== "undefined" && fixedFolderBad) return null; } catch (eF) {}
    var ok = false;
    try { ok = await ensureFolderPermission(true); } catch (e) { ok = false; }
    return ok ? root : null;
  }
  async function dirAt(root, parts) { var d = root; for (var i = 0; i < parts.length; i++) d = await d.getDirectoryHandle(parts[i], { create: true }); return d; }
  async function uniqueName(dir, name) {
    try { await dir.getFileHandle(name, { create: false }); } catch (e) { if (e && e.name === "NotFoundError") return name; } /* v1.66: HANYA "belum ada" -> nama asli; gagal cek lain dianggap ada */
    var dot = name.lastIndexOf("."), base = dot > 0 ? name.slice(0, dot) : name, ext = dot > 0 ? name.slice(dot) : "";
    return base + "_" + timeTag() + ext; /* sudah ada -> awali jam supaya tidak menimpa */
  }
  async function writeFileAt(dir, name, blob) {
    var fh = await dir.getFileHandle(name, { create: true });
    var w = await fh.createWritable();
    await w.write(blob);
    await w.close();
    return name;
  }
  /* v1.66: null HANYA bila file belum ada; kegagalan baca lain (terkunci/jaringan) dilempar supaya tidak menimpa data lama */
  async function readTextIfExists(dir, name) {
    var fh;
    try { fh = await dir.getFileHandle(name, { create: false }); }
    catch (e) { if (e && e.name === "NotFoundError") return null; throw e; }
    return await (await fh.getFile()).text();
  }
  function errMsg(e) { return (e && (e.message || e.name)) || String(e); }
  async function backupToFolder(rec) {
    var root = await ensureWrite();
    if (!root) return { ok: false, note: "browser" };
    var hasil = { ok: true, sumberPath: "", backupPaths: [], err: null, warn: [] };
    try {
      var tgl = dateFolder();
      /* (1) salinan slot aktif: SUMBER\<slot>\<tanggal>\<file> */
      var fdir = await dirAt(root, ["SUMBER", rec.folder, tgl]);
      for (var i = 0; i < rec.files.length; i++) {
        var nm = await uniqueName(fdir, rec.files[i].name);
        await writeFileAt(fdir, nm, rec.files[i]);
      }
      hasil.sumberPath = "SUMBER\\" + rec.folder + "\\" + tgl;
      /* (2) BACKUP sesuai permintaan: dipisah per NAMA FILE, di dalamnya per TANGGAL */
      for (var j = 0; j < rec.files.length; j++) {
        var f = rec.files[j];
        var bdir = await dirAt(root, ["BACKUP", safeName(f.name), tgl]);
        var bnm = await uniqueName(bdir, f.name);
        await writeFileAt(bdir, bnm, f);
        hasil.backupPaths.push("BACKUP\\" + safeName(f.name) + "\\" + tgl + "\\" + bnm);
      }
      /* (3) riwayat backup csv (baca -> tambah -> tulis); v1.66: gagal baca = jangan tulis, riwayat lama tidak boleh tertimpa */
      try {
        var logDir = await dirAt(root, ["BACKUP"]);
        var txt = await readTextIfExists(logDir, "riwayat_backup.csv");
        if (txt === null) txt = "waktu;fitur;slot;nama file;tanggal;ukuran (byte);lokasi backup\r\n";
        else if (txt && !/\n$/.test(txt)) txt += "\r\n";
        var baris = [];
        for (var k = 0; k < rec.files.length; k++) {
          baris.push([new Date().toISOString(), "SUMBER", rec.label, rec.files[k].name, tgl, rec.files[k].size, "BACKUP\\" + safeName(rec.files[k].name) + "\\" + tgl].join(";"));
        }
        await writeFileAt(logDir, "riwayat_backup.csv", txt + baris.join("\r\n") + "\r\n");
      } catch (eC) { hasil.warn.push("riwayat_backup.csv belum diperbarui (" + errMsg(eC) + ")"); }
      /* (4) manifest slot (untuk PULIHKAN DARI FOLDER); v1.66: manifest rusak disimpan dulu sebagai salinan, gagal baca = jangan tulis */
      try {
        var mdir = await dirAt(root, ["SUMBER"]);
        var man = { v: 2, updated: new Date().toISOString(), slots: {} };
        var mt = await readTextIfExists(mdir, "manifest.json");
        if (mt !== null) {
          try {
            man = JSON.parse(mt);
            if (!man || typeof man !== "object" || !man.slots || typeof man.slots !== "object") throw new Error("isi tidak dikenal");
          } catch (eP) {
            var bad = "manifest_rusak_" + dateFolder() + "_" + timeTag() + ".json";
            await writeFileAt(mdir, bad, mt);
            man = { v: 2, updated: "", slots: {} };
            hasil.warn.push("manifest.json rusak, salinannya disimpan: SUMBER\\" + bad);
          }
        }
        man.updated = new Date().toISOString();
        man.slots[rec.key] = { slot: rec.label, folder: rec.folder, name: rec.name, count: rec.count, date: tgl, uploaded: rec.uploaded, multi: !!rec.multi };
        await writeFileAt(mdir, "manifest.json", JSON.stringify(man));
      } catch (eM2) { hasil.warn.push("manifest.json belum diperbarui (" + errMsg(eM2) + ")"); }
    } catch (e) { hasil.ok = false; hasil.note = "err"; hasil.err = (e && (e.message || e)) || String(e); }
    return hasil;
  }

  /* ---------- simpan slot + backup (upload baru = GANTI isi slot) ---------- */
  function sameFiles(a, b) {
    if (!a || !b || a.length !== b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (!b[i] || b[i].name !== a[i].name || b[i].size !== a[i].size || (b[i].lastModified || 0) !== (a[i].lastModified || 0)) return false;
    }
    return true;
  }
  async function saveSlot(slotKey, files, opts) {
    opts = opts || {};
    var s = BY_KEY[slotKey];
    var fl = Array.prototype.slice.call(files || []).filter(Boolean);
    if (!s || !fl.length) return;
    await slotRec(slotKey); /* muat lama bila ada, untuk cek duplikat & pesan ganti */
    var baru = fl.map(function (f) { return { name: f.name, size: f.size, lastModified: f.lastModified || 0 }; });
    var lama = (mem[slotKey] && mem[slotKey].files || []).map(function (f) { return { name: f.name, size: f.size, lastModified: f.lastModified || 0 }; });
    if (sameFiles(baru, lama)) {
      var st0 = $("sumberStatus");
      if (st0 && !opts.silent) st0.textContent = "File yang sama persis sudah terpasang di slot [" + s.label + "] — tidak di-backup ulang. Slot tetap PERMANEN.";
      return { same: true };
    }
    /* salinan cadangan isi file (permanen ganda, maks BYTE_LIMIT per file) */
    var bytes = [];
    for (var i = 0; i < fl.length; i++) {
      var b = null;
      try { if ((fl[i].size || 0) > 0 && fl[i].size <= BYTE_LIMIT) b = await fl[i].arrayBuffer(); } catch (eB) { b = null; }
      bytes.push(b);
    }
    var rec = { key: slotKey, feature: "sumber", feat: "SUMBER", folder: s.folder, label: s.label, multi: !!s.multi,
                name: fl[0].name, size: fl.reduce(function (a, f) { return a + (f.size || 0); }, 0), count: fl.length,
                uploaded: new Date().toISOString(), files: fl, bytes: bytes };
    if (opts.source) rec.source = opts.source; /* v1.45: catatan asal file (mis. "server DC G034") */
    mem[slotKey] = rec;
    await sput(slotKey, rec);
    /* v1.58: upload terbaru = satu-satunya sumber; langsung dipakai semua fitur (tidak menunggu fitur dibuka ulang / tombol PAKAI) */
    try { await injectSlot(s, opts.srcInput); } catch (eInj) {}
    var res = await backupToFolder(rec);
    await slogAdd({ waktu: rec.uploaded, fitur: "SUMBER", slot: s.label, nama: rec.name, jumlah: rec.count, ukuran: rec.size,
                    backup: (res.ok ? ("OK folder: " + (res.backupPaths[0] || "") + (res.backupPaths.length > 1 ? " (+" + (res.backupPaths.length - 1) + " file)" : "") + (res.warn && res.warn.length ? " · PERINGATAN: " + res.warn.join("; ") : "")) : "penyimpanan aplikasi (menunggu FOLDER DATA aktif)") + (opts.source ? " · dari " + opts.source : "") });
    sumberRender();
    var st = $("sumberStatus");
    if (st && !opts.silent) {
      var ganti = lama.length ? (" — menggantikan " + (lama.length > 1 ? lama.length + " file lama" : "'" + lama[0].name + "'")) : "";
      if (res.ok) st.textContent = "✓ [" + s.label + "] " + (rec.count > 1 ? rec.count + " file (" + rec.name + " +" + (rec.count - 1) + " lagi)" : rec.name) + " masuk SUMBER" + ganti + (rec.source ? " (dari " + rec.source + ")" : "") + " — PERMANEN sampai Anda upload lagi. Backup: " + res.backupPaths.join("  ·  ") + (res.warn && res.warn.length ? "  ⚠ " + res.warn.join("; ") : "");
      else st.textContent = "✓ [" + s.label + "] " + (rec.count > 1 ? rec.count + " file" : rec.name) + " masuk SUMBER" + ganti + (rec.source ? " (dari " + rec.source + ")" : "") + " — PERMANEN di penyimpanan aplikasi. Backup folder menunggu FOLDER DATA aktif." + (res.err ? " (" + res.err + ")" : "");
    }
    return { rec: rec, res: res }; /* v1.71: dipakai pengambilan otomatis */
  }

  /* ---------- kirim file SUMBER ke input fitur ---------- */
  function setFiles(inp, files) {
    try {
      var dt = new DataTransfer();
      for (var i = 0; i < files.length; i++) dt.items.add(files[i]);
      inp.files = dt.files;
      return true;
    } catch (e) { return false; }
  }
  async function injectTo(inp, rec) {
    if (!inp || !rec || !rec.files || !rec.files.length) return 0;
    inp.__npbSumberSkip = true; /* jangan backup ulang saat injeksi */
    var ok = setFiles(inp, rec.files);
    if (!ok) { inp.__npbSumberSkip = false; return 0; }
    try { inp.dispatchEvent(new Event("change", { bubbles: true })); } catch (eD) {}
    return rec.files.length;
  }
  async function injectSlot(s, exceptInp) {
    var rec = await slotRec(s.key);
    if (!rec || rec.broken || !rec.files || !rec.files.length) return 0;
    var n = 0;
    for (var t = 0; t < (s.targets || []).length; t++) {
      var el = $(s.targets[t].input);
      if (el && el === exceptInp) continue; /* input asal upload sudah memegang file ini */
      if (await injectTo(el, rec)) n++;
    }
    return n;
  }
  async function injectFeature(tab, opts) {
    opts = opts || {};
    var n = 0, ada = 0, namaAda = [], filled = [];
    for (var i = 0; i < SLOTS.length; i++) {
      var s = SLOTS[i];
      /* v1.93: slot MANUAL (TRNH BULANAN/TRNH2) tidak pernah diisi lewat
         tombol AMBIL DARI SUMBER — permintaan pemilik: "trnh yang bulanan
         tidak mengambil file dari sumber". autoFill (layar dibuka, input
         kosong) tetap memulihkan file upload manual pengguna dari slot. */
      if (opts.manual && s.manual) continue;
      for (var t = 0; t < (s.targets || []).length; t++) {
        var tg = s.targets[t];
        if (tg.tab !== tab) continue;
        var rec = await slotRec(s.key);
        if (!rec || rec.broken || !rec.files || !rec.files.length) continue;
        ada++;
        if (namaAda.indexOf(s.label) < 0) namaAda.push(s.label);
        var inp = $(tg.input);
        if (inp && inp.__npbPend) { try { await inp.__npbPend; } catch (eP) {} continue; } /* upload manual masih disimpan ke slot -> input sudah memegang file terbaru */
        if (inp && inp.files && inp.files.length && !opts.force && sameFiles(inp.files, rec.files)) continue; /* v1.58: sudah memegang file slot; beda = diganti file slot */
        if (await injectTo(inp, rec)) { n++; if (filled.indexOf(s.label) < 0) filled.push(s.label); }
      }
    }
    if (opts.manual) {
      var msg = n ? ("✓ " + n + " input " + (FEAT_TITLE[tab] || tab) + " diisi dari SUMBER: " + filled.join(", ")) : ("Belum ada file SUMBER untuk " + (FEAT_TITLE[tab] || tab) + " — upload dulu di layar SUMBER DATA (slot permanen).");
      var st = $("sumberStatus"); if (st) st.textContent = msg;
      var hint = HINT[tab] && $(HINT[tab]); if (hint) hint.textContent = msg;
    }
    return { n: n, ada: ada, nama: namaAda };
  }
  window.sumberInjectFeature = function (tab) { return injectFeature(tab, { force: true, manual: true }); };

  /* ---------- auto-isi saat fitur dibuka (input kosong diisi dari SUMBER; pilihan manual tidak ditimpa) ---------- */
  function autoFill(tab) {
    if (!FEAT_TITLE[tab]) return;
    injectFeature(tab, { force: false }).catch(function () {});
  }

  /* ---------- pulihkan slot dari folder data ---------- */
  async function readSumberFolder(root, folder) {
    var out = [];
    if (root.fallback) {
      var pre = "SUMBER/" + folder + "/";
      root.byPath.forEach(function (f, p) { if (p.indexOf(pre) === 0) out.push(f); });
      return out;
    }
    var base = await root.getDirectoryHandle("SUMBER", { create: false });
    var fdir = await base.getDirectoryHandle(folder, { create: false });
    var dirs = [];
    for await (var e of fdir.values()) { if (e.kind === "directory") dirs.push(e.name); }
    if (!dirs.length) return out;
    dirs.sort();
    var ddir = await fdir.getDirectoryHandle(dirs[dirs.length - 1], { create: false }); /* folder tanggal terbaru */
    for await (var e2 of ddir.values()) {
      if (e2.kind !== "file") continue;
      try { var fh = await ddir.getFileHandle(e2.name, { create: false }); out.push(await fh.getFile()); } catch (eR) {}
    }
    return out;
  }
  window.sumberRestoreFromFolder = async function () {
    var st = $("sumberStatus");
    var root = folderRoot();
    if (!root) { if (st) st.textContent = "✗ Folder data belum dipilih — PULIHKAN DARI FOLDER butuh FOLDER DATA aktif. Pilih dulu folder data di MENU UTAMA / halaman login."; return; }
    try { await ensureFolderPermission(true); } catch (e) {}
    var n = 0, fileN = 0, nama = [];
    for (var i = 0; i < SLOTS.length; i++) {
      var s = SLOTS[i];
      try {
        var files = await readSumberFolder(root, s.folder);
        if (!files.length) continue;
        files.sort(function (a, b) { return (b.lastModified || 0) - (a.lastModified || 0); });
        if (!s.multi) files = [files[0]]; /* slot tunggal: pakai file terbaru saja */
        var bytes = [];
        for (var b = 0; b < files.length; b++) {
          var bb = null;
          try { if ((files[b].size || 0) > 0 && files[b].size <= BYTE_LIMIT) bb = await files[b].arrayBuffer(); } catch (eB) { bb = null; }
          bytes.push(bb);
        }
        var rec = { key: s.key, feature: "sumber", feat: "SUMBER", folder: s.folder, label: s.label, multi: !!s.multi,
                    name: files[0].name, size: files.reduce(function (a, f) { return a + (f.size || 0); }, 0), count: files.length,
                    uploaded: new Date().toISOString(), files: files, bytes: bytes, pulihkan: true };
        mem[s.key] = rec;
        await sput(s.key, rec);
        await slogAdd({ waktu: rec.uploaded, fitur: "SUMBER", slot: s.label, nama: rec.name, jumlah: rec.count, ukuran: rec.size, backup: "PULIHKAN DARI FOLDER" });
        n++; fileN += rec.count; nama.push(s.label);
      } catch (eS) {}
    }
    sumberRender();
    if (st) st.textContent = n ? ("✓ " + n + " slot (" + nama.join(", ") + " — " + fileN + " file) dipulihkan dari folder data.") : "Tidak ada file di folder data\\SUMBER\\.";
  };

  /* ---------- hapus slot (arsip folder tidak dihapus) ---------- */
  window.sumberHapus = async function (key) {
    var s = BY_KEY[key];
    if (!s) return;
    delete mem[key];
    await sdel(key);
    sumberRender();
    var st = $("sumberStatus");
    if (st) st.textContent = "Slot [" + s.label + "] dikosongkan — slot hanya terisi lagi bila Anda upload. Arsip di folder data (SUMBER\\ & BACKUP\\) tidak dihapus.";
  };
  window.sumberPakai = async function (key) {
    var s = BY_KEY[key];
    if (!s) return;
    var r = await injectSlot(s);
    var st = $("sumberStatus");
    if (st) st.textContent = r ? ("✓ [" + s.label + "] dikirim ke " + r + " input fitur (" + s.use.join(", ") + ") — buka fiturnya untuk melihat/proses.") : ((s.use && s.use.length) ? "✗ Gagal mengirim file ke layar fitur (browser tidak mendukung). Pilih file manual di fitur." : "Slot [" + s.label + "] belum dipakai fitur mana pun — file tetap tersimpan permanen & dibackup.");
  };

  /* ==================== v1.45: DATA SERVER — salin HRGBELI, TRNH (sesuai tanggal) & MASTER DC dari folder server ==================== */
  var SRV_TYPES = [
    { type: "hrgbeli", slot: "hrgbeli", label: "HRGBELI",   pre: "HRGBELI" },
    /* v1.90: TRNH1 (slot lama "trnh") + TRNH2 — file tanggal (TRNH20261115.DBF)
       TIDAK boleh tertangkap prefix TRNH2 (lihat srvClassify). */
    { type: "trnh1",   slot: "trnh",    label: "TRNH1",     pre: "TRNH1" },
    { type: "trnh2",   slot: "trnh2",   label: "TRNH2",     pre: "TRNH2" },
    { type: "trnh",    slot: "trnh",    label: "TRNH1",     pre: "TRNH" },
    { type: "mdc",     slot: "mdc",     label: "MASTER DC", pre: "MASTERDC" }
  ];
  var SRV_EXTS = [".csv", ".dbf", ".txt"];
  var srvIdx = [];            /* daftar server terdaftar: {id,name,folder,added,mode:"folder"|"compat"} */
  var srvH = {};              /* id -> handle folder sesi ini ("folder" = asli tersimpan; "compat" = baca saja) */
  var srvActive = "";         /* id server aktif */
  var srvScan = [];           /* hasil pemindaian terakhir: {__i,rel,name,type,size,mtime,f} */
  var srvScanDir = null;      /* handle folder yang dipindai */
  var srvScanStats = { folders: 0, visited: 0 }; /* v1.48: jumlah folder & entri yang diperiksa */
  var srvPendingName = "";    /* nama server yang menunggu folder (mode kompatibel) */
  var srvPendingEdit = "";    /* id server yang folder-nya sedang diganti (mode kompatibel) */
  var srvCompatArmed = false; /* klik berikutnya langsung memakai mode kompatibel */
  var srvFileArmed = false;   /* v1.47: klik berikutnya langsung membuka jendela PILIH FILE biasa (cadangan 0-file) */

  function srvNorm(n) { return String(n || "").toUpperCase().replace(/[\s_\-]+/g, ""); }
  function srvExt(n) { var i = String(n || "").lastIndexOf("."); return i >= 0 ? String(n).slice(i).toLowerCase() : ""; }
  function srvClassify(name) {
    var nm = String(name || "");
    var nn = srvNorm(nm);
    if (nn.indexOf("~$") === 0 || nm.indexOf(".") === 0) return null; /* file sementara/tersembunyi dilewati */
    var ex = srvExt(nm);
    if (ex && SRV_EXTS.indexOf(ex) < 0) return null;
    /* v1.90: keluarga TRNH dikenali lebih dulu supaya file bernama TANGGAL
       (TRNH20261115.DBF / TRNH261112.CSV — 8/6 digit) tetap TRNH PENUH,
       bukan tertangkap awalan "TRNH2"; TRNH1/TRNH2 = file stok terpisah. */
    if (nn.indexOf("TRNH") === 0) {
      var sisa = nn.slice(4);
      var d8 = sisa.substr(0, 8), d6 = sisa.substr(0, 6);
      if (/^\d{8}$/.test(d8) || /^\d{6}$/.test(d6)) return "trnh";
      if (sisa.charAt(0) === "1") return "trnh1";
      if (sisa.charAt(0) === "2") return "trnh2";
      return "trnh";
    }
    for (var i = 0; i < SRV_TYPES.length; i++) {
      var t = SRV_TYPES[i];
      if (t.pre === "TRNH1" || t.pre === "TRNH2" || t.pre === "TRNH") continue; /* ditangani di atas */
      if (nn.indexOf(t.pre) === 0) return t.type;
    }
    return null;
  }
  function srvDateHits(name, mtime, ymd) {
    if (!ymd) return true;
    var p = String(ymd).split("-"); if (p.length !== 3) return true;
    var y = p[0], m = p[1], d = p[2], y2 = y.slice(2);
    var cands = [y + m + d, y + "-" + m + "-" + d, d + m + y, d + "-" + m + "-" + y, d + m + y2, d + "-" + m + "-" + y2, y2 + m + d, y2 + "-" + m + "-" + d];
    var nn = String(name || "").toUpperCase();
    for (var i = 0; i < cands.length; i++) if (cands[i] && nn.indexOf(cands[i]) >= 0) return true;
    try { var dt = new Date(mtime || 0); if (dt && (dt.getFullYear() + "-" + pad2(dt.getMonth() + 1) + "-" + pad2(dt.getDate())) === ymd) return true; } catch (e) {}
    return false;
  }
  function srvActiveRec() { for (var i = 0; i < srvIdx.length; i++) if (srvIdx[i].id === srvActive) return srvIdx[i]; return null; }
  async function srvEnsurePerm(h) {
    if (!h || h.fallback) return true;
    var p = "prompt";
    try { p = await h.queryPermission({ mode: "readwrite" }); } catch (e) { p = "denied"; }
    if (p !== "granted" && p === "prompt") { try { p = await h.requestPermission({ mode: "readwrite" }); } catch (e2) { p = "denied"; } }
    return p === "granted";
  }
  /* pemilih folder untuk folder SERVER: memakai pemilih ASLI WebView2/Chromium (window.__NPB_NATIVE_PICK
     disimpan npbNative sebelum dialog host menimpanya) — BUKAN dialog host, karena dialog host hanya
     membuka folder data/folder aplikasi. Di browser biasa showDirectoryPicker memang milik asli. */
  async function srvOpenPicker() {
    if (srvCompatArmed) return null;
    var k = srvNativeKind();
    if (!k) return null;
    var opts = { id: "npb-server-folder", mode: "readwrite" };
    try { return await (k === "host" ? window.__NPB_NATIVE_PICK(opts) : window.showDirectoryPicker(opts)); }
    catch (e) { if (e && e.name === "AbortError") throw e; srvCompatArmed = true; return null; }
  }
  /* v1.48: pindai SEMUA folder berbeda di dalam folder server — kedalaman 8 tingkat (v1.45-v1.47 hanya 3) */
  var SRV_WALK_DEPTH = 8, SRV_WALK_MAX = 40000; /* pengaman: berhenti bila > 40000 entri diperiksa */
  async function srvWalk(dir, prefix, depth, out, stats) {
    if (depth > SRV_WALK_DEPTH) return;
    if (stats) stats.folders++;
    for await (var e of dir.values()) {
      if (stats) { stats.visited++; if (stats.visited > SRV_WALK_MAX) return; }
      if (e.kind === "directory") { await srvWalk(e, prefix ? prefix + "/" + e.name : e.name, depth + 1, out, stats); continue; }
      if (e.kind !== "file") continue;
      var t = srvClassify(e.name);
      if (!t) continue; /* hanya HRGBELI*, TRNH* & MASTERDC* yang ditampilkan */
      var it = { rel: prefix ? prefix + "/" + e.name : e.name, name: e.name, type: t, size: null, mtime: 0, f: null };
      try { var f = await e.getFile(); it.f = f; it.size = f.size; it.mtime = f.lastModified || 0; } catch (eR) {}
      out.push(it);
    }
  }
  /* v1.48: kumpulkan file jenis server dari handle mana pun (folder asli / folder virtual "via file") */
  async function srvCollect(h, out, stats) {
    if (h && h.fallback) {
      h.byPath.forEach(function (f, p) {
        var parts = String(p).split("/"); parts.shift(); /* buang nama folder root */
        var rel = parts.join("/"), nm = parts[parts.length - 1];
        var t = srvClassify(nm);
        if (t) out.push({ rel: rel, name: nm, type: t, size: f.size, mtime: f.lastModified || 0, f: f });
      });
      if (stats) stats.folders++;
      return out;
    }
    await srvWalk(h, "", 1, out, stats);
    return out;
  }
  async function srvScanFolder(st) {
    var s = srvActiveRec();
    if (!s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER (atau ＋ TAMBAH SERVER bila belum ada)."; return false; }
    var h = srvH[s.id];
    if (!h) { if (st) st.textContent = "Folder server \"" + s.name + "\" belum tersambung di sesi ini — klik GANTI FOLDER lalu pilih folder yang sama" + (s.mode === "compat" ? " (mode kompatibel tidak tersimpan antar sesi)" : "") + "."; return false; }
    if (!await srvEnsurePerm(h)) { if (st) st.textContent = "Izin akses folder server \"" + s.name + "\" belum diberikan — klik SALIN DARI SERVER sekali lagi (dialog izin akan muncul), atau GANTI FOLDER lalu pilih folder yang sama."; return false; }
    if (st) st.textContent = "Memindai folder server \"" + (h.name || s.name) + "\" — SEMUA folder & subfolder diperiksa (HRGBELI, TRNH, MASTER DC) ...";
    var out = [], stats = { folders: 0, visited: 0 };
    try {
      await srvCollect(h, out, stats);
    } catch (e) {
      if (st) st.textContent = "✗ Gagal memindai folder server \"" + (h.name || s.name) + "\": " + ((e && (e.message || e)) || e) + " — bila folder jaringan putus, sambungkan dulu lalu PINDAI ULANG; bila izin hilang, GANTI FOLDER lalu pilih folder yang sama.";
      return false;
    }
    out.sort(function (a, b) { return (b.mtime || 0) - (a.mtime || 0); });
    srvScan = out;
    srvScanDir = h;
    srvScanStats = stats;
    return true;
  }
  function srvScanListHtml(fresh) {
    var tb = $("sumberSrvListBody");
    if (!tb) return;
    var ymd = ""; try { ymd = ($("sumberSrvDate") || {}).value || ""; } catch (eD) {}
    var checked = {};
    if (!fresh) Array.prototype.forEach.call(tb.querySelectorAll("input.srvChk"), function (c) { if (c.checked) checked[c.getAttribute("data-i")] = true; });
    var ada = 0, html = "";
    for (var t = 0; t < SRV_TYPES.length; t++) {
      var ty = SRV_TYPES[t];
      var items = srvScan.filter(function (it) { return it.type === ty.type; });
      var beda = 0;
      if (ty.type === "trnh" && ymd) {
        /* v1.48: tanggal dicocokkan juga ke JALUR FOLDER (mis. TRNH/20261115/TRNH.DBF), tidak hanya nama file */
        beda = items.filter(function (it) { return !srvDateHits(it.rel || it.name, it.mtime, ymd); }).length;
        items = items.filter(function (it) { return srvDateHits(it.rel || it.name, it.mtime, ymd); });
      }
      var adaC = false;
      for (var a = 0; a < items.length; a++) if (checked[String(items[a].__i)]) { adaC = true; break; }
      for (var k = 0; k < items.length; k++) {
        var it2 = items[k];
        var def = !!checked[String(it2.__i)];
        if (!def && !adaC) { if (ty.type === "trnh" && ymd) def = true; else if (k === 0) def = true; }
        var tgl = "-"; try { if (it2.mtime) tgl = new Date(it2.mtime).toLocaleDateString("id-ID"); } catch (eT) {}
        html += '<tr><td><input type="checkbox" class="srvChk" data-i="' + it2.__i + '"' + (def ? " checked" : "") + ' aria-label="' + escS(ty.label + " " + it2.name) + '"></td><td>' + escS(ty.label) + '</td><td style="word-break:break-all">' + escS(it2.rel) + '</td><td>' + escS(fmtSize(it2.size)) + '</td><td>' + escS(tgl) + "</td></tr>";
        ada++;
      }
      if (beda) html += '<tr><td></td><td>TRNH</td><td colspan="3" class="cpStat dim">' + beda + " file TRNH dengan tanggal lain tidak ditampilkan — kosongkan kotak tanggal untuk melihat semuanya.</td></tr>";
    }
    tb.innerHTML = ada ? html : '<tr><td colspan="5">Tidak ada file HRGBELI / TRNH / MASTER DC di folder server' + (ymd ? " untuk tanggal " + escS(ymd) : "") + '. Klik CARI OTOMATIS (memeriksa semua subfolder), pastikan folder yang dipilih benar, atau klik PINDAI ULANG.</td></tr>';
  }
  window.sumberSrvRenderList = function () { srvScanListHtml(false); };
  window.sumberSrvScanUI = async function () {
    var sp = $("sumberSrvScanPanel"), st = $("sumberSrvStatus");
    if (sp) sp.classList.remove("hidden");
    var ok = await srvScanFolder(st);
    if (!ok) return;
    var n = {}, total = 0;
    srvScan.forEach(function (it, i) { it.__i = i; n[it.type] = (n[it.type] || 0) + 1; total++; });
    srvScanListHtml(true);
    if (st) st.textContent = total ?
      ("✓ " + total + " file ditemukan di \"" + ((srvScanDir && srvScanDir.name) || "") + "\": " +
        SRV_TYPES.map(function (t) { return t.label + " " + (n[t.type] || 0); }).join(" · ") +
        " — centang file lalu klik SALIN KE SUMBER atau SALIN KE FOLDER PILIHAN.") :
      "Tidak ada file HRGBELI / TRNH / MASTER DC di folder server ini. Pastikan folder yang dipilih adalah folder data server (berisi file-file itu), lalu PINDAI ULANG.";
  };
  /* ===== v1.48: CARI OTOMATIS — program mencari OTOMATIS file2 tersebut di FOLDER YANG BERBEDA =====
     Satu klik: SEMUA folder & subfolder di server diperiksa (sampai 8 tingkat), file terbaik tiap jenis
     dipilih & langsung disalin ke slot SUMBER (permanen + backup). Jenis yang tidak ada di server aktif
     dicari di server lain yang tersambung. Laporan menyebut folder & server asal tiap file. */
  function srvTodayYmd() { var d = new Date(); return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()); }
  function srvBestItem(items, type, ymd) {
    if (!items || !items.length) return null;
    function byNew(a, b) {
      var d = (b.mtime || 0) - (a.mtime || 0);
      if (d) return d;
      d = String(a.rel || "").split("/").length - String(b.rel || "").split("/").length; /* seri: ambil yang paling dangkal */
      if (d) return d;
      return String(a.name).localeCompare(String(b.name));
    }
    if (type === "trnh" && ymd) {
      var hits = items.filter(function (it) { return srvDateHits(it.rel || it.name, it.mtime, ymd); });
      if (hits.length) { hits = hits.slice().sort(byNew); return { it: hits[0], note: "tanggal " + ymd }; }
      var ter = items.slice().sort(byNew)[0];
      return { it: ter, note: "TRNH tanggal " + ymd + " tidak ada — dipakai TRNH terbaru" };
    }
    return { it: items.slice().sort(byNew)[0], note: "" };
  }
  /* v1.48: baca ulang file lewat JALUR LENGKAP — perbaikan: dulu getFileHandle hanya bisa file di folder utama */
  async function srvResolveItem(it) {
    if (!it) return null;
    if (it.f) return it.f;
    var dir = srvScanDir;
    if (!dir || !it.rel) return null;
    if (dir.fallback) { try { return dir.byPath.get(it.rel) || null; } catch (eM) { return null; } }
    try {
      var parts = String(it.rel).split("/"), nm = parts.pop(), d = dir;
      for (var i = 0; i < parts.length; i++) d = await d.getDirectoryHandle(parts[i], { create: false });
      var fh = await d.getFileHandle(nm, { create: false });
      var f = await fh.getFile();
      it.f = f; it.size = f.size; it.mtime = f.lastModified || 0;
      return f;
    } catch (eR) { return null; }
  }
  window.sumberSrvAuto = async function () {
    var st = $("sumberSrvStatus"), sp = $("sumberSrvScanPanel");
    if (sp) sp.classList.remove("hidden");
    var s = srvActiveRec();
    if (!s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER (atau ＋ TAMBAH SERVER bila belum ada) — CARI OTOMATIS memeriksa semua folder di dalamnya."; return; }
    /* tanggal TRNH: kotak TRNH SESUAI TANGGAL; kosong = hari ini (diisi ke kotak agar kelihatan) */
    var ymd = ""; try { ymd = ($("sumberSrvDate") || {}).value || ""; } catch (eD) {}
    if (!ymd) { ymd = srvTodayYmd(); try { $("sumberSrvDate").value = ymd; } catch (eS) {} }
    var okA = await srvScanFolder(st);
    if (!okA) return;
    srvScan.forEach(function (it, i) { it.__i = i; });
    var perType = { hrgbeli: [], trnh: [], mdc: [] };
    srvScan.forEach(function (it) { if (perType[it.type]) perType[it.type].push(it); });
    var chosen = {};
    SRV_TYPES.forEach(function (ty) {
      var r = srvBestItem(perType[ty.type], ty.type, ymd);
      chosen[ty.type] = r ? { it: r.it, note: r.note, server: s } : null;
    });
    /* jenis yang tidak ada di server aktif -> dicari OTOMATIS di server LAIN yang tersambung (folder berbeda) */
    var nLain = 0, foldersTotal = (srvScanStats && srvScanStats.folders) || 0;
    var lainHasil = {}; /* id server -> hasil pemindaian; tiap server dipindai SEKALI saja */
    var srvLain = srvIdx.filter(function (r2) { return r2.id !== s.id && srvH[r2.id]; });
    for (var iL = 0; iL < SRV_TYPES.length; iL++) {
      var ty2 = SRV_TYPES[iL];
      if (chosen[ty2.type]) continue;
      for (var j2 = 0; j2 < srvLain.length; j2++) {
        var rec2 = srvLain[j2];
        if (!lainHasil[rec2.id]) {
          var out2 = [], st2 = { folders: 0, visited: 0 };
          lainHasil[rec2.id] = { out: [] };
          nLain++;
          try {
            await srvCollect(srvH[rec2.id], out2, st2);
            out2.sort(function (a, b) { return (b.mtime || 0) - (a.mtime || 0); });
            lainHasil[rec2.id].out = out2;
            foldersTotal += st2.folders || 0;
          } catch (eC) { continue; }
        }
        var cands2 = lainHasil[rec2.id].out.filter(function (it2) { return it2.type === ty2.type; }); /* v1.48: WAJIB filter per jenis */
        var r2 = srvBestItem(cands2, ty2.type, ymd);
        if (r2) { chosen[ty2.type] = { it: r2.it, note: r2.note, server: rec2 }; break; }
      }
    }
    /* salin langsung ke slot SUMBER (permanen + backup otomatis) */
    var done = [], gagal = 0;
    for (var k = 0; k < SRV_TYPES.length; k++) {
      var ty3 = SRV_TYPES[k], ch = chosen[ty3.type];
      if (!ch || !ch.it) continue;
      var f = ch.it.f;
      if (!f && ch.server.id === s.id) f = await srvResolveItem(ch.it);
      if (!f) { gagal++; continue; }
      try { await saveSlot(ty3.slot, [f], { source: "server " + ch.server.name + " — cari otomatis" }); done.push({ ty: ty3, it: ch.it, note: ch.note, srv: ch.server }); }
      catch (eS2) { gagal++; }
    }
    srvScanListHtml(true);
    if (st) {
      if (done.length) {
        var lines = ["✓ CARI OTOMATIS SELESAI — " + done.length + " slot diisi langsung dari folder server:"];
        done.forEach(function (d, i) {
          var pot = String(d.it.rel || d.it.name || "").split("/"); pot.pop();
          var fol = pot.length ? pot.join("/") : "(folder utama)";
          lines.push((i + 1) + ". " + d.ty.label + ": " + d.it.name + " (" + fmtSize(d.it.size) + ") — folder: " + fol + " — server: " + d.srv.name + (d.note ? " — " + d.note : ""));
        });
        lines.push("Folder diperiksa otomatis: " + foldersTotal + " folder berbeda" + (nLain ? " di " + (1 + nLain) + " server" : "") + " — daftar lengkap hasil pencarian tampil di atas.");
        lines.push("Semua masuk slot PERMANEN + backup otomatis BACKUP\\<nama file>\\<tanggal>\\." + (gagal ? " (" + gagal + " file gagal dibaca.)" : ""));
        st.textContent = lines.join("\n");
      } else {
        st.textContent = "✗ Tidak ada file HRGBELI / TRNH / MASTER DC di " + foldersTotal + " folder yang diperiksa (server \"" + s.name + "\"" + (srvLain.length ? " + " + srvLain.length + " server lain tersambung" : "") + "). Klik GANTI FOLDER untuk memilih folder data yang benar, atau isi slot lewat PILIH FILE SERVER.";
      }
    }
  };
  function srvSelected() {
    var tb = $("sumberSrvListBody"), sel = {};
    SRV_TYPES.forEach(function (t) { sel[t.type] = []; });
    if (!tb) return sel;
    Array.prototype.forEach.call(tb.querySelectorAll("input.srvChk"), function (c) {
      if (!c.checked) return;
      var it = srvScan[Number(c.getAttribute("data-i"))];
      if (it && it.type && sel[it.type]) sel[it.type].push(it);
    });
    return sel;
  }
  window.sumberSrvToSlots = async function () {
    var st = $("sumberSrvStatus"), s = srvActiveRec();
    if (!s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER."; return; }
    var sel = srvSelected();
    var total = sel.hrgbeli.length + sel.trnh.length + sel.mdc.length;
    if (!total) { if (st) st.textContent = "Tidak ada file yang dicentang — centang dulu file HRGBELI / TRNH / MASTER DC yang mau disalin."; return; }
    var done = [], gagal = 0;
    for (var i = 0; i < SRV_TYPES.length; i++) {
      var ty = SRV_TYPES[i], items = sel[ty.type], files = [];
      for (var j = 0; j < items.length; j++) {
        var f = items[j].f;
        if (!f) f = await srvResolveItem(items[j]); /* v1.48: baca ulang lewat jalur lengkap (subfolder ikut) */
        if (f) files.push(f); else gagal++;
      }
      if (files.length) {
        try { await saveSlot(ty.slot, files, { source: "server " + s.name }); done.push(ty.label + " (" + files.length + " file)"); }
        catch (eS) { gagal += files.length; }
      }
    }
    sumberRender();
    if (st) st.textContent = done.length ?
      ("✓ Disalin dari server \"" + s.name + "\" ke slot SUMBER: " + done.join(", ") + " — slot PERMANEN sampai Anda upload lagi, backup otomatis BACKUP\\<nama file>\\<tanggal>\\." + (gagal ? " (" + gagal + " file gagal dibaca.)" : "")) :
      ("✗ Tidak ada file yang berhasil disalin" + (gagal ? " (" + gagal + " file gagal dibaca — klik PINDAI ULANG lalu coba lagi)" : "") + ".");
  };
  window.sumberSrvToFolder = async function () {
    var st = $("sumberSrvStatus"), s = srvActiveRec();
    if (!s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER."; return; }
    var sel = srvSelected();
    var total = sel.hrgbeli.length + sel.trnh.length + sel.mdc.length;
    if (!total) { if (st) st.textContent = "Tidak ada file yang dicentang — centang dulu file yang mau disalin ke folder."; return; }
    var dst = null;
    try { dst = await srvOpenPicker(); }
    catch (eA) {
      if (st) st.textContent = (eA && eA.name === "AbortError") ? "Penyalinan dibatalkan — folder tujuan tidak dipilih." : ("Gagal membuka dialog folder tujuan: " + ((eA && (eA.message || eA)) || eA) + ".");
      return;
    }
    if (!dst) { if (st) st.textContent = "Browser ini tidak mendukung pemilihan folder tujuan (mode kompatibel hanya mendukung SALIN KE SUMBER). Untuk menyalin ke folder: buka aplikasi dengan NPB NYELL.exe atau Chrome/Edge terbaru."; return; }
    if (dst.fallback) { if (st) st.textContent = "Folder tujuan mode kompatibel tidak bisa ditulis — gunakan SALIN KE SUMBER, atau pilih folder tujuan lewat NPB NYELL.exe / Chrome/Edge."; return; }
    if (st) st.textContent = "Menyalin " + total + " file ke folder \"" + (dst.name || "?") + "\" ...";
    try { await srvEnsurePerm(dst); } catch (eP) {}
    var n = 0, gagal = 0;
    for (var i = 0; i < SRV_TYPES.length; i++) {
      var items = sel[SRV_TYPES[i].type];
      for (var j = 0; j < items.length; j++) {
        try {
          var f = items[j].f;
          if (!f) f = await srvResolveItem(items[j]); /* v1.48: baca ulang lewat jalur lengkap (subfolder ikut) */
          if (!f) { gagal++; continue; }
          var nm = await uniqueName(dst, items[j].name);
          await writeFileAt(dst, nm, f);
          n++;
        } catch (eW) { gagal++; }
      }
    }
    if (st) st.textContent = n ?
      ("✓ " + n + " file dari server \"" + s.name + "\" disalin ke folder \"" + (dst.name || "?") + "\"" + (gagal ? " (" + gagal + " gagal)" : "") + ".") :
      ("✗ Tidak ada file yang berhasil disalin ke folder \"" + (dst.name || "?") + "\"" + (gagal ? " (" + gagal + " file gagal)" : "") + ".");
  };
  function srvToggleBtns() {
    var on = !!srvActiveRec();
    var bE = $("sumberServerEditBtn"), bD = $("sumberServerDelBtn"), bS = $("sumberServerScanBtn"), bA = $("sumberServerAutoBtn");
    if (bE) bE.disabled = !on;
    if (bD) bD.disabled = !on;
    if (bS) bS.disabled = !on;
    if (bA) bA.disabled = !on; /* v1.48: CARI OTOMATIS aktif hanya bila ada server terpilih */
  }
  window.sumberServerSelChange = async function (id) {
    srvActive = id || "";
    try { await sput("srvActive", srvActive); } catch (eS) {}
    var sp = $("sumberSrvScanPanel"); if (sp) sp.classList.add("hidden"); /* isi pemindaian milik server lain */
    srvRenderAll();
    var s = srvActiveRec(), st = $("sumberSrvStatus");
    if (s && st) st.textContent = "Server aktif: " + s.name + (s.folder ? " (folder: " + s.folder + ")" : "") + " — klik SALIN DARI SERVER untuk memindai folder server.";
  };
  window.sumberServerAdd = function () {
    var r = $("sumberServerAddRow");
    if (r) r.classList.remove("hidden");
    var n = $("sumberServerName");
    if (n) { n.value = ""; try { n.focus(); } catch (eF) {} }
    var st = $("sumberSrvStatus");
    if (st) st.textContent = "Menambah server: isi NAMA SERVER, klik PILIH FOLDER & SIMPAN, lalu pilih folder data di server pada dialog yang muncul.";
  };
  window.sumberServerCancel = function () {
    var r = $("sumberServerAddRow"); if (r) r.classList.add("hidden");
    var n = $("sumberServerName"); if (n) n.value = "";
    srvPendingName = ""; srvPendingEdit = ""; srvCompatArmed = false; srvFileArmed = false;
    var st = $("sumberSrvStatus");
    if (st) st.textContent = srvActiveRec() ? ("Server aktif: " + srvActiveRec().name + " — klik SALIN DARI SERVER untuk memindai folder server.") : "Belum ada server terdaftar. Klik ＋ TAMBAH SERVER untuk mulai.";
  };
  async function srvCommit(name, h, mode) {
    var id = "srv" + Date.now().toString(36) + Math.floor(Math.random() * 1e4).toString(36);
    var rec = { id: id, name: name, folder: (h && h.name) || "", added: new Date().toISOString(), mode: mode };
    srvIdx.push(rec);
    srvH[id] = h || null;
    if (mode === "folder" && h) { try { await sput("srvH:" + id, h); } catch (eS) {} }
    try { await sput("srvIdx", srvIdx); } catch (eS2) {}
    srvActive = id;
    try { await sput("srvActive", srvActive); } catch (eS3) {}
    var r = $("sumberServerAddRow"); if (r) r.classList.add("hidden");
    var n = $("sumberServerName"); if (n) n.value = "";
    srvRenderAll();
    var st = $("sumberSrvStatus");
    if (st) st.textContent = "✓ Server \"" + name + "\" tersimpan (folder: " + (rec.folder || "?") + (mode === "compat" ? " — mode kompatibel baca saja, sambungkan ulang lewat GANTI FOLDER setiap sesi" : "") + "). Klik SALIN DARI SERVER untuk memindai file HRGBELI, TRNH & MASTER DC.";
  }
  /* ===== v1.46 PERBAIKAN "Tidak ada folder dipilih — ulangi GANTI FOLDER / TAMBAH SERVER" =====
     Penyebab: jendela pemilih folder mode kompatibel (<input webkitdirectory>) dibuka SETELAH
     await (sesudah dialog asli gagal/di-skip) — aktivasi klik pengguna sudah habis, sehingga
     browser memblokir/mengosongkan hasilnya dan muncul "Tidak ada folder dipilih".
     Perbaikan: dukungan dialog dicek SEBELUM await; bila perlu mode kompatibel, jendelanya
     dibuka SINKRON pada klik yang sama. Batal (event cancel) dibedakan dari "0 file terbaca",
     dan keadaan "menunggu folder" dipertahankan agar klik ulang langsung jalan. */
  function srvNativeKind() {
    if (window.__NPB_NATIVE_PICK) return "host";                 /* dialog asli WebView2 (NPB_NYELL.exe) */
    if (!window.__NPB && typeof window.showDirectoryPicker === "function") return "browser"; /* Chrome/Edge */
    return "";                                                    /* tidak ada -> mode kompatibel */
  }
  function srvArmedCompat() { return srvCompatArmed || !srvNativeKind(); }
  /* buka jendela pemilih folder mode kompatibel — WAJIB dipanggil sinkron dari klik pengguna */
  function srvPickCompat(kind, name) {
    var st = $("sumberSrvStatus");
    var s = (kind === "edit") ? srvActiveRec() : null;
    srvPendingEdit = (kind === "edit") ? (s ? s.id : "") : "";
    srvPendingName = (kind === "save") ? (name || "SERVER") : "";
    if (kind === "edit" && !s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER yang foldernya mau diganti."; return; }
    var inp = $("sumberSrvDirInput");
    if (!inp) { if (st) st.textContent = "Elemen pemilih folder tidak ditemukan — muat ulang halaman (F5) lalu ulangi."; return; }
    inp.value = "";
    try { inp.click(); }
    catch (eC) { if (st) st.textContent = "Browser menolak membuka jendela pemilih folder: " + ((eC && (eC.message || eC)) || eC) + " — muat ulang halaman (F5) lalu ulangi."; return; }
    if (st) st.textContent = "MODE KOMPATIBEL: pilih folder data di server untuk \"" + (kind === "save" ? name : s.name) + "\" pada jendela yang muncul (baca saja — SALIN KE SUMBER tetap jalan). Bila jendela tidak muncul, klik tombolnya sekali lagi.";
  }
  /* ===== v1.47: JALAN PASTI — jendela PILIH FILE biasa (<input type="file" multiple>) =====
     Jendela file bawaan OS selalu bisa masuk ke folder jaringan \\server\share (pemilih folder
     browser sering tidak bisa), jadi dipakai OTOMATIS bila pemilih folder menghasilkan 0 file,
     dan lewat tombol PILIH FILE SERVER. File yang dipilih dibungkus jadi handle folder virtual. */
  function buildServerFileHandle(fileList, rootLabel) {
    var byPath = new Map(), root = (rootLabel || "SERVER") + " (via file)";
    for (var i = 0; i < fileList.length; i++) {
      var f = fileList[i], rp = f.webkitRelativePath || "";
      if (rp.indexOf("/") >= 0) byPath.set(rp, f); /* dari webkitdirectory: jalur sudah berawalan nama folder */
      else byPath.set(root + "/" + (f.name || ("file" + (i + 1))), f); /* jendela file biasa: beri awalan */
    }
    return { fallback: true, name: root, byPath: byPath, size: byPath.size };
  }
  /* buka jendela PILIH FILE biasa — WAJIB dipanggil sinkron dari klik pengguna */
  function srvPickFiles(kind, name) {
    var st = $("sumberSrvStatus");
    var s = (kind === "edit") ? srvActiveRec() : null;
    srvPendingEdit = (kind === "edit") ? (s ? s.id : "") : "";
    srvPendingName = (kind === "save") ? (name || "SERVER") : "";
    if (kind === "edit" && !s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER yang foldernya mau diganti."; return; }
    srvFileArmed = false; /* v1.47: armed dipakai sekali — setelah jendela file terbuka, alur kembali normal */
    var inp = $("sumberSrvFileInput");
    if (!inp) { if (st) st.textContent = "Elemen pemilih file tidak ditemukan — muat ulang halaman (F5) lalu ulangi."; return; }
    inp.value = "";
    try { inp.click(); }
    catch (eC) { if (st) st.textContent = "Browser menolak membuka jendela pemilih file: " + ((eC && (eC.message || eC)) || eC) + " — muat ulang halaman (F5) lalu ulangi."; return; }
    if (st) st.textContent = "PILIH FILE: masuk ke folder data di server pada jendela yang muncul (\\\\server\\share bisa dibuka di jendela ini), pilih file di dalamnya — Ctrl+A untuk memilih SEMUA file — lalu klik Buka/Open. File HRGBELI, TRNH & MASTER DC dikenali otomatis untuk \"" + (kind === "save" ? name : s.name) + "\".";
  }
  window.sumberServerFilePick = function () {
    var st = $("sumberSrvStatus");
    var name = (($("sumberServerName") || {}).value || "").trim();
    if (name) {
      var dup = srvIdx.some(function (x) { return x.name.toUpperCase() === name.toUpperCase(); });
      if (dup) { if (st) st.textContent = "Nama server \"" + name + "\" sudah dipakai — pakai nama lain, atau pilih server itu di daftar lalu klik GANTI FOLDER / PILIH FILE SERVER."; return; }
      srvPickFiles("save", name); return;
    }
    if (srvActiveRec()) { srvPickFiles("edit"); return; }
    var r = $("sumberServerAddRow"); if (r) r.classList.remove("hidden");
    var n = $("sumberServerName"); if (n) { try { n.focus(); } catch (eF) {} }
    if (st) st.textContent = "PILIH FILE SERVER: isi dulu NAMA SERVER BARU (mis. DC G034), lalu klik PILIH FILE SERVER sekali lagi — file yang dipilih di jendela file biasa menjadi folder data server itu. Untuk server yang sudah terdaftar: pilih servernya di daftar SERVER, kosongkan kotak nama, lalu klik PILIH FILE SERVER.";
  };
  /* alur dialog folder asli (WebView2/Chrome/Edge); bila tak tersedia/gagal, klik berikutnya otomatis mode kompatibel */
  async function srvNativeFlow(kind, name) {
    var st = $("sumberSrvStatus");
    var s = (kind === "edit") ? srvActiveRec() : null;
    var btn = (kind === "save") ? "PILIH FOLDER & SIMPAN" : "GANTI FOLDER";
    if (kind === "edit" && !s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER yang foldernya mau diganti."; return; }
    var label = (kind === "save") ? name : s.name;
    if (st) st.textContent = "Pilih folder data di server untuk \"" + label + "\" pada dialog yang muncul (folder jaringan \\\\server\\share boleh) ...";
    var h = null;
    try { h = await srvOpenPicker(); }
    catch (eA) {
      if (st) st.textContent = (eA && eA.name === "AbortError")
        ? ("Pemilihan folder dibatalkan" + (kind === "edit" ? " — folder lama tetap dipakai" : "") + ". Klik " + btn + " sekali lagi bila berubah pikiran.")
        : ("Gagal membuka dialog folder: " + ((eA && (eA.message || eA)) || eA) + ". Klik " + btn + " sekali lagi — bila tetap gagal, klik sekali lagi untuk MODE KOMPATIBEL (baca saja).");
      return;
    }
    if (!h) {
      srvCompatArmed = true; /* klik berikutnya otomatis memakai mode kompatibel, dibuka sinkron */
      if (st) st.textContent = "Browser ini tidak mendukung dialog folder langsung" + (kind === "edit" ? " — folder lama tetap dipakai" : "") + ". Klik SEKALI LAGI: " + btn + " — lalu pilih folder data di server pada jendela yang muncul (mode kompatibel, baca saja — SALIN KE SUMBER tetap jalan; bila hasilnya 0 file, klik lagi sekali untuk jendela PILIH FILE biasa).";
      return;
    }
    if (kind === "edit") {
      s.folder = h.name || s.folder; s.mode = "folder";
      srvH[s.id] = h;
      try { await sput("srvH:" + s.id, h); } catch (eS) {}
      try { await sput("srvIdx", srvIdx); } catch (eS2) {}
      var sp = $("sumberSrvScanPanel"); if (sp) sp.classList.add("hidden");
      srvRenderAll();
      if (st) st.textContent = "✓ Folder server \"" + s.name + "\" diperbarui: \"" + (s.folder || "?") + "\" — klik SALIN DARI SERVER untuk memindai.";
      return;
    }
    await srvCommit(name, h, "folder");
  }
  window.sumberServerSave = function () {
    var st = $("sumberSrvStatus");
    var name = (($("sumberServerName") || {}).value || "").trim();
    if (!name) { if (st) st.textContent = "Isi dulu NAMA SERVER (mis. DC G034) sebelum memilih folder."; return; }
    var dup = srvIdx.some(function (x) { return x.name.toUpperCase() === name.toUpperCase(); });
    if (dup) { if (st) st.textContent = "Nama server \"" + name + "\" sudah dipakai — pakai nama lain, atau pilih server lama di daftar SERVER."; return; }
    if (srvFileArmed) { srvPickFiles("save", name); return; } /* v1.47: klik berikutnya = jendela PILIH FILE biasa */
    if (srvArmedCompat()) { srvPickCompat("save", name); return; }
    srvNativeFlow("save", name);
  };
  window.sumberServerEdit = function () {
    var st = $("sumberSrvStatus"), s = srvActiveRec();
    if (!s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER yang foldernya mau diganti."; return; }
    if (srvFileArmed) { srvPickFiles("edit"); return; } /* v1.47: klik berikutnya = jendela PILIH FILE biasa */
    if (srvArmedCompat()) { srvPickCompat("edit"); return; }
    srvNativeFlow("edit");
  };
  window.sumberServerDel = async function () {
    var st = $("sumberSrvStatus"), s = srvActiveRec();
    if (!s) { if (st) st.textContent = "Pilih dulu server di daftar SERVER yang mau dihapus."; return; }
    if (!confirm("Hapus server \"" + s.name + "\" dari daftar DATA SERVER? (File di server dan slot SUMBER tidak ikut terhapus.)")) return;
    srvIdx = srvIdx.filter(function (x) { return x.id !== s.id; });
    delete srvH[s.id];
    try { await sdel("srvH:" + s.id); } catch (eD) {}
    srvActive = "";
    try { await sput("srvActive", srvActive); } catch (eS) {}
    try { await sput("srvIdx", srvIdx); } catch (eS2) {}
    var sp = $("sumberSrvScanPanel"); if (sp) sp.classList.add("hidden");
    srvRenderAll();
    if (st) st.textContent = "Server \"" + s.name + "\" dihapus dari daftar. Slot SUMBER & arsip di folder data tidak berubah.";
  };
  function srvRenderAll() {
    var sel = $("sumberServerSel");
    if (sel) {
      var opts = "";
      if (!srvIdx.length) opts = '<option value="" selected>— belum ada server, klik ＋ TAMBAH SERVER —</option>';
      else {
        opts = '<option value=""' + (!srvActiveRec() ? " selected" : "") + '>— pilih server —</option>';
        for (var i = 0; i < srvIdx.length; i++) {
          var s = srvIdx[i];
          var belum = s.mode !== "compat" && !srvH[s.id];
          opts += '<option value="' + escS(s.id) + '"' + (s.id === srvActive ? " selected" : "") + '>' + escS(s.name) + (s.folder ? " · " + escS(s.folder) : "") + (s.mode === "compat" ? " (baca)" : (belum ? " (sambung ulang)" : "")) + "</option>";
        }
      }
      sel.innerHTML = opts;
    }
    srvToggleBtns();
    var info = $("sumberSrvInfo");
    if (info) {
      var s = srvActiveRec();
      info.textContent = "DATA SERVER: " + (srvIdx.length ? srvIdx.length + " server terdaftar · " : "belum ada server · ") +
        (s ? ("aktif: " + s.name + (s.folder ? " (folder: " + s.folder + ")" : "") + (srvH[s.id] ? "" : " — folder belum tersambung di sesi ini, klik GANTI FOLDER")) : "pilih server lalu klik SALIN DARI SERVER");
    }
  }
  async function srvBoot() {
    try { var ix = await sget("srvIdx"); if (Array.isArray(ix)) srvIdx = ix.filter(function (x) { return x && x.id && x.name; }); } catch (eI) {}
    try { var a = await sget("srvActive"); srvActive = (a && srvIdx.some(function (x) { return x.id === a; })) ? a : ""; } catch (eA) {}
    for (var i = 0; i < srvIdx.length; i++) {
      if (srvIdx[i].mode !== "compat") { try { var hh = await sget("srvH:" + srvIdx[i].id); if (hh) srvH[srvIdx[i].id] = hh; } catch (eH) {} }
    }
    srvRenderAll();
  }
  /* mode kompatibel: folder server dipilih lewat <input webkitdirectory> (baca saja)
     v1.46: event cancel dibedakan dari "0 file terbaca"; bila 0 file terbaca, keadaan
     "menunggu folder" DIPERTAHANKAN supaya klik ulang langsung jalan tanpa isi ulang nama.
     v1.47: bila 0 file terbaca, srvFileArmed=true — klik tombol yang sama berikutnya
     membuka jendela PILIH FILE biasa (jalan pasti, bisa masuk \\server\share). */
  (function initSrvCompat() {
    var inp = $("sumberSrvDirInput");
    if (!inp) return;
    inp.addEventListener("change", function () {
      var fl = inp.files || [];
      inp.value = "";
      var st = $("sumberSrvStatus");
      if (!fl.length) {
        /* v1.47: 0 file → otomatis SIAPKAN jendela PILIH FILE biasa untuk klik berikutnya */
        srvFileArmed = true;
        var btn = srvPendingEdit ? "GANTI FOLDER" : "PILIH FOLDER & SIMPAN";
        if (st) st.textContent = "Folder tidak terbaca (0 file) — browser ini tidak bisa membaca isi folder yang tadi dipilih (sering di folder jaringan \\\\server\\share atau di ponsel). CARA BARU: klik sekali LAGI tombol " + btn + " (atau tombol PILIH FILE SERVER) — kini jendela PILIH FILE BIASA terbuka: masuk ke folder data di server, pilih file di dalamnya (Ctrl+A = pilih semua), lalu klik Buka/Open. File HRGBELI / TRNH / MASTER DC dikenali otomatis dari namanya.";
        return; /* srvPendingName / srvPendingEdit dipertahankan — klik ulang langsung jalan */
      }
      var h = (typeof buildFallbackHandle === "function") ? buildFallbackHandle(fl) : null;
      if (!h) { if (st) st.textContent = "Mode kompatibel tidak tersedia di browser ini."; return; }
      if (srvPendingEdit) {
        var s = null;
        for (var i = 0; i < srvIdx.length; i++) if (srvIdx[i].id === srvPendingEdit) s = srvIdx[i];
        srvPendingEdit = "";
        if (s) {
          s.folder = h.name || s.folder; s.mode = "compat";
          srvH[s.id] = h;
          try { sput("srvIdx", srvIdx); } catch (eS) {}
          srvRenderAll();
          if (st) st.textContent = "✓ Folder server \"" + s.name + "\" tersambung (mode kompatibel, baca saja): \"" + (s.folder || "?") + "\" — klik SALIN DARI SERVER.";
        }
        return;
      }
      var name = srvPendingName || "SERVER"; srvPendingName = "";
      if (srvIdx.some(function (x) { return x.name.toUpperCase() === name.toUpperCase(); })) { if (st) st.textContent = "Nama server \"" + name + "\" sudah dipakai — ulangi penambahan dengan nama lain."; return; }
      srvCommit(name, h, "compat").catch(function (eC) { var st2 = $("sumberSrvStatus"); if (st2) st2.textContent = "Gagal menyimpan server \"" + name + "\": " + ((eC && (eC.message || eC)) || eC) + " — ulangi GANTI FOLDER / ＋ TAMBAH SERVER."; });
    });
    inp.addEventListener("cancel", function () {
      srvPendingEdit = ""; srvPendingName = "";
      var st = $("sumberSrvStatus");
      if (st) st.textContent = "Pemilihan folder dibatalkan — tidak ada yang berubah. Klik GANTI FOLDER / ＋ TAMBAH SERVER bila ingin mengulang.";
    });
    /* v1.47: hasil jendela PILIH FILE biasa (jalan pasti utk folder jaringan \\\\server\\share) */
    var finp = $("sumberSrvFileInput");
    if (finp) finp.addEventListener("change", function () {
      var fl = [];
      for (var i = 0; i < (finp.files || []).length; i++) fl.push(finp.files[i]); /* snapshot sinkron */
      finp.value = "";
      srvFileArmed = false;
      var st = $("sumberSrvStatus");
      if (!fl.length) {
        if (st) st.textContent = "Tidak ada file dipilih — ulangi lewat tombol PILIH FILE SERVER / GANTI FOLDER / PILIH FOLDER & SIMPAN" + ((srvPendingEdit || srvPendingName) ? " (nama server yang tadi diisi masih tersimpan)" : "") + ".";
        return;
      }
      var h = buildServerFileHandle(fl, srvPendingName || (srvActiveRec() ? srvActiveRec().name : "") || "SERVER");
      if (srvPendingEdit) {
        var s2 = null;
        for (var j = 0; j < srvIdx.length; j++) if (srvIdx[j].id === srvPendingEdit) s2 = srvIdx[j];
        srvPendingEdit = "";
        if (s2) {
          s2.folder = h.name; s2.mode = "compat";
          srvH[s2.id] = h;
          try { sput("srvIdx", srvIdx); } catch (eS) {}
          srvRenderAll();
          if (st) st.textContent = "✓ Server \"" + s2.name + "\" tersambung via PILIH FILE (" + fl.length + " file terbaca, folder: " + (h.name || "?") + ") — klik SALIN DARI SERVER untuk menampilkan HRGBELI, TRNH & MASTER DC.";
        }
        return;
      }
      var name = srvPendingName || "SERVER"; srvPendingName = "";
      if (srvIdx.some(function (x) { return x.name.toUpperCase() === name.toUpperCase(); })) { if (st) st.textContent = "Nama server \"" + name + "\" sudah dipakai — ulangi penambahan dengan nama lain."; return; }
      srvCommit(name, h, "compat").then(function () {
        var st2 = $("sumberSrvStatus");
        if (st2) st2.textContent = "✓ Server \"" + name + "\" tersimpan via PILIH FILE (" + fl.length + " file terbaca, folder: " + (h.name || "?") + ") — klik SALIN DARI SERVER untuk memindai file HRGBELI, TRNH & MASTER DC. Mode file tidak tersimpan antar sesi — sambungkan ulang lewat GANTI FOLDER / PILIH FILE SERVER bila aplikasi dibuka lagi.";
      }).catch(function (eC) { var st2 = $("sumberSrvStatus"); if (st2) st2.textContent = "Gagal menyimpan server \"" + name + "\": " + ((eC && (eC.message || eC)) || eC) + " — ulangi GANTI FOLDER / ＋ TAMBAH SERVER."; });
    });
    if (finp) finp.addEventListener("cancel", function () {
      srvFileArmed = false;
      srvPendingEdit = ""; srvPendingName = "";
      var st = $("sumberSrvStatus");
      if (st) st.textContent = "Pemilihan file dibatalkan — tidak ada yang berubah. Klik GANTI FOLDER / ＋ TAMBAH SERVER / PILIH FILE SERVER bila ingin mengulang.";
    });
  })();

  /* ---------- render layar SUMBER ---------- */
  function slotRow(s, rec) {
    var useTxt = (s.use && s.use.length) ? ("\u2192 " + s.use.join(", ")) : "";
    var info = rec
      ? '<span class="cpStat" style="color:#7ee7a2">✓ ' + escS(rec.count > 1 ? (rec.count + " file — " + rec.name + " (+" + (rec.count - 1) + " lagi)") : rec.name) +
        " · " + escS(fmtSize(rec.size)) + " · upload " + escS(fmtWaktu(rec.uploaded)) +
        (rec.migrasi ? " · dimigrasi dari slot lama v1.43" : "") + (rec.pulihkan ? " · dipulihkan dari folder" : "") +
        (rec.source ? " · diambil dari " + escS(rec.source) : "") +
        (rec.broken ? ' <b style="color:#ff8a8a">· FILE TIDAK TERBACA — upload ulang / PULIHKAN DARI FOLDER</b>' : "") + "</span>"
      : '<span class="cpStat dim">kosong</span>';
    return '<div class="cpRow"><label style="min-width:210px">' + s.no + ". " + escS(s.label) + ' <span class="cpStat dim">(' + escS(s.hint) + ')</span>:</label>' + info +
      '<button class="cpBtn" onclick="sumberPick(\'' + s.key + '\')">' + (rec ? "GANTI FILE" : "PILIH FILE") + '</button>' +
      (rec && s.use && s.use.length ? '<button class="cpBtn" onclick="sumberPakai(\'' + s.key + '\')" title="Kirim file ke semua layar fitur">PAKAI</button>' : "") +
      (rec ? '<button class="cpBtn red" onclick="sumberHapus(\'' + s.key + '\')">HAPUS</button>' : "") +
      '<span class="cpStat dim">' + useTxt + "</span></div>";
  }
  async function sumberRender() {
    var grid = $("sumberGrid");
    if (!grid) return;
    var total = 0;
    var rows = SLOTS.map(function (s) { var rec = mem[s.key]; if (rec) total++; return slotRow(s, rec); }).join("");
    grid.innerHTML = '<div class="cpPanel"><div class="cpTitle">SLOT FILE <span class="cpStat dim">(' + total + "/9 terisi)</span></div>" + rows + "</div>";
    var root = folderRoot();
    var info = $("sumberInfo");
    if (info) info.textContent = "SUMBER: " + total + "/9 slot terisi · " +
      (root ? ("folder data: " + (root.name || "?")) : "folder data belum dipilih");
    var logs = await slogAll();
    var tb = $("sumberLogBody");
    if (tb) tb.innerHTML = logs.length ? logs.map(function (l) {
      return "<tr><td>" + escS(fmtWaktu(l.waktu)) + "</td><td>" + escS(l.fitur) + "</td><td>" + escS(l.slot) + "</td><td style=\"word-break:break-all\">" + escS(l.nama) + (l.jumlah > 1 ? " (+" + (l.jumlah - 1) + " lagi)" : "") + "</td><td>" + escS(fmtSize(l.ukuran)) + "</td><td style=\"word-break:break-all\">" + escS(l.backup || "-") + "</td></tr>";
    }).join("") : '<tr><td colspan="6">Belum ada upload.</td></tr>';
  }
  window.sumberRender = function () { return sumberRender(); };

  /* ---------- pemilih file untuk slot (satu input dipakai bergantian) ---------- */
  window.sumberPick = function (key) {
    var s = BY_KEY[key], inp = $("sumberPickInput");
    if (!s || !inp) return;
    picking = key;
    try { inp.accept = s.accept || ""; } catch (eA) {}
    if (s.multi) inp.setAttribute("multiple", ""); else inp.removeAttribute("multiple");
    inp.value = "";
    inp.click();
  };

  /* ---------- hook: upload file-slot di layar fitur juga masuk SUMBER + backup ---------- */
  function hookInputs() {
    SLOTS.forEach(function (s) {
      (s.targets || []).forEach(function (tg) {
        var inp = $(tg.input);
        if (!inp || inp.__npbSumberHooked) return;
        inp.__npbSumberHooked = true;
        inp.addEventListener("change", function () {
          var skip = inp.__npbSumberSkip;
          inp.__npbSumberSkip = false;
          var fl = [];
          for (var i = 0; i < (inp.files || []).length; i++) fl.push(inp.files[i]); /* snapshot sinkron */
          if (skip || !fl.length) return;
          /* upload langsung di fitur -> daftar ke slot SUMBER + backup; slot lalu diteruskan ke fitur lain yang memakainya */
          inp.__npbPend = saveSlot(s.key, fl, { silent: true, srcInput: inp }).catch(function () {}).then(function () { inp.__npbPend = null; });
        });
      });
    });
  }

  /* ==================== v1.71: FOLDER SUMBER OTOMATIS ====================
     Satu folder sumber (dipilih sekali, handle tersimpan). Saat program dibuka dan lewat AMBIL SEKARANG: file di folder itu
     dicocokkan dengan NAMA/INISIAL slot; hanya yang LEBIH BARU dari file slot yang diambil (slot lama tetap dipakai bila tak
     ada yang baru). Masuk lewat saveSlot (permanen + semua fitur + BACKUP\<nama file>\<tanggal>\). File asli dipindahkan
     (dihapus dari folder sumber) HANYA setelah salinan slot dan backup terbukti utuh. Subfolder tidak dimasuki. */
  var autoH = null, autoName = "", autoCfg = { auto: true, move: true }, autoBusy = false, autoArmed = false;
  function autoNum(v, d) { return (typeof v === "number" && v >= 0) ? v : d; } /* v: kait uji; d: nilai asli */
  function autoSay(t) { var el = $("sumberAutoStatus"); if (el) el.textContent = t; }
  function autoTime(t) { var d = new Date(t || Date.now()); return pad2(d.getDate()) + "/" + pad2(d.getMonth() + 1) + " " + pad2(d.getHours()) + ":" + pad2(d.getMinutes()); }
  function autoUi() {
    var b = $("sumberAutoPick"), n = $("sumberAutoNow"), d = $("sumberAutoDel"), a = $("sumberAutoOn"), m = $("sumberAutoMove"), nm = $("sumberAutoName");
    if (b) b.textContent = autoH ? "GANTI FOLDER" : "PILIH FOLDER SUMBER";
    if (n) n.disabled = !autoH || autoBusy;
    if (d) d.classList.toggle("hidden", !autoH);
    if (a) a.checked = !!autoCfg.auto;
    if (m) m.checked = !!autoCfg.move;
    if (nm) nm.textContent = autoH ? ("folder: " + autoName) : "belum ada folder";
  }
  /* nama -> kunci slot. v1.72 (permintaan: "data diambil dengan nama file yang mendekati/inisial"):
     file TIDAK HARUS berawalan nama slot — cukup MENGANDUNG nama/inisial slot di mana pun
     di namanya (mis. "LAPORAN MINOR 26.CSV" -> MINOR, "DATA MASTER DC.CSV" -> MASTER DC,
     "TRNH 20261115.DBF" -> TRNH), ATAU berawalan nama slot seperti sebelumnya (MINOR.CSV,
     HRGBELI2612.CSV, MSTXHG1.CSV). Huruf tepat setelah nama slot harus BUKAN huruf agar
     kata yang lebih panjang tidak salah tangkap (STOR tidak menangkap "STORE", DISP tidak
     menangkap "DISPLAY"); ekstensi tetap harus cocok dengan slot. Bila beberapa slot
     cocok, nama slot TERPANJANG menang (MASTERDC sebelum STOR) — urutan SLOTS sudah
     meletakkan slot terpanjang duluan. */
  function autoMatch(name) {
    var nm = String(name || "");
    if (nm.charAt(0) === "." || nm.charAt(0) === "~") return null;
    var dot = nm.lastIndexOf("."), ext = dot >= 0 ? nm.slice(dot).toLowerCase() : "";
    var nn = nm.toUpperCase().replace(/[\s_\-]+/g, "");
    /* v1.93: TRNH BULANAN (TRNH2) TIDAK PERNAH diambil otomatis dari folder
       sumber — file yang mengandung "TRNH2" diabaikan seluruhnya (upload
       manual di layar ITEM TIDAK BERGERAK). Pengecualian: file TRNH bernama
       TANGGAL (tepat 8 atau 6 digit LANGSUNG setelah "TRNH" lalu bukan
       digit, mis. "TRNH20261115.DBF" / "TRNH261112.CSV") tetap masuk slot
       TRNH1 sbg file TRNH penuh (perilaku v1.90 dipertahankan). */
    var tAt0 = nn.indexOf("TRNH");
    if (tAt0 >= 0) {
      var sisa0 = nn.slice(tAt0 + 4);
      var nDigit0 = 0;
      while (nDigit0 < sisa0.length && sisa0.charAt(nDigit0) >= "0" && sisa0.charAt(nDigit0) <= "9") nDigit0++;
      var trnhTanggal = nDigit0 === 8 || nDigit0 === 6;
      if (!trnhTanggal && nn.indexOf("TRNH2") >= 0) return null; /* file TRNH bulanan -> abaikan */
    }
    var best = null, bestLen = -1;
    for (var i = 0; i < SLOTS.length; i++) {
      var s = SLOTS[i];
      if (s.manual) continue; /* v1.93: slot manual (TRNH2) tidak ikut pengambilan otomatis */
      if (String(s.accept || "").split(",").indexOf(ext) < 0) continue;
      /* v1.90: kandidat awalan = nama folder slot + AWALAN ALTERNATIF (s.alt —
         slot TRNH1 juga cocok untuk file TRNH generik/bernama tanggal:
         "TRNH.CSV", "TRNH 20261115.DBF" -> slot TRNH1 sbg file penuh). */
      var pres = [s.folder];
      if (s.alt && pres.indexOf(s.alt) < 0) pres.push(s.alt);
      for (var k = 0; k < pres.length; k++) {
        var pre = pres[k];
        var at = nn.indexOf(pre);               /* nama slot muncul di mana pun: awalan (perilaku lama) atau di tengah */
        if (at < 0) continue;
        var nx = nn.charAt(at + pre.length);     /* huruf setelah nama slot tidak boleh huruf (STORE bukan STOR) */
        if (nx >= "A" && nx <= "Z") continue;
        /* v1.90: "TRNH1"/"TRNH2" TIDAK boleh menangkap file TRNH bernama
           TANGGAL ("TRNH20261115.DBF", "TRNH261112.CSV" — 8/6 digit setelah
           "TRNH"); file tanggal itu cocok lewat awalan alternatif "TRNH"
           (slot TRNH1 sbg file penuh). "TRNH2 2612.CSV" (bukan tanggal)
           tetap benar masuk slot TRNH2. */
        if (pre === "TRNH1" || pre === "TRNH2") {
          var tAt = nn.indexOf("TRNH");
          if (tAt >= 0) {
            var sisaT = nn.slice(tAt + 4);
            var d8T = sisaT.substr(0, 8), d6T = sisaT.substr(0, 6);
            if (/^\d{8}$/.test(d8T) || /^\d{6}$/.test(d6T)) continue;
          }
        }
        if (pre.length > bestLen) { bestLen = pre.length; best = s.key; }
      }
    }
    return best;
  }
  async function autoPerm(h, ask, silent) {
    var p = "prompt";
    try { p = await h.queryPermission({ mode: "readwrite" }); } catch (e) { return "denied"; }
    if (p === "prompt" && ask) {
      try {
        var rq = h.requestPermission({ mode: "readwrite" });
        rq.catch(function () {});
        p = silent ? await Promise.race([rq, new Promise(function (r) { setTimeout(function () { r("prompt"); }, 1500); })]) : await rq;
      } catch (e2) { p = "prompt"; } /* tanpa gerakan pengguna Chromium menolak: tunggu klik pertama */
    }
    return p;
  }
  function autoArm() {
    if (autoArmed) return;
    autoArmed = true;
    function onG() {
      if (!autoArmed) return;
      try { if (navigator.userActivation && !navigator.userActivation.isActive) return; } catch (eU) {}
      autoArmed = false;
      ["pointerdown", "keydown", "click"].forEach(function (n) { document.removeEventListener(n, onG, true); });
      autoKick("klik", true).catch(function () {});
    }
    ["pointerdown", "keydown", "click"].forEach(function (n) { document.addEventListener(n, onG, true); });
  }
  /* folder data: ok (bisa menulis) | wait (izin belum diberikan) | denied | none (belum dipilih) | ro (hanya-baca: tak ada backup) */
  async function autoRootState() {
    var r = folderRoot();
    if (!r) return "none";
    if (r.fallback) return "ro";
    try { if (typeof fixedFolderBad !== "undefined" && fixedFolderBad) return "ro"; } catch (e) {}
    var p = "prompt";
    try { p = await r.queryPermission({ mode: "readwrite" }); } catch (e2) { p = "denied"; }
    return p === "granted" ? "ok" : (p === "denied" ? "denied" : "wait");
  }
  /* "wait": tunggu izin sampai ms; "none": tunggu singkat (folder data dipulihkan saat program dibuka) */
  async function autoWaitRoot(ms) {
    var t0 = Date.now(), st = await autoRootState();
    while ((st === "wait" && Date.now() - t0 < ms) || (st === "none" && Date.now() - t0 < Math.min(ms, 8000))) {
      await new Promise(function (r) { setTimeout(r, 400); });
      st = await autoRootState();
    }
    return st;
  }
  /* v2.1: pindai SEMUA folder & subfolder di folder sumber (kedalaman 8
     tingkat, pengaman 40.000 entri — sama seperti CARI OTOMATIS DATA SERVER).
     Sebelum v2.1 hanya TINGKAT TERATAS folder sumber yang diperiksa sehingga
     file yang ditaruh di subfolder (mis. folder jaringan server
     \\server\report\NPB TITIP\SUMBER_MASUK\MASTERDC.DBF) TIDAK PERNAH
     diambil otomatis walau cocok nama slot (permintaan: "fitur sumber data
     tidak mengambil otomatis file masterdc"). Setiap file yang ketemu mencatat
     folder induknya (dir) + jalur relatif (rel) supaya laporan menunjukkan
     lokasi asal dan file asli di subfolder tetap bisa dipindah ke BACKUP. */
  var AUTO_WALK_DEPTH = 8, AUTO_WALK_MAX = 40000;
  async function autoScan(h) {
    var per = {}, visited = 0;
    async function walk(dir, prefix, depth) {
      var it = null;
      try { it = dir.values(); } catch (eV) { return; } /* folder rusak/tak terbaca: lewati */
      try {
        for await (var e of it) {
          if (++visited > AUTO_WALK_MAX) return;
          if (e.kind === "directory") {
            if (depth < AUTO_WALK_DEPTH) {
              try { await walk(e, prefix ? prefix + "/" + e.name : e.name, depth + 1); } catch (eD) {}
            }
            continue;
          }
          if (e.kind !== "file") continue;
          var k = autoMatch(e.name);
          if (!k) continue;
          var f = null;
          try { f = await e.getFile(); } catch (eR) { continue; }
          (per[k] = per[k] || []).push({ name: e.name, rel: prefix ? prefix + "/" + e.name : e.name, dir: dir, depth: depth - 1, f: f, size: f.size, mtime: f.lastModified || 0 });
        }
      } catch (eW) { /* koneksi jaringan putus di tengah pemindaian folder ini: folder lain tetap diperiksa */ }
    }
    await walk(h, "", 1);
    return per;
  }
  function autoDay(t) { var d = new Date(t || 0); return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()); }
  function autoByName(a, b) { return a.name < b.name ? -1 : (a.name > b.name ? 1 : 0); }
  /* pilih file terbaru per slot (slot multi: semua file di HARI yang sama dengan yang terbaru); kosong/<1 menit dilewati */
  function autoSelect(s, items) {
    var now = Date.now(), settle = autoNum(window.__npbAutoSettleMs, 60000), ok = [], baru = 0;
    items.forEach(function (it) {
      if (!(it.size > 0)) return;
      if (now - it.mtime < settle) { baru++; return; }
      ok.push(it);
    });
    if (!ok.length) return { pick: [], baru: baru };
    /* v2.1: seri mtime -> folder paling DANGKAL menang (file di tingkat atas
       folder sumber didahulukan sebelum file senama di subfolder). */
    ok.sort(function (a, b) { return (b.mtime - a.mtime) || ((a.depth || 0) - (b.depth || 0)) || autoByName(a, b); });
    var pick = [ok[0]];
    if (s.multi) { var d0 = autoDay(ok[0].mtime); pick = ok.filter(function (it) { return autoDay(it.mtime) === d0; }).sort(autoByName); }
    return { pick: pick, baru: baru };
  }
  function autoIsNewer(rec, pick) {
    if (!rec || rec.broken || !rec.files || !rec.files.length) return true;
    var cur = 0, nw = 0;
    rec.files.forEach(function (f) { cur = Math.max(cur, (f && f.lastModified) || 0); });
    pick.forEach(function (it) { nw = Math.max(nw, it.mtime); });
    return nw > cur;
  }
  async function autoVerifySlot(key, files) {
    var st = await sget(key);
    if (!st || !st.files || st.files.length !== files.length) return false;
    for (var i = 0; i < files.length; i++) { var sf = st.files[i]; if (!sf || sf.name !== files[i].name || sf.size !== files[i].size) return false; }
    return true;
  }
  async function autoVerifyBackup(root, paths, files) {
    if (!root || !paths || paths.length !== files.length) return false;
    for (var i = 0; i < paths.length; i++) {
      var p = String(paths[i]).split("\\");
      if (p.length !== 4 || p[0] !== "BACKUP") return false;
      try {
        var d = await root.getDirectoryHandle(p[0]); d = await d.getDirectoryHandle(p[1]); d = await d.getDirectoryHandle(p[2]);
        var bf = await (await d.getFileHandle(p[3])).getFile();
        if (bf.size !== files[i].size) return false;
      } catch (e) { return false; }
    }
    return true;
  }
  async function autoRemove(h, it) {
    var d = (it && it.dir) || h; /* v2.1: file di subfolder dihapus dari folder induknya, bukan folder sumber */
    try {
      var cur = await (await d.getFileHandle(it.name, { create: false })).getFile();
      if (cur.size !== it.size || (cur.lastModified || 0) !== it.mtime) return "berubah"; /* sedang diubah proses lain: jangan dihapus */
      await d.removeEntry(it.name);
      return "ok";
    } catch (e) { return "gagal: " + errMsg(e); }
  }
  async function autoRun(why) {
    if (autoBusy || !autoH) return;
    var H = autoH; /* folder yang dipakai sepanjang proses ini; diganti/dilepas di tengah jalan -> berhenti */
    autoBusy = true; autoUi();
    var sum = "";
    try {
      var moveOn = !!autoCfg.move;
      autoSay("Memeriksa folder sumber…");
      var rs = await autoWaitRoot(autoNum(window.__npbAutoWaitMs, 90000));
      if (rs === "wait" || rs === "denied" || ((rs === "ro" || rs === "none") && moveOn)) {
        sum = { wait: "Folder data belum siap — file belum diambil. Klik di mana saja untuk mencoba lagi.",
                denied: "Izin folder data ditolak — file belum diambil. Pilih ulang FOLDER DATA lalu AMBIL SEKARANG.",
                none: "Folder data belum dipilih — tak ada tempat backup, file belum diambil.",
                ro: "Folder data hanya-baca — tak ada tempat backup, file belum diambil." }[rs];
        autoSay(sum);
        if (rs === "wait") autoArm();
        return;
      }
      var root = folderRoot();
      if (H !== autoH) { sum = "Dihentikan — folder sumber diganti/dilepas."; autoSay(sum); return; }
      var per = await autoScan(H);
      var lines = [], nImp = 0, nMove = 0, nBaru = 0, namaImp = [];
      for (var i = 0; i < SLOTS.length; i++) {
        var s = SLOTS[i], items = per[s.key];
        if (!items || !items.length) continue;
        if (H !== autoH) { lines.push("Dihentikan — folder sumber diganti/dilepas."); break; }
        try {
          var sel = autoSelect(s, items);
          nBaru += sel.baru;
          if (!sel.pick.length) continue;
          if (!autoIsNewer(await slotRec(s.key), sel.pick)) continue; /* tidak ada yang lebih baru: slot lama tetap dipakai */
          var big = false, cp = [];
          for (var j = 0; j < sel.pick.length; j++) {
            var it = sel.pick[j];
            if (it.size > BYTE_LIMIT) { big = true; cp.push(it.f); continue; }
            /* salinan di memori: file asli boleh dihapus tanpa memutus slot / input fitur yang memegangnya */
            cp.push(new File([await it.f.arrayBuffer()], it.name, { lastModified: it.mtime, type: it.f.type || "" }));
          }
          var r = await saveSlot(s.key, cp, { silent: true, source: "folder sumber " + autoName });
          if (!r || r.same) continue;
          nImp++; namaImp.push(s.label + (cp.length > 1 ? " (" + cp.length + " file)" : ""));
          var tag = "";
          if (moveOn) {
            var okB = !big && await autoVerifySlot(s.key, cp) && !!(r.res && r.res.ok) && await autoVerifyBackup(root, r.res.backupPaths, cp);
            if (!okB) tag = big ? " — asli tidak dipindah (file besar)" : " — asli tidak dipindah (backup belum terbukti)";
            else {
              var gagal = 0;
              for (var k = 0; k < sel.pick.length; k++) { if (H === autoH && await autoRemove(H, sel.pick[k]) === "ok") nMove++; else gagal++; }
              if (gagal) tag = " — " + gagal + " asli tidak bisa dipindah";
            }
          }
          lines.push(s.label + " ← " + sel.pick.map(function (x) { return x.rel || x.name; }).join(", ") + tag); /* v2.1: jalur relatif — file dari subfolder kelihatan asalnya */
        } catch (eS) { lines.push(s.label + ": gagal (" + errMsg(eS) + ")"); }
      }
      if (nImp) sum = "✓ " + nImp + " slot diperbarui: " + namaImp.join(", ") + (moveOn ? " · " + nMove + " file dipindah ke BACKUP" : "");
      else sum = "Tidak ada file baru — file lama di slot tetap dipakai." + (nBaru ? " (" + nBaru + " file masih baru, dilewati)" : "");
      autoSay([sum].concat(lines).join("\n"));
      await sput("autoLast", { t: Date.now(), s: sum });
    } catch (e) {
      sum = "Gagal membaca folder sumber: " + errMsg(e);
      autoSay(sum);
    } finally {
      autoBusy = false; autoUi();
      try { if (window.__NPB && window.__NPB.log) window.__NPB.log("info", "SUMBER otomatis (" + why + "): " + sum); } catch (eL) {}
    }
  }
  async function autoKick(why, gesture) {
    if (autoBusy || !autoH) return;
    var p = await autoPerm(autoH, true, !gesture);
    if (p !== "granted") {
      if (gesture) autoSay("Izin folder sumber belum diberikan — klik AMBIL SEKARANG lalu pilih Izinkan.");
      else { autoSay("Menunggu izin folder sumber — klik di mana saja."); autoArm(); }
      return;
    }
    await autoRun(why);
  }
  async function autoBoot() {
    var c = await sget("autoCfg");
    if (c && typeof c === "object") { autoCfg.auto = c.auto !== false; autoCfg.move = c.move !== false; }
    var r = await sget("autoSrc");
    if (r && r.h && r.h.kind === "directory") { autoH = r.h; autoName = r.name || r.h.name || ""; }
    autoUi();
    if (!autoH) return;
    var l = await sget("autoLast");
    autoSay(l && l.s ? ("Terakhir " + autoTime(l.t) + " — " + l.s) : "Folder sumber siap.");
    if (autoCfg.auto) await autoKick("buka", false);
  }
  /* pemilih folder: pemilih ASLI (exe: WebView2, bukan dialog host; browser: showDirectoryPicker) */
  async function autoChoose() {
    var pk = null;
    try { pk = window.__NPB ? window.__NPB_NATIVE_PICK : (typeof window.showDirectoryPicker === "function" ? window.showDirectoryPicker.bind(window) : null); } catch (eN) { pk = null; }
    if (!pk) { autoSay("Pemilih folder asli tidak tersedia di sini."); return; }
    var d = null;
    try { d = await pk({ id: "npb-sumber-otomatis", mode: "readwrite" }); }
    catch (e) { if (e && e.name === "AbortError") return; autoSay("Gagal membuka dialog folder: " + errMsg(e)); return; }
    autoH = d; autoName = d.name || "";
    await sput("autoSrc", { h: d, name: autoName, t: Date.now() });
    autoUi();
    await autoRun("pilih");
  }
  (function initAuto() {
    var bp = $("sumberAutoPick"), bn = $("sumberAutoNow"), bd = $("sumberAutoDel"), ca = $("sumberAutoOn"), cm = $("sumberAutoMove");
    if (bp) bp.addEventListener("click", function () { autoChoose().catch(function () {}); });
    if (bn) bn.addEventListener("click", function () { autoKick("manual", true).catch(function () {}); });
    if (bd) bd.addEventListener("click", async function () { autoH = null; autoName = ""; await sdel("autoSrc"); autoUi(); autoSay("Folder sumber dilepas — slot dan backup tidak dihapus."); });
    if (ca) ca.addEventListener("change", function () { autoCfg.auto = ca.checked; sput("autoCfg", { auto: autoCfg.auto, move: autoCfg.move }); });
    if (cm) cm.addEventListener("change", function () { autoCfg.move = cm.checked; sput("autoCfg", { auto: autoCfg.auto, move: autoCfg.move }); });
  })();

  /* ---------- init ---------- */
  async function bootLoad() {
    try { await migrateOldSlots(); } catch (eM) {}
    for (var i = 0; i < SLOTS.length; i++) await slotRec(SLOTS[i].key);
    try { await srvBoot(); } catch (eSv) {} /* v1.45: muat daftar DATA SERVER tersimpan */
    sumberRender();
    try { autoBoot().catch(function () {}); } catch (eAB) {} /* v1.71 */
  }
  (function initPick() {
    var inp = $("sumberPickInput");
    if (inp) inp.addEventListener("change", function () {
      var fl = Array.prototype.slice.call(inp.files || []);
      var key = picking; picking = null;
      inp.value = "";
      if (key && fl.length) saveSlot(key, fl);
    });
    hookInputs();
    bootLoad();
  })();

  /* ==================== v1.93: PENGINGAT TRNH BULANAN ====================
     Permintaan pemilik: "untuk trnh bulanan ingatkan update file ketika
     tanggal akhir bulan jadi ketika program dibuka notif akan muncul
     silahkan update trnh bulanan". Saat program dibuka dan tanggal sudah
     MENJELANG AKHIR BULAN (3 hari terakhir bulan, termasuk tanggal akhir
     bulan), notif muncul di MENU UTAMA. File TRNH BULANAN (TRNH2) memang
     tidak pernah diambil otomatis dari folder sumber — harus di-update
     manual tiap akhir bulan di layar ITEM TIDAK BERGERAK. Notif sekali per
     sesi (ditutup bisa; muncul lagi saat program dibuka berikutnya). */
  var BULAN_NAMA = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
  async function trnhBulananIngat() {
    try {
      if (window.__npbTrnhIngatTampil) return;
      var kini = new Date();
      var akhir = new Date(kini.getFullYear(), kini.getMonth() + 1, 0).getDate();
      var sisa = akhir - kini.getDate();
      if (sisa > 3) return; /* belum menjelang akhir bulan */
      window.__npbTrnhIngatTampil = true;
      var ketFile = "file TRNH bulanan belum pernah di-upload";
      try {
        var rec = await sget("trnh2");
        if (rec && rec.files && rec.files.length) {
          var ts = 0;
          rec.files.forEach(function (f) { ts = Math.max(ts, (f && f.lastModified) || 0); });
          if (ts) {
            var d = new Date(ts);
            ketFile = "file terakhir yang di-upload: " + rec.files[0].name + " (" + d.getDate() + " " + BULAN_NAMA[d.getMonth()] + " " + d.getFullYear() + ")";
          }
        }
      } catch (eR) {}
      var menu = document.getElementById("npbMenu");
      if (!menu) return;
      var el = document.createElement("div");
      el.id = "npbTrnhIngat";
      el.style.cssText = "margin:0 0 12px;padding:13px 15px;border:1px solid var(--cyan);background:rgba(85,213,206,.10);border-radius:12px;font-size:13px;line-height:1.65";
      el.innerHTML = "&#128276; <b>SILAKAN UPDATE TRNH BULANAN.</b> Sudah menjelang akhir bulan (" +
        akhir + " " + BULAN_NAMA[kini.getMonth()] + " " + kini.getFullYear() + ") &mdash; file <b>TRNH BULANAN</b> (TRNH2, stok H-7 s.d H-31) tidak diambil otomatis dari folder sumber, jadi unggah file bulan berikutnya lewat fitur <b>ITEM TIDAK BERGERAK</b>.<br>" +
        "<span style='color:#9eb0c7;font-size:12px'>" + ketFile + "</span><br>" +
        "<button type='button' id='npbTrnhIngatBtn' style='margin-top:8px;border:0;border-radius:8px;padding:8px 14px;font-weight:bold;cursor:pointer;background:var(--cyan);color:#071321;font-size:12.5px'>BUKA ITEM TIDAK BERGERAK</button> " +
        "<button type='button' id='npbTrnhIngatX' style='margin-top:8px;border:0;border-radius:8px;padding:8px 14px;font-weight:bold;cursor:pointer;background:#263d5a;color:#fff;font-size:12.5px'>TUTUP</button>";
      menu.insertBefore(el, menu.firstChild);
      var bBuka = document.getElementById("npbTrnhIngatBtn"), bTutup = document.getElementById("npbTrnhIngatX");
      if (bBuka) bBuka.onclick = function () { try { window.npbOpen("itb"); } catch (eO) {} };
      if (bTutup) bTutup.onclick = function () { if (el.parentNode) el.parentNode.removeChild(el); };
    } catch (e) {}
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", function () { trnhBulananIngat(); });
  else trnhBulananIngat();

  /* v1.57: helper untuk fitur SALIN FILE (daftar lokasi = daftar SERVER, pemilih folder, tulis file) */
  window.__npbSrv = {
    list: function () { return srvIdx.slice(); },
    handle: function (id) { return srvH[id] || null; },
    ensurePerm: srvEnsurePerm,
    pickDir: srvOpenPicker,
    commit: srvCommit,
    /* v1.58: panel DATA SERVER disembunyikan -> lokasi dihapus lewat daftar lokasi di fitur SALIN FILE */
    remove: async function (id) {
      srvIdx = srvIdx.filter(function (x) { return x.id !== id; });
      delete srvH[id];
      try { await sdel("srvH:" + id); } catch (e1) {}
      if (srvActive === id) srvActive = "";
      try { await sput("srvActive", srvActive); } catch (e2) {}
      try { await sput("srvIdx", srvIdx); } catch (e3) {}
      srvRenderAll();
    }
  };

  /* ---------- bungkus npbOpen: buka SUMBER -> render; buka fitur -> isi input kosong dari SUMBER ---------- */
  if (typeof window.npbOpen === "function") {
    var _npbOpen = window.npbOpen;
    window.npbOpen = function (tab) {
      var r = _npbOpen.apply(this, arguments);
      try { if (tab === "sumber") sumberRender(); else if (tab) autoFill(tab); } catch (e) {}
      return r;
    };
  }
})();
</script>
<script id="npbSalinFileModule">
/* ==================== NPB NYELL v1.57 — FITUR SALIN FILE (dipindahkan dari program "Salin File Otomatis") ====================
   Permintaan pengguna: "SALIN FITUR SALIN FILE KE PROGRAM FIKS".
   v1.86 (klarifikasi pengguna: "bukan, saya biasanya hanya menginput nama
   depannya saja"): pencarian kini benar-benar mengikuti cara pakai pengguna —
   cukup ketik NAMA DEPAN file (mis. "lpp" untuk "LPP TITIP 2612.CSV",
   "hrgb" untuk "HRGBELI2612.CSV"), tidak harus nama lengkap. Pemisah antar
   nama kini SEMUA bentuk: koma, titik-koma, baris baru, DAN SPASI —
   "lpp minor hrgbeli" sama sahnya dengan "lpp, minor, hrgbeli" (sebelumnya
   spasi TIDAK memisah sehingga input multi-nama berbasis spasi menjadi satu
   kata kunci panjang yang tidak menemukan apa pun). Keterangan di panel,
   placeholder, dan pesan "tidak ditemukan" diarahkan ke cara pakai itu.
   v1.85 (permintaan: "perbaiki fitur salin file yang macet saat cari lebih dari satu
   file dengan nama inisial, dan buat setiap nama file yang dicari bisa pakai nama
   inisial juga tidak harus full"): (1) PERBAIKAN MACET — sfSearch lama memanggil
   finishSearch dengan variabel q yang tidak pernah ada (ReferenceError tepat setelah
   pindai selesai) sehingga hasil tidak pernah tampil dan tombol CARI FILE tetap
   terkunci selamanya; kini pemanggil & tanda tangan finishSearch diperbaiki sehingga
   hasil selalu tampil dan tombol kembali aktif. (2) INISIAL/SEBAGIAN NAMA UNTUK SEMUA
   PANJANG — dulu hanya kata kunci <4 huruf yang dipadankan sebagai inisial; kini kata
   kunci PANJANG juga (dengan normalisasi: "lpp titip"/"LPPTITIP" menemukan
   "LPP TITIP 2612.CSV", "hrgb" menemukan "HRGBELI2612.CSV").
   Alur sama dengan program Python salin_file_H_H-1 v10:
     ketik nama file -> cari di LOKASI PENCARIAN (folder jaringan T:\16. DATA HARIAN\2026, Z:\, dst.)
     -> hanya file ber-Date Modified Hari-H atau H-1 -> (opsional) hanya yang TERBARU per nama
     -> diurutkan dari yang paling baru -> centang -> SIMPAN FILE YANG DIPILIH ke folder tujuan
     (nama kembar diberi akhiran (1), (2), ...).
   Penyesuaian untuk aplikasi web: lokasi pencarian dipilih SEKALI lewat dialog folder lalu tersimpan
   (memakai daftar SERVER yang sama dengan SUMBER DATA); browser tidak bisa membaca tanggal ubah FOLDER,
   jadi pemangkasan folder berdasarkan tanggal tidak ada — diganti batas KEDALAMAN subfolder. */
(function () {
  "use strict";
  if (window.__NPB_SALINFILE__) return;
  window.__NPB_SALINFILE__ = true;

  var MAX_RESULTS = 2000;       /* batas aman jumlah hasil */
  var MAX_ENTRIES = 600000;     /* pengaman: berhenti bila entri yang diperiksa melebihi ini */
  var ALWAYS_SKIP = ["system volume information", "config.msi", "windows.old", "msocache", "perflogs",
                     "intel", "nvidia", "amd", "drivers", "lost+found"];
  var EXTRA_SKIP = ["windows", "program files", "program files (x86)", "programdata", "appdata"];
  var SKIP_LABELS = ["npb", "g251", "g288", "depo", "igr"];
  var CFG_KEY = "npbSalinFileCfg";

  var st = {
    busy: false, cancel: false,
    results: [],            /* {key,name,size,mtime,rootName,rel,fh,f} */
    unchecked: {},          /* key -> true (pilihan pengguna dipertahankan) */
    harihTouched: false
  };

  function $(id) { return document.getElementById(id); }
  function pad2(n) { return (n < 10 ? "0" : "") + n; }
  function esc(v) { return String(v == null ? "" : v).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function srv() { return window.__npbSrv || null; }
  function setStatus(t) { var s = $("sfStatus"); if (s) s.textContent = t; }
  function log(t) {
    var el = $("sfLog"); if (!el) return;
    var d = new Date();
    el.textContent += "[" + pad2(d.getHours()) + ":" + pad2(d.getMinutes()) + ":" + pad2(d.getSeconds()) + "] " + t + "\n";
    var lines = el.textContent.split("\n");
    if (lines.length > 400) el.textContent = lines.slice(lines.length - 400).join("\n");
    el.scrollTop = el.scrollHeight;
  }

  /* ---------- fungsi bantu (port dari program Python; v1.72: multi kata kunci) ---------- */
  function cleanQuery(raw) {
    var q = String(raw || "").trim().replace(/^["']+|["']+$/g, "").trim();
    if (!q) return "";
    if (q.indexOf("\\") >= 0 || q.indexOf("/") >= 0) q = q.replace(/\\/g, "/").split("/").pop();   /* path lengkap -> nama file */
    return q;
  }
  /* v1.72 (permintaan: "buat agar bisa mencari file lebih dari satu"): satu kotak pencarian
     boleh memuat BEBERAPA nama file, dipisah koma / titik-koma / baris. Kata kunci <2 huruf
     dibuang. File ditampilkan bila namanya MENGANDUNG salah satu kata kunci.
     v1.73 (permintaan: "mencari dengan inisial juga"): kata kunci otomatis juga
     dipadankan sebagai INISIAL nama file — normalisasi nama buang spasi/tanda baca
     (mis. "MD" menemukan "MASTER DC.CSV", "MDX" -> "MSTXHG1.CSV", "HB" -> "HRGBELI2612.CSV").
     v1.85 (permintaan: "buat setiap nama file yang saya cari bisa menggunakan nama
     inisial juga tidak harus full"): INISIAL/sebagian nama kini berlaku untuk SEMUA
     panjang kata kunci, bukan hanya yang pendek — kata kunci juga dinormalkan
     (buang spasi/tanda baca) sehingga "lpp titip"/"LPPTITIP" menemukan
     "LPP TITIP 2612.CSV" dan "hrgb" menemukan "HRGBELI2612.CSV". */
  /* v1.73: normalisasi nama untuk pencocokan INISIAL — hanya BAGIAN NAMA (sebelum titik
     terakhir) yang dinormalisasi; ekstensi (.csv/.dbf) dibuang agar tidak ikut dipadankan
     ("MD" cocok dengan "MASTER DC.CSV" karena bagian nama "MASTER DC" -> "MASTERDC"). */
  function normName(n) {
    var s = String(n || "").toUpperCase();
    var dot = s.lastIndexOf(".");
    if (dot > 0) s = s.slice(0, dot);
    return s.replace(/[\s_\-()\[\]{}.,'"]+/g, "");
  }
  function parseQueries(raw) {
    /* v1.86 (klarifikasi pengguna: "saya biasanya hanya menginput nama
       depannya saja"): pemisah kini SEMUA bentuk — koma, titik-koma, baris
       baru, DAN SPASI — sehingga mengetik "lpp minor hrgbeli" (nama depan
       tiap file, dipisah spasi) sama sahnya dengan "lpp, minor, hrgbeli". */
    var parts = String(raw || "").split(/[;,\s]+/);
    var out = [];
    parts.forEach(function (p) {
      var q = cleanQuery(p);
      if (q && q.length >= 2 && out.indexOf(q.toLowerCase()) < 0) out.push(q.toLowerCase());
    });
    return out;
  }
  /* v1.73: "md" = inisial MASTER DC: huruf muncul BERURUT tapi tidak bersebelahan.
     Subsekuen: tiap huruf kata kunci ditemukan di nama (berurutan, boleh berjauhan). */
  function isSubseq(q, s) {
    var i = 0;
    for (var j = 0; j < s.length && i < q.length; j++) if (s.charAt(j) === q.charAt(i)) i++;
    return i === q.length;
  }
  /* v1.85: kata kunci juga dinormalkan (buang spasi/tanda baca) sehingga "lpp titip"
     dan "LPPTITIP" sama-sama menemukan "LPP TITIP 2612.CSV". Bila kata kunci memuat
     titik (mis. "hrgbeli.csv"), versi TANPA ekstensi juga dicoba. */
  function qVariants(q) {
    var a = [];
    var nq = String(q || "").toUpperCase().replace(/[^A-Z0-9]+/g, "");
    if (nq) a.push(nq);
    var qn = normName(q);                       /* tanpa ekstensi (mis. "hrgbeli.csv" -> "HRGBELI") */
    if (qn && a.indexOf(qn) < 0) a.push(qn);
    return a;
  }
  /* v1.85: pengandungan pada nama ternormalisasi ATAU inisial/subsekuen — SEMUA panjang */
  function qHit(q, nn) {
    var v = qVariants(q);
    for (var i = 0; i < v.length; i++) if (nn.indexOf(v[i]) >= 0 || isSubseq(v[i], nn)) return true;
    return false;
  }
  function nameHits(name, queries) {
    var low = String(name || "").toLowerCase();
    var nn = null;                                    /* normalisasi dihitung sekali saat dipakai */
    for (var i = 0; i < queries.length; i++) {
      if (low.indexOf(queries[i]) >= 0) return true;  /* (1) pengandungan biasa pada nama asli */
      if (nn === null) nn = normName(name);
      if (qHit(queries[i], nn)) return true;          /* (2)+(3) v1.85: nama ternormalisasi / INISIAL */
    }
    return false;
  }
  /* v1.73: daftar kata kunci yang menemukan file ini (untuk keterangan "tidak ditemukan") */
  function matchedQueries(name, queries) {
    var low = String(name || "").toLowerCase(), hits = [];
    var nn = null;
    for (var i = 0; i < queries.length; i++) {
      var ok = low.indexOf(queries[i]) >= 0;
      if (!ok) {
        if (nn === null) nn = normName(name);
        ok = qHit(queries[i], nn);
      }
      if (ok) hits.push(queries[i]);
    }
    return hits;
  }
  function todayStr() { var d = new Date(); return pad2(d.getDate()) + "-" + pad2(d.getMonth() + 1) + "-" + d.getFullYear(); }
  /* Hari-H: dd-mm-yyyy, dd/mm/yyyy, dd.mm.yyyy, yyyy-mm-dd, dd-mm-yy, dd/mm/yy -> Date jam 12:00, atau null */
  function parseHariH(raw) {
    var s = String(raw || "").trim();
    if (!s) return null;
    var m, d, mo, y;
    if ((m = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(s))) { y = +m[1]; mo = +m[2]; d = +m[3]; }
    else if ((m = /^(\d{1,2})[-\/.](\d{1,2})[-\/.](\d{4})$/.exec(s))) { d = +m[1]; mo = +m[2]; y = +m[3]; }
    else if ((m = /^(\d{1,2})[-\/](\d{1,2})[-\/](\d{2})$/.exec(s))) { d = +m[1]; mo = +m[2]; y = 2000 + (+m[3]); }
    else return null;
    var dt = new Date(y, mo - 1, d, 12, 0, 0, 0);
    if (dt.getFullYear() !== y || dt.getMonth() !== mo - 1 || dt.getDate() !== d) return null;   /* tanggal tidak ada */
    return dt;
  }
  function dayKey(ms) { var d = new Date(ms); return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate(); }
  /* True bila Date Modified file = Hari-H atau satu hari sebelumnya */
  function inWindow(mtime, target) {
    if (!target) return true;
    var k = dayKey(mtime);
    var prev = new Date(target.getFullYear(), target.getMonth(), target.getDate() - 1, 12, 0, 0, 0);
    return k === dayKey(target.getTime()) || k === dayKey(prev.getTime());
  }
  function fmtTgl(ms) {
    if (!ms) return "-";
    var d = new Date(ms);
    return pad2(d.getDate()) + "-" + pad2(d.getMonth() + 1) + "-" + d.getFullYear() + " " + pad2(d.getHours()) + ":" + pad2(d.getMinutes());
  }
  function fmtUkuran(n) {
    if (n == null) return "-";
    if (n >= 1048576) return (n / 1048576).toFixed(1) + " MB";
    return Math.max(1, Math.round(n / 1024)) + " KB";
  }
  function fmtSelisih(ms) {
    var total = Math.abs(ms) / 1000, hari = Math.floor(total / 86400), jam = Math.floor((total % 86400) / 3600), mnt = Math.floor((total % 3600) / 60);
    if (hari > 0) return hari + " hari " + jam + " jam";
    if (jam > 0) return jam + " jam " + mnt + " menit";
    return mnt + " menit";
  }
  function skipDir(name, skipSys, skipLbl) {
    var low = String(name).toLowerCase();
    if (ALWAYS_SKIP.indexOf(low) >= 0 || low.charAt(0) === "$") return true;     /* $Recycle.Bin dkk. */
    if (skipLbl) for (var i = 0; i < SKIP_LABELS.length; i++) if (low.indexOf(SKIP_LABELS[i]) >= 0) return true;
    if (skipSys && (EXTRA_SKIP.indexOf(low) >= 0 || low.charAt(0) === ".")) return true;
    return false;
  }
  /* per NAMA FILE (tanpa peduli besar/kecil) hanya sisakan yang paling baru */
  function latestPerName(items) {
    var best = {}, order = [];
    items.forEach(function (it) {
      var n = it.name.toLowerCase();
      if (!(n in best)) { order.push(n); best[n] = it; }
      else if ((it.mtime || 0) > (best[n].mtime || 0)) best[n] = it;
    });
    var out = order.map(function (n) { return best[n]; });
    return { list: out, hidden: items.length - out.length };
  }

  /* ---------- pengaturan ---------- */
  function loadCfg() { try { var c = JSON.parse(localStorage.getItem(CFG_KEY) || "{}"); return c && typeof c === "object" ? c : {}; } catch (e) { return {}; } }
  function saveCfg() {
    try {
      var sel = [];
      Array.prototype.forEach.call(document.querySelectorAll("#sfRoots input.sfRootChk"), function (c) { if (c.checked) sel.push(c.value); });
      localStorage.setItem(CFG_KEY, JSON.stringify({
        skipSys: !!$("sfSkipSys").checked, skipLbl: !!$("sfSkipLbl").checked, latest: !!$("sfLatest").checked,
        depth: $("sfDepth").value, roots: sel, rootsSet: true
      }));
    } catch (e) {}
  }
  function applyCfg() {
    var c = loadCfg();
    if (typeof c.skipSys === "boolean") $("sfSkipSys").checked = c.skipSys;
    if (typeof c.skipLbl === "boolean") $("sfSkipLbl").checked = c.skipLbl;
    if (typeof c.latest === "boolean") $("sfLatest").checked = c.latest;
    if (c.depth) $("sfDepth").value = c.depth;
  }

  /* ---------- daftar lokasi pencarian (= daftar SERVER) ---------- */
  function renderRoots() {
    var box = $("sfRoots"); if (!box) return;
    var S = srv();
    var list = S ? S.list() : [];
    var c = loadCfg();
    var prevSel = {};
    Array.prototype.forEach.call(box.querySelectorAll("input.sfRootChk"), function (x) { prevSel[x.value] = x.checked; });
    var hadDom = box.querySelectorAll("input.sfRootChk").length > 0;
    if (!list.length) { box.innerHTML = '<span class="cpStat dim">Belum ada lokasi pencarian. Klik ＋ TAMBAH LOKASI lalu pilih folder (mis. T:\\16. DATA HARIAN\\2026 atau Z:\\).</span>'; return; }
    var h = "";
    list.forEach(function (s) {
      var on;
      if (hadDom && s.id in prevSel) on = prevSel[s.id];
      else if (c.rootsSet) on = (c.roots || []).indexOf(s.id) >= 0;
      else on = true;                                     /* pertama kali: semua dicentang */
      var belum = s.mode !== "compat" && !S.handle(s.id);
      h += '<div class="cpRow"><label><input type="checkbox" class="sfRootChk" value="' + esc(s.id) + '"' + (on ? " checked" : "") + ' onchange="sfSaveCfg()"> <b>' + esc(s.name) + '</b>' +
           (s.folder ? ' &middot; ' + esc(s.folder) : "") + (belum ? ' <span class="cpStat dim">(belum tersambung di sesi ini &mdash; izin diminta saat CARI FILE)</span>' : "") + '</label>' +
           '<button class="cpBtn red" type="button" onclick="sfDelRoot(\'' + esc(s.id) + '\')" title="Hapus lokasi ini dari daftar">HAPUS</button></div>';
    });
    box.innerHTML = h;
  }
  window.sfSaveCfg = saveCfg;
  window.sfDelRoot = async function (id) {
    var S = srv(); if (!S) return;
    var nm = id;
    S.list().forEach(function (x) { if (x.id === id) nm = x.name; });
    if (!confirm("Hapus lokasi \"" + nm + "\" dari daftar lokasi pencarian? (Folder aslinya tidak terhapus.)")) return;
    try { await S.remove(id); } catch (e) { setStatus("Gagal menghapus lokasi: " + ((e && (e.message || e)) || e)); return; }
    renderRoots(); saveCfg();
    setStatus("Lokasi \"" + nm + "\" dihapus dari daftar.");
    log("Lokasi pencarian dihapus: " + nm);
  };
  window.sfAddRoot = async function () {
    var S = srv();
    if (!S) { setStatus("Modul SUMBER DATA belum siap — muat ulang halaman (F5)."); return; }
    var name = ($("sfRootName").value || "").trim();
    var h = null;
    try { h = await S.pickDir(); }
    catch (e) { setStatus(e && e.name === "AbortError" ? "Penambahan lokasi dibatalkan." : "Gagal membuka dialog folder: " + ((e && (e.message || e)) || e)); return; }
    if (!h) { setStatus("Browser ini tidak mendukung pemilihan folder langsung. Gunakan NPB_NYELL.exe atau Chrome/Edge terbaru."); return; }
    try { await S.commit(name || h.name || "LOKASI", h, "folder"); }
    catch (e2) { setStatus("Gagal menyimpan lokasi: " + ((e2 && (e2.message || e2)) || e2)); return; }
    $("sfRootName").value = "";
    renderRoots(); saveCfg();
    setStatus("✓ Lokasi \"" + (name || h.name) + "\" ditambahkan dan dicentang. Klik CARI FILE.");
    log("Lokasi pencarian ditambahkan: " + (name || h.name) + " (folder: " + (h.name || "?") + ")");
  };

  /* ---------- pemindaian ---------- */
  function tick() { return new Promise(function (r) { setTimeout(r, 0); }); }
  async function scanRoot(rootRec, h, o) {
    /* o: {query,target,skipSys,skipLbl,maxDepth,found[],stats} */
    var rootName = rootRec.name;
    if (h && h.fallback) {                         /* mode kompatibel: folder virtual hasil <input webkitdirectory> */
      var paths = [];
      h.byPath.forEach(function (f, p) { paths.push([p, f]); });
      for (var i = 0; i < paths.length; i++) {
        if (st.cancel || o.found.length >= MAX_RESULTS) return;
        var parts = String(paths[i][0]).split("/"); parts.shift();
        var nm = parts[parts.length - 1], dirs = parts.slice(0, -1), skip = false;
        for (var d = 0; d < dirs.length; d++) if (skipDir(dirs[d], o.skipSys, o.skipLbl)) { skip = true; break; }
        if (skip) continue;
        o.stats.files++;
        if (!nameHits(nm, o.queries)) continue;
        var f = paths[i][1];
        if (!inWindow(f.lastModified || 0, o.target)) continue;
        addFound(o, { name: nm, size: f.size, mtime: f.lastModified || 0, rootName: rootName, rel: dirs.join("/"), fh: null, f: f });
      }
      return;
    }
    var queue = [{ dir: h, rel: "", depth: 1 }], n = 0;
    while (queue.length) {
      if (st.cancel) return;
      var cur = queue.shift();
      o.stats.dirs++;
      try {
        for await (var e of cur.dir.values()) {
          if (st.cancel) return;
          if (++o.stats.entries > MAX_ENTRIES) { o.reason = "entries"; st.cancel = true; return; }
          if (++n % 150 === 0) { updateProgress(o, cur.rel); await tick(); }
          if (e.kind === "directory") {
            if (cur.depth >= o.maxDepth) continue;
            if (skipDir(e.name, o.skipSys, o.skipLbl)) { o.stats.skipped++; continue; }
            queue.push({ dir: e, rel: cur.rel ? cur.rel + "/" + e.name : e.name, depth: cur.depth + 1 });
          } else if (e.kind === "file") {
            o.stats.files++;
            if (!nameHits(e.name, o.queries)) continue;
            var file = null;
            try { file = await e.getFile(); } catch (eF) { continue; }   /* file terkunci/hilang: lewati */
            if (!inWindow(file.lastModified || 0, o.target)) continue;
            addFound(o, { name: e.name, size: file.size, mtime: file.lastModified || 0, rootName: rootName, rel: cur.rel, fh: e, f: null });
            if (o.found.length >= MAX_RESULTS) { o.reason = "cap"; st.cancel = true; return; }
          }
        }
      } catch (eD) {
        log("GAGAL AKSES: " + rootName + "/" + cur.rel + " (" + ((eD && (eD.message || eD.name)) || eD) + ")");
      }
    }
  }
  function addFound(o, it) {
    it.key = it.rootName + "/" + (it.rel ? it.rel + "/" : "") + it.name;
    it.hit = matchedQueries(it.name, o.queries);   /* v1.73: kata kunci mana yang menemukan file ini (untuk notif "tidak ditemukan") */
    o.found.push(it);
  }
  function updateProgress(o, rel) {
    setStatus("Folder dipindai: " + o.stats.dirs + "   |   File diperiksa: " + o.stats.files + "   |   Ditemukan: " + o.found.length +
              "   |   Memindai: " + o.stats.root + (rel ? "/" + rel : ""));
  }
  function setBusy(b) {
    st.busy = b;
    $("sfBtnSearch").disabled = b;
    $("sfBtnStop").disabled = !b;
    $("sfBtnCopy").disabled = b || !st.results.length;
  }

  window.sfStop = function () { if (st.busy) { st.cancel = true; log("Meminta berhenti... menunggu pencarian berhenti."); } };
  window.sfSearch = async function () {
    if (st.busy) return;
    var S = srv();
    if (!S) { setStatus("Modul SUMBER DATA belum siap — muat ulang halaman (F5)."); return; }
    var queries = parseQueries($("sfQuery").value);          /* v1.72: boleh lebih dari satu nama file */
    if (!queries.length) { setStatus("Ketik dulu nama file yang ingin dicari (boleh beberapa, dipisah koma, mis. minor, lpp, hrgbeli)."); try { $("sfQuery").focus(); } catch (e) {} return; }
    var rawH = ($("sfHariH").value || "").trim(), target = null;
    if (rawH) {
      target = parseHariH(rawH);
      if (!target) { setStatus("Format tanggal Hari-H tidak dikenali: '" + rawH + "' — gunakan misalnya 25-12-2026, atau kosongkan."); return; }
    }
    var recs = [];
    Array.prototype.forEach.call(document.querySelectorAll("#sfRoots input.sfRootChk"), function (c) {
      if (!c.checked) return;
      S.list().forEach(function (s) { if (s.id === c.value) recs.push(s); });
    });
    if (!recs.length) { setStatus("Belum ada lokasi pencarian yang dicentang. Tambahkan lokasi (T:\\16. DATA HARIAN\\2026, Z:\\) atau centang yang sudah ada."); return; }
    var depth = parseInt($("sfDepth").value, 10); if (!(depth >= 1)) depth = 12; if (depth > 40) depth = 40;
    saveCfg();
    setBusy(true); st.cancel = false;
    st.results = []; st.unchecked = {}; renderTable();

    /* izin akses SEMUA lokasi diminta di awal (masih dalam gerakan klik pengguna) */
    var ready = [];
    for (var i = 0; i < recs.length; i++) {
      var h = S.handle(recs[i].id);
      if (!h) { log("Lokasi \"" + recs[i].name + "\" belum tersambung di sesi ini — buka SUMBER DATA > GANTI FOLDER untuk menyambungkan ulang, atau tambahkan lagi di sini."); continue; }
      var ok = false;
      try { ok = await S.ensurePerm(h); } catch (eP) { ok = false; }
      if (!ok) { log("Izin akses lokasi \"" + recs[i].name + "\" belum diberikan — dilewati."); continue; }
      ready.push({ rec: recs[i], h: h });
    }
    if (!ready.length) { setBusy(false); setStatus("Tidak ada lokasi yang bisa dibaca. Periksa koneksi drive jaringan (T:, Z:) lalu coba lagi, atau tambahkan ulang lokasi."); return; }

    var o = { queries: queries, target: target, skipSys: !!$("sfSkipSys").checked, skipLbl: !!$("sfSkipLbl").checked,
              maxDepth: depth, found: [], reason: "done", stats: { dirs: 0, files: 0, entries: 0, skipped: 0, root: "" } };
    log("Pencarian dimulai: " + queries.map(function (q) { return "'" + q + "'"; }).join(", ") + " di: " + ready.map(function (x) { return x.rec.name; }).join(", "));
    if (o.skipLbl) log("Folder yang namanya mengandung 'NPB', 'G251', 'G288', 'Depo', atau 'IGR' dilewati (tidak dibuka).");
    if (target) log("Acuan Hari-H: " + rawH + " (hasil dibatasi ke Hari-H dan H-1; diurutkan dari yang paling baru).");
    var t0 = Date.now();
    for (var j = 0; j < ready.length && !st.cancel; j++) {
      o.stats.root = ready[j].rec.name;
      try { await scanRoot(ready[j].rec, ready[j].h, o); }
      catch (eS) { log("GAGAL memindai \"" + ready[j].rec.name + "\": " + ((eS && (eS.message || eS)) || eS) + " — bila drive jaringan putus, sambungkan lalu cari lagi."); }
    }
    var reason = o.reason !== "done" ? o.reason : (st.cancel ? "cancel" : "done");
    /* v1.85: PERBAIKAN MACET — dulu memakai variabel q yang tidak ada (ReferenceError
       setelah pindai selesai) sehingga hasil tidak pernah tampil dan tombol tetap
       terkunci; parameter q yang tak terpakai di finishSearch juga dihapus. */
    finishSearch(o, reason, target, Date.now() - t0);
  };

  function finishSearch(o, reason, target, ms) {
    var items = o.found.slice();
    var qlabel = o.queries.map(function (q) { return "'" + q + "'"; }).join(", ");
    if (reason === "cancel") log("Pencarian dibatalkan oleh pengguna.");
    else if (reason === "cap") log("PERINGATAN: batas " + MAX_RESULTS + " hasil tercapai sehingga pencarian dihentikan. Gunakan kata kunci yang lebih spesifik.");
    else if (reason === "entries") log("PERINGATAN: batas " + MAX_ENTRIES + " entri tercapai sehingga pencarian dihentikan. Pilih lokasi yang lebih sempit atau kurangi kedalaman.");
    log("Pencarian selesai: " + items.length + " file cocok (" + o.stats.dirs + " folder dipindai, " + o.stats.files + " file diperiksa, " + Math.round(ms / 1000) + " dtk).");
    if (o.stats.skipped) log("Folder dilewati (sistem / NPB / G251 / G288 / Depo / IGR): " + o.stats.skipped + " folder.");
    /* v1.73: keterangan per kata kunci — mana yang ditemukan, mana yang TIDAK DITEMUKAN */
    var perQ = {};
    o.queries.forEach(function (q) { perQ[q] = 0; });
    items.forEach(function (it) { (it.hit || []).forEach(function (q) { if (perQ[q] !== undefined) perQ[q]++; }); });
    var missQ = o.queries.filter(function (q) { return !perQ[q]; });
    var hitQ = o.queries.filter(function (q) { return perQ[q]; });
    if (hitQ.length) log("DITEMUKAN: " + hitQ.map(function (q) { return "'" + q + "' (" + perQ[q] + " file)"; }).join(", ") + ".");
    if (missQ.length) log("⚠ TIDAK DITEMUKAN: " + missQ.map(function (q) { return "'" + q + "'"; }).join(", ") + (target ? " (dengan batas Date Modified Hari-H/H-1)" : "") + ". Periksa ejaan / coba nama depan yang lebih pendek (mis. 'lpp' untuk LPP TITIP), kosongkan tanggal Hari-H, atau tambah lokasi pencarian.");
    var missTxt = missQ.length ? "  ⚠ TIDAK DITEMUKAN: " + missQ.map(function (q) { return "'" + q + "'"; }).join(", ") + "." : "";
    var info = "Ditemukan " + items.length + " file untuk " + qlabel + "." + missTxt;
    if (items.length && $("sfLatest").checked) {
      var r = latestPerName(items);
      if (r.hidden) {
        log("Hanya yang terbaru ditampilkan: " + r.hidden + " versi lama dengan nama sama disembunyikan (" + r.list.length + " file ditampilkan dari " + items.length + " hasil).");
        info += " " + r.hidden + " versi lama disembunyikan.";
      }
      items = r.list;
    }
    items.sort(function (a, b) { return (b.mtime || 0) - (a.mtime || 0); });     /* paling baru dulu */
    st.results = items;
    st.lastHit = hitQ.slice();            /* v1.73: untuk baris keterangan di bawah tabel hasil */
    st.lastMiss = missQ.slice();
    renderTable();
    if (items.length) {
      var best = items[0];
      log("PALING BARU: " + best.rootName + "/" + (best.rel ? best.rel + "/" : "") + best.name);
      var sel = fmtSelisih(best.mtime - (target ? target.getTime() : Date.now()));
      log("   dimodifikasi: " + fmtTgl(best.mtime) + (target ? "   |   selisih ke Hari-H: " + sel : ""));
      log("File terbaru disalin lebih dulu sehingga memperoleh nama asli tanpa akhiran di folder tujuan.");
      info += " Terbaru: " + best.name + " (" + fmtTgl(best.mtime) + "). Centang file yang diinginkan lalu klik SIMPAN FILE YANG DIPILIH.";
    } else {
      info = "⚠ TIDAK ADA FILE YANG DITEMUKAN untuk " + qlabel + (target ? " dengan Date Modified Hari-H / H-1" : "") + ". Tidak ada file di lokasi tercentang yang namanya mengandung kata kunci itu. Coba: cukup NAMA DEPAN file (mis. 'lpp' untuk LPP TITIP, 'md' untuk MASTER DC), kosongkan tanggal Hari-H, hilangkan centang 'Lewati folder sistem', tambah/centang lokasi pencarian, atau periksa koneksi drive jaringan (T:, Z:).";
      log("⚠ Hasil 0 file untuk " + qlabel + " — periksa ejaan / coba nama depan yang lebih pendek (mis. 'lpp' untuk LPP TITIP), kosongkan tanggal Hari-H, atau tambah lokasi pencarian.");
    }
    setBusy(false);
    setStatus(info);
  }

  /* ---------- tabel hasil + centang ---------- */
  function renderTable() {
    var tb = $("sfBody"); if (!tb) return;
    if (!st.results.length) { tb.innerHTML = '<tr><td colspan="6">' + (st.busy ? "Mencari..." : "Belum ada hasil.") + '</td></tr>'; updateCount(); return; }
    var h = "";
    st.results.forEach(function (it, i) {
      var on = !st.unchecked[it.key];
      h += '<tr' + (i === 0 ? ' style="background:#ffe680;color:#111"' : "") + '><td><input type="checkbox" class="sfChk" data-i="' + i + '"' + (on ? " checked" : "") + ' onchange="sfToggle(this)"></td>' +
           '<td>' + (i + 1) + '</td><td>' + esc(it.name) + '</td><td>' + fmtTgl(it.mtime) + '</td><td>' + fmtUkuran(it.size) + '</td><td>' + esc(it.rootName + "/" + (it.rel ? it.rel : "")) + '</td></tr>';
    });
    tb.innerHTML = h;
    /* v1.73: baris keterangan kata kunci yang tidak ditemukan tetap tampil di bawah hasil */
    var qSum = $("sfQuerySummary");
    if (qSum) {
      var miss = st.lastMiss && st.lastMiss.length ? st.lastMiss : null;
      qSum.textContent = miss ? "⚠ TIDAK DITEMUKAN (0 file): " + miss.map(function (q) { return "'" + q + "'"; }).join(", ") + " — periksa ejaan / coba nama depan yang lebih pendek, atau tambah lokasi pencarian." : (st.lastHit && st.lastHit.length ? "Semua kata kunci ditemukan: " + st.lastHit.join(", ") + "." : "");
      qSum.style.display = miss || (st.lastHit && st.lastHit.length) ? "block" : "none";
    }
    updateCount();
  }
  window.sfToggle = function (cb) {
    var it = st.results[Number(cb.getAttribute("data-i"))]; if (!it) return;
    if (cb.checked) delete st.unchecked[it.key]; else st.unchecked[it.key] = true;
    updateCount();
  };
  window.sfSetAll = function (on) {
    st.results.forEach(function (it) { if (on) delete st.unchecked[it.key]; else st.unchecked[it.key] = true; });
    Array.prototype.forEach.call(document.querySelectorAll("#sfBody input.sfChk"), function (c) { c.checked = on; });
    updateCount();
  };
  function checkedItems() { return st.results.filter(function (it) { return !st.unchecked[it.key]; }); }
  function updateCount() {
    var el = $("sfSelCount");
    if (el) el.textContent = checkedItems().length + " dari " + st.results.length + " file dipilih untuk disalin";
    var b = $("sfBtnCopy"); if (b) b.disabled = st.busy || !st.results.length;
  }

  /* ---------- salin ke folder tujuan ----------
     v1.72 (permintaan: "tidak selalu menanyakan ditaruh dimana file disimpan, satu kali
     saja pilih folder simpan"): folder tujuan dipilih SEKALI -> handle tersimpan di
     penyimpanan aplikasi (IndexedDB) + nama di localStorage -> salinan berikutnya langsung
     menulis ke folder itu TANPA ditanya lagi; tombol GANTI FOLDER TUJUAN tersedia untuk
     memilih folder lain bila perlu. Semua file yang tercentang disalin SEKALIGUS ke
     folder tujuan yang sama (nama kembar tetap diberi akhiran (1), (2), ...). */
  var DEST_KEY = "sfDestHandle", DEST_CFG = "npbSalinFileDest";
  var sfDestH = null, sfDestLabel = "";

  function sfDestUi() {
    var el = $("sfDestName"), b = $("sfBtnDest");
    if (el) el.textContent = "FOLDER TUJUAN SIMPAN: " + (sfDestH ? "\"" + (sfDestLabel || sfDestH.name || "?") + "\" — dipakai terus (tidak ditanya lagi)" : "belum dipilih — dipilih sekali saat menyalin, lalu diingat");
    if (b) b.textContent = sfDestH ? "GANTI FOLDER TUJUAN" : "PILIH FOLDER TUJUAN";
  }
  async function sfDestSave() {
    try { await dbPut("settings", DEST_KEY, sfDestH); } catch (e) {}
    try { localStorage.setItem(DEST_CFG, JSON.stringify({ name: sfDestLabel, t: Date.now() })); } catch (e2) {}
  }
  async function sfDestLoad() {
    try {
      var h = await dbGet("settings", DEST_KEY);
      if (h && h.kind === "directory") sfDestH = h;
    } catch (e) {}
    try { var c = JSON.parse(localStorage.getItem(DEST_CFG) || "null"); if (c && c.name) sfDestLabel = c.name; } catch (e2) {}
    sfDestUi();
  }
  window.sfPickDest = async function () {
    var S = srv();
    if (!S) { setStatus("Modul SUMBER DATA belum siap — muat ulang halaman (F5)."); return; }
    var h = null;
    try { h = await S.pickDir(); }
    catch (e) { setStatus(e && e.name === "AbortError" ? "Pemilihan folder tujuan dibatalkan." : "Gagal membuka dialog folder tujuan: " + ((e && (e.message || e)) || e)); return; }
    if (!h) { setStatus("Browser ini tidak mendukung pemilihan folder. Buka aplikasi lewat NPB NYELL.exe atau Chrome/Edge terbaru."); return; }
    if (h.fallback) { setStatus("Folder tujuan mode kompatibel tidak bisa ditulis — gunakan NPB NYELL.exe atau Chrome/Edge terbaru."); return; }
    try { await S.ensurePerm(h); } catch (eP) {}
    sfDestH = h; sfDestLabel = h.name || "";
    await sfDestSave();
    sfDestUi();
    setStatus("✓ Folder tujuan tersimpan: \"" + (sfDestLabel || "?") + "\" — dipakai terus untuk semua salinan berikutnya (klik GANTI FOLDER TUJUAN bila ingin pindah).");
    log("Folder tujuan simpan dipilih & diingat: " + (sfDestLabel || "?"));
  };
  async function destName(dir, name) {            /* nama sudah ada -> akhiran (1), (2), ... */
    async function ada(n) { try { await dir.getFileHandle(n, { create: false }); return true; } catch (e) { return false; } }
    if (!(await ada(name))) return name;
    var dot = name.lastIndexOf("."), base = dot > 0 ? name.slice(0, dot) : name, ext = dot > 0 ? name.slice(dot) : "";
    for (var i = 1; i < 10000; i++) { var c = base + "(" + i + ")" + ext; if (!(await ada(c))) return c; }
    return base + "_" + Date.now() + ext;
  }
  window.sfCopy = async function () {
    if (st.busy) return;
    var S = srv();
    var items = checkedItems();
    if (!items.length) { setStatus("Tidak ada file yang dipilih untuk disalin. Centang kotak di sebelah kiri file, atau klik PILIH SEMUA."); return; }
    var dst = sfDestH;
    /* belum punya folder tujuan tersimpan -> tanyakan SATU KALI saja, lalu diingat */
    if (!dst) {
      try { dst = await S.pickDir(); }
      catch (e) { setStatus(e && e.name === "AbortError" ? "Penyalinan dibatalkan: tidak ada folder tujuan dipilih." : "Gagal membuka dialog folder tujuan: " + ((e && (e.message || e)) || e)); log("Penyalinan dibatalkan: tidak ada folder tujuan dipilih."); return; }
      if (!dst) { setStatus("Browser ini tidak mendukung pemilihan folder tujuan. Buka aplikasi lewat NPB NYELL.exe atau Chrome/Edge terbaru."); return; }
      if (dst.fallback) { setStatus("Folder tujuan mode kompatibel tidak bisa ditulis — gunakan NPB NYELL.exe atau Chrome/Edge terbaru."); return; }
      sfDestH = dst; sfDestLabel = dst.name || "";
      await sfDestSave();
      sfDestUi();
      log("Folder tujuan dipilih: " + (sfDestLabel || "?") + " — DIINGAT untuk semua salinan berikutnya (tidak ditanya lagi).");
    }
    /* pastikan izin tulis masih berlaku (klik tombol ini = gerakan pengguna yang sah) */
    var perm = true;
    try { perm = await S.ensurePerm(dst); } catch (eP) { perm = false; }
    if (!perm) {
      setStatus("Izin menulis ke folder tujuan \"" + (dst.name || sfDestLabel || "?") + "\" belum diberikan — klik SIMPAN FILE YANG DIPILIH sekali lagi lalu pilih Izinkan pada dialog yang muncul.");
      log("Izin folder tujuan belum diberikan — salinan ditunda (pilihan folder tetap diingat).");
      return;
    }
    log("Folder tujuan: " + (dst.name || sfDestLabel || "?"));
    setBusy(true);
    log("Menyalin " + items.length + " file (dari " + st.results.length + " hasil) ke: " + (dst.name || sfDestLabel || "?"));
    var ok = 0, fail = [];
    for (var i = 0; i < items.length; i++) {
      var it = items[i];
      setStatus("Menyalin " + (i + 1) + "/" + items.length + " file...");
      try {
        var f = it.f || await it.fh.getFile();
        var nm = await destName(dst, it.name);
        var fh = await dst.getFileHandle(nm, { create: true });
        var w = await fh.createWritable();
        await w.write(f);
        await w.close();
        ok++;
        log("[" + ok + "/" + items.length + "] " + it.rootName + "/" + (it.rel ? it.rel + "/" : "") + it.name + "  ->  " + (dst.name || "") + "/" + nm);
        await tick();
      } catch (eC) { fail.push([it, (eC && (eC.message || eC.name)) || String(eC)]); }
    }
    if (fail.length) {
      log("Penyalinan selesai: " + ok + " berhasil, " + fail.length + " gagal.");
      fail.forEach(function (x) { log("GAGAL: " + x[0].name + " (" + x[1] + ")"); });
    } else log("Penyalinan selesai: " + ok + " file berhasil disalin.");
    setBusy(false);
    setStatus(ok ? ("✓ Selesai: " + ok + " file disalin ke folder \"" + (dst.name || sfDestLabel || "?") + "\"" + (fail.length ? " (" + fail.length + " gagal — lihat log)" : "") + ". Folder tujuan diingat — salinan berikutnya tidak ditanya lagi.")
                 : ("✗ Tidak ada file yang berhasil disalin (" + fail.length + " gagal — lihat log)."));
  };

  /* ---------- init & hook buka layar ---------- */
  function init() {
    if (!$("salinModule")) return;
    applyCfg();
    $("sfHariH").value = todayStr();
    $("sfHariH").addEventListener("input", function () { st.harihTouched = true; });
    ["sfSkipSys", "sfSkipLbl", "sfLatest", "sfDepth"].forEach(function (id) { $(id).addEventListener("change", saveCfg); });
    renderRoots();
    sfDestLoad().catch(function () {});      /* v1.72: pulihkan folder tujuan yang diingat */
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init); else init();
  if (typeof window.npbOpen === "function") {
    var _open = window.npbOpen;
    window.npbOpen = function (tab) {
      var r = _open.apply(this, arguments);
      try {
        if (tab === "salin") {
          if (!st.harihTouched && $("sfHariH")) $("sfHariH").value = todayStr();   /* Hari-H otomatis = hari ini */
          renderRoots();
          setTimeout(function () { try { $("sfQuery").focus(); } catch (e) {} }, 50);
        }
      } catch (e) {}
      return r;
    };
  }
})();
</script>
</body>
</html>
"####;

/// Penanda pembuka/penutup string mentah yang membungkus INDEX_HTML
/// di file ini (dipakai oleh pengekstrak - build.rs & apply-bridges).
/// CATATAN: pengekstrak selalu memakai kemunculan pertama di file.
const RAW_OPEN: &str = "r####\"";
const RAW_CLOSE: &str = "\"####";

/// Jalur file sumber modul ini (relatif repo).
pub fn source_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("frontend.rs")
}

/// Ambil potongan html dari isi file sumber ini (di antara penanda
/// string mentah). None = format file rusak / penanda tidak ketemu.
pub fn html_from_source(source: &str) -> Option<&str> {
    let start = source.find(RAW_OPEN)? + RAW_OPEN.len();
    let end = start + source[start..].find(RAW_CLOSE)?;
    Some(&source[start..end])
}

/// Baca isi frontend bawaan langsung dari file sumber di repo
/// (untuk perkakas pendamping; aplikasi sendiri memakai versi gzip
/// yang tertanam oleh build.rs).
pub fn load_html() -> Option<String> {
    let source = std::fs::read_to_string(source_path()).ok()?;
    html_from_source(&source).map(|s| s.to_string())
}

/// Ganti isi html di dalam teks sumber file ini, TANPA menyentuh
/// bagian lain (kepala, helper, uji). None = penanda tidak ketemu.
pub fn replace_html_in_source(source: &str, html: &str) -> Option<String> {
    let start = source.find(RAW_OPEN)? + RAW_OPEN.len();
    let end = start + source[start..].find(RAW_CLOSE)?;
    let mut out = String::with_capacity(source.len() + html.len());
    out.push_str(&source[..start]);
    out.push_str(html);
    out.push_str(&source[end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_html_utuh() {
        assert!(INDEX_HTML.len() > 100_000, "frontend bawaan harus lengkap");
        assert!(INDEX_HTML.starts_with("<!DOCTYPE html>"));
        assert!(INDEX_HTML.contains("npb-version"));
    }

    #[test]
    fn test_ekstraksi_round_trip() {
        let dummy = format!(
            "// kepala\npub const X: &str = {}dummy{};\n// ekor\n",
            RAW_OPEN, RAW_CLOSE
        );
        assert_eq!(html_from_source(&dummy), Some("dummy"));
        let ganti = replace_html_in_source(&dummy, "baru").unwrap();
        assert_eq!(html_from_source(&ganti), Some("baru"));
        assert!(ganti.starts_with("// kepala"));
        assert!(ganti.ends_with("// ekor\n"));
    }

    #[test]
    fn test_sumber_file_konsisten_dengan_konstanta() {
        // file ini sendiri harus bisa diekstrak dan identik dengan
        // konstanta (menjaga sinkron penanda vs isi).
        let source = std::fs::read_to_string(source_path()).unwrap();
        let html = html_from_source(&source).expect("sumber frontend rusak");
        assert_eq!(html, INDEX_HTML, "konstanta harus identik dengan file");
    }

    #[test]
    fn test_menu_utama_menyembunyikan_semua_layar_fitur() {
        // v1.95 — regresi BUG BERANDA: setelah membuka fitur ITEM TIDAK
        // BERGERAK lalu menekan tombol "MENU UTAMA", layar fitur itu tetap
        // tampil di beranda (id "itbModule" tidak ada di daftar TABS milik
        // chromeHide, sementara switchTab punya). Uji ini memastikan:
        //   1. setiap section fitur (id berakhiran "Module") terdaftar di
        //      TABS blok MENU UTAMA, ATAU sapuan generiknya ada;
        //   2. sapuan generik section[id$="Module"] WAJIB ada supaya fitur
        //      baru di masa depan tidak mengulang bug yang sama.
        let mut mods: Vec<&str> = Vec::new();
        for baris in INDEX_HTML.lines() {
            let t = baris.trim();
            if let Some(id) = t
                .strip_prefix("<section id=\"")
                .and_then(|s| s.split('"').next())
            {
                if id.ends_with("Module") {
                    mods.push(id);
                }
            }
        }
        assert!(!mods.is_empty(), "daftar section fitur tidak boleh kosong");
        assert!(mods.contains(&"itbModule"), "section itbModule harus ada");
        assert_eq!(mods.len(), 13, "jumlah section fitur berubah: {:?}", mods);

        // blok script MENU UTAMA = pemilik chromeHide/npbShowMenu
        let pos_menu = INDEX_HTML
            .find("MENU UTAMA SATU-SATUNYA PINTU FITUR")
            .expect("blok MENU UTAMA tidak ditemukan");
        let akhir = INDEX_HTML[pos_menu..]
            .find("</script>")
            .map(|x| pos_menu + x)
            .unwrap_or(INDEX_HTML.len());
        let blok = &INDEX_HTML[pos_menu..akhir];
        let sapuan = blok.contains("section[id$=\"Module\"]");
        assert!(
            sapuan,
            "chromeHide harus menyapu semua section[id$=\"Module\"] (pengaman bug beranda)"
        );
        for m in &mods {
            let key = m.trim_end_matches("Module");
            let terdaftar = blok.contains(&format!("\"{}\"", key));
            assert!(
                terdaftar || sapuan,
                "fitur '{}' tidak disembunyikan chromeHide (tidak ada di TABS & sapuan generik absen)",
                m
            );
        }

        // switchTab (pintu masuk fitur) harus mengenal semua section juga
        let pos_sw = INDEX_HTML.find("function switchTab(tab)").expect("switchTab tidak ditemukan");
        let baris_sw = INDEX_HTML[pos_sw..].lines().next().unwrap_or("");
        for m in &mods {
            let key = m.trim_end_matches("Module");
            assert!(
                baris_sw.contains(&format!("\"{}\"", key)),
                "switchTab tidak mengenal fitur '{}' — layar tidak bisa dibuka/ditutup",
                m
            );
        }
    }
}
