// Generator golden-vector — port Rust (v1.81) dari tests/js/gen-golden.js
// dan tests/js/gen-golden-perubahan.js.
//
// Sebelumnya: mesin JavaScript ASLI (dipotong dari assets/index.html)
// dijalankan di Node untuk membangkitkan tests/fixtures/golden-*.json;
// uji unit Rust lalu membandingkan port Rust terhadap file itu. Sejak
// seluruh mesin berbahasa Rust dan lolos uji golden-vector, generator
// ini menjalankan SKENARIO YANG SAMA melalui mesin Rust native:
//
//   - tanpa argumen : MODE VERIFIKASI — jalankan semua skenario, bandingkan
//                     hasil (kanonik) dengan fixtures terpasang; keluar 1
//                     bila ada beda (dipakai CI menggantikan langkah
//                     regenerasi Node).
//   - --write       : tulis ulang keempat file golden (dipakai saat skenario
//                     baru ditambahkan — masukkan objek inp/teks baru di
//                     sini lalu jalankan ulang).
//
// Fixture yang ada di repo tetap menjadi ACUAN SEJARAH: dibangkitkan dari
// mesin JS asli, hasil mesin Rust terbukti identik dengannya — generator
// ini menjaga agar keduanya tidak pernah bergeser.

use bli::convert::Tgl;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DIR_FIXTURES: &str = "tests/fixtures";
const TODAY_YMD: &str = "20251124"; // tetap — fixture tidak memakai tanggal file

/* ================= util ================= */

/// Base64 standar (tanpa crate) — sama dengan btoa/Buffer.toString("base64").
fn b64enc(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Nilai JS -> teks (untuk field DBF N/C): Number(1000) -> "1000".
fn js_val_text(v: &Value) -> String {
    match v {
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(f)) => {
                if f.fract() == 0.0 && f.abs() < 1e15 {
                    format!("{}", f as i64)
                } else {
                    format!("{}", f)
                }
            }
            _ => String::new(),
        },
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => v.to_string(),
    }
}

/// f64 integral -> angka JSON tanpa desimal (meniru JSON.stringify JS).
fn js_num(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 9e15 {
        Value::from(v as i64)
    } else {
        Value::from(v)
    }
}

/// Pembangun DBF (dBase III) — port 1:1 buildDbf di gen-golden.js.
/// fields: (nama, tipe 'C'/'N', len); records: map nama-field -> nilai.
fn build_dbf(fields: &[(&str, char, u8)], records: &[BTreeMap<&str, Value>]) -> Vec<u8> {
    let n = records.len();
    let rec_size = 1 + fields.iter().map(|f| f.2 as usize).sum::<usize>();
    let h_size = 32 + fields.len() * 32 + 1;
    let mut buf = vec![0u8; h_size + n * rec_size + 1];
    buf[0] = 0x03; // versi dBase III
    buf[1] = 99; // tanggal tetap (1999-11-24) — persis generator JS
    buf[2] = 11;
    buf[3] = 24;
    buf[4..8].copy_from_slice(&(n as u32).to_le_bytes());
    buf[8..10].copy_from_slice(&(h_size as u16).to_le_bytes());
    buf[10..12].copy_from_slice(&(rec_size as u16).to_le_bytes());
    let mut p = 32;
    for (name, _t, len) in fields {
        let nb = name.as_bytes();
        buf[p..p + nb.len().min(11)].copy_from_slice(&nb[..nb.len().min(11)]);
        buf[p + 11] = *_t as u8;
        buf[p + 16] = *len;
        // dec = 0 (default)
        p += 32;
    }
    buf[p] = 0x0D;
    p += 1;
    for rec in records {
        buf[p] = b' '; // aktif
        p += 1;
        for (name, _t, len) in fields {
            let mut v = js_val_text(rec.get(name).unwrap_or(&Value::Null));
            if v.len() > *len as usize {
                v.truncate(*len as usize);
            }
            if *_t == 'N' {
                // rata kanan
                while v.len() < *len as usize {
                    v.insert(0, ' ');
                }
            } else {
                while v.len() < *len as usize {
                    v.push(' ');
                }
            }
            buf[p..p + v.len()].copy_from_slice(v.as_bytes());
            p += *len as usize;
        }
    }
    buf[p] = 0x1A; // EOF
    buf
}

fn canon(v: &Value) -> String {
    bli::jsutil::canon_json(v)
}

/* ================= skenario KKSO ================= */

