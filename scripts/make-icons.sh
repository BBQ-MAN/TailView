#!/usr/bin/env bash
# assets/icon-1024.png(원본: Codex 생성)에서 앱 아이콘 산출물을 다시 만든다(macOS 전용: sips·iconutil).
#   assets/icon.icns      macOS 번들 아이콘(16~1024, @1x·@2x)
#   assets/icon.ico       Windows exe 아이콘(PNG-in-ICO: 16·24·32·48·64·128·256, scripts/make_ico.py)
#   assets/icon-256.png   창 아이콘(`ViewportBuilder::with_icon`, include_bytes!)
# 방법은 docs/assets.md. 산출물은 커밋한다.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/assets/icon-1024.png"
[ -f "$SRC" ] || { echo "원본 없음: $SRC" >&2; exit 1; }
TMP="$(mktemp -d "${TMPDIR:-/tmp}/tailview-icons.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
resize() { sips -s format png -z "$1" "$1" "$SRC" --out "$2" >/dev/null; }

SET="$TMP/icon.iconset"; mkdir "$SET"
for s in 16 32 128 256 512; do
  resize "$s" "$SET/icon_${s}x${s}.png"
  resize "$((s * 2))" "$SET/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$SET" -o "$ROOT/assets/icon.icns"

ICO_PNGS=()
for s in 16 24 32 48 64 128 256; do
  resize "$s" "$TMP/ico-$s.png"; ICO_PNGS+=("$TMP/ico-$s.png")
done
python3 -I "$ROOT/scripts/make_ico.py" "$ROOT/assets/icon.ico" "${ICO_PNGS[@]}"
cp "$TMP/ico-256.png" "$ROOT/assets/icon-256.png"
ls -l "$ROOT"/assets/icon.icns "$ROOT"/assets/icon.ico "$ROOT"/assets/icon-256.png
