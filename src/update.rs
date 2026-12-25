// Sistem versi, pembaruan (update) MENYELURUH, cadangan (backup), dan
// pengembalian (rollback) — implementasi endpoint "versions", "update/apply",
// "rollback".
//
// Pembaruan menyeluruh ("dari index.html sampai file fs"):
//   - file .html  -> paket satu file: mengganti index.html saja.
//   - file .zip   -> paket lengkap: SEMUA file di dalamnya dipasang ke folder
//                    aplikasi (index.html + aset js/css/gambar + file data
//                    pendukung apa pun), termasuk PENGGANTIAN Bli.exe (host
//                    / "fs") bila paket memuat file dengan nama yang sama
//                    dengan exe yang sedang berjalan.
//
// Tata letak (di sebelah Bli.exe):
//   index.html                  versi aktif (hasil pembaruan; bila tidak ada
//                              -> pakai versi tertanam di dalam exe)
//   installed-files.json        daftar file yang dipasang pembaruan terakhir
//   update\                     tempat meletakkan file pembaruan (.html / .zip)
//   update\ditolak\             file pembaruan yang ditolak
//   backup\app-<stamp>-<versi>\  cadangan menyeluruh tiap versi
//                                (index.html + semua file terpasang + meta.json)
//   backup\update-terpasang-<stamp>\  salinan paket pembaruan yang dipasang
//
// Nama cadangan memuat stempel waktu di posisi tetap sehingga urutan nama =
// urutan waktu (dipakai pembatas "3 terbaru" milik halaman web).

use crate::deteksi::ringkas_ureq;
use crate::state::AppState;
use crate::timefmt;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Ukuran maksimum paket pembaruan yang dibaca ke memori (128 MB).
const MAX_UPDATE: u64 = 128 * 1024 * 1024;
/// Jumlah cadangan versi (app-…) yang disimpan (v1.75: 10 -> 3 supaya
/// penyimpanan tidak membengkak; fitur rollback tetap utuh — hanya riwayat
/// cadangan yang lebih pendek).
const KEEP_APP: usize = 3;
/// Jumlah salinan paket pembaruan terpasang (update-terpasang-…) yang disimpan.
const KEEP_PKG: usize = 3;
/// Jumlah file di update\ditolak\ yang disimpan (file ditolak lama dibersihkan).
const KEEP_DITOLAK: usize = 5;

