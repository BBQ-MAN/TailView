//! 일괄 변환 대화상자의 제어 채널 연결(M13b, `control` 기능 빌드만): 상태 조회와 칸 채우기·시작·취소. 평가자가 스크린샷과 종단
//! 시험을 하게 한다. 대화상자는 원격으로 열지 않는다(`--ui convert`로만: D-43). **원본 삭제·덮어쓰기는 원격으로 켜지 못한다**
//! (칸을 채우는 요청이 그 값을 거부한다): 원격은 변환 결과를 새 파일로 쓰는 일까지만 시킬 수 있다. 응답·상태에는 경로를 싣지 않는다.

use super::ViewerApp;
use super::convert_form::{ConvertForm, FormProblem, SizeMode};
use super::convert_ui::{Phase, Problem};
use crate::control::Reply;
use crate::control::protocol::Request;
use serde_json::{Value, json};
use std::path::PathBuf;
use tailview_core::convert::{
    BatchError, ItemOutcome, OnExists, OutFormat, SkipReason, SourceFate, StopReason,
};

/// 상태 목록에 싣는 항목 수 상한.
const MAX_ITEMS: usize = 200;

/// 칸 밖의 일: 모든 줄이 통과한 뒤에 한다.
enum Deferred {
    WholeList(bool),
    Add(PathBuf),
    ClearAdded,
}

fn problem_code(p: &Problem) -> String {
    match p {
        Problem::Form(FormProblem::Size) => "form:size".into(),
        Problem::Form(FormProblem::Pad) => "form:pad".into(),
        Problem::Form(FormProblem::Option(o)) => format!("form:{o:?}").to_lowercase(),
        Problem::Batch(BatchError::Options(o)) => format!("batch:options:{o:?}").to_lowercase(),
        Problem::Batch(BatchError::OutDir(e)) => {
            format!("batch:out_dir:{:?}", e.kind).to_lowercase()
        }
        Problem::Batch(BatchError::TooManyItems) => "batch:too_many".into(),
        Problem::Batch(BatchError::Internal) => "batch:internal".into(),
        Problem::Batch(BatchError::Cancelled) => "batch:cancelled".into(),
        Problem::NoInputs => "no_inputs".into(),
        Problem::Spawn => "spawn".into(),
    }
}

fn skip_code(r: SkipReason) -> &'static str {
    match r {
        SkipReason::Exists => "exists",
        SkipReason::DuplicateTarget => "duplicate_target",
        SkipReason::DuplicateInput => "duplicate_input",
    }
}

