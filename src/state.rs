// Keadaan bersama aplikasi: token, root folder, config tersimpan, dan akses
// ke aset HTML yang tertanam (terkompresi gzip) di dalam exe.

use crate::paths::ApiError;
use crate::update;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
/// index.html bawaan exe, terkompresi gzip saat build (lihat build.rs dan
/// src/frontend.rs — sumber frontend kini konstanta Rust): ukuran tertanam
/// jauh lebih kecil (isi asli ~733 KB) sehingga exe, paket pembaruan, dan
/// folder cadangan ikut ringan.
static BUILTIN_HTML_GZ: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/embed/index.html.gz"));

/// Dekompresi gzip html bawaan (dipanggil sekali per proses).
fn decompress_builtin() -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    let ok = flate2::read::GzDecoder::new(BUILTIN_HTML_GZ)
        .read_to_end(&mut out)
        .map(|n| n > 0)
        .unwrap_or(false);
    if ok {
        return out;
    }
    // cadangan tak terduga (gzip rusak — seharusnya tidak pernah): pakai
    // index.html terpasang di sebelah exe bila ada (v1.82: sumber lama
    // assets/index.html sudah tidak ada — frontend kini bersumber dari
    // src/frontend.rs)
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        if let Ok(b) = std::fs::read(dir.join("index.html")) {
            return b;
        }
    }
    Vec::new()
}

/// Cache html bawaan hasil dekompresi (v1.76). Dulu html didekompresi
/// ulang (~3,6 ms) pada SETIAP `GET /` dan DUA kali pada SETIAP
/// `/api/versions`; kini hanya sekali per jalannya aplikasi. Biaya RAM
/// ±0,7 MB setelah halaman pertama dimuat — sepele dibanding memori
/// WebView2, dan jauh lebih murah dari CPU yang terbakar tiap permintaan.
static BUILTIN_HTML: OnceLock<Arc<[u8]>> = OnceLock::new();

/// Isi index.html bawaan exe (hasil dekompresi gzip, ter-cache).
pub fn builtin_html() -> Arc<[u8]> {
    BUILTIN_HTML
        .get_or_init(|| Arc::from(decompress_builtin()))
        .clone()
}

/// Cache versi npb-version html bawaan (v1.76) — diparse sekali;
/// `/api/versions` tidak lagi menyentuh byte html sama sekali.
static BUILTIN_VERSION: OnceLock<String> = OnceLock::new();

/// Versi npb-version dari html bawaan (string pendek, ter-cache).
pub fn builtin_version() -> String {
    BUILTIN_VERSION
        .get_or_init(|| update::parse_version(&builtin_html()).unwrap_or_default())
        .clone()
}

/// Config host yang tersimpan permanen (lokasi folder data utama).
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct StoredConfig {
    #[serde(default)]
    pub folder: String,
    /// v1.83: token bot Telegram untuk OTP persetujuan pembaruan (kosong =
    /// fitur OTP nonaktif). Tersimpan permanen di config.json (default
    /// Windows: %LOCALAPPDATA%\Bli\config.json) — bila token hilang/rotasi,
    /// sunting file itu saat aplikasi tertutup.
    #[serde(default)]
    pub otp_bot_token: String,
    /// v1.83: chat id Telegram tujuan OTP (mis. "123456789" atau "-100…").
    #[serde(default)]
    pub otp_chat_id: String,
}

/// Tipe proxy event-loop (hanya Windows; dipakai dialog folder & fokus jendela).
#[cfg(windows)]
pub type LoopProxy = tao::event_loop::EventLoopProxy<crate::winapp::UserEvent>;

/// Entri cache untuk index.html kustom (v1.76): byte html + versi hasil
/// parse, sah selama mtime/ukuran file tidak berubah.
struct CustomCache {
    mtime_ns: u64,
    len: u64,
    html: Arc<[u8]>,
    /// None = file ada tapi tidak valid (tanpa npb-version).
    version: Option<String>,
}

