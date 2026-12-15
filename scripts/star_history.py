#!/usr/bin/env python3
"""从 GitHub API 拉取 star 时间线并生成增长曲线 SVG。

用法:
    python3 scripts/star_history.py zeno-ling/sherlock-rs assets/star-history.svg

需要 gh CLI 已登录（用 token 走 API）。
"""
import json
import subprocess
import sys
from datetime import datetime
from pathlib import Path


def fetch_star_times(repo: str) -> list[datetime]:
    """拉取所有 star 的 starred_at 时间戳（分页）。"""
    proc = subprocess.run(
        ["gh", "api", "--paginate", f"repos/{repo}/stargazers",
         "-H", "Accept: application/vnd.github.star+json"],
        capture_output=True, text=True, check=True,
    )
    # --paginate 输出是多个 JSON 数组拼接，逐块解析
    times = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line or line == "[":
            continue
        if line.startswith("[") or line.startswith("]"):
            continue
        line = line.rstrip(",")
        try:
            item = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(item, dict) and item.get("starred_at"):
            times.append(datetime.fromisoformat(item["starred_at"].replace("Z", "+00:00")))
    return sorted(times)


def build_svg(times: list[datetime], out: Path) -> None:
    """生成 800x300 的累计 star 曲线 SVG。"""
    w, h, pad = 800, 300, 50
    n = len(times)
    if n == 0:
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
        svg += '<rect width="100%" height="100%" fill="#0d1117"/>'
        svg += f'<text x="{w//2}" y="{h//2}" fill="#8b949e" font-size="16" text-anchor="middle" font-family="sans-serif">暂无 star 数据</text>'
        svg += "</svg>"
        out.write_text(svg, encoding="utf-8")
        return

    # 累计值序列
    xs = [pad + (w - 2 * pad) * i / max(n - 1, 1) for i in range(n)]
    ys = [h - pad - (h - 2 * pad) * (i + 1) / n for i in range(n)]

    pts = " ".join(f"{x:.1f},{y:.1f}" for x, y in zip(xs, ys))
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
    svg += '<rect width="100%" height="100%" fill="#0d1117"/>'
    # 网格
    for i in range(5):
        gy = pad + (h - 2 * pad) * i / 4
        svg += f'<line x1="{pad}" y1="{gy:.1f}" x2="{w-pad}" y2="{gy:.1f}" stroke="#30363d" stroke-width="0.5"/>'
        svg += f'<text x="{pad-8}" y="{gy+4:.1f}" fill="#8b949e" font-size="10" text-anchor="end">{n - n*i//4}</text>'
    # 曲线
    svg += f'<polyline points="{pts}" fill="none" stroke="#58a6ff" stroke-width="2"/>'
    # 面积
    area = f"{xs[0]:.1f},{h-pad} " + pts + f" {xs[-1]:.1f},{h-pad}"
    svg += f'<polygon points="{area}" fill="#58a6ff" opacity="0.15"/>'
    # 起止时间
    svg += f'<text x="{pad}" y="{h-15}" fill="#8b949e" font-size="10">{times[0].strftime("%Y-%m-%d")}</text>'
    svg += f'<text x="{w-pad}" y="{h-15}" fill="#8b949e" font-size="10" text-anchor="end">{times[-1].strftime("%Y-%m-%d")}</text>'
    svg += "</svg>"
    out.write_text(svg, encoding="utf-8")
    print(f"写入 {out}（{n} stars）")


def main() -> None:
    repo = sys.argv[1] if len(sys.argv) > 1 else "zeno-ling/sherlock-rs"
    out = Path(sys.argv[2] if len(sys.argv) > 2 else "assets/star-history.svg")
    out.parent.mkdir(parents=True, exist_ok=True)
    times = fetch_star_times(repo)
    build_svg(times, out)


if __name__ == "__main__":
    main()
