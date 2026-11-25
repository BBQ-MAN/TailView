#!/usr/bin/env bash
# macOS .app 번들을 만든다: release 빌드(`control` 기능 없음) → target/package/tailview.app → ad-hoc 서명 → 구조 검증.
# 번들 폴더 이름은 파일 시스템 안전을 위해 tailview.app, 표시 이름(CFBundleDisplayName)은 "꼬리뷰".
# 식별자 kr.tailview.app은 잠정값(docs/decisions.md D-42, 사용자 확인 대기). 최소 시스템 버전·HighResolutionCapable·문서 유형은 M15.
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

(cd "$ROOT" && cargo build --locked --release -p tailview-ui)
# 이전 산출물만 지운다(target/package 안, 경로 고정).
[ -d "$APP" ] && find "$APP" -mindepth 1 -delete && rmdir "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/tailview" "$APP/Contents/MacOS/tailview"
cp "$ROOT/assets/icon.icns" "$APP/Contents/Resources/icon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key><string>tailview</string>
	<key>CFBundleDisplayName</key><string>꼬리뷰</string>
	<key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
	<key>CFBundleExecutable</key><string>tailview</string>
	<key>CFBundleIconFile</key><string>icon</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundleShortVersionString</key><string>${VERSION}</string>
	<key>CFBundleVersion</key><string>${VERSION}</string>
</dict>
</plist>
PLIST
codesign --force --sign - "$APP"
"$ROOT/scripts/check-package-macos.sh" "$APP"
ls -l "$APP/Contents/MacOS/tailview"
echo "만듦: $APP"
