#!/usr/bin/env python3
"""제어 채널 클라이언트(스크린샷 증거용).
사용: control_client.py shot <포트> <토큰파일> <이미지> <출력.png>
      control_client.py book <포트> <토큰파일> <경로> <출력.png> <다음 횟수> <기대 쪽 수>   (두 쪽 보기: 열고 `nav.next`를 N번 누른 뒤 찍는다)
      control_client.py toon <포트> <토큰파일> <경로> <출력.png> <다음 횟수> <축소 횟수> <기대 장 수 이상>   (웹툰: 열고 `nav.next`·`view.zoom_out`을 누른 뒤 찍는다)
      control_client.py thumbs <포트> <토큰파일> <경로> <출력.png> <filled|mixed>   (썸네일: 열고 패널이 `filled`=보이는 칸이 모두 그려짐 / `mixed`=그려진 칸·만드는 중인 칸·실패 칸이 함께 보일 때 찍는다)
      control_client.py files <포트> <토큰파일> <경로> <출력.png> <rename|delete_permanent|bookmarks|settings|none>   (파일 관리 창: 앱을 `--ui`로 띄운다)
      control_client.py convert <포트> <토큰파일> <사진> <출력.png> <options|result|running> <작업 폴더>   (일괄 변환 대화상자: 앱을 `--ui convert`로 띄운다)
      control_client.py show <포트> <토큰파일> <출력.png> <playing|kiosk> <초>   (슬라이드쇼: 앱을 `--slideshow`/`--kiosk`로 띄워 둔다. 재생이 시작되고 <초> 지난 뒤 찍는다. kiosk면 `file.open`이 거부되는지도 본다)
      control_client.py flow <포트> <토큰파일> <폴더> <출력 폴더>   (폴더 탐색 증거: 열기·다음·이전·처음·끝·10장 + state·스크린샷)

앱이 `--control`로 띄운 127.0.0.1 소켓에 토큰으로 인증하고, `file.open` → `state`로 디코드 끝을 기다린 뒤
`screenshot`(경로 없이 소켓으로 PNG를 받음)을 저장한다. 표준 라이브러리만 쓴다.
"""
import base64
import json
import os
import socket
import sys
import time


class Channel:
    def __init__(self, port, token_file):
        with open(token_file, encoding="ascii") as f:
            token = f.read().strip()
        self.sock = socket.create_connection(("127.0.0.1", int(port)), timeout=30)
        self.reader = self.sock.makefile("rb")
        self.sock.sendall(b"auth " + token.encode() + b"\n")
        if not json.loads(self.reader.readline()).get("ok"):
            sys.exit("인증 실패")

    def call(self, obj):
        self.sock.sendall(json.dumps(obj, ensure_ascii=False).encode() + b"\n")
        reply = self.reader.readline()
        if not reply:
            sys.exit("연결이 닫힘")
        return json.loads(reply)

    def settle(self, total=None, timeout=30):
        """디코드가 끝나고(총 `total`장 목록이 갖춰질 때까지) 기다린 뒤 state를 돌려준다."""
        deadline = time.time() + timeout
        while True:
            st = self.call({"cmd": "state"})["state"]
            listed = total is None or (st["position"] and st["position"][1] == total)
            if not st["loading"] and (st["has_image"] or st["error"]) and listed:
                return st
            if time.time() > deadline:
                sys.exit(f"시간 초과: {st}")
            time.sleep(0.05)

    def shot(self, out, delay=0.4):
        time.sleep(delay)  # 새 이미지·상태 줄이 한 프레임 이상 그려지게 한다.
        r = self.call({"cmd": "screenshot"})
        if not r.get("ok"):
            sys.exit(f"스크린샷 실패: {r}")
        with open(out, "wb") as f:
            f.write(base64.b64decode(r["png_base64"]))
        return r


def flow(port, token_file, folder, out_dir):
    ch = Channel(port, token_file)
    os.makedirs(out_dir, exist_ok=True)
    log = []

    def step(name, cmd, total=6):
        if cmd is not None:
            r = ch.call(cmd)
            if not r.get("ok"):
                sys.exit(f"{cmd} 거부: {r}")
        st = ch.settle(total)
        r = ch.shot(os.path.join(out_dir, name + ".png"))
        log.append({"shot": name + ".png", "size": [r["width"], r["height"]], "state": st})
        print(json.dumps(log[-1], ensure_ascii=False))

    step("01-open-img2", {"cmd": "file.open", "arg": os.path.join(folder, "img2.png")})
    step("02-next-img10", {"cmd": "nav.next"})
    step("03-next-photo", {"cmd": "nav.next"})
    step("04-last-korean-name", {"cmd": "nav.last"})
    step("05-prev-korean-name", {"cmd": "nav.prev"})
    step("06-first", {"cmd": "nav.first"})
    step("07-next10-stops-at-end", {"cmd": "nav.next10"})
    # 허용 목록 밖 명령은 원격에서 거부된다(삭제·전체 화면·정렬).
    denied = {c: ch.call({"cmd": c}) for c in ("file.delete", "window.fullscreen", "list.sort_size", "file.reveal", "file.new_window")}
    for c, r in denied.items():
        if r.get("ok"):
            sys.exit(f"원격에서 실행되면 안 되는 명령이 통과함: {c}")
    log.append({"denied_remotely": {c: r.get("error") for c, r in denied.items()}})
    print(json.dumps(log[-1], ensure_ascii=False))
    with open(os.path.join(out_dir, "states.json"), "w", encoding="utf-8") as f:
        json.dump(log, f, ensure_ascii=False, indent=1)