/// Baca versi dari <meta name="npb-version" content="...">.
/// Pencarian tidak peka huruf besar/kecil dan menerima tanda kutip ' atau ".
/// v1.75: bekerja langsung pada byte tanpa menyalin/merendahkan seluruh
/// isi html (dulu 2 salinan penuh per panggilan — halaman 733 KB dipanggil
/// berulang kali tiap permintaan versi/halaman).
pub fn parse_version(html: &[u8]) -> Option<String> {
    /// cari `needle` mulai posisi `from`, tidak peka huruf besar/kecil ASCII
    fn find_ci(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        if needle.is_empty() || from >= hay.len() || hay.len() - from < needle.len() {
            return None;
        }
        let hay = &hay[from..];
        let n = needle.len();
        // v1.76: saring cepat lewat byte pertama sebelum membandingkan
        // jendela penuh — hemat ~12x perbandingan byte per posisi pada
        // halaman sebesar 733 KB.
        let first = needle[0];
        (0..=hay.len() - n)
            .find(|&i| {
                hay[i].eq_ignore_ascii_case(&first)
                    && hay[i..i + n].eq_ignore_ascii_case(needle)
            })
            .map(|i| i + from)
    }
    let hay = html;
    let mut from = 0usize;
    while let Some(base) = find_ci(hay, b"npb-version", from) {
        let win_end = (base + 300).min(hay.len());
        if let Some(crel) = find_ci(&hay[base..win_end], b"content", 0) {
            let mut i = base + crel + "content".len();
            while i < hay.len() && matches!(hay[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            if i < hay.len() && hay[i] == b'=' {
                i += 1;
                while i < hay.len() && matches!(hay[i], b' ' | b'\t' | b'\n' | b'\r') {
                    i += 1;
                }
                if i < hay.len() && (hay[i] == b'"' || hay[i] == b'\'') {
                    let quote = hay[i];
                    let start = i + 1;
                    let mut j = start;
                    while j < hay.len() && hay[j] != quote {
                        j += 1;
                    }
                    if j < hay.len() && j > start {
                        let val = String::from_utf8_lossy(&html[start..j]).trim().to_string();
                        if !val.is_empty()
                            && val.len() <= 40
                            && !val.contains('<')
                            && !val.contains('>')
                            && !val.contains('"')
                            && !val.contains('\'')
                        {
                            return Some(val);
                        }
                    }
                }
            }
        }
        from = base + "npb-version".len();
    }
    None
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BackupMeta {
    pub version: String,
    pub time: String,
    /// true = kondisi tercadangkan adalah versi bawaan exe (tanpa index.html
    /// custom) — dipakai rollback untuk membersihkan semua file terpasang.
    #[serde(default)]
    pub builtin_html: bool,
}

#[derive(Serialize)]
pub struct BackupInfo {
    pub version: String,
    pub time: String,
    pub name: String,
}

#[derive(Serialize)]
#[allow(non_snake_case)] // "updateDir" = nama field JSON yang dibaca halaman web
pub struct VersionsInfo {
    pub current: String,
    pub builtin: String,
    pub custom: bool,
    pub updateDir: String,
    pub backups: Vec<BackupInfo>,
}

pub fn versions_info(state: &AppState) -> VersionsInfo {
    // v1.76: versi aktif & bawaan datang dari cache — file kustom tidak
    // dibaca penuh dan html bawaan tidak didekompresi sama sekali
    // (v1.75 masih membaca file kustom sekali + mendekompresi html bawaan
    // DUA kali pada setiap permintaan).
    let custom = state.read_custom().filter(|c| c.version.is_some());
    let current = custom
        .as_ref()
        .and_then(|c| c.version.clone())
        .unwrap_or_else(crate::state::builtin_version);
    let builtin = crate::state::builtin_version();

    let mut backups = Vec::new();
    if let Ok(rd) = std::fs::read_dir(state.backup_dir()) {
        let mut names: Vec<String> = rd
            .filter_map(|e| e.ok())
            // v1.76: tipe entri dari daftar direktor — hemat satu syscall
            // `stat` per item (dulu: e.path().is_dir())
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
            .filter(|n| n.starts_with("app-"))
            .collect();
        names.sort();
        names.reverse(); // terbaru dulu
        for n in names {
            let dir = state.backup_dir().join(&n);
            let version = std::fs::read(dir.join("index.html"))
                .ok()
                .and_then(|b| parse_version(&b))
                .or_else(|| read_meta(&dir).map(|m| m.version))
                .unwrap_or_default();
            let time = read_meta(&dir).map(|m| m.time).unwrap_or_default();
            backups.push(BackupInfo { version, time, name: n });
        }
    }
    VersionsInfo {
        current,
        builtin,
        custom: custom.is_some(),
        updateDir: state.update_dir().to_string_lossy().to_string(),
        backups,
    }
}

fn read_meta(dir: &Path) -> Option<BackupMeta> {
    std::fs::read(dir.join("meta.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn sanitize_version_for_name(v: &str) -> String {
    let s: String = v
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "x".to_string()
    } else {
        s
    }
}

fn backup_name(version: &str) -> String {
    format!(
        "app-{}-{}",
        timefmt::stamp(timefmt::now_ms()),
        sanitize_version_for_name(version)
    )
}

// ================= manifest file terpasang =================

/// Baca daftar file yang dipasang pembaruan terakhir (fallback: hanya index).
pub fn read_installed_files(state: &AppState) -> Vec<String> {
    std::fs::read(state.installed_files_path())
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
        .unwrap_or_else(|| {
            // format lama / belum ada manifest: anggap hanya index.html
            vec!["index.html".to_string()]
        })
}

fn write_installed_files(state: &AppState, files: &[String]) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(files).unwrap_or_default();
    std::fs::write(state.installed_files_path(), json)
}

// ================= cadangan menyeluruh =================

/// Salin satu file sumber ke tujuan (buat folder tujuan bila perlu).
fn copy_into(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(src, dst).map(|_| ())
}

/// Simpan kondisi terpasang SEKARANG sebagai cadangan menyeluruh:
/// index.html custom + semua file dalam manifest (termasuk exe bila pernah
/// diganti pembaruan) + manifest + meta.json.
fn backup_current(state: &AppState) -> std::io::Result<PathBuf> {
    // v1.75: satu kali baca (dulu active_html + is_custom_active = dua baca).
    let custom_bytes = state.read_custom_html();
    let custom = custom_bytes.is_some();
    let ver = match &custom_bytes {
        Some(b) => parse_version(b),
        None => parse_version(&crate::state::builtin_html()),
    }
    .unwrap_or_else(|| "x".into());
    let dir = state.backup_dir().join(backup_name(&ver));
    std::fs::create_dir_all(&dir)?;

    let manifest = read_installed_files(state);
    if custom {
        std::fs::write(dir.join("index.html"), custom_bytes.unwrap())?;
    }
    let exe_name = state.exe_name();
    for rel in &manifest {
        if rel == "index.html" {
            continue;
        }
        // "Bli.exe" (atau nama exe saat ini) disalin dari jalur exe asli
        let src = if rel.eq_ignore_ascii_case(&exe_name) {
            state.exe_path.clone()
        } else {
            state.app_dir.join(rel)
        };
        if src.is_file() {
            let _ = copy_into(&src, &dir.join(rel));
        }
    }
    // simpan juga manifest agar rollback bisa memulihkan daftar file utuh
    let manifest_json = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
    let _ = std::fs::write(dir.join("installed-files.json"), manifest_json);

    let meta = BackupMeta {
        version: ver,
        time: timefmt::display(timefmt::now_ms()),
        builtin_html: !custom,
    };
    let meta_bytes = serde_json::to_vec_pretty(&meta).unwrap_or_default();
    std::fs::write(dir.join("meta.json"), meta_bytes)?;
    Ok(dir)
}

/// Hapus cadangan terlama hingga tersisa `KEEP` terbaru per jenis.
/// (Halaman web juga melakukan hal yang sama lewat fs/remove — di sini
/// dijalankan lagi oleh host agar tetap rapi.)
pub fn prune_backups(state: &AppState) {
    if let Ok(rd) = std::fs::read_dir(state.backup_dir()) {
        let mut apps: Vec<String> = Vec::new();
        let mut pkgs: Vec<String> = Vec::new();
        for e in rd.filter_map(|e| e.ok()) {
            let name = e.file_name().to_string_lossy().to_string();
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            if name.starts_with("app-") {
                apps.push(name);
            } else if name.starts_with("update-terpasang-") {
                pkgs.push(name);
            }
        }
        apps.sort();
        apps.reverse();
        pkgs.sort();
        pkgs.reverse();
        for n in apps.into_iter().skip(KEEP_APP) {
            let _ = std::fs::remove_dir_all(state.backup_dir().join(n));
        }
        for n in pkgs.into_iter().skip(KEEP_PKG) {
            let _ = std::fs::remove_dir_all(state.backup_dir().join(n));
        }
    }
}

/// Bersihkan file pembaruan yang lama ditolak (update\ditolak\) — hanya
/// KEEP_DITOLAK terbaru yang disimpan agar folder tidak menumpuk sampah
/// seiring waktu (v1.75).
fn prune_ditolak(state: &AppState) {
    let dir = state.update_dir().join("ditolak");
    let mut items: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let t = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            items.push((t, p));
        }
    }
    if items.len() > KEEP_DITOLAK {
        items.sort_by(|a, b| b.0.cmp(&a.0)); // terbaru dulu
        for (_, p) in items.into_iter().skip(KEEP_DITOLAK) {
            let _ = std::fs::remove_file(p);
        }
    }
}

// ================= paket pembaruan =================

#[derive(Serialize)]
pub struct UpdateResult {
    pub status: String, // "installed" | "rejected" | "none"
    #[serde(rename = "oldVersion")]
    pub old_version: String,
    #[serde(rename = "newVersion")]
    pub new_version: String,
    pub rejected: Vec<String>,
    pub error: String,
    /// true bila paket ini juga mengganti Bli.exe (host/fs) — berlaku
    /// setelah aplikasi dimulai ulang.
    #[serde(rename = "exeUpdated")]
    pub exe_updated: bool,
}

/// Satu file di dalam paket pembaruan.
#[derive(Debug)]
struct PkgFile {
    rel: String,
    data: Vec<u8>,
}

/// Paket pembaruan hasil pembacaan file .html / .zip.
#[derive(Debug)]
struct Package {
    version: String,
    /// SEMUA file web yang akan dipasang (index.html wajib ada + aset lain).
    files: Vec<PkgFile>,
    /// Byte pengganti host exe (nama sama dengan exe berjalan), bila ada.
    exe: Option<Vec<u8>>,
}

/// Nama file sampah yang dilewati saat membaca ZIP.
fn junk_entry(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    let lower = base.to_ascii_lowercase();
    lower == ".ds_store"
        || lower == "thumbs.db"
        || lower == "desktop.ini"
        || lower.starts_with("._")
        || lower.ends_with(".tmp")
        || lower.ends_with(".baru")
        || lower.ends_with(".npbtmp")
}

/// Jalur terlarang di dalam paket (folder sistem aplikasi & berkas host).
fn protected_entry(rel: &str) -> bool {
    let first = rel.split('/').find(|s| !s.is_empty()).unwrap_or("");
    let lower = first.to_ascii_lowercase();
    lower == "update"
        || lower == "backup"
        || lower == "error-log.txt"
        || lower == "installed-files.json"
        || lower == "config.json"
        || lower == "test-config.json"
        || lower.starts_with(".webview")
        || lower == ".git"
}

/// Baca & validasi paket pembaruan (.html = satu file; .zip = menyeluruh).
fn load_package(path: &Path, fname: &str, exe_name: &str) -> Result<Package, String> {
    let read_capped = |r: &mut dyn Read| -> Result<Vec<u8>, String> {
        let mut buf = Vec::new();
        r.take(MAX_UPDATE + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("gagal membaca ({})", e))?;
        if buf.len() as u64 > MAX_UPDATE {
            return Err("file terlalu besar (maksimum 128 MB)".into());
        }
        Ok(buf)
    };

    if !fname.to_lowercase().ends_with(".zip") {
        // paket satu file HTML
        let mut f = std::fs::File::open(path).map_err(|e| format!("tidak bisa dibuka ({})", e))?;
        let data = read_capped(&mut f)?;
        let version = parse_version(&data)
            .ok_or_else(|| "bukan file aplikasi NPB (npb-version tidak ditemukan)".to_string())?;
        return Ok(Package { version, files: vec![PkgFile { rel: "index.html".into(), data }], exe: None });
    }

    // paket ZIP menyeluruh
    let f = std::fs::File::open(path).map_err(|e| format!("tidak bisa dibuka ({})", e))?;
    let mut za = zip::ZipArchive::new(f).map_err(|e| format!("ZIP tidak valid ({})", e))?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total: u64 = 0;
    for i in 0..za.len() {
        let mut ze = za.by_index(i).map_err(|e| format!("ZIP tidak valid ({})", e))?;
        if ze.is_dir() {
            continue;
        }
        let raw = ze.name().to_string();
        let seg_junk = raw
            .replace('\\', "/")
            .split('/')
            .any(|s| s.eq_ignore_ascii_case("__MACOSX"));
        if seg_junk || junk_entry(&raw) {
            continue;
        }
        total += ze.size();
        if total > MAX_UPDATE {
            return Err("paket terlalu besar (maksimum 128 MB)".into());
        }
        let data = read_capped(&mut ze)?;
        entries.push((raw, data));
    }

    // normalisasi + validasi jalur tiap entri
    let mut cleaned: Vec<(String, Vec<u8>)> = Vec::new();
    for (raw, data) in entries {
        let n = raw.replace('\\', "/");
        let n = n.trim_start_matches("./").trim_matches('/').to_string();
        if n.is_empty() {
            continue;
        }
        if n.contains("..") || n.contains(':') || n.starts_with('/') {
            return Err(format!("berisi jalur tidak sah: {}", raw));
        }
        if protected_entry(&n) {
            return Err(format!(
                "berisi jalur terlarang (folder sistem aplikasi): {}",
                raw
            ));
        }
        cleaned.push((n, data));
    }
    if cleaned.is_empty() {
        return Err("ZIP tidak berisi file apa pun".into());
    }

    // tentukan folder dasar paket: akar, satu folder induk, atau induk dari
    // index.html yang paling dangkal.
    let has_root_index = cleaned
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case("index.html"));
    let base: Option<String> = if has_root_index {
        None
    } else {
        let firsts: Vec<String> = cleaned
            .iter()
            .map(|(n, _)| n.split('/').next().unwrap_or("").to_string())
            .collect();
        let single = firsts.iter().all(|f| f == &firsts[0]);
        let with_index = cleaned.iter().any(|(n, _)| {
            n.to_ascii_lowercase()
                .starts_with(&format!("{}/index.html", firsts[0]).to_ascii_lowercase())
        });
        if single && with_index {
            Some(firsts[0].clone())
        } else {
            // cari index.html terdangkal sebagai acuan dasar
            let mut idx: Option<&String> = None;
            for (n, _) in &cleaned {
                if n.rsplit('/').next().unwrap_or("").eq_ignore_ascii_case("index.html") {
                    let depth = n.matches('/').count();
                    let better = match idx {
                        None => true,
                        Some(cur) => depth < cur.matches('/').count(),
                    };
                    if better {
                        idx = Some(n);
                    }
                }
            }
            idx.map(|n| n.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default())
        }
    };

    // buang prefiks folder dasar
    let mut files: Vec<PkgFile> = Vec::new();
    if let Some(b) = &base {
        if !b.is_empty() {
            let pref = format!("{}/", b);
            for (n, data) in cleaned {
                let rel = n
                    .to_ascii_lowercase()
                    .starts_with(&pref.to_ascii_lowercase())
                    .then(|| n[pref.len()..].to_string())
                    .unwrap_or(n);
                if !rel.is_empty() {
                    files.push(PkgFile { rel, data });
                }
            }
        } else {
            files = cleaned.into_iter().map(|(rel, data)| PkgFile { rel, data }).collect();
        }
    } else {
        files = cleaned.into_iter().map(|(rel, data)| PkgFile { rel, data }).collect();
    }
    if files.is_empty() {
        return Err("ZIP tidak berisi file aplikasi".into());
    }

    // index.html wajib ada di dasar paket
    let idx = files
        .iter()
        .find(|f| f.rel.eq_ignore_ascii_case("index.html"))
        .ok_or_else(|| "ZIP tidak berisi index.html aplikasi".to_string())?;
    let version = parse_version(&idx.data)
        .ok_or_else(|| "index.html di dalam ZIP tidak memuat npb-version".to_string())?;

    // deteksi pengganti host exe: nama file sama dengan exe yang berjalan
    let mut exe: Option<Vec<u8>> = None;
    let mut files_out: Vec<PkgFile> = Vec::new();
    for f in files {
        let base_name = f.rel.rsplit('/').next().unwrap_or("");
        if base_name.eq_ignore_ascii_case(exe_name) && !f.rel.eq_ignore_ascii_case("index.html") {
            let d = &f.data;
            if d.len() < 64 || d[0] != b'M' || d[1] != b'Z' {
                return Err(format!(
                    "berisi '{}' yang bukan program Windows (MZ) yang sah",
                    f.rel
                ));
            }
            exe = Some(f.data);
        } else {
            files_out.push(f);
        }
    }

    Ok(Package { version, files: files_out, exe })
}

