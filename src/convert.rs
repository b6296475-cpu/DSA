// Mesin CONVERT — LINE00 native (port 1:1 dari mesin JavaScript "FITUR
// CONVERT FINAL 10" di assets/index.html, blok 4 + 5, yang sendirinya port
// 1:1 dari Python line00.py v7).
//
// Di dalam exe (host) pipeline 14 langkah ini berjalan di Rust; di browser
// biasa halaman tetap memakai mesin JS-nya sendiri. Perilaku kedua mesin
// dijaga identik lewat uji golden-vector (tests/fixtures/golden-line00.json)
// yang dibangkitkan dari mesin JS asli.
//
// Prinsip port: setia pada JS, termasuk quirk yang terlihat aneh:
// - PStr(null) -> "None" (meniru str(None) Python)
// - Math.round JS = floor(x + 0.5) (bukan pembulatan Rust)
// - format ribuan memakai titik: 1234567 -> "1.234.567"
// - baris CSV keluaran selalu CRLF + diakhiri CRLF, penulisan ber-BOM UTF-8

use serde::Serialize;
use std::collections::HashMap;
use std::time::Instant;

// ================= util angka ala JS =================

/// Math.round JavaScript: floor(x + 0.5) — (Math.round(-2.5) == -2).
fn js_round(n: f64) -> i64 {
    let r = (n + 0.5).floor();
    if r.is_nan() {
        0
    } else if r >= 9.2e18 {
        i64::MAX
    } else if r <= -9.2e18 {
        i64::MIN
    } else {
        r as i64
    }
}

/// api.num JS: Math.round lalu sisip '.' setiap 3 digit ("1.234.567").
fn num_fmt(n: f64) -> String {
    let v = js_round(n);
    let neg = v < 0;
    let s = v.unsigned_abs().to_string();
    let bytes = s.as_bytes();
    let mut out = String::new();
    let len = bytes.len();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('.');
        }
        out.push(*b as char);
    }
    if neg {
        format!("-{}", out)
    } else {
        out
    }
}

/// normPlu JS: trim; bila hanya digit, buang nol di depan ("0" bila kosong);
/// lowercase.
fn norm_plu(s: &str) -> String {
    let t = s.trim();
    if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
        let stripped = t.trim_start_matches('0');
        if stripped.is_empty() {
            "0".to_string()
        } else {
            stripped.to_string()
        }
    } else {
        t.to_lowercase()
    }
}

/// Number() JS pada string (sudah di-trim): desimal ketat atau Infinity.
/// Pola 0x/0b/0o ditolak oleh penjaga di try_float (sama seperti JS).
fn js_number(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let rest = &s[i..];
    if rest == "Infinity" {
        let sign = if b.first() == Some(&b'-') { -1.0 } else { 1.0 };
        return Some(sign * f64::INFINITY);
    }
    // [digits] [. digits] [eE [+-] digits]  — minimal satu digit
    let mut j = 0;
    let mut int_digits = 0;
    while j < rest.len() && rest.as_bytes()[j].is_ascii_digit() {
        j += 1;
        int_digits += 1;
    }
    let mut frac_digits = 0;
    if j < rest.len() && rest.as_bytes()[j] == b'.' {
        j += 1;
        while j < rest.len() && rest.as_bytes()[j].is_ascii_digit() {
            j += 1;
            frac_digits += 1;
        }
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    if j < rest.len() && (rest.as_bytes()[j] == b'e' || rest.as_bytes()[j] == b'E') {
        j += 1;
        if j < rest.len() && (rest.as_bytes()[j] == b'+' || rest.as_bytes()[j] == b'-') {
            j += 1;
        }
        let mut exp_digits = 0;
        while j < rest.len() && rest.as_bytes()[j].is_ascii_digit() {
            j += 1;
            exp_digits += 1;
        }
        if exp_digits == 0 {
            return None;
        }
    }
    if j != rest.len() {
        return None;
    }
    s.parse::<f64>().ok()
}

/// tryFloat JS: trim; kosong -> None; pola desimal-biner-oktaf ditolak;
/// selain itu Number(t) (NaN -> None).
pub fn try_float(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if i < b.len() && b[i] == b'0' && i + 1 < b.len() {
        let n = b[i + 1] | 0x20; // lowercase
        if matches!(n, b'x' | b'b' | b'o') {
            return None;
        }
    }
    js_number(t)
}

/// api.toNumber JS: 0.0 bila bukan angka.
pub fn to_number(s: &str) -> f64 {
    try_float(s).unwrap_or(0.0)
}

/// api.isInt JS: hingga & bilangan bulat.
pub fn is_int(v: f64) -> bool {
    v.is_finite() && v == v.trunc()
}

// ================= PStr / NStr =================

/// api.PStr JS — meniru str(None) Python: null -> "None".
fn pstr(v: &Option<String>) -> String {
    match v {
        None => "None".to_string(),
        Some(s) => s.clone(),
    }
}

/// api.NStr JS — null -> "".
fn nstr(v: &Option<String>) -> String {
    match v {
        None => String::new(),
        Some(s) => s.clone(),
    }
}

// ================= CSV (parse persis mesin JS) =================

/// api.detectDelim JS: hitung kandidat di baris pertama; bila semua 0,
/// hitung ulang di seluruh sampel; "," bila tetap 0.
pub fn detect_delim(sample: &str) -> char {
    let first_line = sample.split('\n').next().unwrap_or("");
    let cands = [',', ';', '\t', '|'];
    let counts: Vec<usize> = cands
        .iter()
        .map(|c| first_line.split(*c).count() - 1)
        .collect();
    let mut best = 0;
    let mut best_n = counts[0];
    for i in 1..cands.len() {
        if counts[i] > best_n {
            best = i;
            best_n = counts[i];
        }
    }
    if best_n == 0 {
        let counts2: Vec<usize> = cands
            .iter()
            .map(|c| sample.split(*c).count() - 1)
            .collect();
        best = 0;
        best_n = counts2[0];
        for i in 1..cands.len() {
            if counts2[i] > best_n {
                best = i;
                best_n = counts2[i];
            }
        }
        if best_n == 0 {
            return ',';
        }
    }
    cands[best]
}

/// api.parseCsv JS: quote hanya di awal field, "" escape, newline di dalam
/// kutip, baris benar-benar kosong tidak menghasilkan baris.
pub fn parse_csv(text: &str, delim: char) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_q = false;
    let mut any = false;
    let mut i = 0;
    while i < n {
        let c = chars[i];
        if in_q {
            if c == '"' {
                if i + 1 < n && chars[i + 1] == '"' {
                    field.push('"');
                    i += 1;
                } else {
                    in_q = false;
                }
            } else {
                field.push(c);
            }
            i += 1;
            continue;
        }
        if c == '"' && field.is_empty() {
            in_q = true;
            any = true;
            i += 1;
            continue;
        }
        if c == delim {
            row.push(std::mem::take(&mut field));
            any = true;
            i += 1;
            continue;
        }
        if c == '\n' || c == '\r' {
            if c == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                i += 1;
            }
            if any || !row.is_empty() || !field.is_empty() {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            row.clear();
            field.clear();
            any = false;
            i += 1;
            continue;
        }
        field.push(c);
        any = true;
        i += 1;
    }
    if any || !row.is_empty() || !field.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// csv.DictReader clone: baris kosong dilewati, baris pendek -> None.
pub struct CsvTable {
    pub headers: Vec<String>,
    pub rows: Vec<HashMap<String, Option<String>>>,
}

pub fn parse_csv_dict(text: &str, delim: char) -> Option<CsvTable> {
    let rows = parse_csv(text, delim);
    let mut i = 0;
    while i < rows.len() && rows[i].is_empty() {
        i += 1;
    }
    if i >= rows.len() {
        return None;
    }
    let fnames = rows[i].clone();
    i += 1;
    let mut out: Vec<HashMap<String, Option<String>>> = Vec::new();
    while i < rows.len() {
        let r = &rows[i];
        if r.is_empty() {
            i += 1;
            continue;
        }
        let mut d: HashMap<String, Option<String>> = HashMap::new();
        for (k, name) in fnames.iter().enumerate() {
            // JS: d[fn[k]] = ... — nama duplikat: nilai terakhir menang
            let val = if k < r.len() {
                Some(r[k].clone())
            } else {
                None
            };
            d.insert(name.clone(), val);
        }
        out.push(d);
        i += 1;
    }
    Some(CsvTable {
        headers: fnames,
        rows: out,
    })
}

/// api.readCsvAuto JS: deteksi delimiter dari 8192 karakter pertama,
/// lalu DictReader; error bila tak ada header.
pub fn read_csv_auto(text: &str, name: &str) -> Result<CsvTable, String> {
    let sample: String = text.chars().take(8192).collect();
    let delim = detect_delim(&sample);
    match parse_csv_dict(text, delim) {
        Some(t) => Ok(t),
        None => Err(format!(
            "Tidak dapat membaca file {}: Tidak ada header di {}",
            name, name
        )),
    }
}

// ================= CSV STREAMING (v2.4) =================
//
// read_csv_auto menahan SELURUH isi file dalam memori sekaligus:
// Vec<Vec<String>> intermediate + Vec<HashMap<String, Option<String>>>
// per baris — untuk file 300 ribu baris itu ~300 MB transien per file.
// Dengan 26 file prdDD.csv dibaca berurutan, alokasi kecil yang sudah
// dibebaskan tidak selalu dikembalikan OS -> RSS menetap di puncak
// (dihitung di mesin uji: 300 ribu PLU -> RSS 1,9 GB) dan di PC Windows
// 4 GB (masih menjalankan WebView2) proses DIBUNUH OS = aplikasi close
// sendiri saat proses minor berjalan (laporan pemilik).
//
// CsvRowIter/CsvDictIter mem-parse baris DEMI BARIS dengan semantik
// PERSIS parse_csv/parse_csv_dict (mesin status yang sama), jadi pemakaian
// memori konstan kecil berapa pun besar file-nya. Semantik akses sel via
// pstr_idx/nstr_idx meniru pstr_get/nstr_get (kolom tak ada / baris
// pendek -> "None" / "").

/// Iterator baris CSV dengan semantik persis parse_csv: quote hanya di awal
/// field, escape "" di dalam kutip, newline di dalam kutip ikut terbaca,
/// baris benar-benar kosong tidak menghasilkan baris.
pub struct CsvRowIter<'a> {
    ch: std::iter::Peekable<std::str::Chars<'a>>,
    delim: char,
}

