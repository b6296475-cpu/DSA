// Format waktu tanpa dependensi eksternal (algoritma civil-from-days
// Howard Hinnant) — dipakai untuk nama cadangan dan isi log.

use std::time::{SystemTime, UNIX_EPOCH};

/// Waktu sekarang dalam milidetik sejak epoch Unix.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Konversi hari-sejak-epoch (boleh negatif) ke (tahun, bulan, tanggal).
/// Algoritma Howard Hinnant — valid untuk kalender Gregorian proleptik.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub struct DateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub min: i64,
    pub sec: i64,
}

pub fn civil_from_ms(ms: u64) -> DateTime {
    let secs = (ms / 1000) as i64;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    DateTime {
        year: y,
        month: m,
        day: d,
        hour: sod / 3600,
        min: (sod % 3600) / 60,
        sec: sod % 60,
    }
}

/// Stempel waktu untuk nama folder: "YYYYMMDD-HHMMSS" (UTC).
pub fn stamp(ms: u64) -> String {
    let dt = civil_from_ms(ms);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        dt.year, dt.month, dt.day, dt.hour, dt.min, dt.sec
    )
}

/// Bentuk tampilan: "YYYY-MM-DD HH:MM:SS" (UTC).
pub fn display(ms: u64) -> String {
    let dt = civil_from_ms(ms);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        dt.year, dt.month, dt.day, dt.hour, dt.min, dt.sec
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_epoch() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(display(0), "1970-01-01 00:00:00");
    }

    #[test]
    fn test_year_boundary() {
        // 365 hari = 1971-01-01
        assert_eq!(stamp(365 * 86_400 * 1000), "19710101-000000");
    }

    #[test]
    fn test_y2k_and_leap() {
        // 946684800 = 2000-01-01 00:00:00 UTC
        assert_eq!(display(946_684_800_000), "2000-01-01 00:00:00");
        // 951782400 = 2000-02-29 00:00:00 UTC (tahun kabisat)
        assert_eq!(display(951_782_400_000), "2000-02-29 00:00:00");
        assert_eq!(stamp(951_782_400_000), "20000229-000000");
    }

    #[test]
    fn test_mid_datetime() {
        // 1734848123123 ms = 2024-12-22 06:15:23.123 UTC (dihitung dengan Python)
        assert_eq!(display(1_734_848_123_123), "2024-12-22 06:15:23");
        assert_eq!(stamp(1_734_848_123_123), "20241222-061523");
    }

    #[test]
    fn test_leap_century_rule() {
        // 2100 bukan tahun kabisat (habis dibagi 100, tidak habis dibagi 400).
        // 2000-03-01 dikurangi satu hari = 2000-02-29
        let mar1_2000 = 951_868_800i64; // 2000-03-01 00:00:00 UTC
        assert_eq!(display((mar1_2000 - 86_400) as u64 * 1000), "2000-02-29 00:00:00");
    }
}
