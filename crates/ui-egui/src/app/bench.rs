//! `--bench-open`·`--bench-empty`·`--bench-flip`·`--bench-scroll`·`--bench-thumbs`: 시간을 JSON 한 줄로 stdout에 내고 끝낸다(performance.md P1~P4·P8·P9).
//! 시간은 `main` 시작(`start`)부터 잰다. 프레임 하나가 화면에 나갔는지는 "그다음 프레임이 시작됐다"로 안다.

use super::ViewerApp;
use eframe::egui;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tailview_core::{Command, Demand, Kind as BudgetKind, Priority};

mod scroll;
pub(in crate::app) mod thumbs;

/// 무엇을 잴지.
pub enum Kind {
    /// 파일 하나를 열어 첫 표시까지.
    Open,
    /// 빈 창의 첫 프레임까지.
    Empty,
    /// 폴더를 `Next`로 넘기며 명령 → 새 이미지가 렌더 패스에 그려지기까지의 지연.
    Flip,
    /// 웹툰 연속 스크롤 중 프레임 시간(P9).
    Scroll,
    /// 썸네일 격자가 보이는 영역을 채우는 시간·스크롤 프레임 시간·디스크 캐시 적중(P8).
    Thumbs,
}

/// 넘김 측정의 단계.
enum Stage {
    /// 첫 이미지가 그려지고 폴더 목록이 갖춰지길 기다린다.
    Start,
    /// 첫 그리기 뒤 이웃 미리 디코드가 끝나도록 잠깐 둔다(이 시각까지).
    Settle(Instant),
    Flipping,
}

/// 넘김 측정 상태.
pub struct Flip {
    count: u32,
    interval: Duration,
    stage: Stage,
    /// 넘김마다 잰 지연(ms): 명령 → 새 이미지가 그려진 렌더 패스.
    latencies: Vec<f64>,
    /// 넘김마다 잰 "UI 쪽 준비"(ms): 명령 → 새 이미지를 렌더러에 넘기기로 한 때(미적중이면 디코드 대기 포함,
    /// 화면 제시 대기·텍스처 업로드는 제외).
    ready: Vec<f64>,
    /// 명령을 내린 순간 이미 새 이미지가 있던(프리페치 적중) 넘김 수.
    hits: u32,
    /// 창이 안 그려져 캡처 렌더로 그리기를 강제한 횟수.
    forced: u32,
    /// 진행 중인 넘김: (명령 시각, 그 전에 그려지던 텍스처 번호).
    issued: Option<(Instant, u64)>,
    next_at: Instant,
    waiting_frames: u32,
    forced_this_step: bool,
    /// `Start` 단계에서 첫 그리기를 기다린 프레임 수.
    start_frames: u32,
    /// 프레임마다 잰 메모리 예산 사용량의 최댓값(RSS와 견줘 누수와 회계 누락을 가른다).
    peak: BudgetPeak,
}

/// 메모리 예산이 센 바이트의 최댓값. `total`은 세 용도의 합이 가장 컸던 때의 합계다.
#[derive(Default)]
struct BudgetPeak {
    total: u64,
    cache: u64,
    gpu: u64,
    inflight: u64,
}

impl BudgetPeak {
    fn sample(&mut self, budget: &tailview_core::MemoryBudget) {
        self.total = self.total.max(budget.total_used());
        self.cache = self.cache.max(budget.used(BudgetKind::Cache));
        self.gpu = self.gpu.max(budget.used(BudgetKind::Gpu));
        self.inflight = self.inflight.max(budget.used(BudgetKind::Inflight));
    }
}

/// 가까운 순위 방식 백분위수(`sorted`는 오름차순). 비면 0.
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    let rank = (p * n as f64).ceil().max(1.0) as usize;
    sorted.get(rank.min(n) - 1).copied().unwrap_or(0.0)
}

