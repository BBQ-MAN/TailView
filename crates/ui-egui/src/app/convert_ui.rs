//! 일괄 변환 대화상자의 상태와 일(M13b). 변환 자체는 코어 `ConvertTask`가 작업 스레드에서 한다: 여기에는 디코드·인코드·파일 쓰기가
//! 없고, 입력 모으기·옵션 칸·진행·결과·취소 확인만 있다. 그리기는 `convert_view.rs`.

use super::ViewerApp;
use super::convert_form::{ConvertForm, FormProblem};
use eframe::egui;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use tailview_core::convert::{
    BatchError, BatchReport, Collected, ConvertEnv, ConvertJob, ConvertOptions, ConvertTask, Event,
    ItemOutcome, MAX_BATCH_ITEMS, OnExists, SourceFate, collect_inputs, validate_presets,
};
use tailview_core::{CancelToken, Command, MsgKey, SourceId, Trasher, text};

/// 결과 목록에 담는 줄 수 상한(나머지는 "…외 N개").
pub(super) const MAX_ROWS: usize = 1000;
/// 진행 중 다시 그리는 간격.
const POLL: Duration = Duration::from_millis(50);
/// 앱을 끝낼 때 취소한 변환이 임시 파일을 지우고 멈추기를 기다리는 시간.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Setup,
    Running,
    Done,
}

/// 시작하지 못한 이유(대화상자 아래에 빨갛게 보인다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    Form(FormProblem),
    Batch(BatchError),
    NoInputs,
    Spawn,
}

/// 결과 목록의 줄 종류(글은 그릴 때 만든다: 언어가 바뀔 수 있다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowKind {
    Failed,
    Skipped,
    Note(usize),
    Kept,
}

struct Collecting {
    rx: Receiver<Collected>,
    cancel: CancelToken,
}

pub(super) struct ConvertUi {
    pub form: ConvertForm,
    pub phase: Phase,
    /// 목록 전체(참)인가 현재 파일만(거짓)인가.
    pub whole_list: bool,
    list_files: Vec<PathBuf>,
    current_file: Option<PathBuf>,
    /// 끌어 놓아 더한 파일.
    pub added: Vec<PathBuf>,
    pub truncated: bool,
    /// 쓸 수 없어 뺀 입력 수.
    pub left_out: usize,
    collecting: Vec<Collecting>,
    task: Option<ConvertTask>,
    pub done: usize,
    pub total: usize,
    pub cancelling: bool,
    pub report: Option<BatchReport>,
    pub rows: Vec<(usize, RowKind)>,
    pub problem: Option<Problem>,
    pub confirm_close: bool,
    /// 취소 확인이 지난 프레임에 그려졌는가(Esc가 "닫기 요청"인지 "계속 변환"인지 가른다).
    pub confirm_drawn: bool,
    pub shown: bool,
    pub pick_requested: bool,
    trasher: Arc<dyn Trasher>,
    /// 시험이 변환 환경을 마지막으로 손본다(단계 훅으로 변환을 붙잡는다). 시험의 기본은 화면 보호기 막기(`caffeinate`)를 끈다.
    #[cfg(test)]
    pub env_hook: Option<Box<dyn Fn(ConvertEnv) -> ConvertEnv>>,
}

impl ConvertUi {
    pub(super) fn new(trasher: Arc<dyn Trasher>) -> Self {
        Self {
            form: ConvertForm::from_options(&ConvertOptions::new(
                tailview_core::convert::OutFormat::Png,
            )),
            phase: Phase::Setup,
            whole_list: false,
            list_files: Vec::new(),
            current_file: None,
            added: Vec::new(),
            truncated: false,
            left_out: 0,
            collecting: Vec::new(),
            task: None,
            done: 0,
            total: 0,
            cancelling: false,
            report: None,
            rows: Vec::new(),
            problem: None,
            confirm_close: false,
            confirm_drawn: false,
            shown: false,
            pick_requested: false,
            trasher,
            #[cfg(test)]
            env_hook: Some(Box::new(|e| e.with_keep_awake(false))),
        }
    }

