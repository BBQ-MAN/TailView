#!/usr/bin/env bash
# 슬라이드쇼·키오스크 스크린샷 증거(M14): 코드로 만든 샘플 6장(make_shot_fixtures.py)을 target/eval-tmp 아래에 두고 앱(--control)을
# `--slideshow --interval 10`(진행 막대가 차오르는 중)과 `--kiosk --interval 10`(전체 화면·컨트롤 없음)으로 띄워 한 장씩 찍는다.
# 설정은 실행마다 새 폴더(TAILVIEW_SETTINGS_DIR)를 쓴다. 키오스크는 전체 화면이 되므로 찍는 몇 초 동안 화면을 가린다.
# 사용: scripts/shots-slideshow.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
set -uo pipefail
[ $# -eq 1 ] || { echo "사용: $0 <출력 폴더>" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
CONTROL_TARGET="$ROOT/target/control"
OUT="$1"
BIN="${TAILVIEW_BIN:-$CONTROL_TARGET/release/tailview}"
if [ -z "${TAILVIEW_BIN:-}" ]; then
  (cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
fi
mkdir -p "$ROOT/target/eval-tmp" "$OUT"
BASE="$(mktemp -d "$ROOT/target/eval-tmp/show-shots-XXXXXX")"
trap 'rm -rf "$BASE"' EXIT
mkdir -p "$BASE/in"
python3 -I "$ROOT/scripts/make_shot_fixtures.py" "$BASE/in" || exit 1
run() {
  local name="$1" mode="$2" seconds="$3" flag="$4" dir log line port token_file app rc
  dir="$(mktemp -d "$BASE/settings-XXXXXX")"
  printf 'version = 1\n' > "$dir/settings.txt"
  log="$BASE/$name.log"
  TAILVIEW_SETTINGS_DIR="$dir" TAILVIEW_KEEP_AWAKE=0 TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control "$flag" --interval 10 "$BASE/in" 2>"$log" &
  app=$!
  line=""
  for _ in $(seq 1 200); do
    line="$(grep -m1 '^tailview-control: port=' "$log" || true)"
    [ -n "$line" ] && break
    kill -0 "$app" 2>/dev/null || { echo "앱이 먼저 끝남:" >&2; cat "$log" >&2; return 1; }
    sleep 0.1
  done
  [ -n "$line" ] || { echo "제어 채널 안내 줄이 없음" >&2; kill "$app" 2>/dev/null; return 1; }
  port="$(echo "$line" | sed -E 's/.*port=([0-9]+).*/\1/')"
  token_file="$(echo "$line" | sed -E 's/.*token-file=(.*)$/\1/')"
  python3 -I "$ROOT/scripts/control_client.py" show "$port" "$token_file" "$OUT/$name.png" "$mode" "$seconds"
  rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-playing playing 4 --slideshow || exit 1
run 02-kiosk kiosk 2 --kiosk || exit 1
echo "완료: $OUT"
