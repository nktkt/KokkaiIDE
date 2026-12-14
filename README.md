<div align="center">

# KokkaiIDE — 国政・予算・行政事業レビュー 統合 IDE

**日本の行政事業レビュー（RSシステム FY2024–2026・17,284 事業）・支出先 301,333 件・財務省予算書 31,144 科目・国会会議録 72,988 発言・質問主意書/答弁書を、ソースコードリーディング感覚で横断探索・監査・分析するローカル IDE**

![Rust](https://img.shields.io/badge/Rust-Axum%200.8%20%2B%20sqlx-DEA584?style=flat-square&logo=rust&logoColor=white)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL%2017-PGroonga%204.1-336791?style=flat-square&logo=postgresql&logoColor=white)
![React](https://img.shields.io/badge/React%2019-TypeScript%20%2B%20Tailwind%20v4-61DAFB?style=flat-square&logo=react&logoColor=black)
![Data](https://img.shields.io/badge/Open%20Data-100%25%20Real%20Gov%20Data-2E7D32?style=flat-square)
![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=flat-square)

</div>

---

**KokkaiIDE** は、日本の公的オープンデータ（デジタル庁・内閣官房の **行政事業レビュー見える化サイト（RSシステム）**、財務省 **予算書・決算書データベース**、国立国会図書館 **国会会議録検索システム API**、衆議院 **質問主意書・答弁書**）を 1 つの高速ローカルデータベースに統合し、「予算のつながり（Money Call Graph）」「支出先法人の省庁横断逆引き（Find All References）」「年度間タイムトラベル Diff」「財政・行政健全性 Linter」「国会発言の静的エンティティ解析」「Grounded RAG AI 政策・答弁アシスタント」を提供するローカル Web IDE です。

バックエンドは **Rust（Axum 0.8 + sqlx + Rayon）** と **Docker PostgreSQL 17 + PGroonga 4** で構成され、約 **57.2 万行** の実在政府オープンデータをネイティブ CJK 全文検索と低レイテンシ API で高速処理します。

---

## 主な機能

- **VS Code / IDE 風マルチペインワークスペース**:
  - マルチタブ（行政事業・国会会議録・支出先法人・質問主意書・予算書・分析ダッシュボード混在）、左右 2 ペイン分割ビュー (`⌘\`)、コマンドパレット (`⌘K`)、Zen 集中モード (`⌘⇧Z`)、Dark IDE / Light Paper デュアルテーマ。
- **行政事業レビュー（RSシステム）ビューア & Money Call Graph**:
  - 3 か年度（FY2024 / FY2025 / FY2026・37 府省庁・17,284 事業レコード / 6,732 一意事業）を `府省庁 → 局・庁 → 事業` ツリーで探索。`(fiscal_year, project_id)` 一意化により多政策タグによる予算重複計上を完全に防止。
  - **インタラクティブ SVG Money Call Graph**: `府省庁 → 事業 → 支出ブロック → 再委託ブロック` の資金フローと再委託階層（最大 6 階層）を視覚化し、ノードクリックで法人逆引きへ即座にジャンプ。
  - **年度間タイムトラベル & Side-by-Side Diff**: 2024 ⇄ 2025 ⇄ 2026 の予算増減・事業概要テキスト差分・KPI 変化・支出先増減を並列比較。
- **支出先法人 省庁横断逆引き（Find All References）**:
  - 13 桁法人番号（33,168 法人・団体）をクリックすると、**どの府省庁のどの事業から総額いくら受注しているか**、契約方式内訳（一般競争 vs 随意契約・一者応札比率）、再委託階層、関連する国会発言を一覧表示。
- **国会会議録リーダー & 静的エンティティ解析（72,988 発言 / 543 会議）**:
  - 第 217 回〜第 222 回国会（2025-01-24 〜 2026-11-19）の衆参本会議・予算委員会・主要常任委員会を回次・院・委員会・会派・発言者・日付・キーワードで絞り込み。
  - 発言本文中の **行政事業名・金額（億円/万円/兆円）・根拠法令（〇〇法第○条）・過去答弁・支出先法人** を自動検出し、ホバープレビュー・クリックジャンプ・`⌘+Click` 分割表示に対応。
- **質問主意書・答弁書ビューア & 財務省予算書ツリー**:
  - 衆議院質問主意書・閣議決定答弁書の全文閲覧および、財務省予算書（FY2024–2026・31,144 科目、一般会計・特別会計・政府関係機関）の前年度比増減比較。
- **財政・行政健全性 Linter（問題パネル `⌘J`・10,074 件検出）**:
  - `DEEP_SUBCONTRACT`（再委託深度 3 階層以上: 1,338 件）
  - `SINGLE_BID_HIGH`（高額な一者応札・随意契約集中: 2,983 件）
  - `LOW_EXECUTION`（執行率 60% 未満または巨額繰越・不用: 2,796 件）
  - `KPI_DRIFT`（前年度比の KPI 変更・未達かつ予算増額: 786 件）
  - `POLICY_OVERLAP`（省庁間での同一法人・類似テーマ重複事業: 2,171 件）
- **AI 政策・答弁 RAG アシスタント（`⌘I`） & ドラフト整合性チェッカー**:
  - **API キー不要のローカル Grounded RAG** により、PGroonga で検索した実在の行政事業・支出先・国会発言・Linter 警告を根拠にクリック可能な引用付き回答を SSE ストリーミング生成（Ollama / OpenAI 互換 / Google Gemini / Anthropic Claude 接続も設定可能）。
  - **答弁・政策ドラフト整合性チェッカー**: 入力した答弁書案・政策メモから金額・法令・事業名を抽出し、RS 予算額との乖離や関連 Linter 警告・過去の国会答弁との整合性を自動診断。
- **永続リサーチノート・操作履歴・分析ダッシュボード**:
  - 案件別プロジェクト管理・行単位アノテーション/ハイライト・閲覧履歴・表示設定を PostgreSQL に永続保存（`--sync` によるデータ再投入時も安全に保持）。
- **超高速日本語横断全文検索（PGroonga 4.1.1）**:
  - `すべて` / `行政事業` / `国会発言` / `支出先法人` / `質問主意書` / `予算書` の 5 領域を `<mark>` ハイライト付きでミリ秒横断検索。

---

## 収録データ規模 & 実測ベンチマーク

すべて **100% 実在する日本政府・国会の公開データ** から投入（`kokkaiide-ingest` 実測 **39.7 秒** で PostgreSQL 17 + PGroonga 4.1.1 へ全件ロード）。

| テーブル / データ領域 | 実測レコード数 | 主な内訳・備考 |
| --- | ---: | --- |
| `rs_projects`（行政事業レビュー） | **17,284** | 6,732 一意事業・37 府省庁（FY2024: 5,664 / FY2025: 5,794 / FY2026: 5,826、重複計上ゼロ） |
| `rs_expenditures`（支出先・契約） | **301,333** | 33,168 ユニーク 13 桁法人番号・契約方式・入札者数・一者応札フラグ |
| `rs_expenditure_links`（資金フロー） | **62,364** | 支出ブロック間エッジ（Money Call Graph・再委託深度最大 6 階層） |
| `rs_kpis`（目標・実績指標） | **72,798** | アクティビティ・アウトプット・短期/中期/長期アウトカム |
| `mof_budgets`（財務省予算書） | **31,144** | FY2024–2026 一般会計・特別会計・政府関係機関（当初＋補正） |
| `diet_meetings` / `diet_speeches` | **543** / **72,988** | 第 217–222 回国会（2025-01-24〜2026-11-19、衆議院 287 / 参議院 256 会議） |
| `diet_questions`（質問主意書・答弁書） | **41** | 第 222 回国会 衆議院質問主意書・答弁書（全文 Q&A 28 件＋提出 13 件） |
| `cross_references`（双方向リンク） | **3,886** | 国会発言・質問主意書 ⇄ RS 行政事業・支出先法人 |
| `diagnostics`（財政健全性 Linter） | **10,074** | `error`: 2,278 / `warning`: 6,545 / `info`: 1,251（5 ルール自動検査） |

**PGroonga 4.1.1 横断全文検索（`GET /api/search?scope=all`・5 テーブル同時検索）実測レイテンシ**:
- `マイナポータル`（114 件ヒット）: **6 ms**
- `再委託`（1,266 件ヒット）: **57 ms**
- `物価高`（2,070 件ヒット）: **74 ms**
- `デジタル`（5,797 件ヒット）: **81 ms**
- `防衛`（5,759 件ヒット）: **83 ms**

---

## アーキテクチャ & ポート構成

LawIDE（`:5433` / `:8000` / `:5173`）およびローカル標準 PostgreSQL（`:5432`）と衝突しない専用ポートを使用しています。

| コンポーネント | 既定アドレス | 構成・役割 |
| --- | --- | --- |
| PostgreSQL 17 + PGroonga 4 | `127.0.0.1:5434` | Docker コンテナ `kokkaiide-postgres`（`groonga/pgroonga:latest-debian-17`、ボリューム `kokkaiide_pgdata`） |
| Rust バックエンド (`kokkaiide-server`) | `http://127.0.0.1:8010/` | Axum 0.8 + sqlx + Rayon（リリースバイナリ約 9.7 MB）。API 提供＋本番時は `frontend/dist` を SPA 配信 |
| Vite 開発サーバー (`--dev` 時のみ) | `http://127.0.0.1:5174/` | React 19 + TypeScript + Tailwind CSS v4。`/api` を `http://127.0.0.1:8010` へプロキシ |

### ディレクトリ構成

```text
KokkaiIDE/
├── start.sh                       # ワンコマンド起動・開発・データ同期・再投入スクリプト
├── docker-compose.yml             # PostgreSQL 17 + PGroonga 4 コンテナ定義 (127.0.0.1:5434)
├── README.md                      # 本ドキュメント
├── db/
│   └── migrations/
│       ├── 001_init.sql           # 政府オープンデータ・クロスリファレンス・Linter スキーマ + PGroonga 索引
│       └── 002_workspace_ai_ux.sql # リサーチ案件・アノテーション・AI 履歴・操作履歴・表示設定
├── backend-rs/                    # Rust 5 クレートワークスペース (Axum 0.8 + sqlx + Rayon)
│   └── crates/
│       ├── kokkaiide-models/      # API_CONTRACT.md 準拠 DTO・AppError・バリデータ
│       ├── kokkaiide-parser/      # RS/MOF CSV パーサ・Money Call Graph・発言静的解析・Linter・Diff
│       ├── kokkaiide-db/          # PGroonga クエリ層・高速バルクインジェスタ・ワークスペース CRUD
│       ├── kokkaiide-ai/          # ローカル Grounded RAG・外部 LLM SSE・ドラフト整合性チェッカー
│       └── kokkaiide-server/      # Axum HTTP サーバー (`kokkaiide-server`) & インジェスタ CLI (`kokkaiide-ingest`)
├── frontend/                      # React 19 + TypeScript + Vite + Tailwind CSS v4 IDE UI
│   ├── src/
│   └── dist/                      # 本番ビルド成果物 (gitignore 対象)
├── scripts/                       # 礼儀正しいウェイト付き・レジューム対応オープンデータ取得スクリプト
│   ├── fetch_rs.py                # RSシステム CSV ZIP 取得 (FY2024–2026)
│   ├── fetch_mof.py               # 財務省 予算書 CSV 取得 (FY2024–2026)
│   ├── fetch_kokkai.py            # NDL 国会会議録 API 取得 (1.6s+ スロットリング)
│   ├── fetch_shuisho.py           # 衆議院 質問主意書・答弁書取得 (1.5s スロットリング)
│   └── fetch_all.sh               # 全データソース一括同期ラッパー
├── data/                          # ダウンロード済みオープンデータ実体 (gitignore 対象)
└── docs/
    ├── ARCHITECTURE.md            # アーキテクチャ設計書
    ├── API_CONTRACT.md            # REST / SSE API 契約仕様書
    └── DATA_SOURCES.md            # データソース・CSV 列定義・Gotchas 詳細仕様
```

---

## 起動方法

### 事前準備

- **Docker**（Docker Desktop 等が起動していること）
- **Rust**（バイナリ未ビルド時のみ `cargo` が必要）
- **Node.js / npm**（`frontend/dist` 未ビルド時および `--dev` 時のみ）
- **Python 3**（初回データ取得・`--sync` 時のみ。外部 pip パッケージ不要、標準ライブラリのみ）

### 通常起動（推奨）

Docker PostgreSQL の自動起動・マイグレーション適用、必要に応じた Rust リリースビルド・初回データ投入・`frontend/dist` ビルドを行った上で、Rust サーバーを起動します。

```bash
./start.sh
```

起動後、ブラウザで `http://127.0.0.1:8010/` を開いてください。

ポートを変更して起動する場合:

```bash
PORT=8020 POSTGRES_PORT=5434 ./start.sh
```

既定のデータベース接続先:

```text
DATABASE_URL=postgres://kokkaiide:kokkaiide@127.0.0.1:5434/kokkaiide
```

### 開発モード（Frontend HMR 有効）

Docker PostgreSQL (`:5434`) + Rust バックエンド (`http://127.0.0.1:8010/`) + Vite 開発サーバー (`http://127.0.0.1:5174/`) を同時起動します。`Ctrl+C` で両方まとめて終了します。

```bash
./start.sh --dev
```

### 政府オープンデータの最新化・再投入

```bash
# 公的サイトから礼儀正しいウェイト付きで最新取得し、PostgreSQL (PGroonga) を更新
./start.sh --sync

# 既にローカル data/ にあるファイルのみから高速再投入（再ダウンロードなし）
./start.sh --ingest
```

※ `--sync` / `--ingest` 実行時も、ユーザーのリサーチ案件 (`workspace_projects`)・アノテーション (`workspace_annotations`)・AI チャット履歴 (`ai_sessions` / `ai_messages`)・表示設定 (`user_preferences`) は安全に保持されます。

---

## キーボードショートカット

| ショートカット (macOS / Windows・Linux) | 動作 |
| --- | --- |
| `⌘K` または `⌘P` (`Ctrl+K` / `Ctrl+P`) | コマンドパレットを開く（行政事業・国会発言・支出先法人へクイック移動） |
| `⌘⇧F` (`Ctrl+Shift+F`) | PGroonga 横断全文検索サイドバーを開く |
| `⌘B` (`Ctrl+B`) | 左サイドバーの開閉 |
| `⌘\` (`Ctrl+\`) | 左右 2 ペイン分割ビュー（Split View）の切替 |
| `⌘J` (`Ctrl+J`) | 財政・行政健全性 Linter（問題パネル）の開閉 |
| `⌘I` (`Ctrl+I`) | AI 政策・答弁 RAG アシスタントパネルの開閉 |
| `⌘⇧Z` (`Ctrl+Shift+Z`) | Zen 集中リーディングモードの切替 |
| `⌥←` / `⌥→` (`Alt+←` / `Alt+→`) | エディタの閲覧履歴を戻る・進む |
| `⌘+Click` (`Ctrl+Click`) | 参照事業・支出先法人・国会会議録を右ペイン（分割表示）で開く |
| `⌘/` (`Ctrl+/`) | キーボードショートカット一覧モーダルを表示 |
| `Esc` | モーダルを閉じる / Zen モードを終了 |

---

## 主な REST / SSE API エンドポイント

詳細は [docs/API_CONTRACT.md](docs/API_CONTRACT.md) を参照してください。

- **システム・検索**: `GET /api/health`, `GET /api/stats`, `GET /api/search?q=...&scope=all|projects|speeches|recipients|questions|budgets`
- **行政事業レビュー**: `GET /api/projects`, `GET /api/projects/tree`, `GET /api/projects/{project_id}`, `GET /api/projects/{project_id}/money-graph`, `GET /api/projects/{project_id}/diff?from_year=...&to_year=...`
- **支出先法人逆引き**: `GET /api/recipients`, `GET /api/recipients/{corporate_number}`
- **国会会議録・質問主意書**: `GET /api/speeches`, `GET /api/speeches/{speech_id}`, `GET /api/meetings`, `GET /api/meetings/{issue_id}`, `GET /api/questions`, `GET /api/questions/{question_id}`
- **財務省予算書・Linter・分析**: `GET /api/budgets`, `GET /api/diagnostics`, `GET /api/analytics/overview`
- **ワークスペース・履歴・設定**: `/api/workspace/projects`, `/api/workspace/annotations`, `/api/history`, `/api/preferences`
- **AI RAG & ドラフト検査**: `GET /api/ai/status`, `GET/PUT /api/ai/settings`, `/api/ai/sessions`, `POST /api/ai/chat` (SSE), `POST /api/ai/check-draft`

---

## データ出典・ライセンス・免責事項

- **ソフトウェアライセンス**: 本リポジトリのソースコードは [MIT License](LICENSE) のもとでオープンソース公開されています。

本アプリケーションは以下の公的オープンデータを利用しています（詳細は [docs/DATA_SOURCES.md](docs/DATA_SOURCES.md) を参照）。

- **行政事業レビューシート（RSシステム）**:
  - 出典：行政事業レビュー見える化サイト（RSシステム）（デジタル庁・内閣官房行政改革推進本部事務局）`https://rssystem.go.jp/`
  - ライセンス：[公共データ利用規約（第1.0版 / PDL 1.0）](https://www.digital.go.jp/resources/open_data/public_data_license_v1.0)（CC BY 4.0 互換）
- **予算書データ**:
  - 出典：財務省 予算書・決算書データベース `https://www.bb.mof.go.jp/`
  - ライセンス：政府標準利用規約（第2.0版）/ 財務省利用規約に基づく出典記載利用
- **国会会議録**:
  - 出典：国立国会図書館 国会会議録検索システム API `https://kokkai.ndl.go.jp/api.html`
  - 利用条件：国立国会図書館 国会会議録検索システム API 利用規約を遵守（シングルスレッド・1.6 秒以上の礼儀正しい間隔制御により取得）
- **質問主意書・答弁書**:
  - 出典：衆議院ホームページ（質問答弁情報）`https://www.shugiin.go.jp/internet/itdb_shitsumon.nsf/html/shitsumon/menu_m.htm`
  - 利用条件：衆議院ホームページ利用規約を遵守（出典明示・1.5 秒以上の礼儀正しい間隔制御により取得）

> ※ 本アプリケーションが表示する予算額・執行実績・会議録・診断結果・AI 要約は公開データに基づく自動解析による参考表示です。公式な数値・議事録・答弁書の最終確認には各公的機関の原本をご参照ください。