impl ViewerApp {
    /// 대화상자 상태(읽기 전용). 파일 이름은 싣고 경로는 싣지 않는다.
    pub(super) fn convert_state_json(&self) -> Value {
        let c = &self.convert;
        let f = &c.form;
        let phase = match c.phase {
            Phase::Setup => "setup",
            Phase::Running => "running",
            Phase::Done => "done",
        };
        let items: Vec<Value> = c
            .report
            .iter()
            .flat_map(|r| &r.items)
            .take(MAX_ITEMS)
            .map(|i| {
                let name = i
                    .source
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                let (status, reason) = match &i.outcome {
                    ItemOutcome::Converted(d) => (
                        match d.source {
                            SourceFate::Trashed => "converted_trashed",
                            SourceFate::TrashFailed(_) => "converted_kept_failed",
                            SourceFate::Kept => "converted",
                        },
                        d.output
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned()),
                    ),
                    ItemOutcome::Skipped { reason, .. } => {
                        ("skipped", Some(skip_code(*reason).into()))
                    }
                    ItemOutcome::Failed(e) => {
                        ("failed", Some(format!("{:?}", e.kind).to_lowercase()))
                    }
                    ItemOutcome::Cancelled => ("cancelled", None),
                    ItemOutcome::Aborted => ("aborted", None),
                };
                json!({ "name": name, "status": status, "reason": reason })
            })
            .collect();
        json!({
            "open": self.viewer.convert_open(),
            "phase": phase,
            "cancelling": c.cancelling,
            "confirm_close": c.confirm_close,
            "inputs": c.input_count(),
            "whole_list": c.whole_list,
            "added": c.added.len(),
            "progress": [c.done, c.total],
            "form": {
                "format": f.format.name(),
                "quality": f.quality,
                "size_mode": format!("{:?}", f.size_mode).to_lowercase(),
                "max_side": f.max_side,
                "width": f.width,
                "height": f.height,
                "pad": f.pad,
                "prefix": f.prefix,
                "suffix": f.suffix,
                "on_exists": format!("{:?}", f.on_exists).to_lowercase(),
                "delete_source": f.delete_source,
                "copy_exif": f.copy_exif,
                "upscale": f.upscale,
                "out_dir_set": f.out_dir.is_some(),
            },
            "problem": c.problem.as_ref().map(problem_code),
            "summary": c.report.as_ref().map(|r| {
                let s = r.summary();
                json!({
                    "converted": s.converted, "skipped": s.skipped, "failed": s.failed,
                    "cancelled": s.cancelled, "aborted": s.aborted,
                    "trash_failed": s.trash_failed, "bytes_out": s.bytes_out,
                })
            }),
            "stopped": c.report.as_ref().and_then(|r| r.stopped).map(|s| match s {
                StopReason::Cancelled => "cancelled".to_owned(),
                StopReason::RepeatedFailure(k) => format!("repeated_failure:{k:?}").to_lowercase(),
            }),
            "items": items,
        })
    }

    /// 칸 하나를 사본 `f`에 채운다. 모르는 키·틀린 값·원격으로 켤 수 없는 값은 이유 코드로 거부한다. 칸 밖의 일(입력 모으기)은
    /// 돌려주고 호출자가 모든 줄이 통과한 뒤에 한다.
    fn convert_set_one(
        f: &mut ConvertForm,
        key: &str,
        value: &str,
    ) -> Result<Option<Deferred>, &'static str> {
        let bool_of = |v: &str| match v {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err("bad_value"),
        };
        match key {
            "format" => f.format = OutFormat::parse(value).ok_or("bad_value")?,
            "quality" => f.quality = value.parse().map_err(|_| "bad_value")?,
            "resize" => match value.split_once(':') {
                None if value == "none" => f.size_mode = SizeMode::Keep,
                Some(("max", n)) => (f.size_mode, f.max_side) = (SizeMode::MaxSide, n.to_owned()),
                Some(("fit", wh)) => {
                    let (w, h) = wh.split_once('x').ok_or("bad_value")?;
                    (f.size_mode, f.width, f.height) = (SizeMode::Box, w.to_owned(), h.to_owned());
                }
                _ => return Err("bad_value"),
            },
            "pad" => f.pad = value.to_owned(),
            "prefix" => f.prefix = value.to_owned(),
            "suffix" => f.suffix = value.to_owned(),
            "on_exists" => {
                f.on_exists = match OnExists::parse(value).ok_or("bad_value")? {
                    OnExists::Overwrite => return Err("not_allowed"),
                    other => other,
                }
            }
            "copy_exif" => f.copy_exif = bool_of(value)?,
            "upscale" => f.upscale = bool_of(value)?,
            "delete_source" => return Err("not_allowed"),
            "out" => f.out_dir = Some(PathBuf::from(value)),
            "mode" => match value {
                "list" => return Ok(Some(Deferred::WholeList(true))),
                "file" => return Ok(Some(Deferred::WholeList(false))),
                _ => return Err("bad_value"),
            },
            "add" => return Ok(Some(Deferred::Add(PathBuf::from(value)))),
            "clear_added" => return Ok(Some(Deferred::ClearAdded)),
            _ => return Err("unknown_key"),
        }
        Ok(None)
    }

    /// 변환 요청들을 처리한다.
    pub(super) fn control_convert(&mut self, request: Request) -> Reply {
        if !self.viewer.convert_open() {
            return Reply::Rejected("convert_closed");
        }
        match request {
            Request::ConvertSet(lines) => {
                // 원자적이다: 모든 줄을 사본에 먼저 적용해 보고, 하나라도 거절되면 상태를 바꾸지 않는다.
                let mut form = self.convert.form.clone();
                let mut later = Vec::new();
                for line in lines.lines().filter(|l| !l.trim().is_empty()) {
                    // 값 없는 줄(`clear_added`)은 키만 있는 것이다.
                    let (k, v) = line.split_once('=').unwrap_or((line, ""));
                    match Self::convert_set_one(&mut form, k.trim(), v) {
                        Ok(d) => later.extend(d),
                        Err(why) => return Reply::Rejected(why),
                    }
                }
                self.convert.form = form;
                for d in later {
                    match d {
                        Deferred::WholeList(on) => self.convert.whole_list = on,
                        Deferred::Add(p) => self.convert_add_dropped(vec![p]),
                        Deferred::ClearAdded => self.convert.added.clear(),
                    }
                }
                Reply::Done
            }
            Request::ConvertStart => {
                self.convert_start();
                Reply::Done
            }
            Request::ConvertCancel => {
                self.convert_cancel();
                Reply::Done
            }
            _ => Reply::Rejected("bad_request"),
        }
    }
}
