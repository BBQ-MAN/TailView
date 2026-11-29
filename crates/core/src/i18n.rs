//! 문구 표(ko·en). 키마다 두 언어 문장을 함께 적어야 컴파일된다(빠지면 문법 오류).

/// 표시 언어. 기본은 한국어.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    Ko,
    En,
}

impl Lang {
    /// "ko", "ko-KR", "en_US" 같은 로케일 태그에서 고른다. 모르면 한국어.
    pub fn from_tag(tag: &str) -> Self {
        if tag.len() >= 2 && tag.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("en")) {
            Self::En
        } else {
            Self::Ko
        }
    }
}

macro_rules! msg_keys {
    ($($key:ident => ($ko:expr, $en:expr),)*) => {
        /// 문구 키.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum MsgKey { $($key,)* }

        impl MsgKey {
            /// 모든 키(테스트·도움말 표용).
            pub const ALL: &'static [MsgKey] = &[$(MsgKey::$key,)*];
        }

        /// 키의 문장. `{이름}` 자리표시자는 `tr`이 채운다.
        pub fn text(lang: Lang, key: MsgKey) -> &'static str {
            match (lang, key) {
                $((Lang::Ko, MsgKey::$key) => $ko, (Lang::En, MsgKey::$key) => $en,)*
            }
        }
    };
}

