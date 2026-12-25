// v1.99 — NOTIF SEKALI SAJA (BERTAHAN LINTAS PEMBARUAN) + PEMASANGAN
// OTOMATIS YANG BENAR-BENAR JALAN SETIAP KALI DIBUTUHKAN.
// Laporan pengguna: "setiap update notife tersebut muncul terus padahal
// sudah tersimpan di komputer riwayatnya, dan untuk install paksa jika
// tidak memiliki aplikasi yang dibutuhkan tidak bekerja / tidak mau
// menginstal otomatis". Dua akar masalah yang diperbaiki:
//   * AKAR 1 (notif muncul terus): simpanan deteksi.json dinyatakan
//     basi setiap VERSI APLIKASI BERUBAH (pembaruan) -> deteksi ulang ->
//     spanduk muncul LAGI padahal alat yang kurang sudah pernah
//     dilaporkan. Kini simpanan memuat `dilaporkan` (daftar id alat yang
//     kekurangannya SUDAH dinotifikasikan) yang DIBAWA LINTAS VERSI:
//     setelah pembaruan aplikasi, deteksi diulang tetapi notif HANYA
//     muncul bila ada alat BARU yang kurang (atau alat terpasang lalu
//     hilang lagi). Frontend menandai "sudah dibaca" lewat endpoint
//     baru POST /api/deteksi/ack setelah spanduk tampil.
//   * AKAR 2 (install paksa tidak jalan): pemasangan otomatis hanya
//     dinyalakan saat deteksi BARU (baru=true) — begitu hasil tersimpan,
//     alat yang kurang TIDAK PERNAH dipasang otomatis lagi dan tombol
//     pemasangan hanya muncul bila ada upaya yang GAGAL pada sesi itu.
//     Kini: (a) pemasangan otomatis dinyalakan SETIAP kali status dibaca
//     untuk semua alat yang kurang, dengan JEDA BACKOFF tersimpan
//     (gagal 1x -> tunggu 1 jam, berlipat ganda, maks 24 jam — agar
//     tidak mengunduh penginstal berulang kali tiap pembukaan saat
//     koneksi gagal / butuh admin); (b) tombol PASANG SEKARANG tersedia
//     untuk SETIAP alat yang kurang (manual TIDAK memakai jeda);
//     (c) tombol COBA PASANG LAGI tetap ada untuk yang gagal.
//
// v1.87 — DETEKSI APLIKASI PENDUKUNG SAAT APLIKASI DIJALANKAN + PEMASANGAN
// OTOMATIS bila ada yang belum terpasang.
//
// v1.88: laporan pengguna — "muncul keterangan ketika aplikasi dibuka di
// PC yang tidak punya aplikasi pendukung seperti rust dll, harusnya fitur
// deteksi dipakai untuk hal semacam ini" (galat sistem "VCRUNTIME140.dll /
// VCRUNTIME140_1.dll was not found" saat Bli.exe dibuka):
//   * EXE KINI CRT-STATIS (lihat .cargo/config.toml) — Bli.exe tidak lagi
//     butuh Visual C++ Redistributable untuk bisa START, sehingga fitur
//     deteksi SELALU sempat berjalan di PC mana pun.
//   * "Visual C++ Redistributable (x64)" ditambahkan ke daftar deteksi
//     (penyedia VCRUNTIME140.dll) + PEMASANGAN OTOMATIS lewat penginstal
//     resmi Microsoft (aka.ms/vs/17/release/vc_redist.x64.exe) — karena
//     banyak aplikasi Windows lain tetap membutuhkannya.
//
// Permintaan pengguna (v1.86): "tambahkan deteksi yang bisa memberi notif
// yang dimana mendeteksi apk" pendukung yang dibutuhkan program seperti
// rust, codejs atau semacamnya, saat dijalankan simpan deteksi pada
// komputer agar mendeteksi sekali saja jika sudah dideteksi tidak usah.
// Tujuannya agar program tidak korup/error saat dijalankan.
//
// v1.87 (permintaan lanjutan): "UJI DULU PROGRAM YANG ADA DI REPO LALU
// SESUAIKAN DI REPO TERSEBUT MEMAKAI APA SAJA BARU SESUAIKAN PADA FITUR
// DETEKSI, DAN PADA SAAT DETEKSI ADA YANG BELUM TERPASANG PROGRAM OTOMATIS
// MEMASANGKANNYA":
//   * Daftar alat DISESUAIKAN dengan yang benar-benar DIPAKAI repo hasil
//     pengujian program (uji dulu sampai stabil — 88 uji lulus):
//       - WebView2 Runtime : WAJIB — mesin tampilan jendela (wry) di
//         Windows; tanpa ini jendela aplikasi tidak bisa dibuka.
//       - Rust/cargo       : membangun ulang exe dari kode sumber
//         (cargo run --bin build-windows / gen-golden).
//       - Git              : mengirim kode ke repo GitHub
//         (cargo run --bin push-ke-github).
//     Node.js ("codejs") DIHAPUS dari daftar — repo tidak memakainya sama
//     sekali (frontend tertanam di Rust; tidak ada langkah build Node).
//   * PEMASANGAN OTOMATIS: bila deteksi menemukan alat belum terpasang,
//     host MENYALAKAN pemasangan otomatis di THREAD LATAR (aplikasi tidak
//     menggantung): unduh penginstal RESMI lewat HTTPS lalu jalankan
//     senyap (silent), lalu deteksi ulang alat itu dan perbarui simpanan
//     + notifikasi. Pemasangan otomatis hanya didukung di Windows; di
//     sistem lain (uji CI Linux) status dilaporkan apa adanya.
//
// Cara kerja (tetap dari v1.86):
//   1. Saat halaman aplikasi dibuka, frontend memanggil API
//      POST /api/deteksi/status (sekali per pembukaan).
//   2. Hasil TERSIMPAN ke file deteksi.json DI KOMPUTER (di sebelah
//      config.json — Windows: %LOCALAPPDATA%\Bli\deteksi.json). Pembukaan
//      berikutnya LANGSUNG membaca simpanan tanpa memeriksa ulang; deteksi
//      hanya diulang bila versi aplikasi berubah atau tombol CEK ULANG.
//   3. Frontend menampilkan NOTIFIKASI (spanduk kiri-bawah) + status
//      pemasangan otomatis (MEMASANG… / TERPASANG OTOMATIS / GAGAL +
//      tombol COBA PASANG LAGI).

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

