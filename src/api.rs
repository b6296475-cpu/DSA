// Implementasi seluruh endpoint API jembatan NPB yang dipakai index.html:
//   POST /api/config, /api/release, /api/pick, /api/log, /api/versions,
//        /api/update/apply, /api/rollback, /api/restart,
//        /api/fs/stat, /api/fs/list, /api/fs/read, /api/fs/mkdir,
//        /api/fs/touch, /api/fs/remove
//   PUT  /api/fs/write?root=&path=  (isi = bytes mentah)
//   v1.83: POST /api/otp/status, /api/otp/config, /api/otp/request,
//        /api/otp/test — persetujuan Telegram untuk pembaruan.
//   v1.84: gerbang persetujuan PER-PERAN — hanya menggerbangi OPERATOR;
//        admin ("role":"admin" dari sesi login) memasang pembaruan tanpa
//        persetujuan, dan /api/otp/config + /api/otp/test HANYA admin.
//   v1.86: POST /api/deteksi/status — deteksi aplikasi pendukung (sekali
//        jalan, tersimpan di komputer).
//   v1.87: /api/otp/request kini mengirim pesan Telegram ber-TOMBOL
//        APPROVE/REJECT (TANPA input kode — permintaan pemilik); hasil
//        tombol diterima thread polling getUpdates.
//        POST /api/deteksi/pasang — pasang ulang otomatis satu alat
//        (juga dinyalakan otomatis saat deteksi baru menemukan alat
//        yang belum terpasang).
// Semua endpoint (kecuali ping & focus) dicek token X-NPB-Token.

use crate::paths::{io_err, sanitize_rel_path, ApiError};
use crate::state::{folder_display_name, AppState};
use crate::update;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

/// Batas ukuran isi permintaan (512 MB — cukup untuk file hasil/XLSX besar).
pub const BODY_LIMIT: u64 = 512 * 1024 * 1024;

/// Balasan endpoint: JSON atau bytes mentah (+ header tambahan).
pub enum Reply {
    Json(u16, serde_json::Value),
    Raw {
        status: u16,
        data: Vec<u8>,
        content_type: String,
        headers: Vec<(String, String)>,
    },
}

impl Reply {
    pub fn ok_json(v: serde_json::Value) -> Self {
        Reply::Json(200, v)
    }
}

fn err_reply(e: &ApiError) -> Reply {
    Reply::Json(e.status, json!({ "error": e.message, "code": e.code }))
}

#[derive(Deserialize, Default)]
struct FsBody {
    #[serde(default)]
    root: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    recursive: bool,
}

fn parse_body<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, ApiError> {
    serde_json::from_slice(body)
        .map_err(|e| ApiError::bad_request(format!("Parameter tidak valid: {}", e)))
}

fn base_and_rel(state: &AppState, root: &str, path: &str) -> Result<(PathBuf, PathBuf), ApiError> {
    let base = state.resolve_root(root)?;
    let rel = sanitize_rel_path(path)?;
    Ok((base, rel))
}

/// Pemisah utama endpoint API (dipanggil server.rs setelah token dicek).
/// `state` berupa Arc agar endpoint bisa menyalakan thread latar
/// (polling tombol Telegram, pemasangan otomatis aplikasi pendukung).
pub fn handle_api(
    state: &std::sync::Arc<AppState>,
    method: &str,
    path: &str,
    query: &str,
    body: &[u8],
) -> Reply {
    match (method, path) {
        ("POST", "/api/config") => api_config(state),
        ("POST", "/api/release") => {
            state.clear_main_folder();
            state.log_line("info", "Folder data utama dilupakan (release)");
            Reply::ok_json(json!({}))
        }
        ("POST", "/api/pick") => api_pick(state, body),
        ("POST", "/api/fs/stat") => fs_stat(state, body),
        ("POST", "/api/fs/list") => fs_list(state, body),
        ("POST", "/api/fs/read") => fs_read(state, body),
        ("PUT", "/api/fs/write") => fs_write(state, query, body),
        ("POST", "/api/fs/mkdir") => fs_mkdir(state, body),
        ("POST", "/api/fs/touch") => fs_touch(state, body),
        ("POST", "/api/fs/remove") => fs_remove(state, body),
        ("POST", "/api/log") => api_log(state, body),
        ("POST", "/api/versions") => {
            let v = update::versions_info(state);
            Reply::ok_json(serde_json::to_value(v).unwrap_or(json!({})))
        }
        ("POST", "/api/update/apply") => api_update_apply(state, body),
        // v1.96: unduh paket pembaruan dari GitHub DI SISI HOST — kunci
        // commit SHA lewat api.github.com (tanpa cache CDN), tarik
        // VERSION.txt + Bli-update.zip dari commit YANG SAMA, validasi
        // versi di dalam zip, baru tulis ke update\Bli-update.zip.
        // Memperbaiki bug v1.95: zip basi dari CDN ditolak host dengan
        // "versi sama dengan yang sedang aktif".
        ("POST", "/api/update/download") => api_update_download(state, body),
        // v1.98: cek versi repo DI SISI HOST tanpa mengunduh paket —
        // dipakai pemeriksaan OTOMATIS saat aplikasi dibuka (ghAutoCheck)
        // dan tombol CEK PEMBARUAN GITHUB. Jalur SHA-pinned yang sama
        // dengan unduhan sehingga versi tampil selalu segar.
        ("POST", "/api/update/check") => api_update_check(state, body),
        ("POST", "/api/otp/status") => api_otp_status(state),
        ("POST", "/api/otp/config") => api_otp_config(state, body),
        ("POST", "/api/otp/request") => api_otp_request(state, body),
        ("POST", "/api/otp/test") => api_otp_test(state, body),
        // v1.87: tekan tombol APPROVE/REJECT dari sisi uji (HANYA aktif
        // bila aplikasi jalan dengan BLI_OTP_TEST_CODE — mode uji CI).
        ("POST", "/api/otp/test-keputusan") => api_otp_test_keputusan(state, body),
        // v1.86: deteksi aplikasi pendukung (sekali jalan, hasil tersimpan
        // di komputer — baca /api/deteksi/status di bawah).
        ("POST", "/api/deteksi/status") => api_deteksi_status(state, body),
        ("POST", "/api/deteksi/ack") => api_deteksi_ack(state, body),
        // v1.87: pasang ULANG otomatis satu alat pendukung (tombol COBA
        // PASANG LAGI pada notifikasi deteksi).
        ("POST", "/api/deteksi/pasang") => api_deteksi_pasang(state, body),
        // v1.93/v1.94: HAPUS CACHE — khusus ADMIN (tombol di jendela
        // PENGATURAN). v1.94: pratinjau isi FOLDER DATA UTAMA (dialog
        // centang "tidak boleh dihapus"), pekerjaan latar dengan %
        // progres (/api/cache/progress), dan jalur sinkron v1.93 lama
        // tetap didukung (pemilihan folder sampah di src/cache.rs).
        ("POST", "/api/cache/preview") => api_cache_preview(state, body),
        ("POST", "/api/cache/clean") => api_cache_clean(state, body),
        ("POST", "/api/cache/progress") => api_cache_progress(state, body),
        ("POST", "/api/rollback") => api_rollback(state, body),
        ("POST", "/api/restart") => api_restart(state),
        ("POST", "/api/convert/line00") => api_convert_line00(state, body),
        ("POST", "/api/convert/perubahan") => api_convert_perubahan(state, body),
        ("POST", "/api/kkso/process") => api_kkso_process(state, body),
        ("POST", "/api/dpddup/process") => api_dpddup_process(state, body),
        ("POST", "/api/expdate/process") => api_expdate_process(state, body),
        // v1.90: mesin native ITEM TIDAK BERGERAK (port Python
        // item_tidak_bergerak.py) — input file dikirim halaman sebagai
        // {kind:"csv",text}|{kind:"dbf",b64} (pola kkso/expdate).
        ("POST", "/api/itb/process") => api_itb_process(state, body),
        _ => Reply::Json(404, json!({ "error": "Endpoint tidak dikenal", "code": "UnknownError" })),
    }
}

fn api_config(state: &AppState) -> Reply {
    let cfg = state.cfg.lock().unwrap().clone();
    let folder = cfg.folder.clone();
    // available=false hanya bila folder tercatat tapi tidak terjangkau;
    // tanpa folder tercatat -> true (tidak ada yang perlu ditunggu).
    let available = folder.is_empty() || std::path::Path::new(&folder).exists();
    let name = if folder.is_empty() {
        String::new()
    } else {
        folder_display_name(std::path::Path::new(&folder))
    };
    Reply::ok_json(json!({ "folder": folder, "name": name, "available": available }))
}

