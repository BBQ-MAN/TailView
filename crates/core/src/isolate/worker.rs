//! 자식 쪽(설계 3.1·3.2·3.5): stdin에서 요청을 읽고, 같은 프로세스 디코드 경로로 풀고(색 변환 없이), stdout에 응답을 쓴다.

use super::protocol::{Request, read_request, write_failure, write_image};
use crate::decode::{DecodeOptions, decode_for_worker};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use std::io::{Read, Write};
use std::time::Duration;

/// 디코드 스레드 스택(서비스 작업자와 같다: Windows 주 스레드는 1 MiB라 깊은 재귀가 넘친다, D-161).
const STACK_BYTES: usize = 16 * 1024 * 1024;

/// 자식의 진입점: 종료 코드를 돌려준다(0 = 응답을 썼다, 성공이든 실패든). 부모가 먼저 죽어 고아가 되는 경우를 위해
/// `2 × decode_timeout` 뒤에는 스스로 끝낸다.
pub fn worker_main(stdin: impl Read, stdout: impl Write) -> i32 {
    worker_main_with_timeout(stdin, stdout, 2 * Limits::default().decode_timeout())
}

/// `worker_main`의 자체 시한을 정할 수 있는 판(시험용). 시한이 지나면 종료 코드 3으로 프로세스를 끝낸다.
#[doc(hidden)]
pub fn worker_main_with_timeout(
    stdin: impl Read,
    stdout: impl Write,
    self_timeout: Duration,
) -> i32 {
    let timer = std::thread::Builder::new()
        .name("tailview-worker-timer".into())
        .spawn(move || {
            std::thread::sleep(self_timeout);
            std::process::exit(3);
        });
    // 시한 스레드 없이는 돌지 않는다: 고아가 되어도 끝난다는 보장이 이 스레드다.
    if timer.is_err() {
        return 2;
    }
    serve(stdin, stdout)
}

/// 시한 스레드 없는 본체(같은 프로세스 시험이 쓴다).
pub(super) fn serve(mut stdin: impl Read, mut stdout: impl Write) -> i32 {
    let wrote = match handle(&mut stdin, &mut stdout) {
        Ok(()) => Ok(()),
        Err(e) => write_failure(&mut stdout, &e),
    };
    // 응답을 못 쓰면(부모가 파이프를 닫음) 할 수 있는 일이 없다.
    i32::from(wrote.is_err())
}

fn handle(stdin: &mut impl Read, stdout: &mut impl Write) -> Result<(), ViewerError> {
    let req = read_request(stdin)?;
    let input = read_input(stdin, &req)?;
    let opts = options(&req);
    let want = req.format;
    // 큰 스택 스레드에서 푼다. 패닉은 `decode_for_worker`가 `Internal`로 바꾸고, 스레드 자체가 죽어도 같은 결과다.
    let done = std::thread::Builder::new()
        .name("tailview-worker-decode".into())
        .stack_size(STACK_BYTES)
        .spawn(move || decode_for_worker(&input, want, &opts))
        .map_err(|_| ViewerError::new(ErrorKind::Internal, "decode thread"))?
        .join()
        .unwrap_or_else(|_| Err(ViewerError::new(ErrorKind::Internal, "decoder panicked")));
    let (image, channels) = done?;
    write_image(stdout, &image, channels)
}

fn options(req: &Request) -> DecodeOptions {
    DecodeOptions {
        limits: req.limits.clone(),
        level: req.level,
        screen_max_side: req.screen_max_side,
        // `isolation`은 기본값 `InProcess`로 둔다: 자식은 다시 자식을 만들지 않는다(D-185).
        ..DecodeOptions::default()
    }
}

/// 입력 `input_len` 바이트를 `take`로 읽는다(모자라면 오류). 한 번에 다 잡지 않고 읽는 만큼 늘린다.
fn read_input(stdin: &mut impl Read, req: &Request) -> Result<Vec<u8>, ViewerError> {
    let mut input = Vec::new();
    let got = stdin
        .take(req.input_len)
        .read_to_end(&mut input)
        .map_err(ViewerError::from)?;
    if got as u64 == req.input_len {
        Ok(input)
    } else {
        Err(ViewerError::new(
            ErrorKind::Internal,
            "decode worker protocol: input shorter than announced",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::{Format, Isolation};
    use crate::pixels::Level;

    /// 자식이 부모와 같은 `Worker`로 풀면 자식이 자식을 낳는다: 자식의 옵션은 항상 같은 프로세스 경로다.
    #[test]
    fn the_child_never_isolates_again() {
        let req = Request {
            format: Format::Svg,
            level: Level::Screen,
            screen_max_side: 64,
            limits: Limits::default(),
            input_len: 0,
        };
        let o = options(&req);
        assert!(matches!(o.isolation, Isolation::InProcess));
        assert!(o.deadline.is_none());
    }
}
