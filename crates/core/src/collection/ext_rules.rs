//! 확장자 규칙(M15 #A9): 사용자가 추가한 이미지 확장자와 무시할 확장자. 무시가 추가·기본 목록보다 우선한다. 폴더 스캔·압축 목록·
//! 끌어 놓기·변환 수집이 모두 `is_image_path`를 지나므로 한 곳(`set_extension_rules`)에서 바꾼다. **프로세스 전역**이라
//! 설정을 읽은 직후와 사용자가 바꿀 때만 부른다. 추가한 확장자가 실제 이미지가 아니면 열 때 평소의 "열 수 없음"이 된다(형식은
//! 내용으로 판별한다).

use std::sync::{OnceLock, RwLock};

/// 목록마다 항목 수 상한.
pub const MAX_RULE_EXTS: usize = 32;
/// 확장자 한 개의 길이 상한(점 제외).
pub const MAX_EXT_LEN: usize = 16;

/// 정규화된 확장자 규칙: 항목은 소문자 ASCII 영숫자 1~16자(점 없음), 중복 없음.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtRules {
    extra: Vec<String>,
    ignore: Vec<String>,
}

/// 이미지 확장자로 추가할 수 없는 실행·스크립트·바로가기·설치 형식(OS 통합 파일의 "열기 방법" 후보에 들어가면 안 된다).
const DENIED_EXTS: &[&str] = &[
    "exe", "com", "bat", "cmd", "scr", "pif", "lnk", "url", "reg", "msi", "msp", "ps1", "psm1",
    "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "dll", "sys", "cpl", "jar", "inf", "scf",
    "app", "command", "sh", "dmg", "pkg", "appx", "gadget",
];

/// 목록 정규화(아래)와 같되, 버려진 항목(못 쓰는 글자·너무 김·개수 초과·실행 형식)도 원문 그대로 돌려준다. `deny`면 실행 형식을 거부.
fn split_exts(text: &str, deny: bool) -> (Vec<String>, Vec<String>) {
    let mut out: Vec<String> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    for raw in text.split([',', ' ', ';', '\t']) {
        let raw = raw.trim();
        let e = raw.trim_start_matches('.').to_ascii_lowercase();
        if e.is_empty() {
            continue;
        }
        let ok = e.len() <= MAX_EXT_LEN
            && e.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && !(deny && DENIED_EXTS.contains(&e.as_str()));
        if !ok || (!out.contains(&e) && out.len() >= MAX_RULE_EXTS) {
            if dropped.len() < MAX_RULE_EXTS {
                dropped.push(raw.to_owned());
            }
        } else if !out.contains(&e) {
            out.push(e);
        }
    }
    (out, dropped)
}

/// 쉼표·공백·세미콜론으로 나뉜 목록을 정규화한다: 앞의 점 제거·소문자·ASCII 영숫자만·길이·개수·중복 제한. 못 쓰는 항목은 버린다.
pub fn normalize_exts(text: &str) -> Vec<String> {
    split_exts(text, false).0
}

impl ExtRules {
    /// 두 목록 문자열에서 만든다(정규화·상한 적용).
    pub fn parse(extra: &str, ignore: &str) -> Self {
        Self::parse_report(extra, ignore).0
    }

    /// `parse`와 같되 버려진 항목(원문)도 돌려준다. 추가 목록에는 실행·스크립트 형식을 넣을 수 없다(무시 목록은 상관없다).
    pub fn parse_report(extra: &str, ignore: &str) -> (Self, Vec<String>) {
        let (extra, mut dropped) = split_exts(extra, true);
        let (ignore, d2) = split_exts(ignore, false);
        dropped.extend(d2);
        (Self { extra, ignore }, dropped)
    }

    pub fn extra(&self) -> &[String] {
        &self.extra
    }

    pub fn ignore(&self) -> &[String] {
        &self.ignore
    }

    /// 쉼표로 이은 글자열(설정 파일·입력 칸).
    pub fn extra_text(&self) -> String {
        self.extra.join(",")
    }

    pub fn ignore_text(&self) -> String {
        self.ignore.join(",")
    }

    /// 이 확장자(점 없음, 대소문자 무시)를 이미지로 보는가. 무시 > 추가 > 기본 목록.
    pub fn accepts(&self, ext: &str) -> bool {
        let e = ext.to_ascii_lowercase();
        if self.ignore.contains(&e) {
            return false;
        }
        super::IMAGE_EXTENSIONS.contains(&e.as_str()) || self.extra.contains(&e)
    }
}

fn global() -> &'static RwLock<ExtRules> {
    static RULES: OnceLock<RwLock<ExtRules>> = OnceLock::new();
    RULES.get_or_init(|| RwLock::new(ExtRules::default()))
}

/// 전역 규칙을 바꾼다.
pub fn set_extension_rules(rules: ExtRules) {
    if let Ok(mut g) = global().write() {
        *g = rules;
    }
}

/// 지금 전역 규칙.
pub fn extension_rules() -> ExtRules {
    global().read().map(|g| g.clone()).unwrap_or_default()
}

