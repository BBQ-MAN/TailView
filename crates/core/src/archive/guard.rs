//! 압축 풀기의 작업 문맥(취소·시간 상한·풀림량 합계)과 그것을 읽기 쪽에서 강제하는 `Guard`.

use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{MAX_RATIO, MAX_TOTAL_BYTES, RATIO_FREE_BYTES, WORK_TIME};

/// 한 번 열기(또는 항목 하나 읽기)가 풀어 낸 바이트의 합계와 상한. 복제하면 같은 합계를 나눠 쓴다(중첩 합산).
#[derive(Debug)]
struct Budget {
    used: AtomicU64,
    limit: u64,
}

/// 풀기 작업의 문맥: 취소 표지, 시간 상한, 풀림량 합계. 압축을 읽는 모든 곳이 이것을 통과한다.
#[derive(Clone, Debug)]
pub struct ReadCtx {
    cancel: CancelToken,
    /// 마감은 이 시각(`base`)으로부터의 나노초다. 복제와 공유되고 `touch`로 늦출 수 있다(이어 풀기가 항목을 하나
    /// 내놓을 때마다 "10초 안에 진행이 있어야 한다"로 늦춘다).
    base: Instant,
    deadline_ns: Arc<AtomicU64>,
    budget: Arc<Budget>,
}

impl Default for ReadCtx {
    fn default() -> Self {
        Self::new(CancelToken::default(), Instant::now() + WORK_TIME)
    }
}

impl ReadCtx {
    /// 취소 표지와 마감 시각으로 만든다. 풀림량 상한은 2 GiB.
    pub fn new(cancel: CancelToken, deadline: Instant) -> Self {
        let base = Instant::now();
        let ns = deadline.saturating_duration_since(base).as_nanos();
        Self {
            cancel,
            base,
            deadline_ns: Arc::new(AtomicU64::new(u64::try_from(ns).unwrap_or(u64::MAX))),
            budget: Arc::new(Budget {
                used: AtomicU64::new(0),
                limit: MAX_TOTAL_BYTES,
            }),
        }
    }

    /// 지금부터 `timeout` 안에 끝나야 하는 문맥.
    pub fn with_timeout(cancel: CancelToken, timeout: Duration) -> Self {
        Self::new(cancel, Instant::now() + timeout)
    }

    /// 풀림량 상한을 낮춘 새 문맥(합계는 처음부터 센다). 시험과 더 작은 상한이 필요한 곳용.
    #[must_use]
    pub fn with_total_limit(&self, limit: u64) -> Self {
        Self {
            cancel: self.cancel.clone(),
            base: self.base,
            deadline_ns: Arc::clone(&self.deadline_ns),
            budget: Arc::new(Budget {
                used: AtomicU64::new(0),
                limit: limit.min(MAX_TOTAL_BYTES),
            }),
        }
    }

    /// 마감을 지금부터 `within` 뒤로 옮긴다(진행이 있었을 때).
    pub fn touch(&self, within: Duration) {
        let at = self.base.elapsed().saturating_add(within);
        self.deadline_ns.store(
            u64::try_from(at.as_nanos()).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
    }

    /// 이 문맥에 묶인 취소 표지(복제).
    pub fn cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }

    /// 취소·시간 초과를 확인한다.
    pub fn check(&self) -> Result<(), ViewerError> {
        self.cancel.check()?;
        let now = u64::try_from(self.base.elapsed().as_nanos()).unwrap_or(u64::MAX);
        if now >= self.deadline_ns.load(Ordering::Relaxed) {
            return Err(ViewerError::new(ErrorKind::Timeout, "archive work time"));
        }
        Ok(())
    }

    /// `n`바이트를 풀었다고 합계에 더한다. 상한을 넘으면 `ArchiveBomb`.
    pub fn charge(&self, n: u64) -> Result<(), ViewerError> {
        let before = self.budget.used.fetch_add(n, Ordering::Relaxed);
        if before.saturating_add(n) > self.budget.limit {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "total extracted bytes exceed limit",
            ));
        }
        Ok(())
    }

    /// 지금까지 합계(시험·측정용).
    pub fn used(&self) -> u64 {
        self.budget.used.load(Ordering::Relaxed)
    }
}

