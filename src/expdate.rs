// expdate — mesin native FITUR EXPDATE (port expdate.prg FoxPro).
// Port 1:1 dari EXPDATECORE.expRun (JavaScript, assets/index.html v1.62):
// umur exp STORAGE & DISPLAY — 8 laporan HASIL (EXPSTORAGE, EXPDISPLAY,
// REXPDATE, RDISEXPDATE, RM, EXPRM, FIFO, FOKUS_TDKFIFO). Keluaran dijaga
// identik dengan mesin JS lewat uji golden-vector
// tests/fixtures/golden-expdate.json (dibangkitkan mesin JS asli di Node).
//
// Pemanggil utama: POST /api/expdate/process (api.rs). Semantik FoxPro yang
// dijaga: SET EXACT OFF (prefix), APPEND DELIMITED per POSISI kolom, potong
// lebar field C(n), pembulatan field N, kunci relasi pertama-menang,
// SQL MIN(EXP_DATE) (tanggal kosong = terkecil).

use crate::jsutil::*;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

pub struct MdcRec {
    pub prdcd: String,
    pub kdsb: String,
    pub frac: f64,
    pub cat_cod: String,
}

pub struct ExpInput {
    pub tanggal: String,
    pub lpp: String,
    pub umur: String,
    pub storage: String,
    pub disp: String,
    pub masterdc: Vec<MdcRec>,
    pub pspq: Option<Vec<(String, String)>>,
    pub rm: Option<String>,
    pub fokus: Option<String>,
}

pub struct ExpError {
    pub message: String,
    pub log: Vec<String>,
}

pub struct ExpReport {
    pub header: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub count: usize,
}

impl ExpReport {
    fn to_value(&self) -> Value {
        json!({
            "header": self.header,
            "rows": self.rows,
            "count": self.count,
        })
    }
}

pub struct ExpOutput {
    pub reports: Vec<(String, ExpReport)>,
    pub stats: Value,
    pub notes: Vec<String>,
    pub log: Vec<String>,
}

impl ExpOutput {
    pub fn to_value(&self) -> Value {
        let mut reports = serde_json::Map::new();
        for (name, rep) in &self.reports {
            reports.insert(name.clone(), rep.to_value());
        }
        json!({
            "reports": Value::Object(reports),
            "stats": self.stats,
            "notes": self.notes,
        })
    }
}

/* PSPQ bawaan (v1.62) — peta LT -> ZONA */
const PSPQ_DEFAULT: [(&str, &str); 54] = [
    ("01", "01"), ("02", "01"), ("03", "01"), ("04", "01"), ("05", "13"),
    ("06", "13"), ("07", "13"), ("08", "13"), ("09", "02"), ("10", "02"),
    ("11", "14"), ("12", "14"), ("19", "03"), ("20", "03"), ("21", "03"),
    ("22", "03"), ("23", "15"), ("24", "15"), ("25", "15"), ("26", "15"),
    ("30", "05"), ("31", "05"), ("32", "05"), ("33", "05"), ("AA", "08"),
    ("AB", "08"), ("AC", "08"), ("AD", "08"), ("AE", "16"), ("AF", "16"),
    ("AG", "16"), ("AH", "16"), ("AI", "07"), ("AJ", "07"), ("AK", "07"),
    ("AL", "07"), ("AM", "06"), ("AN", "06"), ("AO", "06"), ("AP", "06"),
    ("BA", "10"), ("BB", "10"), ("BC", "10"), ("BD", "10"), ("BE", "10"),
    ("BF", "10"), ("BG", "10"), ("BH", "11"), ("BI", "11"), ("BJ", "11"),
    ("34", "18"), ("35", "18"), ("00", "NR"), ("99", "NR"),
];

