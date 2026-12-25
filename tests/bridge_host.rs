// Uji jembatan host (port Rust v1.81 dari tests/js/test-bridge.js).
//
// Versi lama memuat CORE CONVERT ASLI dari index.html di Node (stub
// location/fetch) lalu memanggil processKksoHost / processDpdHost /
// processExpdateHost terhadap server uji. Sisi JS tetap utuh di
// index.html; uji ini memverifikasi SISI HOST dari kontrak jembatan yang
// sama lewat HTTP langsung — hasil, log, jumlah langkah progress replay
// (regex hostReplayLog), kontrak fallback 404 (host lama -> JS balik
// null), dan penerusan error mesin ke UI.

mod common;

use common::{PassFail, Server};
use serde_json::Value;
use std::path::PathBuf;

fn fixture(nama: &str) -> Vec<Value> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(nama);
    let raw = std::fs::read_to_string(&p).unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn skenario(fx: &str, nama: &str) -> Value {
    fixture(fx)
        .into_iter()
        .find(|s| s["name"].as_str() == Some(nama))
        .expect("skenario golden tidak ketemu")
}

fn canon(v: &Value) -> String {
    bli::jsutil::canon_json(v)
}

/// Awalan baris log yang memicu langkah progress di hostReplayLog (JS).
fn langkah_prog(line: &str) -> bool {
    let awalan = [
        "TAHAP ",
        "Impor ",
        "Laporan ",
        "RM dan ",
        "FIFO dan ",
        "SELESAI",
        "ZONA dari ",
        "KDSB/FRAC",
        "LPP dari ",
    ];
    awalan.iter().any(|a| line.starts_with(a))
}

#[test]
fn uji_jembatan_host() {
    let mut pf = PassFail::new();
    let srv = Server::spawn("bridge", &[]);

    println!("== 1. KKSO: hasil host identik golden (laporan+stats+notes+so2) ==");
    let sc = skenario("golden-kkso.json", "normal-lengkap");
    let r = srv.jpost("kkso/process", &sc["inp"].to_string());
    pf.cek(
        r.status == 200,
        "kkso status 200",
        &format!("kkso status = {}", r.status),
    );
    let j = r.json();
    pf.cek(
        canon(&j["result"]) == canon(&sc["result"]),
        "KksoHost: hasil IDENTIK dengan golden (reports+stats+notes+so2)",
        "KksoHost: hasil beda dari golden",
    );
    let golden_log: Vec<String> = sc["log"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    let host_log: Vec<String> = j["log"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    pf.cek(
        host_log == golden_log,
        &format!("KksoHost: log replay identik ({} baris)", host_log.len()),
        "KksoHost: log beda dari golden",
    );
    let n_prog = host_log.iter().filter(|l| langkah_prog(l)).count();
    pf.cek(
        // v1.92: 12 langkah (13 - TAHAP 9 LINE00 yang dihapus dari KKSO)
        n_prog == 12,
        "KksoHost: progress replay 12 langkah OK",
        &format!("KksoHost prog {}x (harus 12)", n_prog),
    );

    println!("== 2. DPD DOUBLE: hasil host identik golden (rolingIdx kanonik) ==");
    let sd = skenario("golden-dpddup.json", "normal-lengkap");
    let body = serde_json::json!({"name": sd["fileName"], "text": sd["text"]}).to_string();
    let r = srv.jpost("dpddup/process", &body);
    pf.cek(
        r.status == 200,
        "DpdHost status 200",
        &format!("DpdHost status = {}", r.status),
    );
    let j = r.json();
    pf.cek(
        canon(&j["result"]) == canon(&sd["result"]),
        &format!(
            "DpdHost: hasil IDENTIK dengan golden ({} baris, {} ID double)",
            j["result"]["items"].as_array().map(|a| a.len()).unwrap_or(0),
            j["result"]["stats"]["dupIds"]
        ),
        "DpdHost: hasil beda dari golden",
    );

    println!("== 3. EXPDATE: hasil host identik golden (8 laporan) ==");
    let se = skenario("golden-expdate.json", "normal-lengkap");
    let r = srv.jpost("expdate/process", &se["inp"].to_string());
    pf.cek(
        r.status == 200,
        "ExpdateHost status 200",
        &format!("ExpdateHost status = {}", r.status),
    );
    let j = r.json();
    pf.cek(
        canon(&j["result"]) == canon(&se["result"]),
        "ExpdateHost: hasil IDENTIK dengan golden (8 laporan)",
        "ExpdateHost: hasil beda dari golden",
    );
    let golden_log: Vec<String> = se["log"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    let host_log: Vec<String> = j["log"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    pf.cek(
        host_log == golden_log,
        &format!("ExpdateHost: log identik ({} baris)", host_log.len()),
        "ExpdateHost: log beda dari golden",
    );

    println!("== 4. kontrak fallback: endpoint tak dikenal -> 404 (host lama) ==");
    // Jembatan JS memperlakukan 404 sebagai "host lama" dan balik null,
    // lalu lanjut ke mesin JS — host wajib membalas 404 untuk endpoint
    // yang tidak dikenalnya (bukan 500).
    let r = srv.jpost("fitur/masa-depan", "{}");
    pf.cek(
        r.status == 404,
        "endpoint tak dikenal -> 404 (kontrak fallback JS)",
        &format!("endpoint tak dikenal -> {} (harus 404)", r.status),
    );

    println!("== 5. error mesin diteruskan ke UI: kkso tanggal invalid ==");
    // test-bridge.js: throw e.message harus /Tanggal proses tidak valid/
    let body = r#"{"tanggal":"13/13/2025","mstx":[],"lpp":"","disp":""}"#;
    let r = srv.jpost("kkso/process", body);
    pf.cek(
        r.status == 400,
        "kkso tanggal invalid -> 400",
        &format!("kkso tgl invalid = {}", r.status),
    );
    let err = r.json()["error"].as_str().unwrap_or("").to_string();
    pf.cek(
        err.contains("Tanggal proses tidak valid"),
        &format!("Error mesin diteruskan ke UI: OK ({})", err),
        &format!("Error diteruskan GAGAL: {}", err),
    );

    assert!(pf.ringkas(), "ada uji jembatan yang gagal");
}
