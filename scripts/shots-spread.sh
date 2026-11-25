#!/usr/bin/env bash
# 두 쪽 보기 스크린샷 증거(M4b): 앱을 --control로 띄워 세로로 긴 6장짜리 책(폴더·CBZ)을 두 쪽 보기로 열고 화면을 저장한다.
# 두 쪽 보기 옵션은 원격 명령이 아니므로(D-43 기본) 실행마다 새 설정 폴더(TAILVIEW_SETTINGS_DIR)의 settings.txt에 미리 적는다.
# 사용: scripts/shots-spread.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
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
FIX="$ROOT/target/book-fixtures"
python3 -I "$ROOT/scripts/make_book_fixtures.py" "$FIX" >&2 || exit 1
mkdir -p "$OUT"
# 시나리오: 이름 | 설정(두 쪽 보기·오른쪽→왼쪽·표지 따로) | 열 것 | 다음 횟수 | 기대 자리 수
run() {
  local name="$1" spread_rtl="$2" cover="$3" path="$4" nexts="$5" pages="$6"
  local dir log line port token_file app
  dir="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
  printf 'version = 1\nspread = true\nspread_rtl = %s\nspread_cover_alone = %s\n' "$spread_rtl" "$cover" > "$dir/settings.txt"
  log="$ROOT/target/shots-spread.log"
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
  python3 -I "$ROOT/scripts/control_client.py" book "$port" "$token_file" "$path" "$OUT/$name.png" "$nexts" "$pages"
  local rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-spread-ltr false false "$FIX/book/page-1.png" 0 2 || exit 1
run 02-spread-rtl true false "$FIX/book/page-1.png" 0 2 || exit 1
run 03-spread-cover-alone-first false true "$FIX/book/page-1.png" 0 1 || exit 1
run 04-spread-cover-alone-second false true "$FIX/book/page-1.png" 1 2 || exit 1
run 05-spread-cbz false false "$FIX/book.cbz" 1 2 || exit 1
echo "완료: $OUT"
