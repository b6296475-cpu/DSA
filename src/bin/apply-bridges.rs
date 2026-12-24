// Terapkan jembatan native v1.78 (KKSO / DPD DOUBLE / EXPDATE) ke
// frontend bawaan — sejak v1.82 frontend hidup sebagai konstanta Rust
// di src/frontend.rs (file assets/index.html sudah tidak ada).
//
// Port Rust (v1.81) dari scripts/apply-v1-78-bridges.py — perilaku identik:
// menambah 3 fungsi host di CORE CONVERT (api.processKksoHost,
// api.processDpdHost, api.processExpdateHost) + 3 titik pemanggilan
// native-dulu di kksoStart / cpDdStart / expStart — persis pola v1.77
// (LINE00): di dalam exe mesin Rust native dicoba lebih dulu; host lama
// (404), browser biasa, atau host tak merespons -> jatuh mulus ke mesin
// JS yang tetap utuh.
//
// Idempoten: bila jembatan sudah teraplikasi, keluar tanpa mengubah apa pun.
// Dijalankan otomatis oleh GitHub Actions (build.yml) sebelum build; hasil
// suntingan tetap berada di dalam src/frontend.rs (diganti lewat helper
// frontend::replace_html_in_source — kepala/helper/ujian file utuh).
//
// Pemakaian manual: cargo run --bin apply-bridges [-- --check]
//   --check : hanya periksa status, jangan menulis (keluar 2 bila jangkar
//             tidak ketemu).

use std::path::PathBuf;

fn target_source() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("frontend.rs")
}

const MARKER: &str = "v1.78: mesin native KKSO di host (Rust)";

const BRIDGE: &str = r#"  /* ---------- v1.78: mesin native KKSO di host (Rust) ----------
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

"#;

const API_ANCHOR: &str = r#"  return api;
})();
/* ================ AKHIR CORE CONVERT ================ */"#;

const KKSO_OLD: &str = r#"      var out = CORE.kksoRun(inp, { log: function (m) { log(m); }, prog: prog, steps: 9 });"#;

const KKSO_NEW: &str = r#"      /* v1.78: di dalam exe, coba mesin native Rust dulu (hasil identik
         mesin JS, jauh lebih cepat untuk file besar); null -> lanjut mesin
         JS di bawah (browser biasa / exe lama / host tak merespons). */
      var out = null;
      try { out = (CP && CP.processKksoHost) ? await CP.processKksoHost(inp, { log: log, prog: prog }) : null; } catch (eH) { throw eH; }
      if (!out) out = CORE.kksoRun(inp, { log: function (m) { log(m); }, prog: prog, steps: 9 });"#;

const DD_OLD: &str = r#"      var text = await f.text();
      process(text, f.name);"#;

const DD_NEW: &str = r#"      var text = await f.text();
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
      }"#;

const EXP_OLD: &str = r#"      var out = CORE.expRun({
        tanggal: tgl, lpp: decodeBuf(lpp.buf), disp: decodeBuf(disp.buf), storage: decodeBuf(sto.buf), umur: decodeBuf(umur.buf),
        masterdc: mdcRecords(mdc), pspq: pspq ? pspqPairs(pspq) : null,
        rm: rm ? decodeBuf(rm.buf) : null, fokus: fok ? decodeBuf(fok.buf) : null
      }, { log: log, prog: prog });"#;

const EXP_NEW: &str = r#"      var inp = {
        tanggal: tgl, lpp: decodeBuf(lpp.buf), disp: decodeBuf(disp.buf), storage: decodeBuf(sto.buf), umur: decodeBuf(umur.buf),
        masterdc: mdcRecords(mdc), pspq: pspq ? pspqPairs(pspq) : null,
        rm: rm ? decodeBuf(rm.buf) : null, fokus: fok ? decodeBuf(fok.buf) : null
      };
      /* v1.78: di dalam exe, coba mesin native Rust dulu (8 laporan umur exp
         dihitung host, identik hasilnya - uji golden-vector); null -> mesin JS. */
      var out = null;
      try { out = (CP && CP.processExpdateHost) ? await CP.processExpdateHost(inp, { log: log, prog: prog }) : null; } catch (eH) { throw eH; }
      if (!out) out = CORE.expRun(inp, { log: log, prog: prog });"#;

fn main() {
    let check_only = std::env::args().any(|a| a == "--check");
    let path = target_source();
    let source = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("apply-bridges: GAGAL membaca {}: {}", path.display(), e);
            std::process::exit(2);
        }
    };
    let html = match bli::frontend::html_from_source(&source) {
        Some(h) => h.to_string(),
        None => {
            eprintln!(
                "apply-bridges: GAGAL - penanda string mentah tidak ketemu di {}",
                path.display()
            );
            std::process::exit(2);
        }
    };
    if html.contains(MARKER) {
        println!("apply-bridges: jembatan sudah teraplikasi - tidak ada perubahan.");
        std::process::exit(0);
    }

    // (jangkar, pengganti, label)
    let api_new = format!("{}{}", BRIDGE, API_ANCHOR);
    let edits: Vec<(&str, String, &str)> = vec![
        (API_ANCHOR, api_new, "jembatan host (3 fungsi) di CORE CONVERT"),
        (KKSO_OLD, KKSO_NEW.to_string(), "kksoStart: native-dulu"),
        (DD_OLD, DD_NEW.to_string(), "cpDdStart: native-dulu"),
        (EXP_OLD, EXP_NEW.to_string(), "expStart: native-dulu"),
    ];

    let mut ok = true;
    for (old, _new, label) in &edits {
        let n = html.matches(old).count();
        if n != 1 {
            println!(
                "apply-bridges: GAGAL - jangkar '{}' ketemu {}x (harus 1x).",
                label, n
            );
            println!("  index.html mungkin sudah berubah - perbarui jangkar di skrip ini.");
            ok = false;
        }
    }
    if !ok {
        std::process::exit(2);
    }
    if check_only {
        println!("apply-bridges: siap diterapkan (4 suntingan, jangkar OK).");
        std::process::exit(0);
    }
    let mut html = html;
    for (old, new, label) in &edits {
        html = html.replacen(old, new.as_str(), 1);
        println!("apply-bridges: teraplikasi - {}", label);
    }
    let new_source = match bli::frontend::replace_html_in_source(&source, &html) {
        Some(s) => s,
        None => {
            eprintln!("apply-bridges: GAGAL menyusun ulang {}", path.display());
            std::process::exit(2);
        }
    };
    if let Err(e) = std::fs::write(&path, &new_source) {
        eprintln!("apply-bridges: GAGAL menulis {}: {}", path.display(), e);
        std::process::exit(2);
    }
    println!(
        "apply-bridges: selesai - frontend bawaan di src/frontend.rs kini berjembatan native v1.78."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jangkar_konsisten_dengan_port_python() {
        // Jangkar pemanggilan harus persis seperti port Python lama —
        // dijaga agar perilaku tetap identik.
        assert!(KKSO_OLD.contains("CORE.kksoRun(inp,"));
        assert!(DD_OLD.contains("process(text, f.name);"));
        assert!(EXP_OLD.contains("CORE.expRun({"));
        assert!(API_ANCHOR.contains("AKHIR CORE CONVERT"));
        assert!(BRIDGE.contains("api.processKksoHost = async function"));
        assert!(BRIDGE.contains("api.processDpdHost = async function"));
        assert!(BRIDGE.contains("api.processExpdateHost = async function"));
    }
}
