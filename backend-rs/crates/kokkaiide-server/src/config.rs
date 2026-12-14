//! Environment-based configuration for `kokkaiide-server` and `kokkaiide-ingest`.

use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8010;
pub const DEFAULT_DATABASE_URL: &str = "postgres://kokkaiide:kokkaiide@127.0.0.1:5434/kokkaiide";
pub const DEFAULT_DATA_DIR: &str = "data";
pub const DEFAULT_FRONTEND_DIST_DIR: &str = "frontend/dist";

/// Canonical CORS origins for Vite dev (:5174), preview (:4174), and Rust server (:8010).
pub const CORS_ORIGINS: &[&str] = &[
    "http://localhost:5174",
    "http://127.0.0.1:5174",
    "http://localhost:4174",
    "http://127.0.0.1:4174",
    "http://localhost:8010",
    "http://127.0.0.1:8010",
];

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub data_dir: PathBuf,
    pub frontend_dist_dir: PathBuf,
}

impl ServerConfig {
    pub fn from_env() -> Self {
        let host = env_non_empty("HOST").unwrap_or_else(|| DEFAULT_HOST.to_string());
        let port = env_non_empty("PORT")
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(DEFAULT_PORT);
        let database_url =
            env_non_empty("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.to_string());
        let data_dir = env_non_empty("KOKKAIIDE_DATA_DIR")
            .or_else(|| env_non_empty("DATA_DIR"))
            .map(PathBuf::from)
            .unwrap_or_else(|| resolve_repo_relative(DEFAULT_DATA_DIR));
        let frontend_dist_dir = env_non_empty("FRONTEND_DIST_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| resolve_repo_relative(DEFAULT_FRONTEND_DIST_DIR));

        Self {
            host,
            port,
            database_url,
            data_dir,
            frontend_dist_dir,
        }
    }

    pub fn socket_addr(&self) -> anyhow::Result<SocketAddr> {
        let addr_str = format!("{}:{}", self.host, self.port);
        addr_str
            .parse::<SocketAddr>()
            .map_err(|e| anyhow::anyhow!("Invalid bind address {addr_str:?}: {e}"))
    }
}

fn resolve_repo_relative(rel: &str) -> PathBuf {
    let direct = PathBuf::from(rel);
    if direct.exists() {
        return direct;
    }
    let parent = PathBuf::from("..").join(rel);
    if parent.exists() {
        return parent;
    }
    direct
}

fn env_non_empty(key: &str) -> Option<String> {
    env::var(key).ok().and_then(|v| {
        let trimmed = v.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}