const COLS_EXP: [&str; 12] = ["PRDCD", "NAMA", "LOKASI", "QTY", "KDSB", "CTN", "EXP_DATE", "ED_STORAGE", "UMUR_EXIST", "TPAJANG", "KETERANGAN", "PENJELASAN"];
const COLS_RM: [&str; 21] = ["PRDCD", "NAMA", "LPP", "ZONA", "LT", "TIPE", "LOKASI", "QTY", "KDSB", "FRAC", "CTN", "EXP_DATE", "ED_STORAGE", "UMUR_EXIST", "TPAJANG", "PERSN", "KETERANGAN", "PENJELASAN", "ITEM", "CAT_COD", "KATEGORI"];
const COLS_FIFO: [&str; 21] = ["PRDCD", "NAMA", "LPP", "ZONA", "LT", "TIPE", "LOKASI", "QTY", "QST", "KDSB", "FRAC", "CTN", "EXP_DATE", "EXP_MIN", "LOKST", "ED_STORAGE", "UMUR_EXIST", "TPAJANG", "PERSN", "KET", "ITEM"];
const COLS_RES: [&str; 8] = ["ZONA", "EXPIRED", "MINUMUR", "MAXUMUR", "NORMAL", "NOTPAJANG", "TDKUMUR", "NOWAJAR"];
const RES_KET: [&str; 7] = ["EXPIRED", "Mendekati Exp", "Di atas Umur Produck", "Normal", "Tidak ada Turun Pajang", "Tidak ada Umur Produck", "Tidak Wajar"];

fn is_dec2(c: &str) -> bool {
    matches!(c, "CTN" | "ED_STORAGE" | "UMUR_EXIST" | "TPAJANG" | "PERSN")
}
fn is_date(c: &str) -> bool {
    matches!(c, "EXP_DATE" | "EXP_MIN")
}

/* ---------------- baris ST (gabungan DISPLAY + STORAGE) ---------------- */

#[derive(Clone)]
struct StRow {
    prdcd: String,
    nama: String,
    tipe: String,
    lokasi: String,
    qty: f64,
    exp_date: String, // YYYYMMDD atau ""
    lt: String,
    lpp: f64,
    kdsb: String,
    frac: f64,
    cat_cod: String,
    ctn: f64,
    ed_storage: f64,
    zona: String,
    umur_exist: f64,
    tpajang: f64,
    persn: f64,
    kategori: String,
    keterangan: String,
    penjelasan: String,
    item: f64,
    // khusus FIFO
    exp_min: String,
    qst: f64,
    lokst: String,
    ket: String,
}

impl Default for StRow {
    fn default() -> Self {
        StRow {
            prdcd: String::new(),
            nama: String::new(),
            tipe: String::new(),
            lokasi: String::new(),
            qty: 0.0,
            exp_date: String::new(),
            lt: String::new(),
            lpp: 0.0,
            kdsb: String::new(),
            frac: 0.0,
            cat_cod: String::new(),
            ctn: 0.0,
            ed_storage: 0.0,
            zona: String::new(),
            umur_exist: 0.0,
            tpajang: 0.0,
            persn: 0.0,
            kategori: String::new(),
            keterangan: String::new(),
            penjelasan: String::new(),
            item: 0.0,
            exp_min: String::new(),
            qst: 0.0,
            lokst: String::new(),
            ket: String::new(),
        }
    }
}

impl StRow {
    /// sel laporan — persis cell() JS: tanggal, toFixed(2), String(angka), rtrim.
    fn cell(&self, c: &str) -> Value {
        let v: Value = match c {
            "PRDCD" => json!(self.prdcd),
            "NAMA" => json!(self.nama),
            "LOKASI" => json!(self.lokasi),
            "QTY" => json!(self.qty),
            "KDSB" => json!(self.kdsb),
            "CTN" => json!(self.ctn),
            "EXP_DATE" => json!(self.exp_date),
            "EXP_MIN" => json!(self.exp_min),
            "LOKST" => json!(self.lokst),
            "ED_STORAGE" => json!(self.ed_storage),
            "UMUR_EXIST" => json!(self.umur_exist),
            "TPAJANG" => json!(self.tpajang),
            "PERSN" => json!(self.persn),
            "KETERANGAN" => json!(self.keterangan),
            "PENJELASAN" => json!(self.penjelasan),
            "LPP" => json!(self.lpp),
            "ZONA" => json!(self.zona),
            "LT" => json!(self.lt),
            "TIPE" => json!(self.tipe),
            "FRAC" => json!(self.frac),
            "ITEM" => json!(self.item),
            "CAT_COD" => json!(self.cat_cod),
            "KATEGORI" => json!(self.kategori),
            "QST" => json!(self.qst),
            "KET" => json!(self.ket),
            _ => json!(""),
        };
        match &v {
            Value::Number(n) => {
                let f = n.as_f64().unwrap_or(0.0);
                if is_date(c) {
                    json!("") // tanggal selalu string, bukan angka
                } else if is_dec2(c) {
                    json!(js_tofix(f, 2))
                } else {
                    json!(js_num_string(f))
                }
            }
            Value::String(s) => {
                if is_date(c) {
                    json!(fmt_date(s))
                } else {
                    json!(js_rtrim(s))
                }
            }
            _ => v,
        }
    }
}

