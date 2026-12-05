"""Generate placeholder app icons and the kitten sprite strips."""

from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ICON_DIR = ROOT / "src-tauri" / "icons"
SKIN = ROOT / "public" / "skins" / "kitten"
CREAM = (255, 246, 232, 255)
ORANGE = (255, 176, 103, 255)
PINK = (255, 196, 184, 255)
BROWN = (92, 58, 42, 255)
MOON = (176, 156, 214, 255)
LINE = (176, 132, 96, 255)
WHITE = (255, 255, 255, 255)
INDIGO = (79, 91, 213, 255)


def kitten_frame(w=192, h=192, eyes="open", paw=0, y=0, sign=False, lifted=False):
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    cx, base = 96, 168 + y
    if lifted:
        base -= 28
    if not lifted:
        d.ellipse((cx - 34, base - 4, cx + 36, base + 8), fill=(0, 0, 0, 30))
    # striped tail curling to the right
    d.arc((cx + 8, base - 70, cx + 78, base - 8), 300, 80, fill=ORANGE, width=14)
    d.arc((cx + 16, base - 62, cx + 70, base - 16), 300, 70, fill=CREAM, width=5)
    # sitting body
    d.ellipse((cx - 42, base - 78, cx + 42, base), fill=CREAM, outline=LINE, width=3)
    d.pieslice((cx - 42, base - 78, cx - 4, base - 20), 200, 20, fill=ORANGE, outline=LINE)
    # round head
    hy = base - 96
    d.ellipse((cx - 50, hy - 46, cx + 50, hy + 48), fill=CREAM, outline=LINE, width=3)
    # rounded ears
    d.ellipse((cx - 52, hy - 62, cx - 16, hy - 18), fill=ORANGE, outline=LINE, width=3)
    d.ellipse((cx + 16, hy - 62, cx + 52, hy - 18), fill=CREAM, outline=LINE, width=3)
    d.ellipse((cx - 44, hy - 52, cx - 24, hy - 28), fill=PINK)
    d.ellipse((cx + 24, hy - 52, cx + 44, hy - 28), fill=PINK)
    d.ellipse((cx - 28, hy - 30, cx + 8, hy + 8), fill=ORANGE)
    # purple crescent
    d.ellipse((cx - 8, hy - 58, cx + 22, hy - 30), fill=MOON)
    d.ellipse((cx - 2, hy - 54, cx + 26, hy - 28), fill=CREAM)
    if eyes == "shut":
        d.arc((cx - 28, hy - 4, cx - 8, hy + 12), 200, 340, fill=BROWN, width=3)
        d.arc((cx + 8, hy - 4, cx + 28, hy + 12), 200, 340, fill=BROWN, width=3)
    elif eyes == "sleepy":
        d.chord((cx - 26, hy - 2, cx - 8, hy + 12), 200, 340, fill=BROWN)
        d.chord((cx + 8, hy - 2, cx + 26, hy + 12), 200, 340, fill=BROWN)
    else:
        d.ellipse((cx - 30, hy - 6, cx - 6, hy + 18), fill=BROWN)
        d.ellipse((cx + 6, hy - 6, cx + 30, hy + 18), fill=BROWN)
        d.ellipse((cx - 22, hy, cx - 14, hy + 8), fill=WHITE)
        d.ellipse((cx + 14, hy, cx + 22, hy + 8), fill=WHITE)
    d.ellipse((cx - 5, hy + 16, cx + 5, hy + 24), fill=PINK)
    d.arc((cx - 10, hy + 18, cx + 10, hy + 32), 20, 160, fill=PINK, width=2)
    d.ellipse((cx - 32, hy + 12, cx - 20, hy + 20), fill=(255, 180, 170, 180))
    d.ellipse((cx + 20, hy + 12, cx + 32, hy + 20), fill=(255, 180, 170, 180))
    if paw:
        d.ellipse((cx + 18, base - 70 - paw, cx + 46, base - 42 - paw), fill=CREAM, outline=LINE, width=3)
    else:
        d.ellipse((cx - 30, base - 26, cx - 6, base - 2), fill=CREAM, outline=LINE, width=2)
        d.ellipse((cx + 4, base - 26, cx + 28, base - 2), fill=CREAM, outline=LINE, width=2)
        d.ellipse((cx - 22, base - 14, cx - 14, base - 6), fill=PINK)
        d.ellipse((cx + 12, base - 14, cx + 20, base - 6), fill=PINK)
    if sign:
        d.rounded_rectangle((cx - 78, hy - 8, cx - 18, hy + 36), radius=8, fill=WHITE, outline=INDIGO, width=3)
        d.text((cx - 64, hy + 4), "休息", fill=INDIGO)
    if lifted:
        d.line((cx, 6, cx, hy - 50), fill=LINE, width=2)
    return im


