//! `--bench-scroll <폴더>`(P9): 폴더를 웹툰으로 열어 일정 속도로 연속 스크롤하는 동안 프레임 간격(UI 프레임 시간)·`draw` CPU 시간·
//! 못 채운 장이 보인 프레임 수·메모리 예산 최댓값을 재고, 멈춘 뒤 보이는 장이 모두 와서 그려지기까지(화면 채움)를 잰다.
//! 프레임 간격은 연속 재그리기 중 `update` 시작 사이이므로 vsync가 하한이다(60 Hz면 16.7 ms로 양자화).
//! 최대 RSS는 `scripts/bench-scroll.sh`가 `time -l`로 잰다.

use super::{Bench, BudgetPeak, Kind, ViewerApp, percentile, summarize};
use crate::renderer::take_prepare_nanos;
use eframe::egui;
use serde_json::json;
use std::time::{Duration, Instant};
use tailview_core::{Command, Vec2};

/// 장이 안 와서 끝나지 못할 때 화면 채움을 기다리는 최대 시간.
const FILL_TIMEOUT: Duration = Duration::from_secs(5);
/// 이 프레임 간격을 넘으면 놓친 프레임으로 센다(60 Hz 한 프레임 + 여유).
const SLOW_MS: f64 = 20.0;
const BIG_MS: f64 = 33.4;

enum Stage {
    /// 폴더 목록이 갖춰지고 웹툰으로 바뀌어 첫 장들이 그려지길 기다린다.
    Start {
        toggled: bool,
        frames: u32,
    },
    /// 이웃 디코드·크기 조회가 가라앉도록 잠깐 둔다.
    Settle(Instant),
    Scrolling {
        began: Instant,
    },
    /// 멈췄다: 보이는 장이 모두 와서 한 프레임 그려질 때까지.
    Fill {
        stopped: Instant,
        arrived: bool,
    },
}

/// 스크롤 측정 상태.
pub struct Scroll {
    seconds: f64,
    speed: f64,
    stage: Stage,
    last_frame: Option<Instant>,
    /// 스크롤 중 프레임 간격(ms)과 `draw` 한 번의 CPU 시간(ms).
    frame_ms: Vec<f64>,
    draw_ms: Vec<f64>,
    /// 프레임마다 렌더 스레드의 `prepare`(텍스처 올리기)가 쓴 시간(ms)과, 렌더 패스에 그려진 이미지 사이의 간격(ms).
    prepare_ms: Vec<f64>,
    render_ms: Vec<f64>,
    last_render: Option<Instant>,
    placeholder_frames: u32,
    scrolled: f64,
    first_page: usize,
    peak: BudgetPeak,
    peak_resident: usize,
    peak_slots: usize,
    forced: u32,
    /// 멈춘 뒤 보이는 장이 모두 와서 그려지기까지(ms).
    fill_ms: Option<f64>,
}