const K_TGL: &str = "13/11/2025";
const K_MSTX_A: &str = "GUDANG,RTYPE,TOKO,PRDCD,QTY,TANGGAL1\n\
GUDANG,Y,G034,00000001,5,11/13/2025\n\
DC,Y,G034,00000001,3,11/13/2025\n\
DC,N,G034,00000002,1,11/13/2025\n\
DC,Y,G139,00000003,7,11/13/2025\n";
const K_MSTX_B: &str = "GUDANG,RTYPE,TOKO,PRDCD,QTY,TANGGAL1\n\
DC,Y,G034,00000001,2,11/13/2025\n\
DC,Y,G034,00000009,2,11/13/2025\n\
DC,Y,G034,00000002,2,10/01/2025\n";
const K_LPP: &str = "PLU,DESC2,PTAG,QTY_LPP,QTY_PLANO,PUTPICK,SELISIH\n\
00000001,Indomie Goreng,Y,10,4,2,6\n\
00000002,Chitato,R,0,3,1,-3\n\
20038946,Kopi Kapal Aji,E,5,1,1,4\n\
20096065,Teh Celup S,D,2,2,0,0\n\
00000005,Gula Pasir,N,1,0,0,-1\n\
00000006,Beras Ramos,F,0,0,0,-2\n\
00000007,Tepung Rose,LT,7,2,1,1\n\
00000008,Mie Kuning,SR,8,3,1,1\n\
00000009,Susu Putih,E,3,2,1,150\n";
const K_DISP: &str = "LINE,RAK,SHELF,CELL,SUBCELL,PLU,QTY\n\
11,1,1,1,01,00000001,4\n\
11,1,1,1,02,00000002,2\n\
11,2,1,1,01,20038946,1\n\
11,2,1,1,02,20096065,2\n\
11,3,1,1,01,00000005,1\n\
11,3,1,1,02,00000006,0\n\
11,3,1,1,03,00000009,3\n\
00,1,1,1,01,00000007,3\n\
99,1,1,1,01,00000008,1\n";
const K_MDC_CSV: &str = "PRDCD,CAT_COD,ACOST,LCOST,FRAC,LT\n\
00000001,10405,1000,900,1,A\n\
00000002,41001,500,400,2,B\n\
20038946,10405,800,700,1,A\n\
20096065,41001,300,250,2,B\n\
00000005,10405,200,150,1,A\n\
00000006,41001,120,100,1,B\n\
00000007,10405,90,80,1,A\n\
00000008,41001,50,40,1,B\n\
00000009,60102,700,700,2,A\n";
const K_VIRTUAL: &str = "LOKASI\n11.2.1.1.01\nTABLOK\n11.3.1.1.01\n";
const K_STOR: &str = "PRDCD,QTY\n00000001,10\n00000002,5\n";

fn k_mstx(name: &str, text: &str) -> Value {
    json!({ "name": name, "text": text, "lastModified": null })
}

fn k_base(tanggal: &str) -> Value {
    // v1.92: minor/item00 tidak lagi bagian masukan KKSO (laporan LINE00
    // dihapus dari fitur — MINOR.CSV & ITEM00.CSV tidak dibaca mesin).
    json!({
        "tanggal": tanggal,
        "mstx": [k_mstx("MSTXHG11A.CSV", K_MSTX_A), k_mstx("MSTXHG11B.CSV", K_MSTX_B)],
        "lpp": K_LPP,
        "disp": K_DISP,
        "masterdc": { "kind": "csv", "text": K_MDC_CSV },
        "stor": { "kind": "csv", "text": K_STOR },
        "virtual": K_VIRTUAL
    })
}

/// 6 skenario KKSO — masukan wire (identik gen-golden.js).
fn kkso_scenarios() -> Vec<(&'static str, Value)> {
    let mut v = Vec::new();
    // 1. normal-lengkap (masterdc CSV)
    v.push(("normal-lengkap", k_base(K_TGL)));
    // 2. masterdc-DBF — data sama lewat DBF, hasil harus identik
    let mut recs: Vec<BTreeMap<&str, Value>> = Vec::new();
    for (pr, desc, cat, ac, lc, frac, lt) in [
        ("00000001", "Indomie Goreng", "10405", 1000, 900, 1, "A"),
        ("00000002", "Chitato", "41001", 500, 400, 2, "B"),
        ("20038946", "Kopi Kapal Aji", "10405", 800, 700, 1, "A"),
        ("20096065", "Teh Celup S", "41001", 300, 250, 2, "B"),
        ("00000005", "Gula Pasir", "10405", 200, 150, 1, "A"),
        ("00000006", "Beras Ramos", "41001", 120, 100, 1, "B"),
        ("00000007", "Tepung Rose", "10405", 90, 80, 1, "A"),
        ("00000008", "Mie Kuning", "41001", 50, 40, 1, "B"),
        ("00000009", "Susu Putih", "60102", 700, 700, 2, "A"),
    ] {
        let mut m: BTreeMap<&str, Value> = BTreeMap::new();
        m.insert("PRDCD", json!(pr));
        m.insert("DESC2", json!(desc));
        m.insert("CAT_COD", json!(cat));
        m.insert("ACOST", json!(ac));
        m.insert("LCOST", json!(lc));
        m.insert("FRAC", json!(frac));
        m.insert("LT", json!(lt));
        recs.push(m);
    }
    let dbf = build_dbf(
        &[
            ("PRDCD", 'C', 8),
            ("DESC2", 'C', 32),
            ("CAT_COD", 'C', 8),
            ("ACOST", 'N', 10),
            ("LCOST", 'N', 10),
            ("FRAC", 'N', 5),
            ("LT", 'C', 2),
        ],
        &recs,
    );
    let mut inp = k_base(K_TGL);
    inp["masterdc"] = json!({ "kind": "dbf", "b64": b64enc(&dbf) });
    v.push(("masterdc-dbf", inp));
    // 3. tanpa virtual/stor (opsional)
    let mut inp = k_base(K_TGL);
    inp["virtual"] = Value::Null;
    inp["stor"] = Value::Null;
    v.push(("tanpa-opsional", inp));
    // 4. error: bulan MSTXHG tidak cocok
    let mut inp = k_base(K_TGL);
    inp["mstx"] = json!([k_mstx("MSTXHG12AA.CSV", K_MSTX_A)]);
    v.push(("error-bulan-mstx", inp));
    // 5. error: kolom PLU tidak ada di LPP
    let mut inp = k_base(K_TGL);
    inp["lpp"] = json!("DESC2,PTAG\nIndomie,Y\n");
    v.push(("error-kolom-lpp", inp));
    // 6. error: tanggal tidak valid
    v.push(("error-tanggal", k_base("13/13/2025")));
    v
}

