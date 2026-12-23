// Keadaan bersama aplikasi: token, root folder, config tersimpan, dan akses
// ke aset HTML yang tertanam (terkompresi gzip) di dalam exe.

use crate::paths::ApiError;
use crate::update;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// index.html bawaan exe, terkompresi gzip saat build (lihat build.rs):
/// ukuran tertanam jauh lebih kecil (isi asli ~733 KB) sehingga exe, paket
/// pembaruan, dan folder cadangan ikut ringan; didekompresi hanya saat
/// benar-benar dibutuhkan (bukan resident di RAM).
static BUILTIN_HTML_GZ: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/embed/index.html.gz"));

/// Isi index.html bawaan exe (hasil dekompresi gzip).
pub fn builtin_html() -> Vec<u8> {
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
    // file asli di sebelah exe bila ada
    if let Ok(b) = std::fs::read(std::path::Path::new("assets/index.html")) {
        return b;
    }
    Vec::new()
}

/// Config host yang tersimpan permanen (lokasi folder data utama).
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct StoredConfig {
    #[serde(default)]
    pub folder: String,
}

/// Tipe proxy event-loop (hanya Windows; dipakai dialog folder & fokus jendela).
#[cfg(windows)]
pub type LoopProxy = tao::event_loop::EventLoopProxy<crate::winapp::UserEvent>;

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

    /// Baca index.html kustom (di sebelah exe) bila ada DAN valid
    /// (memuat npb-version). None = tidak ada / tidak valid -> pakai bawaan.
    /// v1.75: versi lama membaca file penuh dua kali (active_html +
    /// is_custom_active) tiap permintaan versi — kini cukup sekali.
    pub fn read_custom_html(&self) -> Option<Vec<u8>> {
        let bytes = std::fs::read(self.custom_html_path()).ok()?;
        if update::parse_version(&bytes).is_some() {
            Some(bytes)
        } else {
            None
        }
    }

    /// HTML aktif: index.html di sebelah exe bila valid; kalau tidak ada/tidak
    /// valid, pakai versi bawaan exe (dekompresi gzip bawaan).
    pub fn active_html(&self) -> Vec<u8> {
        match self.read_custom_html() {
            Some(bytes) => bytes,
            None => builtin_html(),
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
}
