//! 자식과의 파이프 프로토콜(설계 3.2~3.4). 리틀 엔디언. 요청 = 머리 + 입력 바이트, 응답 = 머리 + ICC + 픽셀.
//! 자식의 출력은 적대적이다: 고정 머리를 먼저 읽고 모든 값을 상한과 비교한 **뒤에만** 할당한다.

use super::Isolated;
use crate::decode::Format;
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::orientation::Orientation;
use crate::pixels::{ColorInfo, DecodedImage, Frames, Level, PixelBuffer, PixelFormat, Transfer};
use std::io::{self, Read, Write};

const REQUEST_MAGIC: [u8; 4] = *b"TVW1";
const RESPONSE_MAGIC: [u8; 4] = *b"TVR1";
const VERSION: u16 = 1;
const STATUS_OK: u8 = 0;
const STATUS_FAILED: u8 = 1;
/// 응답 오류 상세의 최대 바이트.
pub(super) const DETAIL_MAX: usize = 200;
/// 요청 입력 길이의 상한: 기본 `max_file_bytes`(한도는 낮추기만 하므로 이보다 클 수 없다).
fn input_max() -> u64 {
    Limits::default().max_file_bytes()
}

/// 번호 = 위치. 값을 더할 때는 **끝에** 붙인다(양쪽이 같은 빌드지만 시험이 순서를 지킨다).
const KINDS: &[ErrorKind] = &[
    ErrorKind::NotFound,
    ErrorKind::PermissionDenied,
    ErrorKind::NotRegularFile,
    ErrorKind::FileTooLarge,
    ErrorKind::BadPath,
    ErrorKind::UnsupportedFormat,
    ErrorKind::FeatureOff,
    ErrorKind::Corrupt,
    ErrorKind::TooLarge,
    ErrorKind::OutOfMemory,
    ErrorKind::Timeout,
    ErrorKind::Cancelled,
    ErrorKind::Busy,
    ErrorKind::Internal,
    ErrorKind::Io,
    ErrorKind::UnsupportedArchive,
    ErrorKind::EncryptedArchive,
    ErrorKind::TooManyEntries,
    ErrorKind::NestedTooDeep,
    ErrorKind::ArchiveBomb,
    ErrorKind::DiskFull,
    ErrorKind::AlreadyExists,
    ErrorKind::BadName,
    ErrorKind::SameFile,
    ErrorKind::SourceChanged,
    ErrorKind::NoTrash,
    ErrorKind::WriteDenied,
    ErrorKind::InfoLost,
];

fn kind_to_wire(kind: ErrorKind) -> u8 {
    let at = |k| KINDS.iter().position(|x| *x == k).unwrap_or(0);
    u8::try_from(at(kind)).unwrap_or(0)
}

/// 디코더가 정직하게 말할 수 있는 종류의 **허용 목록**(L3). 그 밖(범위 밖 번호, 부모만 낼 수 있는 `Cancelled`·`Busy`: 서비스가 낡은 결과로 보고 같은 일을 되풀이한다,
/// 자식이 하지 않는 일의 `NotFound`·`PermissionDenied`·`DiskFull` …)은 `Internal`이다: 코드가 실행된 자식이 거짓 안내를 띄우지 못한다.
fn kind_from_wire(n: u8) -> ErrorKind {
    match KINDS.get(usize::from(n)) {
        Some(
            k @ (ErrorKind::UnsupportedFormat
            | ErrorKind::FeatureOff
            | ErrorKind::Corrupt
            | ErrorKind::TooLarge
            | ErrorKind::OutOfMemory
            | ErrorKind::Timeout
            | ErrorKind::Internal),
        ) => *k,
        _ => ErrorKind::Internal,
    }
}

/// 자식의 상세에서 제어 문자(이스케이프 시퀀스·줄바꿈)와 방향 바꿈 문자(U+061C·U+200E/F·U+202A~E·U+2066~9)를 뺀다(L3): 배너에서 글을 뒤집거나 꾸밀 수 없게.
fn sanitize(detail: &str) -> String {
    detail
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(
                    c,
                    '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
                )
        })
        .collect()
}

fn protocol_error(why: &str) -> ViewerError {
    ViewerError::new(
        ErrorKind::Internal,
        format!("decode worker protocol: {why}"),
    )
}

