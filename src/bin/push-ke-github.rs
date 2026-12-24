// Unggah kode sumber Bli ke GitHub — port Rust (v1.81) dari push-ke-github.bat
// v2 TAHAN-BANTING. Perilaku & pesan mengikuti batch lama (v1.91: alur
// PENIMPA dibuat AMAN - lihat poin push di bawah):
//   - log langkah otomatis ke push-log.txt di sebelah file ini
//   - identitas git + safe.directory disiapkan otomatis bila belum ada
//   - .gitignore dibuat ulang bila hilang
//   - dist/VERSION.txt disinkronkan dari npb-version di src/frontend.rs
//   - push biasa; bila ditolak: kondisi remote diperiksa dulu — bila repo
//     lebih maju (commit "dist: paket pembaruan" buatan Actions) commit itu
//     DIPERTAHANKAN lewat merge; PENIMPA (--force) hanya untuk riwayat yang
//     berbeda total (unggahan manual lama)
// Semua kegagalan berhenti dengan pesan jelas + jeda Enter.
//
// Pemakaian:
//   cargo run --bin push-ke-github
// atau jalankan langsung target\release\push-ke-github.exe dari folder sumber.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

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

struct Log {
    path: PathBuf,
}

impl Log {
    fn tulis(&self, msg: &str) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(f, "{}", msg);
        }
    }
}

fn sekarang() -> String {
    bli::timefmt::display(bli::timefmt::now_ms())
}

