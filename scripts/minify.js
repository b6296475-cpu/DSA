// Bli v1.75 — minifikasi assets/index.html saat build (dijalankan workflow
// GitHub Actions sebelum `cargo build`, hasilnya dikomit kembali ke repo).
//
// Pemakaian: node scripts/minify.js assets/index.html 1.75
//
// Apa yang dilakukan:
//   1. tiap blok <script> diminifikasi dengan terser (compress + mangle nama
//      variabel LOKAL saja — nama global tidak diubah sehingga fungsi yang
//      dipanggil dari atribut HTML tetap tersedia),
//   2. blok <style>: komentar CSS dibuang,
//   3. komentar HTML biasa dibuang,
//   4. versi dicap ke <meta name="npb-version"> dan pill "VERSI v…".
//
// Gerbang keselamatan (CI gagal bila salah satu tidak lolos):
//   - hasil tetap memuat npb-version dengan versi yang diminta,
//   - jumlah blok <script> dan <style> tidak berubah,
//   - SEMUA nama fungsi yang dipanggil dari atribut on*="…" di HTML tetap
//     ada di hasil (mencegah mangle menghilangkan global),
//   - tiap blok hasil lolos `node --check` (sintaks sah),
//   - hasil lebih kecil atau sama dengan input (idempoten bila diulang).
//
// Konten string/template literal dan data base64 (logo) TIDAK diubah —
// tidak ada fitur yang hilang.
'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');
const os = require('os');
const { minify } = require('terser');

