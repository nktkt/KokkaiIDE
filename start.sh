#!/usr/bin/env bash
set -euo pipefail

export PATH="/usr/local/bin:/opt/homebrew/bin:/Applications/Docker.app/Contents/Resources/bin:${HOME}/.cargo/bin:${HOME}/.bun/bin:${PATH}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BACKEND_RS_DIR="${ROOT_DIR}/backend-rs"
FRONTEND_DIR="${ROOT_DIR}/frontend"
SCRIPTS_DIR="${ROOT_DIR}/scripts"
DATA_DIR="${KOKKAIIDE_DATA_DIR:-${ROOT_DIR}/data}"

HOST="${HOST:-127.0.0.1}"
PORT="${PORT:-8010}"
POSTGRES_PORT="${POSTGRES_PORT:-5434}"
POSTGRES_USER="${POSTGRES_USER:-kokkaiide}"
POSTGRES_PASSWORD="${POSTGRES_PASSWORD:-kokkaiide}"
POSTGRES_DB="${POSTGRES_DB:-kokkaiide}"
DATABASE_URL="${DATABASE_URL:-postgres://${POSTGRES_USER}:${POSTGRES_PASSWORD}@127.0.0.1:${POSTGRES_PORT}/${POSTGRES_DB}}"
FRONTEND_DIST_DIR="${FRONTEND_DIST_DIR:-${FRONTEND_DIR}/dist}"

SERVER_BIN="${BACKEND_RS_DIR}/target/release/kokkaiide-server"
INGEST_BIN="${BACKEND_RS_DIR}/target/release/kokkaiide-ingest"

export HOST PORT POSTGRES_PORT POSTGRES_USER POSTGRES_PASSWORD POSTGRES_DB DATABASE_URL
export KOKKAIIDE_DATA_DIR="${DATA_DIR}"
export FRONTEND_DIST_DIR

