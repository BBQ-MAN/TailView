//! 디스크 썸네일 캐시(#A11, 정보 캐시, D-83): 설정 폴더 아래 `thumbs/`에 항목당 파일 하나. 키 = 경로·길이·mtime의 128비트
//! 해시(파일 이름), 내용 = 머리(매직·버전·플래그·크기·키·검사값) + 픽셀(모두 불투명이면 RGB, 아니면 RGBA8). DB 없음.
//! 총량·파일 수 상한을 넘으면 mtime이 오래된 것부터 지운다(LRU 근사: 적중하면 한 시간 넘은 것만 mtime을 갱신).
//! 쓰기는 임시 파일 → rename. 읽기는 열린 핸들로 일반 파일·크기를 확인하고, 머리가 선언한 크기를 믿고 할당하지
//! 않는다(상한 비교 뒤 할당). 손상·잘림·크기 불일치·키 불일치 파일은 지우고 없는 것으로 본다. 이미지 내용을 담으므로
//! 일반 파일만 저장한다(압축 항목·메모리 소스는 거절: 압축 안 사진이 디스크에 남지 않게).

use super::make::{MAX_THUMB_SIDE, Thumb, rgba_len};
use crate::error::{ErrorKind, ViewerError};
use crate::source::{FileStamp, SourceId};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

const MIB: u64 = 1024 * 1024;
const MAGIC: &[u8; 4] = b"TVTH";
/// 2: M11 색 관리(D-197) 이전의 버전 1 섬네일은 ICC를 변환하지 않은 색이라 버린다(읽을 때 버전이 다르면 없는 것으로 본다). 디스크에는 항상 sRGB 섬네일을 둔다.
const VERSION: u16 = 2;
/// 플래그: 픽셀이 RGB(알파는 모두 255).
const FLAG_RGB: u16 = 1;
/// 머리 길이: 매직 4 + 버전 2 + 플래그 2 + 너비·높이·원본 너비·원본 높이·길이 20 + 키 16 + 검사값 8.
pub(super) const HEADER_LEN: usize = 52;
/// 픽셀 바이트 상한(256 × 256 × 4).
const MAX_PAYLOAD: usize = (MAX_THUMB_SIDE as usize) * (MAX_THUMB_SIDE as usize) * 4;
const EXT: &str = "tvt";
const TMP_PREFIX: &str = "tmp-";
/// 이보다 오래된 임시 파일은 죽은 프로세스의 것으로 보고 연 때 지운다.
const STALE_TMP: Duration = Duration::from_secs(3600);
/// 적중 때 mtime을 갱신하는 최소 간격(쓰기 I/O를 줄인다).
const TOUCH_AFTER: Duration = Duration::from_secs(3600);

/// 디스크 캐시 설정.
#[derive(Clone, Debug)]
pub struct DiskConfig {
    /// 캐시 폴더(`settings_dir_for(...)/thumbs`).
    pub dir: PathBuf,
    /// 총량 상한(기본 256 MiB).
    pub max_bytes: u64,
    /// 파일 수 상한(기본 10,000).
    pub max_files: usize,
}

impl DiskConfig {
    /// 기본 상한(256 MiB, 10,000개)으로.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            max_bytes: 256 * MIB,
            max_files: 10_000,
        }
    }
}

/// 디스크 썸네일 캐시. 여러 스레드(와 프로세스)가 같은 폴더를 써도 된다.
#[derive(Debug)]
pub struct DiskCache {
    cfg: DiskConfig,
    usage: Mutex<(u64, usize)>,
    seq: AtomicU64,
}

