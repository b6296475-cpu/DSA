// v1.87 — PERSETUJUAN PEMBARUAN LEWAT TOMBOL TELEGRAM (APPROVE/REJECT).
//
// Perubahan permintaan pemilik (v1.87): "UNTUK OTP JANGAN DIBUAT INPUT,
// BUAT PESAN PADA TELEGRAM HANYA TOMBOL APPROVE/REJECT" — kode 6 digit
// TIDAK ADA LAGI. Alur baru (khusus OPERATOR; admin bebas tanpa OTP):
//   1. operator klik pasang pembaruan -> host MENYEDIAKAN pesan Telegram
//      otomatis: pesan hanya memuat tombol [APPROVE] [REJECT] (inline
//      keyboard) — TIDAK ADA kode untuk diketik di aplikasi.
//   2. host menunggu tombol ditekan (polling getUpdates Telegram di
//      thread latar — aplikasi tetap responsif).
//   3. pemilik menekan APPROVE -> host menandai disetujui -> aplikasi
//      memasang pembaruan dan mulai ulang OTOMATIS. REJECT -> dibatalkan.
//
// Desain:
//   - `OtpStore` : satu permintaan persetujuan aktif per host, berlaku
//                  5 menit, sekali pakai, jeda minimum antar permintaan
//                  kirim (anti-spam). Waktu disuntik (`now_ms`) supaya
//                  bisa diuji unit tanpa jam asli.
//   - `send_telegram_persetujuan` : kirim pesan + tombol (ureq + rustls).
//   - `poll_persetujuan` : thread latar getUpdates sampai tombol ditekan
//                  / kedaluwarsa / permintaan baru menggantikan yang lama.
//   - Penyimpanan konfigurasi (token bot + chat id) ada di config.json
//                  (lihat `state::StoredConfig::otp_bot_token` / `otp_chat_id`).
//
// PENTING: persetujuan melindungi endpoint PEMASANGAN pembaruan
// (/api/update/apply) dan perubahan konfigurasi yang sudah aktif, saat
// fitur aktif. Rollback TIDAK digerbangi — itu jalur pemulihan darurat
// bila pembaruan bermasalah (mengunci pemulihan di balik Telegram bisa
// membuat aplikasi tak bisa diselamatkan saat Telegram tidak terjangkau).
//
// Hanya untuk uji otomatis (CI): variabel lingkungan
//   BLI_OTP_TEST_CODE         -> /api/otp/request memakai id permintaan ini
//                                dan TIDAK mengirim ke Telegram (balasan
//                                via:"test"); tombol ditekan lewat endpoint
//                                /api/otp/test-keputusan yang HANYA aktif
//                                dalam mode uji ini.
//   BLI_OTP_TEST_INTERVAL_MS  -> mengganti jeda minimum antar permintaan.
// Kedua env tidak terpasang saat aplikasi dijalankan normal (harus diset
// sebelum exe dinyalakan), jadi tidak melemahkan keamanan produksi.

use crate::paths::ApiError;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Masa berlaku persetujuan: 5 menit.
pub const OTP_TTL_MS: u64 = 5 * 60_000;
/// Jeda minimum antar permintaan kirim persetujuan (anti-spam).
pub const OTP_MIN_INTERVAL_MS: u64 = 30_000;

/// Keputusan pemilik atas satu permintaan persetujuan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keputusan {
    /// Belum ditekan — masih menunggu di Telegram.
    Pending,
    /// Tombol APPROVE ditekan.
    Approved,
    /// Tombol REJECT ditekan.
    Rejected,
}

impl Keputusan {
    pub fn sebagai_str(&self) -> &'static str {
        match self {
            Keputusan::Pending => "pending",
            Keputusan::Approved => "approved",
            Keputusan::Rejected => "rejected",
        }
    }
}

/// Satu permintaan persetujuan aktif (di memori host — bukan di file).
/// Tipe publik (dipakai lintas thread dalam crate), field tetap privat —
/// perubahan hanya lewat metode OtpStore.
#[derive(Debug, Clone)]
pub struct OtpEntry {
    id: String,
    keputusan: Keputusan,
    expires_at_ms: u64,
    /// chat id tujuan pesan Telegram (untuk edit pesan saat tombol ditekan).
    chat_id: String,
    /// message_id pesan Telegram (untuk edit pesan saat tombol ditekan).
    message_id: i64,
}

