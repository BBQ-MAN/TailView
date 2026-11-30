//! 썸네일 서비스: 정확성·우선순위·낡은 요구 취소·캐시 적중·바이트 상한·디스크 캐시·실패·적대적 입력.

use super::*;
use crate::archive::testgen::{Z, zip};
use crate::cancel::CancelToken;
use crate::decode::{DecodeOptions, Decoder, ImageDecoder, ImageInfo};
use crate::error::ErrorKind;
use crate::error::ViewerError;
use crate::limits::Limits;
use crate::pixels::DecodedImage;
use crate::source::stat_stamp;
use crate::source::{FileStamp, SourceId};
use crate::testutil::{Gate, TempDir, jpeg, jpeg_with_orientation, png, png_with_size};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 디코드 호출을 세고(너비로 구분) 막거나 패닉시킬 수 있는 디코더.
struct Spy {
    started: Mutex<Vec<u32>>,
    /// 첫 호출이 이 문을 기다린다.
    gate: Mutex<Option<Arc<Gate>>>,
    panic_width: Option<u32>,
    sleep: Duration,
}

impl Spy {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            started: Mutex::new(Vec::new()),
            gate: Mutex::new(None),
            panic_width: None,
            sleep: Duration::ZERO,
        })
    }
    fn gated() -> (Arc<Self>, Sender<()>) {
        let (tx, gate) = Gate::new();
        let s = Self::new();
        *s.gate.lock().unwrap() = Some(gate);
        (s, tx)
    }
    fn started(&self) -> Vec<u32> {
        self.started.lock().unwrap().clone()
    }
}

impl Decoder for Spy {
    fn probe(&self, bytes: &[u8], limits: &Limits) -> Result<ImageInfo, ViewerError> {
        ImageDecoder.probe(bytes, limits)
    }
    fn decode(&self, bytes: &[u8], opts: &DecodeOptions) -> Result<DecodedImage, ViewerError> {
        let width = ImageDecoder.probe(bytes, &opts.limits)?.width;
        self.started.lock().unwrap().push(width);
        assert!(self.panic_width != Some(width), "시험용 디코더 패닉");
        let gate = self.gate.lock().unwrap().take();
        if let Some(g) = gate {
            g.wait();
        }
        std::thread::sleep(self.sleep);
        ImageDecoder.decode(bytes, opts)
    }
}

struct Rig {
    svc: ThumbService,
    wakes: Arc<AtomicUsize>,
}

fn rig(cfg: ThumbConfig, decoder: Arc<dyn Decoder>) -> Rig {
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&wakes);
    let svc = ThumbService::with_decoder(
        cfg,
        decoder,
        Arc::new(move || {
            w.fetch_add(1, Ordering::Relaxed);
        }),
    );
    Rig { svc, wakes }
}

fn small_cfg() -> ThumbConfig {
    ThumbConfig {
        max_side: 64,
        ..ThumbConfig::default()
    }
}

fn item(path: &Path, priority: ThumbPriority) -> ThumbItem {
    let id = SourceId::File {
        path: path.to_path_buf(),
    };
    let stamp = stat_stamp(&id).unwrap_or(FileStamp {
        len: 0,
        mtime: None,
    });
    ThumbItem {
        source: id,
        stamp,
        priority,
    }
}

fn demand(items: Vec<ThumbItem>, generation: u64) -> ThumbDemand {
    ThumbDemand { items, generation }
}

fn wait_until(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < end, "시간 초과: {what}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn ready(svc: &ThumbService, it: &ThumbItem) -> Option<Arc<Thumb>> {
    match svc.status(&it.source, &it.stamp) {
        ThumbStatus::Ready(t) => Some(t),
        _ => None,
    }
}

fn wait_ready(svc: &ThumbService, it: &ThumbItem) -> Arc<Thumb> {
    wait_until("썸네일 준비", || ready(svc, it).is_some());
    ready(svc, it).unwrap()
}

fn failed_kind(svc: &ThumbService, it: &ThumbItem) -> Option<ErrorKind> {
    match svc.status(&it.source, &it.stamp) {
        ThumbStatus::Failed(k) => Some(k),
        _ => None,
    }
}

fn files(d: &TempDir, widths: &[u32]) -> Vec<PathBuf> {
    widths
        .iter()
        .map(|w| d.write(&format!("w{w}.png"), &png(*w, 8)))
        .collect()
}

#[test]
fn thumbnails_have_the_right_size_orientation_and_alpha() {
    let d = TempDir::new();
    let big = d.write("big.png", &png(600, 300));
    let rot = d.write("rot.jpg", &jpeg_with_orientation(40, 20, 6));
    let plain = d.write("plain.jpg", &jpeg(30, 30));
    let r = rig(ThumbConfig::default(), Arc::new(ImageDecoder));
    let its: Vec<_> = [&big, &rot, &plain]
        .into_iter()
        .map(|p| item(p, ThumbPriority::Visible))
        .collect();
    r.svc.set_demand(demand(its.clone(), 1));
    let t_big = wait_ready(&r.svc, &its[0]);
    assert_eq!((t_big.width, t_big.height), (256, 128));
    assert_eq!((t_big.source_width, t_big.source_height), (600, 300));
    let t_rot = wait_ready(&r.svc, &its[1]);
    assert_eq!(
        (t_rot.width, t_rot.height),
        (20, 40),
        "방향 6은 세로로 눕는다"
    );
    let t_plain = wait_ready(&r.svc, &its[2]);
    assert_eq!((t_plain.width, t_plain.height), (30, 30));
    assert!(r.wakes.load(Ordering::Relaxed) > 0, "UI를 깨운다");
    let s = r.svc.stats();
    assert_eq!((s.decoded, s.failed, s.pending), (3, 0, 0));
    assert_eq!(s.mem_items, 3);
}

