#!/usr/bin/env node
/* Generator golden-vector v1.80 (PERUBAHAN FRAC / KDSB / MINOR).
   Menjalankan MESIN JAVASCRIPT ASLI (blok "FITUR CONVERT (FINAL 10)" +
   blok "PROSES PERUBAHAN MINOR / KDSB / FRAC" dari assets/index.html,
   dievaluasi apa adanya dengan stub browser) atas skenario fixture di
   folder sementara, lalu menyimpan keluarannya ke
   tests/fixtures/golden-perubahan.json.
   Uji unit Rust (src/perubahan.rs) membandingkan port terhadap file ini —
   byte-per-byte untuk CSV dan XLSX.
   Regenerasi: node tests/js/gen-golden-perubahan.js */
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const ROOT = path.join(__dirname, "..", "..");
const html = fs.readFileSync(path.join(ROOT, "assets", "index.html"), "utf8");

/* ---------- potong blok script dari index.html (teknik test-bridge.js) ---------- */
function blockAfter(anchor) {
  const aIdx = html.indexOf(anchor);
  if (aIdx < 0) throw new Error("penanda tidak ketemu: " + anchor);
  const sIdx = html.lastIndexOf("<script>", aIdx);
  const eTag = html.indexOf("</script>", aIdx);
  if (sIdx < 0 || eTag < 0) throw new Error("blok script tidak ketemu: " + anchor);
  return html.slice(sIdx + "<script>".length, eTag);
}

/* ---------- stub lingkungan browser ---------- */
global.window = { CP: null };
global.self = global.window;
global.location = { search: "" };
global.document = {
  getElementById: () => null,
  createElement: () => ({ style: {} }),
  body: { appendChild() {} },
};
global.localStorage = { getItem: () => null, setItem: () => {} };
global.indexedDB = { open: () => ({}) };

/* eslint-disable no-eval */
/* ("use strict" membuat var dalam eval tidak bocor — tangkap nilai CP
   dari ekspresi terakhir lalu pasang sebagai global.) */
global.CP = eval(blockAfter("AKHIR CORE CONVERT") + "\n;CP;");
eval(blockAfter("PROSES PERUBAHAN MINOR / KDSB / FRAC"));
/* eslint-enable no-eval */
const api = global.CP;

/* override penyimpan: tangkap output, jangan tulis ke disk */
api.saveOutputs = async function (files /* , log */) {
  return { written: files.map(function (f) { return f.path; }), failed: [] };
};

/* ---------- sumber berbasis fs node (meniru sourceExe) ---------- */
const PRD_RE = /^prd(\d{2})\.csv$/i;
function resolveDisplay(rootReal, p) {
  /* display path "MAINATA\output\2612" -> fs path di folder fixture */
  const parts = String(p).split(/[\\/]+/).filter(Boolean);
  parts.shift(); /* buang segmen pertama (nama folder utama / tag custom) */
  return path.join(rootReal, ...parts);
}
function scanPrd(dirReal, dirDisplay) {
  const files = {};
  if (!fs.existsSync(dirReal)) return { exists: false, files };
  for (const e of fs.readdirSync(dirReal, { withFileTypes: true })) {
    if (e.isDirectory()) continue;
    const m = PRD_RE.exec(e.name);
    if (!m) continue;
    const dd = parseInt(m[1], 10);
    if (dd < 1 || dd > 31) continue;
    const real = path.join(dirReal, e.name);
    const display = dirDisplay + "\\" + e.name;
    files[dd] = { name: e.name, path: display, get: async () => fs.readFileSync(real, "utf8") };
  }
  return { exists: true, files };
}
function nodeSource(rootReal) {
  return {
    kind: "node",
    listMonth: async function (root, yymm) {
      const d = path.join(resolveDisplay(rootReal, root), yymm);
      return scanPrd(d, root + "\\" + yymm);
    },
    listFlat: async function (dir) {
      return scanPrd(resolveDisplay(rootReal, dir), dir);
    },
    dirExists: async function (dir) {
      return fs.existsSync(resolveDisplay(rootReal, dir));
    },
    detectOldFolders: async function (outDir /* , tanggal */) {
      try {
        const real = resolveDisplay(rootReal, outDir);
        const lama = [];
        for (const e of fs.readdirSync(real, { withFileTypes: true })) {
          if (!e.isDirectory()) continue;
          const name = e.name;
          if (!/^\d{4}$/.test(name)) continue;
          const back = parseInt(name.slice(2, 4), 10);
          if (back >= 1 && back <= 12) continue;
          lama.push(name);
        }
        return lama;
      } catch (e) {
        return [];
      }
    },
    readLine00Ket: async function () {
      const p = api.outDir() + "\\line00.csv";
      try {
        const real = resolveDisplay(rootReal, p);
        if (!fs.existsSync(real)) return {};
        return ketFromLine00TextHarness(fs.readFileSync(real, "utf8"));
      } catch (e) {
        return {};
      }
    },
  };
}

