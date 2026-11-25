//! 디코더에 넘기기 전의 입력 검사(threat-model S2·S7). 모두 입력 범위 안에서만 읽고 `get`·`checked_add`를 쓴다.
//! - PNG iCCP 압축 폭탄: 작게 압축된 프로파일이 풀리면 수백 MiB가 된다. 위험한 청크는 읽지 않고 건너뛴다.
//! - 프로그레시브 JPEG 판별: 디코더 내부 버퍼(계수)가 원본 버퍼보다 커서 예약에 여유를 더해야 한다.

use crate::error::{ErrorKind, ViewerError};
use crate::limits::Limits;
use std::io::{self, BufRead, Read, Seek, SeekFrom};
use std::ops::Range;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];
/// deflate가 낼 수 있는 최대 압축비(약 1032:1). 압축 길이 × 이 값이 ICC 상한 이하면 풀어도 상한을 못 넘는다.
const DEFLATE_MAX_RATIO: u64 = 1032;

/// 풀면 ICC 상한(`max_icc_bytes`)을 넘을 수 있는 PNG iCCP 청크의 전체 범위(길이·종류·CRC 포함).
/// 압축 길이만으로 판정하므로 풀어 보지 않는다. 그 청크를 건너뛰면 "ICC 무시, sRGB로 열기"가 된다.
/// iCCP가 둘 이상이면 png 디코더처럼 손상으로 본다(첫째를 건너뛰어도 둘째가 살아나지 않게).
pub(super) fn iccp_skip_range(
    bytes: &[u8],
    limits: &Limits,
) -> Result<Option<Range<usize>>, ViewerError> {
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Ok(None);
    }
    let (mut pos, mut skip, mut seen) = (PNG_SIGNATURE.len(), None, false);
    loop {
        let Some(head) = pos
            .checked_add(8)
            .and_then(|e| bytes.get(pos..e))
            .and_then(|h| <[u8; 8]>::try_from(h).ok())
        else {
            return Ok(skip);
        };
        let [l0, l1, l2, l3, k0, k1, k2, k3] = head;
        let len = u32::from_be_bytes([l0, l1, l2, l3]);
        let kind = [k0, k1, k2, k3];
        // 길이 칸이 입력보다 크면(거짓 길이·잘림) 더 읽지 않는다. 디코더가 알아서 실패한다.
        let Some(end) = usize::try_from(len)
            .ok()
            .and_then(|l| pos.checked_add(12)?.checked_add(l))
            .filter(|&e| e <= bytes.len())
        else {
            return Ok(skip);
        };
        match &kind {
            b"iCCP" => {
                if std::mem::replace(&mut seen, true) {
                    return Err(ViewerError::new(ErrorKind::Corrupt, "duplicate iCCP"));
                }
                if u64::from(len).saturating_mul(DEFLATE_MAX_RATIO) > limits.max_icc_bytes() {
                    skip = Some(pos..end);
                }
            }
            b"IDAT" | b"IEND" => return Ok(skip),
            _ => {}
        }
        pos = end;
    }
}

/// JPEG이 프로그레시브(SOF2·6·10·14)인가. 첫 SOF 또는 SOS 전까지 마커만 훑는다.
pub(super) fn is_progressive_jpeg(bytes: &[u8]) -> bool {
    let mut pos = 2usize;
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return false;
    }
    loop {
        let (Some(&0xFF), Some(&marker)) = (bytes.get(pos), bytes.get(pos.saturating_add(1)))
        else {
            return false;
        };
        pos += 2;
        match marker {
            0xFF => pos -= 1, // 채움 바이트
            0x01 | 0xD0..=0xD8 => {}
            0xC2 | 0xC6 | 0xCA | 0xCE => return true,
            0xC0 | 0xC1 | 0xC3 | 0xC5 | 0xC7 | 0xC9 | 0xCB | 0xCD | 0xCF | 0xD9 | 0xDA => {
                return false;
            }
            _ => {
                let Some(len) = bytes
                    .get(pos..pos.saturating_add(2))
                    .and_then(|l| <[u8; 2]>::try_from(l).ok())
                else {
                    return false;
                };
                pos = pos.saturating_add(usize::from(u16::from_be_bytes(len)));
            }
        }
    }
}

/// 입력에서 한 범위를 뺀 것처럼 읽히는 `BufRead + Seek`(복사 없음). 범위가 없으면 `Cursor`와 같다.
pub(crate) struct Spliced<'a> {
    head: &'a [u8],
    tail: &'a [u8],
    pos: u64,
}

impl<'a> Spliced<'a> {
    pub(super) fn new(bytes: &'a [u8], skip: Option<Range<usize>>) -> Self {
        let parts = skip.and_then(|r| Some((bytes.get(..r.start)?, bytes.get(r.end..)?)));
        let (head, tail) = parts.unwrap_or((bytes, &[]));
        Self { head, tail, pos: 0 }
    }

    fn total(&self) -> u64 {
        (self.head.len() + self.tail.len()) as u64
    }
}

impl BufRead for Spliced<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        let head_len = self.head.len() as u64;
        let (part, at) = if self.pos < head_len {
            (self.head, self.pos)
        } else {
            (self.tail, self.pos - head_len)
        };
        let at = usize::try_from(at).unwrap_or(usize::MAX);
        Ok(part.get(at..).unwrap_or_default())
    }

    fn consume(&mut self, amt: usize) {
        self.pos = self.pos.saturating_add(amt as u64);
    }
}

impl Read for Spliced<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let chunk = self.fill_buf()?;
        let n = chunk.len().min(buf.len());
        if let (Some(dst), Some(src)) = (buf.get_mut(..n), chunk.get(..n)) {
            dst.copy_from_slice(src);
        }
        self.consume(n);
        Ok(n)
    }
}

impl Seek for Spliced<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(d) => self.total().checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        self.pos = target
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before the start"))?;
        Ok(self.pos)
    }
}
