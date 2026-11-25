#!/usr/bin/env python3 -I
"""두 쪽 보기 열기 시간·메모리 표본(performance.md 두 쪽 보기). 앱을 `--control`로 새로 띄워 폴더의 첫 쪽을 열고
`state`를 2 ms마다 읽어 "화면에 놓일 자리가 `want`개가 된" 시각까지를 잰다(두 쪽이면 두 장 디코드를 모두 기다린 시간).
사용: bench-spread.py <앱> <첫 쪽 파일> <single|spread> <반복수> <설정 폴더 부모>
출력: 실행마다 JSON 한 줄(open_ms·열고 2 s 뒤 RSS MiB·최대 RSS MiB). 표준 라이브러리만 쓴다. macOS 전용(ps, ru_maxrss=바이트).
한계: 값은 제어 채널 `state`가 보인 시각이다(화면 제시·vsync 제외). 시작(프로세스·창 생성)은 빠진다.
"""
import json
import os
import socket
import subprocess
import sys
import tempfile
import time

app, first, mode, runs, parent = sys.argv[1:6]
want = 2 if mode == "spread" else 1


def run_once():
    settings = tempfile.mkdtemp(prefix="settings-", dir=parent)
    with open(os.path.join(settings, "settings.txt"), "w", encoding="ascii") as f:
        f.write("version = 1\nspread = %s\n" % ("true" if mode == "spread" else "false"))
    env = dict(os.environ, TAILVIEW_SETTINGS_DIR=settings, TAILVIEW_LANG="ko")
    log = open(os.path.join(settings, "app.log"), "w+")
    proc = subprocess.Popen([app, "--control"], env=env, stderr=log, stdout=subprocess.DEVNULL)
    try:
        port = token_file = None
        for _ in range(300):
            log.seek(0)
            for line in log.read().splitlines():
                if line.startswith("tailview-control: port="):
                    port = int(line.split("port=")[1].split()[0])
                    token_file = line.split("token-file=")[1]
            if port or proc.poll() is not None:
                break
            time.sleep(0.1)
        if not port:
            sys.exit("제어 채널 안내 줄이 없음")
        token = open(token_file, encoding="ascii").read().strip()
        sock = socket.create_connection(("127.0.0.1", port), timeout=30)
        rd = sock.makefile("rb")

        def call(obj):
            sock.sendall(json.dumps(obj).encode() + b"\n")
            return json.loads(rd.readline())

        sock.sendall(b"auth " + token.encode() + b"\n")
        assert json.loads(rd.readline()).get("ok")
        time.sleep(1.0)  # 창이 자리 잡게(시작 비용은 재지 않는다)
        t0 = time.perf_counter()
        assert call({"cmd": "file.open", "arg": first}).get("ok")
        deadline = t0 + 30
        while True:
            st = call({"cmd": "state"})["state"]
            if st["error"]:
                sys.exit("열기 실패: %s" % st["error"])
            if st["has_image"] and len(st["rects"]) >= want:
                open_ms = (time.perf_counter() - t0) * 1000
                break
            if time.perf_counter() > deadline:
                sys.exit("시간 초과: %s" % st)
            time.sleep(0.002)
        time.sleep(2.0)  # 이웃 미리 디코드·업로드가 끝나게
        rss = int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(proc.pid)]).split()[0]) / 1024
        os.unlink(token_file)
    finally:
        proc.terminate()
        _, _, ru = os.wait4(proc.pid, 0)
    return {"mode": mode, "open_ms": round(open_ms, 1), "rss_after_2s_mib": round(rss), "max_rss_mib": round(ru.ru_maxrss / 1048576)}


for i in range(int(runs) + 1):  # 첫 1회는 파일 시스템 캐시를 데우는 용이라 소비자가 버린다
    print(json.dumps(run_once()), flush=True)