/* ---------------- tahap impor ---------------- */

fn col(r: &Vec<String>, i: usize) -> String {
    r.get(i).cloned().unwrap_or_default()
}

fn import_so(rows: &[Vec<String>]) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for r in rows {
        let prd = ch(&col(r, 3), 8);
        if blank_key(&prd) || starts(&prd, "PLU") {
            continue;
        }
        out.push((prd, rd_exp(val(&col(r, 6)), 0)));
    }
    out
}

fn type_of(s: &str, width: usize, word: &str, lens: &[usize]) -> bool {
    lens.iter().any(|&n| starts(&right_js(s, n, width), word))
}

fn import_expe(rows: &[Vec<String>]) -> Vec<(String, f64, f64)> {
    let mut out = Vec::new();
    for r in rows {
        let prd = ch(&col(r, 0), 8);
        if blank_key(&prd) || starts(&prd, "PLU") {
            continue;
        }
        let u = ch(&col(r, 2), 8);
        let t = ch(&col(r, 4), 15);
        let mut ty = "";
        if type_of(&u, 8, "BULAN", &[5, 6]) {
            ty = "BULAN";
        } else if type_of(&u, 8, "HARI", &[4, 5, 6]) {
            ty = "HARI";
        }
        let umr = rd_exp(val(&ch(&u, 3)), 0);
        let mut expd = 0.0;
        if ty == "BULAN" {
            expd = rd_exp(umr * 30.0, 2);
        }
        if ty == "HARI" {
            expd = rd_exp(umr, 2);
        }
        let axist = rd_exp(expd / 30.0, 2);
        let npj = rd_exp(val(&ch(&t, 3)), 2);
        let mut trn = 0.0;
        if ty == "BULAN" {
            trn = rd_exp(npj * 30.0, 2);
        }
        if ty == "HARI" {
            trn = rd_exp(npj, 2);
        }
        out.push((prd, axist, rd_exp(trn / 30.0, 2)));
    }
    out
}

struct LocRow {
    prdcd: String,
    nama: String,
    tipe: String,
    lokasi: String,
    qty: f64,
    exp_date: String,
}

fn import_loc(rows: &[Vec<String>], cell_w: usize, qty_idx: usize, date_idx: usize, prd_idx: usize, nama_idx: usize, nama_w: usize, tipe: &str) -> Vec<LocRow> {
    let mut out = Vec::new();
    for r in rows {
        let prd = ch(&col(r, prd_idx), 8);
        if starts(&prd, "PLU") {
            continue;
        }
        let loc = format!(
            "{}.{}.{}.{}.{}",
            pad_js(&ch(&col(r, 0), 2), 2),
            pad_js(&ch(&col(r, 1), 2), 2),
            pad_js(&ch(&col(r, 2), 2), 2),
            pad_js(&ch(&col(r, 3), cell_w), cell_w),
            pad_js(&ch(&col(r, 4), 2), 2)
        );
        out.push(LocRow {
            prdcd: prd,
            nama: ch(&col(r, nama_idx), nama_w),
            tipe: tipe.to_string(),
            lokasi: ch(&loc, 15),
            qty: rd_exp(val(&col(r, qty_idx)), 0),
            exp_date: ddmmyyyy(&col(r, date_idx)),
        });
    }
    out
}

/* ---------------- KETERANGAN / PENJELASAN ---------------- */

