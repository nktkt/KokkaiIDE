# KokkaiIDE REST & SSE API Contract

Version: `0.1.0`
Base URL (default): `http://127.0.0.1:8010`
Frontend Vite dev proxy: `http://127.0.0.1:5174/api` -> `http://127.0.0.1:8010/api`
Database: PostgreSQL 17 + PGroonga 4 (`postgres://kokkaiide:kokkaiide@127.0.0.1:5434/kokkaiide`)

---

## Global Conventions

1. **JSON Encoding**: UTF-8, `snake_case` field names across all request/response payloads.
2. **Monetary Units**: Every monetary integer (`initial_budget`, `supplementary_budget`, `carryover`, `reserve_fund`, `total_budget`, `execution_amount`, `next_year_request`, `amount`, `prev_amount`, `diff_amount`) is an `int64` (`BIGINT`) in **Japanese Yen (円)**.
3. **Rates & Ratios**:
   - `execution_rate`, `achievement_rate`: percentage `number | null` (e.g. `84.5` means `84.5%`).
   - `single_bid_ratio`: ratio `number | null` in `0.0..=1.0` (e.g. `0.62` means `62%` of expenditure amount is single-bid / discretionary).
4. **Dates & Timestamps**:
   - Calendar dates (`meeting_date`, `submitted_date`, `answered_date`): ISO-8601 `YYYY-MM-DD` string (empty string `""` if unknown).
   - Timestamps (`created_at`, `updated_at`): RFC 3339 UTC string (e.g. `"2026-12-13T14:30:00Z"`).
5. **RS Project Identity**:
   - RS projects are uniquely keyed by `(fiscal_year, project_id)` in PostgreSQL so multi-policy tagging never double-counts budgets.
   - Endpoints keyed by `{project_id}` accept optional `?fiscal_year=<int>`; when omitted, the backend selects the latest available `fiscal_year` for that `project_id`.
6. **Highlighted Snippets**:
   - PGroonga search endpoints return HTML-escaped strings with `<mark>...</mark>` around matched terms (`snippet_html`).
7. **Error Envelope**:
   All 4xx/5xx responses return:
   ```json
   {
     "error": {
       "code": "NOT_FOUND",
       "message": "Project not found: 9999"
     }
   }
   ```
   Standard `code` values: `BAD_REQUEST`, `NOT_FOUND`, `CONFLICT`, `UPSTREAM_ERROR`, `INTERNAL_ERROR`.

---

## 1. System & Stats

### `GET /api/health`
Health probe checking PostgreSQL and PGroonga readiness.

Response `200 OK`:
```json
{
  "status": "ok",
  "service": "kokkaiide-server",
  "version": "0.1.0",
  "database": {
    "connected": true,
    "pgroonga": true,
    "pgroonga_version": "4.1.1"
  },
  "timestamp": "2026-12-13T14:30:00Z"
}
```

### `GET /api/stats`
Global corpus counts, facets, diagnostic tallies, and ingest watermarks.

Response `200 OK`:
```json
{
  "counts": {
    "rs_projects": 10240,
    "rs_projects_distinct": 5400,
    "rs_expenditures": 145000,
    "rs_expenditure_links": 48200,
    "rs_kpis": 24100,
    "mof_budgets": 9200,
    "diet_meetings": 420,
    "diet_speeches": 14800,
    "diet_questions": 310,
    "cross_references": 21500,
    "diagnostics": 1840
  },
  "fiscal_years": [2025, 2024],
  "latest_fiscal_year": 2025,
  "diet_sessions": [217, 216, 215, 214, 213],
  "houses": ["衆議院", "参議院"],
  "ministries": ["デジタル庁", "内閣府", "総務省"],
  "diagnostics_by_severity": {
    "error": 120,
    "warning": 980,
    "info": 740
  },
  "diagnostics_by_rule": {
    "DEEP_SUBCONTRACT": 140,
    "SINGLE_BID_HIGH": 420,
    "LOW_EXECUTION": 610,
    "KPI_DRIFT": 230,
    "POLICY_OVERLAP": 440
  },
  "meta": {
    "last_ingest_at": "2026-12-13T14:25:00Z"
  }
}
```

---

## 2. Unified PGroonga Full-Text Search

### `GET /api/search`
Fast CJK full-text search powered by PGroonga 4 (`&@~` with `&@` fallback).

Query parameters:
- `q` (string, required; empty string returns empty results with HTTP 200)
- `scope`: `"all" | "projects" | "speeches" | "recipients" | "questions" | "budgets"` (default `"all"`)
- `fiscal_year`: optional `int` (filters projects/recipients/budgets)
- `ministry`: optional `string`
- `house`: optional `string` (filters speeches/questions)
- `limit`: optional `int` (default `8` per bucket when `scope=all`, `25` for single scope; max `100`)
- `offset`: optional `int` (default `0`, applies to single-scope pagination)