    pub(super) fn set_trasher(&mut self, t: Arc<dyn Trasher>) {
        self.trasher = t;
    }

    /// 기본 입력(목록 전체 또는 현재 파일)의 수.
    pub(super) fn list_count(&self) -> usize {
        self.list_files.len()
    }

    pub(super) fn has_current_file(&self) -> bool {
        self.current_file.is_some()
    }

    /// 변환할 파일들(기본 입력 + 더한 파일, 상한까지).
    pub(super) fn inputs(&self) -> Vec<PathBuf> {
        let base: &[PathBuf] = if self.whole_list {
            &self.list_files
        } else {
            self.current_file.as_slice()
        };
        base.iter()
            .chain(&self.added)
            .take(MAX_BATCH_ITEMS)
            .cloned()
            .collect()
    }

    pub(super) fn input_count(&self) -> usize {
        let base = if self.whole_list {
            self.list_files.len()
        } else {
            usize::from(self.current_file.is_some())
        };
        (base + self.added.len()).min(MAX_BATCH_ITEMS)
    }

    /// 변환이 돌고 있고 아직 취소하지 않았는가(닫으면 취소 확인을 물어야 한다).
    pub(super) fn running(&self) -> bool {
        self.task.is_some() && !self.cancelling
    }

    fn finish(&mut self, report: BatchReport) {
        self.rows = report
            .items
            .iter()
            .enumerate()
            .flat_map(|(i, it)| match &it.outcome {
                ItemOutcome::Failed(_) => vec![(i, RowKind::Failed)],
                ItemOutcome::Skipped { .. } => vec![(i, RowKind::Skipped)],
                ItemOutcome::Converted(c) => {
                    let mut rows: Vec<_> =
                        (0..c.notes.len()).map(|n| (i, RowKind::Note(n))).collect();
                    if matches!(c.source, SourceFate::TrashFailed(_)) {
                        rows.push((i, RowKind::Kept));
                    }
                    rows
                }
                ItemOutcome::Cancelled | ItemOutcome::Aborted => Vec::new(),
            })
            .take(MAX_ROWS)
            .collect();
        self.total = report.items.len();
        self.done = self.total;
        self.report = Some(report);
        self.phase = Phase::Done;
        self.task = None;
        self.cancelling = false;
    }
}

impl ViewerApp {
    /// 대화상자가 열렸다: 지난 일이 돌고 있지 않으면 기억해 둔 옵션과 지금 목록으로 새로 시작한다.
    pub(super) fn convert_on_open(&mut self) {
        let c = &mut self.convert;
        c.confirm_close = false;
        if c.phase == Phase::Running {
            return;
        }
        c.form = ConvertForm::from_options(&self.settings.convert_last);
        c.phase = Phase::Setup;
        c.report = None;
        c.rows.clear();
        c.problem = None;
        c.added.clear();
        c.truncated = false;
        c.left_out = 0;
        c.collecting.drain(..).for_each(|x| x.cancel.cancel());
        c.list_files = self
            .viewer
            .list()
            .entries()
            .iter()
            .filter_map(|e| e.path().map(Path::to_path_buf))
            .take(MAX_BATCH_ITEMS)
            .collect();
        c.current_file = match self.viewer.source() {
            Some(SourceId::File { path }) => Some(path.clone()),
            _ => None,
        };
        c.whole_list = c.list_files.len() > 1;
    }

    /// 닫기 명령을 가로챈다. 변환이 돌고 있으면 닫지 않고 취소 확인을 띄운다(`true` = 삼켰다).
    pub(super) fn convert_close_gate(&mut self) -> bool {
        if !self.convert.running() {
            return false;
        }
        if !self.convert.confirm_drawn {
            self.convert.confirm_close = true;
        }
        true
    }

    /// 닫힐 때: 칸 값을 기억한다.
    pub(super) fn convert_on_close(&mut self) {
        self.convert.confirm_close = false;
        if let Ok(o) = self.convert.form.options() {
            self.convert_remember(&o);
        }
    }

