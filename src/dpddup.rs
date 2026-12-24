// dpddup — mesin native FITUR MONITORING ID DPD DOUBLE.
// Port 1:1 dari mesin JavaScript di assets/index.html (v1.31–v1.60,
// revisi logika user v1.51-1.60 dipertahankan setia: urutan fisik
// RAK->SHELF->CELL->SUBCELL natural-sort, ID_DPD SEHARUSNYA, SARAN ROLING
// TUKAR/PUTAR/PERIKSA, LINE 00 dilewati, ID kosong tetap kosong).
// Keluaran dijaga identik lewat uji golden-vector
// tests/fixtures/golden-dpddup.json (dibangkitkan mesin JS asli di Node).
//
// Pemanggil utama: POST /api/dpddup/process (api.rs).

use crate::jsutil::*;
use serde_json::{json, Value};
use std::cmp::Ordering;

/* ---------------- pembanding alami (natural sort v1.53) ---------------- */

fn nat_chunks(s: &str) -> Vec<String> {
    // regex /\d+|\D+/g — potongan digit / non-digit berurutan
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_digit: Option<bool> = None;
    for c in s.chars() {
        let d = c.is_ascii_digit();
        match cur_digit {
            Some(prev) if prev == d => cur.push(c),
            _ => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                cur.push(c);
                cur_digit = Some(d);
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn strip_leading_zero(s: &str) -> String {
    // replace(/^0+(?=\d)/,"") — buang nol depan selama ada digit sesudahnya
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() && b[i] == '0' {
        i += 1;
    }
    if i == 0 || i >= b.len() {
        return s.to_string(); // tanpa nol depan, atau semua angka nol
    }
    b[i..].iter().collect()
}

/// cmpNat JS: kosong terkecil; angka sbg angka (2 < 10); kode per potongan.
pub fn cmp_nat(av: &str, bv: &str) -> Ordering {
    let a = js_trim(av);
    let b = js_trim(bv);
    if a.is_empty() && b.is_empty() {
        return Ordering::Equal;
    }
    if a.is_empty() {
        return Ordering::Less;
    }
    if b.is_empty() {
        return Ordering::Greater;
    }
    let ca = nat_chunks(&a);
    let cb = nat_chunks(&b);
    let n = ca.len().min(cb.len());
    for i in 0..n {
        let x = &ca[i];
        let y = &cb[i];
        let da = x.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
        let db = y.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
        if da && db {
            let xa = strip_leading_zero(x);
            let xb = strip_leading_zero(y);
            let la = xa.chars().count();
            let lb = xb.chars().count();
            if la != lb {
                return if la < lb { Ordering::Less } else { Ordering::Greater };
            }
            if xa != xb {
                return if xa < xb { Ordering::Less } else { Ordering::Greater };
            }
        } else if da != db {
            return if da { Ordering::Less } else { Ordering::Greater }; // angka dulu
        } else {
            let ua = x.to_uppercase();
            let ub = y.to_uppercase();
            if ua != ub {
                return if ua < ub { Ordering::Less } else { Ordering::Greater };
            }
        }
    }
    if ca.len() != cb.len() {
        return if ca.len() < cb.len() { Ordering::Less } else { Ordering::Greater };
    }
    Ordering::Equal
}

/// urutan LINE: angka dulu (sebagai angka), lalu huruf.
fn cmp_line(a: &str, b: &str) -> Ordering {
    let na = !a.is_empty() && a.chars().all(|c| c.is_ascii_digit());
    let nb = !b.is_empty() && b.chars().all(|c| c.is_ascii_digit());
    if na && nb {
        let ia: i64 = a.parse().unwrap_or(0);
        let ib: i64 = b.parse().unwrap_or(0);
        return ia.cmp(&ib);
    }
    if na != nb {
        return if na { Ordering::Less } else { Ordering::Greater };
    }
    a.to_uppercase().cmp(&b.to_uppercase())
}

/// v1.60: LINE yang dikecualikan dari pilihan ID DPD KOSONG.
const EXCL_KOSONG_LINES: [i64; 8] = [0, 90, 91, 92, 93, 95, 96, 99];

fn excl_line(ln: &str) -> bool {
    let s = js_trim(ln);
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let n: i64 = s.parse().unwrap_or(-1);
    EXCL_KOSONG_LINES.contains(&n)
}

/// kunci ID_DPD untuk hitung double: "07" = "7" (angka dinormalisasi).
#[derive(Clone, Debug)]
pub struct IdKey {
    pub raw: String,
    pub k: String,
}

impl IdKey {
    fn zero() -> IdKey {
        IdKey { raw: String::new(), k: String::new() }
    }
}

fn id_key(id: &str) -> Option<IdKey> {
    if id.is_empty() {
        return None;
    }
    if id.chars().all(|c| c.is_ascii_digit()) {
        let n: i64 = id.parse().unwrap_or(0);
        Some(IdKey { raw: id.to_string(), k: format!("N{}", n) })
    } else {
        Some(IdKey { raw: id.to_string(), k: format!("T{}", id.to_uppercase()) })
    }
}

fn cmp_id(a: &IdKey, b: &IdKey) -> Ordering {
    cmp_nat(&a.raw, &b.raw)
}

/* ---------------- struktur hasil ---------------- */

pub struct DdItem {
    pub row: Vec<String>,
    pub file_row: i64,
    pub line: String,
    pub id: String,
    pub key: String,
    pub status: String,
    pub count: i64,
    pub note: String,
    /// rak, shelf, cell, sub — None = kolom tidak ada di header
    pub pos: Option<[Option<String>; 4]>,
    pub should_id: String,
    pub should_same: bool,
    /// indeks item mitra pada daftar hasil akhir (-1 = tidak ada saran)
    pub roling_idx: i64,
    pub roling_type: String,
    kobj: Option<IdKey>,
}

impl DdItem {
    fn pos_key(v: &Option<String>) -> Option<String> {
        v.as_ref().map(|s| js_trim(s))
    }
    fn cmp_pos(a: &Option<String>, b: &Option<String>) -> Ordering {
        match (a, b) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater, // kolom tidak ada -> di belakang
            (Some(_), None) => Ordering::Less,
            (Some(x), Some(y)) => cmp_nat(x, y),
        }
    }
    fn same_pos(a: &DdItem, b: &DdItem) -> bool {
        let pa = a.pos.as_ref().unwrap();
        let pb = b.pos.as_ref().unwrap();
        Self::cmp_pos(&Self::pos_key(&pa[0]), &Self::pos_key(&pb[0])) == Ordering::Equal
            && Self::cmp_pos(&Self::pos_key(&pa[1]), &Self::pos_key(&pb[1])) == Ordering::Equal
            && Self::cmp_pos(&Self::pos_key(&pa[2]), &Self::pos_key(&pb[2])) == Ordering::Equal
            && Self::cmp_pos(&Self::pos_key(&pa[3]), &Self::pos_key(&pb[3])) == Ordering::Equal
    }
    /// urutan fisik dalam 1 LINE: RAK -> SHELF -> CELL -> SUBCELL, lalu baris file
    fn cmp_pos_item(a: &DdItem, b: &DdItem) -> Ordering {
        let pa = a.pos.as_ref().unwrap();
        let pb = b.pos.as_ref().unwrap();
        for i in 0..4 {
            let c = Self::cmp_pos(&Self::pos_key(&pa[i]), &Self::pos_key(&pb[i]));
            if c != Ordering::Equal {
                return c;
            }
        }
        a.file_row.cmp(&b.file_row)
    }
    fn to_value(&self) -> Value {
        json!({
            "row": self.row,
            "fileRow": self.file_row,
            "line": self.line,
            "id": self.id,
            "key": self.key,
            "status": self.status,
            "count": self.count,
            "note": self.note,
            "pos": self.pos.as_ref().map(|p| json!({
                "rak": p[0], "shelf": p[1], "cell": p[2], "sub": p[3]
            })).unwrap_or(Value::Null),
            "shouldId": self.should_id,
            "shouldSame": self.should_same,
            "rolingIdx": self.roling_idx,
            "rolingType": self.roling_type,
        })
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DdLineStat {
    pub line: String,
    pub rows: usize,
    pub filled: usize,
    pub empty: usize,
    pub min_id: String,
    pub max_id: String,
    pub dup_ids: usize,
    pub dup_rows: usize,
    pub urut: usize,
    pub should: usize,
    pub roling: usize,
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DdStats {
    pub total: usize,
    pub filled: usize,
    pub empty: usize,
    pub empty_exc: usize,
    pub lines: usize,
    pub dup_ids: usize,
    pub dup_rows: usize,
    pub dup_lines: usize,
    pub urut_rows: usize,
    pub urut_lines: usize,
    pub bad_lines: usize,
    pub should_rows: usize,
    pub should_lines: usize,
    pub skip00: usize,
    pub roling_rows: usize,
    pub roling_tukar: usize,
}

pub struct DdOutput {
    pub header: Vec<String>,
    pub items: Vec<DdItem>,
    pub line_stats: Vec<DdLineStat>,
    pub stats: DdStats,
    pub ci: Value,
    pub file_name: String,
}

impl DdOutput {
    pub fn to_value(&self) -> Value {
        json!({
            "header": self.header,
            "items": self.items.iter().map(|i| i.to_value()).collect::<Vec<Value>>(),
            "lineStats": serde_json::to_value(&self.line_stats).unwrap_or(Value::Null),
            "stats": serde_json::to_value(&self.stats).unwrap_or(Value::Null),
            "ci": self.ci,
            "fileName": self.file_name,
        })
    }
}

/* ---------------- mesin utama (port 1:1 process) ---------------- */

pub fn dd_process(text: &str, file_name: &str) -> Result<DdOutput, String> {
    // parseText: BOM dibuang, deteksi pemisah, parser global parseCSV
    let text = match text.strip_prefix('\u{feff}') {
        Some(s) => s,
        None => text,
    };
    let nl = text.find('\n');
    let first = match nl {
        Some(p) => &text[..p],
        None => text,
    };
    let first = first.strip_suffix('\r').unwrap_or(first);
    let delim = {
        let semi = first.matches(';').count();
        let comma = first.matches(',').count();
        if semi > comma {
            ';'
        } else {
            ','
        }
    };
    let rows = parse_csv_page(text, delim);
    if rows.is_empty() {
        return Err("File CSV kosong / tidak terbaca.".into());
    }
    let header: Vec<String> = rows[0].iter().map(|h| js_trim(h)).collect();
    let ci_line = find_col_dd(&header, &["LINE"]);
    let ci_rak = find_col_dd(&header, &["RAK"]);
    let ci_shelf = find_col_dd(&header, &["SHELF"]);
    let ci_cell = find_col_dd(&header, &["CELL"]);
    let ci_sub = find_col_dd(&header, &["SUBCELL"]);
    let ci_plu = find_col_dd(&header, &["PLU", "KODE_PLU", "PLU_CODE"]);
    let ci_nama = find_col_dd(&header, &["NAMA"]);
    let ci_iddpd = find_col_dd(&header, &["ID_DPD", "IDDPD", "ID DPD"]);
    if ci_line.is_none() || ci_iddpd.is_none() {
        return Err(format!(
            "Kolom wajib tidak ditemukan. Header harus memiliki LINE dan ID_DPD. Ditemukan: {}",
            header.join(", ")
        ));
    }
    let ci = json!({
        "line": ci_line.unwrap_or(0) as i64, "rak": ci_rak.map(|i| i as i64).unwrap_or(-1),
        "shelf": ci_shelf.map(|i| i as i64).unwrap_or(-1), "cell": ci_cell.map(|i| i as i64).unwrap_or(-1),
        "sub": ci_sub.map(|i| i as i64).unwrap_or(-1), "plu": ci_plu.map(|i| i as i64).unwrap_or(-1),
        "nama": ci_nama.map(|i| i as i64).unwrap_or(-1), "iddpd": ci_iddpd.map(|i| i as i64).unwrap_or(-1),
    });
    let col = |r: &Vec<String>, i: usize| -> String { r.get(i).cloned().unwrap_or_default() };
    let pos_key_of = |r: &Vec<String>, c: &Option<usize>| -> Option<String> {
        c.map(|i| col(r, i))
    };

    let mut by_line: std::collections::BTreeMap<String, Vec<DdItem>> = std::collections::BTreeMap::new();
    let mut total = 0usize;
    let mut skip00 = 0usize;
    for (i, raw) in rows.iter().enumerate().skip(1) {
        let mut r = raw.clone();
        let blank = r.iter().all(|x| js_trim(x).is_empty());
        if blank {
            continue;
        }
        while r.len() < header.len() {
            r.push(String::new());
        }
        let line = js_trim(&col(&r, ci_line.unwrap()));
        if line == "00" {
            skip00 += 1;
            continue; // v1.49: LINE 00 tidak dibaca
        }
        let id = js_trim(&col(&r, ci_iddpd.unwrap()));
        let kobj = id_key(&id);
        let pos = [
            pos_key_of(&r, &ci_rak),
            pos_key_of(&r, &ci_shelf),
            pos_key_of(&r, &ci_cell),
            pos_key_of(&r, &ci_sub),
        ];
        let key = kobj.as_ref().map(|k| k.k.clone()).unwrap_or_default();
        let it = DdItem {
            row: r,
            file_row: (i + 1) as i64,
            line,
            id,
            key,
            status: String::new(),
            count: 0,
            note: String::new(),
            pos: Some(pos),
            should_id: String::new(),
            should_same: true,
            roling_idx: -1,
            roling_type: String::new(),
            kobj,
        };
        by_line.entry(it.line.clone()).or_default().push(it);
        total += 1;
    }
    let mut lines: Vec<String> = by_line.keys().cloned().collect();
    lines.sort_by(|a, b| cmp_line(a, b));

    let mut items: Vec<DdItem> = Vec::new();
    let mut line_stats: Vec<DdLineStat> = Vec::new();
    let mut st = DdStats { total, lines: lines.len(), skip00, ..Default::default() };

    for ln in &lines {
        let mut list: Vec<DdItem> = by_line.remove(ln).unwrap_or_default();
        // v1.51: urutkan POSISI FISIK (semua baris di posisinya masing-masing)
        list.sort_by(DdItem::cmp_pos_item);
        for x in list.iter_mut() {
            if x.id.is_empty() {
                x.status = "KOSONG".into();
                x.count = 0;
            }
        }
        let filled: Vec<usize> = list
            .iter()
            .enumerate()
            .filter(|(_, x)| !x.id.is_empty())
            .map(|(i, _)| i)
            .collect();
        let empty_cnt = list.len() - filled.len();

        let mut cnt: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        for &i in &filled {
            *cnt.entry(list[i].key.clone()).or_insert(0) += 1;
        }
        let mut dup_ids = 0usize;
        let mut dup_rows = 0usize;
        let mut urut = 0usize;
        let mut should_diff = 0usize;
        let mut roling_rows = 0usize;
        let mut roling_tukar = 0usize;
        let mut min_it: Option<usize> = None;
        let mut max_it: Option<usize> = None;
        let mut prev: Option<usize> = None;
        for v in cnt.values() {
            if *v > 1 {
                dup_ids += 1;
                dup_rows += *v as usize;
            }
        }
        // cek rantai ID_DPD mengikuti urutan fisik (v1.51, v1.54)
        for &i in &filled {
            let c = cnt[&list[i].key];
            list[i].count = c;
            if min_it.is_none() || cmp_id(list[i].kobj.as_ref().unwrap(), list[min_it.unwrap()].kobj.as_ref().unwrap()) == Ordering::Less {
                min_it = Some(i);
            }
            if max_it.is_none() || cmp_id(list[i].kobj.as_ref().unwrap(), list[max_it.unwrap()].kobj.as_ref().unwrap()) == Ordering::Greater {
                max_it = Some(i);
            }
            if c > 1 {
                list[i].status = "DOUBLE".into();
            } else if let Some(p) = prev {
                let not_same_pos = !DdItem::same_pos(&list[p], &list[i]);
                let prev_greater =
                    cmp_id(list[p].kobj.as_ref().unwrap(), list[i].kobj.as_ref().unwrap()) == Ordering::Greater;
                if not_same_pos && prev_greater {
                    list[i].status = "TIDAK URUT".into();
                    urut += 1;
                    let note_prev = list[p].id.clone();
                    let pos_txt = pos_text(&list[p], &ci_rak, &ci_shelf, &ci_cell, &ci_sub);
                    list[i].note = format!("ID sebelumnya {} ({})", note_prev, pos_txt);
                } else {
                    list[i].status = "OK".into();
                }
            } else {
                list[i].status = "OK".into();
            }
            prev = Some(i);
        }

        /* v1.52: ID_DPD SEHARUSNYA (penempatan menurut urutan fisik) */
        // should_kobj[k] = kobj yang seharusnya dimiliki baris terisi ke-k
        let should_kobj: Vec<Option<IdKey>> = if urut == 0 {
            for &i in &filled {
                list[i].should_id = list[i].id.clone();
                list[i].should_same = true;
            }
            filled.iter().map(|&i| list[i].kobj.clone()).collect()
        } else {
            let mut sorted_idx = filled.clone();
            sorted_idx.sort_by(|&a, &b| {
                cmp_id(
                    list[a].kobj.as_ref().unwrap_or(&IdKey::zero()),
                    list[b].kobj.as_ref().unwrap_or(&IdKey::zero()),
                )
            });
            let mut sk: Vec<Option<IdKey>> = Vec::with_capacity(filled.len());
            for (k, &i) in filled.iter().enumerate() {
                let s = sorted_idx[k];
                list[i].should_id = list[s].id.clone();
                list[i].should_same = cmp_id(
                    list[i].kobj.as_ref().unwrap_or(&IdKey::zero()),
                    list[s].kobj.as_ref().unwrap_or(&IdKey::zero()),
                ) == Ordering::Equal;
                if !list[i].should_same {
                    should_diff += 1;
                    if list[i].status == "OK" {
                        list[i].status = "GESER ID".into();
                        list[i].note = "ID_DPD perlu digeser agar sesuai urutan fisik".into();
                    }
                }
                sk.push(list[s].kobj.clone());
            }
            sk
        };

        /* v1.55: SARAN ROLING — mitra pemegang ID yang dibutuhkan baris ini */
        if urut != 0 {
            for (k, &i) in filled.iter().enumerate() {
                if list[i].id.is_empty() || list[i].should_same {
                    continue;
                }
                let need = match should_kobj.get(k).cloned().unwrap_or(None) {
                    Some(x) => x,
                    None => continue,
                };
                let my_kobj = list[i].kobj.clone().unwrap_or_else(IdKey::zero);
                let mut best: Option<usize> = None;
                let mut best_cls = 9;
                for (kp, &pi) in filled.iter().enumerate() {
                    if pi == i {
                        continue;
                    }
                    if list[pi].id.is_empty() {
                        continue;
                    }
                    let p_kobj = match list[pi].kobj.clone() {
                        Some(x) => x,
                        None => continue,
                    };
                    if cmp_id(&p_kobj, &need) != Ordering::Equal {
                        continue; // p bukan pemegang ID yang dibutuhkan
                    }
                    if DdItem::same_pos(&list[pi], &list[i]) {
                        continue; // lokasi fisik sama — bukan roling
                    }
                    let mut cls = 2;
                    if !list[pi].should_same {
                        if let Some(Some(pn)) = should_kobj.get(kp).cloned() {
                            if cmp_id(&pn, &my_kobj) == Ordering::Equal {
                                cls = 0; // TUKAR: saling lengkap
                            } else {
                                cls = 1; // PUTAR
                            }
                        } else {
                            cls = 1;
                        }
                    }
                    if cls < best_cls {
                        best_cls = cls;
                        best = Some(pi);
                        if cls == 0 {
                            break;
                        }
                    }
                }
                if best.is_some() {
                    list[i].roling_idx = best.unwrap() as i64; // sementara: indeks dalam LINE
                    list[i].roling_type = if best_cls == 0 {
                        "TUKAR".into()
                    } else if best_cls == 1 {
                        "PUTAR".into()
                    } else {
                        "PERIKSA".into()
                    };
                    roling_rows += 1;
                    if best_cls == 0 {
                        roling_tukar += 1;
                    }
                }
            }
        }

        line_stats.push(DdLineStat {
            line: ln.clone(),
            rows: list.len(),
            filled: filled.len(),
            empty: empty_cnt,
            min_id: min_it.map(|i| list[i].id.clone()).unwrap_or_default(),
            max_id: max_it.map(|i| list[i].id.clone()).unwrap_or_default(),
            dup_ids,
            dup_rows,
            urut,
            should: should_diff,
            roling: roling_rows,
        });
        st.filled += filled.len();
        st.empty += empty_cnt;
        if !excl_line(ln) {
            st.empty_exc += empty_cnt;
        }
        st.dup_ids += dup_ids;
        st.dup_rows += dup_rows;
        st.urut_rows += urut;
        st.should_rows += should_diff;
        st.roling_rows += roling_rows;
        st.roling_tukar += roling_tukar;
        if dup_ids > 0 {
            st.dup_lines += 1;
        }
        if urut > 0 {
            st.urut_lines += 1;
        }
        if should_diff > 0 {
            st.should_lines += 1;
        }
        if dup_ids > 0 || urut > 0 {
            st.bad_lines += 1;
        }
        // rolingIdx mengacu pada posisi DALAM items AKHIR (per baris, seperti
        // state.items.indexOf(roling.with) di mesin JS)
        let base = items.len();
        for x in list.iter_mut() {
            if x.roling_idx >= 0 {
                x.roling_idx += base as i64;
            }
        }
        items.extend(list);
    }

    Ok(DdOutput {
        header,
        items,
        line_stats,
        stats: st,
        ci,
        file_name: file_name.to_string(),
    })
}

fn pos_text(it: &DdItem, rak: &Option<usize>, shelf: &Option<usize>, cell: &Option<usize>, sub: &Option<usize>) -> String {
    let p = it.pos.as_ref().unwrap();
    let mut parts: Vec<String> = Vec::new();
    if rak.is_some() {
        parts.push(format!("RAK {}", DdItem::pos_key(&p[0]).unwrap_or_default()));
    }
    if shelf.is_some() {
        parts.push(format!("SHELF {}", DdItem::pos_key(&p[1]).unwrap_or_default()));
    }
    if cell.is_some() {
        parts.push(format!("CELL {}", DdItem::pos_key(&p[2]).unwrap_or_default()));
    }
    if sub.is_some() {
        parts.push(format!("SUBCELL {}", DdItem::pos_key(&p[3]).unwrap_or_default()));
    }
    parts.join(" ")
}

/* ---------------- input dari JSON (endpoint) ---------------- */

pub fn input_from_value(v: &Value) -> Result<(String, String), String> {
    let text = v["text"].as_str().unwrap_or("").to_string();
    let name = v["name"].as_str().unwrap_or("ListingPlanogram.csv").to_string();
    Ok((text, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn golden_dir() -> String {
        format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn test_golden_dpddup() {
        let path = format!("{}/golden-dpddup.json", golden_dir());
        let data = std::fs::read_to_string(&path).expect("fixture golden-dpddup.json harus ada");
        let scenarios: Vec<Value> = serde_json::from_str(&data).unwrap();
        assert!(scenarios.len() >= 3, "minimal 3 skenario golden dpddup");
        for sc in &scenarios {
            let name = sc["name"].as_str().unwrap_or("(tanpa nama)");
            let text = sc["text"].as_str().unwrap_or("");
            let fname = sc["fileName"].as_str().unwrap_or("ListingPlanogram.csv");
            match dd_process(text, fname) {
                Ok(out) => {
                    let got = out.to_value();
                    assert_eq!(
                        canon_json(&got),
                        canon_json(&sc["result"]),
                        "skenario {}: hasil beda dari golden",
                        name
                    );
                }
                Err(e) => {
                    assert_eq!(
                        e,
                        sc["error"].as_str().unwrap_or("(tanpa error)"),
                        "skenario {}: pesan error beda",
                        name
                    );
                }
            }
        }
    }

    #[test]
    fn test_cmp_nat() {
        assert_eq!(cmp_nat("2", "10"), Ordering::Less);
        assert_eq!(cmp_nat("R2", "R10"), Ordering::Less);
        assert_eq!(cmp_nat("1A", "1B"), Ordering::Less);
        assert_eq!(cmp_nat("1.5", "2.5"), Ordering::Less);
        assert_eq!(cmp_nat("", "1"), Ordering::Less); // kosong terkecil
        assert_eq!(cmp_nat("2", "2"), Ordering::Equal);
        assert_eq!(cmp_nat("1.5", "1.05"), Ordering::Equal); // nol depan dinormalisasi ("05"="5")
        assert_eq!(cmp_nat("1.5", "2.5"), Ordering::Less);
    }

    #[test]
    fn test_cmp_line() {
        assert_eq!(cmp_line("2", "10"), Ordering::Less);
        assert_eq!(cmp_line("5", "A"), Ordering::Less); // angka dulu
        assert_eq!(cmp_line("a", "B"), Ordering::Less);
        assert_eq!(cmp_line("09", "090"), Ordering::Less); // parseInt: 9 < 90
    }

    #[test]
    fn test_excl_line() {
        assert!(excl_line("90"));
        assert!(excl_line("0"));
        assert!(excl_line("00"));
        assert!(excl_line("96"));
        assert!(!excl_line("12"));
        assert!(!excl_line("A1"));
    }
}