/// Tulis file secara atomik (tmp + rename) dan buat folder tujuannya.
fn write_file_atomic(target: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = target.with_extension("npbtmp");
    std::fs::write(&tmp, data)?;
    match std::fs::rename(&tmp, target) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            // Windows: tujuan read-only / terkunci — coba hapus lalu ulang
            if target.exists() {
                let _ = std::fs::remove_file(target);
                if std::fs::rename(&tmp, target).is_ok() {
                    return Ok(());
                }
            }
            Err(e)
        }
    }
}

/// Ganti host exe yang sedang berjalan (exe berjalan boleh di-rename di
/// Windows). Exe lama dipindah ke folder cadangan; bila gagal dipulihkan.
fn replace_exe(state: &AppState, new_bytes: &[u8], backup_dir: &Path) -> Result<(), String> {
    let exe_path = state.exe_path.clone();
    let exe_name = state.exe_name();
    let tmp = exe_path.with_extension("baru");
    write_file_atomic(&tmp, new_bytes).map_err(|e| format!("gagal menulis {} baru: {}", exe_name, e))?;
    if std::env::consts::OS == "windows" || exe_path.exists() {
        // pindahkan exe lama ke cadangan (di Linux uji: rename exe berjalan juga sah)
        if let Err(e) = std::fs::rename(&exe_path, backup_dir.join(&exe_name)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("gagal mencadangkan {} lama: {}", exe_name, e));
        }
    }
    if let Err(e) = std::fs::rename(&tmp, &exe_path) {
        // pulihkan exe lama secepatnya
        let _ = std::fs::rename(backup_dir.join(&exe_name), &exe_path);
        return Err(format!("gagal memasang {} baru: {}", exe_name, e));
    }
    Ok(())
}

/// Pulihkan kondisi terpasang dari folder cadangan (transaksi gagal).
fn restore_from_backup(state: &AppState, backup_dir: &Path) {
    let builtin = read_meta(backup_dir).map(|m| m.builtin_html).unwrap_or(false);
    for (rel, src) in collect_backup_files(backup_dir) {
        if rel.eq_ignore_ascii_case(&state.exe_name()) {
            continue; // exe ditangani replace_exe sendiri
        }
        if let Ok(bytes) = std::fs::read(src) {
            let _ = write_file_atomic(&state.app_dir.join(&rel), &bytes);
        }
    }
    if builtin {
        let _ = std::fs::remove_file(state.custom_html_path());
        let _ = std::fs::remove_file(state.installed_files_path());
    }
}

/// Pasang pembaruan dari folder update: file .html / .zip terbaru menang.
pub fn apply_update(state: &AppState) -> UpdateResult {
    let _guard = state.update_lock.lock().unwrap();

    // v1.76: hanya butuh angka versi aktif — html aktif tidak dibaca/dikopi
    let current_ver = state.active_version();
    let mut result = UpdateResult {
        status: "none".into(),
        old_version: current_ver.clone(),
        new_version: String::new(),
        rejected: Vec::new(),
        error: String::new(),
        exe_updated: false,
    };

    let udir = state.update_dir();
    let _ = std::fs::create_dir_all(&udir);
    let mut candidates: Vec<(PathBuf, u64)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&udir) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let lname = name.to_lowercase();
            if !(lname.ends_with(".html") || lname.ends_with(".htm") || lname.ends_with(".zip")) {
                continue;
            }
            let mtime = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            candidates.push((p, mtime));
        }
    }
    if candidates.is_empty() {
        return result;
    }
    candidates.sort_by(|a, b| b.1.cmp(&a.1)); // terbaru dulu

    let ditolak = udir.join("ditolak");
    let _ = std::fs::create_dir_all(&ditolak);
    let exe_name = state.exe_name();

    for (path, _) in candidates {
        let fname = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".into());

        let pkg = match load_package(&path, &fname, &exe_name) {
            Ok(p) => p,
            Err(e) => {
                result.rejected.push(format!("{}: {}", fname, e));
                move_to_ditolak(&path, &ditolak);
                prune_ditolak(state);
                continue;
            }
        };
        if pkg.version == current_ver {
            result.rejected.push(format!(
                "{}: versi sama dengan yang sedang aktif ({})",
                fname, pkg.version
            ));
            move_to_ditolak(&path, &ditolak);
            prune_ditolak(state);
            continue;
        }

        // pasang secara MENYELURUH (transaksional: gagal -> pulihkan cadangan)
        let install = (|| -> Result<bool, String> {
            let backup_dir = backup_current(state)
                .map_err(|e| format!("gagal mencadangkan versi lama: {}", e))?;
            let fail = |msg: String| -> String {
                restore_from_backup(state, &backup_dir);
                msg
            };
            let pkg_dir = state
                .backup_dir()
                .join(format!("update-terpasang-{}", timefmt::stamp(timefmt::now_ms())));
            if let Err(e) = std::fs::create_dir_all(&pkg_dir) {
                return Err(fail(format!("gagal membuat folder cadangan: {}", e)));
            }
            if let Err(e) = std::fs::copy(&path, pkg_dir.join(&fname)) {
                return Err(fail(format!("gagal menyalin paket pembaruan: {}", e)));
            }

            // tulis semua file web (index.html + aset + file pendukung)
            for f in &pkg.files {
                let target = state.app_dir.join(&f.rel);
                if let Err(e) = write_file_atomic(&target, &f.data) {
                    return Err(fail(format!("gagal menulis '{}': {}", f.rel, e)));
                }
            }

            // catat manifest file terpasang (termasuk exe bila diganti)
            let mut manifest: Vec<String> = pkg.files.iter().map(|f| f.rel.clone()).collect();
            let mut exe_updated = false;
            if let Some(exe_bytes) = &pkg.exe {
                manifest.push(exe_name.clone());
                if let Err(e) = write_installed_files(state, &manifest) {
                    return Err(fail(format!("gagal menulis manifest terpasang: {}", e)));
                }
                // host exe diganti PALING AKHIR (operasi paling khusus)
                if let Err(e) = replace_exe(state, exe_bytes, &backup_dir) {
                    return Err(fail(e));
                }
                exe_updated = true;
            } else if let Err(e) = write_installed_files(state, &manifest) {
                return Err(fail(format!("gagal menulis manifest terpasang: {}", e)));
            }
            Ok(exe_updated)
        })();

        match install {
            Ok(exe_updated) => {
                let _ = std::fs::remove_file(&path);
                prune_backups(state);
                prune_ditolak(state);
                result.status = "installed".into();
                result.new_version = pkg.version.clone();
                result.exe_updated = exe_updated;
                state.log_line(
                    "info",
                    &format!(
                        "Pembaruan menyeluruh terpasang: {} -> {}{}",
                        result.old_version,
                        result.new_version,
                        if exe_updated { " (host exe ikut diganti)" } else { "" }
                    ),
                );
                return result;
            }
            Err(e) => {
                result.rejected.push(format!("{}: gagal dipasang ({})", fname, e));
                move_to_ditolak(&path, &ditolak);
                prune_ditolak(state);
                continue;
            }
        }
    }

    result.status = "rejected".into();
    result
}