fn api_pick(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct PickBody {
        #[serde(default)]
        purpose: String,
    }
    let b: PickBody = parse_body(body).unwrap_or_default();
    match b.purpose.as_str() {
        "src" => {
            // folder aplikasi langsung — tanpa dialog (perilaku host v1.15+,
            // dipakai sistem pembatas cadangan pembaruan)
            let name = folder_display_name(&state.app_dir);
            Reply::ok_json(json!({ "cancel": false, "root": "src", "name": name }))
        }
        "main" => match pick_main_dialog(state) {
            Some(path) => {
                state.set_main_folder(path.clone());
                let name = folder_display_name(&path);
                state.log_line(
                    "info",
                    &format!("Folder data utama dipilih: {}", path.to_string_lossy()),
                );
                Reply::ok_json(json!({ "cancel": false, "root": "main", "name": name }))
            }
            None => Reply::ok_json(json!({ "cancel": true })),
        },
        // v1.89: folder SUMBER custom — tombol PILIH FOLDER di tab PERUBAHAN
        // FRAC/KDSB/MINOR. Dulu tombol ini memanggil pick("src") yang balas
        // folder APLIKASI tanpa dialog, sehingga pengguna tidak pernah bisa
        // memilih foldernya sendiri dan prdDD.csv tidak pernah terbaca dari
        // folder pilihan (laporan: "file prd sudah ada di output tetapi tidak
        // terbaca h-1/h"). Kini dialog sungguhan dibuka; hasilnya didaftarkan
        // sebagai root "custom<N>" (tiap pemilihan kunci sendiri — beberapa
        // tab boleh beda folder) dan dipakai jembatan fs + mesin native.
        "custom" => match pick_custom_dialog(state) {
            Some(path) => {
                let key = state.register_custom_root(path.clone());
                let name = folder_display_name(&path);
                state.log_line(
                    "info",
                    &format!(
                        "Folder SUMBER custom dipilih: {} (root {})",
                        path.to_string_lossy(),
                        key
                    ),
                );
                Reply::ok_json(json!({ "cancel": false, "root": key, "name": name }))
            }
            None => Reply::ok_json(json!({ "cancel": true })),
        },
        other => err_reply(&ApiError::bad_request(format!(
            "purpose tidak valid ({}) — harus 'main', 'src', atau 'custom'",
            other
        ))),
    }
}

/// Dialog folder data utama milik aplikasi (dialog Windows asli, diparent ke jendela).
#[cfg(windows)]
fn pick_main_dialog(state: &AppState) -> Option<PathBuf> {
    use std::sync::mpsc;
    let proxy = state.proxy.lock().ok()?.as_ref()?.clone();
    let (tx, rx) = mpsc::channel();
    proxy
        .send_event(crate::winapp::UserEvent::PickFolder(tx))
        .ok()?;
    // dialog bisa lama terbuka — beri waktu 15 menit
    rx.recv_timeout(std::time::Duration::from_secs(900)).ok().flatten()
}

/// Di Linux (mode uji): folder "pilihan" disimulasikan lewat BLI_TEST_PICK_DIR.
#[cfg(not(windows))]
fn pick_main_dialog(_state: &AppState) -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("BLI_TEST_PICK_DIR") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

/// Dialog folder SUMBER custom (v1.89) — dialog yang sama dengan folder
/// utama, tetapi hasilnya TIDAK disimpan ke config dan TIDAK mengganti
/// folder utama; pemanggil (api_pick) yang mendaftarkannya sebagai root
/// "custom<N>".
#[cfg(windows)]
fn pick_custom_dialog(state: &AppState) -> Option<PathBuf> {
    pick_main_dialog(state)
}

/// Di Linux (mode uji): folder custom disimulasikan lewat BLI_TEST_PICK_CUSTOM_DIR.
#[cfg(not(windows))]
fn pick_custom_dialog(_state: &AppState) -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("BLI_TEST_PICK_CUSTOM_DIR") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

fn fs_stat(state: &AppState, body: &[u8]) -> Reply {
    let b: FsBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let full = match base_and_rel(state, &b.root, &b.path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    match std::fs::metadata(&full) {
        Ok(md) => Reply::ok_json(json!({
            "exists": true,
            "kind": if md.is_dir() { "directory" } else { "file" },
        })),
        Err(_) => Reply::ok_json(json!({ "exists": false, "kind": "" })),
    }
}

fn fs_list(state: &AppState, body: &[u8]) -> Reply {
    let b: FsBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let full = match base_and_rel(state, &b.root, &b.path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    if !full.is_dir() {
        return err_reply(&ApiError::not_found(format!("Folder '{}' tidak ada", b.path)));
    }
    let mut items: Vec<serde_json::Value> = Vec::new();
    let mut names: Vec<(String, &'static str)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&full) {
        for e in rd.filter_map(|e| e.ok()) {
            let name = e.file_name().to_string_lossy().to_string();
            // v1.76: tipe dari entri daftar direktor — hemat satu syscall
            // `stat` per file (dulu: e.path().is_dir() per entri)
            let is_dir = e
                .file_type()
                .map(|t| t.is_dir())
                .unwrap_or_else(|_| e.path().is_dir());
            let kind = if is_dir { "directory" } else { "file" };
            names.push((name, kind));
        }
    }
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, kind) in names {
        items.push(json!({ "name": name, "kind": kind }));
    }
    Reply::ok_json(serde_json::Value::Array(items))
}

fn fs_read(state: &AppState, body: &[u8]) -> Reply {
    let b: FsBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let full = match base_and_rel(state, &b.root, &b.path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    let md = match std::fs::metadata(&full) {
        Ok(m) => m,
        Err(e) => return err_reply(&io_err(e, &format!("file '{}'", b.path))),
    };
    if !md.is_file() {
        return err_reply(&ApiError::not_found(format!("'{}' bukan file", b.path)));
    }
    let bytes = match std::fs::read(&full) {
        Ok(v) => v,
        Err(e) => return err_reply(&io_err(e, &format!("membaca '{}'", b.path))),
    };
    let mtime = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|| "0".to_string());
    Reply::Raw {
        status: 200,
        data: bytes,
        content_type: "application/octet-stream".into(),
        headers: vec![("X-Mtime".into(), mtime)],
    }
}

fn fs_write(state: &AppState, query: &str, body: &[u8]) -> Reply {
    let params = parse_query(query);
    let root = params.get("root").cloned().unwrap_or_default();
    let path = params.get("path").cloned().unwrap_or_default();
    let full = match base_and_rel(state, &root, &path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    if full.is_dir() {
        return err_reply(&ApiError::type_mismatch(format!(
            "'{}' adalah folder, bukan file",
            path
        )));
    }
    if let Some(parent) = full.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return err_reply(&io_err(e, "menyiapkan folder tujuan"));
        }
    }
    match std::fs::write(&full, body) {
        Ok(_) => Reply::ok_json(json!({})),
        Err(e) => err_reply(&io_err(e, &format!("menulis '{}'", path))),
    }
}

fn fs_mkdir(state: &AppState, body: &[u8]) -> Reply {
    let b: FsBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let full = match base_and_rel(state, &b.root, &b.path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    match std::fs::metadata(&full) {
        Ok(md) if md.is_dir() => return Reply::ok_json(json!({})),
        Ok(_) => {
            return err_reply(&ApiError::type_mismatch(format!(
                "'{}' sudah ada sebagai file",
                b.path
            )))
        }
        Err(_) => {}
    }
    match std::fs::create_dir_all(&full) {
        Ok(_) => Reply::ok_json(json!({})),
        Err(e) => err_reply(&io_err(e, &format!("membuat folder '{}'", b.path))),
    }
}

fn fs_touch(state: &AppState, body: &[u8]) -> Reply {
    let b: FsBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let full = match base_and_rel(state, &b.root, &b.path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    match std::fs::metadata(&full) {
        Ok(md) if md.is_file() => return Reply::ok_json(json!({})),
        Ok(md) if md.is_dir() => {
            return err_reply(&ApiError::type_mismatch(format!(
                "'{}' adalah folder, bukan file",
                b.path
            )))
        }
        _ => {}
    }
    if let Some(parent) = full.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return err_reply(&io_err(e, "menyiapkan folder tujuan"));
        }
    }
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&full) {
        Ok(_) => Reply::ok_json(json!({})),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Reply::ok_json(json!({})),
        Err(e) => err_reply(&io_err(e, &format!("membuat file '{}'", b.path))),
    }
}