/// Penginstal resmi yang diunduh saat pemasangan otomatis (hanya dipakai
/// di Windows; diuji bentuknya oleh unit test).
/// WebView2 Evergreen Bootstrapper (tautan resmi Microsoft — otomatis
/// memilih arsitektur yang cocok untuk komputer).
pub const URL_WEBVIEW2: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
/// rustup-init.exe resmi (static.rust-lang.org) — memasang Rust per-pengguna
/// TANPA hak admin.
pub const URL_RUSTUP: &str = "https://win.rustup.rs/x86_64";
/// v1.88: penginstal resmi Microsoft "Visual C++ 2015-2022 Redistributable
/// (x64)" — penyedia VCRUNTIME140.dll & VCRUNTIME140_1.dll (tautan aka.ms
/// resmi Microsoft, diarahkan ke download.visualstudio.microsoft.com).
pub const URL_VCREDIST: &str = "https://aka.ms/vs/17/release/vc_redist.x64.exe";
/// API rilis resmi Git for Windows — dipakai untuk mencari aset penginstal
/// 64-bit terbaru ("Git-<versi>-64-bit.exe").
pub const URL_GIT_API: &str = "https://api.github.com/repos/git-for-windows/git/releases/latest";
/// Batas waktu menjalankan satu penginstal (20 menit — koneksi lambat
/// tetap aman; aplikasi berjalan di thread latar jadi tidak menggantung).
const BATAS_PASANG: Duration = Duration::from_secs(20 * 60);
/// Ukuran minimum berkas penginstal yang sah (semua penginstal di atas
/// jauh lebih besar dari 500 KB — berkas galat HTML/404 tertolak di sini).
const MIN_PASANG_BYTES: u64 = 500_000;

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
    /// v1.99: id alat yang status "belum terpasang"-nya SUDAH pernah
    /// dilaporkan ke pengguna lewat notifikasi — spanduk tidak muncul
    /// lagi untuk alat yang sama (notif SEKALI SAJA), BERTAHAN LINTAS
    /// PEMBARUAN APLIKASI. Alat yang kemudian TERPASANG dikeluarkan dari
    /// daftar ini (bila suatu saat hilang lagi, notif muncul sekali
    /// lagi). Simpanan generasi lama (v1.86-v1.98) tidak memuat field
    /// ini -> kosong (notif dianggap belum pernah) — aman.
    #[serde(default)]
    pub dilaporkan: Vec<String>,
    /// v1.99: riwayat upaya PEMASANGAN per alat — dasar jeda backoff
    /// pengulangan otomatis setelah gagal (bertahan lintas restart).
    #[serde(default)]
    pub coba: std::collections::BTreeMap<String, CobaAlat>,
}

/// v1.99: catatan upaya pemasangan satu alat (tersimpan di deteksi.json).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CobaAlat {
    /// Waktu upaya TERAKHIR dimulai (milidetik sejak epoch Unix).
    #[serde(default)]
    pub waktu_ms: u64,
    /// Upaya terakhir BERHASIL (alat terdeteksi sesudahnya).
    #[serde(default)]
    pub berhasil: bool,
    /// Jumlah kegagalan BERUNTUN sejak keberhasilan terakhir.
    #[serde(default)]
    pub gagal_berurutan: u32,
}

/// v1.99: semua id alat yang dikenal versi aplikasi ini. Simpanan hanya
/// dianggap SAH untuk dipakai langsung bila memuat semuanya — simpanan
/// generasi lama yang tidak lengkap memicu deteksi ulang otomatis.
pub const ID_ALAT: &[&str] = &["webview2", "vcredist", "rust", "git"];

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

/// v1.87: status PEMASANGAN OTOMATIS satu alat (dipantau frontend).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct InfoPasang {
    /// "berjalan" | "selesai" | "gagal"
    pub status: String,
    /// Pesan singkat untuk notifikasi (mis. "Mengunduh & memasang…").
    pub pesan: String,
    /// Waktu status ini dicatat "YYYY-MM-DD HH:MM:SS" (UTC).
    pub waktu: String,
}

impl InfoPasang {
    pub fn baru(status: &str, pesan: &str) -> Self {
        InfoPasang {
            status: status.to_string(),
            pesan: pesan.to_string(),
            waktu: crate::timefmt::display(crate::timefmt::now_ms()),
        }
    }
    pub fn berjalan() -> Self {
        Self::baru("berjalan", "Mengunduh penginstal resmi & memasang otomatis…")
    }
}