/* helper harness (meniru ketFromLine00Text di UI glue) */
function ketFromLine00TextHarness(text) {
  const out = {};
  try {
    const parsed = api.readCsvAuto(text, "line00.csv");
    const pluCol = api.findCol(parsed.headers, ["PLU"]);
    const ketCol = api.findCol(parsed.headers, ["KETERANGAN", "KET"]);
    if (!pluCol || !ketCol) return out;
    for (let i = 0; i < parsed.rows.length; i++) {
      const raw = api.NStr(parsed.rows[i][pluCol]).trim();
      if (!raw) continue;
      const k = api.normPlu(raw);
      const ket = api.NStr(parsed.rows[i][ketCol]).trim();
      if (k && !(k in out)) out[k] = ket;
    }
  } catch (e) {}
  return out;
}

/* ---------- fixture prdDD (kolom = hasil LINE00) ---------- */
const COLS = "plu,diskripsi,lokasi,type,kdsb,ptag,frac,minor_toko,qty_lpp";
/* baris: [plu, diskripsi, lokasi, type, kdsb, ptag, frac, minor_toko, qty_lpp] */
const ROWS = [
  ["0001", "Indomie Goreng", "A-01", "NONRAK", "SB-01", "Y", "1", "3", "10"],
  ["0002", "Chitato Sapi", "A-02", "NONRAK", "SB-02", "Y", "2", "5", "0"],
  ["0003", "Aqua 600ml", "B-01", "NONRAK", "", "R", "1", "2", "5"],
  ["0004", "Teh Kotak 250ml", "A-03", "TDKPICK", "SB-04", "N", "4", "1", "7"],
  ["0005", "Sampo Mild", "", "", "SB-05", "F", "", "3", "3"],
  ["10", "Kopi Kapal Api", "C-01", "NONRAK", "SB-10", "Y", "2", "7", "8"],
  ["11", "Sabun Lifebuoy", "C-02", "tdkpick", "", "Y", "1", "2", "2"],
  ["0012", "Baris Tanpa Minor", "", "", "SB-12", "Y", "3", "", "4"],
  ["0013", "Bulky Simpan", "D-01", "BULKY_KARTON", "SB-13", "Y", "2", "2", "6"],
  ["0014", "Bulky Naik", "D-02", "BULKY_KARTON", "SB-14", "Y", "1", "3", "9"],
];
/* nilai per hari (1..6) — pola dirancang memicu semua kategori keterangan:
   0001 frac 1->2 (perubahan), minor 3->4 (Perubahan Minor: 4>2)
   0002 kdsb SB-02->SB-02A, minor 5->1 (Normal: 1<2)
   0003 minor 2->1 (Pindah Bulky Karton: 1==1, NONRAK)
   0004 frac 4->9 tapi TDKPICK (dihapus tdkpick)
   0013 minor 2->3 BULKY (Perubahan Minor: 3>2)
   0014 minor 3->1 BULKY frac d6=2 (Pindah Frac: 1<2)
   10   frac 2->3 (perubahan), 0012 frac 3->5 (keterangan line00.csv) */
