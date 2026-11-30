#!/usr/bin/env bash
# 품질 관문. 사람·에이전트·CI가 같은 명령을 쓴다.
#   ./verify.sh            fmt → clippy → test → control(기능 켠 clippy·test) → avif(기능 `avif`·`svg` 켠 clippy·test: 코어 전부 + UI 크레이트 `--decode-worker` 시험) → deny(라이선스·취약점·출처)
#                          → policy → layers → nocontrol(기능 끈 빌드에 제어 채널 의존성 없음) → build
#                          (cargo는 모두 --locked: Cargo.lock과 다르면 실패)
#   ./verify.sh --windows  위에 더해 x86_64-pc-windows-msvc 컴파일 확인(cargo check, 링크 안 함), aarch64-pc-windows-msvc는 타깃이 설치돼 있을 때만
# 종료 코드: 0 통과, 1 실패(로그: _workspace/build/verify_*.log), 2 환경 없음(cargo).
# 오프라인이면 VERIFY_DENY_OFFLINE=1 (취약점 DB를 새로 받지 않고 캐시로 검사).
set -uo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"   # 이 Mac의 Homebrew rustup, cargo-deny(~/.cargo/bin). 다른 곳에선 무해.
export CARGO_TARGET_DIR="$ROOT/target"              # target/은 이 프로젝트 안에만 둔다.

command -v cargo >/dev/null 2>&1 || { echo "cargo 없음: rustup을 설치하라" >&2; exit 2; }

LOG_DIR="$ROOT/_workspace/build"
mkdir -p "$LOG_DIR"
LOG="$LOG_DIR/verify_$(date +%Y%m%d_%H%M%S).log"

step() {
  local name="$1"; shift
  printf '%-10s ' "$name"
  if "$@" >>"$LOG" 2>&1; then echo "ok"; else echo "실패 (로그: $LOG)"; tail -40 "$LOG" >&2; exit 1; fi
}

has_pkg() { cargo metadata --locked --no-deps --format-version 1 2>/dev/null | grep -q "\"name\":\"$1\""; }

# 계층 검사(architecture.md L1): core는 ui·platform·egui계열에 의존하지 않고, cli·platform은 egui계열에 의존하지 않는다.
UI_DEPS='^(egui|eframe|epaint|winit|wgpu|rfd|accesskit)[ _-]'
layer_check() {
  local bad rc=0 pkg
  bad="$(cargo tree --locked -p tailview-core -e normal,build --prefix none | grep -Ei "$UI_DEPS|^tailview-(ui|platform|cli)[ -]" || true)"
  if [ -n "$bad" ]; then echo "tailview-core가 UI·platform·cli 또는 UI 크레이트에 의존함:"; echo "$bad"; rc=1; fi
  for pkg in tailview-cli tailview-platform; do
    has_pkg "$pkg" || continue
    bad="$(cargo tree --locked -p "$pkg" -e normal,build --prefix none | grep -Ei "$UI_DEPS|^tailview-ui[ -]" || true)"
    if [ -n "$bad" ]; then echo "$pkg가 UI 크레이트에 의존함:"; echo "$bad"; rc=1; fi
  done
  return $rc
}

