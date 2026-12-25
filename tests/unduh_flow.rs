// Uji alur UNDUH PAKET PEMBARUAN DARI GITHUB SISI HOST (v1.96).
//
// BUG yang diuji (laporan pemilik, v1.95): jendela versi menampilkan
// "TERSEDIA pembaruan 1.95" tetapi pemasangan ditolak — "Bli-update.zip:
// versi sama dengan yang sedang aktif (v1.94)" — karena zip yang diunduh
// dari CDN masih lama sementara VERSION.txt sudah baru.
//
// Karena unduhan kini terjadi DI HOST (update::download_update), seluruh
// jaringan diarahkan ke server TIRUAN (tiny_http di 127.0.0.1) lewat
// variabel lingkungan BLI_GH_API_BASE / BLI_GH_RAW_BASE. Server tiruan
// meniru:
//   GET /repos/u/r                    -> {"default_branch":"main"} (atau 403)
//   GET /repos/u/r/commits/main       -> {"sha":"<SHA>"}
//   GET /u/r/<SHA>/dist/VERSION.txt   -> nomor versi (bisa atur per uji)
//   GET /u/r/<SHA>/dist/Bli-update.zip-> paket zip (bisa atur per uji)
//   GET /u/r/HEAD/dist/Bli-update.zip -> paket zip jalur CADANGAN
//
// Kasus uji:
//   1. unduh sukses -> paket tervalidasi + tertulis di update\ ->
//      apply terpasang -> versi aktif berubah.
//   2. zip BASI (VERSION.txt 9.9, zip v1.96) -> 400 "belum konsisten",
//      update\ tetap bersih (paket basi tidak pernah dipasang).
//   3. zip sama dgn versi aktif / lebih lama -> 400 "tidak lebih baru".
//   4. paket lama di update\ DIGANTI oleh unduhan baru; sisa .npbtmp
//      dibersihkan.
//   5. repo tidak dikenali -> 400 tanpa menyentuh jaringan.
//   6. repo 404 (bukan publik) -> 400 dengan keterangan repo PUBLIC.

mod common;

use common::Server;
use std::io::Write;

/// SHA palsu yang stabil sepanjang uji (40 hex).
const SHA: &str = "abc123def4567890abc123def4567890abcdef12";

fn html_v(v: &str) -> Vec<u8> {
    format!(
        "<!DOCTYPE html><html><head><meta name=\"npb-version\" content=\"{}\"></head><body>UJI {}</body></html>",
        v, v
    )
    .into_bytes()
}