Response `200 OK`:
```json
{
  "query": "デジタル",
  "scope": "all",
  "latency_ms": 14,
  "total": 1420,
  "totals": {
    "projects": 215,
    "speeches": 842,
    "recipients": 190,
    "questions": 28,
    "budgets": 145
  },
  "results": {
    "projects": [
      {
        "fiscal_year": 2025,
        "project_id": "0001",
        "ministry": "デジタル庁",
        "bureau": "国民向けサービスグループ",
        "project_name": "マイナポータル整備・運用事業",
        "total_budget": 12500000000,
        "execution_amount": 10800000000,
        "execution_rate": 86.4,
        "is_fund": false,
        "snippet_html": "<mark>デジタル</mark>社会の基盤としてマイナポータルを...",
        "score": 12.4
      }
    ],
    "speeches": [
      {
        "speech_id": "121305254X00120240126_012",
        "issue_id": "121305254X00120240126",
        "session_number": 213,
        "house": "衆議院",
        "meeting_name": "予算委員会",
        "meeting_date": "2024-02-05",
        "speaker": "河野太郎",
        "speaker_group": "自由民主党",
        "speaker_position": "デジタル大臣",
        "snippet_html": "...<mark>デジタル</mark>庁の予算執行につきましては...",
        "score": 9.8
      }
    ],
    "recipients": [
      {
        "corporate_number": "1010001008844",
        "recipient_name": "株式会社エヌ・ティ・ティ・データ",
        "total_amount": 48200000000,
        "project_count": 34,
        "ministry_count": 6,
        "ministries": ["デジタル庁", "総務省", "厚生労働省"],
        "single_bid_ratio": 0.41,
        "snippet_html": "<mark>デジタル</mark>庁システム開発業務...",
        "score": 8.2
      }
    ],
    "questions": [
      {
        "question_id": "shugiin-213-42",
        "session_number": 213,
        "house": "衆議院",
        "question_number": 42,
        "title": "デジタル行政推進事業における再委託に関する質問主意書",
        "submitter": "山田太郎",
        "submitted_date": "2024-03-10",
        "answered_date": "2024-03-19",
        "snippet_html": "...<mark>デジタル</mark>庁が所管する...",
        "score": 7.5
      }
    ],
    "budgets": [
      {
        "id": 102,
        "fiscal_year": 2025,
        "budget_type": "当初予算",
        "account_type": "一般会計",
        "ministry": "デジタル庁",
        "organization": "デジタル庁",
        "item_name": "情報システム整備費",
        "subitem_name": "情報処理業務庁費",
        "amount": 54000000000,
        "prev_amount": 49000000000,
        "diff_amount": 5000000000,
        "snippet_html": "<mark>デジタル</mark>庁 情報システム整備費",
        "score": 6.1
      }
    ]
  }
}
```

---

## 3. RSシステム 行政事業レビュー (Projects, Money Call Graph & Diff)

### `GET /api/projects`
Filterable, paginated list of RS projects.

Query parameters:
- `fiscal_year`: optional `int` (defaults to `latest_fiscal_year`; pass `all_years=true` to list across all years)
- `all_years`: optional `boolean` (default `false`)
- `ministry`: optional `string` (exact match)
- `bureau`: optional `string`
- `is_fund`: optional `boolean`
- `q`: optional `string` (PGroonga filter)
- `sort`: `"budget_desc" | "execution_desc" | "execution_rate_asc" | "name_asc"` (default `"budget_desc"`)
- `limit`: optional `int` (default `50`, max `200`)
- `offset`: optional `int` (default `0`)

Response `200 OK`:
```json
{
  "fiscal_year": 2025,
  "available_years": [2025, 2024],
  "total": 5120,
  "items": [
    {
      "fiscal_year": 2025,
      "project_id": "0001",
      "ministry": "デジタル庁",
      "bureau": "国民向けサービスグループ",
      "division": "企画課",
      "project_name": "マイナポータル整備・運用事業",
      "initial_budget": 10000000000,
      "supplementary_budget": 2500000000,
      "carryover": 0,
      "total_budget": 12500000000,
      "execution_amount": 10800000000,
      "execution_rate": 86.4,
      "next_year_request": 13100000000,
      "is_fund": false,
      "diagnostic_count": 2
    }
  ]
}
```

### `GET /api/projects/tree`
Hierarchical `Ministry -> Bureau -> Project` tree for the Left RS Explorer.

Query parameters:
- `fiscal_year`: optional `int` (defaults to `latest_fiscal_year`)
- `is_fund`: optional `boolean`
- `q`: optional `string` (filters matching projects and prunes empty branches)

Response `200 OK`:
```json
{
  "fiscal_year": 2025,
  "available_years": [2025, 2024],
  "total_projects": 5120,
  "total_budget": 112000000000000,
  "total_execution": 98500000000000,
  "ministries": [
    {
      "ministry": "デジタル庁",
      "project_count": 48,
      "total_budget": 480000000000,
      "total_execution": 420000000000,
      "execution_rate": 87.5,
      "bureaus": [
        {
          "bureau": "国民向けサービスグループ",
          "project_count": 12,
          "total_budget": 120000000000,
          "total_execution": 105000000000,
          "projects": [
            {
              "project_id": "0001",
              "project_name": "マイナポータル整備・運用事業",
              "total_budget": 12500000000,
              "execution_rate": 86.4,
              "is_fund": false,
              "diagnostic_count": 2
            }
          ]
        }
      ]
    }
  ]
}
```

### `GET /api/projects/{project_id}`
Full RS project reading view (budgets, KPIs, expenditures, related speeches, laws, and diagnostics).

Query parameters:
- `fiscal_year`: optional `int` (defaults to latest fiscal year containing `project_id`)

