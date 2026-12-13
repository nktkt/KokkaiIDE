#!/usr/bin/env bash
set -euo pipefail

# KokkaiIDE — Open Data Synchronization Script
# Fetches real Japanese government open data politely and resumable:
#   1. RSシステム (行政事業レビュー見える化サイト, FY 2024/2025/2026)
#   2. 財務省 予算書・決算書データベース (FY 2024/2025/2026 CSV)
#   3. 国立国会図書館 国会会議録検索システム API (polite 1.6s+ throttling)
#   4. 衆議院 質問主意書・答弁書 (polite 1.5s+ throttling)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Prefer modern Homebrew Python (OpenSSL 3) on macOS if available; fallback to python3
if [[ -x "/opt/homebrew/bin/python3" ]]; then
  PY="/opt/homebrew/bin/python3"
else
  PY="$(command -v python3)"
fi

echo "==> [1/4] RSシステム (FY 2024, 2025, 2026) ..."
"$PY" "$SCRIPT_DIR/fetch_rs.py" --years 2024 2025 2026 --delay 0.5

echo "==> [2/4] 財務省 予算書 CSV (FY 2024, 2025, 2026) ..."
"$PY" "$SCRIPT_DIR/fetch_mof.py" --years 2024 2025 2026 --delay 0.8

echo "==> [3/4] 国立国会図書館 国会会議録 API (polite 1.6s sleep) ..."
"$PY" "$SCRIPT_DIR/fetch_kokkai.py" --delay 1.6

echo "==> [4/4] 衆議院 質問主意書・答弁書 (polite 1.5s sleep) ..."
"$PY" "$SCRIPT_DIR/fetch_shuisho.py" --sessions 222 --limit 45 --delay 1.5

echo "==> All open-data fetches complete."
