// Uji alur PERSETUJUAN PEMBARUAN lewat TOMBOL TELEGRAM (v1.83→v1.87):
//   status, gerbang per-PERAN (operator wajib persetujuan tombol; admin
//   bebas tanpa persetujuan), konfigurasi khusus admin (operator ditolak
//   403 AdminOnly; mengubah konfigurasi yang sudah aktif tetap wajib
//   persetujuan tombol APPROVE), sekali-pakai, jeda anti-spam, pemasangan
//   pakai persetujuan sah, dan rollback yang tetap bebas (jalur pemulihan
//   darurat).
//
// v1.87: TIDAK ADA LAGI input kode OTP — permintaan pemilik: "UNTUK OTP
// JANGAN DIBUAT INPUT, BUAT PESAN PADA TELEGRAM HANYA TOMBOL APPROVE/
// REJECT". Alur yang diuji mengikuti pesan nyata: permintaan ->
// status "pending" (menunggu tombol) -> tombol APPROVE ditekan ->
// pemasangan jalan; tombol REJECT -> ditolak.
//
// Server uji dijalankan dengan BLI_OTP_TEST_CODE=424242 dan
// BLI_OTP_TEST_INTERVAL_MS=0 — mode khusus uji otomatis: id permintaan
// deterministik, pengiriman Telegram DILEWATI, dan tombol ditekan lewat
// endpoint /api/otp/test-keputusan (jalur internal yang sama persis
// dengan callback Telegram asli — lihat src/otp.rs).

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

    println!("== A. status awal: persetujuan nonaktif ==");
    let r = srv.jpost("otp/status", "{}");
    let j = r.json();
    pf.cek(
        j["enabled"] == json!(false) && j["pending"] == json!(false) && j["status"].is_null(),
        &format!("awal nonaktif + tanpa permintaan ({})", r.text()),
        &format!("OTP awal: {}", r.text()),
    );

    println!("== B. apply tanpa persetujuan saat NONAKTIF => tetap bebas (kompatibel) ==");
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.json()["status"] == json!("none"),
        "apply bebas (belum dikonfigurasi)",
        &format!("apply saat nonaktif: {}", r.text()),
    );

    println!("== C. minta persetujuan saat belum dikonfigurasi => 400 ==");
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.status == 400,
        "request tanpa konfigurasi ditolak",
        &format!("request tanpa konfigurasi: {} {}", r.status, r.text()),
    );

    println!("== C2. test-keputusan tanpa permintaan aktif => ditolak ==");
    let r = srv.jpost("otp/test-keputusan", r#"{"keputusan":"approve"}"#);
    pf.cek(
        r.status == 404 || r.status == 403,
        "test-keputusan tanpa permintaan ditolak",
        &format!("test-keputusan tanpa permintaan: {} {}", r.status, r.text()),
    );

    println!("== D. konfigurasi oleh OPERATOR => 403 AdminOnly (khusus admin) ==");
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:AAHfakeTokenUjiRahasia","chatId":"-100999","role":"operator"}"#,
    );
    pf.cek(
        r.status == 403 && r.ada("AdminOnly"),
        "operator ditolak dari pengaturan",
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
        &format!("persetujuan aktif ({})", t),
        &format!("persetujuan tidak aktif: {}", t),
    );
    pf.cek(
        !t.contains("AAHfakeTokenUjiRahasia"),
        "token bot tidak bocor di balasan",
        "TOKEN BOT BOCOR di balasan!",
    );

    println!("== G. status: aktif + token tertutup + memuat field tombol baru ==");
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
    pf.cek(
        t.contains("\"status\":null"),
        "status permintaan null saat belum ada",
        &format!("status permintaan: {}", t),
    );

    println!("== H. apply TANPA persetujuan oleh OPERATOR saat aktif => 403 OtpRequired ==");
    let r = srv.jpost("update/apply", r#"{"role":"operator"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpRequired"),
        "apply operator tanpa persetujuan ditolak 403",
        &format!("apply operator tanpa persetujuan: {} {}", r.status, r.text()),
    );

    println!("== I. apply oleh ADMIN tanpa persetujuan saat aktif => TERPASANG ==");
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
        "admin memasang pembaruan TANPA persetujuan (paket v3.10)",
        &format!("apply admin tanpa persetujuan: {}", r.text()),
    );

    println!("== J. admin bisa memasang lagi tanpa persetujuan (paket v3.11) ==");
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
        "admin bebas memasang berulang tanpa persetujuan",
        &format!("apply admin kedua: {}", r.text()),
    );

    println!("== K. permintaan operator (mode uji) => terbit + requestId, 300 detik ==");
    let r = srv.jpost(
        "otp/request",
        r#"{"user":"budi (operator)","fromVersion":"v3.11","toVersion":"v3.12"}"#,
    );
    let j = r.json();
    pf.cek(
        j["ok"] == json!(true)
            && j["via"] == json!("test")
            && j["requestId"] == json!("424242")
            && j["expiresInSeconds"] == json!(300),
        &format!("permintaan terbit + id ({})", r.text()),
        &format!("request: {}", r.text()),
    );
    let r = srv.jpost("otp/status", "{}");
    let t = r.text();
    let j = r.json();
    // secondsLeft bergantung waktu nyata (bisa 299/298 saat mesin lambat) —
    // rentang 295..=300 seperti v1.86.
    let sl = j.pointer("/secondsLeft").and_then(|v| v.as_u64()).unwrap_or(0);
    pf.cek(
        j["pending"] == json!(true)
            && j["status"] == json!("pending")
            && j["requestId"] == json!("424242")
            && (295..=300).contains(&sl),
        "status: pending + menunggu tombol ~300 detik",
        &format!("status pending: {}", t),
    );

    println!("== L. apply operator saat MASIH MENUNGGU tombol => 403 OtpPending ==");
    buat_zip(
        &srv.test_dir.join("paket-v3.12.zip"),
        &[("paket-v3.12/index.html", html_v("v3.12"))],
    );
    std::fs::copy(srv.test_dir.join("paket-v3.12.zip"), upd.join("paket-v3.12.zip")).unwrap();
    let r = srv.jpost("update/apply", r#"{"role":"operator"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpPending"),
        "apply saat menunggu tombol ditolak 403 OtpPending",
        &format!("apply saat pending: {} {}", r.status, r.text()),
    );

    println!("== M. tombol APPROVE ditekan (simulasi Telegram) => status approved ==");
    let r = srv.jpost("otp/test-keputusan", r#"{"keputusan":"approve"}"#);
    let j = r.json();
    pf.cek(
        j["ok"] == json!(true) && j["status"] == json!("approved"),
        &format!("tombol APPROVE tercatat ({})", r.text()),
        &format!("tombol APPROVE: {}", r.text()),
    );
    let r = srv.jpost("otp/status", "{}");
    let j = r.json();
    pf.cek(
        j["pending"] == json!(true) && j["status"] == json!("approved"),
        "status kini approved (pembaruan boleh dipasang)",
        &format!("status setelah approve: {}", r.text()),
    );

    println!("== N. apply operator SETELAH approve + paket v3.12 => terpasang ==");
    let r = srv.jpost("update/apply", r#"{"role":"operator"}"#);
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed") && j["newVersion"] == json!("v3.12"),
        "operator memasang setelah tombol APPROVE (paket v3.12)",
        &format!("pasang operator setelah approve: {}", r.text()),
    );

    println!("== O. persetujuan terpakai sekali — apply lagi => 403 OtpRequired ==");
    buat_zip(
        &srv.test_dir.join("paket-v3.13.zip"),
        &[("paket-v3.13/index.html", html_v("v3.13"))],
    );
    std::fs::copy(srv.test_dir.join("paket-v3.13.zip"), upd.join("paket-v3.13.zip")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let r = srv.jpost("update/apply", r#"{"role":"operator"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpRequired"),
        "persetujuan otomatis hangus setelah terpakai (v3.13 tertunda)",
        &format!("persetujuan terpakai masih lolos: {} {}", r.status, r.text()),
    );

    println!("== P. tombol REJECT ditekan => apply ditolak 403 OtpRejected ==");
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.json()["ok"] == json!(true),
        "permintaan baru terbit",
        &format!("permintaan baru: {}", r.text()),
    );
    let r = srv.jpost("otp/test-keputusan", r#"{"keputusan":"reject"}"#);
    let j = r.json();
    pf.cek(
        j["ok"] == json!(true) && j["status"] == json!("rejected"),
        &format!("tombol REJECT tercatat ({})", r.text()),
        &format!("tombol REJECT: {}", r.text()),
    );
    let r = srv.jpost("update/apply", r#"{"role":"operator"}"#);
    pf.cek(
        r.status == 403 && r.ada("OtpRejected"),
        "pembaruan DITOLAK pemilik lewat tombol REJECT",
        &format!("apply setelah reject: {} {}", r.status, r.text()),
    );

    println!("== Q. mengubah konfigurasi yang AKTIF: operator & tanpa-approve ditolak ==");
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
    // oleh admin tapi belum ada persetujuan approve => 403 OtpRequired
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:TokenBaru456","chatId":"-100888","role":"admin"}"#,
    );
    pf.cek(
        r.status == 403 && r.ada("OtpRequired"),
        "admin mengubah konfigurasi aktif tanpa persetujuan ditolak",
        &format!("ubah konfig tanpa persetujuan: {} {}", r.status, r.text()),
    );
    // minta persetujuan baru (jeda uji = 0) lalu APPROVE, baru ubah
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.json()["ok"] == json!(true),
        "permintaan persetujuan utk ubah konfigurasi terbit",
        &format!("permintaan: {}", r.text()),
    );
    let r = srv.jpost("otp/test-keputusan", r#"{"keputusan":"approve"}"#);
    pf.cek(
        r.json()["ok"] == json!(true),
        "tombol APPROVE ditekan untuk ubah konfigurasi",
        &format!("approve: {}", r.text()),
    );
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"123456789:TokenBaru456","chatId":"-100888","role":"admin"}"#,
    );
    pf.cek(
        r.json()["enabled"] == json!(true),
        &format!("ubah konfigurasi dengan persetujuan sah ({})", r.text()),
        &format!("ubah konfigurasi dengan persetujuan: {}", r.text()),
    );
    let r = srv.jpost("otp/status", "{}");
    pf.cek(
        r.ada("-100888"),
        "chat id baru tersimpan",
        &format!("chat id baru: {}", r.text()),
    );

    println!("== R. rollback TETAP tanpa persetujuan (jalur pemulihan darurat) ==");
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
        &format!("rollback tanpa persetujuan jalan ({})", nama_str),
        &format!("rollback: {} {}", r.status, r.text()),
    );

    println!("== S. nonaktifkan oleh admin (dengan persetujuan) => apply bebas lagi ==");
    let r = srv.jpost("otp/request", "{}");
    pf.cek(
        r.json()["ok"] == json!(true),
        "permintaan terbit untuk nonaktifkan",
        &format!("permintaan: {}", r.text()),
    );
    let r = srv.jpost("otp/test-keputusan", r#"{"keputusan":"approve"}"#);
    pf.cek(
        r.json()["ok"] == json!(true),
        "tombol APPROVE ditekan untuk nonaktifkan",
        &format!("approve: {}", r.text()),
    );
    let r = srv.jpost(
        "otp/config",
        r#"{"botToken":"","chatId":"","role":"admin"}"#,
    );
    pf.cek(
        r.json()["enabled"] == json!(false),
        &format!("persetujuan dinonaktifkan ({})", r.text()),
        &format!("nonaktif: {}", r.text()),
    );
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.status == 200 && r.json()["status"] == json!("installed"),
        "apply kini bebas tanpa persetujuan (paket v3.13 tertunda terpasang)",
        &format!("apply setelah nonaktif: {} {}", r.status, r.text()),
    );

    assert!(pf.ringkas(), "ada uji persetujuan yang gagal");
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

    assert!(pf.ringkas(), "ada uji jeda persetujuan yang gagal");
}
