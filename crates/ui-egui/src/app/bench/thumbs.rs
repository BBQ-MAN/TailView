//! `--bench-thumbs <폴더>`(P8): 폴더를 열고 파일 선택창(썸네일 격자)을 열어, (1) 콜드(디스크 캐시 비어 있음)에서 보이는 칸이
//! 모두 그려지기까지, (2) 격자를 일정 속도로 스크롤하는 동안 프레임 간격·`draw` CPU 시간·못 채운 칸이 보인 프레임 수, (3) 서비스를 새로 만들고
//! (메모리 캐시 비움, 디스크 캐시는 그대로) 다시 열었을 때 보이는 칸이 모두 그려지기까지를 잰다. 프레임 간격은 `update` 시작 사이라 vsync가
//! 하한이다(60 Hz면 16.7 ms로 양자화). 디스크 캐시는 벤치가 임시 폴더에 새로 만들고 끝나면 지운다.

use super::{Bench, Kind, ViewerApp, percentile, summarize};
use eframe::egui;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tailview_core::{Command, ThumbStats};

/// 보이는 칸이 안 채워져 끝나지 못할 때 기다리는 최대 시간.
const FILL_TIMEOUT: Duration = Duration::from_secs(60);
const SLOW_MS: f64 = 20.0;

/// 벤치용 새 임시 폴더. 이름을 미리 알 수 있는 폴더를 지우고 다시 쓰지 않고(링크 바꿔치기), 없는 이름에 `create_dir`로만
/// 만든다(이미 있으면 실패해 그 이름을 건드리지 않는다). Unix는 소유자만 접근한다.
pub(in crate::app) fn fresh_bench_dir() -> Option<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "tailview-bench-thumbs-{}-{nanos}",
        std::process::id()
    ));
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(&dir).ok().map(|()| dir)
}

enum Stage {
    /// 폴더 목록이 갖춰지고 첫 이미지가 뜨길 기다린다.
    Start,
    /// 콜드(`warm == false`) 또는 디스크 캐시 적중(`warm == true`) 채움을 재는 중.
    Fill {
        began: Instant,
        warm: bool,
    },
    /// 콜드 채움이 끝난 뒤 이웃 작업이 가라앉도록 잠깐 둔다.
    Settle(Instant),
    Scrolling {
        began: Instant,
    },
}

/// 썸네일 측정 상태.
pub struct Thumbs {
    seconds: f64,
    speed: f64,
    stage: Stage,
    dir: Option<PathBuf>,
    last_frame: Option<Instant>,
    frame_ms: Vec<f64>,
    draw_ms: Vec<f64>,
    placeholder_frames: u32,
    scrolled: f64,
    visible: usize,
    cold: Option<(f64, ThumbStats)>,
    warm: Option<(f64, ThumbStats)>,
    first_cells: (usize, usize),
    last_cells: (usize, usize),
    /// 창이 합성기에 안 그려지는 세션이라 캡처 렌더로 그리기를 강제한 횟수.
    forced: u32,
    /// 렌더 패스(메인 이미지 콜백이 그려진 시각) 사이의 간격(ms): 스크롤 중 실제로 화면이 갱신된 간격.
    render_ms: Vec<f64>,
    last_render: Option<Instant>,
}

