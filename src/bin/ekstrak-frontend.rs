// Ekstrak frontend bawaan menjadi file index.html (v1.82).
//
// Sejak v1.82 frontend web hidup sebagai konstanta Rust
// (frontend::INDEX_HTML di src/frontend.rs); alat ini menuliskannya
// kembali menjadi file biasa ketika dibutuhkan — terutama untuk
// menyusun paket pembaruan dist/Bli-update.zip di CI (index.html
// WAJIB ada di dalam paket karena sistem pembaruan tetap memasang
// file index.html ke folder aplikasi).
//
// Pemakaian:
//   cargo run --bin ekstrak-frontend -- [path-tujuan]
//   (default: assets/index.html — artefak lokal, diabaikan git)

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let target = args
        .first()
        .map(|s| s.as_str())
        .unwrap_or("assets/index.html");

    let html = bli::frontend::INDEX_HTML;
    let ver = bli::update::parse_version(html.as_bytes())
        .unwrap_or_else(|| "?".to_string());

    let path = Path::new(target);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).unwrap_or_else(|e| {
                eprintln!("ekstrak-frontend: GAGAL membuat folder {}: {}", parent.display(), e);
                std::process::exit(2);
            });
        }
    }
    std::fs::write(path, html.as_bytes()).unwrap_or_else(|e| {
        eprintln!("ekstrak-frontend: GAGAL menulis {}: {}", path.display(), e);
        std::process::exit(2);
    });
    println!(
        "ekstrak-frontend: {} tertulis ({} B, npb-version {})",
        path.display(),
        html.len(),
        ver
    );
}