fn classify(st: &StRow) -> (String, String, String) {
    let cat = st.cat_cod.clone();
    let c1 = cat.chars().next().unwrap_or_default();
    let kat = if c1 == '1' || c1 == '6' { "FOOD" } else { "NON FOOD" }.to_string();
    let (p, e, t, u) = (st.persn, st.ed_storage, st.tpajang, st.umur_exist);
    let mut k = String::new();
    if (70.0..=150.0).contains(&p) {
        k = "Normal".into();
    }
    if k.is_empty() && e <= t + 2.0 && e > t {
        k = "Mendekati Exp".into();
    }
    if k.is_empty() && u == 0.0 {
        k = "Tidak ada Umur Produck".into();
    }
    if k.is_empty() && e <= t {
        k = "EXPIRED".into();
    }
    if k.is_empty() && p > 150.0 && p <= 230.0 {
        k = "Di atas Umur Produck".into();
    }
    if k.is_empty() && p > 230.0 {
        k = "Tidak Wajar".into();
    }
    if k.is_empty() && p <= 15.0 {
        k = "Mendekati Exp".into();
    }
    if k.is_empty() && t == 0.0 {
        k = "Tidak ada Turun Pajang".into();
    }
    if k.is_empty() && p > 15.0 && e > t {
        k = "Normal".into();
    }
    let mut pj = String::new();
    if starts(&k, "Mendekati Exp") {
        pj = "Masalah".into();
    }
    if starts(&k, "EXPIRED") && pj.is_empty() {
        pj = "Masalah".into();
    }
    let cat_ok = !starts(&cat, "10405") && !starts(&cat, "10420");
    if starts(&k, "Di atas Umur Produck") && kat == "FOOD" && cat_ok {
        pj = "Masalah".into();
    }
    if starts(&k, "Tidak Wajar") && kat == "FOOD" && cat_ok {
        pj = "Masalah".into();
    }
    if pj.is_empty() {
        pj = "Normal".into();
    }
    (kat, k, pj)
}

/* ---------------- mesin utama (port 1:1 expRun) ---------------- */

pub fn exp_run(inp: &ExpInput) -> Result<ExpOutput, ExpError> {
    let mut log: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let r = exp_run_inner(inp, &mut log, &mut notes);
    match r {
        Ok(mut out) => {
            out.log = log;
            out.notes = notes;
            Ok(out)
        }
        Err(msg) => Err(ExpError { message: msg, log }),
    }
}

