#!/usr/bin/env python3
"""
Polite, resumable fetcher for 財務省 予算書・決算書データベース (https://www.bb.mof.go.jp)
Downloads official open-data CSV ZIP archives for FY 2024, FY 2025, FY 2026
(一般会計・特別会計・政府関係機関 当初予算および補正予算) into:
  data/mof/<year>/zips/*.zip
  data/mof/<year>/csv/*.csv
"""

import argparse
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

BASE_URL = "https://www.bb.mof.go.jp"
USER_AGENT = "KokkaiIDE-OpenDataFetcher/1.0 (+https://www.bb.mof.go.jp; MOF open budget data)"

# Official CSV ZIP paths verified on https://www.bb.mof.go.jp/archive/reiwa{6,7,8}.html
MOF_DATASETS = {
    2024: [
        ("DL202411001", "initial", "general", "/server/2024/csv/DL202411001.zip"),
        ("DL202412001", "initial", "special", "/server/2024/csv/DL202412001.zip"),
        ("DL202413001", "initial", "agency", "/server/2024/csv/DL202413001.zip"),
        ("DL202421001", "supplementary", "general", "/server/2024/csv/DL202421001.zip"),
        ("DL202422001", "supplementary", "special", "/server/2024/csv/DL202422001.zip"),
    ],
    2025: [
        ("DL202511001", "initial", "general", "/server/2025/csv/DL202511001.zip"),
        ("DL202512001", "initial", "special", "/server/2025/csv/DL202512001.zip"),
        ("DL202513001", "initial", "agency", "/server/2025/csv/DL202513001.zip"),
        ("DL202521001", "supplementary", "general", "/server/2025/csv/DL202521001.zip"),
        ("DL202522001", "supplementary", "special", "/server/2025/csv/DL202522001.zip"),
    ],
    2026: [
        ("DL202611001", "initial", "general", "/server/2026/csv/DL202611001.zip"),
        ("DL202612001", "initial", "special", "/server/2026/csv/DL202612001.zip"),
        ("DL202613001", "initial", "agency", "/server/2026/csv/DL202613001.zip"),
        ("DL202621001", "supplementary", "general", "/server/2026/csv/DL202621001.zip"),
    ],
}


def download_file(url: str, dest: Path, timeout: int = 30) -> int:
    tmp = dest.with_suffix(dest.suffix + ".part")
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        if resp.status != 200:
            raise RuntimeError(f"HTTP {resp.status} for {url}")
        data = resp.read()
    tmp.write_bytes(data)
    tmp.replace(dest)
    return len(data)


def extract_zip(zip_path: Path, out_dir: Path, prefix: str) -> list[str]:
    extracted = []
    with zipfile.ZipFile(zip_path, "r") as zf:
        for info in zf.infolist():
            if info.is_dir():
                continue
            raw_name = info.filename
            if not (info.flag_bits & 0x800):
                try:
                    raw_name = raw_name.encode("cp437").decode("cp932")
                except Exception:
                    pass
            base = Path(raw_name).name
            out_name = f"{prefix}_{base}"
            target = out_dir / out_name
            with zf.open(info) as src, open(target, "wb") as dst:
                dst.write(src.read())
            extracted.append(out_name)
    return extracted


def main() -> int:
    parser = argparse.ArgumentParser(description="Fetch real MOF budget CSV ZIPs.")
    parser.add_argument("--years", nargs="+", type=int, default=[2024, 2025, 2026])
    parser.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "data" / "mof",
    )
    parser.add_argument("--delay", type=float, default=1.0)
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()

    for year in args.years:
        items = MOF_DATASETS.get(year, [])
        if not items:
            print(f"No configured datasets for FY {year}", file=sys.stderr)
            continue
        zip_dir = args.out / str(year) / "zips"
        csv_dir = args.out / str(year) / "csv"
        zip_dir.mkdir(parents=True, exist_ok=True)
        csv_dir.mkdir(parents=True, exist_ok=True)
        print(f"=== Fetching MOF Budget CSVs FY {year} ===")
        for code, btype, atype, path in items:
            url = BASE_URL + path
            zip_path = zip_dir / f"{code}_{btype}_{atype}.zip"
            if args.force or not zip_path.exists() or zip_path.stat().st_size == 0:
                print(f"  Downloading {url} ...", flush=True)
                n = download_file(url, zip_path)
                print(f"    -> {n:,} bytes", flush=True)
                time.sleep(args.delay)
            else:
                print(f"  Cached {zip_path.name}", flush=True)
            names = extract_zip(zip_path, csv_dir, f"{btype}_{atype}")
            for name in names:
                print(f"    extracted: {name}", flush=True)
    print("Done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
