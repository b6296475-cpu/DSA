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
             Aplikasi Bli akan MEMASANGNYA OTOMATIS sekarang: penginstal resmi \
             Microsoft diunduh lalu dipasang dengan mode senyap. Butuh beberapa \
             menit tergantung koneksi internet.\n\nTekan OK untuk mulai...",
        );
        state.log_line("warn", "WebView2 Runtime tidak ditemukan — pemasangan OTOMATIS dimulai (v1.87)");
        match crate::deteksi::pasang_webview2() {
            Ok(()) => {}
            Err(e) => {
                state.log_line(
                    "error",
                    &format!("Pemasangan otomatis WebView2 GAGAL: {}", e),
                );
                fatal_box(&format!(
                    "Gagal memasang WebView2 Runtime secara otomatis:\n{}\n\n\
                     Silakan pasang manual dari situs resmi Microsoft:\n\
                     https://developer.microsoft.com/microsoft-edge/webview2/\n\n\
                     Setelah selesai dipasang, buka aplikasi Bli kembali.",
                    e
                ));
                return;
            }
        }
        if webview_version().is_err() {
            fatal_box(
                "WebView2 Runtime masih tidak ditemukan setelah pemasangan \
                 otomatis (mungkin perlu menyalakan ulang komputer atau hak \
                 Administrator).\n\nSilakan pasang manual dari situs resmi \
                 Microsoft:\nhttps://developer.microsoft.com/microsoft-edge/webview2/\n\n\
                 Setelah selesai dipasang, buka aplikasi Bli kembali.",
            );
            return;
        }
        state.log_line("info", "Pemasangan otomatis WebView2 BERHASIL — lanjut membuka jendela aplikasi");
    }

    // satu instansi: port tetap; bila dipakai aplikasi Bli lain -> fokuskan lalu keluar
    let port: u16;
    match acquire_listener(FIXED_PORT) {
        Some(listener) => match crate::server::start(state.clone(), listener) {
            Ok(p) => port = p,
            Err(e) => {
                fatal_box(&format!("Gagal menjalankan server lokal aplikasi: {}", e));
                return;
            }
        },
        None => return, // instansi lain sudah jalan dan sudah difokuskan
    }

    let window = match WindowBuilder::new()
        .with_title("Bli")
        .with_inner_size(LogicalSize::new(1280u32, 800u32))
        .with_min_inner_size(LogicalSize::new(480u32, 320u32))
        .with_window_icon(make_icon())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            fatal_box(&format!("Gagal membuat jendela aplikasi: {}", e));
            return;
        }
    };

    let url = format!("http://127.0.0.1:{}/?npb={}:{}", port, port, state.token);
    let mut web_context = WebContext::new(Some(webview_data_dir));
    let webview = match bangun_webview(&window, &mut web_context, &url) {
        Ok(wv) => Some(wv),
        Err(e) => {
            fatal_box(&format!("Gagal menyiapkan tampilan aplikasi (WebView2): {}", e));
            return;
        }
    };

    let mut ui = Ui {
        jendela: Some(window),
        web_context,
        webview,
        galat_beruntun: 0,
        jendela_fokus: true,
        keluar_disetujui: false,
        url,
    };

    // v2.8 — detak bersama loop jendela + thread watchdog pembacanya.
    let denyut = Arc::new(DenyutBersama::baru());
    let mulai = Instant::now();
    let _watchdog = mulai_watchdog(Arc::clone(&state), Arc::clone(&denyut), mulai);

    event_loop.run(move |event, target, control_flow| {
        // jaga objek tetap hidup selama aplikasi berjalan
        let _ = &ui.web_context;

        // v2.7: bangun lagi tiap DENYUT (bukan Wait tanpa batas) — loop
        // selalu tahu keadaan WebView2 dan bisa memulihkan sendiri.
        *control_flow = ControlFlow::WaitUntil(Instant::now() + DENYUT);

        // v2.8: loop hidup — berdetak pada tiap event yang diproses.
        denyut.detak(mulai.elapsed().as_secs());

        // v2.7: satu kepanikan di loop TIDAK BOLEH menutup aplikasi —
        // tangkap, catat ke error-log.txt, aplikasi tetap terbuka.
        let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            layani_event(&event, &state, target, &mut ui, &denyut)
        }));
        match hasil {
            Ok(true) => *control_flow = ControlFlow::Exit, // keluar diminta pengguna
            Ok(false) => {}
            Err(_) => state.log_line(
                "error",
                "PANIK di loop jendela ditangkap — aplikasi tetap terbuka (v2.7)",
            ),
        }
    });
}

