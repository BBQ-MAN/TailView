//! 변환 옵션(M13 #L1~#L4)과 검증. UI 대화상자·명령줄이 같은 구조체를 채운다. 기본값은 안전한 쪽이다:
//! 덮어쓰지 않음(`Skip`), 원본 삭제 꺼짐, EXIF(GPS 포함) 복사 꺼짐, 확대 안 함, 알파는 흰색 위에 합성.

use crate::fileops::validate_file_name;

/// 출력 한 변의 상한(px). 입력 상한(65,535)보다 낮다: 변환은 결과를 한 장 더 메모리에 만든다.
pub const MAX_OUT_SIDE: u32 = 32_768;
/// 작업 스레드 수의 상한.
pub const MAX_JOBS: usize = 20;
/// JPEG 화질 기본값.
pub const DEFAULT_QUALITY: u8 = 90;
/// 크기 프리셋 개수 상한.
pub const MAX_PRESETS: usize = 32;
/// 프리셋 이름의 바이트 상한.
pub const MAX_PRESET_NAME_BYTES: usize = 64;
/// 접두·접미의 바이트 상한.
pub const MAX_AFFIX_BYTES: usize = 64;
/// 한 번에 변환할 항목 수 상한(폴더에서 모을 때).
pub const MAX_BATCH_ITEMS: usize = 50_000;

/// 출력 포맷. `image` 크레이트가 이미 켠 인코더로 되는 것만이다(AVIF·손실 WebP는 미도입, D-199).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutFormat {
    Jpeg,
    Png,
    /// 무손실만.
    WebP,
    /// 정지 한 장.
    Gif,
    Bmp,
    Tiff,
    Qoi,
}

impl OutFormat {
    pub const ALL: [OutFormat; 7] = [
        Self::Jpeg,
        Self::Png,
        Self::WebP,
        Self::Gif,
        Self::Bmp,
        Self::Tiff,
        Self::Qoi,
    ];

    /// 출력 파일 확장자(점 없음, 소문자).
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::WebP => "webp",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tif",
            Self::Qoi => "qoi",
        }
    }

    /// 명령줄에 쓰는 이름.
    pub fn name(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Tiff => "tiff",
            other => other.extension(),
        }
    }

    /// 이름 또는 확장자(대소문자 무시)에서.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('.').to_ascii_lowercase();
        Some(match s.as_str() {
            "jpg" | "jpeg" => Self::Jpeg,
            "png" => Self::Png,
            "webp" => Self::WebP,
            "gif" => Self::Gif,
            "bmp" => Self::Bmp,
            "tif" | "tiff" => Self::Tiff,
            "qoi" => Self::Qoi,
            _ => return None,
        })
    }

    /// 알파를 그대로 담는가. 아니면 배경색 위에 합성하고 결과에 표시한다(GIF는 1비트 투명뿐이라 합성한다).
    pub fn keeps_alpha(self) -> bool {
        matches!(self, Self::Png | Self::WebP | Self::Tiff | Self::Qoi)
    }

    /// 화질 값을 쓰는가(JPEG뿐).
    pub fn takes_quality(self) -> bool {
        self == Self::Jpeg
    }

    /// 인코더가 EXIF 블록을 넣을 수 있는가.
    pub fn can_embed_exif(self) -> bool {
        matches!(self, Self::Jpeg | Self::Png | Self::WebP)
    }

    /// 이 포맷이 담을 수 있는 한 변의 최대.
    pub fn max_side(self) -> u32 {
        match self {
            Self::WebP => 16_383,
            Self::Jpeg | Self::Gif => 65_535,
            _ => u32::MAX,
        }
    }
}

/// 이미 같은 이름이 있을 때.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnExists {
    /// 건너뛴다(기본).
    #[default]
    Skip,
    /// ` (2)`를 붙여 새 이름으로.
    Rename,
    /// 덮어쓴다(명시 옵션일 때만, 입력 파일과 같은 파일이면 거부).
    Overwrite,
}

impl OnExists {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "skip" => Some(Self::Skip),
            "rename" => Some(Self::Rename),
            "overwrite" => Some(Self::Overwrite),
            _ => None,
        }
    }
}

/// 크기 맞춤. 비율은 늘 유지한다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResizeSpec {
    /// 그대로.
    #[default]
    None,
    /// 긴 변이 이 값 이하가 되게.
    MaxSide(u32),
    /// 폭·높이 상자 안에 들어가게(`None` = 그쪽은 제한 없음).
    Fit {
        width: Option<u32>,
        height: Option<u32>,
    },
}

/// 사방 여백(px)과 색(직선 RGBA).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Padding {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
    pub color: [u8; 4],
}

impl Default for Padding {
    fn default() -> Self {
        Self::none()
    }
}

impl Padding {
    /// 여백 없음(색은 흰색).
    pub const fn none() -> Self {
        Self::uniform(0)
    }

    /// 사방 같은 여백, 흰색 불투명.
    pub const fn uniform(px: u32) -> Self {
        Self {
            top: px,
            right: px,
            bottom: px,
            left: px,
            color: [255, 255, 255, 255],
        }
    }

    pub fn is_none(&self) -> bool {
        self.top == 0 && self.right == 0 && self.bottom == 0 && self.left == 0
    }
}

/// 옵션이 틀린 이유(대화상자·명령줄이 문구로 바꾼다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionProblem {
    Quality,
    Jobs,
    ResizeValue,
    PadValue,
    Prefix,
    Suffix,
    PresetName,
    PresetValue,
    TooManyPresets,
}

