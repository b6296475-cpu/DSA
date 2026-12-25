// Mesin PERUBAHAN FRAC / KDSB / MINOR native (port 1:1 dari mesin JavaScript
// "PROSES PERUBAHAN MINOR / KDSB / FRAC" di assets/index.html, yang sendirinya
// port 1:1 dari Python perubahan_frac.py / perubahan_kdsb.py / perubahan_minor.py).
//
// Di dalam exe (host) mesin ini berjalan di Rust lewat POST /api/convert/perubahan;
// halaman memanggilnya dulu (native-dulu, pola v1.77/v1.78) lalu memakai mesin JS
// bila host tidak tersedia. Perilaku kedua mesin dijaga identik lewat uji
// golden-vector (tests/fixtures/golden-perubahan.json) yang dibangkitkan dari
// mesin JS asli.
//
// Prinsip port: setia pada JS, termasuk quirk:
// - trim() JavaScript MENGHAPUS \uFEFF (BOM) — Rust tidak; pakai js_trim di sini.
// - kolom pertama file ber-BOM tetap membawa BOM pada nama kolomnya; find_col JS
//   mengembalikan nama ASLI (dengan BOM) yang juga dipakai sebagai kunci dict baris.
// - PStr JS (str(None) Python): sel baris yang hilang (baris pendek) -> "None".
//   NStr JS: -> "". Keduanya dipakai persis di tempat yang sama seperti JS.
// - \s pada regex JS juga mencakup \uFEFF (normAll).
// - Number() JS ketat (bukan parse f64 Rust yang menerima "inf"/"nan").
// - penulis XLSX = zipStore OOXML (STORE, tanpa timestamp) — byte-exact dengan JS.
// - v2.2: History XLSX ditulis STREAMING langsung ke file (memori tetap kecil
//   untuk data ratusan ribu baris — dulu seluruh isi ditahan di RAM ~4x ukuran
//   file sehingga aplikasi bisa kehabisan memori dan CLOSE SENDIRI saat proses).

use crate::convert::{
    csv_line, folder_bulan, nstr_idx, pstr_idx, read_csv_stream, Tgl,
};
use crate::jsutil::{js_num_string, js_tofix};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

pub struct PerubahanError {
    pub message: String,
    pub log: Vec<String>,
}

fn err<T>(log: &mut Vec<String>, msg: String) -> Result<T, PerubahanError> {
    Err(PerubahanError {
        message: msg,
        log: std::mem::take(log),
    })
}

fn step(log: &mut Vec<String>, n: usize, label: &str) {
    log.push(format!("[Step {}/{}] {}", n, 10, label));
}

fn secs(t: Instant) -> String {
    js_tofix(t.elapsed().as_secs_f64(), 1)
}

// ================= util karakter ala JS =================

/// String.prototype.trim() JavaScript: whitespace + \uFEFF (BOM).
fn js_trim(s: &str) -> String {
    let is_ws = |c: char| c.is_whitespace() || c == '\u{FEFF}';
    s.trim_matches(is_ws).to_string()
}

/// /\s+/ JS diikuti join(""): hapus semua whitespace versi JS (termasuk \uFEFF).
fn norm_all(s: &str) -> String {
    s.chars()
        .filter(|c| !(*c).is_whitespace() && *c != '\u{FEFF}')
        .collect::<String>()
        .to_lowercase()
}

fn dd2(n: u32) -> String {
    format!("{:02}", n)
}

fn day_cols(prefix: &str) -> Vec<String> {
    let mut a = Vec::new();
    for d in 1u32..=31 {
        a.push(format!("{}{}", prefix, dd2(d)));
    }
    a
}

fn fmt_tgl(t: &Tgl) -> String {
    format!("{}/{}/{}", dd2(t.d), dd2(t.m), t.y)
}

/// kemarin JS: new Date(y, m, d-1, 12,0,0) — mundur 1 hari, normal.
fn kemarin(t: &Tgl) -> Tgl {
    let days = crate::jsutil::days_from_civil(t.y as i64, t.m as i64, t.d as i64) - 1;
    let s = crate::jsutil::civil_from_days(days);
    let y: i32 = s[0..4].parse().unwrap_or(0);
    let m: u32 = s[4..6].parse().unwrap_or(1);
    let d: u32 = s[6..8].parse().unwrap_or(1);
    Tgl { d, m, y }
}

// ================= pembanding (persis JS/Python) =================

fn frac_equal(a: &str, b: &str) -> bool {
    let a = js_trim(a);
    let b = js_trim(b);
    if a.is_empty() && b.is_empty() {
        return true;
    }
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let fa = crate::convert::try_float(&a);
    let fb = crate::convert::try_float(&b);
    if let (Some(fa), Some(fb)) = (fa, fb) {
        return fa == fb;
    }
    a == b
}

fn kdsb_equal(a: &str, b: &str) -> bool {
    norm_all(a) == norm_all(b)
}

fn minor_equal(a: &str, b: &str) -> bool {
    let fa = crate::convert::try_float(a);
    let fb = crate::convert::try_float(b);
    if let (Some(fa), Some(fb)) = (fa, fb) {
        return fa == fb;
    }
    norm_all(a) == norm_all(b)
}

fn is_valid_number(s: &str) -> bool {
    crate::convert::try_float(&js_trim(s)).is_some()
}

fn ket_minor(minorh: &str, frac: &str, type_val: &str) -> String {
    if !is_valid_number(minorh) || !is_valid_number(frac) {
        return "Perubahan Minor".to_string();
    }
    let mn = crate::convert::try_float(minorh).unwrap_or(0.0);
    let fnv = crate::convert::try_float(frac).unwrap_or(0.0);
    let bulky = js_trim(type_val).to_uppercase() == "BULKY_KARTON";
    if !bulky {
        if mn < fnv {
            return "Normal".to_string();
        }
        if mn == fnv {
            return "Pindah Bulky Karton".to_string();
        }
        return "Perubahan Minor".to_string();
    }
    if mn < fnv {
        return "Pindah Frac".to_string();
    }
    "Perubahan Minor".to_string()
}

// ================= konfigurasi per modul =================

struct Cfg {
    day_prefix: &'static str,
    table_base: &'static [&'static str],
    hasil_base: &'static [&'static str],
    table_csv: &'static str,
    hasil_csv: &'static str,
    history_xlsx: &'static str,
    ket_fixed: &'static str,
    rules: bool,
    read_last: bool,
    table_fmt_lpp: bool,
    table_fmt_frac: bool,
    hasil_fmt_lpp: bool,
    hasil_fmt_frac: bool,
    hasil_fmt_days: bool,
    detect_old: bool,
    tabel_label: &'static str,
}

fn cfg_for(mod_key: &str) -> Option<Cfg> {
    match mod_key {
        "frac" => Some(Cfg {
            day_prefix: "frac",
            table_base: &["plu", "diskripsi", "lokasi", "type", "qty_lpp"],
            hasil_base: &["plu", "diskripsi", "lokasi", "type", "qty_lpp"],
            table_csv: "frac.csv",
            hasil_csv: "Perubahan Frac.csv",
            history_xlsx: "History_Frac.xlsx",
            ket_fixed: "Perubahan Frac",
            rules: false,
            read_last: true,
            table_fmt_lpp: false,
            table_fmt_frac: false,
            hasil_fmt_lpp: false,
            hasil_fmt_frac: false,
            hasil_fmt_days: false,
            detect_old: true,
            tabel_label: "Frac",
        }),
        "kdsb" => Some(Cfg {
            day_prefix: "kdsb",
            table_base: &["plu", "diskripsi", "ptag", "lokasi", "type", "lpp"],
            hasil_base: &["plu", "diskripsi", "ptag", "lokasi", "type", "lpp"],
            table_csv: "kdsb.csv",
            hasil_csv: "Perubahan Kdsb.csv",
            history_xlsx: "History_kdsb.xlsx",
            ket_fixed: "Perubahan Kdsb",
            rules: false,
            read_last: false,
            table_fmt_lpp: false,
            table_fmt_frac: false,
            hasil_fmt_lpp: true,
            hasil_fmt_frac: false,
            hasil_fmt_days: false,
            detect_old: false,
            tabel_label: "KDSB",
        }),
        "minor" => Some(Cfg {
            day_prefix: "minor",
            table_base: &["plu", "diskripsi", "ptag", "lokasi", "type", "lpp", "frac"],
            hasil_base: &["plu", "diskripsi", "ptag", "lokasi", "type", "lpp", "frac"],
            table_csv: "minor.csv",
            hasil_csv: "Perubahan Minor.csv",
            history_xlsx: "History_minor.xlsx",
            ket_fixed: "Perubahan Minor",
            rules: true,
            read_last: false,
            table_fmt_lpp: true,
            table_fmt_frac: true,
            hasil_fmt_lpp: true,
            hasil_fmt_frac: true,
            hasil_fmt_days: true,
            detect_old: false,
            tabel_label: "Minor",
        }),
        _ => None,
    }
}

/// kolom wajib file H (kdsb & minor) — KANDIDAT_H JS.
fn kandidat(key: &str) -> &'static [&'static str] {
    match key {
        "plu" => &["plu"],
        "diskripsi" => &["diskripsi", "desc", "description", "deskripsi"],
        "ptag" => &["ptag"],
        "lokasi" => &["lokasi", "lok"],
        "type" => &["type", "tipe"],
        "kdsb" => &["kdsb"],
        "minor" => &["minor_toko", "minor", "minortoko"],
        "frac" => &["frac", "fraction"],
        "qty_lpp" => &["qty_lpp", "qty", "lpp", "qty_lpp"],
        _ => &[],
    }
}

// ================= input / output =================

pub struct PerubahanInput<'a> {
    pub mod_key: String,
    pub tanggal: Tgl,
    /// folder data utama (akar outDir "output" & dataDir "data")
    pub main: &'a Path,
    /// folder sumber mode CUSTOM: folder pilihan pengguna (root "custom<N>",
    /// v1.89 — dahulu folder aplikasi); mode AUTO tidak memakai folder ini
    pub src: &'a Path,
    /// nama tampilan folder utama (untuk path yang ditampilkan di log/hasil)
    pub main_display: String,
    pub folder_mode: String, // "auto" | "custom"
    pub custom_root: String, // label folder custom (ditampilkan di log)
    pub minor_text: Option<String>,
    pub minor_name: Option<String>,
    pub sumber_desc: BTreeMap<String, String>,
    pub sumber_qty: BTreeMap<String, String>,
    pub sumber_loaded: bool,
}

pub struct PerubahanOutput {
    pub log: Vec<String>,
    pub files_read: i64,
    pub missing_days: Vec<String>,
    pub plu_count: usize,
    pub same_count: i64,
    pub tdkpick_count: i64,
    pub final_count: usize,
    pub ket_breakdown: BTreeMap<String, i64>,
    pub h_col: String,
    pub prev_col: String,
    pub prev_in_prev_month: bool,
    pub table_path: String,
    pub hasil_path: String,
    pub history_path: String,
    pub total_time: String,
}

// ================= meta PLU =================

/// Penyimpanan 31 kolom harian HEMAT MEMORI (v2.4).
/// Dulu `days: [String; 31]`: 744 byte/PLU inline + ~26 alokasi heap
/// terpisah per PLU — untuk 300 ribu PLU artinya ~1 GB hanya untuk days,
/// salah satu pemicu aplikasi CLOSE SENDIRI saat proses minor di PC
/// Windows 4 GB. Kini seluruh nilai hari digabung dalam SATU blob
/// dengan offset [u32; 32] (1 alokasi kecil per PLU, ~20x lebih hemat).
struct Days {
    blob: String,
    offs: [u32; 32], // hari i = blob[offs[i]..offs[i+1]] (offset byte)
}

