//! Input and SSRF validators for KokkaiIDE identifiers and external provider URLs.

use std::net::IpAddr;
use std::sync::OnceLock;

use regex::Regex;
use url::Url;

use crate::error::{AppError, AppResult};

fn safe_id_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._:@/-]{0,127}$").unwrap())
}

fn corporate_number_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\d{13}$").unwrap())
}

fn iso_date_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap())
}

/// Validate a generic resource ID (project_id, speech_id, question_id, session_id).
pub fn validate_resource_id(raw: &str, field_name: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::BadRequest(format!(
            "Invalid {field_name}: must be 1..128 characters"
        )));
    }
    if trimmed.contains("..") || trimmed.contains('\\') || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(AppError::BadRequest(format!("Invalid {field_name}")));
    }
    if !safe_id_re().is_match(trimmed) {
        return Err(AppError::BadRequest(format!(
            "Invalid {field_name}: disallowed characters"
        )));
    }
    Ok(trimmed.to_string())
}

/// Validate a 13-digit Japanese Corporate Number (法人番号).
pub fn validate_corporate_number(raw: &str) -> AppResult<String> {
    let digits: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '－')
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            _ => c,
        })
        .collect();
    if !corporate_number_re().is_match(&digits) {
        return Err(AppError::BadRequest(
            "Invalid corporate_number: expected 13 digits".to_string(),
        ));
    }
    Ok(digits)
}

/// Validate an optional ISO-8601 date string (`YYYY-MM-DD`).
pub fn validate_optional_date(raw: Option<&str>, field_name: &str) -> AppResult<Option<String>> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !iso_date_re().is_match(trimmed) {
        return Err(AppError::BadRequest(format!(
            "Invalid {field_name}: expected YYYY-MM-DD"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

/// Validate fiscal year range (reasonable Japanese RS / budget bounds).
pub fn validate_fiscal_year(year: i32) -> AppResult<i32> {
    if !(1947..=2100).contains(&year) {
        return Err(AppError::BadRequest(format!(
            "Invalid fiscal_year: {year} out of range"
        )));
    }
    Ok(year)
}

/// Check if URL targets loopback (`localhost`, `127.0.0.1`, `::1`).
pub fn is_loopback_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw.trim()) else {
        return false;
    };
    match parsed.host_str() {
        Some(h) if h.eq_ignore_ascii_case("localhost") => true,
        Some(h) => {
            let unbracketed = h.trim_start_matches('[').trim_end_matches(']');
            unbracketed
                .parse::<IpAddr>()
                .map(|ip| ip.is_loopback())
                .unwrap_or(false)
        }
        None => false,
    }
}

/// Validate an LLM provider base URL against SSRF (blocks metadata endpoints, non-http(s), userinfo).
pub fn validate_provider_base_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let parsed = Url::parse(trimmed)
        .map_err(|e| AppError::BadRequest(format!("Invalid provider base_url: {e}")))?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::BadRequest(
            "Provider base_url must use http or https".to_string(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::BadRequest(
            "Provider base_url must not contain embedded credentials".to_string(),
        ));
    }
    let Some(host) = parsed.host_str() else {
        return Err(AppError::BadRequest(
            "Provider base_url must contain a valid host".to_string(),
        ));
    };
    let lower_host = host.to_ascii_lowercase();
    if lower_host == "metadata.google.internal"
        || lower_host == "metadata"
        || lower_host.ends_with(".internal")
    {
        return Err(AppError::BadRequest(
            "Blocked metadata host in provider base_url".to_string(),
        ));
    }
    let unbracketed = lower_host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = unbracketed.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                let oct = v4.octets();
                // Block link-local (169.254.0.0/16 AWS/GCP metadata) & unspecified 0.0.0.0
                if (oct[0] == 169 && oct[1] == 254) || v4.is_unspecified() {
                    return Err(AppError::BadRequest(
                        "Blocked link-local/metadata IP in provider base_url".to_string(),
                    ));
                }
            }
            IpAddr::V6(v6) => {
                if v6.is_unspecified() || (v6.segments()[0] & 0xffc0) == 0xfe80 {
                    return Err(AppError::BadRequest(
                        "Blocked link-local IPv6 in provider base_url".to_string(),
                    ));
                }
            }
        }
    }

    Ok(trimmed.trim_end_matches('/').to_string())
}
