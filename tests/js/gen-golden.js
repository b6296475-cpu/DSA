#!/usr/bin/env node
/* Generator golden-vector v1.78 (KKSO / DPD DOUBLE / EXPDATE).
   Menjalankan MESIN JAVASCRIPT ASLI (dipotong dari assets/index.html,
   lihat kkso-core.js / dpddup-core.js / expdate-core.js) atas skenario
   fixture, lalu menyimpan keluarannya ke tests/fixtures/golden-*.json.
   Uji unit Rust (src/kkso.rs, src/dpddup.rs, src/expdate.rs) membandingkan
   hasil port Rust terhadap file ini — byte-per-byte untuk angka & teks.
   Regenerasi: node tests/js/gen-golden.js */
"use strict";
const fs = require("fs");
const path = require("path");
const K = require("./kkso-core.js");
const E = require("./expdate-core.js");
const D = require("./dpddup-core.js");
const DIR = path.join(__dirname, "..", "fixtures");

/* ---------- pembangun DBF (dBase III) untuk skenario masterdc-DBF ---------- */
function buildDbf(fields, records) {
  const n = records.length;
  const recSize = 1 + fields.reduce((a, f) => a + f.len, 0);
  const hSize = 32 + fields.length * 32 + 1;
  const buf = Buffer.alloc(hSize + n * recSize + 1);
  buf.writeUInt8(0x03, 0);            /* versi dBase III */
  buf.writeUInt8(99, 1); buf.writeUInt8(11, 2); buf.writeUInt8(24, 3); /* tanggal tetap */
  buf.writeUInt32LE(n, 4);
  buf.writeUInt16LE(hSize, 8);
  buf.writeUInt16LE(recSize, 10);
  let p = 32;
  fields.forEach(function (f) {
    buf.write(f.name, p, "ascii");                      /* nama field (11) */
    buf.write(f.type, p + 11, "ascii");
    buf.writeUInt8(f.len, p + 16);
    buf.writeUInt8(f.dec || 0, p + 17);
    p += 32;
  });
  buf.writeUInt8(0x0D, p); p += 1;
  records.forEach(function (rec) {
    buf.write(" ", p, "ascii");                          /* aktif */
    p += 1;
    fields.forEach(function (f) {
      let v = String(rec[f.name] == null ? "" : rec[f.name]);
      if (f.type === "N") v = String(Number(v) || 0);
      v = v.slice(0, f.len);
      if (f.type === "N") v = v.padStart(f.len, " ");   /* N rata kanan */
      else v = v.padEnd(f.len, " ");                     /* C rata kiri */
      buf.write(v, p, "ascii");
      p += f.len;
    });
  });
  buf.writeUInt8(0x1A, p);                               /* EOF */
  return buf;
}

/* ---------- kanonikasi hasil mesin ---------- */
function ddState(state) {
  const items = state.items.map(function (it) {
    return {
      row: it.row, fileRow: it.fileRow, line: it.line, id: it.id,
      key: it.key || "", status: it.status, count: it.count, note: it.note || "",
      pos: it.pos, shouldId: it.shouldId || "",
      shouldSame: it.shouldSame === false ? false : true,
      rolingIdx: it.roling ? state.items.indexOf(it.roling.with) : -1,
      rolingType: it.roling ? it.roling.type : ""
    };
  });
  return { header: state.header, items: items, lineStats: state.lineStats, stats: state.stats, ci: state.ci, fileName: state.fileName };
}

/* ======================================================================
   KKSO — 6 skenario
   ====================================================================== */
const K_TGL = "13/11/2025";
const K_MSTX_A = "GUDANG,RTYPE,TOKO,PRDCD,QTY,TANGGAL1\n" +
  "GUDANG,Y,G034,00000001,5,11/13/2025\n" +
  "DC,Y,G034,00000001,3,11/13/2025\n" +
  "DC,N,G034,00000002,1,11/13/2025\n" +
  "DC,Y,G139,00000003,7,11/13/2025\n";
const K_MSTX_B = "GUDANG,RTYPE,TOKO,PRDCD,QTY,TANGGAL1\n" +
  "DC,Y,G034,00000001,2,11/13/2025\n" +
  "DC,Y,G034,00000009,2,11/13/2025\n" +
  "DC,Y,G034,00000002,2,10/01/2025\n";
