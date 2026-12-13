//! Real RSシステム (行政事業レビューオープンデータ) CSV parser.
//!
//! Reads UTF-8 (with BOM) CSV datasets across multiple fiscal years (`data/rs/<year>/csv/`),
//! deduplicating by `(fiscal_year, project_id)` to prevent multi-policy/multi-account
//! budget double counting, backfilling realized execution amounts from subsequent review years,
//! pivoting long-format `3-1` KPIs, and extracting `5-1`/`5-2`/`5-3` expenditure graphs.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct ParsedRsProject {
    pub fiscal_year: i32,
    pub project_id: String,
    pub ministry: String,
    pub bureau: String,
    pub division: String,
    pub project_name: String,
    pub start_year: Option<i32>,
    pub end_year: Option<i32>,
    pub summary: String,
    pub purpose: String,
    pub current_issue: String,
    pub budget_year: Option<i32>,
    pub initial_budget: i64,
    pub supplementary_budget: i64,
    pub carryover: i64,
    pub reserve_fund: i64,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
    pub next_year_request: i64,
    pub is_fund: bool,
    pub account_category: String,
    pub implementation_method: String,
    pub related_laws_json: Value,
    pub policy_tags_json: Value,
    pub raw_json: Value,
}

#[derive(Debug, Clone)]
pub struct ParsedRsExpenditure {
    pub fiscal_year: i32,
    pub project_id: String,
    pub block_id: String,
    pub block_name: String,
    pub recipient_name: String,
    pub corporate_number: String,
    pub location: String,
    pub amount: i64,
    pub block_total_amount: i64,
    pub contract_method: String,
    pub bidder_count: Option<i32>,
    pub is_single_bid: bool,
    pub expense_category: String,
    pub purpose: String,
    pub is_other_recipient: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedRsExpenditureLink {
    pub fiscal_year: i32,
    pub project_id: String,
    pub from_block_id: String,
    pub from_block_name: String,
    pub to_block_id: String,
    pub to_block_name: String,
    pub amount: i64,
    pub flow_type: String,
}

#[derive(Debug, Clone)]
pub struct ParsedRsKpi {
    pub fiscal_year: i32,
    pub project_id: String,
    pub kpi_type: String,
    pub indicator_name: String,
    pub unit: String,
    pub target_year: Option<i32>,
    pub target_value: String,
    pub actual_value: String,
    pub achievement_rate: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedRsDataset {
    pub projects: Vec<ParsedRsProject>,
    pub expenditures: Vec<ParsedRsExpenditure>,
    pub expenditure_links: Vec<ParsedRsExpenditureLink>,
    pub kpis: Vec<ParsedRsKpi>,
}

#[derive(Debug, Clone, Default)]
struct BudgetYearSnapshot {
    budget_year: i32,
    initial_budget: i64,
    supplementary_budget: i64,
    carryover: i64,
    reserve_fund: i64,
    total_budget: i64,
    execution_amount: Option<i64>,
    execution_rate: Option<f64>,
    next_year_request: i64,
    account_category: String,
    change_reason: String,
}

fn open_csv_utf8_bom(path: &Path) -> Result<csv::Reader<std::io::Cursor<Vec<u8>>>> {
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    // Strip UTF-8 BOM if present
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(0..3);
    }
    let reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(std::io::Cursor::new(bytes));
    Ok(reader)
}

fn header_index_map(headers: &csv::StringRecord) -> HashMap<String, usize> {
    let mut map = HashMap::with_capacity(headers.len());
    for (idx, h) in headers.iter().enumerate() {
        let clean = h.trim().trim_start_matches('\u{feff}');
        map.entry(clean.to_string()).or_insert(idx);
    }
    map
}

fn get_col<'a>(rec: &'a csv::StringRecord, map: &HashMap<String, usize>, names: &[&str]) -> &'a str {
    for &name in names {
        if let Some(&idx) = map.get(name) {
            if let Some(val) = rec.get(idx) {
                return val.trim();
            }
        }
    }
    ""
}

fn parse_opt_i64(s: &str) -> Option<i64> {
    let clean: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',' && *c != '，')
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            '－' | '−' => '-',
            '．' => '.',
            _ => c,
        })
        .collect();
    if clean.is_empty() || clean == "-" {
        return None;
    }
    if let Ok(v) = clean.parse::<i64>() {
        return Some(v);
    }
    clean.parse::<f64>().ok().map(|f| f.round() as i64)
}

fn parse_opt_i32(s: &str) -> Option<i32> {
    parse_opt_i64(s).and_then(|v| i32::try_from(v).ok())
}