/// 응답을 읽다 실패한 이유. `Eof` = 모자라게 끝남(자식이 죽었을 수 있다: 종료 상태가 가른다), `Bad` = 내용이 규칙 위반.
#[derive(Debug)]
pub(super) enum ReadErr {
    Eof,
    Bad(String),
}

impl ReadErr {
    pub(super) fn into_error(self) -> ViewerError {
        match self {
            Self::Eof => protocol_error("truncated"),
            Self::Bad(why) => protocol_error(&why),
        }
    }
}

fn bad<T>(why: &str) -> Result<T, ReadErr> {
    Err(ReadErr::Bad(why.to_owned()))
}

/// 고정 크기 값 읽기. 입출력 오류는 모두 `Eof`.
struct Wire<R>(R);

impl<R: Read> Wire<R> {
    fn array<const N: usize>(&mut self) -> Result<[u8; N], ReadErr> {
        let mut b = [0u8; N];
        self.0.read_exact(&mut b).map_err(|_| ReadErr::Eof)?;
        Ok(b)
    }
    fn u8(&mut self) -> Result<u8, ReadErr> {
        Ok(u8::from_le_bytes(self.array()?))
    }
    fn u16(&mut self) -> Result<u16, ReadErr> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32, ReadErr> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Result<u64, ReadErr> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    /// 정확히 `len` 바이트. 길이는 호출자가 이미 상한과 비교했다. 할당 실패는 `Bad`가 아니라 메모리 부족 위반으로 본다.
    fn bytes(&mut self, len: u64) -> Result<Vec<u8>, ReadErr> {
        let Ok(len) = usize::try_from(len) else {
            return bad("length does not fit memory");
        };
        let mut v = Vec::new();
        if v.try_reserve_exact(len).is_err() {
            return bad("allocation refused");
        }
        let got = (&mut self.0)
            .take(len as u64)
            .read_to_end(&mut v)
            .map_err(|_| ReadErr::Eof)?;
        if got == len { Ok(v) } else { Err(ReadErr::Eof) }
    }
    /// 본문 뒤에 바이트가 더 있는가(있으면 위반).
    fn assert_end(&mut self) -> Result<(), ReadErr> {
        let mut one = [0u8; 1];
        loop {
            match self.0.read(&mut one) {
                Ok(0) => return Ok(()),
                Ok(_) => return bad("trailing bytes"),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // 본문은 다 받았다: 끝 확인이 파이프 오류로 끊기는 것은 위반이 아니다.
                Err(_) => return Ok(()),
            }
        }
    }
}

// ---------------------------------------------------------------- 요청

/// 부모가 자식에게 보내는 요청(입력 바이트는 머리 뒤에 따로 흐른다).
#[derive(Clone, Debug)]
pub(super) struct Request {
    pub(super) format: Format,
    pub(super) level: Level,
    pub(super) screen_max_side: u32,
    pub(super) limits: Limits,
    pub(super) input_len: u64,
}

fn format_to_wire(f: Format) -> Option<u8> {
    match f {
        Format::Svg => Some(1),
        Format::Avif => Some(2),
        _ => None,
    }
}

fn level_to_wire(l: Level) -> u8 {
    match l {
        Level::Screen => 0,
        Level::Full => 1,
    }
}

fn level_from_wire(n: u8) -> Option<Level> {
    match n {
        0 => Some(Level::Screen),
        1 => Some(Level::Full),
        _ => None,
    }
}

impl Request {
    /// 머리 바이트(입력 바이트 앞). 격리하지 않는 형식이면 형식 번호 0이라 자식이 거부한다.
    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let l = &self.limits;
        let mut v = Vec::with_capacity(68);
        v.extend(REQUEST_MAGIC);
        v.extend(VERSION.to_le_bytes());
        v.push(format_to_wire(self.format).unwrap_or(0));
        v.push(level_to_wire(self.level));
        v.extend(self.screen_max_side.to_le_bytes());
        for n in [
            u64::from(l.max_side()),
            l.max_pixels(),
            l.max_buffer_bytes(),
            l.max_full_bytes(),
            l.max_inflight_bytes(),
            l.max_icc_bytes(),
            self.input_len,
        ] {
            v.extend(n.to_le_bytes());
        }
        v
    }
}

