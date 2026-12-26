// v2.8 — Penjaga kestabilan jangka panjang: LOGIKA MURNI (lintas platform).
//
// Dipakai winapp.rs (Windows) sebagai lapis ketiga anti "close sendiri":
//   1. DenyutBersama — detak loop jendela (diperbarui tiap event) + tanda
//      dialog modal terbuka; thread watchdog membacanya tiap 10 detik.
//   2. putus_watchdog — putusan murni: loop MACET (detak berhenti lama,
//      bukan karena dialog, bukan karena komputer tidur) -> proses WebView2
//      milik aplikasi dihentikan supaya penungguan yang menggantung loop
//      kembali galat; sisanya diam.
// Logika dipisah dari kode Windows supaya bisa DIUJI UNIT di semua platform
// (CI Linux menjalankan uji ini) — pola lapis-murni yang sama dengan modul
// repo lainnya.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Detak bersama loop jendela & thread watchdog.
pub struct DenyutBersama {
    /// detik (sejak proses mulai) event TERAKHIR yang diproses loop;
    /// 0 = loop belum pernah berdetak.
    detak: AtomicU64,
    /// dialog modal (pemilih folder Windows) sedang terbuka — loop sengaja
    /// tidak berdetak selama itu; watchdog tidak boleh mengganggu.
    dialog_buka: AtomicBool,
}

impl DenyutBersama {
    pub fn baru() -> DenyutBersama {
        DenyutBersama {
            detak: AtomicU64::new(0),
            dialog_buka: AtomicBool::new(false),
        }
    }

    /// Dipanggil loop jendela pada TIAP event yang diproses (detik sejak
    /// proses mulai — jam monotonic, bukan jam dinding).
    pub fn detak(&self, detik: u64) {
        self.detak.store(detik, Ordering::Relaxed);
    }

    /// Detak terakhir loop jendela (0 = belum pernah).
    pub fn detak_terakhir(&self) -> u64 {
        self.detak.load(Ordering::Relaxed)
    }

    /// Tandai dialog modal terbupa/tertutup (loop sengaja berhenti berdetak
    /// selama dialog terbuka).
    pub fn dialog(&self, buka: bool) {
        self.dialog_buka.store(buka, Ordering::Relaxed);
    }

    pub fn dialog_terbuka(&self) -> bool {
        self.dialog_buka.load(Ordering::Relaxed)
    }
}

/// Konfigurasi putusan watchdog (semua nilai dalam DETIK).
pub struct CfgWatchdog {
    /// lama diam dianggap MACET sebelum aksi diambil.
    pub macet_detik: u64,
    /// jeda minimum antar aksi bunuh (cooldown — jangan bunuh berulang cepat).
    pub jeda_bunuh_detik: u64,
    /// watchdog meleset dari jadwalnya melebihi nilai ini -> dianggap
    /// komputer BARU BANGUN TIDUR (semua jam ikut berhenti) — bukan macet.
    pub bangun_tidur_detik: u64,
}

impl Default for CfgWatchdog {
    fn default() -> Self {
        CfgWatchdog {
            macet_detik: 180,
            jeda_bunuh_detik: 600,
            bangun_tidur_detik: 60,
        }
    }
}

/// Pengamatan watchdog pada satu kebangunannya (semua nilai = detik sejak
/// proses mulai).
pub struct Amatan {
    /// waktu sekarang (detik sejak proses mulai).
    pub kini: u64,
    /// detak loop terakhir (dari DenyutBersama).
    pub detak_terakhir: u64,
    /// dialog modal sedang terbuka.
    pub dialog_buka: bool,
    /// true = kebangunan watchdog ini jauh meleset dari jadwalnya (komputer
    /// tidur lalu bangun) — jam semua pihak ikut melompat, bukan macet.
    pub lewat_jadwal: bool,
    /// detik sejak aksi bunuh terakhir (u64::MAX = belum pernah).
    pub umur_bunuh: u64,
}

/// Putusan watchdog untuk satu amatan.
pub enum Putusan {
    /// jangan bertindak (loop sehat / dialog / baru bangun tidur / cooldown).
    Diam,
    /// loop benar-benar macet — hentikan proses WebView2 milik aplikasi
    /// supaya penungguan yang menggantung loop kembali galat, lalu denyut
    /// jantung v2.7 memulihkan tampilan otomatis.
    Bunuh,
}

