// Uji alur ITEM TIDAK BERGERAK (v1.90) — port Rust dari 4 skrip uji Python
// referensi pengguna (zip scripts.zip):
//   1. test_item_tidak_bergerak.py    — layout 12 kolom + sumber field
//   2. test_item_tidak_bergerak_v2.py — koreksi user: lt dari masterdc
//                                       (fallback trnh1), depo Y/N ketplu,
//                                       filter ptag R/r case-insensitive,
//                                       acost kosong -> gross 0
//   3. test_nan_stock.py              — cell stock KOSONG -> 0 (NaN-safe),
//                                       URUTAN_STUCK kronologis (stock31
//                                       memutus run lebih dulu)
//   4. test_tgl_dinamis.py            — TGLUPD -> H-1/H-3 dinamis
//   5. v2.5 (koreksi pemilik "depo beda dengan program Python") —
//       pencocokan depo ketplu lewat normalisasi PLU: nol di depan
//       dibuang & huruf besar/kecil diabaikan (ketplu penyimpanan permanen
//       aplikasi sudah ternormalisasi, PRDCD TRNH mentah; sebelumnya PLU
//       ber-nol depan tidak pernah cocok).
//   6. v2.6 (koreksi pemilik "hanya tertulis y dan n di kolom depo
//       sedangkan program aslinya ada [nilainya]") — ketplu dibaca
//       sebagai PETA plu->ket (struktur plu,ket); kolom depo berisi NILAI
//       KET; ket kosong -> "Y"; PLU tidak ada di ketplu -> "N"; upload
//       ketplu kini bisa langsung dari fitur ITB (frontend).
//
// Semua skenario mengirim file lewat POST /api/itb/process (pola kkso/
// expdate: {kind:"csv",text}) lalu memeriksa log, mainCsv (12 kolom),
// historyCsv (41 kolom), nStuck, dan infoTgl.

mod common;

use common::{PassFail, Server};
use serde_json::{json, Value};

// ================= pembangun fixture CSV =================

/// Header trnh persis make_sample_trnh.py / test v2:
/// RECID, DIV, LT, RAK, BAR, PRDCD, (STOCKnn,TAGnn,STOTnn,MAXnn,MINnn)*31, TGLUPD
fn trnh_header() -> Vec<String> {
    let mut h: Vec<String> = ["RECID", "DIV", "LT", "RAK", "BAR", "PRDCD"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for i in 1..=31u32 {
        let n = format!("{:02}", i);
        h.push(format!("STOCK{}", n));
        h.push(format!("TAG{}", n));
        h.push(format!("STOT{}", n));
        h.push(format!("MAX{}", n));
        h.push(format!("MIN{}", n));
    }
    h.push("TGLUPD".to_string());
    h
}

/// Tulis satu file trnh. `stocks31` = nilai per hari (indeks 0 = stock01);
/// None -> cell KOSONG (skenario NaN). `isi` = rentang 1-based yang diisi
/// (trnh1: 1..=6, trnh2: 7..=31); di luar rentang selalu kosong.
fn tulis_trnh(prdcd_lt: &[(String, String)], stocks: &dyn Fn(&str) -> [Option<i64>; 31], isi: (u32, u32), tglupd: &str) -> String {
    let header = trnh_header();
    let mut out = String::new();
    out.push_str(&header.join(","));
    out.push_str("\r\n");
    for (idx, (prdcd, lt)) in prdcd_lt.iter().enumerate() {
        let s = stocks(prdcd);
        let mut row: Vec<String> = Vec::with_capacity(header.len());
        row.push((idx + 1).to_string());
        row.push("01".to_string());
        row.push(lt.clone());
        row.push("1".to_string());
        row.push("1".to_string());
        row.push(prdcd.clone());
        for i in 1..=31u32 {
            let v = if i >= isi.0 && i <= isi.1 { s[(i - 1) as usize] } else { None };
            row.push(v.map(|x| x.to_string()).unwrap_or_default());
            row.push(String::new()); // TAG
            row.push(String::new()); // STOT
            row.push(String::new()); // MAX
            row.push(String::new()); // MIN
        }
        row.push(tglupd.to_string());
        out.push_str(&row.join(","));
        out.push_str("\r\n");
    }
    out
}

/// Header masterdc persis test v2.
const MDC_HEADER: &[&str] = &[
    "PRDCD", "DESC2", "LT", "RAK", "BAR", "CELL", "KDSB", "MINOR", "BRG_AKTIF", "ACOST", "LCOST",
    "PTAG", "FRAC", "JTD", "PKM", "SLS1", "SLS2", "SLS3", "AVG", "STOCK_DCI", "STOCK_DCS",
    "TOT_STOCK", "KETER1", "KETER", "REORDER", "PALET", "PO", "BPB", "SL",
];

struct McVals {
    prdcd: &'static str,
    desc2: &'static str,
    lt: &'static str,
    acost: &'static str,
    ptag: &'static str,
    frac: &'static str,
    jtd: &'static str,
}

fn tulis_mdc(rows: &[McVals]) -> String {
    let mut out = String::new();
    out.push_str(&MDC_HEADER.join(","));
    out.push_str("\r\n");
    for r in rows {
        let v = [
            r.prdcd, r.desc2, r.lt, "1", "2", "3", "S01", "4", "Y", r.acost, "800", r.ptag, r.frac,
            r.jtd, "5", "10", "8", "6", "8", "20", "10", "30", "OK", "ACTIVE", "2", "4", "5", "3",
            "2",
        ];
        out.push_str(&v.join(","));
        out.push_str("\r\n");
    }
    out
}

fn tulis_ketplu(plu: &[&str]) -> String {
    let mut out = String::from("PLU,KETERANGAN\r\n");
    for p in plu {
        out.push_str(&format!("{},DEPO-{}\r\n", p, p));
    }
    out
}

/// Tulis ketplu dgn nilai KET bebas (struktur plu,ket — v2.6).
fn tulis_ketplu_val(pairs: &[(&str, &str)]) -> String {
    let mut out = String::from("PLU,KET\r\n");
    for (p, k) in pairs {
        out.push_str(&format!("{},{}\r\n", p, k));
    }
    out
}

/// Kirim ke /api/itb/process.
fn proses(srv: &Server, trnh1: &str, trnh2: &str, mdc: &str, ketplu: &str) -> (u16, Value) {
    let body = json!({
        "trnh1": { "kind": "csv", "text": trnh1 },
        "trnh2": { "kind": "csv", "text": trnh2 },
        "masterdc": { "kind": "csv", "text": mdc },
        "ketplu": ketplu,
    });
    let r = srv.jpost("itb/process", &body.to_string());
    (r.status, r.json())
}

/// Parse CSV sederhana (fixture tanpa koma di nilai).
fn baris_csv(csv: &str) -> Vec<Vec<String>> {
    csv.trim()
        .split("\r\n")
        .map(|l| l.split(',').map(|c| c.to_string()).collect())
        .collect()
}

fn kolom(row: &[String], nama: &str, header: &[String]) -> String {
    header
        .iter()
        .position(|h| h == nama)
        .map(|i| row[i].clone())
        .unwrap_or_default()
}

fn baris_prdcd(csv: &str, prdcd: &str) -> Option<Vec<String>> {
    let b = baris_csv(csv);
    let h = &b[0];
    baris_csv(csv)
        .into_iter()
        .skip(1)
        .find(|r| kolom(r, "prdcd", h) == prdcd)
}

fn prdcd_utama(csv: &str) -> Vec<String> {
    let h: Vec<String> = baris_csv(csv).first().cloned().unwrap_or_default();
    baris_csv(csv)
        .into_iter()
        .skip(1)
        .map(|r| kolom(&r, "prdcd", &h))
        .collect()
}

/// Kirim ke /api/itb/process dengan MASTERDC versi DBF (base64).
fn proses_dbf(srv: &Server, trnh1: &str, trnh2: &str, mdc_dbf: &[u8], ketplu: &str) -> (u16, Value) {
    let b64 = {
        const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in mdc_dbf.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
            out.push(TBL[(n >> 18) as usize & 63] as char);
            out.push(TBL[(n >> 12) as usize & 63] as char);
            out.push(if chunk.len() > 1 { TBL[(n >> 6) as usize & 63] as char } else { '=' });
            out.push(if chunk.len() > 2 { TBL[n as usize & 63] as char } else { '=' });
        }
        out
    };
    let body = json!({
        "trnh1": { "kind": "csv", "text": trnh1 },
        "trnh2": { "kind": "csv", "text": trnh2 },
        "masterdc": { "kind": "dbf", "b64": b64 },
        "ketplu": ketplu,
    });
    let r = srv.jpost("itb/process", &body.to_string());
    (r.status, r.json())
}

