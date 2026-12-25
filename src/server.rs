// Server HTTP lokal (tiny_http) — hanya 127.0.0.1, beberapa thread pekerja
// agar semua permintaan halaman (file, API, ekspor) berjalan tanpa antre.

use crate::api::{self, Reply};
use crate::state::AppState;
use std::io::Read;
use std::net::TcpListener;
use std::sync::Arc;
use tiny_http::{Header, Response};

const WORKERS: usize = 6;

/// v2.4: jaga RSS jangka panjang di Linux/glibc.
/// Tiap thread pekerja punya arena malloc sendiri; endpoint convert berat
/// (300 ribu PLU -> ratusan MB) yang mendarat di thread berbeda meninggalkan
/// arena "bebas tapi tak dikembalikan OS" -> RSS membengkak LINIER antar
/// proses (terukur 4 run: 0,37 -> 0,75 -> 1,13 -> 1,51 GB). Dua penawar:
///   1. M_ARENA_MAX=2 sejak awal (arena dibagi, bukan digandakan), dan
///   2. malloc_trim(0) setelah tiap permintaan /api/convert/* — halaman
///      bebas di arena dikembalikan ke OS.
/// Di Windows heap proses dibagi semua thread (LFH) sehingga pola ini tidak
/// terjadi; kedua fungsi menjadi no-op di sana.
#[cfg(target_os = "linux")]
mod heap_linux {
    // M_ARENA_MAX (glibc malloc.h) = -8
    const M_ARENA_MAX: i32 = -8;
    extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
        fn malloc_trim(pad: usize) -> i32;
    }
    pub fn pasang_batas_arena() {
        // aman dipanggil sebelum thread lain hidup
        unsafe {
            mallopt(M_ARENA_MAX, 2);
        }
    }
    pub fn trim() {
        unsafe {
            malloc_trim(0);
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod heap_linux {
    pub fn pasang_batas_arena() {}
    pub fn trim() {}
}

/// Jalankan server pada listener yang sudah dibuat. Mengembalikan port.
pub fn start(state: Arc<AppState>, listener: TcpListener) -> std::io::Result<u16> {
    heap_linux::pasang_batas_arena();
    let port = listener.local_addr()?.port();
    let server = tiny_http::Server::from_listener(listener, None)
        .map_err(|e| std::io::Error::other(format!("{}", e)))?;
    let server = Arc::new(server);
    for _ in 0..WORKERS {
        let server = Arc::clone(&server);
        let state = Arc::clone(&state);
        std::thread::spawn(move || loop {
            match server.recv() {
                Ok(req) => handle_request(&state, req),
                Err(_) => break,
            }
        });
    }
    Ok(port)
}

fn handle_request(state: &Arc<AppState>, mut req: tiny_http::Request) {
    let method = req.method().as_str().to_string();
    let raw_url = req.url().to_string();

    let mut token = String::new();
    for h in req.headers() {
        if h.field.equiv("X-NPB-Token") {
            token = h.value.as_str().to_string();
            break;
        }
    }

    // baca isi permintaan (POST/PUT) dengan batas ukuran
    let mut body: Vec<u8> = Vec::new();
    if method == "POST" || method == "PUT" {
        let mut r = req.as_reader().take(api::BODY_LIMIT + 1);
        let _ = r.read_to_end(&mut body);
        if body.len() as u64 > api::BODY_LIMIT {
            let _ = req.respond(too_large());
            return;
        }
    }

    // satu kepanikan di satu endpoint tidak boleh mematikan thread pekerja
    let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        route(state, &method, &raw_url, &token, &body)
    }))
    .unwrap_or_else(|_| {
        Reply::Json(500, serde_json::json!({ "error": "Kesalahan internal", "code": "UnknownError" }))
    });

    let berat = raw_url.starts_with("/api/convert/") || raw_url.starts_with("/api/perubahan");
    let _ = req.respond(build_response(reply));

    // v2.4: endpoint convert memproses data besar (puluhan-ratusan MB);
    // kembalikan halaman heap yang sudah bebas ke OS supaya aplikasi
    // jangka panjang (proses minor berkali-kali) tidak membengkak
    // (no-op di Windows — heap LFH di sana memang dibagi antar thread).
    if berat {
        heap_linux::trim();
    }
}

fn too_large() -> Response<std::io::Cursor<Vec<u8>>> {
    let v = serde_json::json!({ "error": "Isi permintaan terlalu besar", "code": "UnknownError" });
    Response::from_data(serde_json::to_vec(&v).unwrap_or_default())
        .with_status_code(413u16)
        .with_header(content_type("application/json"))
}

fn route(state: &Arc<AppState>, method: &str, raw_url: &str, token: &str, body: &[u8]) -> Reply {
    use percent_encoding::percent_decode_str;
    let (path, query) = match raw_url.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (raw_url.to_string(), String::new()),
    };
    let path = percent_decode_str(&path).decode_utf8_lossy().to_string();

    match (method, path.as_str()) {
        // halaman utama — HTML aktif (versi terpasang / bawaan exe)
        ("GET", "/") | ("GET", "/index.html") | ("GET", "/index.htm") => {
            // v1.76: html aktif dari cache (bawaan/kustom) — satu salin kecil
            // untuk jawaban, tanpa dekompresi/baca ulang per permintaan.
            let html = state.active_html();
            Reply::Raw {
                status: 200,
                data: html.to_vec(),
                content_type: "text/html; charset=utf-8".into(),
                headers: vec![("Cache-Control".into(), "no-store".into())],
            }
        }
        // file statis hasil pembaruan menyeluruh (aset js/css/gambar/dll)
        ("GET", p) if !p.starts_with("/api/") => serve_static(state, p),
        // identifikasi instansi (tanpa token) — dipakai deteksi aplikasi kembar
        ("GET", "/api/ping") => Reply::ok_json(serde_json::json!({ "app": "bli-host" })),
        // fokuskan jendela (tanpa token) — dipakai saat aplikasi dibuka kedua kali
        ("POST", "/api/focus") => {
            focus_window(state);
            Reply::ok_json(serde_json::json!({}))
        }
        _ => {
            if token != state.token {
                return Reply::Json(
                    401,
                    serde_json::json!({ "error": "Token tidak valid", "code": "UnauthorizedError" }),
                );
            }
            api::handle_api(state, method, &path, &query, body)
        }
    }
}