def book(port, token_file, path, out, nexts, pages):
    """두 쪽 보기 증거: 시작 때 설정으로 켠 두 쪽 보기에서 `path`를 열고 `nav.next`를 `nexts`번 누른 뒤 화면을 저장한다.
    그려질 자리가 `pages`개가 될 때까지 기다린다(두 쪽 보기가 켜지지 않았으면 시간 초과로 실패한다)."""
    ch = Channel(port, token_file)
    r = ch.call({"cmd": "file.open", "arg": path})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    for _ in range(int(nexts)):
        ch.settle(None)
        r = ch.call({"cmd": "nav.next"})
        if not r.get("ok"):
            sys.exit(f"nav.next 거부: {r}")
    deadline = time.time() + 30
    while True:
        st = ch.settle(None)
        if len(st["rects"]) == int(pages):
            break
        if time.time() > deadline:
            sys.exit(f"자리 {pages}개가 안 됨: {st}")
        time.sleep(0.05)
    r = ch.shot(out)
    print(json.dumps({"png": out, "size": [r["width"], r["height"]], "mode": st["mode"], "spread": st["spread"],
                      "rects": st["rects"], "position": st["position"], "file": st["file"]}, ensure_ascii=False))


def toon(port, token_file, path, out, nexts, zooms, min_pages):
    """웹툰 증거: 시작 때 설정으로 켠 웹툰에서 `path`를 열고 `nav.next`를 `nexts`번(다음 장 맨 위로), `view.zoom_out`을 `zooms`번
    (폭 배율 한 단계 줄임) 누른 뒤, 그려질 장이 `min_pages`장 이상이 될 때까지 기다려 화면을 저장한다."""
    ch = Channel(port, token_file)
    r = ch.call({"cmd": "file.open", "arg": path})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    ch.settle(None)
    for cmd, n in (("nav.next", nexts), ("view.zoom_out", zooms)):
        for _ in range(int(n)):
            r = ch.call({"cmd": cmd})
            if not r.get("ok"):
                sys.exit(f"{cmd} 거부: {r}")
            ch.settle(None)
    deadline = time.time() + 30
    while True:
        st = ch.settle(None)
        if st["mode"] == "Webtoon" and len(st["rects"]) >= int(min_pages):
            break
        if time.time() > deadline:
            sys.exit(f"웹툰 장 {min_pages}개 이상이 안 됨: {st}")
        time.sleep(0.05)
    r = ch.shot(out)
    print(json.dumps({"png": out, "size": [r["width"], r["height"]], "mode": st["mode"], "rects": st["rects"],
                      "webtoon": st.get("webtoon"), "position": st["position"], "file": st["file"]}, ensure_ascii=False))


def thumbs(port, token_file, path, out, mode):
    """썸네일 증거(M6b): `path`를 열고 패널(띠 또는 `--picker`로 연 선택창)이 `mode` 상태가 될 때까지 기다려 화면을 저장한다.
    `filled`: 열린 패널의 보이는 칸이 모두 준비·실패로 끝남. `mixed`: 준비된 칸·만드는 중인 칸·실패 칸이 한 화면에 함께 있다."""
    ch = Channel(port, token_file)
    r = ch.call({"cmd": "file.open", "arg": path})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    deadline = time.time() + 60
    while True:
        st = ch.call({"cmd": "state"})["state"]
        t = st["thumbs"]
        ok = (t["open"] and t["visible"][1] > t["visible"][0] and t["loading"] == 0 and t["ready"] > 0) if mode == "filled" else (
            t["open"] and t["ready"] > 0 and t["loading"] > 0 and t["failed"] > 0)
        if ok and not st["loading"]:
            break
        if time.time() > deadline:
            sys.exit(f"썸네일 상태가 안 됨({mode}): {t}")
        time.sleep(0.03 if mode == "mixed" else 0.1)
    r = ch.shot(out, delay=0.4 if mode == "filled" else 0.0)
    st = ch.call({"cmd": "state"})["state"]
    print(json.dumps({"png": out, "size": [r["width"], r["height"]], "mode": st["mode"], "thumbs": st["thumbs"],
                      "position": st["position"], "file": st["file"]}, ensure_ascii=False))


