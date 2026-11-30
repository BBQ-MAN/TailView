//! OS 통합 생성물(M15 #N3): Windows `.reg` 설치·제거 파일, macOS `Info.plist`(문서 유형)와 "변환" Quick Action. **순수 문자열
//! 생성**이다: 레지스트리·LaunchServices·파일 시스템을 건드리지 않는다(쓰기는 호출자). 확장자는 디코더 지원 표(`IMAGE_EXTENSIONS`)와
//! 사용자 확장자 규칙에서 온다. 사용자가 적은 값(실행 파일 경로·번들 id·버전)은 모두 검증하고, 모양이 틀리면 만들지 않는다(주입 거부).
//!
//! Windows 방침: 사용자별(HKCU)만, **기본 연결을 덮어쓰지 않는다** — 열기 방법 후보(`OpenWithProgids`)와 기능 등록(기본 앱 목록)만
//! 넣고, 우클릭 항목은 `SystemFileAssociations`에 둔다. 제거 파일은 설치 파일이 만든 키·값만 정확히 지운다.

use crate::collection::{ExtRules, IMAGE_EXTENSIONS};

const PROG_ID: &str = "tailview.image";
const APP_KEY: &str = r"Software\tailview";
const CLASSES: &str = r"HKEY_CURRENT_USER\Software\Classes";
const VERB_OPEN: &str = "tailview.open";
const VERB_CONVERT: &str = "tailview.convert";
const MAX_EXE_LEN: usize = 240;

/// 생성물을 만들 수 없는 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegrationError {
    /// 실행 파일 경로가 `C:\…\이름.exe` 꼴의 절대 경로가 아니거나 위험한 글자를 포함한다.
    BadExe,
    BadBundleId,
    BadVersion,
}

/// 지원 확장자: 디코더 지원 표 + 사용자 추가 − 사용자 무시(표 순서, 추가분은 뒤).
pub fn supported_extensions(rules: &ExtRules) -> Vec<String> {
    IMAGE_EXTENSIONS
        .iter()
        .map(|e| (*e).to_owned())
        .chain(rules.extra().iter().cloned())
        .filter(|e| !rules.ignore().contains(e))
        .fold(Vec::new(), |mut v, e| {
            if !v.contains(&e) {
                v.push(e);
            }
            v
        })
}

/// 제거 파일이 지울 확장자: 기본 표 전체 + 사용자 추가 목록(무시 목록은 적용하지 않는다). 설치 때 쓴 목록은 항상 이 안에 든다
/// (무시 목록이 나중에 바뀌어도 설치한 키가 남지 않는다). 추가 목록은 설치 때와 같은 값을 줘야 한다.
pub fn removal_extensions(rules: &ExtRules) -> Vec<String> {
    supported_extensions(&ExtRules::parse(&rules.extra_text(), ""))
        .into_iter()
        .chain(IMAGE_EXTENSIONS.iter().map(|e| (*e).to_owned()))
        .fold(Vec::new(), |mut v, e| {
            if !v.contains(&e) {
                v.push(e);
            }
            v
        })
}

/// 제어 문자, 방향 바꿈, 제로폭·줄/문단 구분 글자(이름·경로 위장에 쓰인다).
pub(crate) fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00ad}'
                | '\u{061c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
        )
}

const DEVICE_NAMES: &[&str] = &["con", "prn", "aux", "nul"];

/// Windows 예약 장치 이름(확장자가 붙어도 장치): CON·PRN·AUX·NUL·COM1~9·LPT1~9.
fn is_device_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    DEVICE_NAMES.contains(&stem.as_str())
        || ((stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.len() == 4
            && stem.ends_with(|c: char| ('1'..='9').contains(&c)))
}