/// Penyimpanan persetujuan: paling banyak SATU permintaan aktif per host.
pub struct OtpStore {
    entry: Option<OtpEntry>,
    last_request_ms: u64,
    /// offset getUpdates terakhir (dipakai thread polling Telegram).
    pub update_offset: i64,
}

impl Default for OtpStore {
    fn default() -> Self {
        Self::new()
    }
}

impl OtpStore {
    pub fn new() -> Self {
        OtpStore { entry: None, last_request_ms: 0, update_offset: 0 }
    }

    /// Terbitkan permintaan persetujuan baru dengan id acak (lihat
    /// `issue_dengan_id`). Kembalikan id permintaan.
    pub fn issue(&mut self, now_ms: u64, interval_ms: u64) -> Result<String, ApiError> {
        let id = generate_id();
        self.issue_dengan_id(id, now_ms, interval_ms)?;
        Ok(self.entry.as_ref().map(|e| e.id.clone()).unwrap_or_default())
    }

    /// Terbitkan permintaan dengan id tertentu (dipakai mode uji CI:
    /// BLI_OTP_TEST_CODE). Menolak (429) bila permintaan sebelumnya masih
    /// dalam jeda minimum `interval_ms`. Permintaan lama ditimpa.
    pub fn issue_dengan_id(
        &mut self,
        id: String,
        now_ms: u64,
        interval_ms: u64,
    ) -> Result<(), ApiError> {
        if self.last_request_ms > 0 {
            let sejak = now_ms.saturating_sub(self.last_request_ms);
            if sejak < interval_ms {
                let sisa = (interval_ms - sejak + 999) / 1000;
                return Err(ApiError {
                    status: 429,
                    code: "OtpThrottled",
                    message: format!(
                        "Tunggu {} detik sebelum meminta persetujuan lagi (anti-spam).",
                        sisa
                    ),
                });
            }
        }
        self.entry = Some(OtpEntry {
            id,
            keputusan: Keputusan::Pending,
            expires_at_ms: now_ms.saturating_add(OTP_TTL_MS),
            chat_id: String::new(),
            message_id: 0,
        });
        self.last_request_ms = now_ms;
        Ok(())
    }

    /// Catat info pesan Telegram hasil kirim (chat id + message id) agar
    /// tombol yang ditekan bisa dijawab & pesan diedit ("DISETUJUI ✓").
    pub fn set_telegram_info(&mut self, chat_id: &str, message_id: i64) {
        if let Some(e) = self.entry.as_mut() {
            e.chat_id = chat_id.to_string();
            e.message_id = message_id;
        }
    }

    /// Info pesan Telegram permintaan aktif (chat id, message id).
    pub fn telegram_info(&self) -> Option<(String, i64)> {
        self.entry.as_ref().map(|e| (e.chat_id.clone(), e.message_id))
    }

    /// Id permintaan aktif (dipakai frontend / polling status).
    pub fn id_aktif(&self) -> Option<String> {
        self.entry.as_ref().map(|e| e.id.clone())
    }

    /// Akses baca entri aktif (dipakai thread polling Telegram untuk tahu
    /// id + keputusan saat ini tanpa mengubahnya).
    pub fn entry_ref(&self) -> Option<&OtpEntry> {
        self.entry.as_ref()
    }

    /// Bungkus OtpEntry agar bisa dibaca lintas modul tanpa membocorkan
    /// konstruktor. Hanya menyediakan id, keputusan, dan sisa waktu.
    pub fn ringkas_aktif(&self, now_ms: u64) -> Option<(String, &'static str, u64)> {
        let e = self.entry.as_ref()?;
        let sisa = e.expires_at_ms.saturating_sub(now_ms) / 1000;
        Some((e.id.clone(), e.keputusan.sebagai_str(), sisa))
    }

