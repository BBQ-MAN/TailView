# 프로젝트 메모 (오래 가는 사실만)

- Rust: Homebrew rustup. cargo는 `/opt/homebrew/opt/rustup/bin`에 있고 PATH에 없다. verify.sh가 PATH를 더한다.
- `target/`은 프로젝트 안에만 둔다(verify.sh가 `CARGO_TARGET_DIR` 고정).
- Windows는 이 Mac에서 `cargo check --target x86_64-pc-windows-msvc`까지만 된다(2026-11-03 통과). 링크·실행은 실기기.
- 이 Mac의 셸에는 화면 녹화 권한이 없다(`screencapture` 실패). UI 확인은 M1의 제어 채널 스크린샷으로 한다.
- eframe 0.37: `App::ui(&mut self, ui, frame)`가 필수 메서드다. 헤드리스 테스트는 `Context::run_ui` 후 `textures_delta.clear()`를 해야 epaint가 패닉하지 않는다.
- egui 0.37 기본 글꼴에 한글이 없다. eframe `system_fonts`가 OS 글꼴로 채운다(D-06).
- egui-wgpu는 텍스처 한 변을 8192로 요청한다. 큰 이미지는 축소본 + 타일.
- 참고 저장소(deckcraft, TimemoreDotScaleApp, JLPTStudyApp)는 읽기 전용. 훅이 쓰기를 막는다.