fn parse_opt_f64(s: &str) -> Option<f64> {
    let clean: String = s
        .trim()
        .trim_end_matches('%')
        .trim_end_matches('％')
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',' && *c != '，')
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            '－' | '−' => '-',
            '．' => '.',
            _ => c,
        })
        .collect();
    if clean.is_empty() || clean == "-" {
        return None;
    }
    clean.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_bool(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_uppercase().as_str(),
        "TRUE" | "1" | "YES" | "○" | "〇"
    )
}

fn clean_corporate_number(raw: &str) -> String {
    let digits: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || ('０'..='９').contains(c))
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            _ => c,
        })
        .collect();
    if digits.len() == 13 {
        digits
    } else {
        String::new()
    }
}

fn detect_single_bid(contract_method: &str, bidder_count: Option<i32>, reason_col: &str) -> bool {
    if bidder_count == Some(1) {
        return true;
    }
    if !reason_col.trim().is_empty() {
        return true;
    }
    let cm = contract_method.trim();
    cm.contains("随意契約") || cm.contains("一者応札") || cm.contains("一者応募")
}

fn find_csv_with_prefix(csv_dir: &Path, prefix: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(csv_dir).ok()?;
    let mut matches: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()) == Some("csv")
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(prefix))
        })
        .collect();
    matches.sort();
    matches.into_iter().next()
}

/// Discover all year subdirectories under `rs_root` (e.g. `data/rs/2024/csv`).
pub fn discover_rs_year_dirs(rs_root: &Path) -> Vec<(i32, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(rs_root) else {
        return Vec::new();
    };
    let mut years = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Ok(yr) = name.parse::<i32>() {
            let csv_dir = path.join("csv");
            if csv_dir.is_dir() {
                years.push((yr, csv_dir));
            } else {
                years.push((yr, path));
            }
        }
    }
    years.sort_by_key(|(yr, _)| *yr);
    years
}