msg_keys! {
    AppName => ("꼬리뷰", "tailview"),
    OpenFailed => ("열 수 없음: {reason}", "Cannot open: {reason}"),
    Details => ("자세히", "Details"),
    FilterImages => ("이미지 파일", "Image files"),
    FilterArchives => ("압축 파일", "Archives"),
    Loading => ("여는 중…", "Opening…"),
    EmptyHint => ("이미지를 끌어다 놓거나 열기를 누르세요", "Drop an image here or press Open"),
    ReasonNotFound => ("파일을 찾을 수 없음", "File not found"),
    ReasonPermission => ("읽을 권한이 없음", "No permission to read"),
    ReasonNotRegular => ("일반 파일이 아님", "Not a regular file"),
    ReasonFileTooLarge => ("파일이 너무 큼", "File too large"),
    ReasonBadPath => ("허용되지 않는 경로", "Path not allowed"),
    ReasonUnsupported => ("지원하지 않는 형식", "Unsupported format"),
    ReasonCorrupt => ("손상된 파일", "Damaged file"),
    ReasonTooLarge => ("이미지가 너무 큼", "Image too large"),
    ReasonOutOfMemory => ("메모리 부족", "Out of memory"),
    ReasonTimeout => ("시간 초과", "Timed out"),
    ReasonCancelled => ("취소됨", "Cancelled"),
    ReasonBusy => ("디코더가 응답하지 않음", "Decoder not responding"),
    ReasonInternal => ("내부 오류", "Internal error"),
    ReasonIo => ("읽기 오류", "Read error"),
    ReasonUnsupportedArchive => ("지원하지 않는 압축 형식", "Unsupported archive format"),
    ReasonEncrypted => ("암호가 걸려 있음", "Password protected"),
    ReasonTooManyEntries => ("압축 안 항목이 너무 많음", "Too many items in the archive"),
    ReasonNestedTooDeep => ("압축 안의 압축이 너무 깊음", "Archives are nested too deeply"),
    ReasonArchiveBomb => ("압축 풀린 크기가 너무 큼", "Archive expands too large"),
    CmdOpenPath => ("경로로 열기", "Open path"),
    CmdOpenDialog => ("열기…", "Open…"),
    CmdClose => ("닫기", "Close"),
    CmdQuit => ("끝내기", "Quit"),
    CmdFit => ("창에 맞춤", "Fit to window"),
    CmdActual => ("원본 크기", "Actual size"),
    CmdFitWidth => ("폭 맞춤", "Fit width"),
    CmdFitHeight => ("높이 맞춤", "Fit height"),
    CmdZoomIn => ("확대", "Zoom in"),
    CmdZoomOut => ("축소", "Zoom out"),
    CmdZoomAt => ("커서 위치 확대", "Zoom at cursor"),
    CmdPan => ("이동", "Pan"),
    CmdRotateCw => ("시계 방향 회전", "Rotate clockwise"),
    CmdRotateCcw => ("반시계 방향 회전", "Rotate counter-clockwise"),
    CmdFlipH => ("좌우 뒤집기", "Flip horizontally"),
    CmdFlipV => ("상하 뒤집기", "Flip vertically"),
    CmdResetView => ("보기 초기화", "Reset view"),
    CmdPanUp => ("위로 이동", "Pan up"),
    CmdPanDown => ("아래로 이동", "Pan down"),
    CmdPanLeft => ("왼쪽으로 이동", "Pan left"),
    CmdPanRight => ("오른쪽으로 이동", "Pan right"),
    CmdDismissError => ("오류 닫기", "Dismiss error"),
    CmdNext => ("다음 사진", "Next image"),
    CmdPrev => ("이전 사진", "Previous image"),
    CmdFirst => ("처음 사진", "First image"),
    CmdLast => ("마지막 사진", "Last image"),
    CmdNextTen => ("10장 뒤로", "Forward 10 images"),
    CmdPrevTen => ("10장 앞으로", "Back 10 images"),
    CmdSortName => ("이름순 정렬", "Sort by name"),
    CmdSortDate => ("날짜순 정렬", "Sort by date"),
    CmdSortSize => ("크기순 정렬", "Sort by size"),
    CmdSortReverse => ("정렬 방향 바꾸기", "Reverse sort order"),
    CmdSubfolders => ("하위 폴더 포함", "Include subfolders"),
    CmdNameEncoding => ("압축 이름 문자 부호 바꾸기", "Cycle archive name encoding"),
    NameEncodingChanged => ("압축 이름 문자 부호: {name}", "Archive name encoding: {name}"),
    CmdDrop => ("놓은 파일 열기", "Open dropped files"),
    CmdDelete => ("휴지통으로 삭제", "Move to trash"),
    CmdDeleteConfirm => ("삭제", "Delete"),
    CmdDeleteCancel => ("취소", "Cancel"),
    CmdFullscreen => ("전체 화면", "Full screen"),
    CmdFullscreenExit => ("전체 화면 끝내기", "Exit full screen"),
    CmdReveal => ("파일 위치 표시", "Show in folder"),
    CmdNewWindow => ("새 창으로 열기", "Open in new window"),
    CmdAnimToggle => ("재생 / 일시정지", "Play / pause"),
    CmdAnimNext => ("다음 프레임", "Next frame"),
    CmdAnimPrev => ("이전 프레임", "Previous frame"),
    CmdAnimFirst => ("첫 프레임", "First frame"),
    CmdAnimLast => ("마지막 프레임", "Last frame"),
    CmdSpread => ("두 쪽 보기", "Two-page view"),
    CmdSpreadRtl => ("오른쪽에서 왼쪽으로 읽기", "Read right to left"),
    CmdSpreadCover => ("표지는 혼자 보기", "Show the cover alone"),
    CmdSpreadShift => ("한 장 뒤로 밀기(짝 맞추기)", "Shift pairing forward one page"),
    CmdSpreadShiftBack => ("한 장 앞으로 밀기(짝 맞추기)", "Shift pairing back one page"),
    CmdWebtoon => ("웹툰 모드(세로 이어 보기)", "Webtoon mode (vertical strip)"),
    CmdWebtoonGapUp => ("웹툰 이미지 간격 늘리기", "Widen the webtoon gap"),
    CmdWebtoonGapDown => ("웹툰 이미지 간격 줄이기", "Narrow the webtoon gap"),
    CmdWebtoonWidthUp => ("웹툰 폭 늘리기", "Make the webtoon wider"),
    CmdWebtoonWidthDown => ("웹툰 폭 줄이기", "Make the webtoon narrower"),
    CmdMetaSummary => ("사진 정보 요약 켜기/끄기", "Toggle photo info summary"),
    CmdMetaWindow => ("사진 정보 창 열기/닫기", "Open/close the photo info window"),
    CmdMetaClose => ("사진 정보 창 닫기", "Close the photo info window"),
    CmdMetaCopy => ("사진 정보 복사(현재 탭)", "Copy photo info (current tab)"),
    CmdNextFolder => ("다음 폴더(압축 안이면 다음 압축 파일)", "Next folder (next archive when in an archive)"),
    CmdPrevFolder => ("이전 폴더(압축 안이면 이전 압축 파일)", "Previous folder (previous archive when in an archive)"),
    CmdRandomNext => ("무작위 다음", "Next at random"),
    CmdRandomPrev => ("무작위 이전(직전에 본 것)", "Previous random (the one seen just before)"),
    CmdSortFileManager => ("파일 관리자 순서로 정렬", "Sort in file manager order"),
    CmdMetaMap => ("촬영 위치를 지도에서 열기", "Open the shooting location on a map"),
    CmdMetaTabNext => ("다음 정보 탭", "Next info tab"),
    CmdMetaTabPrev => ("이전 정보 탭", "Previous info tab"),
    CmdThumbs => ("썸네일 띠 보이기/숨기기", "Show/hide the thumbnail strip"),
    CmdPicker => ("파일 선택창(썸네일 격자) 열기/닫기", "Open/close the file picker (thumbnail grid)"),
    CmdPickerClose => ("파일 선택창 닫기", "Close the file picker"),
    CmdPickerOpen => ("선택창에서 고른 파일 열기", "Open the file chosen in the picker"),
    CmdPickerLeft => ("선택창: 왼쪽 칸", "Picker: previous cell"),
    CmdPickerRight => ("선택창: 오른쪽 칸", "Picker: next cell"),
    CmdPickerUp => ("선택창: 위 줄", "Picker: row above"),
    CmdPickerDown => ("선택창: 아래 줄", "Picker: row below"),
    CmdPickerHome => ("선택창: 처음 칸", "Picker: first cell"),
    CmdPickerEnd => ("선택창: 마지막 칸", "Picker: last cell"),
    CmdGoTo => ("목록의 n번째 파일로 이동(썸네일 클릭)", "Go to the n-th file in the list (thumbnail click)"),
    CmdWatch => ("폴더 변화 감시 켜기/끄기", "Turn folder watching on/off"),
    CmdThumbCache => ("썸네일 디스크 캐시 켜기/끄기 (사진 축소본이 이 컴퓨터에 저장됩니다)", "Turn the thumbnail disk cache on/off (small copies of your pictures are stored on this computer)"),
    CmdThumbCacheClear => ("썸네일 디스크 캐시 지우기 (저장된 사진 축소본 삭제)", "Clear the thumbnail disk cache (deletes the stored small copies)"),
    ThumbListLabel => ("썸네일 목록", "Thumbnail list"),
    ThumbPickerLabel => ("파일 선택", "Choose a file"),
    ThumbCell => ("{position}번째, {name}", "No. {position}, {name}"),
    ThumbCellLoading => ("{position}번째, {name}, 만드는 중", "No. {position}, {name}, loading"),
    ThumbCellFailed => ("{position}번째, {name}, 썸네일 실패: {reason}", "No. {position}, {name}, thumbnail failed: {reason}"),
    ThumbCurrent => ("보는 중", "viewing"),
    ThumbPickerHint => ("방향키로 고르고 Enter로 열기, Esc로 닫기", "Arrows to choose, Enter to open, Esc to close"),
    NoticeThumbCacheCleared => ("썸네일 캐시를 지웠습니다 ({count}개 파일)", "Thumbnail cache cleared ({count} file(s))"),
    MetaTitle => ("사진 정보", "Photo info"),
    MetaTabExif => ("EXIF", "EXIF"),
    MetaTabXmp => ("XMP", "XMP"),
    MetaTabPrompt => ("AI 프롬프트", "AI prompt"),
    MetaClose => ("닫기 (Esc)", "Close (Esc)"),
    MetaCopyButton => ("복사", "Copy"),
    MetaCopied => ("복사했습니다", "Copied"),
    MetaMapButton => ("지도에서 열기", "Open in map"),
    MetaFilter => ("검색", "Search"),
    MetaFilterHint => ("태그 이름·값으로 거르기", "Filter by tag name or value"),
    MetaLoading => ("정보를 읽는 중…", "Reading…"),
    MetaFailed => ("정보를 읽을 수 없음: {reason}", "Cannot read info: {reason}"),
    MetaNone => ("이 파일에는 표시할 메타데이터가 없습니다", "This file has no metadata to show"),
    MetaNoExif => ("EXIF 없음", "No EXIF"),
    MetaNoXmp => ("XMP 없음", "No XMP"),
    MetaNoPrompt => ("AI 프롬프트 없음", "No AI prompt"),
    MetaFile => ("파일", "File"),
    MetaFileSize => ("파일 크기", "File size"),
    MetaDimensions => ("크기", "Size"),
    MetaDate => ("촬영 일시", "Taken"),
    MetaCamera => ("카메라", "Camera"),
    MetaLens => ("렌즈", "Lens"),
    MetaExposure => ("노출", "Exposure"),
    MetaSoftware => ("소프트웨어", "Software"),
    MetaGps => ("위치", "Location"),
    MetaMakerNote => ("제조사 노트: 있음(해석하지 않음)", "Maker note: present (not interpreted)"),
    MetaMakerNoteCell => ("(해석하지 않음)", "(not interpreted)"),
    MetaThumbnail => ("내장 썸네일", "Embedded thumbnail"),
    MetaThumbnailInfo => ("{width}×{height}, {size}", "{width}×{height}, {size}"),
    MetaThumbnailBytes => ("{size}", "{size}"),
    MetaXmpTitle => ("제목", "Title"),
    MetaXmpCreator => ("작성자", "Author"),
    MetaXmpDescription => ("설명", "Description"),
    MetaXmpRating => ("평점", "Rating"),
    MetaXmpKeywords => ("키워드", "Keywords"),
    MetaXmpTool => ("창작 도구", "Created with"),
    MetaXmpRaw => ("XMP 원문", "XMP source"),
    MetaPromptPositive => ("프롬프트", "Prompt"),
    MetaPromptNegative => ("부정 프롬프트", "Negative prompt"),
    MetaPromptSettings => ("설정", "Settings"),
    MetaPromptRaw => ("원문 텍스트 청크", "Raw text chunks"),
    MetaNoteExif => ("EXIF 블록이 있으나 읽을 수 없습니다", "An EXIF block exists but cannot be read"),
    MetaNoteXmp => ("XMP 블록이 있으나 읽을 수 없습니다", "An XMP block exists but cannot be read"),
    MetaNoteLimits => ("안전 상한 때문에 일부만 표시합니다", "Only part is shown because of safety limits"),
    MetaNoteTruncated => ("파일이 잘렸거나 상한을 넘어 일부만 읽었습니다", "Read only in part (truncated or over a limit)"),
    MetaNoteCrc => ("검사합이 맞지 않는 청크를 건너뛰었습니다", "Skipped chunks with bad checksums"),
    MetaSummaryA11y => ("사진 정보 요약", "Photo info summary"),
    MetaWindowA11y => ("사진 정보 창", "Photo info window"),
    AnimInfo => (
        "프레임 {frame} / {count}  ·  {seconds}초  ·  {state}",
        "Frame {frame} / {count}  ·  {seconds} s  ·  {state}"
    ),
    AnimPlaying => ("재생 중", "playing"),
    AnimPaused => ("일시정지", "paused"),
    AnimFinished => ("재생 끝", "finished"),
    AnimStill => ("정지 화면(메모리 부족)", "still (low memory)"),
    AnimBroken => ("일부 프레임을 읽지 못함", "some frames unreadable"),
    CmdStretch => ("작은 그림 늘려 꽉 채우기", "Stretch small images to fit"),
    CmdZoomInStep => ("단계 확대", "Zoom in (step)"),
    CmdZoomOutStep => ("단계 축소", "Zoom out (step)"),
    CmdZoomInFine => ("1% 확대", "Zoom in 1%"),
    CmdZoomOutFine => ("1% 축소", "Zoom out 1%"),
    CmdCenterLarge => ("큰 그림은 중앙 기준으로", "Center large images"),
    CmdMoveTopLeft => ("그림을 왼쪽 위에 붙이기", "Move image to top left"),
    CmdMoveTop => ("그림을 위쪽에 붙이기", "Move image to top"),
    CmdMoveTopRight => ("그림을 오른쪽 위에 붙이기", "Move image to top right"),
    CmdMoveLeft => ("그림을 왼쪽에 붙이기", "Move image to left"),
    CmdMoveCenter => ("그림을 가운데에 놓기", "Move image to center"),
    CmdMoveRight => ("그림을 오른쪽에 붙이기", "Move image to right"),
    CmdMoveBottomLeft => ("그림을 왼쪽 아래에 붙이기", "Move image to bottom left"),
    CmdMoveBottom => ("그림을 아래쪽에 붙이기", "Move image to bottom"),
    CmdMoveBottomRight => ("그림을 오른쪽 아래에 붙이기", "Move image to bottom right"),
    CmdPageDown => ("한 화면 아래로 (끝이면 다음 사진)", "Scroll down a page (next image at the end)"),
    CmdPageUp => ("한 화면 위로 (끝이면 이전 사진)", "Scroll up a page (previous image at the top)"),
    CmdWheelFaster => ("휠 확대 빠르게", "Faster wheel zoom"),
    CmdWheelSlower => ("휠 확대 느리게", "Slower wheel zoom"),
    CmdBorderless => ("창 테두리 숨기기·보이기", "Hide / show window border"),
    CmdFitWindow => ("창 크기를 그림에 맞추기", "Fit window to image"),
    CmdZoomControls => ("줌 컨트롤 표시·숨기기", "Show / hide zoom controls"),
    CmdScrollbars => ("스크롤바 표시·숨기기", "Show / hide scroll bars"),
    CmdTitleInfo => ("제목줄에 크기 정보 표시·숨기기", "Show / hide size info in title"),
    CmdDarkMode => ("다크 모드", "Dark mode"),
    CmdBackground => ("배경색 바꾸기", "Change background color"),
    CmdChecker => ("투명 이미지 격자 배경", "Transparency checkerboard"),
    TitleInfo => ("{width}×{height}, {size}", "{width}×{height}, {size}"),
    TitleInfoNoSize => ("{width}×{height}", "{width}×{height}"),
    ZoomPercent => ("{percent}%", "{percent}%"),
    CmdHelp => ("도움말(단축키)", "Help (shortcuts)"),
    CmdHelpClose => ("도움말 닫기", "Close help"),
    HelpTitle => ("도움말 — 단축키", "Help — shortcuts"),
    HelpCloseButton => ("닫기 (Esc)", "Close (Esc)"),
    HelpHint => ("F1 또는 Esc로 닫습니다", "Close with F1 or Esc"),
    HelpNoKey => ("마우스·끌어 놓기", "mouse / drag and drop"),
    RecentFolders => ("최근 폴더", "Recent folders"),
    DeleteTitle => ("휴지통으로 보낼까요?", "Move to the trash?"),
    DeleteBody => (
        "‘{name}’({size})을(를) 휴지통으로 옮깁니다.",
        "“{name}” ({size}) will be moved to the trash."
    ),
    DeleteChanged => (
        "파일이 바뀌어 삭제를 취소했습니다",
        "The file changed, so deleting was cancelled"
    ),
    DeleteFailed => ("삭제하지 못함: {reason}", "Could not delete: {reason}"),
    ListTruncated => (
        "파일이 너무 많아 일부만 보여 줍니다",
        "Too many files; only part of them are listed"
    ),
    ArchiveSkipped => (
        "압축에서 {count}개 항목을 건너뜀",
        "Skipped {count} item(s) in the archive"
    ),
    LaunchFailed => (
        "다른 프로그램을 시작하지 못함: {reason}",
        "Could not start another program: {reason}"
    ),
    ScanFailed => ("폴더를 읽지 못함: {reason}", "Could not read the folder: {reason}"),
    Scanning => ("폴더 읽는 중… {count}개", "Reading the folder… {count} found"),
    NoticeCurrentRemoved => (
        "보던 파일이 사라져 이웃 파일로 옮겼습니다",
        "The file you were viewing was removed; moved to a neighbouring file"
    ),
    NoticeFolderUpdated => (
        "폴더가 바뀜: {added}개 추가, {removed}개 삭제",
        "Folder changed: {added} added, {removed} removed"
    ),
    NoticeNoMoreFolders => (
        "이미지가 있는 다음 폴더가 없습니다",
        "No more folders with images in this direction"
    ),
    NoticeNoMoreArchives => (
        "이 폴더에 더 이상 압축 파일이 없습니다",
        "No more archives in this folder in this direction"
    ),
    WebFailedPages => ("열지 못한 장 {count}개", "{count} page(s) could not be opened"),
    SettingsSaveFailed => (
        "설정을 저장하지 못했습니다. 계속 다시 시도합니다",
        "Could not save settings. Will keep retrying"
    ),
    SortLabelName => ("이름", "Name"),
    SortLabelDate => ("날짜", "Date"),
    SortLabelSize => ("크기", "Size"),
    SortLabelFileManager => ("파일 관리자 순", "File manager order"),
    SortAscending => ("오름차순", "ascending"),
    SortDescending => ("내림차순", "descending"),
    StatusLine => (
        "{name}   {position}   {sort} {order}",
        "{name}   {position}   {sort} {order}"
    ),
    PanicNotice => (
        "예기치 않은 오류로 꼬리뷰를 종료합니다. 열려 있던 파일은 바뀌지 않았습니다.",
        "tailview hit an unexpected error and will close. Your files were not changed."
    ),
}