fn move_to_ditolak(path: &Path, ditolak: &Path) {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut target = ditolak.join(&name);
    if target.exists() {
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let ext = Path::new(&name).extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
        target = ditolak.join(format!("{}-{}{}", stem, timefmt::stamp(timefmt::now_ms()), ext));
    }
    if std::fs::rename(path, &target).is_err() {
        if std::fs::copy(path, &target).is_ok() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Kumpulkan semua file di dalam folder cadangan (rekursif; lewati meta.json).
fn collect_backup_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(rel) = p.strip_prefix(dir) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    if rel != "meta.json" {
                        out.push((rel, p));
                    }
                }
            }
        }
    }
    out
}

/// Hapus semua file terpasang (kecuali exe) — dipakai saat kembali ke versi
/// bawaan exe.
fn remove_installed_files(state: &AppState) {
    let exe_name = state.exe_name();
    for rel in read_installed_files(state) {
        if rel.eq_ignore_ascii_case(&exe_name) {
            continue; // exe tidak pernah dihapus; dipulihkan lewat rollback cadangan
        }
        let _ = std::fs::remove_file(state.app_dir.join(&rel));
    }
    let _ = std::fs::remove_file(state.installed_files_path());
}

/// Kembalikan versi dari cadangan (nama folder "app-...") atau kembali ke
/// versi bawaan exe ("__bawaan__"). Versi aktif sekarang dicadangkan dulu.
/// Pemulihan MENYELURUH: semua file di cadangan dipasang kembali, termasuk
/// host exe bila cadangan memuatnya.
pub fn rollback(state: &AppState, name: &str) -> Result<(), crate::paths::ApiError> {
    use crate::paths::{sanitize_name, ApiError};

    let _guard = state.update_lock.lock().unwrap();

    if name == "__bawaan__" {
        if state.is_custom_active() {
            let _ = backup_current(state);
        }
        let _ = std::fs::remove_file(state.custom_html_path());
        remove_installed_files(state);
        state.log_line("info", "Kembali ke versi bawaan exe (semua file pembaruan dibersihkan)");
        return Ok(());
    }

    sanitize_name(name)?;
    if !name.starts_with("app-") {
        return Err(ApiError::bad_request("Nama cadangan tidak valid"));
    }
    let bdir = state.backup_dir().join(name);
    if !bdir.is_dir() {
        return Err(ApiError::not_found(format!("Cadangan '{}' tidak ditemukan", name)));
    }
    let meta = read_meta(&bdir);
    let files = collect_backup_files(&bdir);
    let has_index = files.iter().any(|(r, _)| r.eq_ignore_ascii_case("index.html"));
    if !has_index && meta.as_ref().map(|m| !m.builtin_html).unwrap_or(true) {
        // cadangan tanpa index.html dan tanpa penanda bawaan -> ragu-ragu
        return Err(ApiError::not_found(format!(
            "Cadangan '{}' tidak berisi index.html",
            name
        )));
    }

    // cadangkan dulu kondisi sekarang ("versi sekarang dicadangkan dulu")
    let snapshot = backup_current(state).map_err(|e| ApiError::internal(format!("gagal mencadangkan: {}", e)))?;

    // daftar file terpasang SEKARANG (sebelum dipulihkan) — untuk pembersihan
    let current_manifest = read_installed_files(state);
    let backup_rels: Vec<String> = files.iter().map(|(r, _)| r.to_ascii_lowercase()).collect();

    let exe_name = state.exe_name();
    let mut restored = 0usize;
    for (rel, src) in &files {
        let base = rel.rsplit('/').next().unwrap_or("");
        if base.eq_ignore_ascii_case(&exe_name) {
            // pulihkan host exe lewat tarian rename yang aman
            let bytes = std::fs::read(src)
                .map_err(|e| ApiError::internal(format!("gagal membaca {}: {}", rel, e)))?;
            replace_exe(state, &bytes, &snapshot)
                .map_err(|e| ApiError::internal(format!("gagal memulihkan {}: {}", rel, e)))?;
            restored += 1;
            continue;
        }
        let target = state.app_dir.join(rel);
        let bytes = std::fs::read(src)
            .map_err(|e| ApiError::internal(format!("gagal membaca {}: {}", rel, e)))?;
        write_file_atomic(&target, &bytes)
            .map_err(|e| ApiError::internal(format!("gagal memulihkan {}: {}", rel, e)))?;
        restored += 1;
    }

    // bila cadangan mewakili kondisi bawaan exe: bersihkan file terpasang
    let builtin_state = meta.as_ref().map(|m| m.builtin_html).unwrap_or(false) || !has_index;
    if builtin_state {
        let _ = std::fs::remove_file(state.custom_html_path());
        remove_installed_files(state);
    } else {
        // pulihkan manifest dari cadangan bila ada
        let manifest_src = bdir.join("installed-files.json");
        if manifest_src.is_file() {
            let _ = std::fs::copy(&manifest_src, state.installed_files_path());
        } else {
            // cadangan format lama: hanya index.html
            let _ = write_installed_files(state, &["index.html".to_string()]);
        }
        // hapus sisa file pembaruan yang LEBIH BARU (tidak ada di cadangan ini)
        for rel in &current_manifest {
            if rel.eq_ignore_ascii_case(&exe_name) || rel == "index.html" {
                continue;
            }
            if !backup_rels.contains(&rel.to_ascii_lowercase()) {
                let _ = std::fs::remove_file(state.app_dir.join(rel));
            }
        }
    }

    state.log_line(
        "info",
        &format!("Rollback menyeluruh ke '{}': {} file dipulihkan", name, restored),
    );
    Ok(())
}

