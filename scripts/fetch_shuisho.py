#!/usr/bin/env python3
"""
Polite, single-threaded, resumable fetcher for 衆議院 質問主意書・答弁書
(https://www.shugiin.go.jp/internet/itdb_shitsumon.nsf/html/shitsumon/).

Design principles:
- Strictly single-threaded with polite sleep >= 1.5s between HTTP requests.
- Parses official Shift_JIS (CP932) HTML pages cleanly into UTF-8 JSONL.
- Resumable: skips question_ids already written to data/shuisho/questions.jsonl.

Output JSONL schema (1 record per line, aligned 1:1 with `diet_questions` table):
  {
    "question_id": "shugiin-222-1",
    "session_number": 222,
    "house": "衆議院",
    "question_number": 1,
    "title": "データセンターに関する質問主意書",
    "submitter": "緒方林太郎",
    "submitter_group": "志士の会",
    "submitted_date": "2026-10-05",
    "answered_date": "2026-10-16",
    "question_text": "...",
    "answer_text": "...",
    "source_url": "https://www.shugiin.go.jp/internet/itdb_shitsumon.nsf/html/shitsumon/a222001.htm",
    "answer_url": "https://www.shugiin.go.jp/internet/itdb_shitsumon.nsf/html/shitsumon/b222001.htm"
  }
"""

import argparse
import html as html_lib
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Optional

BASE_URL = "https://www.shugiin.go.jp/internet/itdb_shitsumon.nsf/html/shitsumon/"
USER_AGENT = "KokkaiIDE-OpenDataFetcher/1.0 (+https://www.shugiin.go.jp; polite research crawler)"

ERA_OFFSETS = {
    "令和": 2018,
    "平成": 1988,
    "昭和": 1925,
}


def fetch_html(url: str, timeout: int = 25, retries: int = 3) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    backoff = 3.0
    for attempt in range(1, retries + 1):
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                raw = resp.read()
                return raw.decode("cp932", errors="replace")
        except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError) as e:
            if attempt == retries:
                raise
            print(f"    [retry {attempt}/{retries}] {url}: {e}", file=sys.stderr, flush=True)
            time.sleep(backoff)
            backoff *= 2.0
    raise RuntimeError("unreachable")


def parse_wareki_date(s: str) -> str:
    """Convert '令和 8年10月 5日' or '令和元年5月1日' -> '2026-10-05'."""
    s = re.sub(r"\s+", "", s)
    m = re.search(r"(令和|平成|昭和)(元|\d+)年(\d+)月(\d+)日", s)
    if not m:
        return ""
    era, y_str, mo, day = m.groups()
    y = 1 if y_str == "元" else int(y_str)
    ad = ERA_OFFSETS[era] + y
    return f"{ad:04d}-{int(mo):02d}-{int(day):02d}"


def extract_body_text(page_html: str) -> str:
    """Extract clean Japanese text from a Shugiin question (a*.htm) or answer (b*.htm) page."""
    # Prefer the <DIV id="mainlayout"> section
    m = re.search(r'<DIV[^>]*id=["\']?mainlayout["\']?[^>]*>(.*)</BODY>', page_html, re.S | re.I)
    body = m.group(1) if m else page_html

    # Drop scripts/styles/breadcrumb/footer
    body = re.sub(r"<script.*?</script>", "", body, flags=re.S | re.I)
    body = re.sub(r"<style.*?</style>", "", body, flags=re.S | re.I)
    body = re.sub(r'<div[^>]*id=["\']?breadcrumb["\']?[^>]*>.*?</div>', "", body, flags=re.S | re.I)
    body = re.sub(r'<div[^>]*id=["\']?footer["\']?[^>]*>.*$', "", body, flags=re.S | re.I)

    # Convert line breaks & block closings
    body = re.sub(r"<br\s*/?>", "\n", body, flags=re.I)
    body = re.sub(r"</(p|div|tr|h[1-6]|li|pre)>", "\n", body, flags=re.I)
    text = re.sub(r"<[^>]+>", "", body)
    text = html_lib.unescape(text)

    lines = []
    for raw_line in text.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        # Strip navigation boilerplate lines
        if line in {
            "質問本文情報",
            "答弁本文情報",
            "経過へ",
            "ホームページについて",
            "Webアクセシビリティ",
            "リンク・著作権等について",
            "お問い合わせ",
            "衆議院",
            "案内図",
        }:
            continue
        if line.startswith("| 質問本文") or line.startswith("| 答弁本文"):
            continue
        if "Copyright" in line and "Shugiin" in line:
            break
        if "東京都千代田区永田町" in line:
            break
        lines.append(line)

    return "\n".join(lines).strip()


def parse_keika(page_html: str) -> dict:
    """Parse progress metadata table from <session><num>.htm."""
    info = {}
    for m in re.finditer(r"<TR[^>]*>(.*?)</TR>", page_html, re.S | re.I):
        cells = re.findall(r"<TD[^>]*>(.*?)</TD>", m.group(1), re.S | re.I)
        if len(cells) >= 2:
            k = html_lib.unescape(re.sub(r"<[^>]+>", "", cells[0])).strip()
            v = html_lib.unescape(re.sub(r"<[^>]+>", "", cells[1])).strip()
            v = re.sub(r"\s+", " ", v)
            info[k] = v
    return {
        "submitter": re.sub(r"[\s　]+", "", info.get("提出者名", "")).removesuffix("君"),
        "submitter_group": info.get("会派名", ""),
        "submitted_date": parse_wareki_date(info.get("質問主意書提出年月日", "")),
        "answered_date": parse_wareki_date(info.get("答弁書受領年月日", "")),
        "title": info.get("質問件名", ""),
    }


