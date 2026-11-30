//! 오류 타입. 화면에는 `ErrorKind`만 문구로 나가고 `detail`(라이브러리 원문)은 "자세히"에만 쓴다.

use crate::i18n::{Lang, MsgKey, text, tr};

/// `UnsupportedArchive`의 `detail`이 이 접두사로 시작하면 뒤는 지원하지 않는 형식의 이름(RAR·ISO…)이다. 안내 문구에 들어간다.
pub const UNSUPPORTED_FORMAT_PREFIX: &str = "unsupported format: ";

/// 실패 종류. 화면 문구는 `msg_key`가 정한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    NotFound,
    PermissionDenied,
    /// FIFO·소켓·장치·디렉터리 등 일반 파일이 아님.
    NotRegularFile,
    FileTooLarge,
    /// UNC·장치 경로 등 기본 거부 경로.
    BadPath,
    UnsupportedFormat,
    /// 알아본 형식이지만 이 빌드에는 그 기능(cargo feature)이 꺼져 있다(`avif`·`svg`, D-152·D-158).
    FeatureOff,
    /// 손상·잘림·헤더 불일치.
    Corrupt,
    /// 한 변·픽셀 수 상한 초과.
    TooLarge,
    OutOfMemory,
    Timeout,
    Cancelled,
    /// 멈춘 워커가 너무 많아 디코드를 거부함.
    Busy,
    /// 라이브러리 패닉 등 예상 밖 실패.
    Internal,
    Io,
    /// 지원하지 않는 압축 형식(RAR·bz2·ISO 등, D-09·D-19·D-20). `detail`에 `UNSUPPORTED_FORMAT_PREFIX`가 있으면 형식 이름을 안내에 넣는다.
    UnsupportedArchive,
    /// 암호가 걸린 압축 항목(암호 입력은 지원하지 않는다).
    EncryptedArchive,
    /// 압축 항목 수가 상한(100,000)을 넘음.
    TooManyEntries,
    /// 압축 안의 압축이 1단계를 넘음.
    NestedTooDeep,
    /// 압축 폭탄 의심: 압축률·풀린 크기·한 번 열기 총 풀림량 상한 초과.
    ArchiveBomb,
    /// 저장 공간이 부족함(M8 쓰기).
    DiskFull,
    /// 같은 이름이 이미 있어 덮어쓰지 않고 멈춤(M8).
    AlreadyExists,
    /// 파일 이름으로 쓸 수 없는 문자열(M8).
    BadName,
    /// 원본과 같은 파일·같은 경로라 거부(M8).
    SameFile,
    /// 작업 도중 원본이 바뀌어 중단·원본 보존(M8).
    SourceChanged,
    /// 이 위치에는 휴지통이 없음(네트워크 폴더 등, M8).
    NoTrash,
    /// 쓰기 단계에서 권한이 없음(읽기 권한 오류 `PermissionDenied`와 문구를 가른다, M13).
    WriteDenied,
    /// 변환으로 정보(프레임·쪽·투명·메타데이터)가 사라져 원본을 지우지 않고 남김(M13 보안 H-1).
    InfoLost,
}

impl ErrorKind {
    /// 이 종류의 화면 문구 키.
    pub fn msg_key(self) -> MsgKey {
        match self {
            Self::NotFound => MsgKey::ReasonNotFound,
            Self::PermissionDenied => MsgKey::ReasonPermission,
            Self::NotRegularFile => MsgKey::ReasonNotRegular,
            Self::FileTooLarge => MsgKey::ReasonFileTooLarge,
            Self::BadPath => MsgKey::ReasonBadPath,
            Self::UnsupportedFormat => MsgKey::ReasonUnsupported,
            Self::FeatureOff => MsgKey::ReasonFeatureOff,
            Self::Corrupt => MsgKey::ReasonCorrupt,
            Self::TooLarge => MsgKey::ReasonTooLarge,
            Self::OutOfMemory => MsgKey::ReasonOutOfMemory,
            Self::Timeout => MsgKey::ReasonTimeout,
            Self::Cancelled => MsgKey::ReasonCancelled,
            Self::Busy => MsgKey::ReasonBusy,
            Self::Internal => MsgKey::ReasonInternal,
            Self::Io => MsgKey::ReasonIo,
            Self::UnsupportedArchive => MsgKey::ReasonUnsupportedArchive,
            Self::EncryptedArchive => MsgKey::ReasonEncrypted,
            Self::TooManyEntries => MsgKey::ReasonTooManyEntries,
            Self::NestedTooDeep => MsgKey::ReasonNestedTooDeep,
            Self::ArchiveBomb => MsgKey::ReasonArchiveBomb,
            Self::DiskFull => MsgKey::ReasonDiskFull,
            Self::AlreadyExists => MsgKey::ReasonAlreadyExists,
            Self::BadName => MsgKey::ReasonBadName,
            Self::SameFile => MsgKey::ReasonSameFile,
            Self::SourceChanged => MsgKey::ReasonSourceChanged,
            Self::NoTrash => MsgKey::ReasonNoTrash,
            Self::WriteDenied => MsgKey::ReasonWriteDenied,
            Self::InfoLost => MsgKey::ReasonInfoLost,
        }
    }
}

