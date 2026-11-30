---
name: imageviewer-orchestrator
description: "이미지 뷰어 앱(Rust + egui/eframe wgpu, Windows·macOS, 한국어 UI 우선, 이름 꼬리보기(tailview))의 개발을 조율한다. ECC orch-* 파이프라인과 gan-style-harness(생성자-평가자 루프)를 이 앱에 맞게 감싼다. 단계: 명세(벤치마킹 조사) → 설계 → ECC 설계 검증 → 마일스톤 구현(TDD) → ECC 리뷰 → 검증 → 사용자 검토 보고. '개발 시작', '다음 마일스톤', 'M2 구현', '기능 추가', '버그 수정', '동작 변경', '리팩터링', '벤치마킹 다시', '포맷 추가', '라이브러리 재검토', '성능 측정', '검토 보고서', 앱 코드·docs 산출물의 '이어서', '수정', '보완' 요청에 쓴다. 단순 질문이나 한두 줄 수정은 직접 처리한다. .claude/ 하네스 파일 자체를 바꾸는 요청은 이 스킬이 아니라 직접 수정 후 CLAUDE.md 변경 이력에 적는다."
---

# 이미지 뷰어 오케스트레이터

ECC `orch-pipeline`이 엔진이다. 이 스킬은 **이 앱의 단계·담당·관문**만 정한다. 일반 기술(TDD, Rust 관례, 리뷰)은 ECC에 연결하고 복사하지 않는다.
ECC 경로: `~/.claude/plugins/cache/ecc/ecc/2.2.3/` (사용자 범위 플러그인. 프로젝트에 다시 설치하지 않는다).

## 사용자 상시 방침 (모든 단계에 적용)

1. **결정 지점에서 멈추지 않는다.** 추천안을 잠정 채택하고 `docs/decisions.md`에 선택지·채택안·근거·되돌리는 비용을 적은 뒤 계속한다.
   - 그래서 orch-pipeline의 GATE 1(계획 승인)은 "결정 기록 후 진행"으로 바꾼다.
   - GATE 2(커밋)는 바꿨다(2026-11-26 사용자 결정): 마일스톤(또는 FIX 한 건)이 평가를 통과하고 `./verify.sh`가 통과하면 그 범위만 한국어 메시지로 **로컬 커밋**한다(제목에 마일스톤·결정 번호, 본문에 검증 수치). 실패·작업 중 상태는 커밋하지 않는다. push는 사용자가 요청할 때만.
2. 빌드·검증이 끝나면 **HTML 보고서 하나**(`docs/review/<앱>-review-YYYYMMDD.html`)에 결정 대기 항목을 모아 넘긴다.
3. 실기기·실제 OS 확인은 개발이 다 끝난 뒤 한 번에 한다. 그때까지 `docs/checklists/device-checklist.md`에 쌓는다.
4. 라이선스를 원 출처로 확인 못 한 자료·라이브러리는 채택하지 않는다.
5. 이미지 자산은 Codex CLI로 만든다(아래 "자산"). 이미지 안에 글자·타사 로고 금지.
6. 문서·보고는 한국어, 짧은 문장. 사용자: 황일현.
7. 사용량 절약: 병렬 하위 에이전트는 2개 이하. 같은 검증을 되풀이하지 않는다.

## 작업 분류 → ECC orch 연산

| 요청 | 연산 | ECC 스킬 | 첫 움직임 |
|------|------|----------|-----------|
| 첫 MVP 묶음(M1~) | mvp | `ecc:orch-build-mvp` | `docs/plan.md`·`milestones.md`를 명세로 읽는다 |
| 없는 기능(새 포맷, 새 보기 방식) | feature | `ecc:orch-add-feature` | 마일스톤 행 추가 → 설계 |
| 잘못된 동작·크래시 | fix | `ecc:orch-fix-defect` | 실패하는 테스트로 재현(크래시는 회귀 테스트 필수) |
| 동작은 되나 바꾸고 싶음 | tweak | `ecc:orch-change-feature` | 기존 테스트부터 고친다 |
| 구조 개선(동작 동일) | refactor | `ecc:orch-refine-code` | 테스트 녹색 유지 |

크기 분류(trivial/small/standard/large)는 orch-pipeline 0단계 표를 따른다. **파일·압축 입력을 다루는 변경은 최소 standard**이고 security-reviewer를 부른다.

## 담당 연결

