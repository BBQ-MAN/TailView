//! `tailview-cli os-integration print|plist`(M15 #N3): 파일 연결·우클릭 메뉴 **생성물만** 만든다. 레지스트리·LaunchServices·설치
//! 위치는 건드리지 않고 `--out` 폴더에 파일만 쓴다(적용은 사람이 하고, 절차는 docs/checklists/device-checklist.md M15). 이미 있는
//! 파일은 `--overwrite` 없이는 하나도 건드리지 않는다(모두 확인한 뒤 쓴다). 출력에는 고정된 파일 이름만 쓴다.

use crate::args::{OsArgs, OsPlatform};
use crate::{EXIT_OK, EXIT_PARTIAL, EXIT_USAGE};
use std::io::Write;
use std::path::PathBuf;
use tailview_core::os_integration as oi;
use tailview_core::{ExtRules, Lang};

/// `exts`는 설치·plist가 쓰는 확장자, `removal`은 제거 파일이 지울 확장자(기본 표 전체 + 사용자 추가: 무시 목록이 나중에 바뀌어도 설치한 키가 남지 않는다).
fn plan(
    o: &OsArgs,
    exts: &[String],
    removal: &[String],
) -> Result<Vec<(PathBuf, Vec<u8>)>, oi::IntegrationError> {
    Ok(match o.platform {
        Some(OsPlatform::Windows) => {
            let exe = o.exe.as_deref().unwrap_or_default();
            vec![
                (
                    PathBuf::from("tailview-install.reg"),
                    oi::reg_file_bytes(&oi::windows_install_reg(exe, exts)?),
                ),
                (
                    PathBuf::from("tailview-uninstall.reg"),
                    oi::reg_file_bytes(&oi::windows_uninstall_reg(removal)?),
                ),
            ]
        }
        _ => {
            let mut files = vec![(
                PathBuf::from("Info.plist"),
                oi::macos_info_plist(&o.bundle_id, &o.version, exts)?.into_bytes(),
            )];
            for (rel, content) in oi::macos_quick_action(&o.bundle_id)? {
                files.push((
                    PathBuf::from("tailview-convert.workflow").join(rel),
                    content.into_bytes(),
                ));
            }
            files
        }
    })
}

/// 실행. 0 성공, 1 쓰기 실패·이미 있음, 2 값이 올바르지 않음(경로·id·버전).
pub fn run(o: &OsArgs, lang: Lang, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let say = |ko: &str, en: &str| match lang {
        Lang::Ko => ko.to_owned(),
        Lang::En => en.to_owned(),
    };
    let (rules, dropped) = ExtRules::parse_report(&o.extra_ext, &o.ignore_ext);
    let exts = oi::supported_extensions(&rules);
    if !dropped.is_empty() {
        // 버린 항목은 조용히 사라지지 않게 알린다(실행 파일 형식·못 쓰는 글자·길이).
        let list: Vec<String> = dropped
            .iter()
            .map(|d| d.escape_debug().to_string())
            .collect();
        let _ = writeln!(
            err,
            "{}",
            say(
                &format!(
                    "tailview-cli: 쓸 수 없는 확장자를 뺐습니다: {}",
                    list.join(", ")
                ),
                &format!(
                    "tailview-cli: left out unusable extensions: {}",
                    list.join(", ")
                )
            )
        );
    }
    if o.plist_only {
        return match oi::macos_info_plist(&o.bundle_id, &o.version, &exts) {
            Ok(p) => {
                let _ = out.write_all(p.as_bytes());
                EXIT_OK
            }
            Err(_) => {
                let _ = writeln!(
                    err,
                    "{}",
                    say(
                        "tailview-cli: 번들 id 또는 버전이 올바르지 않습니다",
                        "tailview-cli: invalid bundle id or version"
                    )
                );
                EXIT_USAGE
            }
        };
    }
    let (Some(dir), Ok(files)) = (
        o.out.as_ref(),
        plan(o, &exts, &oi::removal_extensions(&rules)),
    ) else {
        let _ = writeln!(
            err,
            "{}",
            say(
                "tailview-cli: 실행 파일 경로·번들 id·확장자가 올바르지 않습니다(C:\\폴더\\이름.exe 꼴, 따옴표·% 없음)",
                "tailview-cli: invalid executable path, bundle id or extension (expected C:\\folder\\name.exe without quotes or %)"
            )
        );
        return EXIT_USAGE;
    };
    // 하나라도 이미 있으면 아무것도 쓰지 않는다.
    if !o.overwrite
        && files
            .iter()
            .any(|(rel, _)| std::fs::symlink_metadata(dir.join(rel)).is_ok())
    {
        let _ = writeln!(
            err,
            "{}",
            say(
                "tailview-cli: 같은 이름의 파일이 이미 있습니다(--overwrite로 덮어쓸 수 있음)",
                "tailview-cli: a file already exists (use --overwrite to replace)"
            )
        );
        return EXIT_PARTIAL;
    }
    for (rel, bytes) in &files {
        let path = dir.join(rel);
        let made = path
            .parent()
            .is_none_or(|p| std::fs::create_dir_all(p).is_ok())
            && tailview_core::write_new_file(&path, bytes, o.overwrite).is_ok();
        if !made {
            let _ = writeln!(
                err,
                "{}",
                say(
                    "tailview-cli: 파일을 쓰지 못했습니다",
                    "tailview-cli: cannot write a file"
                )
            );
            return EXIT_PARTIAL;
        }
        let _ = writeln!(out, "{}", rel.display());
    }
    let _ = writeln!(
        out,
        "{}",
        say(
            "생성물만 만들었습니다. 시스템에는 아무것도 등록하지 않았습니다.",
            "Files only. Nothing was registered with the system."
        )
    );
    EXIT_OK
}

#[cfg(test)]
#[path = "tests_os.rs"]
mod tests;
