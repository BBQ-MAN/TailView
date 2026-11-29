//! 이미지 소스와 바이트 읽기(threat-model S3). 파일은 한 번 열고 그 핸들에서 검사·읽는다.

use crate::archive::{Archive, ReadCtx, resolve_entry};
use crate::cancel::CancelToken;
use crate::collection::{NaturalKey, is_image_path};
use crate::error::{ErrorKind, ViewerError};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// 이미지가 어디서 오는가. 경로는 `PathBuf`(UTF-8 가정 금지).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SourceId {
    File {
        path: PathBuf,
    },
    /// 압축 항목(M4부터). 항목 이름은 원래 바이트로 보존하고, `index`는 압축 안 표의 위치라 이름 부호를 바꿔도
    /// 키가 그대로다. 압축 안의 압축(1단계)이면 `index`·`raw_name`은 바깥 압축의 중첩 압축 항목이고 `inner`가
    /// 그 안의 이미지다.
    ArchiveEntry {
        archive: PathBuf,
        index: u32,
        raw_name: Vec<u8>,
        inner: Option<Box<InnerEntry>>,
    },
    Memory {
        id: u64,
        label: String,
    },
}

/// 중첩 압축 안의 항목.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InnerEntry {
    pub index: u32,
    pub raw_name: Vec<u8>,
}

/// 캐시 키에 들어가는 파일 지문. 파일이 바뀌면 키가 바뀐다.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileStamp {
    pub len: u64,
    pub mtime: Option<SystemTime>,
}

/// 읽을 바이트의 출처: 열린 파일, 또는 압축 안의 항목(요청 때 메모리로 푼다).
#[derive(Debug)]
enum Backing {
    File(File),
    Archive {
        archive: Arc<Archive>,
        index: u32,
        ctx: ReadCtx,
    },
}

/// 검사를 통과한 열린 소스 한 개(파일 또는 압축 항목).
#[derive(Debug)]
pub struct OpenSource {
    backing: Backing,
    pub stamp: FileStamp,
}

fn too_large() -> ViewerError {
    ViewerError::new(ErrorKind::FileTooLarge, "length")
}

fn no_memory() -> ViewerError {
    ViewerError::new(ErrorKind::OutOfMemory, "file buffer")
}

impl OpenSource {
    /// 읽을 바이트 수(예약량 계산용). 압축 항목은 선언된 풀린 크기.
    pub fn len(&self) -> u64 {
        self.stamp.len
    }

    /// 빈 파일인가.
    pub fn is_empty(&self) -> bool {
        self.stamp.len == 0
    }

    /// 압축 쪽(`archive` 모듈)이 파일 핸들을 얻는다. 압축 항목이면 `Internal`(압축 파일 자체는 항상 `File` 소스다).
    pub(crate) fn into_file(self) -> Result<File, ViewerError> {
        match self.backing {
            Backing::File(f) => Ok(f),
            Backing::Archive { .. } => Err(ViewerError::new(
                ErrorKind::Internal,
                "archive entry is not a file",
            )),
        }
    }

    /// 검사한 크기만큼만 읽는다(`take`). 큰 버퍼는 `try_reserve_exact`.
    pub fn read_all(self) -> Result<Vec<u8>, ViewerError> {
        match self.backing {
            Backing::File(file) => {
                let n = usize::try_from(self.stamp.len).map_err(|_| too_large())?;
                let mut buf = Vec::new();
                buf.try_reserve_exact(n).map_err(|_| no_memory())?;
                file.take(self.stamp.len).read_to_end(&mut buf)?;
                Ok(buf)
            }
            Backing::Archive {
                archive,
                index,
                ctx,
            } => archive.read_entry(index, None, &ctx),
        }
    }

    /// 앞쪽 최대 `max` 바이트(파일이 더 짧으면 전부)만 읽는다. 머리만 보고 예약량을 정할 때 쓴다.
    pub fn read_prefix(&mut self, max: usize) -> Result<Vec<u8>, ViewerError> {
        match &self.backing {
            Backing::File(file) => {
                let n = usize::try_from(self.stamp.len).map_or(max, |len| len.min(max));
                let mut buf = Vec::new();
                buf.try_reserve_exact(n).map_err(|_| no_memory())?;
                file.take(n as u64).read_to_end(&mut buf)?;
                Ok(buf)
            }
            Backing::Archive {
                archive,
                index,
                ctx,
            } => archive.read_entry(*index, Some(max), ctx),
        }
    }