// ===================== v1.96: UNDUH PAKET DARI GITHUB (SISI HOST) =====================
//
// BUG v1.95 (laporan pemilik): jendela versi menampilkan "TERSEDIA
// pembaruan 1.95" tetapi saat dipasang muncul "Pembaruan DITOLAK:
// Bli-update.zip: versi sama dengan yang sedang aktif (v1.94)".
// PENYEBAB: frontend mengunduh sendiri dist/Bli-update.zip lewat
// raw.githubusercontent.com/REPO/HEAD/... — VERSION.txt dan isi zip
// bisa TIDAK sinkron karena (a) komit sumber menaikkan VERSION.txt
// lebih dulu sementara komit dist (zip baru dari CI) datang beberapa
// menit kemudian, atau (b) tepi CDN masih menyimpan salinan zip lama.
// Zip basi lalu ditulis mentah-mentah ke update\ dan ditolak host.
//
// PENYELESAIAN: unduhan pindah ke SISI HOST (ureq) dengan DUA jalur:
//   UTAMA (SHA-pinned — dijamin segar & konsisten satu komit):
//     1. api.github.com/repos/{repo}                  -> cabang utama
//        (api.github.com menjawab "Cache-Control: private" — tanpa cache CDN)
//     2. api.github.com/repos/{repo}/commits/{cabang} -> SHA HEAD
//     3. raw.githubusercontent.com/{repo}/{SHA}/dist/VERSION.txt
//        (URL unik per SHA -> pasti segar, tidak mungkin kena cache lama)
//     4. raw.githubusercontent.com/{repo}/{SHA}/dist/Bli-update.zip
//        (dari commit YANG SAMA dengan VERSION.txt)
//     Versi di dalam zip WAJIB sama dengan VERSION.txt.
//   CADANGAN (raw/HEAD — tanpa api.github.com, bebas batas laju API):
//     dipakai bila jalur utama gagal (mis. HTTP 403 batas laju 60
//     permintaan/jam per IP — sering terjadi pada IP bersama/CGNAT);
//     versi zip cukup LEBIH BARU dari versi aktif.
//   Kedua jalur memvalidasi isi zip (load_package) SEBELUM menulis ke
//   update\Bli-update.zip — paket basi/tidak-naik tidak pernah sampai ke
//   update\ dan pesan galat menjelaskan apa yang terjadi (mis. "repo
//   belum konsisten — tunggu CI selesai").
//
// Catatan rilis v1.96: komit sumber TIDAK lagi menaikkan
// dist/VERSION.txt manual — CI menulis VERSION.txt + Bli-update.zip
// BERSAMA-SAMA dalam satu komit dist, sehingga jendela "VERSION.txt
// baru + zip lama" tidak terbentuk lagi.
//
// Override uji integrasi: BLI_GH_API_BASE / BLI_GH_RAW_BASE (server
// tiruan di 127.0.0.1 — hanya untuk pengujian, tidak berpengaruh
// pada pemakaian normal).

/// Alamat dasar API GitHub (bisa ditimpa untuk uji).
fn gh_api_base() -> String {
    std::env::var("BLI_GH_API_BASE").unwrap_or_else(|_| "https://api.github.com".to_string())
}
/// Alamat dasar berkas mentah GitHub (bisa ditimpa untuk uji).
fn gh_raw_base() -> String {
    std::env::var("BLI_GH_RAW_BASE")
        .unwrap_or_else(|_| "https://raw.githubusercontent.com".to_string())
}

/// Nama berkas paket di repo, diuji berurutan.
const GH_PAKET: [&str; 3] = [
    "dist/Bli-update.zip",
    "update/Bli-update.zip",
    "Bli-update.zip",
];
/// Nama berkas versi di repo, diuji berurutan.
const GH_VERSI: [&str; 2] = ["dist/VERSION.txt", "update/VERSION.txt"];

/// Hasil unduhan paket pembaruan yang berhasil divalidasi.
#[derive(Serialize)]
pub struct InfoUnduhan {
    pub version: String,
    pub size: u64,
    pub sha: String,
    pub via: String,
}

/// Satu segmen repo sah bila tidak kosong, bukan "." / "..", dan hanya
/// memuat [A-Za-z0-9_.-].
fn segmen_sah(x: &str) -> bool {
    !x.is_empty()
        && x != "."
        && x != ".."
        && x.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// Normalisasi alamat repo GitHub — port ghNorm di frontend: menerima
/// "https://github.com/USER/REPO", "git@github.com:USER/REPO",
/// "USER/REPO.git", atau "USER/REPO"; hasil selalu "user/repo" huruf
/// kecil. None bila bentuknya tidak dikenali.
pub fn normalize_repo(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    // git@github.com:USER/REPO -> github.com/USER/REPO
    let milik = if let Some(rest) = s.strip_prefix("git@github.com:") {
        format!("github.com/{}", rest)
    } else {
        s.to_string()
    };
    // buang akhiran ".git" lalu garis miring akhir (urutan sama dengan ghNorm)
    let milik = {
        let t = milik.as_str();
        let t = if t.to_ascii_lowercase().ends_with(".git") {
            &t[..t.len() - 4]
        } else {
            t
        };
        t.trim_end_matches('/').to_string()
    };
    // Dua bentuk masukan (cermin regex frontend):
    //  a) memuat "github.com/U/R..." -> ambil dua segmen pertama setelahnya
    //     (query/fragmen dibuang, segmen berikutnya diabaikan);
    //  b) bentuk telanjang -> SELURUH string harus tepat "USER/REPO".
    let (user, repo, bentuk_sah) = if let Some(i) = milik.find("github.com/") {
        let path = &milik[i + "github.com/".len()..];
        let path = path.split(['?', '#']).next().unwrap_or("");
        let mut it = path.split('/');
        (
            it.next().unwrap_or("").to_string(),
            it.next().unwrap_or("").to_string(),
            true,
        )
    } else {
        let mut it = milik.split('/');
        let u = it.next().unwrap_or("").to_string();
        let r = it.next().unwrap_or("").to_string();
        let pas = it.next().is_none();
        (u, r, pas)
    };
    if !bentuk_sah || !segmen_sah(&user) || !segmen_sah(&repo) {
        return None;
    }
    Some(format!(
        "{}/{}",
        user.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    ))
}

/// Baca versi dari isi VERSION.txt ("1.96" / "v1.96") — pola sama dengan
/// frontend: v? diikuti angka dan titik. None bila teksnya tidak sah.
fn versi_teks_sah(teks: &str) -> Option<String> {
    let t = teks.trim();
    let t = t
        .strip_prefix('v')
        .or_else(|| t.strip_prefix('V'))
        .unwrap_or(t);
    if t.is_empty() || t.starts_with('.') || t.ends_with('.') || t.len() > 40 {
        return None;
    }
    let sah = t
        .split('.')
        .all(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()));
    if sah {
        Some(t.to_string())
    } else {
        None
    }
}

/// Bandingkan dua versi numerik per segmen ("1.9" < "1.74") — port
/// ghVerCmp frontend. "v" di depan diabaikan.
pub fn bandingkan_versi(a: &str, b: &str) -> std::cmp::Ordering {
    let pola = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches(|c| c == 'v' || c == 'V')
            .split('.')
            .map(|x| x.parse().unwrap_or(0))
            .collect()
    };
    let (pa, pb) = (pola(a), pola(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

/// Ambil isi URL lewat ureq (User-Agent khusus, batas ukuran, ringkas
/// galatnya untuk pengguna). Mengikuti pengalihan otomatis.
fn http_get(url: &str, maks: u64) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "Bli-updater")
        .set("Accept", "*/*")
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| {
            format!(
                "gagal menghubungi server ({}): {}",
                url_host(url),
                ringkas_ureq(&e)
            )
        })?;
    let mut r = resp.into_reader();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = r
            .read(&mut chunk)
            .map_err(|e| format!("unduhan terputus: {}", e))?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() as u64 > maks {
            return Err("isi unduhan terlalu besar".into());
        }
    }
    Ok(buf)
}

/// Nama host URL untuk pesan galat (tanpa path, aman ditampilkan).
fn url_host(url: &str) -> &str {
    let s = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    s.split('/').next().unwrap_or(url)
}

#[derive(Deserialize)]
struct GhRepo {
    #[serde(default)]
    default_branch: String,
}
#[derive(Deserialize)]
struct GhCommit {
    #[serde(default)]
    sha: String,
}