    /// Tombol Telegram ditekan (callback dari getUpdates / mode uji):
    /// id harus cocok dengan permintaan aktif. Kembalikan
    /// Ok(false) bila id tidak cocok (callback basi — diabaikan diam-diam),
    /// Ok(true) bila keputusan tercatat. Kedaluwarsa -> Err(OtpExpired).
    pub fn tekan_tombol(
        &mut self,
        id: &str,
        setuju: bool,
        now_ms: u64,
    ) -> Result<bool, ApiError> {
        let e = match self.entry.as_ref() {
            Some(e) if e.id == id => e.clone(),
            _ => return Ok(false), // bukan permintaan aktif -> abaikan
        };
        if now_ms >= e.expires_at_ms {
            self.entry = None;
            return Err(ApiError {
                status: 403,
                code: "OtpExpired",
                message: "Persetujuan sudah kedaluwarsa (berlaku 5 menit) — minta lagi."
                    .into(),
            });
        }
        let keputusan = if setuju { Keputusan::Approved } else { Keputusan::Rejected };
        if let Some(e) = self.entry.as_mut() {
            e.keputusan = keputusan;
        }
        Ok(true)
    }

    /// Gerbang pemasangan pembaruan OPERATOR (dipakai /api/update/apply dan
    /// /api/otp/config): Ok(()) hanya bila ada persetujuan BERSTATUS
    /// Approved — lalu persetujuan TERKONSUMSI (sekali pakai). Status lain
    /// => 403 dengan kode yang menjelaskan (OtpRequired / OtpPending /
    /// OtpRejected / OtpExpired).
    pub fn ambil_disetujui(&mut self, now_ms: u64) -> Result<(), ApiError> {
        let e = match self.entry.take() {
            Some(e) => e,
            None => {
                return Err(ApiError {
                    status: 403,
                    code: "OtpRequired",
                    message: "Belum ada persetujuan \u{2014} pesan APPROVE/REJECT akan \
                              dikirim otomatis ke Telegram pemilik aplikasi saat Anda \
                              memasang pembaruan."
                        .into(),
                })
            }
        };
        if now_ms >= e.expires_at_ms {
            return Err(ApiError {
                status: 403,
                code: "OtpExpired",
                message: "Persetujuan sudah kedaluwarsa (berlaku 5 menit) \u{2014} minta lagi."
                    .into(),
            });
        }
        match e.keputusan {
            Keputusan::Approved => Ok(()),
            Keputusan::Pending => {
                // kembalikan ke daftar — masih menunggu tombol ditekan
                self.entry = Some(e);
                Err(ApiError {
                    status: 403,
                    code: "OtpPending",
                    message: "Masih MENUNGGU \u{2014} tekan tombol APPROVE (atau REJECT) \
                              pada pesan Telegram pemilik aplikasi."
                        .into(),
                })
            }
            Keputusan::Rejected => Err(ApiError {
                status: 403,
                code: "OtpRejected",
                message: "Pemilik MENOLAK pembaruan ini lewat Telegram (tombol REJECT)."
                    .into(),
            }),
        }
    }

    /// Persetujuan masih menunggu? Mengembalikan sisa detik bila masih
    /// berlaku (status apa pun — dipakai tampilan "menunggu tombol").
    pub fn pending(&self, now_ms: u64) -> Option<u64> {
        let e = self.entry.as_ref()?;
        if now_ms >= e.expires_at_ms {
            return None;
        }
        Some((e.expires_at_ms - now_ms) / 1000)
    }

    /// Status permintaan aktif: None = tidak ada permintaan; sebagian
    /// string "pending" / "approved" / "rejected".
    pub fn status(&self, now_ms: u64) -> Option<&'static str> {
        let e = self.entry.as_ref()?;
        if now_ms >= e.expires_at_ms {
            return None;
        }
        Some(e.keputusan.sebagai_str())
    }

    /// Batalkan permintaan aktif (dipakai bila pengiriman Telegram gagal
    /// setelah permintaan diterbitkan).
    pub fn clear(&mut self) {
        self.entry = None;
    }
}

/// Id permintaan persetujuan acak (8 karakter heksadesimal — cukup panjang
/// agar callback_data Telegram tidak mudah ditebak; 32 bit entropi dari
/// getrandom). Dipakai sebagai callback_data "app:<id>" / "rej:<id>".
pub fn generate_id() -> String {
    let mut b = [0u8; 4];
    if getrandom::fill(&mut b).is_err() {
        // cadangan deterministik — hampir tidak pernah terpakai (sama pola
        // dengan state::new_token).
        let ms = crate::timefmt::now_ms();
        let pid = std::process::id() as u64;
        let seed = ms.rotate_left(16) ^ pid.wrapping_mul(2654435761);
        b.copy_from_slice(&seed.to_le_bytes()[..4]);
    }
    b.iter().map(|v| format!("{:02x}", v)).collect()
}

