//! 열린 압축을 몇 개 기억해 둔다. 페이지를 넘길 때마다 목차를 다시 만들지 않으려는 것이고(zip 중앙 디렉터리·
//! 7z 헤더·tar 순회를 한 번만), 키에 파일 지문이 있어 파일이 바뀌면 다시 연다. 프로세스에 하나.

use super::{Archive, Origin, ReadCtx};
use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use crate::source::{FileStamp, InnerEntry, SourceId, SourceReader, is_rejected_path};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// 기억하는 압축 수.
pub(super) const STORE_MAX: usize = 4;
/// 메모리에 든 중첩 압축(바깥 항목을 풀어 둔 것)의 바이트 합 상한.
const RESIDENT_MAX: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
struct StoreKey {
    path: PathBuf,
    stamp: FileStamp,
    /// 중첩 압축이면 바깥 항목의 위치와 원 이름.
    nested: Option<(u32, Vec<u8>)>,
}

type Slot = (StoreKey, Arc<Archive>);
/// 키 하나를 여는 동안 쥐는 자물쇠.
type Gate = Arc<Mutex<()>>;

fn store() -> &'static Mutex<Vec<Slot>> {
    static STORE: OnceLock<Mutex<Vec<Slot>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Vec::new()))
}

fn resident(a: &Archive) -> u64 {
    match &a.origin {
        Origin::Memory(b) => b.len() as u64,
        Origin::File { .. } => 0,
    }
}

fn lookup(key: &StoreKey) -> Option<Arc<Archive>> {
    let mut s = store().lock().unwrap_or_else(PoisonError::into_inner);
    let i = s.iter().position(|(k, _)| k == key)?;
    // 가장 최근 것을 맨 뒤로.
    let slot = s.remove(i);
    let a = Arc::clone(&slot.1);
    s.push(slot);
    Some(a)
}

fn insert(key: StoreKey, a: &Arc<Archive>) {
    let mut s = store().lock().unwrap_or_else(PoisonError::into_inner);
    s.retain(|(k, _)| *k != key);
    s.push((key, Arc::clone(a)));
    while s.len() > STORE_MAX
        || (s.len() > 1 && s.iter().map(|(_, a)| resident(a)).sum::<u64>() > RESIDENT_MAX)
    {
        s.remove(0);
    }
}

/// 키마다 하나인 "여는 중" 자물쇠. 같은 압축을 동시에 두 번 열지 않게 키별로만 기다린다(전체 잠금은 열기 동안 쥐지 않는다).
/// 아무도 쥐거나 기다리지 않는 자물쇠는 다음 호출에서 치운다.
fn gate_for(key: &StoreKey) -> Gate {
    static GATES: OnceLock<Mutex<Vec<(StoreKey, Gate)>>> = OnceLock::new();
    let mut g = GATES
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    g.retain(|(k, gate)| k == key || Arc::strong_count(gate) > 1);
    if let Some((_, gate)) = g.iter().find(|(k, _)| k == key) {
        return Arc::clone(gate);
    }
    let gate: Gate = Arc::default();
    g.push((key.clone(), Arc::clone(&gate)));
    gate
}

/// 기억해 둔 것이 있으면 그것을, 없으면 `open`으로 한 번만 열어 기억한다(같은 키의 동시 호출은 먼저 연 쪽을 기다린다).
fn open_once(
    key: &StoreKey,
    open: impl FnOnce() -> Result<Arc<Archive>, ViewerError>,
) -> Result<Arc<Archive>, ViewerError> {
    if let Some(a) = lookup(key) {
        return Ok(a);
    }
    let gate = gate_for(key);
    let _opening = gate.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(a) = lookup(key) {
        return Ok(a);
    }
    let a = open()?;
    insert(key.clone(), &a);
    Ok(a)
}

/// 지문을 읽는다(파일을 한 번 열어 종류·크기를 확인).
fn stamp_of(path: &Path) -> Result<FileStamp, ViewerError> {
    if is_rejected_path(path) {
        return Err(ViewerError::new(ErrorKind::BadPath, "path not allowed"));
    }
    let open = SourceReader.open(
        &SourceId::File {
            path: path.to_path_buf(),
        },
        Limits::default().max_file_bytes(),
    )?;
    Ok(open.stamp)
}

/// 디스크의 압축 파일을 연다(기억해 둔 것이 있으면 그것).
pub(super) fn open_file(
    path: &Path,
    ctx: &ReadCtx,
) -> Result<(Arc<Archive>, FileStamp), ViewerError> {
    let stamp = stamp_of(path)?;
    let key = StoreKey {
        path: path.to_path_buf(),
        stamp: stamp.clone(),
        nested: None,
    };
    let a = open_once(&key, || {
        Archive::open(
            Origin::File {
                path: path.to_path_buf(),
                stamp: stamp.clone(),
            },
            0,
            ctx,
        )
    })?;
    Ok((a, stamp))
}

/// 바깥 압축의 `index`번 항목(압축 파일)을 한 단계 더 연다(기억해 둔 것이 있으면 그것).
pub(super) fn open_nested_cached(
    outer: &Arc<Archive>,
    path: &Path,
    stamp: &FileStamp,
    index: u32,
    raw_name: &[u8],
    ctx: &ReadCtx,
) -> Result<Arc<Archive>, ViewerError> {
    let key = StoreKey {
        path: path.to_path_buf(),
        stamp: stamp.clone(),
        nested: Some((index, raw_name.to_vec())),
    };
    open_once(&key, || outer.open_nested(index, ctx))
}

fn entry_matches(a: &Archive, index: u32, raw_name: &[u8]) -> bool {
    a.pos_of(index)
        .ok()
        .and_then(|p| a.listing.entries.get(p))
        .is_some_and(|e| e.raw_name == raw_name)
}

/// `SourceId::ArchiveEntry`가 가리키는 압축·그 안의 항목 위치·바깥 압축 파일의 지문을 찾는다. 파일이 바뀌어 이름이 안 맞으면 오류.
pub(crate) fn resolve(
    id: &SourceId,
    ctx: &ReadCtx,
) -> Result<(Arc<Archive>, u32, FileStamp), ViewerError> {
    let SourceId::ArchiveEntry {
        archive,
        index,
        raw_name,
        inner,
    } = id
    else {
        return Err(ViewerError::new(
            ErrorKind::Internal,
            "not an archive entry",
        ));
    };
    let (outer, stamp) = open_file(archive, ctx)?;
    if !entry_matches(&outer, *index, raw_name) {
        return Err(ViewerError::new(
            ErrorKind::NotFound,
            "entry not found (archive changed?)",
        ));
    }
    let Some(inner) = inner else {
        return Ok((outer, *index, stamp));
    };
    let InnerEntry {
        index: inner_index,
        raw_name: inner_name,
    } = &**inner;
    let nested = open_nested_cached(&outer, archive, &stamp, *index, raw_name, ctx)?;
    if !entry_matches(&nested, *inner_index, inner_name) {
        return Err(ViewerError::new(
            ErrorKind::NotFound,
            "nested entry not found (archive changed?)",
        ));
    }
    Ok((nested, *inner_index, stamp))
}

/// 기억해 둔 열린 압축을 모두 비운다(측정이 "처음 열기"를 되풀이하거나 메모리를 돌려줄 때).
pub fn forget_all() {
    store()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}