#[test]
fn visible_items_are_made_before_near_ones() {
    let d = TempDir::new();
    let f = files(&d, &[11, 12, 13, 14]);
    let spy = Spy::new();
    let r = rig(
        ThumbConfig {
            workers: 1,
            ..small_cfg()
        },
        spy.clone(),
    );
    // 가까운 것을 앞에 적어도 보이는 것(14)이 먼저다.
    let its = vec![
        item(&f[0], ThumbPriority::Near),
        item(&f[1], ThumbPriority::Near),
        item(&f[2], ThumbPriority::Near),
        item(&f[3], ThumbPriority::Visible),
    ];
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("모두 끝남", || r.svc.stats().decoded == 4);
    assert_eq!(spy.started().first(), Some(&14));
}

#[test]
fn replacing_the_demand_cancels_the_stale_items() {
    let d = TempDir::new();
    let f = files(&d, &[21, 22, 23, 24]);
    let (spy, open) = Spy::gated();
    let r = rig(
        ThumbConfig {
            workers: 1,
            ..small_cfg()
        },
        spy.clone(),
    );
    let all: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(all.clone(), 1));
    wait_until("첫 디코드 시작", || spy.started().len() == 1);
    // 스크롤: 이제 24번만 필요하다. 21은 문 앞에서 멈춰 있고 22·23은 시작도 안 했다.
    r.svc.set_demand(demand(vec![all[3].clone()], 1));
    wait_until("새 요구를 훑음", || r.svc.stats().demand_passes == 2);
    open.send(()).unwrap();
    wait_ready(&r.svc, &all[3]);
    assert_eq!(spy.started(), vec![21, 24], "22·23은 디코드하지 않는다");
    assert!(
        ready(&r.svc, &all[0]).is_none(),
        "취소된 21의 결과는 버려진다(보이는 항목이 아니다)"
    );
    assert_eq!(r.svc.stats().pending, 0);
}

#[test]
fn a_second_demand_for_the_same_items_is_served_from_memory() {
    let d = TempDir::new();
    let f = files(&d, &[31, 32, 33]);
    let spy = Spy::new();
    let r = rig(small_cfg(), spy.clone());
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("3장", || r.svc.stats().decoded == 3);
    // 한 칸 스크롤: 31이 빠지고 34(없는 새 항목)가 들어오고 나머지는 그대로.
    let mut next = its[1..].to_vec();
    next.push(item(
        &d.write("w34.png", &png(34, 8)),
        ThumbPriority::Visible,
    ));
    r.svc.set_demand(demand(next, 1));
    wait_until("4장째", || r.svc.stats().decoded == 4);
    let s = r.svc.stats();
    assert_eq!(spy.started().len(), 4, "겹치는 두 장은 다시 만들지 않는다");
    // 두 번째 요구에서 새로 요청된 것은 34 하나뿐이다(31·32·33 중 32·33은 이전 요구에 이미 있었다).
    assert_eq!(s.requested, 3 + 1);
    assert_eq!(s.mem_hits, 0);
}

#[test]
fn the_memory_cache_respects_its_byte_cap_and_keeps_visible_items() {
    let d = TempDir::new();
    let widths: Vec<u32> = (41..=48).collect();
    let f = files(&d, &widths);
    // 64×(8)에 가까운 작은 그림: 한 장 64×8×4 = 2,048바이트. 상한은 한 장 최대 몫(64²×4 = 16 KiB + 항목 몫 256)의 3배.
    let slot = 16 * 1024 + 256;
    let cfg = ThumbConfig {
        mem_bytes: 3 * slot,
        ..small_cfg()
    };
    let r = rig(cfg, Spy::new());
    assert_eq!(r.svc.capacity(), 3);
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its.clone(), 1));
    // 상한을 넘는 요구는 앞쪽만 받는다.
    wait_until("3장", || r.svc.stats().decoded == 3);
    std::thread::sleep(Duration::from_millis(50));
    let s = r.svc.stats();
    assert_eq!(s.decoded, 3, "받지 않은 항목은 만들지 않는다");
    assert!(s.mem_bytes <= 3 * slot);
    assert!(ready(&r.svc, &its[0]).is_some() && ready(&r.svc, &its[2]).is_some());
    assert!(ready(&r.svc, &its[5]).is_none());
}

#[test]
fn a_new_generation_remakes_even_the_same_items() {
    let d = TempDir::new();
    let f = files(&d, &[51, 52]);
    let spy = Spy::new();
    let r = rig(small_cfg(), spy.clone());
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("2장", || r.svc.stats().decoded == 2);
    r.svc.invalidate(&its[0].source);
    assert!(ready(&r.svc, &its[0]).is_none(), "버려졌다");
    wait_ready(&r.svc, &its[0]);
    assert_eq!(
        spy.started().iter().filter(|w| **w == 51).count(),
        2,
        "다시 만들었다"
    );
    assert_eq!(
        spy.started().iter().filter(|w| **w == 52).count(),
        1,
        "다른 항목은 그대로"
    );
}

