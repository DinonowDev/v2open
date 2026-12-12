#!/usr/bin/env python3
"""Render README stats charts (downloads per release, total downloads over time).

Stdlib only. Run by .github/workflows/stats.yml, which keeps the output on the
orphan `stats` branch so the README can embed it without commits to production.

    GITHUB_TOKEN=... python3 scripts/stats_chart.py --repo owner/name --out DIR

Writes into DIR:
  history.csv                         date,total_downloads,stars (one row per day)
  downloads-{light,dark}.svg          downloads per release (latest N releases)
  downloads-history-{light,dark}.svg  total downloads over time (from history.csv)

Offline: --releases-json FILE (a /releases API response) and --stars N.
"""
import argparse
import csv
import datetime as dt
import json
import os
import urllib.request
from xml.sax.saxutils import escape

THEMES = {
    "light": {"surface": "#ffffff", "text": "#191919", "muted": "#666666",
              "grid": "#e7e7e7", "series": "#257de0"},
    "dark": {"surface": "#0d1117", "text": "#efefef", "muted": "#9c9c9c",
             "grid": "#30363d", "series": "#338ced"},
}
W, H = 760, 300
PAD_L, PAD_R, PAD_T, PAD_B = 56, 20, 52, 44
FONT = "-apple-system,BlinkMacSystemFont,'Segoe UI',Helvetica,Arial,sans-serif"


def api(url, token):
    req = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json"})
    if token:
        req.add_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def fetch_releases(repo, token):
    out, page = [], 1
    while True:
        batch = api(f"https://api.github.com/repos/{repo}/releases?per_page=100&page={page}", token)
        out += batch
        if len(batch) < 100:
            return out
        page += 1


def nice_max(v):
    if v <= 0:
        return 10
    mag = 10 ** (len(str(int(v))) - 1)
    for m in (1, 2, 2.5, 5, 10):
        if v <= m * mag:
            return int(m * mag)
    return int(10 * mag)


def fmt(n):
    return f"{n / 1000:.1f}k".replace(".0k", "k") if n >= 1000 else str(n)


def frame(t, title, subtitle, ymax, body):
    plot_h = H - PAD_T - PAD_B
    grid = []
    for i in range(5):
        v = ymax * i // 4
        y = PAD_T + plot_h - plot_h * i / 4
        grid.append(f'<line x1="{PAD_L}" x2="{W - PAD_R}" y1="{y:.1f}" y2="{y:.1f}" stroke="{t["grid"]}" stroke-width="1"/>'
                    f'<text x="{PAD_L - 8}" y="{y + 4:.1f}" text-anchor="end" fill="{t["muted"]}" font-size="11">{fmt(v)}</text>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" '
            f'font-family="{FONT}" role="img" aria-label="{escape(title)}">'
            f'<rect width="{W}" height="{H}" rx="8" fill="{t["surface"]}"/>'
            f'<text x="{PAD_L - 40}" y="24" fill="{t["text"]}" font-size="15" font-weight="600">{escape(title)}</text>'
            f'<text x="{W - PAD_R}" y="24" text-anchor="end" fill="{t["muted"]}" font-size="12">{escape(subtitle)}</text>'
            + "".join(grid) + body + "</svg>\n")


def bars_svg(releases, t):
    """releases: [(tag, downloads)] oldest -> newest."""
    plot_w, plot_h = W - PAD_L - PAD_R, H - PAD_T - PAD_B
    ymax = nice_max(max((d for _, d in releases), default=0))
    n = max(len(releases), 1)
    slot = plot_w / n
    bw = min(44, slot * 0.6)
    peak = max(range(len(releases)), key=lambda i: releases[i][1], default=-1)
    body = []
    for i, (tag, d) in enumerate(releases):
        cx = PAD_L + slot * (i + 0.5)
        h = max(plot_h * d / ymax, 1 if d else 0)
        y = PAD_T + plot_h - h
        r = min(4, h / 2, bw / 2)
        # Rounded top, square base anchored to the baseline.
        x0, x1, yb = cx - bw / 2, cx + bw / 2, PAD_T + plot_h
        body.append(f'<path d="M{x0:.1f},{yb:.1f} V{y + r:.1f} Q{x0:.1f},{y:.1f} {x0 + r:.1f},{y:.1f} '
                    f'H{x1 - r:.1f} Q{x1:.1f},{y:.1f} {x1:.1f},{y + r:.1f} V{yb:.1f} Z" fill="{t["series"]}">'
                    f'<title>{escape(tag)}: {d} downloads</title></path>')
        if i in (peak, len(releases) - 1):
            body.append(f'<text x="{cx:.1f}" y="{y - 6:.1f}" text-anchor="middle" fill="{t["text"]}" '
                        f'font-size="12" font-weight="600">{fmt(d)}</text>')
        body.append(f'<text x="{cx:.1f}" y="{yb + 18:.1f}" text-anchor="middle" fill="{t["muted"]}" font-size="11">{escape(tag)}</text>')
    total = sum(d for _, d in releases)
    return frame(t, "Downloads per release", f"{fmt(total)} across the last {len(releases)} releases", ymax, "".join(body))