Response `200 OK`:
```json
{
  "project": {
    "fiscal_year": 2025,
    "project_id": "0001",
    "ministry": "デジタル庁",
    "bureau": "国民向けサービスグループ",
    "division": "企画課",
    "project_name": "マイナポータル整備・運用事業",
    "start_year": 2017,
    "end_year": null,
    "summary": "マイナポータルの開発・保守運用を行う...",
    "purpose": "国民の利便性向上と行政手続のオンライン化...",
    "current_issue": "...",
    "budget_year": 2024,
    "initial_budget": 10000000000,
    "supplementary_budget": 2500000000,
    "carryover": 0,
    "reserve_fund": 0,
    "total_budget": 12500000000,
    "execution_amount": 10800000000,
    "execution_rate": 86.4,
    "next_year_request": 13100000000,
    "is_fund": false,
    "account_category": "一般会計",
    "implementation_method": "委託",
    "related_laws": ["行政手続における特定の個人を識別するための番号の利用等に関する法律"],
    "policy_tags": ["デジタル社会の形成"]
  },
  "available_years": [
    {
      "fiscal_year": 2025,
      "total_budget": 12500000000,
      "execution_amount": 10800000000,
      "execution_rate": 86.4,
      "next_year_request": 13100000000
    },
    {
      "fiscal_year": 2024,
      "total_budget": 11200000000,
      "execution_amount": 9800000000,
      "execution_rate": 87.5,
      "next_year_request": 12000000000
    }
  ],
  "kpis": [
    {
      "id": 101,
      "fiscal_year": 2025,
      "project_id": "0001",
      "kpi_type": "短期アウトカム",
      "indicator_name": "マイナポータル利用者満足度",
      "unit": "%",
      "target_year": 2025,
      "target_value": "80",
      "actual_value": "74.2",
      "achievement_rate": 92.8,
      "note": ""
    }
  ],
  "expenditures": [
    {
      "id": 5001,
      "fiscal_year": 2025,
      "project_id": "0001",
      "block_id": "A",
      "block_name": "システム運用委託",
      "recipient_name": "株式会社サンプル",
      "corporate_number": "1010001008844",
      "location": "東京都江東区",
      "amount": 4500000000,
      "block_total_amount": 6000000000,
      "contract_method": "一般競争入札（総合評価）",
      "bidder_count": 1,
      "is_single_bid": true,
      "expense_category": "役務費",
      "purpose": "システム保守運用",
      "is_other_recipient": false
    }
  ],
  "expenditure_summary": {
    "total_amount": 10800000000,
    "recipient_count": 14,
    "block_count": 4,
    "single_bid_count": 3,
    "single_bid_amount": 5200000000,
    "single_bid_ratio": 0.481,
    "max_subcontract_depth": 3
  },
  "related_speeches": [
    {
      "speech_id": "121305254X00120240126_012",
      "issue_id": "121305254X00120240126",
      "session_number": 213,
      "house": "衆議院",
      "meeting_name": "予算委員会",
      "meeting_date": "2024-02-05",
      "speaker": "河野太郎",
      "speaker_group": "自由民主党",
      "speaker_position": "デジタル大臣",
      "ref_label": "マイナポータル整備・運用事業",
      "snippet": "...マイナポータル整備・運用事業における...",
      "confidence": 0.95
    }
  ],
  "diagnostics": [
    {
      "id": "DEEP_SUBCONTRACT:2025:0001",
      "rule_code": "DEEP_SUBCONTRACT",
      "rule_label": "多重再委託",
      "severity": "warning",
      "target_type": "project",
      "target_id": "0001",
      "fiscal_year": 2025,
      "ministry": "デジタル庁",
      "project_name": "マイナポータル整備・運用事業",
      "title": "再委託深度が3階層に達しています",
      "detail": "ブロック A -> B -> C への3段階再委託チェーンを検出しました。",
      "metrics": { "max_depth": 3, "chain": ["A", "B", "C"] }
    }
  ]
}
```

### `GET /api/projects/{project_id}/money-graph`
Directed money-flow graph (`省庁 -> 事業 -> 支出ブロック -> 再委託ブロック`) for interactive SVG visualization.

Query parameters:
- `fiscal_year`: optional `int` (defaults to latest fiscal year containing `project_id`)

Response `200 OK`:
```json
{
  "project_id": "0001",
  "fiscal_year": 2025,
  "project_name": "マイナポータル整備・運用事業",
  "ministry": "デジタル庁",
  "total_budget": 12500000000,
  "execution_amount": 10800000000,
  "max_depth": 3,
  "nodes": [
    {
      "id": "ministry:デジタル庁",
      "kind": "ministry",
      "label": "デジタル庁",
      "block_id": null,
      "corporate_number": null,
      "depth": 0,
      "amount": 12500000000,
      "recipient_count": 0,
      "single_bid_ratio": null,
      "contract_method": null,
      "top_recipients": []
    },
    {
      "id": "project:0001",
      "kind": "project",
      "label": "マイナポータル整備・運用事業",
      "block_id": null,
      "corporate_number": null,
      "depth": 1,
      "amount": 10800000000,
      "recipient_count": 14,
      "single_bid_ratio": 0.481,
      "contract_method": "委託",
      "top_recipients": []
    },
    {
      "id": "block:A",
      "kind": "block",
      "label": "A: システム運用委託",
      "block_id": "A",
      "corporate_number": "1010001008844",
      "depth": 2,
      "amount": 6000000000,
      "recipient_count": 4,
      "single_bid_ratio": 0.75,
      "contract_method": "一般競争入札（総合評価）",
      "top_recipients": [
        {
          "recipient_name": "株式会社サンプル",
          "corporate_number": "1010001008844",
          "amount": 4500000000,
          "contract_method": "一般競争入札（総合評価）",
          "is_single_bid": true
        }
      ]
    }
  ],
  "edges": [
    {
      "id": "e:ministry->project",
      "source": "ministry:デジタル庁",
      "target": "project:0001",
      "amount": 10800000000,
      "flow_type": "予算執行",
      "is_subcontract": false
    },
    {
      "id": "e:project->A",
      "source": "project:0001",
      "target": "block:A",
      "amount": 6000000000,
      "flow_type": "委託",
      "is_subcontract": false
    }
  ]
}
```

