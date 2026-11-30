//! CAB(M16, D-250). `cab` 0.6.0은 MSZIP·무압축·LZX를 푼다. Quantum과 여러 CAB에 걸친 폴더(플래그의 이전·다음 CAB 표지)는
//! "지원하지 않는 압축 형식"이다. 이 크레이트에는 알려진 패닉이 있어(빈 폴더 읽기, 폴더 끝 너머 위치) 모든 호출을 `contained`
//! 안에서 하고 패닉은 그 호출 하나의 `Corrupt`가 된다.
//!
//! 폴더(CFFOLDER)는 솔리드처럼 앞에서부터 풀어야 하지만 `is_solid`를 쓰지 않는다: `cab` API는 항목 하나를 읽는 `read_file(이름)`뿐이라
//! 한 번의 순차 풀기로 이웃 항목을 함께 꺼낼 수 없고(`FileReader`는 자기 범위만 읽는다), 이웃마다 `read_file`을 부르면 폴더 앞쪽을 이웃
//! 수만큼 되풀이해 푼다. 대신 항목을 읽을 때마다 폴더 앞쪽을 풀되, 그 양(같은 폴더에서 앞선 파일들의 선언 크기 합)을 푸는 **전에**
//! 합계 상한에 올려(2 GiB) 거부하고, 푸는 동안은 입력을 읽을 때마다 취소·마감을 본다(10초).
//! 이름은 `cab`이 UTF-8로 손실 변환해 주므로 원 바이트(Shift_JIS 등)는 복원할 수 없다. 이름이 같은 항목은 이름으로만 읽을 수 있어 목록에서 뺀다.

use super::guard::{CountRead, Guard, from_io, read_declared, to_io};
use super::names::is_unsafe_name;
use super::{
    ArchiveEntryInfo, ArchiveKind, Backend, Listing, MAX_ENTRIES, MAX_ENTRY_BYTES, ReadCtx,
    ReadSeek, charge_names, contained, keep_kind, read_up_to,
};
use crate::error::{ErrorKind, ViewerError};
use cab::{Cabinet, CompressionType};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::sync::atomic::Ordering;

/// 목록에 남은 항목: `cab`에 이름으로 읽기를 요청하고, 읽기 전에 풀어야 할 앞쪽 양(어림)을 합계에 올린다.
struct Item {
    name: String,
    size: u64,
    /// `cab`이 이 파일을 읽기 전에 폴더 앞쪽에서 풀 양: CFFILE의 폴더 안 위치(`uoffFolderStart`, `cab`이 실제로 seek하는 곳)와
    /// 같은 폴더에서 앞선 파일들의 선언 크기 합 중 큰 쪽.
    folder_prefix: u64,
}

pub(super) struct CabBackend {
    /// `Listing.entries`와 같은 순서.
    items: Vec<Item>,
}

/// 읽을 때마다 취소·마감을 보는 입력(`cab`이 폴더 앞쪽을 푸는 동안에도 멈출 수 있게 한다).
struct CtxRead<R> {
    inner: R,
    ctx: ReadCtx,
}

impl<R: Read> Read for CtxRead<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(to_io)?;
        self.inner.read(buf)
    }
}

impl<R: Seek> Seek for CtxRead<R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

type ListReader = BufReader<CtxRead<Box<dyn ReadSeek>>>;

fn open_cab(src: Box<dyn ReadSeek>, ctx: &ReadCtx) -> io::Result<Cabinet<ListReader>> {
    Cabinet::new(BufReader::new(CtxRead {
        inner: src,
        ctx: ctx.clone(),
    }))
}

pub(super) fn list(
    mut src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, CabBackend), ViewerError> {
    // 헤더 플래그(오프셋 30): 비트 0 = 이전 CAB, 비트 1 = 다음 CAB. 폴더가 다른 CAB로 이어질 수 있어 지원하지 않는다.
    let mut head = [0u8; 36];
    let n = read_up_to(&mut src, &mut head)?;
    src.rewind().map_err(from_io)?;
    if n == head.len() && head.get(30).is_some_and(|f| f & 3 != 0) {
        return Err(ViewerError::new(
            ErrorKind::UnsupportedArchive,
            "cabinet set spanning several files",
        ));
    }
    contained(|| list_files(src, ctx))
}