impl<'a> CsvRowIter<'a> {
    pub fn new(text: &'a str, delim: char) -> Self {
        CsvRowIter {
            ch: text.chars().peekable(),
            delim,
        }
    }
}

impl<'a> Iterator for CsvRowIter<'a> {
    type Item = Vec<String>;

    fn next(&mut self) -> Option<Vec<String>> {
        let mut row: Vec<String> = Vec::new();
        let mut field = String::new();
        let mut in_q = false;
        let mut any = false;
        while let Some(c) = self.ch.next() {
            if in_q {
                if c == '"' {
                    if self.ch.peek() == Some(&'"') {
                        field.push('"');
                        let _ = self.ch.next();
                    } else {
                        in_q = false;
                    }
                } else {
                    field.push(c);
                }
                continue;
            }
            if c == '"' && field.is_empty() {
                in_q = true;
                any = true;
                continue;
            }
            if c == '\n' || c == '\r' {
                if c == '\r' && self.ch.peek() == Some(&'\n') {
                    let _ = self.ch.next();
                }
                if any || !row.is_empty() || !field.is_empty() {
                    row.push(std::mem::take(&mut field));
                    return Some(row);
                }
                row.clear();
                field.clear();
                any = false;
                continue;
            }
            if c == self.delim {
                row.push(std::mem::take(&mut field));
                any = true;
                continue;
            }
            field.push(c);
            any = true;
        }
        // akhir teks: baris terakhir tanpa newline
        if any || !row.is_empty() || !field.is_empty() {
            row.push(field);
            Some(row)
        } else {
            None
        }
    }
}

/// DictReader streaming: baris pertama = header (seperti parse_csv_dict);
/// find_col mengembalikan INDEKS kolom dengan semantik find_col_js
/// (trim+lowercase, kandidat berurutan, nama duplikat: kemunculan
/// TERAKHIR menang — persis insert-terakhir-menang HashMap).
pub struct CsvDictIter<'a> {
    rows: CsvRowIter<'a>,
    pub headers: Vec<String>,
    hidx: HashMap<String, usize>,
}

impl<'a> CsvDictIter<'a> {
    pub fn new(text: &'a str, delim: char) -> Option<Self> {
        let mut rows = CsvRowIter::new(text, delim);
        let headers = rows.next()?;
        // peta nama (trim+lower ala find_col_js) -> indeks; duplikat: terakhir
        let mut hidx: HashMap<String, usize> = HashMap::new();
        for (i, h) in headers.iter().enumerate() {
            hidx.insert(crate::jsutil::js_trim(h).to_lowercase(), i);
        }
        Some(CsvDictIter {
            rows,
            headers,
            hidx,
        })
    }

    /// Semantik find_col_js: kandidat pertama yang cocok (trim+lowercase).
    pub fn find_col(&self, candidates: &[&str]) -> Option<usize> {
        for c in candidates {
            if let Some(i) = self.hidx.get(&crate::jsutil::js_trim(c).to_lowercase()) {
                return Some(*i);
            }
        }
        None
    }
}

impl<'a> Iterator for CsvDictIter<'a> {
    type Item = Vec<String>;

    fn next(&mut self) -> Option<Vec<String>> {
        self.rows.next()
    }
}

/// PStr-by-index JS: kolom tak ada / baris pendek -> "None" (str(None) Python).
pub fn pstr_idx(row: &[String], idx: Option<usize>) -> String {
    match idx {
        Some(i) if i < row.len() => row[i].clone(),
        _ => "None".to_string(),
    }
}

/// NStr-by-index JS: kolom tak ada / baris pendek -> "".
pub fn nstr_idx(row: &[String], idx: Option<usize>) -> String {
    match idx {
        Some(i) if i < row.len() => row[i].clone(),
        _ => String::new(),
    }
}

/// Versi streaming read_csv_auto: delimiter dideteksi dari 8192 karakter
/// pertama (sama), baris diparsing satu per satu. Error bila tak ada header.
pub fn read_csv_stream<'a>(text: &'a str, name: &str) -> Result<CsvDictIter<'a>, String> {
    let sample: String = text.chars().take(8192).collect();
    let delim = detect_delim(&sample);
    match CsvDictIter::new(text, delim) {
        Some(t) => Ok(t),
        None => Err(format!(
            "Tidak dapat membaca file {}: Tidak ada header di {}",
            name, name
        )),
    }
}

/// api.findCol JS: cocokkan nama kolom case-insensitive (trim); kandidat
/// berurutan; nama header ASLI yang dikembalikan.
pub fn find_col(headers: &[String], candidates: &[&str]) -> Option<String> {
    let mut norm: HashMap<String, String> = HashMap::new();
    for h in headers {
        norm.insert(h.trim().to_lowercase(), h.clone());
    }
    for c in candidates {
        if let Some(orig) = norm.get(&c.trim().to_lowercase()) {
            return Some(orig.clone());
        }
    }
    None
}

/// Ambil sel: kolom None (tidak ditemukan) -> None; sel short-row -> None.
fn cell<'a>(row: &'a HashMap<String, Option<String>>, col: &Option<String>) -> Option<&'a Option<String>> {
    col.as_ref().and_then(|c| row.get(c))
}

// ================= penulis CSV (persis Python csv utf-8-sig + CRLF) =================

fn csv_field(v: &str, delim: char) -> String {
    if v.contains(delim) || v.contains('"') || v.contains('\n') || v.contains('\r') {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v.to_string()
    }
}

pub fn csv_line(fields: &[&str], delim: char) -> String {
    fields
        .iter()
        .map(|f| csv_field(f, delim))
        .collect::<Vec<_>>()
        .join(&delim.to_string())
}