/// Hasil baca index.html kustom (untuk update.rs).
pub struct CustomHtml {
    pub html: Arc<[u8]>,
    pub version: Option<String>,
}

pub struct AppState {
    pub token: String,
    /// Folder aplikasi (di sebelah exe): update/, backup/, error-log.txt,
    /// index.html versi terpasang.
    pub app_dir: PathBuf,
    /// Lokasi file config (permanen).
    pub config_path: PathBuf,
    /// Jalur exe DIKUNCI sejak mulai (di Linux current_exe mengikuti inode
    /// yang di-rename; dikunci agar penggantian exe tetap akurat).
    pub exe_path: PathBuf,
    /// Peta root -> folder asli. "main" = folder data utama, "src" = folder aplikasi.
    pub roots: Mutex<HashMap<String, PathBuf>>,
    pub cfg: Mutex<StoredConfig>,
    /// Kunci agar update/apply & rollback tidak berjalan bersamaan.
    pub update_lock: Mutex<()>,
    /// v1.83/v1.87: persetujuan pembaruan lewat TOMBOL Telegram (satu
    /// permintaan aktif, berlaku 5 menit). Arc supaya thread polling
    /// getUpdates Telegram bisa membaginya dengan endpoint API.
    pub otp: Arc<Mutex<crate::otp::OtpStore>>,
    /// v1.87: pemasangan otomatis aplikasi pendukung — status per id alat
    /// ("berjalan"/"selesai"/"gagal") dipantau frontend lewat
    /// /api/deteksi/status. Hanya terisi di Windows (pemasangan otomatis
    /// tidak didukung di sistem lain).
    pub pasang: Mutex<HashMap<String, crate::deteksi::InfoPasang>>,
    /// Cache index.html kustom (v1.76) — lihat `read_custom`.
    custom_cache: Mutex<Option<CustomCache>>,
    /// v1.94: status pekerjaan HAPUS CACHE (thread latar) — dipantau
    /// frontend lewat /api/cache/progress untuk notif persentase.
    pub cache_job: Mutex<crate::cache::CacheJob>,
    #[cfg(windows)]
    pub proxy: Mutex<Option<LoopProxy>>,
}

