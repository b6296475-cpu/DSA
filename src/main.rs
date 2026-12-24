// Bli — aplikasi desktop native (host) untuk aplikasi NPB NYELL.
// Menyajikan index.html lewat server lokal 127.0.0.1 dan mengimplementasikan
// seluruh API jembatan (NPB) sehingga semua fitur berjalan seperti di exe asli.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod jsutil;
mod kkso;
mod dpddup;
mod expdate;
mod convert;
mod perubahan;
mod paths;
mod server;
mod state;
mod timefmt;
mod update;
#[cfg(windows)]
mod winapp;

/// Port tetap agar asal (origin) halaman tidak berubah — localStorage,
/// IndexedDB, dan izin folder WebView2 tetap teringat antar-jalannya aplikasi.
pub const FIXED_PORT: u16 = 39271;

fn main() {
    #[cfg(windows)]
    winapp::run();

    #[cfg(not(windows))]
    test_main();
}

/// Mode uji (Linux): hanya server + API, tanpa jendela — dipakai untuk
/// menguji seluruh endpoint dengan curl.
#[cfg(not(windows))]
fn test_main() {
    use std::path::PathBuf;
    use std::sync::Arc;

    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(FIXED_PORT);
    let app_dir = std::env::var("BLI_APP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let config_path = std::env::var("BLI_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| app_dir.join("test-config.json"));

    let state = Arc::new(state::AppState::new(state::new_token(), app_dir, config_path));
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("gagal bind port");
    let port = server::start(state.clone(), listener).expect("gagal menjalankan server");

    println!("=== BLI TEST SERVER ===");
    println!("URL   : http://127.0.0.1:{}/?npb={}:{}", port, port, state.token);
    println!("token : {}", state.token);
    println!("Tekan Ctrl-C untuk berhenti.");
    loop {
        std::thread::park();
    }
}
