//! Static analyzer for Japanese Diet speeches (`diet_speeches`) and written questions/answers.
//!
//! Extracts clickable IDE spans with exact Unicode character offsets for:
//! - Referenced RS administrative projects (via `aho-corasick`)
//! - Mentioned corporate recipients (via `aho-corasick`)
//! - Monetary amounts (`兆円` / `億円` / `万円` / `千円` / `円`) normalized to Yen (`i64`)
//! - Japanese statute citations (`〇〇法第○条第○項`)
//! - Past Diet answer / government statement citations (`令和○年の〜答弁`, `答弁書`, etc.)

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechRefKind {
    Project,
    Recipient,
    Amount,
    Statute,
    PastAnswer,
}

impl SpeechRefKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Recipient => "recipient",
            Self::Amount => "amount",
            Self::Statute => "statute",
            Self::PastAnswer => "past_answer",
        }
    }

    fn priority(&self) -> u8 {
        match self {
            Self::Project => 5,
            Self::Recipient => 4,
            Self::Statute => 3,
            Self::PastAnswer => 2,
            Self::Amount => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedSpeechSpan {
    pub kind: SpeechRefKind,
    pub start_char: usize,
    pub end_char: usize,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    pub target_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalized_yen: Option<i64>,
    pub confidence: f64,
}

#[derive(Debug, Clone)]
struct DictEntry {
    kind: SpeechRefKind,
    target_id: String,
    target_label: String,
    confidence: f64,
}

/// Fast multi-pattern matcher for RS project names and corporate recipient names.
pub struct EntityDictionary {
    automaton: Option<AhoCorasick>,
    entries: Vec<DictEntry>,
}

/// Generic terms that must never match as standalone project/recipient references in Diet speeches.
fn is_generic_stop_name(s: &str) -> bool {
    const STOP: &[&str] = &[
        "事業",
        "推進事業",
        "支援事業",
        "対策事業",
        "調査事業",
        "研究事業",
        "整備事業",
        "管理事業",
        "補助事業",
        "委託事業",
        "運営費",
        "交付金",
        "補助金",
        "負担金",
        "その他",
        "株式会社",
        "有限会社",
        "一般社団法人",
        "一般財団法人",
        "公益社団法人",
        "公益財団法人",
        "独立行政法人",
        "国立研究開発法人",
        "国立大学法人",
        "日本国",
        "東京都",
        "大阪府",
        "北海道",
        "神奈川県",
        "愛知県",
        "福岡県",
        "全国",
        "地方公共団体",
        "都道府県",
        "市区町村",
        "国庫",
        "財務省",
        "総務省",
        "厚生労働省",
        "経済産業省",
        "国土交通省",
        "文部科学省",
        "農林水産省",
        "防衛省",
        "外務省",
        "法務省",
        "環境省",
        "デジタル庁",
        "内閣府",
        "内閣官房",
        "こども家庭庁",
    ];
    STOP.contains(&s)
}

/// Normalize Japanese corporate entity suffixes to extract a clean searchable core name if distinctive.
pub fn normalize_recipient_alias(name: &str) -> Option<String> {
    let trimmed = name.trim();
    let stripped = trimmed
        .trim_start_matches("株式会社")
        .trim_end_matches("株式会社")
        .trim_start_matches("（株）")
        .trim_end_matches("（株）")
        .trim_start_matches("(株)")
        .trim_end_matches("(株)")
        .trim_start_matches("一般社団法人")
        .trim_start_matches("一般財団法人")
        .trim_start_matches("公益社団法人")
        .trim_start_matches("公益財団法人")
        .trim_start_matches("特定非営利活動法人")
        .trim_start_matches("独立行政法人")
        .trim_start_matches("国立研究開発法人")
        .trim_start_matches("国立大学法人")
        .trim();

    let char_len = stripped.chars().count();
    if char_len >= 5 && stripped != trimmed && !is_generic_stop_name(stripped) {
        Some(stripped.to_string())
    } else {
        None
    }
}

impl EntityDictionary {
    /// Build a dictionary from `(project_id, project_name)` and `(corporate_number, recipient_name)`.
    pub fn build(
        projects: &[(String, String)],
        recipients: &[(String, String)],
    ) -> Self {
        let mut patterns: Vec<String> = Vec::new();
        let mut entries: Vec<DictEntry> = Vec::new();
        let mut seen_patterns: HashSet<String> = HashSet::new();

        // Register RS projects first (higher specificity)
        for (project_id, project_name) in projects {
            let clean = project_name.trim();
            let char_len = clean.chars().count();
            if char_len < 6 || is_generic_stop_name(clean) {
                continue;
            }
            if seen_patterns.insert(clean.to_string()) {
                patterns.push(clean.to_string());
                entries.push(DictEntry {
                    kind: SpeechRefKind::Project,
                    target_id: project_id.clone(),
                    target_label: clean.to_string(),
                    confidence: 0.95,
                });
            }
            // Also register parenthesized/core prefix if a project has a distinctive sub-title before `（`
            if let Some((head, _)) = clean.split_once('（').or_else(|| clean.split_once('(')) {
                let h = head.trim();
                if h.chars().count() >= 7 && !is_generic_stop_name(h) && seen_patterns.insert(h.to_string()) {
                    patterns.push(h.to_string());
                    entries.push(DictEntry {
                        kind: SpeechRefKind::Project,
                        target_id: project_id.clone(),
                        target_label: clean.to_string(),
                        confidence: 0.85,
                    });
                }
            }
        }

        // Register corporate recipients
        for (corp_no, name) in recipients {
            let clean = name.trim();
            if corp_no.trim().is_empty() || clean.chars().count() < 4 || is_generic_stop_name(clean) {
                continue;
            }
            if seen_patterns.insert(clean.to_string()) {
                patterns.push(clean.to_string());
                entries.push(DictEntry {
                    kind: SpeechRefKind::Recipient,
                    target_id: corp_no.trim().to_string(),
                    target_label: clean.to_string(),
                    confidence: 0.92,
                });
            }
            if let Some(alias) = normalize_recipient_alias(clean) {
                if alias.chars().count() >= 6 && seen_patterns.insert(alias.clone()) {
                    patterns.push(alias);
                    entries.push(DictEntry {
                        kind: SpeechRefKind::Recipient,
                        target_id: corp_no.trim().to_string(),
                        target_label: clean.to_string(),
                        confidence: 0.78,
                    });
                }
            }
        }

        let automaton = if patterns.is_empty() {
            None
        } else {
            AhoCorasickBuilder::new()
                .match_kind(MatchKind::LeftmostLongest)
                .build(&patterns)
                .ok()
        };

        Self { automaton, entries }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn amount_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?:[0-9０-９,，．.]+|[一二三四五六七八九十百千〇○]+)(?:兆(?:(?:[0-9０-９,，．.]+|[一二三四五六七八九十百千〇○]+)?億)?(?:(?:[0-9０-９,，．.]+|[一二三四五六七八九十百千〇○]+)?万)?|億(?:(?:[0-9０-９,，．.]+|[一二三四五六七八九十百千〇○]+)?万)?|万|千)円",
        )
        .unwrap()
    })
}

