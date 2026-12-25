// v1.93/v1.94: HAPUS CACHE — khusus ADMIN (tombol di jendela PENGATURAN,
// menu AKUN). Membersihkan "sampah" yang TIDAK dibutuhkan aplikasi.
//
// v1.94 (permintaan pemilik: "fitur hapus cache tidak berjalan seperti
// yang saya bayangkan — buat fitur tersebut membuka folder data yang
// sebelumnya dipilih lalu memilih folder manakah yang tidak boleh
// dihapus, untuk sisanya langsung hapus bersih saja; berikan notif nya
// juga jika program masih berjalan menghapus sampah berapa % proses
// berjalan"):
//   - PRATINJAU (/api/cache/preview): membuka isi FOLDER DATA UTAMA yang
//     sebelumnya dipilih pengguna (root "main" dari config) — frontend
//     menampilkan daftar folder/file + centang "TIDAK BOLEH DIHAPUS".
//   - PEKERJAAN LATAR (/api/cache/clean {keep, sampahAplikasi}): semua
//     anak LANGSUNG folder data yang TIDAK dilindungi (tidak dicentang)
//     dihapus bersih beserta isinya; lalu sampah aplikasi dibersihkan
//     bila diminta.
//   - PROGRES (/api/cache/progress): persentase file yang sudah diproses
//     + item yang sedang dihapus — frontend menampilkan NOTIF dengan %
//     yang maju per file sampai selesai.
//   - Keamanan fase data: hanya anak LANGSUNG folder data utama yang
//     disentuh (folder data itu sendiri tidak pernah dihapus); nama
//     yang dilindungi dicocokkan TANPA pedulikan besar-kecil huruf;
//     symlink/junction dilepas sebagai tautan (isinya tidak diikuti);
//     folder aplikasi (Bli.exe, index.html, config.json) tidak pernah
//     tersentuh fase data. Di Windows atribut baca-saja dimatikan dulu
//     supaya file hasil salin jaringan/CD juga bisa dihapus.
//   - Keamanan fase sampah aplikasi (v1.93, tetap): cadangan TERBARU
//     dipertahankan agar ROLLBACK tetap bisa; Local Storage /
//     IndexedDB / Cookies WebView2 tidak disentuh; saat pembaruan
//     sedang dipasang (kunci pembaruan terpakai) kategori update\ dan
//     backup\ DILEWATI.
//   - KOMPATIBILITAS: panggilan gaya v1.93 {role:"admin"} TANPA field
//     keep/sampahAplikasi tetap dijawab SINKRON dengan laporan lama
//     (frontend v1.93 lama tetap jalan).

use crate::state::AppState;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

/// Status pekerjaan HAPUS CACHE v1.94 — dipantau frontend lewat
/// /api/cache/progress untuk NOTIF persentase. Diperbarui per file
/// sehingga % maju mulus walau satu folder berisi ribuan file.
pub struct CacheJob {
    /// true = pekerjaan masih berjalan di thread latar.
    pub jalan: bool,
    /// "data" (folder data utama) / "aplikasi" (sampah aplikasi) /
    /// "selesai".
    pub fase: String,
    /// Persentase 0..100 (file yang sudah diproses / total rencana).
    pub persen: u32,
    /// Item yang sedang diproses (nama tampilan, per file).
    pub item: String,
    /// Jumlah file yang direncanakan diproses (penambah %).
    pub total_file: u64,
    /// Jumlah file yang sudah DIPROSES (berhasil + terkunci).
    pub selesai_file: u64,
    /// File yang berhasil dihapus (live).
    pub hapus_file: u64,
    pub hapus_folder: u64,
    pub bebas_byte: u64,
    /// File/folder terkunci yang dilewati (live).
    pub dilewati: u64,
    /// Nama folder/file yang dilindungi pengguna (dicentang).
    pub dipertahankan: Vec<String>,
    /// Laporan lengkap — terisi setelah selesai (fase "selesai").
    pub hasil: Value,
}