### `GET /api/projects/{project_id}/diff`
Year-over-year Time-Travel & Side-by-Side Diff for an RS project.

Query parameters:
- `from_year`: optional `int` (defaults to previous available year)
- `to_year`: optional `int` (defaults to latest available year)

Response `200 OK`:
```json
{
  "project_id": "0001",
  "from_year": 2024,
  "to_year": 2025,
  "available_years": [2025, 2024],
  "from_project": { "fiscal_year": 2024, "project_name": "...", "total_budget": 11200000000, "execution_amount": 9800000000, "execution_rate": 87.5 },
  "to_project": { "fiscal_year": 2025, "project_name": "...", "total_budget": 12500000000, "execution_amount": 10800000000, "execution_rate": 86.4 },
  "budget_diff": {
    "initial_budget": { "from": 9500000000, "to": 10000000000, "delta": 500000000, "delta_pct": 5.26 },
    "supplementary_budget": { "from": 1700000000, "to": 2500000000, "delta": 800000000, "delta_pct": 47.06 },
    "carryover": { "from": 0, "to": 0, "delta": 0, "delta_pct": null },
    "total_budget": { "from": 11200000000, "to": 12500000000, "delta": 1300000000, "delta_pct": 11.61 },
    "execution_amount": { "from": 9800000000, "to": 10800000000, "delta": 1000000000, "delta_pct": 10.2 },
    "next_year_request": { "from": 12000000000, "to": 13100000000, "delta": 1100000000, "delta_pct": 9.17 }
  },
  "text_diffs": {
    "project_name": { "changed": false, "from": "...", "to": "...", "hunks": [] },
    "summary": {
      "changed": true,
      "from": "...",
      "to": "...",
      "hunks": [
        { "op": "equal", "text": "マイナポータルの" },
        { "op": "delete", "text": "構築・" },
        { "op": "insert", "text": "機能拡充および" }
      ]
    },
    "purpose": { "changed": false, "from": "...", "to": "...", "hunks": [] },
    "current_issue": { "changed": false, "from": "...", "to": "...", "hunks": [] }
  },
  "kpi_diffs": {
    "added": [],
    "removed": [],
    "modified": [
      {
        "indicator_name": "マイナポータル利用者満足度",
        "from_target": "75",
        "to_target": "80",
        "from_actual": "71.0",
        "to_actual": "74.2",
        "from_achievement_rate": 94.7,
        "to_achievement_rate": 92.8
      }
    ],
    "unchanged": []
  },
  "recipient_diffs": {
    "added": [],
    "removed": [],
    "changed": [
      {
        "corporate_number": "1010001008844",
        "recipient_name": "株式会社サンプル",
        "from_amount": 4000000000,
        "to_amount": 4500000000,
        "delta": 500000000
      }
    ]
  }
}
```

---

## 4. 支出先法人 逆引き (Find All References)

### `GET /api/recipients`
Aggregated expenditure recipients grouped by 13-digit corporate number (`corporate_number`).

Query parameters:
- `q`: optional `string` (searches recipient name or corporate number via PGroonga)
- `fiscal_year`: optional `int` (omit to aggregate across all fiscal years)
- `ministry`: optional `string`
- `only_single_bid`: optional `boolean` (default `false`)
- `sort`: `"amount_desc" | "projects_desc" | "single_bid_desc"` (default `"amount_desc"`)
- `limit`: optional `int` (default `50`, max `200`)
- `offset`: optional `int` (default `0`)

Response `200 OK`:
```json
{
  "fiscal_year": null,
  "total": 18420,
  "items": [
    {
      "corporate_number": "1010001008844",
      "recipient_name": "株式会社エヌ・ティ・ティ・データ",
      "location": "東京都江東区",
      "total_amount": 48200000000,
      "project_count": 34,
      "ministry_count": 6,
      "ministries": ["デジタル庁", "総務省", "厚生労働省"],
      "single_bid_amount": 19700000000,
      "single_bid_ratio": 0.409,
      "fiscal_years": [2025, 2024]
    }
  ]
}
```

### `GET /api/recipients/{corporate_number}`
Find All References across all ministries, fiscal years, RS projects, and Diet speeches for one 13-digit `corporate_number`.

Query parameters:
- `fiscal_year`: optional `int` (filters `references`; `by_fiscal_year` always returns all years)

Response `200 OK`:
```json
{
  "corporate_number": "1010001008844",
  "recipient_name": "株式会社エヌ・ティ・ティ・データ",
  "aliases": ["（株）ＮＴＴデータ"],
  "location": "東京都江東区",
  "summary": {
    "total_amount": 48200000000,
    "project_count": 34,
    "ministry_count": 6,
    "record_count": 58,
    "single_bid_count": 19,
    "single_bid_amount": 19700000000,
    "single_bid_ratio": 0.409,
    "contract_methods": [
      { "method": "一般競争入札（総合評価）", "count": 32, "amount": 28500000000 },
      { "method": "随意契約（企画競争）", "count": 15, "amount": 14200000000 }
    ]
  },
  "by_fiscal_year": [
    { "fiscal_year": 2025, "total_amount": 25100000000, "project_count": 21, "ministry_count": 6 },
    { "fiscal_year": 2024, "total_amount": 23100000000, "project_count": 19, "ministry_count": 5 }
  ],
  "by_ministry": [
    { "ministry": "デジタル庁", "total_amount": 18000000000, "project_count": 11, "single_bid_amount": 8000000000 }
  ],
  "references": [
    {
      "fiscal_year": 2025,
      "project_id": "0001",
      "project_name": "マイナポータル整備・運用事業",
      "ministry": "デジタル庁",
      "bureau": "国民向けサービスグループ",
      "block_id": "A",
      "block_name": "システム運用委託",
      "amount": 4500000000,
      "contract_method": "一般競争入札（総合評価）",
      "bidder_count": 1,
      "is_single_bid": true,
      "expense_category": "役務費",
      "purpose": "システム保守運用",
      "subcontract_depth": 1
    }
  ],
  "related_speeches": [],
  "diagnostics": []
}
```

