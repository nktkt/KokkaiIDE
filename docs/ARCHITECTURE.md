# KokkaiIDE アーキテクチャ設計書

**KokkaiIDE** は、日本の行政事業レビュー（RSシステム）・国会会議録（NDL API）・財務省予算書・質問主意書/答弁書を「ソースコードリーディング用 IDE」の操作体系で統合探索・監査・分析するためのローカル Web アプリケーションです。

---

## 1. システム構成

```mermaid
flowchart LR
    subgraph Sources["政府オープンデータ (ローカル保存 data/)"]
        RS["RSシステム CSV<br/>(行政事業レビュー 複数年度)"]
        NDL["NDL 国会会議録 API<br/>(JSONL 会議・発言)"]
        MOF["財務省 予算書データ"]
        SHU["衆参 質問主意書・答弁書"]
    end

    subgraph Ingest["Rust 並列インジェスタ (kokkaiide-ingest)"]
        P["kokkaiide-parser<br/>CSV/JSONL 解析・重複排除<br/>発言エンティティ抽出<br/>Money Call Graph・Linter"]
        I["kokkaiide-db COPY 投入<br/>クロスリファレンス生成"]
    end

    subgraph DB["Docker PostgreSQL 17 + PGroonga 4 (:5434)"]
        T1["rs_projects / rs_expenditures<br/>rs_expenditure_links / rs_kpis"]
        T2["diet_meetings / diet_speeches<br/>diet_questions / mof_budgets"]
        T3["cross_references / diagnostics"]
        T4["workspace_* / ai_* / history / prefs"]
    end

    subgraph Server["Rust Axum 0.8 サーバー (:8010)"]
        API["REST / SSE API<br/>kokkaiide-server"]
        AI["kokkaiide-ai<br/>Local Grounded RAG /<br/>外部LLM / ドラフト整合性検査"]
        DIST["静的配信 frontend/dist"]
    end

    subgraph UI["React 19 + TypeScript + Tailwind v4 IDE (:5174 dev)"]
        IDE["RS Explorer / Money Call Graph<br/>Diet Transcript Reader /<br/>Find All References / Linter / AI RAG"]
    end

    Sources --> P --> I --> DB
    DB <--> API
    DB <--> AI
    API <--> UI
    AI <--> UI
    DIST --> UI
```

---

## 2. ポート・コンテナ割り当て（LawIDE 非競合設計）

| コンポーネント | 既定アドレス / 識別子 | 備考 |
| --- | --- | --- |
| Docker PostgreSQL 17 + PGroonga 4 | `127.0.0.1:5434` (`kokkaiide-postgres`) | ボリューム `kokkaiide_pgdata`、DB/User/Pass `kokkaiide`。LawIDE (`:5433`) やローカル Postgres (`:5432`) と非競合 |
| Rust バックエンド (`kokkaiide-server`) | `127.0.0.1:8010` | `PORT` 環境変数で変更可。本番時は `frontend/dist` を SPA フォールバック配信 |
| Vite 開発サーバー (`--dev`) | `127.0.0.1:5174` | `/api` を `http://127.0.0.1:8010` にプロキシ |

---

## 3. データベース設計 (`db/migrations/`)

### `001_init.sql`（政府オープンデータ・クロスリファレンス・Linter）
- **金額単位の統一**: 全テーブルの金額カラムは `BIGINT`（日本円）に正規化。
- **政策重複計上の防止**: RSシステムの CSV は 1 事業が複数政策に紐付く行展開を含む場合があるため、`rs_projects` は `PRIMARY KEY (fiscal_year, project_id)` で一意化し、紐付く政策タグは `policy_tags_json (JSONB)` に集約する。
- **Money Call Graph (`rs_expenditures` + `rs_expenditure_links`)**: 支出先ブロック間の資金フロー（5-2）と各ブロック内の法人番号・契約方式・応札者数（5-1）を分離格納し、再委託深度（`max_depth`）と有向グラフを構築。
- **PGroonga 4 日本語全文検索インデックス**:
  - `rs_projects (project_name, ministry, bureau, division, summary, purpose)`
  - `rs_expenditures (recipient_name, corporate_number, block_name, expense_category, purpose)`
  - `mof_budgets (ministry, organization, item_name, subitem_name, account_name, note)`
  - `diet_speeches (speaker, speaker_group, speaker_position, meeting_name, speech_text)`
  - `diet_questions (title, submitter, question_text, answer_text)`
  - `diagnostics (title, detail, ministry, project_name)`
- **双方向リンク (`cross_references`)**: 国会発言・質問主意書から RS 行政事業・13桁法人番号・根拠法令への参照を索引化し、事業ビューア・法人逆引きビュー双方から即座に逆引き可能にする。
- **財政・行政健全性 Linter (`diagnostics`)**:
  - `DEEP_SUBCONTRACT`: 支出ブロック再委託深度 3 階層以上
  - `SINGLE_BID_HIGH`: 随意契約・一者応札比率が高い高額支出
  - `LOW_EXECUTION`: 執行率 60% 未満または巨額繰越・不用
  - `KPI_DRIFT`: 前年度比での KPI 指標変更・未達かつ予算増額
  - `POLICY_OVERLAP`: 他省庁と同一法人・類似テーマが重複する事業

### `002_workspace_ai_ux.sql`（永続ユーザーデータ）
- `workspace_projects` / `workspace_annotations`: 調査案件・行ハイライト・メモ（データ再同期 `--sync` でも削除されず保持）。
- `ai_settings` / `ai_sessions` / `ai_messages`: AI プロバイダ設定と永続チャット履歴（思考トレース・引用ソース付き）。
- `activity_history` / `user_preferences`: 検索・閲覧履歴と IDE 表示設定（テーマ・レイアウト・文字サイズ）。

---

## 4. Rust クレート構成 (`backend-rs/`)

- `kokkaiide-models`: `docs/API_CONTRACT.md` に準拠した共有 DTO・`AppError`・バリデータ。
- `kokkaiide-parser`: RS CSV パーサ（重複排除）、Money Call Graph・再委託深度計算、国会発言静的解析（事業名・金額・法令・過去答弁オフセット抽出）、財政健全性 Linter、年度間 Diff エンジン。
- `kokkaiide-db`: PostgreSQL + PGroonga 4 クエリ層、並列 COPY インジェスタ、クロスリファレンス構築、ワークスペース・履歴・設定 CRUD。
- `kokkaiide-ai`: API キー不要のローカル Grounded RAG、外部 LLM（Ollama / OpenAI 互換 / Gemini / Claude）SSE ストリーミング、答弁・政策ドラフト整合性チェッカー。
- `kokkaiide-server`: Axum 0.8 HTTP サーバーおよび `kokkaiide-ingest` CLI バイナリ。

---

## 5. フロントエンド IDE 構成 (`frontend/`)

- **React 19 + TypeScript + Vite + Tailwind CSS v4 + lucide-react**
- Dark IDE / Light Paper デュアルテーマ、Zen モード (`⌘⇧Z`)、分割ビュー (`⌘\`)、コマンドパレット (`⌘K`)、問題パネル (`⌘J`)、AI ドロワー (`⌘I`)。
- 中心エディタはマルチタブ混在対応（RS 事業レビュー / SVG Money Call Graph / 年度間 Diff / 国会会議録リーダー / 法人逆引き Find All References / 質問主意書 / 財務省予算書 / 分析ダッシュボード）。