/// Tanya api.github.com: cabang utama repo + SHA HEAD-nya. api.github.com
/// menjawab tanpa cache CDN sehingga SHA selalu segar — inilah kunci
/// menghindari zip basi.
fn repo_cabang_dan_sha(repo: &str) -> Result<(String, String), String> {
    let base = gh_api_base();
    let url = format!("{}/repos/{}", base, repo);
    let bytes = http_get(&url, 1024 * 1024).map_err(|e| {
        if e.contains("HTTP 403") {
            // 403 dari api.github.com = batas laju 60 permintaan/jam per IP
            // habis (bukan repo private) — pesan jangan menyesatkan.
            "api.github.com menolak (HTTP 403 — batas laju 60 permintaan/jam per IP habis, sering pada IP bersama/CGNAT)".to_string()
        } else {
            format!(
                "repo {} tidak dapat dibaca — pastikan repo PUBLIC dan alamatnya benar ({})",
                repo, e
            )
        }
    })?;
    let info: GhRepo = serde_json::from_slice(&bytes)
        .map_err(|_| "balasan API GitHub tidak dikenal".to_string())?;
    let cabang = if info.default_branch.trim().is_empty() {
        "main".to_string()
    } else {
        info.default_branch.trim().to_string()
    };
    let url = format!("{}/repos/{}/commits/{}", base, repo, cabang);
    let bytes = http_get(&url, 1024 * 1024)
        .map_err(|e| format!("SHA commit terbaru tidak terbaca ({})", e))?;
    let c: GhCommit = serde_json::from_slice(&bytes)
        .map_err(|_| "balasan API GitHub tidak dikenal (commits)".to_string())?;
    if c.sha.trim().len() < 7 || !c.sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("SHA commit tidak sah dari API GitHub".into());
    }
    Ok((cabang, c.sha.trim().to_string()))
}

/// Unduh + validasi paket pembaruan dari repo GitHub DI SISI HOST.
/// Berhasil -> paket sudah tertulis di update\Bli-update.zip dan
/// InfoUnduhan berisi versi/ukurannya; galat -> update\ tidak disentuh.
///
/// Dua jalur berurutan:
///   1. UTAMA — SHA-pinned (api.github.com -> raw/{SHA}/...): selalu segar
///      dan konsisten satu komit; versi zip WAJIB sama dengan VERSION.txt.
///   2. CADANGAN — raw/HEAD/... tanpa api.github.com: dipakai bila jalur
///      utama gagal (mis. api.github.com membatasi 60 permintaan/jam per IP
///      — sering terjadi pada IP bersama/CGNAT); versi zip cukup LEBIH
///      BARU dari versi aktif (paket basi tetap tertolak sebelum dipasang).
pub fn download_update(state: &AppState, repo_in: &str) -> Result<InfoUnduhan, String> {
    let repo = normalize_repo(repo_in).ok_or_else(|| {
        "alamat repo tidak dikenali — isi seperti https://github.com/USER/REPO atau USER/REPO"
            .to_string()
    })?;
    let raw = gh_raw_base();

    match unduh_terkunci_sha(state, &repo, &raw) {
        Ok(x) => Ok(x),
        Err(e_utama) => {
            state.log_line(
                "info",
                &format!(
                    "Unduhan SHA-pinned gagal ({}); mencoba jalur cadangan raw/HEAD ...",
                    e_utama
                ),
            );
            match unduh_raw_head(state, &repo, &raw) {
                Ok(x) => Ok(x),
                Err(e_cadangan) => Err(format!(
                    "{} | jalur cadangan raw/HEAD juga gagal: {}",
                    e_utama, e_cadangan
                )),
            }
        }
    }
}

/// Jalur UTAMA: kunci commit SHA lewat api.github.com lalu ambil
/// VERSION.txt + Bli-update.zip dari commit YANG SAMA (URL per-SHA unik —
/// tidak mungkin tersaji salinan lama dari cache CDN).
fn unduh_terkunci_sha(state: &AppState, repo: &str, raw: &str) -> Result<InfoUnduhan, String> {
    // cabang utama + SHA HEAD (api.github.com menjawab tanpa cache CDN)
    let (_cabang, sha) = repo_cabang_dan_sha(repo)?;

    // VERSION.txt pada commit SHA tersebut
    let mut versi_repo: Option<String> = None;
    for p in GH_VERSI {
        if let Ok(b) = http_get(&format!("{}/{}/{}/{}", raw, repo, sha, p), 64 * 1024) {
            if let Some(v) = versi_teks_sah(&String::from_utf8_lossy(&b)) {
                versi_repo = Some(v);
                break;
            }
        }
    }
    let versi_repo = versi_repo.ok_or_else(|| {
        format!(
            "dist/VERSION.txt tidak ditemukan / tidak sah di repo {} (commit {}) — pastikan repo PUBLIC dan dist sudah di-push",
            repo,
            &sha[..7.min(sha.len())]
        )
    })?;

    // paket zip dari commit YANG SAMA dengan VERSION.txt
    let (bytes, via) = ambil_paket(raw, &format!("/{}/{}/", repo, sha))
        .map(|(b, p)| (b, format!("{}@{}", p, &sha[..7.min(sha.len())])))?;
    validasi_dan_pasang(state, repo, &bytes, &via, Some(&versi_repo), &sha)
}

/// Jalur CADANGAN: raw/HEAD tanpa api.github.com (bebas batas laju API).
/// Cermin alur unduh v1.74-v1.95, tetapi dengan validasi versi SEBELUM
/// paket menyentuh update\ (harus lebih baru dari versi aktif).
fn unduh_raw_head(state: &AppState, repo: &str, raw: &str) -> Result<InfoUnduhan, String> {
    let (bytes, via) =
        ambil_paket(raw, &format!("/{}/HEAD/", repo)).map(|(b, p)| (b, format!("{}@HEAD", p)))?;
    validasi_dan_pasang(state, repo, &bytes, &via, None, "")
}

// ================= v1.98: CEK PEMBARUAN TANPA UNDUH =================
//
// Permintaan turunan (pemilik berkali-kali kena masalah "aplikasi tidak
// mendeteksi versi terbaru"): pengguna tidak harus membuka jendela versi
// dan menekan tombol CEK PEMBARUAN GITHUB hanya untuk TAHU ada versi
// baru. Sejak v1.98 halaman memeriksa OTOMATIS saat aplikasi dibuka
// (senyap, paling sering tiap 12 jam) lewat endpoint
// POST /api/update/check -> fungsi ini. Jalur sama persis dengan unduhan
// (SHA-pinned + cadangan raw/HEAD) sehingga versi yang terbaca SELALU
// segar — bukan salinan lama dari cache CDN; hanya VERSION.txt (puluhan
// byte) yang diambil, tanpa menyentuh zip/`update\`.

/// Hasil cek versi repo untuk endpoint /api/update/check (v1.98).
#[derive(Serialize)]
pub struct CekPembaruan {
    pub ok: bool,
    /// Versi aktif saat ini (mis. "v1.98").
    pub current: String,
    /// Versi di repo (tanpa awalan "v", mis. "1.99").
    #[serde(rename = "repoVersion")]
    pub repo_version: String,
    /// true = repo LEBIH BARU dari versi aktif.
    pub newer: bool,
    /// Jalur asal versi ("dist/VERSION.txt@<SHA>" atau "...@HEAD").
    pub via: String,
    /// Kosong pada jalur utama; terisi bila memakai jalur cadangan.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub catatan: String,
}