/// Jalur statis yang tidak boleh disajikan ke halaman (berkas sistem host).
/// v1.98: ditambah berkas sumber/kunci repo & folder kode (berlaku bila exe
/// dijalankan dari dalam checkout repo) serta kunci/sertifikat — tidak
/// pernah menjadi aset pembaruan menyeluruh (index.html + js/css/gambar).
fn blocked_static(rel: &str) -> bool {
    let first = rel.split('/').find(|s| !s.is_empty()).unwrap_or("");
    let lower = rel.to_ascii_lowercase();
    let first_l = first.to_ascii_lowercase();
    first_l == "update"
        || first_l == "backup"
        || first_l == ".git"
        || first_l == "dist"
        || first_l == ".cargo"
        || first_l == ".github"
        || first_l == "src"
        || first_l == "tests"
        || first_l == "target"
        || first_l == "cargo.toml"
        || first_l == "cargo.lock"
        || first_l == "build.rs"
        || first_l == ".gitattributes"
        || first_l == ".gitignore"
        || first_l == "push-log.txt"
        || first_l.starts_with(".webview")
        || lower == "error-log.txt"
        || lower == "installed-files.json"
        || lower == "config.json"
        || lower == "test-config.json"
        || lower.ends_with(".exe")
        || lower.ends_with(".dll")
        || lower.ends_with(".tmp")
        || lower.ends_with(".baru")
        || lower.ends_with(".npbtmp")
        || lower.ends_with(".rs")
        || lower.ends_with(".env")
        || lower.ends_with(".pem")
        || lower.ends_with(".key")
        || lower.ends_with(".pfx")
        || lower.ends_with(".p12")
        || lower.ends_with(".crt")
        || lower.ends_with(".csr")
}

/// Tipe isi (MIME) menurut ekstensi file.
fn mime_for(rel: &str) -> &'static str {
    let ext = rel.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "eot" => "application/vnd.ms-fontobject",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "pdf" => "application/pdf",
        "csv" => "text/csv; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// Sajikan file statis dari folder aplikasi (hasil pembaruan menyeluruh).
/// Berkas sistem host (exe/dll/config/log/update/backup) tidak disajikan;
/// jalur tanpa ekstensi yang tidak ada jatuh kembali ke halaman utama (SPA).
fn serve_static(state: &AppState, path: &str) -> Reply {
    use crate::paths::sanitize_rel_path;
    let rel = match sanitize_rel_path(path) {
        Ok(r) => r,
        Err(_) => return Reply::Json(404, serde_json::json!({ "error": "Tidak ditemukan", "code": "NotFoundError" })),
    };
    let rel_str = rel.to_string_lossy().to_string();
    if rel_str.is_empty() || blocked_static(&rel_str) {
        return Reply::Json(404, serde_json::json!({ "error": "Tidak ditemukan", "code": "NotFoundError" }));
    }
    let full = state.app_dir.join(&rel);
    if full.is_file() {
        if let Ok(data) = std::fs::read(&full) {
            return Reply::Raw {
                status: 200,
                data,
                content_type: mime_for(&rel_str).into(),
                headers: vec![("Cache-Control".into(), "no-store".into())],
            };
        }
    }
    // fallback SPA: jalur tanpa ekstensi -> halaman utama
    let has_ext = rel.extension().is_some();
    if !has_ext {
        return Reply::Raw {
            status: 200,
            data: state.active_html().to_vec(),
            content_type: "text/html; charset=utf-8".into(),
            headers: vec![("Cache-Control".into(), "no-store".into())],
        };
    }
    Reply::Json(404, serde_json::json!({ "error": "Tidak ditemukan", "code": "NotFoundError" }))
}

fn focus_window(state: &AppState) {
    #[cfg(windows)]
    {
        if let Ok(guard) = state.proxy.lock() {
            if let Some(proxy) = guard.as_ref() {
                let _ = proxy.send_event(crate::winapp::UserEvent::Focus);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = state;
    }
}

fn content_type(ct: &str) -> Header {
    Header::from_bytes(&b"Content-Type"[..], ct.as_bytes()).expect("header valid")
}

fn build_response(reply: Reply) -> Response<std::io::Cursor<Vec<u8>>> {
    let (status, data, ct, headers) = match reply {
        Reply::Json(s, v) => (
            s,
            serde_json::to_vec(&v).unwrap_or_default(),
            "application/json".to_string(),
            Vec::new(),
        ),
        Reply::Raw { status, data, content_type, headers } => (status, data, content_type, headers),
    };
    let mut resp = Response::from_data(data).with_status_code(status);
    resp = resp.with_header(content_type(&ct));
    // v1.98: header pengaman standar — WebView2 tidak boleh menafsirkan
    // jawaban JSON/bytes sebagai halaman lain (MIME sniffing).
    if let Ok(h) = Header::from_bytes(&b"X-Content-Type-Options"[..], &b"nosniff"[..]) {
        resp = resp.with_header(h);
    }
    for (k, v) in headers {
        if let Ok(h) = Header::from_bytes(k.as_bytes(), v.as_bytes()) {
            resp = resp.with_header(h);
        }
    }
    resp
}