#[test]
fn a_changed_stamp_makes_a_new_thumbnail_and_keeps_old_ones_valid_until_then() {
    let d = TempDir::new();
    let p = d.write("a.png", &png(61, 8));
    let r = rig(small_cfg(), Spy::new());
    let it1 = item(&p, ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![it1.clone()], 1));
    assert_eq!(wait_ready(&r.svc, &it1).width, 61);
    d.write("a.png", &png(62, 8)); // 같은 경로, 내용·길이가 바뀜
    let it2 = item(&p, ThumbPriority::Visible);
    assert_ne!(it1.stamp, it2.stamp);
    assert!(
        matches!(r.svc.status(&it2.source, &it2.stamp), ThumbStatus::Loading),
        "새 지문은 낡은 썸네일을 보여 주지 않는다"
    );
    r.svc.set_demand(demand(vec![it2.clone()], 1));
    assert_eq!(wait_ready(&r.svc, &it2).width, 62);
}

#[test]
fn broken_files_fail_once_with_a_reason_and_are_not_retried_until_they_change() {
    let d = TempDir::new();
    let bad = d.write("bad.png", b"this is not an image");
    let empty = d.write("empty.png", b"");
    let dir_named = d.path().join("dir.png");
    std::fs::create_dir(&dir_named).unwrap();
    let missing = d.path().join("gone.png");
    let spy = Spy::new();
    let r = rig(small_cfg(), spy.clone());
    let its: Vec<_> = [&bad, &empty, &dir_named, &missing]
        .into_iter()
        .map(|p| item(p, ThumbPriority::Visible))
        .collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("모두 실패", || r.svc.stats().failed == 4);
    for it in &its {
        assert!(failed_kind(&r.svc, it).is_some(), "{it:?}");
    }
    assert_eq!(failed_kind(&r.svc, &its[3]), Some(ErrorKind::NotFound));
    // 같은 요구를 다시 줘도 다시 시도하지 않는다.
    r.svc.set_demand(demand(its.clone(), 1));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(r.svc.stats().failed, 4);
    // 고쳐서 지문이 바뀌면 다시 만든다.
    d.write("bad.png", &png(63, 8));
    let fixed = item(&bad, ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![fixed.clone()], 1));
    assert_eq!(wait_ready(&r.svc, &fixed).width, 63);
}

#[test]
fn a_decoder_panic_fails_only_that_file_and_the_service_keeps_working() {
    let d = TempDir::new();
    let f = files(&d, &[71, 72]);
    let spy = Arc::new(Spy {
        started: Mutex::new(Vec::new()),
        gate: Mutex::new(None),
        panic_width: Some(71),
        sleep: Duration::ZERO,
    });
    let r = rig(small_cfg(), spy);
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_ready(&r.svc, &its[1]);
    wait_until("패닉이 실패로", || {
        failed_kind(&r.svc, &its[0]).is_some()
    });
    assert_eq!(failed_kind(&r.svc, &its[0]), Some(ErrorKind::Internal));
}

#[test]
fn a_decode_that_takes_too_long_fails_with_a_timeout() {
    let d = TempDir::new();
    let f = files(&d, &[81]);
    let spy = Arc::new(Spy {
        started: Mutex::new(Vec::new()),
        gate: Mutex::new(None),
        panic_width: None,
        sleep: Duration::from_millis(1500),
    });
    let r = rig(
        ThumbConfig {
            limits: Limits::default().lower_decode_timeout(Duration::from_millis(200)),
            ..small_cfg()
        },
        spy,
    );
    let it = item(&f[0], ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![it.clone()], 1));
    wait_until("시간 초과 실패", || {
        failed_kind(&r.svc, &it).is_some()
    });
    assert_eq!(failed_kind(&r.svc, &it), Some(ErrorKind::Timeout));
}

#[test]
fn hostile_files_fail_without_panicking_or_huge_allocations() {
    let d = TempDir::new();
    let huge_png = d.write("huge.png", &png_with_size(png(4, 4), 65_535, 65_535));
    let huge_jpg = d.write(
        "huge.jpg",
        &crate::testutil::jpeg_with_size(jpeg(8, 8), 65_535, 65_535),
    );
    let trunc = {
        let b = png(200, 200);
        d.write("trunc.png", &b[..b.len() / 2])
    };
    let r = rig(ThumbConfig::default(), Arc::new(ImageDecoder));
    let its: Vec<_> = [&huge_png, &huge_jpg, &trunc]
        .into_iter()
        .map(|p| item(p, ThumbPriority::Visible))
        .collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("셋 모두 끝남", || r.svc.stats().failed == 3);
    assert_eq!(r.svc.stats().mem_bytes, 0);
}