/// Bangun DBF dBase III minimal (parser parse_dbf): field (nama, tipe, panjang).
fn buat_dbf(field: &[(&str, char, u8)], rows: &[Vec<String>]) -> Vec<u8> {
    let n_rec = rows.len() as u32;
    let rec_size: u16 = 1 + field.iter().map(|f| f.2 as u16).sum::<u16>();
    let h_size: u16 = 32 + 32 * field.len() as u16 + 1;
    let mut b: Vec<u8> = Vec::new();
    b.push(0x03); // versi dBase III
    b.extend_from_slice(&[57, 12, 1]); // tanggal 1 Des 2057 (apa pun — tak dipakai)
    b.extend_from_slice(&n_rec.to_le_bytes());
    b.extend_from_slice(&h_size.to_le_bytes());
    b.extend_from_slice(&rec_size.to_le_bytes());
    b.extend_from_slice(&[0u8; 20]);
    for (nama, tipe, len) in field {
        let mut fd = vec![0u8; 32];
        fd[..nama.len()].copy_from_slice(nama.as_bytes());
        fd[11] = *tipe as u8;
        fd[16] = *len;
        b.extend_from_slice(&fd);
    }
    b.push(0x0D);
    for r in rows {
        b.push(0x20); // aktif
        for ((_, tipe, len), v) in field.iter().zip(r) {
            // C = rata kiri (pad kanan), N = rata kanan (pad kiri) — sesuai DBF asli
            let s = if *tipe == 'C' {
                format!("{:<width$}", v, width = *len as usize)
            } else {
                format!("{:>width$}", v, width = *len as usize)
            };
            b.extend_from_slice(s.as_bytes());
        }
    }
    b.push(0x1A);
    b
}

// ================= skenario 1+2: layout & sumber field (test v1 + v2) =================

