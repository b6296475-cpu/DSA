// v1.86 — DETEKSI APLIKASI PENDUKUNG SAAT APLIKASI DIJALANKAN.
//
// Permintaan pengguna: "tambahkan deteksi yang bisa memberi notif yang dimana
// mendeteksi apk" pendukung yang dibutuhkan program seperti rust, codejs atau
// semacamnya, saat dijalankan simpan deteksi pada komputer agar mendeteksi
// sekali saja jika sudah dideteksi tidak usah. Tujuannya agar program tidak
// korup/error saat dijalankan."
//
// Cara kerja:
//   1. Saat halaman aplikasi dibuka, frontend memanggil API
//      POST /api/deteksi/status (sekali per pembukaan — lihat skrip
//      npbDeteksi di src/frontend.rs).
//   2. HOST memeriksa aplikasi pendukung: WebView2 Runtime (WAJIB untuk
//      jendela aplikasi), Rust/cargo (membangun ulang exe), Node.js
//      ("codejs" — perkakas pengembangan web), dan Git (push pembaruan ke
//      GitHub). Pemeriksaan perintah berjalan PARALEL dengan batas waktu
//      per alat sehingga jalannya aplikasi tidak pernah tergantung lama.
//   3. Hasil TERSIMPAN ke file deteksi.json DI KOMPUTER (di sebelah
//      config.json — Windows: %LOCALAPPDATA%\Bli\deteksi.json). Pembukaan
//      berikutnya LANGSUNG membaca simpanan tanpa memeriksa ulang; deteksi
//      hanya diulang bila versi aplikasi berubah (hasil pembaruan mandiri)
//      atau pengguna menekan tombol CEK ULANG (paksa=true).
//   4. Frontend menampilkan NOTIFIKASI (spanduk pojok kanan bawah):
//      hijau bila semua lengkap, merah bila pendukung WAJIB kurang, kuning
//      bila hanya pendukung opsional yang kurang.

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Nama file simpanan hasil deteksi (di sebelah config.json).
const NAMA_SIMPANAN: &str = "deteksi.json";
/// Batas waktu pemeriksaan satu alat (perintah yang tidak menjawab
/// dianggap tidak terpasang — aplikasi tidak boleh menggantung).
const BATAS_PER_ALAT: Duration = Duration::from_secs(4);

/// Hasil pemeriksaan satu aplikasi pendukung.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AlatHasil {
    pub id: String,
    pub nama: String,
    pub ada: bool,
    /// Baris pertama keluaran `--version` (mis. "cargo 1.83.0").
    pub versi: String,
    /// true = dibutuhkan agar aplikasi jalan (WebView2).
    pub wajib: bool,
    /// Saran pemasangan / keterangan kegunaan (untuk notifikasi).
    pub keterangan: String,
}

/// Keseluruhan hasil deteksi — bentuk yang sama persis dengan isi file
/// simpanan deteksi.json.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HasilDeteksi {
    /// Versi aplikasi saat deteksi dibuat (deteksi diulang bila beda).
    pub versi_app: String,
    /// Waktu deteksi "YYYY-MM-DD HH:MM:SS" (UTC).
    pub waktu: String,
    pub alat: Vec<AlatHasil>,
}

impl HasilDeteksi {
    /// Semua pendukung WAJIB terpasang (aplikasi aman dijalankan).
    pub fn semua_wajib_ada(&self) -> bool {
        self.alat.iter().all(|a| a.ada || !a.wajib)
    }
    /// Semua pendukung (wajib + opsional) terpasang.
    pub fn semua_ada(&self) -> bool {
        self.alat.iter().all(|a| a.ada)
    }
}

/// Versi aplikasi pemilik deteksi (satu-satunya sumber: Cargo.toml).
fn versi_app() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Cek utama (dipanggil api.rs). Mengembalikan hasil + tanda `baru`:
/// true = deteksi baru saja dijalankan, false = hasil dari simpanan
/// komputer (tidak diperiksa ulang — "deteksi sekali saja").
pub fn cek(state: &AppState, paksa: bool) -> (HasilDeteksi, bool) {
    let va = versi_app();
    let path = path_simpanan(state);
    if !paksa {
        if let Some(h) = baca_simpanan(&path, &va) {
            return (h, false);
        }
    }
    let hasil = deteksi_semua();
    simpan(&path, &hasil);
    (hasil, true)
}