fn fs_remove(state: &AppState, body: &[u8]) -> Reply {
    let b: FsBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let full = match base_and_rel(state, &b.root, &b.path) {
        Ok((base, rel)) => base.join(rel),
        Err(e) => return err_reply(&e),
    };
    let md = match std::fs::metadata(&full) {
        Ok(m) => m,
        Err(e) => return err_reply(&io_err(e, &format!("'{}'", b.path))),
    };
    let res: Result<(), ApiError> = if md.is_dir() {
        if b.recursive {
            std::fs::remove_dir_all(&full)
                .map_err(|e| io_err(e, &format!("menghapus folder '{}'", b.path)))
        } else {
            std::fs::remove_dir(&full).map_err(|e| {
                // folder masih ada setelah gagal = tidak kosong / terkunci
                if full.is_dir() {
                    ApiError::invalid_modification(format!(
                        "Folder '{}' tidak kosong (perlu recursive)",
                        b.path
                    ))
                } else {
                    io_err(e, &format!("menghapus folder '{}'", b.path))
                }
            })
        }
    } else {
        std::fs::remove_file(&full).map_err(|e| io_err(e, &format!("menghapus file '{}'", b.path)))
    };
    match res {
        Ok(()) => Reply::ok_json(json!({})),
        Err(e) => err_reply(&e),
    }
}

fn api_log(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct LogBody {
        #[serde(default)]
        level: String,
        #[serde(default)]
        msg: String,
    }
    let b: LogBody = match parse_body(body) {
        Ok(b) => b,
        Err(_) => LogBody::default(),
    };
    state.log_line(&b.level, &b.msg);
    Reply::ok_json(json!({}))
}

/// POST /api/update/apply — pasang pembaruan dari folder update\.
/// v1.84/v1.87: persetujuan Telegram (tombol APPROVE/REJECT — TANPA
/// input kode) hanya menggerbangi OPERATOR. Permintaan yang menyertai
/// {"role":"admin"} (dari sesi admin yang login) memasang pembaruan
/// LANGSUNG tanpa persetujuan (permintaan pemilik: admin tidak usah minta
/// persetujuan saat update versi). Tanpa peran admin — operator maupun
/// yang belum login — bila fitur aktif, host memakai persetujuan yang
/// SUDAH DISETUJUI (tombol APPROVE ditekan pemilik di Telegram):
/// belum ada permintaan => 403 OtpRequired; masih menunggu tombol =>
/// 403 OtpPending; REJECT ditekan => 403 OtpRejected. Persetujuan sah
/// terpakai sekali (sekali pakai). Bila fitur belum dikonfigurasi,
/// perilaku lama berlaku (kompatibel exe/halaman versi sebelumnya).
fn api_update_apply(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct ApplyBody {
        #[serde(default)]
        role: String,
    }
    let b: ApplyBody = parse_body(body).unwrap_or_default();
    let admin = b.role.trim().eq_ignore_ascii_case("admin");
    if state.otp_enabled() {
        if admin {
            state.log_line(
                "info",
                "Pemasangan pembaruan oleh ADMIN — tanpa persetujuan (v1.84: admin bebas memasang)",
            );
        } else {
            let now = crate::timefmt::now_ms();
            match state.otp.lock().unwrap().ambil_disetujui(now) {
                Ok(()) => state.log_line(
                    "info",
                    "Persetujuan pembaruan TERVERIFIKASI (tombol APPROVE di Telegram) — pemasangan operator disetujui",
                ),
                Err(e) => {
                    state.log_line(
                        "warn",
                        &format!("Pemasangan pembaruan DITOLAK: persetujuan tidak sah ({})", e.code),
                    );
                    return err_reply(&e);
                }
            }
        }
    }
    let r = update::apply_update(state);
    Reply::ok_json(serde_json::to_value(r).unwrap_or(json!({})))
}

/// POST /api/update/download — unduh paket pembaruan dari repo GitHub
/// DI SISI HOST (v1.96). Frontend cukup mengirim {repo}; host yang
/// menyelesaikan seluruh alur segar + validasi (lihat update::download_update).
/// Berhasil: {ok:true, version, size, via, sha} dan paket sudah berada di
/// update\Bli-update.zip (siap dipasang lewat update/apply).
fn api_update_download(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct UnduhBody {
        #[serde(default)]
        repo: String,
    }
    let b: UnduhBody = parse_body(body).unwrap_or_default();
    match update::download_update(state, b.repo.trim()) {
        Ok(info) => Reply::ok_json(json!({
            "ok": true,
            "version": info.version,
            "size": info.size,
            "via": info.via,
            "sha": info.sha,
        })),
        Err(e) => {
            state.log_line("warn", &format!("Unduhan paket pembaruan gagal: {}", e));
            err_reply(&ApiError::bad_request(e))
        }
    }
}

/// POST /api/update/check — cek versi repo GitHub DI SISI HOST tanpa
/// mengunduh paket (v1.98). Jalur SHA-pinned (api.github.com -> raw/{SHA})
/// dengan cadangan raw/HEAD, sama seperti unduhan, sehingga versi yang
/// terbaca selalu segar. Berhasil: {ok:true, current, repoVersion, newer,
/// via}; repo tidak sah / tidak terjangkau: 400 {ok:false, error} —
/// pemeriksa otomatis frontend mengabaikan galat ini secara senyap.
fn api_update_check(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct CheckBody {
        #[serde(default)]
        repo: String,
    }
    let b: CheckBody = parse_body(body).unwrap_or_default();
    match update::cek_pembaruan(state, b.repo.trim()) {
        Ok(c) => Reply::ok_json(serde_json::to_value(c).unwrap_or(json!({}))),
        Err(e) => {
            state.log_line("info", &format!("Cek pembaruan repo gagal: {}", e));
            Reply::Json(400, json!({ "ok": false, "error": e, "code": "InvalidParametersError" }))
        }
    }
}

/// POST /api/otp/status — keadaan fitur persetujuan Telegram (untuk
/// tampilan menu AKUN + polling panel persetujuan). Token bot TIDAK
/// pernah dibalas utuh — hanya versi tertutupnya. v1.87: memuat juga
/// `status` permintaan aktif ("pending" | "approved" | "rejected" | null)
/// dan `requestId`-nya — frontend memakainya untuk tahu kapan tombol
/// APPROVE/REJECT sudah ditekan pemilik.
fn api_otp_status(state: &AppState) -> Reply {
    let cfg = state.cfg.lock().unwrap().clone();
    let enabled = !cfg.otp_bot_token.trim().is_empty() && !cfg.otp_chat_id.trim().is_empty();
    let (sisa, status, id) = {
        let s = state.otp.lock().unwrap();
        let now = crate::timefmt::now_ms();
        (
            s.pending(now),
            s.status(now),
            s.id_aktif(),
        )
    };
    let mut j = json!({
        "enabled": enabled,
        "botTokenMasked": crate::otp::mask_token(&cfg.otp_bot_token),
        "chatId": cfg.otp_chat_id,
        "pending": sisa.is_some(),
        "secondsLeft": sisa.unwrap_or(0),
        "ttlSeconds": crate::otp::OTP_TTL_MS / 1000,
        "status": status,
    });
    if let Some(id) = id {
        j["requestId"] = serde_json::Value::String(id);
    }
    Reply::ok_json(j)
}

/// Baca angka u64 dari variabel lingkungan (fallback ke bawaan) — dipakai
/// pengaturan jeda anti-spam OTP khusus uji otomatis CI.
fn env_u64(nama: &str, bawaan: u64) -> u64 {
    std::env::var(nama).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(bawaan)
}

/// Gerbang peran HAPUS CACHE (v1.93/v1.94) — hanya ADMIN. Dipakai
/// preview/clean/progress; pola penolakan sama seperti /api/otp/config.
fn cache_tolak_non_admin(state: &AppState) -> Option<Reply> {
    state.log_line(
        "warn",
        "HAPUS CACHE DITOLAK: hanya ADMIN yang boleh (tombol PENGATURAN)",
    );
    Some(err_reply(&ApiError {
        status: 403,
        code: "AdminOnly",
        message: "Hapus cache hanya dapat dilakukan oleh ADMIN \u{2014} lewat tombol \
                 PENGATURAN di menu akun (khusus admin)."
            .into(),
    }))
}