/// Layani satu event loop. true = keluar aplikasi (permintaan tutup ASLI
/// dari pengguna); false = lanjut berjalan.
fn layani_event(
    event: &Event<'_, UserEvent>,
    state: &AppState,
    target: &EventLoopWindowTarget<UserEvent>,
    ui: &mut Ui,
    denyut: &DenyutBersama,
) -> bool {
    match event {
        Event::UserEvent(UserEvent::PickFolder(tx)) => {
            // dialog folder Windows asli, menempel ke jendela utama.
            // v2.8: tandai "dialog terbuka" supaya watchdog tahu loop
            // sengaja tidak berdetak selama pemakai memilih folder.
            let picked = if let Some(w) = ui.jendela.as_ref() {
                denyut.dialog(true);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    rfd::FileDialog::new().set_parent(w).pick_folder()
                }))
                .ok()
                .flatten();
                denyut.dialog(false);
                r
            } else {
                None // jendela sedang dibangun ulang — tidak ada induk dialog
            };
            let _ = tx.send(picked);
        }
        Event::UserEvent(UserEvent::Focus) => {
            if let Some(w) = ui.jendela.as_ref() {
                w.set_minimized(false);
                w.set_focus();
            }
        }
        Event::WindowEvent {
            event: WindowEvent::Focused(ada),
            ..
        } => {
            ui.jendela_fokus = *ada;
            atur_level_memori(ui);
        }
        // v2.7 — DENYUT JANTUNG: cek kesehatan WebView2 + atur memori.
        Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
            denyut_jantung(state, target, ui);
        }
        Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            window_id,
            ..
        } if ui.jendela.as_ref().map(|w| w.id()) == Some(*window_id) => {
            // v2.7: bila WebView2 sudah MATI, "permintaan tutup" ini bukan
            // dari pengguna — itu efek proses WebView2 yang berhenti saat
            // lama menganggur. PULIHKAN tampilan, jangan keluar: aplikasi
            // tetap terbuka berhari-hari seperti permintaan pemilik.
            let hidup = cek_hidup(ui.webview.as_ref());
            if hidup {
                ui.keluar_disetujui = true; // v2.8: tutup ASLI — satu-satunya jalan keluar
                return true;
            }
            state.log_line(
                "warn",
                "Tutup-jendela terdeteksi saat WebView2 mati — dipulihkan otomatis, aplikasi tetap terbuka (v2.7)",
            );
            pulihkan(state, target, ui);
        }
        // v2.8 — JENDELA HANCUR TANPA PERINTAH TUTUP PENGGUNA: bangun ulang
        // jendela + tampilan di dalam loop yang sama. Inilah penutup celah
        // terakhir "close sendiri": jalan keluar aplikasi kini HANYA tombol
        // tutup asli (atau mulai-ulang pembaruan); semua galat lain
        // dipulihkan otomatis.
        Event::WindowEvent {
            event: WindowEvent::Destroyed,
            window_id,
            ..
        } if ui.jendela.as_ref().map(|w| w.id()) == Some(*window_id) => {
            ui.jendela = None; // Window lama sudah hancur; buang sisa handle
            if !ui.keluar_disetujui {
                state.log_line(
                    "error",
                    "Jendela hancur TANPA perintah tutup pengguna — membangun ulang jendela+tampilan otomatis, aplikasi tetap terbuka (v2.8)",
                );
                bangun_ulang_jendela(state, target, ui);
            }
        }
        _ => {}
    }
    false
}