const K_LPP = "PLU,DESC2,PTAG,QTY_LPP,QTY_PLANO,PUTPICK,SELISIH\n" +
  "00000001,Indomie Goreng,Y,10,4,2,6\n" +
  "00000002,Chitato,R,0,3,1,-3\n" +
  "20038946,Kopi Kapal Aji,E,5,1,1,4\n" +
  "20096065,Teh Celup S,D,2,2,0,0\n" +
  "00000005,Gula Pasir,N,1,0,0,-1\n" +
  "00000006,Beras Ramos,F,0,0,0,-2\n" +
  "00000007,Tepung Rose,LT,7,2,1,1\n" +
  "00000008,Mie Kuning,SR,8,3,1,1\n" +
  "00000009,Susu Putih,E,3,2,1,150\n";
const K_DISP = "LINE,RAK,SHELF,CELL,SUBCELL,PLU,QTY\n" +
  "11,1,1,1,01,00000001,4\n" +
  "11,1,1,1,02,00000002,2\n" +
  "11,2,1,1,01,20038946,1\n" +
  "11,2,1,1,02,20096065,2\n" +
  "11,3,1,1,01,00000005,1\n" +
  "11,3,1,1,02,00000006,0\n" +
  "11,3,1,1,03,00000009,3\n" +
  "00,1,1,1,01,00000007,3\n" +
  "99,1,1,1,01,00000008,1\n";
const K_MDC_CSV = "PRDCD,CAT_COD,ACOST,LCOST,FRAC,LT\n" +
  "00000001,10405,1000,900,1,A\n" +
  "00000002,41001,500,400,2,B\n" +
  "20038946,10405,800,700,1,A\n" +
  "20096065,41001,300,250,2,B\n" +
  "00000005,10405,200,150,1,A\n" +
  "00000006,41001,120,100,1,B\n" +
  "00000007,10405,90,80,1,A\n" +
  "00000008,41001,50,40,1,B\n" +
  "00000009,60102,700,700,2,A\n";
const K_MDC_REC = [
  { PRDCD: "00000001", DESC2: "Indomie Goreng", CAT_COD: "10405", ACOST: 1000, LCOST: 900, FRAC: 1, LT: "A" },
  { PRDCD: "00000002", DESC2: "Chitato", CAT_COD: "41001", ACOST: 500, LCOST: 400, FRAC: 2, LT: "B" },
  { PRDCD: "20038946", DESC2: "Kopi Kapal Aji", CAT_COD: "10405", ACOST: 800, LCOST: 700, FRAC: 1, LT: "A" },
  { PRDCD: "20096065", DESC2: "Teh Celup S", CAT_COD: "41001", ACOST: 300, LCOST: 250, FRAC: 2, LT: "B" },
  { PRDCD: "00000005", DESC2: "Gula Pasir", CAT_COD: "10405", ACOST: 200, LCOST: 150, FRAC: 1, LT: "A" },
  { PRDCD: "00000006", DESC2: "Beras Ramos", CAT_COD: "41001", ACOST: 120, LCOST: 100, FRAC: 1, LT: "B" },
  { PRDCD: "00000007", DESC2: "Tepung Rose", CAT_COD: "10405", ACOST: 90, LCOST: 80, FRAC: 1, LT: "A" },
  { PRDCD: "00000008", DESC2: "Mie Kuning", CAT_COD: "41001", ACOST: 50, LCOST: 40, FRAC: 1, LT: "B" },
  { PRDCD: "00000009", DESC2: "Susu Putih", CAT_COD: "60102", ACOST: 700, LCOST: 700, FRAC: 2, LT: "A" }
];
const K_MINOR = "PLU,TYPE_RAK\n00000001,TDKPICK\n00000002,NONRAK\n20038946,RAKKAYU\n00000009,TDKPICK \n";
const K_ITEM00 = "PLU,KET\n00000001,PROMO\n20096065,\n";
const K_VIRTUAL = "LOKASI\n11.2.1.1.01\nTABLOK\n11.3.1.1.01\n";
const K_STOR = "PRDCD,QTY\n00000001,10\n00000002,5\n";