/// Aturan putusan watchdog (murni — mudah diuji):
///   1. meleset jadwal (komputer tidur/bangun) -> diam (jam melompat, bukan
///      macet; detak dihitung ulang dari sekarang).
///   2. belum pernah berdetak / dialog terbuka -> diam.
///   3. diam >= macet_detik DAN sudah lewat jeda_bunuh -> bunuh.
///   4. selain itu -> diam.
pub fn putus_watchdog(cfg: &CfgWatchdog, a: &Amatan) -> Putusan {
    if a.lewat_jadwal {
        return Putusan::Diam;
    }
    if a.detak_terakhir == 0 || a.dialog_buka {
        return Putusan::Diam;
    }
    let diam = a.kini.saturating_sub(a.detak_terakhir);
    if diam >= cfg.macet_detik && a.umur_bunuh >= cfg.jeda_bunuh_detik {
        return Putusan::Bunuh;
    }
    Putusan::Diam
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amatan(kini: u64, detak: u64, dialog: bool, lewat: bool, umur: u64) -> Amatan {
        Amatan {
            kini,
            detak_terakhir: detak,
            dialog_buka: dialog,
            lewat_jadwal: lewat,
            umur_bunuh: umur,
        }
    }

    #[test]
    fn uji_watchdog_loop_sehat_diam() {
        let cfg = CfgWatchdog::default();
        // loop berdetak 5 detik lalu -> sehat
        let a = amatan(1_000, 995, false, false, u64::MAX);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_watchdog_belum_berdetak_diam() {
        let cfg = CfgWatchdog::default();
        // loop belum pernah berdetak (detak 0) — jangan bunuh apa pun
        let a = amatan(1_000, 0, false, false, u64::MAX);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_watchdog_dialog_terbuka_diam() {
        let cfg = CfgWatchdog::default();
        // dialog pemilih folder terbuka — loop sengaja tidak berdetak
        let a = amatan(1_000, 100, true, false, u64::MAX);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_watchdog_bangun_tidur_diam() {
        let cfg = CfgWatchdog::default();
        // komputer tidur 6 jam lalu bangun: jadwal watchdog meleset jauh —
        // detak "tua" itu bukan macet, jangan bertindak
        let a = amatan(21_600, 10, false, true, u64::MAX);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_watchdog_macet_bunuh() {
        let cfg = CfgWatchdog::default();
        // diam 180 detik (batas macet), belum pernah bunuh -> BUNUH
        let a = amatan(1_000, 820, false, false, u64::MAX);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Bunuh));
    }

    #[test]
    fn uji_watchdog_nyaris_macet_diam() {
        let cfg = CfgWatchdog::default();
        // diam 179 detik — masih di bawah batas macet (180)
        let a = amatan(1_000, 821, false, false, u64::MAX);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_watchdog_cooldown_menahan() {
        let cfg = CfgWatchdog::default();
        // macet, tapi baru 100 detik lalu pernah bunuh (cooldown 600) -> diam
        let a = amatan(1_000, 820, false, false, 100);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_watchdog_cooldown_lewat_bunuh() {
        let cfg = CfgWatchdog::default();
        // macet dan bunuh terakhir sudah 700 detik lalu (lewat cooldown) -> bunuh lagi
        let a = amatan(1_000, 820, false, false, 700);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Bunuh));
    }

    #[test]
    fn uji_watchdog_bangun_tidur_menang_dari_macet() {
        let cfg = CfgWatchdog::default();
        // walau diam sangat lama + cooldown sudah lewat, bila kebangunan ini
        // meleset jadwal (komputer bangun tidur) tetap DIAM dulu — detak
        // dihitung ulang setelah loop hidup kembali
        let a = amatan(21_600, 10, false, true, 9_999);
        assert!(matches!(putus_watchdog(&cfg, &a), Putusan::Diam));
    }

    #[test]
    fn uji_denyut_bersama_simpan_baca() {
        let d = DenyutBersama::baru();
        assert_eq!(d.detak_terakhir(), 0);
        assert!(!d.dialog_terbuka());
        d.detak(42);
        d.dialog(true);
        assert_eq!(d.detak_terakhir(), 42);
        assert!(d.dialog_terbuka());
        d.dialog(false);
        assert!(!d.dialog_terbuka());
    }
}