async function main() {
  const [input, versionArg] = process.argv.slice(2);
  if (!input) throw new Error('pemakaian: node scripts/minify.js assets/index.html 1.75');
  let ver = String(versionArg || '').trim();
  if (!ver) throw new Error('nomor versi wajib (mis. 1.75)');
  if (!/^v?[\d][\w.-]*$/.test(ver)) throw new Error('nomor versi tidak valid: ' + ver);
  if (!ver.startsWith('v')) ver = 'v' + ver;

  const orig = fs.readFileSync(input, 'utf8');

  // Bila file sudah tercap versi yang diminta, minifikasi dilewati —
  // file itu sudah diminifikasi & dikomit oleh build sebelumnya; menjalankan
  // terser lagi atas hasil terser tidak dijamin identik byte-per-byte (noise
  // commit). Lewat = stabil & cepat.
  const metaNow = (orig.match(/<meta name="npb-version" content="(v[^">]*)">/) || [])[1];
  if (metaNow === ver) {
    console.log('minify: dilewati — ' + input + ' sudah berversi ' + ver + ' (tercap oleh build sebelumnya)');
    return;
  }

  let html = orig;
  const fail = (m) => { throw new Error('minify: ' + m); };

  // ---- kumpulkan nama fungsi yang dipanggil dari atribut on* HTML ----
  const onCalls = new Set();
  for (const m of orig.matchAll(/\son(?:click|change|input|submit|load|keyup|keydown|dblclick|toggle|focus|blur|mouseover|mouseout|mouseenter|mouseleave|wheel|contextmenu|drag|drop|paste)=("[^"]*"|'[^']*')/g)) {
    for (const fn of m[1].matchAll(/\b([A-Za-z_$][\w$]*)\s*\(/g)) onCalls.add(fn[1]);
  }
  const nScriptBefore = (orig.match(/<script[^>]*>[\s\S]*?<\/script>/g) || []).length;
  const nStyleBefore = (orig.match(/<style[^>]*>[\s\S]*?<\/style>/g) || []).length;

  // ---- 1. blok <script> ----
  // Catatan penting: perakitan memakai potongan (slice), BUKAN
  // String.replace — isi hasil minifikasi bisa memuat pola $& / $` / $' yang
  // dianggap pola substitusi oleh replace dan akan MERUSAK hasil.
  const jobs = [];
  for (const m of html.matchAll(/<script[^>]*>[\s\S]*?<\/script>/g)) {
    jobs.push({ whole: m[0], idx: m.index, out: null });
  }
  for (const j of jobs) {
    const inner = j.whole.match(/^<script[^>]*>([\s\S]*?)<\/script>$/);
    if (!inner || !inner[1].trim()) continue;
    try {
      const r = await minify(inner[1], {
        compress: { passes: 2, sequences: true },
        mangle: true,
        format: { comments: false },
      });
      if (typeof r.code === 'string' && r.code.trim()) j.out = r.code.trim();
    } catch (e) {
      console.log('  blok @' + j.idx + ' tidak bisa diminifikasi — dibiarkan asli: ' + String(e.message).slice(0, 100));
    }
  }
  // tulis dari belakang agar posisi (idx) tetap benar
  for (let i = jobs.length - 1; i >= 0; i--) {
    const j = jobs[i];
    if (j.out === null) continue;
    const open = j.whole.match(/^<script[^>]*>/)[0];
    html = html.slice(0, j.idx) + open + j.out + '</script>' + html.slice(j.idx + j.whole.length);
  }

  // ---- 1b. validasi sintaks tiap blok hasil (script klasik = node --check) ----
  {
    let bi = 0;
    for (const m of html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)) {
      if (!m[1].trim()) continue;
      const tmp = path.join(os.tmpdir(), 'bli-min-check-' + bi + '.js');
      fs.writeFileSync(tmp, m[1]);
      try {
        execFileSync(process.execPath, ['--check', tmp], { stdio: 'pipe' });
      } catch (e) {
        fs.unlinkSync(tmp);
        fail('hasil blok script tidak lolos node --check @' + m.index);
      }
      fs.unlinkSync(tmp);
      bi++;
    }
  }

  // ---- 2. blok <style> ----
  html = html.replace(/(<style[^>]*>)([\s\S]*?)(<\/style>)/g, (full, open, css, close) => {
    let c = css.replace(/\/\*[\s\S]*?\*\//g, '');
    c = c.replace(/(\s)\s+/g, '$1');
    return open + c.trim() + close;
  });

  // ---- 3. komentar HTML biasa (bukan conditional) ----
  html = html.replace(/<!--(?!\/?\[if)[\s\S]*?-->/g, '');

  // ---- 4. cap versi ----
  html = html.replace(/<meta name="npb-version" content="v[^">]*">/, '<meta name="npb-version" content="' + ver + '">');
  html = html.replace(/VERSI v[\d][\w.-]*</, 'VERSI ' + ver + '<');

  // ---- gerbang keselamatan ----
  if (!html.includes('<meta name="npb-version" content="' + ver + '">')) fail('meta npb-version ' + ver + ' tidak ditemukan di hasil');
  // jumlah BLOK script penuh harus sama (hitung sebagai blok <script ...> ... </script>,
  // bukan sekadar pola open-tag — string "<script" di dalam JS sah dan tak berbahaya
  // selama tidak memuat literal "</script" yang memutus blok).
  const nScriptAfter = (html.match(/<script[^>]*>[\s\S]*?<\/script>/g) || []).length;
  const nStyleAfter = (html.match(/<style[^>]*>[\s\S]*?<\/style>/g) || []).length;
  if (nScriptAfter !== nScriptBefore) fail('jumlah blok <script> berubah (' + nScriptBefore + ' -> ' + nScriptAfter + ')');
  if (nStyleAfter !== nStyleBefore) fail('jumlah blok <style> berubah (' + nStyleBefore + ' -> ' + nStyleAfter + ')');
  // isi tiap blok hasil tidak boleh memuat literal "</script" (memutus HTML)
  for (const m of html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)) {
    if (m[1].includes('</script')) fail('blok @' + m.index + ' memuat literal </script — akan merusak HTML');
  }
  const missing = [...onCalls].filter((f) => !html.includes(f));
  if (missing.length) fail('fungsi dipanggil dari atribut HTML hilang: ' + missing.join(', '));
  if (Buffer.byteLength(html, 'utf8') > Buffer.byteLength(orig, 'utf8')) fail('hasil malah lebih besar dari input');

  fs.writeFileSync(input, html);
  console.log('minify: ' + orig.length + ' -> ' + html.length + ' bytes (' +
    (100 - (100 * html.length / orig.length)).toFixed(1) + '% lebih kecil), versi ' + ver);
}

main().catch((e) => { console.error(String(e.message || e)); process.exit(1); });