/// Cek versi terbaru di repo TANPA mengunduh paket (v1.98) — dipakai
/// pemeriksaan otomatis saat aplikasi dibuka dan tombol CEK PEMBARUAN
/// GITHUB. Jalur UTAMA mengunci commit SHA lewat api.github.com (jawaban
/// tanpa cache CDN — versi pasti segar); jalur CADANGAN raw/HEAD dipakai
/// bila api.github.com menolak (mis. batas laju 60 permintaan/jam per IP).
/// Galat -> Err (repo tidak sah / tidak terjangkau); sukses -> CekPembaruan.
pub fn cek_pembaruan(state: &AppState, repo_in: &str) -> Result<CekPembaruan, String> {
    let repo = normalize_repo(repo_in).ok_or_else(|| {
        "alamat repo tidak dikenali — isi seperti https://github.com/USER/REPO atau USER/REPO"
            .to_string()
    })?;
    let raw = gh_raw_base();
    let aktif = state.active_version();
    let v_aktif = aktif
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .to_string();

    // UTAMA: SHA-pinned — VERSION.txt dari commit terbaru (URL per-SHA
    // unik sehingga tidak mungkin tersaji salinan lama dari cache CDN)
    let hasil_sha = repo_cabang_dan_sha(&repo).and_then(|(_cabang, sha)| {
        for p in GH_VERSI {
            if let Ok(b) = http_get(&format!("{}/{}/{}/{}", raw, repo, sha, p), 64 * 1024) {
                if let Some(v) = versi_teks_sah(&String::from_utf8_lossy(&b)) {
                    return Ok((v, format!("{}@{}", p, &sha[..7.min(sha.len())])));
                }
            }
        }
        Err(format!(
            "dist/VERSION.txt tidak ditemukan / tidak sah di commit terbaru ({}): pastikan dist sudah di-push",
            &sha[..7.min(sha.len())]
        ))
    });

    let (v_repo, via, catatan) = match hasil_sha {
        Ok((v, via)) => (v, via, String::new()),
        Err(e_utama) => {
            // CADANGAN: raw/HEAD tanpa api.github.com (bebas batas laju)
            let mut ketemu: Option<(String, String)> = None;
            for p in GH_VERSI {
                if let Ok(b) = http_get(&format!("{}/{}/HEAD/{}", raw, repo, p), 64 * 1024) {
                    if let Some(v) = versi_teks_sah(&String::from_utf8_lossy(&b)) {
                        ketemu = Some((v, format!("{}@HEAD", p)));
                        break;
                    }
                }
            }
            match ketemu {
                Some((v, via)) => {
                    let catatan = format!(
                        "jalur utama gagal ({}); versi dibaca dari jalur cadangan raw/HEAD",
                        e_utama
                    );
                    (v, via, catatan)
                }
                None => {
                    return Err(format!(
                        "{} | jalur cadangan raw/HEAD juga gagal — pastikan repo PUBLIC dan dist/VERSION.txt sudah di-push",
                        e_utama
                    ));
                }
            }
        }
    };

    Ok(CekPembaruan {
        ok: true,
        current: aktif,
        newer: bandingkan_versi(&v_repo, &v_aktif) == std::cmp::Ordering::Greater,
        repo_version: v_repo,
        via,
        catatan,
    })
}

/// Coba unduh paket zip dari daftar nama fallback (dist/, update/, akar);
/// kembalikan (isi, nama path di repo). Galat bila tidak ada yang berhasil.
fn ambil_paket(raw: &str, prefiks: &str) -> Result<(Vec<u8>, String), String> {
    let mut galat: Vec<String> = Vec::new();
    for p in GH_PAKET {
        let url = format!("{}{}{}", raw, prefiks, p);
        match http_get(&url, MAX_UPDATE) {
            Ok(b) if b.len() as u64 > 1000 => return Ok((b, p.to_string())),
            Ok(_) => galat.push(format!("{} (isi terlalu kecil)", p)),
            Err(e) => galat.push(format!("{} ({})", p, e)),
        }
    }
    Err(format!(
        "paket zip tidak ditemukan — dicari: {} ({})",
        GH_PAKET.join(", "),
        galat.first().cloned().unwrap_or_default()
    ))
}

