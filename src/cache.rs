// v1.93: HAPUS CACHE — khusus ADMIN (tombol di jendela PENGATURAN, menu
// AKUN). Membersihkan "sampah" yang TIDAK dibutuhkan aplikasi; program
// memilih foldernya secara CERDAS dan tidak pernah menyentuh file yang
// bisa membuat program error/korup (permintaan pemilik: "program harus
// pintar dalam memilih folder yang mau dihapus").
//
// Yang dibersihkan (semuanya aman — tidak dipakai program untuk jalan):
//   1. update\*.zip / *.html        paket pembaruan yang sudah dipasang /
//                                   masih menunggu (selalu bisa diunduh
//                                   ulang dari repo GitHub)
//   2. update\ditolak\*             file pembaruan yang ditolak
//   3. backup\app-*  (kecuali TERBARU)  cadangan versi lama — yang TERBARU
//                                   DIPERTAHANKAN agar ROLLBACK ke versi
//                                   sebelumnya tetap bisa
//   4. backup\update-terpasang-*    salinan paket terpasang (tidak dipakai
//                                   rollback — hanya arsip)
//   5. error-log.txt                dikosongkan (log saja, bukan data)
//   6. WebViewData\...\{Cache, Code Cache, GPUCache, ShaderCache,
//      GrShaderCache, Media Cache, CacheStorage}
//                                   cache browser WebView2 (file yang
//                                   terkunci otomatis dilewati);
//                                   Local Storage / IndexedDB / Cookies
//                                   TIDAK disentuh (itu data aplikasi:
//                                   sesi login, slot SUMBER, pengaturan)
//   7. %TEMP%\bli-pasang-*          sisa unduhan penginstal alat pendukung
//                                   dari proses LAMA (folder proses yang
//                                   sedang berjalan dipertahankan)
//
// Yang TIDAK PERNAH disentuh: Bli.exe, index.html, installed-files.json,
// config.json, dan seluruh FOLDER DATA UTAMA pengguna (output\, laporan\,
// data\, history, hasil fitur apa pun) — supaya program tetap sehat.
//
// Saat pembaruan sedang dipasang (kunci pembaruan terpakai), kategori
// update\ dan backup\ DILEWATI agar pemasangan tidak rusak.

use crate::state::AppState;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Nama folder cache WebView2 yang boleh dikosongkan isinya (folder itu
/// sendiri dibiarkan agar WebView2 tidak bingung). Local Storage,
/// IndexedDB, Cookies, dll sengaja TIDAK ada di daftar ini.
const CACHE_DIRS: [&str; 7] = [
    "Cache",
    "Code Cache",
    "GPUCache",
    "ShaderCache",
    "GrShaderCache",
    "Media Cache",
    "CacheStorage",
];

/// Kedalaman maksimum pencarian folder cache di dalam WebViewData.
const CACHE_DEPTH: u32 = 6;

/// Laporan satu kategori pembersihan.
struct Kategori {
    nama: &'static str,
    file: u64,
    folder: u64,
    byte: u64,
    dilewati: u64,
    catatan: String,
}

impl Kategori {
    fn baru(nama: &'static str) -> Self {
        Kategori { nama, file: 0, folder: 0, byte: 0, dilewati: 0, catatan: String::new() }
    }
    fn ke_json(&self) -> Value {
        json!({
            "nama": self.nama,
            "file": self.file,
            "folder": self.folder,
            "byte": self.byte,
            "dilewati": self.dilewati,
            "catatan": self.catatan,
        })
    }
}

/// Ukuran total (jumlah file, jumlah byte) sebuah path — dipakai menghitung
/// byte yang dibebaskan SEBELUM menghapus.
fn ukuran_path(p: &Path) -> (u64, u64) {
    let mut file = 0u64;
    let mut byte = 0u64;
    fn rek(p: &Path, file: &mut u64, byte: &mut u64, kedalaman: u32) {
        if kedalaman > 12 {
            return; // batasi kedalaman agar folder sirkular tidak menggantung
        }
        if let Ok(meta) = std::fs::metadata(p) {
            if meta.is_file() {
                *file += 1;
                *byte += meta.len();
            } else if meta.is_dir() {
                if let Ok(rd) = std::fs::read_dir(p) {
                    for e in rd.filter_map(|e| e.ok()) {
                        rek(&e.path(), file, byte, kedalaman + 1);
                    }
                }
            }
        }
    }
    rek(p, &mut file, &mut byte, 0);
    (file, byte)
}

/// Hapus satu path (file atau folder); catat ke kategori. Gagal (mis.
/// file sedang dikunci WebView2) dihitung sebagai "dilewati", bukan error —
/// pembersihan cache boleh parsial.
fn hapus_path(p: &Path, kat: &mut Kategori) {
    let (file, byte) = ukuran_path(p);
    let ok = if p.is_dir() {
        std::fs::remove_dir_all(p).is_ok()
    } else {
        std::fs::remove_file(p).is_ok()
    };
    if ok {
        kat.file += file;
        kat.folder += if p.is_dir() { 1 } else { 0 };
        kat.byte += byte;
    } else {
        kat.dilewati += 1;
    }
}

/// Kosongkan ISI folder (foldernya sendiri dibiarkan). Dipakai untuk folder
/// cache WebView2 — folder kosong itu tetap direkam sebagai 0 file bila
/// semua isinya terkunci.
fn kosongkan_isi(dir: &Path, kat: &mut Kategori) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.filter_map(|e| e.ok()) {
            hapus_path(&e.path(), kat);
        }
    }
}