/// Pesan persetujuan yang dikirim ke Telegram — TANPA kode (v1.87):
/// pemilik hanya menekan tombol APPROVE / REJECT pada pesan ini.
pub fn pesan_persetujuan(pemohon: &str, dari: &str, ke: &str) -> String {
    let mut s = String::from("\u{1F510} PERSETUJUAN PEMBARUAN APLIKASI \u{2014} Bli (NPB NYELL)\n\n");
    if !dari.is_empty() || !ke.is_empty() {
        s.push_str("Pembaruan: ");
        s.push_str(dari);
        s.push_str(" \u{2192} ");
        s.push_str(ke);
        s.push('\n');
    }
    if !pemohon.is_empty() {
        s.push_str("Diminta oleh: ");
        s.push_str(pemohon);
        s.push('\n');
    }
    s.push_str("\nBerlaku 5 menit. Tekan tombol di bawah ini:\n\u{2705} APPROVE = izinkan pemasangan \u{2014} aplikasi Operator lalu memperbarui dirinya sendiri dan mulai ulang otomatis.\n\u{274C} REJECT = tolak pemasangan.");
    s.push_str("\nBila Anda TIDAK meminta ini, tekan REJECT.");
    s
}

/// Susun isi reply_markup (inline keyboard) pesan persetujuan: dua tombol
/// besar APPROVE / REJECT. callback_data memuat id permintaan sehingga
/// host tahu pesan mana yang dijawab.
pub fn keyboard_json(id: &str) -> String {
    let app = format!("app:{}", id);
    let rej = format!("rej:{}", id);
    format!(
        "{{\"inline_keyboard\":[[{{\"text\":\"\u{2705} APPROVE\",\"callback_data\":\"{}\"}},{{\"text\":\"\u{274C} REJECT\",\"callback_data\":\"{}\"}}]]}}",
        app, rej
    )
}

/// Baca callback_data Telegram: "app:<id>" => (id, setuju=true),
/// "rej:<id>" => (id, setuju=false). Nilai lain => None (diabaikan).
pub fn parse_callback_data(data: &str) -> Option<(String, bool)> {
    let (setuju, id) = if let Some(r) = data.strip_prefix("app:") {
        (true, r)
    } else if let Some(r) = data.strip_prefix("rej:") {
        (false, r)
    } else {
        return None;
    };
    if id.is_empty() {
        return None;
    }
    Some((id.to_string(), setuju))
}

/// Kirim pesan persetujuan ber-TOMBOL ke Telegram Bot API (sendMessage
/// dengan reply_markup inline keyboard). Mengembalikan
/// (chat_id, message_id) pesan yang terkirim — dipakai saat tombol
/// ditekan untuk mengedit pesan menjadi hasil keputusan.
pub fn send_telegram_persetujuan(
    bot_token: &str,
    chat_id: &str,
    text: &str,
    id_permintaan: &str,
) -> Result<(String, i64), String> {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", bot_token);
    let body = serde_json::json!({
        "chat_id": chat_id,
        "text": text,
        "reply_markup": serde_json::from_str::<serde_json::Value>(&keyboard_json(id_permintaan))
            .unwrap_or(serde_json::json!(null))
    })
    .to_string();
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
    if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
        let desk = v
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("tanpa keterangan");
        return Err(format!("Telegram menolak pesan: {}", desk));
    }
    let hasil = v.get("result").cloned().unwrap_or(serde_json::Value::Null);
    let chat = hasil
        .pointer("/chat/id")
        .and_then(|x| x.as_i64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| chat_id.to_string());
    let msg = hasil.pointer("/message_id").and_then(|x| x.as_i64()).unwrap_or(0);
    Ok((chat, msg))
}

/// Kirim pesan teks biasa (tanpa tombol) ke Telegram Bot API — dipakai
/// uji kirim di jendela PENGATURAN (memastikan token bot & chat id benar).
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