#[test]
fn archive_entries_get_thumbnails_with_the_same_adapter_and_are_never_cached_on_disk() {
    let d = TempDir::new();
    let zpath = d.write(
        "book.zip",
        &zip(&[
            Z::new("a.png", &png(90, 40)).stored(),
            Z::new("b.png", &png(91, 40)).stored(),
        ]),
    );
    let col = crate::archive::ArchiveCollection::open(
        &zpath,
        Default::default(),
        &CancelToken::default(),
    )
    .unwrap();
    let disk = d.path().join("cache");
    let r = rig(
        ThumbConfig {
            disk: Some(DiskConfig::new(disk.clone())),
            ..ThumbConfig::default()
        },
        Arc::new(ImageDecoder),
    );
    use crate::collection::Collection;
    let its: Vec<_> = col
        .entries()
        .iter()
        .map(|e| ThumbItem {
            source: e.id.clone(),
            stamp: e.stamp.clone(),
            priority: ThumbPriority::Visible,
        })
        .collect();
    assert_eq!(its.len(), 2);
    r.svc.set_demand(demand(its.clone(), 1));
    assert_eq!(wait_ready(&r.svc, &its[0]).width, 90);
    assert_eq!(wait_ready(&r.svc, &its[1]).width, 91);
    assert_eq!(r.svc.stats().disk_writes, 0);
    assert_eq!(r.svc.stats().disk_write_errors, 0, "거절은 실패가 아니다");
    assert_eq!(
        std::fs::read_dir(&disk).unwrap().count(),
        0,
        "압축 안 사진은 디스크에 없다"
    );
}

#[test]
fn a_zip_bomb_entry_fails_instead_of_exhausting_memory() {
    let d = TempDir::new();
    // 압축률이 비정상으로 높은 항목(0만 32 MiB).
    let zpath = d.write(
        "bomb.zip",
        &zip(&[Z::new("x.png", &vec![0u8; 32 * 1024 * 1024])]),
    );
    let col = crate::archive::ArchiveCollection::open(
        &zpath,
        Default::default(),
        &CancelToken::default(),
    );
    let Ok(col) = col else { return }; // 목록 단계에서 이미 거절되면 그것으로 충분하다
    use crate::collection::Collection;
    let r = rig(ThumbConfig::default(), Arc::new(ImageDecoder));
    let its: Vec<_> = col
        .entries()
        .iter()
        .map(|e| ThumbItem {
            source: e.id.clone(),
            stamp: e.stamp.clone(),
            priority: ThumbPriority::Visible,
        })
        .collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("실패", || r.svc.stats().failed == its.len() as u64);
    assert_eq!(r.svc.stats().mem_bytes, 0);
}

#[test]
fn the_disk_cache_serves_a_second_run_without_decoding_anything() {
    let d = TempDir::new();
    let f = files(&d, &[101, 102, 103]);
    let cache = d.path().join("thumbs");
    let cfg = || ThumbConfig {
        disk: Some(DiskConfig::new(cache.clone())),
        ..small_cfg()
    };
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    {
        let spy = Spy::new();
        let r = rig(cfg(), spy.clone());
        assert!(r.svc.disk_available());
        r.svc.set_demand(demand(its.clone(), 1));
        wait_until("3장", || r.svc.stats().decoded == 3);
        wait_until("디스크 쓰기", || r.svc.stats().disk_writes == 3);
        assert_eq!(spy.started().len(), 3);
        assert_eq!(r.svc.disk_usage().1, 3);
    }
    let spy = Spy::new();
    let r = rig(cfg(), spy.clone());
    r.svc.set_demand(demand(its.clone(), 1));
    for it in &its {
        wait_ready(&r.svc, it);
    }
    let s = r.svc.stats();
    assert_eq!((s.disk_hits, s.decoded), (3, 0));
    assert!(spy.started().is_empty(), "디코드하지 않았다");
    // 같은 그림이다.
    assert_eq!(ready(&r.svc, &its[0]).unwrap().source_width, 101);
}

#[test]
fn disabling_the_disk_cache_stops_reads_and_writes_and_clear_removes_the_files() {
    let d = TempDir::new();
    let f = files(&d, &[111, 112]);
    let cache = d.path().join("thumbs");
    let r = rig(
        ThumbConfig {
            disk: Some(DiskConfig::new(cache.clone())),
            ..small_cfg()
        },
        Spy::new(),
    );
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_disk_enabled(false);
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("2장", || r.svc.stats().decoded == 2);
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 0);
    r.svc.set_disk_enabled(true);
    for it in &its {
        r.svc.invalidate(&it.source); // 메모리에서 버리고 다시 만든다
    }
    wait_until("디스크에 씀", || r.svc.stats().disk_writes == 2);
    assert_eq!(r.svc.clear_disk(), 2);
    assert_eq!(r.svc.disk_usage(), (0, 0));
}

#[test]
fn a_cache_folder_that_cannot_be_opened_falls_back_to_memory_only() {
    let d = TempDir::new();
    let blocker = d.write("thumbs", b"a file where the folder should be");
    let f = files(&d, &[121]);
    let r = rig(
        ThumbConfig {
            disk: Some(DiskConfig::new(blocker)),
            ..small_cfg()
        },
        Spy::new(),
    );
    assert!(!r.svc.disk_available());
    let it = item(&f[0], ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![it.clone()], 1));
    wait_ready(&r.svc, &it);
    assert_eq!(r.svc.clear_disk(), 0);
}

#[test]
fn an_empty_demand_and_dropping_the_service_are_harmless() {
    let r = rig(small_cfg(), Spy::new());
    r.svc.set_demand(ThumbDemand::default());
    assert_eq!(r.svc.stats().pending, 0);
    let d = TempDir::new();
    let f = files(&d, &[131]);
    r.svc
        .set_demand(demand(vec![item(&f[0], ThumbPriority::Visible)], 1));
    drop(r); // 진행 중에 버려도 패닉·교착 없음
}

