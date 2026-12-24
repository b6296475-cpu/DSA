// kkso — mesin native FITUR KKSO (3 laporan: LINE00, LINEVIRTUAL, RESUME_VIR).
// Port 1:1 dari KKSOCORE.kksoRun (JavaScript, assets/index.html, v1.38-1.39),
// replikasi logika kkso.prg FoxPro DC G034. Keluaran dijaga identik dengan
// mesin JS lewat uji golden-vector tests/fixtures/golden-kkso.json yang
// dibangkitkan dari mesin JS ASLI di Node (tests/js/gen-golden.js).
//
// Pemanggil utama: POST /api/kkso/process (api.rs). Semantik FoxPro yang
// dijaga: SET EXACT OFF (prefix), potongan lebar field DBF, urutan TYPE_ITEM
// 677/679/680/691, kunci relasi pertama-menang, kopi FCP terakhir-menang.

use crate::jsutil::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/* ---------------- input ---------------- */

pub struct MstxFile {
    pub name: String,
    pub text: String,
    pub last_modified: Option<i64>,
}

/// MASTERDC / STOR: teks CSV atau byte DBF.
#[derive(Clone)]
pub enum TabSrc {
    Csv(String),
    Dbf(Vec<u8>),
}

pub struct KksoInput {
    pub tanggal: String,
    pub mstx: Vec<MstxFile>,
    pub lpp: String,
    pub disp: String,
    pub masterdc: TabSrc,
    pub stor: Option<TabSrc>,
    pub minor: Option<String>,
    pub item00: Option<String>,
    pub virtualz: Option<String>,
    /// tanggal HARI INI (YYYYMMDD) untuk validasi tanggal file MSTXHG;
    /// diisi api.rs dari waktu sistem, diisi tetap pada uji golden.
    pub today_ymd: String,
}

/// Galat mesin: pesan (sama dengan Error.message JS) + log terkumpul.
pub struct KksoError {
    pub message: String,
    pub log: Vec<String>,
}

struct Ctx {
    log: Vec<String>,
    notes: Vec<String>,
}

impl Ctx {
    fn warn_cols(&mut self, file: &str, header: &[String], spec: &[(&str, Option<usize>)]) {
        let miss: Vec<&str> = spec
            .iter()
            .filter(|(_, c)| c.is_none())
            .map(|(l, _)| *l)
            .collect();
        if miss.is_empty() {
            return;
        }
        let mut head = header.iter().take(15).cloned().collect::<Vec<String>>().join(",");
        if header.len() > 15 {
            head.push_str(",\u{2026}");
        }
        let msg = format!(
            "{} tidak punya kolom {} \u{2014} nilainya dianggap kosong/0. Header terbaca: {}.",
            file,
            miss.join(", "),
            head
        );
        self.notes.push(format!("PERINGATAN: {}", msg));
        self.log.push(format!("[PERINGATAN] {}", msg));
    }
    fn step(&mut self, label: &str) {
        self.log.push(label.to_string());
    }
}

/* ---------------- struktur baris ---------------- */

#[derive(Clone)]
#[allow(dead_code)] // DESC2/FRAC/LT dipetakan setia sesuai readMasterdc JS
struct MdcRow {
    prdcd: String,
    desc2: String,
    cat_cod: String,
    acost: f64,
    lcost: f64,
    frac: f64,
    lt: String,
}

struct StorRow {
    prdcd: String,
    qty: f64,
}

#[derive(Clone)]
pub struct So2Row {
    prdcd: String,
    frac: f64,
    cat_cod: String,
    acost: f64,
    dis: f64,
    ctndis: f64,
    stor: f64,
    ctnstor: f64,
    desc2: String,
    lt: String,
    ptag: String,
    lokasi: String,
    lpp: f64,
    ctnlpp: f64,
    plano: f64,
    ctnplano: f64,
    putpick: f64,
    ctnputpick: f64,
    selisih: f64,
    ctnselisih: f64,
    rupiah: f64,
    nkl: f64,
    r#type: String,
}

impl So2Row {
    fn to_value(&self) -> Value {
        json!({
            "PRDCD": self.prdcd, "FRAC": self.frac, "CAT_COD": self.cat_cod,
            "ACOST": self.acost, "DIS": self.dis, "CTNDIS": self.ctndis,
            "STOR": self.stor, "CTNSTOR": self.ctnstor, "DESC2": self.desc2,
            "LT": self.lt, "PTAG": self.ptag, "LOKASI": self.lokasi,
            "LPP": self.lpp, "CTNLPP": self.ctnlpp, "PLANO": self.plano,
            "CTNPLANO": self.ctnplano, "PUTPICK": self.putpick,
            "CTNPUTPICK": self.ctnputpick, "SELISIH": self.selisih,
            "CTNSELISIH": self.ctnselisih, "RUPIAH": self.rupiah, "NKL": self.nkl,
            "TYPE": self.r#type,
        })
    }
}

pub struct KksoReport {
    pub header: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub count: usize,
}

impl KksoReport {
    fn to_value(&self) -> Value {
        json!({
            "header": self.header,
            "rows": self.rows,
            "count": self.count,
        })
    }
}

pub struct KksoOutput {
    pub reports: Vec<(String, KksoReport)>,
    pub stats: Value,
    pub notes: Vec<String>,
    pub date_key: String,
    pub b: String,
    pub h: String,
    pub tx: String,
    pub so2: Vec<So2Row>,
    pub log: Vec<String>,
}

