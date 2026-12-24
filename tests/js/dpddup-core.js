/* mesin DPD DOUBLE murni + parseCSV GLOBAL asli (dipotong dari index.html v1.78) */
var window = {};
var $ = function (id) { return null; };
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
module.exports = { process: process, state: state, parseCSV: parseCSV };
