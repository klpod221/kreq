#!/usr/bin/env python3
"""Generate normalized app icon, embedded logo, and platform icons from kreq.png."""

from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "kreq.png"


def main() -> None:
    if not SRC.exists():
        raise FileNotFoundError(f"Source logo not found: {SRC}")

    img = Image.open(SRC).convert("RGBA")
    print(f"Loaded {SRC} ({img.size[0]}x{img.size[1]}, {img.mode})")

    # 1. Normalized 1024x1024 app-icon.png at workspace root
    app_icon = img.resize((1024, 1024), Image.Resampling.LANCZOS)
    app_icon.save(ROOT / "app-icon.png", format="PNG")

    # 2. Embedded 250x250 logo for GPUI TopBar / About
    logo_dir = ROOT / "crates" / "kreq-app" / "assets" / "images"
    logo_dir.mkdir(parents=True, exist_ok=True)
    img.resize((250, 250), Image.Resampling.LANCZOS).save(
        logo_dir / "logo_250.png", format="PNG"
    )

    # 3. Packaging icons
    pack_dir = ROOT / "packaging" / "icons"
    pack_dir.mkdir(parents=True, exist_ok=True)
    img.resize((256, 256), Image.Resampling.LANCZOS).save(
        pack_dir / "kreq-256.png", format="PNG"
    )
    img.resize((512, 512), Image.Resampling.LANCZOS).save(
        pack_dir / "kreq-512.png", format="PNG"
    )

    # 4. Windows multi-resolution ICO
    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    app_icon.save(pack_dir / "kreq.ico", format="ICO", sizes=ico_sizes)

    print("Generated:")
    for p in [
        ROOT / "app-icon.png",
        logo_dir / "logo_250.png",
        pack_dir / "kreq-256.png",
        pack_dir / "kreq-512.png",
        pack_dir / "kreq.ico",
    ]:
        print(f"  - {p.relative_to(ROOT)} ({p.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