fn statute_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"([一-龥々ヶヵァ-ヶー]{2,24}(?:基本法|特別措置法|特措法|整備法|施行法|法|憲法|条約|政令|規則))(?:第([0-9０-９一二三四五六七八九十百千〇○]+)条(?:の([0-9０-９一二三四五六七八九十百千〇○]+))?(?:第([0-9０-９一二三四五六七八九十百千〇○]+)項)?(?:第([0-9０-９一二三四五六七八九十百千〇○]+)号)?)?",
        )
        .unwrap()
    })
}

fn past_answer_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?:(?:令和|平成|昭和)[0-9０-９一二三四五六七八九十元]{1,4}年(?:[0-9０-９一二三四五六七八九十]{1,2}月(?:[0-9０-９一二三四五六七八九十]{1,2}日)?)?の?(?:政府)?(?:答弁書?|統一見解|見解)|第[0-9０-９一二三四五六七八九十百]{1,4}回国会(?:における|の)?(?:答弁書?|質問主意書)|質問主意書に対する答弁書|政府統一見解|先ほどの(?:大臣|政府)?答弁|前回の(?:委員会)?答弁)",
        )
        .unwrap()
    })
}

fn normalize_digits(s: &str) -> String {
    s.chars()
        .filter(|c| *c != ',' && *c != '，')
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            '．' => '.',
            _ => c,
        })
        .collect()
}

