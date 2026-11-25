//! tar 머리글 걷기. `tar::Archive`는 GNU 긴 이름(`L`)·PAX(`x`) 확장 머리글을 선언 크기만큼 통째로 메모리에 읽어
//! (상한 없음, 압축 tar에서는 작은 입력으로 수 GB) 쓸 수 없다. 그래서 `tar::Header`(512바이트 머리글 해석)만 빌리고
//! 걷기는 직접 한다: 확장 머리글은 64 KiB를 넘으면 데이터를 읽기 전에 거부하고, 항목 데이터는 호출자가 읽는다.
//! 크레이트와 같게 PAX `path`·`size`가 다음 항목에 적용되고 GNU 희소 파일의 확장 블록도 건넌다.

use super::guard::from_io;
use super::{ErrorKind, ReadCtx, ViewerError};
use std::io::{self, Read, Seek, SeekFrom};
use tar::{EntryType, Header, PaxExtensions};

/// 확장 머리글(GNU `L`·`K`, PAX `x`) 데이터 상한.
pub(super) const MAX_EXT_BYTES: u64 = 64 * 1024;
const BLOCK: u64 = 512;

/// 걷기가 내놓는 항목(데이터는 아직 읽지 않았다).
pub(super) struct Raw {
    /// 확장 머리글을 뺀 몇 번째 항목인가.
    pub seq: usize,
    pub kind: EntryType,
    pub name: Vec<u8>,
    pub size: u64,
    /// 데이터가 시작하는 스트림 위치.
    pub data_pos: u64,
}

pub(super) struct Walker<R> {
    r: R,
    /// 스트림 안의 현재 위치(건너뛴 것·읽은 것 모두 센다).
    pos: u64,
    /// 현재 항목의 읽지 않은 데이터와 그 뒤 패딩.
    data_left: u64,
    pad: u64,
    seq: usize,
    done: bool,
    skip: fn(&mut R, u64) -> io::Result<()>,
}

fn seek_skip<R: Seek>(r: &mut R, n: u64) -> io::Result<()> {
    let by = i64::try_from(n).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    r.seek(SeekFrom::Current(by)).map(|_| ())
}

fn read_skip<R: Read>(r: &mut R, n: u64) -> io::Result<()> {
    if io::copy(&mut r.by_ref().take(n), &mut io::sink())? == n {
        Ok(())
    } else {
        Err(io::Error::from(io::ErrorKind::UnexpectedEof))
    }
}

fn corrupt(why: &'static str) -> ViewerError {
    ViewerError::new(ErrorKind::Corrupt, why)
}

/// PAX 레코드에서 `key`의 값 바이트.
fn pax_value<'a>(pax: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    PaxExtensions::new(pax)
        .filter_map(Result::ok)
        .find(|e| e.key_bytes() == key)
        .map(|e| e.value_bytes())
}

impl<R: Read> Walker<R> {
    /// 앞으로만 읽는 스트림(압축 tar): 건너뛸 때 읽어서 버린다.
    pub(super) fn stream(r: R) -> Self {
        Self::with(r, read_skip::<R>)
    }

    fn with(r: R, skip: fn(&mut R, u64) -> io::Result<()>) -> Self {
        Self {
            r,
            pos: 0,
            data_left: 0,
            pad: 0,
            seq: 0,
            done: false,
            skip,
        }
    }

    fn skip(&mut self, n: u64) -> Result<(), ViewerError> {
        (self.skip)(&mut self.r, n).map_err(from_io)?;
        self.pos = self.pos.saturating_add(n);
        Ok(())
    }

    /// 512바이트 블록 하나. 스트림이 정확히 끝났으면 `None`, 중간에 끊기면 `Corrupt`.
    fn block(&mut self) -> Result<Option<Header>, ViewerError> {
        let mut h = Header::new_old();
        let buf = h.as_mut_bytes();
        let mut got = 0;
        while got < buf.len() {
            let n = self
                .r
                .read(buf.get_mut(got..).unwrap_or(&mut []))
                .map_err(from_io)?;
            if n == 0 {
                break;
            }
            got += n;
        }
        self.pos = self.pos.saturating_add(got as u64);
        match got {
            0 => Ok(None),
            512 => Ok(Some(h)),
            _ => Err(corrupt("tar header cut short")),
        }
    }