/// `ViewerError`를 `io::Error`에 실어 `Read` 안에서 올린다.
pub(super) fn to_io(e: ViewerError) -> io::Error {
    io::Error::other(e)
}

/// `io::Error`에서 우리 오류를 꺼낸다. 없으면 입출력 종류로 분류한다(잘림·형식 위반은 `Corrupt`).
pub(super) fn from_io(e: io::Error) -> ViewerError {
    if let Some(inner) = e.get_ref().and_then(|i| i.downcast_ref::<ViewerError>()) {
        return inner.clone();
    }
    match e.kind() {
        // 디코더(xz 등)가 사전·메모리 한도를 넘는 선언을 거부할 때의 종류다. 한도 위반이므로 폭탄으로 본다.
        io::ErrorKind::OutOfMemory => {
            ViewerError::new(ErrorKind::ArchiveBomb, "decoder memory limit")
        }
        // 디코더 크레이트(lzma-rust2 등)는 깨진 입력을 `io::Error::other`로 올린다. 읽기 장치 오류는 이 종류로 오지 않는다.
        io::ErrorKind::Unsupported => {
            ViewerError::new(ErrorKind::UnsupportedArchive, "unsupported by the decoder")
        }
        io::ErrorKind::UnexpectedEof
        | io::ErrorKind::InvalidData
        | io::ErrorKind::InvalidInput
        | io::ErrorKind::Other => ViewerError::new(ErrorKind::Corrupt, format!("{:?}", e.kind())),
        _ => ViewerError::from(e),
    }
}

/// 압축된 입력이 읽힌 바이트 수를 센다(압축률 검사의 분모).
#[derive(Debug)]
pub(super) struct CountRead<R> {
    inner: R,
    count: Arc<AtomicU64>,
}

impl<R> CountRead<R> {
    pub(super) fn new(inner: R) -> (Self, Arc<AtomicU64>) {
        let count = Arc::new(AtomicU64::new(0));
        (
            Self {
                inner,
                count: Arc::clone(&count),
            },
            count,
        )
    }
}

impl<R: Read> Read for CountRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.count.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

impl<R: Seek> Seek for CountRead<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// 풀린 쪽 스트림을 감싸 읽을 때마다 취소·시간·합계(·압축률)를 확인한다.
pub(super) struct Guard<R> {
    inner: R,
    ctx: ReadCtx,
    /// 압축된 입력이 읽힌 바이트(있으면 압축률 검사).
    packed: Option<Arc<AtomicU64>>,
    out: u64,
}

impl<R> Guard<R> {
    pub(super) fn new(inner: R, ctx: &ReadCtx) -> Self {
        Self {
            inner,
            ctx: ctx.clone(),
            packed: None,
            out: 0,
        }
    }

    /// 압축률(풀린 크기 16 MiB 초과일 때 1:200)을 이 입력 카운터로 검사한다.
    #[must_use]
    pub(super) fn with_ratio(mut self, packed: Arc<AtomicU64>) -> Self {
        self.packed = Some(packed);
        self
    }
}

impl<R: Read> Read for Guard<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(to_io)?;
        let n = self.inner.read(buf)?;
        self.out = self.out.saturating_add(n as u64);
        self.ctx.charge(n as u64).map_err(to_io)?;
        if let Some(packed) = &self.packed
            && self.out > RATIO_FREE_BYTES
        {
            let packed = packed.load(Ordering::Relaxed).max(1);
            if self.out / MAX_RATIO > packed {
                return Err(to_io(ViewerError::new(
                    ErrorKind::ArchiveBomb,
                    "compression ratio exceeds limit",
                )));
            }
        }
        Ok(n)
    }
}