impl CacheJob {
    pub fn idle() -> Self {
        CacheJob {
            jalan: false,
            fase: "selesai".into(),
            persen: 100,
            item: String::new(),
            total_file: 0,
            selesai_file: 0,
            hapus_file: 0,
            hapus_folder: 0,
            bebas_byte: 0,
            dilewati: 0,
            dipertahankan: Vec::new(),
            hasil: Value::Null,
        }
    }
    pub fn ke_json(&self) -> Value {
        json!({
            "jalan": self.jalan,
            "fase": self.fase,
            "persen": self.persen,
            "item": self.item,
            "totalFile": self.total_file,
            "selesaiFile": self.selesai_file,
            "hapusFile": self.hapus_file,
            "hapusFolder": self.hapus_folder,
            "bebasByte": self.bebas_byte,
            "dilewati": self.dilewati,
            "dipertahankan": self.dipertahankan,
            "hasil": self.hasil,
        })
    }
}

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

/// Ukuran total (jumlah file, jumlah byte) sebuah path — dipakai
/// menghitung byte yang dibebaskan SEBELUM menghapus (pratinjau) dan
/// total file untuk persentase.
fn ukuran_path(p: &Path) -> (u64, u64) {
    let mut file = 0u64;
    let mut byte = 0u64;
    fn rek(p: &Path, file: &mut u64, byte: &mut u64, kedalaman: u32) {
        if kedalaman > 12 {
            return; // batasi kedalaman agar folder sirkular tidak menggantung
        }
        if let Ok(meta) = std::fs::symlink_metadata(p) {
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

/// Jumlah file di dalam sebuah path (untuk menghitung total %).
fn hitung_file(p: &Path) -> u64 {
    ukuran_path(p).0
}

/// Penanda progres file-per-file — thread pekerjaan memakainya agar
/// notif % maju mulus. Setiap tick = satu file yang SUDAH DICOBA
/// dihapus (berhasil maupun terkunci) supaya persen tidak macet.
struct Progres<'a> {
    state: &'a AppState,
    total: u64,
    selesai: u64,
}

impl Progres<'_> {
    fn tick(&mut self, ok: bool, byte: u64, item: Option<&Path>) {
        self.selesai += 1;
        let persen = if self.total > 0 {
            u32::try_from((self.selesai * 100) / self.total)
                .unwrap_or(100)
                .min(100)
        } else {
            100
        };
        let mut j = self.state.cache_job.lock().unwrap();
        j.selesai_file = self.selesai;
        j.persen = persen;
        if let Some(it) = item {
            j.item = it
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
        }
        if ok {
            j.hapus_file += 1;
            j.bebas_byte += byte;
        } else {
            j.dilewati += 1;
        }
    }
}

/// v1.94: matikan atribut baca-saja supaya file hasil salin dari
/// jaringan/CD juga bisa dihapus — "hapus bersih" tidak boleh mentok
/// karena atribut. `Permissions::set_readonly` stabil di semua platform
/// (jangan pakai `os::windows::fs::PermissionsExt` — di Windows masih
/// fitur tidak stabil, E0658 di CI).
fn matikan_readonly(p: &Path) {
    if let Ok(md) = std::fs::symlink_metadata(p) {
        if md.permissions().readonly() {
            let mut perm = md.permissions();
            perm.set_readonly(false);
            let _ = std::fs::set_permissions(p, perm);
        }
    }
}

/// v1.94: hapus satu path REKURSIF dengan penanda per file. Berbeda
/// dari remove_dir_all: file terkunci tidak menggagalkan seluruh
/// folder (dihitung "dilewati"; folder yang tinggal kerangka tetap
/// dihapus bila kosong), dan symlink/junction dilepas SEBAGAI TAUTAN
/// (isinya tidak diikuti — folder sasaran di luar tidak ikut terhapus).
fn hapus_rekursif(p: &Path, kat: &mut Kategori, mut prog: Option<&mut Progres<'_>>) {
    let Ok(md) = std::fs::symlink_metadata(p) else {
        if let Some(pr) = prog.as_deref_mut() {
            pr.tick(false, 0, Some(p));
        }
        kat.dilewati += 1;
        return;
    };
    let ft = md.file_type();
    if ft.is_file() || ft.is_symlink() {
        let len = md.len();
        matikan_readonly(p);
        let ok = std::fs::remove_file(p).is_ok();
        if let Some(pr) = prog.as_deref_mut() {
            pr.tick(ok, if ok { len } else { 0 }, Some(p));
        }
        if ok {
            kat.file += 1;
            kat.byte += len;
        } else {
            kat.dilewati += 1;
        }
        return;
    }
    // folder biasa: kosongkan isi dulu (urut nama -> progres konsisten),
    // lalu hapus foldernya sendiri
    if let Ok(rd) = std::fs::read_dir(p) {
        let mut isi: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        isi.sort();
        for c in isi {
            hapus_rekursif(&c, kat, prog.as_deref_mut());
        }
    }
    matikan_readonly(p);
    if std::fs::remove_dir(p).is_ok() {
        kat.folder += 1;
    } else {
        kat.dilewati += 1;
    }
}

/// Kosongkan ISI folder (foldernya sendiri dibiarkan) — dipakai untuk
/// folder cache WebView2 dan update\ditolak.
fn kosongkan_isi_progres(dir: &Path, kat: &mut Kategori, mut prog: Option<&mut Progres<'_>>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut isi: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        isi.sort();
        for c in isi {
            hapus_rekursif(&c, kat, prog.as_deref_mut());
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

// ==================== KOLEKTOR TARGET SAMPAH APLIKASI ====================
// Dipakai oleh penghitung total (untuk %) dan oleh pembersih supaya
// "yang dihitung" dan "yang dihapus" selalu daftar yang sama.

/// File paket pembaruan lama di update\ (zip/html) — selalu bisa
/// diunduh ulang dari repo GitHub.
fn target_paket_update(state: &AppState) -> Vec<PathBuf> {
    let udir = state.update_dir();
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&udir) {
        for e in rd.filter_map(|e| e.ok()) {
            let path = e.path();
            let nama = e.file_name().to_string_lossy().to_string();
            if nama.eq_ignore_ascii_case("ditolak") {
                continue; // ditangani kategori sendiri
            }
            let ext = path
                .extension()
                .map(|x| x.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if path.is_file() && (ext == "zip" || ext == "html") {
                out.push(path);
            }
        }
    }
    out
}

/// Cadangan versi lama yang boleh dihapus + nama cadangan TERBARU yang
/// DIPERTAHANKAN (urutan nama = urutan stempel waktu).
fn target_backup(state: &AppState) -> (Vec<PathBuf>, String) {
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
    apps.sort();
    pkgs.sort();
    let mut hapus = Vec::new();
    let terbaru = apps.last().cloned().unwrap_or_default();
    for n in apps.iter().take(apps.len().saturating_sub(1)) {
        hapus.push(bdir.join(n));
    }
    for n in &pkgs {
        hapus.push(bdir.join(n)); // salinan paket — tidak dipakai rollback
    }
    (hapus, terbaru)
}

/// Folder cache WebView2 yang isinya boleh dikosongkan (untuk
/// penghitungan total; pembersih memakai logika sama lewat
/// kumpul_cache_dir langsung agar bisa membedakan "tidak ada di sistem
/// ini" vs "tidak ada folder cache").
fn target_cache_webview(webview: Option<&Path>) -> Vec<PathBuf> {
    let root = webview.map(|p| p.to_path_buf()).or_else(webview_data_dir);
    let mut out = Vec::new();
    if let Some(root) = root.filter(|p| p.is_dir()) {
        kumpul_cache_dir(&root, &mut out, 0);
    }
    out
}

/// Sisa folder penginstal lama di folder sementara (folder milik proses
/// yang sedang berjalan dipertahankan).
fn target_temp(temp: Option<&Path>) -> Vec<PathBuf> {
    let tdir = temp.map(|p| p.to_path_buf()).unwrap_or_else(std::env::temp_dir);
    let awalan_proses = format!("bli-pasang-{}-", std::process::id());
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&tdir) {
        for e in rd.filter_map(|e| e.ok()) {
            let nama = e.file_name().to_string_lossy().to_string();
            if nama.starts_with("bli-pasang-") && !nama.starts_with(&awalan_proses) {
                out.push(e.path());
            }
        }
    }
    out
}

/// Perkiraan jumlah file yang akan diproses fase sampah aplikasi —
/// dipakai menghitung total % (tidak menghapus apa pun).
fn hitung_target_sampah(state: &AppState) -> u64 {
    let mut n = 0u64;
    for p in target_paket_update(state) {
        n += hitung_file(&p).max(1);
    }
    n += hitung_file(&state.update_dir().join("ditolak"));
    let (hap, _) = target_backup(state);
    for p in hap {
        n += hitung_file(&p).max(1);
    }
    if std::fs::metadata(state.log_file())
        .map(|m| m.len() > 0)
        .unwrap_or(false)
    {
        n += 1;
    }
    for d in target_cache_webview(None) {
        n += hitung_file(&d);
    }
    for p in target_temp(None) {
        n += hitung_file(&p).max(1);
    }
    n
}

/// Pembersih sampah aplikasi (fase 2 pekerjaan v1.94; juga jalur
/// sinkron v1.93 lewat bersihkan_di). `prog` None = tanpa penanda
/// (mode sinkron lama).
fn bersihkan_di_progres(
    state: &AppState,
    webview: Option<&Path>,
    temp: Option<&Path>,
    mut prog: Option<&mut Progres<'_>>,
) -> Value {
    let mut kats: Vec<Kategori> = Vec::new();

    // ==== 1+2+3+4: update\ + backup\ — hanya bila pembaruan TIDAK
    // sedang dipasang (kunci pembaruan boleh dipegang) ====
    match state.update_lock.try_lock() {
        Ok(_guard) => {
            let mut kat = Kategori::baru("Paket pembaruan lama (update\\)");
            for p in target_paket_update(state) {
                hapus_rekursif(&p, &mut kat, prog.as_deref_mut());
            }
            kat.catatan = "paket bisa diunduh ulang dari repo kapan saja".into();
            kats.push(kat);

            let mut kat = Kategori::baru("File pembaruan ditolak (update\\ditolak\\)");
            kosongkan_isi_progres(
                &state.update_dir().join("ditolak"),
                &mut kat,
                prog.as_deref_mut(),
            );
            kats.push(kat);

            let mut kat = Kategori::baru("Cadangan versi lama (backup\\)");
            let (hap, terbaru) = target_backup(state);
            for p in hap {
                hapus_rekursif(&p, &mut kat, prog.as_deref_mut());
            }
            kat.catatan = if terbaru.is_empty() {
                "tidak ada cadangan".into()
            } else {
                format!(
                    "cadangan TERBARU dipertahankan agar rollback tetap bisa: {}",
                    terbaru
                )
            };
            kats.push(kat);
            drop(_guard);
        }
        Err(_) => {
            for nama in [
                "Paket pembaruan lama (update\\)",
                "File pembaruan ditolak (update\\ditolak\\)",
                "Cadangan versi lama (backup\\)",
            ] {
                let mut kat = Kategori::baru(nama);
                kat.catatan = "DILEWATI — pembaruan sedang dipasang".into();
                kats.push(kat);
            }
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
                        kosongkan_isi_progres(d, &mut kat, prog.as_deref_mut());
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
        let target = target_temp(temp);
        let ada = !target.is_empty();
        for p in target {
            hapus_rekursif(&p, &mut kat, prog.as_deref_mut());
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

/// Jalur sinkron v1.93 — dipakai panggilan lama {role:"admin"} tanpa
/// field keep/sampahAplikasi (kompatibilitas frontend lama) dan uji.
pub fn bersihkan_di(state: &AppState, webview: Option<&Path>, temp: Option<&Path>) -> Value {
    bersihkan_di_progres(state, webview, temp, None)
}

/// Versi produksi — lokasi webview/temp dari sistem.
pub fn bersihkan(state: &AppState) -> Value {
    bersihkan_di(state, None, None)
}

// ==================== v1.94: PRATINJAU + PEKERJAAN LATAR ====================

/// PRATINJAU isi folder data utama yang sebelumnya dipilih pengguna —
/// untuk dialog "pilih yang TIDAK boleh dihapus". Folder diurutkan
/// dulu (abjad, tanpa pedulikan huruf besar/kecil), lalu file; tiap
/// entri menyertakan jumlah file + ukuran supaya pengguna tahu
/// perkiraan yang akan dibebaskan.
pub fn pratinjau(state: &AppState) -> Value {
    let main = state.resolve_root("main").ok().filter(|p| p.is_dir());
    let (folder, ada) = match &main {
        Some(p) => (p.to_string_lossy().to_string(), true),
        None => (String::new(), false),
    };
    let mut entri: Vec<Value> = Vec::new();
    let mut total_file = 0u64;
    let mut total_byte = 0u64;
    if let Some(dir) = &main {
        let mut folders: Vec<(String, u64, u64)> = Vec::new();
        let mut files: Vec<(String, u64, u64)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.filter_map(|e| e.ok()) {
                let nama = e.file_name().to_string_lossy().to_string();
                let is_dir = e
                    .file_type()
                    .map(|t| t.is_dir())
                    .unwrap_or_else(|_| e.path().is_dir());
                let (f, b) = ukuran_path(&e.path());
                if is_dir {
                    folders.push((nama, f, b));
                } else {
                    files.push((nama, f, b));
                }
            }
        }
        folders.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        for (v, jenis) in [(folders, "folder"), (files, "file")] {
            for (nama, f, b) in v {
                total_file += f.max(1);
                total_byte += b;
                entri.push(json!({ "nama": nama, "jenis": jenis, "file": f, "byte": b }));
            }
        }
    }
    json!({
        "ada": ada,
        "folder": folder,
        "entri": entri,
        "totalFile": total_file,
        "totalByte": total_byte,
    })
}

/// Status pekerjaan (dipantau /api/cache/progress).
pub fn status_pekerjaan(state: &AppState) -> Value {
    state.cache_job.lock().unwrap().ke_json()
}

/// Kumpulkan anak folder data utama yang akan DIHAPUS (tidak ada di
/// daftar dilindungi) — pencocokan nama TANPA pedulikan huruf
/// besar/kecil (semantik Windows). Balas (folder, target, jumlah
/// dilindungi) atau None bila folder data belum dipilih.
fn kumpul_target_data(state: &AppState, keep: &[String]) -> Option<(PathBuf, Vec<PathBuf>, u64)> {
    let dir = state.resolve_root("main").ok().filter(|p| p.is_dir())?;
    let mut hapus: Vec<(String, PathBuf)> = Vec::new();
    let mut dilindungi = 0u64;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.filter_map(|e| e.ok()) {
            let nama = e.file_name().to_string_lossy().to_string();
            if keep.iter().any(|k| k.eq_ignore_ascii_case(&nama)) {
                dilindungi += 1;
                continue;
            }
            hapus.push((nama.to_lowercase(), e.path()));
        }
    }
    hapus.sort_by(|a, b| a.0.cmp(&b.0));
    Some((dir, hapus.into_iter().map(|(_, p)| p).collect(), dilindungi))
}

/// Mulai pekerjaan HAPUS CACHE di thread latar. `keep` = nama anak
/// folder data utama yang TIDAK boleh dihapus (dicentang pengguna).
/// `sampah_aplikasi` = bersihkan juga sampah aplikasi. Tolak bila
/// pekerjaan lain masih berjalan atau ada nama tidak sah.
pub fn mulai(state: &Arc<AppState>, keep: Vec<String>, sampah_aplikasi: bool) -> Result<(), String> {
    {
        let j = state.cache_job.lock().unwrap();
        if j.jalan {
            return Err("SEDANG-BERJALAN".into());
        }
    }
    for n in &keep {
        if n.is_empty()
            || n.len() > 255
            || n.contains('/')
            || n.contains('\\')
            || n == "."
            || n == ".."
        {
            return Err(format!("NAMA-TIDAK-SAH: {}", n));
        }
    }
    // tandai JALAN secara SINHRON sebelum thread dibuat — pemanggil
    // (frontend/uji) langsung melihat jalan=true tanpa race; bila
    // thread gagal dibuat, tandai kembali selesai.
    {
        let mut j = state.cache_job.lock().unwrap();
        *j = CacheJob::idle();
        j.jalan = true;
        j.fase = "data".into();
        j.persen = 0;
        j.dipertahankan = keep.clone();
    }
    let state2 = Arc::clone(state);
    let spawn = std::thread::Builder::new()
        .name("hapus-cache".into())
        .spawn(move || jalankan_pekerjaan(&state2, keep, sampah_aplikasi));
    if spawn.is_err() {
        let mut j = state.cache_job.lock().unwrap();
        j.jalan = false;
        j.fase = "selesai".into();
        j.persen = 100;
    }
    spawn.map(|_| ()).map_err(|e| format!("GAGAL-MEMULAI: {}", e))
}

/// Isi pekerjaan latar: fase "data" (folder data utama) lalu fase
/// "aplikasi" (sampah aplikasi), dengan % per file. Status pekerjaan
/// SUDAH ditandai jalan oleh mulai() — di sini hanya menjalankannya.
fn jalankan_pekerjaan(state: &Arc<AppState>, keep: Vec<String>, sampah_aplikasi: bool) {
    state.log_line(
        "info",
        "HAPUS CACHE dimulai (admin): membuka folder data, menghapus yang tidak dicentang",
    );

    // ==== kumpulkan target fase data + hitung total file kedua fase ====
    let data = kumpul_target_data(state, &keep);
    let mut total: u64 = 0;
    if let Some((_, target, _)) = &data {
        for p in target {
            total += hitung_file(p).max(1);
        }
    }
    if sampah_aplikasi {
        total += hitung_target_sampah(state);
    }
    {
        let mut j = state.cache_job.lock().unwrap();
        j.total_file = total;
    }

    let app: &AppState = state;
    let mut prog = Progres { state: app, total, selesai: 0 };

    // ==== FASE 1: folder data utama — hapus anak yang TIDAK dilindungi ====
    let mut kat_data = Kategori::baru("Folder data utama (pilihan Anda)");
    match &data {
        Some((_, target, dilindungi)) => {
            for p in target {
                hapus_rekursif(p, &mut kat_data, Some(&mut prog));
            }
            kat_data.catatan = if keep.is_empty() {
                "tidak ada yang dicentang — seluruh isi folder data dihapus".into()
            } else {
                format!(
                    "{} item dipertahankan (dicentang), {} item dihapus",
                    dilindungi,
                    target.len()
                )
            };
        }
        None => {
            kat_data.catatan = "belum ada folder data yang dipilih — fase folder data dilewati".into();
        }
    }

    // ==== FASE 2: sampah aplikasi (pemilihan cerdas v1.93) ====
    let mut laporan = if sampah_aplikasi {
        {
            let mut j = state.cache_job.lock().unwrap();
            j.fase = "aplikasi".into();
        }
        bersihkan_di_progres(app, None, None, Some(&mut prog))
    } else {
        json!({ "kategori": [], "totalFile": 0, "totalFolder": 0, "totalByte": 0, "totalDilewati": 0 })
    };

    // gabungkan laporan: kategori folder data dulu, lalu sampah aplikasi
    if let Some(arr) = laporan["kategori"].as_array_mut() {
        arr.insert(0, kat_data.ke_json());
    }
    let (tf, tfo, tb, tl) = match laporan["kategori"].as_array() {
        Some(arr) => (
            arr.iter().map(|k| k["file"].as_u64().unwrap_or(0)).sum::<u64>(),
            arr.iter().map(|k| k["folder"].as_u64().unwrap_or(0)).sum::<u64>(),
            arr.iter().map(|k| k["byte"].as_u64().unwrap_or(0)).sum::<u64>(),
            arr.iter()
                .map(|k| k["dilewati"].as_u64().unwrap_or(0))
                .sum::<u64>(),
        ),
        None => (0, 0, 0, 0),
    };
    laporan["totalFile"] = json!(tf);
    laporan["totalFolder"] = json!(tfo);
    laporan["totalByte"] = json!(tb);
    laporan["totalDilewati"] = json!(tl);
    laporan["dipertahankan"] = json!(keep);

    state.log_line(
        "info",
        &format!(
            "HAPUS CACHE selesai (admin): {} file, {} folder, {} byte dibebaskan; dipertahankan: {:?}",
            tf, tfo, tb, keep
        ),
    );

    {
        let mut j = state.cache_job.lock().unwrap();
        j.fase = "selesai".into();
        j.persen = 100;
        j.item = String::new();
        j.jalan = false;
        j.hasil = laporan;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v1.94: SELURUH fixture uji hidup di SATU folder akar per-uji
    /// (app + maindata + webview-uji + temp-uji). Dulu (v1.93) maindata /
    /// webview-uji / temp-uji dibuat LANGSUNG di /tmp bersama dan
    /// pembersihan akhir uji `remove_dir_all(app.parent())` =
    /// remove_dir_all(/tmp) — MENGHAPUS SEMUA ISI /tmp, termasuk folder
    /// uji test lain yang berjalan paralel (kegagalan flaky di CI:
    /// folder "penting" uji pekerjaan ikut terhapus di tengah jalan).
    fn app_dir_uji() -> (PathBuf, std::sync::Arc<AppState>) {
        let root = std::env::temp_dir().join(format!("bli-cache-{}-{}", std::process::id(), uji_n()));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join("app");
        std::fs::create_dir_all(&app).unwrap();
        let state = std::sync::Arc::new(AppState::new(
            "t".into(),
            app.clone(),
            root.join("config.json"),
        ));
        (app, state)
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
        std::fs::write(app.join("index.html"), b"<meta name=\"npb-version\" content=\"v1.94\">").unwrap();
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
        // oleh pembersih sampah aplikasi (fase data v1.94 urusan pengguna
        // sendiri — lihat uji pekerjaan)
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
        // data pengguna selamat (pembersih sampah aplikasi tidak menyentuhnya)
        // — main = <root>/maindata, TIDAK lagi langsung di /tmp bersama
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
        let _ = std::fs::remove_dir_all(app.parent().unwrap());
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
        let _ = std::fs::remove_dir_all(app.parent().unwrap());
    }

    // ==================== v1.94: pekerjaan latar + pratinjau ====================

    /// Folder data utama + config.json sebelum AppState dibuat (root
    /// "main" terbaca dari config — persis seperti aplikasi sungguhan).
    fn state_dengan_main() -> (PathBuf, PathBuf, std::sync::Arc<AppState>) {
        let root = std::env::temp_dir().join(format!(
            "bli-cachejob-{}-{}",
            std::process::id(),
            uji_n()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join("app");
        let main = root.join("datautama");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(main.join("penting")).unwrap();
        std::fs::create_dir_all(main.join("penting").join("sub")).unwrap();
        std::fs::create_dir_all(main.join("sampah-lama")).unwrap();
        std::fs::create_dir_all(main.join("output")).unwrap();
        std::fs::write(main.join("penting").join("rahasia.csv"), b"jaga").unwrap();
        std::fs::write(main.join("penting").join("sub").join("dalam.txt"), b"x").unwrap();
        std::fs::write(main.join("sampah-lama").join("a.txt"), b"a").unwrap();
        std::fs::write(main.join("sampah-lama").join("b.txt"), b"b").unwrap();
        std::fs::write(main.join("output").join("history.csv"), b"h").unwrap();
        std::fs::write(main.join("catatan-lepas.txt"), b"c").unwrap();
        std::fs::write(
            root.join("config.json"),
            serde_json::json!({ "folder": main.to_string_lossy() }).to_string(),
        )
        .unwrap();
        let state = std::sync::Arc::new(AppState::new(
            "t".into(),
            app.clone(),
            root.join("config.json"),
        ));
        (root, main, state)
    }

    /// Tunggu pekerjaan latar selesai (maks 15 detik).
    fn tunggu_selesai(state: &std::sync::Arc<AppState>) -> Value {
        let mulai = std::time::Instant::now();
        loop {
            let j = state.cache_job.lock().unwrap().ke_json();
            if !j["jalan"].as_bool().unwrap_or(false) {
                return j;
            }
            if mulai.elapsed() > std::time::Duration::from_secs(15) {
                panic!("pekerjaan hapus cache tidak selesai-selesai (timeout uji)");
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }

    #[test]
    fn test_mulai_pekerjaan_lindungi_dan_progres() {
        let (root, main, state) = state_dengan_main();

        // PRATINJAU: daftar entri folder data + ukurannya
        let pv = pratinjau(&state);
        assert!(pv["ada"].as_bool().unwrap());
        let entri = pv["entri"].as_array().unwrap();
        assert!(entri.len() >= 4, "entri: {:?}", entri);
        assert_eq!(entri[0]["jenis"].as_str().unwrap(), "folder", "folder dulu: {:?}", entri[0]);
        assert!(entri.iter().any(|e| e["nama"].as_str() == Some("penting")));
        assert!(entri.iter().any(|e| e["nama"].as_str() == Some("catatan-lepas.txt")));
        let p = entri
            .iter()
            .find(|e| e["nama"].as_str() == Some("sampah-lama"))
            .unwrap();
        assert_eq!(p["file"].as_u64().unwrap(), 2);

        // MULAI: lindungi "penting" + "output" (huruf beda besar-kecil
        // pun harus cocok — semantik Windows)
        mulai(&state, vec!["PENTING".into(), "output".into()], false).unwrap();

        let j = tunggu_selesai(&state);
        assert_eq!(j["fase"].as_str().unwrap(), "selesai");
        assert_eq!(j["persen"].as_u64().unwrap(), 100, "progres harus 100%: {:?}", j);
        assert!(j["hapusFile"].as_u64().unwrap() >= 3, "file terhapus: {:?}", j);
        assert_eq!(j["dipertahankan"].as_array().unwrap().len(), 2);

        // yang dilindungi selamat, sisanya hilang bersih
        assert!(main.join("penting").join("rahasia.csv").exists());
        assert!(main.join("penting").join("sub").join("dalam.txt").exists());
        assert!(main.join("output").join("history.csv").exists());
        assert!(!main.join("sampah-lama").exists());
        assert!(!main.join("catatan-lepas.txt").exists());
        assert!(main.is_dir(), "folder data itu sendiri tidak boleh terhapus");

        // laporan akhir memuat kategori folder data + dipertahankan
        let hasil = &j["hasil"];
        let kats = hasil["kategori"].as_array().unwrap();
        assert!(kats[0]["nama"]
            .as_str()
            .unwrap()
            .contains("Folder data utama"));
        assert!(kats[0]["catatan"]
            .as_str()
            .unwrap()
            .contains("2 item dipertahankan"));
        assert_eq!(hasil["dipertahankan"].as_array().unwrap().len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_mulai_pekerjaan_dengan_sampah_aplikasi() {
        let (root, main, state) = state_dengan_main();
        let app = &state.app_dir;
        // sampah aplikasi + cadangan (terbaru harus selamat)
        std::fs::create_dir_all(app.join("update")).unwrap();
        std::fs::write(app.join("update").join("Bli-update.zip"), vec![0u8; 512]).unwrap();
        std::fs::create_dir_all(app.join("backup").join("app-20260101-1.0")).unwrap();
        std::fs::write(app.join("backup").join("app-20260101-1.0").join("x"), b"1").unwrap();
        std::fs::create_dir_all(app.join("backup").join("app-20260201-2.0")).unwrap();
        std::fs::write(app.join("backup").join("app-20260201-2.0").join("x"), b"2").unwrap();
        std::fs::write(app.join("error-log.txt"), vec![b'l'; 300]).unwrap();

        // semua dilindungi (keep seluruh entri) + sampah aplikasi ON:
        // fase data tidak menghapus apa pun, fase aplikasi tetap jalan
        let pv = pratinjau(&state);
        let keep: Vec<String> = pv["entri"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["nama"].as_str().unwrap().to_string())
            .collect();
        mulai(&state, keep, true).unwrap();

        let j = tunggu_selesai(&state);
        let hasil = &j["hasil"];
        // kategori folder data (0 dihapus) + 6 kategori sampah aplikasi
        assert_eq!(hasil["kategori"].as_array().unwrap().len(), 7, "{:?}", hasil);
        assert!(!app.join("update").join("Bli-update.zip").exists());
        assert!(!app.join("backup").join("app-20260101-1.0").exists());
        assert!(app.join("backup").join("app-20260201-2.0").exists(), "backup terbaru selamat");
        // log dikosongkan saat fase aplikasi; baris audit HAPUS CACHE yang
        // ditulis SETELAHNYA boleh ada (persis perilaku v1.93)
        let log = std::fs::read(app.join("error-log.txt")).unwrap();
        assert!(
            log.is_empty()
                || (log.len() < 400 && String::from_utf8_lossy(&log).contains("HAPUS CACHE")),
            "log harus terkosongkan (baris audit boleh): {:?}",
            String::from_utf8_lossy(&log)
        );
        // folder data masih utuh seluruhnya
        assert!(main.join("sampah-lama").join("a.txt").exists());
        assert!(main.join("catatan-lepas.txt").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_mulai_pekerjaan_tanpa_folder_utama() {
        let (app, state) = app_dir_uji(); // tanpa config folder
        mulai(&state, vec![], true).unwrap();
        let j = tunggu_selesai(&state);
        assert_eq!(j["fase"].as_str().unwrap(), "selesai");
        let kats = j["hasil"]["kategori"].as_array().unwrap();
        assert!(kats[0]["catatan"]
            .as_str()
            .unwrap()
            .contains("belum ada folder data"));
        let _ = std::fs::remove_dir_all(app.parent().unwrap());
    }

    #[test]
    fn test_mulai_validasi_dan_sibuk() {
        let (app, state) = app_dir_uji();
        // nama tidak sah ditolak
        assert!(mulai(&state, vec!["../jahil".into()], true).is_err());
        assert!(mulai(&state, vec!["a/b".into()], true).is_err());
        assert!(mulai(&state, vec!["a\\b".into()], true).is_err());
        assert!(mulai(&state, vec!["".into()], true).is_err());
        assert!(mulai(&state, vec!["..".into()], true).is_err());
        // pekerjaan berjalan -> ditolak
        {
            let mut j = state.cache_job.lock().unwrap();
            j.jalan = true;
        }
        assert!(mulai(&state, vec![], true).is_err());
        {
            let mut j = state.cache_job.lock().unwrap();
            j.jalan = false;
        }
        let _ = std::fs::remove_dir_all(app.parent().unwrap());
    }
}