def meta(port, token_file, path, out, files, mode):
    """사진 정보 증거(M7): `path`를 열고, 정보 요약(`mode`=summary) 또는 정보 창(`mode`=window; 앱을 `--meta-tab`으로 띄웠다)이
    떠서 `files`개 파일의 메타가 모두 읽힐(ready 또는 failed) 때까지 기다린 뒤 화면을 저장하고 state의 meta를 출력한다."""
    ch = Channel(port, token_file)
    r = ch.call({"cmd": "file.open", "arg": path})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    deadline = time.time() + 30
    while True:
        st = ch.settle(None)
        m = st["meta"]
        shown = m["open"] if mode == "window" else m["summary"]
        done = all(f["state"] == "ready" or f["state"].startswith("failed") for f in m["files"])
        if shown and len(m["files"]) == int(files) and done:
            break
        if time.time() > deadline:
            sys.exit(f"정보가 안 뜸: {m} rects={st.get('rects')} mode={st.get('mode')} pos={st.get('position')}")
        time.sleep(0.05)
    time.sleep(0.6)  # 창 크기가 잡히고 글자가 한 프레임 이상 그려지게 한다.
    r = ch.shot(out)
    print(json.dumps({"png": out, "size": [r["width"], r["height"]], "meta": m}, ensure_ascii=False))


def files(port, token_file, path, out, window):
    """파일 관리 증거(M8b): `path`를 열고(앱은 `--ui <창>`으로 떴다) `state.files.window`가 `window`가 될 때까지 기다린 뒤
    화면을 저장하고 state의 files를 출력한다. `none`은 창이 없는 경우(알림 배너)다."""
    ch = Channel(port, token_file)
    r = ch.call({"cmd": "file.open", "arg": path})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    deadline = time.time() + 30
    while True:
        st = ch.settle(None)
        f = st["files"]
        if f["window"] == window and (window != "none" or st["notice"]):
            break
        if time.time() > deadline:
            sys.exit(f"창이 안 뜸: {f} notice={st.get('notice')}")
        time.sleep(0.05)
    time.sleep(0.6)  # 창 크기가 잡히고 글자가 한 프레임 이상 그려지게 한다.
    r = ch.shot(out)
    print(json.dumps({"png": out, "size": [r["width"], r["height"]], "files": f, "notice": st["notice"]}, ensure_ascii=False))


def convert(port, token_file, path, out, mode, work):
    """일괄 변환 증거(M13b): `path`를 열고(앱은 `--ui convert`로 떴다) 대화상자가 열리면 `mode`에 맞는 상태까지 몬 뒤 찍는다.
    options = 기본 옵션 화면. result = WebP·긴 변 640·이름 뒤 `_web`으로 `<작업>/out`에 변환(미리 둔 같은 이름 파일은 건너뜀,
    깨진 파일은 실패 줄) 끝난 결과. running = GIF로 큰 그림들을 변환하는 도중(진행 막대) 뒤 취소해 결과까지 기다린다."""
    ch = Channel(port, token_file)
    r = ch.call({"cmd": "file.open", "arg": path})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    deadline = time.time() + 30

    def wait(pred, what, limit=60):
        end = time.time() + limit
        while True:
            st = ch.call({"cmd": "state"})["state"]
            if pred(st["convert"]):
                return st["convert"]
            if time.time() > end:
                sys.exit(f"시간 초과({what}): {st['convert']}")
            time.sleep(0.05)

    wait(lambda c: c["open"] and c["inputs"] >= 1, "대화상자 열림")
    ch.settle(None)
    out_dir = os.path.join(work, "out")

    def setv(lines):
        r = ch.call({"cmd": "convert.set", "arg": lines})
        if not r.get("ok"):
            sys.exit(f"칸 채우기 거부: {r}")

    if mode == "options":
        time.sleep(0.8)
        r = ch.shot(out)
        print(json.dumps({"png": out, "size": [r["width"], r["height"]], "convert": wait(lambda c: True, "state")}, ensure_ascii=False))
        return
    if mode == "result":
        os.makedirs(out_dir, exist_ok=True)
        with open(os.path.join(out_dir, "photo_web.webp"), "wb") as f:
            f.write(b"existing file: must stay untouched")
        setv(f"format=webp\nresize=max:640\nsuffix=_web\nout={out_dir}")
        ch.call({"cmd": "convert.start"})
        c = wait(lambda c: c["phase"] == "done", "변환 끝")
        time.sleep(0.8)
        r = ch.shot(out)
        print(json.dumps({"png": out, "size": [r["width"], r["height"]], "convert": c}, ensure_ascii=False))
        return
    if mode == "running":
        setv(f"format=gif\nout={out_dir}")
        ch.call({"cmd": "convert.start"})
        c = wait(lambda c: c["phase"] == "running" and c["progress"][0] >= 1, "진행 중", 120)
        time.sleep(0.3)
        r = ch.shot(out)
        shot_state = ch.call({"cmd": "state"})["state"]["convert"]
        ch.call({"cmd": "convert.cancel"})
        end = wait(lambda c: c["phase"] == "done", "취소 끝", 120)
        left = [n for n in os.listdir(out_dir) if n.startswith(".tailview-tmp")]
        print(json.dumps({"png": out, "size": [r["width"], r["height"]], "while_running": shot_state, "after_cancel": end, "temp_files_left": left}, ensure_ascii=False))
        return
    sys.exit(__doc__)