/// 요청 머리를 읽고 검사한다. 한도는 기본값을 **낮추기만** 한다. 입력 길이는 `max_file_bytes` 이하여야 한다.
pub(super) fn read_request(r: &mut impl Read) -> Result<Request, ViewerError> {
    read_request_inner(r).map_err(ReadErr::into_error)
}

fn read_request_inner(r: &mut impl Read) -> Result<Request, ReadErr> {
    let mut w = Wire(r);
    if w.array::<4>()? != REQUEST_MAGIC {
        return bad("request magic");
    }
    if w.u16()? != VERSION {
        return bad("request version");
    }
    let format = match w.u8()? {
        1 => Format::Svg,
        2 => Format::Avif,
        _ => return bad("request format"),
    };
    let Some(level) = level_from_wire(w.u8()?) else {
        return bad("request level");
    };
    let screen_max_side = w.u32()?;
    let side = u32::try_from(w.u64()?).unwrap_or(u32::MAX);
    let limits = Limits::default()
        .lower_max_side(side)
        .lower_max_pixels(w.u64()?)
        .lower_max_buffer_bytes(w.u64()?)
        .lower_max_full_bytes(w.u64()?)
        .lower_max_inflight_bytes(w.u64()?)
        .lower_max_icc_bytes(w.u64()?);
    let input_len = w.u64()?;
    if input_len > input_max() {
        return bad("request input length");
    }
    Ok(Request {
        format,
        level,
        screen_max_side,
        limits,
        input_len,
    })
}

// ---------------------------------------------------------------- 응답 쓰기(자식)

/// 성공 응답을 쓴다. 정지 `Rgba8`이 아니거나 채널 수가 1~4 밖이면 `Internal`(우리 버그).
pub(super) fn write_image(
    w: &mut impl Write,
    img: &DecodedImage,
    channels: usize,
) -> Result<(), ViewerError> {
    let (Frames::Still(px), Ok(channels @ 1..=4)) = (&img.frames, u8::try_from(channels)) else {
        return Err(ViewerError::new(
            ErrorKind::Internal,
            "worker result is not a still image",
        ));
    };
    if px.format != PixelFormat::Rgba8 {
        return Err(ViewerError::new(
            ErrorKind::Internal,
            "worker result format",
        ));
    }
    let icc: &[u8] = img.color.icc.as_deref().unwrap_or_default();
    let transfer = match img.color.transfer {
        Transfer::Srgb => 0,
        Transfer::Linear => 1,
        Transfer::Pq => 2,
        Transfer::Hlg => 3,
    };
    let mut head = Vec::with_capacity(37);
    head.extend(RESPONSE_MAGIC);
    head.push(STATUS_OK);
    for n in [img.width, img.height, img.source_width, img.source_height] {
        head.extend(n.to_le_bytes());
    }
    head.extend([
        level_to_wire(img.level),
        img.orientation.to_exif(),
        transfer,
        channels,
    ]);
    head.extend(u32::try_from(icc.len()).unwrap_or(u32::MAX).to_le_bytes());
    head.extend((px.bytes.len() as u64).to_le_bytes());
    let io = |e: io::Error| ViewerError::from(e);
    w.write_all(&head).map_err(io)?;
    w.write_all(icc).map_err(io)?;
    w.write_all(&px.bytes).map_err(io)?;
    w.flush().map_err(io)
}

/// 실패 응답을 쓴다. 상세는 200 B 안(글자 경계)으로 자른다.
pub(super) fn write_failure(w: &mut impl Write, e: &ViewerError) -> io::Result<()> {
    let mut end = e.detail.len().min(DETAIL_MAX);
    while !e.detail.is_char_boundary(end) {
        end -= 1;
    }
    let detail = e.detail.get(..end).unwrap_or_default();
    let mut v = Vec::with_capacity(8 + detail.len());
    v.extend(RESPONSE_MAGIC);
    v.push(STATUS_FAILED);
    v.push(kind_to_wire(e.kind));
    v.extend(u16::try_from(detail.len()).unwrap_or(0).to_le_bytes());
    v.extend(detail.as_bytes());
    w.write_all(&v)?;
    w.flush()
}

// ---------------------------------------------------------------- 응답 읽기(부모)

