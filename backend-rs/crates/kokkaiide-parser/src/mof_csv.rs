//! 財務省 予算書データベース (MOF Budget CSV) parser.
//!
//! Reads `data/mof/<year>/csv/*.csv`, auto-detects expenditure (`歳出`) vs revenue (`歳入`)
//! sheets strictly by CSV headers (handling FY2025 `supplementary_special` `a`/`b` swap),
//! and converts `千円` values into exact Japanese Yen (`i64`, multiplying by `1_000`).

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct ParsedMofBudget {
    pub fiscal_year: i32,
    pub budget_type: String,
    pub account_type: String,
    pub account_name: String,
    pub ministry: String,
    pub organization: String,
    pub item_code: String,
    pub item_name: String,
    pub subitem_name: String,
    pub amount: i64,
    pub prev_amount: i64,
    pub note: String,
}

fn open_csv_clean(path: &Path) -> Result<csv::Reader<std::io::Cursor<Vec<u8>>>> {
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(0..3);
    }
    let reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(std::io::Cursor::new(bytes));
    Ok(reader)
}

fn parse_thousand_yen(raw: &str) -> i64 {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',' && *c != '，')
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            '－' | '−' | '△' => '-',
            _ => c,
        })
        .collect();
    if clean.is_empty() || clean == "-" {
        return 0;
    }
    clean
        .parse::<i64>()
        .map(|k| k.saturating_mul(1_000))
        .unwrap_or(0)
}

fn infer_file_meta(fname: &str, dir_year: i32) -> (i32, &'static str, &'static str) {
    let lower = fname.to_ascii_lowercase();
    let budget_type = if lower.contains("supplementary") {
        "補正予算"
    } else {
        "当初予算"
    };
    let account_type = if lower.contains("special") {
        "特別会計"
    } else if lower.contains("agency") {
        "政府関係機関"
    } else {
        "一般会計"
    };
    (dir_year, budget_type, account_type)
}

/// Detect whether a MOF CSV header represents expenditure (`歳出` / `支出`) rather than revenue (`歳入` / `収入`).
fn is_expenditure_header(headers: &[String]) -> bool {
    let has_exp_col = headers.iter().any(|h| {
        h.contains("主要経費別分類コード")
            || h.contains("使途別分類コード")
            || h == "組織"
            || h == "業務"
    });
    let has_rev_col = headers.iter().any(|h| h == "部名" || h == "款名" || h == "主管");
    has_exp_col && !has_rev_col
}

fn discover_mof_csv_files(mof_root: &Path) -> Vec<(i32, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(mof_root) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(yr) = name.parse::<i32>() else {
            continue;
        };
        let csv_dir = if p.join("csv").is_dir() {
            p.join("csv")
        } else {
            p
        };
        if let Ok(csv_entries) = std::fs::read_dir(&csv_dir) {
            for ce in csv_entries.flatten() {
                let cp = ce.path();
                if cp.extension().and_then(|e| e.to_str()) == Some("csv") {
                    files.push((yr, cp));
                }
            }
        }
    }
    files.sort();
    files
}

