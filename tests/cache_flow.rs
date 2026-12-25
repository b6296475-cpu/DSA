// Uji alur HAPUS CACHE (v1.93/v1.94, khusus ADMIN — tombol PENGATURAN di
// menu akun).
//
// v1.93 (uji_hapus_cache): gerbang peran (non-admin ditolak 403
// AdminOnly), laporan kategori lengkap, file sampah benar terhapus, dan
// — bagian terpenting — file penting TIDAK tersentuh: cadangan TERBARU
// dipertahankan agar rollback tetap bisa, Bli.exe / index.html /
// installed-files.json selamat, dan folder data pengguna (output\,
// laporan\) tidak pernah dihapus. Jalur sinkron lama tetap didukung.
//
// v1.94 (uji_hapus_cache_v194): fitur "membuka folder data yang
// sebelumnya dipilih lalu memilih folder manakah yang tidak boleh
// dihapus, untuk sisanya langsung hapus bersih" + notif persentase:
// pratinjau isi folder data utama, keep-list dilindungi (huruf
// besar/kecil tak peduli), sisanya dihapus bersih, progres berakhir
// 100%/selesai, nama jahil ditolak 400, non-admin ditolak di semua
// endpoint, dan pemanggilan gaya lama tetap sinkron.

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
    let _ = std::fs::remove_dir_all(&srv.test_dir); // v1.94: bersihkan folder uji
    assert!(pf.ringkas(), "ada pemeriksaan HAPUS CACHE yang gagal");
}

