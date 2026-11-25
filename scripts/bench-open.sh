#!/usr/bin/env bash
# 종단 벤치(performance.md P1·P2·P6): release+control 빌드의 `--bench-open`/`--bench-empty`를 반복 실행한다.
# 입력은 `cargo run --release -p tailview-core --example bench_fixtures -- gen`이 만든 target/bench-fixtures/.
# 각 대상 N+1회 돌려 첫 1회는 버리고 중앙값·p95·최대를 낸다. 사용: scripts/bench-open.sh [반복수=10]
# 출력: performance.md 측정 기록 표에 붙일 마크다운 행들(+ 원본 JSON은 stderr). macOS 전용(/usr/bin/time -l).
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# 사용자 설정(~/Library/Application Support/tailview 등)을 읽지도 쓰지도 않게 실행마다 새 설정 폴더를 쓴다(target/ 아래, 지우지 않는다).
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
# control 기능 빌드는 배포용 target/release와 섞이지 않게 target/control에 따로 둔다(verify.sh nocontrol이 release를 검사).
CONTROL_TARGET="$ROOT/target/control"
N="${1:-10}"
(cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
BIN="$CONTROL_TARGET/release/tailview"
FIX="$ROOT/target/bench-fixtures"
[ -f "$FIX/24mp.jpg" ] && [ -f "$FIX/100mp.jpg" ] || { echo "벤치 입력이 없다: cargo run --release -p tailview-core --example bench_fixtures -- gen" >&2; exit 1; }
DATE="$(date +%F)"
MACHINE="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m), $(( $(sysctl -n hw.memsize) / 1073741824 )) GB"
export TAILVIEW_LANG=ko

# 한 번 실행해 JSON 한 줄을 stdout으로.
run() { "$BIN" "$@" 2>/dev/null | tail -1; }

# 열: 키 목록을 받아 중앙값·p95·최대를 행으로 낸다. 입력은 JSON 줄들(표준입력).
stats() { # $1=항목 이름 $2=JSON 키 $3=메모
  python3 -I -c '
import json, sys, statistics, math
name, key, memo, machine, date = sys.argv[1:6]
vals = [json.loads(l)[key] for l in sys.stdin if l.strip()]
vals = vals[1:]  # 첫 1회 버림
vals.sort()
p95 = vals[min(len(vals) - 1, math.ceil(0.95 * len(vals)) - 1)]
print(f"| {date} | {machine} | release+control | {name} | {statistics.median(vals):.0f} ms | {p95:.0f} ms | {memo} (n={len(vals)}, 최대 {vals[-1]:.0f} ms) |")
' "$1" "$2" "$3" "$MACHINE" "$DATE"
}

# 한 대상을 N+1회 돌린 JSON 줄들을 모아 키마다 행을 낸다(같은 실행에서 나온 값끼리 비교되도록).
measure() { # $1=대상 설명 $2...=인자 ; 키·항목 이름은 KEYS 배열("키|항목|메모")
  local label="$1"; shift
  local out="" i
  for i in $(seq 0 "$N"); do out+="$(run "$@")"$'\n'; done
  echo "$out" >&2
  local spec key name memo
  for spec in "${KEYS[@]}"; do
    IFS='|' read -r key name memo <<<"$spec"
    echo "$out" | stats "$name ($label)" "$key" "$memo"
  done
}

rss() { # $1=이름 $2...=인자: /usr/bin/time -l 최대 상주 메모리(MiB)
  local name="$1"; shift
  local err; err="$(/usr/bin/time -l "$BIN" "$@" 2>&1 >/dev/null | grep 'maximum resident set size' | awk '{print $1}')"
  echo "| $DATE | $MACHINE | release+control | $name | $(( err / 1048576 )) MiB | - | 최대 RSS 1회, GPU 텍스처 포함 |"
}

KEYS=("first_frame_ms|P2 빈 창 → 첫 프레임|main 시작 기준, 두 번째 UI 패스 시작(그리기 아님)")
measure "빈 창" --bench-empty
KEYS=("first_image_frame_ms|P1 열기 → 첫 표시|main 시작 기준, 창 생성과 디코드 병행, 캡처 렌더 강제" "decode_done_ms|P1 디코드 완료|main 시작 기준")
measure "24 MP JPEG" --bench-open "$FIX/24mp.jpg"
measure "100 MP JPEG" --bench-open "$FIX/100mp.jpg"
rss "P6 빈 창" --bench-empty
rss "P6 24 MP JPEG 연 뒤" --bench-open "$FIX/24mp.jpg"
rss "P6 100 MP JPEG 연 뒤" --bench-open "$FIX/100mp.jpg"