function kMstx(name, text) { return { name: name, text: text, lastModified: null }; }
function kBase(tanggal) {
  return {
    tanggal: tanggal || K_TGL,
    mstx: [kMstx("MSTXHG11A.CSV", K_MSTX_A), kMstx("MSTXHG11B.CSV", K_MSTX_B)],
    lpp: K_LPP, disp: K_DISP,
    masterdc: { kind: "csv", text: K_MDC_CSV },
    stor: { kind: "csv", text: K_STOR },
    minor: K_MINOR, item00: K_ITEM00, virtual: K_VIRTUAL
  };
}
const kksoScenarios = [];
function kRun(name, inp) {
  const log = [];
  /* bentuk kawat (JSON) memuat b64; mesin JS meminta buf (Uint8Array) */
  const eng = JSON.parse(JSON.stringify(inp));
  ["masterdc", "stor"].forEach(function (k) {
    if (eng[k] && eng[k].kind === "dbf" && eng[k].b64) {
      eng[k].buf = new Uint8Array(Buffer.from(eng[k].b64, "base64"));
      delete eng[k].b64;
    }
  });
  try {
    const r = K.kksoRun(eng, { log: function (m) { log.push(m); }, prog: function () {}, steps: 9 });
    kksoScenarios.push(Object.assign({ name: name, log: log }, { inp: inp }, { result: r }));
  } catch (e) {
    kksoScenarios.push(Object.assign({ name: name, log: log }, { inp: inp }, { error: String(e && e.message || e) }));
  }
}
/* 1. normal-lengkap (masterdc CSV) */
kRun("normal-lengkap", kBase());
/* 2. masterdc-DBF — data sama lewat DBF, hasil harus identik */
(function () {
  const inp = kBase();
  inp.masterdc = { kind: "dbf", b64: buildDbf(
    [{ name: "PRDCD", type: "C", len: 8 }, { name: "DESC2", type: "C", len: 32 }, { name: "CAT_COD", type: "C", len: 8 },
     { name: "ACOST", type: "N", len: 10 }, { name: "LCOST", type: "N", len: 10 }, { name: "FRAC", type: "N", len: 5 },
     { name: "LT", type: "C", len: 2 }],
    K_MDC_REC).toString("base64") };
  kRun("masterdc-dbf", inp);
})();
/* 3. tanpa minor/item00/virtual/stor (opsional) */
(function () {
  const inp = kBase();
  inp.minor = null; inp.item00 = null; inp.virtual = null; inp.stor = null;
  kRun("tanpa-opsional", inp);
})();
/* 4. error: bulan MSTXHG tidak cocok */
(function () {
  const inp = kBase();
  inp.mstx = [kMstx("MSTXHG12AA.CSV", K_MSTX_A)];
  kRun("error-bulan-mstx", inp);
})();
/* 5. error: kolom PLU tidak ada di LPP */
(function () {
  const inp = kBase();
  inp.lpp = "DESC2,PTAG\nIndomie,Y\n";
  kRun("error-kolom-lpp", inp);
})();
/* 6. error: tanggal tidak valid */
(function () {
  const inp = kBase("13/13/2025");
  kRun("error-tanggal", inp);
})();

/* ======================================================================
   DPD DOUBLE — 3 skenario
   ====================================================================== */
const DD_CSV = "LINE,RAK,SHELF,CELL,SUBCELL,PLU,NAMA,ID_DPD\n" +
  "01,1,1,1,1,100,X,1\n" +
  "01,2,1,1,1,101,Y,3\n" +
  "01,3,1,1,1,102,Z,2\n" +
  "01,4,1,1,1,103,W,\n" +
  "01,10,1,1,1,104,V,4\n" +
  "02,1,1,1,1,105,A,7\n" +
  "02,2,1,1,1,106,B,7\n" +
  "02,3,1,1,1,107,C,9\n" +
  "03,1,1,1,1,110,D,7\n" +
  "03,2,1,1,1,111,E,5\n" +
  "03,3,1,1,1,112,F,6\n" +
  "03,4,1,1,1,113,G,8\n" +
  "04,1,1,1,1,120,H,9\n" +
  "04,2,1,1,1,121,I,8\n" +
  "04,3,1,1,1,122,J,9\n" +
  "05,1,1,1,1,130,K,\n" +
  "05,2,1,1,1,131,L,\n" +
  "06,R2,1,1,1,132,M,3\n" +
  "06,R10,1,1,1,133,N,4\n" +
  "06,1.5,1,1,1,134,O,1\n" +
  "06,2.5,1,1,1,135,P,2\n" +
  "07,1,1,1,1,136,Q,5\n" +
  "07,1,1,1,1,137,R,3\n" +
  "00,1,1,1,1,138,S,9\n" +
  "90,1,1,1,1,139,T,\n" +
  /* v1.78: LINE 09 — lokasi fisik sama + duplikat -> SARAN ROLING PERIKSA */
  "09,2,1,1,1,140,Q,2\n" +
  "09,1,1,1,1,141,R,2\n" +
  "09,1,1,1,1,142,S,3\n" +
  "09,3,1,1,1,143,T,1\n";