def show(port, token_file, out, mode, seconds):
    ch = Channel(port, token_file)
    deadline = time.time() + 30
    while True:
        st = ch.call({"cmd": "state"})["state"]
        sl = st["slideshow"]
        if sl["state"] == "playing" and st["has_image"] and st["position"] and st["position"][1] >= 2:
            break
        if time.time() > deadline:
            sys.exit(f"슬라이드쇼가 시작되지 않음: {st}")
        time.sleep(0.05)
    if mode == "kiosk":
        # 허용 목록 밖의 명령은 제어 채널에서도 거부된다.
        for cmd in ({"cmd": "file.open", "arg": "/etc/hosts"}, {"cmd": "view.zoom_in"}, {"cmd": "file.close"}):
            r = ch.call(cmd)
            print(json.dumps({"cmd": cmd["cmd"], "reply": r}, ensure_ascii=False))
            if r.get("ok"):
                sys.exit(f"키오스크가 {cmd}를 막지 않음")
    time.sleep(float(seconds))
    r = ch.shot(out, delay=0.2)
    st = ch.call({"cmd": "state"})["state"]
    print(json.dumps({"png": out, "size": [r["width"], r["height"]], "slideshow": st["slideshow"], "file": st["file"]}, ensure_ascii=False))


def main():
    if len(sys.argv) == 7 and sys.argv[1] == "show":
        return show(*sys.argv[2:7])
    if len(sys.argv) == 8 and sys.argv[1] == "convert":
        return convert(*sys.argv[2:8])
    if len(sys.argv) == 7 and sys.argv[1] == "files":
        return files(*sys.argv[2:7])
    if len(sys.argv) == 8 and sys.argv[1] == "meta":
        return meta(*sys.argv[2:8])
    if len(sys.argv) == 9 and sys.argv[1] == "toon":
        return toon(*sys.argv[2:9])
    if len(sys.argv) == 8 and sys.argv[1] == "book":
        return book(*sys.argv[2:8])
    if len(sys.argv) == 7 and sys.argv[1] == "thumbs":
        return thumbs(*sys.argv[2:7])
    if len(sys.argv) == 6 and sys.argv[1] == "flow":
        return flow(*sys.argv[2:6])
    if len(sys.argv) != 6 or sys.argv[1] != "shot":
        sys.exit(__doc__)
    _, _, port, token_file, image, out = sys.argv
    with open(token_file, encoding="ascii") as f:
        token = f.read().strip()
    sock = socket.create_connection(("127.0.0.1", int(port)), timeout=30)
    reader = sock.makefile("rb")

    def send(line):
        sock.sendall(line.encode() + b"\n")

    def call(obj):
        send(json.dumps(obj))
        reply = reader.readline()
        if not reply:
            sys.exit("연결이 닫힘")
        return json.loads(reply)

    send("auth " + token)
    if not json.loads(reader.readline()).get("ok"):
        sys.exit("인증 실패")
    r = call({"cmd": "file.open", "arg": image})
    if not r.get("ok"):
        sys.exit(f"열기 거부: {r}")
    deadline = time.time() + 30
    while True:
        st = call({"cmd": "state"})["state"]
        if not st["loading"] and (st["has_image"] or st["error"]):
            break
        if time.time() > deadline:
            sys.exit("디코드 시간 초과")
        time.sleep(0.05)
    time.sleep(0.5)  # 화면에 한 프레임 이상 그려지게 한다.
    r = call({"cmd": "screenshot"})
    if not r.get("ok"):
        sys.exit(f"스크린샷 실패: {r}")
    with open(out, "wb") as f:
        f.write(base64.b64decode(r["png_base64"]))
    print(json.dumps({"state": st, "png": out, "width": r["width"], "height": r["height"]}, ensure_ascii=False))


main()
