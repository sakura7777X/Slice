#!/usr/bin/env python3
"""用 Pillow 生成 assets/icon.png、icon.ico、icon.icns。生成结果提交进仓库。"""

from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024
SCALE = 4  # 超采样抗锯齿
ASSETS = Path(__file__).resolve().parent.parent / "assets"


def draw() -> Image.Image:
    s = SIZE * SCALE
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    ImageDraw.Draw(img).rounded_rectangle(
        (0, 0, s - 1, s - 1), radius=int(s * 0.22), fill=(0x11, 0x11, 0x11, 255)
    )

    # 中间的白色圆角矩形
    w, h = s * 0.48, s * 0.56
    left, top = (s - w) / 2, (s - h) / 2
    card = Image.new("L", (s, s), 0)
    ImageDraw.Draw(card).rounded_rectangle(
        (left, top, left + w, top + h), radius=int(s * 0.07), fill=255
    )

    # 一道倾斜 8° 的缝，把矩形切成上下两块
    import math

    gap = s * 0.045
    slope = math.tan(math.radians(8))
    mid = s / 2

    def seam(x: float, offset: float) -> float:
        return mid - (x - mid) * slope + offset

    upper = Image.new("L", (s, s), 0)
    ImageDraw.Draw(upper).polygon(
        [(0, 0), (s, 0), (s, seam(s, -gap / 2)), (0, seam(0, -gap / 2))], fill=255
    )
    lower = Image.new("L", (s, s), 0)
    ImageDraw.Draw(lower).polygon(
        [(0, seam(0, gap / 2)), (s, seam(s, gap / 2)), (s, s), (0, s)], fill=255
    )

    black = Image.new("L", (s, s), 0)
    top_piece = Image.composite(card, black, upper)
    bottom_piece = Image.composite(card, black, lower)

    # 下半块向右错开约 4%
    shift = int(s * 0.04)
    white = Image.new("RGBA", (s, s), (255, 255, 255, 255))
    img.paste(white, (-shift // 2, 0), top_piece)
    img.paste(white, (shift // 2, 0), bottom_piece)
    return img.resize((SIZE, SIZE), Image.LANCZOS)


def main() -> None:
    ASSETS.mkdir(exist_ok=True)
    icon = draw()
    icon.save(ASSETS / "icon.png")
    icon.save(ASSETS / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
    icon.save(ASSETS / "icon.icns")


if __name__ == "__main__":
    main()
