#!/usr/bin/env bash
# 웹툰 스크린샷 증거(M5b): 앱을 --control로 띄워 12장짜리 웹툰(폴더·CBZ)을 웹툰 모드로 열고 화면을 저장한다.
# 웹툰 옵션·간격·폭 배율은 원격 명령이 아니므로(D-43·D-63) 실행마다 새 설정 폴더(TAILVIEW_SETTINGS_DIR)의 settings.txt에 미리 적는다. 스크롤 명령도 원격 불가라 `nav.next`(다음 장 맨 위로)와 `view.zoom_out`(폭 배율 한 단계)으로 장 경계가 보이게 한다.
# 사용: scripts/shots-webtoon.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
set -uo pipefail
[ $# -eq 1 ] || { echo "사용: $0 <출력 폴더>" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
mkdir -p "$ROOT/target"
CONTROL_TARGET="$ROOT/target/control"
OUT="$1"
BIN="${TAILVIEW_BIN:-$CONTROL_TARGET/release/tailview}"
if [ -z "${TAILVIEW_BIN:-}" ]; then
  (cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
fi
FIX="$ROOT/target/webtoon-fixtures"
python3 -I "$ROOT/scripts/make_webtoon_fixtures.py" "$FIX" >&2 || exit 1
mkdir -p "$OUT"
# 시나리오: 이름 | 설정 줄(gap·width) | 열 것 | 다음 횟수 | 폭 줄임 횟수 | 기대 장 수(이상)
run() {
  local name="$1" extra="$2" path="$3" nexts="$4" zooms="$5" pages="$6"
  local dir log line port token_file app
  dir="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
  printf 'version = 1\nwebtoon = true\n%b' "$extra" > "$dir/settings.txt"
  log="$ROOT/target/shots-webtoon.log"
  TAILVIEW_SETTINGS_DIR="$dir" TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control 2>"$log" &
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
  python3 -I "$ROOT/scripts/control_client.py" toon "$port" "$token_file" "$path" "$OUT/$name.png" "$nexts" "$zooms" "$pages"
  local rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-first-screen "" "$FIX/toon/p01.png" 0 0 1 || exit 1
run 02-mid-scroll-boundaries "webtoon_width = 50\n" "$FIX/toon/p01.png" 1 0 2 || exit 1
run 03-large-gap "webtoon_width = 50\nwebtoon_gap = 128\n" "$FIX/toon/p01.png" 0 0 2 || exit 1
run 04-width-changed-by-zoom-out "" "$FIX/toon/p01.png" 1 3 2 || exit 1
run 05-cbz "webtoon_width = 50\n" "$FIX/toon.cbz" 1 0 2 || exit 1
echo "완료: $OUT"