/// Versi aplikasi pemilik deteksi (satu-satunya sumber: Cargo.toml).
fn versi_app() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Cek utama (dipanggil api.rs). Mengembalikan (hasil, tanda-baru,
/// daftar alat KURANG yang belum pernah dilaporkan):
/// - baru = true : deteksi baru saja dijalankan;
/// - baru = false: hasil dari simpanan komputer (tidak diperiksa ulang —
///   "deteksi sekali saja");
/// - kurang_baru = id alat yang KURANG dan BELUM pernah dinotifikasikan
///   — HANYA ini yang membuat spanduk notif muncul (v1.99: sekali saja,
///   bertahan lintas pembaruan aplikasi).
pub fn cek(state: &AppState, paksa: bool) -> (HasilDeteksi, bool, Vec<String>) {
    let va = versi_app();
    let path = path_simpanan(state);
    if !paksa {
        if let Some(h) = baca_simpanan(&path, &va) {
            let kb = kurang_baru(&h);
            return (h, false, kb);
        }
    }
    // simpanan lama dibaca APA ADANYA (versi berbeda pun) untuk dibawa
    // titipannya ke hasil deteksi baru.
    let lama = baca_simpanan_longgar(&path);
    let mut hasil = deteksi_semua();
    // v1.99: bawa titipan simpanan lama: daftar "sudah dilaporkan" +
    // riwayat upaya pemasangan — inilah yang membuat notif TIDAK muncul
    // lagi setiap pembaruan aplikasi.
    if let Some(l) = &lama {
        bawa_titipan(&mut hasil, l);
    }
    simpan(&path, &hasil);
    let kb = kurang_baru(&hasil);
    (hasil, true, kb)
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

/// v1.99: baca simpanan deteksi APA ADANYA (boleh dibuat oleh versi
/// aplikasi lain / memuat alat tidak lengkap) — dipakai untuk membawa
/// titipan `dilaporkan` + `coba` saat deteksi ulang, dan sebagai dasar
/// penyuntingan simpanan. None bila file tidak ada / rusak / kosong.
fn baca_simpanan_longgar(path: &Path) -> Option<HasilDeteksi> {
    let teks = std::fs::read_to_string(path).ok()?;
    let h: HasilDeteksi = serde_json::from_str(&teks).ok()?;
    if h.alat.is_empty() {
        return None;
    }
    Some(h)
}

/// v1.99: apakah simpanan SAH dipakai langsung tanpa deteksi ulang:
/// versi aplikasi SAMA dan memuat semua alat yang dikenal versi ini.
/// (v1.86-v1.98 hanya memeriksa versi + alat tidak kosong — simpanan
/// hasil perbarui_simpanan_alat yang hanya memuat 1 alat bisa lolos dan
/// membuat deteksi penuh tidak pernah dijalankan; kini ditutup.)
fn simpanan_sah(h: &HasilDeteksi, versi_sekarang: &str) -> bool {
    h.versi_app == versi_sekarang
        && ID_ALAT
            .iter()
            .all(|id| h.alat.iter().any(|a| a.id == *id))
}

/// Baca simpanan deteksi yang SAH untuk versi sekarang (bentuk lama dari
/// fungsi ini — kini memakai baca_simpanan_longgar + simpanan_sah).
fn baca_simpanan(path: &Path, versi_sekarang: &str) -> Option<HasilDeteksi> {
    baca_simpanan_longgar(path).filter(|h| simpanan_sah(h, versi_sekarang))
}

/// v1.99: id alat yang KURANG dan BELUM pernah dilaporkan ke pengguna —
/// hanya ini yang memunculkan spanduk notifikasi (murni — diuji unit).
pub fn kurang_baru(h: &HasilDeteksi) -> Vec<String> {
    h.alat
        .iter()
        .filter(|a| !a.ada && !h.dilaporkan.iter().any(|d| d == &a.id))
        .map(|a| a.id.clone())
        .collect()
}

/// v1.99: bawa "titipan" dari simpanan lama ke hasil deteksi baru
/// (dipanggil saat deteksi ulang — termasuk setelah PEMBARUAN aplikasi):
/// - dilaporkan: hanya id yang MASIH kurang (yang sudah terpasang
///   dibuang — bila suatu saat hilang lagi, notif muncul sekali lagi);
/// - coba: riwayat upaya pemasangan (dasar jeda backoff otomatis).
/// Murni — diuji unit.
fn bawa_titipan(hasil: &mut HasilDeteksi, lama: &HasilDeteksi) {
    hasil.dilaporkan = lama
        .dilaporkan
        .iter()
        .filter(|id| hasil.alat.iter().any(|a| &a.id == *id && !a.ada))
        .cloned()
        .collect();
    hasil.coba = lama.coba.clone();
}

/// v1.99: tandai alat yang kurang SUDAH DILAPORKAN ke pengguna (dipanggil
/// endpoint /api/deteksi/ack setelah spanduk tampil) — tersimpan ke
/// deteksi.json sehingga notif tidak muncul lagi sampai ada alat BARU
/// yang kurang. Id tak dikenal / yang sebenarnya terpasang diabaikan.
pub fn tandai_dilaporkan(state: &AppState, ids: &[String]) {
    let sah: Vec<String> = ids
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| ID_ALAT.contains(&s.as_str()))
        .collect();
    if sah.is_empty() {
        return;
    }
    ubah_simpanan(state, |h| {
        for id in &sah {
            let kurang = h.alat.iter().any(|a| &a.id == id && !a.ada);
            if kurang && !h.dilaporkan.contains(id) {
                h.dilaporkan.push(id.clone());
            }
        }
    });
}

/// v1.99: ubah simpanan deteksi.json lewat penutup (baca-ubah-tulis
/// atomik) — dipakai tandai_dilaporkan / catat_coba_*.
fn ubah_simpanan(state: &AppState, f: impl FnOnce(&mut HasilDeteksi)) {
    let path = path_simpanan(state);
    let mut hasil = baca_simpanan_longgar(&path).unwrap_or_else(|| HasilDeteksi {
        versi_app: versi_app(),
        waktu: crate::timefmt::display(crate::timefmt::now_ms()),
        alat: Vec::new(),
        dilaporkan: Vec::new(),
        coba: std::collections::BTreeMap::new(),
    });
    f(&mut hasil);
    simpan(&path, &hasil);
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

/// v1.87: daftar disesuaikan dengan yang DIPAKAI repo (uji program dulu):
/// WebView2 (WAJIB, wry), Rust/cargo (bangun ulang exe), Git (push ke
/// GitHub). Node.js TIDAK dipakai repo mana pun — dihapus.
const ALAT_PERINTAH: &[DefAlat] = &[
    DefAlat {
        id: "rust",
        nama: "Rust (cargo)",
        perintah: "cargo",
        argumen: "--version",
        keterangan: "Untuk MEMBANGUN ULANG Bli.exe dari kode sumber \
                     (cargo run --bin build-windows) — tidak wajib untuk memakai \
                     aplikasi. Bila belum terpasang, aplikasi MEMASANGNYA OTOMATIS \
                     (rustup dari static.rust-lang.org) — atau pasang sendiri dari \
                     https://rustup.rs.",
    },
    DefAlat {
        id: "git",
        nama: "Git",
        perintah: "git",
        argumen: "--version",
        keterangan: "Untuk MENGIRIM pembaruan ke repo GitHub \
                     (cargo run --bin push-ke-github) — tidak wajib untuk \
                     memakai aplikasi. Bila belum terpasang, aplikasi MEMASANGNYA \
                     OTOMATIS (Git for Windows) — atau pasang sendiri dari \
                     https://git-scm.com.",
    },
];

/// Jalankan seluruh deteksi: WebView2 (pemeriksaan folder, instan) +
/// semua alat perintah secara PARALEL dengan batas waktu masing-masing.
fn deteksi_semua() -> HasilDeteksi {
    let mut alat: Vec<AlatHasil> = Vec::new();

    // v1.88: Visual C++ Redistributable (x64) — penyedia VCRUNTIME140.dll
    // & VCRUNTIME140_1.dll. Sejak v1.88 Bli.exe memakai CRT statik sehingga
    // TIDAK wajib untuk aplikasi ini — tetap dideteksi & dipasang otomatis
    // bila kurang karena banyak aplikasi Windows lain membutuhkannya
    // (permintaan pengguna: "harusnya fitur deteksi dipakai untuk hal
    // semacam ini").
    let (ada_vc, versi_vc) = cek_vcruntime();
    alat.push(AlatHasil {
        id: "vcredist".into(),
        nama: "Visual C++ Redistributable (x64)".into(),
        ada: ada_vc,
        versi: versi_vc,
        wajib: false,
        keterangan: "Penyedia VCRUNTIME140.dll & VCRUNTIME140_1.dll untuk banyak \
                     aplikasi Windows. Sejak v1.88 aplikasi Bli sudah MANDIRI \
                     (CRT statik — pesan galat \"VCRUNTIME140.dll was not found\" \
                     tidak muncul lagi). Bila kurang, aplikasi MEMASANGNYA \
                     OTOMATIS (vc_redist.x64.exe resmi Microsoft — butuh hak \
                     Administrator) — atau unduh sendiri dari \
                     https://aka.ms/vs/17/release/vc_redist.x64.exe."
            .into(),
    });

    // WebView2 Runtime — satu-satunya pendukung WAJIB di Windows.
    let (ada, versi) = cek_webview2();
    alat.push(AlatHasil {
        id: "webview2".into(),
        nama: "WebView2 Runtime".into(),
        ada,
        versi,
        wajib: true,
        keterangan: "Mesin tampilan jendela aplikasi — WAJIB. Bila hilang, \
                     aplikasi MEMASANGNYA OTOMATIS saat dijalankan \
                     (WebView2 Evergreen resmi dari Microsoft); bila pemasangan \
                     otomatis gagal, unduh sendiri \"WebView2 Evergreen Runtime\" \
                     dari developer.microsoft.com lalu jalankan aplikasi lagi."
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
        dilaporkan: Vec::new(),
        coba: std::collections::BTreeMap::new(),
    }
}

/// Deteksi ULANG satu alat setelah pemasangan otomatis (id alat sama
/// persis dengan field `id` AlatHasil). Mengembalikan (ada, versi).
pub fn deteksi_satu(id: &str) -> (bool, String) {
    match id {
        "webview2" => cek_webview2(),
        "vcredist" => cek_vcruntime(),
        "rust" => deteksi_rust(),
        "git" => deteksi_git(),
        _ => (false, String::new()),
    }
}

/// Deteksi Rust: cek `cargo` di PATH; bila baru dipasang rustup (belum
/// ada di PATH proses ini), cek jalur standar %USERPROFILE%\.cargo\bin.
fn deteksi_rust() -> (bool, String) {
    if let Some(v) = jalankan("cargo", "--version") {
        return (true, v);
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let cargo = home.join(".cargo").join("bin").join(cargo_exe());
        if let Some(v) = jalankan(&cargo.to_string_lossy(), "--version") {
            return (true, v);
        }
    }
    (false, String::new())
}

/// Deteksi Git: cek `git` di PATH; bila baru dipasang (belum di PATH
/// proses ini), cek jalur standar Program Files.
fn deteksi_git() -> (bool, String) {
    if let Some(v) = jalankan("git", "--version") {
        return (true, v);
    }
    for kandidat in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = std::env::var_os(kandidat).map(PathBuf::from) {
            let g = base.join("Git").join("cmd").join(git_exe());
            if let Some(v) = jalankan(&g.to_string_lossy(), "--version") {
                return (true, v);
            }
        }
    }
    (false, String::new())
}

/// Nama berkas cargo.exe / git.exe (suffix .exe hanya di Windows).
fn cargo_exe() -> &'static str {
    if cfg!(windows) { "cargo.exe" } else { "cargo" }
}
fn git_exe() -> &'static str {
    if cfg!(windows) { "git.exe" } else { "git" }
}