/// Uji alur v1.94: pratinjau folder data utama + keep-list + pekerjaan
/// latar dengan progres persentase + kompatibilitas gaya v1.93.
#[test]
fn uji_hapus_cache_v194() {
    let mut pf = PassFail::new();

    // ---- folder uji: app (folder aplikasi) + data (folder data utama
    // pengguna, tercatat di config.json SEBELUM server jalan) ----
    let test_dir = std::env::temp_dir().join(format!(
        "bli-cache194-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let app = test_dir.join("app");
    let data = test_dir.join("datautama");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(data.join("penting").join("sub")).unwrap();
    std::fs::create_dir_all(data.join("lama-2024")).unwrap();
    std::fs::create_dir_all(data.join("output")).unwrap();
    std::fs::write(data.join("penting").join("rahasia.csv"), b"jaga").unwrap();
    std::fs::write(data.join("penting").join("sub").join("dalam.txt"), b"d").unwrap();
    std::fs::write(data.join("lama-2024").join("a.txt"), b"a").unwrap();
    std::fs::write(data.join("lama-2024").join("b.txt"), b"b").unwrap();
    std::fs::write(data.join("output").join("history.csv"), b"h").unwrap();
    std::fs::write(data.join("catatan-lepas.txt"), b"c").unwrap();
    std::fs::write(
        &test_dir.join("config.json"),
        serde_json::json!({ "folder": data.to_string_lossy() }).to_string(),
    )
    .unwrap();

    // sampah aplikasi + file inti
    std::fs::create_dir_all(app.join("update")).unwrap();
    std::fs::write(app.join("update").join("Bli-update.zip"), vec![1u8; 2048]).unwrap();
    std::fs::create_dir_all(app.join("backup").join("app-20260101-1.0")).unwrap();
    std::fs::write(app.join("backup").join("app-20260101-1.0").join("i"), b"1").unwrap();
    std::fs::create_dir_all(app.join("backup").join("app-20260201-2.0")).unwrap();
    std::fs::write(app.join("backup").join("app-20260201-2.0").join("i"), b"2").unwrap();
    std::fs::write(app.join("Bli.exe"), b"exe").unwrap();

    let mut srv = Server::spawn_di("cache194", &test_dir, &app, &[]);

    println!("== A. non-admin ditolak di preview/clean/progress ==");
    for ep in ["cache/preview", "cache/progress"] {
        let r = srv.jpost(ep, r#"{ "role": "operator" }"#);
        pf.cek(
            r.status == 403 && r.json()["code"].as_str() == Some("AdminOnly"),
            &format!("operator {} -> 403 AdminOnly", ep),
            &format!("operator {} tidak ditolak (status {})", ep, r.status),
        );
    }
    let r = srv.jpost(
        "cache/clean",
        r#"{ "role": "operator", "keep": [] }"#,
    );
    pf.cek(
        r.status == 403 && r.json()["code"].as_str() == Some("AdminOnly"),
        "operator clean (gaya baru) -> 403 AdminOnly",
        &format!("operator clean baru tidak ditolak (status {})", r.status),
    );

    println!("== B. pratinjau folder data utama ==");
    let r = srv.jpost("cache/preview", r#"{ "role": "admin" }"#);
    pf.cek(r.status == 200, "preview admin -> 200", &format!("status = {}", r.status));
    let j = r.json();
    pf.cek(
        j["ada"].as_bool() == Some(true),
        "folder data tercatat (ada=true)",
        "ada != true — folder data tidak terbaca dari config",
    );
    let entri = j["entri"].as_array().cloned().unwrap_or_default();
    let nama: Vec<&str> = entri.iter().filter_map(|e| e["nama"].as_str()).collect();
    for wajib in ["penting", "lama-2024", "output", "catatan-lepas.txt"] {
        pf.cek(
            nama.contains(&wajib),
            &format!("entri memuat {}", wajib),
            &format!("entri tidak memuat {} ({:?})", wajib, nama),
        );
    }
    pf.cek(
        entri[0]["jenis"].as_str() == Some("folder"),
        "folder diurutkan lebih dulu",
        "entri pertama bukan folder",
    );

    println!("== C. nama keep jahil ditolak 400 ==");
    let r = srv.jpost(
        "cache/clean",
        r#"{ "role": "admin", "keep": ["../jahil"], "sampahAplikasi": true }"#,
    );
    pf.cek(r.status == 400, "keep '../jahil' -> 400", &format!("status = {}", r.status));
    let r = srv.jpost(
        "cache/clean",
        r#"{ "role": "admin", "keep": ["a/b"], "sampahAplikasi": true }"#,
    );
    pf.cek(r.status == 400, "keep 'a/b' -> 400", &format!("status = {}", r.status));

    println!("== D. mulai pekerjaan: lindungi 'PENTING' (huruf beda) ==");
    let r = srv.jpost(
        "cache/clean",
        r#"{ "role": "admin", "keep": ["PENTING"], "sampahAplikasi": true }"#,
    );
    pf.cek(r.status == 200, "clean gaya baru -> 200", &format!("status = {}", r.status));
    pf.cek(
        r.json()["mulai"].as_bool() == Some(true),
        "balasan mulai=true",
        &format!("balasan tanpa mulai=true: {}", r.text()),
    );

    // pantau progres sampai selesai (maks 30 detik)
    let mulai = std::time::Instant::now();
    let selesai;
    loop {
        let r = srv.jpost("cache/progress", r#"{ "role": "admin" }"#);
        let j = r.json();
        if j["jalan"].as_bool() == Some(false) {
            selesai = j;
            break;
        }
        if mulai.elapsed() > std::time::Duration::from_secs(30) {
            panic!("pekerjaan hapus cache v1.94 tidak selesai dalam 30 detik");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    pf.cek(
        selesai["fase"].as_str() == Some("selesai"),
        "fase berakhir 'selesai'",
        &format!("fase = {:?}", selesai["fase"]),
    );
    pf.cek(
        selesai["persen"].as_u64() == Some(100),
        "progres berakhir 100%",
        &format!("persen = {:?}", selesai["persen"]),
    );

    println!("== E. folder data: yang dicentang selamat, sisanya hapus bersih ==");
    pf.cek(
        data.join("penting").join("rahasia.csv").exists()
            && data.join("penting").join("sub").join("dalam.txt").exists(),
        "PENTING selamat (pencocokan tanpa peduli huruf besar/kecil)",
        "folder PENTING ikut terhapus!",
    );
    pf.cek(!data.join("lama-2024").exists(), "lama-2024 terhapus bersih", "lama-2024 masih ada");
    pf.cek(
        !data.join("catatan-lepas.txt").exists(),
        "catatan-lepas.txt terhapus",
        "catatan-lepas.txt masih ada",
    );
    pf.cek(
        !data.join("output").exists(),
        "output (tidak dicentang) terhapus — memang pilihan pengguna",
        "output masih ada padahal tidak dicentang",
    );
    pf.cek(data.is_dir(), "folder data itu sendiri tetap ada", "folder data ikut terhapus!");

    println!("== F. sampah aplikasi ikut dibersihkan (cerdas v1.93) ==");
    pf.cek(
        !app.join("update").join("Bli-update.zip").exists(),
        "paket pembaruan lama terhapus",
        "paket pembaruan lama masih ada",
    );
    pf.cek(
        !app.join("backup").join("app-20260101-1.0").exists(),
        "cadangan LAMA terhapus",
        "cadangan lama masih ada",
    );
    pf.cek(
        app.join("backup").join("app-20260201-2.0").exists(),
        "cadangan TERBARU selamat (rollback tetap bisa)",
        "cadangan terbaru ikut terhapus!",
    );
    pf.cek(app.join("Bli.exe").exists(), "Bli.exe selamat", "Bli.exe terhapus!");

    println!("== G. laporan akhir memuat kategori folder data ==");
    let kats = selesai["hasil"]["kategori"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    pf.cek(
        kats.len() == 7,
        "7 kategori (folder data + 6 sampah aplikasi)",
        &format!("kategori = {}", kats.len()),
    );
    pf.cek(
        kats[0]["nama"].as_str().unwrap_or("").contains("Folder data utama"),
        "kategori pertama = folder data utama",
        &format!("kategori pertama: {:?}", kats[0]["nama"]),
    );
    let dip = selesai["hasil"]["dipertahankan"].as_array().cloned().unwrap_or_default();
    pf.cek(
        dip.len() == 1 && dip[0].as_str() == Some("PENTING"),
        "laporan mencatat yang dipertahankan",
        &format!("dipertahankan = {:?}", dip),
    );

    println!("== H. panggilan gaya v1.93 lama tetap sinkron ==");
    let r = srv.jpost("cache/clean", r#"{ "role": "admin" }"#);
    pf.cek(r.status == 200, "gaya lama -> 200", &format!("status = {}", r.status));
    let j = r.json();
    pf.cek(
        j["kategori"].as_array().map(|a| a.len()) == Some(6),
        "gaya lama balas 6 kategori (laporan v1.93)",
        &format!("kategori gaya lama = {}", j["kategori"].as_array().map(|a| a.len()).unwrap_or(0)),
    );

    srv.henti();
    let _ = std::fs::remove_dir_all(&test_dir);
    assert!(pf.ringkas(), "ada pemeriksaan HAPUS CACHE v1.94 yang gagal");
}