/// 풀린 내용을 `want`바이트까지 읽어 `Vec`으로 돌려준다. 선언 크기만큼 미리 잡지 않고(`try_reserve`) 읽으면서 키운다.
/// `declared`보다 많거나 적으면 `Corrupt`(헤더 선언이 거짓).
pub(super) fn read_declared(
    r: &mut dyn Read,
    declared: u64,
    prefix: Option<usize>,
) -> Result<Vec<u8>, ViewerError> {
    let want = prefix.map_or(declared, |p| declared.min(p as u64));
    let oom = |_| ViewerError::new(ErrorKind::OutOfMemory, "archive entry buffer");
    const CHUNK: usize = 64 * 1024;
    let mut buf: Vec<u8> = Vec::new();
    // 읽는 만큼만 키운다(거짓 선언이 큰 할당을 만들지 못한다). 성장은 배증이되 `want`를 넘지 않아 용량이 선언의
    // 2배가 되지 않는다. 64 KiB 조각으로 읽는다.
    let mut chunk = vec![0u8; CHUNK];
    loop {
        let have = buf.len() as u64;
        let room = want.saturating_sub(have);
        if room == 0 {
            break;
        }
        let take = usize::try_from(room).map_or(CHUNK, |r| r.min(CHUNK));
        let part = chunk.get_mut(..take).unwrap_or(&mut []);
        // 깨진 `Read`가 버퍼보다 많이 읽었다고 해도 버퍼 길이로 자른다(안 그러면 아무것도 안 붙이고 되풀이한다).
        let n = r.read(part).map_err(from_io)?.min(part.len());
        if n == 0 {
            break;
        }
        if buf.capacity().saturating_sub(buf.len()) < n {
            let grow =
                usize::try_from(room).map_or(buf.len().max(CHUNK), |r| r.min(buf.len().max(CHUNK)));
            buf.try_reserve_exact(grow.max(n)).map_err(oom)?;
        }
        buf.extend_from_slice(part.get(..n).unwrap_or(&[]));
    }
    if (buf.len() as u64) < want {
        return Err(ViewerError::new(
            ErrorKind::Corrupt,
            "entry is shorter than its declared size",
        ));
    }
    // 전부 읽었으면 한 바이트 더 읽어 선언보다 큰지 본다(앞쪽만 읽을 때는 거기서 멈춘다).
    if want == declared {
        let n = r
            .read(chunk.get_mut(..1).unwrap_or(&mut []))
            .map_err(from_io)?;
        if n > 0 {
            return Err(ViewerError::new(
                ErrorKind::Corrupt,
                "entry is larger than its declared size",
            ));
        }
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn guard_stops_on_cancel_and_on_deadline() {
        let token = CancelToken::default();
        let ctx = ReadCtx::new(token.clone(), Instant::now() + Duration::from_secs(60));
        let mut g = Guard::new(Cursor::new(vec![1u8; 100]), &ctx);
        let mut b = [0u8; 10];
        assert_eq!(g.read(&mut b).unwrap(), 10);
        token.cancel();
        assert_eq!(
            from_io(g.read(&mut b).unwrap_err()).kind,
            ErrorKind::Cancelled
        );
        let late = ReadCtx::new(CancelToken::default(), Instant::now());
        let mut g = Guard::new(Cursor::new(vec![1u8; 100]), &late);
        assert_eq!(
            from_io(g.read(&mut b).unwrap_err()).kind,
            ErrorKind::Timeout
        );
    }

    #[test]
    fn total_budget_is_shared_between_clones_and_enforced() {
        let ctx = ReadCtx::default().with_total_limit(100);
        let other = ctx.clone();
        let mut a = Guard::new(Cursor::new(vec![0u8; 80]), &ctx);
        let mut b = Guard::new(Cursor::new(vec![0u8; 80]), &other);
        let mut buf = [0u8; 80];
        assert_eq!(a.read(&mut buf).unwrap(), 80);
        let err = from_io(b.read(&mut buf).unwrap_err());
        assert_eq!(err.kind, ErrorKind::ArchiveBomb);
        assert!(ctx.used() > 100);
    }

    #[test]
    fn ratio_guard_rejects_only_above_the_free_size() {
        // 16 MiB 이하는 압축률과 무관하다(절대 상한만).
        let ctx = ReadCtx::default();
        let packed = Arc::new(AtomicU64::new(1));
        let mut small = Guard::new(io::repeat(0).take(RATIO_FREE_BYTES), &ctx).with_ratio(packed);
        assert!(io::copy(&mut small, &mut io::sink()).is_ok());
        // 그보다 크고 1:200을 넘으면 거부.
        let packed = Arc::new(AtomicU64::new(10));
        let mut big =
            Guard::new(io::repeat(0).take(RATIO_FREE_BYTES * 2), &ctx).with_ratio(packed.clone());
        let err = from_io(io::copy(&mut big, &mut io::sink()).unwrap_err());
        assert_eq!(err.kind, ErrorKind::ArchiveBomb);
        // 입력이 충분히 읽혔으면 통과.
        packed.store(RATIO_FREE_BYTES, Ordering::Relaxed);
        let mut ok = Guard::new(io::repeat(0).take(RATIO_FREE_BYTES * 2), &ctx).with_ratio(packed);
        assert!(io::copy(&mut ok, &mut io::sink()).is_ok());
    }

    #[test]
    fn read_declared_is_exact_and_does_not_trust_the_declaration() {
        let mut r = Cursor::new(vec![7u8; 10]);
        assert_eq!(read_declared(&mut r, 10, None).unwrap(), vec![7u8; 10]);
        // 선언이 실제보다 작다: 읽는 쪽이 자른다.
        let mut r = Cursor::new(vec![7u8; 10]);
        assert_eq!(
            read_declared(&mut r, 5, None).unwrap_err().kind,
            ErrorKind::Corrupt
        );
        // 선언이 실제보다 크다(거대한 선언): 할당하지 않고 오류로 끝난다.
        let mut r = Cursor::new(vec![7u8; 10]);
        assert_eq!(
            read_declared(&mut r, 200 * 1024 * 1024, None)
                .unwrap_err()
                .kind,
            ErrorKind::Corrupt
        );
        // 앞부분만.
        let mut r = Cursor::new(vec![7u8; 10]);
        assert_eq!(read_declared(&mut r, 10, Some(4)).unwrap(), vec![7u8; 4]);
        let mut r = Cursor::new(Vec::<u8>::new());
        assert_eq!(read_declared(&mut r, 0, None).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn read_declared_never_holds_more_capacity_than_the_declared_size() {
        // 크기가 2의 거듭제곱이 아니어도 배증 성장이 선언의 2배를 잡지 않는다(서비스·캐시 예산은 이 길이만 센다).
        for n in [1usize, 65_535, 65_537, 300_000, 1_000_003] {
            let mut r = Cursor::new(vec![9u8; n]);
            let v = read_declared(&mut r, n as u64, None).unwrap();
            assert_eq!(v.len(), n);
            assert!(v.capacity() <= n, "{n}: capacity {}", v.capacity());
        }
        // 앞쪽만 읽을 때도 그 양을 넘지 않는다.
        let mut r = Cursor::new(vec![9u8; 500_000]);
        let v = read_declared(&mut r, 500_000, Some(100_001)).unwrap();
        assert!(v.capacity() <= 100_001, "{}", v.capacity());
        // 선언보다 큰 스트림은 한 바이트 더 읽어 알아챈다(잘못 많이 잡지 않는다).
        let mut r = Cursor::new(vec![9u8; 300_001]);
        assert_eq!(
            read_declared(&mut r, 300_000, None).unwrap_err().kind,
            ErrorKind::Corrupt
        );
    }

    #[test]
    fn io_errors_keep_our_error_and_classify_the_rest() {
        let e = to_io(ViewerError::new(ErrorKind::ArchiveBomb, "x"));
        assert_eq!(from_io(e).kind, ErrorKind::ArchiveBomb);
        assert_eq!(
            from_io(io::Error::from(io::ErrorKind::UnexpectedEof)).kind,
            ErrorKind::Corrupt
        );
        assert_eq!(
            from_io(io::Error::from(io::ErrorKind::NotFound)).kind,
            ErrorKind::NotFound
        );
    }
}