fn exp_run_inner(inp: &ExpInput, log: &mut Vec<String>, notes: &mut Vec<String>) -> Result<ExpOutput, String> {
    let mut step_no = 0;
    macro_rules! step {
        ($label:expr) => {{
            step_no += 1;
            let _ = step_no;
            log.push($label.to_string());
        }};
    }

    let mt_ok = {
        let t = js_trim(&inp.tanggal);
        let parts: Vec<&str> = t.split('/').collect();
        parts.len() == 3
            && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
            && parts[0].len() <= 2
            && parts[1].len() <= 2
            && parts[2].len() == 4
    };
    let ref_ymd = if mt_ok { ddmmyyyy(&inp.tanggal) } else { String::new() };
    if ref_ymd.is_empty() {
        return Err("Tanggal acuan harus DD/MM/YYYY yang valid.".into());
    }
    let ref_day = day_no(&ref_ymd);
    let mut stats = serde_json::Map::new();
    stats.insert("tanggal".into(), json!(inp.tanggal.clone()));

    step!("Impor LPP.csv -> SO");
    let so = import_so(&parse_csv_exp(&inp.lpp));
    stats.insert("so".into(), json!(so.len()));

    step!("Impor UMUR.csv -> EXPE");
    let expe = import_expe(&parse_csv_exp(&inp.umur));
    stats.insert("expe".into(), json!(expe.len()));

    step!("Impor STORAGE.csv -> STORA");
    let stora = import_loc(&parse_csv_exp(&inp.storage), 2, 9, 14, 5, 6, 32, "STORAGE");
    stats.insert("stora".into(), json!(stora.len()));

    step!("Impor DISP.csv -> DISX, gabung STORA -> ST");
    let disx = import_loc(&parse_csv_exp(&inp.disp), 3, 9, 12, 5, 6, 40, "DISPLAY");
    stats.insert("disp".into(), json!(disx.len()));
    let mut st: Vec<StRow> = Vec::new();
    // DISX dulu, lalu STORA (concat: disp + stor)
    for r in disx.iter().chain(stora.iter()) {
        st.push(StRow {
            prdcd: r.prdcd.clone(),
            nama: r.nama.clone(),
            tipe: r.tipe.clone(),
            lokasi: r.lokasi.clone(),
            qty: r.qty,
            exp_date: r.exp_date.clone(),
            lt: ch(&pad_js(&r.lokasi, 2), 2),
            ..Default::default()
        });
    }
    stats.insert("stRaw".into(), json!(st.len()));

    step!("LPP dari SO (hapus LPP<=0)");
    let mut so_map: HashMap<String, f64> = HashMap::new();
    for (k, lpp) in &so {
        so_map.entry(js_rtrim(k)).or_insert(*lpp);
    }
    for r in st.iter_mut() {
        r.lpp = so_map.get(&js_rtrim(&r.prdcd)).copied().unwrap_or(0.0);
    }
    st.retain(|r| r.lpp > 0.0);
    stats.insert("stLpp".into(), json!(st.len()));

    step!("KDSB/FRAC/CAT_COD dari MASTERDC (hapus FRAC=0)");
    let mut mdc_map: HashMap<String, &MdcRec> = HashMap::new();
    for m in &inp.masterdc {
        mdc_map.entry(js_rtrim(&m.prdcd)).or_insert(m);
    }
    st.retain_mut(|r| {
        match mdc_map.get(&js_rtrim(&r.prdcd)) {
            Some(m) => {
                r.kdsb = ch(&js_rtrim(&m.kdsb), 2);
                r.frac = rd_exp(m.frac, 0);
                r.cat_cod = ch(&js_rtrim(&m.cat_cod), 6);
                r.frac != 0.0
            }
            None => false,
        }
    });
    for r in st.iter_mut() {
        r.ctn = rd_exp(r.qty / r.frac, 2);
        r.ed_storage = if r.exp_date.is_empty() {
            0.0
        } else {
            rd_exp((day_no(&r.exp_date) - ref_day) as f64 / 30.0, 2)
        };
    }
    stats.insert("stMdc".into(), json!(st.len()));

    step!("ZONA dari PSPQ, UMUR_EXIST/TPAJANG dari EXPE");
    let pspq: Vec<(String, String)> = inp.pspq.clone().unwrap_or_else(|| {
        PSPQ_DEFAULT.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    });
    let mut lt_map: HashMap<String, String> = HashMap::new();
    let mut zset: BTreeSet<String> = BTreeSet::new();
    for (lt, zona) in &pspq {
        let k = pad_js(lt, 2);
        lt_map.entry(k).or_insert_with(|| zona.clone());
        zset.insert(pad_js(zona, 2));
    }
    let zones: Vec<String> = zset.into_iter().collect();
    let mut exp_map: HashMap<String, (f64, f64)> = HashMap::new();
    for (k, ax, tp) in &expe {
        exp_map
            .entry(js_rtrim(k))
            .or_insert((*ax, *tp));
    }
    for r in st.iter_mut() {
        let z = lt_map.get(&pad_js(&r.lt, 2));
        r.zona = match z {
            Some(zv) if !js_rtrim(zv).is_empty() => pad_js(zv, 2),
            _ => "00".to_string(),
        };
        if let Some((ax, tp)) = exp_map.get(&js_rtrim(&r.prdcd)) {
            r.umur_exist = *ax;
            r.tpajang = *tp;
        }
        r.persn = if r.umur_exist > 0.0 {
            rd_exp(r.ed_storage / r.umur_exist * 100.0, 2)
        } else {
            0.0
        };
        let (kat, ket, pj) = classify(r);
        r.kategori = kat;
        r.keterangan = ket;
        r.penjelasan = pj;
    }
    st.retain(|r| !starts(&r.lt, "A1") && !starts(&r.lt, "B1"));
    for r in st.iter_mut() {
        r.item = 1.0;
    }
    stats.insert("st".into(), json!(st.len()));

    step!("Laporan EXPSTORAGE, EXPDISPLAY, REXPDATE, RDISEXPDATE");
    let is_stor = |r: &StRow| starts(&r.tipe, "STORAGE");
    let is_disp = |r: &StRow| starts(&r.tipe, "DISPLAY");
    let disp_food = |r: &StRow| is_disp(r) && r.cat_cod.starts_with('1');
    let table = |cols: &[&str], list: &[&StRow]| -> ExpReport {
        ExpReport {
            header: cols.iter().map(|s| s.to_string()).collect(),
            rows: list.iter().map(|r| cols.iter().map(|c| r.cell(c)).collect()).collect(),
            count: list.len(),
        }
    };
    let mut reports: Vec<(String, ExpReport)> = Vec::new();
    reports.push((
        "EXPSTORAGE".into(),
        table(&COLS_EXP, &st.iter().filter(|r| is_stor(r)).collect::<Vec<_>>()),
    ));
    reports.push((
        "EXPDISPLAY".into(),
        table(&COLS_EXP, &st.iter().filter(|r| disp_food(r)).collect::<Vec<_>>()),
    ));
    // resume per ZONA
    let resume = |list: &[&StRow]| -> ExpReport {
        let mut cnt: HashMap<String, i64> = HashMap::new();
        for r in list {
            let key = format!("{}|{}", pad_js(&r.zona, 2), js_rtrim(&r.keterangan));
            *cnt.entry(key).or_insert(0) += 1;
        }
        let rows: Vec<Vec<Value>> = zones
            .iter()
            .map(|z| {
                let zz = if starts(z, "NR") { "00" } else { z };
                let mut row: Vec<Value> = vec![json!(zz)];
                for kv in RES_KET.iter() {
                    row.push(json!(format!("{}", cnt.get(&format!("{}|{}", pad_js(zz, 2), kv)).copied().unwrap_or(0))));
                }
                row
            })
            .collect();
        ExpReport { header: COLS_RES.iter().map(|s| s.to_string()).collect(), count: rows.len(), rows }
    };
    reports.push((
        "REXPDATE".into(),
        resume(&st.iter().filter(|r| is_stor(r) && starts(&r.penjelasan, "Masalah")).collect::<Vec<_>>()),
    ));
    reports.push((
        "RDISEXPDATE".into(),
        resume(&st.iter().filter(|r| disp_food(r)).collect::<Vec<_>>()),
    ));

    step!("RM dan EXPRM");
    let key_set = |text: &Option<String>, skip: Option<&str>| -> HashMap<String, bool> {
        let mut s = HashMap::new();
        if let Some(t) = text {
            for r in parse_csv_exp(t) {
                let v = ch(&col(&r, 0), 8);
                if let Some(sk) = skip {
                    if starts(&v, sk) {
                        continue;
                    }
                }
                s.insert(js_rtrim(&v), true);
            }
        }
        s
    };
    let rm = key_set(&inp.rm, Some("PRDCD"));
    let rm_rows: Vec<&StRow> = st
        .iter()
        .filter(|r| rm.get(&js_rtrim(&r.prdcd)).copied().unwrap_or(false) && !starts(&r.zona, "NR") && starts(&r.penjelasan, "Masalah"))
        .collect();
    reports.push(("RM".into(), table(&COLS_RM, &rm_rows)));
    reports.push(("EXPRM".into(), resume(&rm_rows)));
    if inp.rm.is_none() {
        notes.push("RM.csv tidak diisi: laporan RM, EXPRM dan FIFO kosong.".into());
    }

    step!("FIFO dan FOKUS_TDKFIFO");
    // minDate / firstQty / firstLoc dari STORA (urutan asli, kunci pertama-menang)
    let mut min_date: HashMap<String, String> = HashMap::new();
    let mut first_qty: HashMap<String, f64> = HashMap::new();
    let mut first_loc: HashMap<String, String> = HashMap::new();
    for s in &stora {
        let k = js_rtrim(&s.prdcd);
        first_qty.entry(k.clone()).or_insert(s.qty);
        let kd = format!("{}|{}", k, s.exp_date);
        first_loc.entry(kd).or_insert(s.lokasi.clone());
        if blank_key(&s.prdcd) {
            continue;
        }
        let cur = min_date.get(&k).cloned();
        let better = match &cur {
            None => true,
            Some(c) => s.exp_date < *c, // SQL MIN: tanggal kosong = paling kecil
        };
        if better {
            min_date.insert(k, s.exp_date.clone());
        }
    }
    let mut fifo: Vec<StRow> = Vec::new();
    for r in &st {
        if !is_disp(r) {
            continue;
        }
        let mut f = r.clone();
        let k = js_rtrim(&r.prdcd);
        f.lokasi = ch(&r.lokasi, 12); // FIFO memotong LOKASI ke 12 char (JS: f.LOKASI = ch(r.LOKASI,12))
        f.exp_min = min_date.get(&k).cloned().unwrap_or_default();
        f.qst = first_qty.get(&k).copied().unwrap_or(0.0);
        let lk = format!("{}|{}", k, f.exp_min);
        f.lokst = first_loc.get(&lk).cloned().unwrap_or_default();
        f.ket = if f.exp_date > f.exp_min { "TDK FIFO".to_string() } else { String::new() };
        fifo.push(f);
    }
    let tdk = |f: &StRow| starts(&f.ket, "TDK FIFO") && f.qst > 0.0;
    let fifo_rows: Vec<&StRow> = fifo.iter().filter(|f| tdk(f)).collect();
    reports.push((
        "FIFO".into(),
        table(&COLS_FIFO, &fifo.iter().filter(|f| rm.get(&js_rtrim(&f.prdcd)).copied().unwrap_or(false) && tdk(f)).collect::<Vec<_>>()),
    ));
    let fokus = key_set(&inp.fokus, None);
    reports.push((
        "FOKUS_TDKFIFO".into(),
        table(&COLS_FIFO, &fifo.iter().filter(|f| fokus.get(&js_rtrim(&f.prdcd)).copied().unwrap_or(false) && tdk(f)).collect::<Vec<_>>()),
    ));
    if inp.fokus.is_none() {
        notes.push("FOKUS.csv tidak diisi: laporan FOKUS_TDKFIFO kosong.".into());
    }
    stats.insert("tdkFifo".into(), json!(fifo_rows.len()));
    stats.insert("zones".into(), json!(zones.len()));

    Ok(ExpOutput {
        reports,
        stats: Value::Object(stats),
        notes: Vec::new(),
        log: Vec::new(),
    })
}