impl AppState {
    pub fn new(token: String, app_dir: PathBuf, config_path: PathBuf) -> Self {
        let mut roots = HashMap::new();
        roots.insert("src".to_string(), app_dir.clone());
        let cfg: StoredConfig = std::fs::read(&config_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if !cfg.folder.is_empty() {
            roots.insert("main".to_string(), PathBuf::from(&cfg.folder));
        }
        Self {
            token,
            app_dir: app_dir.clone(),
            config_path,
            exe_path: std::env::current_exe()
                .unwrap_or_else(|_| app_dir.join("Bli.exe")),
            roots: Mutex::new(roots),
            cfg: Mutex::new(cfg),
            update_lock: Mutex::new(()),
            otp: Arc::new(Mutex::new(crate::otp::OtpStore::new())),
            pasang: Mutex::new(HashMap::new()),
            custom_cache: Mutex::new(None),
            cache_job: Mutex::new(crate::cache::CacheJob::idle()),
            #[cfg(windows)]
            proxy: Mutex::new(None),
        }
    }

    #[cfg(windows)]
    pub fn set_proxy(&self, p: LoopProxy) {
        if let Ok(mut guard) = self.proxy.lock() {
            *guard = Some(p);
        }
    }

    /// Cari folder asli untuk sebuah root.
    pub fn resolve_root(&self, root: &str) -> Result<PathBuf, ApiError> {
        self.roots
            .lock()
            .unwrap()
            .get(root)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("Folder root '{}' tidak dikenal", root)))
    }

    fn save_config(&self) {
        let json = serde_json::to_string_pretty(&*self.cfg.lock().unwrap()).unwrap_or_default();
        if let Some(parent) = self.config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = self.config_path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &self.config_path);
        }
    }

    /// Catat folder data utama (dipilih lewat dialog) — tersimpan permanen.
    pub fn set_main_folder(&self, path: PathBuf) {
        let folder = path.to_string_lossy().to_string();
        self.roots.lock().unwrap().insert("main".to_string(), path);
        self.cfg.lock().unwrap().folder = folder;
        self.save_config();
    }

    /// v1.89: catat folder SUMBER custom (tombol PILIH FOLDER di tab
    /// PERUBAHAN FRAC/KDSB/MINOR). Tiap pemilihan mendapat kunci root
    /// sendiri ("custom1", "custom2", ...) sehingga beberapa tab boleh
    /// memakai folder berbeda dalam satu sesi. Kunci dipakai jembatan fs
    /// (root /api/fs/*) dan mesin perubahan native (customRootKey).
    pub fn register_custom_root(&self, path: PathBuf) -> String {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        let key = format!("custom{}", n);
        self.roots.lock().unwrap().insert(key.clone(), path);
        key
    }

    /// Lupakan folder data utama (endpoint "release").
    pub fn clear_main_folder(&self) {
        self.roots.lock().unwrap().remove("main");
        self.cfg.lock().unwrap().folder = String::new();
        self.save_config();
    }

    pub fn custom_html_path(&self) -> PathBuf {
        self.app_dir.join("index.html")
    }
    pub fn update_dir(&self) -> PathBuf {
        self.app_dir.join("update")
    }
    pub fn backup_dir(&self) -> PathBuf {
        self.app_dir.join("backup")
    }
    pub fn log_file(&self) -> PathBuf {
        self.app_dir.join("error-log.txt")
    }
    /// Daftar file yang dipasang oleh pembaruan (manifest "menyeluruh").
    pub fn installed_files_path(&self) -> PathBuf {
        self.app_dir.join("installed-files.json")
    }
    /// Nama file exe yang sedang berjalan (mis. "Bli.exe").
    pub fn exe_name(&self) -> String {
        self.exe_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Bli.exe".to_string())
    }

    /// v1.83: apakah fitur OTP persetujuan pembaruan AKTIF (token bot dan
    /// chat id Telegram keduanya terisi di config.json).
    pub fn otp_enabled(&self) -> bool {
        let c = self.cfg.lock().unwrap();
        !c.otp_bot_token.trim().is_empty() && !c.otp_chat_id.trim().is_empty()
    }

    /// v1.83: simpan konfigurasi OTP Telegram (token bot + chat id).
    /// Kosong-kosong = nonaktifkan. Tersimpan permanen di config.json.
    pub fn set_otp_config(&self, bot_token: &str, chat_id: &str) {
        {
            let mut c = self.cfg.lock().unwrap();
            c.otp_bot_token = bot_token.trim().to_string();
            c.otp_chat_id = chat_id.trim().to_string();
        }
        self.save_config();
    }

    /// Baca index.html kustom beserta versinya, dengan CACHE mtime+ukuran
    /// (v1.76). File hanya dibaca penuh + dipindai npb-version bila waktu
    /// ubah atau ukurannya berbeda dari cache — dulu dibaca ulang (~733 KB)
    /// pada setiap permintaan halaman/versi. None = file tidak ada.
    pub fn read_custom(&self) -> Option<CustomHtml> {
        let path = self.custom_html_path();
        let meta = std::fs::metadata(&path).ok()?;
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let len = meta.len();
        {
            let guard = self.custom_cache.lock().unwrap();
            if let Some(c) = guard.as_ref() {
                if c.mtime_ns == mtime_ns && c.len == len {
                    return Some(CustomHtml {
                        html: c.html.clone(),
                        version: c.version.clone(),
                    });
                }
            }
        }
        let bytes = std::fs::read(&path).ok()?;
        let version = update::parse_version(&bytes);
        let entry = CustomCache {
            mtime_ns,
            len,
            html: Arc::from(bytes),
            version: version.clone(),
        };
        let out = CustomHtml {
            html: entry.html.clone(),
            version,
        };
        *self.custom_cache.lock().unwrap() = Some(entry);
        Some(out)
    }

    /// Baca index.html kustom (cache) hanya bila VALID (memuat npb-version).
    /// None = tidak ada / tidak valid -> pemanggil memakai versi bawaan exe.
    pub fn read_custom_html(&self) -> Option<Arc<[u8]>> {
        let c = self.read_custom()?;
        if c.version.is_none() {
            return None;
        }
        Some(c.html)
    }

    /// HTML aktif: index.html kustom di sebelah exe bila valid; kalau
    /// tidak ada/tidak valid, versi bawaan exe (keduanya ter-cache).
    pub fn active_html(&self) -> Arc<[u8]> {
        self.read_custom_html().unwrap_or_else(builtin_html)
    }

    /// Versi HTML aktif (v1.76) — string pendek; tidak menyalin byte html.
    pub fn active_version(&self) -> String {
        match self.read_custom().and_then(|c| c.version) {
            Some(v) => v,
            None => builtin_version(),
        }
    }

    /// Apakah versi terpasang saat ini berasal dari file (bukan bawaan exe)?
    pub fn is_custom_active(&self) -> bool {
        self.read_custom_html().is_some()
    }

    /// Tambahkan satu baris ke error-log.txt (dipotong bila terlalu besar).
    pub fn log_line(&self, level: &str, msg: &str) {
        let line = format!(
            "[{}] [{}] {}\n",
            crate::timefmt::display(crate::timefmt::now_ms()),
            level,
            msg
        );
        let log_path = self.log_file();
        use std::io::Write;
        // batasi ukuran: mulai ulang file bila sudah > 2 MB
        if let Ok(meta) = std::fs::metadata(&log_path) {
            if meta.len() > 2_000_000 {
                let _ = std::fs::write(&log_path, line.as_bytes());
                return;
            }
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

/// Token acakah per-jalannya aplikasi (32 karakter heksadesimal).
pub fn new_token() -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        // cadangan deterministik — hampir tidak pernah terpakai
        let ms = crate::timefmt::now_ms();
        let pid = std::process::id() as u64;
        let a = ms ^ pid.rotate_left(32);
        let c = ms.wrapping_mul(3).wrapping_add(pid.wrapping_mul(7));
        b[..8].copy_from_slice(&a.to_le_bytes());
        b[8..].copy_from_slice(&c.to_le_bytes());
    }
    b.iter().map(|v| format!("{:02x}", v)).collect()
}

