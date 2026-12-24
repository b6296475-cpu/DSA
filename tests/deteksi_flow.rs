// Uji integrasi DETEKSI APLIKASI PENDUKUNG (v1.86).
//
// Permintaan pengguna: "tambahkan deteksi yang bisa memberi notif yang
// dimana mendeteksi apk" pendukung yang dibutuhkan program seperti rust,
// codejs atau semacamnya, saat dijalankan simpan deteksi pada komputer
// agar mendeteksi sekali saja jika sudah dideteksi tidak usah. Tujuannya
// agar program tidak korup/error saat dijalankan."
//
// Yang diuji terhadap server uji nyata (binari Bli mode Linux):
//   1. POST /api/deteksi/status -> 200 + daftar alat lengkap (WebView2,
//      Rust, Node.js, Git) dengan field utuh; flag baru=true (deteksi
//      baru saja dijalankan).
//   2. File simpanan deteksi.json DIBUAT di sebelah config.json.
//   3. Panggilan kedua -> baru=false (HASIL DARI SIMPANAN, deteksi tidak
//      diulang — "sekali saja") dengan isi yang sama.
//   4. paksa=true -> deteksi dijalankan ulang (tombol CEK ULANG).
//   5. Simpanan versi aplikasi LAMA tidak dipakai -> deteksi ulang
//      otomatis sekali untuk versi baru.

mod common;

use common::{PassFail, Server};

fn id_alat(j: &serde_json::Value) -> Vec<String> {
    j["alat"]
        .as_array()
        .expect("alat harus array")
        .iter()
        .map(|a| a["id"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn uji_deteksi_sekali_saja() {
    let mut pf = PassFail::new();
    let mut srv = Server::spawn("deteksi", &[]);

    // 1. panggilan pertama: deteksi baru saja dijalankan
    let r1 = srv.jpost("deteksi/status", "{}");
    pf.cek(r1.status == 200, "status 200", &format!("status {}", r1.status));
    let j1 = r1.json();
    pf.cek(j1["baru"].as_bool() == Some(true), "baru=true (deteksi dijalankan)", "baru != true");
    pf.cek(
        j1["ok"].is_boolean() && j1["lengkap"].is_boolean(),
        "ok & lengkap boolean",
        "ok/lengkap bukan boolean",
    );
    pf.cek(
        j1["versiApp"].as_str().map(|s| !s.is_empty()) == Some(true),
        "versiApp terisi",
        "versiApp kosong",
    );
    let ids = id_alat(&j1);
    for wajib in ["webview2", "rust", "nodejs", "git"] {
        pf.cek(
            ids.iter().any(|i| i == wajib),
            &format!("alat '{}' ada di daftar", wajib),
            &format!("alat '{}' TIDAK ada di daftar", wajib),
        );
    }
    // setiap alat memuat field utuh
    let alat = j1["alat"].as_array().unwrap();
    for a in alat {
        let ok = a["id"].is_string()
            && a["nama"].is_string()
            && a["ada"].is_boolean()
            && a["versi"].is_string()
            && a["wajib"].is_boolean()
            && a["keterangan"].is_string();
        pf.cek(ok, "field alat utuh", &format!("field alat kurang: {}", a));
    }

    // 2. simpanan dibuat di sebelah config (test_dir/deteksi.json)
    let path_simpanan = srv.test_dir.join("deteksi.json");
    pf.cek(
        path_simpanan.is_file(),
        "deteksi.json tersimpan di komputer",
        "deteksi.json tidak dibuat",
    );
    // isi simpanan = bentuk sah yang bisa dibaca ulang
    if let Ok(teks) = std::fs::read_to_string(&path_simpanan) {
        let s: serde_json::Value = serde_json::from_str(&teks).unwrap_or(serde_json::Value::Null);
        pf.cek(
            s["versi_app"].is_string() && s["alat"].as_array().map(|a| a.len()) == Some(4),
            "isi simpanan sah (4 alat)",
            "isi simpanan tidak sah",
        );
    }

    // 3. panggilan kedua: dari simpanan — deteksi TIDAK diulang
    let r2 = srv.jpost("deteksi/status", "{}");
    let j2 = r2.json();
    pf.cek(
        j2["baru"].as_bool() == Some(false),
        "baru=false (dari simpanan, tidak deteksi ulang)",
        "deteksi diulang padahal simpanan ada",
    );
    // hasil konsisten dengan panggilan pertama (id & status alat sama)
    let sama = j1["alat"]
        .as_array()
        .unwrap()
        .iter()
        .zip(j2["alat"].as_array().unwrap().iter())
        .all(|(a, b)| a["id"] == b["id"] && a["ada"] == b["ada"]);
    pf.cek(sama, "isi simpanan konsisten", "isi simpanan berubah");

    // 4. paksa=true -> deteksi diulang (tombol CEK ULANG)
    let r3 = srv.jpost("deteksi/status", r#"{"paksa":true}"#);
    let j3 = r3.json();
    pf.cek(
        j3["baru"].as_bool() == Some(true),
        "paksa=true -> deteksi ulang",
        "paksa=true diabaikan",
    );

    srv.henti();
    pf.cek(pf.ringkas(), "SEMUA LULUS", "ADA GAGAL");
}

#[test]
fn uji_deteksi_simpanan_versi_lama_diperbarui() {
    let mut pf = PassFail::new();
    let mut srv = Server::spawn("deteksiversi", &[]);

    // tulis simpanan PALSU dari versi aplikasi lama — harus diabaikan
    // (deteksi diulang sekali untuk versi sekarang)
    let palsu = serde_json::json!({
        "versi_app": "0.0.1",
        "waktu": "2020-01-01 00:00:00",
        "alat": [{
            "id": "webview2", "nama": "x", "ada": true, "versi": "palsu",
            "wajib": true, "keterangan": "palsu"
        }]
    })
    .to_string();
    std::fs::write(srv.test_dir.join("deteksi.json"), palsu).unwrap();

    let r = srv.jpost("deteksi/status", "{}");
    let j = r.json();
    pf.cek(
        j["baru"].as_bool() == Some(true),
        "simpanan versi lama -> deteksi ulang otomatis",
        "simpanan versi lama ikut dipakai",
    );
    let ids = id_alat(&j);
    pf.cek(
        ids.len() == 4 && ids.iter().any(|i| i == "webview2"),
        "hasil deteksi baru lengkap (4 alat)",
        "hasil deteksi baru tidak lengkap",
    );
    // simpanan kini diganti dengan versi sekarang
    let teks = std::fs::read_to_string(srv.test_dir.join("deteksi.json")).unwrap();
    let s: serde_json::Value = serde_json::from_str(&teks).unwrap_or(serde_json::Value::Null);
    pf.cek(
        s["versi_app"].as_str().map(|v| v != "0.0.1") == Some(true),
        "simpanan ditulis ulang dengan versi sekarang",
        "simpanan palsu tidak diganti",
    );

    srv.henti();
    pf.cek(pf.ringkas(), "SEMUA LULUS", "ADA GAGAL");
}