impl KksoOutput {
    pub fn to_value(&self) -> Value {
        let mut reports = serde_json::Map::new();
        for (name, rep) in &self.reports {
            reports.insert(name.clone(), rep.to_value());
        }
        json!({
            "reports": Value::Object(reports),
            "stats": self.stats,
            "notes": self.notes,
            "dateKey": self.date_key,
            "b": self.b, "h": self.h, "tx": self.tx,
            "so2": self.so2.iter().map(|r| r.to_value()).collect::<Vec<Value>>(),
        })
    }
}

/* ---------------- pembaca file khusus ---------------- */

fn read_masterdc(src: &TabSrc, ctx: &mut Ctx) -> Vec<MdcRow> {
    match src {
        TabSrc::Csv(text) => {
            let (header, rows) = csv_dict_kkso(text);
            let cp = find_col_kkso(&header, &["PRDCD", "PLU"]);
            let cd = find_col_kkso(&header, &["CAT_COD"]);
            let ca = find_col_kkso(&header, &["ACOST"]);
            let cl = find_col_kkso(&header, &["LCOST"]);
            let cf = find_col_kkso(&header, &["FRAC"]);
            let clt = find_col_kkso(&header, &["LT"]);
            ctx.warn_cols(
                "MASTERDC.CSV",
                &header,
                &[("PRDCD/PLU", cp), ("CAT_COD", cd), ("ACOST", ca), ("LCOST", cl)],
            );
            rows
                .iter()
                .map(|r| {
                    let g = |c: &Option<usize>, def: &str| -> String {
                        match c {
                            Some(i) => r
                                .get(&header[*i])
                                .cloned()
                                .unwrap_or_else(|| def.to_string()),
                            None => def.to_string(),
                        }
                    };
                    MdcRow {
                        prdcd: s_trim(&g(&cp, "")),
                        desc2: String::new(),
                        cat_cod: s_trim(&g(&cd, "")),
                        acost: to_num(&g(&ca, "0")),
                        lcost: to_num(&g(&cl, "0")),
                        frac: to_num(&g(&cf, "0")),
                        lt: s_trim(&g(&clt, "")),
                    }
                })
                .collect()
        }
        TabSrc::Dbf(buf) => {
            let t = parse_dbf(buf);
            let fnames: Vec<String> = t.fields.iter().map(|f| f.name.to_uppercase()).collect();
            ctx.warn_cols(
                "MASTERDC.DBF",
                &fnames,
                &[
                    ("PRDCD", Some(0).filter(|_| fnames.iter().any(|f| f == "PRDCD"))),
                    ("CAT_COD", Some(0).filter(|_| fnames.iter().any(|f| f == "CAT_COD"))),
                    ("ACOST", Some(0).filter(|_| fnames.iter().any(|f| f == "ACOST"))),
                    ("LCOST", Some(0).filter(|_| fnames.iter().any(|f| f == "LCOST"))),
                ],
            );
            t.records
                .iter()
                .map(|r| MdcRow {
                    prdcd: s_trim(&v_str(r.get("PRDCD"))),
                    desc2: s_trim(&v_str(r.get("DESC2"))),
                    cat_cod: s_trim(&v_str(r.get("CAT_COD"))),
                    acost: v_f64(r.get("ACOST").unwrap_or(&Value::Null)),
                    lcost: v_f64(r.get("LCOST").unwrap_or(&Value::Null)),
                    frac: v_f64(r.get("FRAC").unwrap_or(&Value::Null)),
                    lt: s_trim(&v_str(r.get("LT"))),
                })
                .collect()
        }
    }
}

fn v_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => js_num_string(n.as_f64().unwrap_or(0.0)),
        _ => String::new(),
    }
}

fn read_stor(src: &TabSrc, ctx: &mut Ctx) -> Vec<StorRow> {
    match src {
        TabSrc::Csv(text) => {
            let (header, rows) = csv_dict_kkso(text);
            let cp = find_col_kkso(&header, &["PRDCD", "PLU"]);
            let cq = find_col_kkso(&header, &["QTY", "QTY_IN_STORAGE"]);
            ctx.warn_cols("STOR.CSV", &header, &[("PRDCD/PLU", cp), ("QTY", cq)]);
            rows
                .iter()
                .map(|r| StorRow {
                    prdcd: s_trim(&match cp {
                        Some(i) => r.get(&header[i]).cloned().unwrap_or_default(),
                        None => String::new(),
                    }),
                    qty: to_num(&match cq {
                        Some(i) => r.get(&header[i]).cloned().unwrap_or_default(),
                        None => String::new(),
                    }),
                })
                .collect()
        }
        TabSrc::Dbf(buf) => {
            let t = parse_dbf(buf);
            let fnames: Vec<String> = t.fields.iter().map(|f| f.name.to_uppercase()).collect();
            ctx.warn_cols(
                "STOR.DBF",
                &fnames,
                &[
                    ("PRDCD", Some(0).filter(|_| fnames.iter().any(|f| f == "PRDCD"))),
                    ("QTY", Some(0).filter(|_| fnames.iter().any(|f| f == "QTY"))),
                ],
            );
            t.records
                .iter()
                .map(|r| StorRow {
                    prdcd: s_trim(&v_str(r.get("PRDCD"))),
                    qty: v_f64(r.get("QTY").unwrap_or(&Value::Null)),
                })
                .collect()
        }
    }
}

/* ---------------- mesin utama (port 1:1 kksoRun) ---------------- */

