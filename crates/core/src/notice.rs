//! 화면에 잠깐 알리는 일(오류 배너와 다른 것): 삭제 취소·실패, 목록이 잘림. 문장은 문구 표에서 온다.

use crate::archive::NameEncoding;
use crate::error::ErrorKind;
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
    FolderUpdated { added: usize, removed: usize },
    /// 다음·이전 폴더(`NextFolder`)로 더 갈 곳이 없다.
    NoMoreFolders,
    /// 같은 폴더에 다음·이전 압축 파일이 없다.
    NoMoreArchives,
    /// 썸네일 디스크 캐시를 지웠다(지운 파일 수).
    ThumbCacheCleared(usize),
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
        }
    }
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
}
