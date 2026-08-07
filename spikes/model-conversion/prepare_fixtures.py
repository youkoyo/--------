"""Task 7A 验证 fixture 准备。

产出（spikes/model-conversion/fixtures/）：
- ja-bubble1.png        竖排日文气泡裁剪（来自 ja-vertical.png 气泡 1）
- ko-line-1..4.png      韩文四行裁剪（投影剖面法从 ko-horizontal.png 气泡 1 检出）
- lama_input.png        网点纹理背景 + 文字（消字输入）
- lama_mask.png         文字区域掩码（255=待修复）
- lama_clean.png        同种子无文字背景（修复质量基准确）
- ground_truth.json     各裁剪的期望文本
"""

import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).parent
PAGES = HERE.parent / "fixtures" / "pages"
OUT = HERE / "fixtures"
OUT.mkdir(parents=True, exist_ok=True)

FONT_DIR = Path("/c/Windows/Fonts")
JA_FONT = FONT_DIR / "YuGothR.ttc"

# ---- 1) 竖排日文气泡裁剪（坐标与 generate_fixtures.py 一致）----
JA_BUBBLE1 = (1050, 120, 1480, 760)
JA_TRUTH = "先輩！早く来てください！敵がもうすぐそこまで来ています"

ja = Image.open(PAGES / "ja-vertical.png")
x0, y0, x1, y1 = JA_BUBBLE1
ja_crop = ja.crop((x0 + 25, y0 + 25, x1 - 25, y1 - 25))  # 内缩避开椭圆描边
ja_crop.save(OUT / "ja-bubble1.png")

# ---- 2) 韩文行裁剪：气泡内投影剖面检出行带 ----
KO_BUBBLE1 = (600, 100, 1420, 620)
KO_TRUTHS = [
    "지금 당장 떠나야 해요.",
    "여기에 더 오래 머물면",
    "우리 모두 위험해져요.",
    "제 말을 믿어주세요.",
]

ko = Image.open(PAGES / "ko-horizontal.png")
kx0, ky0, kx1, ky1 = KO_BUBBLE1
# 分析窗口内缩避开椭圆弧（文字从 x=720 起，弧线稀疏暗点不足阈值 10）
arr = np.asarray(ko.convert("L"))
dark = (arr[ky0 + 20 : ky1 - 20, kx0 + 90 : kx1 - 90] < 80)
row_counts = dark.sum(axis=1)

bands = []
in_band = False
for i, c in enumerate(row_counts):
    if c > 10 and not in_band:
        start = i
        in_band = True
    elif c <= 10 and in_band:
        bands.append((start, i))
        in_band = False
if in_band:
    bands.append((start, len(row_counts)))

# 文字行高 40–60px；过高的是弧线与文字粘连的伪带
lines = [(s, e) for s, e in bands if 20 < e - s < 80]
assert len(lines) == 4, f"期望检出 4 行韩文，实际 {len(lines)} 行: {lines}"
for i, (s, e) in enumerate(lines):
    crop = ko.crop(
        (kx0 + 90, ky0 + 20 + max(s - 4, 0), kx1 - 90, ky0 + 20 + min(e + 4, ky1 - ky0 - 40))
    )
    crop.save(OUT / f"ko-line-{i + 1}.png")

# ---- 3) LAMA 消字测试卡（确定性纹理 + 文字 + 掩码 + 基准确）----
# 尺寸对齐 Carve LaMa-ONNX 的固定输入 512×512
LW, LH = 512, 512


def textured_bg(draw: ImageDraw.ImageDraw, seed: int) -> None:
    import random

    rng = random.Random(seed)
    for _ in range(1200):
        x = rng.randrange(LW)
        y = rng.randrange(LH)
        shade = rng.randrange(150, 235)
        draw.point((x, y), fill=(shade, shade, shade))
    for _ in range(16):
        lx0 = rng.randrange(LW)
        ly0 = rng.randrange(LH)
        lx1 = lx0 + rng.randrange(-220, 220)
        ly1 = ly0 + rng.randrange(-220, 220)
        shade = rng.randrange(120, 200)
        draw.line((lx0, ly0, lx1, ly1), fill=(shade, shade, shade), width=2)


clean = Image.new("RGB", (LW, LH), (245, 245, 245))
textured_bg(ImageDraw.Draw(clean), seed=7)
clean = clean.filter(ImageFilter.GaussianBlur(0.4))
clean.save(OUT / "lama_clean.png")

with_text = clean.copy()
font = ImageFont.truetype(str(JA_FONT), 64)
d = ImageDraw.Draw(with_text)
d.text((60, 224), "消字テスト", font=font, fill=(10, 10, 10))
with_text.save(OUT / "lama_input.png")

# 掩码：暗像素（文字）膨胀 5px
gray = np.asarray(with_text.convert("L"))
mask = (gray < 80).astype(np.uint8) * 255
mask_img = Image.fromarray(mask).filter(ImageFilter.MaxFilter(11))
mask_img.save(OUT / "lama_mask.png")

# ---- ground truth ----
truth = {
    "ja-bubble1.png": JA_TRUTH,
    **{f"ko-line-{i + 1}.png": t for i, t in enumerate(KO_TRUTHS)},
}
(OUT / "ground_truth.json").write_text(
    json.dumps(truth, ensure_ascii=False, indent=2), encoding="utf-8"
)
print("fixtures written to", OUT)
for p in sorted(OUT.glob("*")):
    print(" ", p.name)
