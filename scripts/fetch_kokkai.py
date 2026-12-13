#!/usr/bin/env python3
"""
Polite, single-threaded, resumable fetcher for 国立国会図書館 国会会議録検索システム API
(https://kokkai.ndl.go.jp/api/meeting).

Design principles:
- Strictly single-threaded (no concurrent requests).
- Polite sleep between every request (default 1.8s; configurable >= 1.5s).
- Automatically bisects date windows if a query exceeds MAX_WINDOW_RECORDS (900)
  so a single query never exceeds NDL's 1,000-record window safely.
- Resumable: tracks fetched issueIDs and completed query slices in
  data/kokkai/fetch_state.json and appends deduplicated JSONL records to
  data/kokkai/meetings.jsonl.

Output JSONL schema (exact NDL /api/meeting meetingRecord object per line):
  {
    "issueID": "...",
    "imageKind": "会議録",
    "searchObject": 0,
    "session": 222,
    "nameOfHouse": "参議院",
    "nameOfMeeting": "予算委員会",
    "issue": "第2号",
    "date": "2026-10-19",
    "closing": null,
    "meetingURL": "https://kokkai.ndl.go.jp/txt/...",
    "pdfURL": null,
    "speechRecord": [
      {
        "speechID": "...",
        "speechOrder": 0,
        "speaker": "...",
        "speakerYomi": "...",
        "speakerGroup": "...",
        "speakerPosition": "...",
        "speakerRole": "...",
        "speech": "...",
        "startPage": 0,
        "createTime": "...",
        "updateTime": "...",
        "speechURL": "..."
      }
    ]
  }
"""

import argparse
import datetime as dt
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Optional

API_MEETING_URL = "https://kokkai.ndl.go.jp/api/meeting"
USER_AGENT = "KokkaiIDE-OpenDataFetcher/1.0 (+https://kokkai.ndl.go.jp; polite research crawler)"
MAX_RECORDS_PER_REQ = 10  # NDL /api/meeting API hard maximum
MAX_WINDOW_RECORDS = 900  # Bisect date range if total exceeds this

# Curated high-signal default slices covering recent Diet sessions (FY 2025-2026):
# 本会議 + 予算/決算 + 主要政策委員会 (all well under 1,000 meetings per slice)
DEFAULT_SLICES = [
    {"name": "yosan_2025_2026", "nameOfMeeting": "予算委員会", "from": "2025-01-01", "until": "2026-12-31"},
    {"name": "honkaigi_2025_2026", "nameOfMeeting": "本会議", "from": "2025-01-01", "until": "2026-12-31"},
    {"name": "kessan_2025_2026", "nameOfMeeting": "決算", "from": "2025-01-01", "until": "2026-12-31"},
    {"name": "zaimu_2026", "nameOfMeeting": "財務金融委員会", "from": "2026-01-01", "until": "2026-12-31"},
    {"name": "zaisei_2026", "nameOfMeeting": "財政金融委員会", "from": "2026-01-01", "until": "2026-12-31"},
    {"name": "naikaku_2026", "nameOfMeeting": "内閣委員会", "from": "2026-01-01", "until": "2026-12-31"},
    {"name": "soumu_2026", "nameOfMeeting": "総務委員会", "from": "2026-01-01", "until": "2026-12-31"},
    {"name": "keisan_2026", "nameOfMeeting": "経済産業委員会", "from": "2026-01-01", "until": "2026-12-31"},
    {"name": "kourou_2026", "nameOfMeeting": "厚生労働委員会", "from": "2026-01-01", "until": "2026-12-31"},
]