/// 변환 옵션.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertOptions {
    pub format: OutFormat,
    /// JPEG 화질 1~100.
    pub quality: u8,
    pub resize: ResizeSpec,
    /// 작은 이미지를 키우는가(기본 아니오).
    pub upscale: bool,
    pub pad: Padding,
    /// 알파 없는 포맷으로 갈 때 깔 배경색(기본 흰색).
    pub background: [u8; 3],
    pub prefix: String,
    pub suffix: String,
    pub on_exists: OnExists,
    /// 출력을 쓰고 다시 읽어 검증한 항목만 원본을 휴지통으로(기본 아니오).
    pub delete_source: bool,
    /// EXIF(GPS 포함)를 복사한다(기본 아니오). 복사하지 못하는 조합은 결과에 표시한다.
    pub copy_exif: bool,
    /// EXIF 방향을 픽셀에 반영하고 출력 방향 태그를 정상(1)으로(기본 예).
    pub fix_orientation: bool,
    /// 작업 스레드 수. 0 = 자동(코어 수 - 1, 1~20).
    pub jobs: usize,
}

impl ConvertOptions {
    /// 안전한 기본값으로.
    pub fn new(format: OutFormat) -> Self {
        Self {
            format,
            quality: DEFAULT_QUALITY,
            resize: ResizeSpec::None,
            upscale: false,
            pad: Padding::none(),
            background: [255, 255, 255],
            prefix: String::new(),
            suffix: String::new(),
            on_exists: OnExists::Skip,
            delete_source: false,
            copy_exif: false,
            fix_orientation: true,
            jobs: 0,
        }
    }

    /// 실제로 쓸 스레드 수(1~`MAX_JOBS`).
    pub fn worker_count(&self) -> usize {
        if self.jobs == 0 {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            cores.saturating_sub(1).clamp(1, MAX_JOBS)
        } else {
            self.jobs.clamp(1, MAX_JOBS)
        }
    }

    /// 값 범위·이름 검사. 항목마다 이름은 다시 검사한다(원본 이름이 섞이므로).
    pub fn validate(&self) -> Result<(), OptionProblem> {
        if !(1..=100).contains(&self.quality) {
            return Err(OptionProblem::Quality);
        }
        if self.jobs > MAX_JOBS {
            return Err(OptionProblem::Jobs);
        }
        let side_ok = |v: u32| (1..=MAX_OUT_SIDE).contains(&v);
        match self.resize {
            ResizeSpec::None => {}
            ResizeSpec::MaxSide(n) if side_ok(n) => {}
            ResizeSpec::Fit { width, height }
                if (width.is_some() || height.is_some())
                    && width.is_none_or(side_ok)
                    && height.is_none_or(side_ok) => {}
            _ => return Err(OptionProblem::ResizeValue),
        }
        let p = &self.pad;
        if [p.top, p.right, p.bottom, p.left]
            .iter()
            .any(|&v| v > MAX_OUT_SIDE)
        {
            return Err(OptionProblem::PadValue);
        }
        if self.prefix.len() > MAX_AFFIX_BYTES
            || validate_file_name(&format!("{}x", self.prefix)).is_err()
        {
            return Err(OptionProblem::Prefix);
        }
        if self.suffix.len() > MAX_AFFIX_BYTES
            || validate_file_name(&format!("x{}.png", self.suffix)).is_err()
        {
            return Err(OptionProblem::Suffix);
        }
        Ok(())
    }
}

/// 크기 프리셋의 방식.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetMode {
    /// 폭·높이 상자 안에.
    Fit,
    /// 긴 변을 폭 값으로(높이는 무시).
    MaxSide,
}

/// 이름 붙인 크기 프리셋(설정에 저장한다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResizePreset {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub mode: PresetMode,
}

impl ResizePreset {
    /// 이름(비어 있지 않음·상한·제어 문자 없음)과 값(1~`MAX_OUT_SIDE`)을 검사한다.
    pub fn validate(&self) -> Result<(), OptionProblem> {
        let name = self.name.trim();
        if name.is_empty()
            || self.name.len() > MAX_PRESET_NAME_BYTES
            || self.name.chars().any(char::is_control)
        {
            return Err(OptionProblem::PresetName);
        }
        let ok = |v: u32| (1..=MAX_OUT_SIDE).contains(&v);
        let h_needed = self.mode == PresetMode::Fit;
        if !ok(self.width) || (h_needed && !ok(self.height)) {
            return Err(OptionProblem::PresetValue);
        }
        Ok(())
    }

    /// 이 프리셋의 크기 맞춤.
    pub fn spec(&self) -> ResizeSpec {
        match self.mode {
            PresetMode::Fit => ResizeSpec::Fit {
                width: Some(self.width),
                height: Some(self.height),
            },
            PresetMode::MaxSide => ResizeSpec::MaxSide(self.width),
        }
    }
}

/// 프리셋 목록을 검사한다: 개수 상한, 각 항목, 이름 중복 없음(대소문자 무시).
pub fn validate_presets(list: &[ResizePreset]) -> Result<(), OptionProblem> {
    if list.len() > MAX_PRESETS {
        return Err(OptionProblem::TooManyPresets);
    }
    let mut seen = std::collections::HashSet::new();
    for p in list {
        p.validate()?;
        if !seen.insert(p.name.trim().to_lowercase()) {
            return Err(OptionProblem::PresetName);
        }
    }
    Ok(())
}
