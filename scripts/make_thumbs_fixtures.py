#!/usr/bin/env python3
"""썸네일 스크린샷 증거용 입력을 코드로 만든다(타사 이미지 없음). 사용: make_thumbs_fixtures.py <출력 폴더> [24mp.jpg 경로]

`<출력>/many/p0001.png … p1000.png`: 1000장. 가로(128×96)·세로(96×128)·정사각(96×96)을 돌려 가며 장마다 배경색이 다르고 큰 순번
숫자(7세그먼트, 네 자리까지)를 그린다. `p0498.png`·`p0503.png`는 일부러 깨뜨린 파일(실패 칸이 보인다).
`<출력>/slow/s01.jpg … s36.jpg`: 24 MP JPEG(`bench_fixtures -- gen`이 만든 `target/bench-fixtures/24mp.jpg`)의 하드 링크 36개(디코드가
느려 "만드는 중" 칸이 보인다)와 깨진 `s05.jpg`. 표준 라이브러리만 쓴다.
"""
import os
import struct
import sys
import zlib

SEG = {0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg", 5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg"}
SHAPES = [(128, 96), (96, 128), (96, 96)]


def png_bytes(w, h, rows):
    raw = b"".join(b"\x00" + bytes(r) for r in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def hue(index):
    """index마다 다른 어두운 배경색(HSV 비슷하게)."""
    h = (index * 37) % 360 / 60.0
    i, f = int(h), h - int(h)
    v, p, q, t = 110, 40, int(110 - 70 * f), int(40 + 70 * f)
    return [(v, t, p), (q, v, p), (p, v, t), (p, q, v), (t, p, v), (v, p, q)][i % 6]


def render(index, w, h):
    color = hue(index)
    rows = [bytearray(bytes(color) * w) for _ in range(h)]
    n = index + 1
    digits = [int(c) for c in f"{n}"]
    bw, bh, th = 16, 36, 5
    gap = 6
    total = len(digits) * bw + (len(digits) - 1) * gap
    ox0, oy = (w - total) // 2, (h - bh) // 2
    for k, d in enumerate(digits):
        ox = ox0 + k * (bw + gap)
        rects = {
            "a": (ox, oy, bw, th), "d": (ox, oy + bh - th, bw, th), "g": (ox, oy + (bh - th) // 2, bw, th),
            "f": (ox, oy, th, bh // 2), "b": (ox + bw - th, oy, th, bh // 2),
            "e": (ox, oy + bh // 2, th, bh // 2), "c": (ox + bw - th, oy + bh // 2, th, bh // 2),
        }
        for s in SEG[d]:
            x0, y0, rw, rh = rects[s]
            for y in range(y0, min(y0 + rh, h)):
                rows[y][x0 * 3:min(x0 + rw, w) * 3] = bytes([245, 245, 245]) * (min(x0 + rw, w) - x0)
    # 가장자리 테두리(비율이 보이게).
    for y in range(h):
        for x in (0, w - 1):
            rows[y][x * 3:x * 3 + 3] = bytes([235, 235, 90])
    rows[0] = bytearray(bytes([235, 235, 90]) * w)
    rows[h - 1] = bytearray(bytes([235, 235, 90]) * w)
    return png_bytes(w, h, rows)


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    out = sys.argv[1]
    many = os.path.join(out, "many")
    os.makedirs(many, exist_ok=True)
    for i in range(1000):
        name = os.path.join(many, f"p{i + 1:04d}.png")
        if i + 1 in (498, 503):
            data = b"\x89PNG\r\n\x1a\nthis is not a real png"
        else:
            w, h = SHAPES[i % 3]
            data = render(i, w, h)
        with open(name, "wb") as f:
            f.write(data)
    slow = os.path.join(out, "slow")
    os.makedirs(slow, exist_ok=True)
    src = sys.argv[2] if len(sys.argv) == 3 else os.path.join("target", "bench-fixtures", "24mp.jpg")
    for i in range(1, 37):
        dst = os.path.join(slow, f"s{i:02d}.jpg")
        if os.path.lexists(dst):
            os.remove(dst)
        if i == 5:
            with open(dst, "wb") as f:
                f.write(b"\xff\xd8\xff\xe0broken jpeg")
        else:
            os.link(src, dst)
    print(f"만듦: {many} (1000장), {slow} (36장)")


if __name__ == "__main__":
    main()
