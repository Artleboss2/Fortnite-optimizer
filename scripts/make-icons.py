#!/usr/bin/env python3
"""Génère le jeu d'icônes FORT_CORE depuis le logo source.

Source : assets/icons/_logo_source.jpg (marque blanche sur fond noir).
Sortie : carré arrondi corail (#FF7048 -> #DE4418) + marque blanche, décliné
en 16/32/48/64/128/256 px, app_icon.png/ico et logo d'en-tête transparent.

Usage : python3 scripts/make-icons.py   (nécessite Pillow)
"""

from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "assets/icons/_logo_source.jpg"
ICONS = ROOT / "assets/icons"
BRAND = ROOT / "assets/brand"

TOP = (255, 112, 72)
BOTTOM = (222, 68, 24)
BASE = 1024


def mark_mask() -> Image.Image:
    """Extrait la marque blanche du fond noir, recadrée et carrée."""
    raw = Image.open(SOURCE).convert("L")
    # Seuil franc : la source est un aplat blanc sur noir.
    alpha = raw.point(lambda value: 255 if value > 110 else 0)
    box = alpha.getbbox()
    if box:
        alpha = alpha.crop(box)
    # Recentrage sur un carré avec 4 % de marge.
    side = int(max(alpha.size) * 1.08)
    square = Image.new("L", (side, side), 0)
    square.paste(alpha, ((side - alpha.width) // 2, (side - alpha.height) // 2))
    return square


def rounded_mask(size: int, radius_ratio: float = 0.22) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, size - 1, size - 1), radius=int(size * radius_ratio), fill=255
    )
    return mask


def gradient(size: int) -> Image.Image:
    layer = Image.new("RGB", (size, size))
    draw = ImageDraw.Draw(layer)
    for y in range(size):
        t = y / max(size - 1, 1)
        color = tuple(round(TOP[i] + (BOTTOM[i] - TOP[i]) * t) for i in range(3))
        draw.line([(0, y), (size, y)], fill=color)
    return layer


def tile(size: int) -> Image.Image:
    """Icône complète : fond corail arrondi + reflet + marque blanche."""
    layer = gradient(size).convert("RGBA")
    layer.putalpha(rounded_mask(size))

    # Reflet supérieur en dégradé doux (aucune cassure visible).
    fade = Image.new("L", (size, size), 0)
    fade_draw = ImageDraw.Draw(fade)
    for y in range(int(size * 0.55)):
        t = y / max(int(size * 0.55) - 1, 1)
        fade_draw.line([(0, y), (size, y)], fill=round(34 * (1.0 - t) ** 1.6))
    sheen_alpha = ImageChops.multiply(fade, rounded_mask(size))
    sheen = Image.new("RGBA", (size, size), (255, 255, 255, 0))
    sheen.putalpha(sheen_alpha)
    layer = Image.alpha_composite(layer, sheen)

    mark = mark_mask().resize((int(size * 0.60), int(size * 0.60)), Image.LANCZOS)
    white = Image.new("RGBA", mark.size, (255, 255, 255, 255))
    offset = ((size - mark.width) // 2, (size - mark.height) // 2)
    layer.paste(white, offset, mark)
    return layer


def mark_only(size: int) -> Image.Image:
    """Marque blanche seule, fond transparent (pour l'en-tête)."""
    mark = mark_mask().resize((int(size * 0.86), int(size * 0.86)), Image.LANCZOS)
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    white = Image.new("RGBA", mark.size, (255, 255, 255, 255))
    layer.paste(white, ((size - mark.width) // 2, (size - mark.height) // 2), mark)
    return layer


def main() -> None:
    BRAND.mkdir(parents=True, exist_ok=True)

    master = tile(BASE)
    master.save(BRAND / "logo-1024.png")
    master.resize((256, 256), Image.LANCZOS).save(BRAND / "logo-256.png")
    master.resize((64, 64), Image.LANCZOS).save(BRAND / "logo-64.png")
    master.resize((32, 32), Image.LANCZOS).save(BRAND / "logo-32.png")
    mark_only(64).save(BRAND / "mark-64.png")

    for size in (16, 32, 48, 64, 128, 256):
        master.resize((size, size), Image.LANCZOS).save(ICONS / f"{size}x{size}.png")

    master.resize((512, 512), Image.LANCZOS).save(ICONS / "app_icon.png")
    master.save(
        ICONS / "app_icon.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print("icônes régénérées dans", ICONS, "et", BRAND)


if __name__ == "__main__":
    main()
