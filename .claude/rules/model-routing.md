# 작업별 모델 배정 (크레딧 최적화, 2026-11-18)

비싼 모델은 결과가 틀리면 되돌리기 어려운 판단에만 쓴다. 나머지는 sonnet, 기계적 작업은 haiku.
Agent 호출에서 `model`을 생략하면 에이전트 frontmatter 값, 그것도 없으면 메인 세션 모델을 따른다. 아래 표와 다르게 부를 때만 `model`을 명시한다.

| 등급 | 모델 | 작업 | 에이전트 |
|------|------|------|----------|
| 판단 | opus | 구조 설계(계층·데이터 흐름), 코덱·의존성 라이선스·특허 판단, 보안 위협 모델 | `ecc:architect`, `ecc:code-architect`, `codec-license-analyst`, `ecc:security-reviewer`(위협 모델 작성 때만) |
| 구현·평가·리뷰 | sonnet | 기능 구현(TDD), 마일스톤 평가, Rust 리뷰, 보안 코드 리뷰, 빌드 오류 수정, 벤치마킹 조사 | `ecc:tdd-guide`, `viewer-evaluator`, `ecc:rust-reviewer`, `ecc:security-reviewer`(코드 리뷰), `ecc:rust-build-resolver`, `benchmark-researcher` |
| 기계적 | haiku | 진행 표·문서 갱신, 로그·테스트 결과 요약, 파일 목록 정리 | `ecc:doc-updater` 또는 `model: "haiku"`를 준 일반 하위 에이전트 |

규칙
- 메인 세션(오케스트레이터)은 sonnet이다. 조율·병합·verify 실행·작은 보정은 직접 한다.
- 같은 지점에서 sonnet이 연속 두 번 실패하면 그 작업만 opus로 올리고 `docs/progress.md` 메모에 적는다.
- 이 표는 `ecc:model-route`보다 우선한다.