/// `C:\폴더\이름.exe`만 받는다(드라이브 글자·역슬래시·`.exe`·`..` 없음·제어·방향 바꿈·제로폭 글자 없음·`"`·`%`·`/`·`<>|*?:` 없음,
/// 구간 끝 공백·점 없음, 장치 이름 없음, 길이 상한).
pub fn validate_windows_exe(exe: &str) -> Result<(), IntegrationError> {
    let b = exe.as_bytes();
    let drive = matches!(b, [d, b':', b'\\', ..] if d.is_ascii_alphabetic());
    // 드라이브 글자 뒤의 `:`(NTFS 대체 스트림)도 거부한다.
    let rest = exe.get(2..).unwrap_or_default();
    let bad_char = exe
        .chars()
        .any(|c| unsafe_char(c) || matches!(c, '"' | '%' | '/' | '<' | '>' | '|' | '*' | '?'))
        || rest.contains(':');
    let bad_segment = exe
        .get(3..)
        .unwrap_or_default()
        .split('\\')
        .any(|s| s.is_empty() || s.ends_with(['.', ' ']) || is_device_name(s));
    let ends = exe.len() > 7 && exe.to_ascii_lowercase().ends_with(".exe");
    if drive && !bad_char && !bad_segment && ends && exe.len() <= MAX_EXE_LEN {
        Ok(())
    } else {
        Err(IntegrationError::BadExe)
    }
}

