#!/usr/bin/env bash
# 썸네일 스크린샷 증거(M6b): 앱을 --control로 띄워 1000장 폴더의 썸네일 띠·선택창 격자, 두 쪽·웹툰과의 공존, "만드는 중"·실패 칸을 저장한다.
# 띠·두 쪽·웹툰 옵션은 원격 명령이 아니므로(D-43) 실행마다 새 설정 폴더(TAILVIEW_SETTINGS_DIR)의 settings.txt에 미리 적고,
# 선택창은 `--picker`(폴더 목록이 갖춰지면 연다)로 연다. 썸네일 디스크 캐시는 그 설정 폴더 아래에 생긴다(실행마다 비어 있다).
# 사용: scripts/shots-thumbs.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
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
FIX="$ROOT/target/thumbs-fixtures"
[ -f "$ROOT/target/bench-fixtures/24mp.jpg" ] || (cd "$ROOT" && cargo run --locked --release -p tailview-core --example bench_fixtures -- gen) >&2 || exit 1
python3 -I "$ROOT/scripts/make_thumbs_fixtures.py" "$FIX" "$ROOT/target/bench-fixtures/24mp.jpg" >&2 || exit 1
python3 -I "$ROOT/scripts/make_book_fixtures.py" "$ROOT/target/book-fixtures" >&2 || exit 1
python3 -I "$ROOT/scripts/make_webtoon_fixtures.py" "$ROOT/target/webtoon-fixtures" >&2 || exit 1
mkdir -p "$OUT"
# 시나리오: 이름 | 설정 줄 | 앱 인자 | 열 것 | 기다릴 상태(filled|mixed)
run() {
  local name="$1" extra="$2" appargs="$3" path="$4" mode="$5"
  local dir log line port token_file app
  dir="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
  printf 'version = 1\n%b' "$extra" > "$dir/settings.txt"
  log="$ROOT/target/shots-thumbs.log"
  # shellcheck disable=SC2086
  TAILVIEW_SETTINGS_DIR="$dir" TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control $appargs 2>"$log" &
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
  python3 -I "$ROOT/scripts/control_client.py" thumbs "$port" "$token_file" "$path" "$OUT/$name.png" "$mode"
  local rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-strip-1000 "thumb_strip = true\n" "" "$FIX/many/p0500.png" filled || exit 1
run 02-picker-grid "" "--picker" "$FIX/many/p0500.png" filled || exit 1
run 03-spread-with-strip "spread = true\nthumb_strip = true\n" "" "$ROOT/target/book-fixtures/book/page-1.png" filled || exit 1
run 04-loading-and-failed-cells "thumb_strip = true\n" "" "$FIX/slow/s01.jpg" mixed || exit 1
run 05-webtoon-with-strip "webtoon = true\nwebtoon_width = 50\nthumb_strip = true\n" "" "$ROOT/target/webtoon-fixtures/toon/p01.png" filled || exit 1
echo "완료: $OUT"