| 역할 | 에이전트 | 비고 |
|------|----------|------|
| 벤치마킹 조사 | `benchmark-researcher` (프로젝트) | 클린룸 |
| 코덱·라이선스 비교 | `codec-license-analyst` (프로젝트) | 결정 항목 기록 |
| 계획·마일스톤 쪼개기 | `ecc:planner` | 얇은 수직 조각 |
| 구조 설계 | `ecc:architect`, `ecc:code-architect` | 계층·데이터 흐름 |
| 코드 탐색 | `ecc:code-explorer` | 변경 전 경로 추적 |
| 구현(생성자) | `ecc:tdd-guide` | red → green → refactor. `ecc:gan-generator`의 역할을 맡는다 |
| 평가자 | `viewer-evaluator` (프로젝트) | `ecc:gan-evaluator`는 웹(Playwright) 전용이라 대신한다 |
| 빌드 오류 | `ecc:rust-build-resolver` | 최소 수정 |
| Rust 리뷰 | `ecc:rust-reviewer` | 모든 Rust 변경 |
| 적대적 입력 | `ecc:security-reviewer` | 디코더·압축·경로·메타데이터 변경 시 |
| 조용한 실패 | `ecc:silent-failure-hunter` | 디코드 실패·캐시 축출·백그라운드 작업 |
| 성능 | `ecc:performance-optimizer` | 성능 목표 미달 시 |
| 접근성 | `ecc:a11y-architect` | 화면·단축키·포커스 변경 시 |
| 문서 | `ecc:doc-updater` | 마일스톤 끝에 README·docs 갱신 |
| E2E | `ecc:e2e-runner` | 웹이 아니므로 기본 미사용. Windows 실기기 단계에서 `ecc:windows-desktop-e2e` 스킬 참고 |

프로젝트 스킬: `viewer-engineering-rules`(코드 규칙·계층·적대적 입력), `viewer-verify`(검증·벤치·실기기).
ECC 스킬: `ecc:rust-patterns`, `ecc:rust-testing`, `ecc:tdd-workflow`, `ecc:benchmark`, `ecc:benchmark-methodology`, `ecc:verification-loop`, `ecc:security-review`, `ecc:accessibility`, `ecc:architecture-decision-records`.
ECC 에이전트에는 Skill 도구가 없을 수 있다. 프롬프트에 스킬 파일 경로를 주고 Read로 읽게 한다.

## 0단계: 상태 확인

1. 읽는다: `docs/plan.md`, `docs/design/milestones.md`(상태 열), `docs/decisions.md`, `_workspace/gan/`, 최신 `docs/review/*.html`.
2. 시작 단계를 고른다.
   - 벤치마킹 문서가 없거나 "벤치마킹 다시" → 1단계
   - 설계 문서(`docs/design/architecture.md`) 갱신이 필요한 기능 추가 → 2단계
   - `docs/design/architecture.md` 머리의 `ECC 설계 검증:` 줄이 `미실시`거나 설계가 그 뒤 바뀜 → 3단계 먼저(끝나면 그 줄에 날짜·리뷰어를 적는다)
   - `todo` 마일스톤이 있고 선행이 `done`/`awaiting-device` → 4단계
   - 실기기 결과를 받음 → 7단계의 실기기 반영
3. 이번 실행의 범위와 예상 에이전트 수(아래)를 한 줄로 알리고 진행한다(방침 1).

| 단계 | 대략의 에이전트 수 |
|------|---------------------|
| 1 명세 | 1~2 |
| 2+3 설계·검증 | 1 + 리뷰 2 |
| 4~6 마일스톤 하나 | 생성 1 + 평가 1 per 반복(최대 3회) + 리뷰 1~2 |

## 1단계: 명세(벤치마킹 조사 포함)

- `benchmark-researcher`로 `docs/benchmark/` 갱신. 새 포맷·라이브러리가 걸리면 `codec-license-analyst`로 `docs/design/tech-candidates.md` 갱신. 둘은 한 메시지에서 병렬(2개 한도).
- 결과로 `docs/plan.md`의 MVP·마일스톤 범위를 고친다. 바뀐 범위는 `docs/decisions.md`에 기록.

## 2단계: 설계

- `ecc:architect`(구조) 또는 `ecc:planner`(조각 나누기)에 `docs/design/architecture.md`·`milestones.md`를 고치게 한다.
- 마일스톤 행: id, 제목, 범위, 완료 조건(측정 가능한 것), 성능 목표 연결, `ui`(화면 변경 여부), 상태.

## 3단계: ECC 설계 검증

- 한 메시지에서 2개: `ecc:architect`(계층·확장성·코어/UI 분리) + 변경 성격에 따라 `ecc:security-reviewer`(입력 경로) 또는 `ecc:a11y-architect`(화면).
- 지적은 설계 문서에 반영하거나, 반영하지 않으면 이유를 `docs/decisions.md`에 적는다.

## 4~6단계: 마일스톤 구현(GAN 루프 + TDD)