    /// 파일 소스의 `offset`부터 최대 `len` 바이트(끝을 넘으면 짧게). 메타데이터 순회기가 필요한 구간만 읽는다(M7).
    /// 압축 항목은 구간 읽기를 지원하지 않아 `Internal`이다(`read_prefix`로 앞쪽을 읽는다).
    pub fn read_range(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, ViewerError> {
        let Backing::File(file) = &self.backing else {
            return Err(ViewerError::new(ErrorKind::Internal, "not a file"));
        };
        let left = self.stamp.len.saturating_sub(offset);
        let n = usize::try_from(left)
            .map_or(len, |l| l.min(len))
            .min(MAX_RANGE_BYTES);
        let mut buf = Vec::new();
        buf.try_reserve_exact(n).map_err(|_| no_memory())?;
        let mut f = file;
        f.seek(SeekFrom::Start(offset))?;
        f.take(n as u64).read_to_end(&mut buf)?;
        Ok(buf)
    }

    /// 파일 핸들로 열린 소스인가(구간 읽기가 되는가).
    pub fn is_file(&self) -> bool {
        matches!(self.backing, Backing::File(_))
    }

    /// `read_prefix`로 읽은 `head`에 이어 나머지를 읽어 전체(검사한 크기까지)를 돌려준다.
    pub fn read_rest(self, mut head: Vec<u8>) -> Result<Vec<u8>, ViewerError> {
        match self.backing {
            Backing::File(file) => {
                let left = self.stamp.len.saturating_sub(head.len() as u64);
                let extra = usize::try_from(left).map_err(|_| too_large())?;
                head.try_reserve_exact(extra).map_err(|_| no_memory())?;
                file.take(left).read_to_end(&mut head)?;
                Ok(head)
            }
            // 압축 항목은 앞부분을 이어 붙이지 않고 한 번에 전부 푼다(솔리드는 캐시에서 나온다).
            Backing::Archive {
                archive,
                index,
                ctx,
            } => archive.read_entry(index, None, &ctx),
        }
    }
}

/// 상한을 지키며 바이트만 꺼낸다.
#[derive(Clone, Copy, Debug, Default)]
pub struct SourceReader;

/// Windows 장치 이름(CON, NUL, COM1…)인가. 확장자는 무시한다.
pub fn is_reserved_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |p: &str| {
        stem.strip_prefix(p).is_some_and(|n| {
            let mut it = n.chars();
            // COM¹²³·LPT¹²³(위 첨자)도 Windows는 장치로 본다.
            it.next()
                .is_some_and(|c| matches!(c, '1'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'))
                && it.next().is_none()
        })
    };
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
}

/// 경로 문자열(플랫폼 무관)이 UNC·장치·NT 접두인가. `/`와 `\`를 같은 문자로 보고, 드라이브 글자가 붙은
/// `\\?\C:\`(VerbatimDisk)만 `//`로 시작해도 허용한다. `\??\` 접두는 모두 거부한다.
pub fn is_rejected_path_text(path: &str) -> bool {
    let p = path.replace('\\', "/");
    if p.starts_with("/??/") {
        return true;
    }
    let Some(rest) = p.strip_prefix("//") else {
        return false;
    };
    let verbatim_disk = rest.strip_prefix("?/").map(str::as_bytes).is_some_and(|r| {
        r.first().is_some_and(u8::is_ascii_alphabetic)
            && r.get(1) == Some(&b':')
            && r.get(2).is_none_or(|c| *c == b'/')
    });
    !verbatim_disk
}

/// Windows에서 `Path::components()`가 보는 접두가 로컬 드라이브(`Disk`·`VerbatimDisk`)가 아닌가.
#[cfg(windows)]
fn has_non_disk_prefix(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(
        path.components().next(),
        Some(Component::Prefix(p)) if !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    )
}

/// 기본 거부 경로(Windows 규칙): UNC·장치(`\\.\`)·`\??\` 경로, 장치 이름. 열기·폴더 탐색 앞에서 부른다.
/// Unix에서는 거부하지 않는다: `//tmp/a.png`는 합법이고 `\`는 그냥 파일 이름 글자다(문자열 판정 함수
/// `is_rejected_path_text`는 Windows 경로 규칙을 플랫폼 무관하게 시험하려는 것이다).
pub fn is_rejected_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        is_rejected_path_text(&path.to_string_lossy())
            || has_non_disk_prefix(path)
            || path
                .file_name()
                .is_some_and(|n| is_reserved_device_name(&n.to_string_lossy()))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

impl SourceReader {
    /// 소스를 열고 일반 파일·크기(≤ `limit`)를 확인한다. FIFO·소켓·장치·디렉터리는 거부. 압축 항목은 작업 문맥 없이
    /// 기본 시간 상한(10초)만 걸린다: 취소가 필요하면 `open_with`.
    pub fn open(&self, id: &SourceId, limit: u64) -> Result<OpenSource, ViewerError> {
        self.open_with(id, limit, &ReadCtx::default())
    }

    /// `open`에 취소·시간·풀림량 문맥을 준다(압축 항목을 풀 때 쓰인다).
    pub fn open_with(
        &self,
        id: &SourceId,
        limit: u64,
        ctx: &ReadCtx,
    ) -> Result<OpenSource, ViewerError> {
        let path = match id {
            SourceId::File { path } => path,
            SourceId::ArchiveEntry { .. } => return open_archive_entry(id, limit, ctx),
            SourceId::Memory { .. } => {
                return Err(ViewerError::new(
                    ErrorKind::UnsupportedFormat,
                    "source kind not supported yet",
                ));
            }
        };
        if is_rejected_path(path) {
            return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
        }
        // 경로는 한 번만 쓴다: 사전 `metadata(path)`는 검사 뒤 FIFO로 바꿔치기(TOCTOU)될 수 있으므로 없애고,
        // Unix에서는 `O_NONBLOCK`으로 열어 FIFO를 열어도 멈추지 않게 한 뒤 핸들의 종류만 믿는다.
        let mut opts = std::fs::OpenOptions::new();
        opts.read(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::custom_flags(&mut opts, libc::O_NONBLOCK);
        let file = opts.open(crate::fileops::long_path(path))?;
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Err(ViewerError::new(
                ErrorKind::NotRegularFile,
                "not a regular file",
            ));
        }
        if meta.len() > limit {
            return Err(ViewerError::new(
                ErrorKind::FileTooLarge,
                "file exceeds limit",
            ));
        }
        Ok(OpenSource {
            backing: Backing::File(file),
            stamp: FileStamp {
                len: meta.len(),
                mtime: meta.modified().ok(),
            },
        })
    }

    /// `open` 후 전부 읽는다.
    pub fn read(&self, id: &SourceId, limit: u64) -> Result<(Vec<u8>, FileStamp), ViewerError> {
        let open = self.open(id, limit)?;
        let stamp = open.stamp.clone();
        Ok((open.read_all()?, stamp))
    }
}

/// 구간 읽기 한 번의 상한(16 MiB). 호출자가 터무니없는 `len`을 줘도 파일 크기만큼 한꺼번에 올리지 않는다.
pub const MAX_RANGE_BYTES: usize = 16 * 1024 * 1024;

/// 일반 파일의 지금 지문을 열지 않고 `stat`으로만 본다(웹툰 변경 감지용). 거부 경로·일반 파일이 아님·읽을 수 없음은 `None`.
/// 압축 항목·메모리 소스는 `None`(압축 파일 자체의 변경 감지는 M6).
pub fn stat_stamp(id: &SourceId) -> Option<FileStamp> {
    let SourceId::File { path } = id else {
        return None;
    };
    if is_rejected_path(path) {
        return None;
    }
    let meta = std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    Some(FileStamp {
        len: meta.len(),
        mtime: meta.modified().ok(),
    })
}

/// 압축 항목의 지문: 크기는 선언된 풀린 크기, 시각은 압축 파일의 것(압축이 바뀌면 캐시 키가 바뀐다).
pub fn archive_entry_stamp(archive: &FileStamp, size: u64) -> FileStamp {
    FileStamp {
        len: size,
        mtime: archive.mtime,
    }
}

fn open_archive_entry(id: &SourceId, limit: u64, ctx: &ReadCtx) -> Result<OpenSource, ViewerError> {
    let (archive, index, stamp) = resolve_entry(id, ctx)?;
    let info = archive
        .entries()
        .iter()
        .find(|e| e.index == index)
        .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
    if info.encrypted {
        return Err(ViewerError::new(
            ErrorKind::EncryptedArchive,
            "entry is encrypted",
        ));
    }
    if info.size > limit {
        return Err(ViewerError::new(
            ErrorKind::FileTooLarge,
            "entry exceeds limit",
        ));
    }
    Ok(OpenSource {
        stamp: archive_entry_stamp(&stamp, info.size),
        backing: Backing::Archive {
            archive,
            index,
            ctx: ctx.clone(),
        },
    })
}

const MAX_DIR_ENTRIES: usize = 200_000;

/// 폴더 인자용: 폴더 바로 아래 지원 확장자 파일 중 목록(자연순 이름 정렬)에서 맨 앞인 것(링크는 따라가지 않음).
/// 목록을 만들고 정렬하기 전에 첫 디코드를 시작하려고(P2) 순회·정렬 없이 한 번에 고른다.
pub fn find_first_image(dir: &Path) -> Result<PathBuf, ViewerError> {
    find_first_image_cancellable(dir, &CancelToken::default())
}

/// `find_first_image`에 취소를 더한 것(느린 폴더를 훑는 중에도 취소가 듣는다). 취소되면 `Cancelled`.
pub fn find_first_image_cancellable(
    dir: &Path,
    cancel: &CancelToken,
) -> Result<PathBuf, ViewerError> {
    if is_rejected_path(dir) {
        return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
    }
    let mut best: Option<(NaturalKey, std::ffi::OsString, PathBuf)> = None;
    for entry in std::fs::read_dir(dir)?.take(MAX_DIR_ENTRIES) {
        cancel.check()?;
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name();
        if !is_image_path(&path) {
            continue;
        }
        let key = NaturalKey::new(&name.to_string_lossy());
        if best.as_ref().is_none_or(|(k, n, _)| (&key, &name) < (k, n)) {
            best = Some((key, name, path));
        }
    }
    best.map(|(_, _, p)| p)
        .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no image in folder"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use std::collections::HashSet;

    fn file(p: &Path) -> SourceId {
        SourceId::File {
            path: p.to_path_buf(),
        }
    }

    #[test]
    fn reads_a_regular_file_with_stamp() {
        let d = TempDir::new();
        let p = d.write("a.bin", b"hello");
        let (bytes, stamp) = SourceReader.read(&file(&p), 100).unwrap();
        assert_eq!(bytes, b"hello");
        assert_eq!(stamp.len, 5);
        assert!(stamp.mtime.is_some());
        assert!(
            SourceReader
                .read(&file(&d.write("e.bin", b"")), 100)
                .unwrap()
                .0
                .is_empty()
        );
    }

    #[test]
    fn a_prefix_read_then_the_rest_equals_the_whole_file_and_never_over_reads() {
        let d = TempDir::new();
        let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        let p = d.write("a.bin", &data);
        let mut open = SourceReader.open(&file(&p), 10_000).unwrap();
        let head = open.read_prefix(64).unwrap();
        assert_eq!(head, data[..64]);
        assert_eq!(open.read_rest(head).unwrap(), data);
        // 머리가 파일보다 길게 요청돼도 파일 크기까지만 읽는다.
        let mut open = SourceReader.open(&file(&p), 10_000).unwrap();
        let head = open.read_prefix(1 << 20).unwrap();
        assert_eq!(head, data);
        assert_eq!(open.read_rest(head).unwrap(), data);
        // 빈 파일.
        let mut open = SourceReader
            .open(&file(&d.write("e.bin", b"")), 10)
            .unwrap();
        let head = open.read_prefix(64).unwrap();
        assert!(head.is_empty() && open.read_rest(head).unwrap().is_empty());
    }

    #[test]
    fn stamp_changes_when_the_file_changes() {
        let d = TempDir::new();
        let p = d.write("a.bin", b"one");
        let before = SourceReader.read(&file(&p), 100).unwrap().1;
        d.write("a.bin", b"three");
        let after = SourceReader.read(&file(&p), 100).unwrap().1;
        assert_ne!(before, after);
        let set: HashSet<_> = [before, after].into_iter().collect();
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn missing_directory_and_oversized_files_are_errors() {
        let d = TempDir::new();
        let kind = |id: &SourceId, limit| SourceReader.read(id, limit).unwrap_err().kind;
        assert_eq!(
            kind(&file(&d.path().join("nope.png")), 100),
            ErrorKind::NotFound
        );
        assert_eq!(kind(&file(d.path()), 100), ErrorKind::NotRegularFile);
        let p = d.write("big.bin", &[0u8; 64]);
        assert_eq!(kind(&file(&p), 63), ErrorKind::FileTooLarge);
        assert!(SourceReader.read(&file(&p), 64).is_ok());
        let mem = SourceId::Memory {
            id: 1,
            label: "x".into(),
        };
        assert!(SourceReader.read(&mem, 100).is_err());
    }

    // 읽기 쪽 열기가 쓰는 쪽을 기다리며 멈추면 시험이 끝나지 않으므로 작업 스레드와 시한으로 감싼다.
    #[cfg(unix)]
    #[test]
    fn fifo_is_rejected_without_blocking() {
        let d = TempDir::new();
        let p = d.path().join("pipe");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&p)
                .status()
                .unwrap()
                .success()
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(SourceReader.read(&file(&p), 100).map_err(|e| e.kind));
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(2));
        assert_eq!(
            got,
            Ok(Err(ErrorKind::NotRegularFile)),
            "FIFO 열기에서 멈춤"
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_a_fifo_is_also_rejected_without_blocking() {
        let d = TempDir::new();
        let fifo = d.path().join("pipe");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        let link = d.path().join("link.png");
        std::os::unix::fs::symlink(&fifo, &link).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(SourceReader.read(&file(&link), 100).map_err(|e| e.kind));
        });
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(2)),
            Ok(Err(ErrorKind::NotRegularFile))
        );
    }

    #[test]
    fn unc_and_device_paths_are_rejected_whichever_slash_is_used() {
        for bad in [
            "//srv/sh/a.png",
            r"\\srv\sh\a.png",
            r"/\srv\sh\a.png",
            r"\/srv/sh/a.png",
            r"\??\UNC\x\y",
            "/??/C:/a.png",
            r"\\.\COM1",
            "//./COM1",
            "//?/UNC/srv/sh/a.png",
            r"\\?\UNC\srv\sh\a.png",
            r"\\?\GLOBALROOT\x",
            r"\\?\Volume{1234}\a.png",
        ] {
            assert!(is_rejected_path_text(bad), "{bad}");
            // 실제 경로 거부는 Windows 규칙이다(Unix에서 `\`나 `//`는 합법 이름).
            #[cfg(windows)]
            assert!(is_rejected_path(Path::new(bad)), "{bad}");
        }
        for ok in [
            r"C:\a\b.png",
            "C:/a/b.png",
            r"c:\a b\한글.png",
            r"\\?\C:\a\b.png",
            "//?/D:/a.png",
            "/tmp/a.png",
            "relative/a.png",
            "",
        ] {
            assert!(!is_rejected_path_text(ok), "{ok}");
        }
    }

    // macOS(APFS)는 UTF-8이 아닌 이름 자체를 만들 수 없어 Linux에서만 파일로 확인한다.
    #[cfg(target_os = "linux")]
    #[test]
    fn non_utf8_paths_are_kept_as_is() {
        use std::os::unix::ffi::OsStrExt;
        let d = TempDir::new();
        let p = d.path().join(std::ffi::OsStr::from_bytes(b"\xff\xfe.png"));
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(SourceReader.read(&file(&p), 100).unwrap().0, b"x");
    }

    #[cfg(unix)]
    #[test]
    fn source_ids_keep_non_utf8_paths_without_lossy_conversion() {
        use std::os::unix::ffi::OsStrExt;
        let a = SourceId::File {
            path: PathBuf::from(std::ffi::OsStr::from_bytes(b"\xff.png")),
        };
        let b = SourceId::File {
            path: PathBuf::from(std::ffi::OsStr::from_bytes(b"\xfe.png")),
        };
        assert_ne!(a, b, "lossy 변환이면 둘 다 같은 문자열이 된다");
        assert_eq!(a.clone(), a);
    }

    #[cfg(unix)]
    #[test]
    fn unix_paths_with_a_double_slash_or_backslashes_are_legal_and_readable() {
        let d = TempDir::new();
        let p = d.write("a.png", b"x");
        // `//tmp/a.png` 꼴: Unix에서 맨 앞 `//`는 그냥 루트다.
        let doubled = PathBuf::from(format!("/{}", p.display()));
        assert!(doubled.to_string_lossy().starts_with("//"));
        assert!(!is_rejected_path(&doubled));
        assert_eq!(SourceReader.read(&file(&doubled), 100).unwrap().0, b"x");
        // 백슬래시는 파일 이름 글자일 뿐이다(UNC가 아니다).
        for legal in [r"\\server\share\a.png", r"\\.\COM1", "//srv/sh/a.png"] {
            assert!(!is_rejected_path(Path::new(legal)), "{legal}");
        }
        assert_eq!(
            SourceReader
                .read(&file(Path::new(r"\\server\share\a.png")), 10)
                .unwrap_err()
                .kind,
            ErrorKind::NotFound
        );
    }

    #[cfg(windows)]
    #[test]
    fn unc_device_and_reserved_names_are_rejected_on_windows() {
        for bad in [
            r"\\server\share\a.png",
            r"\\.\COM1",
            r"\\?\UNC\server\share\a.png",
            r"\\?\GLOBALROOT\x",
        ] {
            assert!(is_rejected_path(Path::new(bad)), "{bad}");
            assert_eq!(
                SourceReader
                    .read(&file(Path::new(bad)), 10)
                    .unwrap_err()
                    .kind,
                ErrorKind::BadPath
            );
        }
        assert!(!is_rejected_path(Path::new(r"\\?\C:\pics\a.png")));
        assert!(!is_rejected_path(Path::new("/tmp/a.png")));
    }

    #[test]
    fn reserved_device_names_are_recognised_on_any_platform() {
        for n in ["con", "NUL.png", "Com1", "lpt9.txt", "AUX"] {
            assert!(is_reserved_device_name(n), "{n}");
        }
        for n in ["com0", "com10", "console.png", "a.png", ""] {
            assert!(!is_reserved_device_name(n), "{n}");
        }
    }

    #[test]
    fn find_first_image_picks_the_first_supported_file_in_the_folder_only() {
        let d = TempDir::new();
        assert_eq!(
            find_first_image(d.path()).unwrap_err().kind,
            ErrorKind::NotFound
        );
        d.write("a.txt", b"x");
        std::fs::create_dir(d.path().join("0dir.png")).unwrap();
        d.write("c.PNG", b"x");
        d.write("b.jpg", b"x");
        let sub = d.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("a.png"), b"x").unwrap();
        assert_eq!(find_first_image(d.path()).unwrap(), d.path().join("b.jpg"));
        assert!(find_first_image(&d.path().join("b.jpg")).is_err());
        #[cfg(windows)]
        assert_eq!(
            find_first_image(Path::new(r"\\server\share"))
                .unwrap_err()
                .kind,
            ErrorKind::BadPath
        );
    }

    #[test]
    fn find_first_image_uses_the_same_natural_order_as_the_list() {
        let d = TempDir::new();
        for n in ["img10.png", "img2.png", "Img3.png", "한글 10.png", "z.png"] {
            d.write(n, b"x");
        }
        // 바이트 순이면 img10이 먼저지만 목록(자연순)의 처음은 img2다: 폴더를 열면 목록의 처음이 열려야 한다.
        assert_eq!(
            find_first_image(d.path()).unwrap(),
            d.path().join("img2.png")
        );
    }

    #[cfg(unix)]
    #[test]
    fn find_first_image_does_not_follow_symlinks() {
        let d = TempDir::new();
        let real = d.write("z.png", b"x");
        std::os::unix::fs::symlink(&real, d.path().join("a.png")).unwrap();
        assert_eq!(find_first_image(d.path()).unwrap(), real);
    }
}
