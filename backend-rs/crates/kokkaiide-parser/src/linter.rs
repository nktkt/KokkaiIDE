//! Fiscal & Governance Linter generating deterministic IDE diagnostics for RS projects.
//!
//! Implemented rules:
//! - `DEEP_SUBCONTRACT`: 支出ブロック再委託深度 >= 3
//! - `SINGLE_BID_HIGH`: 随意契約・一者応札比率が高い高額支出
//! - `LOW_EXECUTION`: 執行率 < 60% または巨額繰越・不用
//! - `KPI_DRIFT`: 前年度比で KPI 指標変更・未達かつ予算増額
//! - `POLICY_OVERLAP`: 他省庁と同一法人・類似テーマの重複事業

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::money_graph::{build_money_graph, ExpenditureLinkInput, ExpenditureNodeInput};
use crate::speech_analyzer::format_yen_short;

#[derive(Debug, Clone)]
pub struct LintProjectInput {
    pub fiscal_year: i32,
    pub project_id: String,
    pub ministry: String,
    pub project_name: String,
    pub total_budget: i64,
    pub carryover: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
    pub next_year_request: i64,
}

#[derive(Debug, Clone)]
pub struct LintKpiInput {
    pub fiscal_year: i32,
    pub project_id: String,
    pub kpi_type: String,
    pub indicator_name: String,
    pub achievement_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticFinding {
    pub id: String,
    pub rule_code: String,
    pub rule_label: String,
    pub severity: String, // "error" | "warning" | "info"
    pub target_type: String,
    pub target_id: String,
    pub fiscal_year: i32,
    pub ministry: String,
    pub project_name: String,
    pub title: String,
    pub detail: String,
    pub metrics_json: Value,
}

pub fn rule_label_for(code: &str) -> &'static str {
    match code {
        "DEEP_SUBCONTRACT" => "多重再委託（深度3以上）",
        "SINGLE_BID_HIGH" => "高額・随意契約／一者応札偏重",
        "LOW_EXECUTION" => "低執行率・巨額繰越／不用",
        "KPI_DRIFT" => "KPI未達・指標変更と予算増額",
        "POLICY_OVERLAP" => "省庁横断・同一法人重複事業",
        _ => "財政・行政健全性診断",
    }
}

