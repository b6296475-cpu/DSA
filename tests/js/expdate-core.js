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