/// Perbarui SATU alat di file simpanan deteksi.json (dipanggil setelah
/// pemasangan otomatis selesai). v1.99: dibaca LONGGAR (versi aplikasi
/// apa pun) supaya alat lain + titipan dilaporkan/coba tidak hilang;
/// alat yang kini ADA dikeluarkan dari `dilaporkan` (bila suatu saat
/// hilang lagi, notif muncul sekali lagi).
pub fn perbarui_simpanan_alat(state: &AppState, id: &str, ada: bool, versi: &str) {
    let path = path_simpanan(state);
    let mut hasil = baca_simpanan_longgar(&path).unwrap_or(HasilDeteksi {
        versi_app: versi_app(),
        waktu: crate::timefmt::display(crate::timefmt::now_ms()),
        alat: Vec::new(),
        dilaporkan: Vec::new(),
        coba: std::collections::BTreeMap::new(),
    });
    let nama = match id {
        "webview2" => "WebView2 Runtime",
        "vcredist" => "Visual C++ Redistributable (x64)",
        "rust" => "Rust (cargo)",
        "git" => "Git",
        _ => return,
    };
    if let Some(a) = hasil.alat.iter_mut().find(|a| a.id == id) {
        a.ada = ada;
        a.versi = versi.to_string();
    } else {
        hasil.alat.push(AlatHasil {
            id: id.to_string(),
            nama: nama.into(),
            ada,
            versi: versi.to_string(),
            wajib: id == "webview2",
            keterangan: String::new(),
        });
    }
    // v1.99: alat kini terpasang -> keluarkan dari daftar "sudah
    // dilaporkan" (status kurangnya sudah tidak berlaku).
    if ada {
        hasil.dilaporkan.retain(|d| d != id);
    }
    simpan(&path, &hasil);
}

/// Apakah pemasangan otomatis didukung di sistem ini (hanya Windows —
/// aplikasi target pengguna adalah aplikasi desktop Windows).
pub fn pasang_diwindows() -> bool {
    cfg!(windows)
}

/// Keran darurat: set BLI_DETEKSI_PASANG_OFF=1 untuk mematikan pemasangan
/// otomatis (pengguna yang ingin memasang sendiri secara manual).
pub fn pasang_otomatis_aktif() -> bool {
    std::env::var_os("BLI_DETEKSI_PASANG_OFF").is_none()
}

/// v1.99: jeda minimal sebelum PEMASANGAN OTOMATIS diulang setelah gagal:
/// 1 jam pada kegagalan pertama, BERLIPAT GANDA per kegagalan beruntun,
/// maksimum 24 jam — aplikasi tidak mengunduh penginstal berulang-ulang
/// setiap pembukaan saat koneksi mati / butuh hak admin. Tombol PASANG
/// SEKARANG / COBA PASANG LAGI (manual) TIDAK memakai jeda ini.
const JEDA_COBA_DASAR_MS: u64 = 60 * 60 * 1000;
const JEDA_COBA_MAKS_MS: u64 = 24 * 60 * 60 * 1000;

/// Jeda backoff untuk satu catatan upaya (murni — diuji unit).
/// Upaya terakhir BERHASIL (alat tetap tidak terdeteksi) -> jeda 0
/// (dicoba lagi tiap sesi — keadaan aneh yang perlu diulang).
fn jeda_coba(c: &CobaAlat) -> u64 {
    if c.berhasil {
        return 0;
    }
    let pangkat = c.gagal_berurutan.saturating_sub(1).min(5);
    (JEDA_COBA_DASAR_MS << pangkat).min(JEDA_COBA_MAKS_MS)
}

/// Apakah pemasangan OTOMATIS alat ini boleh dinyalakan sekarang, atau
/// masih dalam jeda backoff karena BARU SAJA gagal (murni — diuji unit).
fn boleh_coba_otomatis(h: &HasilDeteksi, id: &str, kini_ms: u64) -> bool {
    match h.coba.get(id) {
        None => true,
        Some(c) => c.berhasil || kini_ms.saturating_sub(c.waktu_ms) >= jeda_coba(c),
    }
}

/// v1.99: catat upaya pemasangan MULAI ke deteksi.json (waktu sekarang;
/// dianggap "belum berhasil" sampai catat_coba_hasil menuliskan hasilnya).
fn catat_coba_mulai(state: &AppState, id: &str) {
    ubah_simpanan(state, |h| {
        let c = h.coba.entry(id.to_string()).or_default();
        c.waktu_ms = crate::timefmt::now_ms();
        c.berhasil = false;
    });
}

/// v1.99: catat HASIL upaya pemasangan: berhasil -> kegagalan beruntun
/// reset; gagal -> tambah satu (jeda berikutnya makin panjang).
fn catat_coba_hasil(state: &AppState, id: &str, berhasil: bool) {
    ubah_simpanan(state, |h| {
        let c = h.coba.entry(id.to_string()).or_default();
        c.berhasil = berhasil;
        if berhasil {
            c.gagal_berurutan = 0;
        } else {
            c.gagal_berurutan = c.gagal_berurutan.saturating_add(1);
        }
    });
}

/// v1.87: nyalakan PEMASANGAN OTOMATIS untuk semua alat yang belum
/// terpasang. v1.99: dipanggil SETIAP KALI status dibaca (bukan hanya
/// saat deteksi baru) — inilah perbaikan "tidak mau menginstal otomatis";
/// alat yang BARU SAJA gagal diberi JEDA backoff (riwayat tersimpan di
/// deteksi.json) supaya penginstal tidak diunduh berulang-ulang.
pub fn mulai_pemasangan_otomatis(state: &std::sync::Arc<AppState>, hasil: &HasilDeteksi) {
    if !pasang_diwindows() || !pasang_otomatis_aktif() {
        return;
    }
    let kini = crate::timefmt::now_ms();
    for a in &hasil.alat {
        if !a.ada && boleh_coba_otomatis(hasil, &a.id, kini) {
            mulai_pemasangan_alat(state, &a.id);
        }
    }
}

/// Nyalakan pemasangan satu alat (otomatis dari status ATAU tombol
/// PASANG SEKARANG / COBA PASANG LAGI — manual TIDAK memakai jeda).
/// Kembalikan true bila pemasangan BARU dimulai, false bila alat itu
/// sedang berjalan / sudah selesai pada sesi ini.
/// v1.99: setiap upaya TERCATAT ke deteksi.json (waktu + hasil) — dasar
/// jeda backoff pemasangan otomatis berikutnya.
pub fn mulai_pemasangan_alat(state: &std::sync::Arc<AppState>, id: &str) -> bool {
    let sudah = {
        let p = state.pasang.lock().unwrap();
        match p.get(id) {
            Some(info) => info.status == "berjalan" || info.status == "selesai",
            None => false,
        }
    };
    if sudah {
        return false;
    }
    {
        let mut p = state.pasang.lock().unwrap();
        p.insert(id.to_string(), InfoPasang::berjalan());
    }
    catat_coba_mulai(state, id);
    let (st, idv) = (state.clone(), id.to_string());
    std::thread::spawn(move || {
        let nama = nama_alat(&idv);
        st.log_line(
            "info",
            &format!("Pemasangan otomatis {} DIMULAI (unduh penginstal resmi + pasang senyap)", nama),
        );
        match pasang_alat(&idv) {
            Ok(()) => {
                let (ada, versi) = deteksi_satu(&idv);
                if ada {
                    perbarui_simpanan_alat(&st, &idv, true, &versi);
                    catat_coba_hasil(&st, &idv, true);
                    let mut p = st.pasang.lock().unwrap();
                    p.insert(
                        idv.clone(),
                        InfoPasang::baru(
                            "selesai",
                            &format!("Terpasang otomatis \u{2014} {}", versi),
                        ),
                    );
                    st.log_line("info", &format!("Pemasangan otomatis {} BERHASIL ({})", nama, versi));
                } else {
                    catat_coba_hasil(&st, &idv, false);
                    let mut p = st.pasang.lock().unwrap();
                    p.insert(
                        idv.clone(),
                        InfoPasang::baru(
                            "gagal",
                            "Penginstal selesai tetapi alat tetap tidak terdeteksi — coba COBA PASANG LAGI.",
                        ),
                    );
                    st.log_line(
                        "warn",
                        &format!("Pemasangan otomatis {} selesai tapi alat tidak terdeteksi", nama),
                    );
                }
            }
            Err(e) => {
                catat_coba_hasil(&st, &idv, false);
                let mut p = st.pasang.lock().unwrap();
                p.insert(idv.clone(), InfoPasang::baru("gagal", &e));
                st.log_line("warn", &format!("Pemasangan otomatis {} GAGAL: {}", nama, e));
            }
        }
    });
    true
}