fn pause() {
    print!("Tekan Enter untuk menutup... ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
}

fn git_ada() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// true bila sukses (exit 0)
fn git(dir: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("git").args(args).current_dir(dir).output()
}

/// jalankan git dengan output langsung ke konsol (untuk push interaktif)
fn git_tampil(dir: &Path, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    Command::new("git").args(args).current_dir(dir).status()
}

fn config_global_terisi(kunci: &str) -> bool {
    Command::new("git")
        .args(["config", "--global", kunci])
        .output()
        .map(|o| o.status.success() && !o.stdout.is_empty())
        .unwrap_or(false)
}

fn buat_gitignore(dir: &Path) {
    println!("[*] .gitignore tidak ada di folder ini - dibuat ulang otomatis.");
    let isi = "/target/\n/update/\n/backup/\n/error-log.txt\n/index.html\n/config.json\n/test-config.json\n/bli-data/\n/installed-files.json\n/Bli/\n*.tmp\n*.log\n# dist/ tidak diabaikan: dibutuhkan agar aplikasi bisa mengambil pembaruan\n";
    let _ = std::fs::write(dir.join(".gitignore"), isi);
}

/// Ambil nilai npb-version dari frontend bawaan (v1.82: src/frontend.rs —
/// dulu assets/index.html), mis. "v1.82". Memakai parser resmi host
/// (update::parse_version) agar tak pernah beda hasil dengan aplikasi.
fn baca_versi_web(dir: &Path) -> Option<String> {
    let source = std::fs::read_to_string(dir.join("src").join("frontend.rs")).ok()?;
    let html = bli::frontend::html_from_source(&source)?;
    bli::update::parse_version(html.as_bytes())
}

fn main() {
    let dir = base_dir();
    let log = Log { path: dir.join("push-log.txt") };
    log.tulis(&format!("mulai {}", sekarang()));

    if !dir.is_dir() {
        println!("[X] Tidak bisa membuka folder: {}", dir.display());
        println!("    Bila file ini dijalankan langsung dari dalam ZIP: ekstrak dulu");
        println!("    seluruh isi zip ke folder aplikasi, lalu jalankan file hasil");
        println!("    ekstraksi - bukan yang di dalam jendela zip.");
        pause();
        std::process::exit(1);
    }
    log.tulis(&format!("folder ok: {}", dir.display()));

    if !git_ada() {
        println!("[X] Git belum terpasang. Unduh dari https://git-scm.com/download/win");
        println!("    lalu jalankan file ini lagi.");
        println!("    Alternatif tanpa Git: buka repo di GitHub, tekan \"Add file\" -");
        println!("    \"Upload files\", lalu seret seluruh isi folder aplikasi ke situ.");
        pause();
        std::process::exit(1);
    }

    println!("==================================================");
    println!("  Unggah kode sumber Bli ke repositori GitHub");
    println!("==================================================");
    println!();
    println!("  1. Buka https://github.com/new");
    println!("  2. Nama repo bebas, misalnya: Bli");
    println!("     Boleh juga repo yang sudah ada, mis. DSA -");
    println!("     isi lamanya akan ditimpa isi folder ini");
    println!("  3. Pilih PUBLIC agar build otomatis via Actions");
    println!("     berjalan dan aplikasi bisa mengambil pembaruan");
    println!("     tanpa login");
    println!("  4. JANGAN centang README / .gitignore / lisensi");
    println!("  5. Klik \"Create repository\"");
    println!();
    print!("Tempel URL repo Anda lalu tekan Enter, misalnya https://github.com/USER/Bli.git : ");
    let _ = std::io::stdout().flush();
    let mut repo = String::new();
    let _ = std::io::stdin().read_line(&mut repo);
    let repo = repo.trim().to_string();
    if repo.is_empty() {
        println!("[!] URL kosong - batal.");
        pause();
        std::process::exit(1);
    }
    println!();
    log.tulis(&format!("repo: {}", repo));

    // folder jaringan \\server\share ditolak git ("dubious ownership") —
    // izinkan sekali untuk semua (PERBAIKAN 1 di batch lama)
    let safe = git(&dir, &["config", "--global", "--get-all", "safe.directory"])
        .map(|o| String::from_utf8_lossy(&o.stdout).contains('*'))
        .unwrap_or(false);
    if !safe {
        let _ = git(&dir, &["config", "--global", "--add", "safe.directory", "*"]);
    }
    println!("[*] Folder jaringan kini diizinkan bagi git - pesan");
    println!("    \"dubious ownership\" tidak akan muncul lagi.");
    log.tulis("safe.directory ok");

    // identitas commit + login browser bila belum diatur
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".to_string());
    if !config_global_terisi("user.name") {
        let _ = git(&dir, &["config", "--global", "user.name", &user]);
    }
    if !config_global_terisi("user.email") {
        let _ = git(
            &dir,
            &["config", "--global", "user.email", &format!("{}@users.noreply.github.com", user)],
        );
    }
    if !config_global_terisi("credential.helper") {
        let _ = git(&dir, &["config", "--global", "credential.helper", "manager"]);
    }

    println!("[*] Menyiapkan git lokal...");
    if !dir.join(".git").exists() {
        let _ = git(&dir, &["init"]);
    }
    if !git(&dir, &["branch", "-M", "main"])
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        let _ = git(&dir, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    }

    // PERBAIKAN 2: file tersembunyi sering hilang saat disalin
    if !dir.join(".gitignore").exists() {
        buat_gitignore(&dir);
    }
    if !dir.join(".github").join("workflows").join("build.yml").exists() {
        println!("[!] PERHATIAN: .github\\workflows\\build.yml tidak ada di folder ini.");
        println!("    Salin folder tersembunyi .github dari paket perbaikan ini ke folder aplikasi");
        println!("    aktifkan Hidden items di menu View Explorer supaya terlihat.");
    }

    // PERBAIKAN 3: dist\VERSION.txt disamakan dengan npb-version frontend
    if let Some(v) = baca_versi_web(&dir) {
        let _ = std::fs::create_dir_all(dir.join("dist"));
        let _ = std::fs::write(
            dir.join("dist").join("VERSION.txt"),
            v.strip_prefix('v').unwrap_or(&v),
        );
    }

    let ada_versi = dir.join("dist").join("VERSION.txt").exists();
    let ada_zip = dir.join("dist").join("Bli-update.zip").exists();
    if ada_versi && ada_zip {
        println!("[*] Paket pembaruan siap: dist\\VERSION.txt + dist\\Bli-update.zip ikut diunggah.");
    } else if !ada_versi {
        println!("[!] dist\\VERSION.txt tidak ada - CEK PEMBARUAN GITHUB belum bisa memeriksa versi. Push dilanjutkan.");
    } else {
        println!("[!] dist\\Bli-update.zip tidak ada - paket unduh belum siap. Push dilanjutkan.");
    }
    log.tulis("siap push");

    let _ = git(&dir, &["add", "-A"]);
    let commit = git(&dir, &["commit", "-m", "Bli - host desktop NPB NYELL dengan pembaruan menyeluruh"]);
    match commit {
        Ok(o) if o.status.success() => {}
        _ => println!("    (tidak ada perubahan baru untuk di-commit)"),
    }

    let _ = git(&dir, &["remote", "remove", "origin"]);
    let _ = git(&dir, &["remote", "add", "origin", &repo]);

    println!("[*] Mengunggah ke {} ...", repo);
    println!();
    println!("    BILA DIMINTA LOGIN:");
    println!("      1. Jendela GitHub muncul - pilih \"Sign in with your browser\"");
    println!("      2. Di halaman login GitHub klik \"Continue with Google\" lalu");
    println!("         masuk dengan AKUN PEMILIK REPO, mis. b6296475-cpu");
    println!("      3. Bila muncul \"Authorize git-ecosystem\" - tekan Authorize");
    println!();

    let push = git_tampil(&dir, &["push", "-u", "origin", "main"]);
    let mut push_ok = push.map(|s| s.success()).unwrap_or(false);
    if push_ok {
        log.tulis("push ok");
    } else {
        println!();
        println!("[!] Push biasa ditolak. Kondisi repo di GitHub diperiksa dulu supaya");
        println!("    commit paket pembaruan otomatis (Actions) tidak ikut hilang ...");

        // v1.91: commit "dist: paket pembaruan ..." dibuat otomatis oleh
        // GitHub Actions setelah setiap push. PENIMPA --force buta menghapus
        // commit itu - akibatnya dist/VERSION.txt di repo mundur ke versi
        // lama dan aplikasi TIDAK mendeteksi versi terbaru (padahal kode
        // sudah di-push). Karena itu kondisi remote dibaca dulu:
        //   - remote lebih maju + riwayat sejalur -> MERGE (-X ours: isi
        //     lokal menang saat bentrok; Actions membangun ulang paket dist
        //     setelah push ini) -> push ulang. Commit dist TETAP UTUH.
        //   - riwayat berbeda total (unggahan manual lama) -> PENIMPA
        //     seperti semula, memang itu tujuannya.
        let _ = git(&dir, &["fetch", "origin", "main"]);
        let remote_maju = git(&dir, &["rev-list", "--count", "HEAD..FETCH_HEAD"])
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().ok())
            .map(|n| n > 0);
        let sejalur = git(&dir, &["merge-base", "HEAD", "FETCH_HEAD"])
            .map(|o| o.status.success())
            .unwrap_or(false);

        if remote_maju == Some(true) && sejalur {
            println!("[*] Repo GitHub lebih maju - kemungkinan commit \"dist: paket");
            println!("    pembaruan\" buatan Actions. Commit itu DIPERTAHANKAN: isi lokal");
            println!("    digabungkan di atasnya (bila bentrok, file lokal yang menang;");
            println!("    Actions membangun ulang paket dist setelah push ini berhasil).");
            let merge = git(&dir, &["merge", "--no-edit", "-X", "ours", "FETCH_HEAD"]);
            if merge.map(|o| o.status.success()).unwrap_or(false) {
                let push2 = git_tampil(&dir, &["push", "-u", "origin", "main"]);
                push_ok = push2.map(|s| s.success()).unwrap_or(false);
                if push_ok {
                    log.tulis("push ok setelah merge origin/main (dist Actions utuh)");
                    println!("[v] Push berhasil - paket pembaruan otomatis tetap utuh.");
                } else {
                    // Actions bisa menambah commit BARU di antara fetch dan
                    // push ulang - ambil lagi lalu coba sekali lagi.
                    println!("[*] Push ulang ditolak - repo berubah lagi. Diulang sekali ...");
                    let _ = git(&dir, &["fetch", "origin", "main"]);
                    if git(&dir, &["merge", "--no-edit", "-X", "ours", "FETCH_HEAD"])
                        .map(|o| o.status.success())
                        .unwrap_or(false)
                    {
                        let push3 = git_tampil(&dir, &["push", "-u", "origin", "main"]);
                        push_ok = push3.map(|s| s.success()).unwrap_or(false);
                    } else {
                        let _ = git(&dir, &["merge", "--abort"]);
                    }
                    if push_ok {
                        log.tulis("push ok setelah merge ulang");
                        println!("[v] Push berhasil (percobaan kedua).");
                    }
                }
            } else {
                let _ = git(&dir, &["merge", "--abort"]);
            }
            if !push_ok {
                log.tulis("push gagal walau merge (PENIMPA tidak dijalankan)");
                println!();
                println!("[X] Penggabungan/push ulang gagal. PENIMPA sengaja TIDAK");
                println!("    dijalankan supaya paket pembaruan otomatis (Actions) tidak");
                println!("    hilang. Tunggu 1-2 menit - Actions mungkin sedang membangun -");
                println!("    lalu jalankan file ini sekali lagi.");
                pause();
                std::process::exit(1);
            }
        } else {
            println!("[!] Riwayat repo GitHub berbeda (biasanya repo berisi unggahan");
            println!("    manual sebelumnya). Diulang dengan mode PENIMPA:");
            println!("    isi repo dibuat sama dengan isi folder ini.");
            match git_tampil(&dir, &["push", "-u", "origin", "main", "--force"]) {
                Ok(s) if s.success() => log.tulis("push force ok"),
                _ => {
                    log.tulis("push gagal");
                    println!();
                    println!("[X] Push masih gagal. Periksa:");
                    println!("    1. URL repo benar, dan saat login Google Anda masuk dengan akun");
                    println!("       PEMILIK repo yang dituju");
                    println!("    2. Salah akun? Hapus login tersimpan lewat Command Prompt:");
                    println!("          git credential-manager erase github.com");
                    println!("       lalu jalankan file ini lagi");
                    println!("    3. Git meminta username-password di jendela hitam, bukan browser?");
                    println!("       Berarti Git dipasang tanpa Credential Manager - unduhnya:");
                    println!("       https://github.com/git-ecosystem/git-credential-manager");
                    println!("    4. Alternatif: unggah manual lewat \"Add file\" - \"Upload files\".");
                    println!("    5. Catatan langkah ada di push-log.txt di sebelah file ini.");
                    pause();
                    std::process::exit(1);
                }
            }
        }
    }

    println!();
    println!("==================================================");
    println!("  SELESAI");
    println!("  Kode sudah ada di GitHub. Selanjutnya:");
    println!("  - Tab Actions di repo otomatis membangun Bli.exe beberapa");
    println!("    menit lalu menaruh dist/VERSION.txt dan dist/Bli-update.zip");
    println!("    ke dalam repo.");
    println!("  - Buka aplikasi Bli, klik tombol NPB NYELL, isi alamat repo");
    println!("    pada bagian Pembaruan otomatis dari repo GitHub, lalu klik");
    println!("    CEK PEMBARUAN GITHUB - repo PUBLIC berarti TANPA LOGIN.");
    println!("  - Setiap kode baru di-push, cukup klik CEK PEMBARUAN GITHUB.");
    println!("==================================================");
    println!();
    log.tulis(&format!("selesai {}", sekarang()));
    pause();
}
