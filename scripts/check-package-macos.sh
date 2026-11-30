#!/usr/bin/env bash
# macOS 번들 구조 검증: Info.plist·.icns·실행 파일·서명·아키텍처, 그리고 배포 바이너리에 제어 채널(control)이 없는지.
# 사용: scripts/check-package-macos.sh [번들 경로=target/package/tailview.app]. 하나라도 어긋나면 종료 코드 1.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="${1:-$ROOT/target/package/tailview.app}"
PLIST="$APP/Contents/Info.plist"
BIN="$APP/Contents/MacOS/tailview"
ICNS="$APP/Contents/Resources/icon.icns"
fail=0
check() { # $1=설명, 나머지=명령
  local what="$1"; shift
  if "$@" >/dev/null 2>&1; then echo "ok   $what"; else echo "실패 $what"; fail=1; fi
}
plist_is() { [ "$(/usr/libexec/PlistBuddy -c "Print :$1" "$PLIST" 2>/dev/null)" = "$2" ]; }
# `grep -q`는 첫 일치에서 닫혀 strings가 SIGPIPE로 죽으므로(verify.sh와 같은 이유) 끝까지 읽는 -c로 센다.
no_control() { [ "$(strings "$BIN" | grep -c 'tailview-control')" -eq 0 ]; }

check "번들 폴더 이름이 tailview.app" test "$(basename "$APP")" = "tailview.app"
check "Info.plist 문법" plutil -lint "$PLIST"
check "CFBundleName = TailView" plist_is CFBundleName TailView
check "CFBundleDisplayName = 꼬리보기" plist_is CFBundleDisplayName 꼬리보기
check "CFBundleExecutable = tailview" plist_is CFBundleExecutable tailview
check "CFBundleIdentifier = kr.tailview.app(잠정, D-42)" plist_is CFBundleIdentifier kr.tailview.app
check "CFBundlePackageType = APPL" plist_is CFBundlePackageType APPL
check "CFBundleIconFile = icon" plist_is CFBundleIconFile icon
check "버전 문자열이 비어 있지 않음" test -n "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PLIST" 2>/dev/null)"
check "아이콘이 .icns 형식" sh -c "file '$ICNS' | grep -q 'Mac OS X icon'"
check "실행 파일이 있고 실행 가능" test -x "$BIN"
check "실행 파일이 arm64 Mach-O(Apple Silicon 네이티브)" sh -c "file '$BIN' | grep -q 'Mach-O 64-bit executable arm64'"
check "배포 바이너리에 control(제어 채널) 문자열 없음" no_control
check "ad-hoc 서명이 유효" codesign --verify --strict "$APP"
[ "$fail" -eq 0 ] && echo "번들 구조 통과" || { echo "번들 구조 검증 실패" >&2; exit 1; }
