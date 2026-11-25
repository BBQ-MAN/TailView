#!/usr/bin/env bash
# 사진 정보 스크린샷 증거(M7): 코드로 만든 샘플(EXIF·GPS·XMP·A1111/ComfyUI/NovelAI 텍스트 청크·손상)을 앱(--control)으로 열어
# 요약(X)·정보 창(Shift+X)의 화면을 저장한다. 정보 창·요약은 원격 명령이 아니므로(D-43 기본) 요약은 실행마다 새 설정 폴더
# (TAILVIEW_SETTINGS_DIR)의 settings.txt에 미리 적고, 정보 창은 시작 인자 `--meta-tab <exif|xmp|prompt>`로 연다.
# 사용: scripts/shots-meta.sh <출력 폴더>   환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN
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
FIX="$ROOT/target/meta-fixtures"
(cd "$ROOT" && cargo run --locked --release -q -p tailview-core --example meta_fixtures -- gen "$FIX") >&2 || exit 1
mkdir -p "$OUT"
# 시나리오: 이름 | 설정 줄(추가) | 앱 인자 | 열 것 | 파일 수 | summary·window
run() {
  local name="$1" extra="$2" appargs="$3" path="$4" files="$5" mode="$6"
  local dir log line port token_file app
  dir="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
  printf 'version = 1\n%b' "$extra" > "$dir/settings.txt"
  log="$ROOT/target/shots-meta.log"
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
  python3 -I "$ROOT/scripts/control_client.py" meta "$port" "$token_file" "$path" "$OUT/$name.png" "$files" "$mode"
  local rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-summary-exif 'meta_summary = true\n' "" "$FIX/exif-camera.jpg" 1 summary || exit 1
run 02-window-exif-gps-thumbnail "" "--meta-tab exif" "$FIX/gps-seoul.jpg" 1 window || exit 1
run 03-window-prompt-a1111 "" "--meta-tab prompt" "$FIX/sd-a1111.png" 1 window || exit 1
run 04-window-prompt-comfyui "" "--meta-tab prompt" "$FIX/comfy.png" 1 window || exit 1
run 05-window-xmp "" "--meta-tab xmp" "$FIX/xmp.jpg" 1 window || exit 1
run 06-window-spread-two-files 'spread = true\n' "--meta-tab exif" "$FIX/pair/a.jpg" 2 window || exit 1
run 07-window-broken-exif "" "--meta-tab exif" "$FIX/broken-exif.jpg" 1 window || exit 1
run 08-window-long-korean "" "--meta-tab exif" "$FIX/long-korean.jpg" 1 window || exit 1
echo "완료: $OUT"
