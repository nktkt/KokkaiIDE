//! Line-level and Japanese character-level diff engine powered by `similar`.
//!
//! Used for both:
//! - Year-over-year RS project text diffs (`summary`, `purpose`, `current_issue`, KPIs)
//! - Side-by-side Diet speech / written answer comparisons

use serde::{Deserialize, Serialize};
use similar::{DiffOp as SimOp, TextDiff};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffOp {
    Equal,
    Delete,
    Insert,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffSegment {
    pub op: DiffOp,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffRowType {
    Equal,
    Delete,
    Insert,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffRow {
    #[serde(rename = "type")]
    pub row_type: DiffRowType,
    pub old_line_no: Option<i32>,
    pub new_line_no: Option<i32>,
    pub old_segments: Vec<DiffSegment>,
    pub new_segments: Vec<DiffSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffStats {
    pub added: i32,
    pub deleted: i32,
    pub unchanged: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredTextDiff {
    pub rows: Vec<DiffRow>,
    pub stats: DiffStats,
}

fn split_lines_exact(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect()
}

fn merge_segments(segments: Vec<DiffSegment>) -> Vec<DiffSegment> {
    let mut merged: Vec<DiffSegment> = Vec::with_capacity(segments.len());
    for seg in segments {
        if seg.text.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            if last.op == seg.op {
                last.text.push_str(&seg.text);
                continue;
            }
        }
        merged.push(seg);
    }
    merged
}

/// Compute character-level inline segments between two modified Japanese lines.
pub fn compute_inline_segments(
    old_line: &str,
    new_line: &str,
    similarity_threshold: f64,
) -> (Vec<DiffSegment>, Vec<DiffSegment>) {
    if old_line == new_line {
        let seg = if old_line.is_empty() {
            Vec::new()
        } else {
            vec![DiffSegment {
                op: DiffOp::Equal,
                text: old_line.to_string(),
            }]
        };
        return (seg.clone(), seg);
    }
    if old_line.is_empty() {
        return (
            Vec::new(),
            vec![DiffSegment {
                op: DiffOp::Insert,
                text: new_line.to_string(),
            }],
        );
    }
    if new_line.is_empty() {
        return (
            vec![DiffSegment {
                op: DiffOp::Delete,
                text: old_line.to_string(),
            }],
            Vec::new(),
        );
    }

    let diff = TextDiff::from_chars(old_line, new_line);
    if (diff.ratio() as f64) < similarity_threshold {
        return (
            vec![DiffSegment {
                op: DiffOp::Delete,
                text: old_line.to_string(),
            }],
            vec![DiffSegment {
                op: DiffOp::Insert,
                text: new_line.to_string(),
            }],
        );
    }

    let old_slices = diff.old_slices();
    let new_slices = diff.new_slices();
    let mut old_segs = Vec::new();
    let mut new_segs = Vec::new();

    for op in diff.ops() {
        match *op {
            SimOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                let o_txt: String = old_slices[old_index..old_index + len].concat();
                let n_txt: String = new_slices[new_index..new_index + len].concat();
                old_segs.push(DiffSegment {
                    op: DiffOp::Equal,
                    text: o_txt,
                });
                new_segs.push(DiffSegment {
                    op: DiffOp::Equal,
                    text: n_txt,
                });
            }
            SimOp::Delete {
                old_index, old_len, ..
            } => {
                let o_txt: String = old_slices[old_index..old_index + old_len].concat();
                old_segs.push(DiffSegment {
                    op: DiffOp::Delete,
                    text: o_txt,
                });
            }
            SimOp::Insert {
                new_index, new_len, ..
            } => {
                let n_txt: String = new_slices[new_index..new_index + new_len].concat();
                new_segs.push(DiffSegment {
                    op: DiffOp::Insert,
                    text: n_txt,
                });
            }
            SimOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                let o_txt: String = old_slices[old_index..old_index + old_len].concat();
                let n_txt: String = new_slices[new_index..new_index + new_len].concat();
                old_segs.push(DiffSegment {
                    op: DiffOp::Delete,
                    text: o_txt,
                });
                new_segs.push(DiffSegment {
                    op: DiffOp::Insert,
                    text: n_txt,
                });
            }
        }
    }

    (merge_segments(old_segs), merge_segments(new_segs))
}

/// Compute structured side-by-side diff rows with character-level highlights.
pub fn compute_text_diff(from_text: &str, to_text: &str) -> StructuredTextDiff {
    let old_lines = split_lines_exact(from_text);
    let new_lines = split_lines_exact(to_text);

    let matcher = TextDiff::from_slices(&old_lines, &new_lines);
    let mut rows = Vec::new();
    let mut added = 0i32;
    let mut deleted = 0i32;
    let mut unchanged = 0i32;

    for op in matcher.ops() {
        match *op {
            SimOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for offset in 0..len {
                    let line = old_lines[old_index + offset];
                    let seg = if line.is_empty() {
                        Vec::new()
                    } else {
                        vec![DiffSegment {
                            op: DiffOp::Equal,
                            text: line.to_string(),
                        }]
                    };
                    rows.push(DiffRow {
                        row_type: DiffRowType::Equal,
                        old_line_no: Some((old_index + offset + 1) as i32),
                        new_line_no: Some((new_index + offset + 1) as i32),
                        old_segments: seg.clone(),
                        new_segments: seg,
                    });
                    unchanged += 1;
                }
            }
            SimOp::Delete {
                old_index, old_len, ..
            } => {
                for offset in 0..old_len {
                    let line = old_lines[old_index + offset];
                    rows.push(DiffRow {
                        row_type: DiffRowType::Delete,
                        old_line_no: Some((old_index + offset + 1) as i32),
                        new_line_no: None,
                        old_segments: if line.is_empty() {
                            Vec::new()
                        } else {
                            vec![DiffSegment {
                                op: DiffOp::Delete,
                                text: line.to_string(),
                            }]
                        },
                        new_segments: Vec::new(),
                    });
                    deleted += 1;
                }
            }
            SimOp::Insert {
                new_index, new_len, ..
            } => {
                for offset in 0..new_len {
                    let line = new_lines[new_index + offset];
                    rows.push(DiffRow {
                        row_type: DiffRowType::Insert,
                        old_line_no: None,
                        new_line_no: Some((new_index + offset + 1) as i32),
                        old_segments: Vec::new(),
                        new_segments: if line.is_empty() {
                            Vec::new()
                        } else {
                            vec![DiffSegment {
                                op: DiffOp::Insert,
                                text: line.to_string(),
                            }]
                        },
                    });
                    added += 1;
                }
            }
            SimOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                let paired = old_len.min(new_len);
                for k in 0..paired {
                    let o_line = old_lines[old_index + k];
                    let n_line = new_lines[new_index + k];
                    let (old_segs, new_segs) = compute_inline_segments(o_line, n_line, 0.35);
                    rows.push(DiffRow {
                        row_type: DiffRowType::Replace,
                        old_line_no: Some((old_index + k + 1) as i32),
                        new_line_no: Some((new_index + k + 1) as i32),
                        old_segments: old_segs,
                        new_segments: new_segs,
                    });
                    deleted += 1;
                    added += 1;
                }
                for k in paired..old_len {
                    let o_line = old_lines[old_index + k];
                    rows.push(DiffRow {
                        row_type: DiffRowType::Delete,
                        old_line_no: Some((old_index + k + 1) as i32),
                        new_line_no: None,
                        old_segments: if o_line.is_empty() {
                            Vec::new()
                        } else {
                            vec![DiffSegment {
                                op: DiffOp::Delete,
                                text: o_line.to_string(),
                            }]
                        },
                        new_segments: Vec::new(),
                    });
                    deleted += 1;
                }
                for k in paired..new_len {
                    let n_line = new_lines[new_index + k];
                    rows.push(DiffRow {
                        row_type: DiffRowType::Insert,
                        old_line_no: None,
                        new_line_no: Some((new_index + k + 1) as i32),
                        old_segments: Vec::new(),
                        new_segments: if n_line.is_empty() {
                            Vec::new()
                        } else {
                            vec![DiffSegment {
                                op: DiffOp::Insert,
                                text: n_line.to_string(),
                            }]
                        },
                    });
                    added += 1;
                }
            }
        }
    }

    StructuredTextDiff {
        rows,
        stats: DiffStats {
            added,
            deleted,
            unchanged,
        },
    }
}

