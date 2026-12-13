//! Shared Axum application state (`AppState`).

use std::sync::Arc;

use kokkaiide_ai::AiService;
use kokkaiide_db::{create_pool, PgPool};
use kokkaiide_models::AppResult;

use crate::config::ServerConfig;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<ServerConfig>,
    pub ai: Arc<AiService>,
}

impl AppState {
    pub async fn initialize(config: ServerConfig) -> AppResult<Self> {
        let pool = create_pool(&config.database_url).await?;
        let ai = Arc::new(AiService::new(pool.clone()));
        Ok(Self {
            pool,
            config: Arc::new(config),
            ai,
        })
    }

    pub fn from_pool(pool: PgPool, config: ServerConfig) -> Self {
        let ai = Arc::new(AiService::new(pool.clone()));
        Self {
            pool,
            config: Arc::new(config),
            ai,
        }
    }
}
