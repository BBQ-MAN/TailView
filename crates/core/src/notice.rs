//! 화면에 잠깐 알리는 일(오류 배너와 다른 것): 삭제 취소·실패, 목록이 잘림. 문장은 문구 표에서 온다.

use crate::archive::NameEncoding;
use crate::error::ErrorKind;
use crate::fileops::OpKind;
use crate::i18n::{Lang, MsgKey, text, tr};

/// 알림 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// 확인창을 띄운 뒤 파일이 바뀌어 삭제를 취소했다.
    DeleteChanged,
    /// 휴지통으로 보내지 못했다(영구 삭제로 대신하지 않았다).
    DeleteFailed(ErrorKind),
    /// 폴더가 너무 커서 목록이 일부만이다.
    ListTruncated,
    /// 파일 관리자·새 창 같은 다른 프로그램을 시작하지 못했다.
    LaunchFailed(ErrorKind),
    /// 폴더를 읽지 못해 목록을 만들지 못했다(열린 파일은 그대로 보인다).
    ScanFailed(ErrorKind),
    /// 설정 파일을 저장하지 못했다(경로·원인은 말하지 않는다). 연속 실패에도 한 번만 알린다.
    SettingsSaveFailed,
    /// 압축 이름 문자 부호를 바꿨다(지금 부호를 보여 준다).
    NameEncoding(NameEncoding),
    /// 압축을 열 때 위험한 이름·너무 깊거나 깨진 안쪽 압축 때문에 `n`개 항목을 목록에서 뺐다.
    ArchiveSkipped(usize),
    /// 보던 파일이 폴더에서 사라져 이웃 파일로 옮겼다(감시, M6).
    CurrentFileRemoved,
    /// 감시가 폴더의 변화를 반영했다(추가·삭제 수).
    FolderUpdated {
        added: usize,
        removed: usize,
    },
    /// 다음·이전 폴더(`NextFolder`)로 더 갈 곳이 없다.
    NoMoreFolders,
    /// 같은 폴더에 다음·이전 압축 파일이 없다.
    NoMoreArchives,
    /// 썸네일 디스크 캐시를 지웠다(지운 파일 수).
    ThumbCacheCleared(usize),
    /// 파일 작업(M8)이 끝났다(성공한 파일 수).
    FileOpDone {
        op: OpKind,
        count: usize,
    },
    FileOpFailed(ErrorKind),
    FileOpCancelled,
    /// 다른 파일 작업이 돌고 있다.
    FileOpBusy,
    /// 압축 안 파일은 이름을 못 바꾼다.
    RenameArchive,
    /// 압축 안 파일을 "옮기기" 모드로 보냈지만 복사(풀기)로 처리했다.
    SentFromArchive,
    /// 보관함 `slot`(1부터) 폴더를 쓸 수 없다.
    LibraryUnavailable(usize),
    TrashUnavailable,
    BookmarkAdded,
    BookmarkRemoved,
    BookmarkMissing,
    BookmarksFull,
    BookmarkUnavailable,
    BookmarksDamaged,
    EditorNotSet,
    EditorFailed(ErrorKind),
    ClipboardCopied(ClipKind),
    ClipboardFailed(ErrorKind),
    NothingToCopy,
    /// 클립보드에 이미지가 없다(붙여넣어 열기).
    ClipboardNoImage,
    ImageSaved,
    SaveFailed(ErrorKind),
    /// 슬라이드쇼(M14): 끝에 닿아 멈췄다·시작할 이미지가 없다·웹툰에서는 시작할 수 없다·설정을 바꿨다(바뀐 뒤의 값을 말한다).
    SlideshowEnded,
    SlideshowNoImages,
    SlideshowWebtoon,
    SlideshowSettings(crate::slideshow::SlideshowSettings),
}

/// 복사한 것의 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Image,
    Visible,
    File,
    Path,
}