impl Days {
    fn new() -> Self {
        Days {
            blob: String::new(),
            offs: [0; 32],
        }
    }

    fn get(&self, i: usize) -> String {
        if i + 1 >= 32 {
            return String::new();
        }
        let a = self.offs[i] as usize;
        let b = self.offs[i + 1] as usize;
        if a <= b && b <= self.blob.len() {
            self.blob[a..b].to_string()
        } else {
            String::new()
        }
    }

    fn set(&mut self, i: usize, val: &str) {
        if i + 1 >= 32 {
            return;
        }
        let a = self.offs[i] as usize;
        let b = self.offs[i + 1] as usize;
        if a > b || b > self.blob.len() {
            return; // offset rusak (tak mungkin) — abaikan seperti nilai kosong
        }
        let old = b - a;
        // nilai sama persis -> tanpa kerja apa pun (dipakai loop pengisian
        // kosong yang set("") berulang kali)
        if val.len() == old && self.blob[a..b] == *val {
            return;
        }
        let mut nb = String::with_capacity(self.blob.len() - old + val.len());
        nb.push_str(&self.blob[..a]);
        nb.push_str(val);
        nb.push_str(&self.blob[b..]);
        self.blob = nb;
        let delta = val.len() as i64 - old as i64;
        for j in (i + 1)..32 {
            self.offs[j] = (self.offs[j] as i64 + delta) as u32;
        }
    }
}

struct Meta {
    plu: String,
    diskripsi: String,
    lokasi: String,
    ptag: String,
    ttype: String,
    qty_lpp: String,
    lpp: String,
    frac: String,
    keterangan: String,
    days: Days,
}

impl Meta {
    fn new() -> Self {
        Meta {
            plu: String::new(),
            diskripsi: String::new(),
            lokasi: String::new(),
            ptag: String::new(),
            ttype: String::new(),
            qty_lpp: String::new(),
            lpp: String::new(),
            frac: String::new(),
            keterangan: String::new(),
            days: Days::new(),
        }
    }

    /// Ambil nilai kolom dinamis (meta[cn] JS).
    fn get(&self, cn: &str, prefix: &str) -> String {
        match cn {
            "plu" => self.plu.clone(),
            "diskripsi" => self.diskripsi.clone(),
            "lokasi" => self.lokasi.clone(),
            "ptag" => self.ptag.clone(),
            "type" => self.ttype.clone(),
            "qty_lpp" => self.qty_lpp.clone(),
            "lpp" => self.lpp.clone(),
            "frac" => self.frac.clone(),
            "keterangan" => self.keterangan.clone(),
            other => {
                if let Some(d) = day_index(other, prefix) {
                    self.days.get(d)
                } else {
                    String::new()
                }
            }
        }
    }

    fn set(&mut self, cn: &str, prefix: &str, val: String) {
        match cn {
            "plu" => self.plu = val,
            "diskripsi" => self.diskripsi = val,
            "lokasi" => self.lokasi = val,
            "ptag" => self.ptag = val,
            "type" => self.ttype = val,
            "qty_lpp" => self.qty_lpp = val,
            "lpp" => self.lpp = val,
            "frac" => self.frac = val,
            "keterangan" => self.keterangan = val,
            other => {
                if let Some(d) = day_index(other, prefix) {
                    self.days.set(d, &val);
                }
            }
        }
    }
}

/// "frac05" dengan prefix "frac" -> indeks hari 4 (0-based); selain itu None.
fn day_index(cn: &str, prefix: &str) -> Option<usize> {
    let rest = cn.strip_prefix(prefix)?;
    if rest.len() == 2 && rest.bytes().all(|b| b.is_ascii_digit()) {
        let n: usize = rest.parse().ok()?;
        if (1..=31).contains(&n) {
            return Some(n - 1);
        }
    }
    None
}

// ================= fmt =================

/// api.fmtLpp JS: toNumber -> isInt ? String(trunc) : String(v).
fn fmt_lpp(s: &str) -> String {
    let v = crate::convert::to_number(s);
    if crate::convert::is_int(v) {
        format!("{}", v as i64)
    } else {
        js_num_string(v)
    }
}

/// fmtNumMaybe JS: v === "" ? "" : fmtLpp(v).
fn fmt_num_maybe(v: &str) -> String {
    if v.is_empty() {
        String::new()
    } else {
        fmt_lpp(v)
    }
}

/// api.num JS: ribuan bertitik (1234567 -> "1.234.567").
fn ribu(n: usize) -> String {
    let s = n.to_string();
    let b = s.as_bytes();
    let mut out = String::new();
    let start = b.len() % 3;
    if start > 0 {
        out.push_str(&s[..start]);
    }
    let mut first = out.is_empty();
    for i in (start..b.len()).step_by(3) {
        if !first {
            out.push('.');
        }
        first = false;
        out.push_str(&s[i..i + 3]);
    }
    out
}

// ================= zipStore + XLSX (port 1:1 buildXlsx JS) =================

fn crc_table() -> &'static [u32; 256] {
    static T: OnceLock<[u32; 256]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u32; 256];
        for i in 0..256u32 {
            let mut c = i;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            t[i as usize] = c;
        }
        t
    })
}

fn crc32(d: &[u8]) -> u32 {
    crc32_feed(0xFFFF_FFFF, d) ^ 0xFFFF_FFFF
}

