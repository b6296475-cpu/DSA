// Uji alur CEK PEMBARUAN TANPA UNDUH — POST /api/update/check (v1.98).
//
// Latar: pemilik berkali-kali kena masalah "aplikasi tidak mendeteksi
// versi terbaru" — sebelum v1.98 pengguna harus membuka jendela versi dan
// menekan tombol CEK PEMBARUAN GITHUB secara manual. Kini halaman memeriksa
// otomatis saat aplikasi dibuka (senyap) lewat endpoint ini, dan tombol
// manual pun memakai jalur yang sama. Jalur persis seperti unduhan v1.96:
//   UTAMA    api.github.com/repos/u/r + /commits/main -> SHA ->
//            raw/{SHA}/dist/VERSION.txt (per-SHA unik, tanpa cache CDN)
//   CADANGAN raw/HEAD/dist/VERSION.txt (tanpa api.github.com — bebas
//            batas laju 60 permintaan/jam per IP)
//
// Server GitHub TIRUAN (tiny_http di 127.0.0.1) lewat variabel lingkungan
// BLI_GH_API_BASE / BLI_GH_RAW_BASE. Isi VERSION.txt dapat DIUBAH KAPAN
// SAAT (Arc<Mutex<Tiruan>>) sehingga uji "versi sama dengan aktif" bisa
// mengambil nomor versi aktif dari endpoint /api/versions lalu menaruhnya
// di repo tiruan — tidak bergantung nomor versi keras di teks uji.
//
// Kasus uji:
//   1. versi repo LEBIH BARU (9.9) -> ok:true newer:true via @SHA.
//   2. versi repo SAMA dengan aktif dan LEBIH LAMA (1.0) -> newer:false.
//   3. alamat repo tidak sah -> 400 ok:false tanpa menyentuh jaringan.
//   4. api.github.com menjawab 403 (batas laju) -> jalur cadangan
//      raw/HEAD terpakai (via @HEAD + catatan menyebut cadangan).
//   5. repo 404 (bukan publik) -> 400 dengan pesan syarat PUBLIC.

mod common;

use common::Server;
use std::sync::{Arc, Mutex};

/// SHA palsu yang stabil sepanjang uji (40 hex).
const SHA: &str = "abc123def4567890abc123def4567890abcdef12";

/// Konfigurasi server GitHub tiruan — dibagikan ke thread tiruan lewat
/// Arc<Mutex<..>> supaya uji bisa mengubah isi VERSION.txt setelah server
/// uji Bli jalan (dipakai uji "versi sama dengan aktif").
#[derive(Clone, Default)]
struct Tiruan {
    /// isi dist/VERSION.txt pada commit SHA (jalur utama)
    versi_txt: String,
    /// isi dist/VERSION.txt pada raw/HEAD (jalur cadangan)
    versi_head: String,
    /// true: /repos/u/r menjawab 404 (repo tidak publik)
    repo_404: bool,
    /// true: /repos/u/r menjawab 403 (batas laju api.github.com habis)
    repo_403: bool,
}