/// POST /api/cache/preview {role} — v1.94: PRATINJAU isi folder data
/// utama yang sebelumnya dipilih pengguna (root "main" dari config).
/// Dipakai dialog HAPUS CACHE untuk menampilkan daftar folder/file +
/// centang "TIDAK boleh dihapus". Non-admin ditolak 403 AdminOnly.
fn api_cache_preview(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct PrevBody {
        #[serde(default)]
        role: String,
    }
    let b: PrevBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    if !b.role.trim().eq_ignore_ascii_case("admin") {
        return cache_tolak_non_admin(state).unwrap();
    }
    Reply::ok_json(crate::cache::pratinjau(state))
}

/// POST /api/cache/progress {role} — v1.94: status pekerjaan HAPUS CACHE
/// di thread latar (persentase file yang sudah diproses, item yang
/// sedang dihapus, laporan lengkap setelah selesai). Dipantau frontend
/// untuk NOTIF "% proses menghapus sampah". Non-admin ditolak.
fn api_cache_progress(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct ProgBody {
        #[serde(default)]
        role: String,
    }
    let b: ProgBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    if !b.role.trim().eq_ignore_ascii_case("admin") {
        return cache_tolak_non_admin(state).unwrap();
    }
    Reply::ok_json(crate::cache::status_pekerjaan(state))
}

/// POST /api/cache/clean {role, keep?, sampahAplikasi?} — v1.93/v1.94:
/// HAPUS CACHE (khusus ADMIN, tombol di jendela PENGATURAN menu akun).
///
/// v1.94 (gaya baru — dipakai dialog "pilih yang TIDAK boleh
/// dihapus"): `keep` = nama folder/file anak LANGSUNG folder data utama
/// yang TIDAK boleh dihapus; semua anak lainnya dihapus bersih beserta
/// isinya oleh thread latar (src/cache.rs::mulai). `sampahAplikasi` =
/// bersihkan juga sampah aplikasi (paket pembaruan lama, cadangan versi
/// lama — TERBARU dipertahankan agar rollback tetap bisa —, log,
/// cache WebView2, sisa penginstal). Progres dipantau lewat
/// /api/cache/progress (notif % di frontend). Pekerjaan lain yang
/// masih berjalan ditolak 409 CacheSedangBerjalan.
///
/// v1.93 (gaya lama — kompatibilitas): panggilan yang HANYA membawa
/// {"role":"admin"} tanpa field keep/sampahAplikasi tetap dijawab
/// SINKRON dengan laporan lama (frontend v1.93 tetap berfungsi).
/// Permintaan non-admin ditolak 403 AdminOnly (pola /api/otp/config).
fn api_cache_clean(state: &std::sync::Arc<AppState>, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct CleanBody {
        #[serde(default)]
        role: String,
        /// v1.94: nama anak folder data utama yang TIDAK boleh dihapus.
        #[serde(default)]
        keep: Option<Vec<String>>,
        /// v1.94: bersihkan juga sampah aplikasi (bawaan true).
        #[serde(default, rename = "sampahAplikasi")]
        sampah_aplikasi: Option<bool>,
    }
    let b: CleanBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    if !b.role.trim().eq_ignore_ascii_case("admin") {
        return cache_tolak_non_admin(state).unwrap();
    }

    match (b.keep, b.sampah_aplikasi) {
        // ---- gaya v1.93 lama: sinkron + laporan lengkap ----
        (None, None) => {
            let hasil = crate::cache::bersihkan(state);
            state.log_line(
                "info",
                &format!(
                    "HAPUS CACHE oleh admin: {} file, {} folder, {} byte dibebaskan",
                    hasil["totalFile"].as_u64().unwrap_or(0),
                    hasil["totalFolder"].as_u64().unwrap_or(0),
                    hasil["totalByte"].as_u64().unwrap_or(0)
                ),
            );
            Reply::ok_json(hasil)
        }
        // ---- gaya v1.94 baru: pekerjaan latar + notif persentase ----
        (keep, sampah_aplikasi) => {
            let keep = keep.unwrap_or_default();
            for n in &keep {
                if n.is_empty()
                    || n.len() > 255
                    || n.contains('/')
                    || n.contains('\\')
                    || n == "."
                    || n == ".."
                {
                    return err_reply(&ApiError::bad_request(format!(
                        "Nama item tidak valid: {:?} \u{2014} hanya nama folder/file \
                         langsung di dalam folder data (tanpa / \\\\ atau ..).",
                        n
                    )));
                }
            }
            match crate::cache::mulai(state, keep, sampah_aplikasi.unwrap_or(true)) {
                Ok(()) => Reply::ok_json(json!({ "mulai": true })),
                Err(e) if e == "SEDANG-BERJALAN" => err_reply(&ApiError {
                    status: 409,
                    code: "CacheSedangBerjalan",
                    message: "Pembersihan cache masih berjalan \u{2014} tunggu notif \
                             persentase sampai SELESAI, lalu coba lagi."
                        .into(),
                }),
                Err(e) => err_reply(&ApiError::bad_request(format!(
                    "Gagal memulai pembersihan cache: {}",
                    e
                ))),
            }
        }
    }
}

/// POST /api/otp/config {botToken, chatId, role?} — simpan / nonaktifkan
/// konfigurasi persetujuan Telegram. v1.84/v1.87: HANYA ADMIN (sesi login
/// dengan role "admin", tombol PENGATURAN di menu akun) yang boleh
/// menyimpan — permintaan lain ditolak 403 AdminOnly. Bila fitur SUDAH
/// aktif, SETIAP perubahan (termasuk menonaktifkan) tetap wajib persetujuan
/// yang sudah DISETUJUI lewat tombol Telegram (tanpa input kode —
/// operator tidak bisa mematikan proteksi diam-diam, dan admin pun harus
/// menekan APPROVE pada Telegram-nya sendiri). Pengaturan pertama kali
/// bebas (belum ada yang dilindungi). Pemulihan darurat bila Telegram
/// terkunci: sunting config.json saat aplikasi tertutup.
fn api_otp_config(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct CfgBody {
        #[serde(default, rename = "botToken")]
        bot_token: String,
        #[serde(default, rename = "chatId")]
        chat_id: String,
        #[serde(default)]
        role: String,
    }
    let b: CfgBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    if !b.role.trim().eq_ignore_ascii_case("admin") {
        state.log_line(
            "warn",
            "Perubahan konfigurasi persetujuan DITOLAK: hanya ADMIN yang boleh (tombol PENGATURAN)",
        );
        return err_reply(&ApiError {
            status: 403,
            code: "AdminOnly",
            message: "Pengaturan Telegram hanya dapat diubah oleh ADMIN \u{2014} lewat tombol \
                     PENGATURAN di menu akun (khusus admin)."
                .into(),
        });
    }
    let tok = b.bot_token.trim().to_string();
    let chat = b.chat_id.trim().to_string();
    let aktif = !tok.is_empty() && !chat.is_empty();
    if !aktif && !(tok.is_empty() && chat.is_empty()) {
        return err_reply(&ApiError::bad_request(
            "Token bot dan chat id Telegram harus keduanya terisi (mengaktifkan persetujuan) atau keduanya kosong (menonaktifkan).",
        ));
    }
    if aktif && !tok.contains(':') {
        return err_reply(&ApiError::bad_request(
            "Token bot Telegram tidak valid — bentuknya <angka>:<huruf-angka>, salin utuh dari @BotFather.",
        ));
    }
    // proteksi: mengubah konfigurasi yang SUDAH aktif butuh persetujuan
    // yang sudah DISETUJUI (tombol APPROVE di Telegram — tanpa input kode)
    if state.otp_enabled() {
        let now = crate::timefmt::now_ms();
        if let Err(e) = state.otp.lock().unwrap().ambil_disetujui(now) {
            state.log_line(
                "warn",
                &format!(
                    "Perubahan konfigurasi persetujuan DITOLAK: persetujuan tidak sah ({})",
                    e.code
                ),
            );
            return err_reply(&e);
        }
    }
    state.set_otp_config(&tok, &chat);
    state.log_line(
        "info",
        if aktif {
            "Konfigurasi persetujuan Telegram disimpan — pembaruan oleh OPERATOR kini hanya jalan setelah tombol APPROVE ditekan"
        } else {
            "Konfigurasi persetujuan Telegram DINONAKTIFKAN — pembaruan tidak lagi meminta persetujuan"
        },
    );
    Reply::ok_json(json!({
        "enabled": aktif,
        "botTokenMasked": crate::otp::mask_token(&tok),
        "chatId": chat,
    }))
}

