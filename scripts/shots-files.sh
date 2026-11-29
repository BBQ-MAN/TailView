#!/usr/bin/env bash
# 파일 관리 스크린샷 증거(M8b): 코드로 만든 샘플(make_shot_fixtures.py)을 임시 폴더에 복사해 앱(--control)으로 열고, 시작 인자
# `--ui <창>`이 연 창을 찍는다. 파일을 바꾸는 창은 원격 명령이 아니므로(D-43) 시작 인자로만 연다. 설정·북마크는 실행마다 새
# 설정 폴더(TAILVIEW_SETTINGS_DIR)에 미리 적는다(사용자 설정을 읽지도 쓰지도 않는다).
# 사용: scripts/shots-files.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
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
FIX="$ROOT/target/shot-fixtures"
python3 -I "$ROOT/scripts/make_shot_fixtures.py" "$FIX" >&2 || exit 1
WORK="$(mktemp -d "$ROOT/target/files-shots-XXXXXX")"
cp "$FIX"/*.png "$WORK"/
LIB="$WORK/library-2"; mkdir -p "$LIB"
mkdir -p "$OUT"
# 시나리오: 이름 | --ui 값 | 기대 창(state.files.window) | 설정 줄(추가)
run() {
  local name="$1" ui="$2" window="$3" extra="$4"
  local dir log line port token_file app
  dir="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
  printf 'version = 1\n%b' "$extra" > "$dir/settings.txt"
  printf '# tailview bookmarks\nversion = 1\nb = 1700000300\t%s/사진 10.png\t-\t사진 10.png\nb = 1700000200\t%s/photo.png\t-\tphoto.png\nb = 1700000100\t%s/img2.png\t-\timg2.png\n' "$WORK" "$WORK" "$WORK" > "$dir/bookmarks.txt"
  log="$ROOT/target/shots-files.log"
  TAILVIEW_SETTINGS_DIR="$dir" TAILVIEW_LANG="${TAILVIEW_LANG:-ko}" "$BIN" --control --ui "$ui" 2>"$log" &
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
  python3 -I "$ROOT/scripts/control_client.py" files "$port" "$token_file" "$WORK/photo.png" "$OUT/$name.png" "$window"
  local rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-rename "rename" rename "" || exit 1
run 02-delete-permanent "delete" delete_permanent "" || exit 1
run 03-bookmarks "bookmarks" bookmarks "" || exit 1
run 04-library-and-editors "settings" settings "library_2 = $LIB\nlibrary_mode = move\neditor = 그림판 대용\t$BIN\t{file}\n" || exit 1
run 05-error-library-unusable "error" none "library_1 = /no/such/tailview-library\n" || exit 1
echo "완료: $OUT"
