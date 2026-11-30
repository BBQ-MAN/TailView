# 꼬리보기 (TailView)

<p align="center"><img src="docs/images/readme-hero.png" alt="꼬리보기 (TailView)" width="720"></p>

Windows·macOS용 이미지 뷰어. Rust 네이티브 + egui/eframe(wgpu 렌더러). 한국어 UI 우선, 영어 지원.

> **상태:** MVP(M1~M3) 코드 완료, 실기기 확인 대기(2026-11-19). 한 장·폴더 보기, 애니메이션, 삭제(휴지통), 설정, 도움말, macOS .app 패키징. 다음: M4 압축·만화. 검토 보고서: [docs/review/tailview-review-20261119.html](docs/review/tailview-review-20261119.html)

## 주요 화면

<table>
<tr><td align="center"><img src="docs/images/screens/01-view.png" width="240"><br><sub>사진 보기: 한 장 보기, 폴더 안에서 넘기기</sub></td><td align="center"><img src="docs/images/screens/02-thumbnails.png" width="240"><br><sub>썸네일 선택기: 천 장 폴더도 빠르게 탐색</sub></td><td align="center"><img src="docs/images/screens/03-spread-archive.png" width="240"><br><sub>압축 파일(CBZ) 두 쪽 보기</sub></td></tr>
<tr><td align="center"><img src="docs/images/screens/04-webtoon.png" width="240"><br><sub>웹툰 모드: 세로 이어 보기</sub></td><td align="center"><img src="docs/images/screens/05-metadata.png" width="240"><br><sub>메타데이터: EXIF·XMP·AI 프롬프트</sub></td><td align="center"><img src="docs/images/screens/06-convert.png" width="240"><br><sub>일괄 변환: 형식·크기·저장 위치</sub></td></tr>
</table>

> 화면은 저장소의 합성 테스트 이미지로 찍었다(개인 파일 없음).

## 계획

- 제품 계획·MVP: [docs/plan.md](docs/plan.md)
- 벤치마킹(반디뷰, 공개 자료·클린룸): [docs/benchmark/bandiview.md](docs/benchmark/bandiview.md)
- 마일스톤: [docs/design/milestones.md](docs/design/milestones.md) — M1 한 장 보기 → M2 폴더 탐색 → M3 MVP 마감 → M4 압축·만화 → …
- 성능 목표(숫자)와 측정법: [docs/design/performance.md](docs/design/performance.md)
- 결정 기록: [docs/decisions.md](docs/decisions.md)

## 개발 환경

| 항목 | 요구 사항 |
|------|-----------|
| Rust | rustup. `rust-toolchain.toml`이 stable + rustfmt + clippy를 고정한다. **최소 1.99**(워크스페이스 `rust-version`, JPEG XR 크레이트 `jxr`의 MSRV, D-116). 이 Mac은 Homebrew rustup(`/opt/homebrew/opt/rustup/bin`) |
| macOS | Apple Silicon 또는 Intel. 추가 의존성 없음 |
| Windows | MSVC 빌드 도구. 이 Mac에서는 `cargo check --target x86_64-pc-windows-msvc`까지만 확인 |
| (선택 기능) `svg` | SVG(`--features svg`, 기본 꺼짐: resvg는 렌더를 취소할 수 없어 시간·메모리 폭탄이 스레드를 쥔 채 남는다, D-158). **켠 빌드는 선검사를 모두 통과해도 시간·메모리 폭탄이 남을 수 있고, 프로세스 abort가 가능한 입력이 알려져 있었으며 같은 부류의 미지의 입력이 남아 있을 수 있다**(작은 파일 하나로 abort한 사례: 기울인 변환 + 큰 필터 영역, 문자 참조로 쓴 각도, `use` 누적 기울임, 큰 `<pattern>` 타일. D-177의 선검사가 이 부류와 알려진 변형을 렌더 전에 거부하지만 모든 입력을 열거하지 못한다). **안전한 부분집합만 받는다**: 필터 레이어가 캔버스의 64배를 넘는 문서, 필터 거는 요소 512개 초과·프리미티브 64개 초과·흐림 반경 256 초과, 한 변이 캔버스의 2배를 넘는 `<pattern>` 타일, 규칙 하나에 선언 256개 초과, DOCTYPE 사용자 정의 엔티티를 속성 값·`<style>`에서 쓰는 문서는 `TooLarge`/`Corrupt`로 거부한다(실제 SVG 일부가 거부될 수 있다. 범주 전체는 D-177). 못 막는 것: 상한 안에서도 렌더가 30초 이상 걸리는 문서(취소 불가), 시스템 글꼴 로딩(183 MiB·1.7 s), 의존 크레이트의 알려지지 않은 패닉·abort. 켜는 조건 = 하위 프로세스 격리(사용자 판단 대기): 켠 빌드를 내보내지 않는다 |
| nasm (선택) | **정지 AVIF 기능(`--features avif`, 기본 꺼짐: rav1d가 깨진 AV1 입력에서 프로세스를 abort한다, D-152)을 x86_64에서 켤 때만** nasm ≥ 2.14가 필요하다(`brew install nasm`·`choco install nasm`). 없으면 "NASM build failed"로 빌드가 멈춘다(x86_64-apple-darwin·x86_64-pc-windows-msvc `cargo check`로 확인). arm64 빌드는 순수 Rust라 필요 없다. 기본 빌드는 nasm을 쓰지 않는다 |

