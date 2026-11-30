#!/usr/bin/env python3
"""일괄 변환 스크린샷용 샘플(M13b). 표준 라이브러리만 쓴다. 사용: make_convert_fixtures.py <폴더> <result|running|options>
result/options: 그라데이션 PNG 5장 + 깨진 PNG 1장(이름순으로 `photo.png`가 처음). running: 압축이 안 되는 큰 그림 12장."""
import os
import struct
import sys
import zlib


def png(path, w, h, pixel):
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        for x in range(w):
            raw += bytes(pixel(x, y))
    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes(raw), 1)) + chunk(b"IEND", b""))


def main():
    out, mode = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    if mode == "running":
        rnd = os.urandom(3 * 2400 * 2400)
        for i in range(12):
            w = h = 2400
            raw = bytearray()
            for y in range(h):
                raw.append(0)
                raw += rnd[(i * 7919 + y * 3 * w) % (len(rnd) - 3 * w):][: 3 * w]
            def chunk(tag, data):
                c = struct.pack(">I", len(data)) + tag + data
                return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
            with open(os.path.join(out, f"big{i:02}.png"), "wb") as f:
                f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                        + chunk(b"IDAT", zlib.compress(bytes(raw), 1)) + chunk(b"IEND", b""))
        return
    for i, name in enumerate(["photo", "sunset", "bridge", "forest", "harbor"]):
        png(os.path.join(out, f"{name}.png"), 1600, 1000,
            lambda x, y, i=i: ((x * (i + 2)) // 7 % 256, (y * (i + 3)) // 5 % 256, (x + y + i * 50) // 8 % 256))
    with open(os.path.join(out, "zz_broken.png"), "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\nthis file is damaged")


main()
