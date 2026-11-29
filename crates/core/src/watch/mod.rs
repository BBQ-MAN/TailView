//! 폴더 감시(#A7, D-83): 감시 크레이트 없이 주기 폴링으로 현재 폴더(하위 폴더 포함 옵션이 켜져 있으면 그 범위)나 압축 파일
//! 하나의 "서명"(디렉터리 이름 해시·항목 수, 압축 파일은 길이·mtime)이 바뀌는지 본다. 바뀌면 곧바로 알리지 않고
//! **디바운스**한다: 마지막 변화 뒤 `debounce`(≥ 300 ms) 동안 조용해야, 또는 처음 변화로부터 `max_wait`이 지나면, "다시
//! 훑기" 신호 하나로 합쳐 `Waker`를 한 번 부른다(이벤트가 수천 개여도 신호는 하나). 같은 폴링이 네트워크 폴더(이벤트가
//! 오지 않는다)에서도 그대로 동작하고, 조사가 느리면 간격을 늘려 느린 마운트를 계속 두드리지 않는다. 파일 내용만 제자리에서
//! 바뀐 경우는 폴더 서명에 안 잡히므로 `rescan_every`마다 한 번 강제로 신호를 낸다. 스레드는 이 서비스가 소유하고(코어는
//! 전역 스레드를 만들지 않는다) 버리면 멈춘다. 훑기 자체(`FolderCollection::scan`)는 신호를 받은 쪽이 작업 스레드에서 한다.

use crate::service::Waker;
use crate::source::{FileStamp, SourceId, is_rejected_path};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// 디바운스 하한. 시험에서만 낮춘다.
const MIN_DEBOUNCE: Duration = if cfg!(test) {
    Duration::from_millis(10)
} else {
    Duration::from_millis(300)
};
/// 조사 주기 하한(0으로 줘도 CPU를 태우지 않는다). 시험에서만 낮춘다.
const MIN_POLL: Duration = if cfg!(test) {
    Duration::from_millis(1)
} else {
    Duration::from_millis(250)
};
/// 폴더 서명이 훑는 항목·깊이 상한(`FolderCollection`의 S4 상한과 같다).
const MAX_ENTRIES: usize = 200_000;
const MAX_DEPTH: usize = 32;
/// 조사가 느릴 때 간격을 조사 시간의 이 배수까지 늘린다(상한 30초).
const SLOW_FACTOR: u32 = 4;
const MAX_INTERVAL: Duration = Duration::from_secs(30);

/// 무엇을 지켜보는가.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchTarget {
    /// 폴더(`recursive`면 하위 폴더까지).
    Folder { dir: PathBuf, recursive: bool },
    /// 파일 하나(압축 파일). `known`은 연 때의 지문: 이미 다르면 첫 조사에서 바로 알린다.
    File {
        path: PathBuf,
        known: Option<FileStamp>,
    },
}

/// 조사 결과 서명. 같으면 "달라진 것이 없다"고 본다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature(pub u64, pub u64);

/// 감시 설정.
#[derive(Clone, Debug)]
pub struct WatchConfig {
    /// 조사 주기(기본 1초, 250 ms 아래로는 내려가지 않는다).
    pub poll: Duration,
    /// 마지막 변화 뒤 이만큼 조용해야 신호를 낸다(기본 300 ms, 그보다 낮출 수 없다).
    pub debounce: Duration,
    /// 변화가 끝없이 이어져도 처음 변화로부터 이 시간이 지나면 신호를 낸다(기본 5초).
    pub max_wait: Duration,
    /// 서명이 같아도 이 주기로 강제 신호(기본 30초, `None`이면 없음).
    pub rescan_every: Option<Duration>,
}

impl Default for WatchConfig {
    fn default() -> Self {
        Self {
            poll: Duration::from_secs(1),
            debounce: Duration::from_millis(300),
            max_wait: Duration::from_secs(5),
            rescan_every: Some(Duration::from_secs(30)),
        }
    }
}

/// 조사 함수(시험이 가짜를 끼운다). `None`은 읽을 수 없음(폴더가 사라짐 등)이며 그것도 하나의 상태다.
pub type Probe = Arc<dyn Fn(&WatchTarget) -> Option<Signature> + Send + Sync>;

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn time_hash(t: Option<SystemTime>) -> u64 {
    t.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| {
            d.as_secs().wrapping_mul(1_000_000_007) ^ u64::from(d.subsec_nanos()) ^ 1
        })
}

fn stamp_signature(s: &FileStamp) -> Signature {
    Signature(s.len, time_hash(s.mtime))
}

/// 실제 파일 시스템 조사. 폴더는 이름 해시(순서 무관 합)와 항목 수, 파일은 길이·mtime.
pub fn fs_signature(target: &WatchTarget) -> Option<Signature> {
    match target {
        WatchTarget::File { path, .. } => {
            if is_rejected_path(path) {
                return None;
            }
            let m = std::fs::metadata(path)
                .ok()
                .filter(std::fs::Metadata::is_file)?;
            Some(stamp_signature(&FileStamp {
                len: m.len(),
                mtime: m.modified().ok(),
            }))
        }
        WatchTarget::Folder { dir, recursive } => folder_signature(dir, *recursive),
    }
}

