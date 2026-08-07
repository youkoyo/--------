"""Generate synthetic manga-style fixture pages for the Task 0 engine spike.

Creates three pages (vertical Japanese, English, Korean) with speech
bubbles on textured backgrounds. These are synthetic stand-ins so the
spike can run before real sample pages are chosen; real pages can drop
into this folder later without changing any code.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = Path(__file__).parent / "pages"
OUT.mkdir(parents=True, exist_ok=True)

FONT_DIR = Path("/c/Windows/Fonts")
JA_FONT = FONT_DIR / "YuGothR.ttc"
KO_FONT = FONT_DIR / "malgun.ttf"
EN_FONT = FONT_DIR / "arial.ttf"
ZH_FONT = FONT_DIR / "msyh.ttc"

W, H = 1600, 2260  # typical manga scan proportions


def textured_bg(draw: ImageDraw.ImageDraw, seed: int) -> None:
    """Fake screentone / speed-line background so inpainting tiers have
    something non-trivial to work with."""
    import random

    rng = random.Random(seed)
    for _ in range(2600):
        x = rng.randrange(W)
        y = rng.randrange(H)
        shade = rng.randrange(150, 235)
        draw.point((x, y), fill=(shade, shade, shade))
    for _ in range(40):
        x0 = rng.randrange(W)
        y0 = rng.randrange(H)
        x1 = x0 + rng.randrange(-400, 400)
        y1 = y0 + rng.randrange(-400, 400)
        shade = rng.randrange(120, 200)
        draw.line((x0, y0, x1, y1), fill=(shade, shade, shade), width=2)


def bubble(draw: ImageDraw.ImageDraw, box, filled=True) -> None:
    x0, y0, x1, y1 = box
    fill = (255, 255, 255) if filled else None
    draw.ellipse(box, fill=fill, outline=(20, 20, 20), width=6)


def draw_vertical_text(draw, text: str, font, right_x: int, top_y: int) -> None:
    """Stack characters top-to-bottom, columns right-to-left (manga style)."""
    col_x = right_x
    y = top_y
    line_h = font.size + 6
    col_w = font.size + 14
    for ch in text:
        if ch == "\n":
            col_x -= col_w
            y = top_y
            continue
        draw.text((col_x, y), ch, font=font, fill=(10, 10, 10))
        y += line_h


def page_ja() -> None:
    img = Image.new("RGB", (W, H), (245, 245, 245))
    d = ImageDraw.Draw(img)
    textured_bg(d, seed=1)
    font = ImageFont.truetype(str(JA_FONT), 46)
    # bubble 1: vertical text, clean white bubble
    bubble(d, (1050, 120, 1480, 760))
    draw_vertical_text(d, "先輩！\n早く来て\nください！\n敵がもう\nすぐそこまで\n来ています", font, 1400, 180)
    # bubble 2: vertical text overlapping textured area (no white fill)
    bubble(d, (140, 900, 620, 1620), filled=False)
    d.rectangle((160, 920, 600, 1600), outline=(20, 20, 20), width=5)
    draw_vertical_text(d, "大丈夫。\n必ず助けに\n行くから、\n信じて\n待っていて。", font, 540, 980)
    img = img.filter(ImageFilter.GaussianBlur(0.4))
    img.save(OUT / "ja-vertical.png")


def page_en() -> None:
    img = Image.new("RGB", (W, H), (245, 245, 245))
    d = ImageDraw.Draw(img)
    textured_bg(d, seed=2)
    font = ImageFont.truetype(str(EN_FONT), 44)
    bubble(d, (150, 140, 900, 560))
    d.text((260, 230), "We don't have much time.\nThe gate closes at dawn,\nand once it does, there's\nno way back for any of us.", font=font, fill=(10, 10, 10), spacing=14)
    bubble(d, (760, 1300, 1450, 1780))
    d.text((880, 1400), "Then we move now.\nNo arguments —\nI'm not leaving\nanyone behind.", font=font, fill=(10, 10, 10), spacing=14)
    img = img.filter(ImageFilter.GaussianBlur(0.4))
    img.save(OUT / "en-horizontal.png")


def page_ko() -> None:
    img = Image.new("RGB", (W, H), (245, 245, 245))
    d = ImageDraw.Draw(img)
    textured_bg(d, seed=3)
    font = ImageFont.truetype(str(KO_FONT), 44)
    bubble(d, (600, 100, 1420, 620))
    d.text((720, 200), "지금 당장 떠나야 해요.\n여기에 더 오래 머물면\n우리 모두 위험해져요.\n제 말을 믿어주세요.", font=font, fill=(10, 10, 10), spacing=14)
    bubble(d, (180, 1250, 880, 1720), filled=False)
    d.rectangle((200, 1270, 860, 1700), outline=(20, 20, 20), width=5)
    d.text((320, 1360), "알겠어요.\n하지만 혼자\n가게 두지는\n않을 거예요.", font=font, fill=(10, 10, 10), spacing=14)
    img = img.filter(ImageFilter.GaussianBlur(0.4))
    img.save(OUT / "ko-horizontal.png")


if __name__ == "__main__":
    page_ja()
    page_en()
    page_ko()
    for p in sorted(OUT.glob("*.png")):
        print("wrote", p)
