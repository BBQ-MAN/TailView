//! 제어 채널과 앱 연결: 소켓 쪽 요청을 프레임마다 꺼내 처리하고 답한다.

use super::ViewerApp;
use crate::control::PendingShots;
use crate::control::protocol::Request;
use crate::control::server::{self, ServerConfig};
use crate::control::{Reply, Shot};
use eframe::egui;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tailview_core::Command;

/// 켜진 제어 채널.
pub struct Control {
    server: server::Server,
    /// 아직 답을 못 받은 스크린샷. GPU 읽기는 프레임이 계속 돌아야 끝나므로 다시 그리기를 요청하되,
    /// 10초 지나면 포기한다(창이 가려져 영영 안 오는 경우).
    pending_shots: PendingShots,
}

impl ViewerApp {
    /// 제어 채널을 켜고 포트·토큰 파일 경로를 stderr 한 줄로 알린다.
    pub(super) fn start_control(&mut self, ctx: &egui::Context) {
        let wake_ctx = ctx.clone();
        let wake: server::Wake = Arc::new(move || wake_ctx.request_repaint());
        match server::start(ServerConfig::default(), wake) {
            Ok(s) => {
                eprintln!(
                    "tailview-control: port={} token-file={}",
                    s.port,
                    s.token_path.display()
                );
                self.control = Some(Control {
                    server: s,
                    pending_shots: PendingShots::default(),
                });
            }
            Err(e) => eprintln!("tailview-control: cannot start: {e}"),
        }
    }

    /// 상태 요약(제어 채널 `state`).
    pub(super) fn state_json(&self) -> Value {
        let v = &self.viewer;
        json!({
            "loading": self.is_busy(),
            "has_image": v.image().is_some(),
            "error": v.error().map(|e| format!("{:?}", e.kind)),
            "zoom_percent": v.zoom_percent(),
            "zoom": format!("{:?}", v.state().zoom),
            "rotation": v.state().rotation.to_exif(),
            "image": v.image().map(|i| json!({
                "width": i.source_width,
                "height": i.source_height,
                "orientation": i.orientation.to_exif(),
                "level": format!("{:?}", i.level),
            })),
            "rect": v.layout().first().map(|p| [p.rect.min.x, p.rect.min.y, p.rect.size.x, p.rect.size.y]),
            // 두 쪽 보기(M4b): 보기 방식·리드와 짝의 목록 위치(0부터)·그려질 자리들(왼쪽부터). 읽기 전용이라 원격에 보여도 된다.
            "mode": format!("{:?}", v.state().mode),
            "spread": v.spread().map(|s| json!({ "lead": s.lead, "trail": s.trail })),
            // 웹툰(M5b): 스크롤 위치(논리 px)·줄 전체 길이(추정 포함)·이미지를 쥔 장 수. 웹툰이 아니면 null.
            "webtoon": v.webtoon_scroll().map(|(y, total)| json!({ "y": y, "total": total, "resident": v.webtoon_resident() })),
            "rects": v.layout().iter().map(|p| [p.rect.min.x, p.rect.min.y, p.rect.size.x, p.rect.size.y]).collect::<Vec<_>>(),
            // 폴더 탐색(M2): 현재 파일 이름·위치("3 / 120")·정렬·창 제목·알림. 읽기 전용이라 원격에 보여도 된다.
            "file": v.display_name(),
            "position": v.list().position().map(|(pos, total)| [pos, total]),
            "sort": {
                "key": format!("{:?}", v.list().sort().key),
                "descending": v.list().sort().descending,
            },
            "title": self.title,
            "notice": v.notice().map(|n| n.message(self.lang)),
            // 애니메이션(M3): 프레임 번호(0부터)·프레임 수·총 시간·재생 중·정보 줄. 읽기 전용(재생 명령은 원격 불가).
            "animation": v.animation_status().map(|a| json!({
                "frame": a.frame,
                "count": a.count,
                "total_ms": a.total_ms,
                "playing": a.playing,
                "playable": a.playable,
                "finished": a.finished,
                "info": v.animation_text(self.lang),
            })),
        })
    }

    /// 쌓인 요청을 처리한다.
    pub(super) fn poll_control(&mut self, ctx: &egui::Context) {
        let mut calls = Vec::new();
        if let Some(c) = &mut self.control {
            while let Ok(call) = c.server.calls.try_recv() {
                calls.push(call);
            }
            c.pending_shots.prune(Instant::now());
            if c.pending_shots.is_pending() {
                ctx.request_repaint();
            }
        }
        for call in calls {
            match call.request {
                Request::Execute(Command::Open(path)) => {
                    self.open_path(path);
                    let _ = call.reply.send(Reply::Done);
                }
                Request::Execute(command) => {
                    self.run(command);
                    let _ = call.reply.send(Reply::Done);
                }
                Request::State => {
                    let _ = call.reply.send(Reply::State(self.state_json()));
                }
                Request::Screenshot => {
                    let reply = call.reply;
                    let done = self
                        .control
                        .as_mut()
                        .map(|c| c.pending_shots.add(Instant::now()));
                    ctx.request_screenshot(move |image| {
                        if let Some(done) = &done {
                            done.store(true, Ordering::SeqCst);
                        }
                        let rgba = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                        let [width, height] = image.size;
                        let _ = reply.send(Reply::Shot(Shot {
                            width: width as u32,
                            height: height as u32,
                            rgba,
                        }));
                    });
                }
            }
        }
    }
}