---

## 5. 国会会議録 (Diet Speeches & Meetings)

### `GET /api/speeches`
Diet speech explorer with facets and PGroonga search.

Query parameters:
- `session`: optional `int` (Diet session number, e.g. `213`)
- `house`: optional `string` (`"衆議院"` | `"参議院"`)
- `meeting_name`: optional `string` (committee name, e.g. `"予算委員会"`)
- `speaker`: optional `string` (substring or exact)
- `speaker_group`: optional `string` (party / parliamentary group)
- `date_from`: optional `YYYY-MM-DD`
- `date_to`: optional `YYYY-MM-DD`
- `q`: optional `string` (PGroonga query)
- `limit`: optional `int` (default `30`, max `100`)
- `offset`: optional `int` (default `0`)

Response `200 OK`:
```json
{
  "total": 14800,
  "facets": {
    "sessions": [217, 216, 215, 214, 213],
    "houses": ["衆議院", "参議院"],
    "meetings": [
      { "meeting_name": "予算委員会", "count": 4120 },
      { "meeting_name": "本会議", "count": 2380 }
    ],
    "speaker_groups": [
      { "speaker_group": "自由民主党", "count": 3200 },
      { "speaker_group": "立憲民主党・無所属", "count": 2100 }
    ]
  },
  "items": [
    {
      "speech_id": "121305254X00120240126_012",
      "issue_id": "121305254X00120240126",
      "session_number": 213,
      "house": "衆議院",
      "meeting_name": "予算委員会",
      "meeting_date": "2024-02-05",
      "speech_order": 12,
      "speaker": "河野太郎",
      "speaker_group": "自由民主党",
      "speaker_position": "デジタル大臣",
      "speaker_role": "",
      "snippet_html": "...<mark>マイナポータル</mark>の予算執行について...",
      "speech_url": "https://kokkai.ndl.go.jp/txt/121305254X00120240126/12",
      "ref_count": 3
    }
  ]
}
```

### `GET /api/speeches/{speech_id}`
Full Diet speech transcript with static-analysis entity highlights (projects, amounts, laws, past answers, recipients) and reverse references.

Response `200 OK`:
```json
{
  "speech": {
    "speech_id": "121305254X00120240126_012",
    "issue_id": "121305254X00120240126",
    "session_number": 213,
    "house": "衆議院",
    "meeting_name": "予算委員会",
    "meeting_date": "2024-02-05",
    "speech_order": 12,
    "speaker": "河野太郎",
    "speaker_yomi": "こうのたろう",
    "speaker_group": "自由民主党",
    "speaker_position": "デジタル大臣",
    "speaker_role": "",
    "speech_text": "○河野国務大臣　お答えいたします。デジタル庁のマイナポータル整備・運用事業に125億円を計上しており...",
    "speech_url": "https://kokkai.ndl.go.jp/txt/121305254X00120240126/12"
  },
  "meeting": {
    "issue_id": "121305254X00120240126",
    "session_number": 213,
    "house": "衆議院",
    "meeting_name": "予算委員会",
    "issue_number": "第1号",
    "meeting_date": "2024-02-05",
    "speech_count": 94,
    "meeting_url": "https://kokkai.ndl.go.jp/txt/121305254X00120240126",
    "pdf_url": "https://kokkai.ndl.go.jp/pdf/121305254X00120240126"
  },
  "prev_speech_id": "121305254X00120240126_011",
  "next_speech_id": "121305254X00120240126_013",
  "entities": [
    {
      "start_char": 23,
      "end_char": 37,
      "kind": "project",
      "matched_text": "マイナポータル整備・運用事業",
      "normalized_value": "0001",
      "target_type": "project",
      "target_id": "0001",
      "fiscal_year": 2025,
      "preview_title": "マイナポータル整備・運用事業 (デジタル庁)",
      "preview_summary": "FY2025 予算 125.0億円 / 執行率 86.4%",
      "confidence": 0.96
    },
    {
      "start_char": 38,
      "end_char": 43,
      "kind": "amount",
      "matched_text": "125億円",
      "normalized_value": "12500000000",
      "target_type": null,
      "target_id": null,
      "fiscal_year": null,
      "preview_title": "125億円",
      "preview_summary": "12,500,000,000円",
      "confidence": 1.0
    }
  ],
  "references": [
    {
      "target_type": "project",
      "target_id": "0001",
      "fiscal_year": 2025,
      "ref_label": "マイナポータル整備・運用事業",
      "snippet": "...マイナポータル整備・運用事業に125億円...",
      "confidence": 0.96
    }
  ]
}
```
Note: `start_char` and `end_char` are **Unicode scalar value (`char`) indices** (matching JS UTF-16 BMP offsets for Japanese text; backend emits `char` indices and frontend safely slices or falls back if astral characters exist).

### `GET /api/meetings`
Meeting list for browsing sessions and committees.

Query parameters: `session?`, `house?`, `meeting_name?`, `date_from?`, `date_to?`, `limit?` (default `40`), `offset?` (default `0`).