/// 지연들의 (중앙값, p95, 최소, 최대). 중앙값은 짝수 개면 가운데 둘의 평균.
pub fn summarize(latencies: &[f64]) -> (f64, f64, f64, f64) {
    let mut v = latencies.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let median = match (n.checked_sub(1).map(|i| i / 2), v.get(n / 2)) {
        (Some(lo), Some(hi)) if n.is_multiple_of(2) => {
            (v.get(lo).copied().unwrap_or(0.0) + hi) / 2.0
        }
        (Some(lo), _) => v.get(lo).copied().unwrap_or(0.0),
        _ => 0.0,
    };
    (
        median,
        percentile(&v, 0.95),
        v.first().copied().unwrap_or(0.0),
        v.last().copied().unwrap_or(0.0),
    )
}

/// 측정 진행 상태.
pub struct Bench {
    start: Instant,
    kind: Kind,
    frames: u32,
    first_update: Option<Duration>,
    decoded: Option<Duration>,
    /// 디코드가 끝난 프레임 번호.
    decoded_frame: u32,
    /// 화면이 안 보여 직접 그려지지 않아 스크린샷으로 그리기를 강제했다.
    forced_capture: bool,
    flip: Option<Flip>,
    scroll: Option<scroll::Scroll>,
    thumbs: Option<thumbs::Thumbs>,
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1000.0 * 100.0).round() / 100.0
}

impl Bench {
    pub fn new(start: Instant, kind: Kind) -> Self {
        Self {
            start,
            kind,
            frames: 0,
            first_update: None,
            decoded: None,
            decoded_frame: 0,
            forced_capture: false,
            flip: None,
            scroll: None,
            thumbs: None,
        }
    }

    /// 넘김 측정(`count`번, `interval` 간격).
    pub fn flip(start: Instant, count: u32, interval: Duration) -> Self {
        let mut b = Self::new(start, Kind::Flip);
        b.flip = Some(Flip {
            count,
            interval,
            stage: Stage::Start,
            latencies: Vec::new(),
            ready: Vec::new(),
            hits: 0,
            forced: 0,
            issued: None,
            next_at: start,
            waiting_frames: 0,
            forced_this_step: false,
            start_frames: 0,
            peak: BudgetPeak::default(),
        });
        b
    }
}

impl ViewerApp {
    /// 명령줄에서 제어 채널·벤치를 켜고, 처음에 열 경로를 돌려준다.
    pub(super) fn setup_control(
        &mut self,
        ctx: &egui::Context,
        args: &Args,
        start: Instant,
    ) -> Option<PathBuf> {
        if args.control {
            self.start_control(ctx);
        }
        if args.bench_empty {
            self.bench = Some(Bench::new(start, Kind::Empty));
        }
        if args.bench_open.is_some() {
            self.bench = Some(Bench::new(start, Kind::Open));
        }
        if let Some(dir) = &args.bench_flip {
            let interval = Duration::from_millis(args.flip_interval_ms);
            self.bench = Some(Bench::flip(start, args.flip_count, interval));
            self.no_prefetch = args.no_prefetch;
            return Some(dir.clone());
        }
        if let Some(dir) = &args.bench_thumbs {
            self.bench = Some(Bench::thumbs(start, args.scroll_seconds, args.scroll_speed));
            return Some(dir.clone());
        }
        if let Some(dir) = &args.bench_scroll {
            self.bench = Some(Bench::scroll(start, args.scroll_seconds, args.scroll_speed));
            return Some(dir.clone());
        }
        self.no_prefetch = args.no_prefetch;
        args.bench_open.clone().or_else(|| args.open.clone())
    }

    /// 벤치 `--no-prefetch`면 보이는 것만 디코드하게 요구를 줄인다.
    pub(super) fn without_prefetch_if_benching(&self, mut demand: Demand) -> Demand {
        if self.no_prefetch {
            demand.items.retain(|i| i.priority == Priority::Visible);
        }
        demand
    }

    /// 끝났다: 보고를 stdout에 내고 창을 닫는다.
    pub(super) fn finish_bench(&mut self, report: Value) {
        println!("{report}");
        self.bench_report = Some(report);
        self.bench = None;
        self.quit_requested = true;
    }