fn reg_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn ext_ok(e: &str) -> bool {
    !e.is_empty()
        && e.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// Windows 설치 `.reg`(HKCU 전용, 기본 연결을 바꾸지 않는다). `exe`는 `tailview.exe` 경로.
pub fn windows_install_reg(exe: &str, exts: &[String]) -> Result<String, IntegrationError> {
    validate_windows_exe(exe)?;
    if !exts.iter().all(|e| ext_ok(e)) {
        return Err(IntegrationError::BadExe);
    }
    let q = reg_str(exe);
    let mut o = String::from("Windows Registry Editor Version 5.00\n");
    let mut key = |k: &str, values: &[(&str, String)]| {
        o.push_str(&format!("\n[{k}]\n"));
        for (name, v) in values {
            let n = if name.is_empty() {
                "@".to_owned()
            } else {
                format!("\"{name}\"")
            };
            o.push_str(&format!("{n}={v}\n"));
        }
    };
    let s = |v: &str| format!("\"{}\"", reg_str(v));
    let cmd = |args: &str| format!("\"\\\"{q}\\\" {args}\"");
    key(
        &format!(r"{CLASSES}\{PROG_ID}"),
        &[("", s("꼬리보기 이미지"))],
    );
    key(
        &format!(r"{CLASSES}\{PROG_ID}\shell\open"),
        &[("", s("꼬리보기로 열기"))],
    );
    key(
        &format!(r"{CLASSES}\{PROG_ID}\shell\open\command"),
        &[("", cmd("\\\"%1\\\""))],
    );
    key(
        &format!(r"HKEY_CURRENT_USER\{APP_KEY}\Capabilities"),
        &[
            ("ApplicationName", s("꼬리보기")),
            ("ApplicationDescription", s("꼬리보기 이미지 뷰어")),
        ],
    );
    let assoc: Vec<(String, String)> = exts.iter().map(|e| (format!(".{e}"), s(PROG_ID))).collect();
    let assoc: Vec<(&str, String)> = assoc.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
    key(
        &format!(r"HKEY_CURRENT_USER\{APP_KEY}\Capabilities\FileAssociations"),
        &assoc,
    );
    key(
        r"HKEY_CURRENT_USER\Software\RegisteredApplications",
        &[("tailview", s(&format!(r"{APP_KEY}\Capabilities")))],
    );
    for e in exts {
        key(
            &format!(r"{CLASSES}\.{e}\OpenWithProgids"),
            &[(PROG_ID, "hex(0):".to_owned())],
        );
        let verbs = format!(r"{CLASSES}\SystemFileAssociations\.{e}\shell");
        key(
            &format!(r"{verbs}\{VERB_OPEN}"),
            &[("", s("꼬리보기로 열기"))],
        );
        key(
            &format!(r"{verbs}\{VERB_OPEN}\command"),
            &[("", cmd("\\\"%1\\\""))],
        );
        key(
            &format!(r"{verbs}\{VERB_CONVERT}"),
            &[("", s("꼬리보기로 변환…"))],
        );
        key(
            &format!(r"{verbs}\{VERB_CONVERT}\command"),
            &[("", cmd("--convert \\\"%1\\\""))],
        );
    }
    Ok(o)
}

/// 제거 `.reg`: `windows_install_reg`가 만든 키·값만 지운다(공유 키 `OpenWithProgids`는 우리 값만).
pub fn windows_uninstall_reg(exts: &[String]) -> Result<String, IntegrationError> {
    if !exts.iter().all(|e| ext_ok(e)) {
        return Err(IntegrationError::BadExe);
    }
    let mut o = String::from("Windows Registry Editor Version 5.00\n");
    o.push_str(&format!("\n[-{CLASSES}\\{PROG_ID}]\n"));
    o.push_str(&format!(
        "\n[-HKEY_CURRENT_USER\\{APP_KEY}\\Capabilities]\n"
    ));
    o.push_str("\n[HKEY_CURRENT_USER\\Software\\RegisteredApplications]\n\"tailview\"=-\n");
    for e in exts {
        o.push_str(&format!(
            "\n[{CLASSES}\\.{e}\\OpenWithProgids]\n\"{PROG_ID}\"=-\n"
        ));
        let verbs = format!("{CLASSES}\\SystemFileAssociations\\.{e}\\shell");
        o.push_str(&format!("\n[-{verbs}\\{VERB_OPEN}]\n"));
        o.push_str(&format!("\n[-{verbs}\\{VERB_CONVERT}]\n"));
    }
    Ok(o)
}

/// `.reg` 파일 바이트: UTF-16LE + BOM + CRLF(비 ASCII 글자가 있어도 레지스트리 편집기가 읽는 형식).
pub fn reg_file_bytes(text: &str) -> Vec<u8> {
    let crlf = text.replace('\n', "\r\n");
    let mut out = vec![0xff, 0xfe];
    for u in crlf.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn bundle_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.split('.').count() >= 2
        && id
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

fn version_ok(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 32
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'+')
}

/// 번들 `Info.plist`: 기존 키 + 최소 시스템 버전·고해상도 + 문서 유형(`exts`, 기본 앱 순위는 Alternate: 기존 연결을 가로채지 않는다).
pub fn macos_info_plist(
    bundle_id: &str,
    version: &str,
    exts: &[String],
) -> Result<String, IntegrationError> {
    if !bundle_id_ok(bundle_id) {
        return Err(IntegrationError::BadBundleId);
    }
    if !version_ok(version) {
        return Err(IntegrationError::BadVersion);
    }
    if !exts.iter().all(|e| ext_ok(e)) {
        return Err(IntegrationError::BadExe);
    }
    let ext_items: String = exts
        .iter()
        .map(|e| format!("\t\t\t\t<string>{e}</string>\n"))
        .collect();
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
\t<key>CFBundleName</key><string>TailView</string>\n\
\t<key>CFBundleDisplayName</key><string>꼬리보기</string>\n\
\t<key>CFBundleIdentifier</key><string>{id}</string>\n\
\t<key>CFBundleExecutable</key><string>tailview</string>\n\
\t<key>CFBundleIconFile</key><string>icon</string>\n\
\t<key>CFBundlePackageType</key><string>APPL</string>\n\
\t<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>\n\
\t<key>CFBundleShortVersionString</key><string>{v}</string>\n\
\t<key>CFBundleVersion</key><string>{v}</string>\n\
\t<key>LSMinimumSystemVersion</key><string>{MIN_MACOS}</string>\n\
\t<key>NSHighResolutionCapable</key><true/>\n\
\t<key>CFBundleDocumentTypes</key>\n\t<array>\n\t\t<dict>\n\
\t\t\t<key>CFBundleTypeName</key><string>Image</string>\n\
\t\t\t<key>CFBundleTypeRole</key><string>Viewer</string>\n\
\t\t\t<key>LSHandlerRank</key><string>Alternate</string>\n\
\t\t\t<key>CFBundleTypeExtensions</key>\n\t\t\t<array>\n{ext_items}\t\t\t</array>\n\
\t\t</dict>\n\t</array>\n</dict>\n</plist>\n",
        id = xml(bundle_id),
        v = xml(version),
    ))
}