Response `200 OK`:
```json
{
  "total": 420,
  "items": [
    {
      "issue_id": "121305254X00120240126",
      "session_number": 213,
      "house": "衆議院",
      "meeting_name": "予算委員会",
      "issue_number": "第1号",
      "meeting_date": "2024-02-05",
      "closing": false,
      "speech_count": 94,
      "meeting_url": "https://kokkai.ndl.go.jp/txt/121305254X00120240126",
      "pdf_url": ""
    }
  ]
}
```

### `GET /api/meetings/{issue_id}`
Full meeting view with ordered speeches and cross-referenced projects.

Response `200 OK`:
```json
{
  "meeting": { "...": "same shape as above" },
  "speeches": [
    {
      "speech_id": "121305254X00120240126_001",
      "speech_order": 1,
      "speaker": "小野寺五典",
      "speaker_group": "自由民主党",
      "speaker_position": "委員長",
      "speaker_role": "",
      "excerpt": "これより会議を開きます...",
      "speech_length": 140,
      "ref_count": 0
    }
  ],
  "related_projects": [
    {
      "target_type": "project",
      "target_id": "0001",
      "fiscal_year": 2025,
      "ref_label": "マイナポータル整備・運用事業",
      "mention_count": 4
    }
  ]
}
```

---

## 6. 質問主意書・答弁書 (Diet Questions & Cabinet Answers)

### `GET /api/questions`
Query parameters: `session?`, `house?`, `submitter?`, `q?`, `limit?` (default `30`, max `100`), `offset?` (default `0`).

Response `200 OK`:
```json
{
  "total": 310,
  "sessions": [217, 216, 215, 214, 213],
  "items": [
    {
      "question_id": "shugiin-213-42",
      "session_number": 213,
      "house": "衆議院",
      "question_number": 42,
      "title": "デジタル行政推進事業における再委託に関する質問主意書",
      "submitter": "山田太郎",
      "submitter_group": "立憲民主党",
      "submitted_date": "2024-03-10",
      "answered_date": "2024-03-19",
      "has_answer": true,
      "snippet_html": "..."
    }
  ]
}
```

### `GET /api/questions/{question_id}`
Response `200 OK`:
```json
{
  "question": {
    "question_id": "shugiin-213-42",
    "session_number": 213,
    "house": "衆議院",
    "question_number": 42,
    "title": "...",
    "submitter": "...",
    "submitter_group": "...",
    "submitted_date": "2024-03-10",
    "answered_date": "2024-03-19",
    "question_text": "...",
    "answer_text": "...",
    "source_url": "https://...",
    "answer_url": "https://..."
  },
  "entities": [],
  "related_projects": [],
  "related_speeches": []
}
```

---

## 7. 財務省 予算書 (MOF Budgets)

### `GET /api/budgets`
Query parameters: `fiscal_year?`, `budget_type?`, `account_type?`, `ministry?`, `q?`, `limit?` (default `100`, max `500`), `offset?` (default `0`).

Response `200 OK`:
```json
{
  "fiscal_year": 2025,
  "available_years": [2025, 2024],
  "budget_types": ["当初予算", "補正予算"],
  "account_types": ["一般会計", "特別会計"],
  "total": 9200,
  "total_amount": 115500000000000,
  "total_prev_amount": 112500000000000,
  "ministries": [
    {
      "ministry": "厚生労働省",
      "item_count": 820,
      "amount": 34000000000000,
      "prev_amount": 33500000000000,
      "diff_amount": 500000000000
    }
  ],
  "items": [
    {
      "id": 102,
      "fiscal_year": 2025,
      "budget_type": "当初予算",
      "account_type": "一般会計",
      "account_name": "一般会計",
      "ministry": "デジタル庁",
      "organization": "デジタル庁",
      "item_code": "010-01",
      "item_name": "情報システム整備費",
      "subitem_name": "情報処理業務庁費",
      "amount": 54000000000,
      "prev_amount": 49000000000,
      "diff_amount": 5000000000,
      "note": ""
    }
  ]
}
```

---

## 8. 財政・行政健全性 Linter (Diagnostics / Problem Panel `⌘J`)

### `GET /api/diagnostics`
Query parameters:
- `rule_code`: optional `"DEEP_SUBCONTRACT" | "SINGLE_BID_HIGH" | "LOW_EXECUTION" | "KPI_DRIFT" | "POLICY_OVERLAP"`
- `severity`: optional `"error" | "warning" | "info"`
- `ministry`: optional `string`
- `fiscal_year`: optional `int`
- `target_type`: optional `"project" | "recipient" | "speech" | "budget"`
- `target_id`: optional `string`
- `q`: optional `string` (PGroonga)
- `limit`: optional `int` (default `50`, max `200`)
- `offset`: optional `int` (default `0`)

Response `200 OK`:
```json
{
  "total": 1840,
  "counts_by_severity": { "error": 120, "warning": 980, "info": 740 },
  "counts_by_rule": {
    "DEEP_SUBCONTRACT": 140,
    "SINGLE_BID_HIGH": 420,
    "LOW_EXECUTION": 610,
    "KPI_DRIFT": 230,
    "POLICY_OVERLAP": 440
  },
  "items": [
    {
      "id": "DEEP_SUBCONTRACT:2025:0001",
      "rule_code": "DEEP_SUBCONTRACT",
      "rule_label": "多重再委託",
      "severity": "warning",
      "target_type": "project",
      "target_id": "0001",
      "fiscal_year": 2025,
      "ministry": "デジタル庁",
      "project_name": "マイナポータル整備・運用事業",
      "title": "再委託深度が3階層に達しています",
      "detail": "ブロック A -> B -> C への3段階再委託チェーンを検出しました。",
      "metrics": { "max_depth": 3, "chain": ["A", "B", "C"] }
    }
  ]
}
```

