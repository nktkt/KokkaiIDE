//! Shared `reqwest::Client` builder with custom CA bundle support.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

const CA_ENV_VARS: &[&str] = &[
    "SSL_CERT_FILE",
    "CURL_CA_BUNDLE",
    "REQUESTS_CA_BUNDLE",
    "NODE_EXTRA_CA_CERTS",
    "CARGO_HTTP_CAINFO",
];

pub fn load_extra_ca_certs() -> Vec<reqwest::Certificate> {
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();
    let mut certs: Vec<reqwest::Certificate> = Vec::new();

    for var in CA_ENV_VARS {
        let Ok(raw) = std::env::var(var) else {
            continue;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = PathBuf::from(trimmed);
        if !seen_paths.insert(path.clone()) {
            continue;
        }
        let Ok(pem_bytes) = std::fs::read(&path) else {
            continue;
        };
        match reqwest::Certificate::from_pem_bundle(&pem_bytes) {
            Ok(mut bundle) => certs.append(&mut bundle),
            Err(_) => {
                if let Ok(cert) = reqwest::Certificate::from_pem(&pem_bytes) {
                    certs.push(cert);
                }
            }
        }
    }

    certs
}

pub fn build_http_client(timeout: Duration, user_agent: &str, no_proxy: bool) -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent(user_agent);

    if no_proxy {
        builder = builder.no_proxy();
    }

    for cert in load_extra_ca_certs() {
        builder = builder.add_root_certificate(cert);
    }

    builder.build().expect("failed to build reqwest client")
}