/// 코어의 모든 실패. `detail`에 파일 전체 경로를 넣지 않는다(S10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerError {
    pub kind: ErrorKind,
    pub detail: String,
}

impl ViewerError {
    /// 종류와 자세한 원문으로 만든다.
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    /// 쓰기 단계의 오류로 바꾼다: 권한 오류는 "쓸 권한이 없음"(읽기 권한 오류와 문구가 다르다).
    #[must_use]
    pub fn as_write(mut self) -> Self {
        if self.kind == ErrorKind::PermissionDenied {
            self.kind = ErrorKind::WriteDenied;
        }
        self
    }

    /// 화면용 한 줄: "열 수 없음: <이유>".
    pub fn message(&self, lang: Lang) -> String {
        let named = match self.kind {
            ErrorKind::UnsupportedArchive => self.detail.strip_prefix(UNSUPPORTED_FORMAT_PREFIX),
            _ => None,
        };
        let reason = match named {
            Some(name) => tr(
                lang,
                MsgKey::ReasonUnsupportedArchiveNamed,
                &[("name", name)],
            ),
            None => text(lang, self.kind.msg_key()).to_owned(),
        };
        tr(lang, MsgKey::OpenFailed, &[("reason", &reason)])
    }
}

impl std::fmt::Display for ViewerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for ViewerError {}

impl From<std::io::Error> for ViewerError {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind as K;
        let kind = match e.kind() {
            K::NotFound => ErrorKind::NotFound,
            K::PermissionDenied => ErrorKind::PermissionDenied,
            K::OutOfMemory => ErrorKind::OutOfMemory,
            K::StorageFull | K::QuotaExceeded => ErrorKind::DiskFull,
            K::AlreadyExists => ErrorKind::AlreadyExists,
            _ => ErrorKind::Io,
        };
        // 원문에 경로가 섞일 수 있어 종류만 남긴다.
        Self::new(kind, format!("{:?}", e.kind()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_is_open_failed_with_reason_in_both_languages() {
        let e = ViewerError::new(ErrorKind::OutOfMemory, "raw library text");
        assert_eq!(e.message(Lang::Ko), "열 수 없음: 메모리 부족");
        assert!(e.message(Lang::En).starts_with("Cannot open: "));
        assert!(!e.message(Lang::Ko).contains("raw library text"));
    }

    #[test]
    fn an_unsupported_archive_names_its_format_when_the_detail_carries_one() {
        let named = ViewerError::new(
            ErrorKind::UnsupportedArchive,
            format!("{UNSUPPORTED_FORMAT_PREFIX}RAR"),
        );
        assert_eq!(
            named.message(Lang::Ko),
            "열 수 없음: RAR 형식은 아직 지원하지 않습니다"
        );
        assert_eq!(
            named.message(Lang::En),
            "Cannot open: RAR format is not supported yet"
        );
        // 이름이 없으면 기존 문구, 다른 종류의 오류는 `detail`이 무엇이든 영향이 없다.
        let plain = ViewerError::new(ErrorKind::UnsupportedArchive, "not a supported archive");
        assert_eq!(
            plain.message(Lang::Ko),
            "열 수 없음: 지원하지 않는 압축 형식"
        );
        let other = ViewerError::new(
            ErrorKind::Corrupt,
            format!("{UNSUPPORTED_FORMAT_PREFIX}RAR"),
        );
        assert_eq!(other.message(Lang::Ko), "열 수 없음: 손상된 파일");
    }

    #[test]
    fn io_errors_map_to_kinds_without_leaking_paths() {
        let nf = std::fs::File::open("/definitely/not/here/secret-name.png").unwrap_err();
        let e = ViewerError::from(nf);
        assert_eq!(e.kind, ErrorKind::NotFound);
        assert!(!e.detail.contains("secret-name"));
    }
}
