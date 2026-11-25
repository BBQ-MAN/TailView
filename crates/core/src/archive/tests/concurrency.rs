//! 동시 접근·복사·거짓 `Read` 시험(M4 수정 3회차: H-1·M-7·M-8·L-13). 가짜 백엔드로 시간 의존을 줄였다.

use super::super::testgen::{self as mk, T};
use super::super::*;
use crate::cancel::CancelToken;
use crate::error::ErrorKind;
use crate::testutil::TempDir;
use std::io::Read;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// 지연 뒤 언제나 손상으로 끝나는 솔리드 백엔드(깨진 7z·tar.gz 흉내).
struct Breaks(Duration);

impl Backend for Breaks {
    fn read(
        &self,
        _src: Box<dyn ReadSeek>,
        _pos: usize,
        _prefix: Option<usize>,
        _ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        Err(ViewerError::new(ErrorKind::Internal, "solid only"))
    }
    fn is_solid(&self) -> bool {
        true
    }
    fn read_solid(
        &self,
        _src: Box<dyn ReadSeek>,
        _pos: usize,
        _plan: &SolidPlan,
        _ctx: &ReadCtx,
        _sink: solid::Sink<'_>,
    ) -> Result<(), ViewerError> {
        std::thread::sleep(self.0);
        Err(ViewerError::new(ErrorKind::Corrupt, "broken block"))
    }
}

#[test]
fn two_requests_for_different_positions_both_see_the_corrupt_error_not_a_timeout() {
    let backend: Arc<dyn Backend> = Arc::new(Breaks(Duration::from_millis(60)));
    let origin = Origin::Memory(Arc::new(Vec::new()));
    for round in 0..10 {
        let shared = solid::SolidShared::new(1 << 20);
        let started = Instant::now();
        let ask = |pos: usize, wait_ms: u64| {
            let (shared, backend, origin) =
                (Arc::clone(&shared), Arc::clone(&backend), origin.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(wait_ms));
                let ctx = ReadCtx::with_timeout(CancelToken::default(), Duration::from_secs(2));
                shared
                    .fetch(&backend, &origin, pos, 10, None, &ctx)
                    .map(|_| ())
            })
        };
        let (a, b) = (ask(5, 0), ask(7, 10));
        for (name, r) in [("5", a.join().unwrap()), ("7", b.join().unwrap())] {
            let e = r.expect_err("a broken block cannot be read");
            assert_eq!(
                e.kind,
                ErrorKind::Corrupt,
                "round {round}, pos {name}: {e:?}"
            );
        }
        assert!(started.elapsed() < Duration::from_secs(1), "round {round}");
        assert!(
            shared.passes() <= 2,
            "round {round}: {} passes",
            shared.passes()
        );
    }
}

/// 항목 하나를 내놓는 솔리드 백엔드: 내놓은 버퍼의 주소를 기억한다.
struct Gives(AtomicUsize);

impl Backend for Gives {
    fn read(
        &self,
        _src: Box<dyn ReadSeek>,
        _pos: usize,
        _prefix: Option<usize>,
        _ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        Err(ViewerError::new(ErrorKind::Internal, "solid only"))
    }
    fn is_solid(&self) -> bool {
        true
    }
    fn read_solid(
        &self,
        _src: Box<dyn ReadSeek>,
        pos: usize,
        _plan: &SolidPlan,
        _ctx: &ReadCtx,
        sink: solid::Sink<'_>,
    ) -> Result<(), ViewerError> {
        let data = vec![7u8; 100];
        self.0.store(data.as_ptr() as usize, Ordering::SeqCst);
        sink(pos, data);
        Ok(())
    }
}

#[test]
fn an_entry_too_big_for_the_solid_cache_is_moved_to_the_caller_not_copied() {
    let gives = Arc::new(Gives(AtomicUsize::new(0)));
    let archive = Archive {
        origin: Origin::Memory(Arc::new(Vec::new())),
        listing: Listing {
            kind: ArchiveKind::SevenZ,
            entries: vec![ArchiveEntryInfo {
                index: 0,
                raw_name: b"big.png".to_vec(),
                size: 100,
                encrypted: false,
                is_archive: false,
            }],
            skipped_unsafe: 0,
        },
        backend: gives.clone(),
        depth: 0,
        solid: solid::SolidShared::new(10),
    };
    let out = archive.read_entry(0, None, &ReadCtx::default()).unwrap();
    assert_eq!(out, vec![7u8; 100]);
    assert_eq!(
        out.as_ptr() as usize,
        gives.0.load(Ordering::SeqCst),
        "복사 없이 같은 버퍼"
    );
}

/// 남은 바이트를 주되 버퍼보다 5바이트 더 읽었다고 거짓말하는 `Read`(깨진 의존 크레이트 흉내).
struct Liar(usize);

impl Read for Liar {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let k = self.0.min(buf.len());
        buf.iter_mut().take(k).for_each(|b| *b = 1);
        self.0 -= k;
        Ok(if k == 0 { 0 } else { buf.len() + 5 })
    }
}

#[test]
fn a_reader_that_claims_more_bytes_than_the_buffer_does_not_hang_the_read() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(guard::read_declared(&mut Liar(100), 100, None));
    });
    let got = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("거짓 길이에 갇히면 안 된다");
    assert_eq!(got.unwrap(), vec![1u8; 100]);
}

#[test]
fn many_threads_opening_the_same_archive_at_once_share_one_open() {
    let entries: Vec<T> = (0..20_000)
        .map(|i| T::new(&format!("p{i:05}.png"), b"x"))
        .collect();
    let d = TempDir::new();
    let path = d.write("book.tar.gz", &mk::gzip(&mk::tar(&entries)));
    let threads = 16;
    let gate = Arc::new(Barrier::new(threads));
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let (gate, path) = (Arc::clone(&gate), path.clone());
            std::thread::spawn(move || {
                gate.wait();
                store::open_file(&path, &ReadCtx::default()).map(|(a, _)| a)
            })
        })
        .collect();
    let opened: Vec<Arc<Archive>> = handles
        .into_iter()
        .map(|h| h.join().unwrap().unwrap())
        .collect();
    let first = &opened[0];
    assert!(
        opened.iter().all(|a| Arc::ptr_eq(a, first)),
        "같은 압축은 한 번만 열려야 한다"
    );
}