/// CFFILE 표에서 파일 이름 → 폴더 안 위치. `cab` 0.6.0은 위치를 공개하지 않는데, 읽기 비용은 이 위치가 정한다.
/// (`cab`의 `Cabinet::new`가 같은 표를 읽으므로 이 파서가 거부하는 것은 `cab`도 거부한다.)
fn cffile_positions(
    src: &mut Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<HashMap<String, u32>, ViewerError> {
    let bad = || ViewerError::new(ErrorKind::Corrupt, "cabinet file table");
    let mut head = [0u8; 36];
    src.rewind().map_err(from_io)?;
    src.read_exact(&mut head).map_err(from_io)?;
    let at = u64::from(u32::from_le_bytes(
        head.get(16..20)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(bad)?,
    ));
    let count = u16::from_le_bytes(
        head.get(28..30)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(bad)?,
    );
    src.seek(SeekFrom::Start(at)).map_err(from_io)?;
    let mut r = BufReader::new(CtxRead {
        inner: &mut *src,
        ctx: ctx.clone(),
    });
    let mut out = HashMap::new();
    for i in 0..count {
        if i % 256 == 0 {
            ctx.check()?;
        }
        let mut rec = [0u8; 16];
        r.read_exact(&mut rec).map_err(from_io)?;
        let pos = u32::from_le_bytes(
            rec.get(4..8)
                .and_then(|b| b.try_into().ok())
                .ok_or_else(bad)?,
        );
        let mut name = Vec::new();
        (&mut r)
            .take(256)
            .read_until(0, &mut name)
            .map_err(from_io)?;
        if name.pop() != Some(0) {
            return Err(bad());
        }
        out.insert(String::from_utf8_lossy(&name).into_owned(), pos);
    }
    Ok(out)
}

fn list_files(
    mut src: Box<dyn ReadSeek>,
    ctx: &ReadCtx,
) -> Result<(Listing, CabBackend), ViewerError> {
    let positions = cffile_positions(&mut src, ctx)?;
    src.rewind().map_err(from_io)?;
    let cabinet = open_cab(src, ctx).map_err(from_io)?;
    // 이름이 겹치면 `read_file`이 어느 것을 읽을지 알 수 없다: 겹치는 이름은 전부 뺀다.
    let mut count: HashMap<&str, usize> = HashMap::new();
    for folder in cabinet.folder_entries() {
        match folder.compression_type() {
            CompressionType::Quantum(..) => {
                return Err(ViewerError::new(
                    ErrorKind::UnsupportedArchive,
                    "quantum compression",
                ));
            }
            // CAB 명세의 LZX 창은 15~21(32 KiB~2 MiB)이다. cab은 25(32 MiB)까지 받고 호출마다 그 창을 할당하므로 막는다.
            CompressionType::Lzx(w) if (w as u32) > (cab::WindowSize::MB2 as u32) => {
                return Err(ViewerError::new(
                    ErrorKind::UnsupportedArchive,
                    "lzx window over 2 MiB",
                ));
            }
            _ => {}
        }
        for file in folder.file_entries() {
            *count.entry(file.name()).or_insert(0) += 1;
        }
    }
    let mut infos = Vec::new();
    let mut items = Vec::new();
    let (mut skipped_unsafe, mut name_bytes, mut index) = (0usize, 0usize, 0usize);
    for folder in cabinet.folder_entries() {
        let mut prefix = 0u64;
        for file in folder.file_entries() {
            if index >= MAX_ENTRIES {
                return Err(ViewerError::new(
                    ErrorKind::TooManyEntries,
                    "more than the entry limit",
                ));
            }
            if index.is_multiple_of(256) {
                ctx.check()?;
            }
            let (name, size) = (file.name(), u64::from(file.uncompressed_size()));
            let this = (index, prefix);
            index += 1;
            prefix = prefix.saturating_add(size);
            let raw = name.as_bytes();
            let Some(is_archive) = keep_kind(raw) else {
                continue;
            };
            if is_unsafe_name(raw) {
                skipped_unsafe += 1;
                continue;
            }
            if count.get(name).copied().unwrap_or(0) != 1 {
                continue;
            }
            charge_names(&mut name_bytes, raw.len())?;
            infos.push(ArchiveEntryInfo {
                index: u32::try_from(this.0).unwrap_or(u32::MAX),
                raw_name: raw.to_vec(),
                size,
                encrypted: false,
                is_archive,
            });
            let at = positions.get(name).copied().map_or(0, u64::from);
            items.push(Item {
                name: name.to_owned(),
                size,
                folder_prefix: this.1.max(at),
            });
        }
    }
    Ok((
        Listing {
            kind: ArchiveKind::Cab,
            entries: infos,
            skipped_unsafe,
        },
        CabBackend { items },
    ))
}

impl Backend for CabBackend {
    fn read(
        &self,
        src: Box<dyn ReadSeek>,
        pos: usize,
        prefix: Option<usize>,
        ctx: &ReadCtx,
    ) -> Result<Vec<u8>, ViewerError> {
        let item = self
            .items
            .get(pos)
            .ok_or_else(|| ViewerError::new(ErrorKind::NotFound, "no such entry"))?;
        if item.size > MAX_ENTRY_BYTES {
            return Err(ViewerError::new(
                ErrorKind::ArchiveBomb,
                "entry exceeds the size limit",
            ));
        }
        // 폴더 앞쪽을 푸는 양을 풀기 전에 합계에 올린다(앞 항목이 거대하다고 선언한 CAB을 헛되이 풀지 않는다).
        ctx.charge(item.folder_prefix)?;
        contained(|| read_file(src, item, prefix, ctx))
    }
}

fn read_file(
    src: Box<dyn ReadSeek>,
    item: &Item,
    prefix: Option<usize>,
    ctx: &ReadCtx,
) -> Result<Vec<u8>, ViewerError> {
    // 읽은 입력을 센다(머리와 앞쪽 블록은 세지 않으려고 `read_file`이 돌아온 뒤 0으로 되돌린다).
    let (counted, packed) = CountRead::new(BufReader::new(CtxRead {
        inner: src,
        ctx: ctx.clone(),
    }));
    let mut cabinet = Cabinet::new(counted).map_err(from_io)?;
    let mut file = cabinet.read_file(&item.name).map_err(from_io)?;
    packed.store(0, Ordering::Relaxed);
    let mut guarded = Guard::new(&mut file, ctx).with_ratio(packed);
    read_declared(&mut guarded, item.size, prefix)
}
