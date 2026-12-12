#!/usr/bin/env python3
"""Regenerate docs/screenshots/download-cta.png and download-cta-fa.png for README banners.

The banner shows the macOS window (docs/screenshots/home.png) and the Android phone
(docs/screenshots/android-home.png) with one download button per platform.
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
OUT_EN = ROOT / "docs/screenshots/download-cta.png"
OUT_FA = ROOT / "docs/screenshots/download-cta-fa.png"
FONT = Path("/System/Library/Fonts/Supplemental/Arial Unicode.ttf")
W, H = 920, 340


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
    mac_button: str,
    android_button: str,
    footer: str,
    rtl: bool,
) -> None:
    img = Image.new("RGB", (W, H), "#0a1628")
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(layer).ellipse((720, -30, 920, 170), fill="#06b6d4")
    layer.putalpha(22)
    img = Image.alpha_composite(img.convert("RGBA"), layer).convert("RGB")
    draw = ImageDraw.Draw(img)

    mac = _framed(SHOT_MAC, (190, 300), 26, 8)
    phone = _framed(SHOT_ANDROID, (120, 254), 20, 6)
    img.paste(mac, (36, (H - mac.height) // 2), mac)
    img.paste(phone, (190, H - phone.height - 14), phone)

    f_title = ImageFont.truetype(str(FONT), 42)
    f_sub = ImageFont.truetype(str(FONT), 18)
    f_btn = ImageFont.truetype(str(FONT), 20)
    f_foot = ImageFont.truetype(str(FONT), 14)

    tx = W - 48 if rtl else 360
    anchor = "ra" if rtl else "la"
    draw.text((tx, 52), "V2OPEN", font=f_title, fill="#f1f5f9", anchor=anchor)
    draw.text((tx, 108), subtitle, font=f_sub, fill="#94a3b8", anchor=anchor)

    by = 156
    first = _button(draw, tx, by, mac_button, f_btn, "#0891b2", rtl)
    second_x = tx - first - 16 if rtl else tx + first + 16
    _button(draw, second_x, by, android_button, f_btn, "#16a34a", rtl)

    draw.text((tx, H - 44), footer, font=f_foot, fill="#94a3b8", anchor=anchor)
    img.save(out_path, "PNG", optimize=True)
    print(f"wrote {out_path.relative_to(ROOT)} ({W}x{H})")


def main() -> None:
    for shot in (SHOT_MAC, SHOT_ANDROID):
        if not shot.is_file():
            raise SystemExit(f"missing screenshot: {shot}")
    if not FONT.is_file():
        raise SystemExit(f"missing font: {FONT}")

    _make_banner(
        OUT_EN,
        subtitle="Local VPN / proxy client for macOS and Android",
        mac_button="Download for macOS",
        android_button="Download for Android",
        footer="Apple Silicon & Intel · Android 8+ (APK) · Free & open source · GitHub Releases",
        rtl=False,
    )
    _make_banner(
        OUT_FA,
        subtitle="کلاینت VPN / پروکسی برای macOS و اندروید",
        mac_button="دانلود برای macOS",
        android_button="دانلود برای اندروید",
        footer="Apple Silicon و Intel · اندروید ۸ به بالا (APK) · رایگان و متن‌باز · GitHub Releases",
        rtl=True,
    )


if __name__ == "__main__":
    main()
