//! Expenditure Money Call Graph builder & subcontract depth calculator.
//!
//! Combines RS `5-1` expenditure recipients (`rs_expenditures`) with RS `5-2`
//! inter-block links (`rs_expenditure_links`) to construct a directed flow graph
//! from the implementing ministry down through primary contractors, subcontractors,
//! and sub-subcontractors (再委託 / 再々委託).

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ExpenditureNodeInput {
    pub block_id: String,
    pub block_name: String,
    pub recipient_name: String,
    pub corporate_number: String,
    pub amount: i64,
    pub block_total_amount: i64,
    pub contract_method: String,
    pub bidder_count: Option<i32>,
    pub is_single_bid: bool,
    pub expense_category: String,
}

#[derive(Debug, Clone)]
pub struct ExpenditureLinkInput {
    pub from_block_id: String,
    pub from_block_name: String,
    pub to_block_id: String,
    pub to_block_name: String,
    pub amount: i64,
    pub flow_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphRecipientSummary {
    pub recipient_name: String,
    pub corporate_number: String,
    pub amount: i64,
    pub contract_method: String,
    pub is_single_bid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphNode {
    pub id: String,
    pub block_id: String,
    pub label: String,
    pub node_type: String, // "ministry_root" | "block"
    pub depth: i32,
    pub total_amount: i64,
    pub recipient_count: i32,
    pub single_bid_amount: i64,
    pub single_bid_ratio: f64,
    pub top_recipients: Vec<MoneyGraphRecipientSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphEdge {
    pub source: String,
    pub target: String,
    pub amount: i64,
    pub flow_type: String,
    pub is_cycle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphAnalysis {
    pub nodes: Vec<MoneyGraphNode>,
    pub edges: Vec<MoneyGraphEdge>,
    pub max_depth: i32,
    pub block_count: i32,
    pub total_expenditure: i64,
    pub single_bid_total: i64,
    pub single_bid_ratio: f64,
    pub has_cycle: bool,
    pub deepest_path: Vec<String>,
}

fn normalize_block_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "0"
        || trimmed == "-"
        || trimmed == "－"
        || trimmed == "府省庁"
        || trimmed == "担当部局"
        || trimmed == "直接支出"
    {
        return String::new();
    }
    trimmed.to_string()
}

/// Build the Money Call Graph for a single `(fiscal_year, project_id)` pair.
pub fn build_money_graph(
    ministry_label: &str,
    project_name: &str,
    expenditures: &[ExpenditureNodeInput],
    links: &[ExpenditureLinkInput],
) -> MoneyGraphAnalysis {
    let root_id = "__ROOT__".to_string();
    let root_label = if ministry_label.trim().is_empty() {
        format!("事業主体 ({project_name})")
    } else {
        ministry_label.trim().to_string()
    };

    // Aggregate per-block metadata from 5-1 expenditures
    #[derive(Default)]
    struct BlockAgg {
        block_name: String,
        sum_recipient_amount: i64,
        declared_block_total: i64,
        single_bid_amount: i64,
        recipients: Vec<MoneyGraphRecipientSummary>,
    }

    let mut blocks: BTreeMap<String, BlockAgg> = BTreeMap::new();
    let mut global_exp_total: i64 = 0;
    let mut global_single_bid: i64 = 0;

    for exp in expenditures {
        let mut bkey = normalize_block_key(&exp.block_id);
        if bkey.is_empty() {
            bkey = if !exp.block_name.trim().is_empty() {
                exp.block_name.trim().to_string()
            } else {
                "DIRECT".to_string()
            };
        }
        let agg = blocks.entry(bkey).or_default();
        if agg.block_name.is_empty() && !exp.block_name.trim().is_empty() {
            agg.block_name = exp.block_name.trim().to_string();
        }
        if exp.block_total_amount > agg.declared_block_total {
            agg.declared_block_total = exp.block_total_amount;
        }
        agg.sum_recipient_amount += exp.amount.max(0);
        if exp.is_single_bid {
            agg.single_bid_amount += exp.amount.max(0);
            global_single_bid += exp.amount.max(0);
        }
        global_exp_total += exp.amount.max(0);

        if !exp.recipient_name.trim().is_empty() || !exp.corporate_number.trim().is_empty() {
            agg.recipients.push(MoneyGraphRecipientSummary {
                recipient_name: exp.recipient_name.trim().to_string(),
                corporate_number: exp.corporate_number.trim().to_string(),
                amount: exp.amount,
                contract_method: exp.contract_method.trim().to_string(),
                is_single_bid: exp.is_single_bid,
            });
        }
    }

    // Collect directed inter-block edges from 5-2 links
    let mut adj: HashMap<String, Vec<(String, i64, String)>> = HashMap::new();
    let mut in_degree: HashMap<String, usize> = HashMap::new();

    for lnk in links {
        let from_key = normalize_block_key(&lnk.from_block_id);
        let to_key = normalize_block_key(&lnk.to_block_id);
        if to_key.is_empty() {
            continue;
        }
        let to_agg = blocks.entry(to_key.clone()).or_default();
        if to_agg.block_name.is_empty() && !lnk.to_block_name.trim().is_empty() {
            to_agg.block_name = lnk.to_block_name.trim().to_string();
        }

        if from_key.is_empty() {
            // Explicit edge from government root to tier-1 block
            adj.entry(root_id.clone()).or_default().push((
                to_key.clone(),
                lnk.amount.max(0),
                if lnk.flow_type.trim().is_empty() {
                    "直接支出".to_string()
                } else {
                    lnk.flow_type.trim().to_string()
                },
            ));
        } else {
            let from_agg = blocks.entry(from_key.clone()).or_default();
            if from_agg.block_name.is_empty() && !lnk.from_block_name.trim().is_empty() {
                from_agg.block_name = lnk.from_block_name.trim().to_string();
            }
            if from_key != to_key {
                adj.entry(from_key.clone()).or_default().push((
                    to_key.clone(),
                    lnk.amount.max(0),
                    if lnk.flow_type.trim().is_empty() {
                        "再委託・資金移転".to_string()
                    } else {
                        lnk.flow_type.trim().to_string()
                    },
                ));
                *in_degree.entry(to_key.clone()).or_insert(0) += 1;
            }
        }
    }

    // Connect all top-level blocks (in_degree == 0) from root if not already connected from root
    let already_root_targets: HashSet<String> = adj
        .get(&root_id)
        .map(|v| v.iter().map(|(t, _, _)| t.clone()).collect())
        .unwrap_or_default();

    for (bkey, agg) in &blocks {
        if *in_degree.get(bkey).unwrap_or(&0) == 0 && !already_root_targets.contains(bkey) {
            let amt = if agg.declared_block_total > 0 {
                agg.declared_block_total
            } else {
                agg.sum_recipient_amount
            };
            adj.entry(root_id.clone())
                .or_default()
                .push((bkey.clone(), amt, "直接支出".to_string()));
        }
    }

    // If every block had in_degree > 0 (a pure cycle), attach all blocks to root to ensure traversal
    if !blocks.is_empty() && adj.get(&root_id).map(|v| v.is_empty()).unwrap_or(true) {
        for (bkey, agg) in &blocks {
            let amt = agg.declared_block_total.max(agg.sum_recipient_amount);
            adj.entry(root_id.clone())
                .or_default()
                .push((bkey.clone(), amt, "直接支出".to_string()));
        }
    }

    // Compute maximum simple-path depth from root using bounded DFS with cycle detection
    let mut depths: HashMap<String, i32> = HashMap::new();
    depths.insert(root_id.clone(), 0);
    let mut has_cycle = false;
    let mut cycle_edges: HashSet<(String, String)> = HashSet::new();
    let mut deepest_path: Vec<String> = Vec::new();
    let mut max_depth: i32 = 0;

    fn dfs(
        curr: &str,
        curr_depth: i32,
        adj: &HashMap<String, Vec<(String, i64, String)>>,
        on_stack: &mut HashSet<String>,
        path: &mut Vec<String>,
        depths: &mut HashMap<String, i32>,
        has_cycle: &mut bool,
        cycle_edges: &mut HashSet<(String, String)>,
        max_depth: &mut i32,
        deepest_path: &mut Vec<String>,
        steps: &mut usize,
    ) {
        if *steps > 10_000 || curr_depth > 16 {
            return;
        }
        *steps += 1;

        if curr_depth > *max_depth {
            *max_depth = curr_depth;
            *deepest_path = path.clone();
        }

        let Some(neighbors) = adj.get(curr) else {
            return;
        };

        for (next, _, _) in neighbors {
            if on_stack.contains(next) {
                *has_cycle = true;
                cycle_edges.insert((curr.to_string(), next.clone()));
                continue;
            }
            let next_depth = curr_depth + 1;
            let best_so_far = *depths.get(next).unwrap_or(&-1);
            if next_depth > best_so_far {
                depths.insert(next.clone(), next_depth);
                on_stack.insert(next.clone());
                path.push(next.clone());
                dfs(
                    next,
                    next_depth,
                    adj,
                    on_stack,
                    path,
                    depths,
                    has_cycle,
                    cycle_edges,
                    max_depth,
                    deepest_path,
                    steps,
                );
                path.pop();
                on_stack.remove(next);
            }
        }
    }

    let mut on_stack = HashSet::new();
    on_stack.insert(root_id.clone());
    let mut path = vec![root_id.clone()];
    let mut steps = 0usize;
    dfs(
        &root_id,
        0,
        &adj,
        &mut on_stack,
        &mut path,
        &mut depths,
        &mut has_cycle,
        &mut cycle_edges,
        &mut max_depth,
        &mut deepest_path,
        &mut steps,
    );

    // Build output nodes
    let mut nodes: Vec<MoneyGraphNode> = Vec::with_capacity(blocks.len() + 1);
    let root_total = if global_exp_total > 0 {
        global_exp_total
    } else {
        adj.get(&root_id)
            .map(|v| v.iter().map(|(_, a, _)| *a).sum())
            .unwrap_or(0)
    };
    let global_single_bid_ratio = if global_exp_total > 0 {
        (global_single_bid as f64) / (global_exp_total as f64)
    } else {
        0.0
    };

    nodes.push(MoneyGraphNode {
        id: root_id.clone(),
        block_id: "ROOT".to_string(),
        label: root_label,
        node_type: "ministry_root".to_string(),
        depth: 0,
        total_amount: root_total,
        recipient_count: 0,
        single_bid_amount: global_single_bid,
        single_bid_ratio: global_single_bid_ratio,
        top_recipients: Vec::new(),
    });

    for (bkey, mut agg) in blocks {
        let depth = *depths.get(&bkey).unwrap_or(&1);
        if depth > max_depth {
            max_depth = depth;
        }
        agg.recipients.sort_by(|a, b| b.amount.cmp(&a.amount));
        let recipient_count = agg.recipients.len() as i32;
        let total_amount = if agg.declared_block_total > 0 {
            agg.declared_block_total.max(agg.sum_recipient_amount)
        } else {
            agg.sum_recipient_amount
        };
        let sb_denom = agg.sum_recipient_amount.max(total_amount);
        let sb_ratio = if sb_denom > 0 {
            (agg.single_bid_amount as f64) / (sb_denom as f64)
        } else {
            0.0
        };
        let label = if agg.block_name.is_empty() {
            format!("支出ブロック {bkey}")
        } else {
            format!("{bkey}: {}", agg.block_name)
        };
        agg.recipients.truncate(10);

        nodes.push(MoneyGraphNode {
            id: bkey.clone(),
            block_id: bkey,
            label,
            node_type: "block".to_string(),
            depth,
            total_amount,
            recipient_count,
            single_bid_amount: agg.single_bid_amount,
            single_bid_ratio: sb_ratio,
            top_recipients: agg.recipients,
        });
    }

    nodes.sort_by(|a, b| {
        a.depth
            .cmp(&b.depth)
            .then_with(|| b.total_amount.cmp(&a.total_amount))
            .then_with(|| a.id.cmp(&b.id))
    });

    // Deduplicate and build edges
    let mut edge_map: BTreeMap<(String, String), (i64, String)> = BTreeMap::new();
    for (src, targets) in adj {
        for (dst, amt, ftype) in targets {
            let entry = edge_map
                .entry((src.clone(), dst.clone()))
                .or_insert_with(|| (0, ftype.clone()));
            entry.0 += amt;
            if entry.1.is_empty() && !ftype.is_empty() {
                entry.1 = ftype;
            }
        }
    }

    let edges: Vec<MoneyGraphEdge> = edge_map
        .into_iter()
        .map(|((source, target), (amount, flow_type))| {
            let is_cycle = cycle_edges.contains(&(source.clone(), target.clone()));
            MoneyGraphEdge {
                source,
                target,
                amount,
                flow_type,
                is_cycle,
            }
        })
        .collect();

    let block_count = (nodes.len().saturating_sub(1)) as i32;
    let deepest_clean: Vec<String> = deepest_path
        .into_iter()
        .filter(|id| id != &root_id)
        .collect();

    MoneyGraphAnalysis {
        nodes,
        edges,
        max_depth,
        block_count,
        total_expenditure: root_total,
        single_bid_total: global_single_bid,
        single_bid_ratio: global_single_bid_ratio,
        has_cycle,
        deepest_path: deepest_clean,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subcontract_depth_three_tiers() {
        let exps = vec![
            ExpenditureNodeInput {
                block_id: "A".into(),
                block_name: "事務局委託".into(),
                recipient_name: "一般社団法人A".into(),
                corporate_number: "1000000000001".into(),
                amount: 1_000_000_000,
                block_total_amount: 1_000_000_000,
                contract_method: "随意契約".into(),
                bidder_count: Some(1),
                is_single_bid: true,
                expense_category: "委託費".into(),
            },
            ExpenditureNodeInput {
                block_id: "B".into(),
                block_name: "再委託ブロック".into(),
                recipient_name: "株式会社B".into(),
                corporate_number: "1000000000002".into(),
                amount: 800_000_000,
                block_total_amount: 800_000_000,
                contract_method: "随意契約".into(),
                bidder_count: Some(1),
                is_single_bid: true,
                expense_category: "委託費".into(),
            },
            ExpenditureNodeInput {
                block_id: "C".into(),
                block_name: "再々委託ブロック".into(),
                recipient_name: "株式会社C".into(),
                corporate_number: "1000000000003".into(),
                amount: 500_000_000,
                block_total_amount: 500_000_000,
                contract_method: "一般競争入札".into(),
                bidder_count: Some(3),
                is_single_bid: false,
                expense_category: "委託費".into(),
            },
        ];
        let links = vec![
            ExpenditureLinkInput {
                from_block_id: "A".into(),
                from_block_name: "事務局委託".into(),
                to_block_id: "B".into(),
                to_block_name: "再委託ブロック".into(),
                amount: 800_000_000,
                flow_type: "再委託".into(),
            },
            ExpenditureLinkInput {
                from_block_id: "B".into(),
                from_block_name: "再委託ブロック".into(),
                to_block_id: "C".into(),
                to_block_name: "再々委託ブロック".into(),
                amount: 500_000_000,
                flow_type: "再々委託".into(),
            },
        ];

        let graph = build_money_graph("経済産業省", "テスト給付金事業", &exps, &links);
        assert_eq!(graph.max_depth, 3);
        assert_eq!(graph.block_count, 3);
        assert!(!graph.has_cycle);
        assert_eq!(graph.deepest_path, vec!["A", "B", "C"]);
        let node_c = graph.nodes.iter().find(|n| n.id == "C").unwrap();
        assert_eq!(node_c.depth, 3);
    }

    #[test]
    fn test_cycle_safe() {
        let links = vec![
            ExpenditureLinkInput {
                from_block_id: "A".into(),
                from_block_name: "Block A".into(),
                to_block_id: "B".into(),
                to_block_name: "Block B".into(),
                amount: 100,
                flow_type: "再委託".into(),
            },
            ExpenditureLinkInput {
                from_block_id: "B".into(),
                from_block_name: "Block B".into(),
                to_block_id: "A".into(),
                to_block_name: "Block A".into(),
                amount: 50,
                flow_type: "再委託".into(),
            },
        ];
        let graph = build_money_graph("総務省", "循環テスト", &[], &links);
        assert!(graph.has_cycle);
        assert_eq!(graph.max_depth, 2);
    }
}