#[test]
fn a_demand_of_ten_thousand_missing_files_is_capped_and_cheap() {
    // 실제 앱 크기: 기본 설정(긴 변 256, 메모리 64 MiB)이라 받는 수는 capacity()다.
    let d = TempDir::new();
    let r = rig(ThumbConfig::default(), Spy::new());
    let cap = r.svc.capacity();
    assert!((250..=256).contains(&cap), "{cap}"); // 64 MiB ÷ (256² × 4 + 항목 몫) = 255
    let its: Vec<ThumbItem> = (0..10_000)
        .map(|i| item(&d.path().join(format!("gone{i}.png")), ThumbPriority::Near))
        .collect();
    r.svc.set_demand(demand(its, 1));
    wait_until("모두 실패", || r.svc.stats().failed >= cap as u64);
    let s = r.svc.stats();
    assert_eq!(s.failed, cap as u64, "받는 수까지만 처리한다");
    assert!(s.requested <= cap as u64);
}

/// 없는 파일 `n`개를 요구해 모두 실패할 때까지 걸린 시간과 통계.
fn fail_all(n: usize) -> (Duration, ThumbStats) {
    let d = TempDir::new();
    let r = rig(small_cfg(), Spy::new());
    assert!(r.svc.capacity() >= n);
    let its: Vec<ThumbItem> = (0..n)
        .map(|i| item(&d.path().join(format!("gone{i}.png")), ThumbPriority::Near))
        .collect();
    let t0 = Instant::now();
    r.svc.set_demand(demand(its, 1));
    wait_until("모두 실패", || r.svc.stats().failed >= n as u64);
    (t0.elapsed(), r.svc.stats())
}

#[test]
fn finishing_decodes_does_not_rescan_the_whole_demand() {
    // 결정적 단언: 훑기는 요구가 바뀔 때만이다(디코드가 끝날 때마다 다시 훑으면 N번 훑는다 = 제곱 시간).
    let (_, s) = fail_all(1500);
    assert!(s.demand_passes <= 2, "{s:?}");
}

/// 시간 의존이라 부하에서 흔들린다(M8 평가 MED 4): 결정적 단언은 바로 위 `finishing_decodes_does_not_rescan…`(훑기 횟수)가 맡고,
/// 이 시험은 수동 벤치다: `cargo test -p tailview-core -- --ignored the_time_to_fail`.
#[test]
#[ignore = "시간 의존 벤치(결정적 단언은 finishing_decodes_does_not_rescan_the_whole_demand)"]
fn the_time_to_fail_a_demand_grows_linearly_with_its_size() {
    // 규모 단언: 2배 → 3배 미만(제곱이면 약 4배). 부하에 흔들리지 않게 세 번 중 가장 빠른 값을 쓴다.
    let best = |n: usize| (0..3).map(|_| fail_all(n).0).min().unwrap_or_default();
    let (small, large) = (best(1024), best(2048));
    assert!(
        large.as_secs_f64() < 3.0 * small.as_secs_f64().max(0.02),
        "N 2배에 {small:?} → {large:?}"
    );
}

#[test]
fn a_cancelled_item_is_not_recorded_as_failed_and_is_made_when_wanted_again() {
    let d = TempDir::new();
    let f = files(&d, &[141, 142]);
    let (spy, open) = Spy::gated();
    let r = rig(
        ThumbConfig {
            workers: 1,
            ..small_cfg()
        },
        spy.clone(),
    );
    let (a, b) = (
        item(&f[0], ThumbPriority::Visible),
        item(&f[1], ThumbPriority::Visible),
    );
    r.svc.set_demand(demand(vec![a.clone()], 1));
    wait_until("첫 디코드 시작", || spy.started().len() == 1);
    // 스크롤로 a가 빠진다: 진행 중이던 a는 취소된다. 문이 열리면 a의 취소 결과, 이어서 b의 결과가 온다.
    r.svc.set_demand(demand(vec![b.clone()], 1));
    wait_until("새 요구를 훑음", || r.svc.stats().demand_passes == 2);
    open.send(()).unwrap();
    wait_ready(&r.svc, &b);
    assert_eq!(failed_kind(&r.svc, &a), None, "취소는 실패가 아니다");
    assert_eq!(r.svc.stats().failed, 0);
    // 다시 스크롤해 돌아오면 만든다(실패로 굳었다면 영영 Loading → Ready가 되지 못한다).
    r.svc.set_demand(demand(vec![a.clone(), b.clone()], 1));
    assert!(matches!(
        r.svc.status(&a.source, &a.stamp),
        ThumbStatus::Loading
    ));
    assert_eq!(wait_ready(&r.svc, &a).source_width, 141);
}