/// Buat paket zip DI MEMORI (index.html + aset pengganjal ukuran).
fn buat_zip(entri: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    // Stored (tanpa kompresi): aset pengganjal 2000 byte 'x' tidak boleh
    // menyusut jadi puluhan byte (Deflated) atau zip jatuh di bawah
    // ambang ukuran unduhan 1000 byte.
    let opts: zip::write::SimpleFileOptions =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (nama, data) in entri {
        w.start_file(nama.to_string(), opts)
            .unwrap_or_else(|e| panic!("gagal menambah entri {}: {}", nama, e));
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// Konfigurasi jawaban server GitHub tiruan.
struct Tiruan {
    /// isi dist/VERSION.txt di commit SHA
    versi_txt: String,
    /// isi dist/Bli-update.zip di commit SHA
    zip: Vec<u8>,
    /// bila true: /repos/u/r menjawab 404 (repo tidak publik)
    repo_404: bool,
    /// bila true: /repos/u/r menjawab 403 (batas laju api.github.com habis)
    repo_403: bool,
    /// bila true: zip (SHA) menjawab 404
    zip_404: bool,
    /// isi dist/Bli-update.zip pada jalur cadangan raw/HEAD
    zip_head: Vec<u8>,
}

/// Jalankan server tiruan GitHub; kembalikan portnya. Thread hidup selama
/// proses uji (berhenti sendiri saat proses uji selesai).
fn jalankan_tiruan(cfg: Tiruan) -> u16 {
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", 0)).expect("gagal memilih port tiruan");
    let port = listener.local_addr().unwrap().port();
    let server =
        tiny_http::Server::from_listener(listener, None).expect("gagal jalan server tiruan");
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().split('?').next().unwrap_or("").to_string();
            let (status, data, ct): (u16, Vec<u8>, &str) = if url == "/repos/u/r" {
                if cfg.repo_404 {
                    (
                        404,
                        b"{\"message\":\"Not Found\"}".to_vec(),
                        "application/json",
                    )
                } else if cfg.repo_403 {
                    (
                        403,
                        br#"{"message":"API rate limit exceeded"}"#.to_vec(),
                        "application/json",
                    )
                } else {
                    (
                        200,
                        br#"{"default_branch":"main"}"#.to_vec(),
                        "application/json",
                    )
                }
            } else if url == "/repos/u/r/commits/main" {
                (
                    200,
                    format!("{{\"sha\":\"{}\"}}", SHA).into_bytes(),
                    "application/json",
                )
            } else if url == format!("/u/r/{}/dist/VERSION.txt", SHA) {
                (200, cfg.versi_txt.clone().into_bytes(), "text/plain")
            } else if url == format!("/u/r/{}/dist/Bli-update.zip", SHA) {
                if cfg.zip_404 {
                    (404, b"404: Not Found".to_vec(), "text/plain")
                } else {
                    (200, cfg.zip.clone(), "application/zip")
                }
            } else if url == "/u/r/HEAD/dist/Bli-update.zip" {
                if cfg.zip_head.is_empty() {
                    (404, b"404: Not Found".to_vec(), "text/plain")
                } else {
                    (200, cfg.zip_head.clone(), "application/zip")
                }
            } else {
                (404, b"404: Not Found".to_vec(), "text/plain")
            };
            let mut resp = tiny_http::Response::from_data(data).with_status_code(status);
            if let Ok(h) = tiny_http::Header::from_bytes(b"Content-Type".as_ref(), ct.as_bytes()) {
                resp = resp.with_header(h);
            }
            let _ = req.respond(resp);
        }
    });
    port
}

/// Spawn server uji Bli dengan alamat GitHub diarahkan ke tiruan.
fn spawn_dengan_tiruan(tag: &str, port_tiruan: u16) -> Server {
    let api = format!("http://127.0.0.1:{}", port_tiruan);
    let raw = format!("http://127.0.0.1:{}", port_tiruan);
    Server::spawn(
        tag,
        &[
            ("BLI_GH_API_BASE", api.as_str()),
            ("BLI_GH_RAW_BASE", raw.as_str()),
        ],
    )
}

/// Daftar nama file dalam folder (urut); folder tidak ada -> kosong.
fn baca_nama(dir: &std::path::Path) -> Vec<String> {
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

fn zip_uji(versi: &str) -> Vec<u8> {
    buat_zip(&[
        ("index.html", html_v(versi)),
        // pengganjal supaya zip > 1000 byte (ambang unduhan)
        ("aset.txt", vec![b'x'; 2000]),
    ])
}

#[test]
fn uji_unduh_sukses_dan_pasang() {
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: zip_uji("v9.9"),
        repo_404: false,
        repo_403: false,
        zip_404: false,
        zip_head: Vec::new(),
    });
    let srv = spawn_dengan_tiruan("unduh-ok", port);

    // awal: belum ada paket apa pun di update\
    assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());

    // unduh (alamat boleh bentuk lengkap dengan .git)
    let r = srv.jpost(
        "update/download",
        r#"{"repo":"https://github.com/u/r.git"}"#,
    );
    assert_eq!(r.status, 200, "unduh harus berhasil: {}", r.text());
    let j = r.json();
    assert_eq!(j["ok"], serde_json::json!(true), "isi: {}", r.text());
    assert_eq!(j["version"], serde_json::json!("v9.9"));
    assert_eq!(j["via"], serde_json::json!(format!("dist/Bli-update.zip@{}", &SHA[..7])));
    assert_eq!(j["sha"], serde_json::json!(SHA));
    assert!(
        j["size"].as_u64().unwrap() > 1000,
        "ukuran zip: {}",
        r.text()
    );

    // paket sudah tertulis di update\ dan tidak ada sisa sementara
    assert!(srv.app_dir.join("update").join("Bli-update.zip").exists());
    for n in baca_nama(&srv.app_dir.join("update")) {
        assert!(!n.ends_with(".npbtmp"), "sisa sementara tertinggal: {}", n);
    }

    // pasang seperti alur asli (admin, tanpa OTP di uji ini)
    let ra = srv.jpost("update/apply", r#"{"role":"admin"}"#);
    assert_eq!(ra.status, 200);
    let ja = ra.json();
    assert_eq!(
        ja["status"],
        serde_json::json!("installed"),
        "isi: {}",
        ra.text()
    );
    assert_eq!(ja["newVersion"], serde_json::json!("v9.9"));

    // versi aktif berubah
    let rv = srv.jpost("versions", "{}");
    assert_eq!(rv.status, 200);
    assert_eq!(rv.json()["current"], serde_json::json!("v9.9"));
}

