//! 헤드리스 스모크: 창·GPU 없이 egui 프레임을 여러 번 돌려 UI 경로가 멈추거나 패닉하지 않는지 본다.

use eframe::egui;
use std::time::Instant;
use tailview_core::Lang;
use tailview_ui::cli::Args;
use tailview_ui::{ViewerApp, window_title};

#[test]
fn draws_frames_without_window() {
    let ctx = egui::Context::default();
    let mut app = ViewerApp::new(&ctx, Lang::Ko, 4096, Args::default(), Instant::now());
    for _ in 0..3 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
        // 중앙 패널 배경이 그려졌다면 도형이 하나 이상 나온다.
        assert!(!out.shapes.is_empty());
        // GPU가 없으니 글꼴 텍스처 갱신을 버린다(epaint는 처리 안 된 갱신을 버리면 패닉한다).
        out.textures_delta.clear();
    }
}

#[test]
fn title_is_kkoriview_with_version_in_korean() {
    assert_eq!(
        window_title(Lang::Ko),
        format!("꼬리보기 {}", tailview_core::version())
    );
    assert!(window_title(Lang::Ko).starts_with("꼬리보기 "));
    assert_eq!(
        window_title(Lang::En),
        format!("TailView {}", tailview_core::version())
    );
}
