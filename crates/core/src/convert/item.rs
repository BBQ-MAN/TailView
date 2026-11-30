//! 입력 한 장의 변환(M13): 열기 → 메모리 예약 → 디코드 → 방향·크기·여백·알파 → 인코드 → 원자적 쓰기 → (요청 시) 검증 후 휴지통.
//! 입력은 적대적이다: 열기·디코드는 기존 `SourceReader`·`decode`(상한·가드)를 그대로 쓰고, 쓰기는 `fileops::write_new`다.
//! 실패는 이 항목만의 오류이고 임시 파일을 남기지 않는다.

use super::encode::{MetaCopy, MetaWhy, can_carry_exif, encode};
use super::exif::{SourceExif, extract_exif, set_exif_orientation, tiff_page_count};
use super::options::{ConvertOptions, OnExists, OutFormat};
use super::plan::{ConvertJob, PlanAction, PlannedItem, SkipReason};
use super::raster::{
    add_padding, check_buf, check_output_size, fit_size, flatten, padded_size, resize_rgba,
};
use super::report::{Converted, ItemOutcome, Note, SourceFate, Stage};
use super::run::ConvertEnv;
use crate::cache::{Kind, MemoryBudget, Reservation, ReserveError};
use crate::cancel::CancelToken;
use crate::decode::{
    DecodeOptions, Decoder, Format, ImageDecoder, ImageInfo, decode, guess_format,
};
use crate::delete::DeleteTarget;
use crate::error::{ErrorKind, ViewerError};
use crate::fileops::{Collision, Io, same_file, write_new};
use crate::limits::Limits;
use crate::pixels::{Frames, Level, PixelFormat};
use crate::service::HEADER_PEEK;
use crate::source::{OpenSource, SourceId, SourceReader};
use crate::thumb::make::orient;
use std::io::{Cursor, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// 머리만으로 크기를 못 읽을 때(메타데이터가 긴 파일) 파일 전체와 함께 잡아 두는 여유.
const FALLBACK_EXTRA: u64 = 256 * 1024 * 1024;

/// 연속 실패 계산에 이 항목이 어떻게 보이는가.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Streak {
    /// 쓰기까지 성공했다: 연속 실패를 끊는다.
    Reset,
    /// 쓰기에서 같은 종류로 실패했다.
    Count(ErrorKind),
    /// 상관없다(읽기·디코드 실패, 건너뜀, 취소).
    Ignore,
}

/// 실패의 위치.
enum Failure {
    Item(ViewerError),
    /// 출력 쓰기 단계.
    Write(ViewerError),
}

impl From<ViewerError> for Failure {
    fn from(e: ViewerError) -> Self {
        Self::Item(e)
    }
}

enum Done {
    Converted(Converted),
    Skipped {
        dest: std::path::PathBuf,
        reason: SkipReason,
    },
}

/// 한 항목이 도는 문맥.
pub(super) struct Ctx<'a> {
    pub job: &'a ConvertJob,
    pub env: &'a ConvertEnv,
    pub cancel: &'a CancelToken,
}

impl Ctx<'_> {
    fn stage(&self, index: usize, s: Stage) {
        if let Some(h) = &self.env.on_stage {
            let _ = catch_unwind(AssertUnwindSafe(|| h(index, s)));
        }
    }
}

/// 쓰기 실패 중 "계속해도 같은 이유로 실패할" 종류(연속 실패 상한 대상).
fn countable(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::DiskFull
            | ErrorKind::PermissionDenied
            | ErrorKind::WriteDenied
            | ErrorKind::Io
            | ErrorKind::NotFound
    )
}