/// Parse all discovered RS CSV years under `rs_root` (`data/rs/`).
pub fn parse_rs_directory(rs_root: &Path) -> Result<ParsedRsDataset> {
    let year_dirs = discover_rs_year_dirs(rs_root);
    if year_dirs.is_empty() {
        return Ok(ParsedRsDataset::default());
    }

    // Store projects keyed by (fiscal_year, project_id)
    let mut projects_map: BTreeMap<(i32, String), ParsedRsProject> = BTreeMap::new();
    // Store per-(sheet_fy, project_id, budget_year) snapshots from 2-1
    let mut budget_snapshots: HashMap<(i32, String), BTreeMap<i32, BudgetYearSnapshot>> =
        HashMap::new();
    // Also index realized executions by (budget_year, project_id) across ALL sheets
    // so FY2026 sheet backfills FY2025 actual execution, and FY2025 backfills FY2024!
    let mut realized_exec_by_budget_year: HashMap<(i32, String), (i64, Option<f64>)> =
        HashMap::new();

    let mut all_expenditures: Vec<ParsedRsExpenditure> = Vec::new();
    let mut all_links: Vec<ParsedRsExpenditureLink> = Vec::new();
    let mut all_kpis: Vec<ParsedRsKpi> = Vec::new();

    for (dir_year, csv_dir) in &year_dirs {
        tracing::info!(fiscal_year = dir_year, dir = %csv_dir.display(), "Parsing RS CSV directory");

        // 1. Parse 1-2 (事業概要等) — authoritative project catalog (deduplicated by (fy, project_id))
        let mut major_expenses: HashMap<(i32, String), BTreeSet<String>> = HashMap::new();
        if let Some(p12) = find_csv_with_prefix(csv_dir, "1-2_") {
            let mut rdr = open_csv_utf8_bom(&p12)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                if pid.is_empty() {
                    continue;
                }
                let major = get_col(&rec, &hmap, &["主要経費"]);
                if !major.is_empty() {
                    major_expenses
                        .entry((fy, pid.clone()))
                        .or_default()
                        .insert(major.to_string());
                }

                let key = (fy, pid.clone());
                if projects_map.contains_key(&key) {
                    continue;
                }

                let sheet_type = get_col(&rec, &hmap, &["シート種別"]);
                let project_name = get_col(&rec, &hmap, &["事業名"]).to_string();
                let ministry = {
                    let m = get_col(&rec, &hmap, &["府省庁"]);
                    if !m.is_empty() {
                        m.to_string()
                    } else {
                        get_col(&rec, &hmap, &["政策所管府省庁", "所管府省庁"]).to_string()
                    }
                };
                let bureau = get_col(&rec, &hmap, &["局・庁"]).to_string();
                let division = {
                    let mut parts = Vec::new();
                    for col in ["部", "課", "室"] {
                        let v = get_col(&rec, &hmap, &[col]);
                        if !v.is_empty() {
                            parts.push(v);
                        }
                    }
                    parts.join(" ")
                };
                let purpose = get_col(&rec, &hmap, &["事業の目的"]).to_string();
                let current_issue = get_col(&rec, &hmap, &["現状・課題"]).to_string();
                let summary = get_col(&rec, &hmap, &["事業の概要"]).to_string();
                let start_year = parse_opt_i32(get_col(&rec, &hmap, &["事業開始年度"]));
                let end_year = parse_opt_i32(get_col(&rec, &hmap, &["事業終了（予定）年度"]));
                let overview_url = get_col(&rec, &hmap, &["事業概要URL"]).to_string();
                let category = get_col(&rec, &hmap, &["事業区分"]).to_string();
                let old_id = get_col(&rec, &hmap, &["旧事業番号"]).to_string();

                let mut impl_methods = Vec::new();
                for (col, label) in [
                    ("実施方法ー直接実施", "直接実施"),
                    ("実施方法ー補助", "補助"),
                    ("実施方法ー負担", "負担"),
                    ("実施方法ー交付", "交付"),
                    ("実施方法ー分担金・拠出金", "分担金・拠出金"),
                    ("実施方法ーその他", "その他"),
                ] {
                    if parse_bool(get_col(&rec, &hmap, &[col])) {
                        impl_methods.push(label);
                    }
                }
                let implementation_method = impl_methods.join("・");

                let is_fund = sheet_type.contains("基金")
                    || project_name.contains("基金")
                    || summary.contains("基金を造成")
                    || summary.contains("基金事業")
                    || purpose.contains("基金を造成");

                projects_map.insert(
                    key,
                    ParsedRsProject {
                        fiscal_year: fy,
                        project_id: pid,
                        ministry,
                        bureau,
                        division,
                        project_name,
                        start_year,
                        end_year,
                        summary,
                        purpose,
                        current_issue,
                        budget_year: Some(fy),
                        initial_budget: 0,
                        supplementary_budget: 0,
                        carryover: 0,
                        reserve_fund: 0,
                        total_budget: 0,
                        execution_amount: 0,
                        execution_rate: None,
                        next_year_request: 0,
                        is_fund,
                        account_category: String::new(),
                        implementation_method,
                        related_laws_json: json!([]),
                        policy_tags_json: json!([]),
                        raw_json: json!({
                            "sheet_type": sheet_type,
                            "project_category": category,
                            "overview_url": overview_url,
                            "old_project_id": old_id,
                        }),
                    },
                );
            }
        }

        // Fallback fill from 1-1 for any project missing from 1-2
        if let Some(p11) = find_csv_with_prefix(csv_dir, "1-1_") {
            let mut rdr = open_csv_utf8_bom(&p11)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                if pid.is_empty() {
                    continue;
                }
                projects_map.entry((fy, pid.clone())).or_insert_with(|| {
                    let project_name = get_col(&rec, &hmap, &["事業名"]).to_string();
                    let ministry = {
                        let m = get_col(&rec, &hmap, &["府省庁"]);
                        if !m.is_empty() {
                            m.to_string()
                        } else {
                            get_col(&rec, &hmap, &["所管府省庁"]).to_string()
                        }
                    };
                    let bureau = get_col(&rec, &hmap, &["局・庁"]).to_string();
                    let division = get_col(&rec, &hmap, &["課"]).to_string();
                    let is_fund = project_name.contains("基金");
                    ParsedRsProject {
                        fiscal_year: fy,
                        project_id: pid,
                        ministry,
                        bureau,
                        division,
                        project_name,
                        start_year: None,
                        end_year: None,
                        summary: String::new(),
                        purpose: String::new(),
                        current_issue: String::new(),
                        budget_year: Some(fy),
                        initial_budget: 0,
                        supplementary_budget: 0,
                        carryover: 0,
                        reserve_fund: 0,
                        total_budget: 0,
                        execution_amount: 0,
                        execution_rate: None,
                        next_year_request: 0,
                        is_fund,
                        account_category: String::new(),
                        implementation_method: String::new(),
                        related_laws_json: json!([]),
                        policy_tags_json: json!([]),
                        raw_json: json!({}),
                    }
                });
            }
        }

        // Attach major_expenses into raw_json
        for (key, exps) in major_expenses {
            if let Some(proj) = projects_map.get_mut(&key) {
                if let Some(obj) = proj.raw_json.as_object_mut() {
                    let list: Vec<String> = exps.into_iter().collect();
                    obj.insert("major_expenses".to_string(), json!(list));
                }
            }
        }

        // 2. Parse 1-3 (政策・施策、法令等)
        if let Some(p13) = find_csv_with_prefix(csv_dir, "1-3_") {
            let mut laws_map: HashMap<(i32, String), BTreeSet<String>> = HashMap::new();
            let mut tags_map: HashMap<(i32, String), BTreeSet<String>> = HashMap::new();
            let mut rdr = open_csv_utf8_bom(&p13)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]);
                if pid.is_empty() {
                    continue;
                }
                let key = (fy, pid.to_string());

                let law_name = get_col(&rec, &hmap, &["法令名"]);
                if !law_name.is_empty() && law_name != "なし" {
                    let art = get_col(&rec, &hmap, &["条"]);
                    let label = if !art.is_empty() {
                        format!("{law_name} {art}")
                    } else {
                        law_name.to_string()
                    };
                    laws_map.entry(key.clone()).or_default().insert(label);
                }

                let policy = get_col(&rec, &hmap, &["政策"]);
                let measure = get_col(&rec, &hmap, &["施策"]);
                if !policy.is_empty() && !policy.contains("いずれの政策・施策にも関連しない") && policy != "なし" {
                    tags_map.entry(key.clone()).or_default().insert(policy.to_string());
                }
                if !measure.is_empty() && measure != "なし" {
                    tags_map.entry(key).or_default().insert(measure.to_string());
                }
            }

            for (key, laws) in laws_map {
                if let Some(proj) = projects_map.get_mut(&key) {
                    let list: Vec<String> = laws.into_iter().collect();
                    proj.related_laws_json = json!(list);
                }
            }
            for (key, tags) in tags_map {
                if let Some(proj) = projects_map.get_mut(&key) {
                    let list: Vec<String> = tags.into_iter().collect();
                    proj.policy_tags_json = json!(list);
                }
            }
        }

        // 3. Parse 2-1 (予算・執行サマリ) — deduplicate by (fy, project_id, budget_year)
        if let Some(p21) = find_csv_with_prefix(csv_dir, "2-1_") {
            let mut rdr = open_csv_utf8_bom(&p21)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                let Some(by) = parse_opt_i32(get_col(&rec, &hmap, &["予算年度"])) else {
                    continue;
                };
                if pid.is_empty() {
                    continue;
                }

                let by_map = budget_snapshots.entry((fy, pid.clone())).or_default();
                let acct = get_col(&rec, &hmap, &["会計区分", "会計"]);
                if let Some(existing) = by_map.get_mut(&by) {
                    // Merge account_category labels across multi-account rows without double-counting totals
                    if !acct.is_empty() && !existing.account_category.contains(acct) {
                        if existing.account_category.is_empty() {
                            existing.account_category = acct.to_string();
                        } else {
                            existing.account_category.push('・');
                            existing.account_category.push_str(acct);
                        }
                    }
                    continue;
                }

                let initial = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["当初予算（一般会計・特別会計合計）", "当初予算"],
                ))
                .unwrap_or(0);
                let supp = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["補正予算（一般会計・特別会計合計）"],
                ))
                .unwrap_or(0);
                let carryover = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["前年度から繰越し（一般会計・特別会計合計）"],
                ))
                .unwrap_or(0);
                let reserve = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["予備費等（一般会計・特別会計合計）"],
                ))
                .unwrap_or(0);
                let total_raw = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["計（一般会計・特別会計歳出予算現額合計）"],
                ));
                let total = total_raw.unwrap_or(initial + supp + carryover + reserve);
                let exec_amt = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["執行額（一般会計・特別会計合計）"],
                ));
                let exec_rate = parse_opt_f64(get_col(&rec, &hmap, &["執行率"])).or_else(|| {
                    exec_amt.and_then(|e| {
                        if total > 0 {
                            Some(((e as f64 / total as f64) * 1000.0).round() / 10.0)
                        } else {
                            None
                        }
                    })
                });
                let next_req = parse_opt_i64(get_col(
                    &rec,
                    &hmap,
                    &["翌年度要求額（一般会計・特別会計合計）"],
                ))
                .unwrap_or(0);
                let reason = get_col(&rec, &hmap, &["主な増減理由"]).to_string();

                if let Some(e) = exec_amt {
                    // Prefer the most recent review sheet's execution figure for (budget_year, pid)
                    realized_exec_by_budget_year.insert((by, pid.clone()), (e, exec_rate));
                }

                by_map.insert(
                    by,
                    BudgetYearSnapshot {
                        budget_year: by,
                        initial_budget: initial,
                        supplementary_budget: supp,
                        carryover,
                        reserve_fund: reserve,
                        total_budget: total,
                        execution_amount: exec_amt,
                        execution_rate: exec_rate,
                        next_year_request: next_req,
                        account_category: acct.to_string(),
                        change_reason: reason,
                    },
                );
            }
        }

        // 4. Parse 3-1 (目標・実績 KPI) — pivot long format rows per (fy, pid, item_no)
        if let Some(p31) = find_csv_with_prefix(csv_dir, "3-1_") {
            #[derive(Default)]
            struct KpiBuilder {
                kpi_type: String,
                indicator_name: String,
                unit: String,
                note: String,
                targets: BTreeMap<i32, String>,
                actuals: BTreeMap<i32, String>,
                rates: BTreeMap<i32, f64>,
                target_years: Vec<i32>,
            }

            let mut kpi_acc: BTreeMap<(i32, String, String), KpiBuilder> = BTreeMap::new();
            let mut rdr = open_csv_utf8_bom(&p31)?;
            let headers = rdr.headers()?.clone();
            let hmap = header_index_map(&headers);

            // Detect year columns dynamically (e.g., "2007".."2060")
            let year_cols: Vec<(i32, usize)> = headers
                .iter()
                .enumerate()
                .filter_map(|(idx, h)| {
                    let t = h.trim();
                    t.parse::<i32>()
                        .ok()
                        .filter(|y| (2000..=2100).contains(y))
                        .map(|y| (y, idx))
                })
                .collect();

            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                let item_no = get_col(&rec, &hmap, &["アクティビティ・アウトプット・アウトカムの番号"]).to_string();
                if pid.is_empty() || item_no.is_empty() {
                    continue;
                }

                let kind_base = get_col(&rec, &hmap, &["種別（アクティビティ・アウトプット・アウトカム）"]);
                let period = get_col(&rec, &hmap, &["アウトカムの期間"]);
                let metric_row_type = get_col(&rec, &hmap, &["目標年度／目標値／実績値／達成率"]);
                let indicator = get_col(&rec, &hmap, &["活動指標／成果指標"]);
                let goal_desc = get_col(
                    &rec,
                    &hmap,
                    &[
                        "活動目標／成果目標",
                        "アクティビティ／活動目標／成果目標",
                        "アクティビティの内容",
                    ],
                );
                let unit = get_col(&rec, &hmap, &["単位"]);

                // Skip pure activity narrative rows that have no indicator & no metric row type
                if indicator.is_empty() && metric_row_type.is_empty() {
                    continue;
                }

                let entry = kpi_acc.entry((fy, pid, item_no)).or_default();
                if entry.kpi_type.is_empty() {
                    entry.kpi_type = if !period.is_empty() {
                        format!("{period}{kind_base}")
                    } else {
                        kind_base.to_string()
                    };
                }
                if entry.indicator_name.is_empty() {
                    entry.indicator_name = if !indicator.is_empty() {
                        indicator.to_string()
                    } else {
                        goal_desc.to_string()
                    };
                }
                if entry.unit.is_empty() && !unit.is_empty() {
                    entry.unit = unit.to_string();
                }
                if entry.note.is_empty() && !goal_desc.is_empty() && goal_desc != entry.indicator_name {
                    entry.note = goal_desc.to_string();
                }

                for &(yr, col_idx) in &year_cols {
                    let val = rec.get(col_idx).map(str::trim).unwrap_or("");
                    if val.is_empty() {
                        continue;
                    }
                    match metric_row_type {
                        "目標年度" => {
                            if parse_bool(val) || val == "○" || val == "〇" || val == "目標年度" {
                                entry.target_years.push(yr);
                            }
                        }
                        "目標値" => {
                            entry.targets.insert(yr, val.to_string());
                        }
                        "実績値" => {
                            entry.actuals.insert(yr, val.to_string());
                        }
                        "達成率" => {
                            if let Some(r) = parse_opt_f64(val) {
                                entry.rates.insert(yr, r);
                            }
                        }
                        _ => {}
                    }
                }
            }

            for ((fy, pid, _item_no), b) in kpi_acc {
                if b.indicator_name.trim().is_empty() {
                    continue;
                }
                // Choose the most recent year with an actual value or achievement rate, else latest target year
                let best_year = b
                    .actuals
                    .keys()
                    .rev()
                    .copied()
                    .find(|y| *y <= fy)
                    .or_else(|| b.rates.keys().rev().copied().find(|y| *y <= fy))
                    .or_else(|| b.targets.keys().rev().copied().find(|y| *y <= fy))
                    .or_else(|| b.target_years.last().copied())
                    .or_else(|| b.targets.keys().next_back().copied());

                let target_val = best_year
                    .and_then(|y| b.targets.get(&y))
                    .or_else(|| b.targets.values().next_back())
                    .cloned()
                    .unwrap_or_default();
                let actual_val = best_year
                    .and_then(|y| b.actuals.get(&y))
                    .or_else(|| b.actuals.values().next_back())
                    .cloned()
                    .unwrap_or_default();
                let ach_rate = best_year
                    .and_then(|y| b.rates.get(&y).copied())
                    .or_else(|| b.rates.values().next_back().copied())
                    .or_else(|| {
                        // Compute ratio if both target and actual are positive numbers
                        let t = parse_opt_f64(&target_val)?;
                        let a = parse_opt_f64(&actual_val)?;
                        if t > 0.0 && a >= 0.0 {
                            Some(((a / t) * 1000.0).round() / 10.0)
                        } else {
                            None
                        }
                    });

                all_kpis.push(ParsedRsKpi {
                    fiscal_year: fy,
                    project_id: pid,
                    kpi_type: b.kpi_type,
                    indicator_name: b.indicator_name,
                    unit: b.unit,
                    target_year: best_year.or_else(|| b.target_years.last().copied()),
                    target_value: target_val,
                    actual_value: actual_val,
                    achievement_rate: ach_rate,
                    note: b.note,
                });
            }
        }

        // 5. Parse 5-3 (費目・使途) into a lookup map to enrich 5-1 expenditure rows
        let mut expense_meta: HashMap<(i32, String, String, String), (String, String)> =
            HashMap::new();
        if let Some(p53) = find_csv_with_prefix(csv_dir, "5-3_") {
            let mut rdr = open_csv_utf8_bom(&p53)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                let bid = get_col(&rec, &hmap, &["支出先ブロック番号"]).to_string();
                let rname = get_col(&rec, &hmap, &["支出先名"]).to_string();
                let himoku = get_col(&rec, &hmap, &["費目"]).to_string();
                let shito = get_col(&rec, &hmap, &["使途"]).to_string();
                if !pid.is_empty() && (!himoku.is_empty() || !shito.is_empty()) {
                    expense_meta
                        .entry((fy, pid, bid, rname))
                        .or_insert((himoku, shito));
                }
            }
        }

        // 6. Parse 5-1 (支出先・支出情報)
        let mut block_totals: HashMap<(i32, String, String), i64> = HashMap::new();
        if let Some(p51) = find_csv_with_prefix(csv_dir, "5-1_") {
            let mut rdr = open_csv_utf8_bom(&p51)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                if pid.is_empty() {
                    continue;
                }
                let block_id = get_col(&rec, &hmap, &["支出先ブロック番号"]).to_string();
                let block_name = get_col(&rec, &hmap, &["支出先ブロック名"]).to_string();
                let recipient_name = get_col(&rec, &hmap, &["支出先名"]).to_string();
                let corp_no = clean_corporate_number(get_col(&rec, &hmap, &["法人番号"]));
                let location = get_col(&rec, &hmap, &["所在地"]).to_string();
                let is_other = parse_bool(get_col(&rec, &hmap, &["その他支出先"]));

                let block_total =
                    parse_opt_i64(get_col(&rec, &hmap, &["ブロックの合計支出額"])).unwrap_or(0);
                let contract_amt = parse_opt_i64(get_col(&rec, &hmap, &["金額"]));
                let recipient_total =
                    parse_opt_i64(get_col(&rec, &hmap, &["支出先の合計支出額"]));
                let amount = contract_amt
                    .or(recipient_total)
                    .unwrap_or(0)
                    .max(0);

                // Skip totally blank placeholder rows
                if block_id.is_empty() && recipient_name.is_empty() && amount == 0 {
                    continue;
                }

                if !block_id.is_empty() {
                    let btot = block_totals
                        .entry((fy, pid.clone(), block_id.clone()))
                        .or_insert(0);
                    if block_total > *btot {
                        *btot = block_total;
                    } else if *btot == 0 {
                        *btot += amount;
                    }
                }

                let contract_method = {
                    let base = get_col(&rec, &hmap, &["契約方式等"]);
                    let spec = get_col(&rec, &hmap, &["具体的な契約方式等"]);
                    if !spec.is_empty() && spec != base {
                        format!("{base}（{spec}）")
                    } else {
                        base.to_string()
                    }
                };
                let bidder_count = parse_opt_i32(get_col(&rec, &hmap, &["入札者数"]));
                let reason_col = get_col(
                    &rec,
                    &hmap,
                    &["一者応札・一者応募又は競争性のない随意契約となった理由及び改善策（支出額10億円以上）"],
                );
                let is_single_bid = detect_single_bid(&contract_method, bidder_count, reason_col);

                let contract_summary = get_col(&rec, &hmap, &["契約概要"]);
                let role_desc = get_col(&rec, &hmap, &["事業を行う上での役割"]);
                let (mut expense_category, mut purpose) = expense_meta
                    .get(&(fy, pid.clone(), block_id.clone(), recipient_name.clone()))
                    .cloned()
                    .unwrap_or_default();
                if purpose.is_empty() {
                    purpose = if !contract_summary.is_empty() {
                        contract_summary.to_string()
                    } else {
                        role_desc.to_string()
                    };
                }
                if expense_category.is_empty() && !role_desc.is_empty() {
                    expense_category = role_desc.chars().take(40).collect();
                }

                all_expenditures.push(ParsedRsExpenditure {
                    fiscal_year: fy,
                    project_id: pid,
                    block_id,
                    block_name,
                    recipient_name,
                    corporate_number: corp_no,
                    location,
                    amount,
                    block_total_amount: block_total,
                    contract_method,
                    bidder_count,
                    is_single_bid,
                    expense_category,
                    purpose,
                    is_other_recipient: is_other,
                });
            }
        }

        // 7. Parse 5-2 (支出ブロックのつながり)
        if let Some(p52) = find_csv_with_prefix(csv_dir, "5-2_") {
            let mut rdr = open_csv_utf8_bom(&p52)?;
            let hmap = header_index_map(rdr.headers()?);
            for rec in rdr.records().flatten() {
                let fy = parse_opt_i32(get_col(&rec, &hmap, &["事業年度"])).unwrap_or(*dir_year);
                let pid = get_col(&rec, &hmap, &["予算事業ID"]).to_string();
                let to_block_id = get_col(&rec, &hmap, &["支出先の支出先ブロック"]).to_string();
                if pid.is_empty() || to_block_id.is_empty() {
                    continue;
                }
                let from_ministry = parse_bool(get_col(&rec, &hmap, &["担当組織からの支出"]));
                let from_block_id = if from_ministry {
                    String::new()
                } else {
                    get_col(&rec, &hmap, &["支出元の支出先ブロック"]).to_string()
                };
                let from_block_name = get_col(&rec, &hmap, &["支出元の支出先ブロック名"]).to_string();
                let to_block_name = get_col(&rec, &hmap, &["支出先の支出先ブロック名"]).to_string();
                let note = get_col(&rec, &hmap, &["資金の流れの補足情報"]);
                let flow_type = if !note.is_empty() {
                    note.chars().take(80).collect()
                } else if from_block_id.is_empty() {
                    "直接支出".to_string()
                } else {
                    "再委託・資金移転".to_string()
                };
                let amount = *block_totals
                    .get(&(fy, pid.clone(), to_block_id.clone()))
                    .unwrap_or(&0);

                all_links.push(ParsedRsExpenditureLink {
                    fiscal_year: fy,
                    project_id: pid,
                    from_block_id,
                    from_block_name,
                    to_block_id,
                    to_block_name,
                    amount,
                    flow_type,
                });
            }
        }
    }

    // Reconcile 2-1 budget & realized execution data into `projects_map`
    for ((fy, pid), proj) in projects_map.iter_mut() {
        let Some(by_map) = budget_snapshots.get(&(*fy, pid.clone())) else {
            continue;
        };

        // Select budget row for `budget_year = fy`, fallback to most recent available year <= fy
        let budget_snap = by_map
            .get(fy)
            .or_else(|| by_map.range(..=*fy).next_back().map(|(_, s)| s))
            .or_else(|| by_map.values().next_back());

        if let Some(snap) = budget_snap {
            proj.budget_year = Some(snap.budget_year);
            proj.initial_budget = snap.initial_budget;
            proj.supplementary_budget = snap.supplementary_budget;
            proj.carryover = snap.carryover;
            proj.reserve_fund = snap.reserve_fund;
            proj.total_budget = snap.total_budget;
            proj.next_year_request = snap.next_year_request;
            proj.account_category = snap.account_category.clone();

            // Populate execution_amount & execution_rate:
            // 1. Direct execution on the chosen budget_year row
            // 2. Realized execution for the EXACT same budget_year from a later RS review sheet (e.g., RS2026 -> FY2025!)
            // 3. Fallback to reviewed prior year (fy - 1) on the current review sheet (e.g. RS2026 reviewing FY2025!)
            if let Some(exec_amt) = snap.execution_amount {
                proj.execution_amount = exec_amt;
                proj.execution_rate = snap.execution_rate;
            } else if let Some((realized_amt, realized_rate)) =
                realized_exec_by_budget_year.get(&(snap.budget_year, pid.clone()))
            {
                proj.execution_amount = *realized_amt;
                proj.execution_rate = *realized_rate;
            } else if let Some(prev_snap) = by_map.get(&(fy - 1)) {
                if let Some(exec_amt) = prev_snap.execution_amount {
                    proj.execution_amount = exec_amt;
                    proj.execution_rate = prev_snap.execution_rate;
                }
            }
        }

        // Persist complete multi-year budget timeline into `raw_json`
        let history: Vec<Value> = by_map
            .values()
            .map(|s| {
                json!({
                    "budget_year": s.budget_year,
                    "initial_budget": s.initial_budget,
                    "supplementary_budget": s.supplementary_budget,
                    "carryover": s.carryover,
                    "reserve_fund": s.reserve_fund,
                    "total_budget": s.total_budget,
                    "execution_amount": s.execution_amount,
                    "execution_rate": s.execution_rate,
                    "next_year_request": s.next_year_request,
                    "change_reason": s.change_reason,
                })
            })
            .collect();
        if let Some(obj) = proj.raw_json.as_object_mut() {
            obj.insert("budget_history".to_string(), json!(history));
        }
    }

    Ok(ParsedRsDataset {
        projects: projects_map.into_values().collect(),
        expenditures: all_expenditures,
        expenditure_links: all_links,
        kpis: all_kpis,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rs_csv_dedup_and_bom() {
        let dir = tempfile::tempdir().unwrap();
        let csv_dir = dir.path().join("2025/csv");
        std::fs::create_dir_all(&csv_dir).unwrap();

        // 1-2 with UTF-8 BOM and duplicate project_id across 2 主要経費 rows
        let c12 = "\u{feff}シート種別,事業年度,予算事業ID,事業名,府省庁の建制順,政策所管府省庁,府省庁,局・庁,部,課,室,班,係,事業の目的,現状・課題,事業の概要,事業概要URL,事業区分,事業開始年度,開始年度不明,事業終了（予定）年度,終了予定なし,主要経費,備考,実施方法ー直接実施,実施方法ー補助\n\
レビューシート,2025,10,テストデジタル事業,1,デジタル庁,デジタル庁,戦略・組織,,企画課,,,,目的A,課題A,概要A,https://example.go.jp,前年度事業,2022,FALSE,,TRUE,経費A,,TRUE,FALSE\n\
レビューシート,2025,10,テストデジタル事業,1,デジタル庁,デジタル庁,戦略・組織,,企画課,,,,目的A,課題A,概要A,https://example.go.jp,前年度事業,2022,FALSE,,TRUE,経費B,,TRUE,FALSE\n";
        std::fs::write(csv_dir.join("1-2_RS_2025_基本情報_事業概要等.csv"), c12).unwrap();

        // 2-1 with duplicate accounts for same (2025, 10, 2025)
        let c21 = "\u{feff}シート種別,事業年度,予算事業ID,事業名,予算年度,当初予算（一般会計・特別会計合計）,補正予算（一般会計・特別会計合計）,前年度から繰越し（一般会計・特別会計合計）,予備費等（一般会計・特別会計合計）,計（一般会計・特別会計歳出予算現額合計）,執行額（一般会計・特別会計合計）,執行率,翌年度要求額（一般会計・特別会計合計）,主な増減理由,会計区分\n\
レビューシート,2025,10,テストデジタル事業,2025,1000000000,200000000,0,0,1200000000,,,1300000000,拡充,一般会計\n\
レビューシート,2025,10,テストデジタル事業,2025,1000000000,200000000,0,0,1200000000,,,1300000000,拡充,特別会計\n\
レビューシート,2025,10,テストデジタル事業,2024,900000000,0,0,0,900000000,720000000,80.0,1000000000,,一般会計\n";
        std::fs::write(csv_dir.join("2-1_RS_2025_予算・執行_サマリ.csv"), c21).unwrap();

        let ds = parse_rs_directory(dir.path()).unwrap();
        assert_eq!(ds.projects.len(), 1);
        let p = &ds.projects[0];
        assert_eq!(p.fiscal_year, 2025);
        assert_eq!(p.project_id, "10");
        assert_eq!(p.total_budget, 1_200_000_000);
        assert_eq!(p.execution_amount, 720_000_000);
        assert_eq!(p.execution_rate, Some(80.0));
        assert!(p.account_category.contains("一般会計"));
        assert!(p.account_category.contains("特別会計"));
    }
}