    /// 지금 옵션을 설정에 기억한다. 원본 삭제·덮어쓰기는 기억하지 않는다(안전한 값에서 시작).
    fn convert_remember(&mut self, o: &ConvertOptions) {
        let mut keep = o.clone();
        keep.delete_source = false;
        if keep.on_exists == OnExists::Overwrite {
            keep.on_exists = OnExists::Skip;
        }
        if self.settings.convert_last != keep {
            self.settings.convert_last = keep;
            self.mark_dirty(Instant::now());
        }
    }

    pub(super) fn convert_start(&mut self) {
        if self.convert.task.is_some() {
            return;
        }
        let options = match self.convert.form.options() {
            Ok(o) => o,
            Err(p) => {
                self.convert.problem = Some(Problem::Form(p));
                return;
            }
        };
        let inputs = self.convert.inputs();
        if inputs.is_empty() {
            self.convert.problem = Some(Problem::NoInputs);
            return;
        }
        self.convert_remember(&options);
        let total = inputs.len();
        let job = ConvertJob {
            inputs,
            out_dir: self.convert.form.out_dir.clone(),
            options,
        };
        let env = self.convert_env();
        match ConvertTask::spawn(job, env, Arc::clone(&self.wake)) {
            Ok(task) => {
                let c = &mut self.convert;
                c.task = Some(task);
                c.phase = Phase::Running;
                c.done = 0;
                c.total = total;
                c.cancelling = false;
                c.problem = None;
                c.report = None;
                c.rows.clear();
            }
            Err(_) => self.convert.problem = Some(Problem::Spawn),
        }
    }

    /// 변환 환경: 뷰어와 같은 격리(`ConvertEnv::new`가 `default_isolation`을 쓴다)·앱의 휴지통·도는 동안 화면 보호기 막기.
    pub(super) fn convert_env(&self) -> ConvertEnv {
        let env = ConvertEnv::new()
            .with_keep_awake(true)
            .with_trasher(Arc::clone(&self.convert.trasher));
        #[cfg(test)]
        let env = match &self.convert.env_hook {
            Some(hook) => hook(env),
            None => env,
        };
        env
    }

    /// 변환을 멈추라고 한다(끝난 항목은 남고, 쓰던 파일은 코어가 지운다). 결과는 `poll_convert`가 받는다.
    pub(super) fn convert_cancel(&mut self) {
        if let Some(t) = &self.convert.task {
            t.cancel();
            self.convert.cancelling = true;
        }
    }

    /// 취소하고 닫는다(닫기 확인에서 "취소하고 닫기").
    pub(super) fn convert_cancel_and_close(&mut self) {
        self.convert_cancel();
        self.convert.confirm_close = false;
        self.run(Command::ConvertClose);
    }

    /// 결과 화면에서 옵션 화면으로 돌아간다(칸 값은 그대로).
    pub(super) fn convert_back(&mut self) {
        if self.convert.phase == Phase::Done {
            self.convert.phase = Phase::Setup;
            self.convert.report = None;
            self.convert.rows.clear();
        }
    }

