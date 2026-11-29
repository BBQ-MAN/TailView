//! 폴더 순회(threat-model S4): 링크를 따라가지 않고(`DirEntry::file_type`은 링크를 따르지 않는다), 깊이·항목 수
//! 상한이 있고, 취소할 수 있으며, 읽는 중 사라지거나 권한이 없는 곳은 건너뛴다.

use super::{Collection, Entry, is_image_path};
use crate::cancel::CancelToken;
use crate::error::{ErrorKind, ViewerError};
use crate::source::{FileStamp, is_rejected_path};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// 순회 설정. 기본은 S4 상한(깊이 32, 항목 200,000).
#[derive(Clone, Debug)]
pub struct ScanOptions {
    /// 하위 폴더 포함(#A1).
    pub recursive: bool,
    pub max_depth: usize,
    /// 살펴보는 디렉터리 항목(파일·폴더·그 밖) 수 상한. 작업량의 상한이다.
    pub max_entries: usize,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            recursive: false,
            max_depth: 32,
            max_entries: 200_000,
        }
    }
}

/// 폴더의 이미지 목록. 순서는 정해지지 않았다(`FileList`가 정렬한다).
#[derive(Clone, Debug)]
pub struct FolderCollection {
    dir: PathBuf,
    recursive: bool,
    entries: Vec<Entry>,
    truncated: bool,
    incomplete: bool,
}

impl Collection for FolderCollection {
    fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

impl FolderCollection {
    /// 순회한 폴더(요청한 경로 그대로).
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    /// 하위 폴더를 포함해 순회했는가.
    pub fn recursive(&self) -> bool {
        self.recursive
    }
    /// 깊이·항목 수 상한에 걸려 일부만 담았는가.
    pub fn truncated(&self) -> bool {
        self.truncated
    }
    /// 읽다가 못 읽은 곳이 있었는가(하위 폴더·항목 읽기 실패 등). 그러면 목록에 없다고 "사라졌다"고 볼 수 없다: 다시 훑기
    /// 병합은 이 값이 참이면 없는 파일을 지우지 않는다(일시 오류 한 번에 폴더가 비는 것을 막는다).
    pub fn incomplete(&self) -> bool {
        self.incomplete
    }
    /// 항목을 꺼낸다.
    pub fn into_entries(self) -> Vec<Entry> {
        self.entries
    }

    /// `dir`을 순회한다. 루트를 못 읽으면 오류, 그 아래에서 못 읽는 것은 건너뛴다.
    pub fn scan(dir: &Path, opts: &ScanOptions, cancel: &CancelToken) -> Result<Self, ViewerError> {
        Self::scan_with(dir, opts, cancel, &mut |_| {})
    }

    /// `scan`에 관찰 함수를 단다(비동기 스캔이 쓴다): `visit`는 항목을 살피기 직전에, `found`는 이미지를 하나 담을 때마다
    /// 지금까지 담은 목록과 함께 불린다.
    pub(crate) fn scan_observed(
        dir: &Path,
        opts: &ScanOptions,
        cancel: &CancelToken,
        visit: &mut dyn FnMut(&Path),
        found: &mut dyn FnMut(&[Entry]),
    ) -> Result<Self, ViewerError> {
        Self::scan_inner(dir, opts, cancel, visit, found)
    }

    /// `visit`는 디렉터리 항목을 하나 살펴보기 직전에 불린다(시험이 "읽는 중 삭제"·중간 취소를 결정적으로 만든다).
    fn scan_with(
        dir: &Path,
        opts: &ScanOptions,
        cancel: &CancelToken,
        visit: &mut dyn FnMut(&Path),
    ) -> Result<Self, ViewerError> {
        Self::scan_inner(dir, opts, cancel, visit, &mut |_| {})
    }