/// `{이름}` 자리표시자를 인자로 바꾼 문장.
pub fn tr(lang: Lang, key: MsgKey, args: &[(&str, &str)]) -> String {
    args.iter()
        .fold(text(lang, key).to_string(), |s, (name, value)| {
            s.replace(&format!("{{{name}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumbnail_cache_commands_say_that_picture_copies_are_stored() {
        for key in [MsgKey::CmdThumbCache, MsgKey::CmdThumbCacheClear] {
            assert!(text(Lang::Ko, key).contains("사진 축소본"), "{key:?}");
            let en = text(Lang::En, key);
            assert!(en.contains("small copies"), "{key:?}: {en}");
        }
    }

    #[test]
    fn every_key_is_non_empty_in_both_languages() {
        for &key in MsgKey::ALL {
            for lang in [Lang::Ko, Lang::En] {
                assert!(!text(lang, key).trim().is_empty(), "{key:?} {lang:?}");
            }
        }
    }

    /// 두 언어가 같거나 한글이 없어도 되는 키(숫자·기호·자리표시자만 있는 문장).
    const LANGUAGE_NEUTRAL: &[MsgKey] = &[
        MsgKey::StatusLine,
        MsgKey::TitleInfo,
        MsgKey::TitleInfoNoSize,
        MsgKey::ZoomPercent,
        MsgKey::MetaTabExif,
        MsgKey::MetaTabXmp,
        MsgKey::MetaThumbnailInfo,
        MsgKey::MetaThumbnailBytes,
    ];

    #[test]
    fn korean_texts_are_really_korean_and_differ_from_the_english_ones() {
        let hangul = |s: &str| s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c));
        for &key in MsgKey::ALL {
            if LANGUAGE_NEUTRAL.contains(&key) {
                continue;
            }
            let (ko, en) = (text(Lang::Ko, key), text(Lang::En, key));
            assert!(hangul(ko), "{key:?}: 한국어 문구에 한글이 없다: {ko}");
            assert_ne!(ko, en, "{key:?}: 번역이 안 됨(두 언어가 같다)");
            assert!(!hangul(en), "{key:?}: 영어 문구에 한글이 섞였다: {en}");
        }
    }

    /// 문장 속 `{이름}` 자리표시자들(정렬해서).
    fn placeholders(text: &str) -> Vec<&str> {
        let mut v: Vec<&str> = text
            .split('{')
            .skip(1)
            .filter_map(|rest| rest.split('}').next())
            .collect();
        v.sort_unstable();
        v
    }

    #[test]
    fn placeholders_match_between_languages() {
        for &key in MsgKey::ALL {
            assert_eq!(
                placeholders(text(Lang::Ko, key)),
                placeholders(text(Lang::En, key)),
                "{key:?}"
            );
        }
    }

    #[test]
    fn delete_dialog_texts_name_the_file_and_its_size_in_both_languages() {
        for lang in [Lang::Ko, Lang::En] {
            let s = tr(
                lang,
                MsgKey::DeleteBody,
                &[("name", "사진 10.png"), ("size", "1.2 MB")],
            );
            assert!(
                s.contains("사진 10.png") && s.contains("1.2 MB") && !s.contains('{'),
                "{s}"
            );
            let f = tr(lang, MsgKey::DeleteFailed, &[("reason", "X")]);
            assert!(f.contains('X') && !f.contains('{'));
        }
        assert!(text(Lang::Ko, MsgKey::DeleteTitle).contains("휴지통"));
        assert!(text(Lang::Ko, MsgKey::CmdReveal).contains("위치"));
        assert!(text(Lang::Ko, MsgKey::CmdFullscreen).contains("전체 화면"));
    }

    #[test]
    fn tr_fills_named_arguments() {
        assert_eq!(
            tr(Lang::Ko, MsgKey::OpenFailed, &[("reason", "X")]),
            "열 수 없음: X"
        );
        assert_eq!(
            tr(Lang::En, MsgKey::OpenFailed, &[("reason", "X")]),
            "Cannot open: X"
        );
    }

    #[test]
    fn lang_from_tag() {
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        assert_eq!(Lang::from_tag("EN"), Lang::En);
        assert_eq!(Lang::from_tag("ko_KR"), Lang::Ko);
        assert_eq!(Lang::from_tag(""), Lang::Ko);
        assert_eq!(Lang::from_tag("한국"), Lang::Ko);
    }

    #[test]
    fn panic_notice_has_no_placeholders_and_keeps_the_promise_not_to_leak_details() {
        for lang in [Lang::Ko, Lang::En] {
            let t = text(lang, MsgKey::PanicNotice);
            assert!(!t.contains('{') && !t.trim().is_empty(), "{lang:?}");
        }
        assert!(text(Lang::Ko, MsgKey::PanicNotice).contains("종료"));
    }

    #[test]
    fn app_name_matches_spec() {
        assert_eq!(text(Lang::Ko, MsgKey::AppName), "꼬리뷰");
        assert_eq!(text(Lang::En, MsgKey::AppName), "tailview");
    }
}
