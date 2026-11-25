#!/usr/bin/env python3 -I
"""PNG 여러 장을 PNG-in-ICO 컨테이너(헤더 6B + 항목 16B씩 + PNG 바이트)로 묶는다. 새 의존성 없음(표준 라이브러리만).
사용: make_ico.py <출력.ico> <png> [<png> ...]   (각 PNG는 정사각형, 한 변 1~256)
"""
import struct
import sys


def png_size(data: bytes) -> int:
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        raise SystemExit("PNG가 아님")
    w, h = struct.unpack(">II", data[16:24])
    if w != h or not 1 <= w <= 256:
        raise SystemExit(f"정사각형 1~256 px만 가능: {w}x{h}")
    return w


def main(argv: list[str]) -> None:
    if len(argv) < 3:
        raise SystemExit(__doc__)
    out, pngs = argv[1], [open(p, "rb").read() for p in argv[2:]]
    sizes = [png_size(p) for p in pngs]
    head = struct.pack("<HHH", 0, 1, len(pngs))  # reserved, type=1(icon), count
    offset = 6 + 16 * len(pngs)
    entries = b""
    for size, data in zip(sizes, pngs):
        # 폭·높이 바이트는 256을 0으로 쓴다. planes=1, bpp=32.
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    with open(out, "wb") as f:
        f.write(head + entries + b"".join(pngs))


main(sys.argv)
