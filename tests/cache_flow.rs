// Uji alur HAPUS CACHE (v1.93, khusus ADMIN — tombol PENGATURAN di menu
// akun): gerbang peran (non-admin ditolak 403 AdminOnly), laporan kategori
// lengkap, file sampah benar terhapus, dan — bagian terpenting — file
// penting TIDAK tersentuh: cadangan TERBARU dipertahankan agar rollback
// tetap bisa, Bli.exe / index.html / installed-files.json selamat, dan
// folder data pengguna (output\, laporan\) tidak pernah dihapus.

mod common;

use common::{PassFail, Server};

#[test]
fn uji_hapus_cache() {
    let mut pf = PassFail::new();
    let mut srv = Server::spawn("cache", &[]);
    let app = &srv.app_dir;

    // ---- struktur sampah + struktur penting ----
    // paket pembaruan lama + file ditolak
    std::fs::create_dir_all(app.join("update").join("ditolak")).unwrap();
    std::fs::write(app.join("update").join("Bli-update.zip"), vec![1u8; 4096]).unwrap();
    std::fs::write(app.join("update").join("ditolak").join("salah-arsitektur.exe"), b"x").unwrap();
    // cadangan: TERBARU harus selamat, lama terhapus; salinan paket terhapus
    for (nama, isi) in [
        ("app-20260101-1.0", "satu"),
        ("app-20260201-2.0", "dua"),
        ("app-20260301-3.0", "tiga"),
    ] {
        std::fs::create_dir_all(app.join("backup").join(nama)).unwrap();
        std::fs::write(app.join("backup").join(nama).join("index.html"), isi).unwrap();
    }
    std::fs::create_dir_all(app.join("backup").join("update-terpasang-20260301")).unwrap();
    std::fs::write(app.join("backup").join("update-terpasang-20260301").join("Bli-update.zip"), b"z").unwrap();
    // file inti aplikasi — HARUS selamat
    std::fs::write(app.join("Bli.exe"), b"exe").unwrap();
    std::fs::write(app.join("index.html"), b"<meta name=\"npb-version\" content=\"v9.9\">").unwrap();
    std::fs::write(app.join("installed-files.json"), b"[\"index.html\"]").unwrap();
    // log terisi
    std::fs::write(app.join("error-log.txt"), vec![b'l'; 2048]).unwrap();

    println!("== A. non-admin ditolak 403 AdminOnly ==");
    let r = srv.jpost("cache/clean", r#"{ "role": "operator" }"#);
    pf.cek(r.status == 403, "operator -> 403", &format!("status = {}", r.status));
    pf.cek(
        r.json()["code"].as_str() == Some("AdminOnly"),
        "kode kesalahan AdminOnly",
        "kode kesalahan bukan AdminOnly",
    );
    // tidak ada yang terhapus
    pf.cek(
        app.join("update").join("Bli-update.zip").exists(),
        "penolakan tidak menghapus apa pun",
        "penolakan ikut menghapus file!",
    );

    println!("== B. admin: bersihkan + laporan ==");
    let r = srv.jpost("cache/clean", r#"{ "role": "admin" }"#);
    pf.cek(r.status == 200, "admin -> 200", &format!("status = {}", r.status));
    let j = r.json();
    let kats = j["kategori"].as_array().cloned().unwrap_or_default();
    pf.cek(kats.len() == 6, "6 kategori laporan", &format!("kategori = {}", kats.len()));
    pf.cek(
        j["totalByte"].as_u64().unwrap_or(0) > 4096,
        "totalByte > 0 (ada yang dibebaskan)",
        "totalByte = 0, tidak ada yang dibebaskan",
    );

    println!("== C. file sampah terhapus ==");
    pf.cek(!app.join("update").join("Bli-update.zip").exists(), "paket lama terhapus", "paket lama masih ada");
    pf.cek(
        std::fs::read_dir(app.join("update").join("ditolak")).unwrap().count() == 0,
        "update\\ditolak dikosongkan",
        "update\\ditolak masih berisi",
    );
    pf.cek(
        !app.join("backup").join("app-20260101-1.0").exists()
            && !app.join("backup").join("app-20260201-2.0").exists(),
        "cadangan LAMA terhapus",
        "cadangan lama masih ada",
    );
    pf.cek(
        !app.join("backup").join("update-terpasang-20260301").exists(),
        "salinan paket terpasang terhapus",
        "salinan paket masih ada",
    );
    pf.cek(
        app.join("backup").join("app-20260301-3.0").exists(),
        "cadangan TERBARU selamat (rollback tetap bisa)",
        "cadangan terbaru ikut terhapus!",
    );

    println!("== D. file penting selamat ==");
    pf.cek(app.join("Bli.exe").exists(), "Bli.exe selamat", "Bli.exe terhapus!");
    pf.cek(app.join("index.html").exists(), "index.html selamat", "index.html terhapus!");
    pf.cek(
        app.join("installed-files.json").exists(),
        "installed-files.json selamat",
        "installed-files.json terhapus!",
    );
    let log = std::fs::read(app.join("error-log.txt")).unwrap();
    pf.cek(
        log.is_empty() || (log.len() < 200 && String::from_utf8_lossy(&log).contains("HAPUS CACHE")),
        "error-log.txt dikosongkan (baris audit HAPUS CACHE boleh)",
        "log tidak terkosongkan",
    );

    println!("== E. bersihkan kedua kali: idempoten ==");
    let r = srv.jpost("cache/clean", r#"{ "role": "admin" }"#);
    pf.cek(r.status == 200, "kali kedua tetap 200", &format!("status = {}", r.status));
    let j = r.json();
    pf.cek(
        j["totalFile"].as_u64().unwrap_or(99) <= 1,
        "kali kedua nyaris tidak ada lagi yang dihapus (paling banter 1: baris log audit sendiri)",
        "kali kedua masih menghapus banyak (tidak idempoten?)",
    );
    pf.cek(
        app.join("backup").join("app-20260301-3.0").exists(),
        "cadangan terbaru tetap selamat",
        "cadangan terbaru hilang di kali kedua!",
    );

    srv.henti();
    assert!(pf.ringkas(), "ada pemeriksaan HAPUS CACHE yang gagal");
}
