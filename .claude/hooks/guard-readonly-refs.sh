#!/usr/bin/env bash
# PreToolUse 가드: 참고용 저장소(읽기 전용)를 고치는 Write/Edit를 막는다.
# 입력: 도구 호출 JSON(stdin). 종료 코드 2 = 차단(stderr가 Claude에게 간다).
input="$(cat)"
for ref in /ETC/deckcraft/ /ETC/TimemoreDotScaleApp/ /ETC/JLPTStudyApp/ /.claude/plugins/cache/ecc/; do
  if printf '%s' "$input" | grep -q "\"file_path\" *: *\"[^\"]*$ref"; then
    echo "차단: $ref 는 참고용(읽기 전용)이다. 이 프로젝트 안에서만 고친다." >&2
    exit 2
  fi
done
exit 0