/// 항목 하나를 한다. 패닉은 이 항목의 `Internal` 오류가 된다(안전망).
pub(super) fn run_item(ctx: &Ctx, item: &PlannedItem) -> (ItemOutcome, Streak) {
    match &item.action {
        PlanAction::Reject(e) => (ItemOutcome::Failed(e.clone()), Streak::Ignore),
        PlanAction::Skip { dest, reason } => (
            ItemOutcome::Skipped {
                dest: dest.clone(),
                reason: *reason,
            },
            Streak::Ignore,
        ),
        PlanAction::Write { dir, name } => {
            let r = catch_unwind(AssertUnwindSafe(|| {
                convert_write(ctx, item.index, &item.source, dir, name)
            }))
            .unwrap_or_else(|_| {
                Err(Failure::Item(ViewerError::new(
                    ErrorKind::Internal,
                    "conversion panicked",
                )))
            });
            match r {
                Ok(Done::Converted(c)) => (ItemOutcome::Converted(c), Streak::Reset),
                Ok(Done::Skipped { dest, reason }) => {
                    (ItemOutcome::Skipped { dest, reason }, Streak::Ignore)
                }
                Err(Failure::Item(e)) if e.kind == ErrorKind::Cancelled => {
                    (ItemOutcome::Cancelled, Streak::Ignore)
                }
                Err(Failure::Item(e)) => (ItemOutcome::Failed(e), Streak::Ignore),
                Err(Failure::Write(e)) => {
                    let e = e.as_write();
                    let streak = if countable(e.kind) {
                        Streak::Count(e.kind)
                    } else {
                        Streak::Ignore
                    };
                    (ItemOutcome::Failed(e), streak)
                }
            }
        }
    }
}

fn too_large(why: &str) -> ViewerError {
    ViewerError::new(ErrorKind::TooLarge, why)
}

fn pixel_bytes(s: (u32, u32)) -> u64 {
    u64::from(s.0) * u64::from(s.1) * 4
}

/// 이 방향의 크기에서 변환 중 동시에 쥐는 최대 바이트(한 장 + 사본 + 인코드 결과 몫). 출력이 상한을 넘으면 `None`.
fn stage_peak(size: (u32, u32), o: &ConvertOptions, limits: &Limits) -> Option<u64> {
    let a = pixel_bytes(size);
    let mut peak = a.checked_mul(2)?; // 디코드 결과 + 방향 사본
    let r = fit_size(size, o.resize, o.upscale);
    let p = padded_size(r, &o.pad)?;
    check_output_size(p, o.format, limits).ok()?;
    if r != size {
        peak = peak.max(a.checked_add(pixel_bytes(r))?);
    }
    if p != r {
        peak = peak.max(pixel_bytes(r).checked_add(pixel_bytes(p))?);
    }
    // 최종 + 인코드 결과, JPEG·GIF·BMP는 알파를 뺀 RGB 사본(3/4)이 더 있다.
    let rgb_copy = matches!(o.format, OutFormat::Jpeg | OutFormat::Gif | OutFormat::Bmp);
    let last_peak = pixel_bytes(p).checked_mul(if rgb_copy { 11 } else { 8 })? / 4;
    Some(peak.max(last_peak))
}

/// 머리 정보로 필요한 메모리를 센다. 풀 크기로 못 만들거나 출력이 상한을 넘으면 오류.
fn need_bytes(
    file_len: u64,
    info: &ImageInfo,
    o: &ConvertOptions,
    opts: &DecodeOptions,
) -> Result<u64, ViewerError> {
    let plan = crate::decode::plan(info, opts)?;
    if plan.level != Level::Full {
        return Err(too_large("too large to convert at full size"));
    }
    // 방향은 디코드 뒤에야 안다: 가로·세로를 바꾼 경우까지 본다.
    let peak = [(info.width, info.height), (info.height, info.width)]
        .into_iter()
        .filter_map(|s| stage_peak(s, o, &opts.limits))
        .max()
        .ok_or_else(|| too_large("output exceeds limits"))?;
    Ok(file_len.saturating_add(plan.transient_bytes).max(peak))
}