/// Nama tampilan alat dari id (untuk log).
pub fn nama_alat(id: &str) -> &'static str {
    match id {
        "webview2" => "WebView2 Runtime",
        "vcredist" => "Visual C++ Redistributable (x64)",
        "rust" => "Rust (cargo)",
        "git" => "Git",
        _ => "alat tidak dikenal",
    }
}

/// PASANGKAN satu alat: unduh penginstal RESMI lewat HTTPS ke folder
/// sementara, jalankan senyap, tunggu selesai (dengan batas waktu).
/// Err = pesan ramah untuk notifikasi. Di luar Windows: tidak didukung
/// (CI Linux menguji deteksi saja).
pub fn pasang_alat(id: &str) -> Result<(), String> {
    if !cfg!(windows) {
        return Err(
            "Pemasangan otomatis hanya didukung di Windows \u{2014} di sistem ini \
             pasang manual (WebView2: developer.microsoft.com; Visual C++: \
             aka.ms/vs/17/release/vc_redist.x64.exe; Rust: rustup.rs; \
             Git: git-scm.com)."
                .into(),
        );
    }
    match id {
        "webview2" => pasang_webview2(),
        "vcredist" => pasang_vcredist(),
        "rust" => pasang_rust(),
        "git" => pasang_git(),
        _ => Err(format!("Alat '{}' tidak dikenal.", id)),
    }
}

/// Unduh berkas dari `url` ke `tujuan` (streaming, batas 256 MB) dan
/// periksa bentuknya: ukuran minimum + berkas PE Windows (awalan "MZ")
/// — berkas galat (HTML 404 dsb.) tertolak sebelum dijalankan.
pub fn unduh_ke(url: &str, tujuan: &Path) -> Result<(), String> {
    use std::io::Read;
    let resp = ureq::get(url)
        .set("User-Agent", "Bli-updater")
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| format!("Gagal mengunduh {}: {}", url_host(url), ringkas_ureq(&e)))?;
    let mut reader = resp.into_reader();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut chunk)
            .map_err(|e| format!("Unduhan terputus: {}", e))?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() as u64 > 256 * 1024 * 1024 {
            return Err("Berkas penginstal terlalu besar (>256 MB) — dibatalkan.".into());
        }
    }
    if (buf.len() as u64) < MIN_PASANG_BYTES {
        return Err(format!(
            "Berkas unduhan terlalu kecil ({} KB) — mungkin halaman galat, bukan penginstal.",
            buf.len() / 1024
        ));
    }
    if buf.len() < 2 || &buf[..2] != b"MZ" {
        return Err("Berkas unduhan bukan program Windows yang sah — dibatalkan.".into());
    }
    if let Some(induk) = tujuan.parent() {
        let _ = std::fs::create_dir_all(induk);
    }
    std::fs::write(tujuan, &buf).map_err(|e| format!("Gagal menulis berkas penginstal: {}", e))
}

/// Jalankan penginstal + argumen, tunggu selesai dengan batas waktu,
/// sembunyikan jendela konsol di Windows. Ok hanya bila exit code 0.
fn jalankan_installer(path: &Path, args: &[&str]) -> Result<(), String> {
    jalankan_installer_ok(path, args, &[0])
}