pub fn kkso_run(inp: &KksoInput) -> Result<KksoOutput, KksoError> {
    let mut ctx = Ctx { log: Vec::new(), notes: Vec::new() };
    let r = kkso_run_inner(inp, &mut ctx);
    match r {
        Ok(out) => {
            let mut out = out;
            out.log = std::mem::take(&mut ctx.log);
            out.notes = std::mem::take(&mut ctx.notes);
            Ok(out)
        }
        Err(msg) => Err(KksoError { message: msg, log: std::mem::take(&mut ctx.log) }),
    }
}

fn kkso_run_inner(inp: &KksoInput, ctx: &mut Ctx) -> Result<KksoOutput, String> {
    /* ---- tanggal ---- */
    let ptg: Vec<String> = js_trim(&inp.tanggal)
        .split('/')
        .map(|s| s.to_string())
        .collect();
    if ptg.len() != 3 {
        return Err("Tanggal proses harus format DD/MM/YYYY.".into());
    }
    let parse_int = |s: &str| -> Option<i64> {
        let t = js_trim(s);
        if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        t.parse().ok()
    };
    let (d, m, y) = match (parse_int(&ptg[0]), parse_int(&ptg[1]), parse_int(&ptg[2])) {
        (Some(d), Some(m), Some(y)) => (d, m, y),
        _ => {
            return Err(format!(
                "Tanggal proses tidak valid: {}",
                js_trim(&inp.tanggal)
            ))
        }
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(format!(
            "Tanggal proses tidak valid: {}",
            js_trim(&inp.tanggal)
        ));
    }
    let b = format!("{:02}", m);
    let h = format!("{:02}", d);
    let y_str = y.to_string();
    let tx = y_str.chars().rev().next().unwrap_or('0').to_string();
    let date_key = format!("{}{}{}", tx, b, h);

    let mut stats = serde_json::Map::new();
    stats.insert("tanggal".into(), json!(inp.tanggal.clone()));
    stats.insert("dateKey".into(), json!(date_key.clone()));

    /* ---- TAHAP 1: validasi MSTXHG ---- */
    let (td, tm, ty) = {
        let t = &inp.today_ymd;
        (
            t[6..8].parse::<i64>().unwrap_or(0),
            t[4..6].parse::<i64>().unwrap_or(0),
            t[0..4].parse::<i64>().unwrap_or(0),
        )
    };
    ctx.step(&format!("TAHAP 1: Validasi file MSTXHG{}*.CSV", b));
    let mut mstx_use: Vec<&MstxFile> = Vec::new();
    let mut mstx_wrong_date: Vec<String> = Vec::new();
    for f in &inp.mstx {
        let nm = f.name.to_uppercase();
        let mb = parse_mstxhg_month(&nm);
        let Some(m2) = mb else { continue };
        if m2 != b {
            continue;
        }
        mstx_use.push(f);
        if let Some(ms) = f.last_modified {
            if ms != 0 {
                let ymd = ms_to_ymd(ms);
                let fd = ymd[6..8].parse::<i64>().unwrap_or(0);
                let fm = ymd[4..6].parse::<i64>().unwrap_or(0);
                let fy = ymd[0..4].parse::<i64>().unwrap_or(0);
                if !(fd == td && fm == tm && fy == ty) {
                    mstx_wrong_date.push(format!(
                        "{} (tanggal file {:02}/{:02}/{})",
                        f.name, fd, fm, fy
                    ));
                }
            }
        }
    }
    mstx_use.sort_by(|a, c| a.name.to_uppercase().cmp(&c.name.to_uppercase()));
    if mstx_use.is_empty() {
        return Err(format!(
            "Tidak ada file MSTXHG{}*.CSV. HARAP UPDATE MSTXHG.CSV SESUAI TGL !!! (nama file: MSTXHG{}xx.CSV)",
            b, b
        ));
    }
    if !mstx_wrong_date.is_empty() {
        return Err(format!(
            "DATA {} \u{2014} HARAP UPDATE MSTXHG.CSV SESUAI TGL !!! (kkso.prg baris 64: IF XTG#DATE() -> file harus bertanggal HARI INI)",
            mstx_wrong_date.join("; ")
        ));
    }
    stats.insert("mstxFiles".into(), json!(mstx_use.len()));

    /* ---- TAHAP 2: import mutasi -> NKL ---- */
    ctx.step("TAHAP 2: Import mutasi G034 (RTYPE=Y) & agregasi NKL per PRDCD");
    struct MutRow {
        prdcd: String,
        qty: f64,
        file: String,
    }
    let mut mut_rows: Vec<MutRow> = Vec::new();
    let mut mut_bad_date = 0;
    let mut mut_file_count = 0usize;
    let tgl_dbf = format!("{}{}{}", y, b, h);
    for f in &mstx_use {
        let mut rows_this_file: Vec<MutRow> = Vec::new();
        let (header, rows) = csv_dict_kkso(&f.text);
        let h_gudang = find_col_kkso(&header, &["GUDANG"]);
        let c_r = find_col_kkso(&header, &["RTYPE"]);
        let c_t = find_col_kkso(&header, &["TOKO"]);
        let c_p = find_col_kkso(&header, &["PRDCD"]);
        let c_q = find_col_kkso(&header, &["QTY"]);
        let c_tg = find_col_kkso(&header, &["TANGGAL1"]);
        // kolom wajib: PRDCD, QTY, RTYPE, TOKO
        let mut mm_h: Vec<&str> = Vec::new();
        if c_p.is_none() {
            mm_h.push("PRDCD");
        }
        if c_q.is_none() {
            mm_h.push("QTY");
        }
        if c_r.is_none() {
            mm_h.push("RTYPE");
        }
        if c_t.is_none() {
            mm_h.push("TOKO");
        }
        if !mm_h.is_empty() {
            return Err(format!(
                "Kolom {} tidak ditemukan di {}. Header terbaca: {}",
                mm_h.join("/"),
                f.name,
                header.join(",")
            ));
        }
        let g = |r: &BTreeMap<String, String>, c: &Option<usize>| -> String {
            match c {
                Some(i) => r.get(&header[*i]).cloned().unwrap_or_default(),
                None => String::new(),
            }
        };
        for r in &rows {
            let gud = g(r, &h_gudang);
            if starts(&gud, "GUDANG") {
                continue;
            }
            let rtype = g(r, &c_r);
            if !starts(&s_trim(&rtype), "Y") {
                continue;
            }
            let toko = g(r, &c_t);
            if !starts(&s_trim(&toko), "G034") {
                continue;
            }
            let prd = ch(&s_trim(&g(r, &c_p)), 10);
            if prd.is_empty() {
                continue;
            }
            let qty = to_num(&g(r, &c_q));
            let t1 = g(r, &c_tg);
            let t1n = s_trim(&t1).replace('/', "");
            let t1ymd = if t1n.len() == 8 {
                format!("{}{}{}", &t1n[4..8], &t1n[0..2], &t1n[2..4])
            } else {
                t1n.clone()
            };
            if !t1ymd.is_empty() && t1ymd != tgl_dbf {
                mut_bad_date += 1;
            }
            rows_this_file.push(MutRow { prdcd: prd, qty, file: f.name.clone() });
        }
        mut_rows = rows_this_file; // file TERAKHIR menimpa (COPY TO FCP sama)
        mut_file_count += 1;
    }
    if mut_file_count > 1 {
        let first = mut_rows.first().map(|r| r.file.clone()).unwrap_or_else(|| "?".into());
        ctx.notes.push(format!(
            "{} file MSTXHG{}*.CSV diunggah \u{2014} sesuai kkso.prg (COPY TO FCP yang sama tiap iterasi), hanya file TERAKHIR ({}) yang menjadi sumber NKL.",
            mstx_use.len(), b, first
        ));
    }
    let mut nkl_map: HashMap<String, f64> = HashMap::new();
    for r in &mut_rows {
        *nkl_map.entry(r.prdcd.clone()).or_insert(0.0) += r.qty;
    }
    let nkl_rows: BTreeMap<String, f64> = nkl_map
        .iter()
        .map(|(k, v)| (k.clone(), rd_kkso(*v, 3)))
        .collect();
    stats.insert("mutRows".into(), json!(mut_rows.len()));
    stats.insert("nklPlu".into(), json!(nkl_rows.len()));
    if mut_bad_date > 0 {
        ctx.notes.push(format!(
            "{} baris mutasi bertanggal beda dari tanggal proses (tetap diproses).",
            mut_bad_date
        ));
    }

    /* ---- TAHAP 3a: SO dari LPP ---- */
    ctx.step("TAHAP 3a: SO dari LPP.CSV");
    let (lpp_h, lpp_rows) = csv_dict_kkso(&inp.lpp);
    let c_lpp = find_col_kkso(&lpp_h, &["PLU", "PRDCD"]);
    let c_lpp_d = find_col_kkso(&lpp_h, &["DESC2"]);
    let c_lpp_t = find_col_kkso(&lpp_h, &["PTAG"]);
    let c_lpp_q = find_col_kkso(&lpp_h, &["QTY_LPP", "LPP"]);
    let c_lpp_p = find_col_kkso(&lpp_h, &["QTY_PLANO", "PLANO"]);
    let c_lpp_pp = find_col_kkso(&lpp_h, &["PUTPICK"]);
    let c_lpp_s = find_col_kkso(&lpp_h, &["SELISIH"]);
    if c_lpp.is_none() {
        return Err(format!(
            "LPP.CSV: kolom PLU tidak ditemukan. Header: {}",
            lpp_h.join(",")
        ));
    }
    ctx.warn_cols(
        "LPP.CSV",
        &lpp_h,
        &[
            ("QTY_LPP/LPP", c_lpp_q),
            ("QTY_PLANO/PLANO", c_lpp_p),
            ("SELISIH", c_lpp_s),
            ("PTAG", c_lpp_t),
        ],
    );
    struct SoRow {
        prdcd: String,
        desc2: String,
        ptag: String,
        lpp: f64,
        plano: f64,
        putpick: f64,
        selisih: f64,
    }
    let lg = |r: &BTreeMap<String, String>, c: &Option<usize>| -> String {
        match c {
            Some(i) => r.get(&lpp_h[*i]).cloned().unwrap_or_default(),
            None => String::new(),
        }
    };
    let mut so: Vec<SoRow> = Vec::new();
    for r in &lpp_rows {
        let prd2 = s_trim(&lg(r, &c_lpp));
        if prd2.is_empty() || prd2 == "PLU" {
            continue;
        }
        so.push(SoRow {
            prdcd: ch(&prd2, 8),
            desc2: ch(&s_trim(&lg(r, &c_lpp_d)), 32),
            ptag: ch(&s_trim(&lg(r, &c_lpp_t)), 2),
            lpp: r0(to_num(&lg(r, &c_lpp_q))),
            plano: r0(to_num(&lg(r, &c_lpp_p))),
            putpick: r0(to_num(&lg(r, &c_lpp_pp))),
            selisih: r0(to_num(&lg(r, &c_lpp_s))),
        });
    }
    stats.insert("soRows".into(), json!(so.len()));
    if so.is_empty() {
        return Err("LPP.CSF kosong / tidak ada baris produk valid.".into());
    }

    /* ---- TAHAP 3b: DISPLAY dari DISP ---- */
    ctx.step("TAHAP 3b: DISPLAY dari DISP.CSV (lokasi rak)");
    let (disp_h, disp_rows) = csv_dict_kkso(&inp.disp);
    let c_dl = find_col_kkso(&disp_h, &["LINE"]);
    let c_dr = find_col_kkso(&disp_h, &["RAK"]);
    let c_ds = find_col_kkso(&disp_h, &["SHELF"]);
    let c_dc = find_col_kkso(&disp_h, &["CELL"]);
    let c_dsc = find_col_kkso(&disp_h, &["SUBCELL"]);
    let c_dp = find_col_kkso(&disp_h, &["PLU", "PRDCD"]);
    let c_dq = find_col_kkso(&disp_h, &["QTY"]);
    if c_dp.is_none() || c_dq.is_none() {
        return Err(format!(
            "DISP.CSV: kolom PLU/QTY tidak ditemukan. Header: {}",
            disp_h.join(",")
        ));
    }
    ctx.warn_cols(
        "DISP.CSV",
        &disp_h,
        &[
            ("LINE", c_dl),
            ("RAK", c_dr),
            ("SHELF", c_ds),
            ("CELL", c_dc),
            ("SUBCELL", c_dsc),
        ],
    );
    struct DispRow {
        prdcd: String,
        lokasi: String,
        qty: f64,
    }
    let dg = |r: &BTreeMap<String, String>, c: &Option<usize>| -> String {
        match c {
            Some(i) => r.get(&disp_h[*i]).cloned().unwrap_or_default(),
            None => String::new(),
        }
    };
    let mut display: Vec<DispRow> = Vec::new();
    for r in &disp_rows {
        let prd3 = s_trim(&dg(r, &c_dp));
        if prd3.is_empty() || prd3 == "PLU" {
            continue;
        }
        let lok = format!(
            "{}.{}.{}.{}.{}",
            ch(&s_trim(&dg(r, &c_dl)), 2),
            ch(&s_trim(&dg(r, &c_dr)), 2),
            ch(&s_trim(&dg(r, &c_ds)), 2),
            ch(&s_trim(&dg(r, &c_dc)), 3),
            ch(&s_trim(&dg(r, &c_dsc)), 2)
        );
        display.push(DispRow {
            prdcd: ch(&prd3, 8),
            lokasi: ch(&lok, 15),
            qty: r0(to_num(&dg(r, &c_dq))),
        });
    }
    stats.insert("displayRows".into(), json!(display.len()));

    /* ---- TAHAP 3c: MASTERDC ---- */
    ctx.step("TAHAP 3c: MASTERDC (ACOST, CAT_COD, FRAC, LCOST)");
    let mdc = read_masterdc(&inp.masterdc, ctx);
    stats.insert("masterdcRows".into(), json!(mdc.len()));
    let mdc_map: HashMap<String, &MdcRow> = index_by_view(&mdc, |x| s_trim(&x.prdcd));
    if mdc.is_empty() {
        return Err("MASTERDC kosong / tidak terbaca.".into());
    }

    /* ---- TAHAP 3d: STOR opsional ---- */
    ctx.step("TAHAP 3d: STOR (qty storage) \u{2014} opsional");
    let stor_rows_owned: Vec<StorRow> = match &inp.stor {
        Some(src) => read_stor(src, ctx),
        None => Vec::new(),
    };
    let stor_map: HashMap<String, &StorRow> = index_by_view(&stor_rows_owned, |x| s_trim(&x.prdcd));
    if inp.stor.is_some() {
        stats.insert("storRows".into(), json!(stor_rows_owned.len()));
        ctx.notes.push(format!(
            "STOR: {} baris diunggah (sumber lama D:\\KKSO\\STOR.DBF tidak di-rebuild oleh kkso.prg baru).",
            stor_rows_owned.len()
        ));
    } else {
        stats.insert("storRows".into(), json!(0));
        ctx.notes
            .push("STOR.DBF tidak diunggah \u{2014} kolom STOR = 0 (di FoxPro dari STOR.DBF lama).".into());
    }

    /* ---- TAHAP 3e: gabung SO2 + salinan LINE00 awal ---- */
    ctx.step("TAHAP 3e: Gabung SO2 (5 sumber) + salinan LINE00 awal");
    let disp_map: HashMap<String, &DispRow> = index_by_view(&display, |x| x.prdcd.clone());
    let mut so2: Vec<So2Row> = so
        .iter()
        .map(|r4| {
            let dd = disp_map.get(&r4.prdcd);
            let md = mdc_map.get(&r4.prdcd);
            let sv = stor_map.get(&r4.prdcd);
            So2Row {
                prdcd: r4.prdcd.clone(),
                frac: 0.0,
                cat_cod: md.map(|x| ch(&s_trim(&x.cat_cod), 8)).unwrap_or_default(),
                acost: md.map(|x| r0(x.acost)).unwrap_or(0.0),
                dis: dd.map(|x| x.qty).unwrap_or(0.0),
                ctndis: 0.0,
                stor: sv.map(|x| r0(x.qty)).unwrap_or(0.0),
                ctnstor: 0.0,
                desc2: r4.desc2.clone(),
                lt: dd.map(|x| ch(&x.lokasi, 2)).unwrap_or_default(),
                ptag: r4.ptag.clone(),
                lokasi: dd.map(|x| x.lokasi.clone()).unwrap_or_default(),
                lpp: r4.lpp,
                ctnlpp: 0.0,
                plano: r4.plano,
                ctnplano: 0.0,
                putpick: r4.putpick,
                ctnputpick: 0.0,
                selisih: r4.selisih,
                ctnselisih: 0.0,
                rupiah: 0.0,
                nkl: 0.0,
                r#type: String::new(),
            }
        })
        .collect();
    let line00_all: Vec<So2Row> = so2.clone();
    stats.insert("so2Rows".into(), json!(so2.len()));

    /* ---- TAHAP 3f: hapus LT 00/99/blank, join NKL, RUPIAH ---- */
    ctx.step("TAHAP 3f: SO2 \u{2014} hapus LT 00/99/blank, join NKL, RUPIAH");
    so2.retain(|r| r.lt != "00" && r.lt != "99" && !r.lt.is_empty());
    let nkl_idx: HashMap<String, f64> = nkl_rows.iter().map(|(k, v)| (k.clone(), *v)).collect();
    for r in so2.iter_mut() {
        if let Some(nk) = nkl_idx.get(&r.prdcd) {
            r.nkl = r0(*nk);
        }
        let lc = mdc_map.get(&r.prdcd).map(|x| to_num(&js_num_string(x.lcost))).unwrap_or(0.0);
        r.rupiah = r0(lc * r.selisih);
    }
    stats.insert("so2RowsAktif".into(), json!(so2.len()));

    /* ---- TAHAP 4: TYPE >5 JT ---- */
    ctx.step("TAHAP 4: Penanda TYPE >5 JT (|RUPIAH|>100.000)");
    for r in so2.iter_mut() {
        if r.rupiah > 100000.0 || r.rupiah < -100000.0 {
            r.r#type = ">5 JT".into();
        }
    }
    stats.insert(
        "typeRow".into(),
        json!(so2.iter().filter(|r| r.r#type == ">5 JT").count()),
    );

    /* ---- TAHAP 5: DELETE LPP=0 & PLANO=0 ---- */
    ctx.step("TAHAP 5: DELETE SO2 LPP=0 & PLANO=0 (kkso.prg baris 306-307)");
    let so2_before = so2.len();
    so2.retain(|r| !(r.lpp == 0.0 && r.plano == 0.0));
    stats.insert("so2DelLppPlano".into(), json!(so2_before - so2.len()));

    /* ---- TAHAP 9: LINE00 ---- */
    ctx.step("TAHAP 9: LINE00 (TDKPICK) \u{2014} MINOR.CSV & ITEM00.CSV");
    let mut minor_map: HashMap<String, (String, String)> = HashMap::new(); // PRDCD -> TYPE_RAK
    if let Some(text) = &inp.minor {
        let (hn, rows) = csv_dict_kkso(text);
        let c_np = find_col_kkso(&hn, &["PLU", "PRDCD"]);
        let c_nt = find_col_kkso(&hn, &["TYPE_RAK"]);
        ctx.warn_cols("MINOR.CSV", &hn, &[("PLU", c_np), ("TYPE_RAK", c_nt)]);
        let mut mn_rows: Vec<(String, String)> = Vec::new();
        for r in &rows {
            let prd = match c_np {
                Some(i) => ch(&s_trim(&r.get(&hn[i]).cloned().unwrap_or_default()), 8),
                None => String::new(),
            };
            let tr = match c_nt {
                Some(i) => ch(&s_trim(&r.get(&hn[i]).cloned().unwrap_or_default()), 50),
                None => String::new(),
            };
            mn_rows.push((prd, tr));
        }
        let mn_count = mn_rows.len();
        for (prd, tr) in mn_rows {
            let key = prd.clone();
            minor_map.entry(key).or_insert((prd, tr));
        }
        stats.insert("minorRows".into(), json!(mn_count));
    }
    let mut item_map: HashMap<String, String> = HashMap::new(); // PRDCD -> KET
    if let Some(text) = &inp.item00 {
        let (hi, rows) = csv_dict_kkso(text);
        let c_ip = find_col_kkso(&hi, &["PLU", "PRDCD"]);
        let c_ik = find_col_kkso(&hi, &["KET", "KETERANGAN"]);
        ctx.warn_cols("ITEM00.CSV", &hi, &[("PLU", c_ip), ("KET/KETERANGAN", c_ik)]);
        let mut it_rows: Vec<(String, String)> = Vec::new();
        for r in &rows {
            let prd = match c_ip {
                Some(i) => ch(&s_trim(&r.get(&hi[i]).cloned().unwrap_or_default()), 8),
                None => String::new(),
            };
            let ket = match c_ik {
                Some(i) => ch(&s_trim(&r.get(&hi[i]).cloned().unwrap_or_default()), 15),
                None => String::new(),
            };
            it_rows.push((prd, ket));
        }
        let it_count = it_rows.len();
        for (prd, ket) in it_rows {
            item_map.entry(prd).or_insert(ket);
        }
        stats.insert("item00Rows".into(), json!(it_count));
    }
    const NAKTIF_LIST: [&str; 12] = ["00", "99", "", "90", "91", "92", "93", "94", "95", "96", "97", "98"];
    let mut l00_rows: Vec<Vec<Value>> = Vec::new();
    for l in &line00_all {
        let mn2 = minor_map.get(&l.prdcd);
        let ket_lt = match mn2 {
            Some((_, tr)) => ch(tr, 10),
            None => {
                if NAKTIF_LIST.contains(&l.lt.as_str()) {
                    "NAKTIF".to_string()
                } else {
                    "AKTIF".to_string()
                }
            }
        };
        let pt = l.ptag.clone();
        let kettag = if starts(&pt, "R") || starts(&pt, "N") || starts(&pt, "F") {
            "NON AKTIF"
        } else {
            "AKTIF"
        };
        let ketorder = if starts(&pt, "E")
            || starts(&pt, "D")
            || starts(&pt, "S")
            || starts(&pt, "L")
            || pt.is_empty()
        {
            "AKTIF"
        } else {
            "NON EDSL"
        };
        let cat0 = l.cat_cod.chars().next().unwrap_or_default().to_string();
        let mut type_item = if cat0.as_str() != "4" { "DRY" } else { "" }.to_string();
        if l.prdcd == "20038946" {
            type_item = "KONTAINER".into();
        }
        if cat0.as_str() == "4" {
            type_item = "NON DRY".into();
        }
        if l.prdcd == "20096065" {
            type_item = "NON DRY".into();
        }
        let mut ket = item_map.get(&l.prdcd).cloned().unwrap_or_default();
        if ket.is_empty() {
            ket = "DCI".into();
        }
        let rupiah_lpp = r0(l.acost * l.lpp);
        if starts(&ket_lt, "TDKPICK")
            && l.lpp > 0.0
            && starts(kettag, "AKTIF")
            && starts(&type_item, "DRY")
        {
            l00_rows.push(vec![
                json!(l.prdcd),
                json!(l.desc2),
                json!(l.lt),
                json!(l.lokasi),
                json!(l.ptag),
                json!(l.lpp),
                json!(l.plano),
                json!(l.putpick),
                json!(rupiah_lpp),
                json!(ket_lt),
                json!(type_item),
                json!(ketorder),
                json!(ket),
            ]);
        }
    }
    let mut reports: Vec<(String, KksoReport)> = Vec::new();
    reports.push((
        "LINE00".into(),
        KksoReport {
            header: ["PRDCD", "DESC2", "LT", "LOKASI", "PTAG", "LPP", "PLANO", "PUTPICK", "RUPIAH", "KET_LT", "TYPE_ITEM", "KET_ORDER", "KETERANGAN"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            count: l00_rows.len(),
            rows: l00_rows,
        },
    ));
    if inp.minor.is_none() {
        ctx.notes.push(
            "MINOR.CSV tidak diunggah \u{2014} KET_LT hanya AKTIF/NAKTIF, laporan LINE00 (TDKPICK) kemungkinan kosong.".into(),
        );
    }

    /* ---- TAHAP 10: VIRTUAL ---- */
    ctx.step("TAHAP 10: LINEVIRTUAL & RESUME_VIR (VIRTUAL.CSV)");
    if let Some(text) = &inp.virtualz {
        let (hv, rows) = csv_dict_kkso(text);
        let mut c_vl = find_col_kkso(&hv, &["LOKASI"]);
        if c_vl.is_none() {
            c_vl = Some(0);
        }
        let mut v_set: BTreeSet<String> = BTreeSet::new();
        for r in &rows {
            let vl = ch(
                &s_trim(&match c_vl {
                    Some(i) => r.get(&hv[i]).cloned().unwrap_or_default(),
                    None => String::new(),
                }),
                15,
            );
            if !vl.is_empty() && !starts(&vl, "TABLOK") {
                v_set.insert(vl);
            }
        }
        stats.insert("virtualLok".into(), json!(v_set.len()));
        let vrtl: Vec<&So2Row> = so2
            .iter()
            .filter(|r| v_set.contains(&r.lokasi) && r.lpp > 0.0)
            .collect();
        reports.push((
            "LINEVIRTUAL".into(),
            KksoReport {
                header: ["PRDCD", "DIS", "STOR", "DESC2", "PTAG", "LT", "LOKASI", "LPP", "PLANO", "PUTPICK", "SELISIH", "RUPIAH", "NKL", "TYPE"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
                count: vrtl.len(),
                rows: vrtl
                    .iter()
                    .map(|r| {
                        vec![
                            json!(r.prdcd), json!(r.dis), json!(r.stor), json!(r.desc2),
                            json!(r.ptag), json!(r.lt), json!(r.lokasi), json!(r.lpp),
                            json!(r.plano), json!(r.putpick), json!(r.selisih),
                            json!(r.rupiah), json!(r.nkl), json!(r.r#type),
                        ]
                    })
                    .collect(),
            },
        ));
        let mut lt_map: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for v2 in &vrtl {
            let lt2 = ch(&v2.lokasi, 2);
            let ptd = s_trim(&v2.ptag);
            let act = if ptd.is_empty() || ["E", "D", "S", "L"].contains(&ptd.as_str()) {
                "AKTIF"
            } else {
                "TDK"
            };
            let e = lt_map.entry(lt2).or_insert((0, 0));
            if act == "AKTIF" {
                e.0 += 1;
            } else {
                e.1 += 1;
            }
        }
        reports.push((
            "RESUME_VIR".into(),
            KksoReport {
                header: ["LT", "TAG_AKTF", "TDK_AKTF"].iter().map(|s| s.to_string()).collect(),
                count: lt_map.len(),
                rows: lt_map
                    .iter()
                    .map(|(lt, (a, t))| vec![json!(lt), json!(a), json!(t)])
                    .collect(),
            },
        ));
    } else {
        ctx.notes
            .push("VIRTUAL.CSV tidak diunggah \u{2014} LINEVIRTUAL & RESUME_VIR dilewati.".into());
    }

    ctx.step(&format!(
        "SELESAI: {} laporan dihasilkan (LINE00, LINEVIRTUAL, RESUME_VIR)",
        reports.len()
    ));

    Ok(KksoOutput {
        reports,
        stats: Value::Object(stats),
        notes: Vec::new(), // diisi oleh pemanggil dari ctx
        date_key,
        b,
        h,
        tx,
        so2,
        log: Vec::new(),
    })
}

fn parse_mstxhg_month(nm_upper: &str) -> Option<String> {
    let rest = nm_upper.strip_prefix("MSTXHG")?;
    let two: String = rest.chars().take(2).collect();
    if two.len() == 2 && two.chars().all(|c| c.is_ascii_digit()) {
        Some(two)
    } else {
        None
    }
}

/// indexBy JS sebagai peta indeks (kunci pertama menang).
fn index_by_view<T>(list: &[T], key: impl Fn(&T) -> String) -> HashMap<String, &T> {
    let mut m: HashMap<String, &T> = HashMap::new();
    for x in list {
        let k = key(x);
        if !k.is_empty() {
            m.entry(k).or_insert(x);
        }
    }
    m
}

/* ---------------- pembaca input dari JSON (endpoint & uji golden) ---------------- */

pub fn input_from_value(v: &Value, today_ymd: &str) -> Result<KksoInput, String> {
    let s = |p: &str| -> String { v[p].as_str().unwrap_or("").to_string() };
    let mut mstx: Vec<MstxFile> = Vec::new();
    if let Some(arr) = v["mstx"].as_array() {
        for f in arr {
            mstx.push(MstxFile {
                name: f["name"].as_str().unwrap_or("").to_string(),
                text: f["text"].as_str().unwrap_or("").to_string(),
                last_modified: f["lastModified"].as_i64(),
            });
        }
    }
    let tab = |p: &str| -> Result<Option<TabSrc>, String> {
        let t = match v.get(p) {
            Some(t) => t,
            None => return Ok(None),
        };
        if t.is_null() {
            return Ok(None);
        }
        let kind = t["kind"].as_str().unwrap_or("");
        if kind == "dbf" {
            let b64 = t["b64"].as_str().unwrap_or("");
            let bytes = b64_decode(b64)
                .ok_or_else(|| format!("{} DBF tidak terbaca (base64)", p))?;
            Ok(Some(TabSrc::Dbf(bytes)))
        } else {
            Ok(Some(TabSrc::Csv(t["text"].as_str().unwrap_or("").to_string())))
        }
    };
    Ok(KksoInput {
        tanggal: s("tanggal"),
        mstx,
        lpp: s("lpp"),
        disp: s("disp"),
        masterdc: tab("masterdc")?.unwrap_or(TabSrc::Csv(String::new())),
        stor: tab("stor")?,
        minor: v["minor"].as_str().map(|x| x.to_string()),
        item00: v["item00"].as_str().map(|x| x.to_string()),
        virtualz: v["virtual"].as_str().map(|x| x.to_string()),
        today_ymd: today_ymd.to_string(),
    })
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out: Vec<u8> = Vec::with_capacity(s.len() / 4 * 3);
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    for c in s.bytes() {
        if c == b'=' || c == b'\n' || c == b'\r' {
            continue;
        }
        let v = TBL.iter().position(|&t| t == c)? as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn golden_dir() -> String {
        format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn test_golden_kkso() {
        let path = format!("{}/golden-kkso.json", golden_dir());
        let data = std::fs::read_to_string(&path).expect("fixture golden-kkso.json harus ada");
        let scenarios: Vec<Value> = serde_json::from_str(&data).unwrap();
        assert!(scenarios.len() >= 6, "minimal 6 skenario golden kkso");
        for sc in &scenarios {
            let name = sc["name"].as_str().unwrap_or("(tanpa nama)");
            let today = "20251124"; // tetap — fixture tidak memakai tanggal file
            let inp = input_from_value(&sc["inp"], today).expect("input golden harus valid");
            match kkso_run(&inp) {
                Ok(out) => {
                    let got = out.to_value();
                    // catatan & log diisi terpisah oleh pemanggil nyata
                    let want = &sc["result"];
                    assert_eq!(
                        canon_json(&got),
                        canon_json(want),
                        "skenario {}: hasil mesin beda dari golden",
                        name
                    );
                    let golden_log: Vec<String> = sc["log"]
                        .as_array()
                        .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
                        .unwrap_or_default();
                    assert_eq!(out.log, golden_log, "skenario {}: log beda", name);
                }
                Err(e) => {
                    let want_err = sc["error"].as_str().unwrap_or("(tanpa error)");
                    assert_eq!(e.message, want_err, "skenario {}: pesan error beda", name);
                    let golden_log: Vec<String> = sc["log"]
                        .as_array()
                        .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
                        .unwrap_or_default();
                    assert_eq!(e.log, golden_log, "skenario {}: log error beda", name);
                }
            }
        }
    }

    #[test]
    fn test_parse_mstxhg_month() {
        assert_eq!(parse_mstxhg_month("MSTXHG11AB.CSV"), Some("11".into()));
        assert_eq!(parse_mstxhg_month("MSTXHG9X.CSV"), None);
        assert_eq!(parse_mstxhg_month("LAIN.CSV"), None);
    }
}