    /// 다음 항목. 끝(0 블록·스트림 끝)이면 `None`. 오류나 끝 뒤에는 계속 `None`.
    pub(super) fn next(&mut self, ctx: &ReadCtx) -> Result<Option<Raw>, ViewerError> {
        if self.done {
            return Ok(None);
        }
        let r = self.advance(ctx);
        if !matches!(r, Ok(Some(_))) {
            self.done = true;
        }
        r
    }

    fn advance(&mut self, ctx: &ReadCtx) -> Result<Option<Raw>, ViewerError> {
        let mut long_name: Option<Vec<u8>> = None;
        let mut pax: Option<Vec<u8>> = None;
        let mut blocks = 0usize;
        loop {
            blocks += 1;
            if blocks % 256 == 1 {
                ctx.check()?;
            }
            self.skip(self.data_left.saturating_add(self.pad))?;
            self.data_left = 0;
            self.pad = 0;
            let described = long_name.is_some() || pax.is_some();
            let end = match self.block()? {
                Some(h) if h.as_bytes().iter().any(|b| *b != 0) => Some(h),
                _ => None,
            };
            let Some(h) = end else {
                return if described {
                    Err(corrupt("tar extension without an entry"))
                } else {
                    Ok(None)
                };
            };
            let sum: u32 = h
                .as_bytes()
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    if (148..156).contains(&i) {
                        32
                    } else {
                        u32::from(*b)
                    }
                })
                .sum();
            if h.cksum().map_err(from_io)? != sum {
                return Err(corrupt("tar header checksum"));
            }
            let kind = h.entry_type();
            let recognized = h.as_gnu().is_some() || h.as_ustar().is_some();
            let ext = recognized
                && (kind.is_gnu_longname()
                    || kind.is_gnu_longlink()
                    || kind.is_pax_local_extensions());
            let mut size = h.entry_size().map_err(from_io)?;
            if ext {
                // 확장 머리글은 크기를 믿고 메모리에 읽으므로 읽기 전에 거른다.
                if size > MAX_EXT_BYTES {
                    return Err(ViewerError::new(
                        ErrorKind::ArchiveBomb,
                        "tar extension header too large",
                    ));
                }
                let mut data = vec![0u8; usize::try_from(size).unwrap_or(0)];
                self.r.read_exact(&mut data).map_err(from_io)?;
                self.pos = self.pos.saturating_add(size);
                self.pad = (BLOCK - size % BLOCK) % BLOCK;
                let slot = if kind.is_gnu_longname() {
                    Some(&mut long_name)
                } else if kind.is_pax_local_extensions() {
                    Some(&mut pax)
                } else {
                    None // 긴 링크 이름은 쓰지 않는다
                };
                if let Some(slot) = slot {
                    if slot.is_some() {
                        return Err(corrupt("two tar extensions for one entry"));
                    }
                    *slot = Some(data);
                }
                continue;
            }
            // PAX `size`는 머리글 크기를 덮어쓴다(파서끼리 달리 읽지 않게).
            if let Some(v) = pax.as_deref().and_then(|p| pax_value(p, b"size")) {
                size = std::str::from_utf8(v)
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| corrupt("tar pax size"))?;
            }
            let pad = size
                .checked_add(BLOCK - 1)
                .map(|s| (s & !(BLOCK - 1)) - size)
                .ok_or_else(|| corrupt("tar size overflow"))?;
            // GNU 희소 파일: 머리글 뒤에 확장 블록이 이어진다(모양은 건너뛰기만 한다).
            if kind.is_gnu_sparse() && h.as_gnu().is_some_and(|g| g.is_extended()) {
                let mut more = true;
                while more {
                    blocks += 1;
                    if blocks % 256 == 1 {
                        ctx.check()?;
                    }
                    let mut ext = Header::new_old();
                    self.r.read_exact(ext.as_mut_bytes()).map_err(from_io)?;
                    self.pos = self.pos.saturating_add(BLOCK);
                    more = ext.as_bytes().get(504) == Some(&1);
                }
            }
            let name = match (
                &long_name,
                pax.as_deref().and_then(|p| pax_value(p, b"path")),
            ) {
                (Some(l), _) => l.strip_suffix(&[0]).unwrap_or(l.as_slice()).to_vec(),
                (None, Some(p)) => p.to_vec(),
                (None, None) => h.path_bytes().into_owned(),
            };
            self.data_left = size;
            self.pad = pad;
            let raw = Raw {
                seq: self.seq,
                kind,
                name,
                size,
                data_pos: self.pos,
            };
            self.seq += 1;
            return Ok(Some(raw));
        }
    }

    /// 현재 항목의 데이터를 `f`로 읽는다(안 읽고 남은 부분은 다음 `next`가 건너뛴다). `f`가 실패하면 걷기를 멈춘다.
    pub(super) fn with_data<T>(
        &mut self,
        f: impl FnOnce(&mut dyn Read) -> Result<T, ViewerError>,
    ) -> Result<T, ViewerError> {
        let mut limited = (&mut self.r).take(self.data_left);
        let out = f(&mut limited);
        let left = limited.limit();
        self.pos = self.pos.saturating_add(self.data_left - left);
        self.data_left = left;
        if out.is_err() {
            self.done = true;
        }
        out
    }
}