def line_svg(history, t):
    """history: [(date, total)] sorted by date."""
    plot_w, plot_h = W - PAD_L - PAD_R, H - PAD_T - PAD_B
    latest = history[-1][1] if history else 0
    subtitle = f"{fmt(latest)} total"
    if len(history) < 2:
        body = (f'<text x="{W / 2}" y="{PAD_T + plot_h / 2}" text-anchor="middle" fill="{t["muted"]}" font-size="13">'
                f'Collecting daily data: the line starts after the second snapshot</text>')
        return frame(t, "Total downloads over time", subtitle, nice_max(latest), body)
    ymax = nice_max(max(v for _, v in history))
    d0, d1 = history[0][0], history[-1][0]
    span = max((d1 - d0).days, 1)
    pts = [(PAD_L + plot_w * (d - d0).days / span, PAD_T + plot_h - plot_h * v / ymax) for d, v in history]
    path = " ".join(f"{'M' if i == 0 else 'L'}{x:.1f},{y:.1f}" for i, (x, y) in enumerate(pts))
    lx, ly = pts[-1]
    body = (f'<path d="{path}" fill="none" stroke="{t["series"]}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>'
            f'<circle cx="{lx:.1f}" cy="{ly:.1f}" r="4" fill="{t["series"]}" stroke="{t["surface"]}" stroke-width="2"/>'
            f'<text x="{lx - 8:.1f}" y="{ly - 10:.1f}" text-anchor="end" fill="{t["text"]}" font-size="12" font-weight="600">{fmt(latest)}</text>'
            f'<text x="{PAD_L}" y="{H - PAD_B + 18}" fill="{t["muted"]}" font-size="11">{d0.isoformat()}</text>'
            f'<text x="{W - PAD_R}" y="{H - PAD_B + 18}" text-anchor="end" fill="{t["muted"]}" font-size="11">{d1.isoformat()}</text>')
    return frame(t, "Total downloads over time", subtitle, ymax, body)


def update_history(path, today, total, stars):
    rows = {}
    if os.path.exists(path):
        with open(path, newline="") as f:
            for r in csv.DictReader(f):
                rows[r["date"]] = r
    rows[today.isoformat()] = {"date": today.isoformat(), "total_downloads": str(total), "stars": str(stars)}
    with open(path, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=["date", "total_downloads", "stars"])
        w.writeheader()
        for k in sorted(rows):
            w.writerow(rows[k])
    return [(dt.date.fromisoformat(k), int(rows[k]["total_downloads"])) for k in sorted(rows)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--last", type=int, default=12, help="releases shown in the bar chart")
    ap.add_argument("--releases-json")
    ap.add_argument("--stars", type=int)
    a = ap.parse_args()
    token = os.environ.get("GITHUB_TOKEN", "")

    if a.releases_json:
        with open(a.releases_json) as f:
            rels = json.load(f)
    else:
        rels = fetch_releases(a.repo, token)
    stars = a.stars if a.stars is not None else api(f"https://api.github.com/repos/{a.repo}", token)["stargazers_count"]

    rels = [r for r in rels if not r.get("draft")]
    counted = [(r["tag_name"], r.get("published_at") or "", sum(x["download_count"] for x in r.get("assets", []))) for r in rels]
    counted.sort(key=lambda r: r[1])
    total = sum(d for _, _, d in counted)
    shown = [(tag, d) for tag, _, d in counted[-a.last:]]

    os.makedirs(a.out, exist_ok=True)
    history = update_history(os.path.join(a.out, "history.csv"), dt.date.today(), total, stars)
    for name, t in THEMES.items():
        with open(os.path.join(a.out, f"downloads-{name}.svg"), "w") as f:
            f.write(bars_svg(shown, t))
        with open(os.path.join(a.out, f"downloads-history-{name}.svg"), "w") as f:
            f.write(line_svg(history, t))
    print(f"releases={len(counted)} total_downloads={total} stars={stars}")


if __name__ == "__main__":
    main()
