#!/usr/bin/env bash
# 웹툰 연속 스크롤 벤치(performance.md P9): release+control 빌드의 `--bench-scroll`을 N+1회 돌린다(첫 1회 버림).
# 입력: `cargo run --release -p tailview-core --example bench_fixtures -- webtoon`이 만든 target/bench-fixtures/webtoon-1000
#       (폭 800 · 높이 3600~4400 JPEG 1000장). 초당 3000 논리 px(`--speed`)로 `--seconds`초 스크롤한다.
# 각 실행을 `/usr/bin/time -l`로 감싸 최대 RSS·peak memory footprint를 함께 잰다(JSON의 예산 최대 합계와 나란히 적는다).
# 사용: scripts/bench-scroll.sh [반복수=5] [스크롤 초=20]    macOS 전용. 출력: performance.md 측정 기록 표에 붙일 마크다운 행들.
# 창이 합성기에 안 그려지는 세션이면 앱이 캡처 렌더를 강제한다(JSON forced_captures). 그 값은 행 메모에 남는다.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
CONTROL_TARGET="$ROOT/target/control"
N="${1:-5}"
SECONDS_RUN="${2:-20}"
(cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
BIN="$CONTROL_TARGET/release/tailview"
FIX="$ROOT/target/bench-fixtures/webtoon-1000"
[ -d "$FIX" ] || { echo "벤치 입력이 없다: cargo run --release -p tailview-core --example bench_fixtures -- webtoon" >&2; exit 1; }
DATE="$(date +%F)"
MACHINE="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m), $(( $(sysctl -n hw.memsize) / 1073741824 )) GB"
export TAILVIEW_LANG=ko
TMP="$ROOT/target/bench-tmp"
mkdir -p "$TMP"
: >"$TMP/scroll.json"; : >"$TMP/scroll.rss"; : >"$TMP/scroll.fp"
LOAD_BEFORE="$(uptime | sed -E 's/.*load averages?: //')"
for i in $(seq 0 "$N"); do
  /usr/bin/time -l "$BIN" --bench-scroll "$FIX" --seconds "$SECONDS_RUN" --speed 3000 >"$TMP/scroll.out" 2>"$TMP/scroll.err"
  tail -1 "$TMP/scroll.out" >>"$TMP/scroll.json"
  rss="$(grep 'maximum resident set size' "$TMP/scroll.err" | awk '{print $1}')"
  echo "${rss:-0}" >>"$TMP/scroll.rss"
  fp="$(grep 'peak memory footprint' "$TMP/scroll.err" | awk '{print $1}')"
  echo "${fp:-0}" >>"$TMP/scroll.fp"
done
LOAD_AFTER="$(uptime | sed -E 's/.*load averages?: //')"
cat "$TMP/scroll.json" >&2
python3 -I - "$TMP/scroll.json" "$TMP/scroll.rss" "$TMP/scroll.fp" "$DATE" "$MACHINE" "$LOAD_BEFORE -> $LOAD_AFTER" "$SECONDS_RUN" <<'PY'
import json, math, statistics, sys
jpath, rpath, fpath, date, machine, load, secs = sys.argv[1:8]
runs = [json.loads(l) for l in open(jpath, encoding="utf-8") if l.strip()][1:]  # 첫 1회 버림
rss = [int(l) for l in open(rpath) if l.strip()][1:]
fp = [int(l) for l in open(fpath) if l.strip()][1:]
bad = [r.get("status") for r in runs if r.get("status") != "done"]
med = lambda k: statistics.median([r[k] for r in runs])
worst = lambda k: max(r[k] for r in runs)
forced = sum(r["forced_captures"] for r in runs)
frames = sum(r["frames"] for r in runs)
note = f"{len(runs)}회×{secs}초, 장 {runs[0]['pages']}개 중 통과 {med('pages_passed'):.0f}장/회, 강제 캡처 {forced}회/프레임 {frames}개, 부하 {load}"
if bad: note += f", 완주 못한 실행 {bad}"
print(f"| {date} | {machine} | release+control | P9 스크롤 프레임 작업 시간(draw CPU + 텍스처 올리기) | {med('work_median_ms'):.2f} ms | {med('work_p95_ms'):.2f} ms | 3000 px/s, 최대 {worst('work_max_ms'):.2f} ms, {note} |")
print(f"| {date} | {machine} | release+control | P9 스크롤 프레임 간격(UI 패스 시작 사이) | {med('frame_median_ms'):.2f} ms | {med('frame_p95_ms'):.2f} ms | 3000 px/s, p99 {med('frame_p99_ms'):.1f} ms, 최대 {worst('frame_max_ms'):.1f} ms, 20 ms 초과 {sum(r['frames_over_20ms'] for r in runs)}/{frames}프레임, 캡처 렌더 강제 시 캡처 읽기 포함·제시 vsync 빠짐, {note} |")
print(f"| {date} | {machine} | release+control | P9 스크롤 렌더 패스 간격(이미지가 렌더 패스에 그려진 시각 사이) | {med('render_interval_median_ms'):.2f} ms | {med('render_interval_p95_ms'):.2f} ms | 3000 px/s, 최대 {worst('render_interval_max_ms'):.1f} ms, 렌더 패스 {sum(r['render_passes'] for r in runs)}개, 캡처 렌더 강제 시 캡처 읽기(GPU 동기 대기) 포함, {note} |")
print(f"| {date} | {machine} | release+control | P9 스크롤 중 장이 안 온 채 보인 프레임 | {med('placeholder_frames'):.0f}프레임 | - | 최대 {worst('placeholder_frames')}프레임/회, {note} |")
print(f"| {date} | {machine} | release+control | P9 스크롤을 멈춘 뒤 화면 채움 | {med('fill_ms'):.1f} ms | - | 최대 {worst('fill_ms'):.1f} ms(보이는 장이 모두 와서 한 프레임 그려질 때까지), {note} |")
mib = [v / 1048576 for v in rss]
print(f"| {date} | {machine} | release+control | P9 스크롤 중 최대 RSS | {statistics.median(mib):.0f} MiB | - | `/usr/bin/time -l` {len(mib)}회 중앙값, 최대 {max(mib):.0f} MiB, 한도 512+512+300 MiB, {note} |")
fmib = [v / 1048576 for v in fp]
print(f"| {date} | {machine} | release+control | P9 스크롤 중 peak memory footprint | {statistics.median(fmib):.0f} MiB | - | `time -l` {len(fmib)}회 중앙값, 최대 {max(fmib):.0f} MiB, {note} |")
bpeak = [r["budget_peak_total_bytes"] / 1048576 for r in runs]
print(f"| {date} | {machine} | release+control | P9 앱 예산 최대 합계 total_used | {statistics.median(bpeak):.0f} MiB | - | JSON `budget_peak_total_bytes` 중앙값, 최대 {max(bpeak):.0f} MiB, 쥔 장 최대 {worst('peak_resident_pages')}·슬롯 최대 {worst('peak_slots')}, {note} |")
PY