    /// 넘김 측정 한 프레임. 시각은 "명령을 낸 때 → 그 새 이미지를 그린 렌더 패스"다(키 입력·합성기 제시는 빠진다).
    fn flip_tick(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.bench.take() else {
            return;
        };
        ctx.request_repaint();
        let Some(f) = b.flip.as_mut() else { return };
        let now = Instant::now();
        f.peak.sample(&self.budget);
        let painted = *self.slots[0]
            .paints
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let error = self.viewer.error().map(|e| format!("{:?}", e.kind));
        let mut done: Option<&str> = error.as_ref().map(|_| "error");
        match f.stage {
            Stage::Start => {
                let shown = self.viewer.image().is_some() && self.scan.is_none();
                let first_painted = painted.is_some_and(|(id, _)| id == self.slots[0].image_gen);
                if shown && !first_painted {
                    f.start_frames += 1;
                    // 창이 안 그려지면(가려짐) 캡처 렌더로 같은 패스를 강제한다.
                    if f.start_frames == 5 {
                        f.forced += 1;
                        ctx.request_screenshot(|_| {});
                    }
                }
                if shown && first_painted {
                    f.stage = Stage::Settle(now + Duration::from_millis(500));
                }
            }
            Stage::Settle(until) => {
                if now >= until {
                    f.next_at = now;
                    f.stage = Stage::Flipping;
                }
            }
            Stage::Flipping => match f.issued {
                None if now >= f.next_at => {
                    if self.viewer.has_next() {
                        f.issued = Some((now, self.slots[0].image_gen));
                        f.waiting_frames = 0;
                        f.forced_this_step = false;
                        self.run(Command::Next);
                        // 명령을 낸 바로 그 순간 새 이미지가 준비돼 있었는가(프리페치 적중).
                        if self.viewer.image().is_some() && !self.viewer.is_loading() {
                            f.hits += 1;
                        }
                    } else {
                        done = Some("end_of_folder");
                    }
                }
                None => {}
                Some((at, before)) => match painted {
                    Some((id, when)) if id > before => {
                        let paint = when.saturating_duration_since(at);
                        // 그린 것이 지금 이미지면 UI가 넘긴 때, 아니면 그린 때를 준비 시각으로 본다.
                        let ready = if id == self.slots[0].image_gen {
                            self.slots[0].gen_at
                        } else {
                            when
                        };
                        f.ready
                            .push(ready.saturating_duration_since(at).as_secs_f64() * 1000.0);
                        f.latencies.push(paint.as_secs_f64() * 1000.0);
                        f.issued = None;
                        f.next_at = at + f.interval;
                        if f.latencies.len() >= f.count as usize {
                            done = Some("done");
                        }
                    }
                    _ => {
                        f.waiting_frames += 1;
                        if f.waiting_frames >= 4
                            && self.slots[0].image_gen > before
                            && !f.forced_this_step
                        {
                            f.forced_this_step = true;
                            f.forced += 1;
                            ctx.request_screenshot(|_| {});
                        }
                        if now.saturating_duration_since(at) > Duration::from_secs(10) {
                            done = Some("timeout");
                        }
                    }
                },
            },
        }
        if let Some(status) = done {
            let (median, p95, min, max) = summarize(&f.latencies);
            let (ready_median, ready_p95, _, _) = summarize(&f.ready);
            let round = |v: f64| (v * 100.0).round() / 100.0;
            let report = json!({
                "bench": "flip",
                "status": status,
                "error": error,
                "prefetch": !self.no_prefetch,
                "count": f.count,
                "flips": f.latencies.len(),
                "interval_ms": f.interval.as_millis() as u64,
                "images": self.viewer.list().len(),
                "hits": f.hits,
                "forced_captures": f.forced,
                "median_ms": round(median),
                "p95_ms": round(p95),
                "min_ms": round(min),
                "max_ms": round(max),
                "ready_median_ms": round(ready_median),
                "ready_p95_ms": round(ready_p95),
                "ready_ms": f.ready.iter().map(|v| round(*v)).collect::<Vec<_>>(),
                "latencies_ms": f.latencies.iter().map(|v| round(*v)).collect::<Vec<_>>(),
                // 예산이 센 바이트(최대 RSS·footprint는 `scripts/bench-flip.sh`가 `time -l`로 재서 이 값과 나란히 적는다).
                "budget_peak_total_bytes": f.peak.total,
                "budget_peak_bytes": {
                    "cache": f.peak.cache,
                    "gpu": f.peak.gpu,
                    "inflight": f.peak.inflight,
                },
                "budget_end_total_bytes": self.budget.total_used(),
            });
            self.finish_bench(report);
        } else {
            self.bench = Some(b);
        }
    }

