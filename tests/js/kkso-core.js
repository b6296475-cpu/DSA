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
   inp.lpp / inp.disp / inp.minor / inp.item00 / inp.virtual = teks CSV,
   inp.masterdc / inp.stor = {kind:"dbf", buf} atau {kind:"csv", text}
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

    step("TAHAP 3e: Gabung SO2 (5 sumber) + salinan LINE00 awal");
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
    /* LINE00 dibuat dari SO2 SEBELUM LT 00/99/blank dihapus (kkso.prg baris 155-160) */
    var line00All = so2.map(function (r) { return Object.assign({}, r); });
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

    /* ---- TAHAP 9: LINE00 (KET_LT/KETTAG/KET_ORDER/TYPE_ITEM/KETERANGAN) ---- */
    step("TAHAP 9: LINE00 (TDKPICK) — MINOR.CSV & ITEM00.CSV");
    var minorMap = {}, itemMap = {};
    if (inp.minor) {
      var mn = csvDict(inp.minor);
      var Hn = mn.header;
      var cNp = findCol(Hn, ["PLU", "PRDCD"]), cNt = findCol(Hn, ["TYPE_RAK"]);
      warnCols("MINOR.CSV", Hn, [["PLU", cNp], ["TYPE_RAK", cNt]]);
      /* UP_RAK: PRDCD C(8), TYPE_RAK C(50) (kkso.prg baris 696) */
      var mnRows = mn.rows.map(function (r) { return { PRDCD: sTrim(cNp >= 0 ? r[Hn[cNp]] : "").slice(0, 8), TYPE_RAK: sTrim(cNt >= 0 ? r[Hn[cNt]] : "").slice(0, 50) }; });
      minorMap = indexBy(mnRows, function (x) { return x.PRDCD; });
      stats.minorRows = mnRows.length;
    }
    if (inp.item00) {
      var it0 = csvDict(inp.item00);
      var Hi = it0.header;
      var cIp = findCol(Hi, ["PLU", "PRDCD"]), cIk = findCol(Hi, ["KET", "KETERANGAN"]);
      warnCols("ITEM00.CSV", Hi, [["PLU", cIp], ["KET/KETERANGAN", cIk]]);
      /* ITEM00: PRDCD C(8), KET C(15) (kkso.prg baris 712) */
      var itRows = it0.rows.map(function (r) { return { PRDCD: sTrim(cIp >= 0 ? r[Hi[cIp]] : "").slice(0, 8), KET: sTrim(cIk >= 0 ? r[Hi[cIk]] : "").slice(0, 15) }; });
      itemMap = indexBy(itRows, function (x) { return x.PRDCD; });
      stats.item00Rows = itRows.length;
    }
    var l00Rows = [];
    for (i = 0; i < line00All.length; i++) {
      var L = line00All[i];
      var mn2 = minorMap[L.PRDCD];
      /* baris 663-676: flag NAKTIF/AKTIF, lalu baris 708 KET_LT ditimpa TYPE_RAK
         (UP_RAK KET_LT C(10) -> nilai TYPE_RAK dipotong 10 karakter) */
      var ketLt = mn2 ? mn2.TYPE_RAK.slice(0, 10) : (["00", "99", "", "90", "91", "92", "93", "94", "95", "96", "97", "98"].indexOf(L.LT) >= 0 ? "NAKTIF" : "AKTIF");
      /* baris 681-690: PTAG dibandingkan case-sensitive, SET EXACT OFF (prefix) */
      var pt = String(L.PTAG || "");
      var kettag = (pt.indexOf("R") === 0 || pt.indexOf("N") === 0 || pt.indexOf("F") === 0) ? "NON AKTIF" : "AKTIF";
      var ketorder = (pt.indexOf("E") === 0 || pt.indexOf("D") === 0 || pt.indexOf("S") === 0 || pt.indexOf("L") === 0 || pt === "") ? "AKTIF" : "NON EDSL";
      /* baris 677/679/680/691 — URUTAN PERSIS: DRY(non-4) -> KONTAINER(20038946)
         -> NON DRY(cat4, menimpa KONTAINER) -> NON DRY(20096065) */
      var cat0 = String(L.CAT_COD || "").charAt(0);
      var typeItem = (cat0 !== "4") ? "DRY" : "";
      if (L.PRDCD === "20038946") typeItem = "KONTAINER";
      if (cat0 === "4") typeItem = "NON DRY";
      if (L.PRDCD === "20096065") typeItem = "NON DRY";
      /* baris 724-725: KETERANGAN=A->KET, kosong (termasuk PLU yg tidak di
         ITEM00) -> "DCI" */
      var ket = itemMap[L.PRDCD] ? itemMap[L.PRDCD].KET : "";
      if (!ket) ket = "DCI";
      var rupiahLpp = r0(L.ACOST * L.LPP);
      /* baris 727: filter dgn SET EXACT OFF FoxPro -> perbandingan prefix */
      if (ketLt.indexOf("TDKPICK") === 0 && L.LPP > 0 && kettag.indexOf("AKTIF") === 0 && typeItem.indexOf("DRY") === 0) {
        l00Rows.push([L.PRDCD, L.DESC2, L.LT, L.LOKASI, L.PTAG, L.LPP, L.PLANO, L.PUTPICK, rupiahLpp, ketLt, typeItem, ketorder, ket]);
      }
    }
    put("LINE00", ["PRDCD", "DESC2", "LT", "LOKASI", "PTAG", "LPP", "PLANO", "PUTPICK", "RUPIAH", "KET_LT", "TYPE_ITEM", "KET_ORDER", "KETERANGAN"], l00Rows);
    if (!inp.minor) notes.push("MINOR.CSV tidak diunggah — KET_LT hanya AKTIF/NAKTIF, laporan LINE00 (TDKPICK) kemungkinan kosong.");

    /* ---- TAHAP 10: VIRTUAL -> LINEVIRTUAL + RESUME_VIR ---- */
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

    step("SELESAI: " + Object.keys(rpt).length + " laporan dihasilkan (LINE00, LINEVIRTUAL, RESUME_VIR)");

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