impl Notice {
    /// 화면용 한 줄.
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::DeleteChanged => text(lang, MsgKey::DeleteChanged).to_owned(),
            Self::DeleteFailed(kind) => tr(
                lang,
                MsgKey::DeleteFailed,
                &[("reason", text(lang, kind.msg_key()))],
            ),
            Self::ListTruncated => text(lang, MsgKey::ListTruncated).to_owned(),
            Self::LaunchFailed(kind) => tr(
                lang,
                MsgKey::LaunchFailed,
                &[("reason", text(lang, kind.msg_key()))],
            ),
            Self::ScanFailed(kind) => tr(
                lang,
                MsgKey::ScanFailed,
                &[("reason", text(lang, kind.msg_key()))],
            ),
            Self::SettingsSaveFailed => text(lang, MsgKey::SettingsSaveFailed).to_owned(),
            Self::NameEncoding(e) => tr(lang, MsgKey::NameEncodingChanged, &[("name", e.label())]),
            Self::ArchiveSkipped(n) => {
                tr(lang, MsgKey::ArchiveSkipped, &[("count", &n.to_string())])
            }
            Self::CurrentFileRemoved => text(lang, MsgKey::NoticeCurrentRemoved).to_owned(),
            Self::FolderUpdated { added, removed } => tr(
                lang,
                MsgKey::NoticeFolderUpdated,
                &[
                    ("added", &added.to_string()),
                    ("removed", &removed.to_string()),
                ],
            ),
            Self::NoMoreFolders => text(lang, MsgKey::NoticeNoMoreFolders).to_owned(),
            Self::NoMoreArchives => text(lang, MsgKey::NoticeNoMoreArchives).to_owned(),
            Self::ThumbCacheCleared(n) => tr(
                lang,
                MsgKey::NoticeThumbCacheCleared,
                &[("count", &n.to_string())],
            ),
            Self::FileOpDone { op, count } => {
                let key = match op {
                    OpKind::Copy => MsgKey::NoticeCopied,
                    OpKind::Move => MsgKey::NoticeMoved,
                    OpKind::Rename => MsgKey::NoticeRenamed,
                    OpKind::Erase => MsgKey::NoticeErased,
                };
                tr(lang, key, &[("count", &count.to_string())])
            }
            Self::FileOpFailed(k) => reason(lang, MsgKey::FileOpFailed, *k),
            Self::FileOpCancelled => text(lang, MsgKey::FileOpCancelled).to_owned(),
            Self::FileOpBusy => text(lang, MsgKey::FileOpBusy).to_owned(),
            Self::RenameArchive => text(lang, MsgKey::RenameArchive).to_owned(),
            Self::SentFromArchive => text(lang, MsgKey::SentFromArchive).to_owned(),
            Self::LibraryUnavailable(n) => tr(
                lang,
                MsgKey::LibraryUnavailable,
                &[("slot", &n.to_string())],
            ),
            Self::TrashUnavailable => text(lang, MsgKey::TrashUnavailable).to_owned(),
            Self::BookmarkAdded => text(lang, MsgKey::BookmarkAdded).to_owned(),
            Self::BookmarkRemoved => text(lang, MsgKey::BookmarkRemoved).to_owned(),
            Self::BookmarkMissing => text(lang, MsgKey::BookmarkMissing).to_owned(),
            Self::BookmarksFull => tr(
                lang,
                MsgKey::BookmarksFull,
                &[("max", &crate::bookmark::MAX_BOOKMARKS.to_string())],
            ),
            Self::BookmarkUnavailable => text(lang, MsgKey::BookmarkUnavailable).to_owned(),
            Self::BookmarksDamaged => text(lang, MsgKey::BookmarksDamaged).to_owned(),
            Self::EditorNotSet => text(lang, MsgKey::EditorNotSet).to_owned(),
            Self::EditorFailed(k) => reason(lang, MsgKey::EditorFailed, *k),
            Self::ClipboardCopied(c) => text(
                lang,
                match c {
                    ClipKind::Image => MsgKey::NoticeCopiedImage,
                    ClipKind::Visible => MsgKey::NoticeCopiedVisible,
                    ClipKind::File => MsgKey::NoticeCopiedFile,
                    ClipKind::Path => MsgKey::NoticeCopiedPath,
                },
            )
            .to_owned(),
            Self::ClipboardFailed(k) => reason(lang, MsgKey::ClipboardFailed, *k),
            Self::NothingToCopy => text(lang, MsgKey::NothingToCopy).to_owned(),
            Self::ClipboardNoImage => text(lang, MsgKey::NoticeClipboardNoImage).to_owned(),
            Self::ImageSaved => text(lang, MsgKey::ImageSaved).to_owned(),
            Self::SaveFailed(k) => reason(lang, MsgKey::SaveFailed, *k),
            Self::SlideshowEnded => text(lang, MsgKey::ShowEnded).to_owned(),
            Self::SlideshowNoImages => text(lang, MsgKey::ShowNoImages).to_owned(),
            Self::SlideshowWebtoon => text(lang, MsgKey::ShowWebtoon).to_owned(),
            Self::SlideshowSettings(s) => {
                let pick =
                    |on: bool, yes: MsgKey, no: MsgKey| text(lang, if on { yes } else { no });
                tr(
                    lang,
                    MsgKey::ShowSettings,
                    &[
                        (
                            "interval",
                            &crate::slideshow::format_secs(s.interval_tenths),
                        ),
                        (
                            "order",
                            pick(
                                s.order == crate::slideshow::Order::Random,
                                MsgKey::ShowOrderRandom,
                                MsgKey::ShowOrderSequential,
                            ),
                        ),
                        (
                            "repeat",
                            pick(s.looping, MsgKey::ShowRepeatOn, MsgKey::ShowRepeatOff),
                        ),
                        (
                            "anim",
                            pick(s.wait_anim, MsgKey::ShowAnimWait, MsgKey::ShowAnimInterval),
                        ),
                        (
                            "bar",
                            pick(s.show_progress, MsgKey::ShowBarOn, MsgKey::ShowBarOff),
                        ),
                    ],
                )
            }
        }
    }
}

