#!/usr/bin/env bash
# 두 쪽 보기 종단 벤치(performance.md): 세로로 긴 24 MP JPEG 12쪽 폴더를 한 장 보기·두 쪽 보기로 열어
# (1) 첫 화면까지 시간(두 쪽은 두 장 디코드를 모두 기다린다), (2) 열고 2 s 뒤 RSS와 최대 RSS를 잰다.
# 사용: scripts/bench-spread.sh [반복수=10]   출력: 측정 기록 표에 붙일 마크다운 행. macOS 전용.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
mkdir -p "$ROOT/target"
CONTROL_TARGET="$ROOT/target/control"
N="${1:-10}"
(cd "$ROOT" && cargo build --locked --release -p tailview-ui --features control --target-dir "$CONTROL_TARGET") >&2 || exit 1
(cd "$ROOT" && cargo run --locked --release -p tailview-core --example bench_fixtures -- spread) >&2 || exit 1
BIN="$CONTROL_TARGET/release/tailview"
FIRST="$ROOT/target/bench-fixtures/spread-24mp/p00.jpg"
PARENT="$(mktemp -d "$ROOT/target/settings-XXXXXX")"
DATE="$(date +%F)"
MACHINE="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m), $(( $(sysctl -n hw.memsize) / 1073741824 )) GB"
LOAD="$(uptime | sed -E 's/.*load averages?: //')"
for mode in single spread; do
  python3 -I "$ROOT/scripts/bench-spread.py" "$BIN" "$FIRST" "$mode" "$N" "$PARENT" | tail -n "$N" > "$PARENT/$mode.json" || exit 1
  cat "$PARENT/$mode.json" >&2
  python3 -I - "$mode" "$MACHINE" "$DATE" "$LOAD" "$PARENT/$mode.json" <<'PY'
import json, math, statistics, sys
mode, machine, date, load, path = sys.argv[1:6]
rows = [json.loads(l) for l in open(path) if l.strip()]
def col(k): return sorted(r[k] for r in rows)
def p95(v): return v[min(len(v) - 1, math.ceil(0.95 * len(v)) - 1)]
name = "두 쪽 보기" if mode == "spread" else "한 장 보기"
slots = 2 if mode == "spread" else 1
o, r, m = col("open_ms"), col("rss_after_2s_mib"), col("max_rss_mib")
head = f"| {date} | {machine} | release+control |"
print(f"{head} 열기 → 화면 자리 {slots}개 (세로 24 MP JPEG, {name}) | {statistics.median(o):.0f} ms | {p95(o):.0f} ms | 제어 채널 state 2 ms 폴링, 앱 새로 띄움(시작 제외), n={len(o)}(첫 1회 버림), 최대 {o[-1]:.0f} ms, 부하 {load} |")
print(f"{head} P6 {name} 열고 2 s 뒤 RSS (세로 24 MP JPEG) | {statistics.median(r):.0f} MiB | - | ps rss, n={len(r)}, 최소 {r[0]:.0f}·최대 {r[-1]:.0f} MiB(macOS가 메모리를 압축해 흔들린다) |")
print(f"{head} P6 {name} 최대 RSS (세로 24 MP JPEG, 열기 + 2 s) | {statistics.median(m):.0f} MiB | - | wait4 ru_maxrss, n={len(m)}, 최대 {m[-1]:.0f} MiB, GPU는 일부만 반영 |")
PY
done