/* ---------------- input dari JSON (endpoint & uji golden) ---------------- */

pub fn input_from_value(v: &Value) -> Result<ExpInput, String> {
    let s = |p: &str| -> String { v[p].as_str().unwrap_or("").to_string() };
    // masterdc: larik record (uji golden) ATAU {kind:"csv"|"dbf"} (endpoint)
    let masterdc: Vec<MdcRec> = match &v["masterdc"] {
        Value::Array(arr) => arr
            .iter()
            .map(|m| MdcRec {
                prdcd: m["PRDCD"].as_str().unwrap_or("").to_string(),
                kdsb: m["KDSB"].as_str().unwrap_or("").to_string(),
                frac: m["FRAC"].as_f64().unwrap_or_else(|| to_num(m["FRAC"].as_str().unwrap_or(""))),
                cat_cod: m["CAT_COD"].as_str().unwrap_or("").to_string(),
            })
            .collect(),
        Value::Object(_) => {
            // tableRows + mdcRecords UI: DBF/CSV -> {PRDCD,KDSB,FRAC,CAT_COD}
            let t = &v["masterdc"];
            let kind = t["kind"].as_str().unwrap_or("");
            if kind == "dbf" {
                let b64 = t["b64"].as_str().unwrap_or("");
                let bytes = b64_decode(b64).ok_or("masterdc DBF tidak terbaca (base64)")?;
                let dbf = parse_dbf(&bytes);
                let have: Vec<String> = dbf.fields.iter().map(|f| f.name.to_uppercase()).collect();
                for n in ["PRDCD", "KDSB", "FRAC", "CAT_COD"] {
                    if !have.iter().any(|h| h == n) {
                        return Err(format!("MASTERDC: kolom {} tidak ada.", n));
                    }
                }
                dbf.records
                    .iter()
                    .map(|r| MdcRec {
                        prdcd: rec_str(r.get("PRDCD")),
                        kdsb: rec_str(r.get("KDSB")),
                        frac: v_f64(r.get("FRAC").unwrap_or(&Value::Null)),
                        cat_cod: rec_str(r.get("CAT_COD")),
                    })
                    .collect()
            } else {
                let text = t["text"].as_str().unwrap_or("");
                let (header, rows) = csv_dict_kkso(text);
                for n in ["PRDCD", "KDSB", "FRAC", "CAT_COD"] {
                    if !header.iter().any(|h| h == n) {
                        return Err(format!("MASTERDC: kolom {} tidak ada.", n));
                    }
                }
                rows.iter()
                    .map(|r| MdcRec {
                        prdcd: r.get("PRDCD").cloned().unwrap_or_default(),
                        kdsb: r.get("KDSB").cloned().unwrap_or_default(),
                        frac: to_num(r.get("FRAC").cloned().unwrap_or_default().as_str()),
                        cat_cod: r.get("CAT_COD").cloned().unwrap_or_default(),
                    })
                    .collect()
            }
        }
        _ => Vec::new(),
    };
    let pspq: Option<Vec<(String, String)>> = match &v["pspq"] {
        Value::Null => None,
        Value::Array(arr) => Some(
            arr.iter()
                .filter_map(|p| {
                    let a = p.as_array()?;
                    Some((a.first()?.as_str()?.to_string(), a.get(1)?.as_str()?.to_string()))
                })
                .collect(),
        ),
        _ => None,
    };
    Ok(ExpInput {
        tanggal: s("tanggal"),
        lpp: s("lpp"),
        umur: s("umur"),
        storage: s("storage"),
        disp: s("disp"),
        masterdc,
        pspq,
        rm: v["rm"].as_str().map(|x| x.to_string()),
        fokus: v["fokus"].as_str().map(|x| x.to_string()),
    })
}

