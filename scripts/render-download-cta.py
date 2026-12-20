#!/usr/bin/env python3
"""Regenerate docs/screenshots/download-cta.png and download-cta-fa.png for README banners.

The banner shows the macOS window (docs/screenshots/home.png), the Windows / Linux window
(docs/screenshots/desktop-configs.png) and the Android phone (docs/screenshots/android-home.png),
with one download button per platform.
"""
from __future__ import annotations

from pathlib import Path

try:
    from PIL import Image, ImageDraw, ImageFont
except ImportError as exc:
    raise SystemExit(
        "Install Pillow first: python3 -m venv .venv-cta && .venv-cta/bin/pip install Pillow"
    ) from exc

ROOT = Path(__file__).resolve().parents[1]
SHOT_MAC = ROOT / "docs/screenshots/home.png"
SHOT_ANDROID = ROOT / "docs/screenshots/android-home.png"
SHOT_DESKTOP = ROOT / "docs/screenshots/desktop-configs.png"
OUT_EN = ROOT / "docs/screenshots/download-cta.png"
OUT_FA = ROOT / "docs/screenshots/download-cta-fa.png"
FONT = Path("/System/Library/Fonts/Supplemental/Arial Unicode.ttf")
W, H = 1000, 340


def _framed(path: Path, size: tuple[int, int], radius: int, pad: int) -> Image.Image:
    shot = Image.open(path).convert("RGB").resize(size, Image.Resampling.LANCZOS)
    pw, ph = size
    frame = Image.new("RGBA", (pw + 2 * pad, ph + 2 * pad), (0, 0, 0, 0))
    fd = ImageDraw.Draw(frame)
    fd.rounded_rectangle(
        (0, 0, pw + 2 * pad - 1, ph + 2 * pad - 1), radius=radius, fill="#1e293b", outline="#334155", width=3
    )
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, pw - 1, ph - 1), radius=max(radius - pad, 4), fill=255)
    frame.paste(shot, (pad, pad), mask)
    return frame


def _button(draw: ImageDraw.ImageDraw, x: int, y: int, label: str, font, fill: str, rtl: bool) -> int:
    bbox = draw.textbbox((0, 0), label, font=font)
    bw, bh = bbox[2] - bbox[0] + 56, 52
    bx = x - bw if rtl else x
    draw.rounded_rectangle((bx, y, bx + bw, y + bh), radius=26, fill=fill)
    draw.text((bx + bw // 2, y + bh // 2), label, font=font, fill="#ffffff", anchor="mm")
    return bw


def _make_banner(
    out_path: Path,
    *,
    subtitle: str,
    buttons: list[tuple[str, str]],
    footer: str,
    rtl: bool,
) -> None:
    img = Image.new("RGB", (W, H), "#0a1628")
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(layer).ellipse((800, -30, 1000, 170), fill="#06b6d4")
    layer.putalpha(22)
    img = Image.alpha_composite(img.convert("RGBA"), layer).convert("RGB")
    draw = ImageDraw.Draw(img)

    mac = _framed(SHOT_MAC, (170, 280), 24, 7)
    desktop = _framed(SHOT_DESKTOP, (160, 262), 22, 7)
    phone = _framed(SHOT_ANDROID, (112, 238), 20, 6)
    img.paste(mac, (28, 18), mac)
    img.paste(desktop, (150, H - desktop.height - 14), desktop)
    img.paste(phone, (292, H - phone.height - 26), phone)

    f_title = ImageFont.truetype(str(FONT), 42)
    f_sub = ImageFont.truetype(str(FONT), 18)
    f_btn = ImageFont.truetype(str(FONT), 18)
    f_foot = ImageFont.truetype(str(FONT), 14)

    tx = W - 48 if rtl else 440
    anchor = "ra" if rtl else "la"
    draw.text((tx, 52), "V2OPEN", font=f_title, fill="#f1f5f9", anchor=anchor)
    draw.text((tx, 108), subtitle, font=f_sub, fill="#94a3b8", anchor=anchor)

    # Two rows of two buttons: macOS, Android / Windows, Linux.
    for row in range(2):
        by = 148 + row * 64
        (l1, c1), (l2, c2) = buttons[row * 2], buttons[row * 2 + 1]
        first = _button(draw, tx, by, l1, f_btn, c1, rtl)
        second_x = tx - first - 14 if rtl else tx + first + 14
        _button(draw, second_x, by, l2, f_btn, c2, rtl)

    draw.text((tx, H - 44), footer, font=f_foot, fill="#94a3b8", anchor=anchor)
    img.save(out_path, "PNG", optimize=True)
    print(f"wrote {out_path.relative_to(ROOT)} ({W}x{H})")


def main() -> None:
    for shot in (SHOT_MAC, SHOT_ANDROID, SHOT_DESKTOP):
        if not shot.is_file():
            raise SystemExit(f"missing screenshot: {shot}")
    if not FONT.is_file():
        raise SystemExit(f"missing font: {FONT}")

    _make_banner(
        OUT_EN,
        subtitle="Local VPN / proxy client for macOS, Android, Windows and Linux",
        buttons=[("Download for macOS", "#0891b2"), ("Download for Android", "#16a34a"),
                 ("Download for Windows", "#2563eb"), ("Download for Linux", "#d97706")],
        footer="macOS 13+ · Android 8+ · Windows 10/11 · Linux · x64 & ARM64 · Free & open source",
        rtl=False,
    )
    _make_banner(
        OUT_FA,
        subtitle="کلاینت VPN / پروکسی برای macOS، اندروید، ویندوز و لینوکس",
        buttons=[("دانلود برای macOS", "#0891b2"), ("دانلود برای اندروید", "#16a34a"),
                 ("دانلود برای ویندوز", "#2563eb"), ("دانلود برای لینوکس", "#d97706")],
        footer="رایگان و متن‌باز · دانلود از گیت‌هاب",
        rtl=True,
    )


if __name__ == "__main__":
    main()
