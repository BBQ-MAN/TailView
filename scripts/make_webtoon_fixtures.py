#!/usr/bin/env python3
"""웹툰 스크린샷 증거용 입력을 코드로 만든다(타사 이미지 없음). 사용: make_webtoon_fixtures.py <출력 폴더>

`<출력>/toon/p01.png … p12.png`: 폭 400, 높이 300·500·700·900을 돌려 가며, 장마다 배경색이 다르고 큰 순번 숫자(7세그먼트)와
위·아래 가장자리 띠(장 경계가 보이게)를 그린다. 같은 장들로 만든 `<출력>/toon.cbz`(압축 없는 ZIP). 표준 라이브러리만 쓴다.
"""
import os
import struct
import sys
import zipfile
import zlib

W = 400
HEIGHTS = [300, 500, 700, 900]
COLORS = [(52, 94, 140), (140, 82, 52), (70, 120, 80), (120, 70, 130), (150, 120, 40), (60, 110, 120)]
SEG = {0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg", 5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg"}


def png_bytes(w, h, rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def digit(img, h, d, ox, oy, bw, bh, th):
    rects = {
        "a": (ox, oy, bw, th), "d": (ox, oy + bh - th, bw, th), "g": (ox, oy + (bh - th) // 2, bw, th),
        "f": (ox, oy, th, bh // 2), "b": (ox + bw - th, oy, th, bh // 2),
        "e": (ox, oy + bh // 2, th, bh // 2), "c": (ox + bw - th, oy + bh // 2, th, bh // 2),
    }
    for s in SEG[d]:
        x0, y0, w, hh = rects[s]
        for y in range(y0, min(y0 + hh, h)):
            for x in range(x0, min(x0 + w, W)):
                img[y][x * 3:x * 3 + 3] = [245, 245, 245]


def render(index, h):
    color = COLORS[index % len(COLORS)]
    img = []
    for y in range(h):
        t = y / h
        base = tuple(int(c * (0.7 + 0.3 * t)) for c in color)
        img.append([base[i % 3] for i in range(W * 3)])
    # 위 12 px 밝은 띠, 아래 12 px 어두운 띠: 장 경계·간격이 보인다.
    for y in range(12):
        img[y] = [230, 230, 90] * W
        img[h - 1 - y] = [20, 20, 20] * W
    # 세로 눈금(왼쪽 가장자리): 100 px마다.
    for y in range(0, h, 100):
        for dy in range(4):
            if y + dy < h:
                img[y + dy][0:60 * 3] = [245, 245, 245] * 60
    n = index + 1
    tens, ones = divmod(n, 10)
    bh, bw, th = min(140, h - 80), 70, 14
    oy = (h - bh) // 2
    if tens:
        digit(img, h, tens, 100, oy, bw, bh, th)
    digit(img, h, ones, 100 + (bw + 30 if tens else 70), oy, bw, bh, th)
    return img


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    folder = os.path.join(out, "toon")
    os.makedirs(folder, exist_ok=True)
    pages = []
    for i in range(12):
        h = HEIGHTS[i % len(HEIGHTS)]
        name = f"p{i + 1:02d}.png"
        data = png_bytes(W, h, render(i, h))
        with open(os.path.join(folder, name), "wb") as f:
            f.write(data)
        pages.append((name, data))
    with zipfile.ZipFile(os.path.join(out, "toon.cbz"), "w", zipfile.ZIP_STORED) as z:
        for name, data in pages:
            z.writestr(name, data)
    print(f"생성: {out} (폴더 {len(pages)}장 + toon.cbz)")


main()