/// 최소 macOS 버전(잠정, D-236).
pub const MIN_MACOS: &str = "11.0";

/// "꼬리보기로 변환…" Quick Action(`.workflow`) 파일들: `(번들 안 상대 경로, 내용)`. **고정 템플릿**이고 파일 경로는 들어가지 않는다:
/// 선택한 파일은 실행 때 셸 인자(`"$@"`)로만 넘어가며, 앱은 번들 id로 찾는다(`open -b`).
pub fn macos_quick_action(bundle_id: &str) -> Result<Vec<(String, String)>, IntegrationError> {
    if !bundle_id_ok(bundle_id) {
        return Err(IntegrationError::BadBundleId);
    }
    let script = format!("/usr/bin/open -b {bundle_id} --args --convert -- \"$@\"");
    let info = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>NSServices</key>\n\t<array>\n\t\t<dict>\n\t\t\t<key>NSMenuItem</key>\n\t\t\t<dict><key>default</key><string>꼬리보기로 변환…</string></dict>\n\t\t\t<key>NSMessage</key><string>runWorkflowAsService</string>\n\t\t\t<key>NSRequiredContext</key>\n\t\t\t<dict><key>NSApplicationIdentifier</key><string>com.apple.finder</string></dict>\n\t\t\t<key>NSSendFileTypes</key>\n\t\t\t<array><string>public.image</string></array>\n\t\t</dict>\n\t</array>\n</dict>\n</plist>\n".to_owned();
    let wflow = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>AMApplicationBuild</key><string>523</string>\n\t<key>AMApplicationVersion</key><string>2.10</string>\n\t<key>AMDocumentVersion</key><string>2</string>\n\t<key>actions</key>\n\t<array>\n\t\t<dict>\n\t\t\t<key>action</key>\n\t\t\t<dict>\n\t\t\t\t<key>AMActionVersion</key><string>2.0.3</string>\n\t\t\t\t<key>AMApplication</key><array><string>Automator</string></array>\n\t\t\t\t<key>AMBundleIdentifier</key><string>com.apple.RunShellScript</string>\n\t\t\t\t<key>ActionBundlePath</key><string>/System/Library/Automator/Run Shell Script.action</string>\n\t\t\t\t<key>ActionName</key><string>Run Shell Script</string>\n\t\t\t\t<key>ActionParameters</key>\n\t\t\t\t<dict>\n\t\t\t\t\t<key>COMMAND_STRING</key><string>{script}</string>\n\t\t\t\t\t<key>inputMethod</key><integer>1</integer>\n\t\t\t\t\t<key>shell</key><string>/bin/zsh</string>\n\t\t\t\t</dict>\n\t\t\t\t<key>BundleIdentifier</key><string>com.apple.RunShellScript</string>\n\t\t\t\t<key>Class Name</key><string>RunShellScriptAction</string>\n\t\t\t</dict>\n\t\t</dict>\n\t</array>\n\t<key>workflowMetaData</key>\n\t<dict>\n\t\t<key>serviceInputTypeIdentifier</key><string>com.apple.Automator.fileSystemObject.image</string>\n\t\t<key>serviceApplicationBundleID</key><string>com.apple.finder</string>\n\t\t<key>workflowTypeIdentifier</key><string>com.apple.Automator.servicesMenu</string>\n\t</dict>\n</dict>\n</plist>\n",
        script = xml(&script)
    );
    Ok(vec![
        ("Contents/Info.plist".to_owned(), info),
        ("Contents/document.wflow".to_owned(), wflow),
    ])
}

#[cfg(test)]
#[path = "os_integration_tests.rs"]
mod tests;