#[test]
fn uji_itb_layout_dan_sumber_field() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("itb-flow", &[]);

    println!("== ITB: skenario test_item_tidak_bergerak.py (6 PRDCD) ==");
    // 0001: 31 hari = 5 -> Stuck 28; 0002: run 15 -> Stuck 14; 0004: stock06=0;
    // 0005: run 8 -> Stuck 7; 0006: run 4 -> Stuck 3; 0007: run 2 -> "".
    let skenario: Vec<(&str, i64, usize, i64)> = vec![
        ("0001", 5, 31, 5),
        ("0002", 3, 15, 1),
        ("0004", 0, 0, 0),
        ("0005", 8, 8, 2),
        ("0006", 2, 4, 9),
        ("0007", 6, 2, 1),
    ];
    let urutan: Vec<usize> = {
        let mut u: Vec<usize> = (1..=6).rev().collect(); // 6,5,4,3,2,1
        u.extend((7..=31).rev()); // 31..7
        u
    };
    let stok = |prdcd: &str| -> [Option<i64>; 31] {
        let (val, run, sisa) = skenario
            .iter()
            .find(|s| s.0 == prdcd)
            .map(|s| (s.1, s.2, s.3))
            .unwrap_or((0, 0, 0));
        let mut s = [None; 31];
        if val > 0 {
            for (j, &ui) in urutan.iter().enumerate() {
                s[ui - 1] = Some(if j < run { val } else { sisa });
            }
        }
        s
    };
    let prdcd_lt: Vec<(String, String)> = skenario
        .iter()
        .map(|s| (s.0.to_string(), format!("LT{}", &s.0[3..])))
        .collect();
    let trnh1 = tulis_trnh(&prdcd_lt, &stok, (1, 6), "20261107");
    let trnh2 = tulis_trnh(&prdcd_lt, &stok, (7, 31), "20261107");

    let mdc = tulis_mdc(&[
        McVals { prdcd: "0001", desc2: "PRODUK A MASTER", lt: "A01", acost: "1000", ptag: "P1", frac: "1", jtd: "5" },
        McVals { prdcd: "0002", desc2: "PRODUK B", lt: "A02", acost: "500", ptag: "P2", frac: "1", jtd: "3" },
        McVals { prdcd: "0004", desc2: "PRODUK D", lt: "A04", acost: "100", ptag: "P4", frac: "1", jtd: "1" },
        McVals { prdcd: "0005", desc2: "PRODUK E", lt: "A05", acost: "200", ptag: "P5", frac: "1", jtd: "7" },
        McVals { prdcd: "0006", desc2: "PRODUK F", lt: "A06", acost: "300", ptag: "P6", frac: "3", jtd: "4" },
        McVals { prdcd: "0007", desc2: "PRODUK G", lt: "A07", acost: "700", ptag: "P7", frac: "1", jtd: "9" },
    ]);
    let ketplu = tulis_ketplu(&["0001", "0002", "0004", "0005", "0006", "0007"]);

    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "itb proses status 200", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let hist_csv = res["historyCsv"].as_str().unwrap_or("");

    // TEST 2 v1: 12 kolom urutan persis
    let b = baris_csv(main_csv);
    let header = &b[0];
    pf.cek(
        header.join(",") == "prdcd,desc,frac,acost,ptag,stock06,stock04,gross,kriteria,jtd,lt,depo",
        "kolom utama 12 & urut (stock06/stock04)",
        &format!("got {} kolom: {:?}", header.len(), header),
    );
    pf.cek(!header.contains(&"type".to_string()), "tidak ada kolom type", "masih ada type");
    pf.cek(
        !header.contains(&"stockh".to_string()) && !header.contains(&"stockh1".to_string()),
        "tidak ada stockh/stockh1 lama",
        "masih ada stockh/stockh1",
    );

    // FILTER: 4 baris (0001,0002,0005,0006); 0004 (stock 0) & 0007 (run<3) keluar
    let out = prdcd_utama(main_csv);
    pf.cek(out.len() == 4, "4 prdcd di output (filter blank)", &format!("got {}: {:?}", out.len(), out));
    pf.cek(
        out.iter().all(|p| p != "0004" && p != "0007"),
        "0004 & 0007 EXCLUDED",
        &format!("{:?}", out),
    );

    // kriteria per prdcd
    let kriteria = |p: &str| -> String {
        baris_prdcd(main_csv, p).map(|r| kolom(&r, "kriteria", header)).unwrap_or_else(|| "<EXCLUDED>".into())
    };
    pf.cek(kriteria("0001") == "Stuck 28 Hari", "0001 -> Stuck 28 Hari", &kriteria("0001"));
    pf.cek(kriteria("0002") == "Stuck 14 Hari", "0002 -> Stuck 14 Hari", &kriteria("0002"));
    pf.cek(kriteria("0005") == "Stuck 7 Hari", "0005 -> Stuck 7 Hari", &kriteria("0005"));
    pf.cek(kriteria("0006") == "Stuck 3 Hari", "0006 -> Stuck 3 Hari", &kriteria("0006"));
    pf.cek(kriteria("0004") == "<EXCLUDED>", "0004 EXCLUDED (kriteria blank)", &kriteria("0004"));
    pf.cek(kriteria("0007") == "<EXCLUDED>", "0007 EXCLUDED (run<3)", &kriteria("0007"));

    // n_stuck
    let ns = &res["nStuck"];
    pf.cek(ns["Stuck 28 Hari"] == json!(1), "n_stuck Stuck 28 = 1", &ns.to_string());
    pf.cek(ns["Stuck 14 Hari"] == json!(1), "n_stuck Stuck 14 = 1", &ns.to_string());
    pf.cek(ns["Stuck 7 Hari"] == json!(1), "n_stuck Stuck 7 = 1", &ns.to_string());
    pf.cek(ns["Stuck 3 Hari"] == json!(1), "n_stuck Stuck 3 = 1", &ns.to_string());

    // TEST 3 v1: sumber field
    let r1 = baris_prdcd(main_csv, "0001").unwrap();
    pf.cek(kolom(&r1, "desc", header) == "PRODUK A MASTER", "desc dari masterdc DESC2", &kolom(&r1, "desc", header));
    pf.cek(kolom(&r1, "frac", header) == "1", "frac dari masterdc", &kolom(&r1, "frac", header));
    pf.cek(kolom(&r1, "acost", header) == "1000", "acost dari masterdc", &kolom(&r1, "acost", header));
    pf.cek(kolom(&r1, "ptag", header) == "P1", "ptag dari masterdc", &kolom(&r1, "ptag", header));
    pf.cek(kolom(&r1, "jtd", header) == "5", "jtd dari masterdc", &kolom(&r1, "jtd", header));
    pf.cek(
        kolom(&r1, "lt", header) == "A01",
        "lt dari masterdc (A01, bukan LT01 trnh1)",
        &kolom(&r1, "lt", header),
    );
    pf.cek(kolom(&r1, "depo", header) == "DEPO-0001", "depo=DEPO-0001 (nilai KET ketplu — v2.6, bukan lagi hanya Y)", &kolom(&r1, "depo", header));
    pf.cek(kolom(&r1, "stock06", header) == "5", "stock06=5 (H-1, dari trnh1)", &kolom(&r1, "stock06", header));
    pf.cek(kolom(&r1, "stock04", header) == "5", "stock04=5 (H-3)", &kolom(&r1, "stock04", header));
    pf.cek(kolom(&r1, "gross", header) == "5000", "gross = acost*stock06 = 5000", &kolom(&r1, "gross", header));
    pf.cek(
        !main_csv.to_lowercase().contains("nan"),
        "output utama tidak ada 'nan'",
        "ditemukan nan",
    );

    // TEST 4-5 v1: history 41 kolom ALL PLU
    let hb = baris_csv(hist_csv);
    let hh = &hb[0];
    pf.cek(hh.len() == 41, "history 41 kolom", &format!("got {}", hh.len()));
    pf.cek(
        hh[0..5] == ["prdcd", "desc", "frac", "acost", "ptag"]
            && hh[5] == "stock01"
            && hh[35] == "stock31"
            && hh[36..41] == ["gross", "kriteria", "jtd", "lt", "depo"],
        "history urutan kolom 5+31+5",
        &format!("{:?}", &hh[..8]),
    );
    pf.cek(hb.len() == 7, "history 6 baris (ALL PLU) + header", &format!("got {}", hb.len() - 1));
    let h_out = prdcd_utama(hist_csv);
    pf.cek(h_out.contains(&"0004".to_string()), "0004 ada di history (all PLU)", &format!("{:?}", h_out));
    pf.cek(h_out.contains(&"0007".to_string()), "0007 ada di history (all PLU)", &format!("{:?}", h_out));
    let rh1 = baris_prdcd(hist_csv, "0001").unwrap();
    let terisi = (1..=31).all(|i| !kolom(&rh1, &format!("stock{:02}", i), hh).is_empty());
    pf.cek(terisi, "0001 history: 31 kolom stock terisi", "ada yang kosong");
    pf.cek(kolom(&rh1, "stock06", hh) == "5", "0001 history stock06=5", &kolom(&rh1, "stock06", hh));
    pf.cek(kolom(&rh1, "stock04", hh) == "5", "0001 history stock04=5 (H-3)", &kolom(&rh1, "stock04", hh));
    let rh4 = baris_prdcd(hist_csv, "0004").unwrap();
    pf.cek(
        kolom(&rh4, "kriteria", hh).is_empty(),
        "0004 history kriteria blank (tetap di history)",
        &kolom(&rh4, "kriteria", hh),
    );
    pf.cek(kolom(&rh4, "stock06", hh) == "0", "0004 history stock06=0", &kolom(&rh4, "stock06", hh));

    // infoTgl dari TGLUPD 20261107
    let it = &res["infoTgl"];
    pf.cek(it["tglProses"] == json!("2026-11-07"), "infoTgl tglProses=2026-11-07", &it.to_string());
    pf.cek(it["h1"] == json!("2026-11-06"), "infoTgl h1=2026-11-06", &it.to_string());
    pf.cek(it["h3"] == json!("2026-11-04"), "infoTgl h3=2026-11-04", &it.to_string());

    println!("== ITB: skenario test_item_tidak_bergerak_v2.py (8 PRDCD, koreksi user) ==");
    // stok per skenario v2 (persis stocks_for)
    let stok_v2 = |prdcd: &str| -> [Option<i64>; 31] {
        let mut s = [Some(0i64); 31];
        match prdcd {
            "1001" | "1007" | "1008" => {
                for v in s.iter_mut() {
                    *v = Some(5);
                }
            }
            "1002" => {
                s[5] = Some(0); // stock06
                s[0] = Some(2); // stock01
            }
            "1003" => {
                for i in 0..6 {
                    s[i] = Some(8);
                }
            }
            "1004" => {
                s[5] = Some(2);
                s[4] = Some(2);
                s[3] = Some(2);
                s[2] = Some(2);
                s[0] = Some(2);
            }
            "1005" => {
                for v in s.iter_mut() {
                    *v = None; // semua KOSONG
                }
            }
            "1006" => {
                s[5] = Some(6);
                s[4] = Some(6);
                s[0] = Some(1);
            }
            _ => {}
        }
        s
    };
    let prdcd_v2: Vec<(String, String)> = (1..=8)
        .map(|i| (format!("100{}", i), format!("LT0{}", i)))
        .collect();
    let trnh1 = tulis_trnh(&prdcd_v2, &stok_v2, (1, 6), "20261107");
    let trnh2 = tulis_trnh(&prdcd_v2, &stok_v2, (7, 31), "20261107");

    let mdc = tulis_mdc(&[
        McVals { prdcd: "1001", desc2: "PRODUK 1001", lt: "A01", acost: "1000", ptag: "P1", frac: "1", jtd: "5" },
        McVals { prdcd: "1002", desc2: "PRODUK 1002", lt: "A02", acost: "500", ptag: "P2", frac: "1", jtd: "3" },
        McVals { prdcd: "1003", desc2: "PRODUK 1003", lt: "", acost: "200", ptag: "P3", frac: "2", jtd: "7" },
        McVals { prdcd: "1004", desc2: "PRODUK 1004", lt: "A04", acost: "", ptag: "P4", frac: "1", jtd: "2" },
        McVals { prdcd: "1005", desc2: "PRODUK 1005", lt: "A05", acost: "100", ptag: "P5", frac: "1", jtd: "1" },
        McVals { prdcd: "1006", desc2: "PRODUK 1006", lt: "", acost: "300", ptag: "P6", frac: "3", jtd: "4" },
        McVals { prdcd: "1007", desc2: "PRODUK 1007", lt: "A07", acost: "700", ptag: "R", frac: "1", jtd: "9" },
        McVals { prdcd: "1008", desc2: "PRODUK 1008", lt: "A08", acost: "800", ptag: "r", frac: "1", jtd: "8" },
    ]);
    let ketplu = tulis_ketplu(&["1001", "1004", "1006"]); // depo Y hanya 3 ini

    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "itb v2 status 200", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    let header = &b[0];

    // FILTER: hanya 3 baris (1001/1003/1004)
    let out = prdcd_utama(main_csv);
    pf.cek(out.len() == 3, "output 3 baris (1001/1003/1004)", &format!("got {}: {:?}", out.len(), out));
    for p in ["1002", "1005", "1006", "1007", "1008"] {
        pf.cek(!out.contains(&p.to_string()), &format!("{} EXCLUDED", p), &format!("{:?}", out));
    }
    // semua kriteria non-blank & mulai "Stuck"
    pf.cek(
        baris_csv(main_csv).iter().skip(1).all(|r| kolom(r, "kriteria", header).starts_with("Stuck")),
        "semua kriteria mulai 'Stuck'",
        "ada yang kosong",
    );

    // LT dari masterdc (vlookup) + fallback trnh1
    let r1 = baris_prdcd(main_csv, "1001").unwrap();
    let r3 = baris_prdcd(main_csv, "1003").unwrap();
    let r4 = baris_prdcd(main_csv, "1004").unwrap();
    pf.cek(kolom(&r1, "lt", header) == "A01", "1001 LT=A01 (masterdc, bukan LTXX)", &kolom(&r1, "lt", header));
    pf.cek(kolom(&r3, "lt", header) == "LT03", "1003 LT=LT03 (fallback trnh1 saat masterdc kosong)", &kolom(&r3, "lt", header));
    pf.cek(kolom(&r4, "lt", header) == "A04", "1004 LT=A04 (masterdc)", &kolom(&r4, "lt", header));

    // depo = nilai KET dari ketplu (v2.6); PLU tidak di ketplu -> N
    pf.cek(kolom(&r1, "depo", header) == "DEPO-1001", "1001 depo=DEPO-1001 (nilai KET ketplu)", &kolom(&r1, "depo", header));
    pf.cek(kolom(&r3, "depo", header) == "N", "1003 depo=N", &kolom(&r3, "depo", header));
    pf.cek(kolom(&r4, "depo", header) == "DEPO-1004", "1004 depo=DEPO-1004", &kolom(&r4, "depo", header));

    // stock06 (H-1) & stock04 (H-3)
    pf.cek(kolom(&r1, "stock06", header) == "5", "1001 stock06=5", &kolom(&r1, "stock06", header));
    pf.cek(kolom(&r1, "stock04", header) == "5", "1001 stock04=5 (H-3)", &kolom(&r1, "stock04", header));
    pf.cek(kolom(&r3, "stock06", header) == "8", "1003 stock06=8", &kolom(&r3, "stock06", header));
    pf.cek(kolom(&r4, "stock06", header) == "2", "1004 stock06=2", &kolom(&r4, "stock06", header));

    // gross = acost * stock06 (acost kosong -> 0)
    pf.cek(kolom(&r1, "gross", header) == "5000", "1001 gross=5000", &kolom(&r1, "gross", header));
    pf.cek(kolom(&r3, "gross", header) == "1600", "1003 gross=1600", &kolom(&r3, "gross", header));
    pf.cek(kolom(&r4, "gross", header) == "0", "1004 gross=0 (acost kosong)", &kolom(&r4, "gross", header));

    // kriteria
    pf.cek(kolom(&r1, "kriteria", header) == "Stuck 28 Hari", "1001 Stuck 28", &kolom(&r1, "kriteria", header));
    pf.cek(kolom(&r3, "kriteria", header) == "Stuck 3 Hari", "1003 Stuck 3 (run 6)", &kolom(&r3, "kriteria", header));
    pf.cek(kolom(&r4, "kriteria", header) == "Stuck 3 Hari", "1004 Stuck 3 (run 4)", &kolom(&r4, "kriteria", header));

    // n_stuck: Stuck 28 = 1, Stuck 3 = 2
    pf.cek(res["nStuck"]["Stuck 28 Hari"] == json!(1), "v2 n_stuck Stuck 28 = 1", &res["nStuck"].to_string());
    pf.cek(res["nStuck"]["Stuck 3 Hari"] == json!(2), "v2 n_stuck Stuck 3 = 2", &res["nStuck"].to_string());

    // ptag R tidak ada di output (case-insensitive)
    pf.cek(
        baris_csv(main_csv).iter().skip(1).all(|r| kolom(r, "ptag", header).to_uppercase() != "R"),
        "tidak ada ptag=R di output",
        "ada ptag R",
    );

    // history: 8 baris ALL PLU, 1007 kriteria Stuck 28 tetap dihitung
    let hist_csv = res["historyCsv"].as_str().unwrap_or("");
    let hb = baris_csv(hist_csv);
    pf.cek(hb.len() == 9, "v2 history 8 baris (ALL PLU)", &format!("got {}", hb.len() - 1));
    let rh7 = baris_prdcd(hist_csv, "1007").unwrap();
    let hh = &hb[0];
    pf.cek(kolom(&rh7, "kriteria", hh) == "Stuck 28 Hari", "1007 history kriteria=Stuck 28 (ptag R tetap dihitung)", &kolom(&rh7, "kriteria", hh));
    pf.cek(kolom(&rh7, "ptag", hh) == "R", "1007 history ptag=R", &kolom(&rh7, "ptag", hh));
    pf.cek(
        !main_csv.to_lowercase().contains("nan") && !hist_csv.to_lowercase().contains("nan"),
        "v2 output CSV tidak ada 'nan'",
        "ditemukan nan",
    );

    assert!(pf.ringkas(), "itb flow: layout & sumber field");
}

