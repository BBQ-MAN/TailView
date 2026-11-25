#!/usr/bin/env python3
"""두 쪽 보기 스크린샷 증거용 입력을 코드로 만든다(타사 이미지 없음). 사용: make_book_fixtures.py <출력 폴더>

`<출력>/book/page-1.png … page-6.png`(세로로 긴 400×600, 쪽마다 배경색이 다르고 쪽 번호를 7세그먼트 모양으로 크게 그린다)와
같은 쪽들로 만든 `<출력>/book.cbz`(압축 없는 ZIP). 표준 라이브러리만 쓴다.
"""
import os
import struct
import sys
import zipfile
import zlib

W, H = 400, 600
COLORS = [(52, 94, 140), (140, 82, 52), (70, 120, 80), (120, 70, 130), (150, 120, 40), (60, 110, 120)]
SEG = {1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg", 5: "acdfg", 6: "acdefg"}


def png_bytes(rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def render(color, digit):
    img = []
    for y in range(H):
        t = y / H
        base = tuple(int(c * (0.7 + 0.3 * t)) for c in color)
        img.append([base[i % 3] for i in range(W * 3)])
    # 테두리 8픽셀(쪽 경계가 보이게)
    for y in range(H):
        for x in list(range(8)) + list(range(W - 8, W)):
            img[y][x * 3:x * 3 + 3] = [20, 20, 20]
    ox, oy, bw, bh, th = (W - 160) // 2, (H - 260) // 2, 160, 260, 26
    rects = {
        "a": (ox, oy, bw, th), "d": (ox, oy + bh - th, bw, th), "g": (ox, oy + (bh - th) // 2, bw, th),
        "f": (ox, oy, th, bh // 2), "b": (ox + bw - th, oy, th, bh // 2),
        "e": (ox, oy + bh // 2, th, bh // 2), "c": (ox + bw - th, oy + bh // 2, th, bh // 2),
    }
    for s in SEG[digit]:
        x0, y0, w, h = rects[s]
        for y in range(y0, y0 + h):
            for x in range(x0, x0 + w):
                img[y][x * 3:x * 3 + 3] = [245, 245, 245]
    return img


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    folder = os.path.join(out, "book")
    os.makedirs(folder, exist_ok=True)
    pages = []
    for i, color in enumerate(COLORS):
        name = f"page-{i + 1}.png"
        data = png_bytes(render(color, i + 1))
        with open(os.path.join(folder, name), "wb") as f:
            f.write(data)
        pages.append((name, data))
    with zipfile.ZipFile(os.path.join(out, "book.cbz"), "w", zipfile.ZIP_STORED) as z:
        for name, data in pages:
            z.writestr(name, data)
    print(f"생성: {out} (폴더 {len(pages)}장 + book.cbz)")


main()