fn reason(lang: Lang, key: MsgKey, kind: ErrorKind) -> String {
    tr(lang, key, &[("reason", text(lang, kind.msg_key()))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_notice_has_a_non_empty_sentence_in_both_languages_without_placeholders_left() {
        for n in [
            Notice::DeleteChanged,
            Notice::DeleteFailed(ErrorKind::PermissionDenied),
            Notice::ListTruncated,
            Notice::LaunchFailed(ErrorKind::Io),
            Notice::ScanFailed(ErrorKind::PermissionDenied),
            Notice::SettingsSaveFailed,
            Notice::NameEncoding(NameEncoding::Cp949),
            Notice::ArchiveSkipped(3),
            Notice::CurrentFileRemoved,
            Notice::FolderUpdated {
                added: 2,
                removed: 1,
            },
            Notice::NoMoreFolders,
            Notice::NoMoreArchives,
            Notice::ThumbCacheCleared(7),
        ] {
            for lang in [Lang::Ko, Lang::En] {
                let m = n.message(lang);
                assert!(
                    !m.trim().is_empty() && !m.contains('{'),
                    "{n:?} {lang:?}: {m}"
                );
            }
        }
        assert_eq!(
            Notice::DeleteFailed(ErrorKind::PermissionDenied).message(Lang::Ko),
            "삭제하지 못함: 읽을 권한이 없음"
        );
        assert_eq!(
            Notice::NameEncoding(NameEncoding::Cp949).message(Lang::Ko),
            "압축 이름 문자 부호: CP949"
        );
        assert_eq!(
            Notice::ArchiveSkipped(3).message(Lang::Ko),
            "압축에서 3개 항목을 건너뜀"
        );
        assert_eq!(
            Notice::ArchiveSkipped(1).message(Lang::En),
            "Skipped 1 item(s) in the archive"
        );
        assert_eq!(
            Notice::LaunchFailed(ErrorKind::Io).message(Lang::Ko),
            "다른 프로그램을 시작하지 못함: 읽기 오류"
        );
        assert_eq!(
            Notice::ScanFailed(ErrorKind::PermissionDenied).message(Lang::Ko),
            "폴더를 읽지 못함: 읽을 권한이 없음"
        );
    }

    #[test]
    fn every_file_management_notice_has_a_sentence_in_both_languages() {
        let all = [
            Notice::FileOpDone {
                op: OpKind::Copy,
                count: 2,
            },
            Notice::FileOpDone {
                op: OpKind::Move,
                count: 2,
            },
            Notice::FileOpDone {
                op: OpKind::Rename,
                count: 1,
            },
            Notice::FileOpDone {
                op: OpKind::Erase,
                count: 3,
            },
            Notice::FileOpFailed(ErrorKind::DiskFull),
            Notice::FileOpCancelled,
            Notice::FileOpBusy,
            Notice::RenameArchive,
            Notice::SentFromArchive,
            Notice::LibraryUnavailable(2),
            Notice::TrashUnavailable,
            Notice::BookmarkAdded,
            Notice::BookmarkRemoved,
            Notice::BookmarkMissing,
            Notice::BookmarksFull,
            Notice::BookmarkUnavailable,
            Notice::BookmarksDamaged,
            Notice::EditorNotSet,
            Notice::EditorFailed(ErrorKind::PermissionDenied),
            Notice::ClipboardCopied(ClipKind::Image),
            Notice::ClipboardCopied(ClipKind::Visible),
            Notice::ClipboardCopied(ClipKind::File),
            Notice::ClipboardCopied(ClipKind::Path),
            Notice::ClipboardFailed(ErrorKind::TooLarge),
            Notice::NothingToCopy,
            Notice::ClipboardNoImage,
            Notice::ImageSaved,
            Notice::SaveFailed(ErrorKind::AlreadyExists),
        ];
        for n in all {
            for lang in [Lang::Ko, Lang::En] {
                let m = n.message(lang);
                assert!(
                    !m.trim().is_empty() && !m.contains('{'),
                    "{n:?} {lang:?}: {m}"
                );
            }
        }
        assert_eq!(
            Notice::FileOpDone {
                op: OpKind::Copy,
                count: 2
            }
            .message(Lang::Ko),
            "2개 파일을 복사했습니다"
        );
        assert_eq!(
            Notice::FileOpFailed(ErrorKind::DiskFull).message(Lang::Ko),
            "파일 작업 실패: 저장 공간이 부족함"
        );
    }
}