/// Parse a small Japanese Kanji or Arabic number segment (e.g., `"千二百"`, `"35.5"`, `"五"`).
fn parse_jp_number_segment(raw: &str) -> Option<f64> {
    let norm = normalize_digits(raw.trim());
    if norm.is_empty() {
        return None;
    }
    if let Ok(v) = norm.parse::<f64>() {
        return Some(v);
    }

    // Parse simple Kanji numeral up to 9999
    let mut total: f64 = 0.0;
    let mut current: f64 = 0.0;
    let mut saw_any = false;
    for ch in norm.chars() {
        let digit = match ch {
            '〇' | '○' | '零' => Some(0.0),
            '一' => Some(1.0),
            '二' => Some(2.0),
            '三' => Some(3.0),
            '四' => Some(4.0),
            '五' => Some(5.0),
            '六' => Some(6.0),
            '七' => Some(7.0),
            '八' => Some(8.0),
            '九' => Some(9.0),
            _ => None,
        };
        if let Some(d) = digit {
            current = current * 10.0 + d;
            saw_any = true;
            continue;
        }
        let mult = match ch {
            '十' => Some(10.0),
            '百' => Some(100.0),
            '千' => Some(1000.0),
            _ => None,
        };
        if let Some(m) = mult {
            let coef = if current == 0.0 { 1.0 } else { current };
            total += coef * m;
            current = 0.0;
            saw_any = true;
            continue;
        }
        return None;
    }
    if saw_any {
        Some(total + current)
    } else {
        None
    }
}

/// Convert Japanese monetary phrase (e.g. `"1兆2,500億円"`, `"350億円"`, `"5,000万円"`) into Yen (`i64`).
pub fn parse_japanese_yen(raw: &str) -> Option<i64> {
    let s = raw.trim().trim_end_matches('円');
    if s.is_empty() {
        return None;
    }

    let mut rem = s;
    let mut total_yen: f64 = 0.0;
    let mut matched_unit = false;

    for (unit_ch, factor) in [
        ('兆', 1_000_000_000_000.0_f64),
        ('億', 100_000_000.0_f64),
        ('万', 10_000.0_f64),
    ] {
        if let Some((head, tail)) = rem.split_once(unit_ch) {
            let num = parse_jp_number_segment(head)?;
            total_yen += num * factor;
            rem = tail;
            matched_unit = true;
        }
    }

    if !rem.is_empty() {
        if let Some(head) = rem.strip_suffix('千') {
            let num = if head.is_empty() {
                1.0
            } else {
                parse_jp_number_segment(head)?
            };
            total_yen += num * 1_000.0;
            matched_unit = true;
        } else if let Some(num) = parse_jp_number_segment(rem) {
            total_yen += num;
            matched_unit = true;
        }
    }

    if !matched_unit || !total_yen.is_finite() || total_yen <= 0.0 || total_yen > (i64::MAX as f64) {
        return None;
    }
    Some(total_yen.round() as i64)
}

fn is_valid_statute_name(name: &str) -> bool {
    const EXCLUDE: &[&str] = &[
        "方法", "手法", "違法", "合法", "適法", "不法", "立法", "司法", "文法", "書法",
        "作法", "用法", "製法", "療法", "画法", "算法", "商法", "兵法", "筆法", "話法",
        "見方", "考え方", "やり方", "あり方", "進め方", "使い方", "扱い方", "法改正",
        "法律", "法令", "法制", "規則", "政令", "条約",
    ];
    if EXCLUDE.contains(&name) {
        return false;
    }
    // Reject words ending in 〇〇方法 or 〇〇手法 etc.
    if name.ends_with("方法") || name.ends_with("手法") || name.ends_with("療法") || name.ends_with("製法") {
        return false;
    }
    name.chars().count() >= 3
}