#[test]
fn uji_unduh_tolak_zip_basi() {
    // SKENARIO BUG v1.95: VERSION.txt sudah 9.9 tetapi zip di commit yang
    // sama masih v1.96 (lebih rendah/tidak naik dari versi aktif apa pun)
    // — harus DITOLAK SEBELUM menyentuh update\, bukan dipasang lalu
    // ditolak saat apply.
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: zip_uji("v1.96"),
        repo_404: false,
        repo_403: false,
        zip_404: false,
        zip_head: Vec::new(),
    });
    let srv = spawn_dengan_tiruan("unduh-basi", port);

    let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 400, "zip basi harus ditolak: {}", r.text());
    assert!(
        r.ada("belum konsisten"),
        "pesan harus menyebut inkonsistensi: {}",
        r.text()
    );
    assert!(
        r.ada("9.9") && r.ada("1.96"),
        "pesan harus menyebut kedua versi: {}",
        r.text()
    );

    // update\ tetap bersih: tidak ada paket, tidak ada sisa sementara
    assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());
    for n in baca_nama(&srv.app_dir.join("update")) {
        assert!(!n.ends_with(".npbtmp"), "sisa sementara tertinggal: {}", n);
    }
}

#[test]
fn uji_unduh_tolak_versi_tidak_naik() {
    // versi konsisten (VERSION.txt == zip) tetapi TIDAK lebih baru dari
    // versi aktif: tidak naik (v1.96 < versi aktif) dan lebih lama (v1.5).
    for (versi, tag) in [("v1.96", "tidak-naik"), ("v1.5", "lama")] {
        let port = jalankan_tiruan(Tiruan {
            versi_txt: versi.trim_start_matches('v').to_string(),
            zip: zip_uji(versi),
            repo_404: false,
            repo_403: false,
            zip_404: false,
            zip_head: Vec::new(),
        });
        let srv = spawn_dengan_tiruan(&format!("unduh-{}", tag), port);
        let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
        assert_eq!(r.status, 400, "[{}] harus ditolak: {}", tag, r.text());
        assert!(r.ada("tidak lebih baru"), "[{}] pesan: {}", tag, r.text());
        assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());
    }
}

#[test]
fn uji_unduh_ganti_paket_lama_dan_bersihkan_sisa() {
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: zip_uji("v9.9"),
        repo_404: false,
        repo_403: false,
        zip_404: false,
        zip_head: Vec::new(),
    });
    let srv = spawn_dengan_tiruan("unduh-ganti", port);

    // sisa keadaan kotor: paket lama + berkas sementara menggantung
    let udir = srv.app_dir.join("update");
    std::fs::create_dir_all(&udir).unwrap();
    std::fs::write(udir.join("Bli-update.zip"), b"paket-lama-tidak-sah").unwrap();
    std::fs::write(udir.join("unduh-20250101-000000.npbtmp"), b"sisa-lama").unwrap();

    let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 200, "unduh harus berhasil: {}", r.text());

    // paket lama DIGANTI (ukuran = zip baru, bukan 23 byte paket lama)
    let meta = std::fs::metadata(udir.join("Bli-update.zip")).unwrap();
    assert!(
        meta.len() > 1000,
        "paket lama tidak terganti ({} byte)",
        meta.len()
    );
    // sisa sementara hilang
    for n in baca_nama(&udir) {
        assert!(!n.ends_with(".npbtmp"), "sisa sementara tertinggal: {}", n);
    }
}

