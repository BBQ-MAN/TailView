---
name: viewer-verify
description: 이미지 뷰어의 검증 방법. verify.sh 품질 관문(fmt·clippy·test·계층·build, Windows 컴파일 확인), 헤드리스 스모크, 성능 벤치 실행과 기록, 실기기(macOS·Windows) 체크리스트 운영. 빌드·테스트를 돌리거나, 성능을 재거나, 실기기 확인을 준비할 때 쓴다.
---

# 뷰어 검증

## 1. 환경

- Rust: Homebrew rustup. `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` (verify.sh가 대신 한다).
- 툴체인: `rust-toolchain.toml`(stable + rustfmt + clippy).
- `target/`은 이 프로젝트 안. verify.sh가 `CARGO_TARGET_DIR`를 프로젝트 `target/`으로 고정한다. 병렬 에이전트가 동시에 빌드하면 직접 `cargo`를 부를 때 에이전트마다 `CARGO_TARGET_DIR=target/agent-<n>`을 쓴다.
- Windows 타깃: `rustup target add x86_64-pc-windows-msvc`. 이 Mac에서는 **컴파일 확인만** 된다(MSVC 링커 없음).

## 2. 품질 관문

```bash
./verify.sh            # fmt → clippy -D warnings → test → layers → build
./verify.sh --windows  # + cargo check --target x86_64-pc-windows-msvc
```

| 종료 코드 | 뜻 |
|-----------|-----|
| 0 | 통과 |
| 1 | 실패. 로그 `_workspace/build/verify_*.log` |
| 2 | cargo 없음 |

- 헤드리스 스모크: `crates/ui-egui/tests/smoke.rs`. 창·GPU 없이 egui 프레임을 돌린다. 화면 코드는 `ViewerApp::draw(&mut egui::Ui)`를 거치게 해서 이 테스트가 같은 경로를 타게 한다.
- CI 초안: `.github/workflows/ci.yml`(macOS·Windows에서 `./verify.sh`). 아직 실행하지 않았다.

## 3. 성능 벤치

- 목표와 방법은 `docs/design/performance.md`가 기준이다. ECC `ecc:benchmark-methodology`(측정 원칙), `ecc:benchmark`(실행·회귀 비교)를 따른다.
- 코어 벤치는 `crates/core/benches/`(M1에서 도입, 하네스 크레이트는 라이선스 확인 후 결정). 입력은 코드로 생성한 이미지(`docs/assets.md`).
- 수치는 `docs/design/performance.md` "측정 기록" 표에 날짜·기기·빌드 종류와 함께 적는다. 기준선 대비 10% 넘게 나빠지면 `ecc:performance-optimizer`를 부른다.

## 4. 화면 확인

- 지금: 앱 실행(`cargo run -p tailview-ui`) 후 사람이 본다. 이 Mac의 셸에는 화면 녹화 권한이 없어 `screencapture`가 실패했다(2026-11-03).
- 계획(M1): deckcraft처럼 **제어 채널**(로컬 포트, JSON 줄)로 명령 실행·스크린샷을 받는다. eframe 자체 스크린샷 기능을 써서 OS 권한 없이 PNG를 남긴다. 저장 위치는 `_workspace/gan/<M>/screens/`.

## 5. 실기기 체크리스트

- `docs/checklists/device-checklist.md`에 항목을 쌓는다(마일스톤 id, 확인 방법, 기대 결과, 결과 칸).
- 개발이 끝난 뒤 한 번에 확인한다(사용자 방침). Windows 자동화는 ECC `ecc:windows-desktop-e2e` 스킬을 참고한다.