/// Build a byte-offset -> char-offset lookup table for O(1) conversion.
fn build_byte_to_char_map(text: &str) -> HashMap<usize, usize> {
    let mut map = HashMap::with_capacity(text.chars().count() + 1);
    let mut char_idx = 0usize;
    for (byte_idx, _) in text.char_indices() {
        map.insert(byte_idx, char_idx);
        char_idx += 1;
    }
    map.insert(text.len(), char_idx);
    map
}

#[derive(Debug, Clone)]
struct CandidateSpan {
    kind: SpeechRefKind,
    start_byte: usize,
    end_byte: usize,
    text: String,
    target_id: Option<String>,
    target_label: String,
    normalized_yen: Option<i64>,
    confidence: f64,
}

/// Statically analyze a Diet speech or question/answer text and return non-overlapping IDE spans.
pub fn analyze_speech(text: &str, dict: Option<&EntityDictionary>) -> Vec<ExtractedSpeechSpan> {
    if text.trim().is_empty() {
        return Vec::new();
    }

    let mut candidates: Vec<CandidateSpan> = Vec::new();

    // 1. Entity dictionary (RS projects + corporate recipients)
    if let Some(d) = dict {
        if let Some(ac) = &d.automaton {
            for m in ac.find_iter(text) {
                let entry = &d.entries[m.pattern().as_usize()];
                candidates.push(CandidateSpan {
                    kind: entry.kind,
                    start_byte: m.start(),
                    end_byte: m.end(),
                    text: text[m.start()..m.end()].to_string(),
                    target_id: Some(entry.target_id.clone()),
                    target_label: entry.target_label.clone(),
                    normalized_yen: None,
                    confidence: entry.confidence,
                });
            }
        }
    }

    // 2. Monetary amounts
    for m in amount_re().find_iter(text) {
        let raw = m.as_str();
        if let Some(yen) = parse_japanese_yen(raw) {
            candidates.push(CandidateSpan {
                kind: SpeechRefKind::Amount,
                start_byte: m.start(),
                end_byte: m.end(),
                text: raw.to_string(),
                target_id: None,
                target_label: format_yen_short(yen),
                normalized_yen: Some(yen),
                confidence: 0.95,
            });
        }
    }

    // 3. Japanese statute citations
    for caps in statute_re().captures_iter(text) {
        let full = caps.get(0).unwrap();
        let law_name = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let has_article = caps.get(2).is_some();
        if !is_valid_statute_name(law_name) {
            continue;
        }
        // Without an explicit article number, require longer distinctive statute names (>= 4 chars)
        if !has_article && law_name.chars().count() < 4 && law_name != "憲法" && law_name != "民法" && law_name != "刑法" {
            continue;
        }
        candidates.push(CandidateSpan {
            kind: SpeechRefKind::Statute,
            start_byte: full.start(),
            end_byte: full.end(),
            text: full.as_str().to_string(),
            target_id: Some(law_name.to_string()),
            target_label: full.as_str().to_string(),
            normalized_yen: None,
            confidence: if has_article { 0.95 } else { 0.80 },
        });
    }

    // 4. Past Diet answer citations
    for m in past_answer_re().find_iter(text) {
        let raw = m.as_str();
        candidates.push(CandidateSpan {
            kind: SpeechRefKind::PastAnswer,
            start_byte: m.start(),
            end_byte: m.end(),
            text: raw.to_string(),
            target_id: None,
            target_label: raw.to_string(),
            normalized_yen: None,
            confidence: 0.88,
        });
    }

    if candidates.is_empty() {
        return Vec::new();
    }

    // Sort by priority desc, length desc, start asc, then greedily resolve overlaps
    candidates.sort_by(|a, b| {
        b.kind
            .priority()
            .cmp(&a.kind.priority())
            .then_with(|| (b.end_byte - b.start_byte).cmp(&(a.end_byte - a.start_byte)))
            .then_with(|| a.start_byte.cmp(&b.start_byte))
    });

    let mut chosen: Vec<CandidateSpan> = Vec::new();
    for cand in candidates {
        let overlaps = chosen
            .iter()
            .any(|c| cand.start_byte < c.end_byte && c.start_byte < cand.end_byte);
        if !overlaps {
            chosen.push(cand);
        }
    }

    chosen.sort_by_key(|c| c.start_byte);

    let b2c = build_byte_to_char_map(text);
    chosen
        .into_iter()
        .map(|c| ExtractedSpeechSpan {
            kind: c.kind,
            start_char: *b2c.get(&c.start_byte).unwrap_or(&0),
            end_char: *b2c.get(&c.end_byte).unwrap_or(&0),
            text: c.text,
            target_id: c.target_id,
            target_label: c.target_label,
            normalized_yen: c.normalized_yen,
            confidence: c.confidence,
        })
        .collect()
}