#[test]
fn a_new_caller_generation_drops_memory_and_failures_and_remakes_everything() {
    let d = TempDir::new();
    let f = files(&d, &[151, 152]);
    let bad = d.write("bad.png", b"not an image");
    let spy = Spy::new();
    let r = rig(small_cfg(), spy.clone());
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    let bad_it = item(&bad, ThumbPriority::Visible);
    let mut all = its.clone();
    all.push(bad_it.clone());
    r.svc.set_demand(demand(all.clone(), 1));
    wait_until("셋 끝남", || {
        r.svc.stats().decoded == 2 && r.svc.stats().failed == 1
    });
    // 같은 세대로 다시 요구해도 다시 만들지 않는다.
    r.svc.set_demand(demand(all.clone(), 1));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(spy.started().len(), 2);
    // 세대가 바뀌면 메모리·실패 기록을 버리고 다시 만든다.
    r.svc.set_demand(demand(all.clone(), 2));
    assert!(ready(&r.svc, &its[0]).is_none(), "버려졌다");
    assert_eq!(failed_kind(&r.svc, &bad_it), None, "실패 기록도 버려졌다");
    wait_until("다시 만듦", || r.svc.stats().decoded == 4);
    wait_until("실패도 다시 기록", || r.svc.stats().failed == 2);
    assert_eq!(spy.started().len(), 4, "같은 항목을 한 번씩 더 디코드했다");
    wait_ready(&r.svc, &its[1]);
}

#[test]
fn a_cancelled_outcome_that_slips_through_is_never_recorded_as_a_failure() {
    use crate::pixels::Level;
    use crate::service::Outcome;
    let d = TempDir::new();
    let f = files(&d, &[145]);
    let r = rig(small_cfg(), Spy::new());
    let it = item(&f[0], ThumbPriority::Visible);
    r.svc.deliver(Outcome {
        source: it.source.clone(),
        level: Level::Screen,
        stamp: Some(it.stamp.clone()),
        result: Err(ViewerError::new(ErrorKind::Cancelled, "cancelled")),
        hold: None,
    });
    assert!(matches!(
        r.svc.status(&it.source, &it.stamp),
        ThumbStatus::Loading
    ));
    assert_eq!(r.svc.stats().failed, 0);
}

#[test]
fn a_new_caller_generation_cancels_a_running_decode_and_reads_the_file_again() {
    let d = TempDir::new();
    let f = files(&d, &[146]);
    let (spy, open) = Spy::gated();
    let r = rig(small_cfg(), spy.clone());
    let it = item(&f[0], ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![it.clone()], 1));
    wait_until("첫 디코드 시작", || spy.started().len() == 1);
    // 같은 항목이라도 세대가 바뀌면 달리던 디코드(낡은 파일을 읽었을 수 있다)는 버리고 다시 읽는다.
    r.svc.set_demand(demand(vec![it.clone()], 2));
    wait_until("새 요구를 훑음", || r.svc.stats().demand_passes == 2);
    open.send(()).unwrap();
    wait_ready(&r.svc, &it);
    assert_eq!(spy.started().len(), 2);
}

#[test]
fn forgetting_an_item_removes_its_memory_failure_and_disk_entries_only() {
    let d = TempDir::new();
    let f = files(&d, &[231, 232]);
    let cache = d.path().join("thumbs");
    let r = rig(
        ThumbConfig {
            disk: Some(DiskConfig::new(cache)),
            ..small_cfg()
        },
        Spy::new(),
    );
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("디스크 쓰기", || r.svc.stats().disk_writes == 2);
    assert_eq!(r.svc.disk_usage().1, 2);
    r.svc.forget(&its[0].source, &its[0].stamp);
    assert_eq!(
        r.svc.disk_usage().1,
        1,
        "지운 사진의 썸네일은 디스크에 남지 않는다"
    );
    assert!(ready(&r.svc, &its[0]).is_none(), "메모리에서도 버린다");
    assert!(ready(&r.svc, &its[1]).is_some(), "다른 항목은 그대로");
}

#[test]
fn a_failure_recorded_for_an_old_stamp_is_not_shown_for_a_new_stamp() {
    let d = TempDir::new();
    let p = d.write("a.png", b"not an image");
    let r = rig(small_cfg(), Spy::new());
    let old = item(&p, ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![old.clone()], 1));
    wait_until("실패", || failed_kind(&r.svc, &old).is_some());
    d.write("a.png", b"still not an image, but longer");
    let new = item(&p, ThumbPriority::Visible);
    assert_ne!(old.stamp, new.stamp);
    assert!(
        matches!(r.svc.status(&new.source, &new.stamp), ThumbStatus::Loading),
        "새 지문은 옛 실패를 물려받지 않는다"
    );
}

#[test]
fn a_disabled_disk_cache_is_not_read() {
    let d = TempDir::new();
    let f = files(&d, &[161, 162]);
    let cache = d.path().join("thumbs");
    let cfg = || ThumbConfig {
        disk: Some(DiskConfig::new(cache.clone())),
        ..small_cfg()
    };
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    {
        let r = rig(cfg(), Spy::new());
        r.svc.set_demand(demand(its.clone(), 1));
        wait_until("디스크 쓰기", || r.svc.stats().disk_writes == 2);
    }
    let spy = Spy::new();
    let r = rig(cfg(), spy.clone());
    r.svc.set_disk_enabled(false);
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("디코드", || r.svc.stats().decoded == 2);
    let s = r.svc.stats();
    assert_eq!(
        (s.disk_hits, s.disk_writes),
        (0, 0),
        "끄면 읽지도 쓰지도 않는다"
    );
    assert_eq!(spy.started().len(), 2);
}