def save_strip(name, frames):
    w, h = frames[0].size
    sheet = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i * w, 0))
    SKIN.mkdir(parents=True, exist_ok=True)
    sheet.save(SKIN / f"{name}.png")


def icon(size):
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    r = int(size * 0.22)
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=r, fill=INDIGO)
    m = int(size * 0.18)
    box = (m, int(m * 1.15), size - m, size - int(m * 0.72))
    width = max(size // 14, 4)
    d.arc(box, 130, 40, fill=WHITE, width=width)
    stem_w = width
    cx = size // 2
    d.rounded_rectangle((cx - stem_w // 2, int(size * 0.16), cx + stem_w // 2, int(size * 0.42)), radius=stem_w // 2, fill=WHITE)
    # moon
    mx, my, mr = int(size * 0.40), int(size * 0.58), int(size * 0.16)
    d.ellipse((mx - mr, my - mr, mx + mr, my + mr), fill=WHITE)
    d.ellipse((mx - mr + int(size * 0.07), my - mr - int(size * 0.02), mx + mr + int(size * 0.07), my + mr - int(size * 0.02)), fill=INDIGO)
    if size >= 64:
        # tiny cat
        cat = (int(size * 0.52), int(size * 0.46), int(size * 0.78), int(size * 0.70))
        d.ellipse(cat, fill=WHITE)
        d.polygon([(cat[0] + 6, cat[1] + 10), (cat[0] + 2, cat[1] - 8), (cat[0] + 22, cat[1] + 6)], fill=WHITE)
        d.polygon([(cat[2] - 6, cat[1] + 10), (cat[2] - 2, cat[1] - 8), (cat[2] - 22, cat[1] + 6)], fill=WHITE)
        d.arc((cat[0] + 10, cat[1] + 16, cat[0] + 24, cat[1] + 28), 200, 340, fill=INDIGO, width=max(2, size // 80))
        d.arc((cat[2] - 24, cat[1] + 16, cat[2] - 10, cat[1] + 28), 200, 340, fill=INDIGO, width=max(2, size // 80))
    return im


def tray(size, kind):
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    color = WHITE
    if kind == "warn":
        color = (245, 165, 36, 255)
    elif kind == "hot":
        color = (229, 72, 77, 255)
    elif kind == "paused":
        color = (180, 186, 210, 255)
    m = max(1, size // 10)
    d.arc((m, m + 2, size - m, size - m), 130, 40, fill=color, width=max(1, size // 8))
    d.rectangle((size // 2 - 1, 1, size // 2 + 1, size // 3), fill=color)
    if kind == "scheduled":
        d.ellipse((size - 7, size - 7, size - 2, size - 2), fill=color)
    if kind == "todo":
        d.ellipse((size - 6, 1, size - 1, 6), fill=(229, 72, 77, 255))
    if kind == "paused":
        d.line((2, size - 2, size - 2, 2), fill=color, width=max(1, size // 10))
    return im


def main():
    save_strip("idle", [kitten_frame(eyes="open" if i not in (3, 4) else "shut", y=(i % 3) - 1) for i in range(6)])
    save_strip("walk", [kitten_frame(y=(i % 2) * 3, paw=4 if i % 2 == 0 else 0) for i in range(6)])
    save_strip("sleepy", [kitten_frame(eyes="sleepy" if i < 4 else "shut", y=2) for i in range(6)])
    save_strip("wave", [kitten_frame(paw=8 + (i % 3) * 10) for i in range(6)])
    save_strip("sign", [kitten_frame(sign=True, y=i % 2) for i in range(4)])
    save_strip("drag", [kitten_frame(lifted=True, y=-30, eyes="open") for _ in range(4)])
    ICON_DIR.mkdir(parents=True, exist_ok=True)
    master = icon(1024)
    master.save(ICON_DIR / "icon.png")
    for size, name in ((32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png")):
        icon(size).save(ICON_DIR / name)
    master.resize((256, 256)).save(ICON_DIR / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    for kind in ("idle", "scheduled", "warn", "hot", "paused", "todo"):
        tray(32, kind).save(ICON_DIR / f"tray-{kind}.png")
        tray(22, kind).save(ICON_DIR / f"tray-{kind}-22.png")
    print("assets written")


if __name__ == "__main__":
    main()