    fn scan_inner(
        dir: &Path,
        opts: &ScanOptions,
        cancel: &CancelToken,
        visit: &mut dyn FnMut(&Path),
        found: &mut dyn FnMut(&[Entry]),
    ) -> Result<Self, ViewerError> {
        if is_rejected_path(dir) {
            return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
        }
        cancel.check()?;
        // 이중 방어: 링크를 따라가지 않으므로(`file_type`) 순환은 이미 생기지 않는다. 이 집합은 링크 아닌 순환
        // (디렉터리 하드 링크·바인드 마운트)만 막으며, 이를 만드는 시험 환경이 없어 단독 시험은 없다.
        let mut visited = HashSet::new();
        visited.insert(dir_id(dir)?);
        let mut out = Self {
            dir: dir.to_path_buf(),
            recursive: opts.recursive,
            entries: Vec::new(),
            truncated: false,
            incomplete: false,
        };
        let mut seen = 0usize;
        // 깊이는 스택에 같이 든다(재귀 없음).
        let mut pending = vec![(dir.to_path_buf(), 0usize)];
        let mut first = true;
        while let Some((current, depth)) = pending.pop() {
            let read = match std::fs::read_dir(&current) {
                Ok(r) => r,
                // 루트만 오류다. 하위 폴더는 사라졌거나 권한이 없을 수 있다.
                Err(e) if first => return Err(e.into()),
                Err(_) => {
                    out.incomplete = true;
                    continue;
                }
            };
            first = false;
            for item in read {
                cancel.check()?;
                if seen == opts.max_entries {
                    out.truncated = true;
                    return Ok(out);
                }
                seen += 1;
                let Ok(item) = item else {
                    out.incomplete = true;
                    continue;
                };
                visit(&current.join(item.file_name()));
                let Ok(kind) = item.file_type() else {
                    out.incomplete = true;
                    continue;
                };
                if kind.is_dir() && opts.recursive {
                    let path = item.path();
                    if depth >= opts.max_depth {
                        out.truncated = true;
                    } else {
                        match dir_id(&path) {
                            Ok(id) => {
                                if visited.insert(id) {
                                    pending.push((path, depth + 1));
                                }
                            }
                            // 사라진 폴더는 정상이다. 그 밖의 오류는 못 읽은 것이다.
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                            Err(_) => out.incomplete = true,
                        }
                    }
                } else if kind.is_file() && is_image_path(Path::new(&item.file_name())) {
                    let path = item.path();
                    if is_rejected_path(&path) {
                        continue;
                    }
                    // 목록을 만든 뒤 사라진 파일은 여기서 오류가 나므로 건너뛴다.
                    let meta = match item.metadata() {
                        Ok(m) => m,
                        Err(e) => {
                            out.incomplete |= e.kind() != std::io::ErrorKind::NotFound;
                            continue;
                        }
                    };
                    let stamp = FileStamp {
                        len: meta.len(),
                        mtime: meta.modified().ok(),
                    };
                    out.entries.push(Entry::file(path, stamp));
                    found(&out.entries);
                }
            }
        }
        Ok(out)
    }
}

/// 같은 폴더를 두 번 읽지 않게 하는 신원: Unix는 (장치, inode), 그 밖은 정규 경로.
#[cfg(unix)]
type DirId = (u64, u64);
#[cfg(not(unix))]
type DirId = PathBuf;

#[cfg(unix)]
fn dir_id(path: &Path) -> std::io::Result<DirId> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path)?;
    Ok((m.dev(), m.ino()))
}
#[cfg(not(unix))]
fn dir_id(path: &Path) -> std::io::Result<DirId> {
    std::fs::canonicalize(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn scan(dir: &Path, opts: &ScanOptions) -> Result<FolderCollection, ViewerError> {
        FolderCollection::scan(dir, opts, &CancelToken::default())
    }

    fn names(c: &FolderCollection) -> Vec<String> {
        let mut v: Vec<_> = c.entries().iter().map(|e| e.display_name.clone()).collect();
        v.sort();
        v
    }

    fn recursive() -> ScanOptions {
        ScanOptions {
            recursive: true,
            ..ScanOptions::default()
        }
    }

    fn tree() -> TempDir {
        let d = TempDir::new();
        d.write("a.png", b"12345");
        d.write("B.JPG", b"x");
        d.write("c.txt", b"x");
        d.write("noext", b"x");
        let sub = d.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("d.webp"), b"x").unwrap();
        std::fs::create_dir(d.path().join("dir.png")).unwrap();
        d
    }

    #[test]
    fn lists_only_image_files_of_the_folder_with_stamps() {
        let d = tree();
        let c = scan(d.path(), &ScanOptions::default()).unwrap();
        assert!(!c.incomplete());
        assert_eq!(names(&c), ["B.JPG", "a.png"]);
        assert!(!c.truncated() && !c.recursive());
        let a = c
            .entries()
            .iter()
            .find(|e| e.display_name == "a.png")
            .unwrap();
        assert_eq!(a.stamp.len, 5);
        assert!(a.stamp.mtime.is_some());
        assert_eq!(a.path(), Some(d.path().join("a.png").as_path()));
        assert_eq!(c.dir(), d.path());
    }

    #[test]
    fn the_subfolder_option_includes_subfolders() {
        let d = tree();
        let c = scan(d.path(), &recursive()).unwrap();
        assert_eq!(names(&c), ["B.JPG", "a.png", "d.webp"]);
        assert!(c.recursive());
    }

    #[test]
    fn a_missing_root_a_file_root_and_an_empty_folder() {
        let d = TempDir::new();
        let missing = scan(&d.path().join("nope"), &ScanOptions::default());
        assert_eq!(missing.unwrap_err().kind, ErrorKind::NotFound);
        let file = d.write("a.png", b"x");
        assert!(scan(&file, &ScanOptions::default()).is_err());
        let empty = scan(
            d.path(),
            &ScanOptions {
                recursive: true,
                ..ScanOptions::default()
            },
        );
        assert_eq!(empty.unwrap().entries().len(), 1);
        let e = TempDir::new();
        assert!(
            scan(e.path(), &ScanOptions::default())
                .unwrap()
                .entries()
                .is_empty()
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_never_followed_and_link_cycles_end() {
        use std::os::unix::fs::symlink;
        let d = tree();
        let sub = d.path().join("sub");
        symlink(d.path().join("a.png"), d.path().join("link.png")).unwrap();
        symlink(&sub, d.path().join("dirlink")).unwrap();
        symlink(d.path(), sub.join("up")).unwrap(); // 위로 되돌아가는 순환
        symlink(sub.join("up"), sub.join("up2")).unwrap();
        symlink("self.png", d.path().join("self.png")).unwrap(); // 자기 자신
        let c = scan(d.path(), &recursive()).unwrap();
        assert_eq!(
            names(&c),
            ["B.JPG", "a.png", "d.webp"],
            "링크 항목은 모두 제외"
        );
        assert!(!c.truncated());
        // 링크인 루트도 읽을 수 있다(사용자가 고른 폴더).
        let root_link = TempDir::new();
        let l = root_link.path().join("l");
        symlink(&sub, &l).unwrap();
        assert_eq!(
            names(&scan(&l, &ScanOptions::default()).unwrap()),
            ["d.webp"]
        );
    }

    #[test]
    fn depth_is_limited_and_reported() {
        let d = TempDir::new();
        let mut p = d.path().to_path_buf();
        for level in 0..6 {
            std::fs::write(p.join(format!("l{level}.png")), b"x").unwrap();
            p.push("n");
            std::fs::create_dir(&p).unwrap();
        }
        let opts = ScanOptions {
            recursive: true,
            max_depth: 3,
            ..ScanOptions::default()
        };
        let c = scan(d.path(), &opts).unwrap();
        assert_eq!(names(&c), ["l0.png", "l1.png", "l2.png", "l3.png"]);
        assert!(c.truncated());
        let all = scan(d.path(), &recursive()).unwrap();
        assert_eq!(all.entries().len(), 6);
        assert!(!all.truncated());
        let flat = ScanOptions {
            max_depth: 0,
            ..ScanOptions::default()
        };
        assert_eq!(scan(d.path(), &flat).unwrap().entries().len(), 1);
    }

    #[test]
    fn the_default_limits_are_the_s4_numbers() {
        let o = ScanOptions::default();
        assert_eq!(
            (o.max_depth, o.max_entries, o.recursive),
            (32, 200_000, false)
        );
    }

    #[test]
    fn the_entry_limit_stops_the_scan_and_says_so() {
        let d = TempDir::new();
        for i in 0..10 {
            d.write(&format!("{i}.png"), b"x");
        }
        let low = ScanOptions {
            max_entries: 4,
            ..ScanOptions::default()
        };
        let c = scan(d.path(), &low).unwrap();
        assert!(c.entries().len() <= 4 && c.truncated());
        // 딱 상한만큼이면 넘친 것이 아니다. 상한 + 1부터 잘린다.
        let exact = ScanOptions {
            max_entries: 10,
            ..ScanOptions::default()
        };
        let c = scan(d.path(), &exact).unwrap();
        assert!(c.entries().len() == 10 && !c.truncated());
        // 이미지가 아닌 항목도 작업량으로 센다.
        let junk = TempDir::new();
        for i in 0..10 {
            junk.write(&format!("{i}.txt"), b"x");
        }
        assert!(scan(junk.path(), &low).unwrap().truncated());
    }

    #[test]
    fn a_cancelled_scan_ends_with_cancelled_and_no_partial_list() {
        let d = tree();
        let token = CancelToken::default();
        token.cancel();
        let r = FolderCollection::scan(d.path(), &recursive(), &token);
        assert_eq!(r.unwrap_err().kind, ErrorKind::Cancelled);
        // 중간에 취소: 항목을 두 개 본 뒤.
        let token = CancelToken::default();
        let mut n = 0;
        let r = FolderCollection::scan_with(d.path(), &recursive(), &token, &mut |_| {
            n += 1;
            if n == 2 {
                token.cancel();
            }
        });
        assert_eq!(r.unwrap_err().kind, ErrorKind::Cancelled);
    }

    #[test]
    fn files_and_folders_deleted_while_reading_are_skipped_without_error() {
        let d = tree();
        let sub = d.path().join("sub");
        let doomed = d.path().join("a.png");
        let r = FolderCollection::scan_with(
            d.path(),
            &recursive(),
            &CancelToken::default(),
            &mut |p| {
                // 항목을 보는 순간 지운다: 목록에는 있었지만 정보를 읽으려는 때는 없다.
                if p == doomed {
                    let _ = std::fs::remove_file(p);
                }
                if p == sub {
                    let _ = std::fs::remove_dir_all(p);
                }
            },
        );
        let c = r.unwrap();
        assert_eq!(names(&c), ["B.JPG"]);
        assert!(!c.incomplete(), "읽는 중 사라진 것은 오류가 아니다");
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_folders_are_skipped_and_an_unreadable_root_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let d = tree();
        let sub = d.path().join("sub");
        let set = |m| std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(m)).unwrap();
        set(0o000);
        let readable = std::fs::read_dir(&sub).is_ok(); // 관리자 권한이면 막히지 않는다
        let r = scan(d.path(), &recursive());
        let root_err = scan(&sub, &ScanOptions::default());
        set(0o755);
        let c = r.unwrap();
        if readable {
            return;
        }
        assert!(c.incomplete(), "못 읽은 폴더가 있었다고 알린다(M-2)");
        assert_eq!(
            names(&c),
            ["B.JPG", "a.png"],
            "읽을 수 없는 하위 폴더는 건너뜀"
        );
        assert_eq!(root_err.unwrap_err().kind, ErrorKind::PermissionDenied);
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_names_keep_their_exact_path_and_get_a_display_name() {
        use std::os::unix::ffi::OsStrExt;
        let raw = std::ffi::OsStr::from_bytes(b"\xff\xfe.png");
        let e = Entry::file(
            PathBuf::from("/d").join(raw),
            FileStamp {
                len: 1,
                mtime: None,
            },
        );
        assert_eq!(e.path().map(|p| p.file_name()), Some(Some(raw)));
        assert!(e.display_name.contains('\u{FFFD}') && e.display_name.ends_with(".png"));
    }

    // macOS(APFS)는 UTF-8이 아닌 이름 자체를 만들 수 없어 실제 파일은 Linux에서만 만든다.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_real_non_utf8_file_is_listed_and_readable_by_its_exact_path() {
        use std::os::unix::ffi::OsStrExt;
        let d = TempDir::new();
        let p = d.path().join(std::ffi::OsStr::from_bytes(b"\xff\xfe.png"));
        std::fs::write(&p, b"x").unwrap();
        let c = scan(d.path(), &ScanOptions::default()).unwrap();
        assert_eq!(c.entries().len(), 1);
        assert_eq!(
            c.entries().first().and_then(|e| e.path()),
            Some(p.as_path())
        );
    }

    #[test]
    fn very_long_names_and_deep_paths_do_not_break_the_scan() {
        let d = TempDir::new();
        let long = format!("{}.png", "가".repeat(80)); // 한글 3바이트 × 80 + 확장자 = 244바이트
        d.write(&long, b"x");
        // 경로 한도에 닿을 때까지 중첩한다(닿으면 만들기가 실패해 거기서 멈춘다).
        let mut p = d.path().to_path_buf();
        let mut levels = 0;
        loop {
            p.push("n".repeat(200));
            if std::fs::create_dir(&p).is_err() || levels == 30 {
                break;
            }
            levels += 1;
            let _ = std::fs::write(p.join("x.png"), b"x");
        }
        let c = scan(d.path(), &recursive()).unwrap();
        assert!(c.entries().iter().any(|e| e.display_name == long));
        assert!(c.entries().len() >= 2);
    }
}
