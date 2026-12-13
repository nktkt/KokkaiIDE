//! Shared DTOs, error handling, and security validators for KokkaiIDE.

pub mod error;
pub mod models;
pub mod security;

pub use error::{AppError, AppResult, ErrorBody, ErrorEnvelope};
pub use models::*;
pub use security::{
    is_loopback_url, validate_corporate_number, validate_fiscal_year, validate_optional_date,
    validate_provider_base_url, validate_resource_id,
};

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    #[test]
    fn test_error_envelope_matches_api_contract() {
        let err = AppError::NotFound("Project not found: 9999".into());
        assert_eq!(err.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(err.error_code(), "NOT_FOUND");
        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn test_validators() {
        assert_eq!(validate_corporate_number("1010001008844").unwrap(), "1010001008844");
        assert_eq!(validate_corporate_number("１０１０００１００８８４４").unwrap(), "1010001008844");
        assert!(validate_corporate_number("12345").is_err());

        assert_eq!(validate_resource_id("121305254X00120240126_012", "speech_id").unwrap(), "121305254X00120240126_012");
        assert!(validate_resource_id("../bad", "id").is_err());
        assert!(validate_optional_date(Some("2025-03-01"), "date").unwrap().as_deref() == Some("2025-03-01"));
        assert!(validate_optional_date(Some("2025/03/01"), "date").is_err());

        assert!(validate_provider_base_url("https://api.openai.com/v1/").is_ok());
        assert!(validate_provider_base_url("http://169.254.169.254/latest").is_err());
        assert!(is_loopback_url("http://127.0.0.1:11434"));
    }
}
