//! Integration tests for `kokkaiide-server` SPA security, error envelope, and live PostgreSQL routes.

use std::path::PathBuf;

use axum::http::header;
use kokkaiide_server::{build_router, static_files::spa_fallback, AppState, ServerConfig};
use serde_json::{json, Value};
use tokio::net::TcpListener;

async fn spawn_spa_only(dist: PathBuf) -> String {
    let app = axum::Router::new()
        .fallback(spa_fallback)
        .with_state(dist);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn test_spa_fallback_and_path_traversal_protection() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.html"), "<html>KokkaiIDE</html>").unwrap();
    std::fs::write(dir.path().join("logo.svg"), "<svg/>").unwrap();

    let base = spawn_spa_only(dir.path().to_path_buf()).await;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();

    // Unknown /api/* -> 404 with API_CONTRACT error envelope
    let r_api = client.get(format!("{base}/api/nonexistent")).send().await.unwrap();
    assert_eq!(r_api.status(), 404);
    let v: Value = r_api.json().await.unwrap();
    assert_eq!(v["error"]["code"], "NOT_FOUND");

    // Static asset -> 200 with correct MIME
    let r_svg = client.get(format!("{base}/logo.svg")).send().await.unwrap();
    assert_eq!(r_svg.status(), 200);
    assert_eq!(
        r_svg.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/svg+xml"
    );

    // SPA client-side route -> 200 index.html
    let r_spa = client
        .get(format!("{base}/projects/2025/0001"))
        .send()
        .await
        .unwrap();
    assert_eq!(r_spa.status(), 200);
    assert_eq!(r_spa.text().await.unwrap(), "<html>KokkaiIDE</html>");

    // Encoded traversal -> 400 BAD_REQUEST
    let r_trav = client
        .get(format!("{base}/..%2f..%2fetc%2fpasswd"))
        .send()
        .await
        .unwrap();
    assert_eq!(r_trav.status(), 400);
    let tv: Value = r_trav.json().await.unwrap();
    assert_eq!(tv["error"]["code"], "BAD_REQUEST");
}

#[tokio::test]
async fn test_live_postgres_api_contract_endpoints() {
    let cfg = ServerConfig::from_env();
    let Ok(state) = AppState::initialize(cfg).await else {
        // Skip gracefully if PostgreSQL is not running in an isolated CI environment
        eprintln!("Skipping live DB integration test: PostgreSQL unavailable");
        return;
    };

    let app = build_router(state);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let base = format!("http://{addr}");
    let client = reqwest::Client::builder().no_proxy().build().unwrap();

    // 1. Health & Stats
    let health: Value = client
        .get(format!("{base}/api/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["service"], "kokkaiide-server");
    assert_eq!(health["database"]["connected"], true);
    assert_eq!(health["database"]["pgroonga"], true);

    let stats_resp = client.get(format!("{base}/api/stats")).send().await.unwrap();
    assert_eq!(stats_resp.status(), 200);
    let stats: Value = stats_resp.json().await.unwrap();
    assert!(stats["counts"]["rs_projects"].is_number());

    // 2. Unified search (empty & non-empty)
    let sr_empty: Value = client
        .get(format!("{base}/api/search?q="))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(sr_empty["total"], 0);

    let sr_res = client
        .get(format!("{base}/api/search?q=デジタル&scope=all"))
        .send()
        .await
        .unwrap();
    assert_eq!(sr_res.status(), 200);
    let sr_json: Value = sr_res.json().await.unwrap();
    assert_eq!(sr_json["scope"], "all");
    assert!(sr_json["results"]["projects"].is_array());

    // 3. Invalid corporate_number -> 400 error envelope
    let bad_corp = client
        .get(format!("{base}/api/recipients/not-a-number"))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_corp.status(), 400);
    let bad_json: Value = bad_corp.json().await.unwrap();
    assert_eq!(bad_json["error"]["code"], "BAD_REQUEST");

    // 4. Workspace project CRUD lifecycle (create -> list -> update -> delete)
    let create_resp = client
        .post(format!("{base}/api/workspace/projects"))
        .json(&json!({
            "name": "__test_integration_workspace__",
            "description": "transient test project",
            "color": "emerald"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_resp.status(), 201);
    let created: Value = create_resp.json().await.unwrap();
    let ws_id = created["project"]["id"].as_str().unwrap().to_string();

    let patch_resp = client
        .patch(format!("{base}/api/workspace/projects/{ws_id}"))
        .json(&json!({ "pinned": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(patch_resp.status(), 200);
    let patched: Value = patch_resp.json().await.unwrap();
    assert_eq!(patched["project"]["pinned"], true);

    // Deleting 'default' must return 400
    let del_default = client
        .delete(format!("{base}/api/workspace/projects/default"))
        .send()
        .await
        .unwrap();
    assert_eq!(del_default.status(), 400);

    // Clean up test workspace project
    let del_resp = client
        .delete(format!("{base}/api/workspace/projects/{ws_id}"))
        .send()
        .await
        .unwrap();
    assert_eq!(del_resp.status(), 200);

    // 5. Preferences GET & AI status
    let prefs_resp = client
        .get(format!("{base}/api/preferences"))
        .send()
        .await
        .unwrap();
    assert_eq!(prefs_resp.status(), 200);
    let ai_status: Value = client
        .get(format!("{base}/api/ai/status"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ai_status["local_rag_available"], true);

    // 6. AI sync chat + session cleanup & Draft checker
    let chat_resp = client
        .post(format!("{base}/api/ai/chat"))
        .json(&json!({
            "message": "デジタル庁の予算概要を教えてください",
            "stream": false
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(chat_resp.status(), 200);
    let chat_json: Value = chat_resp.json().await.unwrap();
    let sess_id = chat_json["session_id"].as_str().unwrap().to_string();
    assert!(!chat_json["message"]["content"].as_str().unwrap().is_empty());

    let _ = client
        .delete(format!("{base}/api/ai/sessions/{sess_id}"))
        .send()
        .await
        .unwrap();

    let draft_resp = client
        .post(format!("{base}/api/ai/check-draft"))
        .json(&json!({
            "title": "テスト答弁ドラフト",
            "draft_text": "デジタル庁の情報システム整備費は100億円であり、財政法第4条に基づきすべて一般競争入札で適切に執行されている。"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(draft_resp.status(), 200);
    let draft_json: Value = draft_resp.json().await.unwrap();
    assert_eq!(draft_json["extracted_amounts"][0]["yen"], 10_000_000_000i64);
    assert!(draft_json["extracted_laws"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str() == Some("財政法第4条")));
}