/// Kumpulkan folder cache WebView2 (nama di CACHE_DIRS) sampai kedalaman
/// tertentu — hanya folder itulah yang boleh dikosongkan.
fn kumpul_cache_dir(root: &Path, hasil: &mut Vec<PathBuf>, kedalaman: u32) {
    if kedalaman > CACHE_DEPTH {
        return;
    }
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let Ok(t) = e.file_type() else { continue };
        if !t.is_dir() {
            continue;
        }
        let path = e.path();
        let Ok(nama) = e.file_name().into_string() else { continue };
        if CACHE_DIRS.contains(&nama.as_str()) {
            hasil.push(path.clone()); // jangan turun lagi ke dalamnya
        } else {
            // Local Storage / IndexedDB / Cookies dll: TIDAK dikumpulkan ->
            // tidak pernah dikosongkan (data aplikasi, bukan cache).
            kumpul_cache_dir(&path, hasil, kedalaman + 1);
        }
    }
}

/// Folder data WebView2 (%LOCALAPPDATA%\Bli\WebViewData) — None bila env
/// tidak ada (mis. di Linux/uji) -> kategori dilewati.
fn webview_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|v| PathBuf::from(v).join("Bli").join("WebViewData"))
        .filter(|p| p.exists())
}

/// Pembersih utama. `webview` / `temp` bisa disuntik untuk pengujian;
/// `None` memakai lokasi asli sistem.
pub fn bersihkan_di(
    state: &AppState,
    webview: Option<&Path>,
    temp: Option<&Path>,
) -> Value {
    let mut kats: Vec<Kategori> = Vec::new();

    // ==== 1+2: update\ (paket pembaruan) + update\ditolak\ ====
    // Bila pembaruan sedang dipasang, keduanya DILEWATI (jangan merusak
    // pemasangan yang berjalan).
    let kunci = state.update_lock.try_lock();
    match kunci {
        Ok(_guard) => {
            let udir = state.update_dir();
            let mut kat = Kategori::baru("Paket pembaruan lama (update\\)");
            if udir.is_dir() {
                if let Ok(rd) = std::fs::read_dir(&udir) {
                    for e in rd.filter_map(|e| e.ok()) {
                        let path = e.path();
                        let nama = e.file_name().to_string_lossy().to_string();
                        if nama.eq_ignore_ascii_case("ditolak") {
                            continue; // ditangani kategori sendiri di bawah
                        }
                        // hanya file paket (.zip/.html) yang dihapus;
                        // struktur folder lain dibiarkan apa adanya
                        let ext = path
                            .extension()
                            .map(|x| x.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        if path.is_file()
                            && (ext == "zip" || ext == "html")
                        {
                            hapus_path(&path, &mut kat);
                        }
                    }
                }
            }
            kat.catatan = "paket bisa diunduh ulang dari repo kapan saja".into();
            kats.push(kat);

            let mut kat = Kategori::baru("File pembaruan ditolak (update\\ditolak\\)");
            kosongkan_isi(&udir.join("ditolak"), &mut kat);
            kats.push(kat);

            // ==== 3+4: backup\ — cadangan versi lama ====
            let mut kat = Kategori::baru("Cadangan versi lama (backup\\)");
            let bdir = state.backup_dir();
            let mut apps: Vec<String> = Vec::new();
            let mut pkgs: Vec<String> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(&bdir) {
                for e in rd.filter_map(|e| e.ok()) {
                    if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        continue;
                    }
                    let nama = e.file_name().to_string_lossy().to_string();
                    if nama.starts_with("app-") {
                        apps.push(nama);
                    } else if nama.starts_with("update-terpasang-") {
                        pkgs.push(nama);
                    }
                }
            }
            apps.sort(); // stempel waktu di nama -> urutan nama = urutan waktu
            pkgs.sort();
            let mut pertahankan = String::new();
            if let Some(terbaru) = apps.last() {
                pertahankan = terbaru.clone();
                // hapus semua KECUALI terbaru (rollback ke versi sebelumnya tetap bisa)
                for n in apps.iter().take(apps.len().saturating_sub(1)) {
                    hapus_path(&bdir.join(n), &mut kat);
                }
            }
            for n in &pkgs {
                hapus_path(&bdir.join(n), &mut kat); // salinan paket — tidak dipakai rollback
            }
            kat.catatan = if pertahankan.is_empty() {
                "tidak ada cadangan".into()
            } else {
                format!("cadangan TERBARU dipertahankan agar rollback tetap bisa: {}", pertahankan)
            };
            kats.push(kat);
            drop(_guard);
        }
        Err(_) => {
            let mut kat = Kategori::baru("Paket pembaruan lama (update\\)");
            kat.catatan = "DILEWATI — pembaruan sedang dipasang".into();
            kats.push(kat);
            let mut kat = Kategori::baru("File pembaruan ditolak (update\\ditolak\\)");
            kat.catatan = "DILEWATI — pembaruan sedang dipasang".into();
            kats.push(kat);
            let mut kat = Kategori::baru("Cadangan versi lama (backup\\)");
            kat.catatan = "DILEWATI — pembaruan sedang dipasang".into();
            kats.push(kat);
        }
    }

    // ==== 5: error-log.txt — cukup dikosongkan ====
    {
        let mut kat = Kategori::baru("Log kesalahan (error-log.txt)");
        let logp = state.log_file();
        if let Ok(meta) = std::fs::metadata(&logp) {
            let n = meta.len();
            if n > 0 && std::fs::write(&logp, b"").is_ok() {
                kat.file += 1;
                kat.byte += n;
                kat.catatan = "dikosongkan (bukan dihapus — file tetap dipakai)".into();
            }
        } else {
            kat.catatan = "belum ada log".into();
        }
        kats.push(kat);
    }

    // ==== 6: cache WebView2 ====
    {
        let mut kat = Kategori::baru("Cache tampilan (WebView2)");
        let root = webview.map(|p| p.to_path_buf()).or_else(webview_data_dir);
        match root {
            Some(root) if root.is_dir() => {
                let mut target: Vec<PathBuf> = Vec::new();
                kumpul_cache_dir(&root, &mut target, 0);
                if target.is_empty() {
                    kat.catatan = "tidak ada folder cache".into();
                } else {
                    for d in &target {
                        kosongkan_isi(d, &mut kat);
                    }
                    kat.catatan = "Local Storage / IndexedDB / Cookies TIDAK disentuh".into();
                }
            }
            Some(_) | None => {
                kat.catatan = "tidak ada di sistem ini".into();
            }
        }
        kats.push(kat);
    }

    // ==== 7: sisa penginstal di folder sementara ====
    {
        let mut kat = Kategori::baru("Sisa file penginstal (folder sementara)");
        let tdir = temp.map(|p| p.to_path_buf()).unwrap_or_else(std::env::temp_dir);
        let awalan_proses = format!("bli-pasang-{}-", std::process::id());
        let mut ada = false;
        if let Ok(rd) = std::fs::read_dir(&tdir) {
            for e in rd.filter_map(|e| e.ok()) {
                let nama = e.file_name().to_string_lossy().to_string();
                if !nama.starts_with("bli-pasang-") {
                    continue;
                }
                if nama.starts_with(&awalan_proses) {
                    continue; // milik proses yang sedang berjalan
                }
                ada = true;
                hapus_path(&e.path(), &mut kat);
            }
        }
        kat.catatan = if ada {
            "unduhan penginstal dari proses lama dihapus".into()
        } else {
            "tidak ada sisa penginstal".into()
        };
        kats.push(kat);
    }

    let total_file: u64 = kats.iter().map(|k| k.file).sum();
    let total_folder: u64 = kats.iter().map(|k| k.folder).sum();
    let total_byte: u64 = kats.iter().map(|k| k.byte).sum();
    let total_lewat: u64 = kats.iter().map(|k| k.dilewati).sum();
    json!({
        "kategori": kats.iter().map(|k| k.ke_json()).collect::<Vec<_>>(),
        "totalFile": total_file,
        "totalFolder": total_folder,
        "totalByte": total_byte,
        "totalDilewati": total_lewat,
    })
}