---

## 9. 分析ダッシュボード (Analytics Overview)

### `GET /api/analytics/overview`
Query parameters:
- `fiscal_year`: optional `int` (defaults to `latest_fiscal_year`)

Response `200 OK`:
```json
{
  "fiscal_year": 2025,
  "available_years": [2025, 2024],
  "summary": {
    "total_projects": 5120,
    "total_budget": 112000000000000,
    "total_execution": 98500000000000,
    "overall_execution_rate": 87.9,
    "total_expenditure_records": 72000,
    "total_speeches": 14800,
    "total_diagnostics": 1840
  },
  "ministry_budgets": [
    {
      "ministry": "厚生労働省",
      "project_count": 640,
      "total_budget": 34000000000000,
      "total_execution": 31800000000000,
      "execution_rate": 93.5,
      "carryover": 850000000000
    }
  ],
  "top_recipients": [
    {
      "corporate_number": "1010001008844",
      "recipient_name": "株式会社エヌ・ティ・ティ・データ",
      "total_amount": 48200000000,
      "project_count": 34,
      "ministry_count": 6,
      "single_bid_ratio": 0.409
    }
  ],
  "subcontract_depth_distribution": [
    { "depth": 1, "project_count": 3100, "total_amount": 52000000000000 },
    { "depth": 2, "project_count": 1420, "total_amount": 28000000000000 },
    { "depth": 3, "project_count": 140, "total_amount": 6500000000000 }
  ],
  "deepest_subcontract_projects": [
    {
      "fiscal_year": 2025,
      "project_id": "0412",
      "project_name": "...",
      "ministry": "経済産業省",
      "max_depth": 5,
      "total_budget": 120000000000,
      "block_count": 18
    }
  ],
  "speech_trends_by_month": [
    { "month": "2024-02", "speech_count": 1820, "meeting_count": 48 },
    { "month": "2024-03", "speech_count": 2140, "meeting_count": 56 }
  ],
  "speech_by_committee": [
    { "meeting_name": "予算委員会", "house": "衆議院", "speech_count": 3100, "meeting_count": 42 }
  ],
  "diagnostic_breakdown": [
    { "rule_code": "DEEP_SUBCONTRACT", "rule_label": "多重再委託", "error_count": 18, "warning_count": 122, "info_count": 0, "total": 140 }
  ]
}
```

---

## 10. リサーチ案件・アノテーション・操作履歴・表示設定

### Workspace Projects
- `GET /api/workspace/projects?include_archived=false` -> `{ "projects": [WorkspaceProject] }`
- `POST /api/workspace/projects` body `{ "name": "...", "description"?: "...", "color"?: "sky" }` -> `201 Created` `{ "project": WorkspaceProject }`
- `PATCH /api/workspace/projects/{id}` body `{ "name"?, "description"?, "color"?, "pinned"?, "archived"? }` -> `{ "project": WorkspaceProject }`
- `DELETE /api/workspace/projects/{id}` -> `{ "deleted": true, "id": "..." }` (`id="default"` returns `400 BAD_REQUEST`)

`WorkspaceProject`:
```json
{
  "id": "default",
  "name": "一般調査ノート",
  "description": "デフォルトの国政・予算・国会審議リサーチ案件",
  "color": "sky",
  "archived": false,
  "pinned": false,
  "annotation_count": 5,
  "created_at": "2026-12-13T14:00:00Z",
  "updated_at": "2026-12-13T14:00:00Z"
}
```

### Workspace Annotations
- `GET /api/workspace/annotations?workspace_project_id=...&target_type=...&target_id=...&fiscal_year=...` -> `{ "annotations": [WorkspaceAnnotation] }`
- `POST /api/workspace/annotations` body `{ "workspace_project_id"?: "default", "target_type", "target_id", "fiscal_year"?, "target_title"?, "anchor_line"?, "quote_text"?, "memo", "color"?: "amber", "tags"?: [] }` -> `201 Created` `{ "annotation": WorkspaceAnnotation }`
- `PATCH /api/workspace/annotations/{id}` body `{ "memo"?, "color"?, "tags"?, "workspace_project_id"? }` -> `{ "annotation": WorkspaceAnnotation }`
- `DELETE /api/workspace/annotations/{id}` -> `{ "deleted": true, "id": "..." }`

`WorkspaceAnnotation`:
```json
{
  "id": "ann_...",
  "workspace_project_id": "default",
  "target_type": "project",
  "target_id": "0001",
  "fiscal_year": 2025,
  "target_title": "マイナポータル整備・運用事業",
  "anchor_line": 1,
  "quote_text": "執行率 86.4%",
  "memo": "3階層再委託の契約妥当性を要確認",
  "color": "amber",
  "tags": ["再委託", "デジタル庁"],
  "created_at": "2026-12-13T14:10:00Z",
  "updated_at": "2026-12-13T14:10:00Z"
}
```

### Activity History
- `GET /api/history?kind=...&limit=50` -> `{ "items": [ActivityHistoryItem] }`
- `POST /api/history` body `{ "kind", "title", "query_text"?, "target_type"?, "target_id"?, "fiscal_year"?, "metadata"? }` -> `201 Created` `{ "item": ActivityHistoryItem }`
- `DELETE /api/history` -> `{ "cleared": true }`

### User Preferences
- `GET /api/preferences` -> `{ "prefs": { "theme": "dark", "layout_preset": "standard", "font_family": "sans", "font_size": 14, "line_height": 1.75, "default_fiscal_year": null, "show_entity_highlights": true, "active_workspace_project_id": "default" } }`
- `PUT /api/preferences` body `{ "prefs": { ... } }` (merged with existing JSONB) -> `{ "prefs": { ... } }`