/// POST /api/otp/request {user?, fromVersion?, toVersion?} — v1.87: kirim
/// pesan PERSETUJUAN ber-TOMBOL ke Telegram pemilik: pesan hanya memuat
/// tombol [APPROVE] [REJECT] — TIDAK ADA kode untuk diketik (permintaan
/// pemilik: "UNTUK OTP JANGAN DIBUAT INPUT, BUAT PESAN PADA TELEGRAM HANYA
/// TOMBOL APPROVE/REJECT"). Host lalu menunggu tombol ditekan lewat
/// thread polling getUpdates; frontend memantau /api/otp/status.
/// Jeda anti-spam 30 detik; persetujuan berlaku 5 menit, sekali pakai.
/// Bila pengiriman Telegram gagal, permintaan DIBATALKAN.
fn api_otp_request(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct ReqBody {
        #[serde(default)]
        user: String,
        #[serde(default, rename = "fromVersion")]
        from_version: String,
        #[serde(default, rename = "toVersion")]
        to_version: String,
    }
    let b: ReqBody = parse_body(body).unwrap_or_default();
    let (tok, chat) = {
        let cfg = state.cfg.lock().unwrap().clone();
        (
            cfg.otp_bot_token.trim().to_string(),
            cfg.otp_chat_id.trim().to_string(),
        )
    };
    if tok.is_empty() || chat.is_empty() {
        return err_reply(&ApiError::bad_request(
            "Persetujuan Telegram belum dikonfigurasi \u{2014} admin membuka tombol PENGATURAN (khusus admin, menu akun) dan mengisi token bot + chat id terlebih dulu.",
        ));
    }
    let now = crate::timefmt::now_ms();
    let interval = env_u64("BLI_OTP_TEST_INTERVAL_MS", crate::otp::OTP_MIN_INTERVAL_MS);
    // mode uji otomatis (CI): id permintaan deterministik, tanpa jaringan
    // Telegram — tombol ditekan lewat /api/otp/test-keputusan.
    let kode_uji = std::env::var("BLI_OTP_TEST_CODE")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let id = if let Some(k) = kode_uji.clone() { k } else { crate::otp::generate_id() };
    if let Err(e) = state.otp.lock().unwrap().issue_dengan_id(id.clone(), now, interval) {
        return err_reply(&e);
    }
    if kode_uji.is_some() {
        state
            .log_line("info", "Permintaan persetujuan terbit (MODE UJI otomatis — tanpa kirim Telegram, tombol via /api/otp/test-keputusan)");
        return Reply::ok_json(json!({
            "ok": true,
            "via": "test",
            "sentTo": chat,
            "requestId": id,
            "expiresInSeconds": crate::otp::OTP_TTL_MS / 1000,
        }));
    }
    let pesan = crate::otp::pesan_persetujuan(&b.user, &b.from_version, &b.to_version);
    match crate::otp::send_telegram_persetujuan(&tok, &chat, &pesan, &id) {
        Ok((chat_dari_telegram, message_id)) => {
            {
                let mut s = state.otp.lock().unwrap();
                s.set_telegram_info(&chat_dari_telegram, message_id);
            }
            // thread latar: tunggu tombol APPROVE/REJECT ditekan pemilik
            {
                let otp_arc = state.otp.clone();
                let tok2 = tok.clone();
                let id2 = id.clone();
                std::thread::spawn(move || {
                    crate::otp::poll_persetujuan(tok2, otp_arc, id2);
                });
            }
            let pemohon = if b.user.is_empty() { "?" } else { &b.user };
            state.log_line(
                "info",
                &format!(
                    "Pesan persetujuan ber-tombol APPROVE/REJECT dikirim ke Telegram chat {} (permintaan oleh {}) — menunggu tombol ditekan",
                    chat, pemohon
                ),
            );
            Reply::ok_json(json!({
                "ok": true,
                "via": "telegram",
                "sentTo": chat,
                "requestId": id,
                "expiresInSeconds": crate::otp::OTP_TTL_MS / 1000,
            }))
        }
        Err(e) => {
            state.otp.lock().unwrap().clear();
            state.log_line("error", &format!("Gagal kirim pesan persetujuan ke Telegram: {}", e));
            err_reply(&ApiError {
                status: 502,
                code: "OtpSendFailed",
                message: format!(
                    "Pesan persetujuan gagal terkirim ke Telegram: {}. Periksa token bot / chat id / koneksi internet.",
                    e
                ),
            })
        }
    }
}

/// POST /api/otp/test-keputusan {keputusan:"approve"|"reject"} — v1.87:
/// tekan tombol APPROVE/REJECT dari sisi UJI (CI). Endpoint ini HANYA
/// aktif bila aplikasi berjalan dengan BLI_OTP_TEST_CODE (mode uji
/// otomatis) — di produksi selalu 404. Jalur yang sama persis dengan
/// tombol Telegram asli (OtpStore::tekan_tombol).
fn api_otp_test_keputusan(state: &AppState, body: &[u8]) -> Reply {
    if std::env::var("BLI_OTP_TEST_CODE").unwrap_or_default().trim().is_empty() {
        return Reply::Json(
            404,
            json!({ "error": "Endpoint tidak dikenal", "code": "UnknownError" }),
        );
    }
    #[derive(Deserialize, Default)]
    struct PutusanBody {
        #[serde(default)]
        keputusan: String,
    }
    let b: PutusanBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let setuju = match b.keputusan.trim().to_ascii_lowercase().as_str() {
        "approve" | "setuju" => true,
        "reject" | "tolak" => false,
        lain => {
            return err_reply(&ApiError::bad_request(format!(
                "keputusan harus 'approve' atau 'reject' — dapat '{}'",
                lain
            )))
        }
    };
    let now = crate::timefmt::now_ms();
    let hasil = {
        let mut s = state.otp.lock().unwrap();
        let id = match s.id_aktif() {
            Some(i) => i,
            None => {
                return err_reply(&ApiError {
                    status: 404,
                    code: "OtpRequired",
                    message: "Belum ada permintaan persetujuan aktif.".into(),
                })
            }
        };
        s.tekan_tombol(&id, setuju, now)
    };
    match hasil {
        Ok(_) => {
            let st = state.otp.lock().unwrap().status(now);
            state.log_line(
                "info",
                &format!(
                    "(MODE UJI) tombol {} ditekan — status persetujuan: {}",
                    if setuju { "APPROVE" } else { "REJECT" },
                    st.unwrap_or("-")
                ),
            );
            Reply::ok_json(json!({ "ok": true, "status": st }))
        }
        Err(e) => err_reply(&e),
    }
}

/// POST /api/otp/test {role?} — kirim pesan uji ke chat Telegram tujuan
/// (memastikan token bot & chat id benar SEBELUM berpegang padanya untuk
/// persetujuan pembaruan). Tidak menerbitkan permintaan. v1.84: HANYA ADMIN.
fn api_otp_test(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct TestBody {
        #[serde(default)]
        role: String,
    }
    let b: TestBody = parse_body(body).unwrap_or_default();
    if !b.role.trim().eq_ignore_ascii_case("admin") {
        state.log_line("warn", "Uji kirim Telegram OTP DITOLAK: hanya ADMIN");
        return err_reply(&ApiError {
            status: 403,
            code: "AdminOnly",
            message: "Uji kirim hanya dapat dilakukan oleh ADMIN dari tombol PENGATURAN."
                .into(),
        });
    }
    let (tok, chat) = {
        let cfg = state.cfg.lock().unwrap().clone();
        (
            cfg.otp_bot_token.trim().to_string(),
            cfg.otp_chat_id.trim().to_string(),
        )
    };
    if tok.is_empty() || chat.is_empty() {
        return err_reply(&ApiError::bad_request(
            "Isi lalu simpan token bot + chat id Telegram dulu.",
        ));
    }
    let pesan = "Tes koneksi OTP \u{2014} Bli (NPB NYELL): pengaturan Telegram BENAR. \
                 Kode OTP persetujuan pembaruan akan dikirim ke chat ini.";
    match crate::otp::send_telegram(&tok, &chat, pesan) {
        Ok(()) => {
            state.log_line("info", "Uji kirim Telegram OTP BERHASIL");
            Reply::ok_json(json!({ "ok": true }))
        }
        Err(e) => {
            state.log_line("error", &format!("Uji kirim Telegram OTP gagal: {}", e));
            err_reply(&ApiError {
                status: 502,
                code: "OtpSendFailed",
                message: e,
            })
        }
    }
}