/// Nama tampilan sebuah folder ("D:\Data\NPB TITIP" -> "NPB TITIP").
pub fn folder_display_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| p.to_string_lossy().to_string())
}

/// v1.89: apakah sebuah string adalah kunci root SUMBER custom yang sah
/// ("custom" + angka, minimal satu digit). Dipakai memvalidasi
/// customRootKey dari halaman sebelum dipakai mesin perubahan native —
/// kunci lain ("main", "src", bebas) ditolak supaya halaman tidak bisa
/// mengarahkan mesin ke root mana pun selain folder pilihannya sendiri.
pub fn is_custom_root_key(k: &str) -> bool {
    match k.strip_prefix("custom") {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builtin_embedded() {
        let html = builtin_html();
        assert!(html.len() > 100_000, "index.html tertanam harus ikut di dalam exe");
        assert!(String::from_utf8_lossy(&html).contains("npb-version"));
    }

    #[test]
    fn test_token_format() {
        let t = new_token();
        assert_eq!(t.len(), 32);
        assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(t, new_token());
    }

    #[test]
    fn test_builtin_html_cache_konsisten() {
        // cache harus mengembalikan byte identik setiap panggilan (v1.76)
        let a = builtin_html();
        let b = builtin_html();
        assert_eq!(a.len(), b.len());
        assert!(!a.is_empty());
        assert_eq!(&a[..64.min(a.len())], &b[..64.min(b.len())]);
    }

    #[test]
    fn test_builtin_version_diparse_sekali() {
        let v = builtin_version();
        assert!(v.starts_with('v'), "versi bawaan harus v<angka>, dapat: {:?}", v);
        assert_eq!(v, builtin_version());
    }

    #[test]
    fn test_custom_cache_mtime() {
        let dir = std::env::temp_dir().join(format!("bli-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState::new("t".into(), dir.clone(), dir.join("test-config.json"));
        // belum ada index.html kustom
        assert!(state.read_custom().is_none());
        assert_eq!(state.active_version(), builtin_version());
        // pasang index kustom valid -> versi aktif ikut kustom
        std::fs::write(dir.join("index.html"), b"<meta name=\"npb-version\" content=\"v9.1\">x").unwrap();
        let c1 = state.read_custom().expect("kustom terbaca");
        assert_eq!(c1.version.as_deref(), Some("v9.1"));
        assert_eq!(state.active_version(), "v9.1");
        assert_eq!(state.is_custom_active(), true);
        // cache: mtime sama -> hasil konsisten tanpa baca ulang
        let c2 = state.read_custom().expect("kustom dari cache");
        assert_eq!(c2.version.as_deref(), Some("v9.1"));
        assert_eq!(c1.html.as_ref(), c2.html.as_ref());
        // file diganti -> mtime/ukuran berubah -> versi baru terbaca
        std::thread::sleep(std::time::Duration::from_millis(10));
        std::fs::write(dir.join("index.html"), b"<meta name=\"npb-version\" content=\"v9.2\">y").unwrap();
        assert_eq!(state.active_version(), "v9.2");
        // file tidak valid (tanpa npb-version) -> kembali ke versi bawaan
        std::thread::sleep(std::time::Duration::from_millis(10));
        std::fs::write(dir.join("index.html"), b"<html>tanpa meta versi</html>").unwrap();
        assert_eq!(state.active_version(), builtin_version());
        assert_eq!(state.is_custom_active(), false);
        // file dihapus -> tetap bawaan
        std::fs::remove_file(dir.join("index.html")).unwrap();
        assert!(state.read_custom().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_is_custom_root_key() {
        // v1.89: hanya "custom<angka>" yang sah.
        assert!(is_custom_root_key("custom1"));
        assert!(is_custom_root_key("custom12"));
        assert!(!is_custom_root_key("custom")); // tanpa angka
        assert!(!is_custom_root_key("customX"));
        assert!(!is_custom_root_key("custom1x"));
        assert!(!is_custom_root_key("main"));
        assert!(!is_custom_root_key("src"));
        assert!(!is_custom_root_key(""));
        assert!(!is_custom_root_key("Custom1")); // huruf besar tidak sah
    }

    #[test]
    fn test_register_custom_root() {
        // v1.89: tiap pendaftaran mendapat kunci unik + resolve_root bekerja
        // untuk jembatan fs / mesin perubahan; folder utama tidak tersentuh.
        let dir = std::env::temp_dir().join(format!("bli-cc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sumberA")).unwrap();
        std::fs::create_dir_all(dir.join("sumberB")).unwrap();
        let state = AppState::new("t".into(), dir.clone(), dir.join("cfg.json"));
        let k1 = state.register_custom_root(dir.join("sumberA"));
        let k2 = state.register_custom_root(dir.join("sumberB"));
        assert!(is_custom_root_key(&k1) && is_custom_root_key(&k2), "kunci harus custom<N>");
        assert_ne!(k1, k2, "dua pemilihan -> dua kunci berbeda");
        assert_eq!(
            state.resolve_root(&k1).ok().as_deref(),
            Some(dir.join("sumberA").as_path()),
            "root k1 = sumberA"
        );
        assert_eq!(
            state.resolve_root(&k2).ok().as_deref(),
            Some(dir.join("sumberB").as_path()),
            "root k2 = sumberB"
        );
        assert!(
            state.resolve_root("custom999").is_err(),
            "kunci tak terdaftar tidak boleh resolve"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