// ================= skenario 3: cell stock KOSONG (test_nan_stock) =================

#[test]
fn uji_itb_nan_stock() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("itb-nan", &[]);

    println!("== ITB: skenario test_nan_stock.py (cell stock KOSONG) ==");
    // AAA1: hanya stock06=5 (run 1 -> ""); AAA2: semua KOSONG;
    // AAA3: stock01-06=5, 07-31 kosong (run 6 -> Stuck 3);
    // AAA4: semua 5 TAPI stock11/21/31 KOSONG di trnh2 (stock31 memutus run -> 6 -> Stuck 3).
    let stok = |prdcd: &str| -> [Option<i64>; 31] {
        let mut s: [Option<i64>; 31] = [None; 31];
        match prdcd {
            "AAA1" => s[5] = Some(5),
            "AAA2" => {}
            "AAA3" => {
                for i in 0..6 {
                    s[i] = Some(5);
                }
            }
            "AAA4" => {
                for v in s.iter_mut() {
                    *v = Some(5);
                }
                s[10] = None; // stock11 KOSONG
                s[20] = None; // stock21 KOSONG
                s[30] = None; // stock31 KOSONG
            }
            _ => {}
        }
        s
    };
    let prdcd: Vec<(String, String)> = ["AAA1", "AAA2", "AAA3", "AAA4"]
        .iter()
        .map(|p| (p.to_string(), format!("LT{}", &p[3..])))
        .collect();
    // trnh1: hanya stock01-06; sisanya DIPAKSA kosong (mirror test Python)
    let trnh1 = tulis_trnh(&prdcd, &stok, (1, 6), "20261107");
    let trnh2 = tulis_trnh(&prdcd, &stok, (7, 31), "20261107");

    // masterdc/ketplu TIDAK memuat AAAx -> semua field kosong, depo=N
    let mdc = tulis_mdc(&[McVals { prdcd: "0001", desc2: "LAIN", lt: "A01", acost: "100", ptag: "P1", frac: "1", jtd: "5" }]);
    let ketplu = tulis_ketplu(&["0001"]);

    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "tidak crash dgn cell stock kosong (NaN-safe)", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let hist_csv = res["historyCsv"].as_str().unwrap_or("");

    let out = prdcd_utama(main_csv);
    pf.cek(out.len() == 2, "output 2 baris (AAA3, AAA4)", &format!("got {}: {:?}", out.len(), out));
    pf.cek(!out.contains(&"AAA1".to_string()), "AAA1 EXCLUDED (run<3 -> blank)", &format!("{:?}", out));
    pf.cek(!out.contains(&"AAA2".to_string()), "AAA2 EXCLUDED (stock 0)", &format!("{:?}", out));
    pf.cek(out.contains(&"AAA3".to_string()), "AAA3 ada (Stuck 3)", &format!("{:?}", out));
    pf.cek(out.contains(&"AAA4".to_string()), "AAA4 ada (Stuck 3)", &format!("{:?}", out));

    let b = baris_csv(main_csv);
    let h = &b[0];
    let r3 = baris_prdcd(main_csv, "AAA3").unwrap();
    pf.cek(kolom(&r3, "stock06", h) == "5", "AAA3 stock06=5 (H-1)", &kolom(&r3, "stock06", h));
    pf.cek(kolom(&r3, "stock04", h) == "5", "AAA3 stock04=5 (H-3, terisi)", &kolom(&r3, "stock04", h));
    pf.cek(kolom(&r3, "kriteria", h) == "Stuck 3 Hari", "AAA3 kriteria Stuck 3 Hari (run=6)", &kolom(&r3, "kriteria", h));
    pf.cek(kolom(&r3, "depo", h) == "N", "AAA3 depo=N (tdk di ketplu)", &kolom(&r3, "depo", h));

    let r4 = baris_prdcd(main_csv, "AAA4").unwrap();
    pf.cek(kolom(&r4, "stock06", h) == "5", "AAA4 stock06=5 (terisi)", &kolom(&r4, "stock06", h));
    pf.cek(kolom(&r4, "stock04", h) == "5", "AAA4 stock04=5 (terisi)", &kolom(&r4, "stock04", h));
    pf.cek(
        kolom(&r4, "kriteria", h) == "Stuck 3 Hari",
        "AAA4 kriteria Stuck 3 Hari (stock31 KOSONG memutus run)",
        &kolom(&r4, "kriteria", h),
    );

    // history: 4 PLU, cell kosong -> 0
    let hb = baris_csv(hist_csv);
    let hh = &hb[0];
    pf.cek(hb.len() == 5, "history 4 baris (ALL PLU)", &format!("got {}", hb.len() - 1));
    let rh2 = baris_prdcd(hist_csv, "AAA2").unwrap();
    pf.cek(kolom(&rh2, "stock06", hh) == "0", "AAA2 history stock06=0 (NaN-safe)", &kolom(&rh2, "stock06", hh));
    pf.cek(kolom(&rh2, "stock04", hh) == "0", "AAA2 history stock04=0 (NaN-safe)", &kolom(&rh2, "stock04", hh));
    pf.cek(
        !main_csv.to_lowercase().contains("nan"),
        "output CSV tidak ada 'nan'",
        "ditemukan nan",
    );

    assert!(pf.ringkas(), "itb flow: nan stock");
}