/// Jalur file simpanan: di sebelah config.json (permanen per komputer).
/// Bila config tanpa folder induk -> folder aplikasi.
fn path_simpanan(state: &AppState) -> PathBuf {
    state
        .config_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.join(NAMA_SIMPANAN))
        .unwrap_or_else(|| state.app_dir.join(NAMA_SIMPANAN))
}

/// Baca simpanan deteksi; None bila tidak ada / rusak / dibuat oleh
/// versi aplikasi lain (deteksi lalu diulang sekali untuk versi baru).
fn baca_simpanan(path: &Path, versi_sekarang: &str) -> Option<HasilDeteksi> {
    let teks = std::fs::read_to_string(path).ok()?;
    let h: HasilDeteksi = serde_json::from_str(&teks).ok()?;
    if h.versi_app != versi_sekarang || h.alat.is_empty() {
        return None;
    }
    Some(h)
}

/// Simpan hasil deteksi secara atomik (tulis .tmp lalu rename) — file
/// setengah jadi tidak pernah terbaca sebagai simpanan sah.
fn simpan(path: &Path, hasil: &HasilDeteksi) {
    if let Some(induk) = path.parent() {
        let _ = std::fs::create_dir_all(induk);
    }
    if let Ok(teks) = serde_json::to_string_pretty(hasil) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, teks).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

/// Definisi alat berbasis perintah (diperiksa dengan `--version`).
struct DefAlat {
    id: &'static str,
    nama: &'static str,
    perintah: &'static str,
    argumen: &'static str,
    keterangan: &'static str,
}

const ALAT_PERINTAH: &[DefAlat] = &[
    DefAlat {
        id: "rust",
        nama: "Rust (cargo)",
        perintah: "cargo",
        argumen: "--version",
        keterangan: "Untuk MEMBANGUN ULANG Bli.exe dari kode sumber \
                     (cargo run --bin build-windows) — tidak wajib untuk memakai \
                     aplikasi. Pasang dari https://rustup.rs bila ingin build sendiri.",
    },
    DefAlat {
        id: "nodejs",
        nama: "Node.js (Code JS)",
        perintah: "node",
        argumen: "--version",
        keterangan: "Perkakas pengembangan web (JavaScript) — tidak wajib \
                     untuk memakai aplikasi. Pasang dari https://nodejs.org bila \
                     diperlukan.",
    },
    DefAlat {
        id: "git",
        nama: "Git",
        perintah: "git",
        argumen: "--version",
        keterangan: "Untuk MENGIRIM pembaruan ke repo GitHub \
                     (cargo run --bin push-ke-github) — tidak wajib untuk \
                     memakai aplikasi. Pasang dari https://git-scm.com.",
    },
];