# 정책 검사: panic="abort" 금지(S5, M3), release 프로파일 panic="unwind" 명시, git·patch·바깥 path 의존성 금지(S9).
policy_check() {
  local rc=0 files hits
  files="$(find . -name Cargo.toml -not -path './target/*' -not -path './_workspace/*' -not -path './graft/*'; find . -path ./target -prune -o \( -path '*/.cargo/config.toml' -o -path '*/.cargo/config' \) -print)"
  # shellcheck disable=SC2086
  hits="$(grep -nE 'panic *= *"abort"|panic=abort' $files || true)"
  if [ -n "$hits" ]; then echo 'panic = "abort" 금지(Never crash: catch_unwind가 동작해야 한다):'; echo "$hits"; rc=1; fi
  if ! awk '/^\[profile\.release\]/{f=1;next} /^\[/{f=0} f && /^panic *= *"unwind"/{ok=1} END{exit !ok}' Cargo.toml; then
    echo 'Cargo.toml [profile.release]에 panic = "unwind"가 없다'; rc=1
  fi
  # shellcheck disable=SC2086
  hits="$(grep -nE '^ *\[patch|git *= *"' $(echo "$files" | grep Cargo.toml) || true)"
  if [ -n "$hits" ]; then echo "git 의존성·[patch] 금지:"; echo "$hits"; rc=1; fi
  # shellcheck disable=SC2086
  hits="$(grep -nE '\{[^}]*path *= *"' $(echo "$files" | grep Cargo.toml) | grep -vE 'path *= *"(crates/|\./|\.\./)' || true)"
  if [ -n "$hits" ]; then echo "워크스페이스 밖 path 의존성 금지:"; echo "$hits"; rc=1; fi
  return $rc
}

# control 기능(제어 채널·벤치 플래그, S1)은 기본 꺼짐이라 워크스페이스 clippy·test에 안 잡힌다. 켠 채로 따로 돈다.
control_check() {
  cargo clippy --locked -p tailview-ui --all-targets --features control -- -D warnings \
    && cargo test --locked -p tailview-ui --features control
}

# 정지 AVIF(기능 `avif`: rav1d가 깨진 AV1 입력에서 프로세스를 abort한다, D-152)와 SVG(기능 `svg`: resvg는 렌더를 취소할 수 없다, D-158)는 둘 다 기본 꺼짐이라 기본 워크스페이스 clippy·test에 안 잡힌다.
# 켠 채로 따로 돈다. x86_64에서는 nasm이 필요하다(arm64는 순수 Rust). 기본 `--windows` 확인에는 넣지 않는다(nasm 없는 개발 PC에서도 돌게).
# 하위 프로세스 격리(ISO-3, D-185): 코어 시험은 `tests/isolate.rs`(가짜 자식·서비스 경유 T1)를, UI 크레이트 시험은 앱 바이너리 자체가 `--decode-worker` 자식으로 도는지를 본다.
avif_check() {
  cargo clippy --locked -p tailview-core --all-targets --features avif,svg -- -D warnings \
    && cargo test --locked -p tailview-core --features avif,svg \
    && cargo clippy --locked -p tailview-ui --all-targets --features avif,svg -- -D warnings \
    && cargo test --locked -p tailview-ui --features avif,svg --test worker
}

# 바이너리 문자열에 제어 채널 표지가 있는가. `grep -q`는 첫 일치에서 닫혀 `strings`가 SIGPIPE(141)로 죽고, pipefail
# 아래에서 "없음"으로 읽히므로(발견을 놓친다) 끝까지 읽는 `grep -c`로 센다.
has_control_marker() { [ "$(strings "$1" | grep -c 'tailview-control')" -gt 0 ]; }