/// Jalankan skenario wire lewat mesin Rust -> entri golden.
fn run_kkso(name: &str, inp: &Value) -> Value {
    let today = TODAY_YMD;
    match bli::kkso::input_from_value(inp, today) {
        Err(m) => {
            let log: Vec<String> = Vec::new();
            json!({ "name": name, "log": log, "inp": inp, "error": m })
        }
        Ok(parsed) => match bli::kkso::kkso_run(&parsed) {
            Ok(out) => json!({
                "name": name, "log": out.log, "inp": inp, "result": out.to_value()
            }),
            Err(e) => json!({
                "name": name, "log": e.log, "inp": inp, "error": e.message
            }),
        },
    }
}

/* ================= skenario DPD DOUBLE ================= */

const DD_CSV: &str = "LINE,RAK,SHELF,CELL,SUBCELL,PLU,NAMA,ID_DPD\n\
01,1,1,1,1,100,X,1\n\
01,2,1,1,1,101,Y,3\n\
01,3,1,1,1,102,Z,2\n\
01,4,1,1,1,103,W,\n\
01,10,1,1,1,104,V,4\n\
02,1,1,1,1,105,A,7\n\
02,2,1,1,1,106,B,7\n\
02,3,1,1,1,107,C,9\n\
03,1,1,1,1,110,D,7\n\
03,2,1,1,1,111,E,5\n\
03,3,1,1,1,112,F,6\n\
03,4,1,1,1,113,G,8\n\
04,1,1,1,1,120,H,9\n\
04,2,1,1,1,121,I,8\n\
04,3,1,1,1,122,J,9\n\
05,1,1,1,1,130,K,\n\
05,2,1,1,1,131,L,\n\
06,R2,1,1,1,132,M,3\n\
06,R10,1,1,1,133,N,4\n\
06,1.5,1,1,1,134,O,1\n\
06,2.5,1,1,1,135,P,2\n\
07,1,1,1,1,136,Q,5\n\
07,1,1,1,1,137,R,3\n\
00,1,1,1,1,138,S,9\n\
90,1,1,1,1,139,T,\n\
09,2,1,1,1,140,Q,2\n\
09,1,1,1,1,141,R,2\n\
09,1,1,1,1,142,S,3\n\
09,3,1,1,1,143,T,1\n";

fn dpd_scenarios() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("normal-lengkap", DD_CSV, "ListingPlanogram_131125.csv"),
        ("error-kolom", "LINE,RAK,PLU\n01,1,100\n", "tanpa_id.csv"),
        ("error-kosong", "", "kosong.csv"),
    ]
}

fn run_dpd(name: &str, text: &str, file_name: &str) -> Value {
    match bli::dpddup::dd_process(text, file_name) {
        Ok(out) => json!({
            "name": name, "text": text, "fileName": file_name, "result": out.to_value()
        }),
        Err(e) => json!({
            "name": name, "text": text, "fileName": file_name, "error": e
        }),
    }
}

/* ================= skenario EXPDATE ================= */

