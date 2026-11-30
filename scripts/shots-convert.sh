#!/usr/bin/env bash
# 일괄 변환 대화상자 스크린샷 증거(M13b): 코드로 만든 샘플(make_convert_fixtures.py)을 target/eval-tmp 아래에 두고 앱(--control)을
# `--ui convert`로 띄워 옵션 화면·결과 화면·진행 중 화면을 찍는다. 설정은 실행마다 새 폴더(TAILVIEW_SETTINGS_DIR)를 쓴다.
# 사용: scripts/shots-convert.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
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
BASE="$(mktemp -d "$ROOT/target/eval-tmp/convert-shots-XXXXXX")"
trap 'rm -rf "$BASE"' EXIT
run() {
  local name="$1" mode="$2" work first dir log line port token_file app rc
  work="$BASE/$name"; mkdir -p "$work/in"
  python3 -I "$ROOT/scripts/make_convert_fixtures.py" "$work/in" "$mode" || return 1
  first="$(ls "$work/in" | head -1)"
  dir="$(mktemp -d "$BASE/settings-XXXXXX")"
  printf 'version = 1\n' > "$dir/settings.txt"
  log="$BASE/$name.log"
  TAILVIEW_SETTINGS_DIR="$dir" TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control --ui convert 2>"$log" &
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
  python3 -I "$ROOT/scripts/control_client.py" convert "$port" "$token_file" "$work/in/$first" "$OUT/$name.png" "$mode" "$work"
  rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-options options || exit 1
run 02-result result || exit 1
run 03-running running || exit 1
echo "완료: $OUT"
