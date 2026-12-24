// Uji alur OTP TELEGRAM untuk PERSETUJUAN PEMBARUAN (v1.83/v1.84):
//   status, gerbang per-PERAN (operator wajib OTP; admin bebas tanpa OTP),
//   konfigurasi khusus admin (operator ditolak 403 AdminOnly; mengubah
//   konfigurasi yang sudah aktif tetap wajib OTP), sekali-pakai, jeda
//   anti-spam, pemasangan pakai kode sah, dan rollback yang tetap bebas
//   (jalur pemulihan darurat).
//
// Server uji dijalankan dengan BLI_OTP_TEST_CODE=424242 dan
// BLI_OTP_TEST_INTERVAL_MS=0 — mode khusus uji otomatis: kode OTP
// deterministik dan pengiriman Telegram DILEWATI (lihat src/otp.rs).

mod common;

use common::{PassFail, Server};
use serde_json::json;
use std::io::Write;
use std::path::Path;

fn html_v(v: &str) -> Vec<u8> {
    format!(
        "<!DOCTYPE html><html><head><meta name=\"npb-version\" content=\"{}\"></head><body>OTP {}</body></html>",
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

#[test]
fn uji_otp_persetujuan_pembaruan() {
    let mut pf = PassFail::new();
    let srv = Server::spawn(
        "otp",
        &[("BLI_OTP_TEST_CODE", "424242"), ("BLI_OTP_TEST_INTERVAL_MS", "0")],
    );
    let appdir = &srv.app_dir;

    println!("== A. status awal: OTP nonaktif ==");
    let r = srv.jpost("otp/status", "{}");
    let j = r.json();
    pf.cek(
        j["enabled"] == json!(false) && j["pending"] == json!(false),
        &format!("OTP awal nonaktif ({})", r.text()),
        &format!("OTP awal: {}", r.text()),
    );

    println!("== B. apply tanpa OTP saat OTP NONAKTIF => tetap bebas (kompatibel) ==");
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.json()["status"] == json!("none"),
        "apply tanpa OTP bebas (belum dikonfigurasi)",
        &format!("apply saat nonaktif: {}", r.text()),
    );

    println!("== C. minta OTP saat belum dikonfigurasi => 400 ==");
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.status == 400,
        "request tanpa konfigurasi ditolak",
        &format!("request tanpa konfigurasi: {} {}", r.status, r.text()),
    );

    println!("== D. konfigurasi oleh OPERATOR => 403 AdminOnly (khusus admin) ==");
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:AAHfakeTokenUjiRahasia","chatId":"-100999","role":"operator"}"#,
    );
    pf.cek(
        r.status == 403 && r.ada("AdminOnly"),
        "operator ditolak dari pengaturan OTP",
        &format!("config oleh operator: {} {}", r.status, r.text()),
    );

    println!("== E. uji kirim oleh OPERATOR => 403 AdminOnly ==");
    let r = srv.jpost("otp/test", r#"{"role":"operator"}"#);
    pf.cek(
        r.status == 403 && r.ada("AdminOnly"),
        "operator ditolak dari uji kirim",
        &format!("test oleh operator: {} {}", r.status, r.text()),
    );

    println!("== F. konfigurasi pertama oleh ADMIN: bebas, token TIDAK dibalas utuh ==");
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:AAHfakeTokenUjiRahasia","chatId":"-100999","role":"admin"}"#,
    );
    let t = r.text();
    let j = r.json();
    pf.cek(
        j["enabled"] == json!(true),
        &format!("OTP aktif ({})", t),
        &format!("OTP tidak aktif: {}", t),
    );
    pf.cek(
        !t.contains("AAHfakeTokenUjiRahasia"),
        "token bot tidak bocor di balasan",
        "TOKEN BOT BOCOR di balasan!",
    );
    pf.cek(
        t.contains("-100999"),
        "chat id dibalas apa adanya",
        &format!("chat id: {}", t),
    );

    println!("== G. status: aktif + token tertutup + pending kosong ==");
    let r = srv.jpost("otp/status", "{}");
    let t = r.text();
    pf.cek(
        t.contains("\"enabled\":true"),
        "status: enabled=true",
        &format!("status: {}", t),
    );
    pf.cek(
        t.contains("123456789:") && !t.contains("AAHfakeTokenUjiRahasia"),
        "status memuat token tertutup",
        &format!("status token: {}", t),
    );

    println!("== H. apply TANPA OTP oleh OPERATOR saat aktif => 403 OtpRequired ==");
    let r = srv.jpost("update/apply", r#"{"role":"operator"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpRequired"),
        "apply operator tanpa OTP ditolak 403",
        &format!("apply operator tanpa OTP: {} {}", r.status, r.text()),
    );

    println!("== I. apply oleh ADMIN tanpa OTP saat aktif => TERPASANG (v1.84) ==");
    let upd = appdir.join("update");
    std::fs::create_dir_all(&upd).unwrap();
    buat_zip(
        &srv.test_dir.join("paket-v3.10.zip"),
        &[("paket-v3.10/index.html", html_v("v3.10"))],
    );
    std::fs::copy(srv.test_dir.join("paket-v3.10.zip"), upd.join("paket-v3.10.zip")).unwrap();
    let r = srv.jpost("update/apply", r#"{"role":"admin"}"#);
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed") && j["newVersion"] == json!("v3.10"),
        "admin memasang pembaruan TANPA OTP (paket v3.10)",
        &format!("apply admin tanpa OTP: {}", r.text()),
    );

    println!("== J. admin bisa memasang lagi tanpa OTP (paket v3.11) ==");
    buat_zip(
        &srv.test_dir.join("paket-v3.11.zip"),
        &[("paket-v3.11/index.html", html_v("v3.11"))],
    );
    std::fs::copy(srv.test_dir.join("paket-v3.11.zip"), upd.join("paket-v3.11.zip")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let r = srv.jpost("update/apply", r#"{"role":"admin"}"#);
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed") && j["newVersion"] == json!("v3.11"),
        "admin bebas memasang berulang tanpa OTP",
        &format!("apply admin kedua: {}", r.text()),
    );

    println!("== K. minta OTP (operator) => terbit (mode uji), 300 detik ==");
    let r = srv.jpost(
        "otp/request",
        r#"{"user":"budi (operator)","fromVersion":"v3.11","toVersion":"v3.12"}"#,
    );
    let j = r.json();
    pf.cek(
        j["ok"] == json!(true) && j["via"] == json!("test") && j["expiresInSeconds"] == json!(300),
        &format!("OTP terbit ({})", r.text()),
        &format!("request OTP: {}", r.text()),
    );
    let r = srv.jpost("otp/status", "{}");
    let t = r.text();
    // v1.86: secondsLeft bergantung waktu nyata (bisa 299/298 bila mesin
    // lambat) — asersi ketat "300" membuat uji ini goyah (flaky) saat
    // seluruh suite berjalan paralel; kini rentang 295..=300.
    let sl = r
        .json()
        .pointer("/secondsLeft")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    pf.cek(
        t.contains("\"pending\":true") && (295..=300).contains(&sl),
        "status: OTP pending ~300 detik",
        &format!("status pending: {}", t),
    );

    println!("== L. apply operator OTP SALAH => 403 OtpInvalid ==");
    let r = srv.jpost("update/apply", r#"{"role":"operator","otp":"000000"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpInvalid"),
        "OTP salah ditolak",
        &format!("OTP salah: {} {}", r.status, r.text()),
    );

    println!("== M. apply operator OTP BENAR + paket v3.12 => terpasang ==");
    buat_zip(
        &srv.test_dir.join("paket-v3.12.zip"),
        &[("paket-v3.12/index.html", html_v("v3.12"))],
    );
    std::fs::copy(srv.test_dir.join("paket-v3.12.zip"), upd.join("paket-v3.12.zip")).unwrap();
    let r = srv.jpost("update/apply", r#"{"role":"operator","otp":"424242"}"#);
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed") && j["newVersion"] == json!("v3.12"),
        "operator memasang lewat OTP sah (paket v3.12)",
        &format!("pasang operator dengan OTP: {}", r.text()),
    );

    println!("== N. kode yang sama tak bisa dipakai lagi (sekali pakai) ==");
    buat_zip(
        &srv.test_dir.join("paket-v3.13.zip"),
        &[("paket-v3.13/index.html", html_v("v3.13"))],
    );
    std::fs::copy(srv.test_dir.join("paket-v3.13.zip"), upd.join("paket-v3.13.zip")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let r = srv.jpost("update/apply", r#"{"role":"operator","otp":"424242"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpRequired"),
        "kode terpakai otomatis hangus (v3.13 tertunda)",
        &format!("kode terpakai masih lolos: {} {}", r.status, r.text()),
    );

    println!("== O. mengubah konfigurasi yang AKTIF: operator & tanpa-OTP ditolak ==");
    // oleh operator => 403 AdminOnly
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:TokenBaru456","chatId":"-100888","role":"operator"}"#,
    );
    pf.cek(
        r.status == 403 && r.ada("AdminOnly"),
        "operator ditolak dari ubah konfigurasi",
        &format!("ubah konfig oleh operator: {} {}", r.status, r.text()),
    );
    // oleh admin tapi tanpa OTP => 403 OtpRequired
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:TokenBaru456","chatId":"-100888","role":"admin"}"#,
    );
    pf.cek(
        r.status == 403 && r.ada("OtpRequired"),
        "admin mengubah konfigurasi aktif tanpa OTP ditolak",
        &format!("ubah konfig tanpa OTP: {} {}", r.status, r.text()),
    );
    // minta OTP baru (jeda uji = 0) lalu ubah dengan kode sah
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.json()["ok"] == json!(true),
        "OTP baru terbit",
        &format!("OTP baru: {}", r.text()),
    );
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:TokenBaru456","chatId":"-100888","otp":"424242","role":"admin"}"#,
    );
    pf.cek(
        r.json()["enabled"] == json!(true),
        &format!("ubah konfigurasi dengan OTP sah ({})", r.text()),
        &format!("ubah konfig dengan OTP: {}", r.text()),
    );
    let r = srv.jpost("otp/status", "{}");
    pf.cek(
        r.ada("-100888"),
        "chat id baru tersimpan",
        &format!("chat id baru: {}", r.text()),
    );

    println!("== P. rollback TETAP tanpa OTP (jalur pemulihan darurat) ==");
    let nama = std::fs::read_dir(appdir.join("backup"))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .filter(|n| n.starts_with("app-"))
                .max()
        })
        .unwrap_or_default();
    let nama_str = nama.clone().unwrap_or_default();
    let r = srv.jpost("rollback", &format!("{{\"name\":\"{}\"}}", nama_str));
    pf.cek(
        r.text() == "{}",
        &format!("rollback tanpa OTP jalan ({})", nama_str),
        &format!("rollback: {} {}", r.status, r.text()),
    );

    println!("== Q. nonaktifkan OTP oleh admin (dengan kode sah) => apply bebas lagi ==");
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.json()["ok"] == json!(true),
        "OTP terbit untuk nonaktifkan",
        &format!("OTP: {}", r.text()),
    );
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"","chatId":"","otp":"424242","role":"admin"}"#,
    );
    pf.cek(
        r.json()["enabled"] == json!(false),
        &format!("OTP dinonaktifkan ({})", r.text()),
        &format!("nonaktif: {}", r.text()),
    );
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.status == 200 && r.json()["status"] == json!("installed"),
        "apply kini bebas tanpa OTP (paket v3.13 tertunda terpasang)",
        &format!("apply setelah nonaktif: {} {}", r.status, r.text()),
    );

    assert!(pf.ringkas(), "ada uji OTP yang gagal");
}

#[test]
fn uji_otp_jeda_anti_spam() {
    let mut pf = PassFail::new();
    // jeda 5 detik: permintaan kedua dalam <5 dtk harus 429
    let srv = Server::spawn(
        "otp-jeda",
        &[("BLI_OTP_TEST_CODE", "313131"), ("BLI_OTP_TEST_INTERVAL_MS", "5000")],
    );
    srv.jpost(
        "otp/config",
        r#"{"botToken":"111:Uji","chatId":"42","role":"admin"}"#,
    );
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.json()["ok"] == json!(true),
        "permintaan pertama lolos",
        &format!("permintaan pertama: {}", r.text()),
    );
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.status == 429 && r.ada("OtpThrottled"),
        &format!("permintaan cepat ditolak 429 ({})", r.text()),
        &format!("anti-spam gagal: {} {}", r.status, r.text()),
    );

    assert!(pf.ringkas(), "ada uji jeda OTP yang gagal");
}