/// 전역 규칙으로 판정한다(`is_image_path`가 쓴다). 잠금이 깨졌으면 기본 목록만.
pub(super) fn accepts_global(ext: &str) -> bool {
    match global().read() {
        Ok(g) => g.accepts(ext),
        Err(_) => super::IMAGE_EXTENSIONS
            .iter()
            .any(|x| x.eq_ignore_ascii_case(ext)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collection::{IMAGE_EXTENSIONS, is_image_path};
    use std::path::Path;

    /// 전역 규칙을 바꾸는 시험은 한 번에 하나만 돈다.
    static GLOBAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn lists_are_normalized_and_bounded() {
        assert_eq!(
            normalize_exts(".PNG, Foo;bar baz,,  "),
            ["png", "foo", "bar", "baz"]
        );
        assert_eq!(normalize_exts("a,a,.A"), ["a"]);
        for bad in [
            "a/b",
            "é",
            "a-b",
            "..",
            "a.b",
            &"x".repeat(MAX_EXT_LEN + 1),
            "a\0",
            "😀",
        ] {
            assert!(normalize_exts(bad).is_empty(), "{bad:?}");
        }
        assert_eq!(normalize_exts(&"x".repeat(MAX_EXT_LEN)).len(), 1);
        let many: Vec<String> = (0..1000).map(|i| format!("e{i}")).collect();
        assert_eq!(normalize_exts(&many.join(",")).len(), MAX_RULE_EXTS);
        assert!(normalize_exts(&"a,".repeat(1_000_000)).len() <= 1);
    }

    #[test]
    fn ignore_beats_extra_and_the_builtin_list_and_case_does_not_matter() {
        let r = ExtRules::parse("tvx,png2,jpg", "JPG, tvx2");
        assert!(r.accepts("tvx") && r.accepts("TVX") && r.accepts("png"));
        assert!(!r.accepts("jpg"), "무시가 기본 목록보다 우선");
        assert!(!r.accepts("JPG"));
        assert!(!r.accepts("unknown"));
        let both = ExtRules::parse("same", "same");
        assert!(!both.accepts("same"), "무시가 추가보다 우선");
        // 기본(규칙 없음)은 기본 목록 그대로: 표 전체.
        for e in IMAGE_EXTENSIONS {
            assert!(ExtRules::default().accepts(e), "{e}");
            assert!(ExtRules::default().accepts(&e.to_uppercase()), "{e}");
        }
    }

    #[test]
    fn the_global_rules_drive_is_image_path_for_files_and_archive_entries() {
        // 전역 상태: 다른 시험과 겹치지 않는 확장자만 쓴다(기본 목록의 확장자를 무시하면 병렬로 도는 다른 시험이 흔들린다).
        let _one = GLOBAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(!is_image_path(Path::new("a.zzq1")));
        set_extension_rules(ExtRules::parse("zzq1", "zzq2"));
        assert!(is_image_path(Path::new("a.zzq1")) && is_image_path(Path::new("dir/b.ZZQ1")));
        assert!(is_image_path(Path::new("c.png")));
        assert!(!is_image_path(Path::new("c.zzq2")));
        assert_eq!(extension_rules().extra_text(), "zzq1");
        set_extension_rules(ExtRules::parse("zzq2", "zzq1"));
        assert!(!is_image_path(Path::new("a.zzq1")) && is_image_path(Path::new("c.zzq2")));
        set_extension_rules(ExtRules::default());
        assert!(!is_image_path(Path::new("a.zzq1")) && !is_image_path(Path::new("c.zzq2")));
    }

    #[test]
    fn a_folder_scan_follows_the_rules_and_an_added_extension_that_is_no_image_stays_openable_as_an_error()
     {
        use crate::cancel::CancelToken;
        use crate::collection::{Collection, FolderCollection, ScanOptions};
        let _one = GLOBAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = crate::testutil::TempDir::new();
        dir.write("a.png", &crate::testutil::png(4, 4));
        let fake = dir.write("b.zzq3", b"not an image at all");
        dir.write("c.zzq4", &crate::testutil::png(4, 4));
        let names = |rules: ExtRules| {
            set_extension_rules(rules);
            let c = FolderCollection::scan(
                dir.path(),
                &ScanOptions::default(),
                &CancelToken::default(),
            )
            .expect("스캔");
            set_extension_rules(ExtRules::default());
            let mut v: Vec<String> = c.entries().iter().map(|e| e.display_name.clone()).collect();
            v.sort();
            v
        };
        assert_eq!(names(ExtRules::default()), ["a.png"]);
        assert_eq!(
            names(ExtRules::parse("zzq3,zzq4", "")),
            ["a.png", "b.zzq3", "c.zzq4"]
        );
        assert_eq!(
            names(ExtRules::parse("zzq3,zzq4", "zzq4")),
            ["a.png", "b.zzq3"],
            "무시가 추가보다 우선"
        );
        // 이미지가 아닌 내용은 확장자가 추가돼도 평소의 오류로 끝난다(패닉·빈 화면 없음).
        let bytes = std::fs::read(&fake).expect("읽기");
        assert!(crate::decode::decode(&bytes, &crate::decode::DecodeOptions::default()).is_err());
    }
}