def parse_session_index(index_html: str) -> list[dict]:
    items = []
    for m in re.finditer(r"<TR[^>]*>(.*?)</TR>", index_html, re.S | re.I):
        row = m.group(1)
        tds = re.findall(r"<TD[^>]*>(.*?)</TD>", row, re.S | re.I)
        if len(tds) < 6:
            continue
        num_s = re.sub(r"<[^>]+>", "", tds[0]).strip()
        if not num_s.isdigit():
            continue
        title = html_lib.unescape(re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", tds[1]))).strip()
        submitter = html_lib.unescape(re.sub(r"[\s　]+", "", re.sub(r"<[^>]+>", "", tds[2]))).strip().removesuffix("君")
        status = html_lib.unescape(re.sub(r"<[^>]+>", "", tds[3])).strip()
        hrefs = re.findall(r'HREF="([^"]+)"', row, re.I)
        keika_href = next((h for h in hrefs if re.match(r"^\d+\.htm$", h, re.I)), None)
        q_href = next((h for h in hrefs if re.match(r"^a\d+\.htm$", h, re.I)), None)
        a_href = next((h for h in hrefs if re.match(r"^b\d+\.htm$", h, re.I)), None)
        items.append(
            {
                "question_number": int(num_s),
                "title": title,
                "submitter": submitter,
                "status": status,
                "keika_href": keika_href,
                "q_href": q_href,
                "a_href": a_href,
            }
        )
    return items


def load_seen_ids(jsonl_path: Path) -> set[str]:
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
                if obj.get("question_id"):
                    seen.add(obj["question_id"])
            except json.JSONDecodeError:
                continue
    return seen


def main() -> int:
    parser = argparse.ArgumentParser(description="Politely fetch real Shugiin 質問主意書・答弁書 JSONL.")
    parser.add_argument("--sessions", nargs="+", type=int, default=[222], help="Diet session numbers (default: 222)")
    parser.add_argument("--limit", type=int, default=45, help="Max questions to fetch per session (default: 45)")
    parser.add_argument("--delay", type=float, default=1.5, help="Polite sleep seconds between requests (>= 1.5)")
    parser.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "data" / "shuisho",
        help="Output directory (default: data/shuisho)",
    )
    args = parser.parse_args()

    if args.delay < 1.5:
        args.delay = 1.5

    args.out.mkdir(parents=True, exist_ok=True)
    jsonl_path = args.out / "questions.jsonl"
    seen = load_seen_ids(jsonl_path)
    print(f"Existing cached questions in {jsonl_path}: {len(seen)}", flush=True)

    written = 0
    for session in args.sessions:
        idx_url = f"{BASE_URL}kaiji{session}_l.htm"
        print(f"=== Fetching Shugiin session {session} index: {idx_url} ===", flush=True)
        index_html = fetch_html(idx_url)
        time.sleep(args.delay)
        items = parse_session_index(index_html)
        print(f"  Found {len(items)} questions in session {session}", flush=True)

        for item in items[: args.limit]:
            qnum = item["question_number"]
            qid = f"shugiin-{session}-{qnum}"
            if qid in seen:
                print(f"  [skip] {qid} already cached", flush=True)
                continue

            keika_meta = {}
            if item["keika_href"]:
                keika_html = fetch_html(BASE_URL + item["keika_href"])
                keika_meta = parse_keika(keika_html)
                time.sleep(args.delay)

            source_url = (BASE_URL + item["q_href"]) if item["q_href"] else ""
            question_text = ""
            if source_url:
                q_html = fetch_html(source_url)
                question_text = extract_body_text(q_html)
                time.sleep(args.delay)

            answer_url = (BASE_URL + item["a_href"]) if item["a_href"] else ""
            answer_text = ""
            if answer_url:
                a_html = fetch_html(answer_url)
                answer_text = extract_body_text(a_html)
                time.sleep(args.delay)

            rec = {
                "question_id": qid,
                "session_number": session,
                "house": "衆議院",
                "question_number": qnum,
                "title": keika_meta.get("title") or item["title"],
                "submitter": keika_meta.get("submitter") or item["submitter"],
                "submitter_group": keika_meta.get("submitter_group", ""),
                "submitted_date": keika_meta.get("submitted_date", ""),
                "answered_date": keika_meta.get("answered_date", ""),
                "question_text": question_text,
                "answer_text": answer_text,
                "source_url": source_url,
                "answer_url": answer_url,
            }
            with open(jsonl_path, "a", encoding="utf-8") as out:
                out.write(json.dumps(rec, ensure_ascii=False) + "\n")
            seen.add(qid)
            written += 1
            print(
                f"  [{written}] {qid} | {rec['submitted_date']} -> {rec['answered_date']} | {rec['title'][:36]} (q={len(question_text)}c, a={len(answer_text)}c)",
                flush=True,
            )

    print(f"Done. Total questions on disk: {len(seen)} (+{written} new).", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
