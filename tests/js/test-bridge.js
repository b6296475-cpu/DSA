#!/usr/bin/env node
/* Uji end-to-end jembatan native v1.78 (processKksoHost / processDpdHost /
   processExpdateHost) di Node: memuat CORE CONVERT ASLI dari index.html
   dengan stub location/fetch lalu memanggilnya terhadap server uji Bli
   yang berjalan (mode Linux). Hasil dibandingkan dengan golden-vector.
   Pemakaian: node tests/js/test-bridge.js <port> <token> */
"use strict";
const fs = require("fs");
const path = require("path");
const port = process.argv[2] || "39871";
const token = process.argv[3] || "";
if (!token) { console.error("token kosong"); process.exit(1); }

const html = fs.readFileSync(path.join(__dirname, "..", "..", "assets", "index.html"), "utf8");
// blok script yang memuat CORE CONVERT: cari "AKHIR CORE CONVERT" lalu mundur ke <script> terdekat
const eIdx = html.indexOf("/* ================ AKHIR CORE CONVERT ================ */");
if (eIdx < 0) { console.error("penanda AKHIR CORE CONVERT tidak ketemu"); process.exit(1); }
const sIdx = html.lastIndexOf("<script>", eIdx);
const eTag = html.indexOf("</script>", eIdx);
if (sIdx < 0 || eTag < 0) { console.error("blok CORE CONVERT tidak ketemu"); process.exit(1); }
let src = html.slice(sIdx + "<script>".length, eTag);

/* stub lingkungan browser yang dipakai modul */
global.window = { CP: null };
global.self = global.window;
global.location = { search: "?npb=" + port + ":" + token };
global.document = { getElementById: () => null, createElement: () => ({ style: {} }), body: { appendChild() {} } };
global.localStorage = { getItem: () => null, setItem: () => {} };
global.indexedDB = { open: () => ({ onupgradeneeded: null, onsuccess: null, onerror: null }) };
try { eval(src + "\nwindow.CP = CP;"); } catch (e) {
  console.error("GAGAL memuat CORE CONVERT:", e.message);
  process.exit(1);
}
const CP = global.window.CP;
if (!CP || !CP.processKksoHost) { console.error("CP/processKksoHost tidak tersedia"); process.exit(1); }
console.log("CORE CONVERT termuat. processKksoHost/processDpdHost/processExpdateHost:",
  !!CP.processKksoHost, !!CP.processDpdHost, !!CP.processExpdateHost);

let fail = 0;
function deepEq(a, b, path) {
  const ka = a === null || typeof a !== "object" ? null : Object.keys(a);
  const kb = b === null || typeof b !== "object" ? null : Object.keys(b);
  if (ka && kb) {
    if (ka.length !== kb.length) { console.log("BEDA kunci di", path, ka, kb); return false; }
    return ka.every((k) => deepEq(a[k], b[k], path + "." + k));
  }
  if (a !== b) { console.log("BEDA di", path, ":", JSON.stringify(a), "vs", JSON.stringify(b)); return false; }
  return true;
}
function normNum(v) { /* 7 vs 7.0 dsb -> kanonik */
  return JSON.parse(JSON.stringify(v), (k, val) => (typeof val === "number" ? String(val) : val));
}

/* ---- 1. KKSO ---- */
(async () => {
  const g = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "fixtures", "golden-kkso.json"), "utf8"));
  const sc = g.filter((s) => s.name === "normal-lengkap")[0];
  // inp bentuk mesin JS: masterdc/stor {kind:"csv",text}
  const inp = JSON.parse(JSON.stringify(sc.inp));
  const log = [], prog = [];
  const out = await CP.processKksoHost(inp, { log: (l) => log.push(l), prog: (d, t, lb) => prog.push([d, t, lb]) });
  if (!out) { console.log("KksoHost balik NULL - GAGAL"); fail++; }
  else {
    const got = normNum(out), want = normNum(sc.result);
    if (!deepEq(got, want, "kkso")) fail++;
    else console.log("KksoHost: hasil IDENTIK dengan golden (reports+stats+notes+so2)");
    if (JSON.stringify(log) !== JSON.stringify(sc.log)) { console.log("KksoHost log beda"); fail++; }
    else console.log("KksoHost: log replay identik (" + log.length + " baris)");
    if (prog.length !== 13) { console.log("KksoHost prog dipanggil", prog.length, "x (harus 13)"); fail++; }
    else console.log("KksoHost: progress replay 13 langkah OK");
  }

  /* ---- 2. DPD DOUBLE ---- */
  const gd = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "fixtures", "golden-dpddup.json"), "utf8"));
  const sd = gd.filter((s) => s.name === "normal-lengkap")[0];
  const st = await CP.processDpdHost(sd.text, sd.fileName);
  if (!st) { console.log("DpdHost balik NULL - GAGAL"); fail++; }
  else {
    const want = normNum(sd.result);
    // hasil host memuat rolingIdx/rolingType (bukan objek roling) - bandingkan kanonik
    const got = normNum(st);
    if (!deepEq(got, want, "dpddup")) fail++;
    else console.log("DpdHost: hasil IDENTIK dengan golden (" + st.items.length + " baris, " + st.stats.dupIds + " ID double)");
  }

  /* ---- 3. EXPDATE ---- */
  const ge = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "fixtures", "golden-expdate.json"), "utf8"));
  const se = ge.filter((s) => s.name === "normal-lengkap")[0];
  const oute = await CP.processExpdateHost(JSON.parse(JSON.stringify(se.inp)), { log: () => {}, prog: () => {} });
  if (!oute) { console.log("ExpdateHost balik NULL - GAGAL"); fail++; }
  else {
    if (!deepEq(normNum(oute), normNum(se.result), "expdate")) fail++;
    else console.log("ExpdateHost: hasil IDENTIK dengan golden (8 laporan)");
  }

  /* ---- 4. fallback: tanpa param npb -> null ---- */
  const saved = global.location.search;
  global.location.search = "";
  const n1 = await CP.processKksoHost({ tanggal: "01/01/2025" });
  const n2 = await CP.processDpdHost("LINE,ID_DPD\n01,1\n", "x.csv");
  const n3 = await CP.processExpdateHost({ tanggal: "01/01/2025" });
  global.location.search = saved;
  if (n1 === null && n2 === null && n3 === null) console.log("Fallback browser (tanpa npb): ketiga host balik null OK");
  else { console.log("Fallback GAGAL:", n1, n2, n3); fail++; }

  /* ---- 5. fallback: host tak merespons (port mati) ---- */
  const saved2 = global.location.search;
  global.location.search = "?npb=39999:deadbeef";
  const d1 = await CP.processDpdHost("LINE,ID_DPD\n01,1\n", "x.csv");
  global.location.search = saved2;
  if (d1 === null) console.log("Fallback host mati (fetch gagal): null OK");
  else { console.log("Fallback host mati GAGAL"); fail++; }

  /* ---- 6. error engine diteruskan: tanggal kkso invalid -> throw ---- */
  let threw = null;
  try { await CP.processKksoHost({ tanggal: "13/13/2025", mstx: [], lpp: "", disp: "" }); } catch (e) { threw = e.message; }
  if (threw && /Tanggal proses tidak valid/.test(threw)) console.log("Error mesin diteruskan ke UI: OK (" + threw + ")");
  else { console.log("Error diteruskan GAGAL:", threw); fail++; }

  console.log(fail === 0 ? "SEMUA UJI BRIDGE LULUS" : fail + " UJI BRIDGE GAGAL");
  process.exit(fail === 0 ? 0 : 1);
})().catch((e) => { console.error(" Exception:", e); process.exit(1); });
