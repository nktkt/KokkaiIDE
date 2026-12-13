//! KokkaiIDE — Rust Axum 0.8 HTTP Server library.

pub mod config;
pub mod routes;
pub mod state;
pub mod static_files;

pub use config::ServerConfig;
pub use routes::build_router;
pub use state::AppState;