#[test]
fn repeated_disk_write_failures_switch_the_disk_cache_off_for_this_run() {
    let d = TempDir::new();
    let widths: Vec<u32> = (170..182).collect();
    let f = files(&d, &widths);
    let cache = d.path().join("thumbs");
    let r = rig(
        ThumbConfig {
            disk: Some(DiskConfig::new(cache.clone())),
            ..small_cfg()
        },
        Spy::new(),
    );
    assert!(r.svc.disk_available());
    std::fs::remove_dir_all(&cache).unwrap(); // 이제 쓰기는 모두 실패한다
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its, 1));
    wait_until("12장", || r.svc.stats().decoded == 12);
    let s = r.svc.stats();
    assert_eq!(
        s.disk_write_errors, 8,
        "여덟 번 연달아 실패하면 멈춘다: {s:?}"
    );
    assert_eq!(s.disk_writes, 0);
}

fn ticking_waker(panic_first: usize) -> (Arc<AtomicUsize>, Arc<dyn Fn() + Send + Sync>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&calls);
    (
        calls,
        Arc::new(move || {
            assert!(
                c.fetch_add(1, Ordering::SeqCst) >= panic_first,
                "시험용 waker 패닉"
            );
        }),
    )
}

#[test]
fn a_panicking_waker_does_not_kill_the_front_thread() {
    let d = TempDir::new();
    let f = files(&d, &[191, 192, 193]);
    let (calls, waker) = ticking_waker(1);
    let svc = ThumbService::with_decoder(small_cfg(), Spy::new(), waker);
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    svc.set_demand(demand(vec![its[0].clone()], 1));
    wait_ready(&svc, &its[0]);
    svc.set_demand(demand(its.clone(), 1));
    wait_ready(&svc, &its[1]);
    wait_ready(&svc, &its[2]);
    assert!(
        calls.load(Ordering::SeqCst) >= 2,
        "패닉한 뒤에도 waker를 계속 부른다"
    );
}

#[test]
fn a_panic_while_handling_one_result_fails_only_that_item() {
    let d = TempDir::new();
    let f = files(&d, &[201, 202]);
    let r = rig(small_cfg(), Spy::new());
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.inject_fault(1);
    r.svc.set_demand(demand(vec![its[0].clone()], 1));
    wait_until("패닉이 실패로", || {
        failed_kind(&r.svc, &its[0]).is_some()
    });
    assert_eq!(failed_kind(&r.svc, &its[0]), Some(ErrorKind::Internal));
    r.svc.set_demand(demand(vec![its[1].clone()], 1));
    assert_eq!(
        wait_ready(&r.svc, &its[1]).source_width,
        202,
        "서비스는 계속 일한다"
    );
}

#[test]
fn a_panic_while_scanning_the_demand_marks_the_pending_items_and_keeps_working() {
    let d = TempDir::new();
    let f = files(&d, &[211, 212, 213]);
    let r = rig(small_cfg(), Spy::new());
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.inject_fault(2);
    r.svc.set_demand(demand(its[..2].to_vec(), 1));
    wait_until("둘 다 실패로", || {
        its[..2].iter().all(|i| failed_kind(&r.svc, i).is_some())
    });
    assert_eq!(failed_kind(&r.svc, &its[0]), Some(ErrorKind::Internal));
    assert_eq!(
        r.svc.stats().pending,
        0,
        "영구 \"만드는 중\"으로 남지 않는다"
    );
    r.svc.set_demand(demand(vec![its[2].clone()], 1));
    assert_eq!(wait_ready(&r.svc, &its[2]).source_width, 213);
}

#[test]
fn one_stuck_decode_at_the_head_does_not_starve_the_items_beyond_the_window() {
    let d = TempDir::new();
    let widths: Vec<u32> = (300..340).collect();
    let f = files(&d, &widths);
    let (spy, open) = Spy::gated(); // 첫 디코드 하나가 문 앞에서 멈춘다(작업자 2개 중 하나)
    let r = rig(small_cfg(), spy.clone());
    let its: Vec<ThumbItem> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("머리가 막힌 채 39칸", || {
        its.iter().filter(|i| ready(&r.svc, i).is_some()).count() == 39
    });
    assert_eq!(spy.started().len(), 40);
    open.send(()).unwrap();
    wait_until("전부", || its.iter().all(|i| ready(&r.svc, i).is_some()));
}

#[test]
fn a_panic_on_one_result_leaves_the_other_pending_item_alone() {
    let d = TempDir::new();
    let f = files(&d, &[351, 352]);
    let (spy, open) = Spy::gated(); // 먼저 시작한 디코드는 문에 막혀 아직 안 끝난다
    let r = rig(small_cfg(), spy.clone());
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    r.svc.inject_fault(1); // 처음 처리하는 결과(= 막히지 않은 쪽)에서 패닉
    r.svc.set_demand(demand(its.clone(), 1));
    wait_until("패닉한 항목이 실패로", || {
        r.svc.stats().failed == 1
    });
    let failed = its
        .iter()
        .filter(|i| failed_kind(&r.svc, i).is_some())
        .count();
    let loading = its
        .iter()
        .filter(|i| matches!(r.svc.status(&i.source, &i.stamp), ThumbStatus::Loading))
        .count();
    assert_eq!(
        (failed, loading),
        (1, 1),
        "막힌 항목은 실패가 아니라 만드는 중이다"
    );
    open.send(()).unwrap();
    wait_until("막혔던 항목은 준비됨", || {
        its.iter().filter(|i| ready(&r.svc, i).is_some()).count() == 1
    });
    assert_eq!(r.svc.stats().failed, 1);
}