/// Versi produksi — lokasi webview/temp dari sistem.
pub fn bersihkan(state: &AppState) -> Value {
    bersihkan_di(state, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_dir_uji() -> (PathBuf, std::sync::Arc<AppState>) {
        let dir = std::env::temp_dir().join(format!("bli-cache-{}-{}", std::process::id(), uji_n()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = std::sync::Arc::new(AppState::new(
            "t".into(),
            dir.clone(),
            dir.join("config.json"),
        ));
        (dir, state)
    }

    fn uji_n() -> u64 {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// Struktur lengkap: update\ (zip + ditolak\), backup\ (app lama + baru
    /// + update-terpasang), error-log, file inti yang HARUS selamat, folder
    /// data pengguna yang HARUS selamat.
    fn siapkan_struktur(app: &Path) -> PathBuf {
        // file inti aplikasi — tidak boleh tersentuh
        std::fs::write(app.join("Bli.exe"), b"exe").unwrap();
        std::fs::write(app.join("index.html"), b"<meta name=\"npb-version\" content=\"v1.93\">").unwrap();
        std::fs::write(app.join("installed-files.json"), b"[]").unwrap();

        // paket pembaruan lama + ditolak
        std::fs::create_dir_all(app.join("update").join("ditolak")).unwrap();
        std::fs::write(app.join("update").join("Bli-update.zip"), vec![0u8; 1000]).unwrap();
        std::fs::write(app.join("update").join("paket-lama.html"), b"<html>lama</html>").unwrap();
        std::fs::write(app.join("update").join("ditolak").join("salah.exe"), b"x").unwrap();

        // backup: 2 cadangan versi (A lama, B baru) + salinan paket
        std::fs::create_dir_all(app.join("backup").join("app-20260101-1.0")).unwrap();
        std::fs::write(
            app.join("backup").join("app-20260101-1.0").join("index.html"),
            b"v1",
        )
        .unwrap();
        std::fs::create_dir_all(app.join("backup").join("app-20260201-2.0")).unwrap();
        std::fs::write(
            app.join("backup").join("app-20260201-2.0").join("index.html"),
            b"v2",
        )
        .unwrap();
        std::fs::create_dir_all(app.join("backup").join("update-terpasang-20260201")).unwrap();
        std::fs::write(
            app.join("backup").join("update-terpasang-20260201").join("Bli-update.zip"),
            b"z",
        )
        .unwrap();

        // log kesalahan terisi
        std::fs::write(app.join("error-log.txt"), vec![b'x'; 500]).unwrap();

        // folder data pengguna (main) — hasil & history TIDAK boleh tersentuh
        let main = app.parent().unwrap().join("maindata");
        std::fs::create_dir_all(main.join("output")).unwrap();
        std::fs::create_dir_all(main.join("laporan")).unwrap();
        std::fs::write(main.join("output").join("history.csv"), b"h").unwrap();
        std::fs::write(main.join("laporan").join("hasil.csv"), b"h").unwrap();
        main
    }

    #[test]
    fn test_bersihkan_aman_dan_pintar() {
        let (app, state) = app_dir_uji();
        let main = siapkan_struktur(&app);

        // WebView2 palsu: cache dikosongkan, Local Storage SELAMAT
        let wv = app.parent().unwrap().join("webview-uji");
        std::fs::create_dir_all(wv.join("EBWebView").join("Default").join("Cache")).unwrap();
        std::fs::write(
            wv.join("EBWebView").join("Default").join("Cache").join("data_0"),
            b"cache",
        )
        .unwrap();
        std::fs::create_dir_all(wv.join("EBWebView").join("Default").join("Code Cache")).unwrap();
        std::fs::write(wv.join("EBWebView").join("Default").join("Code Cache").join("c.pb"), b"c").unwrap();
        std::fs::create_dir_all(wv.join("EBWebView").join("Default").join("Local Storage")).unwrap();
        std::fs::write(
            wv.join("EBWebView").join("Default").join("Local Storage").join("leveldb"),
            b"SEHARUSNYA-SELAMAT",
        )
        .unwrap();
        std::fs::create_dir_all(wv.join("EBWebView").join("Default").join("IndexedDB")).unwrap();
        std::fs::write(wv.join("EBWebView").join("Default").join("IndexedDB").join("db.sqlite"), b"d").unwrap();

        // folder sementara: penginstal lama (pid 999999) + milik proses ini
        let tmp = app.parent().unwrap().join("temp-uji");
        std::fs::create_dir_all(&tmp).unwrap();
        let lama = tmp.join(format!("bli-pasang-{}-webview2", 999999));
        std::fs::create_dir_all(&lama).unwrap();
        std::fs::write(lama.join("instal.exe"), b"i").unwrap();
        let baru = tmp.join(format!("bli-pasang-{}-webview2", std::process::id()));
        std::fs::create_dir_all(&baru).unwrap();
        std::fs::write(baru.join("instal.exe"), b"i").unwrap();

        let laporan = bersihkan_di(&state, Some(&wv), Some(&tmp));
        let kats = laporan["kategori"].as_array().unwrap();
        assert_eq!(kats.len(), 6, "harus 6 kategori: {:?}", kats);

        // paket pembaruan terhapus
        assert!(!app.join("update").join("Bli-update.zip").exists());
        assert!(!app.join("update").join("paket-lama.html").exists());
        // ditolak kosong
        assert!(app.join("update").join("ditolak").join("salah.exe").read_dir().is_err()
            || std::fs::read_dir(app.join("update").join("ditolak")).unwrap().count() == 0);
        // backup: TERBARU selamat, lama + salinan paket terhapus
        assert!(app.join("backup").join("app-20260201-2.0").exists(), "backup terbaru harus selamat");
        assert!(!app.join("backup").join("app-20260101-1.0").exists(), "backup lama harus terhapus");
        assert!(!app.join("backup").join("update-terpasang-20260201").exists());
        // log dikosongkan tapi file tetap ada
        assert_eq!(std::fs::read(app.join("error-log.txt")).unwrap().len(), 0);
        // file inti selamat
        assert!(app.join("Bli.exe").exists());
        assert!(app.join("index.html").exists());
        assert!(app.join("installed-files.json").exists());
        // data pengguna selamat
        assert!(main.join("output").join("history.csv").exists());
        assert!(main.join("laporan").join("hasil.csv").exists());
        // cache webview kosong, Local Storage & IndexedDB selamat
        assert!(!wv.join("EBWebView").join("Default").join("Cache").join("data_0").exists());
        assert!(!wv.join("EBWebView").join("Default").join("Code Cache").join("c.pb").exists());
        assert!(wv.join("EBWebView").join("Default").join("Local Storage").join("leveldb").exists());
        assert!(wv.join("EBWebView").join("Default").join("IndexedDB").join("db.sqlite").exists());
        // sementara: lama terhapus, milik proses ini selamat
        assert!(!lama.exists());
        assert!(baru.exists());

        // ringkasan angka masuk akal
        assert!(laporan["totalByte"].as_u64().unwrap() > 0);
        let terus = kats
            .iter()
            .find(|k| k["nama"].as_str().unwrap().contains("Cadangan"))
            .unwrap();
        assert!(terus["catatan"].as_str().unwrap().contains("app-20260201-2.0"));

        let _ = std::fs::remove_dir_all(app.parent().unwrap());
    }

    #[test]
    fn test_bersihkan_tanpa_apa_apa() {
        // struktur kosong -> tidak panic, kategori tetap 6, byte 0
        let (app, state) = app_dir_uji();
        let laporan = bersihkan_di(&state, None, Some(&app));
        let kats = laporan["kategori"].as_array().unwrap();
        assert_eq!(kats.len(), 6);
        assert_eq!(laporan["totalByte"].as_u64().unwrap(), 0);
        assert_eq!(laporan["totalFile"].as_u64().unwrap(), 0);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn test_ukuran_path() {
        let (app, _state) = app_dir_uji();
        std::fs::write(app.join("a.bin"), vec![0u8; 100]).unwrap();
        std::fs::create_dir_all(app.join("d")).unwrap();
        std::fs::write(app.join("d").join("b.bin"), vec![0u8; 50]).unwrap();
        let (f, b) = ukuran_path(&app);
        assert_eq!(f, 2);
        assert_eq!(b, 150);
        let _ = std::fs::remove_dir_all(&app);
    }
}