const ddScenarios = [];
function ddRun(name, text, fileName) {
  try {
    const st = D.process(text, fileName);
    ddScenarios.push({ name: name, text: text, fileName: fileName, result: ddState(st) });
  } catch (e) {
    ddScenarios.push({ name: name, text: text, fileName: fileName, error: String(e && e.message || e) });
  }
}
ddRun("normal-lengkap", DD_CSV, "ListingPlanogram_131125.csv");
ddRun("error-kolom", "LINE,RAK,PLU\n01,1,100\n", "tanpa_id.csv");
ddRun("error-kosong", "", "kosong.csv");

/* ======================================================================
   EXPDATE — 5 skenario
   ====================================================================== */
const E_TGL = "20/11/2025";
const E_LPP = "DIVISI,DEPT,KATEGORI,PRDCD,DESC2,PTAG,QTY_LPP,PUTPICK,SELISIH\n" +
  "D1,01,K1,00000001,Indomie Goreng,Y,10,4,6\n" +
  "D1,01,K1,00000002,Chitato Sapi,Y,8,3,5\n" +
  "D1,01,K1,20038946,Kopi Kapal Aji,E,5,1,4\n" +
  "D1,01,K1,00000005,Gula Pasir,N,1,0,-1\n" +
  "D1,01,K1,00000009,Susu Putih,E,3,2,1\n" +
  "D1,01,K1,00000010,Minyak Goreng,D,2,2,0\n";
const E_UMUR = "PRDCD,DESC,UMR,KET,TURNPJG\n" +
  "00000001,Indomie,3 BULAN,catatan,2 BULAN\n" +
  "00000002,Chitato,10 HARI,catatan,5 HARI\n" +
  "20038946,Kopi,6 BULAN,catatan,3 BULAN\n" +
  "00000005,Gula,,catatan,2 HARI\n";
const E_STO = "LINE,RAK,SHELF,CELL,SUBCELL,PRDCD,NAMA,C1,C2,QTY,C3,C4,C5,C6,EXP_DATE\n" +
  "11,1,1,1,1,00000001,Indomie Goreng 250g,x,y,4,a,b,c,d,20/12/2026\n" +
  "11,1,1,1,2,00000002,Chitato Sapi 70g,x,y,2,a,b,c,d,05/11/2025\n" +
  "12,1,1,1,1,20038946,Kopi Kapal Aji 65g,x,y,6,a,b,c,d,15/01/2026\n" +
  "13,1,1,1,1,00000009,Susu Putih 1L,x,y,3,a,b,c,d,30/01/2027\n";
const E_DISP = "LINE,RAK,SHELF,CELL,SUBCELL,PRDCD,NAMA,C1,C2,QTY,C3,C4,EXP_DATE\n" +
  "11,1,1,1,1,00000001,Indomie Goreng 250g,x,y,4,a,b,20/12/2027\n" +
  "11,1,1,1,2,00000002,Chitato Sapi 70g,x,y,5,a,b,10/04/2026\n" +
  "11,2,1,1,1,20038946,Kopi Kapal Aji 65g,x,y,2,a,b,01/02/2027\n" +
  "A1,1,1,1,1,00000005,Gula Pasir 1kg,x,y,1,a,b,01/06/2026\n" +
  "B1,1,1,1,1,00000009,Susu Putih 1L,x,y,2,a,b,01/08/2026\n";
