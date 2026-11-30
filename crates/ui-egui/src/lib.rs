//! egui UI 크레이트. 화면은 코어 상태를 읽고, 바꿀 때는 코어 명령을 부른다.
//! `ViewerApp::draw`는 `eframe::Frame` 없이도 돌아서 창 없는 스모크 테스트가 같은 경로를 탄다.

pub mod app;
pub mod cli;
pub mod clip;
#[cfg(feature = "control")]
pub mod control;
pub mod crash;
pub mod input;
pub mod renderer;
pub mod system;

pub use app::ViewerApp;

use tailview_core::{Lang, MsgKey, text};

/// 창 제목: ko "꼬리보기 <버전>", en "TailView <버전>"(문구 표 `AppName`).
pub fn window_title(lang: Lang) -> String {
    format!(
        "{} {}",
        text(lang, MsgKey::AppName),
        tailview_core::version()
    )
}

/// 파일 이름 뒤에 "(1920×1080, 2.3 MB)" 같은 정보를 붙인 창 제목(#D5). `details`가 없으면 `window_title_for`와 같다.
pub fn window_title_with(lang: Lang, file_name: Option<&str>, details: Option<&str>) -> String {
    match (file_name, details) {
        (Some(name), Some(d)) => format!("{name} ({d}) - {}", window_title(lang)),
        _ => window_title_for(lang, file_name),
    }
}

/// 창 제목에 현재 파일 이름을 앞에 붙인다: "사진 10.png - 꼬리보기 0.1.0". 파일이 없으면 `window_title`과 같다.
pub fn window_title_for(lang: Lang, file_name: Option<&str>) -> String {
    match file_name {
        Some(name) => format!("{name} - {}", window_title(lang)),
        None => window_title(lang),
    }
}
