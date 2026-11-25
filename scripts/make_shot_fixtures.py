#!/usr/bin/env python3
"""스크린샷 증거용 입력을 코드로 만든다(타사 이미지 없음). 사용: make_shot_fixtures.py <출력 폴더>

한글 이름(`사진 1.png`·`사진 2.png`·`사진 10.png`)과 자연순 확인용 이름(`img2.png` < `img10.png`)의 PNG 6장. 장마다 배경색이 다르고
정렬 순서의 순번(1~6)을 7세그먼트 모양 사각형으로 크게 그려 화면에서 어느 장인지 한눈에 보인다. 표준 라이브러리만 쓴다.
"""
import os
import struct
import sys
import zlib

W, H = 640, 400
# 이름순(자연순) 정렬 결과: img2 < img10 < photo < 사진 1 < 사진 2 < 사진 10
NAMES = ["img2.png", "img10.png", "photo.png", "사진 1.png", "사진 2.png", "사진 10.png"]
COLORS = [(52, 94, 140), (140, 82, 52), (70, 120, 80), (120, 70, 130), (150, 120, 40), (60, 110, 120)]
# 7세그먼트: a(위) b(오른쪽 위) c(오른쪽 아래) d(아래) e(왼쪽 아래) f(왼쪽 위) g(가운데)
SEG = {1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg", 5: "acdfg", 6: "acdefg"}


def png(path, rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    data = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
    with open(path, "wb") as f:
        f.write(data)


def render(color, digit):
    img = [None] * H
    for y in range(H):
        t = y / H
        base = tuple(int(c * (0.7 + 0.3 * t)) for c in color)
        img[y] = [base[i % 3] for i in range(W * 3)]
    # 숫자 상자 200×300, 획 두께 30
    ox, oy, bw, bh, th = (W - 200) // 2, (H - 300) // 2, 200, 300, 30
    rects = {
        "a": (ox, oy, bw, th), "d": (ox, oy + bh - th, bw, th), "g": (ox, oy + (bh - th) // 2, bw, th),
        "f": (ox, oy, th, bh // 2), "b": (ox + bw - th, oy, th, bh // 2),
        "e": (ox, oy + bh // 2, th, bh // 2), "c": (ox + bw - th, oy + bh // 2, th, bh // 2),
    }
    for s in SEG[digit]:
        x0, y0, w, h = rects[s]
        for y in range(y0, y0 + h):
            row = img[y]
            for x in range(x0, x0 + w):
                row[x * 3:x * 3 + 3] = [245, 245, 245]
    return img


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for i, name in enumerate(NAMES):
        png(os.path.join(out, name), render(COLORS[i], i + 1))
    print(f"생성: {out} ({len(NAMES)}장)")


main()
