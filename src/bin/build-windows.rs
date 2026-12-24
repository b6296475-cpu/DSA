// Build Bli.exe (mode release) — port Rust (v1.81) dari build-windows.bat.
// Perilaku & pesan identik dengan batch lama: periksa cargo terpasang,
// jalankan `cargo build --release` dari folder sumber, tampilkan lokasi
// hasil, lalu tunggu Enter sebelum jendela ditutup (agar jendela tidak
// langsung hilang saat dijalankan lewat klik dua kali).
//
// Pemakaian:
//   cargo run --bin build-windows
// atau jalankan langsung target\release\build-windows.exe dari folder sumber.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Folder kerja: folder yang memuat Cargo.toml — folder sekarang bila ada,
/// kalau tidak, folder tempat exe ini berada (meniru "%~dp0" batch lama).
fn base_dir() -> PathBuf {
    if Path::new("Cargo.toml").exists() {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("Cargo.toml").exists() {
                return dir.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn cargo_ada() -> bool {
    Command::new("cargo")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn pause() {
    print!("Tekan Enter untuk menutup... ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
}

fn main() {
    let dir = base_dir();

    if !cargo_ada() {
        println!("[!] cargo tidak ditemukan.");
        println!();
        println!("    Pasang Rust dulu dari https://rustup.rs (pilih default),");
        println!("    buka jendela Command Prompt BARU, lalu jalankan file ini lagi.");
        println!();
        pause();
        std::process::exit(1);
    }

    println!("[*] Membangun Bli.exe (mode release)...");
    println!("    (build pertama memakan waktu beberapa menit)");
    println!();

    let status = Command::new("cargo")
        .arg("build")
        .arg("--release")
        .current_dir(&dir)
        .status();

    match status {
        Ok(s) if s.success() => {}
        _ => {
            println!();
            println!("[!] Gagal membangun. Pastikan \"Desktop development with C++\"");
            println!("    dari Visual Studio Build Tools sudah terpasang.");
            pause();
            std::process::exit(1);
        }
    }

    println!();
    println!("[OK] Selesai!");
    if cfg!(windows) {
        println!("     Hasil: {}\\target\\release\\Bli.exe", dir.display());
    } else {
        println!("     Hasil: {}/target/release/Bli", dir.display());
    }
    println!();
    println!("     Catatan: build MSVC tidak butuh WebView2Loader.dll");
    println!("     (loader sudah tertanam di dalam exe).");
    println!();
    println!("     v1.88: CRT STATIS — hasil build TIDAK butuh VCRUNTIME140.dll");
    println!("     / VCRUNTIME140_1.dll (Visual C++ Redistributable) di komputer;");
    println!("     exe MANDIRI, langsung jalan di PC mana pun.");
    println!("     (tata letak CRT diatur otomatis lewat .cargo/config.toml).");
    println!();
    pause();
}