/// Bangun WebView2 baru dengan opsi standar (dipakai saat mulai dan saat
/// pemulihan setelah proses WebView2 mati).
fn bangun_webview(
    window: &tao::window::Window,
    web_context: &mut WebContext,
    url: &str,
) -> wry::Result<WebView> {
    let builder = WebViewBuilder::new_with_web_context(web_context)
        .with_url(url)
        .with_navigation_handler(|uri| uri.starts_with("http"))
        .with_new_window_req_handler(|_uri, _feat| NewWindowResponse::Deny)
        .with_initialization_script(BLOCK_JS);
    #[cfg(debug_assertions)]
    let builder = builder.with_devtools(true);
    builder.build(window)
}

/// Apakah WebView2 masih hidup (probe skrip ringan; galat berarti proses
/// WebView2 sudah tidak bisa menerima perintah).
fn cek_hidup(webview: Option<&WebView>) -> bool {
    match webview {
        Some(wv) => wv.evaluate_script("void 0").is_ok(),
        None => false,
    }
}

/// v2.7 — RAM RINGAN saat aplikasi dibiarkan terbuka lama: turunkan target
/// memori WebView2 ke LOW saat jendela tanpa fokus/diminimalkan (WebView2
/// memangkas memori penampil jauh lebih hemat), kembali NORMAL begitu
/// jendela dipakai lagi. Runtime WebView2 lama (<114) mengabaikannya.
fn atur_level_memori(ui: &Ui) {
    if let Some(wv) = ui.webview.as_ref() {
        let idle = !ui.jendela_fokus
            || ui.jendela.as_ref().map(|w| w.is_minimized()).unwrap_or(false);
        let _ = wv.set_memory_usage_level(if idle {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        });
    }
}

/// v2.7 — DENYUT JANTUNG (tiap 20 dtk): bila WebView2 dua denyut berturut-
/// turut tidak merespons (prosesnya mati — biasa setelah komputer
/// tidur/bangun atau menganggur berhari-hari), pulihkan otomatis.
/// v2.8 — bila JENDELA-nya sendiri tidak ada (hancur tak terduga),
/// bangun ulang jendela + tampilan.
fn denyut_jantung(state: &AppState, target: &EventLoopWindowTarget<UserEvent>, ui: &mut Ui) {
    if ui.jendela.is_none() {
        bangun_ulang_jendela(state, target, ui);
        atur_level_memori(ui);
        return;
    }
    if let Some(wv) = ui.webview.as_ref() {
        if wv.evaluate_script("void 0").is_ok() {
            ui.galat_beruntun = 0;
        } else {
            ui.galat_beruntun += 1;
            if ui.galat_beruntun >= 2 {
                state.log_line(
                    "warn",
                    "WebView2 tidak merespons (denyut jantung) — pulihkan tampilan otomatis (v2.7)",
                );
                pulihkan(state, target, ui);
            }
        }
    } else {
        // belum ada webview (pemulihan sebelumnya gagal) — coba lagi
        pulihkan(state, target, ui);
    }
    atur_level_memori(ui);
}

/// Ganti WebView2 yang mati dengan yang baru (URL sama — halaman dimuat
/// ulang, data pengguna tersimpan tetap aman di WebViewData).
fn pulihkan(state: &AppState, target: &EventLoopWindowTarget<UserEvent>, ui: &mut Ui) {
    // v2.8: tanpa jendela tidak ada tempat menempel — bangun ulang keduanya
    if ui.jendela.is_none() {
        bangun_ulang_jendela(state, target, ui);
        return;
    }
    ui.webview = None; // buang yang lama (prosesnya sudah mati)
    match bangun_webview(ui.jendela.as_ref().unwrap(), &mut ui.web_context, &ui.url) {
        Ok(wv) => {
            ui.webview = Some(wv);
            ui.galat_beruntun = 0;
        }
        Err(e) => {
            state.log_line(
                "error",
                &format!(
                    "Gagal memulihkan tampilan WebView2: {} — coba lagi tiap denyut (v2.7)",
                    e
                ),
            );
        }
    }
}