fn rec_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => js_num_string(n.as_f64().unwrap_or(0.0)),
        _ => String::new(),
    }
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
    fn test_golden_expdate() {
        let path = format!("{}/golden-expdate.json", golden_dir());
        let data = std::fs::read_to_string(&path).expect("fixture golden-expdate.json harus ada");
        let scenarios: Vec<Value> = serde_json::from_str(&data).unwrap();
        assert!(scenarios.len() >= 5, "minimal 5 skenario golden expdate");
        for sc in &scenarios {
            let name = sc["name"].as_str().unwrap_or("(tanpa nama)");
            let inp = input_from_value(&sc["inp"]).expect("input golden harus valid");
            match exp_run(&inp) {
                Ok(out) => {
                    let got = out.to_value();
                    assert_eq!(
                        canon_json(&got),
                        canon_json(&sc["result"]),
                        "skenario {}: hasil beda dari golden",
                        name
                    );
                    let golden_log: Vec<String> = sc["log"]
                        .as_array()
                        .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
                        .unwrap_or_default();
                    assert_eq!(out.log, golden_log, "skenario {}: log beda", name);
                }
                Err(e) => {
                    assert_eq!(
                        e.message,
                        sc["error"].as_str().unwrap_or("(tanpa error)"),
                        "skenario {}: pesan error beda",
                        name
                    );
                }
            }
        }
    }

    #[test]
    fn test_type_of() {
        assert!(type_of("3 BULAN", 8, "BULAN", &[5, 6]));
        assert!(type_of("10 HARI", 8, "HARI", &[4, 5, 6]));
        assert!(!type_of("3 HARI", 8, "BULAN", &[5, 6]));
    }

    #[test]
    fn test_classify() {
        let mk = |persn: f64, ed: f64, tp: f64, umur: f64, cat: &str| StRow {
            persn,
            ed_storage: ed,
            tpajang: tp,
            umur_exist: umur,
            cat_cod: cat.to_string(),
            ..Default::default()
        };
        let (_, k, pj) = classify(&mk(100.0, 1.0, 2.0, 3.0, "10401"));
        assert_eq!(k, "Normal");
        assert_eq!(pj, "Normal");
        let (_, k, pj) = classify(&mk(500.0, 5.0, 2.0, 3.0, "10401"));
        assert_eq!(k, "Tidak Wajar");
        assert_eq!(pj, "Masalah");
        let (_, k, _) = classify(&mk(10.0, 0.0, 2.0, 0.0, "41001"));
        assert_eq!(k, "Tidak ada Umur Produck");
        // urutan JS: E <= T dicek SEBELUM P > 230
        let (_, k, _) = classify(&mk(500.0, 0.5, 2.0, 3.0, "10401"));
        assert_eq!(k, "EXPIRED");
    }
}
