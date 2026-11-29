#!/usr/bin/env bash
# 썸네일 격자 벤치(performance.md P8, 앱 몫): release+control 빌드의 `--bench-thumbs`를 N+1회 돌린다(첫 1회 버림).
# 입력: `cargo run --release -p tailview-core --example bench_fixtures -- thumbs`가 만든 target/bench-fixtures/thumbs-1000
#       (1600×1200 ~ 2800×2100, 2~6 MP JPEG 1000장). 선택창(격자)을 열어 (1) 콜드 디스크 캐시에서 보이는 칸이 모두 그려지기까지,
#       (2) `--seconds`초 동안 초당 `--speed` 논리 px로 격자를 스크롤하는 프레임 시간, (3) 서비스를 새로 만들고 같은 디스크 캐시로 다시
#       열었을 때 보이는 칸이 모두 그려지기까지를 잰다. 각 실행을 `/usr/bin/time -l`로 감싸 최대 RSS를 함께 잰다.
# 사용: scripts/bench-thumbs.sh [반복수=5] [스크롤 초=8] [속도 px/s=1500]    macOS 전용. 출력: performance.md 측정 기록 표에 붙일 마크다운 행들.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
CONTROL_TARGET="$ROOT/target/control"
N="${1:-5}"
SECONDS_RUN="${2:-8}"
SPEED="${3:-1500}"
(cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
BIN="$CONTROL_TARGET/release/tailview"
FIX="$ROOT/target/bench-fixtures/thumbs-1000"
[ -d "$FIX" ] || { echo "벤치 입력이 없다: cargo run --release -p tailview-core --example bench_fixtures -- thumbs" >&2; exit 1; }
DATE="$(date +%F)"
MACHINE="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m), $(( $(sysctl -n hw.memsize) / 1073741824 )) GB"
export TAILVIEW_LANG=ko
TMP="$ROOT/target/bench-tmp"
mkdir -p "$TMP"
: >"$TMP/thumbs.json"; : >"$TMP/thumbs.rss"
LOAD_BEFORE="$(uptime | sed -E 's/.*load averages?: //')"
for i in $(seq 0 "$N"); do
  /usr/bin/time -l "$BIN" --bench-thumbs "$FIX" --seconds "$SECONDS_RUN" --speed "$SPEED" >"$TMP/thumbs.out" 2>"$TMP/thumbs.err"
  tail -1 "$TMP/thumbs.out" >>"$TMP/thumbs.json"
  rss="$(grep 'maximum resident set size' "$TMP/thumbs.err" | awk '{print $1}')"
  echo "${rss:-0}" >>"$TMP/thumbs.rss"
done
LOAD_AFTER="$(uptime | sed -E 's/.*load averages?: //')"
cat "$TMP/thumbs.json" >&2
python3 -I - "$TMP/thumbs.json" "$TMP/thumbs.rss" "$DATE" "$MACHINE" "$LOAD_BEFORE -> $LOAD_AFTER" "$SECONDS_RUN" "$SPEED" <<'PY'
import json, statistics, sys
jpath, rpath, date, machine, load, secs, speed = sys.argv[1:8]
runs = [json.loads(l) for l in open(jpath, encoding="utf-8") if l.strip()][1:]  # 첫 1회 버림
rss = [int(l) for l in open(rpath) if l.strip()][1:]
bad = [r.get("status") for r in runs if r.get("status") != "done"]
med = lambda k: statistics.median([r[k] for r in runs])
worst = lambda k: max(r[k] for r in runs)
note = f"{len(runs)}회, 장 {runs[0]['images']}개, 보이는 칸 {runs[0]['visible_cells']}, 부하 {load}"
if bad: note += f", 완주 못한 실행 {bad}"
cold = [r["cold_fill_ms"] for r in runs]
warm = [r["warm_fill_ms"] for r in runs]
dec = [r["cold_stats"]["decoded"] for r in runs]
dh = [r["warm_stats"]["disk_hits"] for r in runs]
print(f"| {date} | {machine} | release+control | P8 콜드 디스크 캐시에서 보이는 칸 채우기(선택창 격자) | {statistics.median(cold):.0f} ms | - | 최대 {max(cold):.0f} ms, 디코드 {statistics.median(dec):.0f}장(작업자 2), {note} |")
print(f"| {date} | {machine} | release+control | P8 디스크 캐시 적중 재열기(새 서비스, 메모리 캐시 비움) | {statistics.median(warm):.0f} ms | - | 최대 {max(warm):.0f} ms, 디스크 적중 {statistics.median(dh):.0f}장, {note} |")
forced = sum(r["forced_captures"] for r in runs)
print(f"| {date} | {machine} | release+control | P8 스크롤 렌더 패스 간격(화면이 갱신된 간격, 격자) | {med('render_interval_median_ms'):.2f} ms | {med('render_interval_p95_ms'):.2f} ms | {speed} px/s {secs}초, p99 {med('render_interval_p99_ms'):.1f} ms, 최대 {worst('render_interval_max_ms'):.1f} ms, 20 ms 초과 {sum(r['render_over_20ms'] for r in runs)}/{sum(r['render_passes'] for r in runs)}패스, 캡처 렌더 강제 {forced}회(캡처 읽기 포함·제시 vsync 빠짐), {note} |")
print(f"| {date} | {machine} | release+control | P8 스크롤 UI 프레임 간격(update 시작 사이, 렌더 없는 프레임 포함) | {med('frame_median_ms'):.2f} ms | {med('frame_p95_ms'):.2f} ms | {speed} px/s {secs}초, 최대 {worst('frame_max_ms'):.1f} ms, 프레임 {sum(r['frames'] for r in runs)}개, {note} |")
print(f"| {date} | {machine} | release+control | P8 스크롤 프레임 `draw` CPU 시간 | {med('draw_median_ms'):.2f} ms | {med('draw_p95_ms'):.2f} ms | 최대 {worst('draw_max_ms'):.2f} ms, {note} |")
print(f"| {date} | {machine} | release+control | P8 스크롤 중 칸이 안 채워진 채 보인 프레임 | {med('placeholder_frames'):.0f}프레임 | - | 최대 {worst('placeholder_frames')}프레임/회, 스크롤 {med('scrolled_px'):.0f} px, 텍스처 최대 {worst('peak_textures')}/{runs[0]['pool_max']}, {note} |")
mib = [v / 1048576 for v in rss]
print(f"| {date} | {machine} | release+control | P8 썸네일 격자 벤치 최대 RSS | {statistics.median(mib):.0f} MiB | - | `/usr/bin/time -l` {len(mib)}회 중앙값, 최대 {max(mib):.0f} MiB, 한도 P6 식 + 썸네일 64 MiB + 진행 중 디코드 256 MiB, 디스크 캐시 {runs[0]['disk_files']}파일 {runs[0]['disk_bytes']/1048576:.0f} MiB, {note} |")
PY
