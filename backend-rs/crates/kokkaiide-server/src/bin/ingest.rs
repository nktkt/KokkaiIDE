//! KokkaiIDE — High-speed parallel PostgreSQL bulk ingester CLI (`kokkaiide-ingest`).
//!
//! Usage:
//!   kokkaiide-ingest [--data-dir <PATH>] [--database-url <URL>] [--if-empty]

use std::env;
use std::path::PathBuf;

use kokkaiide_db::{create_pool, get_stats, ingest_all_from_data_dir};
use kokkaiide_server::ServerConfig;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,sqlx=warn")),
        )
        .init();

    let mut cfg = ServerConfig::from_env();
    let mut if_empty = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                if let Some(v) = args.next() {
                    cfg.data_dir = PathBuf::from(v);
                }
            }
            "--database-url" => {
                if let Some(v) = args.next() {
                    cfg.database_url = v;
                }
            }
            "--if-empty" => {
                if_empty = true;
            }
            "--help" | "-h" => {
                println!(
                    "kokkaiide-ingest — Parallel PostgreSQL + PGroonga bulk ingester\n\
                     Options:\n\
                       --data-dir <PATH>      Path to data/ directory (default: {})\n\
                       --database-url <URL>   PostgreSQL URL (default: env DATABASE_URL or :5434)\n\
                       --if-empty             Skip ingestion if rs_projects already has rows",
                    cfg.data_dir.display()
                );
                return Ok(());
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    let pool = create_pool(&cfg.database_url).await?;

    if if_empty {
        if let Ok(stats) = get_stats(&pool).await {
            if stats.counts.rs_projects > 0 && stats.counts.diet_speeches > 0 {
                println!(
                    "Database already populated (rs_projects={}, diet_speeches={}). Skipping (--if-empty).",
                    stats.counts.rs_projects, stats.counts.diet_speeches
                );
                return Ok(());
            }
        }
    }

    println!(
        "Starting KokkaiIDE ingestion from {} -> {}",
        cfg.data_dir.display(),
        cfg.database_url
    );
    let report = ingest_all_from_data_dir(&pool, &cfg.data_dir).await?;

    println!("=== KokkaiIDE Ingestion Complete ({:.2}s) ===", (report.elapsed_ms as f64) / 1000.0);
    println!("  rs_projects          : {}", report.rs_projects);
    println!("  rs_expenditures      : {}", report.rs_expenditures);
    println!("  rs_expenditure_links : {}", report.rs_expenditure_links);
    println!("  rs_kpis              : {}", report.rs_kpis);
    println!("  mof_budgets          : {}", report.mof_budgets);
    println!("  diet_meetings        : {}", report.diet_meetings);
    println!("  diet_speeches        : {}", report.diet_speeches);
    println!("  diet_questions       : {}", report.diet_questions);
    println!("  cross_references     : {}", report.cross_references);
    println!("  diagnostics          : {}", report.diagnostics);

    Ok(())
}