const E_TGL: &str = "20/11/2025";
const E_LPP: &str = "DIVISI,DEPT,KATEGORI,PRDCD,DESC2,PTAG,QTY_LPP,PUTPICK,SELISIH\n\
D1,01,K1,00000001,Indomie Goreng,Y,10,4,6\n\
D1,01,K1,00000002,Chitato Sapi,Y,8,3,5\n\
D1,01,K1,20038946,Kopi Kapal Aji,E,5,1,4\n\
D1,01,K1,00000005,Gula Pasir,N,1,0,-1\n\
D1,01,K1,00000009,Susu Putih,E,3,2,1\n\
D1,01,K1,00000010,Minyak Goreng,D,2,2,0\n";
const E_UMUR: &str = "PRDCD,DESC,UMR,KET,TURNPJG\n\
00000001,Indomie,3 BULAN,catatan,2 BULAN\n\
00000002,Chitato,10 HARI,catatan,5 HARI\n\
20038946,Kopi,6 BULAN,catatan,3 BULAN\n\
00000005,Gula,,catatan,2 HARI\n";
const E_STO: &str = "LINE,RAK,SHELF,CELL,SUBCELL,PRDCD,NAMA,C1,C2,QTY,C3,C4,C5,C6,EXP_DATE\n\
11,1,1,1,1,00000001,Indomie Goreng 250g,x,y,4,a,b,c,d,20/12/2026\n\
11,1,1,1,2,00000002,Chitato Sapi 70g,x,y,2,a,b,c,d,05/11/2025\n\
12,1,1,1,1,20038946,Kopi Kapal Aji 65g,x,y,6,a,b,c,d,15/01/2026\n\
13,1,1,1,1,00000009,Susu Putih 1L,x,y,3,a,b,c,d,30/01/2027\n";
const E_DISP: &str = "LINE,RAK,SHELF,CELL,SUBCELL,PRDCD,NAMA,C1,C2,QTY,C3,C4,EXP_DATE\n\
11,1,1,1,1,00000001,Indomie Goreng 250g,x,y,4,a,b,20/12/2027\n\
11,1,1,1,2,00000002,Chitato Sapi 70g,x,y,5,a,b,10/04/2026\n\
11,2,1,1,1,20038946,Kopi Kapal Aji 65g,x,y,2,a,b,01/02/2027\n\
A1,1,1,1,1,00000005,Gula Pasir 1kg,x,y,1,a,b,01/06/2026\n\
B1,1,1,1,1,00000009,Susu Putih 1L,x,y,2,a,b,01/08/2026\n";
const E_RM: &str = "PRDCD\n00000001\n00000002\n";
const E_FOK: &str = "PRDCD\n20038946\n";

fn e_mdc() -> Vec<(&'static str, &'static str, i64, &'static str)> {
    vec![
        ("00000001", "SB-01", 1, "10405"),
        ("00000002", "SB-02", 2, "10401"),
        ("20038946", "SB-03", 1, "41001"),
        ("00000005", "SB-04", 1, "60102"),
        ("00000009", "SB-05", 2, "41001"),
        ("00000010", "SB-06", 0, "41001"),
    ]
}

fn e_mdc_value() -> Value {
    Value::Array(
        e_mdc()
            .into_iter()
            .map(|(pr, kdsb, frac, cat)| {
                json!({ "PRDCD": pr, "KDSB": kdsb, "FRAC": frac, "CAT_COD": cat })
            })
            .collect(),
    )
}

fn e_pspq() -> Value {
    json!([["01","01"],["11","02"],["12","02"],["13","03"],["34","18"],["00","NR"],["99","NR"]])
}

fn e_base(tanggal: &str) -> Value {
    json!({
        "tanggal": tanggal,
        "lpp": E_LPP,
        "umur": E_UMUR,
        "storage": E_STO,
        "disp": E_DISP,
        "masterdc": e_mdc_value(),
        "pspq": e_pspq(),
        "rm": E_RM,
        "fokus": E_FOK
    })
}

fn exp_scenarios() -> Vec<(&'static str, Value)> {
    let mut v = Vec::new();
    // 1. normal-lengkap (pspq kustom)
    v.push(("normal-lengkap", e_base(E_TGL)));
    // 2. pspq bawaan + tanpa rm/fokus
    let mut inp = e_base(E_TGL);
    inp["pspq"] = Value::Null;
    inp["rm"] = Value::Null;
    inp["fokus"] = Value::Null;
    v.push(("bawaan-tanpa-rm-fokus", inp));
    // 3. masterdc dari DBF (mirip mdcRecords UI: DBF -> {PRDCD,KDSB,FRAC,CAT_COD})
    let mut recs: Vec<BTreeMap<&str, Value>> = Vec::new();
    for (pr, kdsb, frac, cat) in e_mdc() {
        let mut m: BTreeMap<&str, Value> = BTreeMap::new();
        m.insert("PRDCD", json!(pr));
        m.insert("KDSB", json!(kdsb));
        m.insert("FRAC", json!(frac));
        m.insert("CAT_COD", json!(cat));
        recs.push(m);
    }
    let dbf = build_dbf(
        &[
            ("PRDCD", 'C', 8),
            ("KDSB", 'C', 2),
            ("FRAC", 'N', 5),
            ("CAT_COD", 'C', 6),
        ],
        &recs,
    );
    let tabel = bli::jsutil::parse_dbf(&dbf);
    let mdc: Vec<Value> = tabel
        .records
        .iter()
        .map(|r| {
            let s = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let frac = match r.get("FRAC") {
                Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
                Some(Value::String(s)) => bli::jsutil::to_num(s),
                _ => 0.0,
            };
            json!({ "PRDCD": s("PRDCD"), "KDSB": s("KDSB"), "FRAC": js_num(frac), "CAT_COD": s("CAT_COD") })
        })
        .collect();
    let mut inp = e_base(E_TGL);
    inp["masterdc"] = Value::Array(mdc);
    v.push(("masterdc-dbf", inp));
    // 4. error: tanggal tidak valid (31/02/2025 tidak ada di kalender)
    let mut inp = e_base(E_TGL);
    inp["tanggal"] = json!("31/02/2025");
    v.push(("error-tanggal", inp));
    // 5. error: format tanggal salah
    let mut inp = e_base(E_TGL);
    inp["tanggal"] = json!("2025/11/20");
    v.push(("error-format-tanggal", inp));
    v
}

