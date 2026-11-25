#!/usr/bin/env bash
# 종단 벤치(performance.md P3·P4·P6): release+control 빌드의 `--bench-flip`을 시나리오마다 N+1회 돌린다.
# 입력: `cargo run --release -p tailview-core --example bench_fixtures -- flip`이 만든 target/bench-fixtures/flip-*.
# 첫 1회는 버리고, 나머지 N회의 넘김 지연을 모아(한 시나리오 N×100개) 중앙값·p95·최대를 낸다.
# P6: 같은 실행들을 `/usr/bin/time -l`로 감싸 100장 연속 넘김 중 최대 RSS와 peak memory footprint를 잰다.
#     RSS는 GPU 메모리를 일부만 반영하고 footprint가 더 크다(Apple Silicon 통합 메모리여도 드라이버 보유분은 RSS 밖).
#     JSON의 budget_peak_total_bytes(앱 메모리 예산이 센 최대 합계)를 나란히 적어 누수와 회계 누락을 가른다.
# 사용: scripts/bench-flip.sh [반복수=10]    macOS 전용. 출력: performance.md 측정 기록 표에 붙일 마크다운 행들.
# 측정 중 부하(uptime)를 행 메모에 남긴다. 다른 작업이 도는 중이면 수치가 흔들린다.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# 사용자 설정(~/Library/Application Support/tailview 등)을 읽지도 쓰지도 않게 실행마다 새 설정 폴더를 쓴다(target/ 아래, 지우지 않는다).
mkdir -p "$ROOT/target"
export TAILVIEW_SETTINGS_DIR="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
CONTROL_TARGET="$ROOT/target/control"
N="${1:-10}"
(cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
BIN="$CONTROL_TARGET/release/tailview"
FIX="$ROOT/target/bench-fixtures"
[ -d "$FIX/flip-small" ] && [ -d "$FIX/flip-24mp" ] || { echo "벤치 입력이 없다: cargo run --release -p tailview-core --example bench_fixtures -- flip" >&2; exit 1; }
DATE="$(date +%F)"
MACHINE="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m), $(( $(sysctl -n hw.memsize) / 1073741824 )) GB"
export TAILVIEW_LANG=ko
TMP="$ROOT/target/bench-tmp"   # 실행마다 덮어쓴다(지우는 명령은 쓰지 않는다)
mkdir -p "$TMP"

# 시나리오 하나: $1=이름(파일 이름용) $2=항목 설명 $3=P6 행에 쓸 짧은 설명 $4=폴더 $5...=추가 인자
scenario() {
  local key="$1" label="$2" short="$3" dir="$4"; shift 4
  local load_before load_after i rss
  load_before="$(uptime | sed -E 's/.*load averages?: //')"
  : >"$TMP/$key.json"; : >"$TMP/$key.rss"; : >"$TMP/$key.fp"
  for i in $(seq 0 "$N"); do
    /usr/bin/time -l "$BIN" --bench-flip "$dir" --count 100 --interval-ms 100 "$@" >"$TMP/$key.out" 2>"$TMP/$key.err"
    tail -1 "$TMP/$key.out" >>"$TMP/$key.json"
    rss="$(grep 'maximum resident set size' "$TMP/$key.err" | awk '{print $1}')"
    echo "${rss:-0}" >>"$TMP/$key.rss"
    grep 'peak memory footprint' "$TMP/$key.err" | awk '{print $1}' >>"$TMP/$key.fp"
    [ -s "$TMP/$key.fp" ] || echo 0 >>"$TMP/$key.fp"
  done
  load_after="$(uptime | sed -E 's/.*load averages?: //')"
  cat "$TMP/$key.json" >&2
  python3 -I - "$TMP/$key.json" "$TMP/$key.rss" "$label" "$DATE" "$MACHINE" "$load_before -> $load_after" "$short" "$TMP/$key.fp" <<'PY'
import json, math, statistics, sys
jpath, rpath, label, date, machine, load, short, fpath = sys.argv[1:9]
runs = [json.loads(l) for l in open(jpath, encoding="utf-8") if l.strip()]
rss = [int(l) for l in open(rpath) if l.strip()]
fp = [int(l) for l in open(fpath) if l.strip()]
runs, rss, fp = runs[1:], rss[1:], fp[1:]  # 첫 1회 버림
bad = [r for r in runs if r.get("status") != "done"]
def pct(v, p):
    v = sorted(v); return v[min(len(v) - 1, math.ceil(p * len(v)) - 1)]
lat = [x for r in runs for x in r["latencies_ms"]]
rdy = [x for r in runs for x in r["ready_ms"]]
hits = sum(r["hits"] for r in runs); flips = sum(r["flips"] for r in runs)
forced = sum(r["forced_captures"] for r in runs)
memo = (f"명령 → 새 이미지가 렌더 패스에 그려짐(캡처 렌더 기준: 화면 제시·합성기 대기는 빠짐, vsync 대기 포함 가능), "
        f"{len(runs)}회×100장 합산 n={len(lat)}, 최대 {max(lat):.1f} ms, 적중 {hits}/{flips}, 강제 캡처 {forced}회, 부하 {load}")
if bad: memo += f", 완주 못한 실행 {len(bad)}회: {[r.get('status') for r in bad]}"
print(f"| {date} | {machine} | release+control | {label} | {statistics.median(lat):.1f} ms | {pct(lat, .95):.1f} ms | {memo} |")
memo2 = "명령 → UI가 새 이미지를 렌더러에 넘기기로 한 때(미적중이면 디코드 대기 포함, 제시 대기·텍스처 업로드 제외)"
print(f"| {date} | {machine} | release+control | {label} UI 준비 | {statistics.median(rdy):.1f} ms | {pct(rdy, .95):.1f} ms | {memo2}, n={len(rdy)}, 최대 {max(rdy):.1f} ms |")
mib = [v / 1048576 for v in rss]
print(f"| {date} | {machine} | release+control | P6 100장 연속 넘김 중 최대 RSS ({short}) | {statistics.median(mib):.0f} MiB | - | `/usr/bin/time -l` 실행 {len(mib)}회 중앙값, 최대 {max(mib):.0f} MiB, RSS는 GPU 메모리를 일부만 반영, 부하 {load} |")
fmib = [v / 1048576 for v in fp]
bpeak = [r.get("budget_peak_total_bytes", 0) / 1048576 for r in runs]
bend = [r.get("budget_end_total_bytes", 0) / 1048576 for r in runs]
if fmib:
    print(f"| {date} | {machine} | release+control | P6 100장 연속 넘김 중 peak memory footprint ({short}) | {statistics.median(fmib):.0f} MiB | - | `time -l` 실행 {len(fmib)}회 중앙값, 최대 {max(fmib):.0f} MiB, 부하 {load} |")
if bpeak:
    print(f"| {date} | {machine} | release+control | P6 앱 예산이 센 최대 합계 total_used ({short}) | {statistics.median(bpeak):.0f} MiB | - | JSON `budget_peak_total_bytes` {len(bpeak)}회 중앙값, 최대 {max(bpeak):.0f} MiB, 끝 시점 합계 중앙값 {statistics.median(bend):.0f} MiB(캐시·보이는 텍스처가 남아 0은 아니다. 한도는 캐시 512 + 진행 중 512), 부하 {load} |")
PY
}

scenario small "P3 폴더 넘김 적중 (1280×960 JPEG, 프리페치 켬, 100 ms 간격)" "1280×960 JPEG, 프리페치 켬" "$FIX/flip-small"
scenario big_nopf "P4 폴더 넘김 미적중 (24 MP JPEG, --no-prefetch, 100 ms 간격)" "24 MP JPEG, 프리페치 끔" "$FIX/flip-24mp" --no-prefetch
scenario big_pf "참고: 24 MP JPEG 프리페치 켬 폴더 넘김 (100 ms 간격)" "24 MP JPEG, 프리페치 켬" "$FIX/flip-24mp"
