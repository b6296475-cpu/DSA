// Bli — aplikasi desktop native (host) untuk aplikasi NPB NYELL.
// Menyajikan index.html lewat server lokal 127.0.0.1 dan mengimplementasikan
// seluruh API jembatan (NPB) sehingga semua fitur berjalan seperti di exe asli.
//
// v1.81: seluruh modul host berada di pustaka `bli` (src/lib.rs) — berkas ini
// hanya titik masuk: jendela WebView2 di Windows / server uji di Linux.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// (dipakai hanya mode uji Linux)
#[cfg(not(windows))]
use std::path::PathBuf;
#[cfg(not(windows))]
use std::sync::Arc;

fn main() {
    #[cfg(windows)]
    bli::winapp::run();

    #[cfg(not(windows))]
    test_main();
}

/// Mode uji (Linux): hanya server + API, tanpa jendela — dipakai untuk
/// menguji seluruh endpoint (tests/api.rs, tests/update_flow.rs,
/// tests/bridge_host.rs).
#[cfg(not(windows))]
fn test_main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(bli::FIXED_PORT);
    let app_dir = std::env::var("BLI_APP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let config_path = std::env::var("BLI_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| app_dir.join("test-config.json"));

    let state = Arc::new(bli::state::AppState::new(
        bli::state::new_token(),
        app_dir,
        config_path,
    ));
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).expect("gagal bind port");
    let port = bli::server::start(state.clone(), listener).expect("gagal menjalankan server");

    println!("=== BLI TEST SERVER ===");
    println!("URL   : http://127.0.0.1:{}/?npb={}:{}", port, port, state.token);
    println!("token : {}", state.token);
    println!("Tekan Ctrl-C untuk berhenti.");
    loop {
        std::thread::park();
    }
}