/// Format a Yen value concisely in Japanese units (`兆円` / `億円` / `万円` / `円`).
pub fn format_yen_short(yen: i64) -> String {
    let abs = yen.unsigned_abs();
    let sign = if yen < 0 { "-" } else { "" };
    if abs >= 1_000_000_000_000 {
        format!("{sign}{:.2}兆円", (abs as f64) / 1e12)
    } else if abs >= 100_000_000 {
        format!("{sign}{:.1}億円", (abs as f64) / 1e8)
    } else if abs >= 10_000 {
        format!("{sign}{:.0}万円", (abs as f64) / 1e4)
    } else {
        format!("{sign}{abs}円")
    }
}

/// Extract an excerpt around a span's character offset for cross-reference snippet storage.
pub fn extract_snippet_around(text: &str, start_char: usize, end_char: usize, radius: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let s = start_char.saturating_sub(radius);
    let e = (end_char + radius).min(chars.len());
    let mut out = String::new();
    if s > 0 {
        out.push('…');
    }
    let body: String = chars[s..e]
        .iter()
        .map(|c| if *c == '\n' || *c == '\r' { ' ' } else { *c })
        .collect();
    out.push_str(body.trim());
    if e < chars.len() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_japanese_yen() {
        assert_eq!(parse_japanese_yen("350億円"), Some(35_000_000_000));
        assert_eq!(parse_japanese_yen("1兆2,500億円"), Some(1_250_000_000_000));
        assert_eq!(parse_japanese_yen("5,000万円"), Some(50_000_000));
        assert_eq!(parse_japanese_yen("１２．５億円"), Some(1_250_000_000));
        assert_eq!(parse_japanese_yen("三百億円"), Some(30_000_000_000));
        assert_eq!(parse_japanese_yen("500千円"), Some(500_000));
    }

    #[test]
    fn test_analyze_speech_all_kinds() {
        let dict = EntityDictionary::build(
            &[("24-0001".into(), "デジタル社会推進基盤整備事業".into())],
            &[("1010001008844".into(), "株式会社サンプルコンサルティング".into())],
        );
        let text = "令和5年3月の答弁において、デジタル社会推進基盤整備事業に約120億円を計上し、株式会社サンプルコンサルティングへ委託した件は、財政法第4条および会計法第29条の3の観点から精査が必要である。";
        let spans = analyze_speech(text, Some(&dict));

        assert!(spans.iter().any(|s| s.kind == SpeechRefKind::PastAnswer && s.text.contains("令和5年3月の答弁")));
        assert!(spans.iter().any(|s| s.kind == SpeechRefKind::Project && s.target_id.as_deref() == Some("24-0001")));
        assert!(spans.iter().any(|s| s.kind == SpeechRefKind::Amount && s.normalized_yen == Some(12_000_000_000)));
        assert!(spans.iter().any(|s| s.kind == SpeechRefKind::Recipient && s.target_id.as_deref() == Some("1010001008844")));
        assert!(spans.iter().any(|s| s.kind == SpeechRefKind::Statute && s.text == "財政法第4条"));
        assert!(spans.iter().any(|s| s.kind == SpeechRefKind::Statute && s.text == "会計法第29条の3"));

        // Verify character offsets accurately slice original Unicode string
        let chars: Vec<char> = text.chars().collect();
        for sp in &spans {
            let sliced: String = chars[sp.start_char..sp.end_char].iter().collect();
            assert_eq!(sliced, sp.text);
        }
    }
}
