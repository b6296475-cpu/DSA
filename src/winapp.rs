// Bagian khusus Windows: jendela (tao) + tampilan web (wry/WebView2) +
// dialog folder asli (rfd) + satu-instansi + mulai ulang.
//
// v2.8 — LAPIS KETIGA "TAHAN BERHARI-HARI" (kepada permintaan pemilik:
// "ketika aplikasi tidak diclose berhari-hari ketika dipakai kembali
// aplikasi close sendiri — fix agar bisa dipakai berhari-hari akan tetapi
// masih mempertahankan kestabilannya"), di atas lapis v2.7 (denyut jantung
// + pemulihan WebView2 + pengawas server):
//   1. JENDELA HANCUR TAK TERDUGA -> DIBANGUN ULANG OTOMATIS. Jalan keluar
//      aplikasi kini SATU saja: tombol tutup ASLI pengguna (saat WebView2
//      hidup) atau mulai-ulang pembaruan. Bila jendela hancur karena galat
//      WebView2/OS (biasa terjadi saat lama menganggur / bangun tidur),
//      jendela + tampilan dibangun ulang DI DALAM loop yang sama —
//      aplikasi tidak bisa "close sendiri" lagi.
//   2. WATCHDOG ANTI-MACET (guard.rs): loop jendela yang menggantung
//      (pembuatan WebView2 menunggu tanpa batas saat prosesnya macet —
//      wait_with_pump wry tidak berbatas) dideteksi dari DETAK yang
//      berhenti > 3 menit (di luar dialog folder & di luar bangun tidur).
//      Aksinya: hentikan proses WebView2 MILIK APLIKASI ini saja (anak
//      proses sendiri — proses WebView2 aplikasi lain tidak tersentuh)
//      supaya penungguan yang menggantung kembali galat, lalu denyut
//      jantung v2.7 memulihkan tampilan otomatis.
//   3. Dialog folder kini menandai "dialog terbuka" (dialog_buka) supaya
//      watchdog tidak menganggap loop macet saat pengguna memilih folder.
//   Pengawas server (v2.7) ikut diperkuat anti-panik — lihat server.rs.

use crate::guard::{self, DenyutBersama};
use crate::state::AppState;
use crate::FIXED_PORT;
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder};
use wry::{webview_version, MemoryUsageLevel, NewWindowResponse, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

/// v2.7 — jeda denyut jantung penjaga: loop bangun tiap 20 detik untuk
/// (a) memastikan WebView2 masih hidup (bila mati: dipulihkan otomatis)
/// dan (b) menurunkan target memori saat jendela idle — cukup sering
/// untuk pulih cepat, cukup jarang untuk tetap ringan.
const DENYUT: Duration = Duration::from_secs(20);

/// v2.8 — jadwal kebangunan thread watchdog (membaca detak loop jendela).
const DENYUT_WATCHDOG: Duration = Duration::from_secs(10);

/// Perintah dari thread server ke event loop utama.
pub enum UserEvent {
    /// Dialog pilih folder (v1.89: dipakai folder data utama MAUPUN folder
    /// SUMBER custom tab PERUBAHAN — dialognya sama); hasil dikirim balik
    /// lewat saluran.
    PickFolder(mpsc::Sender<Option<PathBuf>>),
    /// Bawa jendela ke depan (aplikasi dibuka kedua kali).
    Focus,
}

/// Skrip yang disuntikkan sebelum halaman berjalan: cegah window.open dan
/// tautan _blank membuka jendela/program lain — semuanya tetap di dalam app.
const BLOCK_JS: &str = r#"(function(){try{window.open=function(){return null;};}catch(e){}
try{document.addEventListener("click",function(ev){try{var a=ev.target&&ev.target.closest?ev.target.closest("a[href]"):null;
if(a&&a.target==="_blank"){ev.preventDefault();location.href=a.href;}}catch(e){}},true);}catch(e){}})();"#;

/// Keadaan tampilan yang SELURUHNYA bisa dibangun ulang (v2.8): jendela,
/// tampilan web, dan penanda-penanda penjaga hidup dalam satu struct supaya
/// fungsi pemulihan cukup memegang satu pegangan.
struct Ui {
    /// jendela utama; None = sedang tidak ada (dibangun ulang tiap denyut).
    jendela: Option<Window>,
    /// konteks WebView2 (data pengguna tetap aman di folder WebViewData).
    web_context: WebContext,
    /// tampilan web aktif; None = mati/hancur (pemulihan otomatis).
    webview: Option<WebView>,
    /// denyut "WebView2 tidak merespons" berturut-turut (v2.7).
    galat_beruntun: u32,
    /// terakhir diketahui jendela aktif/di-depan (untuk level memori).
    jendela_fokus: bool,
    /// v2.8 — true HANYA setelah tombol tutup ASLI pengguna diterima;
    /// satu-satunya jalan keluar aplikasi yang disetujui.
    keluar_disetujui: bool,
    /// URL halaman (dibangun sekali; dipakai ulang tiap pemulihan).
    url: String,
}

pub fn run() {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let local_dir = std::env::var("LOCALAPPDATA")
        .map(|v| PathBuf::from(v).join("Bli"))
        .unwrap_or_else(|_| exe_dir.join("bli-data"));
    let _ = std::fs::create_dir_all(&local_dir);
    let config_path = std::env::var_os("BLI_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| local_dir.join("config.json"));
    // folder data WebView2 (localStorage/IndexedDB aplikasi tersimpan di sini)
    let webview_data_dir = local_dir.join("WebViewData");

    // mode ambil-alih setelah "restart": tunggu aplikasi lama benar-benar tutup
    if std::env::args().any(|a| a == "--takeover") {
        wait_port_free(FIXED_PORT, Duration::from_secs(15));
    }

    let mut builder = EventLoopBuilder::<UserEvent>::with_user_event();
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();

    let state = std::sync::Arc::new(AppState::new(crate::state::new_token(), exe_dir.clone(), config_path));
    state.set_proxy(proxy);

    // catat kepanikan ke error-log.txt agar masalah bisa dilacak
    // (v2.8: sertakan nama thread supaya sumber kepanikan jelas)
    {
        let st = std::sync::Arc::clone(&state);
        std::panic::set_hook(Box::new(move |info| {
            let nama = std::thread::current()
                .name()
                .unwrap_or("<tanpa nama>")
                .to_string();
            st.log_line("error", &format!("PANIK [{}]: {}", nama, info));
        }));
    }

    // WebView2 Runtime harus ada (bawaan Windows 10 yang ter-update).
    // v1.87: bila belum terpasang, aplikasi MEMASANGNYA OTOMATIS — unduh
    // penginstal RESMI Microsoft (Evergreen Bootstrapper) lalu pasang
    // senyap, baru periksa ulang (permintaan: "pada saat deteksi ada yang
    // belum terpasang program otomatis memasangnya" — mencegah
    // program korup/error saat dijalankan).
    if webview_version().is_err() {
        info_box(
            "Microsoft Edge WebView2 Runtime belum terpasang di komputer ini.\n\n\
             Aplikasi Bli akan MEMASANGNYA OTOMATIS sekarang: penginstal resmi \u2026",
        );
    }
}
