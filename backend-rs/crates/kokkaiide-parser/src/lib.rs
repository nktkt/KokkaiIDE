//! Parsers, static speech analyzer, Money Call Graph engine, Fiscal Linter, and Diff engine.

pub mod diff;
pub mod linter;
pub mod mof_csv;
pub mod money_graph;
pub mod rs_csv;
pub mod speech_analyzer;

pub use diff::{
    compute_inline_segments, compute_numeric_delta, compute_text_diff, compute_text_field_diff,
    DiffOp, DiffRow, DiffRowType, DiffSegment, DiffStats, StructuredTextDiff,
};
pub use linter::{
    rule_label_for, run_fiscal_linter, DiagnosticFinding, LintKpiInput, LintProjectInput,
};
pub use mof_csv::{parse_mof_directory, ParsedMofBudget};
pub use money_graph::{
    build_money_graph, ExpenditureLinkInput, ExpenditureNodeInput, MoneyGraphAnalysis,
    MoneyGraphEdge, MoneyGraphNode, MoneyGraphRecipientSummary,
};
pub use rs_csv::{
    discover_rs_year_dirs, parse_rs_directory, ParsedRsDataset, ParsedRsExpenditure,
    ParsedRsExpenditureLink, ParsedRsKpi, ParsedRsProject,
};
pub use speech_analyzer::{
    analyze_speech, extract_snippet_around, format_yen_short, normalize_recipient_alias,
    parse_japanese_yen, EntityDictionary, ExtractedSpeechSpan, SpeechRefKind,
};