/// Jawab callback_query Telegram (menghentikan animasi pemuatan tombol
/// di ponsel pemilik + menampilkan teks kecil). Best-effort: galat diabaikan.
pub fn answer_callback(bot_token: &str, callback_query_id: &str, teks: &str) {
    let url = format!("https://api.telegram.org/bot{}/answerCallbackQuery", bot_token);
    let body = serde_json::json!({
        "callback_query_id": callback_query_id,
        "text": teks,
        "show_alert": false
    })
    .to_string();
    let _ = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(10))
        .send_string(&body);
}

/// Edit pesan persetujuan setelah tombol ditekan (tombol dihapus, teks
/// hasil keputusan) supaya pesan lama tidak bisa ditekan lagi.
/// Best-effort: galat diabaikan (pesan tetap sah di sisi host).
pub fn edit_pesan_hasil(bot_token: &str, chat_id: &str, message_id: i64, setuju: bool) {
    let url = format!("https://api.telegram.org/bot{}/editMessageText", bot_token);
    let teks = if setuju {
        "\u{2705} DISETUJUI \u{2014} aplikasi memasang pembaruan dan mulai ulang otomatis."
    } else {
        "\u{274C} DITOLAK \u{2014} pembaruan TIDAK dipasang."
    };
    let body = serde_json::json!({
        "chat_id": chat_id,
        "message_id": message_id,
        "text": teks
    })
    .to_string();
    let _ = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(10))
        .send_string(&body);
}

/// Satu update hasil getUpdates yang menarik bagi host: callback_query
/// (id, data, callback_query_id).
#[derive(Debug, Clone)]
pub struct CallbackUpdate {
    pub update_id: i64,
    pub id_permintaan: String,
    pub setuju: bool,
    pub callback_query_id: String,
}

/// Baca daftar update dari balasan getUpdates: ambil SEMUA update_id
/// (agar offset bisa maju) + callback_query yang cocok format tombol.
pub fn parse_get_updates(teks: &str) -> Option<Vec<(i64, Option<CallbackUpdate>)>> {
    let v: serde_json::Value = teks.parse().ok()?;
    if !v.get("ok").and_then(|x| x.as_bool()).unwrap_or(false) {
        return None;
    }
    let mut out = Vec::new();
    let kosong: Vec<serde_json::Value> = Vec::new();
    for u in v.get("result").and_then(|x| x.as_array()).unwrap_or(&kosong) {
        let uid = u.get("update_id").and_then(|x| x.as_i64()).unwrap_or(0);
        let cb = u.get("callback_query");
        let cb_parsed = cb.and_then(|c| {
            let data = c.get("data").and_then(|x| x.as_str()).unwrap_or("");
            let cq_id = c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            parse_callback_data(data).map(|(id, setuju)| CallbackUpdate {
                update_id: uid,
                id_permintaan: id,
                setuju,
                callback_query_id: cq_id,
            })
        });
        out.push((uid, cb_parsed));
    }
    Some(out)
}