`ecc:gan-style-harness`의 생성자-평가자 분리를 쓴다. `/gan-build`는 웹 평가 전제라 그대로 쓰지 않고 같은 구조를 Agent 호출로 돈다.

1. **명세 고정:** `_workspace/gan/<M>/spec.md`에 마일스톤 범위·완료 조건을 옮긴다. 루브릭은 `references/eval-rubric.md`.
2. **생성(4단계):** `Agent({ subagent_type: "ecc:tdd-guide", prompt: "<M> 구현. 먼저 _workspace/gan/<M>/spec.md, 최신 feedback-*.md, .claude/skills/viewer-engineering-rules/SKILL.md, ~/.claude/plugins/cache/ecc/ecc/2.2.3/skills/rust-testing/SKILL.md 를 읽어라. 실패하는 테스트부터. 끝나면 ./verify.sh 통과를 확인하고 바뀐 파일과 남은 일을 보고하라." })`
   - 빌드가 막히면 `ecc:rust-build-resolver`.
3. **평가(5단계 일부):** `viewer-evaluator`가 `feedback-NNN.md`를 쓴다. `PASS`(가중 평균 ≥ 7.0, 필수 항목 모두 통과)면 다음으로, 아니면 2로. **최대 3회.** 3회 뒤에도 FAIL이면 `blocked`로 두고 보고서에 원인을 적는다.
4. **ECC 리뷰(5단계):** 한 메시지에서 최대 2개. 항상 `ecc:rust-reviewer`. 입력 처리 변경이면 `ecc:security-reviewer`, 아니면 백그라운드·캐시 변경 시 `ecc:silent-failure-hunter`. 화면 변경이 크면 다음 마일스톤에서 `ecc:a11y-architect`.
   - CRITICAL/HIGH는 고친다(생성자 재호출). 거부하면 근거를 `feedback`에 남기고 보고서의 결정 대기로 올린다.
5. **검증(6단계):** `./verify.sh` 한 번(평가자가 이미 돌렸고 그 뒤 수정이 없으면 생략). 성능 목표가 걸린 마일스톤은 `viewer-verify` 스킬의 벤치를 돌려 수치를 `docs/design/performance.md` 측정 기록에 적는다.
6. 상태 갱신: `milestones.md`의 상태 열을 `done` / `awaiting-device`(실기기 확인 남음) / `blocked`로. 실기기 항목은 체크리스트에 추가.

## 7단계: 사용자 검토 보고

- `docs/review/<앱>-review-YYYYMMDD.html` 한 파일. 형식은 이전 보고서를 따른다: 1 요약·상태, 2 결정 대기 목록(추천안·되돌리는 비용), 3 만든 것, 4 검증 결과(명령과 결과), 5 실기기 체크리스트 요약, 6 다음 단계.
- 마일스톤 커밋은 이미 쌓여 있다(GATE 2 변경). push 여부는 이때 묻는다.
- **실기기 반영:** 사용자가 결과를 주면 `docs/checklists/device-checklist.md`에 통과/실패를 적고, 실패는 `orch-fix-defect`로 새 마일스톤(FIX-n)을 만든다.

## 자산(이미지)

- 앱 아이콘 등: `codex exec --skip-git-repo-check -s workspace-write -C . "<영어 프롬프트>. Save ... as <name>.png"`. 글자·타사 로고 금지. 경쟁 앱 아이콘을 닮게 하지 않는다.
- 테스트 샘플 이미지: 코드로 생성(테스트 안에서 만들거나 스크립트). Codex 생성은 사진 같은 샘플이 꼭 필요할 때만.
- 모든 자산은 `docs/assets.md`에 파일·방법(코드/Codex)·프롬프트·날짜를 적는다.

## 오류 처리

| 상황 | 대응 |
|------|------|
| 에이전트가 결과 없이 끝남 | 한 번 다시 부른다. 또 없으면 해당 단계를 `blocked`로 보고. 리뷰가 빠진 것을 "지적 없음"으로 보고하지 않는다 |
| verify.sh 종료 코드 2 | 환경 문제. 다시 돌리지 않고 `viewer-verify`의 환경 절을 안내 |
| 라이선스 미확인 의존성 필요 | 채택하지 않는다. 결정 대기에 올리고 그 기능은 뒤로 미룬다 |
| Windows 전용 문제 의심 | `cargo check --target x86_64-pc-windows-msvc`까지만. 나머지는 실기기 체크리스트 |
| 사용량 한도·권한 거부 | 다시 시도하지 않는다. 어디까지 됐는지 `_workspace/`에 적고 보고 |

## 검증 시나리오

`evals/orchestrator-scenarios.md`에 정상·오류 흐름이 있다. 이 스킬을 고치면 시나리오대로 분기가 맞는지 읽어서 확인한다.
