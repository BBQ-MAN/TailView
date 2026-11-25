#!/usr/bin/env python3 -I
"""애니메이션 재생 중 프레임 전환 간격 표본(performance.md "애니메이션 재생"). 제어 채널 `state`를 촘촘히 읽어
`animation.frame`이 바뀐 시각을 모으고, 파일이 선언한 지연(기본 40 ms)과의 오차를 낸다.
사용: bench-anim.py <포트> <토큰파일> <gif> <선언 지연 ms> <초>
한계: 값은 "UI가 프레임을 바꾼 시각의 오차"(`state` 읽기 왕복 ~1 ms 포함)이고 화면 제시 시각이 아니다.
표준 라이브러리만 쓴다.
"""
import json
import math
import socket
import statistics
import sys
import time

port, token_file, gif, delay_ms, seconds = sys.argv[1:6]
delay_ms, seconds = float(delay_ms), float(seconds)
token = open(token_file, encoding="ascii").read().strip()
sock = socket.create_connection(("127.0.0.1", int(port)), timeout=30)
rd = sock.makefile("rb")


def call(obj):
    sock.sendall(json.dumps(obj).encode() + b"\n")
    return json.loads(rd.readline())


sock.sendall(b"auth " + token.encode() + b"\n")
assert json.loads(rd.readline()).get("ok")
assert call({"cmd": "file.open", "arg": gif}).get("ok")
while True:
    st = call({"cmd": "state"})["state"]
    if st["has_image"] and not st["loading"] and st.get("animation"):
        break
    if st["error"]:
        sys.exit(f"열기 실패: {st['error']}")
    time.sleep(0.02)
time.sleep(0.5)  # 첫 프레임들이 자리 잡게
changes, last, t_end = [], None, time.perf_counter() + seconds
while time.perf_counter() < t_end:
    st = call({"cmd": "state"})["state"]
    a = st.get("animation") or {}
    f = a.get("frame")
    if f is not None and f != last:
        changes.append(time.perf_counter())
        last = f
    time.sleep(0.002)
gaps = [(b - a) * 1000 for a, b in zip(changes, changes[1:])]
# 루프 경계(마지막 → 0번)도 한 간격이다. 건너뛴 프레임(간격이 선언의 1.5배 이상)은 따로 센다.
errors = sorted(abs(g - delay_ms) for g in gaps)
p95 = errors[min(len(errors) - 1, math.ceil(0.95 * len(errors)) - 1)]
dropped = sum(1 for g in gaps if g > delay_ms * 1.5)
print(json.dumps({
    "frames_seen": len(changes), "declared_ms": delay_ms,
    "gap_median_ms": round(statistics.median(gaps), 1), "gap_min_ms": round(min(gaps), 1),
    "gap_max_ms": round(max(gaps), 1), "error_median_ms": round(statistics.median(errors), 1),
    "error_p95_ms": round(p95, 1), "late_frames(>1.5x)": dropped, "samples": len(gaps),
}, ensure_ascii=False))