/// v1.88: sama seperti `jalankan_installer` tetapi menerima DAFTAR kode
/// selesai tambahan yang dianggap BERHASIL — untuk vc_redist.x64.exe:
/// 1638 = versi sama/lebih baru SUDAH terpasang, 3010 = sukses tapi butuh
/// restart. Galat spawn 740 (butuh hak Administrator) diberi pesan jelas.
fn jalankan_installer_ok(path: &Path, args: &[&str], kode_ok: &[i32]) -> Result<(), String> {
    let mut c = Command::new(path);
    c.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    tanpa_jendela(&mut c);
    let mut anak = c.spawn().map_err(|e| {
        if e.raw_os_error() == Some(740) {
            format!(
                "Penginstal {} BUTUH HAK ADMINISTRATOR — jalankan aplikasi \
                 sebagai Administrator lalu tekan COBA PASANG LAGI.",
                path.display()
            )
        } else {
            format!("Gagal menjalankan {}: {}", path.display(), e)
        }
    })?;
    let tenggat = std::time::Instant::now() + BATAS_PASANG;
    loop {
        match anak.try_wait() {
            Ok(Some(status)) => {
                let kode = status.code().unwrap_or(-1);
                return if status.success() || kode_ok.contains(&kode) {
                    Ok(())
                } else {
                    Err(format!(
                        "Penginstal berhenti dengan kode gagal ({:?}) — bila pemasangan \
                         butuh hak ADMIN, jalankan aplikasi sebagai Administrator lalu \
                         tekan COBA PASANG LAGI.",
                        kode
                    ))
                }
            }
            Ok(None) => {
                if std::time::Instant::now() >= tenggat {
                    let _ = anak.kill();
                    return Err("Penginstal terlalu lama (>20 menit) — dibatalkan.".into());
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(e) => return Err(format!("Penginstal gagal berjalan: {}", e)),
        }
    }
}

/// Pasang WebView2 Runtime: unduh Evergreen Bootstrapper resmi Microsoft
/// lalu jalankan "/install /silent" (menunggu sampai benar-benar selesai).
pub fn pasang_webview2() -> Result<(), String> {
    let tmp = berkas_tmp("MicrosoftEdgeWebview2Setup.exe");
    unduh_ke(URL_WEBVIEW2, &tmp)?;
    jalankan_installer(&tmp, &["/install", "/silent"])?;
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

/// v1.88: Pasang Visual C++ Redistributable (x64): unduh vc_redist.x64.exe
/// resmi Microsoft lalu jalankan "/install /quiet /norestart". Kode 1638
/// (sudah terpasang versi sama/lebih baru) & 3010 (sukses, butuh restart)
/// dianggap BERHASIL. Penginstal BUTUH HAK ADMINISTRATOR — galat 740
/// sudah diberi pesan petunjuk yang jelas.
pub fn pasang_vcredist() -> Result<(), String> {
    let tmp = berkas_tmp("vc_redist.x64.exe");
    unduh_ke(URL_VCREDIST, &tmp)?;
    jalankan_installer_ok(
        &tmp,
        &["/install", "/quiet", "/norestart"],
        &[0, 1638, 3010],
    )?;
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

/// Pasang Rust: unduh rustup-init.exe resmi lalu jalankan senyap
/// "-y --profile minimal --default-toolchain stable" (per-pengguna,
/// tidak butuh hak admin).
pub fn pasang_rust() -> Result<(), String> {
    let tmp = berkas_tmp("rustup-init.exe");
    unduh_ke(URL_RUSTUP, &tmp)?;
    jalankan_installer(
        &tmp,
        &["-y", "--profile", "minimal", "--default-toolchain", "stable"],
    )?;
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

/// Pasang Git: cari aset "Git-…-64-bit.exe" dari rilis resmi Git for
/// Windows (api.github.com), unduh, jalankan "/VERYSILENT /NORESTART".
pub fn pasang_git() -> Result<(), String> {
    let teks = ureq::get(URL_GIT_API)
        .set("User-Agent", "Bli-updater")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| format!("Gagal membaca rilis Git for Windows: {}", ringkas_ureq(&e)))?
        .into_string()
        .map_err(|e| format!("Balasan rilis Git tidak terbaca: {}", e))?;
    let url = cari_aset_git(&teks)
        .ok_or_else(|| "Penginstal Git 64-bit tidak ditemukan pada rilis resmi.".to_string())?;
    let tmp = berkas_tmp("Git-setup-64bit.exe");
    unduh_ke(&url, &tmp)?;
    jalankan_installer(&tmp, &["/VERYSILENT", "/NORESTART", "/SUPPRESSMSGBOXES"])?;
    let _ = std::fs::remove_file(&tmp);
    Ok(())
}

/// Baca JSON rilis GitHub dan cari browser_download_url aset penginstal
/// 64-bit ("Git-2.x.x-64-bit.exe"). Pure — diuji unit.
pub fn cari_aset_git(teks: &str) -> Option<String> {
    let v: serde_json::Value = teks.parse().ok()?;
    let aset = v.get("assets")?.as_array()?;
    for a in aset {
        let nama = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let pola_ok = nama.starts_with("Git-")
            && nama.ends_with("-64-bit.exe")
            && !nama.to_ascii_lowercase().contains("portable");
        if pola_ok {
            if let Some(u) = a.get("browser_download_url").and_then(|x| x.as_str()) {
                if u.starts_with("https://") {
                    return Some(u.to_string());
                }
            }
        }
    }
    None
}

/// Folder + nama berkas sementara untuk penginstal (dihapus setelah pakai).
fn berkas_tmp(nama: &str) -> PathBuf {
    std::env::temp_dir().join(format!("bli-pasang-{}-{}", std::process::id(), nama))
}

/// Host sebuah URL untuk pesan galat ("https://a/b" -> "a").
fn url_host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(url)
        .to_string()
}

/// Ringkas galat ureq untuk ditampilkan ke pengguna.
/// v1.96: pub(crate) — dipakai juga oleh unduhan paket pembaruan (update.rs).
pub(crate) fn ringkas_ureq(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(kode, _) => format!("HTTP {} dari server unduhan", kode),
        ureq::Error::Transport(t) => {
            t.message().unwrap_or("koneksi terputus / tidak terjangkau").to_string()
        }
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

/// v1.88: Cek Visual C++ Redistributable (x64) di Windows: cari
/// vcruntime140.dll + vcruntime140_1.dll di folder System32 (keduanya
/// dipasang oleh VCRedist 2015-2022 — vcruntime140_1.dll hanya ada di
/// versi x64 14.16+). Di luar Windows (server uji Linux) dianggap ada —
/// pemeriksaan hanya berlaku di Windows (pola sama seperti WebView2).
fn cek_vcruntime() -> (bool, String) {
    if !cfg!(windows) {
        return (true, "(bukan Windows — tidak diperiksa)".to_string());
    }
    let sys32 = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .map(|w| w.join("System32"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"));
    cari_vcruntime_di(&sys32)
}

/// Cari vcruntime140.dll + vcruntime140_1.dll pada sebuah folder;
/// kembalikan (true, daftar lengkap) bila KEDUANYA ada, atau
/// (false, daftar yang ditemukan saja — kosong bila tak ada).
/// Fungsi murni — diuji unit (pola cari_versi_webview2_di).
fn cari_vcruntime_di(dir: &Path) -> (bool, String) {
    const BUTUH: [&str; 2] = ["vcruntime140.dll", "vcruntime140_1.dll"];
    let ada: Vec<&str> = BUTUH
        .iter()
        .copied()
        .filter(|n| dir.join(n).is_file())
        .collect();
    let lengkap = ada.len() == BUTUH.len();
    (lengkap, ada.join(", "))
}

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
        // v1.99: simpanan sah harus memuat SEMUA alat yang dikenal —
        // fungsi bantu membuat simpanan lengkap 4 alat.
        let hasil = HasilDeteksi {
            versi_app: "1.87.0".into(),
            waktu: "2026-12-25 08:00:00".into(),
            alat: vec![
                AlatHasil { id: "webview2".into(), nama: "w".into(), ada: true, versi: "1".into(), wajib: true, keterangan: String::new() },
                AlatHasil { id: "vcredist".into(), nama: "v".into(), ada: true, versi: "1".into(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "rust".into(), nama: "Rust (cargo)".into(), ada: true, versi: "cargo 1.83.0".into(), wajib: false, keterangan: "ket".into() },
                AlatHasil { id: "git".into(), nama: "g".into(), ada: true, versi: "git 2.40".into(), wajib: false, keterangan: String::new() },
            ],
            dilaporkan: vec!["git".into()],
            coba: std::collections::BTreeMap::new(),
        };
        simpan(&path, &hasil);
        // versi sama + alat lengkap -> terbaca (deteksi tidak diulang)
        let baca = baca_simpanan(&path, "1.87.0").expect("simpanan sah");
        assert_eq!(baca.versi_app, "1.87.0");
        assert_eq!(baca.alat.len(), 4);
        assert_eq!(baca.alat[2].versi, "cargo 1.83.0");
        // v1.99: titipan dilaporkan ikut tersimpan/terbaca
        assert_eq!(baca.dilaporkan, vec!["git".to_string()]);
        // versi aplikasi berubah -> simpanan tidak dipakai (deteksi ulang)
        assert!(baca_simpanan(&path, "1.88.0").is_none());
        // isi rusak -> tidak dipakai
        std::fs::write(&path, "bukan json").unwrap();
        assert!(baca_simpanan(&path, "1.87.0").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_simpanan_versi_lama_tanpa_field_baru_terbaca() {
        // v1.99: simpanan generasi v1.86-v1.98 (TANPA dilaporkan/coba)
        // harus tetap terbaca longgar — serde default field kosong.
        let dir = std::env::temp_dir().join(format!("bli-dtk9-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deteksi.json");
        std::fs::write(
            &path,
            r#"{"versi_app":"1.98.0","waktu":"x","alat":[{"id":"rust","nama":"Rust (cargo)","ada":false,"versi":"","wajib":false,"keterangan":"k"}]}"#,
        )
        .unwrap();
        let h = baca_simpanan_longgar(&path).expect("simpanan lama terbaca");
        assert_eq!(h.versi_app, "1.98.0");
        assert!(h.dilaporkan.is_empty());
        assert!(h.coba.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_simpanan_alat_tidak_lengkap_tidak_sah() {
        // v1.99: simpanan versi SAMA tetapi hanya memuat 1 alat (bisa
        // terjadi generasi lama dari perbarui_simpanan_alat) TIDAK sah —
        // deteksi penuh harus dijalankan ulang.
        let dir = std::env::temp_dir().join(format!("bli-dtk10-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deteksi.json");
        let satu = HasilDeteksi {
            versi_app: "1.87.0".into(),
            waktu: "x".into(),
            alat: vec![AlatHasil {
                id: "rust".into(),
                nama: "Rust (cargo)".into(),
                ada: true,
                versi: "v".into(),
                wajib: false,
                keterangan: String::new(),
            }],
            dilaporkan: Vec::new(),
            coba: std::collections::BTreeMap::new(),
        };
        simpan(&path, &satu);
        assert!(baca_simpanan(&path, "1.87.0").is_none());
        // longgar tetap terbaca (untuk titipan / penyuntingan)
        assert!(baca_simpanan_longgar(&path).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_kurang_baru_dan_bawa_titipan() {
        // v1.99: inti "notif sekali saja + bertahan lintas pembaruan".
        let mut lama = HasilDeteksi {
            versi_app: "1.98.0".into(),
            waktu: "x".into(),
            alat: vec![
                AlatHasil { id: "webview2".into(), nama: "w".into(), ada: true, versi: "1".into(), wajib: true, keterangan: String::new() },
                AlatHasil { id: "vcredist".into(), nama: "v".into(), ada: true, versi: "1".into(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "rust".into(), nama: "r".into(), ada: false, versi: String::new(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "git".into(), nama: "g".into(), ada: false, versi: String::new(), wajib: false, keterangan: String::new() },
            ],
            dilaporkan: vec!["rust".into(), "git".into()],
            coba: std::collections::BTreeMap::new(),
        };
        lama.coba.insert(
            "rust".into(),
            CobaAlat { waktu_ms: 1000, berhasil: false, gagal_berurutan: 2 },
        );
        // belum ada laporan -> semua yang kurang dianggap BARU
        lama.dilaporkan.clear();
        assert_eq!(kurang_baru(&lama), vec!["rust".to_string(), "git".to_string()]);
        // sudah dilaporkan -> kosong (notif tidak muncul lagi)
        lama.dilaporkan = vec!["rust".into(), "git".into()];
        assert!(kurang_baru(&lama).is_empty());

        // bawa_titipan: pembaruan aplikasi -> deteksi ulang; git kini
        // TERPASANG (dibuarkan dari dilaporkan), rust masih kurang
        // (dilaporkan dibawa — notif tidak muncul lagi untuk rust).
        let mut baru = HasilDeteksi {
            versi_app: "1.99.0".into(),
            waktu: "y".into(),
            alat: vec![
                AlatHasil { id: "webview2".into(), nama: "w".into(), ada: true, versi: "1".into(), wajib: true, keterangan: String::new() },
                AlatHasil { id: "vcredist".into(), nama: "v".into(), ada: true, versi: "1".into(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "rust".into(), nama: "r".into(), ada: false, versi: String::new(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "git".into(), nama: "g".into(), ada: true, versi: "git 2.50".into(), wajib: false, keterangan: String::new() },
            ],
            dilaporkan: Vec::new(),
            coba: std::collections::BTreeMap::new(),
        };
        bawa_titipan(&mut baru, &lama);
        assert_eq!(baru.dilaporkan, vec!["rust".to_string()]);
        assert!(kurang_baru(&baru).is_empty(), "setelah pembaruan tidak ada notif baru");
        // riwayat upaya pemasangan ikut dibawa (dasar jeda backoff)
        assert_eq!(baru.coba.get("rust").unwrap().gagal_berurutan, 2);
        // rust kemudian TERPASANG (mis. lewat pemasangan otomatis — di
        // jalur nyata perbarui_simpanan_alat membersihkan dilaporkan)
        baru.alat[2].ada = true;
        baru.dilaporkan.retain(|d| d != "rust");
        assert!(kurang_baru(&baru).is_empty());
        // ...lalu HILANG lagi -> dianggap BARU -> notif sekali lagi
        baru.alat[2].ada = false;
        assert_eq!(kurang_baru(&baru), vec!["rust".to_string()]);
    }

    #[test]
    fn test_jeda_coba_dan_boleh_coba_otomatis() {
        let jam = 60 * 60 * 1000u64;
        // gagal ke-1 -> jeda 1 jam; ke-2 -> 2 jam; ke-6+ -> maks 24 jam
        assert_eq!(jeda_coba(&CobaAlat { waktu_ms: 0, berhasil: false, gagal_berurutan: 1 }), jam);
        assert_eq!(jeda_coba(&CobaAlat { waktu_ms: 0, berhasil: false, gagal_berurutan: 2 }), 2 * jam);
        assert_eq!(jeda_coba(&CobaAlat { waktu_ms: 0, berhasil: false, gagal_berurutan: 6 }), 24 * jam);
        // upaya terakhir BERHASIL -> tidak ada jeda (boleh tiap sesi)
        assert_eq!(jeda_coba(&CobaAlat { waktu_ms: 0, berhasil: true, gagal_berurutan: 0 }), 0);

        let mut h = HasilDeteksi {
            versi_app: "1".into(),
            waktu: String::new(),
            alat: Vec::new(),
            dilaporkan: Vec::new(),
            coba: std::collections::BTreeMap::new(),
        };
        let kini: u64 = 10_000_000_000;
        // tanpa riwayat -> boleh
        assert!(boleh_coba_otomatis(&h, "rust", kini));
        // baru saja gagal (30 menit lalu, jeda 1 jam) -> TIDAK boleh otomatis
        h.coba.insert(
            "rust".into(),
            CobaAlat { waktu_ms: kini - 30 * 60 * 1000, berhasil: false, gagal_berurutan: 1 },
        );
        assert!(!boleh_coba_otomatis(&h, "rust", kini));
        // sudah lewat jeda -> boleh lagi
        assert!(boleh_coba_otomatis(&h, "rust", kini + 31 * 60 * 1000));
    }

    #[test]
    fn test_tandai_dilaporkan() {
        // v1.99: endpoint /api/deteksi/ack hanya menandai alat yang
        // memang sedang KURANG; id tak dikenal / alat terpasang diabaikan.
        let dir = std::env::temp_dir().join(format!("bli-dtk11-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = crate::state::AppState::new(
            "t".into(),
            dir.clone(),
            dir.join("config.json"),
        );
        let awal = HasilDeteksi {
            versi_app: versi_app(),
            waktu: "x".into(),
            alat: vec![
                AlatHasil { id: "webview2".into(), nama: "w".into(), ada: true, versi: "1".into(), wajib: true, keterangan: String::new() },
                AlatHasil { id: "vcredist".into(), nama: "v".into(), ada: true, versi: "1".into(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "rust".into(), nama: "r".into(), ada: false, versi: String::new(), wajib: false, keterangan: String::new() },
                AlatHasil { id: "git".into(), nama: "g".into(), ada: false, versi: String::new(), wajib: false, keterangan: String::new() },
            ],
            dilaporkan: Vec::new(),
            coba: std::collections::BTreeMap::new(),
        };
        simpan(&path_simpanan(&state), &awal);
        tandai_dilaporkan(&state, &["rust".into(), "git".into(), "hantu".into(), "webview2".into()]);
        let baca = baca_simpanan_longgar(&path_simpanan(&state)).unwrap();
        assert_eq!(baca.dilaporkan, vec!["rust".to_string(), "git".to_string()]);
        // tandai ulang tidak mendobel
        tandai_dilaporkan(&state, &["rust".into()]);
        let baca = baca_simpanan_longgar(&path_simpanan(&state)).unwrap();
        assert_eq!(baca.dilaporkan.len(), 2);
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
            dilaporkan: Vec::new(),
            coba: std::collections::BTreeMap::new(),
        };
        assert!(h.semua_wajib_ada()); // wajib ada, opsional kurang -> ok
        assert!(!h.semua_ada());
        h.alat[0].ada = false;
        assert!(!h.semua_wajib_ada()); // wajib hilang -> tidak aman
    }

    #[test]
    fn test_cari_vcruntime_di_folder() {
        // v1.88: fungsi murni — folder dengan KEDUA dll -> lengkap;
        // satu saja / kosong -> tidak lengkap (nama yang ada dilaporkan).
        let dir = std::env::temp_dir().join(format!("bli-vcr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // kosong -> tidak ada
        assert_eq!(cari_vcruntime_di(&dir), (false, String::new()));
        // satu saja -> belum lengkap, nama yang ada dilaporkan
        std::fs::write(dir.join("vcruntime140.dll"), b"MZ").unwrap();
        assert_eq!(
            cari_vcruntime_di(&dir),
            (false, "vcruntime140.dll".to_string())
        );
        // keduanya -> lengkap
        std::fs::write(dir.join("vcruntime140_1.dll"), b"MZ").unwrap();
        assert_eq!(
            cari_vcruntime_di(&dir),
            (true, "vcruntime140.dll, vcruntime140_1.dll".to_string())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_deteksi_semua_sesuai_kebutuhan_repo() {
        // v1.87: daftar alat disesuaikan dengan yang DIPAKAI repo hasil
        // pengujian program: WebView2 (wajib), Rust, Git. Node.js DIHAPUS
        // (repo tidak memakainya — tidak ada langkah build Node).
        // v1.88: + Visual C++ Redistributable (x64) — penyedia
        // VCRUNTIME140.dll (laporan pengguna: galat "VCRUNTIME140.dll was
        // not found" di PC tanpa pendukung; exe kini CRT-statis + item ini
        // menjaga kelengkapan sistem).
        let h = deteksi_semua();
        let id: Vec<&str> = h.alat.iter().map(|a| a.id.as_str()).collect();
        assert!(id.contains(&"webview2"));
        assert!(id.contains(&"vcredist"));
        assert!(id.contains(&"rust"));
        assert!(id.contains(&"git"));
        assert_eq!(h.alat.len(), 4, "tepat 4 alat: webview2, vcredist, rust, git — dapat {:?}", id);
        assert!(!id.contains(&"nodejs"), "Node.js tidak dipakai repo — tidak dideteksi");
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

    #[test]
    fn test_url_penginstal_resmi() {
        // semua penginstal harus HTTPS dari domain resmi (v1.87)
        assert!(URL_WEBVIEW2.starts_with("https://go.microsoft.com/"));
        assert!(URL_RUSTUP.starts_with("https://win.rustup.rs/"));
        assert!(URL_VCREDIST.starts_with("https://aka.ms/vs/17/release/"));
        assert!(URL_GIT_API.starts_with("https://api.github.com/"));
    }

    #[test]
    fn test_cari_aset_git() {
        // JSON rilis contoh: harus memilih aset penginstal 64-bit, bukan
        // portable / 32-bit / berkas lain.
        let contoh = r#"{
            "assets": [
                {"name":"Git-2.47.1-32-bit.exe","browser_download_url":"https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.1/Git-2.47.1-32-bit.exe"},
                {"name":"PortableGit-2.47.1-64-bit.7z.exe","browser_download_url":"http://github.com/x/PortableGit.7z.exe"},
                {"name":"Git-2.47.1-64-bit.exe","browser_download_url":"https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.1/Git-2.47.1-64-bit.exe"}
            ]
        }"#;
        let url = cari_aset_git(contoh).expect("aset 64-bit ditemukan");
        assert!(url.ends_with("/Git-2.47.1-64-bit.exe"));
        assert!(url.starts_with("https://"));
        // tak ada aset cocok -> None; JSON rusak -> None
        assert!(cari_aset_git(r#"{"assets":[]}"#).is_none());
        assert!(cari_aset_git("bukan json").is_none());
    }

    #[test]
    fn test_pasang_alat_di_luar_windows() {
        // pada server uji CI (Linux) pemasangan otomatis menolak dengan
        // pesan jelas, TIDAK panik / tidak menggantung.
        if !cfg!(windows) {
            let e = pasang_alat("rust").unwrap_err();
            assert!(e.contains("hanya didukung di Windows"));
            let e = pasang_alat("webview2").unwrap_err();
            assert!(e.contains("hanya didukung di Windows"));
            let e = pasang_alat("vcredist").unwrap_err();
            assert!(e.contains("hanya didukung di Windows"));
        }
        // alat tak dikenal selalu ditolak
        assert!(pasang_alat("bukan-alat").is_err());
    }

    #[test]
    fn test_perbarui_simpanan_alat() {
        let dir = std::env::temp_dir().join(format!("bli-dtk3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = crate::state::AppState::new("t".into(), dir.clone(), dir.join("config.json"));
        // simpanan awal: rust tidak ada, SUDAH dilaporkan kurang
        let awal = HasilDeteksi {
            versi_app: versi_app(),
            waktu: "x".into(),
            alat: vec![AlatHasil {
                id: "rust".into(),
                nama: "Rust (cargo)".into(),
                ada: false,
                versi: String::new(),
                wajib: false,
                keterangan: "k".into(),
            }],
            dilaporkan: vec!["rust".into()],
            coba: std::collections::BTreeMap::new(),
        };
        simpan(&path_simpanan(&state), &awal);
        // setelah pemasangan otomatis: rust terpasang (+ keluar dari
        // dilaporkan — v1.99: bila suatu saat hilang lagi, notif sekali lagi)
        perbarui_simpanan_alat(&state, "rust", true, "cargo 1.101.0");
        let baca = baca_simpanan_longgar(&path_simpanan(&state)).unwrap();
        let rust = baca.alat.iter().find(|a| a.id == "rust").unwrap();
        assert!(rust.ada);
        assert_eq!(rust.versi, "cargo 1.101.0");
        assert!(!baca.dilaporkan.contains(&"rust".to_string()));
        // alat baru (belum ada di simpanan) ditambahkan, webview2 = wajib
        perbarui_simpanan_alat(&state, "webview2", true, "131.0.2903.63");
        let baca = baca_simpanan_longgar(&path_simpanan(&state)).unwrap();
        let wv = baca.alat.iter().find(|a| a.id == "webview2").unwrap();
        assert!(wv.ada);
        assert!(wv.wajib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_mulai_pemasangan_otomatis_di_linux_diam() {
        // di luar Windows, mulai_pemasangan_otomatis TIDAK menyalakan apa
        // pun (tidak ada thread / status) — CI Linux tetap tenang.
        // (Di Windows uji ini sengaja tidak memanggil apa pun: pemasangan
        // otomatis NYATA tidak boleh ikut menyala saat cargo test.)
        if !cfg!(windows) {
            let state = std::sync::Arc::new(crate::state::AppState::new(
                "t".into(),
                std::env::temp_dir().join(format!("bli-dtk4-{}", std::process::id())),
                std::env::temp_dir().join(format!("bli-dtk4-{}", std::process::id())).join("config.json"),
            ));
            let hasil = HasilDeteksi {
                versi_app: "1".into(),
                waktu: "x".into(),
                alat: vec![AlatHasil {
                    id: "rust".into(),
                    nama: "Rust".into(),
                    ada: false,
                    versi: String::new(),
                    wajib: false,
                    keterangan: "k".into(),
                }],
                dilaporkan: Vec::new(),
                coba: std::collections::BTreeMap::new(),
            };
            mulai_pemasangan_otomatis(&state, &hasil);
            let p = state.pasang.lock().unwrap();
            assert!(p.is_empty(), "tidak ada pemasangan yang dinyalakan di Linux");
        }
    }

    #[test]
    fn test_info_pasang_bentuk() {
        let i = InfoPasang::berjalan();
        assert_eq!(i.status, "berjalan");
        assert!(!i.pesan.is_empty());
        assert!(!i.waktu.is_empty());
        let s = serde_json::to_string(&i).unwrap();
        assert!(s.contains("\"status\":\"berjalan\""));
    }
}