/// Jalankan server tiruan GitHub; kembalikan (port, pegangan konfigurasi
/// yang bisa diubah saat uji berjalan). Thread hidup selama proses uji.
fn jalankan_tiruan(cfg: Tiruan) -> (u16, Arc<Mutex<Tiruan>>) {
    let shared = Arc::new(Mutex::new(cfg));
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", 0)).expect("gagal memilih port tiruan");
    let port = listener.local_addr().unwrap().port();
    let server =
        tiny_http::Server::from_listener(listener, None).expect("gagal jalan server tiruan");
    let peg = Arc::clone(&shared);
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().split('?').next().unwrap_or("").to_string();
            let c = peg.lock().unwrap().clone();
            let (status, data, ct): (u16, Vec<u8>, &str) = if url == "/repos/u/r" {
                if c.repo_404 {
                    (404, b"{\"message\":\"Not Found\"}".to_vec(), "application/json")
                } else if c.repo_403 {
                    (
                        403,
                        br#"{"message":"API rate limit exceeded"}"#.to_vec(),
                        "application/json",
                    )
                } else {
                    (200, br#"{"default_branch":"main"}"#.to_vec(), "application/json")
                }
            } else if url == "/repos/u/r/commits/main" {
                (
                    200,
                    format!("{{\"sha\":\"{}\"}}", SHA).into_bytes(),
                    "application/json",
                )
            } else if url == format!("/u/r/{}/dist/VERSION.txt", SHA) {
                (200, c.versi_txt.clone().into_bytes(), "text/plain")
            } else if url == "/u/r/HEAD/dist/VERSION.txt" {
                (200, c.versi_head.clone().into_bytes(), "text/plain")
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
    (port, shared)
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

#[test]
fn uji_cek_pembaruan_lebih_baru() {
    let (port, _peg) = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        ..Default::default()
    });
    let srv = spawn_dengan_tiruan("cek-baru", port);

    // versi aktif saat ini (bawaan exe) untuk pembanding
    let rv = srv.jpost("versions", "{}");
    assert_eq!(rv.status, 200, "versions harus berhasil: {}", rv.text());
    let aktif = rv.json()["current"].as_str().unwrap_or("").to_string();
    assert!(aktif.starts_with('v'), "versi aktif harus berawalan v: {}", aktif);

    // cek pembaruan: repo 9.9 -> lebih baru
    let r = srv.jpost("update/check", r#"{"repo":"https://github.com/u/r.git"}"#);
    assert_eq!(r.status, 200, "cek harus berhasil: {}", r.text());
    let j = r.json();
    assert_eq!(j["ok"], serde_json::json!(true), "isi: {}", r.text());
    assert_eq!(j["repoVersion"], serde_json::json!("9.9"), "isi: {}", r.text());
    assert_eq!(j["newer"], serde_json::json!(true), "isi: {}", r.text());
    assert_eq!(j["current"], serde_json::json!(aktif), "isi: {}", r.text());
    let via = j["via"].as_str().unwrap_or("");
    assert!(
        via.contains("dist/VERSION.txt@") && via.contains(&SHA[..7]),
        "via harus SHA-pinned, dapat: {}",
        via
    );
    // jalur utama sukses -> tidak ada catatan cadangan
    assert!(
        j.get("catatan").is_none(),
        "jalur utama tidak boleh ada catatan: {}",
        r.text()
    );
}

#[test]
fn uji_cek_pembaruan_sama_dan_lebih_lama() {
    let (port, peg) = jalankan_tiruan(Tiruan {
        versi_txt: "9.9".into(),
        ..Default::default()
    });
    let srv = spawn_dengan_tiruan("cek-sama", port);

    // ambil versi aktif dari host, lalu taruh angka yang SAMA di repo
    // tiruan — dinamis supaya uji tidak rusak saat nomor versi naik.
    let rv = srv.jpost("versions", "{}");
    let aktif = rv.json()["current"].as_str().unwrap_or("").to_string();
    let sama = aktif.trim_start_matches('v').to_string();
    assert!(!sama.is_empty(), "versi aktif kosong: {:?}", aktif);
    peg.lock().unwrap().versi_txt = sama.clone();

    let r = srv.jpost("update/check", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 200, "isi: {}", r.text());
    let j = r.json();
    assert_eq!(j["ok"], serde_json::json!(true), "isi: {}", r.text());
    assert_eq!(
        j["repoVersion"],
        serde_json::json!(sama),
        "isi: {}",
        r.text()
    );
    assert_eq!(
        j["newer"],
        serde_json::json!(false),
        "versi sama dengan aktif tidak boleh disebut lebih baru: {}",
        r.text()
    );

    // versi LEBIH LAMA juga bukan pembaruan
    peg.lock().unwrap().versi_txt = "1.0".into();
    let r = srv.jpost("update/check", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 200, "isi: {}", r.text());
    assert_eq!(
        r.json()["newer"],
        serde_json::json!(false),
        "versi lama bukan pembaruan: {}",
        r.text()
    );
}

#[test]
fn uji_cek_repo_tidak_sah() {
    let (port, _peg) = jalankan_tiruan(Tiruan::default());
    let srv = spawn_dengan_tiruan("cek-jahil", port);

    // alamat yang tidak dikenali -> 400 tanpa menyentuh jaringan
    let r = srv.jpost("update/check", r#"{"repo":"bukan alamat repo"}"#);
    assert_eq!(r.status, 400, "repo jahil harus 400: {}", r.text());
    assert_eq!(r.json()["ok"], serde_json::json!(false), "isi: {}", r.text());
    assert!(
        r.ada("tidak dikenali"),
        "pesan harus menjelaskan bentuk alamat: {}",
        r.text()
    );

    // repo kosong juga ditolak
    let r = srv.jpost("update/check", r#"{"repo":""}"#);
    assert_eq!(r.status, 400, "repo kosong harus 400: {}", r.text());
}

#[test]
fn uji_cek_jalur_cadangan_raw_head() {
    // api.github.com dibatasi (403) -> versi dibaca dari raw/HEAD
    let (port, _peg) = jalankan_tiruan(Tiruan {
        versi_head: "9.8".into(),
        repo_403: true,
        ..Default::default()
    });
    let srv = spawn_dengan_tiruan("cek-cadangan", port);

    let r = srv.jpost("update/check", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 200, "cadangan harus berhasil: {}", r.text());
    let j = r.json();
    assert_eq!(j["ok"], serde_json::json!(true), "isi: {}", r.text());
    assert_eq!(j["repoVersion"], serde_json::json!("9.8"), "isi: {}", r.text());
    assert_eq!(j["newer"], serde_json::json!(true), "isi: {}", r.text());
    let via = j["via"].as_str().unwrap_or("");
    assert!(
        via.ends_with("@HEAD"),
        "via jalur cadangan harus @HEAD, dapat: {}",
        via
    );
    assert!(
        j["catatan"].as_str().unwrap_or("").contains("cadangan"),
        "catatan harus menyebut jalur cadangan: {}",
        r.text()
    );
}

#[test]
fn uji_cek_repo_tidak_publik() {
    let (port, _peg) = jalankan_tiruan(Tiruan {
        repo_404: true,
        ..Default::default()
    });
    let srv = spawn_dengan_tiruan("cek-404", port);

    let r = srv.jpost("update/check", r#"{"repo":"u/r"}"#);
    assert_eq!(r.status, 400, "repo 404 harus 400: {}", r.text());
    assert_eq!(r.json()["ok"], serde_json::json!(false), "isi: {}", r.text());
    assert!(
        r.ada("PUBLIC"),
        "pesan harus menyebut syarat repo PUBLIC: {}",
        r.text()
    );
}
