//! PGroonga query sanitization, HTML-safe `<mark>` snippet rendering, and PostgreSQL COPY helpers.

use std::io::Write;

use regex::Regex;

/// Normalize full-width spaces to ASCII spaces and collapse whitespace runs for PGroonga `&@~`.
pub fn prepare_pgroonga_query(raw: &str) -> String {
    raw.split(|c: char| c.is_whitespace() || c == '\u{3000}')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Split a search query into non-empty tokens separated by ASCII or full-width whitespace.
pub fn split_query_tokens(query: &str) -> Vec<String> {
    query
        .split(|c: char| c.is_whitespace() || c == '\u{3000}')
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

/// Escape `%`, `_`, `\` for PostgreSQL `ILIKE ... ESCAPE '\'`.
pub fn escape_ilike(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// HTML-escape `<`, `>`, `&`.
pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Transform PGroonga's `pgroonga_snippet_html` output (`<span class="keyword">...</span>`)
/// into safe `<mark>...</mark>` HTML.
pub fn transform_pgroonga_snippets(chunks: &[String]) -> Option<String> {
    let joined: Vec<String> = chunks
        .iter()
        .filter(|s| !s.trim().is_empty())
        .take(2)
        .map(|chunk| {
            chunk
                .replace(['\r', '\n'], " ")
                .replace("<span class=\"keyword\">", "<mark>")
                .replace("</span>", "</mark>")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect();

    if joined.is_empty() {
        None
    } else {
        Some(joined.join(" … "))
    }
}

/// Pure-Rust HTML-safe `<mark>` highlighted fallback snippet around the first matching term.
pub fn make_fallback_snippet(text: &str, terms: &[String], radius: usize) -> String {
    let clean: String = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if clean.is_empty() {
        return String::new();
    }

    let chars: Vec<char> = clean.chars().collect();
    let total_chars = chars.len();
    let lower = clean.to_lowercase();

    let mut hit_byte: Option<usize> = None;
    for t in terms {
        if t.is_empty() {
            continue;
        }
        let tl = t.to_lowercase();
        if let Some(pos) = lower.find(&tl) {
            if hit_byte.is_none_or(|cur| pos < cur) {
                hit_byte = Some(pos);
            }
        }
    }

    let Some(byte_pos) = hit_byte else {
        let cap = (radius * 2).min(total_chars);
        let excerpt: String = chars[..cap].iter().collect();
        let mut out = escape_html(&excerpt);
        if total_chars > cap {
            out.push('…');
        }
        return out;
    };

    let hit_char = lower
        .char_indices()
        .take_while(|(idx, _)| *idx < byte_pos)
        .count()
        .min(total_chars);
    let start_char = hit_char.saturating_sub(radius);
    let end_char = (hit_char + radius + 30).min(total_chars);
    let prefix = if start_char > 0 { "…" } else { "" };
    let suffix = if end_char < total_chars { "…" } else { "" };
    let chunk: String = chars[start_char..end_char].iter().collect();

    let mut sorted_terms: Vec<&str> = terms
        .iter()
        .map(String::as_str)
        .filter(|t| !t.is_empty())
        .collect();
    sorted_terms.sort_by_key(|b| std::cmp::Reverse(b.chars().count()));
    sorted_terms.dedup();

    if sorted_terms.is_empty() {
        return format!("{prefix}{}{suffix}", escape_html(&chunk));
    }

    let pattern_str = sorted_terms
        .iter()
        .map(|t| regex::escape(t))
        .collect::<Vec<_>>()
        .join("|");

    let Ok(re) = Regex::new(&format!("(?i){pattern_str}")) else {
        return format!("{prefix}{}{suffix}", escape_html(&chunk));
    };

    let mut out = String::with_capacity(chunk.len() + 32);
    out.push_str(prefix);
    let mut last = 0usize;
    for m in re.find_iter(&chunk) {
        if m.start() > last {
            out.push_str(&escape_html(&chunk[last..m.start()]));
        }
        out.push_str("<mark>");
        out.push_str(&escape_html(m.as_str()));
        out.push_str("</mark>");
        last = m.end();
    }
    if last < chunk.len() {
        out.push_str(&escape_html(&chunk[last..]));
    }
    out.push_str(suffix);
    out
}

/// Append a PostgreSQL `COPY ... FROM STDIN` (TEXT format) escaped string field into `buf`.
pub fn push_copy_text(buf: &mut Vec<u8>, s: &str) {
    for &b in s.as_bytes() {
        match b {
            0 => {}
            b'\\' => buf.extend_from_slice(b"\\\\"),
            b'\t' => buf.extend_from_slice(b"\\t"),
            b'\n' => buf.extend_from_slice(b"\\n"),
            b'\r' => buf.extend_from_slice(b"\\r"),
            _ => buf.push(b),
        }
    }
}

pub fn push_copy_opt_i32(buf: &mut Vec<u8>, opt: Option<i32>) {
    match opt {
        Some(v) => {
            let _ = write!(buf, "{v}");
        }
        None => buf.extend_from_slice(b"\\N"),
    }
}

pub fn push_copy_opt_f64(buf: &mut Vec<u8>, opt: Option<f64>) {
    match opt {
        Some(v) if v.is_finite() => {
            let _ = write!(buf, "{v}");
        }
        _ => buf.extend_from_slice(b"\\N"),
    }
}

pub fn push_copy_i64(buf: &mut Vec<u8>, v: i64) {
    let _ = write!(buf, "{v}");
}

pub fn push_copy_i32(buf: &mut Vec<u8>, v: i32) {
    let _ = write!(buf, "{v}");
}

pub fn push_copy_bool(buf: &mut Vec<u8>, v: bool) {
    buf.extend_from_slice(if v { b"t" } else { b"f" });
}