/// Compute numeric delta and percentage change (`None` when `old == 0`).
pub fn compute_numeric_delta(old: i64, new: i64) -> (i64, Option<f64>) {
    let diff = new - old;
    let pct = if old != 0 {
        Some((((diff as f64) / (old.abs() as f64)) * 10000.0).round() / 100.0)
    } else {
        None
    };
    (diff, pct)
}

/// Compute flat character-level hunks (`equal` / `delete` / `insert`) for `TextFieldDiff`.
pub fn compute_text_field_diff(from: &str, to: &str) -> kokkaiide_models::TextFieldDiff {
    let from_trim = from.trim();
    let to_trim = to.trim();
    if from_trim == to_trim {
        return kokkaiide_models::TextFieldDiff {
            changed: false,
            from: from.to_string(),
            to: to.to_string(),
            hunks: Vec::new(),
        };
    }

    let diff = TextDiff::from_chars(from, to);
    let old_slices = diff.old_slices();
    let new_slices = diff.new_slices();
    let mut hunks: Vec<kokkaiide_models::TextDiffHunk> = Vec::new();

    for op in diff.ops() {
        match *op {
            SimOp::Equal { old_index, len, .. } => {
                let text: String = old_slices[old_index..old_index + len].concat();
                push_hunk(&mut hunks, "equal", text);
            }
            SimOp::Delete {
                old_index, old_len, ..
            } => {
                let text: String = old_slices[old_index..old_index + old_len].concat();
                push_hunk(&mut hunks, "delete", text);
            }
            SimOp::Insert {
                new_index, new_len, ..
            } => {
                let text: String = new_slices[new_index..new_index + new_len].concat();
                push_hunk(&mut hunks, "insert", text);
            }
            SimOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                let del_text: String = old_slices[old_index..old_index + old_len].concat();
                let ins_text: String = new_slices[new_index..new_index + new_len].concat();
                push_hunk(&mut hunks, "delete", del_text);
                push_hunk(&mut hunks, "insert", ins_text);
            }
        }
    }

    kokkaiide_models::TextFieldDiff {
        changed: true,
        from: from.to_string(),
        to: to.to_string(),
        hunks,
    }
}

fn push_hunk(hunks: &mut Vec<kokkaiide_models::TextDiffHunk>, op: &str, text: String) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = hunks.last_mut() {
        if last.op == op {
            last.text.push_str(&text);
            return;
        }
    }
    hunks.push(kokkaiide_models::TextDiffHunk {
        op: op.to_string(),
        text,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_japanese_inline_diff() {
        let diff = compute_text_diff(
            "デジタル庁が100億円でシステムを整備する。\n対象は全国47都道府県とする。",
            "デジタル庁が150億円でクラウド基盤を整備する。\n対象は全国47都道府県とする。",
        );
        assert_eq!(diff.rows.len(), 2);
        assert_eq!(diff.rows[0].row_type, DiffRowType::Replace);
        assert_eq!(diff.rows[1].row_type, DiffRowType::Equal);
        assert_eq!(diff.stats.added, 1);
        assert_eq!(diff.stats.deleted, 1);
        assert_eq!(diff.stats.unchanged, 1);
    }
}