/// Jalankan seluruh deteksi: WebView2 (pemeriksaan folder, instan) +
/// semua alat perintah secara PARALEL dengan batas waktu masing-masing.
fn deteksi_semua() -> HasilDeteksi {
    let mut alat: Vec<AlatHasil> = Vec::new();

    // WebView2 Runtime — satu-satunya pendukung WAJIB di Windows.
    let (ada, versi) = cek_webview2();
    alat.push(AlatHasil {
        id: "webview2".into(),
        nama: "WebView2 Runtime".into(),
        ada,
        versi,
        wajib: true,
        keterangan: "Mesin tampilan jendela aplikasi — WAJIB. Windows 10/11 \
                     umumnya sudah memilikinya; bila hilang, unduh \"WebView2 \
                     Evergreen Runtime\" dari developer.microsoft.com lalu jalankan \
                     aplikasi lagi."
            .into(),
    });

    // Alat perintah: satu thread per alat (paralel), hasil lewat channel
    // dengan batas waktu — alat yang macet dianggap tidak terpasang.
    use std::sync::mpsc;
    let mut pegangan: Vec<(&'static DefAlat, mpsc::Receiver<Option<String>>)> = Vec::new();
    for def in ALAT_PERINTAH {
        let (tx, rx) = mpsc::channel::<Option<String>>();
        let (perintah, argumen) = (def.perintah, def.argumen);
        std::thread::spawn(move || {
            let _ = tx.send(jalankan(perintah, argumen));
        });
        pegangan.push((def, rx));
    }
    for (def, rx) in pegangan {
        let versi = rx.recv_timeout(BATAS_PER_ALAT).ok().flatten();
        alat.push(AlatHasil {
            id: def.id.into(),
            nama: def.nama.into(),
            ada: versi.is_some(),
            versi: versi.unwrap_or_default(),
            wajib: false,
            keterangan: def.keterangan.into(),
        });
    }

    HasilDeteksi {
        versi_app: versi_app(),
        waktu: crate::timefmt::display(crate::timefmt::now_ms()),
        alat,
    }
}

/// Jalankan `<perintah> <argumen>` (biasanya --version), kembalikan baris
/// pertama keluarannya. None = tidak terpasang / gagal. Pemanggil
/// (deteksi_semua) yang menjaga batas waktu lewat channel. Di Windows
/// jendela konsol TIDAK ditampilkan (CREATE_NO_WINDOW) agar tidak ada
/// layar hitam berkedip saat deteksi pertama.
fn jalankan(perintah: &str, argumen: &str) -> Option<String> {
    let mut c = Command::new(perintah);
    c.arg(argumen)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    tanpa_jendela(&mut c);
    let out = c.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let pertama = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if pertama.is_empty() {
        Some("terpasang".to_string())
    } else {
        Some(pertama)
    }
}

/// Sembunyikan jendela konsol pada proses anak (khusus Windows).
#[cfg(windows)]
fn tanpa_jendela(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}
#[cfg(not(windows))]
fn tanpa_jendela(_c: &mut Command) {}

/// Cek WebView2 Runtime di Windows: cari subfolder bernomor versi di
/// <ProgramFiles | ProgramFiles(x86) | LOCALAPPDATA>\Microsoft\EdgeWebView\
/// Application (tata letak pemasangan "Evergreen"). Di luar Windows
/// (server uji Linux) dianggap ada — pemeriksaan hanya berlaku di Windows.
fn cek_webview2() -> (bool, String) {
    if !cfg!(windows) {
        return (true, "(bukan Windows — tidak diperiksa)".to_string());
    }
    let kandidat: Vec<PathBuf> = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(|k| std::env::var_os(k))
        .map(PathBuf::from)
        .map(|b| b.join("Microsoft").join("EdgeWebView").join("Application"))
        .collect();
    let mut terbaik: Option<String> = None;
    for k in &kandidat {
        if let Some(v) = cari_versi_webview2_di(k) {
            terbaik = Some(match &terbaik {
                Some(t) if !lebih_baru(&v, t) => t.clone(),
                _ => v,
            });
        }
    }
    match terbaik {
        Some(v) => (true, v),
        None => (false, String::new()),
    }
}

/// Ambil nomor versi tertinggi dari subfolder folder "Application".
/// Subfolder sah: namanya hanya angka dan titik, diawali angka
/// (mis. "131.0.2903.63").
fn cari_versi_webview2_di(dir: &Path) -> Option<String> {
    let nama: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| {
            !n.is_empty()
                && n.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                && n.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
        .collect();
    let mut terbaik: Option<String> = None;
    for n in nama {
        terbaik = Some(match terbaik {
            Some(t) if !lebih_baru(&n, &t) => t,
            _ => n,
        });
    }
    terbaik
}

/// Bandingkan dua string versi "1.2.3" secara numerik per segmen.
fn lebih_baru(a: &str, b: &str) -> bool {
    let angka = |s: &str| -> Vec<u64> { s.split('.').filter_map(|x| x.parse().ok()).collect() };
    let (va, vb) = (angka(a), angka(b));
    for i in 0..va.len().max(vb.len()) {
        let x = va.get(i).copied().unwrap_or(0);
        let y = vb.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lebih_baru_numerik() {
        assert!(lebih_baru("131.0.2903.63", "99.99"));
        assert!(!lebih_baru("9.99", "131.0"));
        assert!(lebih_baru("2.0.0.1", "2.0.0.0"));
        assert!(!lebih_baru("1.0", "1.0.0"));
        assert!(!lebih_baru("1.2.3", "1.2.3"));
    }

    #[test]
    fn test_versi_webview2_dari_folder() {
        let dir = std::env::temp_dir().join(format!("bli-wv2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("Application");
        std::fs::create_dir_all(app.join("131.0.2903.63")).unwrap();
        std::fs::create_dir_all(app.join("99.5.1")).unwrap();
        std::fs::create_dir_all(app.join("bukan-versi")).unwrap();
        std::fs::create_dir_all(app.join(".")).unwrap();
        assert_eq!(cari_versi_webview2_di(&app).as_deref(), Some("131.0.2903.63"));
        // folder kosong / tidak ada -> None
        assert_eq!(cari_versi_webview2_di(&dir.join("kosong")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_simpanan_baca_tulis() {
        let dir = std::env::temp_dir().join(format!("bli-dtk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deteksi.json");
        let hasil = HasilDeteksi {
            versi_app: "1.86.0".into(),
            waktu: "2026-12-25 08:00:00".into(),
            alat: vec![AlatHasil {
                id: "rust".into(),
                nama: "Rust (cargo)".into(),
                ada: true,
                versi: "cargo 1.83.0".into(),
                wajib: false,
                keterangan: "ket".into(),
            }],
        };
        simpan(&path, &hasil);
        // versi sama -> terbaca (deteksi tidak diulang)
        let baca = baca_simpanan(&path, "1.86.0").expect("simpanan sah");
        assert_eq!(baca.versi_app, "1.86.0");
        assert_eq!(baca.alat.len(), 1);
        assert_eq!(baca.alat[0].versi, "cargo 1.83.0");
        // versi aplikasi berubah -> simpanan tidak dipakai (deteksi ulang)
        assert!(baca_simpanan(&path, "1.87.0").is_none());
        // isi rusak -> tidak dipakai
        std::fs::write(&path, "bukan json").unwrap();
        assert!(baca_simpanan(&path, "1.86.0").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_flag_lengkap() {
        let mut h = HasilDeteksi {
            versi_app: "1".into(),
            waktu: String::new(),
            alat: vec![
                AlatHasil { id: "webview2".into(), nama: "w".into(), ada: true, versi: "1".into(), wajib: true, keterangan: String::new() },
                AlatHasil { id: "rust".into(), nama: "r".into(), ada: false, versi: String::new(), wajib: false, keterangan: String::new() },
            ],
        };
        assert!(h.semua_wajib_ada()); // wajib ada, opsional kurang -> ok
        assert!(!h.semua_ada());
        h.alat[0].ada = false;
        assert!(!h.semua_wajib_ada()); // wajib hilang -> tidak aman
    }

    #[test]
    fn test_deteksi_semua_membentuk_daftar_lengkap() {
        // berjalan di Linux maupun Windows: 4 alat selalu hadir dengan
        // field utuh; perintah di mesin uji bervariasi (ada/tidak) —
        // yang dijaga hanya bentuk dan kelengkapannya.
        let h = deteksi_semua();
        let id: Vec<&str> = h.alat.iter().map(|a| a.id.as_str()).collect();
        assert!(id.contains(&"webview2"));
        assert!(id.contains(&"rust"));
        assert!(id.contains(&"nodejs"));
        assert!(id.contains(&"git"));
        assert_eq!(h.alat.len(), 4);
        assert_eq!(h.versi_app, versi_app());
        assert!(!h.waktu.is_empty());
        for a in &h.alat {
            assert!(!a.nama.is_empty());
            assert!(!a.keterangan.is_empty());
        }
        // simpanan + baca ulang konsisten
        let dir = std::env::temp_dir().join(format!("bli-dtk2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deteksi.json");
        simpan(&path, &h);
        let baca = baca_simpanan(&path, &h.versi_app).expect("terbaca");
        assert_eq!(baca.alat.len(), h.alat.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