/// v2.8 — bangun ulang JENDELA + TULISAN sekaligus di dalam loop yang sama
/// (dipakai saat jendela hancur tanpa perintah tutup pengguna; jalan keluar
/// loop hanya tombol tutup asli). false = gagal (dicoba ulang tiap denyut).
fn bangun_ulang_jendela(
    state: &AppState,
    target: &EventLoopWindowTarget<UserEvent>,
    ui: &mut Ui,
) -> bool {
    ui.webview = None;
    ui.jendela = None;
    match WindowBuilder::new()
        .with_title("Bli")
        .with_inner_size(LogicalSize::new(1280u32, 800u32))
        .with_min_inner_size(LogicalSize::new(480u32, 320u32))
        .with_window_icon(make_icon())
        .build(target)
    {
        Ok(w) => {
            ui.jendela = Some(w);
            match bangun_webview(ui.jendela.as_ref().unwrap(), &mut ui.web_context, &ui.url) {
                Ok(wv) => {
                    ui.webview = Some(wv);
                    ui.galat_beruntun = 0;
                    state.log_line(
                        "info",
                        "Jendela + tampilan berhasil dibangun ulang — aplikasi tetap terbuka (v2.8)",
                    );
                    true
                }
                Err(e) => {
                    state.log_line(
                        "error",
                        &format!(
                            "Gagal membangun ulang tampilan (WebView2): {} — coba lagi tiap denyut (v2.8)",
                            e
                        ),
                    );
                    false
                }
            }
        }
        Err(e) => {
            state.log_line(
                "error",
                &format!("Gagal membangun ulang jendela: {} — coba lagi tiap denyut (v2.8)", e),
            );
            false
        }
    }
}

/// v2.8 — thread watchdog: baca detak loop jendela tiap 10 dtk; putusan
/// murni dari guard.rs; aksi BUNUH = hentikan proses WebView2 MILIK
/// aplikasi (lihat matikan_webview2_anak). Thread ini sendiri tidak pernah
/// panik (aksi dibungkus aman) dan tidak pernah selesai selama aplikasi
/// berjalan.
fn mulai_watchdog(
    state: Arc<AppState>,
    denyut: Arc<DenyutBersama>,
    mulai: Instant,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("bli-watchdog".into())
        .spawn(move || {
            let cfg = guard::CfgWatchdog::default();
            let mut bunuh_lalu: u64 = 0; // detik bunuh terakhir; 0 = belum pernah
            let mut jadwal_lalu = mulai.elapsed().as_secs();
            loop {
                std::thread::sleep(DENYUT_WATCHDOG);
                let kini = mulai.elapsed().as_secs();
                // meleset dari jadwal (interval + kelonggaran) -> komputer
                // tidur lalu bangun — jam semua pihak ikut melompat; sabar.
                let lewat_jadwal = kini
                    .saturating_sub(jadwal_lalu + DENYUT_WATCHDOG.as_secs())
                    > cfg.bangun_tidur_detik;
                let umur_bunuh = if bunuh_lalu == 0 {
                    u64::MAX
                } else {
                    kini.saturating_sub(bunuh_lalu)
                };
                let a = guard::Amatan {
                    kini,
                    detak_terakhir: denyut.detak_terakhir(),
                    dialog_buka: denyut.dialog_terbuka(),
                    lewat_jadwal,
                    umur_bunuh,
                };
                if let guard::Putusan::Bunuh = guard::putus_watchdog(&cfg, &a) {
                    state.log_line(
                        "warn",
                        "Loop jendela terdeteksi MACET (detak berhenti > 3 menit, tanpa dialog, bukan bangun tidur) — menghentikan proses WebView2 milik aplikasi agar loop lepas (v2.8)",
                    );
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        matikan_webview2_anak(&state)
                    }));
                    bunuh_lalu = kini;
                }
                jadwal_lalu = kini;
            }
        })
        .expect("gagal memulai thread watchdog")
}