// ================= skenario 4: TGLUPD dinamis (test_tgl_dinamis) =================

#[test]
fn uji_itb_tgl_dinamis() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("itb-tgl", &[]);

    println!("== ITB: skenario test_tgl_dinamis.py ==");
    let semua5 = |_p: &str| -> [Option<i64>; 31] { [Some(5); 31] };
    let prdcd: Vec<(String, String)> = vec![("9999".to_string(), "A01".to_string())];
    let mdc = tulis_mdc(&[McVals { prdcd: "9999", desc2: "PRODUK 9999", lt: "", acost: "100", ptag: "P1", frac: "1", jtd: "5" }]);
    let ketplu = tulis_ketplu(&[]);

    // TGLUPD = 20261215 -> H-1 = 2026-12-14, H-3 = 2026-12-12
    let trnh1 = tulis_trnh(&prdcd, &semua5, (1, 6), "20261215");
    let trnh2 = tulis_trnh(&prdcd, &semua5, (7, 31), "20261215");
    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "proses TGLUPD 20261215 status 200", &format!("{}", code));
    let res = &j["result"];
    let it = &res["infoTgl"];
    pf.cek(it["tglProses"] == json!("2026-12-15"), "tgl_proses=2026-12-15", &it.to_string());
    pf.cek(it["h1"] == json!("2026-12-14"), "H-1=2026-12-14 (dinamis)", &it.to_string());
    pf.cek(it["h3"] == json!("2026-12-12"), "H-3=2026-12-12 (dinamis)", &it.to_string());
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    let h = &b[0];
    pf.cek(b.len() == 2, "1 baris output", &format!("got {}", b.len() - 1));
    pf.cek(kolom(&b[1], "stock06", h) == "5", "stock06=5 (mapping konstan, H-1)", &kolom(&b[1], "stock06", h));
    pf.cek(kolom(&b[1], "stock04", h) == "5", "stock04=5 (mapping konstan, H-3)", &kolom(&b[1], "stock04", h));
    pf.cek(kolom(&b[1], "kriteria", h) == "Stuck 28 Hari", "kriteria Stuck 28 (run 31)", &kolom(&b[1], "kriteria", h));

    // TGLUPD beda -> H-1/H-3 beda
    let trnh1 = tulis_trnh(&prdcd, &semua5, (1, 6), "20260120");
    let trnh2 = tulis_trnh(&prdcd, &semua5, (7, 31), "20260120");
    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "proses TGLUPD 20260120 status 200", &format!("{}", code));
    let it = &j["result"]["infoTgl"];
    pf.cek(it["tglProses"] == json!("2026-01-20"), "tgl_proses=2026-01-20", &it.to_string());
    pf.cek(it["h1"] == json!("2026-01-19"), "H-1=2026-01-19", &it.to_string());
    pf.cek(it["h3"] == json!("2026-01-17"), "H-3=2026-01-17", &it.to_string());

    // format DD/MM/YYYY
    let trnh1 = tulis_trnh(&prdcd, &semua5, (1, 6), "10/03/2026");
    let trnh2 = tulis_trnh(&prdcd, &semua5, (7, 31), "10/03/2026");
    let (_, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    let it = &j["result"]["infoTgl"];
    pf.cek(it["tglProses"] == json!("2026-03-10"), "DD/MM/YYYY 10/03/2026 -> 2026-03-10", &it.to_string());
    pf.cek(it["h1"] == json!("2026-03-09"), "H-1=2026-03-09", &it.to_string());

    // TGLUPD kosong -> infoTgl null, mapping tetap jalan
    let trnh1 = tulis_trnh(&prdcd, &semua5, (1, 6), "");
    let trnh2 = tulis_trnh(&prdcd, &semua5, (7, 31), "");
    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "TGLUPD kosong tetap 200", &format!("{}", code));
    pf.cek(
        j["result"]["infoTgl"].is_null(),
        "TGLUPD kosong -> infoTgl null",
        &j["result"]["infoTgl"].to_string(),
    );
    let main_csv = j["result"]["mainCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    pf.cek(kolom(&b[1], "stock06", &b[0]) == "5", "mapping tetap jalan tanpa TGLUPD", &kolom(&b[1], "stock06", &b[0]));

    // tanpa TRNH sama sekali -> 400 pesan jelas (bukan crash)
    let r = srv.jpost("itb/process", r#"{"trnh1":null,"trnh2":null,"masterdc":null,"ketplu":null}"#);
    pf.cek(r.status == 400, "tanpa TRNH -> 400", &format!("status = {}", r.status));
    pf.cek(
        r.json()["error"].as_str().unwrap_or("").contains("TRNH"),
        "pesan error menyebut TRNH",
        &r.text(),
    );

    // file TRNH tunggal LENGKAP 31 hari (hanya trnh1, tanpa trnh2):
    // stock01-06 DAN stock07-31 dibaca dari file yang sama
    let trnh_full = tulis_trnh(&prdcd, &semua5, (1, 31), "20261107");
    let (code, j) = proses(&srv, &trnh_full, "", &mdc, &ketplu);
    pf.cek(code == 200, "file TRNH tunggal lengkap -> 200", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    let h = &b[0];
    pf.cek(b.len() == 2, "1 baris output", &format!("got {}", b.len() - 1));
    pf.cek(
        kolom(&b[1], "kriteria", h) == "Stuck 28 Hari",
        "TRNH tunggal: Stuck 28 (stock07-31 ikut terbaca dari file yang sama)",
        &kolom(&b[1], "kriteria", h),
    );
    let hist_csv = res["historyCsv"].as_str().unwrap_or("");
    let rh = baris_prdcd(hist_csv, "9999").unwrap();
    let hh = &baris_csv(hist_csv)[0];
    pf.cek(kolom(&rh, "stock31", hh) == "5", "TRNH tunggal: history stock31=5 (terisi)", &kolom(&rh, "stock31", hh));
    pf.cek(kolom(&rh, "stock07", hh) == "5", "TRNH tunggal: history stock07=5 (terisi)", &kolom(&rh, "stock07", hh));

    assert!(pf.ringkas(), "itb flow: tgl dinamis");
}

// ================= skenario 5: MASTERDC versi DBF (seperti KKSO/EXPDATE) =================

#[test]
fn uji_itb_masterdc_dbf() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("itb-dbf", &[]);

    println!("== ITB: MASTERDC .DBF (base64) ==");
    // 1 PLU: 31 hari = 5 -> Stuck 28; field dari DBF.
    let semua5 = |_p: &str| -> [Option<i64>; 31] { [Some(5); 31] };
    let prdcd: Vec<(String, String)> = vec![("2001".to_string(), "LTXX".to_string())];
    let trnh1 = tulis_trnh(&prdcd, &semua5, (1, 6), "20261107");
    let trnh2 = tulis_trnh(&prdcd, &semua5, (7, 31), "20261107");

    // DBF: PRDCD(C) DESC2(C) LT(C) ACOST(N) PTAG(C) FRAC(N) JTD(N)
    let fields: Vec<(&str, char, u8)> = vec![
        ("PRDCD", 'C', 8),
        ("DESC2", 'C', 20),
        ("LT", 'C', 6),
        ("ACOST", 'N', 10),
        ("PTAG", 'C', 4),
        ("FRAC", 'N', 4),
        ("JTD", 'N', 4),
    ];
    let rows = vec![vec![
        "2001".to_string(),
        "PRODUK DBF 2001".to_string(),
        "D01".to_string(),
        "2500".to_string(),
        "P9".to_string(),
        "2".to_string(),
        "6".to_string(),
    ]];
    let mdc_dbf = buat_dbf(&fields, &rows);
    let ketplu = tulis_ketplu(&["2001"]);

    let (code, j) = proses_dbf(&srv, &trnh1, &trnh2, &mdc_dbf, &ketplu);
    pf.cek(code == 200, "itb masterdc DBF status 200", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    pf.cek(b.len() == 2, "1 baris output (Stuck 28)", &format!("got {}", b.len() - 1));
    let h = &b[0];
    let r = &b[1];
    pf.cek(kolom(r, "prdcd", h) == "2001", "prdcd 2001", &kolom(r, "prdcd", h));
    pf.cek(kolom(r, "desc", h) == "PRODUK DBF 2001", "desc dari DBF DESC2", &kolom(r, "desc", h));
    pf.cek(kolom(r, "lt", h) == "D01", "lt dari DBF (bukan LTXX trnh)", &kolom(r, "lt", h));
    pf.cek(kolom(r, "acost", h) == "2500", "acost dari DBF (N)", &kolom(r, "acost", h));
    pf.cek(kolom(r, "frac", h) == "2", "frac dari DBF (N)", &kolom(r, "frac", h));
    pf.cek(kolom(r, "jtd", h) == "6", "jtd dari DBF (N)", &kolom(r, "jtd", h));
    pf.cek(kolom(r, "ptag", h) == "P9", "ptag dari DBF", &kolom(r, "ptag", h));
    pf.cek(kolom(r, "gross", h) == "12500", "gross = 2500*5", &kolom(r, "gross", h));
    pf.cek(kolom(r, "kriteria", h) == "Stuck 28 Hari", "kriteria Stuck 28", &kolom(r, "kriteria", h));
    pf.cek(kolom(r, "depo", h) == "DEPO-2001", "depo DEPO-2001 (nilai KET ketplu)", &kolom(r, "depo", h));

    assert!(pf.ringkas(), "itb flow: masterdc dbf");
}

// ================= skenario 5 (v2.5): normalisasi PLU pencocokan depo ketplu =================
// Akar masalah "kolom depo beda dengan program Python": penyimpanan ketplu
// permanen aplikasi (data\ketplu.csv / api.ketpluText) menormalkan PLU — nol
// di depan dibuang ("001234" -> "1234") dan huruf kecil — sementara PRDCD
// TRNH mentah. Sebelum v2.5 pencocokan mentah: PLU ber-nol depan TIDAK pernah
// cocok sehingga depo selalu "N" (program Python membaca ketplu.csv mentah
// sehingga hasilnya "Y"). v2.5: kedua sisi dinormalkan — bentuk apapun cocok.
#[test]
fn uji_itb_depo_normalisasi_ketplu() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("itb-norm", &[]);

    // 4 PLU, semuanya Stuck 28 (31 hari sama = 5) supaya lolos filter utama.
    let stok = |_p: &str| -> [Option<i64>; 31] {
        let mut s: [Option<i64>; 31] = [Some(0); 31];
        for v in s.iter_mut() {
            *v = Some(5);
        }
        s
    };
    let prdcds: Vec<(String, String)> = vec![
        ("001234".to_string(), "LT01".to_string()),
        ("005678".to_string(), "LT02".to_string()),
        ("AB01".to_string(), "LT03".to_string()),
        ("AB02".to_string(), "LT04".to_string()),
    ];
    let trnh1 = tulis_trnh(&prdcds, &stok, (1, 6), "20261107");
    let trnh2 = tulis_trnh(&prdcds, &stok, (7, 31), "20261107");
    let mdc = tulis_mdc(&[
        McVals { prdcd: "001234", desc2: "PRODUK 1234", lt: "A01", acost: "100", ptag: "P1", frac: "1", jtd: "5" },
        McVals { prdcd: "005678", desc2: "PRODUK 5678", lt: "A02", acost: "100", ptag: "P2", frac: "1", jtd: "5" },
        McVals { prdcd: "AB01", desc2: "PRODUK AB01", lt: "A03", acost: "100", ptag: "P3", frac: "1", jtd: "5" },
        McVals { prdcd: "AB02", desc2: "PRODUK AB02", lt: "A04", acost: "100", ptag: "P4", frac: "1", jtd: "5" },
    ]);

    // --- A: ketplu BENTUK MENTAH (file ketplu.csv yang dibaca program Python) ---
    // "001234" (raw == raw) dan "AB01" (huruf besar vs PRDCD "AB01").
    let ketplu_raw = tulis_ketplu(&["001234", "AB01"]);
    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu_raw);
    pf.cek(code == 200, "A: status 200", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    let h = &b[0];
    pf.cek(b.len() == 5, "A: 4 baris output (semua Stuck 28)", &format!("got {}", b.len() - 1));
    let ra = baris_prdcd(main_csv, "001234").unwrap();
    let rb = baris_prdcd(main_csv, "005678").unwrap();
    let rc = baris_prdcd(main_csv, "AB01").unwrap();
    let rd = baris_prdcd(main_csv, "AB02").unwrap();
    pf.cek(kolom(&ra, "depo", h) == "DEPO-001234", "A: 001234 depo=DEPO-001234 (nilai KET, ketplu raw 001234 — persis program Python)", &kolom(&ra, "depo", h));
    pf.cek(kolom(&rb, "depo", h) == "N", "A: 005678 depo=N (tidak di ketplu)", &kolom(&rb, "depo", h));
    pf.cek(kolom(&rc, "depo", h) == "DEPO-AB01", "A: AB01 depo=DEPO-AB01 (ketplu AB01)", &kolom(&rc, "depo", h));
    pf.cek(kolom(&rd, "depo", h) == "N", "A: AB02 depo=N", &kolom(&rd, "depo", h));

    // --- B: ketplu BENTUK NORMAL (penyimpanan permanen aplikasi: nol depan
    // dibuang + huruf kecil) — skenario yang dulu menghasilkan depo semua "N".
    let ketplu_norm = tulis_ketplu(&["1234", "ab01"]);
    let (code2, j2) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu_norm);
    pf.cek(code2 == 200, "B: status 200", &format!("status = {}", code2));
    let res2 = &j2["result"];
    let main2 = res2["mainCsv"].as_str().unwrap_or("");
    let b2 = baris_csv(main2);
    let h2 = &b2[0];
    let na = baris_prdcd(main2, "001234").unwrap();
    let nb = baris_prdcd(main2, "005678").unwrap();
    let nc = baris_prdcd(main2, "AB01").unwrap();
    let nd = baris_prdcd(main2, "AB02").unwrap();
    pf.cek(kolom(&na, "depo", h2) == "DEPO-1234", "B: 001234 depo=DEPO-1234 (nilai KET, ketplu \"1234\" tanpa nol depan — v2.5 fix)", &kolom(&na, "depo", h2));
    pf.cek(kolom(&nb, "depo", h2) == "N", "B: 005678 depo=N", &kolom(&nb, "depo", h2));
    pf.cek(kolom(&nc, "depo", h2) == "DEPO-ab01", "B: AB01 depo=DEPO-ab01 (nilai KET, ketplu \"ab01\" huruf kecil — v2.5 fix)", &kolom(&nc, "depo", h2));
    pf.cek(kolom(&nd, "depo", h2) == "N", "B: AB02 depo=N", &kolom(&nd, "depo", h2));

    // --- C: history juga memakai pencocokan normal (baris 001234).
    let hist2 = res2["historyCsv"].as_str().unwrap_or("");
    let ha = baris_prdcd(hist2, "001234").unwrap();
    let hh = &baris_csv(hist2)[0];
    pf.cek(kolom(&ha, "depo", hh) == "DEPO-1234", "C: history 001234 depo=DEPO-1234 (nilai KET, normal)", &kolom(&ha, "depo", hh));

    // --- D: PLU murni "0" (semua nol) tetap distabilkan ke "0".
    let ketplu_nol = tulis_ketplu(&["0"]);
    let (code3, j3) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu_nol);
    let log3 = j3["log"].as_array();
    pf.cek(code3 == 200, "D: status 200", &format!("status = {}", code3));
    pf.cek(log3.map(|a| a.len()).unwrap_or(0) > 0, "D: log terisi", "log kosong");

    assert!(pf.ringkas(), "itb flow: depo normalisasi ketplu v2.5");
}