    /// 프레임 시작마다 부른다. 측정이 끝나면 JSON을 내고 창을 닫는다.
    pub(super) fn bench_tick(&mut self, ctx: &egui::Context) {
        if self
            .bench
            .as_ref()
            .is_some_and(|b| matches!(b.kind, Kind::Flip))
        {
            return self.flip_tick(ctx);
        }
        if self
            .bench
            .as_ref()
            .is_some_and(|b| matches!(b.kind, Kind::Scroll))
        {
            return self.scroll_tick(ctx);
        }
        if self
            .bench
            .as_ref()
            .is_some_and(|b| matches!(b.kind, Kind::Thumbs))
        {
            return self.thumbs_tick(ctx);
        }
        let Some(b) = self.bench.as_mut() else { return };
        ctx.request_repaint();
        let now = b.start.elapsed();
        b.frames += 1;
        b.first_update.get_or_insert(now);
        let report = match b.kind {
            // 두 번째 프레임의 시작 = 첫 프레임이 끝나 화면에 나갔다.
            Kind::Empty if b.frames == 2 => Some(json!({
                "bench": "empty",
                "first_update_ms": b.first_update.map(ms),
                "first_frame_ms": ms(now),
            })),
            Kind::Empty | Kind::Flip | Kind::Scroll | Kind::Thumbs => None,
            Kind::Open => {
                if let Some(error) = self.viewer.error() {
                    let report = json!({"bench": "open", "error": format!("{:?}", error.kind)});
                    println!("{report}");
                    // `exit`는 소멸자를 돌리지 않으니 토큰 파일을 먼저 정리한다(제어 채널을 닫는다).
                    self.control = None;
                    std::process::exit(1);
                }
                if b.decoded.is_none() && self.viewer.image().is_some() {
                    b.decoded = Some(now);
                    b.decoded_frame = b.frames;
                }
                // 창이 가려져 합성기가 표면을 주지 않으면 프레임이 그려지지 않는다. 몇 프레임 기다려도
                // 그려지지 않으면 캡처용 렌더(같은 렌더 패스)를 강제해 콜백이 도는 시각을 잰다.
                if b.decoded.is_some()
                    && !b.forced_capture
                    && self.slots[0].first_paint.get().is_none()
                    && b.frames > b.decoded_frame + 5
                {
                    b.forced_capture = true;
                    ctx.request_screenshot(|_| {});
                }
                // 이미지를 그린 프레임 다음 프레임이 시작되면 그 프레임이 화면에 나간 것이다.
                self.slots[0].first_paint.get().map(|painted| {
                    json!({
                        "bench": "open",
                        "first_update_ms": b.first_update.map(ms),
                        "decode_done_ms": b.decoded.map(ms),
                        "image_painted_ms": ms(painted.saturating_duration_since(b.start)),
                        "first_image_frame_ms": ms(now),
                        "forced_capture": b.forced_capture,
                    })
                })
            }
        };
        if let Some(report) = report {
            println!("{report}");
            self.bench = None;
            self.quit_requested = true;
        }
    }
}

use crate::cli::Args;
