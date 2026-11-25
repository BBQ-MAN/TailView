# ECC harness-audit 결과

실행: `node ~/.claude/plugins/cache/ecc/ecc/2.2.3/scripts/harness-audit.js repo --root .` (루브릭 2026-05-19, consumer 모드)

| 날짜 | 점수 | 메모 |
|------|------|------|
| 2026-11-03 (구축 전, 빈 폴더) | 4/39 | 기준선 |
| 2026-11-03 (하네스 구축 직후) | 30/39 | 실패 4건 |
| 2026-11-03 (지적 반영 후) | **34/39** | 실패 2건(아래) |

## 분류별 (최종)

| 분류 | 점수 |
|------|------|
| Tool Coverage | 7/7 |
| Context Efficiency | 5/5 |
| Quality Gates | 3/7 |
| Memory Persistence | 2/2 |
| Eval Coverage | 2/2 |
| Security Guardrails | 6/6 |
| GitHub Integration | 9/10 |

## 지적과 처리

| 지적 | 처리 |
|------|------|
| PR 템플릿 없음 | 고침: `.github/PULL_REQUEST_TEMPLATE.md`(verify·적대적 입력·라이선스·클린룸 확인 항목) |
| 이슈 템플릿 없음 | 고침: `.github/ISSUE_TEMPLATE/bug.md`(크래시 재현용) |
| 테스트 진입점 없음(4점) | **고치지 않음.** 감사 스크립트는 `package.json`의 test, `tests/*.test.js`, Python 테스트만 인식한다. 이 저장소는 `cargo test`(verify.sh)가 진입점이고 테스트 3개가 통과한다. 점수를 위해 가짜 `package.json`을 두지 않는다 |
| CODEOWNERS 없음(1점) | **고치지 않음.** 개발자가 한 명이고, GitHub 계정 이름을 확인하지 않았다(잘못 쓰면 다른 사람에게 알림이 간다). 원격 저장소를 만들 때 정한다 |

구축 중에 함께 넣은 항목(점수에 반영됨): `.claude/settings.json` PreToolUse 훅(참고 저장소 쓰기 차단), `SECURITY.md`, `.github/dependabot.yml`, `.gitignore`의 `.env` 제외, `.claude/memory.md`, `evals/orchestrator-scenarios.md`, `.github/workflows/ci.yml`.