impl Bench {
    /// 썸네일 측정(스크롤은 `seconds` 동안 초당 `speed` 논리 px).
    pub fn thumbs(start: Instant, seconds: u64, speed: u64) -> Self {
        let mut b = Self::new(start, Kind::Thumbs);
        b.thumbs = Some(Thumbs {
            seconds: seconds as f64,
            speed: speed as f64,
            stage: Stage::Start,
            dir: None,
            last_frame: None,
            frame_ms: Vec::new(),
            draw_ms: Vec::new(),
            placeholder_frames: 0,
            scrolled: 0.0,
            visible: 0,
            cold: None,
            warm: None,
            first_cells: (0, 0),
            last_cells: (0, 0),
            forced: 0,
            render_ms: Vec::new(),
            last_render: None,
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

fn stats_json(s: &ThumbStats) -> Value {
    json!({
        "requested": s.requested, "mem_hits": s.mem_hits, "disk_hits": s.disk_hits, "decoded": s.decoded,
        "failed": s.failed, "disk_writes": s.disk_writes, "disk_write_errors": s.disk_write_errors,
        "mem_items": s.mem_items, "mem_bytes": s.mem_bytes, "pending": s.pending,
    })
}

impl ViewerApp {
    /// `draw` 한 번이 끝났다: 스크롤 중이면 그 CPU 시간을 모은다.
    pub(in crate::app) fn note_thumb_draw_time(&mut self, took: Duration) {
        if let Some(t) = self.bench.as_mut().and_then(|b| b.thumbs.as_mut())
            && matches!(t.stage, Stage::Scrolling { .. })
        {
            t.draw_ms.push(ms(took));
        }
    }

    /// 보이는 칸이 모두 그려졌는가(만드는 중인 칸이 없다).
    fn thumbs_filled(&self) -> bool {
        let s = self.thumbs.shown;
        s.open && s.grid && s.end > s.first && s.loading == 0
    }

    /// 썸네일 측정 한 프레임.
    pub(super) fn thumbs_tick(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.bench.take() else {
            return;
        };
        ctx.request_repaint();
        let Some(t) = b.thumbs.as_mut() else { return };
        let now = Instant::now();
        let prev = t.last_frame.replace(now);
        let error = self.viewer.error().map(|e| format!("{:?}", e.kind));
        let mut done: Option<&str> = error.as_ref().map(|_| "error");
        let filled = self.thumbs_filled();
        // 창이 합성기에 안 그려지는 세션이면(지난 프레임 이후 렌더 패스에 그려진 이미지가 없다) 캡처 렌더로 같은 패스를 강제한다. 이때
        // 프레임 간격에는 캡처 읽기까지 들어가고 제시·vsync 대기는 빠진다(performance.md의 P3·P9 한계와 같다).
        let drawn_since_last = prev.is_some_and(|p| self.latest_paint().is_some_and(|l| l >= p));
        if matches!(t.stage, Stage::Fill { .. } | Stage::Scrolling { .. }) && !drawn_since_last {
            t.forced += 1;
            ctx.request_screenshot(|_| {});
        }
        if let Stage::Scrolling { began } = t.stage {
            // 스크롤을 시작한 뒤에 그려진 렌더 패스만 센다.
            let fresh = self
                .latest_paint()
                .filter(|p| *p >= began && Some(*p) != t.last_render);
            if let Some(p) = fresh {
                if let Some(l) = t.last_render {
                    t.render_ms.push(ms(p.saturating_duration_since(l)));
                }
                t.last_render = Some(p);
            }
        }
        match &mut t.stage {
            Stage::Start => {
                if self.scan.is_none() && self.resolving.is_none() && self.viewer.image().is_some()
                {
                    // 캐시가 빈 상태에서 시작한다: 새 임시 폴더를 디스크 캐시로 쓴다(못 만들면 디스크 캐시 없이 잰다).
                    let dir = fresh_bench_dir();
                    self.thumbs = super::super::thumbs::ThumbUi::new(
                        dir.clone(),
                        true,
                        self.settings.limits(),
                        tailview_core::ColorPolicy::default(),
                    );
                    t.dir = dir;
                    self.run(Command::TogglePicker);
                    t.stage = Stage::Fill {
                        began: now,
                        warm: false,
                    };
                }
            }
            Stage::Fill { began, warm } => {
                let (began, warm) = (*began, *warm);
                let fill = now.saturating_duration_since(began);
                if filled {
                    let stats = self.thumbs.service().map(|s| s.stats()).unwrap_or_default();
                    t.visible = self.thumbs.shown.end - self.thumbs.shown.first;
                    if warm {
                        t.warm = Some((ms(fill), stats));
                        done = Some("done");
                    } else {
                        t.cold = Some((ms(fill), stats));
                        t.first_cells = (self.thumbs.shown.first, self.thumbs.shown.end);
                        t.stage = Stage::Settle(now + Duration::from_secs(1));
                    }
                } else if fill > FILL_TIMEOUT {
                    done = Some("fill_timeout");
                }
            }
            Stage::Settle(until) => {
                if now >= *until {
                    t.stage = Stage::Scrolling { began: now };
                    t.last_frame = Some(now);
                    t.last_render = None;
                }
            }
            Stage::Scrolling { began } => {
                let began = *began;
                let dt = prev.map_or(0.0, |p| {
                    now.saturating_duration_since(p).as_secs_f64().min(0.25)
                });
                if prev.is_some() {
                    t.frame_ms
                        .push(ms(now.saturating_duration_since(prev.unwrap_or(now))));
                }
                let px = t.speed * dt;
                t.scrolled += px;
                self.thumbs.scroll_by(px as f32);
                if !filled {
                    t.placeholder_frames += 1;
                }
                if now.saturating_duration_since(began).as_secs_f64() >= t.seconds {
                    t.last_cells = (self.thumbs.shown.first, self.thumbs.shown.end);
                    // 서비스를 새로 만들어(메모리 캐시 비움) 같은 디스크 캐시로 처음 화면을 다시 연다.
                    let dir = t.dir.clone();
                    self.thumbs = super::super::thumbs::ThumbUi::new(
                        dir,
                        true,
                        self.settings.limits(),
                        tailview_core::ColorPolicy::default(),
                    );
                    t.stage = Stage::Fill {
                        began: now,
                        warm: true,
                    };
                }
            }
        }
        if let Some(status) = done {
            let report = self.thumbs_report(&b, status, error);
            if let Some(dir) = b.thumbs.as_ref().and_then(|t| t.dir.clone()) {
                let _ = std::fs::remove_dir_all(dir);
            }
            self.finish_bench(report);
        } else {
            self.bench = Some(b);
        }
    }

    fn thumbs_report(&self, b: &Bench, status: &str, error: Option<String>) -> Value {
        let Some(t) = b.thumbs.as_ref() else {
            return json!({"bench": "thumbs", "status": "internal"});
        };
        let (median, p95, _, max) = summarize(&t.frame_ms);
        let mut sorted = t.frame_ms.clone();
        sorted.sort_by(f64::total_cmp);
        let p99 = percentile(&sorted, 0.99);
        let (dmedian, dp95, _, dmax) = summarize(&t.draw_ms);
        let over = t.frame_ms.iter().filter(|v| **v > SLOW_MS).count();
        let (rmedian, rp95, _, rmax) = summarize(&t.render_ms);
        let mut rsorted = t.render_ms.clone();
        rsorted.sort_by(f64::total_cmp);
        let rp99 = percentile(&rsorted, 0.99);
        let rover = t.render_ms.iter().filter(|v| **v > SLOW_MS).count();
        let disk = self
            .thumbs
            .service()
            .map_or((0, 0), tailview_core::ThumbService::disk_usage);
        json!({
            "bench": "thumbs",
            "status": status,
            "error": error,
            "images": self.viewer.list().len(),
            "visible_cells": t.visible,
            "cold_fill_ms": t.cold.as_ref().map(|c| round(c.0)),
            "cold_stats": t.cold.as_ref().map(|c| stats_json(&c.1)),
            "warm_fill_ms": t.warm.as_ref().map(|c| round(c.0)),
            "warm_stats": t.warm.as_ref().map(|c| stats_json(&c.1)),
            "speed_px_s": t.speed,
            "seconds": t.seconds,
            "scrolled_px": t.scrolled.round(),
            "cells_scrolled_from": t.first_cells.0,
            "cells_scrolled_to": t.last_cells.0,
            "frames": t.frame_ms.len(),
            "frame_median_ms": round(median),
            "frame_p95_ms": round(p95),
            "frame_p99_ms": round(p99),
            "frame_max_ms": round(max),
            "frames_over_20ms": over,
            "draw_median_ms": round(dmedian),
            "draw_p95_ms": round(dp95),
            "draw_max_ms": round(dmax),
            "placeholder_frames": t.placeholder_frames,
            "forced_captures": t.forced,
            "render_passes": t.render_ms.len(),
            "render_interval_median_ms": round(rmedian),
            "render_interval_p95_ms": round(rp95),
            "render_interval_p99_ms": round(rp99),
            "render_interval_max_ms": round(rmax),
            "render_over_20ms": rover,
            "peak_textures": self.thumbs.peak_textures,
            "pool_max": super::super::thumbs::layout::POOL_MAX,
            "disk_bytes": disk.0,
            "disk_files": disk.1,
        })
    }
}