// ================= skenario 6 (v2.6): depo = NILAI KET (struktur plu,ket) =================
// Koreksi pemilik: "hanya tertulis y dan n di kolom depo sedangkan program
// aslinya ada [nilainya]" — ketplu dibaca sebagai PETA plu->ket; kolom depo
// berisi nilai KET persis program aslinya. Uji: (1) ket terisi -> nilai;
// (2) ket KOSONG -> "Y" (penanda keanggotaan); (3) PLU tidak di ketplu ->
// "N"; (4) normalisasi PLU tetap berlaku bersama nilai; (5) history juga
// bernilai; (6) ketplu tanpa kolom PLU -> 400 error jelas.
#[test]
fn uji_itb_depo_ket_nilai_v26() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("itb-ket", &[]);

    let stok = |_p: &str| -> [Option<i64>; 31] { [Some(5i64); 31] }; // semua 5 -> Stuck 28
    let prdcd_lt: Vec<(String, String)> = ["D1", "D2", "D3", "0009", "AB10"]
        .iter()
        .map(|p| (p.to_string(), format!("LT{}", p)))
        .collect();
    let trnh1 = tulis_trnh(&prdcd_lt, &stok, (1, 6), "20261107");
    let trnh2 = tulis_trnh(&prdcd_lt, &stok, (7, 31), "20261107");
    let mdc = tulis_mdc(&[
        McVals { prdcd: "D1", desc2: "PRODUK D1", lt: "A01", acost: "100", ptag: "P1", frac: "1", jtd: "5" },
        McVals { prdcd: "D2", desc2: "PRODUK D2", lt: "A02", acost: "200", ptag: "P2", frac: "1", jtd: "5" },
        McVals { prdcd: "D3", desc2: "PRODUK D3", lt: "A03", acost: "300", ptag: "P3", frac: "1", jtd: "5" },
        McVals { prdcd: "0009", desc2: "PRODUK 9", lt: "A04", acost: "400", ptag: "P4", frac: "1", jtd: "5" },
        McVals { prdcd: "AB10", desc2: "PRODUK AB10", lt: "A05", acost: "500", ptag: "P5", frac: "1", jtd: "5" },
    ]);
    // D1 -> nilai KET terisi; D2 -> ket KOSONG (-> "Y"); D3 tidak di
    // ketplu (-> "N"); 0009 vs "9" (nol depan — normalisasi dgn nilai);
    // AB10 vs "ab10" (huruf besar-kecil — normalisasi dgn nilai).
    let ketplu = tulis_ketplu_val(&[
        ("D1", "GUDANG JAKARTA"),
        ("D2", ""),
        ("9", "DEPO SEMARANG"),
        ("ab10", "DEPO BANDUNG"),
    ]);

    let (code, j) = proses(&srv, &trnh1, &trnh2, &mdc, &ketplu);
    pf.cek(code == 200, "v2.6 status 200", &format!("status = {}", code));
    let res = &j["result"];
    let main_csv = res["mainCsv"].as_str().unwrap_or("");
    let hist_csv = res["historyCsv"].as_str().unwrap_or("");
    let b = baris_csv(main_csv);
    let h = &b[0];
    pf.cek(b.len() == 6, "5 baris output (semua Stuck 28)", &format!("got {}", b.len() - 1));

    let r1 = baris_prdcd(main_csv, "D1").unwrap();
    let r2 = baris_prdcd(main_csv, "D2").unwrap();
    let r3 = baris_prdcd(main_csv, "D3").unwrap();
    let r9 = baris_prdcd(main_csv, "0009").unwrap();
    let ra = baris_prdcd(main_csv, "AB10").unwrap();
    pf.cek(kolom(&r1, "depo", h) == "GUDANG JAKARTA", "D1 depo=GUDANG JAKARTA (nilai KET — v2.6)", &kolom(&r1, "depo", h));
    pf.cek(kolom(&r2, "depo", h) == "Y", "D2 depo=Y (di ketplu, ket kosong -> penanda keanggotaan)", &kolom(&r2, "depo", h));
    pf.cek(kolom(&r3, "depo", h) == "N", "D3 depo=N (tidak di ketplu)", &kolom(&r3, "depo", h));
    pf.cek(kolom(&r9, "depo", h) == "DEPO SEMARANG", "0009 depo=DEPO SEMARANG (nol depan diabaikan, nilai KET)", &kolom(&r9, "depo", h));
    pf.cek(kolom(&ra, "depo", h) == "DEPO BANDUNG", "AB10 depo=DEPO BANDUNG (huruf besar-kecil diabaikan, nilai KET)", &kolom(&ra, "depo", h));
    pf.cek(
        res["stats"]["ketpluRows"].as_u64() == Some(4),
        "stats ketpluRows=4",
        &res["stats"]["ketpluRows"].to_string(),
    );
    pf.cek(
        j["log"].as_array().map(|a| a.iter().any(|l| l.as_str().unwrap_or("").contains("struktur plu,ket"))).unwrap_or(false),
        "log menyebut struktur plu,ket",
        "log tidak menyebut",
    );

    // history (semua PLU) memakai nilai depo yang sama
    let hh = &baris_csv(hist_csv)[0];
    let h1 = baris_prdcd(hist_csv, "D1").unwrap();
    let h2 = baris_prdcd(hist_csv, "D2").unwrap();
    let h3 = baris_prdcd(hist_csv, "D3").unwrap();
    let h9 = baris_prdcd(hist_csv, "0009").unwrap();
    let ha = baris_prdcd(hist_csv, "AB10").unwrap();
    pf.cek(kolom(&h1, "depo", hh) == "GUDANG JAKARTA", "history D1 depo=GUDANG JAKARTA", &kolom(&h1, "depo", hh));
    pf.cek(kolom(&h2, "depo", hh) == "Y", "history D2 depo=Y", &kolom(&h2, "depo", hh));
    pf.cek(kolom(&h3, "depo", hh) == "N", "history D3 depo=N", &kolom(&h3, "depo", hh));
    pf.cek(kolom(&h9, "depo", hh) == "DEPO SEMARANG", "history 0009 depo=DEPO SEMARANG", &kolom(&h9, "depo", hh));
    pf.cek(kolom(&ha, "depo", hh) == "DEPO BANDUNG", "history AB10 depo=DEPO BANDUNG", &kolom(&ha, "depo", hh));

    // ketplu TANPA kolom PLU -> 400 dengan pesan jelas (struktur plu,ket)
    let bad = format!("XXX,YYY\r\nD1,A\r\n");
    let (code_bad, j_bad) = proses(&srv, &trnh1, &trnh2, &mdc, &bad);
    pf.cek(code_bad == 400, "ketplu tanpa kolom PLU -> 400", &format!("status = {}", code_bad));
    pf.cek(
        j_bad["error"].as_str().unwrap_or("").contains("kolom PLU"),
        "pesan error menyebut kolom PLU",
        &j_bad["error"].as_str().unwrap_or("").to_string(),
    );

    assert!(pf.ringkas(), "itb flow: depo ket nilai v2.6");
}