def http_get_json(params: dict, retries: int = 4, timeout: int = 45) -> dict:
    query = urllib.parse.urlencode(params)
    url = f"{API_MEETING_URL}?{query}"
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "application/json"})
    backoff = 3.0
    for attempt in range(1, retries + 1):
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                raw = resp.read().decode("utf-8")
                return json.loads(raw)
        except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, json.JSONDecodeError) as e:
            if attempt == retries:
                raise
            print(f"    [retry {attempt}/{retries}] {e}; sleeping {backoff:.1f}s ...", file=sys.stderr, flush=True)
            time.sleep(backoff)
            backoff *= 2.0
    raise RuntimeError("unreachable")


def load_seen_issue_ids(jsonl_path: Path) -> set[str]:
    seen: set[str] = set()
    if not jsonl_path.exists():
        return seen
    with open(jsonl_path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                obj = json.loads(line)
                iid = obj.get("issueID")
                if iid:
                    seen.add(iid)
            except json.JSONDecodeError:
                continue
    return seen


def load_state(state_path: Path) -> dict:
    if state_path.exists():
        return json.loads(state_path.read_text(encoding="utf-8"))
    return {"completed_slices": []}


def save_state(state_path: Path, state: dict) -> None:
    tmp = state_path.with_suffix(".json.tmp")
    tmp.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")
    tmp.replace(state_path)


def split_date_range(start_s: str, end_s: str) -> Optional[tuple[tuple[str, str], tuple[str, str]]]:
    d1 = dt.date.fromisoformat(start_s)
    d2 = dt.date.fromisoformat(end_s)
    if (d2 - d1).days < 1:
        return None
    mid = d1 + dt.timedelta(days=(d2 - d1).days // 2)
    mid_next = mid + dt.timedelta(days=1)
    return (d1.isoformat(), mid.isoformat()), (mid_next.isoformat(), d2.isoformat())


def fetch_window(
    base_params: dict,
    start_s: str,
    end_s: str,
    jsonl_path: Path,
    seen: set[str],
    delay: float,
    max_meetings: Optional[int],
    counters: dict,
) -> None:
    if max_meetings is not None and counters["written"] >= max_meetings:
        return

    params = dict(base_params)
    params["from"] = start_s
    params["until"] = end_s
    params["maximumRecords"] = str(MAX_RECORDS_PER_REQ)
    params["startRecord"] = "1"
    params["recordPacking"] = "json"

    data = http_get_json(params)
    time.sleep(delay)

    if "message" in data and "meetingRecord" not in data:
        # NDL returns {"message": "検索条件に該当する結果がありません"} when 0 hits
        print(f"    window {start_s}..{end_s}: 0 records ({data.get('message')})", flush=True)
        return

    total = int(data.get("numberOfRecords", 0))
    print(f"    window {start_s}..{end_s}: {total} meetings", flush=True)
    if total == 0:
        return

    # Safety split if total exceeds MAX_WINDOW_RECORDS (900)
    if total > MAX_WINDOW_RECORDS:
        split = split_date_range(start_s, end_s)
        if split:
            (s1, e1), (s2, e2) = split
            print(f"    -> bisecting >{MAX_WINDOW_RECORDS} records into {s1}..{e1} and {s2}..{e2}", flush=True)
            fetch_window(base_params, s1, e1, jsonl_path, seen, delay, max_meetings, counters)
            fetch_window(base_params, s2, e2, jsonl_path, seen, delay, max_meetings, counters)
            return

    def save_records(records: list[dict]) -> int:
        added = 0
        with open(jsonl_path, "a", encoding="utf-8") as out:
            for rec in records:
                iid = rec.get("issueID")
                if not iid or iid in seen:
                    continue
                out.write(json.dumps(rec, ensure_ascii=False) + "\n")
                seen.add(iid)
                added += 1
                counters["written"] += 1
                counters["speeches"] += len(rec.get("speechRecord") or [])
                if max_meetings is not None and counters["written"] >= max_meetings:
                    break
        return added

    records = data.get("meetingRecord") or []
    save_records(records)
    next_pos = data.get("nextRecordPosition")

    while next_pos is not None:
        if max_meetings is not None and counters["written"] >= max_meetings:
            return
        params["startRecord"] = str(next_pos)
        data = http_get_json(params)
        time.sleep(delay)
        records = data.get("meetingRecord") or []
        if not records:
            break
        added = save_records(records)
        print(
            f"      page startRecord={next_pos}/{total}: +{added} new (total saved={len(seen)}, speeches+={counters['speeches']})",
            flush=True,
        )
        next_pos = data.get("nextRecordPosition")


def main() -> int:
    parser = argparse.ArgumentParser(description="Politely fetch real NDL Diet meetings JSONL.")
    parser.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "data" / "kokkai",
        help="Output directory (default: data/kokkai)",
    )
    parser.add_argument("--delay", type=float, default=1.8, help="Polite sleep seconds between requests (>= 1.5)")
    parser.add_argument("--from-date", dest="from_date", help="Optional single custom window start YYYY-MM-DD")
    parser.add_argument("--until-date", dest="until_date", help="Optional single custom window end YYYY-MM-DD")
    parser.add_argument("--meeting", dest="meeting", help="Optional custom nameOfMeeting filter")
    parser.add_argument("--house", dest="house", help="Optional custom nameOfHouse filter (衆議院/参議院)")
    parser.add_argument("--max-meetings", type=int, default=None, help="Optional cap on new meetings written in this run")
    parser.add_argument("--reset-state", action="store_true", help="Re-scan slices (still deduplicates by issueID)")
    args = parser.parse_args()

    if args.delay < 1.5:
        print("Enforcing minimum polite delay of 1.5 seconds for NDL API.", file=sys.stderr)
        args.delay = 1.5

    args.out.mkdir(parents=True, exist_ok=True)
    jsonl_path = args.out / "meetings.jsonl"
    state_path = args.out / "fetch_state.json"

    seen = load_seen_issue_ids(jsonl_path)
    state = {"completed_slices": []} if args.reset_state else load_state(state_path)
    counters = {"written": 0, "speeches": 0}

    print(f"Existing cached meetings in {jsonl_path}: {len(seen)}", flush=True)

    if args.from_date or args.until_date or args.meeting or args.house:
        slices = [
            {
                "name": f"custom_{args.house or 'all'}_{args.meeting or 'all'}_{args.from_date or ''}_{args.until_date or ''}",
                "nameOfMeeting": args.meeting,
                "nameOfHouse": args.house,
                "from": args.from_date or "2025-01-01",
                "until": args.until_date or dt.date.today().isoformat(),
            }
        ]
    else:
        slices = DEFAULT_SLICES

    for sl in slices:
        if args.max_meetings is not None and counters["written"] >= args.max_meetings:
            print(f"Reached --max-meetings={args.max_meetings}; stopping cleanly.", flush=True)
            break
        sname = sl["name"]
        if sname in state["completed_slices"]:
            print(f"[skip] Slice {sname} already completed.", flush=True)
            continue

        print(f"=== Fetching NDL slice: {sname} ({sl.get('nameOfMeeting') or sl.get('nameOfHouse')}) {sl['from']}..{sl['until']} ===", flush=True)
        base_params = {}
        if sl.get("nameOfMeeting"):
            base_params["nameOfMeeting"] = sl["nameOfMeeting"]
        if sl.get("nameOfHouse"):
            base_params["nameOfHouse"] = sl["nameOfHouse"]

        fetch_window(
            base_params=base_params,
            start_s=sl["from"],
            end_s=sl["until"],
            jsonl_path=jsonl_path,
            seen=seen,
            delay=args.delay,
            max_meetings=args.max_meetings,
            counters=counters,
        )
        if args.max_meetings is None or counters["written"] < args.max_meetings:
            state["completed_slices"].append(sname)
            save_state(state_path, state)

    print(
        f"Done. Total unique meetings on disk: {len(seen)} (+{counters['written']} new, +{counters['speeches']} speeches this run).",
        flush=True,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
