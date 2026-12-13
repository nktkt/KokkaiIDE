//! CORS configuration, static asset serving, and SPA fallback for `frontend/dist`.

use std::path::{Path, PathBuf};

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderValue, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use kokkaiide_models::AppError;
use tower_http::cors::{AllowHeaders, CorsLayer};

use crate::config::CORS_ORIGINS;

pub fn build_cors_layer() -> CorsLayer {
    let origins: Vec<HeaderValue> = CORS_ORIGINS
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    CorsLayer::new()
        .allow_origin(origins)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
            Method::HEAD,
        ])
        .allow_headers(AllowHeaders::mirror_request())
}

fn guess_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("json") => "application/json; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("webmanifest") => "application/manifest+json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

async fn read_static_file_response(path: &Path) -> Response {
    match tokio::fs::read(path).await {
        Ok(bytes) => {
            let content_type = guess_content_type(path);
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(bytes))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        Err(_) => AppError::NotFound("File not found".to_string()).into_response(),
    }
}

pub async fn serve_spa_dir(frontend_dist_dir: &Path, uri: &Uri) -> Response {
    let raw_path = uri.path();
    let decoded = match urlencoding::decode(raw_path) {
        Ok(cow) => cow.into_owned(),
        Err(_) => return AppError::BadRequest("Invalid path encoding".to_string()).into_response(),
    };
    let trimmed = decoded.trim_start_matches('/');

    if trimmed == "api" || trimmed.starts_with("api/") {
        return AppError::NotFound("API endpoint not found".to_string()).into_response();
    }

    if !frontend_dist_dir.is_dir() {
        return AppError::NotFound(
            "Frontend build not found (run `npm run build` in frontend/)".to_string(),
        )
        .into_response();
    }

    if !trimmed.is_empty() {
        if trimmed.contains('\\')
            || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f)
            || trimmed.split('/').any(|seg| seg == "..")
        {
            return AppError::BadRequest("Invalid path".to_string()).into_response();
        }

        if let Ok(canon_dist) = tokio::fs::canonicalize(frontend_dist_dir).await {
            let joined = canon_dist.join(trimmed);
            if let Ok(canon_candidate) = tokio::fs::canonicalize(&joined).await {
                if !canon_candidate.starts_with(&canon_dist) {
                    return AppError::BadRequest("Invalid path".to_string()).into_response();
                }
                if canon_candidate.is_file() {
                    return read_static_file_response(&canon_candidate).await;
                }
            }
        }
    }

    let index_html = frontend_dist_dir.join("index.html");
    if index_html.is_file() {
        return read_static_file_response(&index_html).await;
    }

    AppError::NotFound("index.html not found".to_string()).into_response()
}

pub async fn spa_fallback(State(frontend_dist_dir): State<PathBuf>, uri: Uri) -> Response {
    serve_spa_dir(&frontend_dist_dir, &uri).await
}