usage() {
  cat <<'EOF'
KokkaiIDE — 行政事業レビュー・国会会議録・予算書 統合 IDE 起動スクリプト
Rust (Axum 0.8 + sqlx) + Docker PostgreSQL 17 (PGroonga 4) + React 19

使い方:
  ./start.sh              Docker PostgreSQL 自動起動 + Rust リリースサーバー起動 (既定ポート: 8010)
  ./start.sh --dev        開発モード起動 (Docker Postgres :5434 + Rust サーバー :8010 + Vite HMR :5174)
  ./start.sh --sync       政府オープンデータ (RSシステム / 財務省予算書 / NDL 国会会議録 / 質問主意書) を
                          礼儀正しいウェイト付きで最新取得し、kokkaiide-ingest で PostgreSQL (PGroonga) を更新
                          (リサーチノート・AI チャット履歴・表示設定は安全に保持)
  ./start.sh --ingest     既存のローカル data/ から PostgreSQL (PGroonga) へ再投入 (再ダウンロードなし)
  ./start.sh --help       このヘルプを表示

環境変数:
  HOST                    待受ホスト (既定: 127.0.0.1)
  PORT                    バックエンドの待受ポート (既定: 8010)
  POSTGRES_PORT           Docker PostgreSQL ホストポート (既定: 5434)
  DATABASE_URL            PostgreSQL 接続 URL (既定: postgres://kokkaiide:kokkaiide@127.0.0.1:5434/kokkaiide)
  KOKKAIIDE_DATA_DIR      ローカルオープンデータ格納ディレクトリ (既定: data)
  FRONTEND_DIST_DIR       フロントエンド静的ビルド出力ディレクトリ (既定: frontend/dist)
  RUST_LOG                ログレベル (例: kokkaiide_server=info,tower_http=info)
EOF
}

ensure_postgres() {
  if ! command -v docker >/dev/null 2>&1; then
    echo "エラー: docker コマンドが見つかりません。Docker Desktop 等をインストール・起動してください。" >&2
    exit 1
  fi
  if ! docker info >/dev/null 2>&1; then
    echo "エラー: Docker デーモンに接続できません。Docker Desktop を起動してから再実行してください。" >&2
    exit 1
  fi

  echo "[postgres] Docker PostgreSQL 17 + PGroonga 4 (127.0.0.1:${POSTGRES_PORT}) を確認・起動しています..."
  (cd "${ROOT_DIR}" && docker compose up -d postgres)

  local i health
  for i in $(seq 1 60); do
    health="$(docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' kokkaiide-postgres 2>/dev/null || echo "starting")"
    if [[ "${health}" == "healthy" ]]; then
      echo "[postgres] healthy (127.0.0.1:${POSTGRES_PORT}/${POSTGRES_DB})"
      ensure_migrations
      return 0
    fi
    sleep 1
  done

  echo "エラー: Docker PostgreSQL (kokkaiide-postgres) がタイムアウト内に healthy になりませんでした (現在: ${health:-unknown})。" >&2
  docker logs --tail 30 kokkaiide-postgres >&2 || true
  exit 1
}

ensure_migrations() {
  local has_core has_workspace
  has_core="$(docker exec kokkaiide-postgres psql -U "${POSTGRES_USER}" -d "${POSTGRES_DB}" -tAc "SELECT to_regclass('public.rs_projects') IS NOT NULL;" 2>/dev/null | tr -d '[:space:]' || echo "f")"
  if [[ "${has_core}" != "t" && -f "${ROOT_DIR}/db/migrations/001_init.sql" ]]; then
    echo "[postgres] 初期マイグレーション (001_init.sql) を適用しています..."
    docker exec -i kokkaiide-postgres psql -U "${POSTGRES_USER}" -d "${POSTGRES_DB}" -v ON_ERROR_STOP=1 < "${ROOT_DIR}/db/migrations/001_init.sql" >/dev/null
  fi

  has_workspace="$(docker exec kokkaiide-postgres psql -U "${POSTGRES_USER}" -d "${POSTGRES_DB}" -tAc "SELECT to_regclass('public.workspace_projects') IS NOT NULL;" 2>/dev/null | tr -d '[:space:]' || echo "f")"
  if [[ "${has_workspace}" != "t" && -f "${ROOT_DIR}/db/migrations/002_workspace_ai_ux.sql" ]]; then
    echo "[postgres] ワークスペース・AI マイグレーション (002_workspace_ai_ux.sql) を適用しています..."
    docker exec -i kokkaiide-postgres psql -U "${POSTGRES_USER}" -d "${POSTGRES_DB}" -v ON_ERROR_STOP=1 < "${ROOT_DIR}/db/migrations/002_workspace_ai_ux.sql" >/dev/null
  fi
}

ensure_rust_binaries() {
  if [[ -x "${SERVER_BIN}" && -x "${INGEST_BIN}" ]]; then
    return 0
  fi

  if ! command -v cargo >/dev/null 2>&1; then
    echo "エラー: cargo が見つかりません。Rust ツールチェインをインストールしてください。" >&2
    exit 1
  fi

  echo "[rust] リリースバイナリが見つからないためビルドします (cargo build --release --workspace)..."
  if [[ -n "${SSL_CERT_FILE:-}" && -z "${CARGO_HTTP_CAINFO:-}" ]]; then
    export CARGO_HTTP_CAINFO="${SSL_CERT_FILE}"
  fi
  (cd "${BACKEND_RS_DIR}" && cargo build --release --workspace)
}

ensure_data_present() {
  if [[ -d "${DATA_DIR}/rs" ]]; then
    return 0
  fi

  if [[ -x "${SCRIPTS_DIR}/fetch_all.sh" ]]; then
    echo "[data] ローカルオープンデータ (${DATA_DIR}) が未取得のため初回取得を実行します..."
    "${SCRIPTS_DIR}/fetch_all.sh"
  else
    echo "エラー: オープンデータ (${DATA_DIR}) および取得スクリプト (${SCRIPTS_DIR}/fetch_all.sh) が見つかりません。" >&2
    exit 1
  fi
}

ensure_db_populated() {
  local project_count
  project_count="$(docker exec kokkaiide-postgres psql -U "${POSTGRES_USER}" -d "${POSTGRES_DB}" -tAc "SELECT COUNT(*) FROM rs_projects;" 2>/dev/null | tr -d '[:space:]' || echo "0")"
  if [[ "${project_count}" =~ ^[0-9]+$ ]] && (( project_count > 0 )); then
    return 0
  fi

  echo "[ingest] PostgreSQL が空のため初回インデックス投入を実行します..."
  ensure_data_present
  "${INGEST_BIN}" --data-dir "${DATA_DIR}" --database-url "${DATABASE_URL}" --if-empty
}

ensure_frontend_deps() {
  if [[ ! -d "${FRONTEND_DIR}/node_modules" ]]; then
    echo "[frontend] node_modules が見つからないため npm install を実行します..."
    (cd "${FRONTEND_DIR}" && npm install)
  fi
}

ensure_frontend_dist() {
  if [[ ! -f "${FRONTEND_DIST_DIR}/index.html" ]]; then
    echo "[frontend] frontend/dist が見つからないためビルドを実行します..."
    ensure_frontend_deps
    (cd "${FRONTEND_DIR}" && npm run build)
  fi
}

run_prod() {
  ensure_postgres
  ensure_rust_binaries
  ensure_db_populated
  ensure_frontend_dist

  echo ""
  echo "============================================================"
  echo "  KokkaiIDE — 行政事業レビュー・国会会議録・予算書 統合 IDE"
  echo "  URL        : http://${HOST}:${PORT}/"
  echo "  PostgreSQL : 127.0.0.1:${POSTGRES_PORT}/${POSTGRES_DB} (PGroonga 4)"
  echo "============================================================"
  echo ""
  exec "${SERVER_BIN}"
}

run_dev() {
  ensure_postgres
  ensure_rust_binaries
  ensure_db_populated
  ensure_frontend_deps

  if [[ "${PORT}" != "8010" ]]; then
    echo "[注意] frontend/vite.config.ts の /api プロキシ先は http://127.0.0.1:8010 です (現在の PORT=${PORT})。"
  fi

  local backend_pid=""
  local frontend_pid=""

  cleanup() {
    trap - INT TERM EXIT
    echo ""
    echo "[dev] サーバーを停止しています..."
    if [[ -n "${frontend_pid}" ]] && kill -0 "${frontend_pid}" 2>/dev/null; then
      kill -TERM "${frontend_pid}" 2>/dev/null || true
    fi
    if [[ -n "${backend_pid}" ]] && kill -0 "${backend_pid}" 2>/dev/null; then
      kill -TERM "${backend_pid}" 2>/dev/null || true
    fi
    wait "${frontend_pid}" 2>/dev/null || true
    wait "${backend_pid}" 2>/dev/null || true
  }
  trap cleanup INT TERM EXIT

  echo ""
  echo "============================================================"
  echo "  KokkaiIDE (開発モード — Rust + PGroonga 4 + Vite HMR)"
  echo "  Frontend (Vite HMR) : http://127.0.0.1:5174/"
  echo "  Backend  (Axum/Rust): http://${HOST}:${PORT}/"
  echo "  PostgreSQL (Docker) : 127.0.0.1:${POSTGRES_PORT}/${POSTGRES_DB}"
  echo "  Ctrl+C で両方まとめて停止します"
  echo "============================================================"
  echo ""

  (
    exec "${SERVER_BIN}"
  ) &
  backend_pid=$!

  (
    cd "${FRONTEND_DIR}"
    exec npm run dev -- --host 127.0.0.1 --port 5174
  ) &
  frontend_pid=$!

  while true; do
    if ! kill -0 "${backend_pid}" 2>/dev/null; then
      wait "${backend_pid}" || true
      break
    fi
    if ! kill -0 "${frontend_pid}" 2>/dev/null; then
      wait "${frontend_pid}" || true
      break
    fi
    sleep 1
  done
}

run_sync() {
  if [[ ! -x "${SCRIPTS_DIR}/fetch_all.sh" ]]; then
    echo "エラー: ${SCRIPTS_DIR}/fetch_all.sh が見つかりません。" >&2
    exit 1
  fi

  echo "[sync] 公的オープンデータ (RSシステム・財務省予算書・NDL 国会会議録・質問主意書) を同期します..."
  "${SCRIPTS_DIR}/fetch_all.sh"

  run_ingest
}

run_ingest() {
  ensure_postgres
  ensure_rust_binaries
  ensure_data_present

  echo "[ingest] Rust ネイティブインジェスタ (kokkaiide-ingest) で PostgreSQL (PGroonga) を更新します..."
  echo "[ingest] ※ リサーチノート (workspace_projects / workspace_annotations)・AI 履歴・設定は保持されます。"
  "${INGEST_BIN}" --data-dir "${DATA_DIR}" --database-url "${DATABASE_URL}"

  echo ""
  echo "[ingest] 完了しました:"
  echo "  Data Dir              : ${DATA_DIR}"
  echo "  PostgreSQL (PGroonga) : 127.0.0.1:${POSTGRES_PORT}/${POSTGRES_DB}"
}

case "${1:-}" in
  "")
    run_prod
    ;;
  --dev)
    run_dev
    ;;
  --sync)
    run_sync
    ;;
  --ingest)
    run_ingest
    ;;
  -h|--help)
    usage
    ;;
  *)
    echo "不明なオプション: $1" >&2
    usage >&2
    exit 2
    ;;
esac