/// v1.86/v1.87: POST /api/deteksi/status {paksa?} — status APLIKASI
/// PENDUKUNG yang dibutuhkan program. v1.87: daftar disesuaikan dengan
/// yang DIPAKAI repo (WebView2 Runtime WAJIB, Rust/cargo, Git — Node.js
/// dihapus: repo tidak memakainya). v1.88: + Visual C++ Redistributable
/// (x64) — penyedia VCRUNTIME140.dll (laporan pengguna: galat sistem
/// "VCRUNTIME140.dll was not found" di PC tanpa pendukung; sejak v1.88
/// exe CRT-statis sehingga item ini opsional). Deteksi hanya berjalan SEKALI per
/// versi aplikasi; hasilnya TERSIMPAN di komputer (deteksi.json di
/// sebelah config.json). paksa=true memeriksa ulang (tombol CEK ULANG).
/// v1.87 BARU: bila deteksi BARU menemukan alat yang belum terpasang,
/// host OTOMATIS MENYALAKAN PEMASANGAN OTOMATIS di thread latar (hanya
/// Windows — lihat deteksi::mulai_pemasangan_otomatis); frontend memantau
/// lewat field `memasang`.
/// v1.99: (a) pemasangan otomatis kini dinyalakan SETIAP pembacaan
/// status untuk alat yang kurang (dulu hanya saat deteksi baru — akar
/// masalah "install paksa tidak mau menginstal otomatis"); (b) respons
/// memuat `kurangBaru` — id alat yang KURANG dan belum pernah
/// dilaporkan; HANYA ini yang membuat spanduk tampil (riwayat
/// dilaporkan tersimpan di deteksi.json dan DIBAWA LINTAS PEMBARUAN
/// APLIKASI — notifikasi tidak muncul terus setiap update lagi;
/// frontend menandai lewat /api/deteksi/ack).
/// Balasan: {ok, lengkap, baru, versiApp, waktu,
/// alat:[{id,nama,ada,versi,wajib,keterangan}], kurangBaru:[id],
/// pasangOtomatis, memasang:{id:{status,pesan,waktu}}}.
fn api_deteksi_status(state: &std::sync::Arc<AppState>, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct DeteksiBody {
        #[serde(default)]
        paksa: bool,
    }
    let b: DeteksiBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let (hasil, baru, kurang_baru) = crate::deteksi::cek(state, b.paksa);
    // v1.99: pemasangan otomatis dinyalakan SETIAP KALI status dibaca
    // (dulu hanya saat deteksi BARU — itulah sebabnya alat yang kurang
    // tidak pernah dipasang otomatis lagi setelah hasil tersimpan).
    // Jeda backoff setelah gagal dijaga di dalam mulai_pemasangan_otomatis
    // (di luar Windows / keran darurat BLI_DETEKSI_PASANG_OFF: senyap).
    crate::deteksi::mulai_pemasangan_otomatis(state, &hasil);
    let ok = hasil.semua_wajib_ada();
    let lengkap = hasil.semua_ada();
    let sedang_pasang = {
        let p = state.pasang.lock().unwrap();
        !p.is_empty()
    };
    state.log_line(
        "info",
        &format!(
            "Deteksi aplikasi pendukung ({}): {} alat (WebView2 wajib; VC++ Redist, Rust, Git opsional), wajib lengkap: {}, semua lengkap: {}{}{}",
            if baru { "baru saja dijalankan" } else { "dari simpanan komputer" },
            hasil.alat.len(),
            ok,
            lengkap,
            if !kurang_baru.is_empty() {
                format!(" — alat KURANG belum pernah dilaporkan: {:?} (notif tampil sekali)", kurang_baru)
            } else {
                String::new()
            },
            if sedang_pasang { " — pemasangan otomatis sedang berjalan" } else { "" }
        ),
    );
    let alat: Vec<serde_json::Value> = hasil
        .alat
        .iter()
        .map(|a| {
            json!({
                "id": a.id, "nama": a.nama, "ada": a.ada, "versi": a.versi,
                "wajib": a.wajib, "keterangan": a.keterangan
            })
        })
        .collect();
    let memasang: serde_json::Map<String, serde_json::Value> = {
        let p = state.pasang.lock().unwrap();
        p.iter()
            .map(|(id, info)| {
                (
                    id.clone(),
                    json!({
                        "status": info.status,
                        "pesan": info.pesan,
                        "waktu": info.waktu
                    }),
                )
            })
            .collect()
    };
    Reply::ok_json(json!({
        "ok": ok,
        "lengkap": lengkap,
        "baru": baru,
        "versiApp": hasil.versi_app,
        "waktu": hasil.waktu,
        "alat": alat,
        "kurangBaru": kurang_baru,
        "pasangOtomatis": crate::deteksi::pasang_diwindows()
            && crate::deteksi::pasang_otomatis_aktif(),
        "memasang": serde_json::Value::Object(memasang),
    }))
}

/// v1.99: POST /api/deteksi/ack {ids:[...]} — tandai alat yang kurang
/// SUDAH DILAPORKAN ke pengguna (frontend memanggil ini tepat setelah
/// spanduk notifikasi tampil). Tersimpan ke deteksi.json (bertahan
/// lintas pembaruan aplikasi) — spanduk tidak muncul lagi untuk alat
/// yang sama sampai ada alat BARU yang kurang / alat terpasang lalu
/// hilang lagi. Id tak dikenal diam-diam diabaikan.
fn api_deteksi_ack(state: &std::sync::Arc<AppState>, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct AckBody {
        #[serde(default)]
        ids: Vec<String>,
    }
    let b: AckBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let bersih: Vec<String> = b
        .ids
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let jumlah = bersih.len();
    crate::deteksi::tandai_dilaporkan(state, &bersih);
    state.log_line(
        "info",
        &format!("Notifikasi deteksi ditandai sudah dibaca: {} id", jumlah),
    );
    Reply::ok_json(json!({ "ok": true, "jumlah": jumlah }))
}

/// v1.87: POST /api/deteksi/pasang {id} — nyalakan ULANG pemasangan
/// otomatis satu alat (tombol COBA PASANG LAGI pada notifikasi deteksi
/// bila pemasangan otomatis pertama gagal). Di luar Windows ditolak
/// dengan pesan jelas (pemasangan otomatis hanya didukung di Windows).
fn api_deteksi_pasang(state: &std::sync::Arc<AppState>, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct PasangBody {
        #[serde(default)]
        id: String,
    }
    let b: PasangBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    let id = b.id.trim().to_string();
    if !matches!(id.as_str(), "webview2" | "vcredist" | "rust" | "git") {
        return err_reply(&ApiError::bad_request(format!(
            "Alat '{}' tidak dikenal — gunakan webview2 / vcredist / rust / git.",
            id
        )));
    }
    if !crate::deteksi::pasang_diwindows() {
        return err_reply(&ApiError {
            status: 400,
            code: "PasangWindowsSaja",
            message: "Pemasangan otomatis hanya didukung di Windows \u{2014} di sistem \
                     ini pasang manual (WebView2: developer.microsoft.com; Visual \
                     C++: aka.ms/vs/17/release/vc_redist.x64.exe; Rust: rustup.rs; \
                     Git: git-scm.com)."
                .into(),
        });
    }
    if !crate::deteksi::pasang_otomatis_aktif() {
        return err_reply(&ApiError::bad_request(
            "Pemasangan otomatis dimatikan lewat BLI_DETEKSI_PASANG_OFF \u{2014} pasang manual bila diperlukan.",
        ));
    }
    let mulai = crate::deteksi::mulai_pemasangan_alat(state, &id);
    Reply::ok_json(json!({
        "ok": true,
        "mulai": mulai,
        "pesan": if mulai {
            format!("Pemasangan otomatis {} dinyalakan — pantau notifikasi.", crate::deteksi::nama_alat(&id))
        } else {
            format!("{} sudah dipasang / sedang dipasang \u{2014} tidak diulang.", crate::deteksi::nama_alat(&id))
        },
    }))
}

fn api_rollback(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize, Default)]
    struct RbBody {
        #[serde(default)]
        name: String,
    }
    let b: RbBody = match parse_body(body) {
        Ok(b) => b,
        Err(e) => return err_reply(&e),
    };
    match update::rollback(state, &b.name) {
        Ok(()) => {
            state.log_line("info", &format!("Rollback ke '{}' selesai", b.name));
            Reply::ok_json(json!({}))
        }
        Err(e) => err_reply(&e),
    }
}