/// Thread latar: tunggu tombol APPROVE/REJECT ditekan pemilik lewat
/// getUpdates (long poll 5 detik). Berhenti bila:
///   - permintaan aktif berganti id (permintaan baru menimpa yang lama),
///   - permintaan kedaluwarsa / sudah ada keputusan,
///   - tombol untuk permintaan ini ditekan (keputusan tercatat, pesan
///     Telegram dijawab & diedit).
/// getUpdates hanya dipanggil SATU thread per permintaan (offset maju
/// lewat store), jadi tidak ada tabrakan 409 antar thread.
pub fn poll_persetujuan(bot_token: String, otp: Arc<Mutex<OtpStore>>, id_awal: String) {
    let tenggat = std::time::Instant::now() + Duration::from_millis(OTP_TTL_MS as u64 + 2_000);
    loop {
        // permintaan masih aktif, belum ada keputusan, belum kedaluwarsa?
        let (id_aktif, offset) = {
            let s = match otp.lock() {
                Ok(s) => s,
                Err(_) => return, // store diracuni (tidak mungkin normal)
            };
            let e = match s.entry_ref() {
                Some(e) => e,
                None => return,
            };
            if e.id != id_awal || e.keputusan != Keputusan::Pending {
                return;
            }
            (e.id.clone(), s.update_offset)
        };
        if std::time::Instant::now() >= tenggat {
            return;
        }
        // getUpdates long-poll: offset = update terakhir + 1
        let url = format!(
            "https://api.telegram.org/bot{}/getUpdates?offset={}&timeout=5&allowed_updates=%5B%22callback_query%22%5D",
            bot_token, offset
        );
        let teks = match ureq::get(&url).timeout(Duration::from_secs(20)).call() {
            Ok(r) => r.into_string().unwrap_or_default(),
            Err(_) => {
                std::thread::sleep(Duration::from_secs(3));
                continue;
            }
        };
        let updates = match parse_get_updates(&teks) {
            Some(u) => u,
            None => {
                std::thread::sleep(Duration::from_secs(3));
                continue;
            }
        };
        for (uid, cb) in updates {
            // majukan offset melewati update ini
            if let Ok(mut s) = otp.lock() {
                s.update_offset = uid.saturating_add(1);
            }
            let Some(cb) = cb else { continue };
            // hanya tanggapi tombol untuk permintaan aktif ini
            if cb.id_permintaan != id_aktif {
                continue;
            }
            let setuju = cb.setuju;
            let now = crate::timefmt::now_ms();
            let hasil_tekan = otp.lock().map(|mut s| s.tekan_tombol(&cb.id_permintaan, setuju, now));
            match hasil_tekan {
                Ok(Ok(true)) => {
                    // jawab tombol + edit pesan sesuai keputusan
                    answer_callback(
                        &bot_token,
                        &cb.callback_query_id,
                        if setuju { "Disetujui \u{2014} memasang pembaruan." } else { "Ditolak \u{2014} pembaruan tidak dipasang." },
                    );
                    let info = otp.lock().ok().and_then(|s| s.telegram_info());
                    if let Some((chat, msg)) = info {
                        if !chat.is_empty() && msg > 0 {
                            edit_pesan_hasil(&bot_token, &chat, msg, setuju);
                        }
                    }
                    return;
                }
                _ => return, // kedaluwarsa / permintaan berganti — berhenti
            }
        }
        // belum ada tombol yang cocok -> putar lagi (cek kedaluwarsa di atas)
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
    fn test_terbit_dan_setujui_satu_kali_pakai() {
        let mut s = OtpStore::new();
        let id = s.issue(1_000_000, 0).unwrap();
        assert_eq!(id.len(), 8);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
        // belum ada keputusan -> gerbang menolak OtpPending
        let e = s.ambil_disetujui(1_000_001).unwrap_err();
        assert_eq!(e.code, "OtpPending");
        // tombol APPROVE ditekan -> disetujui
        assert!(s.tekan_tombol(&id, true, 1_000_002).unwrap());
        // gerbang lolos => terkonsumsi
        assert!(s.ambil_disetujui(1_000_003).is_ok());
        // pemakaian kedua => harus OtpRequired (sudah terkonsumsi)
        let e = s.ambil_disetujui(1_000_004).unwrap_err();
        assert_eq!(e.code, "OtpRequired");
    }

    #[test]
    fn test_tombol_tolak() {
        let mut s = OtpStore::new();
        let id = s.issue(1_000_000, 0).unwrap();
        assert!(s.tekan_tombol(&id, false, 1_000_001).unwrap());
        let e = s.ambil_disetujui(1_000_002).unwrap_err();
        assert_eq!(e.code, "OtpRejected");
        assert!(e.message.contains("MENOLAK"));
    }

    #[test]
    fn test_tombol_id_salah_diabaikan() {
        let mut s = OtpStore::new();
        let id = s.issue(1_000_000, 0).unwrap();
        // id beda (callback basi dari permintaan lama) -> Ok(false), tanpa efek
        assert!(!s.tekan_tombol("ffffffff", true, 1_000_001).unwrap());
        let e = s.ambil_disetujui(1_000_002).unwrap_err();
        assert_eq!(e.code, "OtpPending"); // masih menunggu
        assert!(s.tekan_tombol(&id, true, 1_000_003).unwrap()); // id benar tetap jalan
    }

    #[test]
    fn test_kedaluwarsa() {
        let mut s = OtpStore::new();
        s.issue(1_000_000, 0).unwrap();
        let e = s.ambil_disetujui(1_000_000 + OTP_TTL_MS).unwrap_err();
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
    fn test_pending_sisa_detik_dan_status() {
        let mut s = OtpStore::new();
        assert_eq!(s.pending(0), None);
        assert_eq!(s.status(0), None);
        let id = s.issue(1_000_000, 0).unwrap();
        assert_eq!(s.pending(1_000_000), Some(300));
        assert_eq!(s.pending(1_000_000 + 60_000), Some(240));
        assert_eq!(s.status(1_000_000), Some("pending"));
        assert_eq!(s.id_aktif().as_deref(), Some(id.as_str()));
        s.tekan_tombol(&id, true, 1_000_001).unwrap();
        assert_eq!(s.status(1_000_001), Some("approved"));
        assert_eq!(s.pending(1_000_001), Some(299)); // masih "menunggu UI" — pakai status
    }

    #[test]
    fn test_terbitkan_id_unik() {
        let mut a = std::collections::HashSet::new();
        for _ in 0..50 {
            a.insert(generate_id());
        }
        assert!(a.len() > 1, "id permintaan harus acak, bukan konstan");
    }

    #[test]
    fn test_pesan_persetujuan_tanpa_kode() {
        let m = pesan_persetujuan("budi (operator)", "v1.86", "v1.87");
        assert!(m.contains("v1.86"));
        assert!(m.contains("v1.87"));
        assert!(m.contains("budi (operator)"));
        assert!(m.contains("APPROVE"));
        assert!(m.contains("REJECT"));
        assert!(m.contains("izinkan pemasangan"), "pesan menjelaskan makna tombol");
        assert!(m.contains("Berlaku 5 menit"));
    }

    #[test]
    fn test_keyboard_json_bentuk_tombol() {
        let k = keyboard_json("ab12cd34");
        let v: serde_json::Value = serde_json::from_str(&k).unwrap();
        let baris = v["inline_keyboard"].as_array().unwrap();
        assert_eq!(baris.len(), 1);
        let tom = baris[0].as_array().unwrap();
        assert_eq!(tom.len(), 2); // hanya dua tombol: APPROVE & REJECT
        assert_eq!(tom[0]["text"], "\u{2705} APPROVE");
        assert_eq!(tom[0]["callback_data"], "app:ab12cd34");
        assert_eq!(tom[1]["text"], "\u{274C} REJECT");
        assert_eq!(tom[1]["callback_data"], "rej:ab12cd34");
    }

    #[test]
    fn test_parse_callback_data() {
        assert_eq!(
            parse_callback_data("app:ab12cd34"),
            Some(("ab12cd34".into(), true))
        );
        assert_eq!(
            parse_callback_data("rej:ab12cd34"),
            Some(("ab12cd34".into(), false))
        );
        assert_eq!(parse_callback_data("app:"), None);
        assert_eq!(parse_callback_data("approve:ab12cd34"), None);
        assert_eq!(parse_callback_data(""), None);
        assert_eq!(parse_callback_data("/start"), None);
    }

    #[test]
    fn test_parse_get_updates() {
        // balasan getUpdates contoh: satu callback APPROVE + satu pesan biasa
        let teks = r#"{"ok":true,"result":[
            {"update_id":101,"message":{"message_id":5,"text":"hai"}},
            {"update_id":102,"callback_query":{"id":"cq9","from":{"id":1},"data":"app:ab12cd34","message":{"message_id":77}}}
        ]}"#;
        let mut ups = parse_get_updates(teks).unwrap();
        assert_eq!(ups.len(), 2);
        assert!(ups[0].1.is_none(), "message biasa bukan tombol");
        let (uid, cb) = ups.remove(1);
        assert_eq!(uid, 102);
        let cb = cb.unwrap();
        assert_eq!(cb.id_permintaan, "ab12cd34");
        assert!(cb.setuju);
        assert_eq!(cb.callback_query_id, "cq9");
        // balasan rusak / ditolak => None (poller diam menunggu)
        assert!(parse_get_updates("bukan json").is_none());
        assert!(parse_get_updates(r#"{"ok":false}"#).is_none());
        assert!(parse_get_updates(r#"{"ok":true,"result":[]}"#).unwrap().is_empty());
    }

    #[test]
    fn test_telegram_info_tersimpan() {
        let mut s = OtpStore::new();
        assert!(s.telegram_info().is_none());
        s.issue(1_000_000, 0).unwrap();
        s.set_telegram_info("12345", 77);
        assert_eq!(s.telegram_info(), Some(("12345".into(), 77)));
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
}
