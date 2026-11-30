#!/usr/bin/env bash
# macOS .app 번들을 만든다: release 빌드(`control` 기능 없음) → target/package/tailview.app → ad-hoc 서명 → 구조 검증.
# 번들 폴더 이름은 파일 시스템 안전을 위해 tailview.app, 표시 이름(CFBundleDisplayName)은 "꼬리보기".
# 식별자 kr.tailview.app은 잠정값(docs/decisions.md D-42, 사용자 확인 대기). 최소 시스템 버전·HighResolutionCapable·문서 유형은 M15에서 코어 생성기(`os-integration plist`)로 옮겼다.
# 사용: scripts/package-macos.sh        (아이콘은 assets/icon.icns, 다시 만들려면 scripts/make-icons.sh)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
export CARGO_TARGET_DIR="$ROOT/target"
APP="$ROOT/target/package/tailview.app"
BUNDLE_ID="kr.tailview.app"
VERSION="$(awk -F'"' '/^version *=/{print $2; exit}' "$ROOT/Cargo.toml")"
[ -n "$VERSION" ] || { echo "Cargo.toml에서 버전을 못 읽음" >&2; exit 1; }
[ -f "$ROOT/assets/icon.icns" ] || { echo "assets/icon.icns 없음: scripts/make-icons.sh" >&2; exit 1; }

(cd "$ROOT" && cargo build --locked --release -p tailview-ui -p tailview-cli)
# 이전 산출물만 지운다(target/package 안, 경로 고정).
[ -d "$APP" ] && find "$APP" -mindepth 1 -delete && rmdir "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/tailview" "$APP/Contents/MacOS/tailview"
cp "$ROOT/assets/icon.icns" "$APP/Contents/Resources/icon.icns"
# Info.plist(문서 유형 포함)는 코어 생성기가 만든다: 지원 확장자는 디코더 표와 한 곳에서 나온다(손으로 쓴 사본 없음).
"$ROOT/target/release/tailview-cli" os-integration plist --bundle-id "$BUNDLE_ID" --version "$VERSION" > "$APP/Contents/Info.plist"
codesign --force --sign - "$APP"
"$ROOT/scripts/check-package-macos.sh" "$APP"
ls -l "$APP/Contents/MacOS/tailview"
echo "만듦: $APP"
