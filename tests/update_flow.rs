// Uji alur PEMBARUAN MENYELURUH Bli:
//   index.html + semua file pendukung (aset, data) + penggantian host exe,
//   lengkap dengan penyajian statis, manifest, rollback, dan transaksi aman.
// Port Rust (v1.81) dari test-update.sh — paket ZIP dibangun lewat crate
// zip (pengganti perintah `zip`), tanpa curl/sha256sum.

mod common;

use common::{PassFail, Server};
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn html_v(v: &str) -> Vec<u8> {
    format!(
        "<!DOCTYPE html><html><head><meta name=\"npb-version\" content=\"{}\"></head><body>UJI {}</body></html>",
        v, v
    )
    .into_bytes()
}

fn buat_zip(path: &Path, entri: &[(&str, Vec<u8>)]) {
    let f = std::fs::File::create(path).expect("gagal membuat zip");
    let mut w = zip::ZipWriter::new(f);
    let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (nama, data) in entri {
        w.start_file(nama.to_string(), opts)
            .unwrap_or_else(|e| panic!("gagal menambah entri {}: {}", nama, e));
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
}

fn baca_nama(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Menjaga exe host kembali ke kondisi asli walau uji gagal di tengah
/// (lebih tahan-banting daripada skrip shell lama yang membandingkan hash).
struct ExeGuard {
    path: PathBuf,
    asli: Vec<u8>,
}

impl ExeGuard {
    fn baru(path: &Path) -> ExeGuard {
        ExeGuard {
            path: path.to_path_buf(),
            asli: std::fs::read(path).expect("gagal membaca exe host"),
        }
    }
}

impl Drop for ExeGuard {
    fn drop(&mut self) {
        if let Ok(kini) = std::fs::read(&self.path) {
            if kini != self.asli {
                let _ = std::fs::write(&self.path, &self.asli);
            }
        }
    }
}

#[test]
fn uji_pembaruan_menyeluruh() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("update", &[]);
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_Bli"));
    let _guard = ExeGuard::baru(&exe);
    let exe_asli = std::fs::read(&exe).unwrap();
    let appdir = &srv.app_dir;

    // v1.76: versi bawaan exe dicatat dinamis (uji tidak terkunci angka versi)
    let r = srv.jpost("versions", "{}");
    let v0 = r.json()["builtin"].as_str().unwrap_or("").to_string();
    pf.cek(
        !v0.is_empty(),
        &format!("versi bawaan exe: {}", v0),
        "versi bawaan tidak terbaca",
    );

    println!("== A. paket ZIP menyeluruh: index.html + aset + file data ==");
    let upd = appdir.join("update");
    std::fs::create_dir_all(&upd).unwrap();
    let mut mzx = vec![b'M', b'Z'];
    mzx.extend(std::iter::repeat(b'X').take(300));
    buat_zip(
        &srv.test_dir.join("paket-v2.50.zip"),
        &[
            ("paket-v2.50/index.html", html_v("v2.50")),
            (
                "paket-v2.50/aset/app.js",
                b"console.log(\"aset baru v2.50\");".to_vec(),
            ),
            (
                "paket-v2.50/data/info.txt",
                b"berkas fs pendukung v2.50".to_vec(),
            ),
            ("paket-v2.50/__MACOSX/x", b"sampah".to_vec()),
        ],
    );
    std::fs::copy(srv.test_dir.join("paket-v2.50.zip"), upd.join("paket-v2.50.zip")).unwrap();
    let r = srv.jpost("update/apply", "{}");
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed") && j["newVersion"] == json!("v2.50"),
        &format!("paket v2.50 terpasang ({})", r.text()),
        &format!("paket v2.50: {}", r.text()),
    );
    pf.cek(
        appdir.join("index.html").is_file(),
        "index.html custom terpasang",
        "index.html custom tidak ada",
    );
    pf.cek(
        appdir.join("aset").join("app.js").is_file(),
        "aset/app.js terpasang",
        "aset/app.js tidak terpasang",
    );
    pf.cek(
        appdir.join("data").join("info.txt").is_file(),
        "data/info.txt (file pendukung) terpasang",
        "data/info.txt tidak terpasang",
    );
    pf.cek(
        appdir.join("installed-files.json").is_file(),
        "manifest installed-files.json ada",
        "manifest tidak ada",
    );

    println!("== B. penyajian statis file hasil pembaruan ==");
    let r = srv.get("/aset/app.js");
    pf.cek(
        r.text() == "console.log(\"aset baru v2.50\");",
        "GET /aset/app.js tersaji benar",
        &format!("GET /aset/app.js: {}", r.text()),
    );
    let ct = r.header("Content-Type").unwrap_or("").to_string();
    pf.cek(
        ct.contains("javascript"),
        &format!("content-type js ({})", ct),
        &format!("content-type: {}", ct),
    );
    let r = srv.get("/data/info.txt");
    pf.cek(
        r.text() == "berkas fs pendukung v2.50",
        "GET /data/info.txt tersaji",
        &format!("GET /data/info.txt: {}", r.text()),
    );
    let r = srv.get("/tidak-ada.png");
    pf.cek(
        r.status == 404,
        "file tak ada -> 404",
        &format!("404 salah: {}", r.status),
    );
    let r = srv.get("/rute/tanpa-ekstensi");
    pf.cek(
        r.ada("v2.50"),
        "fallback SPA (rute tanpa ekstensi) -> halaman utama",
        "fallback SPA gagal",
    );

    println!("== C. berkas sistem host tidak disajikan ==");
    for p in ["/installed-files.json", "/error-log.txt", "/Bli.exe", "/update/paket.zip"] {
        let r = srv.get(p);
        pf.cek(
            r.status == 404,
            &format!("{} -> 404 (terlindungi)", p),
            &format!("{} -> {} (harusnya 404)", p, r.status),
        );
    }

    println!("== D. penggantian host exe lewat paket (menyeluruh sampai host) ==");
    std::thread::sleep(Duration::from_millis(1100)); // stempel waktu cadangan beda
    buat_zip(
        &srv.test_dir.join("ganti-host.zip"),
        &[("index.html", html_v("v2.60")), ("Bli", mzx.clone())],
    );
    std::fs::copy(srv.test_dir.join("ganti-host.zip"), upd.join("ganti-host.zip")).unwrap();
    let r = srv.jpost("update/apply", "{}");
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed") && j["exeUpdated"] == json!(true),
        &format!("paket v2.60 + exe terpasang ({})", r.text()),
        &format!("ganti exe: {}", r.text()),
    );
    let sekarang = std::fs::read(&exe).unwrap_or_default();
    pf.cek(
        sekarang.len() >= 2 && sekarang[..2] == [b'M', b'Z'],
        "host exe di tempat asli TERGANTI (MZ)",
        "exe tidak terganti",
    );
    let r = srv.jpost("versions", "{}");
    let t = r.text();
    pf.cek(
        t.contains("\"current\":\"v2.60\""),
        "versi aktif v2.60",
        &format!("versi: {}", t),
    );

    println!("== E. exe palsu (bukan MZ) ditolak ==");
    std::thread::sleep(Duration::from_millis(1100));
    buat_zip(
        &srv.test_dir.join("busuk.zip"),
        &[
            ("index.html", html_v("v2.70")),
            ("Bli", b"ini bukan exe sama sekali".to_vec()),
        ],
    );
    std::fs::copy(srv.test_dir.join("busuk.zip"), upd.join("busuk.zip")).unwrap();
    let r = srv.jpost("update/apply", "{}");
    let t = r.text();
    pf.cek(
        t.contains("\"status\":\"rejected\"") && t.contains("MZ"),
        &format!("exe palsu ditolak ({})", t),
        &format!("exe palsu: {}", t),
    );
    let r = srv.jpost("versions", "{}");
    let t = r.text();
    pf.cek(
        t.contains("\"current\":\"v2.60\""),
        "versi tetap v2.60 (ditolak tidak mengubah)",
        &format!("versi berubah: {}", t),
    );

    println!("== F. rollback menyeluruh: pulihkan SEMUA file + exe ==");
    // cadangan TERBARU = kondisi v2.50 (sebelum pemasangan ganti-host)
    let nama = baca_nama(&appdir.join("backup"))
        .into_iter()
        .filter(|n| n.starts_with("app-"))
        .max()
        .unwrap_or_default();
    let r = srv.jpost("rollback", &format!("{{\"name\":\"{}\"}}", nama));
    pf.cek(
        r.text() == "{}",
        &format!("rollback ke {}", nama),
        &format!("rollback: {}", r.text()),
    );
    let r = srv.jpost("versions", "{}");
    let t = r.text();
    pf.cek(
        t.contains("\"current\":\"v2.50\""),
        "versi kembali v2.50",
        &format!("versi setelah rollback: {}", t),
    );
    pf.cek(
        appdir.join("aset").join("app.js").is_file(),
        "aset/app.js dipulihkan",
        "aset hilang setelah rollback",
    );
    pf.cek(
        appdir.join("data").join("info.txt").is_file(),
        "data/info.txt dipulihkan",
        "data hilang setelah rollback",
    );
    let exe_sesudah = std::fs::read(&exe).unwrap_or_default();
    pf.cek(
        exe_sesudah == exe_asli,
        "host exe ASLI dipulihkan (isi identik)",
        "exe belum kembali ke asli",
    );

    println!("== G. rollback ke bawaan exe: semua file pembaruan dibersihkan ==");
    let r = srv.jpost("rollback", r#"{"name":"__bawaan__"}"#);
    pf.cek(
        r.text() == "{}",
        "rollback bawaan",
        &format!("rollback bawaan: {}", r.text()),
    );
    pf.cek(
        !appdir.join("index.html").exists(),
        "index.html custom dihapus",
        "index.html masih ada",
    );
    pf.cek(
        !appdir.join("aset").join("app.js").exists(),
        "aset dibersihkan",
        "aset masih ada",
    );
    pf.cek(
        !appdir.join("installed-files.json").exists(),
        "manifest dibersihkan",
        "manifest masih ada",
    );
    let r = srv.jpost("versions", "{}");
    let t = r.text();
    pf.cek(
        t.contains(&format!("\"current\":\"{}\"", v0)),
        &format!("versi bawaan {} aktif", v0),
        &format!("versi: {} (harusnya bawaan {})", t, v0),
    );
    let r = srv.get("/");
    pf.cek(
        r.ada("npb-version"),
        "halaman bawaan tersaji",
        "halaman bawaan gagal",
    );

    assert!(pf.ringkas(), "ada uji pembaruan yang gagal");
}