    /// 대화상자에 끌어 놓은 경로(파일·폴더)를 작업 스레드에서 모아 더한다(폴더 훑기가 화면을 막지 않게).
    pub(super) fn convert_add_dropped(&mut self, paths: Vec<PathBuf>) {
        if self.convert.phase != Phase::Setup {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (wake, cancel) = (Arc::clone(&self.wake), CancelToken::default());
        let token = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("tailview-convert-collect".into())
            .spawn(move || {
                let _ = tx.send(collect_inputs(&paths, false, MAX_BATCH_ITEMS, &token));
                wake();
            });
        if spawned.is_ok() {
            self.convert.collecting.push(Collecting { rx, cancel });
        } else {
            self.convert.left_out += 1;
        }
    }

    fn convert_merge(&mut self, got: Collected) {
        let c = &mut self.convert;
        let mut seen: HashSet<&Path> = c.list_files.iter().map(PathBuf::as_path).collect();
        seen.extend(c.added.iter().map(PathBuf::as_path));
        let fresh: Vec<PathBuf> = got
            .files
            .into_iter()
            .filter(|p| !seen.contains(p.as_path()))
            .collect();
        c.truncated |= got.truncated;
        c.left_out += got.problems.len();
        for f in fresh {
            if c.list_files.len() + c.added.len() >= MAX_BATCH_ITEMS {
                c.truncated = true;
                break;
            }
            c.added.push(f);
        }
    }

    /// 매 프레임: 모으는 일과 도는 변환의 진행·끝을 반영한다.
    pub(super) fn poll_convert(&mut self, ctx: &egui::Context) {
        let mut ready = Vec::new();
        self.convert.collecting.retain(|x| match x.rx.try_recv() {
            Ok(got) => {
                ready.push(got);
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        for got in ready {
            self.convert_merge(got);
        }
        let Some(task) = &self.convert.task else {
            return;
        };
        let (mut done, mut total) = (self.convert.done, self.convert.total);
        while let Ok(ev) = task.events().try_recv() {
            match ev {
                Event::Started { total: t } => total = t,
                Event::Item {
                    done: d, total: t, ..
                } => (done, total) = (d, t),
            }
        }
        (self.convert.done, self.convert.total) = (done, total);
        match task.take_report() {
            Some(Ok(report)) => self.convert.finish(report),
            Some(Err(e)) => {
                let c = &mut self.convert;
                c.problem = Some(Problem::Batch(e));
                c.phase = Phase::Setup;
                c.task = None;
                c.cancelling = false;
            }
            None => ctx.request_repaint_after(POLL),
        }
    }

    /// 폴더 대화상자(출력 폴더 고르기).
    pub(super) fn convert_pick_folder(&mut self) {
        if std::mem::take(&mut self.convert.pick_requested) && self.dialogs {
            let picked = rfd::FileDialog::new()
                .set_title(text(self.lang, MsgKey::ConvertOutPickTitle))
                .pick_folder();
            if let Some(dir) = picked {
                self.convert.form.out_dir = Some(dir);
            }
        }
    }

    /// 앱을 끝낼 때: 돌고 있는 변환을 취소하고 쓰던 파일이 지워질 때까지 잠깐 기다린다.
    pub(super) fn convert_shutdown(&mut self) {
        let Some(task) = &self.convert.task else {
            return;
        };
        task.cancel();
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        while task.take_report().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.convert.task = None;
    }

    /// 지금 크기 칸을 프리셋으로 저장한다(같은 이름은 바꾼다). 틀리면 이유를 보인다.
    pub(super) fn convert_save_preset(&mut self) {
        let preset = match self.convert.form.to_preset() {
            Ok(p) => p,
            Err(e) => {
                self.convert.problem = Some(Problem::Form(e));
                return;
            }
        };
        let key = preset.name.to_lowercase();
        let mut list = self.settings.convert_presets.clone();
        list.retain(|q| q.name.trim().to_lowercase() != key);
        list.push(preset);
        match validate_presets(&list) {
            Ok(()) => {
                self.convert.form.preset_sel = Some(list.len() - 1);
                self.convert.form.preset_name.clear();
                self.convert.problem = None;
                self.settings.convert_presets = list;
                self.mark_dirty(Instant::now());
            }
            Err(e) => self.convert.problem = Some(Problem::Form(FormProblem::Option(e))),
        }
    }

    pub(super) fn convert_delete_preset(&mut self) {
        if let Some(i) = self.convert.form.preset_sel.take()
            && i < self.settings.convert_presets.len()
        {
            self.settings.convert_presets.remove(i);
            self.mark_dirty(Instant::now());
        }
    }

    pub(super) fn convert_apply_preset(&mut self, i: usize) {
        if let Some(p) = self.settings.convert_presets.get(i).cloned() {
            self.convert.form.preset_sel = Some(i);
            self.convert.form.apply_preset(&p);
        }
    }
}