/// Run all 5 Fiscal & Governance Linter rules across an entire dataset of RS projects.
pub fn run_fiscal_linter(
    projects: &[LintProjectInput],
    expenditures: &HashMap<(i32, String), Vec<ExpenditureNodeInput>>,
    links: &HashMap<(i32, String), Vec<ExpenditureLinkInput>>,
    kpis: &HashMap<(i32, String), Vec<LintKpiInput>>,
) -> Vec<DiagnosticFinding> {
    let mut findings: Vec<DiagnosticFinding> = Vec::new();

    // Index projects by project_id across fiscal years for YoY KPI_DRIFT detection
    let mut by_project_id: HashMap<&str, Vec<&LintProjectInput>> = HashMap::new();
    for p in projects {
        by_project_id.entry(p.project_id.as_str()).or_default().push(p);
    }
    for list in by_project_id.values_mut() {
        list.sort_by_key(|p| p.fiscal_year);
    }

    // Track (fiscal_year, corporate_number) -> list of (ministry, project_id, project_name, amount)
    let mut corp_ministry_map: HashMap<(i32, String), Vec<(String, String, String, i64, String)>> =
        HashMap::new();

    for p in projects {
        let key = (p.fiscal_year, p.project_id.clone());
        let exps = expenditures.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let lnks = links.get(&key).map(Vec::as_slice).unwrap_or(&[]);

        // Accumulate corporate-number receipts for POLICY_OVERLAP
        let mut per_corp_amount: HashMap<String, (i64, String)> = HashMap::new();
        for e in exps {
            let cn = e.corporate_number.trim();
            if cn.len() == 13 && e.amount > 0 {
                let entry = per_corp_amount
                    .entry(cn.to_string())
                    .or_insert_with(|| (0, e.recipient_name.clone()));
                entry.0 += e.amount;
                if entry.1.is_empty() && !e.recipient_name.is_empty() {
                    entry.1 = e.recipient_name.clone();
                }
            }
        }
        for (cn, (amt, rname)) in per_corp_amount {
            if amt >= 100_000_000 {
                corp_ministry_map
                    .entry((p.fiscal_year, cn))
                    .or_default()
                    .push((
                        p.ministry.clone(),
                        p.project_id.clone(),
                        p.project_name.clone(),
                        amt,
                        rname,
                    ));
            }
        }

        // Rule 1: DEEP_SUBCONTRACT (depth >= 3)
        if !lnks.is_empty() {
            let graph = build_money_graph(&p.ministry, &p.project_name, exps, lnks);
            if graph.max_depth >= 3 {
                let severity = if graph.max_depth >= 4 {
                    "error"
                } else {
                    "warning"
                };
                findings.push(DiagnosticFinding {
                    id: format!("DEEP_SUBCONTRACT:{}:{}", p.fiscal_year, p.project_id),
                    rule_code: "DEEP_SUBCONTRACT".into(),
                    rule_label: rule_label_for("DEEP_SUBCONTRACT").into(),
                    severity: severity.into(),
                    target_type: "project".into(),
                    target_id: p.project_id.clone(),
                    fiscal_year: p.fiscal_year,
                    ministry: p.ministry.clone(),
                    project_name: p.project_name.clone(),
                    title: format!(
                        "支出ブロック再委託深度 {} 階層を検出（{}）",
                        graph.max_depth,
                        graph.deepest_path.join(" → ")
                    ),
                    detail: format!(
                        "事業「{}」（{}・{}年度）で支出ブロック数 {}、最大再委託深度 {}（最深経路: {}）が確認されました。中抜きリスクやガバナンス低下の精査対象です。",
                        p.project_name,
                        p.ministry,
                        p.fiscal_year,
                        graph.block_count,
                        graph.max_depth,
                        graph.deepest_path.join(" → ")
                    ),
                    metrics_json: json!({
                        "max_depth": graph.max_depth,
                        "block_count": graph.block_count,
                        "deepest_path": graph.deepest_path,
                        "total_expenditure": graph.total_expenditure,
                        "has_cycle": graph.has_cycle,
                    }),
                });
            }
        }

        // Rule 2: SINGLE_BID_HIGH (single-bid / 随意契約 ratio high & large expenditure)
        let total_exp: i64 = exps.iter().map(|e| e.amount.max(0)).sum();
        let single_bid_amt: i64 = exps
            .iter()
            .filter(|e| e.is_single_bid)
            .map(|e| e.amount.max(0))
            .sum();
        if total_exp >= 100_000_000 && single_bid_amt >= 100_000_000 {
            let ratio = (single_bid_amt as f64) / (total_exp as f64);
            if ratio >= 0.70 || (single_bid_amt >= 1_000_000_000 && ratio >= 0.50) {
                let severity = if single_bid_amt >= 1_000_000_000 && ratio >= 0.80 {
                    "error"
                } else {
                    "warning"
                };
                findings.push(DiagnosticFinding {
                    id: format!("SINGLE_BID_HIGH:{}:{}", p.fiscal_year, p.project_id),
                    rule_code: "SINGLE_BID_HIGH".into(),
                    rule_label: rule_label_for("SINGLE_BID_HIGH").into(),
                    severity: severity.into(),
                    target_type: "project".into(),
                    target_id: p.project_id.clone(),
                    fiscal_year: p.fiscal_year,
                    ministry: p.ministry.clone(),
                    project_name: p.project_name.clone(),
                    title: format!(
                        "随意契約・一者応札比率 {:.1}%（対象額 {}）",
                        ratio * 100.0,
                        format_yen_short(single_bid_amt)
                    ),
                    detail: format!(
                        "支出総額 {} のうち {}（{:.1}%）が随意契約または一者応札となっています。競争性の確保・仕様書見直しの検証が必要です。",
                        format_yen_short(total_exp),
                        format_yen_short(single_bid_amt),
                        ratio * 100.0
                    ),
                    metrics_json: json!({
                        "total_expenditure": total_exp,
                        "single_bid_amount": single_bid_amt,
                        "single_bid_ratio": (ratio * 1000.0).round() / 10.0,
                    }),
                });
            }
        }

        // Rule 3: LOW_EXECUTION (execution_rate < 60% or large carryover/unused)
        let eff_rate = p.execution_rate.or_else(|| {
            if p.total_budget > 0 && p.execution_amount >= 0 {
                Some((p.execution_amount as f64) / (p.total_budget as f64) * 100.0)
            } else {
                None
            }
        });
        let unused_amt = (p.total_budget - p.execution_amount).max(0);
        let carryover_ratio = if p.total_budget > 0 {
            (p.carryover.max(0) as f64) / (p.total_budget as f64)
        } else {
            0.0
        };
        let is_low_exec =
            p.total_budget >= 100_000_000 && eff_rate.is_some_and(|r| r >= 0.0 && r < 60.0);
        let is_huge_carryover =
            p.carryover >= 500_000_000 && carryover_ratio >= 0.40;

        if is_low_exec || is_huge_carryover {
            let rate_val = eff_rate.unwrap_or(0.0);
            let severity = if (p.total_budget >= 1_000_000_000 && rate_val < 40.0)
                || unused_amt >= 5_000_000_000
            {
                "error"
            } else {
                "warning"
            };
            findings.push(DiagnosticFinding {
                id: format!("LOW_EXECUTION:{}:{}", p.fiscal_year, p.project_id),
                rule_code: "LOW_EXECUTION".into(),
                rule_label: rule_label_for("LOW_EXECUTION").into(),
                severity: severity.into(),
                target_type: "project".into(),
                target_id: p.project_id.clone(),
                fiscal_year: p.fiscal_year,
                ministry: p.ministry.clone(),
                project_name: p.project_name.clone(),
                title: format!(
                    "執行率 {:.1}%・未執行/繰越規模 {}（予算現額 {}）",
                    rate_val,
                    format_yen_short(unused_amt.max(p.carryover)),
                    format_yen_short(p.total_budget)
                ),
                detail: format!(
                    "歳出予算現額 {} に対し執行額は {}（執行率 {:.1}%、繰越額 {}）。過大計上または執行遅延の要因分析が求められます。",
                    format_yen_short(p.total_budget),
                    format_yen_short(p.execution_amount),
                    rate_val,
                    format_yen_short(p.carryover)
                ),
                metrics_json: json!({
                    "total_budget": p.total_budget,
                    "execution_amount": p.execution_amount,
                    "execution_rate": (rate_val * 10.0).round() / 10.0,
                    "carryover": p.carryover,
                    "unused_amount": unused_amt,
                }),
            });
        }
    }

    // Rule 4: KPI_DRIFT
    // Case A: Multi-year same project_id where budget increased >= 10% YoY while KPI missed (<80%) or indicators drifted
    // Case B: Single-year snapshot where next_year_request >= total_budget * 1.10 while current KPI achievement < 70%
    let mut emitted_kpi_drift: HashSet<(i32, String)> = HashSet::new();
    for (_pid, years) in &by_project_id {
        for pair in years.windows(2) {
            let prev = pair[0];
            let curr = pair[1];
            if prev.total_budget <= 0 || curr.total_budget <= 0 {
                continue;
            }
            let budget_growth =
                ((curr.total_budget - prev.total_budget) as f64) / (prev.total_budget as f64);
            if budget_growth < 0.10 || curr.total_budget < 100_000_000 {
                continue;
            }

            let prev_kpis = kpis
                .get(&(prev.fiscal_year, prev.project_id.clone()))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let curr_kpis = kpis
                .get(&(curr.fiscal_year, curr.project_id.clone()))
                .map(Vec::as_slice)
                .unwrap_or(&[]);

            let prev_names: HashSet<&str> = prev_kpis
                .iter()
                .map(|k| k.indicator_name.trim())
                .filter(|s| !s.is_empty())
                .collect();
            let curr_names: HashSet<&str> = curr_kpis
                .iter()
                .map(|k| k.indicator_name.trim())
                .filter(|s| !s.is_empty())
                .collect();

            let union_len = prev_names.union(&curr_names).count();
            let inter_len = prev_names.intersection(&curr_names).count();
            let indicator_changed =
                !prev_names.is_empty() && !curr_names.is_empty() && union_len > 0 && (inter_len as f64 / union_len as f64) < 0.5;

            let min_ach = prev_kpis
                .iter()
                .chain(curr_kpis.iter())
                .filter_map(|k| k.achievement_rate)
                .filter(|r| *r >= 0.0)
                .fold(f64::INFINITY, f64::min);
            let kpi_missed = min_ach.is_finite() && min_ach < 80.0;

            if indicator_changed || kpi_missed {
                emitted_kpi_drift.insert((curr.fiscal_year, curr.project_id.clone()));
                let reason = match (indicator_changed, kpi_missed) {
                    (true, true) => format!("KPI指標変更かつ達成率 {:.1}% 未達のまま予算が +{:.1}% 増額", min_ach, budget_growth * 100.0),
                    (true, false) => format!("前年度からKPI指標構成が大幅変更される一方、予算が +{:.1}% 増額", budget_growth * 100.0),
                    (false, true) => format!("KPI達成率 {:.1}% 未達のまま予算が +{:.1}% 増額", min_ach, budget_growth * 100.0),
                    _ => unreachable!(),
                };
                findings.push(DiagnosticFinding {
                    id: format!("KPI_DRIFT:{}:{}", curr.fiscal_year, curr.project_id),
                    rule_code: "KPI_DRIFT".into(),
                    rule_label: rule_label_for("KPI_DRIFT").into(),
                    severity: if kpi_missed && budget_growth >= 0.30 {
                        "error".into()
                    } else {
                        "warning".into()
                    },
                    target_type: "project".into(),
                    target_id: curr.project_id.clone(),
                    fiscal_year: curr.fiscal_year,
                    ministry: curr.ministry.clone(),
                    project_name: curr.project_name.clone(),
                    title: reason.clone(),
                    detail: format!(
                        "事業「{}」は {}年度 {} → {}年度 {}（+{:.1}%）へ増額されています。{}",
                        curr.project_name,
                        prev.fiscal_year,
                        format_yen_short(prev.total_budget),
                        curr.fiscal_year,
                        format_yen_short(curr.total_budget),
                        budget_growth * 100.0,
                        reason
                    ),
                    metrics_json: json!({
                        "prev_fiscal_year": prev.fiscal_year,
                        "prev_budget": prev.total_budget,
                        "curr_budget": curr.total_budget,
                        "budget_growth_pct": (budget_growth * 1000.0).round() / 10.0,
                        "indicator_changed": indicator_changed,
                        "min_achievement_rate": if min_ach.is_finite() { Some((min_ach * 10.0).round() / 10.0) } else { None },
                    }),
                });
            }
        }
    }

    // Single-year KPI_DRIFT check: next_year_request grows >= 15% despite KPI achievement < 70%
    for p in projects {
        if emitted_kpi_drift.contains(&(p.fiscal_year, p.project_id.clone())) {
            continue;
        }
        if p.total_budget < 100_000_000 || p.next_year_request <= 0 {
            continue;
        }
        let req_growth =
            ((p.next_year_request - p.total_budget) as f64) / (p.total_budget as f64);
        if req_growth < 0.15 {
            continue;
        }
        let curr_kpis = kpis
            .get(&(p.fiscal_year, p.project_id.clone()))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let min_ach = curr_kpis
            .iter()
            .filter_map(|k| k.achievement_rate)
            .filter(|r| *r >= 0.0)
            .fold(f64::INFINITY, f64::min);
        if min_ach.is_finite() && min_ach < 70.0 {
            findings.push(DiagnosticFinding {
                id: format!("KPI_DRIFT:{}:{}", p.fiscal_year, p.project_id),
                rule_code: "KPI_DRIFT".into(),
                rule_label: rule_label_for("KPI_DRIFT").into(),
                severity: "warning".into(),
                target_type: "project".into(),
                target_id: p.project_id.clone(),
                fiscal_year: p.fiscal_year,
                ministry: p.ministry.clone(),
                project_name: p.project_name.clone(),
                title: format!(
                    "KPI達成率 {:.1}% 未達の一方、翌年度要求額が +{:.1}% 増額",
                    min_ach,
                    req_growth * 100.0
                ),
                detail: format!(
                    "事業「{}」のKPI最低達成率は {:.1}% ですが、翌年度予算要求額は {}（当年度予算比 +{:.1}%）となっています。",
                    p.project_name,
                    min_ach,
                    format_yen_short(p.next_year_request),
                    req_growth * 100.0
                ),
                metrics_json: json!({
                    "curr_budget": p.total_budget,
                    "next_year_request": p.next_year_request,
                    "request_growth_pct": (req_growth * 1000.0).round() / 10.0,
                    "min_achievement_rate": (min_ach * 10.0).round() / 10.0,
                }),
            });
        }
    }

    // Rule 5: POLICY_OVERLAP (same corporate_number receiving >= 1億円 from >= 2 ministries in same FY)
    let mut overlap_sorted: BTreeMap<(i32, String), Vec<(String, String, String, i64, String)>> =
        corp_ministry_map.into_iter().collect();

    for ((fy, corp_no), records) in overlap_sorted.iter_mut() {
        records.sort_by(|a, b| b.3.cmp(&a.3));
        let ministries: BTreeSet<&str> = records
            .iter()
            .map(|(m, _, _, _, _)| m.as_str())
            .filter(|m| !m.is_empty())
            .collect();
        if ministries.len() < 2 {
            continue;
        }
        let total_amt: i64 = records.iter().map(|r| r.3).sum();
        if total_amt < 500_000_000 {
            continue;
        }
        let recipient_name = records
            .iter()
            .find(|r| !r.4.is_empty())
            .map(|r| r.4.clone())
            .unwrap_or_else(|| corp_no.clone());
        let top = &records[0];
        let min_list: Vec<&str> = ministries.into_iter().collect();
        let proj_ids: Vec<&str> = records.iter().take(6).map(|r| r.1.as_str()).collect();

        findings.push(DiagnosticFinding {
            id: format!("POLICY_OVERLAP:{fy}:{corp_no}"),
            rule_code: "POLICY_OVERLAP".into(),
            rule_label: rule_label_for("POLICY_OVERLAP").into(),
            severity: if min_list.len() >= 4 || total_amt >= 10_000_000_000 {
                "warning".into()
            } else {
                "info".into()
            },
            target_type: "recipient".into(),
            target_id: corp_no.clone(),
            fiscal_year: *fy,
            ministry: top.0.clone(),
            project_name: format!("{}（{}府省庁・{}事業）", recipient_name, min_list.len(), records.len()),
            title: format!(
                "同一法人「{}」へ {} 府省庁から計 {} の重複・横断支出",
                recipient_name,
                min_list.len(),
                format_yen_short(total_amt)
            ),
            detail: format!(
                "法人番号 {}（{}）は {}年度に {}（計 {} 府省庁・{} 事業）から合計 {} を受領しています。省庁間での事業重複・共同調達の余地を確認してください。",
                corp_no,
                recipient_name,
                fy,
                min_list.join("、"),
                min_list.len(),
                records.len(),
                format_yen_short(total_amt)
            ),
            metrics_json: json!({
                "corporate_number": corp_no,
                "recipient_name": recipient_name,
                "ministry_count": min_list.len(),
                "ministries": min_list,
                "project_count": records.len(),
                "sample_project_ids": proj_ids,
                "total_amount": total_amt,
            }),
        });
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linter_detects_all_five_rules() {
        let projects = vec![
            LintProjectInput {
                fiscal_year: 2023,
                project_id: "P1".into(),
                ministry: "経済産業省".into(),
                project_name: "DX推進事業".into(),
                total_budget: 1_000_000_000,
                carryover: 100_000_000,
                execution_amount: 800_000_000,
                execution_rate: Some(80.0),
                next_year_request: 1_500_000_000,
            },
            LintProjectInput {
                fiscal_year: 2024,
                project_id: "P1".into(),
                ministry: "経済産業省".into(),
                project_name: "DX推進事業".into(),
                total_budget: 1_500_000_000,
                carryover: 700_000_000,
                execution_amount: 600_000_000,
                execution_rate: Some(40.0),
                next_year_request: 1_600_000_000,
            },
            LintProjectInput {
                fiscal_year: 2024,
                project_id: "P2".into(),
                ministry: "デジタル庁".into(),
                project_name: "共通基盤整備事業".into(),
                total_budget: 800_000_000,
                carryover: 0,
                execution_amount: 750_000_000,
                execution_rate: Some(93.8),
                next_year_request: 800_000_000,
            },
        ];

        let mut exps = HashMap::new();
        exps.insert(
            (2024, "P1".into()),
            vec![
                ExpenditureNodeInput {
                    block_id: "A".into(),
                    block_name: "1次".into(),
                    recipient_name: "株式会社共通ベンダー".into(),
                    corporate_number: "1234567890123".into(),
                    amount: 500_000_000,
                    block_total_amount: 500_000_000,
                    contract_method: "随意契約".into(),
                    bidder_count: Some(1),
                    is_single_bid: true,
                    expense_category: "委託費".into(),
                },
                ExpenditureNodeInput {
                    block_id: "B".into(),
                    block_name: "2次".into(),
                    recipient_name: "株式会社サブ".into(),
                    corporate_number: "2234567890123".into(),
                    amount: 300_000_000,
                    block_total_amount: 300_000_000,
                    contract_method: "随意契約".into(),
                    bidder_count: Some(1),
                    is_single_bid: true,
                    expense_category: "委託費".into(),
                },
                ExpenditureNodeInput {
                    block_id: "C".into(),
                    block_name: "3次".into(),
                    recipient_name: "株式会社孫請け".into(),
                    corporate_number: "3234567890123".into(),
                    amount: 100_000_000,
                    block_total_amount: 100_000_000,
                    contract_method: "随意契約".into(),
                    bidder_count: Some(1),
                    is_single_bid: true,
                    expense_category: "委託費".into(),
                },
            ],
        );
        exps.insert(
            (2024, "P2".into()),
            vec![ExpenditureNodeInput {
                block_id: "A".into(),
                block_name: "直接".into(),
                recipient_name: "株式会社共通ベンダー".into(),
                corporate_number: "1234567890123".into(),
                amount: 400_000_000,
                block_total_amount: 400_000_000,
                contract_method: "一般競争入札".into(),
                bidder_count: Some(4),
                is_single_bid: false,
                expense_category: "委託費".into(),
            }],
        );

        let mut links = HashMap::new();
        links.insert(
            (2024, "P1".into()),
            vec![
                ExpenditureLinkInput {
                    from_block_id: "A".into(),
                    from_block_name: "1次".into(),
                    to_block_id: "B".into(),
                    to_block_name: "2次".into(),
                    amount: 300_000_000,
                    flow_type: "再委託".into(),
                },
                ExpenditureLinkInput {
                    from_block_id: "B".into(),
                    from_block_name: "2次".into(),
                    to_block_id: "C".into(),
                    to_block_name: "3次".into(),
                    amount: 100_000_000,
                    flow_type: "再々委託".into(),
                },
            ],
        );

        let mut kpis = HashMap::new();
        kpis.insert(
            (2023, "P1".into()),
            vec![LintKpiInput {
                fiscal_year: 2023,
                project_id: "P1".into(),
                kpi_type: "成果目標".into(),
                indicator_name: "導入団体数".into(),
                achievement_rate: Some(55.0),
            }],
        );
        kpis.insert(
            (2024, "P1".into()),
            vec![LintKpiInput {
                fiscal_year: 2024,
                project_id: "P1".into(),
                kpi_type: "成果目標".into(),
                indicator_name: "満足度指数".into(),
                achievement_rate: Some(60.0),
            }],
        );

        let results = run_fiscal_linter(&projects, &exps, &links, &kpis);
        let codes: HashSet<&str> = results.iter().map(|r| r.rule_code.as_str()).collect();
        assert!(codes.contains("DEEP_SUBCONTRACT"));
        assert!(codes.contains("SINGLE_BID_HIGH"));
        assert!(codes.contains("LOW_EXECUTION"));
        assert!(codes.contains("KPI_DRIFT"));
        assert!(codes.contains("POLICY_OVERLAP"));
    }
}
