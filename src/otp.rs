// v1.83 — OTP TELEGRAM UNTUK PERSETUJUAN PEMBARUAN APLIKASI.
//
// Fitur (permintaan pemilik): pembaruan versi aplikasi dilindungi OTP.
// Alur (v1.84 — khusus OPERATOR; admin bebas tanpa OTP): ada pembaruan ->
// operator klik update -> panel OTP meminta kode -> OTP dikirim ke
// Telegram pemilik aplikasi -> kode dimasukkan di panel persetujuan
// -> host memverifikasi -> aplikasi meng-update dirinya sendiri dan mulai
// ulang OTOMATIS (tanpa konfirmasi tambahan).
//
// Desain:
//   - `OtpStore` : satu OTP aktif per host, berlaku 5 menit, sekali pakai,
//                  maks 5 percobaan salah, jeda minimum antar permintaan
//                  kirim (anti-spam). Waktu disuntik (`now_ms`) supaya bisa
//                  diuji unit tanpa jam asli.
//   - `send_telegram` : klien Bot API (ureq + rustls, HTTPS saja).
//   - Penyimpanan konfigurasi (token bot + chat id) ada di config.json
//     (lihat `state::StoredConfig::otp_bot_token` / `otp_chat_id`).
//
// PENTING: OTP melindungi endpoint PEMASANGAN pembaruan (/api/update/apply)
// saat fitur aktif. Rollback TIDAK digerbangi OTP — itu jalur pemulihan
// darurat bila pembaruan bermasalah (mengunci pemulihan di balik Telegram
// bisa membuat aplikasi tak bisa diselamatkan saat Telegram tidak terjangkau).
//
// Hanya untuk uji otomatis (CI): variabel lingkungan
//   BLI_OTP_TEST_CODE         -> /api/otp/request memakai kode ini dan TIDAK
//                                mengirim ke Telegram (balasan via:"test")
//   BLI_OTP_TEST_INTERVAL_MS   -> mengganti jeda minimum antar permintaan
// Kedua env tidak terpasang saat aplikasi dijalankan normal (harus diset
// sebelum exe dinyalakan), jadi tidak melemahkan keamanan produksi.

use crate::paths::ApiError;
use std::time::Duration;

/// Masa berlaku OTP: 5 menit.
pub const OTP_TTL_MS: u64 = 5 * 60_000;
/// Maksimum percobaan verifikasi salah sebelum OTP dibatalkan.
pub const OTP_MAX_ATTEMPT: u32 = 5;
/// Jeda minimum antar permintaan kirim OTP (anti-spam).
pub const OTP_MIN_INTERVAL_MS: u64 = 30_000;

/// Satu OTP aktif (disimpan di memori host — bukan di file).
#[derive(Debug, Clone)]
struct OtpEntry {
    code: String,
    expires_at_ms: u64,
    attempts: u32,
}

/// Penyimpan OTP: paling banyak SATU kode aktif per host.
pub struct OtpStore {
    entry: Option<OtpEntry>,
    last_request_ms: u64,
}

impl Default for OtpStore {
    fn default() -> Self {
        Self::new()
    }
}

impl OtpStore {
    pub fn new() -> Self {
        OtpStore { entry: None, last_request_ms: 0 }
    }

    /// Terbitkan kode OTP acak (lihat `issue_dengan_kode`).
    pub fn issue(&mut self, now_ms: u64, interval_ms: u64) -> Result<String, ApiError> {
        self.issue_dengan_kode(generate_code(), now_ms, interval_ms)
    }

    /// Terbitkan OTP dengan kode tertentu (dipakai mode uji otomatis CI:
    /// BLI_OTP_TEST_CODE). Menolak (429) bila permintaan sebelumnya masih
    /// dalam jeda minimum `interval_ms`. Kode lama ditimpa.
    pub fn issue_dengan_kode(
        &mut self,
        kode: String,
        now_ms: u64,
        interval_ms: u64,
    ) -> Result<String, ApiError> {
        if self.last_request_ms > 0 {
            let sejak = now_ms.saturating_sub(self.last_request_ms);
            if sejak < interval_ms {
                let sisa = (interval_ms - sejak + 999) / 1000;
                return Err(ApiError {
                    status: 429,
                    code: "OtpThrottled",
                    message: format!(
                        "Tunggu {} detik sebelum meminta OTP lagi (anti-spam).",
                        sisa
                    ),
                });
            }
        }
        self.entry = Some(OtpEntry {
            code: kode.clone(),
            expires_at_ms: now_ms.saturating_add(OTP_TTL_MS),
            attempts: 0,
        });
        self.last_request_ms = now_ms;
        Ok(kode)
    }