impl<R: Read + Seek> Walker<R> {
    /// 탐색이 되는 원천(압축 없는 tar): 데이터는 읽지 않고 탐색으로 건넌다.
    pub(super) fn seekable(r: R) -> Self {
        Self::with(r, seek_skip::<R>)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testgen::{self as mk, T};
    use super::*;
    use std::io::Cursor;

    fn ctx() -> ReadCtx {
        ReadCtx::default()
    }

    /// 데이터를 읽은 바이트 수를 세는 reader.
    struct Counting<R> {
        inner: R,
        read: u64,
    }
    impl<R: Read> Read for Counting<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.read += n as u64;
            Ok(n)
        }
    }

    fn pax(records: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, v) in records {
            let body = format!(" {k}={v}\n");
            // 길이 칸은 자기 자신의 자릿수를 포함한다.
            let mut total = body.len() + 1;
            while total.to_string().len() + body.len() != total {
                total = total.to_string().len() + body.len();
            }
            out.extend_from_slice(format!("{total}{body}").as_bytes());
        }
        out
    }

    fn names(data: Vec<u8>) -> Vec<(Vec<u8>, u64)> {
        let mut w = Walker::stream(Cursor::new(data));
        let mut out = Vec::new();
        while let Some(raw) = w.next(&ctx()).unwrap() {
            out.push((raw.name, raw.size));
        }
        out
    }

    #[test]
    fn oversized_extension_headers_are_refused_before_their_data_is_read() {
        for kind in *b"LKx" {
            // 크기 1 GiB를 선언하고 끝없이 데이터가 이어진다. 머리글 하나(512바이트)만 읽고 거부해야 한다.
            let head = mk::tar(&[T {
                lie_size: Some(1 << 30),
                ..T::raw(b"x", b"").kind(kind)
            }]);
            let head = head.get(..512).unwrap().to_vec();
            let mut src = Counting {
                inner: Cursor::new(head).chain(io::repeat(b'a')),
                read: 0,
            };
            let mut w = Walker::stream(&mut src);
            let e = w.next(&ctx()).err().unwrap();
            assert_eq!(e.kind, ErrorKind::ArchiveBomb, "{}", kind as char);
            assert_eq!(src.read, 512, "확장 데이터를 읽지 않았다");
        }
    }

    #[test]
    fn extension_headers_up_to_the_cap_still_work() {
        let long = "d/".repeat(200) + "a.png";
        let t = mk::tar(&[T::new(&long, b"AAA"), T::new("b.png", b"BB")]);
        assert_eq!(names(t), [(long.into_bytes(), 3), (b"b.png".to_vec(), 2)]);
        // 상한 정확히: 통과, 1 바이트 초과: 거부.
        let at_cap = |n: usize| {
            let mut name = vec![b'n'; n - 1];
            name.push(0);
            mk::tar(&[T::raw(b"x", &name).kind(b'L'), T::new("a.png", b"A")])
        };
        let ok = at_cap(MAX_EXT_BYTES as usize);
        assert_eq!(names(ok).len(), 1);
        let mut w = Walker::stream(Cursor::new(at_cap(MAX_EXT_BYTES as usize + 1)));
        assert_eq!(
            w.next(&ctx()).err().map(|e| e.kind),
            Some(ErrorKind::ArchiveBomb)
        );
    }

    #[test]
    fn pax_path_and_size_apply_to_the_next_entry() {
        let p = pax(&[("path", "deep/dir/real.png")]);
        let t = mk::tar(&[
            T::raw(b"PaxHeader", &p).kind(b'x'),
            T::new("short.png", b"AAAA"),
        ]);
        assert_eq!(names(t), [(b"deep/dir/real.png".to_vec(), 4)]);
        // 머리글 크기는 0이라 적혀 있지만 PAX가 4라고 덮어쓴다: 데이터를 건너뛰어야 다음 머리글을 만난다.
        let p = pax(&[("size", "4")]);
        let t = mk::tar(&[
            T::raw(b"PaxHeader", &p).kind(b'x'),
            T {
                lie_size: Some(0),
                ..T::new("a.png", b"AAAA")
            },
            T::new("b.png", b"BB"),
        ]);
        assert_eq!(names(t), [(b"a.png".to_vec(), 4), (b"b.png".to_vec(), 2)]);
    }

    #[test]
    fn broken_streams_end_with_corrupt_not_a_panic() {
        let t = mk::tar(&[T::new("a.png", b"AAAA")]);
        // 머리글 중간에서 끊김.
        let mut w = Walker::stream(Cursor::new(t.get(..300).unwrap().to_vec()));
        assert_eq!(
            w.next(&ctx()).err().map(|e| e.kind),
            Some(ErrorKind::Corrupt)
        );
        assert!(
            w.next(&ctx()).unwrap().is_none(),
            "오류 뒤에는 더 내놓지 않는다"
        );
        // 검사합이 틀림.
        let mut bad = t.clone();
        if let Some(b) = bad.get_mut(10) {
            *b ^= 0xFF;
        }
        let mut w = Walker::stream(Cursor::new(bad));
        assert_eq!(
            w.next(&ctx()).err().map(|e| e.kind),
            Some(ErrorKind::Corrupt)
        );
        // 확장 머리글만 있고 항목이 없다.
        let only = mk::tar(&[T::raw(b"x", b"name\0").kind(b'L')]);
        let mut w = Walker::stream(Cursor::new(only));
        assert_eq!(
            w.next(&ctx()).err().map(|e| e.kind),
            Some(ErrorKind::Corrupt)
        );
    }

    #[test]
    fn seeking_and_streaming_walks_agree_and_data_positions_are_exact() {
        let t = mk::tar(&[T::new("a.png", b"AAAA"), T::new("b.png", &[7u8; 700])]);
        let walk = |mut w: Walker<Cursor<Vec<u8>>>| {
            let mut out = Vec::new();
            while let Some(r) = w.next(&ctx()).unwrap() {
                out.push((r.name, r.size, r.data_pos));
            }
            out
        };
        let a = walk(Walker::stream(Cursor::new(t.clone())));
        let b = walk(Walker::seekable(Cursor::new(t.clone())));
        assert_eq!(a, b);
        assert_eq!(a.iter().map(|x| x.2).collect::<Vec<_>>(), [512, 1536]);
        assert_eq!(t.get(1536..1543), Some(&[7u8; 7][..]));
    }

    #[test]
    fn data_is_read_through_with_data_and_the_rest_is_skipped() {
        let t = mk::tar(&[T::new("a.png", &[1u8; 900]), T::new("b.png", b"BB")]);
        let mut w = Walker::stream(Cursor::new(t));
        let a = w.next(&ctx()).unwrap().unwrap();
        let head = w
            .with_data(|r| {
                let mut b = [0u8; 10];
                r.read_exact(&mut b).map_err(from_io)?;
                Ok(b)
            })
            .unwrap();
        assert_eq!((a.size, head), (900, [1u8; 10]));
        let b = w.next(&ctx()).unwrap().unwrap();
        assert_eq!(b.name, b"b.png");
        assert_eq!(
            w.with_data(|r| {
                let mut v = Vec::new();
                r.read_to_end(&mut v).map_err(from_io)?;
                Ok(v)
            })
            .unwrap(),
            b"BB"
        );
        assert!(w.next(&ctx()).unwrap().is_none());
    }
}
