use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::Arc;
use tailview_cli::trash::SystemTrash;
use tailview_core::CancelToken;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let env = |k: &str| std::env::var_os(k);
    // Ctrl+C로 도중에 멈추는 길은 없다(신호 처리는 unsafe나 새 의존성이 필요해 이월, D-204): 남은 임시 파일은 다음 실행이 치운다.
    let code = tailview_cli::run(
        &args,
        &env,
        &CancelToken::default(),
        Some(Arc::new(SystemTrash::new())),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