    /// Verifikasi kode. Berhasil => OTP TERKONSUMSI (sekali pakai).
    /// Salah => percobaan berkurang; habis => OTP dibatalkan.
    pub fn verify(&mut self, code: &str, now_ms: u64) -> Result<(), ApiError> {
        if self.entry.is_none() {
            return Err(ApiError {
                status: 403,
                code: "OtpRequired",
                message: "Belum ada OTP aktif — klik MINTA OTP dulu (kode dikirim ke \
                          Telegram pemilik aplikasi)."
                    .into(),
            });
        }
        if now_ms >= self.entry.as_ref().unwrap().expires_at_ms {
            self.entry = None;
            return Err(ApiError {
                status: 403,
                code: "OtpExpired",
                message: "OTP sudah kedaluwarsa (berlaku 5 menit) — minta OTP baru.".into(),
            });
        }
        if !kode_cocok(code, &self.entry.as_ref().unwrap().code) {
            let e = self.entry.as_mut().unwrap();
            e.attempts += 1;
            if e.attempts >= OTP_MAX_ATTEMPT {
                self.entry = None;
                return Err(ApiError {
                    status: 403,
                    code: "OtpInvalid",
                    message: "OTP salah 5 kali — minta OTP baru.".into(),
                });
            }
            let sisa = OTP_MAX_ATTEMPT - e.attempts;
            return Err(ApiError {
                status: 403,
                code: "OtpInvalid",
                message: format!("OTP salah — sisa {} percobaan.", sisa),
            });
        }
        self.entry = None; // sah => sekali pakai
        Ok(())
    }

    /// OTP aktif? Mengembalikan sisa detik bila masih berlaku.
    pub fn pending(&self, now_ms: u64) -> Option<u64> {
        let e = self.entry.as_ref()?;
        if now_ms >= e.expires_at_ms {
            return None;
        }
        Some((e.expires_at_ms - now_ms) / 1000)
    }

    /// Batalkan OTP aktif (tidak dipakai endpoint mana pun saat ini; berguna
    /// untuk pemulihan status bila pengiriman Telegram gagal setelah terbit).
    pub fn clear(&mut self) {
        self.entry = None;
    }
}

/// Bandingkan dua kode secara KONSTAN-WAKTU (panjang tidak berakhir lebih
/// awal) — kebiasaan baik meski kanalnya hanya server lokal.
fn kode_cocok(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut beda: u8 = 0;
    for i in 0..a.len() {
        beda |= a[i] ^ b[i];
    }
    beda == 0
}

/// Terbitkan kode OTP 6 digit dari generator acak kriptografis (getrandom).
pub fn generate_code() -> String {
    let mut b = [0u8; 6];
    if getrandom::fill(&mut b).is_err() {
        // cadangan deterministik — hampir tidak pernah terpakai (sama pola
        // dengan state::new_token).
        let ms = crate::timefmt::now_ms();
        let pid = std::process::id() as u64;
        let seed = ms.rotate_left(16) ^ pid.wrapping_mul(2654435761);
        b.copy_from_slice(&seed.to_le_bytes()[..6]);
    }
    b.iter().map(|v| (b'0' + v % 10) as char).collect()
}

/// Pesan OTP yang dikirim ke Telegram.
pub fn otp_message(code: &str, pemohon: &str, dari: &str, ke: &str) -> String {
    let mut s = String::from("\u{1F510} OTP PEMBARUAN APLIKASI \u{2014} Bli (NPB NYELL)\n\n");
    s.push_str("Kode OTP: ");
    s.push_str(code);
    s.push_str("\nBerlaku 5 menit, sekali pakai.\n");
    if !pemohon.is_empty() {
        s.push_str("\nDiminta oleh: ");
        s.push_str(pemohon);
    }
    if !dari.is_empty() || !ke.is_empty() {
        s.push_str("\nPembaruan: ");
        s.push_str(dari);
        s.push_str(" \u{2192} ");
        s.push_str(ke);
    }
    s.push_str("\n\nMasukkan kode ini di panel persetujuan OTP (menu AKUN) aplikasi untuk \
                menyetujui pemasangan pembaruan (aplikasi lalu memperbarui dirinya sendiri).");
    s.push_str("\nJika Anda TIDAK meminta kode ini, abaikan pesan ini.");
    s
}

/// Kirim pesan teks ke Telegram Bot API (sendMessage).
/// Mengembalikan Err(pesan ramah) bila gagal — dipakai endpoint untuk
/// menolak permintaan (OTP tidak dianggap terkirim bila Telegram menolak).
pub fn send_telegram(bot_token: &str, chat_id: &str, text: &str) -> Result<(), String> {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", bot_token);
    let body = serde_json::json!({ "chat_id": chat_id, "text": text }).to_string();
    let resp = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(15))
        .send_string(&body)
        .map_err(|e| format!("Gagal menghubungi Telegram: {}", ringkas_err(&e)))?;
    let teks = resp
        .into_string()
        .map_err(|e| format!("Balasan Telegram tidak terbaca: {}", e))?;
    let v: serde_json::Value =
        teks.parse().map_err(|e| format!("Balasan Telegram tidak valid: {}", e))?;
    if v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
        Ok(())
    } else {
        let desk = v
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("tanpa keterangan");
        Err(format!("Telegram menolak pesan: {}", desk))
    }
}