fn folder_signature(dir: &Path, recursive: bool) -> Option<Signature> {
    if is_rejected_path(dir) {
        return None;
    }
    let (mut names, mut count) = (0u64, 0u64);
    let mut pending = vec![(dir.to_path_buf(), 0usize)];
    let mut first = true;
    while let Some((cur, depth)) = pending.pop() {
        let rd = match std::fs::read_dir(&cur) {
            Ok(r) => r,
            Err(_) if first => return None,
            Err(_) => continue,
        };
        first = false;
        for item in rd {
            let Ok(item) = item else { continue };
            count += 1;
            if count > MAX_ENTRIES as u64 {
                return Some(Signature(names, count));
            }
            names = names.wrapping_add(fnv(item.file_name().as_encoded_bytes()) ^ (depth as u64));
            if recursive && depth < MAX_DEPTH && item.file_type().is_ok_and(|t| t.is_dir()) {
                pending.push((item.path(), depth + 1));
            }
        }
    }
    Some(Signature(names, count))
}

struct Shared {
    changed: AtomicBool,
    /// `true`면 종료. 대기 중인 스레드를 깨운다.
    stop: Mutex<bool>,
    cv: Condvar,
}

/// 감시 스레드를 쥔 핸들. 버리면 스레드가 멈춘다.
pub struct FolderWatcher {
    shared: Arc<Shared>,
    alive: bool,
}

impl FolderWatcher {
    /// 실제 파일 시스템을 지켜본다. 변화가 가라앉으면 `waker`를 한 번 부른다.
    pub fn start(target: WatchTarget, cfg: WatchConfig, waker: Waker) -> Self {
        Self::start_with_probe(target, cfg, waker, Arc::new(fs_signature))
    }

    /// 조사 함수를 바꿔 끼운다(시험).
    pub fn start_with_probe(
        target: WatchTarget,
        cfg: WatchConfig,
        waker: Waker,
        probe: Probe,
    ) -> Self {
        let shared = Arc::new(Shared {
            changed: AtomicBool::new(false),
            stop: Mutex::new(false),
            cv: Condvar::new(),
        });
        let s = Arc::clone(&shared);
        let alive = std::thread::Builder::new()
            .name("tailview-watch".into())
            .stack_size(1024 * 1024)
            .spawn(move || run(&s, &target, &cfg, &waker, &probe))
            .is_ok();
        Self { shared, alive }
    }

    /// 스레드가 돌고 있는가(못 만들었으면 `false`: 자동 갱신 없이 동작한다).
    pub fn is_alive(&self) -> bool {
        self.alive
    }

    /// 신호가 서 있는가(비우지 않는다).
    pub fn changed(&self) -> bool {
        self.shared.changed.load(Ordering::Acquire)
    }

    /// 신호를 읽고 비운다. `true`면 다시 훑을 때다.
    pub fn take_changed(&self) -> bool {
        self.shared.changed.swap(false, Ordering::AcqRel)
    }
}

impl Drop for FolderWatcher {
    fn drop(&mut self) {
        *self
            .shared
            .stop
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
        self.shared.cv.notify_all();
    }
}

/// `d`만큼 기다린다. 종료 요청이 오면 `false`.
fn pause(shared: &Shared, d: Duration) -> bool {
    let guard = shared.stop.lock().unwrap_or_else(PoisonError::into_inner);
    let (guard, _) = shared
        .cv
        .wait_timeout_while(guard, d, |stop| !*stop)
        .unwrap_or_else(PoisonError::into_inner);
    !*guard
}

fn run(shared: &Shared, target: &WatchTarget, cfg: &WatchConfig, waker: &Waker, probe: &Probe) {
    let debounce = cfg.debounce.max(MIN_DEBOUNCE);
    let probe_once = || -> (Option<Signature>, Duration) {
        let t = Instant::now();
        // 조사 함수의 패닉은 "읽을 수 없음"으로 본다(감시가 죽지 않는다).
        let sig = catch_unwind(AssertUnwindSafe(|| probe(target))).unwrap_or(None);
        (sig, t.elapsed())
    };
    let (mut last, _) = probe_once();
    if let WatchTarget::File { known: Some(k), .. } = target {
        last = Some(stamp_signature(k));
    }
    // 처음 변화를 본 시각, 마지막 변화를 본 시각, 마지막으로 신호를 낸 시각.
    let (mut first_change, mut last_change): (Option<Instant>, Instant) = (None, Instant::now());
    let mut last_fire = Instant::now();
    let poll = cfg.poll.max(MIN_POLL);
    let mut interval = poll;
    loop {
        if !pause(shared, interval) {
            return;
        }
        let (sig, took) = probe_once();
        let now = Instant::now();
        if sig != last {
            last = sig;
            first_change.get_or_insert(now);
            last_change = now;
        }
        // 느린 마운트는 간격을 늘린다. 변화가 가라앉기를 기다리는 동안에는 짧게 본다.
        let base = poll.max(took.saturating_mul(SLOW_FACTOR)).min(MAX_INTERVAL);
        interval = if first_change.is_some() {
            (debounce / 3)
                .max(took.saturating_mul(2))
                .max(Duration::from_millis(1))
        } else {
            base
        };
        let settled = first_change.is_some_and(|f| {
            now.saturating_duration_since(last_change) >= debounce
                || now.saturating_duration_since(f) >= cfg.max_wait
        });
        let periodic = cfg.rescan_every.is_some_and(|p| {
            now.saturating_duration_since(last_fire) >= p.max(took.saturating_mul(60))
        });
        if settled || periodic {
            first_change = None;
            last_fire = now;
            shared.changed.store(true, Ordering::Release);
            let _ = catch_unwind(AssertUnwindSafe(|| waker()));
        }
    }
}

/// 압축 항목의 소속 압축 파일(감시 대상으로 쓴다). 그 밖의 소스는 `None`.
pub fn archive_of(id: &SourceId) -> Option<&Path> {
    match id {
        SourceId::ArchiveEntry { archive, .. } => Some(archive),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
