#!/usr/bin/env bash
# 폴더 탐색 스크린샷 증거(M2): 앱을 --control로 띄워 폴더의 이미지를 열고 다음·이전·처음·끝으로 넘기며
# state와 스크린샷을 저장한다. 입력은 scripts/make_shot_fixtures.py가 코드로 만든다(한글 이름 `사진 10.png` 포함).
# 사용: scripts/shots-flow.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
set -uo pipefail
[ $# -eq 1 ] || { echo "사용: $0 <출력 폴더>" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# 사용자 설정(~/Library/Application Support/tailview 등)을 읽지도 쓰지도 않게 실행마다 새 설정 폴더를 쓴다(target/ 아래, 지우지 않는다).
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
CONTROL_TARGET="$ROOT/target/control"
OUT="$1"
BIN="${TAILVIEW_BIN:-$CONTROL_TARGET/release/tailview}"
if [ -z "${TAILVIEW_BIN:-}" ]; then
  (cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
fi
FIX="$ROOT/target/shot-fixtures"
python3 -I "$ROOT/scripts/make_shot_fixtures.py" "$FIX" >&2 || exit 1
LOG="$ROOT/target/shots-flow.log"
TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control 2>"$LOG" &
APP=$!
trap 'kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null' EXIT
LINE=""
for _ in $(seq 1 200); do
  LINE="$(grep -m1 '^tailview-control: port=' "$LOG" || true)"
  [ -n "$LINE" ] && break
  kill -0 "$APP" 2>/dev/null || { echo "앱이 먼저 끝남:" >&2; cat "$LOG" >&2; exit 1; }
  sleep 0.1
done
[ -n "$LINE" ] || { echo "제어 채널 안내 줄이 없음" >&2; exit 1; }
PORT="$(echo "$LINE" | sed -E 's/.*port=([0-9]+).*/\1/')"
TOKEN_FILE="$(echo "$LINE" | sed -E 's/.*token-file=(.*)$/\1/')"
python3 -I "$ROOT/scripts/control_client.py" flow "$PORT" "$TOKEN_FILE" "$FIX" "$OUT"
