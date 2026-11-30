//! 하위 프로세스 격리 디코드(기능 `svg`·`avif`, 설계 `docs/design/subprocess-isolation.md`, D-179·D-180~). 자기 실행 파일을 `--decode-worker`로 다시 실행해
//! 입력 바이트를 stdin으로 보내고 RGBA8 결과를 stdout으로 받는다. abort·메모리·시간 폭탄은 자식만 죽인다.
//! 시험용 자식 진입: 시험 바이너리(`tests/isolate.rs`, `harness = false`)가 자기 `main`에서 `--decode-worker`를 보고 환경 변수로 가짜 동작을 고른다. libtest의 자기 재실행은
//! stdout에 "running 1 test"를 찍어 운영 프로토콜(머리가 곧바로 `TVR1`)을 오염시키므로, 프로토콜을 시험 때문에 느슨하게 하지 않으려고 libtest 밖에서 돈다(D-181).

mod protocol;
mod rss;
mod runner;
mod worker;

use crate::pixels::DecodedImage;

pub use protocol::Expect;
pub use rss::rss_kib;
pub use runner::{Diagnostics, MAX_BACKGROUND, MAX_CHILDREN, WorkerCmd, diagnostics, run};
pub use worker::{worker_main, worker_main_with_timeout};

/// 자식이 돌려준 결과: 색 변환 전 RGBA8 + 프로파일·전달 함수, 그리고 부모가 `color::to_target`에 넘길 원본 채널 수(1~4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Isolated {
    pub image: DecodedImage,
    pub channels: u8,
}

#[cfg(test)]
mod tests_protocol;
#[cfg(test)]
mod tests_worker;