#[test]
fn uji_unduh_repo_tidak_dikenali() {
    // alamat jahil ditolak SEBELUM menyentuh jaringan (tidak perlu tiruan)
    let srv = Server::spawn("unduh-jahil", &[]);
    for jahat in [
        "",
        "repo-saja",
        "a/b/c d",
        "../dst",
        "https://github.com/satu",
    ] {
        let body = format!("{{\"repo\":{}}}", serde_json::json!(jahat));
        let r = srv.jpost("update/download", &body);
        assert_eq!(r.status, 400, "[{:?}] harus ditolak: {}", jahat, r.text());
        assert!(r.ada("tidak dikenali"), "[{:?}] pesan: {}", jahat, r.text());
    }
    assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());
}

#[test]
fn uji_unduh_repo_tidak_publik() {
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: zip_uji("v9.9"),
        repo_404: true,
        repo_403: false,
        zip_404: false,
        zip_head: Vec::new(),
    });
    let srv = spawn_dengan_tiruan("unduh-404", port);

    let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 400, "repo 404 harus ditolak: {}", r.text());
    assert!(
        r.ada("PUBLIC"),
        "pesan harus menyebut syarat PUBLIC: {}",
        r.text()
    );
    assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());
}

#[test]
fn uji_unduh_paket_zip_tidak_ada() {
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: Vec::new(),
        repo_404: false,
        repo_403: false,
        zip_404: true,
        zip_head: Vec::new(),
    });
    let srv = spawn_dengan_tiruan("unduh-zip404", port);

    let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 400, "zip hilang harus ditolak: {}", r.text());
    assert!(r.ada("paket zip tidak ditemukan"), "pesan: {}", r.text());
    assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());
}

#[test]
fn uji_unduh_cadangan_saat_api_dibatasi() {
    // api.github.com menjawab 403 (batas laju IP habis — kasus nyata pada
    // IP bersama/CGNAT) -> jalur utama gagal, CADANGAN raw/HEAD dipakai.
    // Paket HEAD (v9.8) lebih baru dari versi aktif -> diterima.
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: zip_uji("v9.9"),
        repo_404: false,
        repo_403: true,
        zip_404: false,
        zip_head: zip_uji("v9.8"),
    });
    let srv = spawn_dengan_tiruan("unduh-cadangan", port);

    let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 200, "jalur cadangan harus berhasil: {}", r.text());
    let j = r.json();
    assert_eq!(j["version"], serde_json::json!("v9.8"), "isi: {}", r.text());
    assert_eq!(j["via"], serde_json::json!("dist/Bli-update.zip@HEAD"));
    assert!(srv.app_dir.join("update").join("Bli-update.zip").exists());
}

#[test]
fn uji_unduh_cadangan_tolak_zip_basi() {
    // api.github.com dibatasi DAN paket HEAD sama dengan versi aktif —
    // cadangan juga menolak; pesan menjelaskan versi tidak naik.
    let port = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        zip: zip_uji("v9.9"),
        repo_404: false,
        repo_403: true,
        zip_404: false,
        zip_head: zip_uji("v1.96"),
    });
    let srv = spawn_dengan_tiruan("unduh-cadangan-basi", port);

    let r = srv.jpost("update/download", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 400, "zip basi harus tetap ditolak: {}", r.text());
    assert!(r.ada("tidak lebih baru"), "pesan: {}", r.text());
    assert!(!srv.app_dir.join("update").join("Bli-update.zip").exists());
    for n in baca_nama(&srv.app_dir.join("update")) {
        assert!(!n.ends_with(".npbtmp"), "sisa sementara tertinggal: {}", n);
    }
}