/// v2.8 — hentikan proses WebView2 ANAK PROSES SENDIRI (msedgewebview2.exe
/// yang dilahirkan aplikasi ini) supaya penungguan COM yang menggantung loop
/// jendela kembali galat — loop lepas, denyut jantung lalu memulihkan
/// tampilan otomatis. HANYA proses yang INDUKNYA aplikasi ini: proses
/// WebView2 milik aplikasi lain tidak pernah tersentuh. Saat sehat, fungsi
/// ini tidak pernah dipanggil (lihat putus_watchdog).
fn matikan_webview2_anak(state: &AppState) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    let pid_sendiri = std::process::id();
    let mut dibunuh: u32 = 0;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap as isize == -1 {
            state.log_line("error", "watchdog: gagal mengambil snapshot proses (v2.8)");
            return;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let nama: String = String::from_utf16_lossy(&e.szExeFile)
                    .trim_end_matches('\0')
                    .to_ascii_lowercase();
                if nama == "msedgewebview2.exe" && e.th32ParentProcessID == pid_sendiri {
                    let h = OpenProcess(PROCESS_TERMINATE, 0, e.th32ProcessID);
                    if !h.is_null() {
                        if TerminateProcess(h, 1) != 0 {
                            dibunuh += 1;
                        }
                        CloseHandle(h);
                    }
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    state.log_line(
        "info",
        &format!(
            "watchdog: {} proses WebView2 milik aplikasi dihentikan agar loop jendela pulih (v2.8)",
            dibunuh
        ),
    );
}

/// Ikon jendela sederhana yang dibuat lewat kode (lingkaran biru + pita putih).
fn make_icon() -> Option<Icon> {
    let s: u32 = 32;
    let mut rgba = Vec::with_capacity((s * s * 4) as usize);
    for y in 0..s {
        for x in 0..s {
            let xf = x as f32 + 0.5;
            let yf = y as f32 + 0.5;
            let dx = xf - 16.0;
            let dy = yf - 16.0;
            let r = (dx * dx + dy * dy).sqrt();
            let px: [u8; 4] = if r > 15.0 {
                [0, 0, 0, 0]
            } else if (xf - yf - 1.0).abs() < 4.0 {
                [255, 255, 255, 255]
            } else {
                [28, 70, 152, 255]
            };
            rgba.extend_from_slice(&px);
        }
    }
    Icon::from_rgba(rgba, s, s).ok()
}

fn fatal_box(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = "Bli".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

/// Kotak pesan info (sebelum pemasangan otomatis dimulai) — v1.87.
fn info_box(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    let text: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let caption: Vec<u16> = "Bli".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONINFORMATION);
    }
}

/// Tunggu sampai port benar-benar bebas (setelah aplikasi lama ditutup).
fn wait_port_free(port: u16, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(_) => std::thread::sleep(Duration::from_millis(250)),
            Err(_) => return,
        }
    }
}

/// Coba ambil port tetap. None = sudah ada instansi Bli lain (fokuskan, keluar).
fn acquire_listener(fixed: u16) -> Option<std::net::TcpListener> {
    let mut port = fixed;
    loop {
        match std::net::TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => return Some(l),
            Err(_) => {
                if port == fixed && is_our_instance(fixed) {
                    let _ = http_request("POST", fixed, "/api/focus");
                    return None;
                }
                port += 1;
                if port > fixed + 20 {
                    fatal_box(&format!(
                        "Tidak dapat membuka port jaringan lokal ({}-{}).\nTutup aplikasi lain yang memakai port tersebut, lalu buka Bli lagi.",
                        fixed,
                        fixed + 20
                    ));
                    return None;
                }
            }
        }
    }
}

fn is_our_instance(port: u16) -> bool {
    http_request("GET", port, "/api/ping")
        .map(|(status, body)| status == 200 && body.contains("bli-host"))
        .unwrap_or(false)
}

/// Permintaan HTTP kecil memakai std (tanpa dependensi tambahan).
fn http_request(method: &str, port: u16, path: &str) -> Option<(u16, String)> {
    use std::io::{Read, Write};
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let req = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        method, path
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf).ok()?;
    let status = buf.split_whitespace().nth(1).and_then(|s| s.parse::<u16>().ok())?;
    let body = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    Some((status, body))
}