/// FNV-1a 64(암호용이 아니다: 캐시 키·검사값).
fn fnv(seed: u64, parts: &[&[u8]]) -> u64 {
    let mut h = seed;
    for p in parts {
        for &b in *p {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn mtime_bytes(t: Option<SystemTime>) -> [u8; 13] {
    let mut out = [0u8; 13];
    match t {
        None => out[0] = 0,
        Some(t) => match t.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(d) => {
                out[0] = 1;
                out[1..9].copy_from_slice(&d.as_secs().to_le_bytes());
                out[9..13].copy_from_slice(&d.subsec_nanos().to_le_bytes());
            }
            Err(_) => out[0] = 2, // 1970년 이전
        },
    }
    out
}

/// 일반 파일 소스의 128비트 키. 다른 소스는 `None`.
fn key_of(id: &SourceId, stamp: &FileStamp) -> Option<(u64, u64)> {
    let SourceId::File { path } = id else {
        return None;
    };
    let name = path.as_os_str().as_encoded_bytes();
    let len = stamp.len.to_le_bytes();
    let mt = mtime_bytes(stamp.mtime);
    let parts: [&[u8]; 4] = [b"tv1", name, &len, &mt];
    Some((
        fnv(0xcbf2_9ce4_8422_2325, &parts),
        fnv(0x8422_2325_cbf2_9ce4, &parts),
    ))
}

fn file_name(key: (u64, u64)) -> String {
    format!("{:016x}{:016x}.{EXT}", key.0, key.1)
}

fn bad(why: &str) -> ViewerError {
    ViewerError::new(ErrorKind::BadPath, why)
}

fn is_cache_file(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == EXT)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// 이미 있던 폴더를 남이 읽을 수 없게 한다(Unix: 그룹·기타 권한이 있으면 0700으로 조인다. 우리 것이 아니면 실패해
/// 메모리만 쓴다). 썸네일은 사진 내용이라 다른 사용자가 읽으면 안 된다. Windows는 사용자 프로필의 ACL을 따른다.
#[cfg(unix)]
fn tighten_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(dir)?;
    if !meta.is_dir() {
        return Err(std::io::Error::other("cache path is not a folder"));
    }
    if meta.permissions().mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn tighten_dir(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

/// 캐시 파일 슬롯을 연다. Unix에서는 `O_NONBLOCK`(FIFO를 열어도 멈추지 않는다)·`O_NOFOLLOW`(링크를 따라가지 않는다):
/// 슬롯에 바꿔 놓은 특수 파일·링크가 읽기를 막거나 다른 곳을 읽게 하지 못한다. 종류는 열린 핸들로 다시 확인한다.
fn open_slot(path: &Path, write: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(!write).write(write);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut o, libc::O_NONBLOCK | libc::O_NOFOLLOW);
    o.open(path)
}

impl DiskCache {
    /// 폴더를 만들고(Unix는 소유자만 접근) 오래된 임시 파일을 지우고 현재 사용량을 센다.
    pub fn open(cfg: DiskConfig) -> std::io::Result<Self> {
        let mut b = std::fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&cfg.dir)?;
        tighten_dir(&cfg.dir)?;
        let cache = Self {
            cfg,
            usage: Mutex::new((0, 0)),
            seq: AtomicU64::new(0),
        };
        cache.sweep_tmp();
        cache.recount();
        Ok(cache)
    }

    fn sweep_tmp(&self) {
        let Ok(rd) = std::fs::read_dir(&self.cfg.dir) else {
            return;
        };
        for e in rd.flatten() {
            let stale = e.file_name().to_string_lossy().starts_with(TMP_PREFIX)
                && e.metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age > STALE_TMP);
            if stale {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    /// 폴더를 다시 읽어 (바이트, 파일 수)를 맞추고 우리 파일 목록을 돌려준다.
    fn recount(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        let mut files = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.cfg.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if !is_cache_file(&p) {
                    continue;
                }
                if let Ok(m) = e.metadata()
                    && m.is_file()
                {
                    files.push((p, m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
                }
            }
        }
        *self.lock() = (files.iter().map(|f| f.1).sum(), files.len());
        files
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, (u64, usize)> {
        self.usage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// (총 바이트, 파일 수)(쓰기·삭제로 갱신되는 근사값; 넘으면 폴더를 다시 읽어 맞춘다).
    pub fn usage(&self) -> (u64, usize) {
        *self.lock()
    }

    fn path_for(&self, key: (u64, u64)) -> PathBuf {
        self.cfg.dir.join(file_name(key))
    }

    fn drop_file(&self, p: &Path, len: u64) {
        if std::fs::remove_file(p).is_ok() {
            let mut u = self.lock();
            u.0 = u.0.saturating_sub(len);
            u.1 = u.1.saturating_sub(1);
        }
    }

    /// 읽는다. 없음·손상·불일치는 `None`(손상은 지운다). 일반 파일 소스만.
    pub fn get(&self, id: &SourceId, stamp: &FileStamp) -> Option<Thumb> {
        let key = key_of(id, stamp)?;
        let path = self.path_for(key);
        let mut f = open_slot(&path, false).ok()?;
        let meta = f.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        match self.read_checked(&mut f, meta.len(), key) {
            Some(t) => {
                self.touch(&path, &meta);
                Some(t)
            }
            None => {
                self.drop_file(&path, meta.len());
                None
            }
        }
    }

    /// 열린 파일에서 머리를 검사하고 픽셀을 읽는다. 길이는 열린 핸들의 `len`이다.
    fn read_checked(&self, f: &mut File, len: u64, key: (u64, u64)) -> Option<Thumb> {
        let len = usize::try_from(len).ok()?;
        if !(HEADER_LEN..=HEADER_LEN + MAX_PAYLOAD).contains(&len) {
            return None;
        }
        let mut head = [0u8; HEADER_LEN];
        f.read_exact(&mut head).ok()?;
        if head.get(0..4)? != MAGIC || head.get(4..6)? != VERSION.to_le_bytes() {
            return None;
        }
        let flags = u16::from_le_bytes(head.get(6..8)?.try_into().ok()?);
        let (w, h, sw, sh, plen) = (
            u32_at(&head, 8)?,
            u32_at(&head, 12)?,
            u32_at(&head, 16)?,
            u32_at(&head, 20)?,
            usize::try_from(u32_at(&head, 24)?).ok()?,
        );
        if flags & !FLAG_RGB != 0
            || !(1..=MAX_THUMB_SIDE).contains(&w)
            || !(1..=MAX_THUMB_SIDE).contains(&h)
            || (u64_at(&head, 28)?, u64_at(&head, 36)?) != key
        {
            return None;
        }
        let px = rgba_len(w, h)? / 4;
        let want = if flags & FLAG_RGB != 0 {
            px * 3
        } else {
            px * 4
        };
        // 상한·크기 일치를 모두 확인한 뒤에만 할당한다.
        if plen != want || len != HEADER_LEN + plen {
            return None;
        }
        let mut payload = vec![0u8; plen];
        f.read_exact(&mut payload).ok()?;
        let body = head.get(..HEADER_LEN - 8)?;
        if u64_at(&head, HEADER_LEN - 8)? != fnv(0xcbf2_9ce4_8422_2325, &[body, &payload]) {
            return None;
        }
        let rgba = if flags & FLAG_RGB != 0 {
            payload
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|&[r, g, b]| [r, g, b, 255])
                .collect()
        } else {
            payload
        };
        Some(Thumb {
            width: w,
            height: h,
            rgba,
            source_width: sw,
            source_height: sh,
        })
    }

    /// 한 시간 넘게 안 쓴 파일이면 mtime을 지금으로 올려 "최근 사용"으로 남긴다(실패는 무시).
    fn touch(&self, path: &Path, meta: &std::fs::Metadata) {
        let old = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age > TOUCH_AFTER);
        if old && let Ok(f) = open_slot(path, true) {
            let _ = f.set_modified(SystemTime::now());
        }
    }

    /// 쓴다(임시 파일 → rename). 일반 파일 소스만(`BadPath`). 상한을 넘으면 오래된 것부터 지운다.
    pub fn put(&self, id: &SourceId, stamp: &FileStamp, t: &Thumb) -> Result<(), ViewerError> {
        let key = key_of(id, stamp).ok_or_else(|| bad("only regular files are cached on disk"))?;
        if !(1..=MAX_THUMB_SIDE).contains(&t.width)
            || !(1..=MAX_THUMB_SIDE).contains(&t.height)
            || rgba_len(t.width, t.height) != Some(t.rgba.len())
        {
            return Err(ViewerError::new(ErrorKind::Corrupt, "thumbnail size"));
        }
        let opaque = t.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
        let payload: Vec<u8> = if opaque {
            t.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, _]| [r, g, b])
                .collect()
        } else {
            t.rgba.clone()
        };
        let mut buf = Vec::with_capacity(HEADER_LEN + payload.len());
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&VERSION.to_le_bytes());
        buf.extend_from_slice(&(if opaque { FLAG_RGB } else { 0 }).to_le_bytes());
        for v in [t.width, t.height, t.source_width, t.source_height] {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        buf.extend_from_slice(
            &u32::try_from(payload.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        buf.extend_from_slice(&key.0.to_le_bytes());
        buf.extend_from_slice(&key.1.to_le_bytes());
        let check = fnv(0xcbf2_9ce4_8422_2325, &[&buf, &payload]);
        buf.extend_from_slice(&check.to_le_bytes());
        buf.extend_from_slice(&payload);

        let tmp = self.cfg.dir.join(format!(
            "{TMP_PREFIX}{}-{}.part",
            std::process::id(),
            self.seq.fetch_add(1, Ordering::Relaxed)
        ));
        let dest = self.path_for(key);
        let written = (|| -> std::io::Result<()> {
            let mut o = OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            let mut f = o.open(&tmp)?;
            f.write_all(&buf)?;
            f.flush()?;
            drop(f);
            std::fs::rename(&tmp, &dest)
        })();
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        let over = {
            let mut u = self.lock();
            u.0 += buf.len() as u64;
            u.1 += 1;
            u.0 > self.cfg.max_bytes || u.1 > self.cfg.max_files
        };
        if over {
            self.trim(&dest);
        }
        Ok(())
    }

    /// 그 항목 파일을 지운다(앱에서 지운 사진의 썸네일이 남지 않게). 지웠으면 `true`. 일반 파일 소스만.
    pub fn remove(&self, id: &SourceId, stamp: &FileStamp) -> bool {
        let Some(key) = key_of(id, stamp) else {
            return false;
        };
        let path = self.path_for(key);
        let len = std::fs::symlink_metadata(&path).map_or(0, |m| m.len());
        if std::fs::remove_file(&path).is_ok() {
            let mut u = self.lock();
            u.0 = u.0.saturating_sub(len);
            u.1 = u.1.saturating_sub(1);
            true
        } else {
            false
        }
    }

    /// 캐시를 열지 않고(폴더를 훑지 않는다) `dir`의 그 항목 파일만 지운다. 썸네일 서비스가 아직 없을 때 쓴다.
    pub fn remove_in(dir: &Path, id: &SourceId, stamp: &FileStamp) -> bool {
        key_of(id, stamp).is_some_and(|key| std::fs::remove_file(dir.join(file_name(key))).is_ok())
    }

    /// 폴더를 다시 읽어 상한의 90%까지 오래된 것부터 지운다(`keep`은 지우지 않는다).
    fn trim(&self, keep: &Path) {
        let mut files = self.recount();
        let (max_b, max_n) = (self.cfg.max_bytes / 10 * 9, self.cfg.max_files / 10 * 9);
        let (mut bytes, mut n) = (files.iter().map(|f| f.1).sum::<u64>(), files.len());
        if bytes <= self.cfg.max_bytes && n <= self.cfg.max_files {
            return;
        }
        files.sort_by_key(|f| f.2);
        for (p, len, _) in files {
            if (bytes <= max_b && n <= max_n) || p == keep {
                continue;
            }
            if std::fs::remove_file(&p).is_ok() {
                bytes = bytes.saturating_sub(len);
                n = n.saturating_sub(1);
            }
        }
        *self.lock() = (bytes, n);
    }

    /// 우리 파일을 모두 지운다(다른 파일은 그대로). 지운 수.
    pub fn clear(&self) -> usize {
        let files = self.recount();
        let removed = files
            .iter()
            .filter(|(p, _, _)| std::fs::remove_file(p).is_ok())
            .count();
        self.recount();
        removed
    }
}