/// Parse all MOF expenditure CSV files under `mof_root` (`data/mof/`).
pub fn parse_mof_directory(mof_root: &Path) -> Result<Vec<ParsedMofBudget>> {
    let files = discover_mof_csv_files(mof_root);
    let mut out: Vec<ParsedMofBudget> = Vec::new();

    for (dir_year, path) in files {
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let (fy, budget_type, account_type) = infer_file_meta(fname, dir_year);

        let mut rdr = open_csv_clean(&path)?;
        let headers: Vec<String> = rdr
            .headers()?
            .iter()
            .map(|h| h.trim().trim_start_matches('\u{feff}').to_string())
            .collect();

        if !is_expenditure_header(&headers) {
            continue;
        }

        let hmap: HashMap<&str, usize> = headers
            .iter()
            .enumerate()
            .map(|(i, h)| (h.as_str(), i))
            .collect();

        let get_idx = |candidates: &[&str]| -> Option<usize> {
            for &c in candidates {
                if let Some(&i) = hmap.get(c) {
                    return Some(i);
                }
            }
            None
        };

        let ministry_idx = get_idx(&["所管", "政府関係機関", "共管所管名"]);
        let org_idx = get_idx(&["組織", "業務", "共管組織名", "特別会計"]);
        let acct_name_idx = get_idx(&["特別会計", "勘定"]);
        let sub_acct_idx = get_idx(&["勘定"]);
        let code_idx = get_idx(&["項コード"]);
        let item_idx = get_idx(&["項名"]);
        let subitem_idx = get_idx(&["目名"]);

        // Detect amount & prev_amount columns dynamically
        let (amount_idx, prev_idx) = if budget_type == "補正予算" {
            let amt = headers
                .iter()
                .position(|h| h.starts_with("改令和") || h.contains("補正後"))
                .or_else(|| {
                    headers
                        .iter()
                        .position(|h| h.contains("補正要求差引額") || h.contains("補正予定差引額"))
                });
            let prev = headers
                .iter()
                .position(|h| h.contains("成立予算額"));
            (amt, prev)
        } else {
            let amt = headers.iter().position(|h| {
                h.contains("要求額") || h.contains("予定額") || h.contains("年度予算額")
            });
            let prev = headers
                .iter()
                .position(|h| h.contains("前年度予算額"));
            (amt, prev)
        };

        let Some(amt_i) = amount_idx else {
            continue;
        };

        for rec in rdr.records().flatten() {
            let cell = |idx: Option<usize>| -> &str {
                idx.and_then(|i| rec.get(i)).map(str::trim).unwrap_or("")
            };

            let ministry = cell(ministry_idx).to_string();
            let organization = cell(org_idx).to_string();
            let item_code = cell(code_idx).to_string();
            let item_name = cell(item_idx).to_string();
            let subitem_name = cell(subitem_idx).to_string();
            if ministry.is_empty() && item_name.is_empty() {
                continue;
            }

            let account_name = match (account_type, cell(acct_name_idx), cell(sub_acct_idx)) {
                ("特別会計", a, s) if !a.is_empty() && !s.is_empty() && a != s => {
                    format!("{a}（{s}）")
                }
                ("特別会計", a, _) if !a.is_empty() => a.to_string(),
                _ => account_type.to_string(),
            };

            let amount = parse_thousand_yen(cell(Some(amt_i)));
            let prev_amount = parse_thousand_yen(cell(prev_idx));

            out.push(ParsedMofBudget {
                fiscal_year: fy,
                budget_type: budget_type.to_string(),
                account_type: account_type.to_string(),
                account_name,
                ministry,
                organization,
                item_code,
                item_name,
                subitem_name,
                amount,
                prev_amount,
                note: fname.to_string(),
            });
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mof_csv_thousand_yen_and_revenue_filter() {
        let dir = tempfile::tempdir().unwrap();
        let csv_dir = dir.path().join("2025/csv");
        std::fs::create_dir_all(&csv_dir).unwrap();

        // Revenue file (should be skipped)
        let rev = "主管,部コード,款コード,項コード,目コード,部名,款名,項名,目名,令和7年度予算額(千円),前年度予算額(千円),比較増△減額(千円)\n\
国会,5,1,01,01,雑収入,国有財産利用収入,貸付料,土地貸付料,1000,900,100\n";
        std::fs::write(csv_dir.join("initial_general_DL202511001a.csv"), rev).unwrap();

        // Expenditure file (should be ingested * 1000)
        let exp = "所管,組織,項コード,主要経費別分類コード,項名,目名,令和7年度要求額(千円),前年度予算額(千円),比較増△減額(千円)\n\
デジタル庁,デジタル庁,001,95,情報システム整備費,情報処理業務庁費,54000000,49000000,5000000\n";
        std::fs::write(csv_dir.join("initial_general_DL202511001b.csv"), exp).unwrap();

        let rows = parse_mof_directory(dir.path()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].ministry, "デジタル庁");
        assert_eq!(rows[0].amount, 54_000_000_000);
        assert_eq!(rows[0].prev_amount, 49_000_000_000);
    }
}