fn run_expdate(name: &str, inp: &Value) -> Value {
    match bli::expdate::input_from_value(inp) {
        Err(m) => json!({ "name": name, "log": [], "inp": inp, "error": m }),
        Ok(parsed) => match bli::expdate::exp_run(&parsed) {
            Ok(out) => json!({
                "name": name, "log": out.log, "inp": inp, "result": out.to_value()
            }),
            Err(e) => json!({
                "name": name, "log": e.log, "inp": inp, "error": e.message
            }),
        },
    }
}

/* ================= skenario PERUBAHAN ================= */

const P_COLS: &str = "plu,diskripsi,lokasi,type,kdsb,ptag,frac,minor_toko,qty_lpp";
/// [plu, diskripsi, lokasi, type, kdsb, ptag, frac, minor_toko, qty_lpp]
const P_ROWS: [[&str; 9]; 10] = [
    ["0001", "Indomie Goreng", "A-01", "NONRAK", "SB-01", "Y", "1", "3", "10"],
    ["0002", "Chitato Sapi", "A-02", "NONRAK", "SB-02", "Y", "2", "5", "0"],
    ["0003", "Aqua 600ml", "B-01", "NONRAK", "", "R", "1", "2", "5"],
    ["0004", "Teh Kotak 250ml", "A-03", "TDKPICK", "SB-04", "N", "4", "1", "7"],
    ["0005", "Sampo Mild", "", "", "SB-05", "F", "", "3", "3"],
    ["10", "Kopi Kapal Api", "C-01", "NONRAK", "SB-10", "Y", "2", "7", "8"],
    ["11", "Sabun Lifebuoy", "C-02", "tdkpick", "", "Y", "1", "2", "2"],
    ["0012", "Baris Tanpa Minor", "", "", "SB-12", "Y", "3", "", "4"],
    ["0013", "Bulky Simpan", "D-01", "BULKY_KARTON", "SB-13", "Y", "2", "2", "6"],
    ["0014", "Bulky Naik", "D-02", "BULKY_KARTON", "SB-14", "Y", "1", "3", "9"],
];
const P_MINOR_CSV: &str = "plu,deskripsi\r\n0001,Indomie Goreng Minor\r\n0002,\r\n0099,PLU Asing\r\n";
const P_LINE00_CSV: &str = "plu,keterangan\r\n0001,Naik Harga\r\n0012,Restock\r\n";
const P_PREV_CSV: &str = "plu,diskripsi,lokasi,type,kdsb,ptag,frac,minor_toko,qty_lpp\r\n\
0001,Indomie Goreng,A-01,NONRAK,SB-01,Y,9,9,10\r\n\
0002,Chitato Sapi,A-02,NONRAK,SB-02,Y,2,5,0\r\n\
0014,Bulky Naik,D-02,BULKY_KARTON,SB-14,Y,1,1,9\r\n";