fn api_restart(state: &AppState) -> Reply {
    state.log_line("info", "Aplikasi diminta mulai ulang (restart)");
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            match std::process::Command::new(exe).arg("--takeover").spawn() {
                Ok(_) => {
                    // beri waktu balasan HTTP terkirim, lalu tutup aplikasi
                    std::thread::spawn(|| {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        std::process::exit(0);
                    });
                }
                Err(e) => {
                    state.log_line("error", &format!("Gagal memulai ulang: {}", e));
                    return err_reply(&ApiError::internal(format!(
                        "Gagal memulai ulang aplikasi: {}",
                        e
                    )));
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        state.log_line("info", "(mode uji) restart diabaikan");
    }
    Reply::ok_json(json!({}))
}

/// POST /api/convert/line00 — mesin CONVERT LINE00 native (v1.77).
/// Menerima teks CSV input + tanggal, memproses 14 langkah di Rust, lalu
/// menulis hasil (BOM UTF-8 + CRLF) langsung ke folder data utama.
/// Bila folder yang dipilih halaman bukan folder utama host (atau belum
/// ada), balas {"fallback":true} supaya halaman memakai mesin JS-nya.
/// Waktu HARI INI (UTC) "YYYYMMDD" — dipakai validasi tanggal file MSTXHG
/// (ala kkso.prg IF XTG#DATE()); basis UTC seperti CI.
fn today_ymd_utc() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    crate::jsutil::ms_to_ymd(ms)
}

/// POST /api/kkso/process — mesin native KKSO (v1.78, port 1:1 dari mesin JS).
/// Berbeda dari line00: TIDAK menulis ke folder data (laporan disajikan ke
/// halaman, penulisan tetap oleh saveOutputs JS) sehingga tidak ada syarat
/// folder utama / fallback — host lama (exe tanpa endpoint) cukup balas 404.
fn api_kkso_process(_state: &AppState, body: &[u8]) -> Reply {
    let v: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            return err_reply(&ApiError::bad_request(format!(
                "Parameter kkso tidak valid: {}",
                e
            )))
        }
    };
    let today = today_ymd_utc();
    let inp = match crate::kkso::input_from_value(&v, &today) {
        Ok(i) => i,
        Err(m) => return err_reply(&ApiError::bad_request(m)),
    };
    match crate::kkso::kkso_run(&inp) {
        Ok(out) => Reply::ok_json(json!({ "log": out.log, "result": out.to_value() })),
        Err(e) => Reply::Json(
            400,
            json!({ "error": e.message, "code": "KksoError", "log": e.log }),
        ),
    }
}

/// POST /api/dpddup/process — mesin native MONITORING ID DPD DOUBLE (v1.78).
fn api_dpddup_process(_state: &AppState, body: &[u8]) -> Reply {
    let v: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            return err_reply(&ApiError::bad_request(format!(
                "Parameter dpddup tidak valid: {}",
                e
            )))
        }
    };
    let (text, name) = match crate::dpddup::input_from_value(&v) {
        Ok(t) => t,
        Err(m) => return err_reply(&ApiError::bad_request(m)),
    };
    match crate::dpddup::dd_process(&text, &name) {
        Ok(out) => Reply::ok_json(json!({ "log": [], "result": out.to_value() })),
        Err(e) => Reply::Json(400, json!({ "error": e, "code": "DpddupError", "log": [] })),
    }
}

/// POST /api/expdate/process — mesin native EXPDATE (v1.78).
fn api_expdate_process(_state: &AppState, body: &[u8]) -> Reply {
    let v: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            return err_reply(&ApiError::bad_request(format!(
                "Parameter expdate tidak valid: {}",
                e
            )))
        }
    };
    let inp = match crate::expdate::input_from_value(&v) {
        Ok(i) => i,
        Err(m) => return err_reply(&ApiError::bad_request(m)),
    };
    match crate::expdate::exp_run(&inp) {
        Ok(out) => Reply::ok_json(json!({ "log": out.log, "result": out.to_value() })),
        Err(e) => Reply::Json(
            400,
            json!({ "error": e.message, "code": "ExpdateError", "log": e.log }),
        ),
    }
}

/// POST /api/itb/process — mesin native ITEM TIDAK BERGERAK (v1.90).
/// Input: trnh1/trnh2/masterdc ({kind:"csv",text} | {kind:"dbf",b64}) +
/// ketplu (teks CSV). Keluaran: log + result {mainCsv, historyCsv, nStuck,
/// infoTgl, stats}. Mesin HANYA ada di host (Rust) — sesuai permintaan
/// pengguna fitur ini ditulis murni Rust, halaman tidak memakai mesin JS.
fn api_itb_process(_state: &AppState, body: &[u8]) -> Reply {
    let v: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            return err_reply(&ApiError::bad_request(format!(
                "Parameter item tidak bergerak tidak valid: {}",
                e
            )))
        }
    };
    let inp = match crate::itb::input_from_value(&v) {
        Ok(i) => i,
        Err(m) => return err_reply(&ApiError::bad_request(m)),
    };
    match crate::itb::itb_run(&inp) {
        Ok(out) => Reply::ok_json(json!({ "log": out.log, "result": out.to_value() })),
        Err(e) => Reply::Json(
            400,
            json!({ "error": e.message, "code": "ItbError", "log": e.log }),
        ),
    }
}

fn api_convert_line00(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize)]
    struct ConvFile {
        name: String,
        text: String,
    }
    #[derive(Deserialize)]
    struct ConvBody {
        minor: ConvFile,
        lpp: ConvFile,
        hrgbeli: ConvFile,
        #[serde(default, rename = "pluline00Text")]
        pluline00_text: Option<String>,
        #[serde(default, rename = "ketpluText")]
        ketplu_text: Option<String>,
        tanggal: String,
        #[serde(default, rename = "folderName")]
        folder_name: String,
    }
    let b: ConvBody = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            return err_reply(&ApiError::bad_request(format!(
                "Parameter convert tidak valid: {}",
                e
            )))
        }
    };

    // folder utama harus ada dan cocok dengan yang dipilih halaman
    let main = match state.resolve_root("main") {
        Ok(p) => p,
        Err(_) => return Reply::ok_json(json!({ "fallback": true })),
    };
    if b.folder_name != folder_display_name(&main) {
        return Reply::ok_json(json!({ "fallback": true }));
    }

    let tanggal = match crate::convert::parse_tanggal(&b.tanggal) {
        Some(t) => t,
        None => {
            return err_reply(&ApiError::bad_request(
                "Tanggal tidak valid (format DD/MM/YYYY)",
            ))
        }
    };

    let inp = crate::convert::Line00Input {
        minor: crate::convert::NamedText {
            name: b.minor.name,
            text: b.minor.text,
        },
        lpp: crate::convert::NamedText {
            name: b.lpp.name,
            text: b.lpp.text,
        },
        hrgbeli: crate::convert::NamedText {
            name: b.hrgbeli.name,
            text: b.hrgbeli.text,
        },
        pluline00_text: b.pluline00_text,
        ketplu_text: b.ketplu_text,
        tanggal,
        base_label: format!("[{}]", b.folder_name),
    };

    let mut out = match crate::convert::process_line00(&inp) {
        Ok(o) => o,
        Err(e) => {
            return Reply::Json(
                400,
                json!({ "error": e.message.clone(), "code": "ConvertError", "log": e.log }),
            )
        }
    };

    // tulis hasil: BOM UTF-8 + isi (isi sudah CRLF) — sama dengan
    // saveOutputs JS (withBom + teks)
    let mut written: Vec<String> = Vec::new();
    let mut failed: Vec<(String, String)> = Vec::new();
    for f in &out.files {
        let disp = format!("{}\\{}", inp.base_label, f.rel_path.replace('/', "\\"));
        let rel = match sanitize_rel_path(&f.rel_path) {
            Ok(r) => r,
            Err(e) => {
                failed.push((f.name.clone(), e.message.clone()));
                out.log.push(format!("   \u{2717} GAGAL simpan {} ({})", disp, e.message));
                continue;
            }
        };
        let full = main.join(&rel);
        if let Some(parent) = full.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                let msg = io_err(e, "menyiapkan folder tujuan").message;
                failed.push((f.name.clone(), msg.clone()));
                out.log.push(format!("   \u{2717} GAGAL simpan {} ({})", disp, msg));
                continue;
            }
        }
        let mut bytes: Vec<u8> = "\u{FEFF}".as_bytes().to_vec();
        bytes.extend_from_slice(f.data.as_bytes());
        match std::fs::write(&full, &bytes) {
            Ok(()) => {
                written.push(disp.clone());
                out.log.push(format!("   \u{2713} Tersimpan: {}", disp));
            }
            Err(e) => {
                let msg = io_err(e, &format!("menulis '{}'", f.rel_path)).message;
                failed.push((f.name.clone(), msg.clone()));
                out.log.push(format!("   \u{2717} GAGAL simpan {} ({})", disp, msg));
            }
        }
    }

    if !failed.is_empty() {
        let daftar: Vec<String> = failed.iter().map(|(n, _)| n.clone()).collect();
        return Reply::Json(
            500,
            json!({
                "error": format!(
                    "{} file gagal disimpan ke folder data: {}. Cek log untuk penyebabnya.",
                    failed.len(),
                    daftar.join(", ")
                ),
                "code": "ConvertError",
                "log": out.log,
            }),
        );
    }

    out.result.saved.written = written;
    Reply::ok_json(json!({
        "ok": true,
        "log": out.log,
        "result": serde_json::to_value(&out.result).unwrap_or(serde_json::Value::Null),
    }))
}