#[test]
fn a_panicking_waker_does_not_fail_the_items_that_are_still_pending() {
    let d = TempDir::new();
    let f = files(&d, &[361, 362]);
    let (spy, open) = Spy::gated();
    let (_calls, waker) = ticking_waker(1); // 첫 호출(= 먼저 끝난 항목의 알림)이 패닉
    let svc = ThumbService::with_decoder(small_cfg(), spy.clone(), waker);
    let its: Vec<_> = f.iter().map(|p| item(p, ThumbPriority::Visible)).collect();
    svc.set_demand(demand(its.clone(), 1));
    wait_until("한 장 준비", || {
        its.iter().filter(|i| ready(&svc, i).is_some()).count() == 1
    });
    assert_eq!(
        svc.stats().failed,
        0,
        "waker 패닉이 미완 항목을 실패로 만들지 않는다"
    );
    assert_eq!(svc.stats().pending, 1);
    open.send(()).unwrap();
    wait_until("둘 다 준비", || {
        its.iter().all(|i| ready(&svc, i).is_some())
    });
    assert_eq!(svc.stats().failed, 0);
}

#[test]
fn a_timeout_is_not_permanent_it_is_tried_again_when_the_item_comes_back() {
    let d = TempDir::new();
    let f = files(&d, &[221]);
    let spy = Arc::new(Spy {
        started: Mutex::new(Vec::new()),
        gate: Mutex::new(None),
        panic_width: None,
        sleep: Duration::from_millis(700),
    });
    let r = rig(
        ThumbConfig {
            limits: Limits::default().lower_decode_timeout(Duration::from_millis(100)),
            ..small_cfg()
        },
        spy.clone(),
    );
    let it = item(&f[0], ThumbPriority::Visible);
    r.svc.set_demand(demand(vec![it.clone()], 1));
    wait_until("시간 초과", || {
        failed_kind(&r.svc, &it) == Some(ErrorKind::Timeout)
    });
    // 같은 요구를 다시 줘도(스크롤하지 않음) 다시 시도하지 않는다.
    r.svc.set_demand(demand(vec![it.clone()], 1));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(spy.started().len(), 1);
    // 화면에서 빠졌다가 돌아오면 한 번 더 시도한다.
    r.svc.set_demand(demand(vec![], 1));
    r.svc.set_demand(demand(vec![it.clone()], 1));
    wait_until("다시 시도", || spy.started().len() == 2);
}

#[test]
fn many_threads_changing_the_demand_while_polling_status_neither_deadlock_nor_overflow_the_cap() {
    let d = TempDir::new();
    let f = files(&d, &(200..=239).collect::<Vec<u32>>());
    let cfg = ThumbConfig {
        mem_bytes: 5 * (16 * 1024 + 256),
        ..small_cfg()
    };
    let r = Arc::new(rig(cfg, Spy::new()));
    let its: Arc<Vec<ThumbItem>> =
        Arc::new(f.iter().map(|p| item(p, ThumbPriority::Visible)).collect());
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let workers: Vec<_> = (0..4)
        .map(|t| {
            let (r, its, stop) = (Arc::clone(&r), Arc::clone(&its), Arc::clone(&stop));
            std::thread::spawn(move || {
                let mut n = 0usize;
                while !stop.load(Ordering::Relaxed) {
                    let start = (n * 3 + t * 7) % its.len();
                    let window: Vec<ThumbItem> =
                        its.iter().cycle().skip(start).take(4).cloned().collect();
                    r.svc.set_demand(demand(window, 1 + (n / 25) as u64));
                    for it in its.iter().take(8) {
                        let _ = r.svc.status(&it.source, &it.stamp);
                    }
                    if n.is_multiple_of(40) {
                        r.svc.invalidate(&its[n % its.len()].source);
                    }
                    n += 1;
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
        })
        .collect();
    std::thread::sleep(Duration::from_millis(800));
    stop.store(true, Ordering::Relaxed);
    for w in workers {
        w.join().unwrap();
    }
    let s = r.svc.stats();
    assert!(s.mem_bytes <= 5 * (16 * 1024 + 256), "{s:?}");
}

/// M1: 섬네일 서비스는 격리 자식 자리를 낮은 우선순위로 쓰고 시한을 3초로 둔다(주 화면 SVG·AVIF가 섬네일에 밀려 `Timeout`이 되지 않게).
#[test]
fn the_thumbnail_decode_service_is_background_work_with_a_short_isolation_limit() {
    let c = service::decode_config(&ThumbConfig::default());
    assert!(c.background);
    assert_eq!(c.isolated_timeout, Some(std::time::Duration::from_secs(3)));
    // 그 밖의 설정은 주 서비스와 같다(작업자 수·한도는 섬네일 설정을 따른다).
    let cfg = ThumbConfig {
        workers: 0,
        ..ThumbConfig::default()
    };
    assert_eq!(
        service::decode_config(&cfg).workers,
        1,
        "at least one worker"
    );
    assert_eq!(c.limits, Limits::default());
}
