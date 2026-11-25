#!/usr/bin/env bash
# 스크린샷 증거: 앱을 --control로 띄워 이미지를 열고 제어 채널 `screenshot`으로 PNG를 저장한다.
# macOS 화면 녹화 권한이 필요 없다(`screencapture`를 쓰지 않는다). 사용: scripts/shot.sh <이미지> <출력.png>
# 환경변수: TAILVIEW_LANG=ko|en (기본 ko), TAILVIEW_BIN(기본 target/control/release/tailview).
set -uo pipefail
[ $# -eq 2 ] || { echo "사용: $0 <이미지> <출력.png>" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# 사용자 설정(~/Library/Application Support/tailview 등)을 읽지도 쓰지도 않게 실행마다 새 설정 폴더를 쓴다(target/ 아래, 지우지 않는다).
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
# control 기능 빌드는 배포용 target/release와 섞이지 않게 target/control에 따로 둔다(verify.sh nocontrol이 release를 검사).
CONTROL_TARGET="$ROOT/target/control"
IMAGE="$1"; OUT="$2"
BIN="${TAILVIEW_BIN:-$CONTROL_TARGET/release/tailview}"
if [ -z "${TAILVIEW_BIN:-}" ]; then
  (cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
fi
mkdir -p "$(dirname "$OUT")"
LOG="$(mktemp -t tailview-shot)"
TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control 2>"$LOG" &
APP=$!
cleanup() { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; [ -n "${TOKEN_FILE:-}" ] && rm -f "$TOKEN_FILE"; rm -f "$LOG"; }
trap cleanup EXIT
# 앱이 stderr 한 줄로 포트와 토큰 파일 경로를 알린다.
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
python3 -I "$ROOT/scripts/control_client.py" shot "$PORT" "$TOKEN_FILE" "$IMAGE" "$OUT"
