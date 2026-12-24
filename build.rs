// Skrip build (v1.82 — sumber frontend dari Rust): ekstrak string mentah
// INDEX_HTML dari src/frontend.rs lalu kompres menjadi gzip level terbaik
// ke OUT_DIR/embed/index.html.gz. Exe menanam hasil kompresi (ratusan KB,
// bukan ~733 KB) sehingga ukuran exe, paket pembaruan dist/Bli-update.zip,
// dan folder cadangan backup\ tetap jauh lebih kecil — perilaku identik
// dengan v1.75, hanya sumber html yang pindah dari assets/index.html ke
// konstanta Rust (lihat src/frontend.rs).
//
// CATATAN: pengekstrak di sini sengaja DUPLIKAT kecil dari helper
// frontend::html_from_source — build.rs berjalan sebagai crate terpisah
// (build-dependencies) dan tidak bisa memakai modul crate utama.

use std::io::Write;
use std::path::Path;

const RAW_OPEN: &str = "r####\"";
const RAW_CLOSE: &str = "\"####";

fn main() {
    let src = Path::new("src/frontend.rs");
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR harus tersedia saat build");
    let dst = Path::new(&out_dir).join("embed");
    std::fs::create_dir_all(&dst).expect("gagal membuat folder OUT_DIR/embed");

    let source = std::fs::read_to_string(src).expect("gagal membaca src/frontend.rs");
    let start = source
        .find(RAW_OPEN)
        .expect("penanda string mentah r#### tidak ketemu di src/frontend.rs")
        + RAW_OPEN.len();
    let end = start
        + source[start..]
            .find(RAW_CLOSE)
            .expect("penutup string mentah tidak ketemu di src/frontend.rs");
    let html = &source[start..end];

    // pagar: frontend yang tertanam harus lengkap + ber-versi — gagal
    // keras saat build bila format file rusak (jangan embed senyap)
    assert!(
        html.len() > 100_000,
        "frontend hasil ekstraksi terlalu kecil ({} B) - src/frontend.rs rusak?",
        html.len()
    );
    assert!(
        html.contains("npb-version"),
        "frontend hasil ekstraksi tanpa npb-version - src/frontend.rs rusak?"
    );

    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(html.as_bytes())
        .expect("gagal mengompres frontend");
    let gz = enc.finish().expect("gagal menyelesaikan kompresi frontend");
    std::fs::write(dst.join("index.html.gz"), gz).expect("gagal menulis index.html.gz");

    println!("cargo:rerun-if-changed=src/frontend.rs");
    println!("cargo:rerun-if-changed=build.rs");
}
