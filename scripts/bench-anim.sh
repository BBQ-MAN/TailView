#!/usr/bin/env bash
# 애니메이션 재생 중 프레임 전환 간격 표본: release+control 앱에 `anim-60x40ms.gif`(60프레임, 선언 40 ms)를 열고
# `scripts/bench-anim.py`가 제어 채널 `state`로 프레임 전환 시각을 모은다. 앱 CPU 사용률(ps)도 함께 적는다.
# 입력은 `cargo run --release -p tailview-core --example bench_fixtures -- anim`. 사용: scripts/bench-anim.sh [초=12]
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# 사용자 설정(~/Library/Application Support/tailview 등)을 읽지도 쓰지도 않게 실행마다 새 설정 폴더를 쓴다(target/ 아래, 지우지 않는다).
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
CONTROL_TARGET="$ROOT/target/control"
SECS="${1:-12}"
(cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
BIN="$CONTROL_TARGET/release/tailview"
GIF="$ROOT/target/bench-fixtures/anim-60x40ms.gif"
[ -f "$GIF" ] || { echo "입력이 없다: cargo run --release -p tailview-core --example bench_fixtures -- anim" >&2; exit 1; }
LOG="$(mktemp -t tailview-anim)"
TAILVIEW_LANG=ko "$BIN" --control 2>"$LOG" &
APP=$!
cleanup() { kill "$APP" 2>/dev/null; wait "$APP" 2>/dev/null; rm -f "$LOG"; }
trap cleanup EXIT
LINE=""
for _ in $(seq 1 200); do
  LINE="$(grep -m1 '^tailview-control: port=' "$LOG" || true)"
  [ -n "$LINE" ] && break
  kill -0 "$APP" 2>/dev/null || { echo "앱이 먼저 끝남" >&2; exit 1; }
  sleep 0.1
done
[ -n "$LINE" ] || { echo "제어 채널 안내 줄이 없음" >&2; exit 1; }
PORT="$(echo "$LINE" | sed -E 's/.*port=([0-9]+).*/\1/')"
TOKEN_FILE="$(echo "$LINE" | sed -E 's/.*token-file=(.*)$/\1/')"
echo "부하(시작): $(uptime | sed -E 's/.*load averages?: //')" >&2
python3 -I "$ROOT/scripts/bench-anim.py" "$PORT" "$TOKEN_FILE" "$GIF" 40 "$SECS"
echo "앱 CPU%(ps, 수명 평균): $(ps -o %cpu= -p "$APP" | tr -d ' ')  RSS MiB: $(( $(ps -o rss= -p "$APP" | tr -d ' ') / 1024 ))"
echo "부하(끝): $(uptime | sed -E 's/.*load averages?: //')" >&2