/// Validasi isi paket + tulis ke update\Bli-update.zip (inti kedua jalur).
/// `versi_terkunci` = Some(versi VERSION.txt) pada jalur utama -> versi di
/// dalam zip WAJIB sama (konsistensi satu komit); None pada jalur cadangan
/// -> cukup LEBIH BARU dari versi aktif. Paket basi/tidak-naik tidak pernah
/// sampai ke update\.
fn validasi_dan_pasang(
    state: &AppState,
    repo: &str,
    bytes: &[u8],
    via: &str,
    versi_terkunci: Option<&str>,
    sha: &str,
) -> Result<InfoUnduhan, String> {
    let udir = state.update_dir();
    let _ = std::fs::create_dir_all(&udir);
    // bersihkan sisa unduhan lama yang menggantung (proses terputus)
    if let Ok(rd) = std::fs::read_dir(&udir) {
        for e in rd.filter_map(|e| e.ok()) {
            let nama = e.file_name().to_string_lossy().to_string();
            if nama.starts_with("unduh-") && nama.ends_with(".npbtmp") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let sementara = udir.join(format!(
        "unduh-{}.npbtmp",
        timefmt::stamp(timefmt::now_ms())
    ));
    if let Err(e) = std::fs::write(&sementara, bytes) {
        return Err(format!("gagal menulis berkas sementara: {}", e));
    }
    let exe_name = state.exe_name();
    let pkg = match load_package(&sementara, "Bli-update.zip", &exe_name) {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_file(&sementara);
            return Err(format!("paket zip tidak sah: {}", e));
        }
    };
    let v_zip = pkg
        .version
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .to_string();

    // konsistensi SATU KOMIT (jalur utama): versi zip HARUS sama dengan
    // VERSION.txt pada commit yang sama
    if let Some(v_repo) = versi_terkunci {
        if v_zip != v_repo {
            let _ = std::fs::remove_file(&sementara);
            return Err(format!(
                "repo belum konsisten: dist/VERSION.txt = {} tetapi paket {} berisi v{} — paket dist sedang dibangun CI; tunggu 1-2 menit lalu tekan COBA LAGI",
                v_repo, via, v_zip
            ));
        }
    }
    // kedua jalur: HARUS lebih baru dari versi aktif
    let aktif = state.active_version();
    let v_aktif = aktif
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .to_string();
    if bandingkan_versi(&v_zip, &v_aktif) != std::cmp::Ordering::Greater {
        let _ = std::fs::remove_file(&sementara);
        return Err(format!(
            "paket repo (v{}) tidak lebih baru dari versi aktif (v{}) — tidak ada yang perlu dipasang",
            v_zip, v_aktif
        ));
    }

    // lolos validasi -> pasang ke update\Bli-update.zip (rename atomik
    // menggantikan file lama bila ada)
    let tujuan = udir.join("Bli-update.zip");
    if let Err(e) = std::fs::rename(&sementara, &tujuan) {
        let _ = std::fs::remove_file(&sementara);
        return Err(format!("gagal memasang paket ke folder update: {}", e));
    }
    state.log_line(
        "info",
        &format!(
            "Paket pembaruan v{} ({} KB) diunduh dari {}/{} — siap dipasang",
            v_zip,
            bytes.len() / 1024,
            repo,
            via
        ),
    );
    Ok(InfoUnduhan {
        version: pkg.version,
        size: bytes.len() as u64,
        sha: sha.to_string(),
        via: via.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_version_double_quotes() {
        let html = br#"<meta name="npb-version" content="v1.71">"#;
        assert_eq!(parse_version(html).as_deref(), Some("v1.71"));
    }

    #[test]
    fn test_parse_version_single_quotes_and_case() {
        let html = b"<META NAME='npb-version' CONTENT='v2.05'>";
        assert_eq!(parse_version(html).as_deref(), Some("v2.05"));
    }

    #[test]
    fn test_parse_version_reversed_attrs() {
        let html = br#"<meta content="v9.9" name="npb-version">"#;
        // "content" muncul sebelum "npb-version" — pencarian dari kata
        // npb-version ke depan tidak menemukannya; harus gagal dengan aman.
        assert!(parse_version(html).is_none() || parse_version(html).as_deref() == Some("v9.9"));
    }

    #[test]
    fn test_parse_version_from_real_file() {
        let html = crate::state::builtin_html();
        let v = parse_version(&html).expect("index.html bawaan harus punya npb-version");
        assert!(v.starts_with('v'));
        assert!(v.len() <= 10);
    }

    #[test]
    fn test_parse_version_none() {
        assert!(parse_version(b"<html><body>tidak ada meta</body></html>").is_none());
        assert!(parse_version(b"<meta name=\"npb-version\" content=\"\">").is_none());
        assert!(parse_version(b"").is_none());
    }

    #[test]
    fn test_sanitize_version_for_name() {
        assert_eq!(sanitize_version_for_name("v1.71"), "v1-71");
        assert_eq!(sanitize_version_for_name(""), "x");
        assert_eq!(sanitize_version_for_name("..."), "x");
    }

    // ---------- v1.96: uji unduhan GitHub (normalisasi + versi) ----------

    #[test]
    fn test_normalize_repo_url_lengkap() {
        assert_eq!(
            normalize_repo("https://github.com/B6296475-cpu/DSA"),
            Some("b6296475-cpu/dsa".to_string())
        );
        assert_eq!(
            normalize_repo("https://github.com/b6296475-cpu/DSA.git"),
            Some("b6296475-cpu/dsa".to_string())
        );
        assert_eq!(
            normalize_repo("https://github.com/b6296475-cpu/DSA/"),
            Some("b6296475-cpu/dsa".to_string())
        );
        // segmen tambahan diabaikan (sama seperti regex frontend)
        assert_eq!(
            normalize_repo("https://github.com/b6296475-cpu/DSA/tree/main"),
            Some("b6296475-cpu/dsa".to_string())
        );
    }

    #[test]
    fn test_normalize_repo_bentuk_lain() {
        assert_eq!(
            normalize_repo("git@github.com:B6296475-cpu/DSA.git"),
            Some("b6296475-cpu/dsa".to_string())
        );
        assert_eq!(
            normalize_repo("B6296475-cpu/DSA"),
            Some("b6296475-cpu/dsa".to_string())
        );
        assert_eq!(
            normalize_repo("user/repo.git"),
            Some("user/repo".to_string())
        );
        assert_eq!(normalize_repo(""), None);
        assert_eq!(normalize_repo("   "), None);
        assert_eq!(normalize_repo("repo-saja"), None);
        assert_eq!(normalize_repo("user/"), None);
        assert_eq!(normalize_repo("/repo"), None);
        assert_eq!(normalize_repo("a/b/c d"), None);
        // injeksi jalur tidak lolos
        assert_eq!(normalize_repo("../dst"), None);
        assert_eq!(normalize_repo("a/b:c"), None);
    }

    #[test]
    fn test_versi_teks_sah() {
        assert_eq!(versi_teks_sah("1.96").as_deref(), Some("1.96"));
        assert_eq!(versi_teks_sah(" v1.96 \r\n").as_deref(), Some("1.96"));
        assert_eq!(versi_teks_sah("9.9.9").as_deref(), Some("9.9.9"));
        assert_eq!(versi_teks_sah("1").as_deref(), Some("1"));
        assert_eq!(versi_teks_sah(""), None);
        assert_eq!(versi_teks_sah("v"), None);
        assert_eq!(versi_teks_sah("1..2"), None);
        assert_eq!(versi_teks_sah("1a"), None);
        assert_eq!(versi_teks_sah("1.9."), None);
        assert_eq!(versi_teks_sah("master"), None);
    }

    #[test]
    fn test_bandingkan_versi() {
        use std::cmp::Ordering::*;
        assert_eq!(bandingkan_versi("1.9", "1.74"), Less);
        assert_eq!(bandingkan_versi("1.95", "v1.94"), Greater);
        assert_eq!(bandingkan_versi("v1.95", "1.95"), Equal);
        assert_eq!(bandingkan_versi("1.10", "1.9"), Greater);
        assert_eq!(bandingkan_versi("1.96", "1.96.1"), Less);
        assert_eq!(bandingkan_versi("2", "1.99"), Greater);
    }

    #[test]
    fn test_url_host() {
        assert_eq!(
            url_host("https://api.github.com/repos/a/b"),
            "api.github.com"
        );
        assert_eq!(url_host("http://127.0.0.1:1234/x"), "127.0.0.1:1234");
    }

    #[test]
    fn test_gh_paket_dan_versi_tetap_stabil() {
        // urutan fallback jangan berubah tanpa sengaja — aplikasi versi
        // lama mencari nama-nama ini di repo
        assert_eq!(GH_PAKET[0], "dist/Bli-update.zip");
        assert_eq!(GH_VERSI[0], "dist/VERSION.txt");
    }

    // ---------- uji paket menyeluruh (ZIP) ----------

    fn state_for_test(tag: &str) -> (AppState, PathBuf) {
        let dir = std::env::temp_dir().join(format!("bli-ut-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let state = AppState::new("t".into(), dir.clone(), dir.join("test-config.json"));
        (state, dir)
    }

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default();
        for (name, data) in files {
            w.start_file(*name, opt).unwrap();
            std::io::Write::write_all(&mut w, data).unwrap();
        }
        w.finish().unwrap();
    }

    fn html_v(v: &str) -> Vec<u8> {
        format!(
            "<!DOCTYPE html><html><head><meta name=\"npb-version\" content=\"{}\"></head><body>uji {}</body></html>",
            v, v
        )
        .into_bytes()
    }

    #[test]
    fn test_paket_zip_menyeluruh_dengan_satu_folder_induk() {
        let (_state, dir) = state_for_test("zip1");
        let zpath = dir.join("paket.zip");
        let idx = html_v("v9.9");
        make_zip(
            &zpath,
            &[
                ("paket-v9.9/index.html", idx.as_slice()),
                ("paket-v9.9/aset/app.js", b"console.log(1);".as_ref()),
                ("paket-v9.9/__MACOSX/xxx", b"junk".as_ref()),
                ("paket-v9.9/.DS_Store", b"junk".as_ref()),
            ],
        );
        let pkg = load_package(&zpath, "paket.zip", "Bli.exe").expect("paket harus valid");
        assert_eq!(pkg.version, "v9.9");
        assert!(pkg.exe.is_none());
        let rels: Vec<&str> = pkg.files.iter().map(|f| f.rel.as_str()).collect();
        assert!(rels.contains(&"index.html"), "rels: {:?}", rels);
        assert!(rels.contains(&"aset/app.js"), "rels: {:?}", rels);
        assert_eq!(pkg.files.len(), 2, "entri sampah harus dibuang: {:?}", rels);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_paket_zip_tolak_jalur_terlarang() {
        let (state, dir) = state_for_test("zip2");
        let zpath = dir.join("jahat.zip");
        make_zip(
            &zpath,
            &[
                ("index.html", html_v("v9.8").as_slice()),
                ("backup/musuh.txt", b"bohong".as_ref()),
            ],
        );
        let err = load_package(&zpath, "jahat.zip", "Bli.exe").unwrap_err();
        assert!(err.contains("terlarang"), "pesan: {}", err);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = state;
    }

    #[test]
    fn test_paket_zip_tolak_traversal() {
        let (_state, dir) = state_for_test("zip3");
        let zpath = dir.join("naik.zip");
        make_zip(
            &zpath,
            &[("../../../windows/system32/kejam.dll", b"x".as_ref())],
        );
        let err = load_package(&zpath, "naik.zip", "Bli.exe").unwrap_err();
        assert!(err.contains("tidak sah"), "pesan: {}", err);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_paket_zip_deteksi_exe_dan_mz() {
        let (_state, dir) = state_for_test("zip4");
        let zpath = dir.join("ganti.zip");
        let mut exe = vec![b'M', b'Z'];
        exe.extend(std::iter::repeat(b'X').take(200));
        make_zip(
            &zpath,
            &[
                ("index.html", html_v("v9.7").as_slice()),
                ("Bli.exe", exe.as_slice()),
            ],
        );
        let pkg = load_package(&zpath, "ganti.zip", "Bli.exe").expect("paket valid");
        assert!(pkg.exe.is_some(), "exe harus terdeteksi");
        assert_eq!(pkg.files.len(), 1, "exe tidak ikut daftar file web");
        // nama exe salah arsitektur -> ditolak
        let z2 = dir.join("busuk.zip");
        make_zip(
            &z2,
            &[
                ("index.html", html_v("v9.6").as_slice()),
                ("Bli.exe", b"bukan-exe-sama-sekali".as_ref()),
            ],
        );
        let err = load_package(&z2, "busuk.zip", "Bli.exe").unwrap_err();
        assert!(err.contains("MZ"), "pesan: {}", err);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_paket_html_tunggal() {
        let (_state, dir) = state_for_test("html1");
        let hpath = dir.join("pembaruan.html");
        std::fs::write(&hpath, html_v("v9.5")).unwrap();
        let pkg = load_package(&hpath, "pembaruan.html", "Bli.exe").expect("valid");
        assert_eq!(pkg.version, "v9.5");
        assert_eq!(pkg.files.len(), 1);
        assert_eq!(pkg.files[0].rel, "index.html");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_paket_zip_tanpa_index_ditolak() {
        let (_state, dir) = state_for_test("zip5");
        let zpath = dir.join("kosong.zip");
        make_zip(&zpath, &[("data/isi.txt", b"tanpa html".as_ref())]);
        let err = load_package(&zpath, "kosong.zip", "Bli.exe").unwrap_err();
        assert!(err.contains("index.html"), "pesan: {}", err);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