/// 예산에서 `bytes`를 예약한다. 지금 자리가 없으면 기다리고(5 ms 간격, 취소를 본다), 혼자서도 한도를 넘으면 실패한다.
fn reserve_wait(
    budget: &Arc<MemoryBudget>,
    bytes: u64,
    cancel: &CancelToken,
) -> Result<Reservation, ViewerError> {
    loop {
        match budget.try_reserve(Kind::Inflight, bytes) {
            Ok(r) => return Ok(r),
            Err(ReserveError::TooBig) => {
                return Err(ViewerError::new(
                    ErrorKind::OutOfMemory,
                    "image exceeds the memory budget",
                ));
            }
            Err(ReserveError::Busy) => {
                cancel.check()?;
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// 파일 바이트를 읽는다: 머리로 필요한 메모리를 정하고 예약한 뒤에 나머지를 읽는다(기다리는 동안 큰 바이트를 쥐지 않는다).
fn load(
    ctx: &Ctx,
    mut open: OpenSource,
    opts: &DecodeOptions,
) -> Result<(Vec<u8>, Reservation), ViewerError> {
    let o = &ctx.job.options;
    let file_len = open.len();
    let head = open.read_prefix(HEADER_PEEK)?;
    ctx.cancel.check()?;
    let whole = head.len() as u64 >= file_len;
    match ImageDecoder.probe(&head, &opts.limits) {
        Ok(info) => {
            let need = need_bytes(file_len, &info, o, opts)?;
            let res = reserve_wait(&ctx.env.budget, need, ctx.cancel)?;
            Ok((open.read_rest(head)?, res))
        }
        // 머리가 앞부분보다 길다: 파일 몫과 여유를 잡고 전체를 읽어 다시 본다.
        Err(_) if !whole => {
            let mut res = reserve_wait(
                &ctx.env.budget,
                file_len.saturating_add(FALLBACK_EXTRA),
                ctx.cancel,
            )?;
            let bytes = open.read_rest(head)?;
            ctx.cancel.check()?;
            let info = ImageDecoder.probe(&bytes, &opts.limits)?;
            let need = need_bytes(file_len, &info, o, opts)?;
            if need > res.bytes() {
                res.grow(need - res.bytes()).map_err(|_| {
                    ViewerError::new(ErrorKind::OutOfMemory, "image exceeds the memory budget")
                })?;
            }
            Ok((bytes, res))
        }
        Err(e) => Err(e),
    }
}

/// 첫 읽기에서 "쓰기 시작" 단계를 알리는 읽기(임시 파일이 만들어진 뒤라 취소 시험이 도중 취소를 맞출 수 있다).
struct WriteSource<'a> {
    inner: Cursor<&'a [u8]>,
    first: Option<Box<dyn FnOnce() + 'a>>,
}

impl Read for WriteSource<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(f) = self.first.take() {
            f();
        }
        self.inner.read(buf)
    }
}

fn collision_of(on: OnExists) -> Collision {
    match on {
        OnExists::Skip => Collision::Fail,
        OnExists::Rename => Collision::Suffix,
        OnExists::Overwrite => Collision::Replace,
    }
}

/// 출력을 다시 읽어 크기와 디코드를 확인한다(원본 삭제의 조건).
fn verify_output(
    path: &Path,
    len: u64,
    size: (u32, u32),
    opts: &DecodeOptions,
) -> Result<(), ViewerError> {
    let corrupt = || ViewerError::new(ErrorKind::Corrupt, "output verification failed");
    let on_disk = std::fs::metadata(crate::fileops::long_path(path))?;
    if !on_disk.is_file() || on_disk.len() != len {
        return Err(corrupt());
    }
    let bytes = SourceReader
        .open(
            &SourceId::File {
                path: path.to_path_buf(),
            },
            opts.limits.max_file_bytes(),
        )?
        .read_all()?;
    let img = decode(&bytes, opts).map_err(|_| corrupt())?;
    if (img.width, img.height) == size {
        Ok(())
    } else {
        Err(corrupt())
    }
}

/// 검증을 마친 출력이 있을 때만 원본을 휴지통으로. 어느 조건이든 어긋나면 원본은 그대로다.
fn trash_source(
    ctx: &Ctx,
    source: &Path,
    target: Result<DeleteTarget, ViewerError>,
    written: &crate::fileops::Written,
    size: (u32, u32),
    opts: &DecodeOptions,
) -> Result<(), ViewerError> {
    let target = target?;
    verify_output(&written.path, written.len, size, opts)?;
    if same_file(source, &written.path) {
        return Err(ViewerError::new(
            ErrorKind::SameFile,
            "output is the input file",
        ));
    }
    if !target.is_unchanged() {
        return Err(ViewerError::new(
            ErrorKind::SourceChanged,
            "source changed during conversion",
        ));
    }
    ctx.cancel.check()?;
    let trasher = ctx
        .env
        .trasher
        .as_ref()
        .ok_or_else(|| ViewerError::new(ErrorKind::NoTrash, "no trash available"))?;
    trasher.trash(&target.path)
}

/// 디코드한 한 장의 픽셀을 RGBA8 바이트로 꺼낸다(애니메이션은 첫 프레임, 두 장 이상이면 표시).
fn take_pixels(frames: Frames, notes: &mut Vec<Note>) -> Result<(Vec<u8>, u32, u32), ViewerError> {
    let buf = match frames {
        Frames::Still(p) => p,
        Frames::Animated(a) => {
            if a.frame_count() > 1 {
                notes.push(Note::FirstFrameOnly);
            }
            (**a.poster()).clone()
        }
    };
    if buf.format != PixelFormat::Rgba8 {
        return Err(ViewerError::new(
            ErrorKind::UnsupportedFormat,
            "needs Rgba8",
        ));
    }
    check_buf(buf.bytes.len(), (buf.width, buf.height))?;
    Ok((buf.bytes, buf.width, buf.height))
}

fn convert_write(
    ctx: &Ctx,
    index: usize,
    source: &Path,
    dir: &Path,
    name: &str,
) -> Result<Done, Failure> {
    let o = &ctx.job.options;
    let cancel = ctx.cancel;
    cancel.check()?;
    ctx.stage(index, Stage::Read);
    let limits = ctx.env.limits.clone();
    let open = SourceReader.open(
        &SourceId::File {
            path: source.to_path_buf(),
        },
        limits.max_file_bytes(),
    )?;
    // 삭제를 요청했으면 읽기 전의 모습을 잡아 둔다(바뀌었으면 지우지 않는다).
    let delete_target = o.delete_source.then(|| DeleteTarget::capture(source));
    let opts = DecodeOptions {
        limits: limits.clone(),
        level: Level::Full,
        cancel: cancel.clone(),
        isolation: ctx.env.isolation.clone(),
        ..DecodeOptions::default()
    };
    let (bytes, reservation) = load(ctx, open, &opts)?;
    cancel.check()?;

    ctx.stage(index, Stage::Decode);
    let mut notes = Vec::new();
    let format = guess_format(&bytes);
    // 격리 자식이 없으면(명령줄) 기능을 켠 빌드도 SVG·AVIF를 같은 프로세스에서 풀지 않는다(보안 M-3).
    #[cfg(any(feature = "svg", feature = "avif"))]
    if matches!(opts.isolation, crate::decode::Isolation::InProcess)
        && matches!(format, Some(Format::Svg | Format::Avif))
    {
        return Err(ViewerError::new(ErrorKind::FeatureOff, "needs process isolation").into());
    }
    if format == Some(Format::Tiff) {
        let pages = tiff_page_count(&bytes);
        if pages > 1 {
            notes.push(Note::FirstPageOnly(pages));
        }
    }
    let src_exif = if o.copy_exif {
        extract_exif(&bytes, format)
    } else {
        SourceExif::None
    };
    let image = ImageDecoder.decode(&bytes, &opts)?;
    drop(bytes);
    cancel.check()?;
    // 상한 때문에 줄여 디코드됐다면 변환하지 않는다(조용히 작은 그림을 내보내지 않는다).
    if image.level != Level::Full
        || (image.width, image.height) != (image.source_width, image.source_height)
    {
        return Err(too_large("too large to convert at full size").into());
    }
    let orientation = image.orientation;
    let (mut px, mut w, mut h) = take_pixels(image.frames, &mut notes)?;

    ctx.stage(index, Stage::Transform);
    let mut exif = None;
    if o.copy_exif {
        match src_exif {
            SourceExif::Block(b) => exif = Some(b),
            SourceExif::Unreadable => notes.push(Note::MetaNotCopied(MetaWhy::SourceUnsupported)),
            SourceExif::None => {}
        }
    }
    // 방향 태그를 그대로 실어 보낼 수 있을 때만 픽셀을 돌리지 않을 수 있다(안 그러면 그림의 방향 정보가 사라진다).
    let keeps_tag = exif
        .as_ref()
        .is_some_and(|x| can_carry_exif(o.format, x.len()));
    if orientation != crate::Orientation::Normal && (o.fix_orientation || !keeps_tag) {
        let (np, nw, nh) = orient(&px, (w, h), orientation)
            .ok_or_else(|| ViewerError::new(ErrorKind::OutOfMemory, "orientation buffer"))?;
        (px, w, h) = (np, nw, nh);
        if let Some(b) = exif.take() {
            exif = set_exif_orientation(&b, 1);
            if exif.is_none() {
                notes.push(Note::MetaNotCopied(MetaWhy::Malformed));
            }
        }
    }
    let target = fit_size((w, h), o.resize, o.upscale);
    let last = padded_size(target, &o.pad).ok_or_else(|| too_large("padded size overflows"))?;
    check_output_size(last, o.format, &limits)?;
    if target != (w, h) {
        px = resize_rgba(&px, (w, h), target)?;
        (w, h) = target;
    }
    if !o.pad.is_none() {
        let (np, nw, nh) = add_padding(&px, (w, h), &o.pad)?;
        (px, w, h) = (np, nw, nh);
    }
    if !o.format.keeps_alpha() && flatten(&mut px, o.background) {
        notes.push(Note::AlphaFlattened);
    }
    cancel.check()?;

    ctx.stage(index, Stage::Encode);
    let encoded = encode(&px, (w, h), o.format, o.quality, exif.as_deref())?;
    drop(px);
    if let MetaCopy::NotCopied(why) = encoded.meta {
        notes.push(Note::MetaNotCopied(why));
    }
    cancel.check()?;

    // 출력이 입력과 같은 파일이 될 수 없다: 계획 단계의 거부를 쓰기 직전에 한 번 더 확인한다.
    if same_file(source, &dir.join(name)) {
        return Err(ViewerError::new(ErrorKind::SameFile, "output is the input file").into());
    }
    let len = encoded.bytes.len() as u64;
    let mut reader = WriteSource {
        inner: Cursor::new(&encoded.bytes),
        first: Some(Box::new(|| ctx.stage(index, Stage::Write))),
    };
    let mut on_bytes = |_: u64| {};
    let mut io = Io {
        cancel,
        on_bytes: &mut on_bytes,
        fs: &*ctx.env.fs,
    };
    let written = match write_new(
        dir,
        name,
        &mut reader,
        Some(len),
        o.delete_source,
        collision_of(o.on_exists),
        &mut io,
    ) {
        Ok(w) => w,
        Err(e) if e.kind == ErrorKind::AlreadyExists && o.on_exists == OnExists::Skip => {
            return Ok(Done::Skipped {
                dest: dir.join(name),
                reason: SkipReason::Exists,
            });
        }
        Err(e) if e.kind == ErrorKind::Cancelled => return Err(Failure::Item(e)),
        Err(e) => return Err(Failure::Write(e)),
    };
    // 검증이 출력 파일을 다시 읽고 디코드하기 전에 인코드 결과를 놓는다(항목당 메모리 3a → 2a).
    drop(reader);
    drop(encoded);
    let source_fate = match delete_target {
        None => SourceFate::Kept,
        // 정보를 잃은 변환(첫 프레임만·첫 쪽만·투명 합성·메타데이터 못 옮김)은 원본이 유일한 사본이라 지우지 않는다.
        Some(_) if notes.iter().any(|n| n.loses_information()) => SourceFate::TrashFailed(
            ViewerError::new(ErrorKind::InfoLost, "conversion lost information"),
        ),
        Some(target) => {
            ctx.stage(index, Stage::Verify);
            match trash_source(ctx, source, target, &written, (w, h), &opts) {
                Ok(()) => SourceFate::Trashed,
                Err(e) => SourceFate::TrashFailed(e),
            }
        }
    };
    drop(reservation);
    Ok(Done::Converted(Converted {
        output: written.path,
        bytes: written.len,
        width: w,
        height: h,
        notes,
        source: source_fate,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peak_counts_the_rgb_copy_for_formats_that_drop_alpha() {
        let (size, limits) = ((1000, 1000), Limits::default());
        let a = pixel_bytes(size);
        let peak = |f| stage_peak(size, &ConvertOptions::new(f), &limits).unwrap();
        assert_eq!(
            peak(OutFormat::Png),
            a * 2,
            "RGBA 그대로: 최종 + 인코드 결과"
        );
        for f in [OutFormat::Jpeg, OutFormat::Gif, OutFormat::Bmp] {
            assert_eq!(peak(f), a * 11 / 4, "{f:?}: + 알파를 뺀 RGB 사본(3/4)");
        }
    }
}