function dayRows(dd) {
  return ROWS.map(function (r) {
    const r2 = r.slice();
    if (r2[0] === "0001" && dd === 6) { r2[6] = "2"; r2[7] = "4"; }
    if (r2[0] === "0002" && dd === 6) { r2[4] = "SB-02A"; r2[7] = "1"; }
    if (r2[0] === "0003" && dd === 6) { r2[7] = "1"; }
    if (r2[0] === "0004" && dd === 6) { r2[6] = "9"; }
    if (r2[0] === "10" && dd === 6) { r2[6] = "3"; }
    if (r2[0] === "0012" && dd === 6) { r2[6] = "5"; }
    if (r2[0] === "0013" && dd === 6) { r2[7] = "3"; }
    if (r2[0] === "0014" && dd === 6) { r2[6] = "2"; r2[7] = "1"; }
    return r2;
  });
}
function csvRow(r) {
  return r
    .map(function (v) {
      return /[",\r\n]/.test(v) ? '"' + v.replace(/"/g, '""') + '"' : v;
    })
    .join(",");
}
function prdCsv(dd) {
  return COLS + "\r\n" + dayRows(dd).map(csvRow).join("\r\n") + "\r\n";
}
const MINOR_CSV =
  "plu,deskripsi\r\n0001,Indomie Goreng Minor\r\n0002,\r\n0099,PLU Asing\r\n";
const LINE00_CSV = "plu,keterangan\r\n0001,Naik Harga\r\n0012,Restock\r\n";
/* prd30 bulan sebelumnya (2611) — untuk kasus tanggal 01/12 */
const PREV_CSV =
  COLS + "\r\n" +
  [
    ["0001", "Indomie Goreng", "A-01", "NONRAK", "SB-01", "Y", "9", "9", "10"],
    ["0002", "Chitato Sapi", "A-02", "NONRAK", "SB-02", "Y", "2", "5", "0"],
    ["0014", "Bulky Naik", "D-02", "BULKY_KARTON", "SB-14", "Y", "1", "1", "9"],
  ].map(csvRow).join("\r\n") + "\r\n";

/* ---------- tulis fixture ---------- */
function writeFixture(fxRoot) {
  fs.mkdirSync(path.join(fxRoot, "output", "2612"), { recursive: true });
  for (let d = 1; d <= 6; d++) {
    fs.writeFileSync(path.join(fxRoot, "output", "2612", "prd0" + d + ".csv"), prdCsv(d));
  }
  fs.writeFileSync(path.join(fxRoot, "output", "line00.csv"), LINE00_CSV);
  fs.mkdirSync(path.join(fxRoot, "output", "2611"), { recursive: true });
  fs.writeFileSync(path.join(fxRoot, "output", "2611", "prd30.csv"), PREV_CSV);
  fs.mkdirSync(path.join(fxRoot, "data"), { recursive: true });
  /* file CUSTOM = langsung di akar fixture (mode exe: folder aplikasi) */
  for (let d = 1; d <= 6; d++) {
    fs.writeFileSync(path.join(fxRoot, "prd0" + d + ".csv"), prdCsv(d));
  }
}

/* ---------- jalankan satu kasus ---------- */
async function runCase(fxRoot, c) {
  const tanggal = new Date(c.tanggal[0], c.tanggal[1] - 1, c.tanggal[2], 12, 0, 0);
  const logLines = [];
  const env = {
    tanggal,
    folderMode: c.folderMode,
    customRoot: c.customRoot || null,
    minorText: c.minorText || null,
    minorName: c.minorName || null,
    source: nodeSource(fxRoot),
    log: function (m) { logLines.push(m); },
    progress: null,
  };
  if (c.sumber) {
    api.sumber.loaded = c.sumber.loaded;
    api.sumber.desc = c.sumber.desc || {};
    api.sumber.qty = c.sumber.qty || {};
  } else {
    api.sumber.loaded = false;
    api.sumber.desc = {};
    api.sumber.qty = {};
  }
  const res = await api.processPerubahan(c.modKey, env);
  return { logLines, res };
}

/* ---------- definisi kasus ---------- */
const CASES = [
  { name: "frac-otomatis", modKey: "frac", tanggal: [2026, 12, 6], folderMode: "auto", minorText: MINOR_CSV, minorName: "Minor.csv" },
  { name: "frac-tanpa-minor-csv", modKey: "frac", tanggal: [2026, 12, 6], folderMode: "auto", minorText: null, minorName: null },
  {
    name: "frac-sumber",
    modKey: "frac",
    tanggal: [2026, 12, 6],
    folderMode: "auto",
    minorText: null,
    minorName: null,
    sumber: {
      loaded: true,
      desc: { "3": "Aqua Dari Sumber", "77": "Dari Sumber 77" },
      qty: { "5": "12", "2": "3.5" },
    },
  },
  { name: "frac-awal-bulan", modKey: "frac", tanggal: [2026, 12, 1], folderMode: "auto", minorText: MINOR_CSV, minorName: "Minor.csv" },
  { name: "kdsb-otomatis", modKey: "kdsb", tanggal: [2026, 12, 6], folderMode: "auto", minorText: null, minorName: null },
  { name: "minor-otomatis", modKey: "minor", tanggal: [2026, 12, 6], folderMode: "auto", minorText: null, minorName: null },
  { name: "minor-custom", modKey: "minor", tanggal: [2026, 12, 6], folderMode: "custom", customRoot: "APPDIR", minorText: null, minorName: null },
];

const FILE_KEYS = {
  frac: ["frac.csv", "Perubahan Frac.csv", "History_Frac.xlsx"],
  kdsb: ["kdsb.csv", "Perubahan Kdsb.csv", "History_kdsb.xlsx"],
  minor: ["minor.csv", "Perubahan Minor.csv", "History_minor.xlsx"],
};

/* fixture tertanam: kunci "output/..." & "data/..." -> folder utama;
   kunci lain (prdDD.csv akar) -> folder aplikasi (src, mode custom) */
function buildFixtureMap() {
  const m = {};
  for (let d = 1; d <= 6; d++) m["output/2612/prd0" + d + ".csv"] = prdCsv(d);
  m["output/line00.csv"] = LINE00_CSV;
  m["output/2611/prd30.csv"] = PREV_CSV;
  for (let d = 1; d <= 6; d++) m["prd0" + d + ".csv"] = prdCsv(d);
  return m;
}

(async function main() {
  const scenarios = [];
  for (const c of CASES) {
    const fxRoot = fs.mkdtempSync(path.join(os.tmpdir(), "perubahan-"));
    try {
      writeFixture(fxRoot);
      const { logLines, res } = await runCase(fxRoot, c);
      const result = JSON.parse(JSON.stringify(res));
      delete result.total_time;
      delete result.files; /* isi file dibandingkan terpisah (base64) */
      result.saved = { written: result.saved ? result.saved.written : [] };
      const keys = FILE_KEYS[c.modKey];
      scenarios.push({
        name: c.name,
        modKey: c.modKey,
        tanggal: c.tanggal,
        folderMode: c.folderMode,
        customRoot: c.customRoot || null,
        minorText: c.minorText,
        minorName: c.minorName,
        sumber: c.sumber || null,
        fixture: buildFixtureMap(),
        log: logLines,
        result,
        files: {
          tabel: Buffer.from(res.files[keys[0]]).toString("base64"),
          hasil: Buffer.from(res.files[keys[1]]).toString("base64"),
          xlsx: Buffer.from(res.files[keys[2]]).toString("base64"),
        },
      });
      console.log(c.name, "OK", "final=" + result.final_count, "plu=" + result.plu_count);
    } catch (e) {
      scenarios.push({ name: c.name, modKey: c.modKey, tanggal: c.tanggal, error: e.message });
      console.log(c.name, "ERROR:", e.message.split("\n")[0]);
    } finally {
      fs.rmSync(fxRoot, { recursive: true, force: true });
    }
  }
  fs.writeFileSync(
    path.join(ROOT, "tests", "fixtures", "golden-perubahan.json"),
    JSON.stringify(scenarios, null, 1) + "\n"
  );
  console.log("golden-perubahan.json:", scenarios.length, "skenario");
})();
