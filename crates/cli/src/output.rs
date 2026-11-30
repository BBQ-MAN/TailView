//! 결과 출력: 사람이 읽는 줄(진행 중 항목마다)과 `--json` 문서(끝에 하나). JSON은 자체 작성이다(`serde_json`은 배포 빌드 그래프에 없다).

use crate::text::{bi, note, plain, reason, same_file_reason, skip_reason};
use std::io::Write;
use std::path::{Path, PathBuf};
use tailview_core::convert::{
    BatchReport, ItemOutcome, ItemReport, PlanAction, PlannedItem, SkipReason, SourceFate,
    StopReason, Summary,
};
use tailview_core::{ErrorKind, Lang, ViewerError};

/// `CamelCase` → `snake_case`(JSON의 오류·이유 코드).
pub fn snake(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn kind_code(k: ErrorKind) -> String {
    snake(&format!("{k:?}"))
}

fn skip_code(r: SkipReason) -> String {
    snake(&format!("{r:?}"))
}

fn stop_code(s: StopReason) -> String {
    match s {
        StopReason::Cancelled => "cancelled".to_owned(),
        StopReason::RepeatedFailure(k) => format!("repeated_failure:{}", kind_code(k)),
    }
}

/// JSON 문자열 리터럴(따옴표 포함).
fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn jp(p: &Path) -> String {
    js(&p.to_string_lossy())
}

/// 사람이 읽는 출력의 경로: 제어 문자는 이스케이프해서 보인다(터미널을 조종하는 이름 방지).
fn shown(p: &Path) -> String {
    plain(&p.display().to_string())
}

// ---------- 사람이 읽는 출력 ----------

/// 끝난 항목 하나를 한 줄(과 경고 줄)로. 실패·경고는 stderr, 나머지는 stdout.
pub fn human_item(lang: Lang, r: &ItemReport, out: &mut dyn Write, err: &mut dyn Write) {
    let src = shown(&r.source);
    match &r.outcome {
        ItemOutcome::Converted(c) => {
            let (dest, w, h, b) = (shown(&c.output), c.width, c.height, c.bytes);
            let _ = writeln!(
                out,
                "{}",
                bi(
                    lang,
                    format!("변환: {src} → {dest} ({w}×{h}, {b} B)"),
                    format!("Converted: {src} -> {dest} ({w}x{h}, {b} B)"),
                )
            );
            for n in &c.notes {
                let _ = writeln!(err, "  ! {}", note(lang, *n));
            }
            match &c.source {
                SourceFate::Kept => {}
                SourceFate::Trashed => {
                    let _ = writeln!(
                        out,
                        "  {}",
                        bi(
                            lang,
                            "원본을 휴지통으로 보냄".into(),
                            "Source moved to trash".into()
                        )
                    );
                }
                SourceFate::TrashFailed(e) => {
                    let why = reason(lang, e.kind);
                    let _ = writeln!(
                        err,
                        "  ! {}",
                        bi(
                            lang,
                            format!("원본을 삭제하지 못함(원본은 그대로): {why}"),
                            format!("Source not deleted (kept): {why}")
                        )
                    );
                }
            }
        }
        ItemOutcome::Skipped { dest, reason: why } => {
            let (dest, why) = (shown(dest), skip_reason(lang, *why));
            let _ = writeln!(
                out,
                "{}",
                bi(
                    lang,
                    format!("건너뜀: {src} ({why}: {dest})"),
                    format!("Skipped: {src} ({why}: {dest})")
                )
            );
        }
        ItemOutcome::Failed(e) => {
            let why = reason(lang, e.kind);
            let _ = writeln!(
                err,
                "{}",
                bi(
                    lang,
                    format!("실패: {src}: {why}"),
                    format!("Failed: {src}: {why}")
                )
            );
        }
        ItemOutcome::Cancelled | ItemOutcome::Aborted => {}
    }
}

fn plus(n: usize, ko: &str, en: &str, lang: Lang) -> String {
    if n == 0 {
        String::new()
    } else {
        bi(lang, format!(", {ko} {n}"), format!(", {en} {n}"))
    }
}

/// 끝 요약 줄들. `problems`는 모으기 단계의 입력 문제 수(실패로 센다).
pub fn human_summary(
    lang: Lang,
    s: &Summary,
    problems: usize,
    stopped: Option<StopReason>,
    out: &mut dyn Write,
) {
    let failed = s.failed + problems;
    let extra = format!(
        "{}{}{}",
        plus(s.cancelled, "취소", "Cancelled", lang),
        plus(s.aborted, "시작 안 함", "Not started", lang),
        plus(s.trash_failed, "원본 남음", "Sources kept", lang),
    );
    let _ = writeln!(
        out,
        "{}",
        bi(
            lang,
            format!(
                "완료: 변환 {} · 건너뜀 {} · 실패 {failed}{}",
                s.converted,
                s.skipped,
                extra.replace(", ", " · ")
            ),
            format!(
                "Done: Converted {}, Skipped {}, Failed {failed}{extra}",
                s.converted, s.skipped
            ),
        )
    );
    match stopped {
        Some(StopReason::Cancelled) => {
            let _ = writeln!(out, "{}", bi(lang, "취소됨".into(), "Cancelled".into()));
        }
        Some(StopReason::RepeatedFailure(k)) => {
            let why = reason(lang, k);
            let _ = writeln!(
                out,
                "{}",
                bi(
                    lang,
                    format!("중단: 같은 쓰기 오류가 이어져 멈춤({why})"),
                    format!("Stopped: repeated write failures ({why})"),
                )
            );
        }
        None => {}
    }
}

/// 입력 문제(없는 파일 등) 한 줄.
pub fn human_problem(lang: Lang, p: &Path, e: &ViewerError, err: &mut dyn Write) {
    let why = reason(lang, e.kind);
    let src = shown(p);
    let _ = writeln!(
        err,
        "{}",
        bi(
            lang,
            format!("실패: {src}: {why}"),
            format!("Failed: {src}: {why}")
        )
    );
}

/// 예행 연습의 계획 한 줄.
pub fn human_plan(lang: Lang, it: &PlannedItem, out: &mut dyn Write, err: &mut dyn Write) {
    let src = shown(&it.source);
    match &it.action {
        PlanAction::Write { dir, name } => {
            let dest = shown(&dir.join(name));
            let _ = writeln!(
                out,
                "{}",
                bi(
                    lang,
                    format!("쓸 예정: {src} → {dest}"),
                    format!("Would write: {src} -> {dest}")
                )
            );
        }
        PlanAction::Skip { dest, reason: why } => {
            let (dest, why) = (shown(dest), skip_reason(lang, *why));
            let _ = writeln!(
                out,
                "{}",
                bi(
                    lang,
                    format!("건너뜀 예정: {src} ({why}: {dest})"),
                    format!("Would skip: {src} ({why}: {dest})")
                )
            );
        }
        PlanAction::Reject(e) => {
            let why = if e.kind == ErrorKind::SameFile && e.detail.contains("input file") {
                same_file_reason(lang)
            } else {
                reason(lang, e.kind)
            };
            let _ = writeln!(
                err,
                "{}",
                bi(
                    lang,
                    format!("거부: {src}: {why}"),
                    format!("Rejected: {src}: {why}")
                )
            );
        }
    }
}

/// 예행 연습 요약. 개수는 (쓸 것, 건너뜀, 거부).
pub fn human_plan_summary(lang: Lang, counts: (usize, usize, usize), out: &mut dyn Write) {
    let (w, s, r) = counts;
    let _ = writeln!(
        out,
        "{}",
        bi(
            lang,
            format!("(예행 연습: 아무것도 쓰지 않음) 쓸 파일 {w} · 건너뜀 {s} · 거부 {r}"),
            format!("(dry run: nothing written) Would write {w}, skip {s}, reject {r}"),
        )
    );
}

// ---------- JSON ----------

fn problems_json(lang: Lang, problems: &[(PathBuf, ViewerError)]) -> String {
    let items: Vec<String> = problems
        .iter()
        .map(|(p, e)| {
            format!(
                "{{\"source\":{},\"error\":{},\"message\":{}}}",
                jp(p),
                js(&kind_code(e.kind)),
                js(reason(lang, e.kind))
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn item_json(lang: Lang, r: &ItemReport) -> String {
    let head = format!("\"index\":{},\"source\":{}", r.index, jp(&r.source));
    let body = match &r.outcome {
        ItemOutcome::Converted(c) => {
            let notes: Vec<String> = c.notes.iter().map(|n| js(&note_code(*n))).collect();
            let (fate, err) = match &c.source {
                SourceFate::Kept => ("kept", None),
                SourceFate::Trashed => ("trashed", None),
                SourceFate::TrashFailed(e) => ("trash_failed", Some(kind_code(e.kind))),
            };
            let err = err.map_or(String::new(), |k| format!(",\"source_error\":{}", js(&k)));
            format!(
                "\"status\":\"converted\",\"output\":{},\"bytes\":{},\"width\":{},\"height\":{},\"notes\":[{}],\"source_fate\":\"{fate}\"{err}",
                jp(&c.output),
                c.bytes,
                c.width,
                c.height,
                notes.join(",")
            )
        }
        ItemOutcome::Skipped { dest, reason: why } => {
            format!(
                "\"status\":\"skipped\",\"reason\":{},\"dest\":{}",
                js(&skip_code(*why)),
                jp(dest)
            )
        }
        ItemOutcome::Failed(e) => format!(
            "\"status\":\"failed\",\"error\":{},\"message\":{}",
            js(&kind_code(e.kind)),
            js(reason(lang, e.kind))
        ),
        ItemOutcome::Cancelled => "\"status\":\"cancelled\"".to_owned(),
        ItemOutcome::Aborted => "\"status\":\"aborted\"".to_owned(),
    };
    format!("{{{head},{body}}}")
}

fn note_code(n: tailview_core::convert::Note) -> String {
    use tailview_core::convert::{MetaWhy, Note};
    match n {
        Note::MetaNotCopied(w) => format!(
            "meta_not_copied:{}",
            match w {
                MetaWhy::TargetUnsupported => "target_unsupported",
                MetaWhy::SourceUnsupported => "source_unsupported",
                MetaWhy::TooLarge => "too_large",
                MetaWhy::Malformed => "malformed",
            }
        ),
        Note::FirstFrameOnly => "first_frame_only".to_owned(),
        Note::FirstPageOnly(n) => format!("first_page_only:{n}"),
        Note::AlphaFlattened => "alpha_flattened".to_owned(),
    }
}

/// 실행 결과 JSON 문서.
pub fn json_report(
    lang: Lang,
    report: &BatchReport,
    problems: &[(PathBuf, ViewerError)],
    truncated: bool,
    exit_code: i32,
) -> String {
    let s = report.summary();
    let stopped = report
        .stopped
        .map_or("null".to_owned(), |r| js(&stop_code(r)));
    let items: Vec<String> = report.items.iter().map(|i| item_json(lang, i)).collect();
    format!(
        "{{\"version\":1,\"dry_run\":false,\"exit_code\":{exit_code},\"stopped\":{stopped},\"truncated\":{truncated},\
\"summary\":{{\"converted\":{},\"skipped\":{},\"failed\":{},\"cancelled\":{},\"aborted\":{},\"trash_failed\":{},\"bytes_out\":{}}},\
\"elapsed_ms\":{},\"items\":[{}],\"input_problems\":{}}}",
        s.converted,
        s.skipped,
        s.failed,
        s.cancelled,
        s.aborted,
        s.trash_failed,
        s.bytes_out,
        report.elapsed.as_millis(),
        items.join(","),
        problems_json(lang, problems)
    )
}

/// 예행 연습 JSON 문서.
pub fn json_plan(
    lang: Lang,
    plan: &[PlannedItem],
    problems: &[(PathBuf, ViewerError)],
    truncated: bool,
    exit_code: i32,
) -> String {
    let (mut w, mut s, mut r) = (0, 0, 0);
    let items: Vec<String> = plan
        .iter()
        .map(|it| {
            let head = format!("\"index\":{},\"source\":{}", it.index, jp(&it.source));
            match &it.action {
                PlanAction::Write { dir, name } => {
                    w += 1;
                    format!(
                        "{{{head},\"action\":\"write\",\"dest\":{}}}",
                        jp(&dir.join(name))
                    )
                }
                PlanAction::Skip { dest, reason: why } => {
                    s += 1;
                    format!(
                        "{{{head},\"action\":\"skip\",\"reason\":{},\"dest\":{}}}",
                        js(&skip_code(*why)),
                        jp(dest)
                    )
                }
                PlanAction::Reject(e) => {
                    r += 1;
                    format!(
                        "{{{head},\"action\":\"reject\",\"error\":{},\"message\":{}}}",
                        js(&kind_code(e.kind)),
                        js(reason(lang, e.kind))
                    )
                }
            }
        })
        .collect();
    format!(
        "{{\"version\":1,\"dry_run\":true,\"exit_code\":{exit_code},\"truncated\":{truncated},\
\"summary\":{{\"write\":{w},\"skip\":{s},\"reject\":{r}}},\"items\":[{}],\"input_problems\":{}}}",
        items.join(","),
        problems_json(lang, problems)
    )
}

/// 일감을 시작하지 못한 경우의 JSON(출력 폴더 오류 등).
pub fn json_error(lang: Lang, code: &str, e: &ViewerError, exit_code: i32) -> String {
    format!(
        "{{\"version\":1,\"exit_code\":{exit_code},\"error\":{},\"kind\":{},\"message\":{}}}",
        js(code),
        js(&kind_code(e.kind)),
        js(reason(lang, e.kind))
    )
}
