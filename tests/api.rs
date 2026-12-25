// Uji integrasi lengkap API Bli terhadap perilaku yang diharapkan
// index.html — port Rust (v1.81) dari test-api.sh (menggantikan
// curl/jq/rg/python3 dengan std + serde_json; jumlah & isi pemeriksaan
// sama persis).

mod common;

use common::{http, PassFail, Server};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(nama: &str) -> Value {
    let p = root().join("tests").join("fixtures").join(nama);
    let raw = std::fs::read_to_string(&p).unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn skenario(fx: &str, nama: &str) -> Value {
    fixture(fx)
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"].as_str() == Some(nama))
        .cloned()
        .expect("skenario golden tidak ketemu")
}

/// Versi pembaruan uji yang SELALU lebih tinggi dari `v` (minor + 1,
/// numerik per segmen — v1.99 -> v1.100). Dinamis sejak v1.99: nomor
/// keras membuat uji basi setiap kali versi aplikasi naik (paket uji
/// "v1.99" ditolak "versi sama" saat aplikasi sudah v1.99).
fn versi_naik(v: &str) -> String {
    let angka: Vec<&str> = v
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .split('.')
        .collect();
    let major: u64 = angka.first().and_then(|x| x.parse().ok()).unwrap_or(1);
    let minor: u64 = angka.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    format!("v{}.{}", major, minor + 1)
}

/// Ganti nilai npb-version meta di html (meniru sed skrip lama).
fn bump_versi(html: &str, baru: &str) -> String {
    let jarum = "npb-version\" content=\"";
    let mut out = String::new();
    let mut sisa = html;
    while let Some(i) = sisa.find(jarum) {
        let setelah = i + jarum.len();
        out.push_str(&sisa[..setelah]);
        let ekor = &sisa[setelah..];
        match ekor.find('"') {
            Some(k) => {
                out.push_str(baru);
                sisa = &ekor[k..];
            }
            None => {
                out.push_str(ekor);
                sisa = "";
                break;
            }
        }
    }
    out.push_str(sisa);
    out
}

#[test]
fn uji_api_lengkap() {
    let mut pf = PassFail::new();
    let test_dir = std::env::temp_dir().join(format!(
        "bli-api-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let app_dir = test_dir.join("app");
    let maindir = test_dir.join("maindata");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::create_dir_all(&maindir).unwrap();
    let srv = Server::spawn_di(
        "api",
        &test_dir,
        &app_dir,
        &[("BLI_TEST_PICK_DIR", maindir.to_str().unwrap())],
    );

    println!("== 1. Halaman utama ==");
    let r = srv.get("/");
    pf.cek(
        r.ada("npb-version") && r.body.len() > 100_000,
        "GET / menyajikan index.html lengkap",
        "GET /",
    );
    pf.cek(r.status == 200, "status 200", "status halaman");
    let ct = r.header("Content-Type").unwrap_or("").to_string();
    pf.cek(
        ct.contains("text/html"),
        &format!("content-type html ({})", ct),
        &format!("content-type: {}", ct),
    );

    println!("== 2. ping & focus (tanpa token) ==");
    let r = srv.get("/api/ping");
    pf.cek(
        r.ada("bli-host"),
        &format!("ping = {}", r.text()),
        &format!("ping = {}", r.text()),
    );
    let r = http(srv.port, "POST", "/api/focus", &[], b"");
    pf.cek(
        r.text() == "{}",
        &format!("focus = {}", r.text()),
        &format!("focus = {}", r.text()),
    );
    println!("== 3. Proteksi token ==");
    let r = http(
        srv.port,
        "POST",
        "/api/config",
        &[("Content-Type", "application/json")],
        b"{}",
    );
    pf.cek(
        r.status == 401,
        "tanpa token -> 401",
        &format!("tanpa token -> {}", r.status),
    );

    println!("== 4. config awal (belum ada folder) ==");
    let r = srv.jpost("config", "{}");
    pf.cek(
        r.json()["folder"] == json!("") && r.json()["available"] == json!(true),
        &format!("config kosong = {}", r.text()),
        &format!("config awal = {}", r.text()),
    );

    println!("== 5. pick src (folder aplikasi, tanpa dialog) ==");
    let r = srv.jpost("pick", r#"{"purpose":"src"}"#);
    let j = r.json();
    pf.cek(
        j["cancel"] == json!(false) && j["root"] == json!("src"),
        &format!("pick src = {}", r.text()),
        &format!("pick src = {}", r.text()),
    );

    println!("== 6. pick main (dialog tersimulasi BLI_TEST_PICK_DIR) + config tersimpan ==");
    let r = srv.jpost("pick", r#"{"purpose":"main"}"#);
    let j = r.json();
    pf.cek(
        j["cancel"] == json!(false)
            && j["root"] == json!("main")
            && j["name"] == json!("maindata"),
        &format!("pick main = {}", r.text()),
        &format!("pick main = {}", r.text()),
    );
    let r = srv.jpost("config", "{}");
    let j = r.json();
    pf.cek(
        j["folder"].as_str().map(|s| !s.is_empty()).unwrap_or(false)
            && j["name"] == json!("maindata")
            && j["available"] == json!(true),
        &format!("config setelah pilih = {}", r.text()),
        &format!("config setelah pilih = {}", r.text()),
    );
    let cfg_raw = std::fs::read_to_string(srv.test_dir.join("config.json")).unwrap_or_default();
    pf.cek(
        cfg_raw.contains("maindata"),
        "config.json tersimpan di disk",
        "config.json",
    );

    println!("== 7. fs: mkdir, touch, stat, write, read, list, remove ==");
    let r = srv.jpost("fs/mkdir", r#"{"root":"main","path":"Hasil_Proses"}"#);
    pf.cek(r.text() == "{}", &format!("mkdir = {}", r.text()), &format!("mkdir = {}", r.text()));
    let r = srv.jpost("fs/touch", r#"{"root":"main","path":"data/kosong.txt"}"#);
    pf.cek(
        r.text() == "{}",
        &format!("touch (buat folder data sekaligus) = {}", r.text()),
        &format!("touch = {}", r.text()),
    );
    let r = srv.jpost("fs/stat", r#"{"root":"main","path":"Hasil_Proses"}"#);
    let j = r.json();
    pf.cek(
        j["exists"] == json!(true) && j["kind"] == json!("directory"),
        &format!("stat folder = {}", r.text()),
        &format!("stat folder = {}", r.text()),
    );
    let r = srv.jpost("fs/stat", r#"{"root":"main","path":"tidak-ada.txt"}"#);
    pf.cek(
        r.json()["exists"] == json!(false),
        &format!("stat hilang = {}", r.text()),
        &format!("stat hilang = {}", r.text()),
    );

    // PUT fs/write dengan query param ter-encode (persis seperti jembatan NPB)
    let expected_csv = b"kolom1,kolom2\nA,1\nB,2\n";
    let mut h = srv.auth();
    h.push(("Content-Type", "text/plain".to_string()));
    let href: Vec<(&str, &str)> = h.iter().map(|(a, b)| (*a, b.as_str())).collect();
    let _ = http(
        srv.port,
        "PUT",
        "/api/fs/write?root=main&path=Hasil_Proses%2Fhasil.csv",
        &href,
        expected_csv,
    );
    let r = srv.jpost("fs/read", r#"{"root":"main","path":"Hasil_Proses/hasil.csv"}"#);
    pf.cek(
        r.body == expected_csv,
        "fs/write + fs/read isi identik",
        "write/read mismatch",
    );
    pf.cek(
        r.header("X-Mtime").map(|v| !v.is_empty()).unwrap_or(false),
        "header X-Mtime ada",
        "header X-Mtime",
    );

    let r = srv.jpost("fs/list", r#"{"root":"main","path":""}"#);
    let t = r.text();
    pf.cek(
        t.contains("Hasil_Proses") && t.contains("\"data\"") && t.contains("\"kind\":\"directory\""),
        &format!("list root = {}", &t[..t.len().min(90)]),
        &format!("list root = {}", t),
    );
    let r = srv.jpost("fs/list", r#"{"root":"main","path":"Hasil_Proses"}"#);
    let t = r.text();
    pf.cek(
        t.contains("\"name\":\"hasil.csv\"") && t.contains("\"kind\":\"file\""),
        &format!("list sub = {}", t),
        &format!("list sub = {}", t),
    );

    // tulis file berspasi + unicode
    let _ = http(
        srv.port,
        "PUT",
        &format!("/api/fs/write?root=main&path={}",
                 common::pct_encode("data/laporan penjualan desember.csv")),
        &href,
        b"tanggal,nilai",
    );
    let r = srv.jpost("fs/stat", r#"{"root":"main","path":"data/laporan penjualan desember.csv"}"#);
    pf.cek(
        r.json()["exists"] == json!(true),
        "nama file spasi+unicode",
        &format!("nama file spasi = {}", r.text()),
    );

    // remove non-recursive folder berisi -> error InvalidModificationError
    let r = srv.jpost("fs/remove", r#"{"root":"main","path":"Hasil_Proses","recursive":false}"#);
    pf.cek(
        r.ada("InvalidModificationError") && r.status == 409,
        &format!("remove non-rekursif berisi -> {}", r.status),
        &format!("remove non-rekursif = {} {}", r.status, r.text()),
    );
    let r = srv.jpost("fs/remove", r#"{"root":"main","path":"data/kosong.txt","recursive":false}"#);
    pf.cek(
        r.text() == "{}",
        &format!("remove file = {}", r.text()),
        &format!("remove file = {}", r.text()),
    );

    println!("== 8. keamanan jalur (path traversal) ==");
    let r = srv.jpost("fs/read", r#"{"root":"main","path":"../../../etc/passwd"}"#);
    pf.cek(
        r.status == 403,
        "traversal .. -> 403",
        &format!("traversal = {}", r.status),
    );
    let r = srv.jpost("fs/read", r#"{"root":"main","path":"C:\\Windows\\system32"}"#);
    pf.cek(
        r.status == 403,
        "drive absolut -> 403",
        &format!("absolut = {}", r.status),
    );
    let r = srv.jpost("fs/list", r#"{"root":"hacker","path":""}"#);
    pf.cek(
        r.status == 404,
        "root tak dikenal -> 404",
        &format!("root tak dikenal = {}", r.status),
    );

    println!("== 9. release (lupakan folder) ==");
    let r = srv.jpost("release", "{}");
    pf.cek(
        r.text() == "{}",
        &format!("release = {}", r.text()),
        &format!("release = {}", r.text()),
    );
    let r = srv.jpost("config", "{}");
    pf.cek(
        r.json()["folder"] == json!(""),
        &format!("config kosong lagi = {}", r.text()),
        &format!("config setelah release = {}", r.text()),
    );
    // pilih lagi untuk uji update berikutnya
    let _ = srv.jpost("pick", r#"{"purpose":"main"}"#);

    println!("== 10. log ==");
    let r = srv.jpost("log", r#"{"level":"warn","msg":"uji coba log"}"#);
    pf.cek(
        r.text() == "{}",
        &format!("log = {}", r.text()),
        &format!("log = {}", r.text()),
    );
    let errlog = std::fs::read_to_string(srv.app_dir.join("error-log.txt")).unwrap_or_default();
    pf.cek(
        errlog.contains("uji coba log"),
        "error-log.txt terisi",
        "error-log.txt",
    );

    println!("== 11. versions (belum ada pembaruan) ==");
    let r = srv.jpost("versions", "{}");
    let t = r.text();
    let v0 = r.json()["current"].as_str().unwrap_or("").to_string();
    pf.cek(
        t.contains("\"current\":\"v") && t.contains("\"builtin\":\"v") && t.contains("\"custom\":false") && t.contains("updateDir"),
        &format!("versions = {}...", &t[..t.len().min(120)]),
        &format!("versions = {}", t),
    );
    pf.cek(
        !v0.is_empty(),
        &format!("versi bawaan aktif tercatat: {}", v0),
        "versi bawaan tidak terbaca dari versions",
    );

    println!("== 12. update/apply: tidak ada file ==");
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.json()["status"] == json!("none"),
        &format!("apply tanpa file = {}", r.text()),
        &format!("apply tanpa file = {}", r.text()),
    );

    println!("== 13. update/apply: pasang versi baru (.html) ==");
    let upd = srv.app_dir.join("update");
    std::fs::create_dir_all(&upd).unwrap();
    // v1.82: frontend bawaan bersumber dari konstanta Rust (src/frontend.rs)
    // v1.99: versi pembaruan DINAMIS (selalu di atas versi aktif) — nomor
    // keras membuat uji basi setiap kali versi aplikasi naik.
    let html_asli = bli::frontend::INDEX_HTML.to_string();
    let v_baru = versi_naik(&v0);
    std::fs::write(
        upd.join(format!("pembaruan-{}.html", v_baru)),
        bump_versi(&html_asli, &v_baru),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let r = srv.jpost("update/apply", "{}");
    let j = r.json();
    pf.cek(
        j["status"] == json!("installed")
            && j["oldVersion"] == json!(v0)
            && j["newVersion"] == json!(v_baru),
        &format!("apply terpasang = {}", r.text()),
        &format!("apply = {}", r.text()),
    );
    let terpasang = std::fs::read_to_string(srv.app_dir.join("index.html")).unwrap_or_default();
    pf.cek(
        srv.app_dir.join("index.html").is_file() && terpasang.contains(&v_baru),
        "index.html baru aktif",
        "index.html baru",
    );
    let daftar_backup = baca_nama(&srv.app_dir.join("backup"));
    pf.cek(
        daftar_backup.iter().any(|n| n.starts_with("app-")),
        "cadangan app- dibuat",
        "cadangan app-",
    );
    pf.cek(
        daftar_backup.iter().any(|n| n.starts_with("update-terpasang-")),
        "paket update-terpasang- disalin",
        "paket terpasang",
    );
    pf.cek(
        !upd.join(format!("pembaruan-{}.html", v_baru)).exists(),
        "file pembaruan dikonsumsi",
        "file pembaruan masih ada",
    );
    let r = srv.get("/");
    pf.cek(
        r.ada(&v_baru),
        "halaman tersaji versi baru",
        "halaman masih versi lama",
    );
    let r = srv.jpost("versions", "{}");
    let j = r.json();
    pf.cek(
        j["current"] == json!(v_baru)
            && j["custom"] == json!(true)
            && j["backups"]
                .as_array()
                .map(|a| a.iter().any(|b| b["version"] == json!(v0)))
                .unwrap_or(false),
        &format!("versions setelah pasang (cadangan lama = {})", v0),
        &format!("versions setelah pasang = {}", r.text()),
    );

    println!("== 14. update/apply: versi sama ditolak ==");
    std::fs::write(
        upd.join("duplikat.html"),
        bump_versi(&html_asli, &v_baru),
    )
    .unwrap();
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.json()["status"] == json!("rejected") && r.ada("versi sama"),
        &format!("versi sama ditolak = {}", r.text()),
        &format!("versi sama = {}", r.text()),
    );
    pf.cek(
        upd.join("ditolak").join("duplikat.html").exists(),
        "file ditolak dipindah ke update/ditolak",
        "file ditolak hilang",
    );

    println!("== 15. rollback ke bawaan ==");
    let r = srv.jpost("rollback", r#"{"name":"__bawaan__"}"#);
    pf.cek(
        r.text() == "{}",
        &format!("rollback bawaan = {}", r.text()),
        &format!("rollback bawaan = {}", r.text()),
    );
    let r = srv.jpost("versions", "{}");
    let j = r.json();
    pf.cek(
        j["current"] == json!(v0) && j["custom"] == json!(false),
        &format!("kembali ke versi bawaan ({})", v0),
        &format!("versions setelah rollback = {}", r.text()),
    );

    println!("== 16. rollback ke cadangan bernama ==");
    // pilih cadangan dari versi v_baru (dibuat rollback-bawaan test 15) —
    // jangan pakai .max() polos: bandingkan teks membuat "v1-99" > "v1-100"
    // (leksikografis) sehingga salah pilih saat minor naik jadi 3 digit.
    let pola_versi = v_baru.replace('.', "-");
    let nama = baca_nama(&srv.app_dir.join("backup"))
        .into_iter()
        .filter(|n| n.starts_with("app-") && n.contains(&pola_versi))
        .max()
        .unwrap_or_default();
    let r = srv.jpost("rollback", &format!("{{\"name\":\"{}\"}}", nama));
    pf.cek(
        r.text() == "{}",
        &format!("rollback {} = {}", nama, r.text()),
        &format!("rollback {} = {}", nama, r.text()),
    );
    let r = srv.get("/");
    pf.cek(
        r.ada(&v_baru),
        "versi cadangan aktif lagi",
        "versi cadangan tidak aktif",
    );
    let r = srv.jpost("rollback", r#"{"name":"../jahat"}"#);
    pf.cek(
        r.status == 400,
        "nama cadangan jahat -> 400",
        &format!("nama jahat = {}", r.status),
    );

    println!("== 17. restart (mode uji: hanya dicatat) ==");
    let r = srv.jpost("restart", "{}");
    pf.cek(
        r.text() == "{}",
        &format!("restart = {}", r.text()),
        &format!("restart = {}", r.text()),
    );
    let errlog = std::fs::read_to_string(srv.app_dir.join("error-log.txt")).unwrap_or_default();
    pf.cek(
        errlog.contains("restart"),
        "restart tercatat di log",
        "log restart",
    );

    println!("== 18. pemangkasan cadangan (install baru memicu prune -> 3 terbaru) ==");
    for i in 1..=11 {
        let d = srv
            .app_dir
            .join("backup")
            .join(format!("app-2000010{:02}-000000-cadangan{}", i, i));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("index.html"), &terpasang).unwrap();
        std::fs::write(
            d.join("meta.json"),
            format!("{{\"version\":\"v0.{}\",\"time\":\"uji {}\"}}", i, i),
        )
        .unwrap();
    }
    let sebelum = baca_nama(&srv.app_dir.join("backup"))
        .iter()
        .filter(|n| n.starts_with("app-"))
        .count();
    let v_baru2 = versi_naik(&v_baru);
    std::fs::write(
        upd.join(format!("pembaruan-{}.html", v_baru2)),
        bump_versi(&html_asli, &v_baru2),
    )
    .unwrap();
    let r = srv.jpost("update/apply", "{}");
    pf.cek(
        r.json()["status"] == json!("installed") && r.json()["newVersion"] == json!(v_baru2),
        "pembaruan {v_baru2} terpasang",
        &format!("apply {} = {}", v_baru2, r.text()),
    );
    let sesudah = baca_nama(&srv.app_dir.join("backup"))
        .iter()
        .filter(|n| n.starts_with("app-"))
        .count();
    pf.cek(
        sesudah == 3,
        &format!("cadangan dipangkas {} -> {} (3 terbaru, v1.75+)", sebelum, sesudah),
        &format!("cadangan: {} -> {} (harus 3)", sebelum, sesudah),
    );
    let r = srv.jpost("versions", "{}");
    pf.cek(
        r.json()["current"] == json!(v_baru2),
        "versi terakhir aktif",
        &format!("versi terakhir = {}", r.text()),
    );

    println!("== 19. convert/line00 (mesin native v1.77) ==");
    let conv = json!({
        "minor": { "name": "Minor.csv", "text": "PLU,PLANOGRAM,TYPE_RAK,FRACTION,MINOR_TOKO\n0001,A-01,TDKPICK,1,3\n0002,B-02,NONRAK,2,5\n" },
        "lpp": { "name": "Lpp.csv", "text": "PLU,DESC2,PTAG,QTY_LPP\n0001,Indomie Goreng,Y,10\n0002,Chitato,Y,0\n" },
        "hrgbeli": { "name": "hrgbeli.csv", "text": "PRDCD,KDSB,FRAC\n0001,SB-01,1\n0002,SB-02,2\n" },
        "pluline00Text": null, "ketpluText": "PLU,KETERANGAN\n0001,PROMO\n",
        "tanggal": "05/12/2026", "folderName": "maindata"
    });
    // folderName salah -> fallback ke mesin JS
    let mut conv_lain = conv.clone();
    conv_lain["folderName"] = json!("folder-lain");
    let r = srv.jpost("convert/line00", &conv_lain.to_string());
    pf.cek(
        r.json()["fallback"] == json!(true),
        &format!("folder beda -> fallback = {}", r.text()),
        &format!("fallback folder beda = {}", r.text()),
    );
    // proses normal
    let r = srv.jpost("convert/line00", &conv.to_string());
    pf.cek(
        r.status == 200,
        "convert status 200",
        &format!("convert status = {}", r.status),
    );
    let t = r.text();
    pf.cek(t.contains("\"ok\":true"), "convert ok:true", "convert ok");
    pf.cek(
        t.contains("\"baris_akhir\":1"),
        "baris_akhir = 1 (filter TDKPICK)",
        "baris_akhir",
    );
    pf.cek(
        t.contains("\"prddd_filename\":\"prd05.csv\"") && t.contains("\"prddd_folder_name\":\"2612\""),
        "prddd05.csv di folder 2612",
        "nama file prddd",
    );
    pf.cek(
        t.contains("\"ket_cocok\":1"),
        "ketplu cocok 1",
        "ket_cocok",
    );
    // file benar-benar tertulis di folder data dengan BOM UTF-8 + CRLF
    let prodmast = std::fs::read(maindir.join("update").join("prodmast.csv")).unwrap_or_default();
    pf.cek(
        prodmast.len() >= 3 && &prodmast[..3] == [0xEF, 0xBB, 0xBF],
        "prodmast.csv ber-BOM UTF-8",
        "BOM prodmast",
    );
    let pm = String::from_utf8_lossy(&prodmast);
    pf.cek(
        pm.contains("0001,Indomie Goreng,A-01,TDKPICK,SB-01,Y,10"),
        "isi prodmast benar",
        "isi prodmast",
    );
    let line00 =
        std::fs::read_to_string(maindir.join("output").join("line00.csv")).unwrap_or_default();
    pf.cek(
        line00.contains("0001,Indomie Goreng,A-01,TDKPICK,SB-01,Y,10,PROMO"),
        "line00.csv berkolom keterangan",
        "isi line00",
    );
    pf.cek(
        maindir.join("output").join("2612").join("prd05.csv").is_file(),
        "copy folder YYMM ada",
        "copy YYMM",
    );
    // validasi: Lpp kosong -> 400 dengan pesan persis mesin JS
    let mut conv_kosong = conv.clone();
    conv_kosong["lpp"]["text"] = json!("PLU,DESC2\n");
    let r = srv.jpost("convert/line00", &conv_kosong.to_string());
    pf.cek(
        r.status == 400,
        "Lpp kosong -> 400",
        &format!("status Lpp kosong = {}", r.status),
    );
    pf.cek(
        r.ada("\"error\":\"Lpp.csv kosong.\""),
        "pesan error persis mesin JS",
        "pesan error",
    );
    // tanggal tidak valid -> 400
    let mut conv_tgl = conv.clone();
    conv_tgl["tanggal"] = json!("99/99/9999");
    let c = srv.jcode("convert/line00", &conv_tgl.to_string());
    pf.cek(
        c == 400,
        "tanggal tidak valid -> 400",
        &format!("tanggal tidak valid = {}", c),
    );

    println!("== 19b. convert/perubahan (mesin native v1.80) ==");
    // prdDD: prd05.csv sudah dibuat tes line00 (folder 2612); buat prd04
    // (H-1) dgn frac sama, lalu ubah frac 0002 di prd05 (2 -> 5)
    let prd05 = maindir.join("output").join("2612").join("prd05.csv");
    std::fs::copy(&prd05, maindir.join("output").join("2612").join("prd04.csv")).unwrap();
    let t = std::fs::read_to_string(&prd05).unwrap();
    let t2 = t.replace(
        "0002,Chitato,B-02,NONRAK,SB-02,Y,2,5,0",
        "0002,Chitato,B-02,NONRAK,SB-02,Y,5,5,0",
    );
    std::fs::write(&prd05, t2).unwrap();
    // folderName salah -> fallback
    let r = srv.jpost(
        "convert/perubahan",
        r#"{"modKey":"frac","tanggal":"05/12/2026","folderName":"folder-lain"}"#,
    );
    pf.cek(
        r.json()["fallback"] == json!(true),
        "perubahan folder beda -> fallback",
        &format!("perubahan fallback = {}", r.text()),
    );
    // proses frac normal
    let per = json!({
        "modKey": "frac", "tanggal": "05/12/2026", "folderName": "maindata",
        "folderMode": "auto", "minorText": "plu,deskripsi\n0002,Chitato Unggul\n",
        "minorName": "Minor.csv", "sumberDesc": {}, "sumberQty": {}, "sumberLoaded": false
    });
    let r = srv.jpost("convert/perubahan", &per.to_string());
    pf.cek(
        r.status == 200,
        "perubahan status 200",
        &format!("perubahan status = {}", r.status),
    );
    let t = r.text();
    pf.cek(t.contains("\"ok\":true"), "perubahan ok:true", "perubahan ok");
    pf.cek(
        t.contains("\"final_count\":1"),
        "perubahan final_count=1 (0002)",
        "final_count",
    );
    pf.cek(t.contains("\"plu_count\":2"), "plu_count=2", "plu_count");
    pf.cek(t.contains("\"h_col\":\"frac05\""), "h_col frac05", "h_col");
    pf.cek(
        t.contains("Perubahan Frac.csv"),
        "hasil_path ada",
        "hasil_path",
    );
    let frac = std::fs::read(maindir.join("data").join("frac.csv")).unwrap_or_default();
    pf.cek(
        frac.len() >= 3 && &frac[..3] == [0xEF, 0xBB, 0xBF],
        "frac.csv ber-BOM",
        "BOM frac.csv",
    );
    // diskripsi dari fallback Minor.csv (quirk asli: kandidat DESKRIPSI(E)
    // tak pernah cocok dgn header diskripsi(I) — identik mesin JS).
    // v1.92: laporan HASIL kini di laporan\, history tetap di output\.
    let hasil =
        std::fs::read_to_string(maindir.join("laporan").join("Perubahan Frac.csv")).unwrap_or_default();
    pf.cek(
        hasil.contains("0002,Chitato Unggul,B-02,NONRAK,0,2,5,Perubahan Frac"),
        "isi Perubahan Frac.csv benar",
        "isi Perubahan Frac.csv",
    );
    let xlsx = std::fs::read(maindir.join("output").join("History_Frac.xlsx")).unwrap_or_default();
    pf.cek(
        xlsx.len() >= 2 && &xlsx[..2] == [0x50, 0x4B],
        "History_Frac.xlsx ZIP (PK)",
        "xlsx PK",
    );
    // minor: tidak ada perubahan -> final_count 0
    let mut per_minor = per.clone();
    per_minor["modKey"] = json!("minor");
    let c = srv.jcode("convert/perubahan", &per_minor.to_string());
    pf.cek(
        c == 200,
        "perubahan minor status 200",
        &format!("minor status = {}", c),
    );
    let r = srv.jpost("convert/perubahan", &per_minor.to_string());
    let j = r.json();
    pf.cek(
        j["result"]["final_count"] == json!(0),
        "minor tanpa perubahan -> final_count=0",
        &format!("minor final_count = {}", r.text()),
    );
    // tanggal tidak valid -> 400
    let mut per_tgl = per.clone();
    per_tgl["tanggal"] = json!("99/99/9999");
    let c = srv.jcode("convert/perubahan", &per_tgl.to_string());
    pf.cek(
        c == 400,
        "perubahan tanggal tidak valid -> 400",
        &format!("perubahan tanggal = {}", c),
    );

    println!("== 20. kkso/process (mesin native v1.78) ==");
    let kkso_inp = skenario("golden-kkso.json", "normal-lengkap")["inp"].clone();
    let r = srv.jpost("kkso/process", &kkso_inp.to_string());
    pf.cek(
        r.status == 200,
        "kkso status 200",
        &format!("kkso status = {}", r.status),
    );
    let t = r.text();
    pf.cek(t.contains("\"dateKey\":\"51113\""), "kkso dateKey 51113", "kkso dateKey");
    pf.cek(
        t.contains("\"LINEVIRTUAL\"") && t.contains("\"RESUME_VIR\"") && !t.contains("\"LINE00\""),
        "kkso 2 laporan ada (LINE00 dihapus v1.92)",
        "kkso laporan",
    );
    pf.cek(
        t.contains("SELESAI: 2 laporan dihasilkan"),
        "kkso log SELESAI",
        "kkso log",
    );
    pf.cek(
        t.contains("\"nklPlu\":3"),
        "kkso stats nklPlu = 3",
        "kkso stats",
    );
    // MASTERDC DBF lewat base64 — skenario golden kedua
    let kkso_dbf = skenario("golden-kkso.json", "masterdc-dbf")["inp"].clone();
    let r = srv.jpost("kkso/process", &kkso_dbf.to_string());
    pf.cek(
        r.status == 200,
        "kkso masterdc DBF -> 200",
        &format!("kkso dbf = {}", r.status),
    );
    pf.cek(
        r.ada("\"masterdcRows\":9"),
        "kkso DBF terbaca (9 baris)",
        "kkso dbf rows",
    );
    // tanggal tidak valid -> 400 dengan pesan persis mesin JS
    let mut kkso_err = kkso_inp.clone();
    kkso_err["tanggal"] = json!("13/13/2025");
    let c = srv.jcode("kkso/process", &kkso_err.to_string());
    pf.cek(
        c == 400,
        "kkso tanggal invalid -> 400",
        &format!("kkso tgl invalid = {}", c),
    );
    // mstx bulan beda -> 400 pesan HARAP UPDATE (persis kkso.prg)
    let mut kkso_err2 = kkso_inp.clone();
    kkso_err2["mstx"] = json!([{
        "name": "MSTXHG12AA.CSV",
        "text": kkso_inp["mstx"][0]["text"].clone(),
        "lastModified": null
    }]);
    let c = srv.jcode("kkso/process", &kkso_err2.to_string());
    pf.cek(
        c == 400,
        "kkso bulan mstx beda -> 400",
        &format!("kkso mstx = {}", c),
    );
    let r = srv.jpost("kkso/process", &kkso_err2.to_string());
    pf.cek(
        r.ada("HARAP UPDATE MSTXHG.CSV SESUAI TGL"),
        "pesan HARAP UPDATE persis",
        "pesan mstx",
    );

    println!("== 21. dpddup/process (mesin native v1.78) ==");
    let dd = skenario("golden-dpddup.json", "normal-lengkap");
    let r = srv.jpost(
        "dpddup/process",
        &json!({"name": dd["fileName"], "text": dd["text"]}).to_string(),
    );
    pf.cek(
        r.status == 200,
        "dpddup status 200",
        &format!("dpddup status = {}", r.status),
    );
    let t = r.text();
    pf.cek(
        t.contains("\"dupIds\":3") && t.contains("\"skip00\":1"),
        "dpddup stats double (3 ID) & skip00",
        "dpddup stats",
    );
    pf.cek(
        t.contains("\"TUKAR\"") && t.contains("\"PUTAR\"") && t.contains("\"PERIKSA\""),
        "dpddup saran roling lengkap",
        "dpddup roling",
    );
    pf.cek(
        t.contains("\"GESER ID\""),
        "dpddup status GESER ID",
        "dpddup geser",
    );
    // kolom wajib hilang -> 400
    let r = srv.jpost(
        "dpddup/process",
        r#"{"name":"x.csv","text":"LINE,RAK,PLU\n01,1,100\n"}"#,
    );
    pf.cek(
        r.status == 400,
        "dpddup tanpa ID_DPD -> 400",
        &format!("dpddup kolom = {}", r.status),
    );
    pf.cek(
        r.ada("Kolom wajib tidak ditemukan"),
        "pesan kolom wajib persis",
        "pesan kolom",
    );

    println!("== 22. expdate/process (mesin native v1.78) ==");
    let exp_inp = skenario("golden-expdate.json", "normal-lengkap")["inp"].clone();
    let r = srv.jpost("expdate/process", &exp_inp.to_string());
    pf.cek(
        r.status == 200,
        "expdate status 200",
        &format!("expdate status = {}", r.status),
    );
    let t = r.text();
    pf.cek(
        t.contains("\"EXPSTORAGE\"") && t.contains("\"FOKUS_TDKFIFO\""),
        "expdate 8 laporan (spot)",
        "expdate laporan",
    );
    pf.cek(t.contains("\"st\":7"), "expdate stats st = 7", "expdate stats");
    pf.cek(
        t.contains("\"tdkFifo\":3"),
        "expdate tdkFifo = 3",
        "expdate fifo",
    );
    // tanggal kalender tidak valid -> 400 pesan persis
    let mut exp_err = exp_inp.clone();
    exp_err["tanggal"] = json!("31/02/2025");
    let c = srv.jcode("expdate/process", &exp_err.to_string());
    pf.cek(
        c == 400,
        "expdate tanggal invalid -> 400",
        &format!("expdate tgl = {}", c),
    );
    let r = srv.jpost("expdate/process", &exp_err.to_string());
    pf.cek(
        r.ada("Tanggal acuan harus DD/MM/YYYY yang valid"),
        "pesan tanggal acuan persis",
        "pesan tgl",
    );

    let _ = &srv; // server dimatikan Drop
    assert!(pf.ringkas(), "ada uji API yang gagal");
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

/// v2.1 — SUMBER DATA: FOLDER SUMBER OTOMATIS harus memindai subfolder.
///
/// Bug yang dilaporkan: file MASTERDC.DBF di subfolder server jaringan
/// (mis. T:\NPB TITIP\SUMBER_MASUK\MASTERDC.DBF) tidak pernah diambil
/// otomatis — autoScan lama hanya membaca tingkat teratas folder sumber
/// (keputusan v1.71 "subfolder tidak dimasuki"). Penguji ini memastikan
/// frontend yang tertanam benar-benar memuat pemindaian rekursif
/// (AUTO_WALK_DEPTH/AUTO_WALK_MAX + turun ke e.kind "directory") dan
/// perbaikan pemindahan asli dari folder induk (autoRemove memakai
/// it.dir), sehingga regresi di masa depan tertangkap CI.
#[test]
fn uji_sumber_auto_pindai_subfolder() {
    let html = bli::frontend::INDEX_HTML;

    let mut ok = 0;
    let mut cek = |nama: &str, kond: bool| {
        println!("  {}: {}", nama, if kond { "PASS" } else { "GAGAL" });
        if kond {
            ok += 1;
        }
    };

    // penanda pemindaian rekursif ada di frontend
    cek(
        "batas kedalaman + pengaman entri dideklarasikan",
        html.contains("var AUTO_WALK_DEPTH = 8, AUTO_WALK_MAX = 40000;"),
    );
    cek(
        "pemindaian menuruni subfolder (e.kind directory)",
        html.contains("e.kind === \"directory\""),
    );
    // file hasil pindai mencatat folder induk + jalur relatif
    cek(
        "item file mencatat dir (folder induk)",
        html.contains("dir: dir, depth: depth - 1"),
    );
    // pemindahan file asli memakai folder induk, bukan folder sumber
    cek(
        "autoRemove memakai folder induk (it.dir)",
        html.contains("var d = (it && it.dir) || h;"),
    );
    // laporan pengambilan menampilkan jalur relatif
    cek(
        "laporan slot memakai x.rel",
        html.contains("sel.pick.map(function (x) { return x.rel || x.name; })"),
    );
    // tie-break kedalaman: file paling dangkal didahulukan saat mtime seri
    cek(
        "autoSelect seri mtime -> kedalaman dangkal menang",
        html.contains("((a.depth || 0) - (b.depth || 0)) || autoByName(a, b)"),
    );

    assert!(ok == 6, "pemeriksaan frontend sumber otomatis v2.1 tidak lengkap ({} / 6)", ok);
}
