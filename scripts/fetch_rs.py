#!/usr/bin/env python3
"""
Polite, resumable fetcher for 行政事業レビュー見える化サイト (RSシステム: https://rssystem.go.jp)
Downloads official open-data CSV ZIP archives (PDL 1.0 / 政府標準利用規約 第2.0版)
for specified fiscal years (default: 2024, 2025, 2026) and extracts them into:
  data/rs/<year>/zips/*.zip
  data/rs/<year>/csv/*.csv
"""

import argparse
import os
import sys
import time
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

BASE_URL = "https://rssystem.go.jp/files/{year}/rs/"
USER_AGENT = "KokkaiIDE-OpenDataFetcher/1.0 (+https://rssystem.go.jp; PDL 1.0 open data research)"

FILE_TEMPLATES = [
    "1-1_RS_{year}_基本情報_組織情報",
    "1-2_RS_{year}_基本情報_事業概要等",
    "1-3_RS_{year}_基本情報_政策・施策、法令等",
    "1-4_RS_{year}_基本情報_補助率等",
    "1-5_RS_{year}_基本情報_関連事業",
    "2-1_RS_{year}_予算・執行_サマリ",
    "2-2_RS_{year}_予算・執行_予算種別・歳出予算項目",
    "3-1_RS_{year}_効果発現経路_目標・実績",
    "3-2_RS_{year}_効果発現経路_目標のつながり",
    "4-1_RS_{year}_点検・評価",
    "5-1_RS_{year}_支出先_支出情報",
    "5-2_RS_{year}_支出先_支出ブロックのつながり",
    "5-3_RS_{year}_支出先_費目・使途",
    "5-4_RS_{year}_支出先_国庫債務負担行為等による契約",
    "6-1_RS_{year}_その他備考",
]


def download_file(url: str, dest: Path, timeout: int = 60) -> int:
    tmp = dest.with_suffix(dest.suffix + ".part")
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        if resp.status != 200:
            raise RuntimeError(f"HTTP {resp.status} for {url}")
        with open(tmp, "wb") as f:
            total = 0
            while True:
                chunk = resp.read(65536)
                if not chunk:
                    break
                f.write(chunk)
                total += len(chunk)
    tmp.replace(dest)
    return total


def extract_zip(zip_path: Path, out_dir: Path) -> list[str]:
    extracted = []
    with zipfile.ZipFile(zip_path, "r") as zf:
        for info in zf.infolist():
            if info.is_dir():
                continue
            # Decode Japanese filenames properly (RS ZIPs use UTF-8 or CP932)
            raw_name = info.filename
            if not (info.flag_bits & 0x800):
                try:
                    raw_name = raw_name.encode("cp437").decode("cp932")
                except Exception:
                    try:
                        raw_name = raw_name.encode("cp437").decode("utf-8")
                    except Exception:
                        pass
            name = Path(raw_name).name
            target = out_dir / name
            with zf.open(info) as src, open(target, "wb") as dst:
                dst.write(src.read())
            extracted.append(name)
    return extracted


def fetch_year(year: int, data_root: Path, delay: float, force: bool) -> None:
    year_dir = data_root / str(year)
    zip_dir = year_dir / "zips"
    csv_dir = year_dir / "csv"
    zip_dir.mkdir(parents=True, exist_ok=True)
    csv_dir.mkdir(parents=True, exist_ok=True)

    print(f"=== Fetching RS System FY {year} ===")
    for idx, tmpl in enumerate(FILE_TEMPLATES, 1):
        stem = tmpl.format(year=year)
        zip_name = f"{stem}.zip"
        zip_path = zip_dir / zip_name
        url = BASE_URL.format(year=year) + urllib.parse.quote(zip_name)

        need_download = force or not zip_path.exists() or zip_path.stat().st_size == 0
        if not need_download:
            try:
                with zipfile.ZipFile(zip_path, "r") as zf:
                    if zf.testzip() is not None:
                        need_download = True
            except zipfile.BadZipFile:
                need_download = True

        if need_download:
            print(f"[{year} {idx:02d}/{len(FILE_TEMPLATES)}] Downloading {zip_name} ...", flush=True)
            size = download_file(url, zip_path)
            print(f"    -> {size:,} bytes", flush=True)
            time.sleep(delay)
        else:
            print(f"[{year} {idx:02d}/{len(FILE_TEMPLATES)}] Cached {zip_name} ({zip_path.stat().st_size:,} bytes)", flush=True)

        extracted = extract_zip(zip_path, csv_dir)
        for name in extracted:
            print(f"    extracted: {name}", flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description="Fetch real RS System CSV ZIP datasets.")
    parser.add_argument(
        "--years",
        nargs="+",
        type=int,
        default=[2024, 2025, 2026],
        help="Fiscal years to fetch (default: 2024 2025 2026)",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "data" / "rs",
        help="Output root directory (default: data/rs)",
    )
    parser.add_argument("--delay", type=float, default=0.5, help="Polite delay between requests in seconds")
    parser.add_argument("--force", action="store_true", help="Re-download existing files")
    args = parser.parse_args()

    for year in args.years:
        fetch_year(year, args.out, args.delay, args.force)

    print("Done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
