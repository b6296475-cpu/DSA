// Skrip build (v1.75 — versi ringan): kompres assets/index.html menjadi
// gzip level terbaik ke OUT_DIR/embed/index.html.gz. Exe menanam hasil
// kompresi (ratusan KB, bukan ~733 KB) sehingga ukuran exe, paket pembaruan
// dist/Bli-update.zip, dan folder cadangan backup\ menjadi jauh lebih kecil.
// File index.html asli tetap tidak berubah dan tetap dipasang ke folder
// aplikasi seperti biasa oleh sistem pembaruan.

use std::io::Write;
use std::path::Path;

fn main() {
    let src = Path::new("assets/index.html");
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR harus tersedia saat build");
    let dst = Path::new(&out_dir).join("embed");
    std::fs::create_dir_all(&dst).expect("gagal membuat folder OUT_DIR/embed");

    let data = std::fs::read(src).expect("gagal membaca assets/index.html");
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&data).expect("gagal mengompres index.html");
    let gz = enc.finish().expect("gagal menyelesaikan kompresi index.html");
    std::fs::write(dst.join("index.html.gz"), gz).expect("gagal menulis index.html.gz");

    println!("cargo:rerun-if-changed=assets/index.html");
    println!("cargo:rerun-if-changed=build.rs");
}
