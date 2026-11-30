# 꼬리보기 (TailView)

Windows·macOS용 이미지 뷰어. Rust 네이티브 + egui/eframe(wgpu). 한국어 UI 우선. 벤치마킹: 반디뷰(클린룸).

## 하네스: 이미지 뷰어 개발 (ECC 기반)

**목표:** 벤치마킹 명세 → 설계 → ECC 설계 검증 → 마일스톤 구현(GAN 루프 + TDD) → ECC 리뷰 → 검증 → 사용자 검토 보고 순서로, 죽지 않고 빠른 뷰어를 만든다.

**호출 조건:** 이 앱의 개발 작업(벤치마킹 조사, 라이브러리·라이선스 검토, 설계, 기능 추가, 버그 수정, 동작 변경, 리팩터링, 성능 측정, 검토 보고서, 앱 산출물의 재실행·수정·보완)을 요청받으면 `imageviewer-orchestrator` 스킬을 사용한다. `.claude/` 하네스 파일 자체를 바꿀 때는 직접 고치고 아래 변경 이력에 적는다(harness:harness로 다시 만들지 않는다). 단순 질문에는 직접 답해도 된다.

**구성:** ECC(`ecc@ecc` 2.2.3, 사용자 범위)의 orch-* 파이프라인·gan-style-harness·리뷰어에 연결한다. 프로젝트에는 도메인 지식만 둔다.
- 에이전트: `benchmark-researcher`, `codec-license-analyst`, `viewer-evaluator`
- 스킬: `imageviewer-orchestrator`, `viewer-engineering-rules`, `viewer-verify`
- 훅: 참고 저장소(deckcraft·Timemore·JLPT·ECC 캐시) 쓰기 차단

**규칙 요약** (자세히는 `viewer-engineering-rules`):
- 코어(`crates/core`)는 egui 무관. Never crash: 비테스트 코드에 unwrap/expect/panic/인덱싱/unsafe 금지(lint).
- 입력 파일은 적대적. 검증은 항상 `./verify.sh`(Windows 확인은 `--windows`).
- 결정은 추천안 잠정 채택 후 `docs/decisions.md`에 기록하고 계속. **로컬 커밋은 평가 통과·`./verify.sh` 통과한 마일스톤마다, push는 사용자 요청 때만**(2026-11-26 결정).

**변경 이력:**
| 날짜 | 변경 내용 | 대상 | 사유 |
| --- | --- | --- | --- |
| 2026-11-03 | ECC 기반으로 처음 구성: orch-*·gan-style-harness를 감싼 오케스트레이터, 도메인 에이전트 3·스킬 3, 참고 저장소 쓰기 차단 훅, verify.sh, CI 초안 | 전체 | - |
| 2026-11-03 | harness-audit 지적 반영(결과는 `docs/harness-audit.md`) | 하네스 | 점검 결과 |
| 2026-11-18 | 앱 이름 확정(꼬리보기/tailview), 크레이트·바이너리 이름 변경, 모델 배정 규칙 추가(`.claude/rules/model-routing.md`) | 전체 | 사용자 결정 D-01 |
| 2026-11-26 | 기준 커밋 후 마일스톤마다 로컬 커밋(GATE 2 변경), push는 요청 때만 | CLAUDE.md, 오케스트레이터 | 사용자 결정(단계별 되돌릴 지점) |
| 2026-11-30 | 사용자 표시 이름을 꼬리보기/TailView로 변경(크레이트·바이너리·설정 폴더·번들 ID는 `tailview` 유지), 오케스트레이터 설명의 이름 갱신 | CLAUDE.md, 오케스트레이터 | 사용자 결정 D-247 |
| 2026-11-30 | 시험·평가·리뷰가 사용자 환경(휴지통·실제 설정·OS 등록·pkill)을 건드리지 않는 규칙 추가 | viewer-engineering-rules 7절 | 7회차 사고 |
