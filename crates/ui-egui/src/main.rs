// 릴리스 빌드의 Windows에서 콘솔 창을 띄우지 않는다.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tailview_core::Lang;
use tailview_ui::cli::{
    escape_control, parse_args, session_settings, start_lang, start_lang_with, usage_message,
};
use tailview_ui::crash::{run_guarded, silence_panic_messages};
use tailview_ui::{app, window_title};

fn main() -> ExitCode {
    // 하위 프로세스 디코드 자식(ISO-3, 설계 3.1): 창·설정·패닉 훅보다 앞서, stdin/stdout만으로 일하고 끝난다. 기능 `svg`·`avif`를 끈 빌드에는 이 분기가 없다.
    #[cfg(any(feature = "svg", feature = "avif"))]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == "--decode-worker")
    {
        let code =
            tailview_core::isolate::worker_main(std::io::stdin().lock(), std::io::stdout().lock());
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    // 기본 훅은 패닉 메시지(경로 포함 가능)를 stderr에 찍는다. 안내는 아래 `run_guarded`가 낸다.
    silence_panic_messages();
    let start = Instant::now();
    let args = parse_args(std::env::args_os().skip(1));
    // 사용법 오류(--interval 값·옵션 충돌 등)는 창을 열지 않고 종료 코드 2로 끝낸다. 사용자가 적은 값은 제어 문자를 이스케이프해 낸다.
    if let Some(error) = &args.usage_error {
        let (lang, _) = start_lang();
        eprintln!("{}", usage_message(lang, error));
        return ExitCode::from(2);
    }
    for option in &args.unknown {
        eprintln!("tailview: unknown option {}", escape_control(option));
    }
    // 설정은 한 번 읽는다(없거나 망가졌으면 기본값). 경로는 어디에도 찍지 않는다. `--control`·벤치는 사용자 설정을
    // 읽지도 쓰지도 않는다(`TAILVIEW_SETTINGS_DIR`가 있으면 그 폴더만). 쓸 수 없는 파일은 덮어쓰지 않는다.
    let (settings, dir) = session_settings(&args, &|k| std::env::var_os(k));
    let (lang, os_lang) = start_lang_with(settings.lang);
    // UI 스레드 패닉도 안내 후 종료 코드로 끝낸다(S5).
    let code = run_guarded(lang, &mut std::io::stderr(), || {
        run(lang, os_lang, args, start, settings, dir).map_err(|e| e.to_string())
    });
    ExitCode::from(code)
}

fn run(
    lang: Lang,
    os_lang: Option<Receiver<Lang>>,
    args: tailview_ui::cli::Args,
    start: Instant,
    settings: tailview_core::Settings,
    dir: Option<std::path::PathBuf>,
) -> eframe::Result {
    let title = window_title(lang);
    let (w, h) = settings.window.unwrap_or((1024, 768));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&title)
        .with_inner_size([w as f32, h as f32]);
    // 키오스크는 처음부터 전체 화면·테두리 없음(창이 떴다가 바뀌는 깜박임이 없게).
    if args.show.kiosk {
        viewport = viewport.with_fullscreen(true).with_decorations(false);
    }
    // 창 아이콘(assets/icon-256.png, scripts/make-icons.sh가 원본에서 만든다). 못 읽어도 기본 아이콘으로 계속한다.
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    // 앱 이름은 저장 폴더 등 내부 식별자라 번역하지 않는다.
    eframe::run_native(
        "tailview",
        options,
        Box::new(move |cc| {
            app::from_creation(cc, lang, os_lang, args, start, settings, dir)
                .map(|a| Box::new(a) as Box<dyn eframe::App>)
                .map_err(Into::into)
        }),
    )
}