fn csv_row(r: &[&str]) -> String {
    r.iter()
        .map(|v| {
            if v.contains('"') || v.contains(',') || v.contains('\r') || v.contains('\n') {
                format!("\"{}\"", v.replace('"', "\"\""))
            } else {
                (*v).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn day_rows(dd: u32) -> Vec<[&'static str; 9]> {
    P_ROWS
        .iter()
        .map(|r| {
            let mut r2 = *r;
            if dd == 6 {
                match r2[0] {
                    "0001" => {
                        r2[6] = "2";
                        r2[7] = "4";
                    }
                    "0002" => {
                        r2[4] = "SB-02A";
                        r2[7] = "1";
                    }
                    "0003" => r2[7] = "1",
                    "0004" => r2[6] = "9",
                    "10" => r2[6] = "3",
                    "0012" => r2[6] = "5",
                    "0013" => r2[7] = "3",
                    "0014" => {
                        r2[6] = "2";
                        r2[7] = "1";
                    }
                    _ => {}
                }
            }
            r2
        })
        .collect()
}

fn prd_csv(dd: u32) -> String {
    let rows: Vec<String> = day_rows(dd).iter().map(|r| csv_row(r)).collect();
    format!("{}\r\n{}\r\n", P_COLS, rows.join("\r\n"))
}

struct KasusPerubahan {
    name: &'static str,
    mod_key: &'static str,
    tanggal: (i32, u32, u32),
    folder_mode: &'static str,
    custom_root: &'static str,
    minor_text: Option<&'static str>,
    minor_name: Option<&'static str>,
    sumber: Option<BTreeMap<&'static str, Value>>,
}

fn p_cases() -> Vec<KasusPerubahan> {
    vec![
        KasusPerubahan {
            name: "frac-otomatis",
            mod_key: "frac",
            tanggal: (2026, 12, 6),
            folder_mode: "auto",
            custom_root: "",
            minor_text: Some(P_MINOR_CSV),
            minor_name: Some("Minor.csv"),
            sumber: None,
        },
        KasusPerubahan {
            name: "frac-tanpa-minor-csv",
            mod_key: "frac",
            tanggal: (2026, 12, 6),
            folder_mode: "auto",
            custom_root: "",
            minor_text: None,
            minor_name: None,
            sumber: None,
        },
        KasusPerubahan {
            name: "frac-sumber",
            mod_key: "frac",
            tanggal: (2026, 12, 6),
            folder_mode: "auto",
            custom_root: "",
            minor_text: None,
            minor_name: None,
            sumber: Some(
                [
                    ("loaded", json!(true)),
                    ("desc", json!({"3": "Aqua Dari Sumber", "77": "Dari Sumber 77"})),
                    ("qty", json!({"5": "12", "2": "3.5"})),
                ]
                .into_iter()
                .collect(),
            ),
        },
        KasusPerubahan {
            name: "frac-awal-bulan",
            mod_key: "frac",
            tanggal: (2026, 12, 1),
            folder_mode: "auto",
            custom_root: "",
            minor_text: Some(P_MINOR_CSV),
            minor_name: Some("Minor.csv"),
            sumber: None,
        },
        KasusPerubahan {
            name: "kdsb-otomatis",
            mod_key: "kdsb",
            tanggal: (2026, 12, 6),
            folder_mode: "auto",
            custom_root: "",
            minor_text: None,
            minor_name: None,
            sumber: None,
        },
        KasusPerubahan {
            name: "minor-otomatis",
            mod_key: "minor",
            tanggal: (2026, 12, 6),
            folder_mode: "auto",
            custom_root: "",
            minor_text: None,
            minor_name: None,
            sumber: None,
        },
        KasusPerubahan {
            name: "minor-custom",
            mod_key: "minor",
            tanggal: (2026, 12, 6),
            folder_mode: "custom",
            custom_root: "APPDIR",
            minor_text: None,
            minor_name: None,
            sumber: None,
        },
    ]
}

fn file_keys(mod_key: &str) -> [&'static str; 3] {
    match mod_key {
        "kdsb" => ["kdsb.csv", "Perubahan Kdsb.csv", "History_kdsb.xlsx"],
        "minor" => ["minor.csv", "Perubahan Minor.csv", "History_minor.xlsx"],
        _ => ["frac.csv", "Perubahan Frac.csv", "History_Frac.xlsx"],
    }
}

#[allow(dead_code)]
fn _file_keys_dipakai_dokumentasi() {
    // nama file keluaran per modKey — dipakai dok/verify; engine memancarkan
    // isi file lewat tabel/hasil/xlsx sehingga pemetaan tak diperlukan lagi.
    let _ = file_keys("frac");
}

/// Peta fixture: kunci "output/..." & "data/..." -> folder utama;
/// kunci lain (prdDD.csv akar) -> folder aplikasi (src, mode custom).
fn build_fixture_map() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for d in 1..=6 {
        m.insert(format!("output/2612/prd0{}.csv", d), prd_csv(d));
    }
    m.insert("output/line00.csv".to_string(), P_LINE00_CSV.to_string());
    m.insert("output/2611/prd30.csv".to_string(), P_PREV_CSV.to_string());
    for d in 1..=6 {
        m.insert(format!("prd0{}.csv", d), prd_csv(d));
    }
    m
}

fn run_perubahan_case(c: &KasusPerubahan, fx_root: &Path) -> Result<Value, String> {
    // tulis fixture: main (output/ + data/) dan src (prd akar)
    let main_dir = fx_root.join("main");
    let src_dir = fx_root.join("src");
    for (k, s) in build_fixture_map() {
        let base = if k.starts_with("output/") || k.starts_with("data/") {
            &main_dir
        } else {
            &src_dir
        };
        let full = base.join(&k);
        std::fs::create_dir_all(full.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(full, s).map_err(|e| e.to_string())?;
    }

    let mut sd: BTreeMap<String, String> = BTreeMap::new();
    let mut sq: BTreeMap<String, String> = BTreeMap::new();
    let mut sumber_loaded = false;
    if let Some(sm) = &c.sumber {
        sumber_loaded = sm.get("loaded").and_then(|v| v.as_bool()).unwrap_or(false);
        if let Some(d0) = sm.get("desc").and_then(|v| v.as_object()) {
            for (k, v) in d0 {
                sd.insert(k.clone(), v.as_str().unwrap_or("").to_string());
            }
        }
        if let Some(q0) = sm.get("qty").and_then(|v| v.as_object()) {
            for (k, v) in q0 {
                sq.insert(k.clone(), v.as_str().unwrap_or("").to_string());
            }
        }
    }

    let inp = bli::perubahan::PerubahanInput {
        mod_key: c.mod_key.to_string(),
        tanggal: Tgl { y: c.tanggal.0, m: c.tanggal.1, d: c.tanggal.2 },
        main: &main_dir,
        src: &src_dir,
        main_display: "[FOLDER DATA BELUM DIPILIH]".to_string(),
        folder_mode: c.folder_mode.to_string(),
        custom_root: c.custom_root.to_string(),
        minor_text: c.minor_text.map(|s| s.to_string()),
        minor_name: c.minor_name.map(|s| s.to_string()),
        sumber_desc: sd,
        sumber_qty: sq,
        sumber_loaded,
    };
    let out = bli::perubahan::run(&inp).map_err(|e| e.message)?;

    // v2.2: History XLSX ditulis mesin secara STREAMING ke main\output\;
    // baca balik dari sana untuk golden (bukan lagi field memori).
    let history_name = match c.mod_key {
        "kdsb" => "History_kdsb.xlsx",
        "minor" => "History_minor.xlsx",
        _ => "History_Frac.xlsx",
    };
    let xlsx_bytes = std::fs::read(main_dir.join("output").join(history_name))
        .map_err(|e| format!("history xlsx tidak terbaca: {}", e))?;

    // v2.4: tabel & hasil CSV juga ditulis mesin LANGSUNG ke file
    // (data\*.csv & laporan\Perubahan *.csv ber-BOM); baca balik dari sana
    // dan buang BOM agar golden tetap membandingkan isi (tanpa BOM) seperti
    // generator JS dulu (engine tableCsv/hasilCsv tanpa BOM).
    let table_name = match c.mod_key {
        "kdsb" => "kdsb.csv",
        "minor" => "minor.csv",
        _ => "frac.csv",
    };
    let hasil_name = match c.mod_key {
        "kdsb" => "Perubahan Kdsb.csv",
        "minor" => "Perubahan Minor.csv",
        _ => "Perubahan Frac.csv",
    };
    let strip_bom = |b: &mut Vec<u8>| {
        if b.starts_with("\u{FEFF}".as_bytes()) {
            b.drain(0..3);
        }
    };
    let mut tabel_b = std::fs::read(main_dir.join("data").join(table_name))
        .map_err(|e| format!("tabel csv tidak terbaca: {}", e))?;
    strip_bom(&mut tabel_b);
    let mut hasil_b = std::fs::read(main_dir.join("laporan").join(hasil_name))
        .map_err(|e| format!("hasil csv tidak terbaca: {}", e))?;
    strip_bom(&mut hasil_b);

    let written = vec![
        out.table_path.clone(),
        out.hasil_path.clone(),
        out.history_path.clone(),
    ];
    let mut rv = bli::perubahan::result_to_value(&out, &written);
    if let Value::Object(m) = &mut rv {
        m.remove("total_time");
    }
    Ok(json!({
        "name": c.name,
        "modKey": c.mod_key,
        "tanggal": [c.tanggal.0, c.tanggal.1, c.tanggal.2],
        "folderMode": c.folder_mode,
        "customRoot": if c.custom_root.is_empty() { Value::Null } else { json!(c.custom_root) },
        "minorText": c.minor_text,
        "minorName": c.minor_name,
        "sumber": if let Some(sm) = &c.sumber {
            let mut o = serde_json::Map::new();
            o.insert("loaded".into(), sm.get("loaded").cloned().unwrap_or(Value::Bool(false)));
            o.insert("desc".into(), sm.get("desc").cloned().unwrap_or(json!({})));
            o.insert("qty".into(), sm.get("qty").cloned().unwrap_or(json!({})));
            Value::Object(o)
        } else { Value::Null },
        "fixture": build_fixture_map(),
        "log": out.log,
        "result": rv,
        "files": {
            "tabel": b64enc(&tabel_b),
            "hasil": b64enc(&hasil_b),
            "xlsx": b64enc(&xlsx_bytes)
        }
    }))
}

/* ================= verifikasi & tulis ================= */

/// JSON.stringify(v, null, 1) gaya JS — indentasi 1 spasi.
fn tulis_pretty<T: serde::ser::Serialize>(v: &T) -> String {
    use serde_json::ser::{PrettyFormatter, Serializer};
    let mut buf = Vec::new();
    {
        let mut ser = Serializer::with_formatter(&mut buf, PrettyFormatter::with_indent(b" "));
        let _ = v.serialize(&mut ser);
    }
    buf.push(b'\n');
    String::from_utf8(buf).unwrap_or_default()
}

fn fixture_path(nama: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(DIR_FIXTURES).join(nama)
}

fn baca_fixture(nama: &str) -> Vec<Value> {
    let p = fixture_path(nama);
    let raw = std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("gagal membaca {}: {}", p.display(), e));
    serde_json::from_str(&raw).expect("fixture bukan JSON valid")
}

/// cocokkan entri golden: input skenario + log + result/error + files.
fn cocok(hasil: &Value, emas: &Value) -> Result<(), String> {
    // 1. input skenario (semua field kecuali keluaran) — menjaga konstanta
    //    skenario tetap identik dengan yang dipakai generator JS dulu
    let buang = |v: &Value| {
        let mut c = v.clone();
        if let Value::Object(m) = &mut c {
            m.remove("result");
            m.remove("log");
            m.remove("files");
        }
        c
    };
    if canon(&buang(hasil)) != canon(&buang(emas)) {
        let a = canon(&buang(hasil));
        let b = canon(&buang(emas));
        let mut i = 0;
        while i < a.len().min(b.len()) && a.as_bytes()[i] == b.as_bytes()[i] {
            i += 1;
        }
        return Err(format!(
            "input skenario beda dari golden (periksa konstanta skenario); beda pertama di {}: rust=...{}... vs golden=...{}...",
            i,
            &a[i.saturating_sub(40)..(i + 60).min(a.len())],
            &b[i.saturating_sub(40)..(i + 60).min(b.len())]
        ));
    }
    // 2. log
    let log_a = hasil["log"].clone();
    let log_b = emas["log"].clone();
    if canon(&log_a) != canon(&log_b) {
        return Err(format!("log beda: rust={} vs golden={}", log_a, log_b));
    }
    // 3. result / error
    if let Some(e) = hasil.get("error") {
        if emas.get("error").is_none() {
            return Err(format!("rust error '{}' tapi golden sukses", e.as_str().unwrap_or("")));
        }
        if canon(e) != canon(&emas["error"]) {
            return Err(format!(
                "pesan error beda: rust={} vs golden={}",
                e, emas["error"]
            ));
        }
        return Ok(());
    }
    if emas.get("error").is_some() {
        return Err(format!(
            "golden error '{}' tapi rust sukses",
            emas["error"]
        ));
    }
    if canon(&hasil["result"]) != canon(&emas["result"]) {
        return Err(format!(
            "result beda:\n  rust   = {}\n  golden = {}",
            canon(&hasil["result"]),
            canon(&emas["result"])
        ));
    }
    // 4. file keluaran (perubahan) — tabel/hasil/xlsx base64
    if let Some(f) = hasil.get("files") {
        if canon(f) != canon(&emas["files"]) {
            return Err("file tabel/hasil/xlsx beda (base64)".into());
        }
    }
    Ok(())
}

fn main() {
    let write = std::env::args().any(|a| a == "--write");

    // ---- bangkitkan semua skenario via mesin Rust ----
    let kkso: Vec<Value> = kkso_scenarios()
        .iter()
        .map(|(n, inp)| run_kkso(n, inp))
        .collect();
    let dpd: Vec<Value> = dpd_scenarios()
        .iter()
        .map(|(n, t, f)| run_dpd(n, t, f))
        .collect();
    let exp: Vec<Value> = exp_scenarios()
        .iter()
        .map(|(n, inp)| run_expdate(n, inp))
        .collect();
    let mut perubahan: Vec<Value> = Vec::new();
    for c in p_cases() {
        let tmp = std::env::temp_dir().join(format!("gen-golden-perubahan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("gagal membuat folder sementara");
        let r = run_perubahan_case(&c, &tmp);
        match r {
            Ok(v) => {
                println!("  PERUBAHAN {} OK final={} plu={}",
                    v["name"].as_str().unwrap_or("?"),
                    v["result"]["final_count"], v["result"]["plu_count"]);
                perubahan.push(v);
            }
            Err(e) => {
                println!("  PERUBAHAN {} ERROR: {}", c.name, e.split('\n').next().unwrap_or(""));
                perubahan.push(json!({
                    "name": c.name, "modKey": c.mod_key,
                    "tanggal": [c.tanggal.0, c.tanggal.1, c.tanggal.2], "error": e
                }));
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    println!("golden-kkso.json    : {} skenario", kkso.len());
    println!("golden-dpddup.json  : {} skenario", dpd.len());
    println!("golden-expdate.json : {} skenario", exp.len());
    println!("golden-perubahan.json: {} skenario", perubahan.len());

    if write {
        for (nama, v) in [
            ("golden-kkso.json", &kkso),
            ("golden-dpddup.json", &dpd),
            ("golden-expdate.json", &exp),
            ("golden-perubahan.json", &perubahan),
        ] {
            let p = fixture_path(nama);
            std::fs::write(&p, tulis_pretty(v)).expect("gagal menulis golden");
            println!("DITULIS: {}", p.display());
        }
        println!("gen-golden: selesai - keempat golden ditulis ulang dari mesin Rust.");
        return;
    }

    // ---- mode verifikasi (default) ----
    let mut gagal = 0;
    for (nama, hasil, key) in [
        ("golden-kkso.json", &kkso, "KKSO"),
        ("golden-dpddup.json", &dpd, "DPD "),
        ("golden-expdate.json", &exp, "EXP "),
        ("golden-perubahan.json", &perubahan, "PERUBAHAN"),
    ] {
        let emas = baca_fixture(nama);
        if emas.len() != hasil.len() {
            println!("[!] {}: jumlah skenario beda (rust={} vs golden={})", nama, hasil.len(), emas.len());
            gagal += 1;
        }
        for h in hasil.iter() {
            let nm = h["name"].as_str().unwrap_or("?");
            let found = emas.iter().find(|e| e["name"].as_str() == Some(nm));
            match found {
                None => {
                    println!("  {} {} TIDAK ADA di golden", key, nm);
                    gagal += 1;
                }
                Some(e) => match cocok(h, e) {
                    Ok(()) => println!("  {} {} OK", key, nm),
                    Err(m) => {
                        println!("  {} {} BEDA - {}", key, nm, m);
                        gagal += 1;
                    }
                },
            }
        }
    }
    if gagal == 0 {
        println!("gen-golden: SEMUA golden konsisten dengan mesin Rust.");
    } else {
        println!("gen-golden: {} ketidakcocokan - jalankan `cargo run --bin gen-golden -- --write` bila perubahan memang disengaja.", gagal);
        std::process::exit(1);
    }
}
