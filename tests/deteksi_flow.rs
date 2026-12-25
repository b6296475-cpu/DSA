// Uji integrasi DETEKSI APLIKASI PENDUKUNG (v1.86) + PEMASANGAN OTOMATIS
// (v1.87).
//
// v1.99 — dua laporan pengguna yang diuji di file ini:
//   * "setiap update notife tersebut muncul terus padahal sudah
//     tersimpan di komputer riwayatnya" -> uji
//     uji_deteksi_notif_sekali_lintas_pembaruan: kurangBaru kosong
//     setelah ack, TETAP kosong setelah simulasi PEMBARUAN APLIKASI
//     (deteksi ulang terjadi tetapi daftar "sudah dilaporkan" dibawa),
//     dan hanya alat BARU yang kurang yang memunculkan notif lagi.
//   * "install paksa ... tidak mau menginstal otomatis" -> host kini
//     menyalakan pemasangan otomatis SETIAP pembacaan status (dulu hanya
//     saat deteksi baru); jalur Linux tetap menolak /api/deteksi/pasang
//     dengan jelas (PasangWindowsSaja).
//
// Permintaan pengguna (v1.86): "tambahkan deteksi yang bisa memberi notif
// yang dimana mendeteksi apk" pendukung yang dibutuhkan program seperti
// rust, codejs atau semacamnya, saat dijalankan simpan deteksi pada
// komputer agar mendeteksi sekali saja jika sudah dideteksi tidak usah.
// tujuannya agar program tidak korup/error saat dijalankan."
//
// Permintaan lanjutan (v1.87): "UJI DULU PROGRAM YANG ADA DI REPO LALU
// SESUAIKAN DI REPO TERSEBUT MEMAKAI APA SAJA BARU SESUAIKAN PADA FITUR
// DETEKSI, DAN PADA SAAT DETEKSI ADA YANG BELUM TERPASANG PROGRAM
// OTOMATIS MEMASANGKANNYA":
//   * daftar alat kini SESUAI KEBUTUHAN REPO (hasil menguji programnya):
//     WebView2 (wajib), Rust/cargo, Git — Node.js TIDAK dipakai repo.
//   v1.88: + Visual C++ Redistributable (x64) — penyedia VCRUNTIME140.dll
//   (laporan pengguna: galat "VCRUNTIME140.dll was not found" di PC tanpa
//   pendukung; Bli.exe kini CRT-statis dan item ini opsional).
//   * pemasangan otomatis berjalan di Windows; di server uji Linux
//     (/api/deteksi/pasang) harus menolak dengan pesan jelas, bukan
//     macet/panik.
//
// Yang diuji terhadap server uji nyata (binari Bli mode Linux):
//   1. POST /api/deteksi/status -> 200 + daftar 4 alat dengan field
//      utuh + field baru pasangOtomatis/memasang; flag baru=true.
//   2. File simpanan deteksi.json DIBUAT di sebelah config.json.
//   3. Panggilan kedua -> baru=false (HASIL DARI SIMPANAN — "sekali saja")
//      dengan isi yang sama.
//   4. paksa=true -> deteksi dijalankan ulang (tombol CEK ULANG).
//   5. Simpanan versi aplikasi LAMA tidak dipakai -> deteksi ulang.
//   6. /api/deteksi/pasang di Linux -> 400 PasangWindowsSaja (tidak macet).
//   7. /api/deteksi/pasang dengan id tak dikenal -> 400.
//   8. (v1.99) kurangBaru + /api/deteksi/ack: notif sekali saja, TIDAK
//      muncul lagi setelah pembaruan aplikasi (lihat uji
//      uji_deteksi_notif_sekali_lintas_pembaruan).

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
    // v1.87: daftar alat SESUAI KEBUTUHAN REPO — WebView2, Rust, Git;
    // v1.88: + Visual C++ Redistributable (x64).
    // Node.js TIDAK dipakai repo mana pun.
    let ids = id_alat(&j1);
    for wajib in ["webview2", "vcredist", "rust", "git"] {
        pf.cek(
            ids.iter().any(|i| i == wajib),
            &format!("alat '{}' ada di daftar", wajib),
            &format!("alat '{}' TIDAK ada di daftar", wajib),
        );
    }
    pf.cek(
        ids.len() == 4,
        &format!("tepat 4 alat sesuai kebutuhan repo ({:?})", ids),
        &format!("jumlah alat salah: {:?} (Node.js seharusnya hilang)", ids),
    );
    pf.cek(
        !ids.iter().any(|i| i == "nodejs"),
        "Node.js tidak dideteksi (repo tidak memakainya)",
        "Node.js masih terdeteksi — daftar belum disesuaikan",
    );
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
    // field baru v1.87: pasangOtomatis (boolean) + memasang (objek)
    pf.cek(
        j1["pasangOtomatis"].is_boolean(),
        "field pasangOtomatis boolean",
        &format!("pasangOtomatis bukan boolean: {}", j1["pasangOtomatis"]),
    );
    pf.cek(
        j1["memasang"].is_object(),
        "field memasang objek (status pemasangan otomatis)",
        &format!("memasang bukan objek: {}", j1["memasang"]),
    );
    // v1.99: field kurangBaru (array id alat kurang yang belum pernah
    // dilaporkan — dasar "notif sekali saja")
    pf.cek(
        j1["kurangBaru"].is_array(),
        "field kurangBaru array (v1.99)",
        &format!("kurangBaru bukan array: {}", j1["kurangBaru"]),
    );
    pf.cek(
        j1["memasang"].as_object().map(|m| m.is_empty()) == Some(true),
        "di Linux tidak ada pemasangan otomatis yang dinyalakan",
        "pemasangan otomatis ikut menyala di Linux (seharusnya tidak)",
    );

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
        "hasil deteksi baru lengkap (4 alat, tanpa Node.js)",
        &format!("hasil deteksi baru tidak lengkap: {:?}", ids),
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

