#!/usr/bin/env bash
# 보기 처리 스크린샷 증거(M11): 설정 파일에 값을 미리 적고(`remember_adjust`) 앱(--control)으로 이미지를 열어 화면을 저장한다.
# 보기 처리 창은 원격 명령이 아니므로 시작 인자 `--ui adjust`로 연다. 사용: scripts/shots-adjust.sh <그림 폴더> <출력 폴더>
# (그림 폴더에 photo.png·tiny.png가 있어야 한다.) 환경변수: TAILVIEW_LANG=ko|en(기본 ko), TAILVIEW_BIN.
set -uo pipefail
[ $# -eq 2 ] || { echo "사용: $0 <그림 폴더> <출력 폴더>" >&2; exit 2; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
mkdir -p "$ROOT/target"
CONTROL_TARGET="$ROOT/target/control"
FIX="$1"; OUT="$2"
BIN="${TAILVIEW_BIN:-$CONTROL_TARGET/release/tailview}"
if [ -z "${TAILVIEW_BIN:-}" ]; then
  (cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
fi
mkdir -p "$OUT"
run() {
  local name="$1" extra="$2" appargs="$3" path="$4"
  local dir log line port token_file app
  dir="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
  printf 'version = 1\n%b' "$extra" > "$dir/settings.txt"
  log="$ROOT/target/shots-adjust.log"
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
  python3 -I "$ROOT/scripts/control_client.py" shot "$port" "$token_file" "$path" "$OUT/$name.png"
  local rc=$?
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
  rm -f "$token_file"
  return $rc
}
run 01-original "" "" "$FIX/photo.png" || exit 1
run 02-adjusted-with-window 'remember_adjust = true\nadjust_sepia = true\nadjust_contrast = 20\nadjust_brightness = 10\nalpha_mode = checker\n' "--ui adjust" "$FIX/photo.png" || exit 1
run 03-nearest-zoom-invert 'stretch_small = true\nupscale = nearest\nremember_adjust = true\nadjust_invert = true\n' "" "$FIX/tiny.png" || exit 1
echo "완료: $OUT"
