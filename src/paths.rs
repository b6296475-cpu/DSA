// Validasi jalur relatif + tipe kesalahan API.
// Semua jalur dari halaman web harus relatif terhadap "root" (folder data /
// folder aplikasi) — karakter berbahaya ditolak agar file di luar root tidak
// bisa dijangkau.

use std::path::PathBuf;

/// Kesalahan API: status HTTP + kode (dipakai JS sebagai `e.name`) + pesan.
#[derive(Debug)]
pub struct ApiError {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self { status: 404, code: "NotFoundError", message: msg.into() }
    }
    pub fn security(msg: impl Into<String>) -> Self {
        Self { status: 403, code: "SecurityError", message: msg.into() }
    }
    pub fn type_mismatch(msg: impl Into<String>) -> Self {
        Self { status: 409, code: "TypeMismatchError", message: msg.into() }
    }
    pub fn invalid_modification(msg: impl Into<String>) -> Self {
        Self { status: 409, code: "InvalidModificationError", message: msg.into() }
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self { status: 400, code: "InvalidParametersError", message: msg.into() }
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self { status: 500, code: "UnknownError", message: msg.into() }
    }
}

/// Ubah kesalahan IO menjadi ApiError dengan pesan yang jelas.
pub fn io_err(e: std::io::Error, ctx: &str) -> ApiError {
    match e.kind() {
        std::io::ErrorKind::NotFound => {
            ApiError::not_found(format!("{}: tidak ditemukan", ctx))
        }
        std::io::ErrorKind::PermissionDenied => {
            ApiError::security(format!("{}: tidak punya izin", ctx))
        }
        _ => ApiError::internal(format!("{}: {}", ctx, e)),
    }
}

/// Normalisasi jalur relatif dari halaman web.
/// - `\` diubah menjadi `/`
/// - segmen kosong dan `.` dibuang
/// - `..` dan `:` ditolak (keamanan)
/// - hasil: jalur relatif bersih (boleh kosong = root itu sendiri)
pub fn sanitize_rel_path(raw: &str) -> Result<PathBuf, ApiError> {
    let normalized = raw.replace('\\', "/");
    if normalized.contains(':') {
        return Err(ApiError::security(format!(
            "Jalur tidak boleh mengandung karakter ':' ({})",
            raw
        )));
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(ApiError::security(
                "Jalur tidak boleh mengandung '..'".to_string(),
            ));
        }
        parts.push(seg);
    }
    Ok(PathBuf::from(parts.join("/")))
}

/// Validasi satu nama berkas/folder (untuk nama cadangan dari endpoint
/// rollback) — tanpa pemisah jalur, tanpa `..`.
pub fn sanitize_name(name: &str) -> Result<(), ApiError> {
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.contains('\0');
    if bad {
        return Err(ApiError::bad_request("Nama tidak valid"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(raw: &str) -> Result<String, ()> {
        sanitize_rel_path(raw).map(|p| p.to_string_lossy().to_string()).map_err(|_| ())
    }

    #[test]
    fn test_sanitize_ok() {
        assert_eq!(s("a/b/c.txt").unwrap(), "a/b/c.txt");
        assert_eq!(s("a\\b\\c.txt").unwrap(), "a/b/c.txt");
        assert_eq!(s("/abs/path").unwrap(), "abs/path");
        assert_eq!(s("a//b").unwrap(), "a/b");
        assert_eq!(s("./a/./b").unwrap(), "a/b");
        assert_eq!(s("").unwrap(), "");
        assert_eq!(s("file berjudul spasi.csv").unwrap(), "file berjudul spasi.csv");
        assert_eq!(s("folder/nilai-2024.json").unwrap(), "folder/nilai-2024.json");
    }

    #[test]
    fn test_sanitize_rejected() {
        assert!(s("../x").is_err());
        assert!(s("a/../x").is_err());
        assert!(s("a/..").is_err());
        assert!(s("C:\\Windows").is_err());
        assert!(s("a:b/c").is_err());
        assert!(s("..\\..\\x").is_err());
    }

    #[test]
    fn test_sanitize_name() {
        assert!(sanitize_name("app-20251222-v1-71").is_ok());
        assert!(sanitize_name("..").is_err());
        assert!(sanitize_name("a/b").is_err());
        assert!(sanitize_name("a\\b").is_err());
        assert!(sanitize_name("").is_err());
        assert!(sanitize_name("a:b").is_err());
    }
}
