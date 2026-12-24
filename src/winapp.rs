// Bagian khusus Windows: jendela (tao) + tampilan web (wry/WebView2) +
// dialog folder asli (rfd) + satu-instansi + mulai ulang.

use crate::state::AppState;
use crate::FIXED_PORT;
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, WindowBuilder};
use wry::{webview_version, NewWindowResponse, WebContext, WebViewBuilder};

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
    {
        let st = std::sync::Arc::clone(&state);
        std::panic::set_hook(Box::new(move |info| {
            st.log_line("error", &format!("PANIK: {}", info));
        }));
    }

    // WebView2 Runtime harus ada (bawaan Windows 10 yang ter-update).
    // v1.87: bila belum terpasang, aplikasi MEMASANGNYA OTOMATIS — unduh
    // penginstal RESMI Microsoft (Evergreen Bootstrapper) lalu pasang
    // senyap, baru periksa ulang (permintaan: "pada saat deteksi ada yang
    // belum terpasang program otomatis memasangkannya" — mencegah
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
    let builder = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(url)
        .with_navigation_handler(|uri| uri.starts_with("http"))
        .with_new_window_req_handler(|_uri, _feat| NewWindowResponse::Deny)
        .with_initialization_script(BLOCK_JS);
    #[cfg(debug_assertions)]
    let builder = builder.with_devtools(true);
    let webview = match builder.build(&window) {
        Ok(wv) => wv,
        Err(e) => {
            fatal_box(&format!("Gagal menyiapkan tampilan aplikasi (WebView2): {}", e));
            return;
        }
    };

    let win_id = window.id();
    event_loop.run(move |event, _, control_flow| {
        // jaga objek tetap hidup selama aplikasi berjalan
        let _ = &webview;
        let _ = &web_context;

        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::PickFolder(tx)) => {
                // dialog folder Windows asli, menempel ke jendela utama
                let picked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    rfd::FileDialog::new().set_parent(&window).pick_folder()
                }))
                .ok()
                .flatten();
                let _ = tx.send(picked);
            }
            Event::UserEvent(UserEvent::Focus) => {
                window.set_minimized(false);
                window.set_focus();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } if window_id == win_id => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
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