/// 부모가 이미 아는 기대 출력의 상한(`decode::plan` 기준, L2): 결과의 한 변·픽셀 바이트가 이를 넘으면 한도 안이어도 위반이다.
/// 코드가 실행된 자식이 예약(`plan`)보다 큰 결과를 부모에 올리지 못하게 한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expect {
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// 응답 하나를 읽고 검증한다. 바깥 `Err`는 프로토콜 위반·모자람, 안쪽 `Err`는 자식이 보낸 정상적인 실패.
/// `limits`는 부모의 한도, `level`은 요청한 수준(그보다 높은 수준의 응답은 위반), `expect`는 부모의 계획(없으면 한도만 본다).
pub(super) fn read_response(
    r: &mut impl Read,
    limits: &Limits,
    level: Level,
    expect: Option<Expect>,
) -> Result<Result<Isolated, ViewerError>, ReadErr> {
    let mut w = Wire(r);
    if w.array::<4>()? != RESPONSE_MAGIC {
        return bad("response magic");
    }
    match w.u8()? {
        STATUS_FAILED => {
            let kind = kind_from_wire(w.u8()?);
            let len = w.u16()?;
            if usize::from(len) > DETAIL_MAX {
                return bad("detail length");
            }
            let detail = w.bytes(u64::from(len))?;
            w.assert_end()?;
            let detail = sanitize(&String::from_utf8(detail).unwrap_or_default());
            Ok(Err(ViewerError::new(kind, detail)))
        }
        STATUS_OK => read_image(&mut w, limits, level, expect).map(Ok),
        _ => bad("response status"),
    }
}

fn read_image<R: Read>(
    w: &mut Wire<R>,
    limits: &Limits,
    asked: Level,
    expect: Option<Expect>,
) -> Result<Isolated, ReadErr> {
    let (width, height) = (w.u32()?, w.u32()?);
    let (source_width, source_height) = (w.u32()?, w.u32()?);
    let level = match level_from_wire(w.u8()?) {
        Some(Level::Full) if asked == Level::Screen => return bad("level above the request"),
        Some(l) => l,
        None => return bad("level"),
    };
    let orientation = match w.u8()? {
        n @ 1..=8 => Orientation::from_exif(u16::from(n)),
        _ => return bad("orientation"),
    };
    let transfer = match w.u8()? {
        0 => Transfer::Srgb,
        1 => Transfer::Linear,
        2 => Transfer::Pq,
        3 => Transfer::Hlg,
        _ => return bad("transfer"),
    };
    let channels = match w.u8()? {
        n @ 1..=4 => n,
        _ => return bad("channels"),
    };
    let (icc_len, pixel_len) = (w.u32()?, w.u64()?);
    // 할당·읽기 전에 모든 값을 상한과 비교한다.
    if width == 0 || height == 0 || source_width == 0 || source_height == 0 {
        return bad("zero size");
    }
    if width > limits.max_side()
        || height > limits.max_side()
        || source_width > limits.max_side()
        || source_height > limits.max_side()
        || u64::from(width) * u64::from(height) > limits.max_pixels()
    {
        return bad("size exceeds the limit");
    }
    let expected = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|n| n.checked_mul(4));
    if expected != Some(pixel_len) {
        return bad("pixel length does not match the size");
    }
    let cap = match level {
        Level::Full => limits.max_full_bytes(),
        Level::Screen => limits.max_buffer_bytes(),
    };
    if pixel_len > cap {
        return bad("pixels exceed the buffer limit");
    }
    if expect.is_some_and(|e| width > e.width || height > e.height || pixel_len > e.bytes) {
        return bad("result exceeds the plan");
    }
    if u64::from(icc_len) > limits.max_icc_bytes() {
        return bad("icc exceeds the limit");
    }
    let icc = w.bytes(u64::from(icc_len))?;
    let bytes = w.bytes(pixel_len)?;
    w.assert_end()?;
    let icc = (!icc.is_empty()).then(|| icc.into());
    Ok(Isolated {
        image: DecodedImage {
            frames: Frames::Still(PixelBuffer {
                format: PixelFormat::Rgba8,
                width,
                height,
                bytes,
            }),
            width,
            height,
            source_width,
            source_height,
            color: ColorInfo {
                icc,
                transfer,
                gain_map: false,
                display_space: false,
            },
            orientation,
            level,
        },
        channels,
    })
}