/// Pembaruan CRC-32 berjalan per potongan (v2.2: penulis XLSX streaming).
/// crc32_feed(0xFFFF_FFFF, data) ^ 0xFFFF_FFFF == crc32(data), jadi nilai
/// file yang ditulis bertahap tetap identik dengan versi sekali-jalan.
fn crc32_feed(mut c: u32, d: &[u8]) -> u32 {
    let t = crc_table();
    for &b in d {
        c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c
}

fn u16le(v: u16, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn u32le(v: u32, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// zipStore JS: ZIP STORE (tanpa kompresi, tanpa timestamp) — byte-exact.
fn zip_store(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    struct Central {
        name: Vec<u8>,
        crc: u32,
        size: u32,
        off: u32,
    }
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<Central> = Vec::new();
    let mut offset: u32 = 0;
    for (name, data) in files {
        let name_u8 = name.as_bytes().to_vec();
        let name_len = name_u8.len();
        let crc = crc32(data);
        let mut local: Vec<u8> = Vec::new();
        u32le(0x0403_4b50, &mut local);
        u16le(20, &mut local);
        u16le(0x0800, &mut local);
        u16le(0, &mut local);
        u16le(0, &mut local);
        u16le(0x21, &mut local);
        u32le(crc, &mut local);
        u32le(data.len() as u32, &mut local);
        u32le(data.len() as u32, &mut local);
        u16le(name_u8.len() as u16, &mut local);
        u16le(0, &mut local);
        out.extend_from_slice(&local);
        out.extend_from_slice(&name_u8);
        out.extend_from_slice(data);
        central.push(Central {
            name: name_u8,
            crc,
            size: data.len() as u32,
            off: offset,
        });
        offset += (local.len() + name_len + data.len()) as u32;
    }
    let cd_start = offset;
    let mut cd_len: u32 = 0;
    for e in &central {
        let mut hdr: Vec<u8> = Vec::new();
        u32le(0x0201_4b50, &mut hdr);
        u16le(20, &mut hdr);
        u16le(20, &mut hdr);
        u16le(0x0800, &mut hdr);
        u16le(0, &mut hdr);
        u16le(0, &mut hdr);
        u16le(0x21, &mut hdr);
        u32le(e.crc, &mut hdr);
        u32le(e.size, &mut hdr);
        u32le(e.size, &mut hdr);
        u16le(e.name.len() as u16, &mut hdr);
        u16le(0, &mut hdr);
        u16le(0, &mut hdr);
        u16le(0, &mut hdr);
        u16le(0, &mut hdr);
        u32le(0, &mut hdr);
        u32le(e.off, &mut hdr);
        out.extend_from_slice(&hdr);
        out.extend_from_slice(&e.name);
        cd_len += (hdr.len() + e.name.len()) as u32;
    }
    let mut eocd: Vec<u8> = Vec::new();
    u32le(0x0605_4b50, &mut eocd);
    u16le(0, &mut eocd);
    u16le(0, &mut eocd);
    u16le(central.len() as u16, &mut eocd);
    u16le(central.len() as u16, &mut eocd);
    u32le(cd_len, &mut eocd);
    u32le(cd_start, &mut eocd);
    u16le(0, &mut eocd);
    out.extend_from_slice(&eocd);
    out
}

// ================= v2.2: ZIP STORE streaming ke file =================
// Laporan pemilik: "saat proses (PERUBAHAN MINOR) aplikasi tiba-tiba close
// sendiri". Akar masalah: mesin lama menahan SELURUH isi History_*.xlsx di
// memori sekaligus — xrows + String sheet + Vec zip + clone di endpoint =
// kira-kira 4x ukuran akhir file di RAM (contoh uji: 100 ribu baris -> XLSX
// 253 MB -> puncak RSS 1,1 GB; 300 ribu baris -> proses DIBUNUH OS -> jendela
// aplikasi tertutup sendiri di tengah proses). Penulis ini menulis langsung ke
// file potongan demi potongan (baris demi baris, CRC dihitung bertahap,
// header lokal ZIP ditambal setelah isi selesai) sehingga memori tetap kecil
// — dengan byte output EXACT sama dengan zip_store lama (golden-vector
// tetap sahih, hasil file tidak berubah sama sekali).

/// Entri direktori-tengah ZIP (sama dengan struct Central zip_store).
struct ZipCentral {
    name: Vec<u8>,
    crc: u32,
    size: u32,
    off: u32,
}

/// Header lokal ZIP STORE — urutan field sama persis dengan zip_store.
fn local_header_bytes(name_len: usize, crc: u32, size: u32) -> Vec<u8> {
    let mut h: Vec<u8> = Vec::with_capacity(30);
    u32le(0x0403_4b50, &mut h);
    u16le(20, &mut h);
    u16le(0x0800, &mut h);
    u16le(0, &mut h);
    u16le(0, &mut h);
    u16le(0x21, &mut h);
    u32le(crc, &mut h);
    u32le(size, &mut h);
    u32le(size, &mut h);
    u16le(name_len as u16, &mut h);
    u16le(0, &mut h);
    h
}

/// Penulis ZIP STORE langsung ke File (v2.2) — byte-exact dengan zip_store.
struct ZipFileWriter {
    f: std::fs::File,
    central: Vec<ZipCentral>,
    offset: u32,
}

impl ZipFileWriter {
    fn create(path: &Path) -> std::io::Result<Self> {
        Ok(ZipFileWriter {
            f: std::fs::File::create(path)?,
            central: Vec::new(),
            offset: 0,
        })
    }

    /// Entri kecil yang isinya sudah ada di memori (bagian XML statis XLSX).
    fn add(&mut self, name: &str, data: &[u8]) -> std::io::Result<()> {
        let crc = crc32(data);
        let lh = local_header_bytes(name.len(), crc, data.len() as u32);
        self.f.write_all(&lh)?;
        self.f.write_all(name.as_bytes())?;
        self.f.write_all(data)?;
        self.central.push(ZipCentral {
            name: name.as_bytes().to_vec(),
            crc,
            size: data.len() as u32,
            off: self.offset,
        });
        self.offset += (lh.len() + name.len() + data.len()) as u32;
        Ok(())
    }

    /// Direktori tengah + EOCD — field-nya disalin urutan demi urutan dari
    /// zip_store (termasuk layout khasnya) agar file akhir identik.
    fn finish(mut self) -> std::io::Result<()> {
        let cd_start = self.offset;
        let mut cd_len: u32 = 0;
        for e in &self.central {
            let mut hdr: Vec<u8> = Vec::new();
            u32le(0x0201_4b50, &mut hdr);
            u16le(20, &mut hdr);
            u16le(20, &mut hdr);
            u16le(0x0800, &mut hdr);
            u16le(0, &mut hdr);
            u16le(0, &mut hdr);
            u16le(0x21, &mut hdr);
            u32le(e.crc, &mut hdr);
            u32le(e.size, &mut hdr);
            u32le(e.size, &mut hdr);
            u16le(e.name.len() as u16, &mut hdr);
            u16le(0, &mut hdr);
            u16le(0, &mut hdr);
            u16le(0, &mut hdr);
            u16le(0, &mut hdr);
            u32le(0, &mut hdr);
            u32le(e.off, &mut hdr);
            self.f.write_all(&hdr)?;
            self.f.write_all(&e.name)?;
            cd_len += (hdr.len() + e.name.len()) as u32;
        }
        let mut eocd: Vec<u8> = Vec::new();
        u32le(0x0605_4b50, &mut eocd);
        u16le(0, &mut eocd);
        u16le(0, &mut eocd);
        u16le(self.central.len() as u16, &mut eocd);
        u16le(self.central.len() as u16, &mut eocd);
        u32le(cd_len, &mut eocd);
        u32le(cd_start, &mut eocd);
        u16le(0, &mut eocd);
        self.f.write_all(&eocd)?;
        self.f.flush()?;
        Ok(())
    }
}

/// Kirim satu potongan isi sheet ke file + perbarui CRC/ukuran berjalan.
fn zs_feed(f: &mut std::fs::File, crc: &mut u32, size: &mut u64, s: &str) -> std::io::Result<()> {
    let b = s.as_bytes();
    f.write_all(b)?;
    *crc = crc32_feed(*crc, b);
    *size += b.len() as u64;
    Ok(())
}

/// panjang string JS (unit UTF-16) — dipakai lebar kolom XLSX.
fn js_str_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// xmlEsc versi blok buildXlsx JS: buang control chars lalu escape & < > " (tanpa ').
fn xml_esc(s: &str) -> String {
    let mut t = String::with_capacity(s.len());
    for c in s.chars() {
        let u = c as u32;
        let control = matches!(u, 0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F);
        if !control {
            t.push(c);
        }
    }
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn col_letter(i: usize) -> String {
    let mut s = String::new();
    let mut i = i + 1;
    while i > 0 {
        let m = (i - 1) % 26;
        s.insert(0, (b'A' + m as u8) as char);
        i = (i - 1) / 26;
    }
    s
}

/// Bagian-bagian statis paket XLSX (identik byte dengan buildXlsx JS) —
/// dipakai penulis streaming write_xlsx_to_file (v2.2).
const XLSX_CONTENT_TYPES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#;
const XLSX_RELS: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
const XLSX_WORKBOOK: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="History" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
const XLSX_WORKBOOK_RELS: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
const XLSX_STYLES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><color rgb="FFFFFFFF"/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF305496"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf></cellXfs></styleSheet>"#;

/// Satu sel sheet XML (inlineStr) — format identik dengan fn cell di
/// build_xlsx (dipisah agar bisa dipakai penulis streaming; kesetaraan
/// byte dijaga uji test_xlsx_streaming_identik_memori).
fn xcell(ref_: &str, val: &str, style_idx: u8) -> String {
    let s_attr = if style_idx != 0 {
        format!(" s=\"{}\"", style_idx)
    } else {
        String::new()
    };
    if val.is_empty() {
        format!("<c r=\"{}\"{}/>", ref_, s_attr)
    } else {
        format!(
            "<c r=\"{}\"{} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            ref_,
            s_attr,
            xml_esc(val)
        )
    }
}

/// Bagian sheet sebelum baris data (deklarasi XML + cols + baris header) —
/// format identik dengan awal build_xlsx.
fn sheet_prolog(header: &[String]) -> String {
    let mut sheet = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>\
<cols>",
    );
    for (c, h) in header.iter().enumerate() {
        let w = std::cmp::max(js_str_len(h) + 2, 10);
        sheet.push_str(&format!(
            "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>",
            c + 1,
            c + 1,
            w
        ));
    }
    sheet.push_str("</cols><sheetData>");
    sheet.push_str(&format!(
        "<row r=\"1\" spans=\"1:{}\" ht=\"15.75\" customHeight=\"1\">",
        header.len()
    ));
    for (h_i, h) in header.iter().enumerate() {
        sheet.push_str(&xcell(&format!("{}1", col_letter(h_i)), h, 1));
    }
    sheet.push_str("</row>");
    sheet
}

const SHEET_EPILOG: &str = "</sheetData></worksheet>";

/// Tulis History XLSX STREAMING langsung ke file (v2.2). Baris data TIDAK
/// ditahan semua di memori: row_fill(i) mengisi satu baris ke Vec<String>
/// yang dipakai ulang, XML baris ditulis lalu dibuang — RSS mesin tetap
/// kecil berapa pun jumlah barisnya. Byte output identik dengan build_xlsx
/// (dijamin uji test_xlsx_streaming_identik_memori + golden-vector).
pub fn write_xlsx_to_file(
    path: &Path,
    header: &[String],
    row_count: usize,
    row_fill: &mut dyn FnMut(usize, &mut Vec<String>),
) -> std::io::Result<()> {
    let mut zw = ZipFileWriter::create(path)?;
    zw.add("[Content_Types].xml", XLSX_CONTENT_TYPES)?;
    zw.add("_rels/.rels", XLSX_RELS)?;
    zw.add("xl/workbook.xml", XLSX_WORKBOOK)?;
    zw.add("xl/_rels/workbook.xml.rels", XLSX_WORKBOOK_RELS)?;
    zw.add("xl/styles.xml", XLSX_STYLES)?;

    // sheet1.xml streaming: tulis header lokal PLACEHOLDER dulu, kirim isi
    // baris demi baris, lalu TAMBAL header lokal dengan CRC+ukuran
    // sebenarnya — hasil file byte-exact dengan zip_store (Excel membaca
    // seperti biasa).
    let name = "xl/worksheets/sheet1.xml";
    let hdr_off = zw.offset;
    let lh = local_header_bytes(name.len(), 0, 0);
    zw.f.write_all(&lh)?;
    zw.f.write_all(name.as_bytes())?;
    zw.offset += (lh.len() + name.len()) as u32;

    let mut crc: u32 = 0xFFFF_FFFF;
    let mut size: u64 = 0;
    {
        let f = &mut zw.f;
        zs_feed(f, &mut crc, &mut size, &sheet_prolog(header))?;
        let mut cells: Vec<String> = Vec::with_capacity(header.len());
        let mut buf = String::with_capacity(4096);
        for i in 0..row_count {
            cells.clear();
            row_fill(i, &mut cells);
            buf.clear();
            buf.push_str(&format!(
                "<row r=\"{}\" spans=\"1:{}\">",
                i + 2,
                header.len()
            ));
            for (d_i, _h) in header.iter().enumerate() {
                let v = cells.get(d_i).map(|s| s.as_str()).unwrap_or("");
                buf.push_str(&xcell(&format!("{}{}", col_letter(d_i), i + 2), v, 0));
            }
            buf.push_str("</row>");
            zs_feed(f, &mut crc, &mut size, &buf)?;
        }
        zs_feed(f, &mut crc, &mut size, SHEET_EPILOG)?;
    }
    let real_crc = crc ^ 0xFFFF_FFFF;
    let end = zw.f.stream_position()?;
    zw.f.seek(SeekFrom::Start(hdr_off as u64))?;
    zw.f.write_all(&local_header_bytes(name.len(), real_crc, size as u32))?;
    zw.f.seek(SeekFrom::Start(end))?;
    zw.central.push(ZipCentral {
        name: name.as_bytes().to_vec(),
        crc: real_crc,
        size: size as u32,
        off: hdr_off,
    });
    zw.offset += size as u32;
    zw.finish()
}

/// api.buildXlsx JS: satu sheet "History", semua sel inlineStr, byte-exact.
pub fn build_xlsx(header: &[String], rows: &[Vec<String>]) -> Vec<u8> {
    fn cell(ref_: &str, val: &str, style_idx: u8) -> String {
        let s_attr = if style_idx != 0 {
            format!(" s=\"{}\"", style_idx)
        } else {
            String::new()
        };
        if val.is_empty() {
            format!("<c r=\"{}\"{}/>", ref_, s_attr)
        } else {
            format!(
                "<c r=\"{}\"{} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                ref_,
                s_attr,
                xml_esc(val)
            )
        }
    }
    let mut sheet = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>\
<cols>",
    );
    for (c, h) in header.iter().enumerate() {
        let w = std::cmp::max(js_str_len(h) + 2, 10);
        sheet.push_str(&format!(
            "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>",
            c + 1,
            c + 1,
            w
        ));
    }
    sheet.push_str("</cols><sheetData>");
    sheet.push_str(&format!(
        "<row r=\"1\" spans=\"1:{}\" ht=\"15.75\" customHeight=\"1\">",
        header.len()
    ));
    for (h_i, h) in header.iter().enumerate() {
        sheet.push_str(&cell(&format!("{}1", col_letter(h_i)), h, 1));
    }
    sheet.push_str("</row>");
    for (r, row) in rows.iter().enumerate() {
        sheet.push_str(&format!(
            "<row r=\"{}\" spans=\"1:{}\">",
            r + 2,
            header.len()
        ));
        for (d_i, _h) in header.iter().enumerate() {
            let v = row.get(d_i).cloned().unwrap_or_default();
            sheet.push_str(&cell(&format!("{}{}", col_letter(d_i), r + 2), &v, 0));
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#.to_vec()),
        ("_rels/.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_vec()),
        ("xl/workbook.xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="History" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_vec()),
        ("xl/_rels/workbook.xml.rels", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.to_vec()),
        ("xl/styles.xml", br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><color rgb="FFFFFFFF"/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF305496"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf></cellXfs></styleSheet>"#.to_vec()),
        ("xl/worksheets/sheet1.xml", sheet.into_bytes()),
    ];
    zip_store(&files)
}

// ================= dekode file ala decodeBuf JS =================

fn decode_buf(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    // windows-1252 (decodeBuf JS jatuh ke sini bila UTF-8 gagal)
    bytes.iter().map(|&b| cp1252_char(b)).collect()
}

fn cp1252_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

// ================= pemindaian folder prdDD =================

struct PrdFile {
    name: String,
    path: PathBuf,
    display: String, // path tampilan (backslash) untuk pesan error
}

/// scanDirExe/listMonth: nama file ^prd(\d{2})\.csv$/i, hari 1..31.
/// Ok(None) = folder tidak ada; Ok(Some(map)) = isi folder (mungkin kosong).
fn scan_prd_dir(dir: &Path, display: &str) -> std::io::Result<Option<BTreeMap<u32, PrdFile>>> {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return Ok(None),
    };
    let mut files: BTreeMap<u32, PrdFile> = BTreeMap::new();
    for e in rd.flatten() {
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        let rest = match lower.strip_prefix("prd") {
            Some(r) => r,
            None => continue,
        };
        let stem = match rest.strip_suffix(".csv") {
            Some(s) => s,
            None => continue,
        };
        if stem.len() != 2 || !stem.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let dd: u32 = match stem.parse() {
            Ok(v) if (1..=31).contains(&v) => v,
            _ => continue,
        };
        files.insert(
            dd,
            PrdFile {
                name,
                path: dir.join(format!("prd{}.csv", dd2(dd))),
                display: format!("{}\\prd{}.csv", display, dd2(dd)),
            },
        );
    }
    Ok(Some(files))
}

fn base_name(p: &str) -> String {
    let parts: Vec<&str> = p.split(['\\', '/']).collect();
    parts[parts.len() - 1].to_string()
}

// ================= akses sel (PStr/NStr JS) =================
// v2.4: akses berbasis indeks (pstr_idx/nstr_idx di convert.rs) dipakai oleh
// parser streaming; pstr_get/nstr_get/find_col_js versi HashMap dipensiunkan
// bersama read_csv_auto (tidak lagi dipakai mesin native).

// ================= penulis CSV file streaming (v2.4) =================

/// Tulis CSV ber-BOM baris demi baris — byte-identik dengan pola lama
/// "\u{FEFF}" + csv_join(lines): BOM lalu tiap baris diakhiri CRLF.
/// Dipakai tabel data\*.csv & laporan hasil CSV agar tidak menahan
/// seluruh isi file dalam memori (memori konstan, berapa pun jumlah baris).
struct CsvFileWriter {
    w: std::io::BufWriter<std::fs::File>,
}

impl CsvFileWriter {
    fn create(path: &Path) -> std::io::Result<Self> {
        let f = std::fs::File::create(path)?;
        let mut w = std::io::BufWriter::with_capacity(64 * 1024, f);
        w.write_all("\u{FEFF}".as_bytes())?;
        Ok(CsvFileWriter { w })
    }

    fn line(&mut self, s: &str) -> std::io::Result<()> {
        self.w.write_all(s.as_bytes())?;
        self.w.write_all(b"\r\n")
    }

    fn done(mut self) -> std::io::Result<()> {
        self.w.flush()?;
        let _ = self.w.get_ref().sync_data(); // fsync terbaik-effort (error diabaikan)
        Ok(())
    }
}

fn norm_plu_js(s: &str) -> String {
    let t = js_trim(s);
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

/// ketFromLine00Text JS (best-effort; error diabaikan).
fn ket_from_line00_text(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let parsed = match read_csv_stream(text, "line00.csv") {
        Ok(p) => p,
        Err(_) => return out,
    };
    let plu_col = match parsed.find_col(&["PLU"]) {
        Some(c) => c,
        None => return out,
    };
    let ket_col = match parsed.find_col(&["KETERANGAN", "KET"]) {
        Some(c) => c,
        None => return out,
    };
    for row in parsed {
        let raw = js_trim(&nstr_idx(&row, Some(plu_col)));
        if raw.is_empty() {
            continue;
        }
        let k = norm_plu_js(&raw);
        let ket = js_trim(&nstr_idx(&row, Some(ket_col)));
        if !k.is_empty() && !out.contains_key(&k) {
            out.insert(k, ket);
        }
    }
    out
}

// ================= mesin utama =================

pub fn run(inp: &PerubahanInput) -> Result<PerubahanOutput, PerubahanError> {
    let t_start = Instant::now();
    let mut log: Vec<String> = Vec::new();

    let cfg = match cfg_for(&inp.mod_key) {
        Some(c) => c,
        None => {
            return err(
                &mut log,
                format!("modKey tidak valid ({}) — harus frac/kdsb/minor", inp.mod_key),
            )
        }
    };
    let prefix = cfg.day_prefix;

    let tanggal = &inp.tanggal;
    let h = tanggal.d;
    let h_col = format!("{}{}", prefix, dd2(h));
    let prev_date = kemarin(tanggal);
    let prev_dd = prev_date.d;
    let prev_col = format!("{}{}", prefix, dd2(prev_dd));
    let prev_in_prev_month = prev_date.m != tanggal.m || prev_date.y != tanggal.y;

    // outDir/dataDir selalu folder utama; folder sumber auto/custom.
    // v1.92: laporan HASIL (Perubahan *.csv) dipindah ke folder laporan\
    // (dibuat otomatis saat menyimpan); History_*.xlsx TETAP di output\
    // sesuai permintaan pemilik ("file history tetapkan saja di output").
    let out_dir_disp = format!("{}\\output", inp.main_display);
    let data_dir_disp = format!("{}\\data", inp.main_display);
    let laporan_dir_disp = format!("{}\\laporan", inp.main_display);
    let out_dir = inp.main.join("output");
    let yymm = folder_bulan(tanggal);

    let (folder_h_disp, src_base): (String, PathBuf) = if inp.folder_mode == "custom" {
        (inp.custom_root.clone(), inp.src.to_path_buf())
    } else {
        (format!("{}\\{}", out_dir_disp, yymm), out_dir.join(&yymm))
    };

    let mut files_read_count: i64 = 0;
    let mut plu_order: Vec<String> = Vec::new();
    let mut plu_meta: BTreeMap<String, Meta> = BTreeMap::new();

    // ====== STEP 1: folder sumber ======
    if inp.folder_mode == "custom" {
        step(&mut log, 1, &format!("Folder sumber [CUSTOM]: {}", folder_h_disp));
    } else {
        step(&mut log, 1, &format!("Folder sumber [AUTO YYBLN]: {}", folder_h_disp));
    }
    let prd_files = match scan_prd_dir(&src_base, &folder_h_disp) {
        Ok(Some(f)) => f,
        Ok(None) => {
            return err(
                &mut log,
                format!(
                    "Folder sumber tidak ditemukan: {}\nJalankan proses LINE00 untuk tanggal di bulan/tanggal yang sesuai terlebih dahulu.",
                    folder_h_disp
                ),
            )
        }
        Err(e) => {
            return err(
                &mut log,
                format!("Folder sumber tidak dapat dibaca: {} ({})", folder_h_disp, e),
            )
        }
    };

    if cfg.detect_old {
        log.push(format!("   Folder sumber OK: {}", folder_h_disp));
        log.push(format!(
            "   Memindai folder lama (YYDD) di {} (timeout 5s)...",
            out_dir_disp
        ));
        let correct = folder_bulan(tanggal);
        let mut lama: Vec<String> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&out_dir) {
            for e in rd.flatten() {
                if !(e.file_type().map(|t| t.is_dir()).unwrap_or(false)) {
                    continue;
                }
                let name = e.file_name().to_string_lossy().to_string();
                let b = name.as_bytes();
                if name == correct || b.len() != 4 || !b.iter().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let back: u32 = match name[2..4].parse() {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if (1..=12).contains(&back) {
                    continue;
                }
                lama.push(name);
            }
        }
        log.push(format!(
            "   Selesai memindai: {} folder lama terdeteksi.",
            lama.len()
        ));
        for l in &lama {
            log.push(format!(
                "Folder lama {} terdeteksi, pindahkan file prdDD.csv ke {}",
                l, yymm
            ));
        }
    }

    let dds: Vec<u32> = prd_files.keys().cloned().collect();

    // ====== STEP 2: cari file prdDD.csv ======
    step(
        &mut log,
        2,
        &format!("Mencari file prdDD.csv di {}...", base_name(&folder_h_disp)),
    );
    if dds.is_empty() {
        return err(
            &mut log,
            format!(
                "Tidak ada file prdDD.csv di folder: {}\nJalankan proses LINE00 terlebih dahulu untuk menghasilkan file prdDD.csv.",
                folder_h_disp
            ),
        );
    }
    log.push(format!(
        "   \u{2713} Ditemukan {} file: prd{}.csv .. prd{}.csv",
        dds.len(),
        dd2(dds[0]),
        dd2(dds[dds.len() - 1])
    ));
    let max_dd = dds[dds.len() - 1];
    let mut missing_days: Vec<String> = Vec::new();
    for d in 1..=max_dd {
        if !prd_files.contains_key(&d) {
            missing_days.push(dd2(d));
        }
    }
    if !missing_days.is_empty() {
        log.push(format!(
            "   [INFO] Tanggal kosong (tidak ada file): {}",
            missing_days.join(", ")
        ));
    }
    if !prev_in_prev_month && !prd_files.contains_key(&prev_dd) {
        log.push(format!(
            "   [PERINGATAN] File H-1 (prd{}.csv) tidak ada di folder - PLU yang punya nilai di H akan terlihat 'berubah'.",
            dd2(prev_dd)
        ));
    }

    // cekFileH (file H wajib ada untuk semua modul)
    let h_file_display = format!("{}\\prd{}.csv", folder_h_disp, dd2(h));
    if !prd_files.contains_key(&h) {
        let avail: Vec<String> = dds.iter().map(|x| format!("prd{}.csv", dd2(*x))).collect();
        return err(
            &mut log,
            format!(
                "File H (tanggal proses) tidak ditemukan: {}\nFolder yang dicari: {}\nFile tersedia di folder: {}\nSet tanggal proses ke tanggal yg punya file, atau jalankan proses LINE00 untuk tanggal {} terlebih dahulu.",
                h_file_display,
                folder_h_disp,
                if avail.is_empty() {
                    "(kosong)".to_string()
                } else {
                    avail.join(", ")
                },
                fmt_tgl(tanggal)
            ),
        );
    }

    // getPrev (diisi bila h-1 bulan sebelumnya)
    let mut prev_dict: BTreeMap<String, String> = BTreeMap::new();
    let mut use_prev_dict = false;

    if cfg.read_last {
        // ============================================================
        // CABANG FRAC (metadata dari file TERAKHIR)
        // ============================================================
        // STEP 3: Minor.csv fallback deskripsi
        let mut minor_desc_dict: BTreeMap<String, String> = BTreeMap::new();
        if let Some(mtext) = &inp.minor_text {
            step(
                &mut log,
                3,
                &format!(
                    "Membaca Minor.csv untuk fallback deskripsi: {}...",
                    inp.minor_name
                        .clone()
                        .unwrap_or_else(|| "Minor.csv".to_string())
                ),
            );
            match read_csv_stream(mtext, inp.minor_name.as_deref().unwrap_or("Minor.csv")) {
                Ok(mn) => {
                    let m_plu = mn.find_col(&["PLU"]);
                    let m_desc = mn.find_col(&["DESKRIPSI", "DESC", "DESCRIPTION", "DESC2"]);
                    if let (Some(mp), Some(md)) = (m_plu, m_desc) {
                        for row in mn {
                            let mk = norm_plu_js(&nstr_idx(&row, Some(mp)));
                            if mk.is_empty() {
                                continue;
                            }
                            let mv = js_trim(&pstr_idx(&row, Some(md)));
                            if !mv.is_empty() && !minor_desc_dict.contains_key(&mk) {
                                minor_desc_dict.insert(mk, mv);
                            }
                        }
                    }
                    log.push(format!(
                        "   \u{2713} {} deskripsi ditemukan di Minor.csv",
                        ribu(minor_desc_dict.len())
                    ));
                }
                Err(e) => {
                    log.push(format!("   [PERINGATAN] Gagal baca Minor.csv: {}", e));
                }
            }
        } else {
            step(
                &mut log,
                3,
                "Minor.csv tidak di-upload - deskripsi akan diambil dari prdDD.csv saja",
            );
            log.push(
                "   [INFO] Bila deskripsi kosong, upload Minor.csv untuk fallback".to_string(),
            );
        }
        // STEP 3b: SUMBER DATA
        if inp.sumber_loaded {
            log.push(format!(
                "   \u{2713} {} desc + {} qty siap dari SUMBER DATA (fallback)",
                ribu(inp.sumber_desc.len()),
                ribu(inp.sumber_qty.len())
            ));
        } else {
            log.push(
                "   [INFO] SUMBER DATA belum lengkap - fallback desc/qty hanya dari Minor.csv"
                    .to_string(),
            );
        }

        // STEP 4: file terakhir -> metadata PLU
        let last_file = &prd_files[&max_dd];
        step(
            &mut log,
            4,
            &format!(
                "Membaca file terakhir (prd{}.csv) untuk daftar PLU & metadata...",
                dd2(max_dd)
            ),
        );
        let last_text = match std::fs::read(&last_file.path) {
            Ok(b) => decode_buf(&b),
            Err(e) => {
                return err(
                    &mut log,
                    format!("Gagal membaca {}: {}", last_file.display, e),
                )
            }
        };
        let last = match read_csv_stream(&last_text, &last_file.name) {
            Ok(t) => t,
            Err(e) => return err(&mut log, e),
        };
        let l_frac = match last.find_col(&["FRAC", "FRACTION"]) {
            Some(c) => c,
            None => {
                return err(
                    &mut log,
                    format!(
                        "File prdDD.csv belum punya kolom frac, jalankan ulang proses Line00 untuk tanggal tersebut.\nFile: {}",
                        last_file.display
                    ),
                )
            }
        };
        let l_plu = match last.find_col(&["PLU"]) {
            Some(c) => c,
            None => {
                return err(
                    &mut log,
                    format!("Kolom PLU tidak ditemukan di file: {}", last_file.display),
                )
            }
        };
        let l_desc2 = last.find_col(&["DESKRIPSI", "DESC2", "DESC"]);
        let l_lok = last.find_col(&["LOKASI", "PLANOGRAM"]);
        let l_type = last.find_col(&["TYPE", "TYPE_RAK"]);
        let l_qty2 = last.find_col(&["QTY_LPP", "QTY"]);
        let mut desc_from_minor = 0i64;
        let mut desc_from_sumber = 0i64;
        let mut qty_from_sumber = 0i64;
        let mut ada_baris = false;
        for row in last {
            ada_baris = true;
            let plu_asli = js_trim(&pstr_idx(&row, Some(l_plu)));
            if plu_asli.is_empty() {
                continue;
            }
            let key = norm_plu_js(&plu_asli);
            if plu_meta.contains_key(&key) {
                continue;
            }
            let mut deskripsi = match l_desc2 {
                Some(c) => js_trim(&pstr_idx(&row, Some(c))),
                None => String::new(),
            };
            if deskripsi.is_empty() {
                if let Some(md) = minor_desc_dict.get(&key) {
                    if !md.is_empty() {
                        deskripsi = md.clone();
                        desc_from_minor += 1;
                    }
                }
            }
            if deskripsi.is_empty() {
                if let Some(sd) = inp.sumber_desc.get(&key) {
                    if !sd.is_empty() {
                        deskripsi = sd.clone();
                        desc_from_sumber += 1;
                    }
                }
            }
            let mut qty_v = match l_qty2 {
                Some(c) => js_trim(&pstr_idx(&row, Some(c))),
                None => String::new(),
            };
            if qty_v.is_empty() {
                if let Some(sq) = inp.sumber_qty.get(&key) {
                    if !sq.is_empty() {
                        match crate::convert::try_float(sq) {
                            Some(fq) => {
                                if crate::convert::is_int(fq) {
                                    qty_v = format!("{}", fq as i64);
                                } else {
                                    qty_v = js_num_string(fq);
                                }
                            }
                            None => qty_v = sq.clone(),
                        }
                        qty_from_sumber += 1;
                    }
                }
            }
            let mut m = Meta::new();
            m.plu = plu_asli;
            m.diskripsi = deskripsi;
            m.lokasi = match l_lok {
                Some(c) => js_trim(&pstr_idx(&row, Some(c))),
                None => String::new(),
            };
            m.ttype = match l_type {
                Some(c) => js_trim(&pstr_idx(&row, Some(c))),
                None => String::new(),
            };
            m.qty_lpp = qty_v;
            let _ = &l_frac;
            plu_meta.insert(key.clone(), m);
            plu_order.push(key);
        }
        if !ada_baris {
            return err(&mut log, format!("File terakhir kosong: {}", last_file.display));
        }
        if plu_order.is_empty() {
            return err(
                &mut log,
                format!("Tidak ada baris PLU valid di file: {}", last_file.display),
            );
        }
        log.push(format!(
            "   \u{2713} {} PLU unik di file terakhir",
            ribu(plu_order.len())
        ));
        if desc_from_minor > 0 {
            log.push(format!(
                "   \u{2713} {} deskripsi diisi dari Minor.csv (fallback)",
                ribu(desc_from_minor as usize)
            ));
        }
        if desc_from_sumber > 0 {
            log.push(format!(
                "   \u{2713} {} deskripsi diisi dari SUMBER DATA (fallback)",
                ribu(desc_from_sumber as usize)
            ));
        }
        if qty_from_sumber > 0 {
            log.push(format!(
                "   \u{2713} {} qty_lpp diisi dari SUMBER DATA (fallback)",
                ribu(qty_from_sumber as usize)
            ));
        }

        // STEP 5: keterangan dari line00.csv
        step(&mut log, 5, "Mengambil keterangan dari line00.csv...");
        let ket_path = out_dir.join("line00.csv");
        let ket_dict = match std::fs::read(&ket_path) {
            Ok(b) => ket_from_line00_text(&decode_buf(&b)),
            Err(_) => BTreeMap::new(),
        };
        log.push(format!(
            "   \u{2713} {} keterangan ditemukan di line00.csv",
            ribu(ket_dict.len())
        ));
        for (pk, ket) in &ket_dict {
            if let Some(m) = plu_meta.get_mut(pk) {
                m.keterangan = ket.clone();
            }
        }

        // STEP 6: isi frac01..frac31 (first-wins per kolom)
        let t6 = Instant::now();
        step(
            &mut log,
            6,
            &format!(
                "Mengisi kolom {}01..{}31 dari tiap file prdDD.csv...",
                prefix, prefix
            ),
        );
        for &dd_i in &dds {
            let col_name = format!("{}{}", prefix, dd2(dd_i));
            let f_obj = &prd_files[&dd_i];
            let ftext = match std::fs::read(&f_obj.path) {
                Ok(b) => decode_buf(&b),
                Err(e) => {
                    log.push(format!("   [PERINGATAN] Gagal baca {}: {}", f_obj.name, e));
                    continue;
                }
            };
            let frows = match read_csv_stream(&ftext, &f_obj.name) {
                Ok(r) => r,
                Err(e) => {
                    log.push(format!("   [PERINGATAN] Gagal baca {}: {}", f_obj.name, e));
                    continue;
                }
            };
            let fp = frows.find_col(&["PLU"]);
            let ff = frows.find_col(&["FRAC", "FRACTION"]);
            if fp.is_none() || ff.is_none() {
                log.push(format!(
                    "   [PERINGATAN] {} tidak punya kolom PLU/FRAC - dilewati",
                    f_obj.name
                ));
                continue;
            }
            let fp = fp.unwrap();
            let ff = ff.unwrap();
            for row in frows {
                let fk = norm_plu_js(&nstr_idx(&row, Some(fp)));
                if fk.is_empty() {
                    continue;
                }
                if let Some(m) = plu_meta.get_mut(&fk) {
                    let fval = js_trim(&pstr_idx(&row, Some(ff)));
                    if m.get(&col_name, prefix).is_empty() {
                        m.set(&col_name, prefix, fval);
                    }
                }
            }
            files_read_count += 1;
        }
        log.push(format!(
            "   \u{2713} {} file dibaca, kolom frac terisi ({}s)",
            ribu(files_read_count as usize),
            secs(t6)
        ));

        // STEP 7: simpan tabel Frac (keterangan dari line00)
        step(
            &mut log,
            7,
            &format!("Menyimpan tabel Frac ke {}\\{}...", data_dir_disp, cfg.table_csv),
        );
        log.push(format!(
            "   \u{2713} Tabel Frac: {} baris tersimpan",
            ribu(plu_order.len())
        ));

        // STEP 8: H-1 (selalu dari folder dasar via pathutil)
        step(
            &mut log,
            8,
            &format!("Filter perubahan frac: h-1={} vs h={}...", prev_col, h_col),
        );
        if prev_in_prev_month {
            let prev_folder_name = folder_bulan(&prev_date);
            let prev_path_disp = format!(
                "{}\\{}\\prd{}.csv",
                out_dir_disp,
                prev_folder_name,
                dd2(prev_dd)
            );
            log.push(format!(
                "   h=01 -> h-1 di bulan sebelumnya: {}/prd{}.csv",
                prev_folder_name,
                dd2(prev_dd)
            ));
            let prev_dir = out_dir.join(&prev_folder_name);
            let prev_files = match scan_prd_dir(
                &prev_dir,
                &format!("{}\\{}", out_dir_disp, prev_folder_name),
            ) {
                Ok(Some(f)) if !f.is_empty() => f,
                _ => {
                    return err(
                        &mut log,
                        format!(
                            "Folder h-1 tidak ditemukan: {}\\{}\nJalankan proses LINE00 untuk bulan sebelumnya terlebih dahulu.",
                            out_dir_disp, prev_folder_name
                        ),
                    )
                }
            };
            let prev_obj = match prev_files.get(&prev_dd) {
                Some(f) => f,
                None => {
                    return err(
                        &mut log,
                        format!(
                            "File h-1 tidak ditemukan: {}\nJalankan proses LINE00 untuk tanggal {} terlebih dahulu.",
                            prev_path_disp,
                            fmt_tgl(&prev_date)
                        ),
                    )
                }
            };
            let prev_text = match std::fs::read(&prev_obj.path) {
                Ok(b) => decode_buf(&b),
                Err(e) => {
                    return err(
                        &mut log,
                        format!("Gagal baca file h-1 ({}): {}", prev_path_disp, e),
                    )
                }
            };
            let prev_parsed = match read_csv_stream(&prev_text, &prev_obj.name) {
                Ok(p) => p,
                Err(e) => return err(&mut log, e),
            };
            let pp = match prev_parsed.find_col(&["PLU"]) {
                Some(c) => c,
                None => {
                    return err(
                        &mut log,
                        format!(
                            "File prdDD.csv belum punya kolom frac, jalankan ulang proses Line00 untuk tanggal tersebut.\nFile: {}",
                            prev_path_disp
                        ),
                    )
                }
            };
            let pf = match prev_parsed.find_col(&["FRAC", "FRACTION"]) {
                Some(c) => c,
                None => {
                    return err(
                        &mut log,
                        format!(
                            "File prdDD.csv belum punya kolom frac, jalankan ulang proses Line00 untuk tanggal tersebut.\nFile: {}",
                            prev_path_disp
                        ),
                    )
                }
            };
            let mut prev_ada_baris = false;
            for row in prev_parsed {
                prev_ada_baris = true;
                let pk = norm_plu_js(&pstr_idx(&row, Some(pp)));
                if pk.is_empty() {
                    continue;
                }
                if !prev_dict.contains_key(&pk) {
                    prev_dict.insert(pk, js_trim(&pstr_idx(&row, Some(pf))));
                }
            }
            if !prev_ada_baris {
                return err(&mut log, format!("File h-1 kosong: {}", prev_path_disp));
            }
            use_prev_dict = true;
        }
    } else {
        // ============================================================
        // CABANG KDSB / MINOR (metadata dari file H)
        // ============================================================
        // STEP 3: validasi file H
        step(
            &mut log,
            3,
            &format!("Memeriksa file H: {}", base_name(&h_file_display)),
        );

        // STEP 4: baca file H
        step(
            &mut log,
            4,
            &format!(
                "Membaca file H untuk daftar PLU & metadata: {}...",
                base_name(&h_file_display)
            ),
        );
        let h_obj = &prd_files[&h];
        let h_text = match std::fs::read(&h_obj.path) {
            Ok(b) => decode_buf(&b),
            Err(e) => {
                return err(
                    &mut log,
                    format!("Gagal membaca file H {}: {}", h_file_display, e),
                )
            }
        };
        let h_parsed = match read_csv_stream(&h_text, &h_obj.name) {
            Ok(p) => p,
            Err(e) => return err(&mut log, e),
        };
        let need_keys: &[&str] = if inp.mod_key == "kdsb" {
            &["plu", "diskripsi", "ptag", "lokasi", "type", "kdsb", "qty_lpp"]
        } else {
            &["plu", "diskripsi", "ptag", "lokasi", "type", "minor", "frac", "qty_lpp"]
        };
        let mut col_map: BTreeMap<&str, usize> = BTreeMap::new();
        let mut missing_cols: Vec<&str> = Vec::new();
        for nk in need_keys {
            match h_parsed.find_col(kandidat(nk)) {
                Some(c) => {
                    col_map.insert(nk, c);
                }
                None => missing_cols.push(nk),
            }
        }
        if !missing_cols.is_empty() {
            let saran = if missing_cols
                .contains(&(if inp.mod_key == "kdsb" { "kdsb" } else { "minor" }))
            {
                "\nSaran: jalankan ulang proses Line00 untuk tanggal tersebut."
            } else {
                ""
            };
            return err(
                &mut log,
                format!(
                    "File H {} tidak punya kolom wajib: {}.{}",
                    base_name(&h_file_display),
                    missing_cols
                        .iter()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    saran
                ),
            );
        }
        let mut h_ada_baris = false;
        for row in h_parsed {
            h_ada_baris = true;
            let hplu = js_trim(&nstr_idx(&row, Some(col_map["plu"])));
            if hplu.is_empty() {
                continue;
            }
            let hk2 = norm_plu_js(&hplu);
            if plu_meta.contains_key(&hk2) {
                continue;
            }
            let mut m = Meta::new();
            m.plu = hplu;
            m.diskripsi = nstr_idx(&row, Some(col_map["diskripsi"]));
            m.ptag = nstr_idx(&row, Some(col_map["ptag"]));
            m.lokasi = nstr_idx(&row, Some(col_map["lokasi"]));
            m.ttype = nstr_idx(&row, Some(col_map["type"]));
            m.lpp = nstr_idx(&row, Some(col_map["qty_lpp"]));
            if inp.mod_key == "minor" {
                m.frac = nstr_idx(&row, Some(col_map["frac"]));
            }
            plu_meta.insert(hk2.clone(), m);
            plu_order.push(hk2);
        }
        if !h_ada_baris {
            return err(
                &mut log,
                format!("File H kosong (tidak ada baris): {}", h_file_display),
            );
        }
        if plu_order.is_empty() {
            return err(
                &mut log,
                format!("Tidak ada baris PLU valid di file H: {}", h_file_display),
            );
        }
        log.push(format!(
            "   \u{2713} {} PLU unik di file H",
            ribu(plu_order.len())
        ));

        // STEP 5: isi kolom harian (last-wins)
        step(
            &mut log,
            5,
            &format!(
                "Mengisi kolom {}01..{}31 dari tiap file prdDD.csv...",
                prefix, prefix
            ),
        );
        let val_candidates = if inp.mod_key == "kdsb" {
            kandidat("kdsb")
        } else {
            kandidat("minor")
        };
        for &dd_i in &dds {
            let col_name = format!("{}{}", prefix, dd2(dd_i));
            let f_obj = &prd_files[&dd_i];
            let lookup: Option<BTreeMap<String, Vec<String>>>;
            match std::fs::read(&f_obj.path) {
                Ok(b) => {
                    let lt = decode_buf(&b);
                    match read_csv_stream(&lt, &f_obj.name) {
                        Ok(lrows) => {
                            let lp = lrows.find_col(kandidat("plu"));
                            let lv = lrows.find_col(val_candidates);
                            let lf2 = if inp.mod_key == "minor" {
                                lrows.find_col(kandidat("frac"))
                            } else {
                                None
                            };
                            if lp.is_none() || lv.is_none() {
                                log.push(format!(
                                    "   [PERINGATAN] {} tidak punya kolom plu/{} - {} dilewati. Bila kolom {} tidak ada, jalankan ulang proses Line00 untuk tanggal tersebut.",
                                    f_obj.name,
                                    if inp.mod_key == "kdsb" { "kdsb" } else { "minor_toko" },
                                    col_name,
                                    if inp.mod_key == "kdsb" { "kdsb" } else { "minor_toko" }
                                ));
                                lookup = None;
                            } else {
                                let lp = lp.unwrap();
                                let lv = lv.unwrap();
                                let mut lk_map: BTreeMap<String, Vec<String>> =
                                    BTreeMap::new();
                                for row in lrows {
                                    let lk = norm_plu_js(&nstr_idx(&row, Some(lp)));
                                    if lk.is_empty() || lk_map.contains_key(&lk) {
                                        continue;
                                    }
                                    let entry = if inp.mod_key == "minor" {
                                        vec![
                                            nstr_idx(&row, Some(lv)),
                                            match lf2 {
                                                Some(c) => nstr_idx(&row, Some(c)),
                                                None => String::new(),
                                            },
                                        ]
                                    } else {
                                        vec![nstr_idx(&row, Some(lv))]
                                    };
                                    lk_map.insert(lk, entry);
                                }
                                lookup = Some(lk_map);
                            }
                        }
                        Err(e) => {
                            log.push(format!(
                                "   [PERINGATAN] Gagal baca {}: {}",
                                f_obj.name, e
                            ));
                            lookup = None;
                        }
                    }
                }
                Err(e) => {
                    log.push(format!(
                        "   [PERINGATAN] Gagal baca {}: {}",
                        f_obj.name, e
                    ));
                    lookup = None;
                }
            }
            match lookup {
                None => {
                    // kolom tak terdefinisi tetap ada (sudah "" sejak Meta::new)
                    continue;
                }
                Some(lk_map) => {
                    files_read_count += 1;
                    for (zkey, m) in plu_meta.iter_mut() {
                        if inp.mod_key == "minor" {
                            let ent = lk_map.get(zkey);
                            m.set(
                                &col_name,
                                prefix,
                                ent.map(|e| e[0].clone()).unwrap_or_default(),
                            );
                            if dd_i == h {
                                if let Some(e) = ent {
                                    m.frac = if e.len() > 1 {
                                        e[1].clone()
                                    } else {
                                        String::new()
                                    };
                                }
                            }
                        } else {
                            let v = lk_map
                                .get(zkey)
                                .map(|e| e[0].clone())
                                .unwrap_or_default();
                            m.set(&col_name, prefix, v);
                        }
                    }
                }
            }
        }
        for (_, m) in plu_meta.iter_mut() {
            for d in 1..=31u32 {
                let cn = format!("{}{}", prefix, dd2(d));
                if m.get(&cn, prefix).is_empty() {
                    m.set(&cn, prefix, String::new());
                }
            }
        }
        log.push(format!(
            "   \u{2713} {} file dibaca, kolom {} terisi ({}s)",
            ribu(files_read_count as usize),
            prefix,
            secs(t_start)
        ));

        // STEP 6: simpan tabel (keterangan masih kosong - sama seperti Python)
        step(
            &mut log,
            6,
            &format!(
                "Menyimpan tabel {} ke {}\\{}...",
                cfg.tabel_label, data_dir_disp, cfg.table_csv
            ),
        );
        log.push(format!(
            "   \u{2713} Tabel {}: {} baris tersimpan",
            cfg.tabel_label,
            ribu(plu_order.len())
        ));

        // STEP 7: H-1
        step(
            &mut log,
            7,
            &format!(
                "Filter perubahan {}: h-1={} vs h={}...",
                if inp.mod_key == "kdsb" { "kdsb" } else { "minor" },
                prev_col,
                h_col
            ),
        );
        if prev_in_prev_month {
            let prev_folder_name = folder_bulan(&prev_date);
            let prev_path_disp = format!(
                "{}\\{}\\prd{}.csv",
                out_dir_disp,
                prev_folder_name,
                dd2(prev_dd)
            );
            log.push(format!(
                "   h=01 -> h-1 di bulan sebelumnya: {}/prd{}.csv",
                prev_folder_name,
                dd2(prev_dd)
            ));
            let prev_dir = out_dir.join(&prev_folder_name);
            if !prev_dir.is_dir() {
                return err(
                    &mut log,
                    format!(
                        "Folder h-1 tidak ditemukan: {}\\{}\nJalankan proses LINE00 untuk bulan sebelumnya terlebih dahulu.",
                        out_dir_disp, prev_folder_name
                    ),
                );
            }
            let prev_files = match scan_prd_dir(
                &prev_dir,
                &format!("{}\\{}", out_dir_disp, prev_folder_name),
            ) {
                Ok(Some(f)) if !f.is_empty() => f,
                _ => {
                    return err(
                        &mut log,
                        format!(
                            "Folder h-1 tidak ditemukan: {}\\{}\nJalankan proses LINE00 untuk bulan sebelumnya terlebih dahulu.",
                            out_dir_disp, prev_folder_name
                        ),
                    )
                }
            };
            let prev_obj = match prev_files.get(&prev_dd) {
                Some(f) => f,
                None => {
                    return err(
                        &mut log,
                        format!(
                            "File h-1 tidak ditemukan: {}\nJalankan proses LINE00 untuk tanggal {} terlebih dahulu.",
                            prev_path_disp,
                            fmt_tgl(&prev_date)
                        ),
                    )
                }
            };
            let prev_text = match std::fs::read(&prev_obj.path) {
                Ok(b) => decode_buf(&b),
                Err(e) => {
                    return err(
                        &mut log,
                        format!("Gagal baca file h-1 ({}): {}", prev_path_disp, e),
                    )
                }
            };
            let pp2 = match read_csv_stream(&prev_text, &prev_obj.name) {
                Ok(p) => p,
                Err(e) => return err(&mut log, e),
            };
            let p_plu = pp2.find_col(kandidat("plu"));
            let p_val = pp2.find_col(if inp.mod_key == "kdsb" {
                kandidat("kdsb")
            } else {
                kandidat("minor")
            });
            if p_plu.is_none() || p_val.is_none() {
                return err(
                    &mut log,
                    format!(
                        "File h-1 {} tidak punya kolom plu/{}. Jalankan ulang proses Line00 untuk tanggal {}.",
                        base_name(&prev_path_disp),
                        if inp.mod_key == "kdsb" { "kdsb" } else { "minor_toko" },
                        fmt_tgl(&prev_date)
                    ),
                );
            }
            let p_plu = p_plu.unwrap();
            let p_val = p_val.unwrap();
            for row in pp2 {
                let pk2 = norm_plu_js(&nstr_idx(&row, Some(p_plu)));
                if pk2.is_empty() || prev_dict.contains_key(&pk2) {
                    continue;
                }
                prev_dict.insert(pk2, nstr_idx(&row, Some(p_val)));
            }
            use_prev_dict = true;
        }
    }

    // getPrev
    let get_prev = |k: &str, meta_map: &BTreeMap<String, Meta>| -> String {
        if use_prev_dict {
            return prev_dict.get(k).cloned().unwrap_or_default();
        }
        meta_map
            .get(k)
            .map(|m| m.get(&prev_col, prefix))
            .unwrap_or_default()
    };

    // ====== filter perubahan + baris final ======
    // ====== filter perubahan + tulis hasil CSV STREAMING (v2.4) ======
    // Dulu: final_rows: Vec<BTreeMap<String,String>> menahan seluruh baris
    // hasil di memori (~700 byte/baris; 300 ribu PLU -> ~200 MB) sebelum
    // diserialisasi. Kini baris hasil ditulis LANGSUNG ke file laporan
    // satu per satu (isi & urutan byte identik, memori konstan).
    let mut final_count: usize = 0;
    let mut same_count: i64 = 0;
    let mut tdk_count: i64 = 0;
    let mut ket_breakdown: BTreeMap<String, i64> = BTreeMap::new();
    ket_breakdown.insert("Normal".to_string(), 0);
    ket_breakdown.insert("Pindah Bulky Karton".to_string(), 0);
    ket_breakdown.insert("Pindah Frac".to_string(), 0);
    ket_breakdown.insert("Perubahan Minor".to_string(), 0);
    // ====== STEP 9: siapkan file hasil CSV (laporan\) ======
    let mut hasil_cols: Vec<String> = cfg.hasil_base.iter().map(|s| s.to_string()).collect();
    hasil_cols.push(prev_col.clone());
    hasil_cols.push(h_col.clone());
    hasil_cols.push("keterangan".to_string());
    let idx_lpp = hasil_cols.iter().position(|c| c == "lpp");
    let idx_frac = hasil_cols.iter().position(|c| c == "frac");
    let idx_prev = hasil_cols.iter().position(|c| *c == prev_col);
    let idx_h = hasil_cols.iter().position(|c| *c == h_col);
    let laporan_file = inp.main.join("laporan").join(cfg.hasil_csv);
    if let Some(par) = laporan_file.parent() {
        if let Err(e) = std::fs::create_dir_all(par) {
            return err(
                &mut log,
                format!(
                    "File hasil ({}\\{}): menyiapkan folder tujuan gagal: {}",
                    laporan_dir_disp, cfg.hasil_csv, e
                ),
            );
        }
    }
    let mut hasil_w = match CsvFileWriter::create(&laporan_file) {
        Ok(w) => w,
        Err(e) => {
            return err(
                &mut log,
                format!(
                    "File hasil ({}\\{}): menulis gagal: {}",
                    laporan_dir_disp, cfg.hasil_csv, e
                ),
            )
        }
    };
    if let Err(e) = hasil_w.line(&csv_line(
        &hasil_cols.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        ',',
    )) {
        return err(
            &mut log,
            format!(
                "File hasil ({}\\{}): menulis gagal: {}",
                laporan_dir_disp, cfg.hasil_csv, e
            ),
        );
    }

    for mkey in &plu_order {
        let meta = &plu_meta[mkey];
        let v_h = meta.get(&h_col, prefix);
        let v_prev = get_prev(mkey, &plu_meta);
        let equal = match inp.mod_key.as_str() {
            "frac" => frac_equal(&v_prev, &v_h),
            "kdsb" => kdsb_equal(&v_prev, &v_h),
            _ => minor_equal(&v_prev, &v_h),
        };
        if equal {
            same_count += 1;
            continue;
        }
        let type_val = js_trim(&meta.ttype).to_uppercase();
        if type_val == "TDKPICK" {
            tdk_count += 1;
            continue;
        }
        let ket = if cfg.rules {
            let k = ket_minor(&v_h, &meta.frac, &meta.ttype);
            *ket_breakdown.entry(k.clone()).or_insert(0) += 1;
            k
        } else {
            cfg.ket_fixed.to_string()
        };
        // susun nilai baris urut sesuai hasil_cols (persis serialisasi lama
        // yang membaca out_row per hasil_cols — kini tanpa BTreeMap)
        let mut vals: Vec<String> = Vec::with_capacity(hasil_cols.len());
        for bc in cfg.hasil_base {
            let v = if *bc == "frac" {
                meta.frac.clone()
            } else {
                meta.get(bc, prefix)
            };
            vals.push(v);
        }
        vals.push(v_prev);
        vals.push(v_h);
        vals.push(ket);
        if cfg.hasil_fmt_lpp {
            if let Some(i) = idx_lpp {
                vals[i] = fmt_lpp(&vals[i]);
            }
        }
        if cfg.hasil_fmt_frac {
            if let Some(i) = idx_frac {
                vals[i] = fmt_num_maybe(&vals[i]);
            }
        }
        if cfg.hasil_fmt_days {
            if let Some(i) = idx_prev {
                vals[i] = fmt_num_maybe(&vals[i]);
            }
            if let Some(i) = idx_h {
                vals[i] = fmt_num_maybe(&vals[i]);
            }
        }
        if let Err(e) = hasil_w.line(&csv_line(
            &vals.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            ',',
        )) {
            return err(
                &mut log,
                format!(
                    "File hasil ({}\\{}): menulis gagal: {}",
                    laporan_dir_disp, cfg.hasil_csv, e
                ),
            );
        }
        final_count += 1;
    }
    if let Err(e) = hasil_w.done() {
        return err(
            &mut log,
            format!(
                "File hasil ({}\\{}): menulis gagal: {}",
                laporan_dir_disp, cfg.hasil_csv, e
            ),
        );
    }
    match inp.mod_key.as_str() {
        "frac" => {
            log.push(format!("   Dihapus karena frac sama : {}", ribu(same_count as usize)));
            log.push(format!("   Dihapus karena TDKPICK  : {}", ribu(tdk_count as usize)));
            log.push(format!("   Baris final perubahan   : {}", ribu(final_count)));
        }
        "kdsb" => {
            log.push(format!("   Dihapus karena kdsb sama: {}", ribu(same_count as usize)));
            log.push(format!("   Dihapus karena TDKPICK  : {}", ribu(tdk_count as usize)));
            log.push(format!("   Baris final perubahan   : {}", ribu(final_count)));
        }
        _ => {
            log.push(format!(
                "   Dihapus karena minor sama: {}",
                ribu(same_count as usize)
            ));
            log.push(format!("   Dihapus karena TDKPICK  : {}", ribu(tdk_count as usize)));
            log.push(format!("   Baris final perubahan   : {}", ribu(final_count)));
            log.push(format!(
                "   Keterangan breakdown    : Normal={}, Pindah Bulky Karton={}, Pindah Frac={}, Lainnya={}",
                ket_breakdown["Normal"],
                ket_breakdown["Pindah Bulky Karton"],
                ket_breakdown["Pindah Frac"],
                ket_breakdown["Perubahan Minor"]
            ));
        }
    }

    step(
        &mut log,
        9,
        &format!("Menyimpan {}\\{}...", laporan_dir_disp, cfg.hasil_csv),
    );
    log.push(format!(
        "   \u{2713} Tersimpan: {}\\{} ({} baris)",
        laporan_dir_disp,
        cfg.hasil_csv,
        ribu(final_count)
    ));

    // ====== tabel CSV (data\*.csv) - keterangan kondisi saat ini ======
    // (v2.4: ditulis STREAMING baris demi baris — dulu seluruh isi ditahan
    // sebagai Vec<String> + String gabungan ~2x ukuran file di memori.)
    let mut table_cols: Vec<String> = cfg.table_base.iter().map(|s| s.to_string()).collect();
    table_cols.extend(day_cols(prefix));
    table_cols.push("keterangan".to_string());
    let table_file = inp.main.join("data").join(cfg.table_csv);
    if let Some(par) = table_file.parent() {
        if let Err(e) = std::fs::create_dir_all(par) {
            return err(
                &mut log,
                format!(
                    "File tabel ({}\\{}): menyiapkan folder tujuan gagal: {}",
                    data_dir_disp, cfg.table_csv, e
                ),
            );
        }
    }
    let mut table_w = match CsvFileWriter::create(&table_file) {
        Ok(w) => w,
        Err(e) => {
            return err(
                &mut log,
                format!(
                    "File tabel ({}\\{}): menulis gagal: {}",
                    data_dir_disp, cfg.table_csv, e
                ),
            )
        }
    };
    if let Err(e) = table_w.line(&csv_line(
        &table_cols.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        ',',
    )) {
        return err(
            &mut log,
            format!(
                "File tabel ({}\\{}): menulis gagal: {}",
                data_dir_disp, cfg.table_csv, e
            ),
        );
    }
    for key in &plu_order {
        let meta = &plu_meta[key];
        let mut tarr: Vec<String> = Vec::new();
        for cn in &table_cols {
            let mut v = meta.get(cn, prefix);
            if cn == "lpp" && cfg.table_fmt_lpp {
                v = fmt_lpp(&v);
            }
            if cn == "frac" && cfg.table_fmt_frac {
                v = fmt_num_maybe(&v);
            }
            tarr.push(v);
        }
        if let Err(e) = table_w.line(&csv_line(
            &tarr.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            ',',
        )) {
            return err(
                &mut log,
                format!(
                    "File tabel ({}\\{}): menulis gagal: {}",
                    data_dir_disp, cfg.table_csv, e
                ),
            );
        }
    }
    if let Err(e) = table_w.done() {
        return err(
            &mut log,
            format!(
                "File tabel ({}\\{}): menulis gagal: {}",
                data_dir_disp, cfg.table_csv, e
            ),
        );
    }

    // ====== STEP 10: history xlsx (keterangan diisi utk kdsb/minor) ======
    if inp.mod_key == "kdsb" || inp.mod_key == "minor" {
        for key in &plu_order {
            let v_h = plu_meta[key].get(&h_col, prefix);
            let v_prev = get_prev(key, &plu_meta);
            let equal = match inp.mod_key.as_str() {
                "frac" => frac_equal(&v_prev, &v_h),
                "kdsb" => kdsb_equal(&v_prev, &v_h),
                _ => minor_equal(&v_prev, &v_h),
            };
            if !equal {
                let ttype = plu_meta[key].ttype.clone();
                let fr = plu_meta[key].frac.clone();
                if js_trim(&ttype).to_uppercase() != "TDKPICK" {
                    let ket = if cfg.rules {
                        ket_minor(&v_h, &fr, &ttype)
                    } else {
                        cfg.ket_fixed.to_string()
                    };
                    plu_meta.get_mut(key).unwrap().keterangan = ket;
                }
            }
        }
    }
    step(
        &mut log,
        10,
        &format!(
            "Menyimpan history lengkap ke {}\\{}...",
            out_dir_disp, cfg.history_xlsx
        ),
    );
    // v2.2: History XLSX ditulis STREAMING langsung ke main\output\ —
    // byte-exact dengan mesin JS, tapi TIDAK lagi menahan seluruh isi di
    // memori (dulu: xrows + String sheet + Vec zip + clone di endpoint =
    // ~4x ukuran file di RAM; data besar -> aplikasi close sendiri).
    let history_file = out_dir.join(&cfg.history_xlsx);
    if let Some(par) = history_file.parent() {
        if let Err(e) = std::fs::create_dir_all(par) {
            return err(&mut log, format!("Gagal menyiapkan folder output: {}", e));
        }
    }
    {
        let po = &plu_order;
        let pm = &plu_meta;
        let fill: &mut dyn FnMut(usize, &mut Vec<String>) = &mut |i, cells| {
            let meta = &pm[&po[i]];
            for cn in &table_cols {
                cells.push(meta.get(cn, prefix));
            }
        };
        if let Err(e) = write_xlsx_to_file(&history_file, &table_cols, po.len(), fill) {
            return err(
                &mut log,
                format!("Gagal menulis {}: {}", cfg.history_xlsx, e),
            );
        }
    }
    log.push(format!(
        "   \u{2713} Tersimpan: {}\\{} ({} baris)",
        out_dir_disp,
        cfg.history_xlsx,
        ribu(plu_order.len())
    ));

    let total = secs(t_start);
    log.push(String::new());
    log.push(format!("\u{2705} Proses selesai dalam {} detik!", total));

    Ok(PerubahanOutput {
        log,
        files_read: files_read_count,
        missing_days,
        plu_count: plu_order.len(),
        same_count,
        tdkpick_count: tdk_count,
        final_count,
        ket_breakdown,
        h_col,
        prev_col,
        prev_in_prev_month,
        table_path: format!("{}\\{}", data_dir_disp, cfg.table_csv),
        hasil_path: format!("{}\\{}", laporan_dir_disp, cfg.hasil_csv),
        history_path: format!("{}\\{}", out_dir_disp, cfg.history_xlsx),
        total_time: total,
    })
}

// ================= endpoint helper (api.rs) =================

/// Susun Value hasil untuk balasan endpoint (identik dengan result JS).
pub fn result_to_value(out: &PerubahanOutput, written: &[String]) -> Value {
    let mut kb = Map::new();
    for k in [
        "Normal",
        "Pindah Bulky Karton",
        "Pindah Frac",
        "Perubahan Minor",
    ] {
        kb.insert(
            k.to_string(),
            json!(out.ket_breakdown.get(k).copied().unwrap_or(0)),
        );
    }
    json!({
        "files_read": out.files_read,
        "missing_days": out.missing_days,
        "plu_count": out.plu_count,
        "same_count": out.same_count,
        "tdkpick_count": out.tdkpick_count,
        "final_count": out.final_count,
        "keterangan_breakdown": kb,
        "h_col": out.h_col,
        "prev_col": out.prev_col,
        "prev_in_prev_month": out.prev_in_prev_month,
        "table_path": out.table_path,
        "hasil_path": out.hasil_path,
        "history_path": out.history_path,
        "total_time": out.total_time,
        "saved": { "written": written },
    })
}

// ================= uji golden-vector (paritas dgn mesin JS asli) =================

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// decoder base64 kecil (tanpa crate) untuk membandingkan file golden.
    fn b64dec(s: &str) -> Vec<u8> {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = Vec::new();
        let mut buf: u32 = 0;
        let mut bits = 0u32;
        for ch in s.bytes() {
            if ch == b'\n' || ch == b'\r' {
                continue;
            }
            let v = match T.iter().position(|&c| c == ch) {
                Some(v) => v as u32,
                None => break,
            };
            buf = (buf << 6) | v;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push(((buf >> bits) & 0xFF) as u8);
            }
        }
        out
    }

    /// samakan timing di log (toFixed(1) tidak deterministik antar mesin).
    fn norm_log(l: &str) -> String {
        if let Some(i) = l.find(" terisi (") {
            if l.ends_with("s)") {
                return format!("{} terisi (0.0s)", &l[..i]);
            }
        }
        if let Some(i) = l.find("Proses selesai dalam ") {
            return format!("{}Proses selesai dalam 0.0 detik!", &l[..i]);
        }
        l.to_string()
    }

    #[test]
    fn test_perubahan_golden_paritas_js() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/golden-perubahan.json"
        );
        let raw = std::fs::read_to_string(path).unwrap();
        let cases: Vec<Value> = serde_json::from_str(&raw).unwrap();
        assert!(cases.len() >= 5, "golden perubahan harus ada beberapa kasus");
        for c in &cases {
            let name = c["name"].as_str().unwrap().to_string();
            assert!(
                c.get("error").is_none(),
                "golden kasus {} berisi error: {}",
                name,
                c.get("error").and_then(|e| e.as_str()).unwrap_or("?")
            );

            // fixture: tulis ke folder temp
            let dir = std::env::temp_dir().join(format!(
                "bliper-{}-{}",
                name,
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            let main_dir = dir.join("main");
            let src_dir = dir.join("src");
            for (k, v) in c["fixture"].as_object().unwrap() {
                let s = v.as_str().unwrap();
                let (base, rest) = if k.starts_with("output/") || k.starts_with("data/") {
                    (main_dir.clone(), k.clone())
                } else {
                    (src_dir.clone(), k.clone())
                };
                let full = base.join(&rest); /* kunci golden memakai "/" */
                std::fs::create_dir_all(full.parent().unwrap()).unwrap();
                std::fs::write(full, s).unwrap();
            }

            // input dari golden
            let tg = c["tanggal"].as_array().unwrap();
            let tanggal = Tgl {
                y: tg[0].as_i64().unwrap() as i32,
                m: tg[1].as_u64().unwrap() as u32,
                d: tg[2].as_u64().unwrap() as u32,
            };
            let mut sd: BTreeMap<String, String> = BTreeMap::new();
            let mut sq: BTreeMap<String, String> = BTreeMap::new();
            let mut sumber_loaded = false;
            if let Some(sm) = c["sumber"].as_object() {
                sumber_loaded = sm["loaded"].as_bool().unwrap_or(false);
                if let Some(d0) = sm["desc"].as_object() {
                    for (k, v) in d0 {
                        sd.insert(k.clone(), v.as_str().unwrap().to_string());
                    }
                }
                if let Some(q0) = sm["qty"].as_object() {
                    for (k, v) in q0 {
                        sq.insert(k.clone(), v.as_str().unwrap().to_string());
                    }
                }
            }
            let inp = PerubahanInput {
                mod_key: c["modKey"].as_str().unwrap().to_string(),
                tanggal,
                main: &main_dir,
                src: &src_dir,
                main_display: "[FOLDER DATA BELUM DIPILIH]".to_string(),
                folder_mode: c["folderMode"].as_str().unwrap().to_string(),
                custom_root: c["customRoot"].as_str().unwrap_or("").to_string(),
                minor_text: c["minorText"].as_str().map(|s| s.to_string()),
                minor_name: c["minorName"].as_str().map(|s| s.to_string()),
                sumber_desc: sd,
                sumber_qty: sq,
                sumber_loaded,
            };

            let out = match run(&inp) {
                Ok(o) => o,
                Err(e) => panic!("kasus {} gagal di Rust: {}", name, e.message),
            };

            // 1. log (timing dinormalisasi)
            let glog: Vec<String> = c["log"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| norm_log(v.as_str().unwrap()))
                .collect();
            let rlog: Vec<String> = out.log.iter().map(|l| norm_log(l)).collect();
            assert_eq!(rlog, glog, "log beda untuk {}", name);

            // 2. result (tanpa total_time)
            let written = vec![
                out.table_path.clone(),
                out.hasil_path.clone(),
                out.history_path.clone(),
            ];
            let mut rv = result_to_value(&out, &written);
            if let Value::Object(m) = &mut rv {
                m.remove("total_time");
            }
            assert_eq!(rv, c["result"], "result beda untuk {}", name);

            // 3. file CSV byte-exact — v2.4: tabel & hasil ditulis mesin
            //    LANGSUNG ke data\ & laporan\ (ber-BOM); baca balik dari
            //    file dan buang BOM agar membandingkan isi seperti dulu.
            let cfg_x = cfg_for(&inp.mod_key).unwrap();
            let strip_bom = |mut b: Vec<u8>| -> Vec<u8> {
                if b.starts_with("\u{FEFF}".as_bytes()) {
                    b.drain(0..3);
                }
                b
            };
            let tabel_disk = strip_bom(
                std::fs::read(main_dir.join("data").join(&cfg_x.table_csv))
                    .unwrap_or_default(),
            );
            assert_eq!(
                tabel_disk,
                b64dec(c["files"]["tabel"].as_str().unwrap()),
                "tabel beda untuk {}",
                name
            );
            let hasil_disk = strip_bom(
                std::fs::read(main_dir.join("laporan").join(&cfg_x.hasil_csv))
                    .unwrap_or_default(),
            );
            assert_eq!(
                hasil_disk,
                b64dec(c["files"]["hasil"].as_str().unwrap()),
                "hasil beda untuk {}",
                name
            );

            // 4. XLSX byte-exact (ZIP STORE port) — v2.2: file ditulis mesin
            //    secara STREAMING ke main\output\, baca kembali dari sana.
            let xlsx_disk = std::fs::read(main_dir.join("output").join(&cfg_x.history_xlsx))
                .unwrap_or_default();
            assert_eq!(
                xlsx_disk,
                b64dec(c["files"]["xlsx"].as_str().unwrap()),
                "xlsx beda untuk {}",
                name
            );

            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn test_ket_minor_semua_kategori() {
        assert_eq!(ket_minor("1", "2", "NONRAK"), "Normal");
        assert_eq!(ket_minor("2", "2", "NONRAK"), "Pindah Bulky Karton");
        assert_eq!(ket_minor("3", "2", "NONRAK"), "Perubahan Minor");
        assert_eq!(ket_minor("1", "2", "BULKY_KARTON"), "Pindah Frac");
        assert_eq!(ket_minor("2", "2", "BULKY_KARTON"), "Perubahan Minor");
        assert_eq!(ket_minor("", "2", "NONRAK"), "Perubahan Minor");
        assert_eq!(ket_minor("1", "", "NONRAK"), "Perubahan Minor");
    }

    #[test]
    fn test_norm_plu_js_bom() {
        // trim JS menghapus BOM: kolom pertama file ber-BOM tetap dikenali
        assert_eq!(norm_plu_js("\u{FEFF}0012"), "12");
        assert_eq!(norm_plu_js("  0012 "), "12");
        assert_eq!(norm_plu_js("Abc"), "abc");
        assert_eq!(js_trim("\u{FEFF}plu"), "plu");
    }

    #[test]
    fn test_zip_store_crc32() {
        // CRC-32 "123456789" = 0xCBF43926 (standar IEEE)
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        // zip kosong: EOCD 22 byte
        let z = zip_store(&[]);
        assert_eq!(z.len(), 22);
        // crc32_feed per potongan == crc32 sekali-jalan (separator ikut)
        let data = b"potongan satu|potongan dua|tiga";
        let mut c = 0xFFFF_FFFF;
        c = crc32_feed(c, b"potongan satu|");
        c = crc32_feed(c, b"potongan dua|");
        c = crc32_feed(c, b"tiga");
        assert_eq!(c ^ 0xFFFF_FFFF, crc32(data));
    }

    #[test]
    fn test_xlsx_streaming_identik_memori() {
        // v2.2: penulis XLSX streaming wajib byte-exact dengan versi memori
        // (build_xlsx) — jaminan utama bahwa hasil file tidak berubah, hanya
        // cara menulisnya yang hemat memori.
        let header: Vec<String> = ["PLU", "Deskripsi & <khusus> \"ü\"", "F01", "Keterangan"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rows: Vec<Vec<String>> = (0..500)
            .map(|i| {
                vec![
                    format!("{:06}", i),
                    if i % 3 == 0 { String::new() } else { format!("Barang {} X<&\">", i) },
                    format!("{}", i % 7),
                    if i % 2 == 0 { format!("Ket {}", i) } else { String::new() },
                ]
            })
            .collect();
        let mem = build_xlsx(&header, &rows);
        let dir = std::env::temp_dir().join(format!("blixlsx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("History_uji.xlsx");
        write_xlsx_to_file(&path, &header, rows.len(), &mut |i, cells| {
            cells.extend(rows[i].iter().cloned());
        })
        .unwrap();
        let disk = std::fs::read(&path).unwrap();
        assert_eq!(mem, disk, "XLSX streaming wajib byte-exact dengan versi memori");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_kemarin_bulan_pendek() {
        let t = Tgl { y: 2026, m: 12, d: 1 };
        let p = kemarin(&t);
        assert_eq!((p.y, p.m, p.d), (2026, 11, 30));
        let t2 = Tgl { y: 2024, m: 3, d: 1 };
        let p2 = kemarin(&t2);
        assert_eq!((p2.y, p2.m, p2.d), (2024, 2, 29)); // tahun kabisat
        let t3 = Tgl { y: 2026, m: 1, d: 1 };
        let p3 = kemarin(&t3);
        assert_eq!((p3.y, p3.m, p3.d), (2025, 12, 31)); // pergantian tahun
    }
}
