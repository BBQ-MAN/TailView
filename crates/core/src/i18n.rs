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
    AppName => ("꼬리보기", "TailView"),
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
    ReasonFeatureOff => ("이 빌드에서는 지원하지 않는 형식", "Format not supported in this build"),
    ReasonCorrupt => ("손상된 파일", "Damaged file"),
    ReasonTooLarge => ("이미지가 너무 큼", "Image too large"),
    ReasonOutOfMemory => ("메모리 부족", "Out of memory"),
    ReasonTimeout => ("시간 초과", "Timed out"),
    ReasonCancelled => ("취소됨", "Cancelled"),
    ReasonBusy => ("디코더가 응답하지 않음", "Decoder not responding"),
    ReasonInternal => ("내부 오류", "Internal error"),
    ReasonIo => ("읽기 오류", "Read error"),
    ReasonUnsupportedArchive => ("지원하지 않는 압축 형식", "Unsupported archive format"),
    ReasonUnsupportedArchiveNamed => ("{name} 형식은 아직 지원하지 않습니다", "{name} format is not supported yet"),
    ReasonEncrypted => ("암호가 걸려 있음", "Password protected"),
    ReasonTooManyEntries => ("압축 안 항목이 너무 많음", "Too many items in the archive"),
    ReasonNestedTooDeep => ("압축 안의 압축이 너무 깊음", "Archives are nested too deeply"),
    CmdRename => ("이름 바꾸기", "Rename"),
    CmdRenameApply => ("이름 바꾸기 확정", "Apply rename"),
    CmdRenameCancel => ("이름 바꾸기 취소", "Cancel rename"),
    CmdDeletePermanent => ("완전 삭제(휴지통 안 거침)", "Delete permanently (skip the trash)"),
    CmdDeletePermanentConfirm => ("완전 삭제 확정", "Confirm permanent delete"),
    CmdLibrary1 => ("보관함 1번으로 보내기", "Send to library 1"),
    CmdLibrary2 => ("보관함 2번으로 보내기", "Send to library 2"),
    CmdLibrary3 => ("보관함 3번으로 보내기", "Send to library 3"),
    CmdLibrary4 => ("보관함 4번으로 보내기", "Send to library 4"),
    CmdGroupFiles => ("RAW+JPG 짝 묶기(대표 한 장만 보기)", "Group RAW+JPG pairs (show one)"),
    CmdBookmarkToggle => ("북마크 추가·빼기", "Add / remove bookmark"),
    CmdBookmarks => ("북마크 목록 열기·닫기", "Show / hide bookmarks"),
    CmdBookmarkUp => ("북마크 위로", "Bookmark up"),
    CmdBookmarkDown => ("북마크 아래로", "Bookmark down"),
    CmdBookmarkOpen => ("북마크 열기", "Open bookmark"),
    CmdBookmarkRemove => ("북마크 지우기", "Delete bookmark"),
    DeletePermanentKeys => ("Enter·Esc = 취소 · Shift+Enter = 완전 삭제", "Enter·Esc = cancel · Shift+Enter = delete permanently"),
    DeleteMore => ("…외 {count}개", "…and {count} more"),
    CmdFileSettings => ("파일 관리 설정(보관함·편집기)", "File settings (libraries, editors)"),
    CmdFileSettingsClose => ("파일 관리 설정 닫기", "Close file settings"),
    NoticeClipboardNoImage => ("클립보드에 이미지가 없습니다", "There is no image on the clipboard"),
    FileSettingsTitle => ("파일 관리 설정", "File settings"),
    LibrarySection => ("사진 보관함 4곳", "Four photo libraries"),
    LibrarySlot => ("보관함 {n}번", "Library {n}"),
    LibraryEmpty => ("(비어 있음 — 보낼 때 폴더를 고릅니다)", "(empty — you pick a folder when sending)"),
    LibraryPick => ("폴더 고르기…", "Choose folder…"),
    LibraryClear => ("비우기", "Clear"),
    LibraryPickTitle => ("보관함 {slot}번 폴더 고르기", "Choose the folder for library {slot}"),
    LibraryModeCopy => ("복사하기", "Copy"),
    LibraryModeMove => ("옮기기", "Move"),
    LibraryModeLabel => ("보낼 때", "When sending"),
    EditorsSection => ("외부 편집기(최대 5개)", "External editors (up to 5)"),
    EditorSlot => ("편집기 {n}번", "Editor {n}"),
    EditorsEmpty => ("등록된 편집기가 없습니다", "No editors are registered"),
    EditorAdd => ("편집기 추가… (실행 파일 고르기)", "Add editor… (choose the program)"),
    EditorRemove => ("삭제", "Remove"),
    EditorArgsLabel => ("인자 ({file} = 사진 경로)", "Arguments ({file} = picture path)"),
    EditorPickTitle => ("편집기 실행 파일 고르기", "Choose the editor program"),
    ButtonRename => ("바꾸기", "Rename"),
    ButtonCancel => ("취소", "Cancel"),
    ButtonClose => ("닫기 (Esc)", "Close (Esc)"),
    ButtonDeletePermanent => ("완전 삭제", "Delete permanently"),
    ButtonOverwrite => ("덮어쓰기", "Overwrite"),
    DeleteExtras => ("같은 이름의 짝 {count}개도 함께 지웁니다.", "{count} paired file(s) with the same name are deleted too."),
    BookmarksHint => ("↑↓ 고르기 · Enter 열기 · Delete 지우기 · Esc 닫기", "↑↓ choose · Enter open · Delete remove · Esc close"),
    BookmarkOpenButton => ("열기", "Open"),
    BookmarkRemoveButton => ("지우기", "Remove"),
    ReplaceTitle => ("이미 있는 파일입니다", "The file already exists"),
    ReplaceBody => ("‘{name}’을(를) 덮어쓸까요?", "Overwrite “{name}”?"),
    SaveDialogTitle => ("보이는 그대로 저장", "Save as shown"),
    FilterPng => ("PNG 이미지", "PNG image"),
    FilterJpeg => ("JPEG 이미지", "JPEG image"),
    CmdBookmarksClose => ("북마크 목록 닫기", "Close bookmarks"),
    CmdEditor1 => ("외부 편집기 1로 열기", "Open with editor 1"),
    CmdEditor2 => ("외부 편집기 2로 열기", "Open with editor 2"),
    CmdEditor3 => ("외부 편집기 3으로 열기", "Open with editor 3"),
    CmdEditor4 => ("외부 편집기 4로 열기", "Open with editor 4"),
    CmdEditor5 => ("외부 편집기 5로 열기", "Open with editor 5"),
    CmdCopyImage => ("이미지 복사", "Copy image"),
    CmdCopyVisible => ("보이는 그대로 복사", "Copy as shown"),
    CmdCopyFile => ("파일 복사", "Copy file"),
    CmdCopyPath => ("경로 복사", "Copy path"),
    CmdPasteOpen => ("클립보드 이미지 열기", "Open image from clipboard"),
    CmdSaveVisible => ("보이는 그대로 저장…", "Save as shown…"),
    CmdSaveVisibleTo => ("보이는 그대로 저장(이름 정한 뒤)", "Save as shown (after choosing a name)"),
    CmdCancelFileOp => ("파일 작업 취소", "Cancel file operation"),
    RenameTitle => ("이름 바꾸기", "Rename"),
    RenameHint => ("새 이름(확장자를 쓰지 않으면 그대로 둡니다)", "New name (the extension is kept if you leave it out)"),
    DeletePermanentTitle => ("완전히 삭제할까요?", "Delete permanently?"),
    DeletePermanentBody => (
        "‘{name}’({size})을(를) 휴지통 없이 영구히 지웁니다. 되돌릴 수 없습니다.",
        "“{name}” ({size}) will be deleted for good, without the trash. This cannot be undone."
    ),
    DeletePermanentNoTrash => ("휴지통으로 보내지 못했습니다. 이 위치에 휴지통이 없을 수 있습니다. 완전히 삭제하시겠습니까?", "Could not move it to the trash (there may be none here). Delete it permanently instead?"),
    BookmarksTitle => ("북마크", "Bookmarks"),
    BookmarksEmpty => ("북마크가 없습니다", "No bookmarks"),
    FileOpRunning => ("파일 작업 중… {done} / {total}", "Working… {done} / {total}"),
    NoticeCopied => ("{count}개 파일을 복사했습니다", "Copied {count} file(s)"),
    NoticeMoved => ("{count}개 파일을 옮겼습니다", "Moved {count} file(s)"),
    NoticeRenamed => ("이름을 바꿨습니다", "Renamed"),
    NoticeErased => ("{count}개 파일을 완전히 삭제했습니다", "Permanently deleted {count} file(s)"),
    FileOpFailed => ("파일 작업 실패: {reason}", "File operation failed: {reason}"),
    FileOpCancelled => ("파일 작업을 취소했습니다", "File operation cancelled"),
    FileOpBusy => ("다른 파일 작업이 끝나기를 기다리세요", "Wait for the other file operation to finish"),
    RenameArchive => ("압축 안 파일은 이름을 바꿀 수 없습니다", "Files inside an archive cannot be renamed"),
    SentFromArchive => ("압축 안 파일은 복사로 풀어 저장했습니다", "A file inside an archive is extracted as a copy"),
    LibraryUnavailable => ("보관함 {slot}번 폴더를 쓸 수 없습니다", "Library folder {slot} is not usable"),
    TrashUnavailable => ("휴지통으로 보내지 못했습니다", "Could not move it to the trash"),
    BookmarkAdded => ("북마크에 추가했습니다", "Bookmark added"),
    BookmarkRemoved => ("북마크에서 뺐습니다", "Bookmark removed"),
    BookmarkMissing => ("북마크한 파일을 찾을 수 없습니다", "The bookmarked file was not found"),
    BookmarksFull => ("북마크가 가득 찼습니다(최대 {max}개)", "Bookmarks are full (max {max})"),
    BookmarkUnavailable => ("이 사진은 북마크할 수 없습니다", "This picture cannot be bookmarked"),
    BookmarksDamaged => (
        "북마크 파일이 손상되어 비우고 시작했습니다(원본은 .bak으로 보존)",
        "The bookmarks file was damaged, so it was reset (the original is kept as .bak)"
    ),
    EditorNotSet => ("외부 편집기가 등록되지 않았습니다", "No external editor is registered in that slot"),
    EditorFailed => ("편집기를 실행하지 못함: {reason}", "Could not start the editor: {reason}"),
    NoticeCopiedImage => ("이미지를 복사했습니다", "Image copied"),
    NoticeCopiedVisible => ("보이는 화면을 복사했습니다", "Copied as shown"),
    NoticeCopiedFile => ("파일을 복사했습니다", "File copied"),
    NoticeCopiedPath => ("경로를 복사했습니다", "Path copied"),
    ClipboardFailed => ("복사하지 못함: {reason}", "Copy failed: {reason}"),
    NothingToCopy => ("복사할 것이 없습니다", "Nothing to copy"),
    ImageSaved => ("이미지를 저장했습니다", "Image saved"),
    SaveFailed => ("저장하지 못함: {reason}", "Save failed: {reason}"),
    NameEmpty => ("이름을 입력하세요", "Enter a name"),
    NameTooLong => ("이름이 너무 깁니다", "The name is too long"),
    NameSeparator => ("/ 와 \\ 는 이름에 쓸 수 없습니다", "A name cannot contain / or \\"),
    NameDot => ("‘.’ 와 ‘..’ 는 이름이 될 수 없습니다", "‘.’ and ‘..’ are not valid names"),
    NameForbiddenChar => ("쓸 수 없는 문자가 있습니다", "The name has characters that are not allowed"),
    NameReserved => ("운영체제가 예약한 이름입니다", "That name is reserved by the system"),
    NameTrailing => ("이름은 점이나 공백으로 끝날 수 없습니다", "A name cannot end with a dot or a space"),
    ReasonDiskFull => ("저장 공간이 부족함", "Not enough disk space"),
    ReasonAlreadyExists => ("같은 이름이 이미 있음", "A file with that name already exists"),
    ReasonBadName => ("쓸 수 없는 파일 이름", "Invalid file name"),
    ReasonSameFile => ("원본과 같은 파일", "Same as the source file"),
    ReasonSourceChanged => ("작업 중 원본이 바뀜(원본은 그대로 둠)", "The source changed during the operation (left untouched)"),
    ReasonNoTrash => ("휴지통으로 보내지 못함", "Could not move to the trash"),
    ReasonWriteDenied => ("쓸 권한이 없음", "No permission to write"),
    ReasonInfoLost => ("변환에서 정보가 사라져 원본을 남김", "Information was lost in the conversion, so the original was kept"),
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
    MetaFormat => ("형식", "Format"),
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
    AdjustTitle => ("보기 처리", "Display adjustments"),
    AdjustNote => ("보기만 바뀝니다. 파일·섬네일·복사·저장은 원본 그대로입니다.", "Only the view changes. Files, thumbnails, copy and save stay original."),
    AdjInvert => ("색 반전", "Invert colors"),
    AdjGrayscale => ("흑백", "Grayscale"),
    AdjSepia => ("세피아", "Sepia"),
    AdjBrightness => ("밝기", "Brightness"),
    AdjContrast => ("대비", "Contrast"),
    AdjSaturation => ("채도", "Saturation"),
    AdjGamma => ("감마", "Gamma"),
    AdjChannel => ("채널 보기", "Channel"),
    AdjChannelAll => ("전체", "All"),
    AdjChannelR => ("빨강", "Red"),
    AdjChannelG => ("초록", "Green"),
    AdjChannelB => ("파랑", "Blue"),
    AdjUpscale => ("확대 필터", "Zoom filter"),
    AdjUpscaleNearest => ("최근접(픽셀 그대로)", "Nearest (hard pixels)"),
    AdjUpscaleLinear => ("부드럽게", "Smooth"),
    AdjUpscaleSharp => ("부드럽게 + 선명하게", "Smooth + sharpen"),
    AdjSharpen => ("선명도", "Sharpness"),
    AdjAlpha => ("투명한 곳", "Transparency"),
    AdjAlphaBackground => ("배경 그대로", "Show background"),
    AdjAlphaChecker => ("격자", "Checkerboard"),
    AdjAlphaSolid => ("단색", "Solid color"),
    AdjAlphaIgnore => ("알파 무시(불투명으로 보기)", "Ignore alpha (view opaque)"),
    AdjSolidColor => ("단색 색", "Solid color"),
    AdjRemember => ("다음 실행에도 기억(기본 꺼짐)", "Remember next time (off by default)"),
    AdjReset => ("초기화", "Reset"),
    AdjColorTitle => ("색 관리", "Color management"),
    AdjColorMode => ("ICC 프로파일 이미지", "Images with an ICC profile"),
    AdjColorOff => ("변환 안 함", "Do not convert"),
    AdjColorSrgb => ("sRGB로 변환", "Convert to sRGB"),
    AdjColorDisplay => ("모니터 색공간으로 변환", "Convert to the display profile"),
    AdjDisplayProfile => ("모니터 프로파일(ICC 파일)", "Display profile (ICC file)"),
    AdjDisplayChoose => ("파일 선택…", "Choose file…"),
    AdjDisplayClear => ("지우기", "Clear"),
    AdjDisplayOk => ("사용할 수 있는 프로파일입니다", "Profile is usable"),
    AdjDisplayBad => ("쓸 수 없는 파일입니다(RGB 프로파일이 아니거나 읽을 수 없음). sRGB로 바꿉니다", "Not usable (not an RGB profile or unreadable). Converting to sRGB instead"),
    AdjColorRestart => ("색 관리 설정은 다시 시작하면 적용됩니다", "Color management changes apply after restart"),
    StatusAdjusted => ("보기 처리 중", "View adjusted"),
    CmdAlpha => ("투명 처리 바꾸기(배경·격자·단색·알파 무시)", "Cycle transparency (background/checker/solid/ignore alpha)"),
    CmdUpscale => ("확대 필터 바꾸기(최근접·부드럽게·선명하게)", "Cycle zoom filter (nearest/smooth/sharp)"),
    CmdAdjustWindow => ("보기 처리 창", "Display adjustments window"),
    CmdAdjustInvert => ("색 반전(보기만)", "Invert colors (view only)"),
    CmdAdjustGrayscale => ("흑백으로 보기", "View in grayscale"),
    CmdAdjustSepia => ("세피아로 보기", "View in sepia"),
    CmdChannelAll => ("전체 채널 보기", "View all channels"),
    CmdChannelR => ("빨강 채널만 보기", "View red channel only"),
    CmdChannelG => ("초록 채널만 보기", "View green channel only"),
    CmdChannelB => ("파랑 채널만 보기", "View blue channel only"),
    CmdBrightnessUp => ("밝게", "Brighter"),
    CmdBrightnessDown => ("어둡게", "Darker"),
    CmdContrastUp => ("대비 높이기", "More contrast"),
    CmdContrastDown => ("대비 낮추기", "Less contrast"),
    CmdGammaUp => ("감마 올리기(중간 톤 밝게)", "Gamma up (brighter midtones)"),
    CmdGammaDown => ("감마 내리기(중간 톤 어둡게)", "Gamma down (darker midtones)"),
    CmdAdjustReset => ("보기 처리 초기화", "Reset display adjustments"),
    TitleInfo => ("{width}×{height}, {size}", "{width}×{height}, {size}"),
    TitleInfoNoSize => ("{width}×{height}", "{width}×{height}"),
    ZoomPercent => ("{percent}%", "{percent}%"),
    CmdHelp => ("도움말(단축키)", "Help (shortcuts)"),
    PrefsTitle => ("환경 설정", "Preferences"),
    PrefsTabKeys => ("단축키", "Shortcuts"),
    PrefsTabTransfer => ("설정 내보내기·가져오기", "Export / import settings"),
    PrefsSearch => ("명령 검색", "Search commands"),
    PrefsAssign => ("지정", "Set"),
    PrefsAddKey => ("추가", "Add"),
    PrefsTurnOff => ("끔", "Off"),
    PrefsResetOne => ("기본값", "Default"),
    PrefsResetAll => ("모든 단축키를 기본값으로", "Reset all shortcuts to default"),
    PrefsPressKey => ("'{name}'에 쓸 키를 누르세요 (Esc: 취소)", "Press the key for '{name}' (Esc: cancel)"),
    PrefsNoKey => ("없음", "none"),
    PrefsChanged => ("바꿈", "changed"),
    PrefsFixed => ("고정", "fixed"),
    PrefsErrConflict => ("{key}는 이미 '{name}'에서 씁니다", "{key} is already used by '{name}'"),
    PrefsErrReserved => ("{key}는 예약된 키라 쓸 수 없습니다", "{key} is reserved and cannot be used"),
    PrefsErrLocked => ("이 명령의 키는 바꿀 수 없습니다(키오스크 종료)", "The keys of this command cannot be changed (kiosk exit)"),
    PrefsErrTooMany => ("한 명령에는 키를 {n}개까지 지정할 수 있습니다", "A command can have at most {n} keys"),
    PrefsExport => ("설정 내보내기…", "Export settings…"),
    PrefsImport => ("설정 가져오기…", "Import settings…"),
    PrefsIncludeHistory => ("최근 폴더·마지막 본 이미지·창 위치도 포함", "Also include recent folders, last-seen images and window position"),
    PrefsExportTitle => ("설정 내보내기", "Export settings"),
    PrefsImportTitle => ("설정 가져오기", "Import settings"),
    PrefsExported => ("설정을 내보냈습니다", "Settings exported"),
    PrefsImported => ("설정을 가져왔습니다. 프로그램을 다시 시작하면 적용됩니다(이전 설정은 백업해 두었습니다)", "Settings imported. They apply after you restart (the previous settings were backed up)"),
    PrefsImportedNoBackup => ("설정을 가져왔습니다. 프로그램을 다시 시작하면 적용됩니다(이전 설정 파일이 없어 백업하지 않았습니다)", "Settings imported. They apply after you restart (there was no previous settings file to back up)"),
    PrefsExtDropped => ("쓸 수 없는 확장자는 넣지 않았습니다(글자·길이 제한 또는 실행 파일 형식): {list}", "Extensions not added (invalid characters, too long, or executable types): {list}"),
    PrefsImportIgnored => ("무시한 항목: {list}", "Ignored items: {list}"),
    PrefsWhyNoSettings => ("저장된 설정이 아직 없음", "there are no saved settings yet"),
    PrefsWhyOwnUnusable => ("현재 설정 파일을 읽을 수 없음(손상되었거나 다른 버전)", "the current settings file cannot be read (damaged or another version)"),
    PrefsExportFailed => ("내보내지 못했습니다: {why}", "Cannot export: {why}"),
    PrefsImportFailed => ("가져올 수 없습니다: {why}", "Cannot import: {why}"),
    PrefsWhyUnreadable => ("파일을 읽거나 쓸 수 없음", "the file cannot be read or written"),
    PrefsWhyExists => ("같은 이름의 파일이 이미 있음", "a file with that name already exists"),
    PrefsWhyTooLarge => ("파일이 너무 큼", "the file is too large"),
    PrefsWhyFormat => ("꼬리보기 설정 파일이 아님", "not a TailView settings file"),
    PrefsWhyVersion => ("지원하지 않는 버전", "unsupported version"),
    PrefsWhyChecksum => ("파일이 손상됨(검사값 불일치)", "the file is damaged (checksum mismatch)"),
    PrefsWhyContent => ("설정 내용이 올바르지 않음", "the settings content is invalid"),
    PrefsTabGeneral => ("일반", "General"),
    PrefsRememberWindow => ("종료할 때 창 위치를 기억", "Remember the window position on exit"),
    PrefsRenderer => ("렌더러(그리기 방식)", "Renderer (graphics backend)"),
    PrefsRendererAuto => ("자동", "Automatic"),
    PrefsRestartNote => ("다시 시작하면 적용됩니다. 시작하지 못하면 자동으로 되돌려 다시 시도합니다.", "Takes effect after a restart. If it cannot start, the automatic setting is tried instead."),
    PrefsExtExtra => ("추가할 이미지 확장자(쉼표로 구분)", "Extra image extensions (comma separated)"),
    PrefsExtIgnore => ("무시할 확장자(추가·기본보다 우선)", "Extensions to ignore (wins over extra and built-in)"),
    PrefsExtHint => ("폴더와 압축 파일 안에 적용됩니다. 이미지가 아닌 파일은 열 때 '열 수 없음'으로 나옵니다.", "Applies to folders and inside archives. A file that is not an image shows 'Cannot open' when opened."),
    CmdPreferences => ("환경 설정(단축키·설정 내보내기)", "Preferences (shortcuts, export settings)"),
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
        "예기치 않은 오류로 꼬리보기를 종료합니다. 열려 있던 파일은 바뀌지 않았습니다.",
        "TailView hit an unexpected error and will close. Your files were not changed."
    ),
    CmdConvert => ("일괄 변환…", "Batch convert…"),
    CmdConvertClose => ("일괄 변환 닫기", "Close batch convert"),
    CmdSlideshow => ("슬라이드쇼 시작·정지", "Start or stop the slideshow"),
    CmdSlideshowPause => ("슬라이드쇼 일시정지·재개", "Pause or resume the slideshow"),
    CmdSlideshowIntervalUp => ("슬라이드쇼 간격 늘리기", "Slideshow: longer interval"),
    CmdSlideshowIntervalDown => ("슬라이드쇼 간격 줄이기", "Slideshow: shorter interval"),
    CmdSlideshowInterval1 => ("슬라이드쇼 간격 1초", "Slideshow interval: 1 second"),
    CmdSlideshowInterval2 => ("슬라이드쇼 간격 2초", "Slideshow interval: 2 seconds"),
    CmdSlideshowInterval3 => ("슬라이드쇼 간격 3초", "Slideshow interval: 3 seconds"),
    CmdSlideshowInterval4 => ("슬라이드쇼 간격 4초", "Slideshow interval: 4 seconds"),
    CmdSlideshowInterval5 => ("슬라이드쇼 간격 5초", "Slideshow interval: 5 seconds"),
    CmdSlideshowInterval6 => ("슬라이드쇼 간격 6초", "Slideshow interval: 6 seconds"),
    CmdSlideshowInterval7 => ("슬라이드쇼 간격 7초", "Slideshow interval: 7 seconds"),
    CmdSlideshowInterval8 => ("슬라이드쇼 간격 8초", "Slideshow interval: 8 seconds"),
    CmdSlideshowInterval9 => ("슬라이드쇼 간격 9초", "Slideshow interval: 9 seconds"),
    CmdSlideshowLoop => ("슬라이드쇼 반복 켜기·끄기", "Slideshow: repeat on or off"),
    CmdSlideshowOrder => ("슬라이드쇼 순서 바꾸기(순서대로·무작위)", "Slideshow: switch order (sequential or random)"),
    CmdSlideshowProgress => ("슬라이드쇼 진행 막대 켜기·끄기", "Slideshow: progress bar on or off"),
    CmdSlideshowAnimWait => ("슬라이드쇼에서 애니메이션은 한 바퀴 끝나면 넘기기", "Slideshow: wait for one animation loop"),
    CmdKioskQuit => ("키오스크 끝내기(Esc를 2초 누르면 어디서나 됨. macOS는 Cmd+Shift+Q가 로그아웃 키라 Alt+Shift+Q)", "Quit kiosk mode (holding Esc for 2 seconds works everywhere; on macOS use Alt+Shift+Q, since Cmd+Shift+Q is the log-out key)"),
    ShowPlaying => ("슬라이드쇼 재생 중, 간격 {interval}초", "Slideshow playing, interval {interval} s"),
    ShowPaused => ("슬라이드쇼 일시정지, 간격 {interval}초", "Slideshow paused, interval {interval} s"),
    ShowRandom => ("무작위 순서", "random order"),
    ShowNoLoop => ("반복 안 함", "no repeat"),
    ShowSettings => (
        "슬라이드쇼 설정: 간격 {interval}초, {order}, {repeat}, 애니메이션 {anim}, 진행 막대 {bar}",
        "Slideshow settings: interval {interval} s, {order}, {repeat}, animation {anim}, progress bar {bar}"
    ),
    ShowOrderSequential => ("순서대로", "sequential"),
    ShowOrderRandom => ("무작위", "random"),
    ShowRepeatOn => ("반복", "repeat"),
    ShowRepeatOff => ("한 번만", "once"),
    ShowAnimWait => ("한 바퀴 끝나면 넘김", "wait for one loop"),
    ShowAnimInterval => ("간격대로 넘김", "follow the interval"),
    ShowBarOn => ("켜짐", "on"),
    ShowBarOff => ("꺼짐", "off"),
    ShowEnded => ("슬라이드쇼가 끝났습니다", "The slideshow has ended"),
    ShowNoImages => ("슬라이드쇼를 시작할 이미지가 없습니다", "There is no image to start a slideshow with"),
    ShowWebtoon => ("웹툰 모드에서는 슬라이드쇼를 시작할 수 없습니다. 웹툰을 끄고 다시 시도하세요", "A slideshow cannot start in webtoon mode. Turn webtoon off and try again"),
    KioskWaiting => ("보여 줄 이미지를 기다리는 중", "Waiting for images to show"),
    UsageIntervalMissing => ("--interval 뒤에 초를 적어야 합니다(0.1~600)", "--interval needs a number of seconds (0.1 to 600)"),
    UsageIntervalBad => ("--interval 값이 올바르지 않습니다(0.1~600초): {value}", "Invalid --interval value (0.1 to 600 seconds): {value}"),
    UsageRequires => ("{flag}는 --slideshow 또는 --kiosk와 함께 써야 합니다", "{flag} must be used with --slideshow or --kiosk"),
    UsageOptionMissing => ("{flag} 뒤에 값을 적어야 합니다", "{flag} needs a value"),
    UsageOptionBad => ("{flag} 값이 올바르지 않습니다: {value}", "Invalid {flag} value: {value}"),
    UsageOnlyOne => ("{a}와 {b}는 함께 쓸 수 없습니다", "{a} and {b} cannot be used together"),
    UsageKioskPath => ("--kiosk에는 보여 줄 폴더나 파일을 함께 적어야 합니다", "--kiosk needs a folder or file to show"),
    UsageLine => (
        "사용법: tailview [--slideshow] [--kiosk] [--interval <초>] [--random] [--no-loop] [--pos X,Y] [--size W,H] [--renderer auto|metal|dx12|vulkan|gl] [--export-settings <파일>|--import-settings <파일>] [<폴더|파일>]",
        "Usage: tailview [--slideshow] [--kiosk] [--interval <seconds>] [--random] [--no-loop] [--pos X,Y] [--size W,H] [--renderer auto|metal|dx12|vulkan|gl] [--export-settings <file>|--import-settings <file>] [<folder|file>]"
    ),
    ConvertTitle => ("일괄 변환", "Batch convert"),
    ConvertInputs => ("변환할 파일", "Files to convert"),
    ConvertInputList => ("현재 목록 전체 ({count}장)", "Whole current list ({count})"),
    ConvertInputFile => ("현재 파일만", "Current file only"),
    ConvertInputAdded => ("끌어 놓아 더한 파일 {count}개", "{count} dropped file(s) added"),
    ConvertInputClear => ("더한 파일 비우기", "Clear added files"),
    ConvertInputTotal => ("모두 {count}개를 변환합니다", "{count} file(s) will be converted"),
    ConvertInputNone => (
        "변환할 파일이 없습니다. 이미지를 열거나 파일·폴더를 끌어다 놓으세요",
        "Nothing to convert. Open an image or drop files or folders here"
    ),
    ConvertInputTruncated => ("너무 많아 앞의 {max}개만 담았습니다", "Too many files: only the first {max} were taken"),
    ConvertInputProblems => ("쓸 수 없는 입력 {count}개는 뺐습니다", "{count} unusable input(s) were left out"),
    ConvertDropHint => ("파일이나 폴더를 이 창에 끌어다 놓으면 더합니다", "Drop files or folders on this window to add them"),
    ConvertFormat => ("출력 형식", "Output format"),
    ConvertFmtWebp => ("WebP (무손실)", "WebP (lossless)"),
    ConvertFmtGif => ("GIF (정지 한 장)", "GIF (single still)"),
    ConvertQuality => ("JPEG 화질", "JPEG quality"),
    ConvertSize => ("크기", "Size"),
    ConvertSizeKeep => ("원본 크기 그대로", "Keep the original size"),
    ConvertSizeMax => ("긴 변 최대(px)", "Longest side at most (px)"),
    ConvertSizeBox => ("폭 × 높이 안에 맞춤(px)", "Fit inside width × height (px)"),
    ConvertWidth => ("폭", "Width"),
    ConvertHeight => ("높이", "Height"),
    ConvertUpscale => ("작은 이미지도 키움", "Also enlarge small images"),
    ConvertPreset => ("크기 프리셋", "Size preset"),
    ConvertPresetNone => ("(고르지 않음)", "(none)"),
    ConvertPresetName => ("프리셋 이름", "Preset name"),
    ConvertPresetSave => ("지금 크기를 프리셋으로 저장", "Save this size as a preset"),
    ConvertPresetDelete => ("고른 프리셋 지우기", "Delete the chosen preset"),
    ConvertPad => ("사방 여백(px)", "Padding on all sides (px)"),
    ConvertCopyExif => ("EXIF 복사(촬영 위치 포함)", "Copy EXIF (location included)"),
    ConvertOutput => ("저장 위치", "Save to"),
    ConvertOutBeside => ("각 원본 옆", "Next to each original"),
    ConvertOutPick => ("폴더 고르기…", "Choose folder…"),
    ConvertOutBesideClear => ("원본 옆으로", "Next to originals"),
    ConvertOutPickTitle => ("변환한 파일을 저장할 폴더", "Folder for the converted files"),
    ConvertPrefix => ("이름 앞에 붙일 글자", "Text before the name"),
    ConvertSuffix => ("이름 뒤에 붙일 글자", "Text after the name"),
    ConvertOnExists => ("같은 이름이 이미 있으면", "If the name already exists"),
    ConvertSkip => ("건너뜀(기본)", "Skip (default)"),
    ConvertRename => ("새 이름으로 저장(이름 (2))", "Save under a new name (name (2))"),
    ConvertOverwrite => ("덮어씀", "Overwrite"),
    ConvertOverwriteWarn => (
        "덮어쓰면 같은 이름의 기존 파일이 사라집니다. 원본 파일은 어떤 경우에도 덮어쓰지 않습니다.",
        "Overwriting destroys an existing file with the same name. A source file is never overwritten."
    ),
    ConvertDeleteSource => ("변환한 뒤 원본 삭제", "Delete the originals after converting"),
    ConvertDeleteNote => (
        "원본은 완전 삭제하지 않고 휴지통으로 보냅니다. 변환 결과를 다시 읽어 확인한 파일만 보냅니다.",
        "Originals go to the trash, never deleted for good, and only after the converted file is written and checked."
    ),
    ConvertStart => ("변환 시작", "Start"),
    ConvertBack => ("옵션으로 돌아가기", "Back to options"),
    ConvertRunning => ("변환 중… {done} / {total}", "Converting… {done} / {total}"),
    ConvertCancelling => ("취소하는 중… 쓰던 파일을 지웁니다", "Cancelling… removing partial files"),
    ConvertSummary => (
        "변환 {converted}개 · 건너뜀 {skipped}개 · 실패 {failed}개 · 합계 {size}",
        "Converted {converted} · skipped {skipped} · failed {failed} · total {size}"
    ),
    ConvertCancelled => (
        "취소했습니다. 끝나지 않은 {count}개는 변환하지 않았습니다",
        "Cancelled. {count} unfinished file(s) were not converted"
    ),
    ConvertStopped => (
        "같은 오류({reason})가 이어져 멈췄습니다. 남은 {count}개는 시작하지 않았습니다",
        "Stopped after repeated errors ({reason}). {count} remaining file(s) were not started"
    ),
    ConvertTrashed => ("원본 {count}개를 휴지통으로 보냈습니다", "{count} original(s) moved to the trash"),
    ConvertTrashFailed => ("원본 {count}개는 지우지 못해 그대로 남겼습니다", "{count} original(s) could not be deleted and were kept"),
    ConvertDetails => ("건너뜀·실패·알림", "Skipped, failed and notes"),
    ConvertRowSkipped => ("건너뜀: {name} — {reason}", "Skipped: {name} — {reason}"),
    ConvertRowFailed => ("실패: {name} — {reason}", "Failed: {name} — {reason}"),
    ConvertRowNote => ("알림: {name} — {note}", "Note: {name} — {note}"),
    ConvertRowKept => ("원본 남김: {name} — {reason}", "Original kept: {name} — {reason}"),
    ConvertRowMore => ("…외 {count}개", "…and {count} more"),
    ConvertStartFailed => ("변환을 시작하지 못함: {reason}", "Cannot start: {reason}"),
    ConvertBadQuality => ("화질은 1~100이어야 합니다", "Quality must be 1 to 100"),
    ConvertBadSize => ("크기는 1~32768 사이 숫자여야 합니다", "Size must be a number from 1 to 32768"),
    ConvertBadPad => ("여백은 0~32768 사이 숫자여야 합니다", "Padding must be a number from 0 to 32768"),
    ConvertBadPrefix => ("앞에 붙일 글자에 쓸 수 없는 문자가 있습니다", "The prefix has characters that are not allowed"),
    ConvertBadSuffix => ("뒤에 붙일 글자에 쓸 수 없는 문자가 있습니다", "The suffix has characters that are not allowed"),
    ConvertBadPreset => ("프리셋 이름이나 값이 올바르지 않습니다(이름은 겹치면 안 됩니다)", "The preset name or values are not valid (names must be unique)"),
    ConvertTooMany => ("프리셋이 너무 많습니다", "Too many presets"),
    ConvertCloseTitle => ("변환을 취소할까요?", "Cancel the conversion?"),
    ConvertCloseBody => (
        "변환이 아직 돌고 있습니다. 닫으면 변환을 멈추고 쓰던 파일을 지웁니다. 이미 끝난 파일은 남습니다.",
        "A conversion is still running. Closing stops it and removes the partial file. Finished files stay."
    ),
    ConvertKeepRunning => ("계속 변환", "Keep converting"),
    ConvertCancelAndClose => ("취소하고 닫기", "Cancel and close"),
    SkipExists => ("같은 이름이 이미 있음", "A file with that name exists"),
    SkipDuplicateTarget => ("앞선 입력이 같은 출력 이름을 씀", "An earlier input uses the same output name"),
    SkipDuplicateInput => ("같은 입력이 목록에 또 있음", "The same input is listed twice"),
    NoteMetaTarget => ("메타데이터를 복사하지 못함(출력 형식이 EXIF를 담지 못함)", "Metadata not copied (the output format cannot hold EXIF)"),
    NoteMetaSource => ("메타데이터를 복사하지 못함(원본 형식에서 EXIF를 꺼낼 수 없음)", "Metadata not copied (EXIF cannot be read from this source format)"),
    NoteMetaTooLarge => ("메타데이터를 복사하지 못함(EXIF 블록이 너무 큼)", "Metadata not copied (the EXIF block is too large)"),
    NoteMetaMalformed => ("메타데이터를 복사하지 못함(EXIF 블록이 손상됨)", "Metadata not copied (the EXIF block is damaged)"),
    NoteFirstFrame => ("애니메이션의 첫 프레임만 변환함", "Only the first frame was converted"),
    NoteFirstPage => ("여러 쪽({pages}) 중 첫 쪽만 변환함", "Only the first of {pages} pages was converted"),
    NoteAlphaFlattened => ("투명을 배경색 위에 합성함", "Transparency was flattened onto the background color"),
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
        assert_eq!(text(Lang::Ko, MsgKey::AppName), "꼬리보기");
        assert_eq!(text(Lang::En, MsgKey::AppName), "TailView");
    }
}