/// Ringkas pesan kesalahan ureq agar layak tampil ke pengguna.
fn ringkas_err(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(kode, _) => format!("HTTP {} dari server Telegram", kode),
        ureq::Error::Transport(t) => format!(
            "{}",
            t.message().unwrap_or("koneksi terputus / tidak terjangkau")
        ),
    }
}

/// Tutupi token bot untuk ditampilkan ("1234567:AAH…9z" tanpa bocor).
pub fn mask_token(t: &str) -> String {
    let t = t.trim();
    if t.is_empty() {
        return String::new();
    }
    if t.len() <= 10 {
        return "\u{2022}\u{2022}\u{2022}".to_string();
    }
    let awal: String = t.chars().take(t.len().saturating_sub(4)).take(10).collect();
    let akhir: String = t.chars().skip(t.len().saturating_sub(3)).collect();
    format!("{}\u{2022}\u{2022}\u{2022}{}", awal, akhir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terbit_dan_verifikasi_satu_kali_pakai() {
        let mut s = OtpStore::new();
        let kode = s.issue(1_000_000, 0).unwrap();
        assert_eq!(kode.len(), 6);
        assert!(kode.chars().all(|c| c.is_ascii_digit()));
        // verifikasi benar => Ok, lalu OTP terkonsumsi
        assert!(s.verify(&kode, 1_000_001).is_ok());
        // pemakaian kedua => harus OtpRequired (sudah terkonsumsi)
        let e = s.verify(&kode, 1_000_002).unwrap_err();
        assert_eq!(e.code, "OtpRequired");
    }

    #[test]
    fn test_salah_berulang_membatalkan() {
        let mut s = OtpStore::new();
        let kode = s.issue(1_000_000, 0).unwrap();
        for i in 1..5 {
            let e = s.verify("000000", 1_000_000 + i).unwrap_err();
            assert_eq!(e.code, "OtpInvalid");
        }
        // percobaan ke-5 salah => OTP dibatalkan total
        let e = s.verify("000000", 1_000_010).unwrap_err();
        assert_eq!(e.code, "OtpInvalid");
        assert!(e.message.contains("minta OTP baru"));
        // kode yang benar pun tidak lagi diterima
        let e = s.verify(&kode, 1_000_011).unwrap_err();
        assert_eq!(e.code, "OtpRequired");
    }

    #[test]
    fn test_kedaluwarsa() {
        let mut s = OtpStore::new();
        let kode = s.issue(1_000_000, 0).unwrap();
        let e = s.verify(&kode, 1_000_000 + OTP_TTL_MS).unwrap_err();
        assert_eq!(e.code, "OtpExpired");
        assert_eq!(s.pending(1_000_000 + OTP_TTL_MS), None);
    }

    #[test]
    fn test_jeda_antar_permintaan() {
        let mut s = OtpStore::new();
        s.issue(1_000_000, 30_000).unwrap();
        let e = s.issue(1_005_000, 30_000).unwrap_err(); // 5 dtk kemudian
        assert_eq!(e.code, "OtpThrottled");
        assert_eq!(e.status, 429);
        // setelah jeda terlewati => boleh lagi
        assert!(s.issue(1_000_000 + 30_001, 30_000).is_ok());
    }

    #[test]
    fn test_pending_sisa_detik() {
        let mut s = OtpStore::new();
        assert_eq!(s.pending(0), None);
        s.issue(1_000_000, 0).unwrap();
        assert_eq!(s.pending(1_000_000), Some(300));
        assert_eq!(s.pending(1_000_000 + 60_000), Some(240));
    }

    #[test]
    fn test_kode_cocok_konstan_waktu() {
        assert!(kode_cocok("123456", "123456"));
        assert!(!kode_cocok("123456", "123457"));
        assert!(!kode_cocok("12345", "123456"));
        assert!(!kode_cocok("", "123456"));
    }

    #[test]
    fn test_terbitkan_kode_unik() {
        let mut a = std::collections::HashSet::new();
        for _ in 0..50 {
            a.insert(generate_code());
        }
        assert!(a.len() > 1, "kode OTP harus acak, bukan konstan");
    }

    #[test]
    fn test_mask_token() {
        assert!(mask_token("").is_empty());
        assert_eq!(mask_token("abc"), "\u{2022}\u{2022}\u{2022}");
        let m = mask_token("123456789:AAHf8xW9pQ2rS3tU4vW5xY");
        assert!(m.starts_with("123456789:"));
        assert!(!m.contains("AAHf8xW9pQ2rS3tU4vW5xY"));
        assert!(m.ends_with("\u{2022}\u{2022}\u{2022}5xY"));
    }

    #[test]
    fn test_pesan_otp_memuat_kode() {
        let m = otp_message("654321", "npb (admin)", "v1.82", "v1.83");
        assert!(m.contains("654321"));
        assert!(m.contains("npb (admin)"));
        assert!(m.contains("v1.82"));
        assert!(m.contains("v1.83"));
    }
}