## 빌드와 검증

```bash
./verify.sh            # fmt --check → clippy -D warnings → test → 계층 검사 → build
./verify.sh --windows  # + Windows 타깃 컴파일 확인
cargo run --release -p tailview-ui -- <이미지 또는 폴더>   # 실행
```

| 종료 코드 | 뜻 |
|-----------|-----|
| 0 | 통과 |
| 1 | 실패. 로그는 `_workspace/build/verify_*.log` |
| 2 | cargo 없음 |

macOS 앱 번들: `scripts/package-macos.sh` → `target/package/tailview.app`(release, ad-hoc 서명, 구조 검사 `scripts/check-package-macos.sh`). 아이콘은 `scripts/make-icons.sh`가 `assets/icon-1024.png`에서 만든다(결정 D-42).

CI 초안: `.github/workflows/ci.yml`(macOS·Windows에서 `./verify.sh`). 아직 실행하지 않았다.

## 구조

```
crates/core/        tailview-core: 디코딩·캐시·탐색·명령. egui에 의존하지 않는다
crates/ui-egui/     tailview-ui: eframe 창, 바이너리 tailview, 헤드리스 스모크 테스트
docs/               계획·설계·벤치마킹·결정·체크리스트·검토 보고서
evals/              하네스 시나리오
.claude/            개발 하네스(ECC 기반)
verify.sh           품질 관문
```

## 개발 방식: Claude Code 하네스 (ECC 기반)

"개발 시작", "다음 마일스톤", "AVIF 지원 추가", "버그 수정"처럼 요청하면 `imageviewer-orchestrator` 스킬이 진행한다.

| 단계 | 내용 | 담당 |
|------|------|------|
| 1 명세 | 벤치마킹·라이브러리 조사 | `benchmark-researcher`, `codec-license-analyst` |
| 2 설계 | 구조·마일스톤 | `ecc:architect`, `ecc:planner` |
| 3 설계 검증 | 계층·입력 보안·접근성 | `ecc:architect`, `ecc:security-reviewer`, `ecc:a11y-architect` |
| 4 구현 | TDD, 생성자 | `ecc:tdd-guide`, `ecc:rust-build-resolver` |
| 5 평가·리뷰 | GAN 평가자 + ECC 리뷰 | `viewer-evaluator`, `ecc:rust-reviewer`, `ecc:security-reviewer`, `ecc:silent-failure-hunter` |
| 6 검증 | verify.sh, 성능 벤치 | `viewer-verify`, `ecc:performance-optimizer` |
| 7 보고 | HTML 검토 보고서, 결정 대기 | 메인 |

일반 기술은 ECC(`ecc@ecc` 2.2.3, 사용자 범위 플러그인)에 연결하고 프로젝트에는 도메인 지식만 둔다. 하네스 설명과 변경 이력은 [CLAUDE.md](CLAUDE.md).

## 원칙

- **Never crash:** 비테스트 코드에 `unwrap`·`expect`·`panic`·직접 인덱싱·`unsafe` 금지(워크스페이스 lint). 입력 파일은 적대적으로 다룬다([SECURITY.md](SECURITY.md)).
- **라이선스:** 퍼미시브 우선. GPL/LGPL 코드 복사 금지. 원 출처로 확인 못 한 라이브러리는 쓰지 않는다.
- **클린룸:** 경쟁 앱의 아이콘·화면·문구를 복제하지 않는다. 자산은 직접 만든 것만([docs/assets.md](docs/assets.md)).
