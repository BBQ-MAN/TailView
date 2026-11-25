//! 사진 정보(M7, #J1·#J3·#J5·#J6)의 `Viewer` 쪽: 요약·정보 창의 열림 상태와 탭, 메타 서비스에 "지금 읽을 장"을 알리는
//! 일(한 장·웹툰은 현재 장, 두 쪽 보기는 리드와 짝), 복사 텍스트·지도 주소 만들기. 읽기는 `MetaService`가 작업 스레드에서
//! 하고 여기서는 결과만 본다(디코드 경로와 분리).

use super::Viewer;
use crate::command::{Command, Effect};
use crate::meta::report::MetaTab;
use crate::meta::{GpsPosition, MetaService, MetaState};
use crate::source::SourceId;
use std::sync::Arc;

/// 사진 정보 상태(창·탭·서비스).
#[derive(Debug, Default)]
pub(super) struct MetaUi {
    pub(super) service: Option<Arc<MetaService>>,
    pub(super) open: bool,
    pub(super) tab: MetaTab,
}

/// 사진 정보 명령인가.
pub(super) fn is_meta_command(c: &Command) -> bool {
    matches!(
        c,
        Command::ToggleMetaSummary
            | Command::ToggleMetaWindow
            | Command::MetaClose
            | Command::MetaTabNext
            | Command::MetaTabPrev
            | Command::MetaCopy
            | Command::MetaOpenMap(_)
    )
}

/// 정보 창이 열려 있어도 받는 명령: 정보 명령, 끝내기, 다른 파일로 가는 열기·놓기·닫기(정보가 새 파일을 따라간다).
pub(super) fn meta_modal_allows(c: &Command) -> bool {
    is_meta_command(c)
        || matches!(
            c,
            Command::Quit | Command::Open(_) | Command::Drop { .. } | Command::Close
        )
}

/// 파일 이름만(경로 없이) 사람이 읽는 이름. 이름은 공격자가 정한 것이라 개행·bidi 제어 문자를 없앤다(복사 텍스트 머리줄
/// 위조·글 방향 뒤집기 방지).
pub fn source_label(id: &SourceId) -> String {
    let raw = match id {
        SourceId::File { path } => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        SourceId::ArchiveEntry { raw_name, .. } => {
            let name = crate::archive::names::clean_display(&String::from_utf8_lossy(raw_name));
            name.rsplit('/').next().unwrap_or("").to_owned()
        }
        SourceId::Memory { label, .. } => label.clone(),
    };
    crate::meta::text::sanitize_line(&raw)
}

impl Viewer {
    /// 메타 서비스를 꽂는다(UI가 `Waker`와 함께 만든다).
    pub fn set_meta_service(&mut self, service: Arc<MetaService>) {
        self.meta.service = Some(service);
    }

    /// 사진 정보 창이 열려 있는가.
    pub fn meta_open(&self) -> bool {
        self.meta.open
    }

    /// 정보 창의 현재 탭.
    pub fn meta_tab(&self) -> MetaTab {
        self.meta.tab
    }

    /// 화면 모서리 요약이 켜져 있는가(설정에 저장되는 옵션).
    pub fn meta_summary_on(&self) -> bool {
        self.options.meta_summary
    }

    /// 지금 정보를 보여 줄 장들: 두 쪽 보기는 리드와 짝, 그 밖(한 장·웹툰)은 현재 장.
    pub fn meta_sources(&self) -> Vec<SourceId> {
        let mut out: Vec<SourceId> = self.source.iter().cloned().collect();
        if self.spread_active()
            && let Some(p) = self.partner_source()
        {
            out.push(p.clone());
        }
        out
    }

    /// 요약이나 창이 켜져 있을 때만 현재 장들을 읽게 하고, 아니면 읽을 것이 없다고 알린다(서비스가 같은 목록이면
    /// 아무 일도 하지 않는다). UI가 매 프레임 부른다.
    pub fn meta_sync(&self) {
        let Some(service) = &self.meta.service else {
            return;
        };
        let wanted = if self.meta.open || self.options.meta_summary {
            self.meta_sources()
        } else {
            Vec::new()
        };
        service.set_wanted(wanted);
    }

    /// 보여 줄 장들과 각 상태(읽을 목록에 없으면 `None`).
    pub fn meta_states(&self) -> Vec<(SourceId, Option<MetaState>)> {
        let service = self.meta.service.as_ref();
        self.meta_sources()
            .into_iter()
            .map(|id| {
                let state = service.and_then(|s| s.get(&id));
                (id, state)
            })
            .collect()
    }

    /// `n`번째 장의 GPS 위치(읽힌 EXIF에 있을 때).
    pub fn meta_gps(&self, n: usize) -> Option<GpsPosition> {
        let (_, state) = self.meta_states().into_iter().nth(n)?;
        match state? {
            MetaState::Ready(r) => r.exif.as_ref()?.gps,
            _ => None,
        }
    }

    /// 현재 탭 내용(두 쪽이면 파일마다 `# 이름` 머리줄을 달아 이어 붙인다). 클립보드용: 정화·256 KiB 상한이 이미 걸려 있다.
    pub fn meta_copy_text(&self) -> String {
        let states = self.meta_states();
        let many = states.len() > 1;
        let mut out = String::new();
        for (id, state) in states {
            let Some(MetaState::Ready(r)) = state else {
                continue;
            };
            if many {
                out.push_str(&format!("# {}\n", source_label(&id)));
            }
            out.push_str(&r.tab_text(self.meta.tab));
            if many {
                out.push('\n');
            }
        }
        crate::meta::text::truncate_bytes(&out, crate::meta::report::MAX_COPY_BYTES).to_owned()
    }

    pub(super) fn meta_execute(&mut self, command: Command) -> Vec<Effect> {
        match command {
            Command::ToggleMetaSummary => self.options.meta_summary = !self.options.meta_summary,
            Command::ToggleMetaWindow => {
                if self.meta.open {
                    self.meta.open = false;
                } else if self.source.is_some() {
                    self.meta.open = true;
                    self.meta.tab = MetaTab::Exif;
                }
            }
            Command::MetaClose => self.meta.open = false,
            Command::MetaTabNext => self.meta.tab = self.meta.tab.next(),
            Command::MetaTabPrev => self.meta.tab = self.meta.tab.prev(),
            Command::MetaCopy => {
                let text = self.meta_copy_text();
                if !text.is_empty() {
                    return vec![Effect::CopyText(text)];
                }
            }
            Command::MetaOpenMap(n) => {
                // 키(0)는 위치가 있는 첫 파일, 버튼(n)은 그 파일의 위치.
                let gps = self.meta_gps(n).or_else(|| {
                    (n == 0)
                        .then(|| (1..self.meta_sources().len()).find_map(|i| self.meta_gps(i)))
                        .flatten()
                });
                if let Some(g) = gps {
                    return vec![Effect::OpenUrl(g.map_url())];
                }
            }
            _ => {}
        }
        self.meta_sync();
        Vec::new()
    }
}