---

## 11. AI 政策・答弁 RAG & ドラフト整合性チェッカー

### `GET /api/ai/status`
```json
{
  "active_provider": "local",
  "active_model": "grounded-rag-v1",
  "local_rag_available": true,
  "providers": [
    { "id": "local", "label": "ローカル Grounded RAG (APIキー不要)", "configured": true, "requires_key": false, "default_model": "grounded-rag-v1", "base_url": "" },
    { "id": "ollama", "label": "Ollama (ローカルLLM)", "configured": false, "requires_key": false, "default_model": "qwen2.5:14b", "base_url": "http://127.0.0.1:11434" },
    { "id": "openai", "label": "OpenAI 互換 API", "configured": false, "requires_key": true, "default_model": "gpt-4o-mini", "base_url": "https://api.openai.com/v1" },
    { "id": "gemini", "label": "Google Gemini API", "configured": false, "requires_key": true, "default_model": "gemini-2.5-flash", "base_url": "https://generativelanguage.googleapis.com" },
    { "id": "anthropic", "label": "Anthropic Claude API", "configured": false, "requires_key": true, "default_model": "claude-sonnet-4-5", "base_url": "https://api.anthropic.com" }
  ]
}
```

### `GET /api/ai/settings` & `PUT /api/ai/settings`
- `GET` returns `{ "active_provider", "active_model", "base_url", "temperature", "thinking_mode", "configured_providers": ["local"] }` (never exposes plaintext API keys).
- `PUT` accepts `{ "active_provider"?, "active_model"?, "base_url"?, "temperature"?, "thinking_mode"?, "api_key_provider"?, "api_key"? }` and returns updated sanitized settings.

### AI Chat Sessions
- `GET /api/ai/sessions?workspace_project_id=...&include_archived=false` -> `{ "sessions": [AiSessionSummary] }`
- `POST /api/ai/sessions` body `{ "title"?, "context_type"?, "context_id"?, "fiscal_year"?, "workspace_project_id"? }` -> `201 Created` `{ "session": AiSessionSummary }`
- `GET /api/ai/sessions/{id}` -> `{ "session": AiSessionSummary, "messages": [AiMessage] }`
- `PATCH /api/ai/sessions/{id}` body `{ "title"?, "pinned"?, "archived"?, "workspace_project_id"? }` -> `{ "session": AiSessionSummary }`
- `DELETE /api/ai/sessions/{id}` -> `{ "deleted": true, "id": "..." }`

### `POST /api/ai/chat`
Request body:
```json
{
  "session_id": null,
  "message": "デジタル庁の執行率が低い事業と再委託リスクを要約してください",
  "action": "chat",
  "context_type": "project",
  "context_id": "0001",
  "fiscal_year": 2025,
  "workspace_project_id": "default",
  "thinking_mode": "balanced",
  "stream": true
}
```

- When `stream` is `true` (default): responds with `Content-Type: text/event-stream`:
  - `event: meta` -> `{"session_id":"...","provider":"local","model":"grounded-rag-v1"}`
  - `event: thinking` -> `{"step":"retrieve","detail":"PGroonga で関連する行政事業・支出先・国会発言を検索しています..."}`
  - `event: citations` -> `{"citations":[AiCitation]}`
  - `event: delta` -> `{"text":"..."}`
  - `event: done` -> `{"session_id":"...","message_id":"...","content":"...","citations":[AiCitation],"thinking_steps":[...],"provider_used":"local","model_used":"grounded-rag-v1","fallback_notice":null,"latency_ms":42}`
  - `event: error` -> `{"error":"..."}`
- When `stream` is `false`: responds with `200 OK` JSON `{ "session_id": "...", "message": AiMessage }`.

`AiCitation`:
```json
{
  "kind": "project",
  "id": "0001",
  "fiscal_year": 2025,
  "title": "マイナポータル整備・運用事業 (デジタル庁)",
  "subtitle": "FY2025 予算 125.0億円 / 執行率 86.4%",
  "snippet": "..."
}
```
`kind` is one of `"project" | "speech" | "recipient" | "question" | "budget" | "diagnostic"`.

### `POST /api/ai/check-draft`
答弁書・政策ドラフト整合性チェッカー。

Request body:
```json
{
  "draft_text": "デジタル庁のマイナポータル整備・運用事業は予算100億円であり、すべての契約が一般競争入札で適切に執行されています。",
  "title": "予算委員会 答弁ドラフト案",
  "fiscal_year": 2025
}
```

Response `200 OK`:
```json
{
  "summary": "入力ドラフトに関連する行政事業 2 件、国会発言 3 件、健全性警告 2 件を検出しました。",
  "risk_level": "medium",
  "extracted_amounts": [
    { "text": "100億円", "yen": 10000000000 }
  ],
  "extracted_laws": [],
  "findings": [
    {
      "severity": "warning",
      "category": "budget_mismatch",
      "title": "記載金額と RS 登録予算に乖離があります",
      "detail": "ドラフト記載: 100.0億円 / FY2025 RS 計(歳出予算現額): 125.0億円（当初100.0億円＋補正25.0億円）",
      "citation": {
        "kind": "project",
        "id": "0001",
        "fiscal_year": 2025,
        "title": "マイナポータル整備・運用事業",
        "subtitle": "デジタル庁",
        "snippet": "当初 100.0億円 / 計 125.0億円"
      }
    }
  ],
  "related_projects": [],
  "related_speeches": [],
  "related_diagnostics": [],
  "latency_ms": 38
}
```