# 기능 없이 빌드하면 제어 채널 코드·의존성이 들어가지 않는다(S1): 의존성 그래프에 serde_json이 없어야 하고,
# UI 크레이트가 getrandom 0.4를 직접 쓰지 않아야 하며(토큰용 난수는 `control` 기능 전용; 전이 의존은 허용: M4a에서 zip이 끌어온다,
# D-49), debug·(있으면) release 바이너리 문자열에 제어 채널 표지가 없어야 한다.
nocontrol_check() {
  local bad
  bad="$(cargo tree --locked -p tailview-ui -e normal --prefix none | grep -E '^serde_json' || true)"
  bad+="$(cargo tree --locked -p tailview-ui -e normal --depth 1 --prefix none | grep -E '^getrandom v0\.4' || true)"
  if [ -n "$bad" ]; then echo "control 기능 없이 제어 채널 의존성이 들어옴:"; echo "$bad"; return 1; fi
  # 기능을 끈 바이너리에는 제어 채널 문자열이 없어야 한다.
  cargo build --locked -p tailview-ui >/dev/null 2>&1 || return 1
  if has_control_marker "$CARGO_TARGET_DIR/debug/tailview"; then
    echo "기능을 끈 바이너리에 제어 채널 코드가 있음"; return 1
  fi
  # 배포용 release 산출물이 이미 있으면 그것도 본다(느린 release 빌드는 여기서 하지 않는다). 벤치·스크린샷용
  # control 빌드는 scripts/가 target/control/에 따로 만들므로 target/release/에는 control이 없어야 한다.
  local rel="$CARGO_TARGET_DIR/release/tailview"
  if [ -f "$rel" ] && has_control_marker "$rel"; then
    echo "배포용 release 바이너리에 제어 채널 코드가 있음: $rel (control 빌드는 scripts/가 target/control/에 만든다)"; return 1
  fi
}

deny_check() {
  command -v cargo-deny >/dev/null 2>&1 || { echo "cargo-deny 없음: cargo install cargo-deny --locked"; return 1; }
  if [ "${VERIFY_DENY_OFFLINE:-0}" = "1" ]; then cargo deny --locked check --disable-fetch; else cargo deny --locked check; fi
}

# GPU 어댑터가 없으면 렌더러 GPU 시험이 건너뛰어진다(헤드리스 CI 호환). 몇 개가 건너뛰어졌는지 보이게 한다.
# `TAILVIEW_REQUIRE_GPU=1`이면 어댑터가 없을 때 시험 자체가 실패한다(기본은 설정하지 않는다).
gpu_check() {
  local out skipped
  out="$(cargo test --locked -p tailview-ui --lib renderer -- --nocapture 2>&1)" || { echo "$out"; return 1; }
  skipped="$(printf '%s\n' "$out" | grep -c 'GPU 어댑터 없음: 건너뜀' || true)"
  echo "건너뛴 GPU 시험: ${skipped}개"
  printf '%s\n' "$out" | grep 'GPU 어댑터 없음' | sort | uniq -c
  return 0
}

step fmt     cargo fmt --all --check
step clippy  cargo clippy --locked --workspace --all-targets -- -D warnings
step test    cargo test --locked --workspace
step gpu     gpu_check
printf '%-10s %s\n' "" "건너뛴 GPU 시험: $(grep -h '^건너뛴 GPU 시험' "$LOG" | tail -1 | sed 's/^건너뛴 GPU 시험: //') (TAILVIEW_REQUIRE_GPU=1이면 어댑터 없을 때 실패)"
step control control_check
step avif    avif_check
step deny    deny_check
step policy  policy_check
step layers  layer_check
step nocontrol nocontrol_check
step build   cargo build --locked --workspace

# Windows ARM64(M15 #N7): 타깃이 설치돼 있을 때만 cargo check(링크 안 함). 없으면 건너뛴다고 알린다(`rustup target add aarch64-pc-windows-msvc`).
# 설치되지 않은 개발 PC에서도 `--windows`가 돌게 선택 단계로 둔다. CI 초안(.github/workflows/ci.yml)은 타깃을 직접 설치해 돈다.
winarm_check() {
  if rustup target list --installed 2>/dev/null | grep -qx aarch64-pc-windows-msvc; then
    cargo check --locked --workspace --all-targets --target aarch64-pc-windows-msvc
  else
    echo "aarch64-pc-windows-msvc 타깃 없음: 건너뜀(rustup target add aarch64-pc-windows-msvc)"
  fi
}

if [ "${1:-}" = "--windows" ]; then
  step windows cargo check --locked --workspace --all-targets --target x86_64-pc-windows-msvc
  step winctl  cargo check --locked -p tailview-ui --all-targets --features control --target x86_64-pc-windows-msvc
  step winarm  winarm_check
fi
echo "통과"