impl Bench {
    /// 스크롤 측정(`seconds` 동안 초당 `speed` 논리 px).
    pub fn scroll(start: Instant, seconds: u64, speed: u64) -> Self {
        let mut b = Self::new(start, Kind::Scroll);
        b.scroll = Some(Scroll {
            seconds: seconds as f64,
            speed: speed as f64,
            stage: Stage::Start {
                toggled: false,
                frames: 0,
            },
            last_frame: None,
            frame_ms: Vec::new(),
            draw_ms: Vec::new(),
            prepare_ms: Vec::new(),
            render_ms: Vec::new(),
            last_render: None,
            placeholder_frames: 0,
            scrolled: 0.0,
            first_page: 0,
            peak: BudgetPeak::default(),
            peak_resident: 0,
            peak_slots: 0,
            forced: 0,
            fill_ms: None,
        });
        b
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl ViewerApp {
    /// `draw` 한 번이 끝났다: 스크롤 중이면 그 CPU 시간을 모은다.
    pub(in crate::app) fn note_draw_time(&mut self, took: Duration) {
        if let Some(s) = self.bench.as_mut().and_then(|b| b.scroll.as_mut())
            && matches!(s.stage, Stage::Scrolling { .. })
        {
            s.draw_ms.push(ms(took));
        }
    }

    /// 가장 최근에 어느 슬롯이든 이미지가 렌더 패스에 그려진 시각.
    pub(super) fn latest_paint(&self) -> Option<Instant> {
        self.slots
            .iter()
            .filter_map(|s| s.paints.lock().ok().and_then(|p| p.map(|(_, at)| at)))
            .max()
    }

    fn all_visible_loaded(&self) -> bool {
        let pages = self.viewer.webtoon_pages();
        !pages.is_empty() && pages.iter().all(|p| p.loaded)
    }

    /// 스크롤 측정 한 프레임.
    pub(super) fn scroll_tick(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.bench.take() else {
            return;
        };
        ctx.request_repaint();
        let Some(s) = b.scroll.as_mut() else { return };
        let now = Instant::now();
        let prev = s.last_frame.replace(now);
        let interval = prev.map(|t| now.saturating_duration_since(t));
        let error = self.viewer.error().map(|e| format!("{:?}", e.kind));
        let mut done: Option<&str> = error.as_ref().map(|_| "error");
        let ready =
            self.scan.is_none() && self.resolving.is_none() && self.viewer.image().is_some();
        let painted = self.slots[0]
            .paints
            .lock()
            .map(|p| p.is_some())
            .unwrap_or(false);
        let prepared = take_prepare_nanos() as f64 / 1.0e6;
        if let Stage::Scrolling { began } = s.stage {
            s.prepare_ms.push(prepared);
            // 스크롤을 시작한 뒤에 그려진 것만 센다(멈춰 있던 Settle 구간이 간격에 들어가지 않게).
            let fresh = self
                .latest_paint()
                .filter(|p| *p >= began && Some(*p) != s.last_render);
            if let Some(p) = fresh {
                if let Some(l) = s.last_render {
                    s.render_ms.push(ms(p.saturating_duration_since(l)));
                }
                s.last_render = Some(p);
            }
        }
        // 창이 합성기에 안 그려지는 세션이면(지난 프레임 이후 그려진 것이 없다) 캡처 렌더로 같은 패스를 강제한다. 이때 프레임
        // 간격에는 캡처 읽기까지 들어가고 제시·vsync 대기는 빠진다(performance.md의 P3 한계와 같다).
        let drawn_since_last = prev.is_some_and(|t| self.latest_paint().is_some_and(|p| p >= t));
        if !matches!(s.stage, Stage::Start { .. } | Stage::Settle(_)) && !drawn_since_last {
            s.forced += 1;
            ctx.request_screenshot(|_| {});
        }
        match &mut s.stage {
            Stage::Start { toggled, frames } => {
                if ready && !*toggled {
                    *toggled = true;
                    self.run(Command::ToggleWebtoon);
                } else if *toggled && self.all_visible_loaded() {
                    *frames += 1;
                    // 창이 가려져 안 그려지면 캡처 렌더로 같은 패스를 강제한다(넘김 벤치와 같다).
                    if !painted && *frames == 5 {
                        s.forced += 1;
                        ctx.request_screenshot(|_| {});
                    }
                    if painted {
                        s.first_page = self.viewer.list().current_index().unwrap_or(0);
                        s.stage = Stage::Settle(now + Duration::from_secs(1));
                    }
                }
            }
            Stage::Settle(until) => {
                if now >= *until {
                    s.stage = Stage::Scrolling { began: now };
                    s.last_frame = Some(now);
                    s.last_render = None;
                }
            }
            Stage::Scrolling { began } => {
                let began = *began;
                let dt = interval.map_or(0.0, |d| d.as_secs_f64().min(0.25));
                if let Some(i) = interval {
                    s.frame_ms.push(ms(i));
                }
                let px = s.speed * dt;
                s.scrolled += px;
                self.run(Command::Pan {
                    delta: Vec2::new(0.0, -(px as f32)),
                });
                if !self.all_visible_loaded() {
                    s.placeholder_frames += 1;
                }
                s.peak.sample(&self.budget);
                s.peak_resident = s.peak_resident.max(self.viewer.webtoon_resident());
                s.peak_slots = s
                    .peak_slots
                    .max(self.slots.iter().filter(|x| x.shown.is_some()).count());
                if now.saturating_duration_since(began).as_secs_f64() >= s.seconds {
                    s.stage = Stage::Fill {
                        stopped: now,
                        arrived: false,
                    };
                }
            }
            Stage::Fill { stopped, arrived } => {
                let stopped = *stopped;
                let fill = now.saturating_duration_since(stopped);
                if *arrived {
                    // 도착을 본 프레임이 그려졌다: 이 프레임이 시작됐으니 화면에 나갔다.
                    done = Some("done");
                    s.fill_ms = Some(ms(fill));
                } else if self.all_visible_loaded() {
                    *arrived = true;
                } else if fill > FILL_TIMEOUT {
                    done = Some("fill_timeout");
                }
            }
        }
        if let Some(status) = done {
            let report = self.scroll_report(&mut b, status, error);
            self.finish_bench(report);
        } else {
            self.bench = Some(b);
        }
    }

    fn scroll_report(
        &self,
        b: &mut Bench,
        status: &str,
        error: Option<String>,
    ) -> serde_json::Value {
        let Some(s) = b.scroll.as_mut() else {
            return json!({"bench": "scroll", "status": "internal"});
        };
        let fill_ms = s.fill_ms;
        let (median, p95, _, max) = summarize(&s.frame_ms);
        let mut sorted = s.frame_ms.clone();
        sorted.sort_by(f64::total_cmp);
        let p99 = percentile(&sorted, 0.99);
        let (dmedian, dp95, _, dmax) = summarize(&s.draw_ms);
        // 프레임 작업 시간 = 그 프레임의 `draw` CPU 시간 + 이어진 렌더 패스의 텍스처 올리기 시간.
        let work: Vec<f64> = s
            .draw_ms
            .iter()
            .zip(s.prepare_ms.iter().skip(1))
            .map(|(d, p)| d + p)
            .collect();
        let (wmedian, wp95, _, wmax) = summarize(&work);
        let (pmedian, pp95, _, pmax) = summarize(&s.prepare_ms);
        let (rmedian, rp95, _, rmax) = summarize(&s.render_ms);
        let over = |limit: f64| s.frame_ms.iter().filter(|v| **v > limit).count();
        let current = self.viewer.list().current_index().unwrap_or(0);
        json!({
            "bench": "scroll",
            "status": status,
            "error": error,
            "pages": self.viewer.list().len(),
            "speed_px_s": s.speed,
            "seconds": s.seconds,
            "scrolled_px": s.scrolled.round(),
            "pages_passed": current.saturating_sub(s.first_page),
            "frames": s.frame_ms.len(),
            "frame_median_ms": round(median),
            "frame_p95_ms": round(p95),
            "frame_p99_ms": round(p99),
            "frame_max_ms": round(max),
            "frames_over_20ms": over(SLOW_MS),
            "frames_over_33ms": over(BIG_MS),
            "work_median_ms": round(wmedian),
            "work_p95_ms": round(wp95),
            "work_max_ms": round(wmax),
            "prepare_median_ms": round(pmedian),
            "prepare_p95_ms": round(pp95),
            "prepare_max_ms": round(pmax),
            "render_interval_median_ms": round(rmedian),
            "render_interval_p95_ms": round(rp95),
            "render_interval_max_ms": round(rmax),
            "render_passes": s.render_ms.len(),
            "draw_median_ms": round(dmedian),
            "draw_p95_ms": round(dp95),
            "draw_max_ms": round(dmax),
            "placeholder_frames": s.placeholder_frames,
            "fill_ms": fill_ms.map(round),
            "forced_captures": s.forced,
            "peak_resident_pages": s.peak_resident,
            "peak_slots": s.peak_slots,
            "budget_peak_total_bytes": s.peak.total,
            "budget_peak_bytes": {
                "cache": s.peak.cache,
                "gpu": s.peak.gpu,
                "inflight": s.peak.inflight,
            },
            "budget_end_total_bytes": self.budget.total_used(),
        })
    }
}
