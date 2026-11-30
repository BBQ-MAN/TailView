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

    /// 사진 정보 상태(읽기 전용: 평가가 요약·창이 맞게 떴는지 본다). 값은 코어가 정화한 짧은 문자열뿐이다.
    fn meta_state_json(&self) -> Value {
        use tailview_core::MetaState;
        let v = &self.viewer;
        let files: Vec<Value> = v
            .meta_states()
            .iter()
            .map(|(id, state)| {
                let name = tailview_core::source_label(id);
                match state {
                    None => json!({ "name": name, "state": "idle" }),
                    Some(MetaState::Loading) => json!({ "name": name, "state": "loading" }),
                    Some(MetaState::Failed(k)) => {
                        json!({ "name": name, "state": format!("failed:{k:?}") })
                    }
                    Some(MetaState::Ready(r)) => {
                        let s = r.exif.as_ref().map(tailview_core::ExifInfo::summary);
                        json!({
                            "name": name,
                            "state": "ready",
                            "camera": s.as_ref().and_then(|s| s.camera.clone()),
                            "date": s.as_ref().and_then(|s| s.date_time.clone()),
                            "exposure": s.as_ref().and_then(|s| s.exposure.clone()),
                            "tags": r.exif.as_ref().map(|e| e.tags.len()),
                            "gps": r.exif.as_ref().and_then(|e| e.gps).map(|g| g.display()),
                            "xmp_title": r.xmp.as_ref().and_then(|x| x.title.clone()),
                            "prompt": r.prompt.as_ref().map(|p| format!("{:?}", p.kind)),
                            "text_chunks": r.texts.len(),
                            "notes": r.notes.len(),
                        })
                    }
                }
            })
            .collect();
        json!({
            "summary": v.meta_summary_on(),
            "open": v.meta_open(),
            "tab": format!("{:?}", v.meta_tab()),
            "files": files,
        })
    }

    /// 썸네일 상태(읽기 전용): 띠·선택창 열림, 보이는 칸 구간·칸별 상태 수, 텍스처 수(풀 상한과 함께), 서비스 통계, 감시 여부.
    fn thumbs_state_json(&self) -> Value {
        let s = self.thumbs.shown;
        let stats = self.thumbs.service().map(|x| x.stats());
        json!({
            "strip": self.viewer.thumb_strip_on(),
            "picker": self.viewer.picker_open(),
            "picker_cursor": self.viewer.picker_cursor(),
            "open": s.open,
            "visible": [s.first, s.end],
            "ready": s.ready,
            "loading": s.loading,
            "failed": s.failed,
            "textures": s.textures,
            "pool_max": super::thumbs::layout::POOL_MAX,
            "peak_textures": self.thumbs.peak_textures,
            "stats": stats.map(|st| json!({
                "requested": st.requested,
                "mem_hits": st.mem_hits,
                "disk_hits": st.disk_hits,
                "decoded": st.decoded,
                "failed": st.failed,
                "pending": st.pending,
                "disk_writes": st.disk_writes,
                "mem_items": st.mem_items,
                "mem_bytes": st.mem_bytes,
            })),
            "watching": self.watch.target.is_some(),
            "rescanning": self.rescan.is_some(),
            "scanning": self.viewer.scanning(),
        })
    }

    /// 파일 관리 상태(읽기 전용: 경로는 싣지 않는다): 열린 창, 북마크 수, 돌고 있는 작업과 진행, 보관함·편집기 설정 수.
    fn files_state_json(&self) -> Value {
        let v = &self.viewer;
        let window = if v.rename_dialog().is_some() {
            "rename"
        } else if v.pending_delete().is_some_and(|c| c.permanent) {
            "delete_permanent"
        } else if v.pending_delete().is_some() {
            "delete"
        } else if v.bookmark_cursor().is_some() {
            "bookmarks"
        } else if v.file_settings_open() {
            "settings"
        } else if self.replace_pending() {
            "replace"
        } else {
            "none"
        };
        let fs = v.file_settings();
        json!({
            "window": window,
            "bookmarks": v.bookmarks().len(),
            "bookmark_cursor": v.bookmark_cursor(),
            "pending_op": v.fileop_running(),
            "progress": self.fileop_progress().map(|p| json!({
                "steps": [p.steps_done, p.steps_total],
                "bytes": [p.bytes_done, p.bytes_total],
            })),
            "libraries": fs.library.iter().filter(|l| l.is_some()).count(),
            "library_move": fs.library_move,
            "editors": fs.editors.len(),
            "group_files": v.options().group_files,
            "list_revision": v.list_revision(),
        })
    }

    /// 슬라이드쇼·키오스크 상태(읽기 전용).
    fn slideshow_state_json(&self) -> Value {
        let v = &self.viewer;
        let show = v.slideshow();
        let cfg = show.settings();
        json!({
            "state": format!("{:?}", show.run_state()).to_lowercase(),
            "armed": show.is_armed(),
            "interval_tenths": cfg.interval_tenths,
            "looping": cfg.looping,
            "order": format!("{:?}", cfg.order).to_lowercase(),
            "wait_anim": cfg.wait_anim,
            "show_progress": cfg.show_progress,
            "progress": v.slideshow_progress(),
            "text": v.slideshow_text(self.lang),
            "kiosk": v.kiosk_active(),
            "fullscreen": v.fullscreen().is_active(),
            "awake": self.keeping_awake(),
        })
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
            "meta": self.meta_state_json(),
            // 썸네일(M6b): 띠·선택창·텍스처 풀·서비스 통계·감시. 읽기 전용(켜고 끄는 명령은 원격 불가).
            "thumbs": self.thumbs_state_json(),
            // 파일 관리(M8b): 읽기 전용(파일을 바꾸는 명령은 모두 원격 불가).
            "files": self.files_state_json(),
            // 일괄 변환 대화상자(M13b): 열림·단계·진행·칸 값·결과. 읽기 전용(칸 채우기·시작·취소는 별도 요청).
            "convert": self.convert_state_json(),
            // 슬라이드쇼·키오스크(M14): 상태·설정·진행·상태 문구·화면 보호기 막기. 읽기 전용(슬라이드쇼 명령은 원격 불가).
            "slideshow": self.slideshow_state_json(),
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

    /// 키오스크가 이 요청을 거부하는가: 명령은 코어의 허용 목록(`Viewer::kiosk_allows`) 하나가 정하고, 일괄 변환 요청은 모두 막는다.
    pub(super) fn kiosk_refuses(&self, request: &Request) -> bool {
        match request {
            Request::Execute(command) => !self.viewer.kiosk_allows(command),
            Request::ConvertSet(_) | Request::ConvertStart | Request::ConvertCancel => {
                self.viewer.kiosk_active()
            }
            Request::State | Request::Screenshot => false,
        }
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
                // 키오스크: 제어 채널도 같은 허용 목록을 지난다(`file.open`·일괄 변환 포함).
                ref request if self.kiosk_refuses(request) => {
                    let _ = call.reply.send(Reply::Rejected("kiosk"));
                }
                Request::Execute(Command::Open(path)) => {
                    self.open_path(path);
                    let _ = call.reply.send(Reply::Done);
                }
                Request::Execute(command) => {
                    self.run(command);
                    let _ = call.reply.send(Reply::Done);
                }
                req @ (Request::ConvertSet(_) | Request::ConvertStart | Request::ConvertCancel) => {
                    let reply = self.control_convert(req);
                    let _ = call.reply.send(reply);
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