#[test]
fn uji_deteksi_pasang_endpoint() {
    let mut pf = PassFail::new();
    let mut srv = Server::spawn("deteksipasang", &[]);

    // 1. id tak dikenal -> 400, bukan crash
    let r = srv.jpost("deteksi/pasang", r#"{"id":"nodejs"}"#);
    pf.cek(
        r.status == 400,
        "id tak dikenal ditolak 400 (Node.js memang bukan alat repo)",
        &format!("id tak dikenal: {} {}", r.status, r.text()),
    );

    // 2. di server uji Linux: pemasangan otomatis tidak didukung —
    // harus menolak dengan pesan jelas (400 PasangWindowsSaja), bukan
    // macet / menjalankan apa pun.
    // (Saat cargo test berjalan di Windows, endpoint ini akan benar-benar
    // menyalakan pemasangan — uji ini khusus jalur CI Linux.)
    if !cfg!(windows) {
        for id in ["webview2", "vcredist", "rust", "git"] {
            let r = srv.jpost("deteksi/pasang", &format!("{{\"id\":\"{}\"}}", id));
            pf.cek(
                r.status == 400 && r.ada("PasangWindowsSaja"),
                &format!("pasang '{}' di Linux -> 400 PasangWindowsSaja", id),
                &format!("pasang '{}' di Linux: {} {}", id, r.status, r.text()),
            );
        }
        // tidak ada pemasangan yang ikut menyala
        let r = srv.jpost("deteksi/status", "{}");
        let j = r.json();
        pf.cek(
            j["memasang"].as_object().map(|m| m.is_empty()) == Some(true),
            "tetap tidak ada pemasangan otomatis di Linux",
            &format!("memasang terisi: {}", j["memasang"]),
        );
    }

    srv.henti();
    pf.cek(pf.ringkas(), "SEMUA LULUS", "ADA GAGAL");
}

/// v1.99: uji end-to-end perbaikan "setiap update notif muncul terus
/// padahal riwayat sudah tersimpan di komputer":
/// 1. simpanan versi sekarang dengan rust & git KURANG, belum pernah
///    dilaporkan -> kurangBaru = [rust, git] (notif layak tampil SEKALI);
/// 2. /api/deteksi/ack (frontend menandai spanduk sudah dibaca) ->
///    tersimpan di deteksi.json;
/// 3. pembukaan berikutnya -> kurangBaru KOSONG (notif diam);
/// 4. SIMULASI PEMBARUAN APLIKASI (simpanan versi lama -> deteksi ulang)
///    -> kurangBaru TETAP KOSONG — notif tidak muncul lagi setelah update;
/// 5. alat BARU hilang -> notif muncul sekali lagi (hanya untuk yang baru);
/// 6. ack dengan id tak dikenal -> 200, tidak menyimpan sampah.
#[test]
fn uji_deteksi_notif_sekali_lintas_pembaruan() {
    let mut pf = PassFail::new();
    let mut srv = Server::spawn("deteksilintas", &[]);

    // versi aplikasi server uji (untuk menulis simpanan palsu yang sah)
    let r1 = srv.jpost("deteksi/status", "{}");
    pf.cek(r1.status == 200, "status 200", &format!("status {}", r1.status));
    let j1 = r1.json();
    let versi = j1["versiApp"].as_str().unwrap_or("").to_string();
    pf.cek(!versi.is_empty(), "versiApp terisi", "versiApp kosong");

    // helper: tulis simpanan (versi, daftar dilaporkan, rust & git KURANG)
    let tulis_simpanan = |versi: &str, dilaporkan: &[&str]| {
        let dil: Vec<String> = dilaporkan.iter().map(|s| s.to_string()).collect();
        let j = serde_json::json!({
            "versi_app": versi,
            "waktu": "2026-12-25 00:00:00",
            "alat": [
                {"id":"webview2","nama":"WebView2 Runtime","ada":true,"versi":"131.0","wajib":true,"keterangan":"k"},
                {"id":"vcredist","nama":"Visual C++ Redistributable (x64)","ada":true,"versi":"14.40","wajib":false,"keterangan":"k"},
                {"id":"rust","nama":"Rust (cargo)","ada":false,"versi":"","wajib":false,"keterangan":"k"},
                {"id":"git","nama":"Git","ada":false,"versi":"","wajib":false,"keterangan":"k"}
            ],
            "dilaporkan": dil
        });
        std::fs::write(srv.test_dir.join("deteksi.json"), j.to_string()).unwrap();
    };

    // 1. rust & git kurang, belum dilaporkan -> notif layak tampil SEKALI
    tulis_simpanan(&versi, &[]);
    let r2 = srv.jpost("deteksi/status", "{}");
    let j2 = r2.json();
    pf.cek(
        j2["baru"].as_bool() == Some(false),
        "hasil dari simpanan (baru=false)",
        "baru != false padahal simpanan sah",
    );
    let kb2 = j2["kurangBaru"].as_array().cloned().unwrap_or_default();
    let ada_rust = kb2.iter().any(|v| v == "rust");
    let ada_git = kb2.iter().any(|v| v == "git");
    pf.cek(
        ada_rust && ada_git && kb2.len() == 2,
        "kurangBaru = rust & git (notif tampil sekali)",
        &format!("kurangBaru salah: {}", j2["kurangBaru"]),
    );

    // 2. ack — frontend menandai "spanduk sudah dibaca"
    let ra = srv.jpost("deteksi/ack", r#"{"ids":["rust","git"]}"#);
    pf.cek(ra.status == 200, "deteksi/ack 200", &format!("ack: {} {}", ra.status, ra.text()));
    let teks = std::fs::read_to_string(srv.test_dir.join("deteksi.json")).unwrap();
    let sv: serde_json::Value = serde_json::from_str(&teks).unwrap_or(serde_json::Value::Null);
    let dil = sv["dilaporkan"].as_array().cloned().unwrap_or_default();
    pf.cek(
        dil.iter().any(|v| v == "rust") && dil.iter().any(|v| v == "git"),
        "dilaporkan rust & git tersimpan di deteksi.json",
        &format!("dilaporkan salah: {:?}", dil),
    );

    // 3. pembukaan berikutnya: kurangBaru KOSONG -> spanduk DIAM
    let r3 = srv.jpost("deteksi/status", "{}");
    let j3 = r3.json();
    pf.cek(
        j3["kurangBaru"].as_array().map(|a| a.is_empty()) == Some(true),
        "pembukaan berikutnya: notif TIDAK muncul lagi",
        &format!("kurangBaru: {}", j3["kurangBaru"]),
    );

    // 4. SIMULASI PEMBARUAN APLIKASI: simpanan dari versi lama -> deteksi
    //    diulang (baru=true) TETAPI dilaporkan dibawa -> kurangBaru tetap
    //    KOSONG — inilah bug "setiap update notif muncul terus" yang
    //    diperbaiki. (Di CI Linux rust & git benar-benar terpasang ->
    //    tidak kurang; di PC pengguna tanpa rust/git -> dilaporkan tetap
    //    dibawa. Keduanya: tidak ada notif baru.)
    tulis_simpanan("0.0.1", &["rust", "git"]);
    let r4 = srv.jpost("deteksi/status", "{}");
    let j4 = r4.json();
    pf.cek(
        j4["baru"].as_bool() == Some(true),
        "versi beda -> deteksi ulang (baru=true)",
        "simpanan versi lama ikut dipakai",
    );
    pf.cek(
        j4["kurangBaru"].as_array().map(|a| a.is_empty()) == Some(true),
        "SETELAH PEMBARUAN notif TIDAK muncul lagi (bug diperbaiki)",
        &format!("kurangBaru: {}", j4["kurangBaru"]),
    );

    // 5. alat BARU hilang (git, belum pernah dilaporkan) -> notif muncul
    //    sekali lagi HANYA untuk yang baru
    tulis_simpanan(&versi, &["rust"]);
    let r5 = srv.jpost("deteksi/status", "{}");
    let j5 = r5.json();
    let kb5 = j5["kurangBaru"].as_array().cloned().unwrap_or_default();
    pf.cek(
        kb5.len() == 1 && kb5.iter().any(|v| v == "git"),
        "alat BARU kurang (git) -> notif sekali lagi",
        &format!("kurangBaru salah: {}", j5["kurangBaru"]),
    );

    // 6. ack id tak dikenal / kosong -> tetap 200, tidak crash
    let rb = srv.jpost("deteksi/ack", r#"{"ids":["hantu","","  "]}"#);
    pf.cek(rb.status == 200, "ack id tak dikenal tetap 200", &format!("ack: {}", rb.status));
    let teks = std::fs::read_to_string(srv.test_dir.join("deteksi.json")).unwrap();
    pf.cek(!teks.contains("hantu"), "id tak dikenal tidak tersimpan", "id tak dikenal tersimpan");

    srv.henti();
    pf.cek(pf.ringkas(), "SEMUA LULUS", "ADA GAGAL");
}