const E_MDC = [
  { PRDCD: "00000001", KDSB: "SB-01", FRAC: 1, CAT_COD: "10405" },
  { PRDCD: "00000002", KDSB: "SB-02", FRAC: 2, CAT_COD: "10401" },
  { PRDCD: "20038946", KDSB: "SB-03", FRAC: 1, CAT_COD: "41001" },
  { PRDCD: "00000005", KDSB: "SB-04", FRAC: 1, CAT_COD: "60102" },
  { PRDCD: "00000009", KDSB: "SB-05", FRAC: 2, CAT_COD: "41001" },
  { PRDCD: "00000010", KDSB: "SB-06", FRAC: 0, CAT_COD: "41001" }
];
const E_RM = "PRDCD\n00000001\n00000002\n";
const E_FOK = "PRDCD\n20038946\n";
const E_PSPQ = [["01", "01"], ["11", "02"], ["12", "02"], ["13", "03"], ["34", "18"], ["00", "NR"], ["99", "NR"]];

function eBase(tanggal) {
  return {
    tanggal: tanggal || E_TGL,
    lpp: E_LPP, umur: E_UMUR, storage: E_STO, disp: E_DISP,
    masterdc: E_MDC, pspq: E_PSPQ, rm: E_RM, fokus: E_FOK
  };
}
const expScenarios = [];
function eRun(name, inp) {
  const log = [];
  try {
    const r = E.expRun(inp, { log: function (m) { log.push(m); }, prog: function () {} });
    expScenarios.push(Object.assign({ name: name, log: log }, { inp: inp }, { result: r }));
  } catch (e) {
    expScenarios.push(Object.assign({ name: name, log: log }, { inp: inp }, { error: String(e && e.message || e) }));
  }
}
/* 1. normal-lengkap (pspq kustom) */
eRun("normal-lengkap", eBase());
/* 2. pspq bawaan + tanpa rm/fokus */
(function () {
  const inp = eBase();
  inp.pspq = null; inp.rm = null; inp.fokus = null;
  eRun("bawaan-tanpa-rm-fokus", inp);
})();
/* 3. masterdc dari DBF (mirip mdcRecords UI: DBF -> {PRDCD,KDSB,FRAC,CAT_COD}) */
(function () {
  const inp = eBase();
  const dbf = buildDbf(
    [{ name: "PRDCD", type: "C", len: 8 }, { name: "KDSB", type: "C", len: 2 },
     { name: "FRAC", type: "N", len: 5 }, { name: "CAT_COD", type: "C", len: 6 }],
    E_MDC);
  const recs = K.parseDbf(dbf.buffer);
  inp.masterdc = recs.records.map(function (r) {
    return { PRDCD: String(r.PRDCD), KDSB: String(r.KDSB), FRAC: K.toNum(r.FRAC), CAT_COD: String(r.CAT_COD) };
  });
  eRun("masterdc-dbf", inp);
})();
/* 4. error: tanggal tidak valid (31/02/2025 tidak ada di kalender) */
eRun("error-tanggal", (function () { const i = eBase(); i.tanggal = "31/02/2025"; return i; })());
/* 5. error: format tanggal salah */
eRun("error-format-tanggal", (function () { const i = eBase(); i.tanggal = "2025/11/20"; return i; })());

/* ---------- tulis file golden ---------- */
fs.mkdirSync(DIR, { recursive: true });
fs.writeFileSync(path.join(DIR, "golden-kkso.json"), JSON.stringify(kksoScenarios, null, 1) + "\n");
fs.writeFileSync(path.join(DIR, "golden-dpddup.json"), JSON.stringify(ddScenarios, null, 1) + "\n");
fs.writeFileSync(path.join(DIR, "golden-expdate.json"), JSON.stringify(expScenarios, null, 1) + "\n");
console.log("golden-kkso.json   :", kksoScenarios.length, "skenario");
console.log("golden-dpddup.json :", ddScenarios.length, "skenario");
console.log("golden-expdate.json:", expScenarios.length, "skenario");
kksoScenarios.forEach(function (s) { console.log("  KKSO", s.name, s.error ? "ERROR: " + s.error : "OK"); });
ddScenarios.forEach(function (s) { console.log("  DPD ", s.name, s.error ? "ERROR: " + s.error : "OK items=" + s.result.items.length); });
expScenarios.forEach(function (s) { console.log("  EXP ", s.name, s.error ? "ERROR: " + s.error : "OK"); });
