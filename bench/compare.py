#!/usr/bin/env python3
"""逐站点对比 Python sherlock 与 Rust sherlock-rs 的结果。"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

bench = Path(__file__).parent
rust_bin = bench.parent / "target" / "release" / "sherlock-rs"


def run_python(username: str) -> dict:
    """跑 Python sherlock，返回 {site: (found, url)} 映射。"""
    proc = subprocess.run(
        [str(bench / ".venv" / "bin" / "sherlock"), username, "--print-found", "--csv"],
        capture_output=True, text=True, timeout=600,
    )
    out = {}
    for line in proc.stdout.strip().splitlines()[1:]:
        parts = line.split(",")
        if len(parts) >= 3:
            site, url = parts[0].strip('"'), parts[1].strip('"')
            out[site] = (True, url)
    return out


def run_rust(username: str) -> dict:
    proc = subprocess.run(
        [str(rust_bin), username, "--json", "--found-only"],
        capture_output=True, text=True, timeout=600,
    )
    out = {}
    for line in proc.stdout.strip().splitlines():
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            continue
        if r.get("status") == "claimed":
            out[r["site"]] = (True, r["url"])
    return out


def main():
    username = sys.argv[1] if len(sys.argv) > 1 else "torvalds"
    print(f"对比用户名: {username}")
    py = run_python(username)
    rs = run_rust(username)
    print(f"Python 命中: {len(py)}  Rust 命中: {len(rs)}")
    only_py = sorted(set(py) - set(rs))
    only_rs = sorted(set(rs) - set(py))
    diff_url = []
    for s in sorted(set(py) & set(rs)):
        if py[s][1] != rs[s][1]:
            diff_url.append((s, py[s][1], rs[s][1]))
    if only_py:
        print(f"\n仅 Python 命中 ({len(only_py)}):")
        for s in only_py:
            print(f"  {s}  {py[s][1]}")
    if only_rs:
        print(f"\n仅 Rust 命中 ({len(only_rs)}):")
        for s in only_rs:
            print(f"  {s}  {rs[s][1]}")
    if diff_url:
        print(f"\nURL 不同 ({len(diff_url)}):")
        for s, u1, u2 in diff_url:
            print(f"  {s}\n    py: {u1}\n    rs: {u2}")
    if not (only_py or only_rs or diff_url):
        print("完全一致 ✔")


if __name__ == "__main__":
    main()