pub fn csv_join(lines: &[String]) -> String {
    let mut s = lines.join("\r\n");
    s.push_str("\r\n");
    s
}

// ================= tanggal (pathutil) =================

/// api.parseTanggal JS: DD/MM/YYYY; parseInt longgar (prefiks digit);
/// validasi bulan/tahun (tahun 0-99 ditafsir 19xx oleh JS lalu ditolak
/// roundtrip — sama di sini).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tgl {
    pub d: u32,
    pub m: u32,
    pub y: i32,
}

/// parseInt JS: lewati spasi awal, tanda opsional, ambil prefiks digit.
fn js_parse_int(s: &str) -> Option<i32> {
    let t = s.trim_start();
    let b = t.as_bytes();
    let mut i = 0;
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    let v: i64 = t[start..i].parse().unwrap_or(i64::MAX);
    let v = if neg { -v } else { v };
    if v > i32::MAX as i64 {
        return Some(i32::MAX);
    }
    if v < i32::MIN as i64 {
        return Some(i32::MIN);
    }
    Some(v as i32)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

pub fn parse_tanggal(s: &str) -> Option<Tgl> {
    let p: Vec<&str> = s.trim().split('/').collect();
    if p.len() != 3 {
        return None;
    }
    let d = js_parse_int(p[0])?;
    let m = js_parse_int(p[1])?;
    let y = js_parse_int(p[2])?;
    // JS: new Date(y, m-1, d) memetakan tahun 0-99 ke 19xx lalu gagal cek
    // roundtrip (getFullYear() != y) — jadi tahun 2-digit selalu ditolak.
    if !(100..=99999).contains(&y) {
        return None;
    }
    if !(1..=12).contains(&m) {
        return None;
    }
    if d < 1 || d > days_in_month(y, m as u32) as i32 {
        return None;
    }
    Some(Tgl {
        d: d as u32,
        m: m as u32,
        y,
    })
}

/// api.folderBulan JS: "YYMM" (YY = tahun % 100).
pub fn folder_bulan(t: &Tgl) -> String {
    format!("{:02}{:02}", t.y % 100, t.m)
}

fn dd2(n: u32) -> String {
    format!("{:02}", n)
}

// ================= pipeline LINE00 (14 langkah) =================

pub struct NamedText {
    pub name: String,
    pub text: String,
}

pub struct Line00Input {
    pub minor: NamedText,
    pub lpp: NamedText,
    pub hrgbeli: NamedText,
    pub pluline00_text: Option<String>,
    pub ketplu_text: Option<String>,
    pub tanggal: Tgl,
    /// label folder tampilan, mis. "[NPB TITIP]" — dipakai di teks log
    pub base_label: String,
}

#[derive(Serialize, Debug)]
pub struct SavedInfo {
    pub written: Vec<String>,
    pub failed: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct Line00Result {
    pub jumlah_baris_prodmast: usize,
    pub prddd_baris: usize,
    pub jumlah_plu_unik_lpp: usize,
    pub lokasi_cocok: usize,
    pub lokasi_tidak: usize,
    pub kdsb_cocok: usize,
    pub kdsb_tidak: usize,
    pub frac_cocok: usize,
    pub frac_tidak: usize,
    pub minor_toko_cocok: usize,
    pub minor_toko_tidak: usize,
    pub type_hapus: usize,
    pub qty_hapus: usize,
    pub ptag_hapus: usize,
    pub plu_dihapus: usize,
    pub ket_cocok: usize,
    pub ket_tidak: usize,
    pub baris_akhir: usize,
    pub prddd_filename: String,
    pub prddd_folder_name: String,
    pub total_time: String,
    pub saved: SavedInfo,
}

#[derive(Debug)]
pub struct OutFile {
    /// nama unik untuk uji (mis. "prodmast.csv", "2612_prd05.csv")
    pub name: String,
    /// jalur relatif terhadap folder data (pemisah '/')
    pub rel_path: String,
    pub data: String,
    pub virtual_path: bool,
}

#[derive(Debug)]
/// Kesalahan pipeline + log parsial (langkah sebelum kegagalan) agar UI
/// host tampil sama dengan mesin JS yang mencatat langkah 1-3 dulu.
pub struct Line00Error {
    pub message: String,
    pub log: Vec<String>,
}

#[derive(Debug)]
pub struct Line00Output {
    pub log: Vec<String>,
    pub result: Line00Result,
    pub files: Vec<OutFile>,
}

struct Baris {
    plu: String,
    diskripsi: String,
    lokasi: String,
    r#type: String,
    kdsb: String,
    ptag: String,
    qty_lpp: String,
    frac: String,
    minor_toko: String,
    keterangan: String,
}

impl Clone for Baris {
    fn clone(&self) -> Self {
        Baris {
            plu: self.plu.clone(),
            diskripsi: self.diskripsi.clone(),
            lokasi: self.lokasi.clone(),
            r#type: self.r#type.clone(),
            kdsb: self.kdsb.clone(),
            ptag: self.ptag.clone(),
            qty_lpp: self.qty_lpp.clone(),
            frac: self.frac.clone(),
            minor_toko: self.minor_toko.clone(),
            keterangan: self.keterangan.clone(),
        }
    }
}

/// fmt "%.1s" untuk detik (toFixed(1) JS).
fn secs_str(start: &Instant) -> String {
    let s = start.elapsed().as_secs_f64();
    format!("{:.1}", s)
}

pub fn process_line00(inp: &Line00Input) -> Result<Line00Output, Line00Error> {
    let t0 = Instant::now();
    let mut log: Vec<String> = Vec::new();
    const TOTAL: u32 = 14;
    let step = |log: &mut Vec<String>, n: u32, label: &str| {
        log.push(format!("[Step {}/{}] {}", n, TOTAL, label));
    };

    step(&mut log, 1, "Membaca Minor.csv...");
    let minor = match read_csv_auto(&inp.minor.text, &inp.minor.name) {
        Ok(t) => t,
        Err(e) => return Err(Line00Error { message: e, log }),
    };
    log.push(format!(
        "   \u{2713} {} baris ({}s)",
        num_fmt(minor.rows.len() as f64),
        secs_str(&t0)
    ));

    step(&mut log, 2, "Membaca Lpp.csv...");
    let lpp = match read_csv_auto(&inp.lpp.text, &inp.lpp.name) {
        Ok(t) => t,
        Err(e) => return Err(Line00Error { message: e, log }),
    };
    log.push(format!(
        "   \u{2713} {} baris ({}s)",
        num_fmt(lpp.rows.len() as f64),
        secs_str(&t0)
    ));

    step(&mut log, 3, "Membaca hrgbeli.csv...");
    let hrg = match read_csv_auto(&inp.hrgbeli.text, &inp.hrgbeli.name) {
        Ok(t) => t,
        Err(e) => return Err(Line00Error { message: e, log }),
    };
    log.push(format!(
        "   \u{2713} {} baris ({}s)",
        num_fmt(hrg.rows.len() as f64),
        secs_str(&t0)
    ));

    if lpp.rows.is_empty() {
        return Err(Line00Error { message: "Lpp.csv kosong.".to_string(), log });
    }
    if minor.rows.is_empty() {
        return Err(Line00Error { message: "Minor.csv kosong.".to_string(), log });
    }
    if hrg.rows.is_empty() {
        return Err(Line00Error { message: "hrgbeli.csv kosong.".to_string(), log });
    }

    step(&mut log, 4, "Validasi kolom wajib...");
    let m_h = &minor.headers;
    let l_h = &lpp.headers;
    let h_h = &hrg.headers;
    let m_plu = find_col(m_h, &["PLU", "PRDCD", "PRD", "KODE"]);
    let m_plan = find_col(m_h, &["PLANOGRAM", "LOKASI", "LOK", "LT"]);
    let m_type = find_col(m_h, &["TYPE_RAK", "TYPERAK", "TYPE", "TIPE"]);
    let m_frac = find_col(m_h, &["FRACTION", "FRAC"]);
    let m_tok = find_col(m_h, &["MINOR_TOKO", "MINORTOKO", "MTOKO", "MINOR"]);
    let l_plu = find_col(l_h, &["PLU", "PRDCD", "PRD", "KODE"]);
    let l_desc = find_col(l_h, &["DESC2", "DESKRIPSI", "DESC", "DESCRIPTION", "NAMA_BARANG", "NAMABARANG", "NAMA"]);
    let l_ptag = find_col(l_h, &["PTAG", "TAG", "PRICE_TAG", "PRICETAG"]);
    let l_qty = find_col(l_h, &["QTY_LPP", "TOTAL", "QTY", "LPP"]);
    let l_g34 = find_col(l_h, &["G034"]);
    let l_g39 = find_col(l_h, &["G139"]);
    let l_g51 = find_col(l_h, &["G251"]);
    let h_pd = find_col(h_h, &["PRDCD", "PLU", "PRD", "KODE"]);
    let h_kdsb = find_col(h_h, &["KDSB"]);
    let h_frac = find_col(h_h, &["FRAC", "FRACTION"]);

    let mut missing_minor: Vec<&str> = Vec::new();
    if m_plu.is_none() {
        missing_minor.push("PLU");
    }
    if m_plan.is_none() {
        missing_minor.push("PLANOGRAM");
    }
    if m_type.is_none() {
        missing_minor.push("TYPE_RAK");
    }
    let mut missing_lpp: Vec<&str> = Vec::new();
    if l_plu.is_none() {
        missing_lpp.push("PLU");
    }
    let mut missing_hrg: Vec<&str> = Vec::new();
    if h_pd.is_none() {
        missing_hrg.push("PRDCD");
    }
    if h_kdsb.is_none() {
        missing_hrg.push("KDSB");
    }
    if !missing_minor.is_empty() {
        return Err(Line00Error {
            message: format!(
                "Minor.csv kekurangan kolom wajib: {}",
                missing_minor.join(", ")
            ),
            log,
        });
    }
    if !missing_lpp.is_empty() {
        return Err(Line00Error {
            message: format!(
                "Lpp.csv kekurangan kolom wajib: {}",
                missing_lpp.join(", ")
            ),
            log,
        });
    }
    if !missing_hrg.is_empty() {
        return Err(Line00Error {
            message: format!(
                "hrgbeli.csv kekurangan kolom wajib: {}",
                missing_hrg.join(", ")
            ),
            log,
        });
    }

    if m_frac.is_none() && h_frac.is_none() {
        log.push("   [PERINGATAN] Kolom FRACTION/FRAC tidak ditemukan - FRAC akan kosong".to_string());
    } else {
        let sumber = if let Some(mf) = &m_frac {
            format!("Minor.csv '{}'", mf)
        } else {
            format!("hrgbeli.csv '{}'", h_frac.as_deref().unwrap())
        };
        log.push(format!("   Sumber FRAC: {}", sumber));
    }
    match &m_tok {
        Some(mt) => log.push(format!("   Sumber MINOR_TOKO: Minor.csv '{}'", mt)),
        None => log.push("   [PERINGATAN] Kolom MINOR_TOKO tidak ditemukan - minor_toko akan kosong".to_string()),
    }
    match &l_desc {
        Some(ld) => log.push(format!("   Sumber DESC LPP: '{}'", ld)),
        None => log.push("   [PERINGATAN] Kolom DESC LPP tidak ditemukan - diskripsi dari Minor.csv saja".to_string()),
    }
    match &l_ptag {
        Some(lp) => log.push(format!("   Sumber PTAG LPP: '{}'", lp)),
        None => log.push("   [PERINGATAN] Kolom PTAG LPP tidak ditemukan - ptag akan kosong".to_string()),
    }
    let mut qty_src: Vec<String> = Vec::new();
    if let Some(lq) = &l_qty {
        qty_src.push(format!("'{}'", lq));
    }
    if let Some(g) = &l_g34 {
        qty_src.push(format!("G034='{}'", g));
    }
    if !qty_src.is_empty() {
        let extra = if l_g34.is_some() && l_qty.is_some() {
            " (fallback G034+G139+G251 bila TOTAL kosong)"
        } else {
            ""
        };
        log.push(format!("   Sumber QTY LPP: {}{}", qty_src.join(" + "), extra));
    } else {
        log.push("   [PERINGATAN] Kolom QTY LPP tidak ditemukan - qty_lpp akan 0 (baris terhapus filter)".to_string());
    }
    log.push("   \u{2713} Semua kolom wajib ditemukan".to_string());

    step(
        &mut log,
        5,
        &format!("Membangun kamus Minor ({} baris)...", num_fmt(minor.rows.len() as f64)),
    );
    let t5 = Instant::now();
    let mut minor_dict: HashMap<String, (String, String, String, String)> = HashMap::new();
    for row in &minor.rows {
        let plu = norm_plu(&pstr(cell(row, &m_plu).unwrap_or(&None)));
        if plu.is_empty() {
            continue;
        }
        minor_dict.entry(plu).or_insert_with(|| {
            // JS: mFrac ? PStr(row[mFrac]).trim() : "" — kolom tak ada -> ""
            // (PStr(null)="None" hanya berlaku bila kolom ada tapi baris pendek)
            let f = |col: &Option<String>| -> String {
                match col {
                    None => String::new(),
                    Some(_) => pstr(cell(row, col).unwrap_or(&None)).trim().to_string(),
                }
            };
            (f(&m_plan), f(&m_type), f(&m_frac), f(&m_tok))
        });
    }
    log.push(format!(
        "   \u{2713} {} PLU unik ({}s)",
        num_fmt(minor_dict.len() as f64),
        secs_str(&t5)
    ));

    step(
        &mut log,
        6,
        &format!("Membangun kamus hrgbeli ({} baris)...", num_fmt(hrg.rows.len() as f64)),
    );
    let t6 = Instant::now();
    let mut hrg_dict: HashMap<String, (String, String)> = HashMap::new();
    for row in &hrg.rows {
        let plu = norm_plu(&pstr(cell(row, &h_pd).unwrap_or(&None)));
        if plu.is_empty() {
            continue;
        }
        let kdsb_v = pstr(cell(row, &h_kdsb).unwrap_or(&None)).trim().to_string();
        let frac_h = match &h_frac {
            Some(_) => pstr(cell(row, &h_frac).unwrap_or(&None)).trim().to_string(),
            None => String::new(),
        };
        match hrg_dict.get_mut(&plu) {
            None => {
                hrg_dict.insert(plu, (kdsb_v, frac_h));
            }
            Some(existing) => {
                if existing.0.is_empty() && !kdsb_v.is_empty() {
                    existing.0 = kdsb_v;
                }
                if existing.1.is_empty() && !frac_h.is_empty() {
                    existing.1 = frac_h;
                }
            }
        }
    }
    let kdsb_terisi = hrg_dict.values().filter(|(k, _)| !k.is_empty()).count();
    log.push(format!(
        "   \u{2713} {} PRDCD unik, {} dengan KDSB ({}s)",
        num_fmt(hrg_dict.len() as f64),
        num_fmt(kdsb_terisi as f64),
        secs_str(&t6)
    ));

    step(&mut log, 7, "Membangun kamus ketplu...");
    let mut ket_dict: HashMap<String, String> = HashMap::new();
    if let Some(ket_text) = &inp.ketplu_text {
        let kp = parse_csv_dict(ket_text, detect_delim(&ket_text.chars().take(8192).collect::<String>()));
        if let Some(kp) = kp {
            let kp_plu = find_col(&kp.headers, &["PLU"]);
            let kp_ket = find_col(&kp.headers, &["KETERANGAN", "KET"]);
            if let (Some(kp_plu), Some(kp_ket)) = (kp_plu, kp_ket) {
                for row in &kp.rows {
                    let raw = nstr(cell(row, &Some(kp_plu.clone())).unwrap_or(&None))
                        .trim()
                        .to_string();
                    if raw.is_empty() {
                        continue;
                    }
                    let km = norm_plu(&raw);
                    let ket = nstr(cell(row, &Some(kp_ket.clone())).unwrap_or(&None))
                        .trim()
                        .to_string();
                    if !km.is_empty() && !ket_dict.contains_key(&km) {
                        ket_dict.insert(km, ket);
                    }
                }
            }
        }
        log.push(format!(
            "   \u{2713} {} PLU unik di ketplu",
            num_fmt(ket_dict.len() as f64)
        ));
    } else {
        log.push("   [PERINGATAN] ketplu.csv belum diupload - keterangan akan kosong".to_string());
    }

    step(&mut log, 8, "Membangun kamus pluline00...");
    let mut pluline_dict: HashMap<String, String> = HashMap::new();
    if let Some(pl_text) = &inp.pluline00_text {
        let pr = parse_csv(pl_text, detect_delim(&pl_text.chars().take(8192).collect::<String>()));
        if !pr.is_empty() {
            let fc = pr[0]
                .first()
                .map(|s| s.trim().to_lowercase())
                .unwrap_or_default();
            let st = if fc == "plu" { 1 } else { 0 };
            for rr in pr.iter().skip(st) {
                if rr.is_empty() {
                    continue;
                }
                let praw = rr[0].trim().to_string();
                if praw.is_empty() {
                    continue;
                }
                let pm = norm_plu(&praw);
                if !pm.is_empty() && !pluline_dict.contains_key(&pm) {
                    pluline_dict.insert(pm, praw);
                }
            }
            log.push(format!(
                "   \u{2713} {} PLU akan dikeluarkan",
                num_fmt(pluline_dict.len() as f64)
            ));
        } else {
            log.push("   pluline00.csv kosong, tidak ada PLU yang dikeluarkan".to_string());
        }
    } else {
        log.push("   pluline00.csv belum diupload - tidak ada PLU yang dikeluarkan".to_string());
    }

    step(
        &mut log,
        9,
        &format!(
            "LEFT JOIN LPP dengan Minor & hrgbeli ({} baris)...",
            num_fmt(lpp.rows.len() as f64)
        ),
    );
    let t9 = Instant::now();
    let mut prodmast: Vec<Baris> = Vec::new();
    let mut prddd: Vec<Baris> = Vec::new();
    let mut plu_unik: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut plu_prddd: std::collections::HashSet<String> = std::collections::HashSet::new();
    let (mut lok_c, mut lok_t) = (0usize, 0usize);
    let (mut kd_c, mut kd_t) = (0usize, 0usize);
    let (mut fr_c, mut fr_t) = (0usize, 0usize);
    let (mut mt_c, mut mt_t) = (0usize, 0usize);
    for row in &lpp.rows {
        let plu_asli = pstr(cell(row, &l_plu).unwrap_or(&None)).trim().to_string();
        let plu = norm_plu(&plu_asli);
        let desc2 = match &l_desc {
            Some(_) => pstr(cell(row, &l_desc).unwrap_or(&None)).trim().to_string(),
            None => String::new(),
        };
        let ptag = match &l_ptag {
            Some(_) => pstr(cell(row, &l_ptag).unwrap_or(&None)).trim().to_string(),
            None => String::new(),
        };
        let mut qty = String::new();
        if l_qty.is_some() {
            qty = pstr(cell(row, &l_qty).unwrap_or(&None)).trim().to_string();
        }
        if qty.is_empty() && l_g34.is_some() {
            let g = |col: &Option<String>| -> f64 {
                if col.is_none() {
                    return 0.0;
                }
                let v = pstr(cell(row, col).unwrap_or(&None));
                let v = v.trim();
                if v.is_empty() {
                    return 0.0;
                }
                to_number(v)
            };
            let tot = g(&l_g34) + g(&l_g39) + g(&l_g51);
            qty = format_js_qty(tot);
        }
        plu_unik.insert(plu.clone());
        let mdata = minor_dict.get(&plu);
        let (mut lokasi, mut tipe) = (String::new(), String::new());
        if let Some(md) = mdata {
            lokasi = md.0.clone();
            tipe = md.1.clone();
            lok_c += 1;
        } else {
            lok_t += 1;
        }
        let hdata = hrg_dict.get(&plu).cloned().unwrap_or_default();
        let kdsb = hdata.0.clone();
        if kdsb.is_empty() {
            kd_t += 1;
        } else {
            kd_c += 1;
        }
        let mut frac = String::new();
        if let Some(md) = mdata {
            if !md.2.is_empty() {
                frac = md.2.clone();
            }
        }
        if frac.is_empty() {
            frac = hdata.1.clone();
        }
        if frac.is_empty() {
            fr_t += 1;
        } else {
            fr_c += 1;
        }
        let mut mtoko = String::new();
        if let Some(md) = mdata {
            if !md.3.is_empty() {
                mtoko = md.3.clone();
                mt_c += 1;
            } else {
                mt_t += 1;
            }
        } else {
            mt_t += 1;
        }
        prodmast.push(Baris {
            plu: plu_asli.clone(),
            diskripsi: desc2.clone(),
            lokasi: lokasi.clone(),
            r#type: tipe.clone(),
            kdsb: kdsb.clone(),
            ptag: ptag.clone(),
            qty_lpp: qty.clone(),
            frac: String::new(),
            minor_toko: String::new(),
            keterangan: String::new(),
        });
        if !plu_prddd.contains(&plu) {
            plu_prddd.insert(plu.clone());
            prddd.push(Baris {
                plu: plu_asli,
                diskripsi: desc2,
                lokasi,
                r#type: tipe,
                kdsb,
                ptag,
                frac,
                minor_toko: mtoko,
                qty_lpp: qty,
                keterangan: String::new(),
            });
        }
    }
    log.push(format!(
        "   \u{2713} {} baris PRODMAST, {} baris prdDD ({}s)",
        num_fmt(prodmast.len() as f64),
        num_fmt(prddd.len() as f64),
        secs_str(&t9)
    ));
    log.push(format!(
        "   Lokasi: {} cocok / {} tidak",
        num_fmt(lok_c as f64),
        num_fmt(lok_t as f64)
    ));
    log.push(format!(
        "   KDSB: {} cocok / {} tidak",
        num_fmt(kd_c as f64),
        num_fmt(kd_t as f64)
    ));
    log.push(format!(
        "   FRAC: {} cocok / {} tidak",
        num_fmt(fr_c as f64),
        num_fmt(fr_t as f64)
    ));
    log.push(format!(
        "   MINOR_TOKO: {} cocok / {} tidak",
        num_fmt(mt_c as f64),
        num_fmt(mt_t as f64)
    ));

    step(&mut log, 10, "Menyimpan prodmast.csv + copy ke line00.csv...");
    let mut lines: Vec<String> = vec![csv_line(
        &["plu", "diskripsi", "lokasi", "type", "kdsb", "ptag", "qty_lpp"],
        ',',
    )];
    for p in &prodmast {
        lines.push(csv_line(
            &[&p.plu, &p.diskripsi, &p.lokasi, &p.r#type, &p.kdsb, &p.ptag, &p.qty_lpp],
            ',',
        ));
    }
    let prodmast_csv = csv_join(&lines);
    log.push(format!(
        "   \u{2713} prodmast.csv: {} baris",
        num_fmt(prodmast.len() as f64)
    ));
    log.push("   \u{2713} Copy ke line00.csv (akan difilter di step berikutnya)".to_string());

    step(&mut log, 11, "Filter line00.csv (type, qty_lpp, ptag, pluline00)...");
    let (mut type_hapus, mut qty_hapus, mut ptag_hapus, mut plu_hapus) = (0usize, 0usize, 0usize, 0usize);
    let mut cleaned: Vec<Baris> = Vec::new();
    for p in &prodmast {
        let tv = p.r#type.trim().to_uppercase();
        let pv = p.ptag.trim().to_uppercase();
        let qv = to_number(&p.qty_lpp);
        if tv != "TDKPICK" {
            type_hapus += 1;
            continue;
        }
        if qv <= 0.0 {
            qty_hapus += 1;
            continue;
        }
        if pv == "R" || pv == "N" || pv == "F" {
            ptag_hapus += 1;
            continue;
        }
        if pluline_dict.contains_key(&norm_plu(&p.plu)) {
            plu_hapus += 1;
            continue;
        }
        cleaned.push(p.clone());
    }
    log.push(format!(
        "   Dihapus type!=TDKPICK: {} | qty<=0: {} | ptag R/N/F: {} | pluline00: {}",
        num_fmt(type_hapus as f64),
        num_fmt(qty_hapus as f64),
        num_fmt(ptag_hapus as f64),
        num_fmt(plu_hapus as f64)
    ));
    log.push(format!("   Sisa: {} baris", num_fmt(cleaned.len() as f64)));

    step(&mut log, 12, "Tambah kolom keterangan dari ketplu...");
    let (mut ket_c, mut ket_t) = (0usize, 0usize);
    for p in cleaned.iter_mut() {
        let km2 = norm_plu(&p.plu);
        let kt = ket_dict.get(&km2).cloned().unwrap_or_default();
        if kt.is_empty() {
            ket_t += 1;
        } else {
            ket_c += 1;
        }
        p.keterangan = kt;
    }
    log.push(format!(
        "   Keterangan: {} cocok / {} tidak",
        num_fmt(ket_c as f64),
        num_fmt(ket_t as f64)
    ));

    step(&mut log, 13, "Menyimpan line00.csv (8 kolom)...");
    let mut lines: Vec<String> = vec![csv_line(
        &["plu", "diskripsi", "lokasi", "type", "kdsb", "ptag", "qty_lpp", "keterangan"],
        ',',
    )];
    for p in &cleaned {
        lines.push(csv_line(
            &[&p.plu, &p.diskripsi, &p.lokasi, &p.r#type, &p.kdsb, &p.ptag, &p.qty_lpp, &p.keterangan],
            ',',
        ));
    }
    let line00_csv = csv_join(&lines);
    log.push(format!(
        "   \u{2713} line00.csv: {} baris",
        num_fmt(cleaned.len() as f64)
    ));

    let dd_s = dd2(inp.tanggal.d);
    let prddd_name = format!("prd{}.csv", dd_s);
    let folder_name = folder_bulan(&inp.tanggal);
    step(
        &mut log,
        14,
        &format!(
            "Menyimpan {} (9 kolom dengan FRAC + MINOR_TOKO) + copy ke folder YYMM...",
            prddd_name
        ),
    );
    let mut lines: Vec<String> = vec![csv_line(
        &["plu", "diskripsi", "lokasi", "type", "kdsb", "ptag", "frac", "minor_toko", "qty_lpp"],
        ',',
    )];
    for q in &prddd {
        lines.push(csv_line(
            &[&q.plu, &q.diskripsi, &q.lokasi, &q.r#type, &q.kdsb, &q.ptag, &q.frac, &q.minor_toko, &q.qty_lpp],
            ',',
        ));
    }
    let prddd_csv = csv_join(&lines);
    log.push(format!(
        "   \u{2713} {}: {} baris",
        prddd_name,
        num_fmt(prddd.len() as f64)
    ));
    log.push(format!(
        "   \u{2713} Folder YYMM: {}\\output\\{}",
        inp.base_label, folder_name
    ));
    log.push(format!(
        "   \u{2713} Copy: {}\\output\\{}\\{}",
        inp.base_label, folder_name, prddd_name
    ));

    let total = secs_str(&t0);
    log.push(String::new());
    log.push(format!("\u{2705} Proses selesai dalam {} detik!", total));

    let files = vec![
        OutFile {
            name: "prodmast.csv".to_string(),
            rel_path: format!("update/prodmast.csv"),
            data: prodmast_csv.clone(),
            virtual_path: false,
        },
        OutFile {
            name: prddd_name.clone(),
            rel_path: format!("update/{}", prddd_name),
            data: prddd_csv.clone(),
            virtual_path: false,
        },
        OutFile {
            name: "line00.csv".to_string(),
            rel_path: "output/line00.csv".to_string(),
            data: line00_csv.clone(),
            virtual_path: false,
        },
        OutFile {
            name: format!("{}_{}", folder_name, prddd_name),
            rel_path: format!("output/{}/{}", folder_name, prddd_name),
            data: prddd_csv.clone(),
            virtual_path: true,
        },
    ];

    Ok(Line00Output {
        log,
        result: Line00Result {
            jumlah_baris_prodmast: prodmast.len(),
            prddd_baris: prddd.len(),
            jumlah_plu_unik_lpp: plu_unik.len(),
            lokasi_cocok: lok_c,
            lokasi_tidak: lok_t,
            kdsb_cocok: kd_c,
            kdsb_tidak: kd_t,
            frac_cocok: fr_c,
            frac_tidak: fr_t,
            minor_toko_cocok: mt_c,
            minor_toko_tidak: mt_t,
            type_hapus,
            qty_hapus,
            ptag_hapus,
            plu_dihapus: plu_hapus,
            ket_cocok: ket_c,
            ket_tidak: ket_t,
            baris_akhir: cleaned.len(),
            prddd_filename: prddd_name,
            prddd_folder_name: folder_name,
            total_time: total,
            saved: SavedInfo {
                written: Vec::new(),
                failed: Vec::new(),
            },
        },
        files,
    })
}

/// String(angka) JS untuk qty fallback G034 (dipakai bila TOTAL kosong).
/// Math.trunc dulu bila bulat; jaga "-0" tetap "0" seperti String() JS.
fn format_js_qty(v: f64) -> String {
    if is_int(v) {
        let t = v.trunc();
        let s = format!("{}", t);
        if s == "-0" {
            "0".to_string()
        } else {
            s
        }
    } else {
        format!("{}", v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2.4: parser streaming WAJIB setia 1:1 dengan parser memori lama
    /// (read_csv_auto) pada semua jenis teks aneh: quote, escape "", CRLF,
    /// LF, baris kosong, baris pendek/panjang, kolom duplikat, delimiter
    /// non-koma, BOM di header, baris terakhir tanpa newline. Diferensial
    /// penuh: hasil akses sel lama (HashMap) vs baru (indeks) harus identik.
    #[test]
    fn test_parser_streaming_identik_memori() {
        let teks_uji: Vec<&str> = vec![
            "a,b,c\r\n1,2,3\r\n4,5,6",
            "a,b,c\n1,2,3\n",
            "\r\n\r\na,b\r\nx,y",
            "a;b;c\r\n1;2;3\r\n",
            "a\tb\r\n1\t2",
            "\"plu\",\"ket\"\r\n\"12\",\"a\"\"b\"\r\n",
            "\"multi\nline\",b\r\nval,2\r\n",
            "a,a,b\r\n1,2,3\r\n",
            "\u{FEFF}plu,frac\r\n12,3\r\n",
            "a,b,c\r\nshort\r\n",
            "a,b,c\r\n1,2,3,4,5\r\n",
            "a,b\r\n\"\",x\r\n",
            "a,b\r\n\"quoted,,with\",x\r\n",
            "a,b\r\n\r\n1,2\r\n\r\n",
            "a,b\r\nv,\"end\"",
            "\"a\",\"b\"\r\n\"1\",\"2\"",
        ];
        for t in teks_uji {
            // parser lama (memori penuh)
            let old = match read_csv_auto(t, "uji") {
                Ok(o) => o,
                Err(e) => panic!("parser lama gagal: {} | teks: {:?}", e, t),
            };
            // parser baru (streaming)
            let new = match read_csv_stream(t, "uji") {
                Ok(o) => o,
                Err(e) => panic!("parser baru gagal: {} | teks: {:?}", e, t),
            };
            assert_eq!(old.headers, new.headers, "header beda: {:?}", t);
            // semua pasangan nama-kolom (termasuk duplikat) dari header
            let mut cols: Vec<String> = old.headers.clone();
            cols.push("tak_ada".to_string());
            // kumpulkan baris kedua mesin (header streaming disalin dulu)
            let old_rows: Vec<HashMap<String, Option<String>>> = old.rows.clone();
            let new_headers = new.headers.clone();
            let new_rows: Vec<Vec<String>> = new.collect();
            assert_eq!(
                old_rows.len(),
                new_rows.len(),
                "jumlah baris beda: {:?}",
                t
            );
            // peta nama -> indeks TERAKHIR (semantik dup: nilai terakhir menang)
            let mut hidx: HashMap<String, usize> = HashMap::new();
            for (i, h) in new_headers.iter().enumerate() {
                hidx.insert(h.clone(), i);
            }
            for (ri, orow) in old_rows.iter().enumerate() {
                let nrow = &new_rows[ri];
                for c in &cols {
                    // akses lama
                    let old_pstr = match orow.get(c) {
                        Some(Some(v)) => v.clone(),
                        _ => "None".to_string(),
                    };
                    let old_nstr = match orow.get(c) {
                        Some(Some(v)) => v.clone(),
                        _ => String::new(),
                    };
                    // akses baru
                    let idx = hidx.get(c).copied();
                    let new_pstr = pstr_idx(nrow, idx);
                    let new_nstr = nstr_idx(nrow, idx);
                    assert_eq!(
                        old_pstr, new_pstr,
                        "PStr beda kolom '{}' baris {}: {:?}",
                        c, ri, t
                    );
                    assert_eq!(
                        old_nstr, new_nstr,
                        "NStr beda kolom '{}' baris {}: {:?}",
                        c, ri, t
                    );
                }
            }
            // find_col kandidat harus sepakat (nama asli vs indeks)
            for c in ["A", "a", "b", "PLU", "tak_ada"] {
                let o = find_col(&old.headers, &[c]);
                let n = new_rows_header_find(&new_headers, c);
                assert_eq!(o.is_some(), n.is_some(), "find_col beda utk {}: {:?}", c, t);
            }
        }
    }

    fn new_rows_header_find(headers: &[String], cand: &str) -> Option<usize> {
        let mut hidx: HashMap<String, usize> = HashMap::new();
        for (i, h) in headers.iter().enumerate() {
            hidx.insert(h.trim().to_lowercase(), i);
        }
        hidx.get(&cand.trim().to_lowercase()).copied()
    }

    #[test]
    fn test_js_round() {
        assert_eq!(js_round(2.5), 3);
        assert_eq!(js_round(-2.5), -2); // JS: Math.round(-2.5) == -2
        assert_eq!(js_round(2.4), 2);
        assert_eq!(js_round(-2.6), -3);
    }

    #[test]
    fn test_num_fmt() {
        assert_eq!(num_fmt(1234567.0), "1.234.567");
        assert_eq!(num_fmt(999.0), "999");
        assert_eq!(num_fmt(1000.0), "1.000");
        assert_eq!(num_fmt(42.0), "42");
    }

    #[test]
    fn test_norm_plu() {
        assert_eq!(norm_plu(" 0001 "), "1");
        assert_eq!(norm_plu("0000"), "0");
        assert_eq!(norm_plu("  ABC "), "abc");
        assert_eq!(norm_plu("12A3"), "12a3");
        assert_eq!(norm_plu(""), "");
    }

    #[test]
    fn test_try_float() {
        assert_eq!(try_float("3.5"), Some(3.5));
        assert_eq!(try_float("-2"), Some(-2.0));
        assert_eq!(try_float("1e3"), Some(1000.0));
        assert_eq!(try_float("007"), Some(7.0));
        assert_eq!(try_float("0x1F"), None);
        assert_eq!(try_float("0b101"), None);
        assert_eq!(try_float("abc"), None);
        assert_eq!(try_float(""), None);
        assert_eq!(try_float(" 2,5 "), None); // koma bukan titik desimal
        assert_eq!(try_float(".5"), Some(0.5));
        assert_eq!(try_float("1."), Some(1.0));
    }

    #[test]
    fn test_detect_delim() {
        assert_eq!(detect_delim("a;b;c\n1;2;3"), ';');
        assert_eq!(detect_delim("a\tb\tc\n"), '\t');
        assert_eq!(detect_delim("a|b|c\n"), '|');
        assert_eq!(detect_delim("a,b,c\n1,2,3"), ',');
        assert_eq!(detect_delim("tanpa pemisah"), ',');
        // sampel tanpa baris pertama berisi delimiter -> hitung seluruh sampel
        assert_eq!(detect_delim("x\n1;2;3\n4;5;6"), ';');
    }

    #[test]
    fn test_parse_csv() {
        let rows = parse_csv("a,b\n1,\"2,5\"\n\"kutip\"\"dalam\",3\n", ',');
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], vec!["a", "b"]);
        assert_eq!(rows[1], vec!["1", "2,5"]);
        assert_eq!(rows[2], vec!["kutip\"dalam", "3"]);
        // baris kosong tidak menghasilkan baris
        let r2 = parse_csv("\n\na,b\n\n", ',');
        assert_eq!(r2.len(), 1);
        // CRLF dan tanpa newline akhir
        let r3 = parse_csv("a,b\r\n1,2", ',');
        assert_eq!(r3.len(), 2);
        assert_eq!(r3[1], vec!["1", "2"]);
        // newline di dalam kutip
        let r4 = parse_csv("\"baris\nbaru\",x\n", ',');
        assert_eq!(r4[0][0], "baris\nbaru");
    }

    #[test]
    fn test_parse_csv_dict_short_row() {
        let t = parse_csv_dict("PLU,NAMA,KDSB\n1,Sabun\n", ',').unwrap();
        assert_eq!(t.headers, vec!["PLU", "NAMA", "KDSB"]);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.rows[0].get("KDSB"), Some(&None));
        assert_eq!(t.rows[0].get("NAMA"), Some(&Some("Sabun".to_string())));
    }

    #[test]
    fn test_find_col() {
        let h: Vec<String> = [" plu ", "Type_Rak", "FRAC"].iter().map(|s| s.to_string()).collect();
        assert_eq!(find_col(&h, &["PLU"]), Some(" plu ".to_string()));
        assert_eq!(find_col(&h, &["TYPE_RAK", "TYPE"]), Some("Type_Rak".to_string()));
        assert_eq!(find_col(&h, &["KDSB", "FRACTION", "FRAC"]), Some("FRAC".to_string()));
        assert_eq!(find_col(&h, &["TIDAK_ADA"]), None);
    }

    #[test]
    fn test_parse_tanggal() {
        let t = parse_tanggal("05/12/2026").unwrap();
        assert_eq!((t.d, t.m, t.y), (5, 12, 2026));
        assert_eq!(folder_bulan(&t), "2612");
        let t2 = parse_tanggal("31/01/2026").unwrap();
        assert_eq!(folder_bulan(&t2), "2601");
        assert_eq!(dd2(t2.d), "31");
        assert!(parse_tanggal("30/02/2026").is_none()); // Feb bukan kabisat
        assert!(parse_tanggal("29/02/2024").is_some());
        assert!(parse_tanggal("5/12/2026").is_some()); // parseInt longgar
        assert!(parse_tanggal("05/12/26").is_none()); // tahun 2-digit ditolak (JS roundtrip)
        assert!(parse_tanggal("05-12-2026").is_none());
        assert!(parse_tanggal("05/13/2026").is_none());
        assert!(parse_tanggal("").is_none());
    }

    #[test]
    fn test_csv_join() {
        let lines = vec!["a,b".to_string(), "1,2".to_string()];
        assert_eq!(csv_join(&lines), "a,b\r\n1,2\r\n");
        assert_eq!(csv_line(&["x,y", "q\"z"], ','), "\"x,y\",\"q\"\"z\"");
    }

    #[test]
    fn test_pipeline_error_lpp_kosong() {
        let r = process_line00(&Line00Input {
            minor: NamedText { name: "Minor.csv".into(), text: "PLU,PLANOGRAM,TYPE_RAK\n0001,A,TDKPICK\n".into() },
            lpp: NamedText { name: "Lpp.csv".into(), text: "PLU,DESC2\n".into() },
            hrgbeli: NamedText { name: "hrgbeli.csv".into(), text: "PRDCD,KDSB\n0001,SB\n".into() },
            pluline00_text: None,
            ketplu_text: None,
            tanggal: Tgl { d: 5, m: 12, y: 2026 },
            base_label: "[X]".into(),
        });
        assert_eq!(r.unwrap_err().message, "Lpp.csv kosong.");
    }

    #[test]
    fn test_pipeline_error_kolom_wajib() {
        let r = process_line00(&Line00Input {
            minor: NamedText { name: "Minor.csv".into(), text: "KODEBARANG,PLANOGRAM,TYPE_RAK\n0001,A,TDKPICK\n".into() },
            lpp: NamedText { name: "Lpp.csv".into(), text: "PLU,DESC2,QTY_LPP\n0001,Sabun,3\n".into() },
            hrgbeli: NamedText { name: "hrgbeli.csv".into(), text: "PRDCD,KDSB\n0001,SB\n".into() },
            pluline00_text: None,
            ketplu_text: None,
            tanggal: Tgl { d: 5, m: 12, y: 2026 },
            base_label: "[X]".into(),
        });
        assert_eq!(r.unwrap_err().message, "Minor.csv kekurangan kolom wajib: PLU");
    }

    // ================= GOLDEN TEST vs mesin JS asli =================

    fn golden_dir() -> String {
        format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"))
    }

    /// Ganti "(12.3s)" -> "(Ts)" agar waktu tak membuat uji goyah.
    fn norm_secs(s: &str) -> String {
        let ch: Vec<char> = s.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < ch.len() {
            if ch[i].is_ascii_digit() {
                let mut j = i;
                let mut seen_dot = false;
                while j < ch.len() && (ch[j].is_ascii_digit() || (ch[j] == '.' && !seen_dot)) {
                    if ch[j] == '.' {
                        seen_dot = true;
                    }
                    j += 1;
                }
                if seen_dot && j < ch.len() && ch[j] == 's' {
                    out.push_str("Ts");
                    i = j + 1;
                    continue;
                }
            }
            out.push(ch[i]);
            i += 1;
        }
        out
    }

    /// Ganti "dalam 12.3 detik" -> "dalam T detik".
    fn norm_total(s: &str) -> String {
        if let Some(pos) = s.find("dalam ") {
            let rest = &s[pos + 6..];
            let ch: Vec<char> = rest.chars().collect();
            let mut j = 0;
            let mut seen_dot = false;
            while j < ch.len() && (ch[j].is_ascii_digit() || (ch[j] == '.' && !seen_dot)) {
                if ch[j] == '.' {
                    seen_dot = true;
                }
                j += 1;
            }
            if seen_dot && rest.chars().skip(j).take(6).collect::<String>() == " detik" {
                return format!("{}dalam T detik", &s[..pos]);
            }
        }
        s.to_string()
    }

    fn norm_log_line(s: &str) -> String {
        norm_total(&norm_secs(s))
    }

    #[test]
    fn test_golden_line00() {
        let path = format!("{}/golden-line00.json", golden_dir());
        let data = std::fs::read_to_string(&path).expect("fixture golden-line00.json harus ada");
        let scenarios: Vec<serde_json::Value> = serde_json::from_str(&data).unwrap();

        assert!(scenarios.len() >= 5, "minimal 5 skenario golden");
        for sc in &scenarios {
            let name = sc["name"].as_str().unwrap();
            let tgl_arr = &sc["tanggal"];
            let tgl = Tgl {
                d: tgl_arr[2].as_u64().unwrap() as u32,
                m: tgl_arr[1].as_u64().unwrap() as u32,
                y: tgl_arr[0].as_i64().unwrap() as i32,
            };
            let inp = Line00Input {
                minor: NamedText {
                    name: sc["minor"]["name"].as_str().unwrap().to_string(),
                    text: sc["minor"]["text"].as_str().unwrap().to_string(),
                },
                lpp: NamedText {
                    name: sc["lpp"]["name"].as_str().unwrap().to_string(),
                    text: sc["lpp"]["text"].as_str().unwrap().to_string(),
                },
                hrgbeli: NamedText {
                    name: sc["hrgbeli"]["name"].as_str().unwrap().to_string(),
                    text: sc["hrgbeli"]["text"].as_str().unwrap().to_string(),
                },
                pluline00_text: sc["pluline00Text"].as_str().map(|s| s.to_string()),
                ketplu_text: sc["ketpluText"].as_str().map(|s| s.to_string()),
                tanggal: tgl,
                base_label: "[FOLDER DATA BELUM DIPILIH]".to_string(),
            };
            let golden_log: Vec<String> = sc["log"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                // baris "Tersimpan" berasal dari saveOutputs (jembatan file),
                // bukan dari pipeline — mesin Rust menuliskannya di endpoint.
                .filter(|l| !l.starts_with("   \u{2713} Tersimpan:"))
                .collect();

            match process_line00(&inp) {
                Err(e) => {
                    let golden_err = sc["error"].as_str().unwrap_or("(tanpa error)");
                    assert_eq!(e.message, golden_err, "skenario {}: pesan error beda", name);
                }
                Ok(out) => {
                    assert!(sc.get("error").is_none(), "skenario {}: seharusnya error", name);

                    // 1) isi file output harus identik byte-per-byte
                    let golden_files = sc["files"].as_array().unwrap();
                    assert_eq!(out.files.len(), golden_files.len(), "skenario {}: jumlah file", name);
                    for (i, gf) in golden_files.iter().enumerate() {
                        let rf = &out.files[i];
                        assert_eq!(rf.name, gf["name"].as_str().unwrap(), "skenario {}: nama file", name);
                        assert_eq!(rf.data, gf["data"].as_str().unwrap(), "skenario {}: isi file {}", name, rf.name);
                    }

                    // 2) angka ringkasan harus identik
                    let r = &out.result;
                    let g = &sc["result"];
                    for key in [
                        "jumlah_baris_prodmast", "prddd_baris", "jumlah_plu_unik_lpp",
                        "lokasi_cocok", "lokasi_tidak", "kdsb_cocok", "kdsb_tidak",
                        "frac_cocok", "frac_tidak", "minor_toko_cocok", "minor_toko_tidak",
                        "type_hapus", "qty_hapus", "ptag_hapus", "plu_dihapus",
                        "ket_cocok", "ket_tidak", "baris_akhir",
                    ] {
                        let gv = g[key].as_u64().unwrap();
                        let rv = match key {
                            "jumlah_baris_prodmast" => r.jumlah_baris_prodmast as u64,
                            "prddd_baris" => r.prddd_baris as u64,
                            "jumlah_plu_unik_lpp" => r.jumlah_plu_unik_lpp as u64,
                            "lokasi_cocok" => r.lokasi_cocok as u64,
                            "lokasi_tidak" => r.lokasi_tidak as u64,
                            "kdsb_cocok" => r.kdsb_cocok as u64,
                            "kdsb_tidak" => r.kdsb_tidak as u64,
                            "frac_cocok" => r.frac_cocok as u64,
                            "frac_tidak" => r.frac_tidak as u64,
                            "minor_toko_cocok" => r.minor_toko_cocok as u64,
                            "minor_toko_tidak" => r.minor_toko_tidak as u64,
                            "type_hapus" => r.type_hapus as u64,
                            "qty_hapus" => r.qty_hapus as u64,
                            "ptag_hapus" => r.ptag_hapus as u64,
                            "plu_dihapus" => r.plu_dihapus as u64,
                            "ket_cocok" => r.ket_cocok as u64,
                            "ket_tidak" => r.ket_tidak as u64,
                            "baris_akhir" => r.baris_akhir as u64,
                            _ => unreachable!(),
                        };
                        assert_eq!(rv, gv, "skenario {}: field {}", name, key);
                    }
                    assert_eq!(r.prddd_filename, g["prddd_filename"].as_str().unwrap(), "skenario {}", name);
                    assert_eq!(r.prddd_folder_name, g["prddd_folder_name"].as_str().unwrap(), "skenario {}", name);

                    // 3) log harus identik (waktu dinormalisasi)
                    assert_eq!(out.log.len(), golden_log.len(), "skenario {}: jumlah baris log", name);
                    for (i, gl) in golden_log.iter().enumerate() {
                        assert_eq!(
                            norm_log_line(&out.log[i]),
                            norm_log_line(gl),
                            "skenario {}: log baris {}\n  rust: {:?}\n  js  : {:?}",
                            name,
                            i + 1,
                            out.log[i],
                            gl
                        );
                    }
                }
            }
        }
    }
}