/// POST /api/convert/perubahan — mesin native PERUBAHAN FRAC/KDSB/MINOR (v1.80).
/// Port 1:1 dari api.processPerubahan JS. Membaca prdDD.csv dari folder output
/// utama (mode AUTO YYBLN) atau folder SUMBER pilihan pengguna (mode CUSTOM,
/// v1.89: root "custom<N>" hasil tombol PILIH FOLDER — kunci dikirim halaman
/// sebagai customRootKey; tanpa kunci yang sah balas {"fallback":true} supaya
/// halaman memakai mesin JS-nya), menulis tabel data\*.csv ber-BOM +
/// Perubahan *.csv ber-BOM (History_*.xlsx ZIP STORE sudah ditulis MESIN
/// secara STREAMING saat proses — v2.2, tidak lagi melewati endpoint)
/// langsung ke folder data utama. Bila folder yang dipilih halaman bukan
/// folder utama host (atau belum ada), juga balas {"fallback":true}.
fn api_convert_perubahan(state: &AppState, body: &[u8]) -> Reply {
    #[derive(Deserialize)]
    struct PerBody {
        #[serde(rename = "modKey")]
        mod_key: String,
        tanggal: String,
        #[serde(rename = "folderName", default)]
        folder_name: String,
        #[serde(rename = "folderMode", default)]
        folder_mode: String,
        #[serde(rename = "customRoot", default)]
        custom_root: String,
        #[serde(rename = "customRootKey", default)]
        custom_root_key: Option<String>,
        #[serde(rename = "minorText", default)]
        minor_text: Option<String>,
        #[serde(rename = "minorName", default)]
        minor_name: Option<String>,
        #[serde(rename = "sumberDesc", default)]
        sumber_desc: std::collections::BTreeMap<String, String>,
        #[serde(rename = "sumberQty", default)]
        sumber_qty: std::collections::BTreeMap<String, String>,
        #[serde(rename = "sumberLoaded", default)]
        sumber_loaded: bool,
    }
    let b: PerBody = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            return err_reply(&ApiError::bad_request(format!(
                "Parameter perubahan tidak valid: {}",
                e
            )))
        }
    };

    // folder utama harus ada dan cocok dengan yang dipilih halaman
    let main = match state.resolve_root("main") {
        Ok(p) => p,
        Err(_) => return Reply::ok_json(json!({ "fallback": true })),
    };
    if b.folder_name != folder_display_name(&main) {
        return Reply::ok_json(json!({ "fallback": true }));
    }
    // v1.89: mode CUSTOM — folder sumber pilihan pengguna (root "custom<N>").
    // Kunci divalidasi formatnya (custom<angka>) lalu di-resolve; kunci tidak
    // sah / tak terdaftar -> fallback ke mesin JS (halaman membaca lewat
    // jembatan fs, akurat sama — bukan error).
    let custom_base: Option<PathBuf> = match b.custom_root_key.as_deref() {
        Some(k) if crate::state::is_custom_root_key(k) => state.resolve_root(k).ok(),
        _ => None,
    };
    if b.folder_mode == "custom" && custom_base.is_none() {
        return Reply::ok_json(json!({ "fallback": true }));
    }
    // folder aplikasi (dipakai mesin hanya pada mode custom pra-v1.89;
    // mode auto membaca main\output\YYBLN dan tidak menyentuh root ini)
    let src_dir = match (b.folder_mode.as_str(), &custom_base) {
        ("custom", Some(p)) => p.clone(),
        _ => state.resolve_root("src").unwrap_or_else(|_| state.app_dir.clone()),
    };

    let tanggal = match crate::convert::parse_tanggal(&b.tanggal) {
        Some(t) => t,
        None => {
            return err_reply(&ApiError::bad_request(
                "Tanggal tidak valid (format DD/MM/YYYY)",
            ))
        }
    };

    let inp = crate::perubahan::PerubahanInput {
        mod_key: b.mod_key,
        tanggal,
        main: &main,
        src: &src_dir,
        main_display: folder_display_name(&main).to_string(),
        folder_mode: if b.folder_mode.is_empty() { "auto".to_string() } else { b.folder_mode },
        custom_root: b.custom_root,
        minor_text: b.minor_text,
        minor_name: b.minor_name,
        sumber_desc: b.sumber_desc,
        sumber_qty: b.sumber_qty,
        sumber_loaded: b.sumber_loaded,
    };

    let out = match crate::perubahan::run(&inp) {
        Ok(o) => o,
        Err(e) => {
            return Reply::Json(
                400,
                json!({ "error": e.message, "code": "PerubahanError", "log": e.log }),
            )
        }
    };

    // tulis hasil: tabel & hasil CSV ber-BOM (sama dengan saveOutputs JS
    // withBom); history XLSX sudah ditulis mesin streaming (v2.2)
    let main = inp.main;
    let mut written: Vec<String> = Vec::new();
    let targets: Vec<(&str, &String, Vec<u8>, bool)> = vec![
        ("tabel", &out.table_path, {
            let mut v = "\u{FEFF}".as_bytes().to_vec();
            v.extend_from_slice(out.table_csv.as_bytes());
            v
        }, false),
        ("hasil", &out.hasil_path, {
            let mut v = "\u{FEFF}".as_bytes().to_vec();
            v.extend_from_slice(out.hasil_csv.as_bytes());
            v
        }, false),
    ];
    for (label, disp, data, _bin) in &targets {
        // disp = "NAMA_MAIN\data\frac.csv" -> rel = data/frac.csv
        let parts: Vec<&str> = disp.split('\\').collect();
        let rel = if parts.len() >= 2 {
            parts[parts.len() - 2..].join("/")
        } else {
            (*disp).replace('\\', "/")
        };
        let rel_path = match crate::paths::sanitize_rel_path(&rel) {
            Ok(r) => r,
            Err(e) => {
                return Reply::Json(
                    500,
                    json!({
                        "error": format!("File {} ({}) gagal disimpan: {}", label, rel, e.message),
                        "code": "PerubahanError",
                        "log": out.log,
                    }),
                )
            }
        };
        let full = main.join(&rel_path);
        if let Some(parent) = full.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return Reply::Json(
                    500,
                    json!({
                        "error": format!("File {} ({}): menyiapkan folder tujuan gagal: {}", label, rel, e),
                        "code": "PerubahanError",
                        "log": out.log,
                    }),
                );
            }
        }
        if let Err(e) = std::fs::write(&full, data) {
            return Reply::Json(
                500,
                json!({
                    "error": format!("File {} ({}): menulis gagal: {}", label, rel, e),
                    "code": "PerubahanError",
                    "log": out.log,
                }),
            );
        }
        written.push((*disp).clone());
    }
    // v2.2: History_*.xlsx tidak lagi melewati endpoint — mesin sudah
    // menulisnya secara STREAMING ke main\output\ saat proses berjalan
    // (dulu: out.xlsx.clone() utuh di memori = pemicu aplikasi close
    // sendiri untuk data besar). Cukup dicatat ke daftar "written".
    written.push(out.history_path.clone());

    Reply::ok_json(json!({
        "ok": true,
        "log": out.log,
        "result": crate::perubahan::result_to_value(&out, &written),
    }))
}

/// Parse query string "a=1&b=2" (nilai ter-encode persen) menjadi peta.
pub fn parse_query(q: &str) -> HashMap<String, String> {
    use percent_encoding::percent_decode_str;
    let mut map = HashMap::new();
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let k = percent_decode_str(k).decode_utf8_lossy().to_string();
        let v = percent_decode_str(v).decode_utf8_lossy().to_string();
        map.insert(k, v);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_query() {
        let q = parse_query("root=main&path=sub%2Ffile%20satu.csv&x=");
        assert_eq!(q.get("root").unwrap(), "main");
        assert_eq!(q.get("path").unwrap(), "sub/file satu.csv");
        assert_eq!(q.get("x").unwrap(), "");
        let q2 = parse_query("");
        assert!(q2.is_empty());
        let q3 = parse_query("novalue");
        assert_eq!(q3.get("novalue").unwrap(), "");
    }
}
