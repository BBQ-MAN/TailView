//! 시험용 애니메이션 파일 생성기. 합성(disposal·blend)을 정확히 시험하려고 바이트를 직접 짠다.

use image::{ExtendedColorType, ImageEncoder};

// ---- GIF ---------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct GifFrame {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    /// 팔레트 색인(0~3), 행 우선.
    pub idx: Vec<u8>,
    pub delay_cs: u16,
    /// 0 지정 안 함, 1 유지, 2 배경, 3 이전.
    pub disposal: u8,
    pub transparent: Option<u8>,
}

impl GifFrame {
    pub fn solid(x: u16, y: u16, w: u16, h: u16, color: u8, disposal: u8) -> Self {
        Self {
            x,
            y,
            w,
            h,
            idx: vec![color; usize::from(w) * usize::from(h)],
            delay_cs: 10,
            disposal,
            transparent: None,
        }
    }
}

/// 색인마다 `CLEAR, 색인`을 내보내 코드 폭이 3비트로 고정되는 LZW(최소 코드 크기 2).
fn lzw(idx: &[u8]) -> Vec<u8> {
    let (mut out, mut acc, mut nbits) = (Vec::new(), 0u32, 0u32);
    let mut put = |code: u32| {
        acc |= code << nbits;
        nbits += 3;
        while nbits >= 8 {
            out.push((acc & 0xFF) as u8);
            acc >>= 8;
            nbits -= 8;
        }
    };
    for &i in idx {
        put(4);
        put(u32::from(i));
    }
    put(4);
    put(5);
    if nbits > 0 {
        out.push((acc & 0xFF) as u8);
    }
    out
}

/// 4색 팔레트 GIF. `loops`가 `Some(n)`이면 NETSCAPE 반복 확장(0 무한).
pub fn gif(
    w: u16,
    h: u16,
    palette: [[u8; 3]; 4],
    loops: Option<u16>,
    frames: &[GifFrame],
) -> Vec<u8> {
    let mut o = b"GIF89a".to_vec();
    o.extend(w.to_le_bytes());
    o.extend(h.to_le_bytes());
    o.extend([0x80 | 0x01, 0, 0]); // 전역 색 표 있음, 4색
    palette.iter().for_each(|c| o.extend(c));
    if let Some(n) = loops {
        o.extend([0x21, 0xFF, 11]);
        o.extend(b"NETSCAPE2.0");
        o.extend([3, 1]);
        o.extend(n.to_le_bytes());
        o.push(0);
    }
    for f in frames {
        let flags = (f.disposal << 2) | u8::from(f.transparent.is_some());
        o.extend([0x21, 0xF9, 4, flags]);
        o.extend(f.delay_cs.to_le_bytes());
        o.extend([f.transparent.unwrap_or(0), 0]);
        o.push(0x2C);
        for v in [f.x, f.y, f.w, f.h] {
            o.extend(v.to_le_bytes());
        }
        o.extend([0, 2]); // 지역 색 표 없음, 최소 코드 크기 2
        for chunk in lzw(&f.idx).chunks(255) {
            o.push(chunk.len() as u8);
            o.extend(chunk);
        }
        o.push(0);
    }
    o.push(0x3B);
    o
}

/// 프레임 `n`개의 1×1 GIF(프레임 수 폭탄 시험용).
pub fn tiny_gif(n: usize) -> Vec<u8> {
    let frames: Vec<GifFrame> = (0..n).map(|_| GifFrame::solid(0, 0, 1, 1, 1, 1)).collect();
    gif(1, 1, [[0; 3]; 4], Some(0), &frames)
}

// ---- APNG --------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct ApFrame {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub delay_num: u16,
    pub delay_den: u16,
    /// 0 없음, 1 배경, 2 이전.
    pub dispose: u8,
    /// 0 소스, 1 오버.
    pub blend: u8,
}

impl ApFrame {
    pub fn solid(x: u32, y: u32, w: u32, h: u32, c: [u8; 4], dispose: u8, blend: u8) -> Self {
        Self {
            x,
            y,
            w,
            h,
            rgba: c.repeat((w * h) as usize),
            delay_num: 1,
            delay_den: 10,
            dispose,
            blend,
        }
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(&body);
    out.extend(crc32(&body).to_be_bytes());
}

/// 저장만 하는 zlib 스트림.
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut o = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, b) in blocks.iter().enumerate() {
        o.push(u8::from(i + 1 == blocks.len()));
        o.extend((b.len() as u16).to_le_bytes());
        o.extend((!(b.len() as u16)).to_le_bytes());
        o.extend(*b);
    }
    let (mut a, mut s) = (1u32, 0u32);
    for &b in raw {
        a = (a + u32::from(b)) % 65_521;
        s = (s + a) % 65_521;
    }
    o.extend(((s << 16) | a).to_be_bytes());
    o
}

fn scanlines(rgba: &[u8], w: u32) -> Vec<u8> {
    let mut raw = Vec::new();
    for row in rgba.chunks((w * 4) as usize) {
        raw.push(0);
        raw.extend(row);
    }
    raw
}

/// RGBA8 APNG. 첫 프레임은 캔버스 전체(IDAT)이고 애니메이션에 포함된다. `num_frames`는 acTL에 적을 값(거짓말 시험용).
pub fn apng_with(w: u32, h: u32, plays: u32, num_frames: u32, frames: &[ApFrame]) -> Vec<u8> {
    let mut o = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut o, b"IHDR", &ihdr);
    let mut actl = Vec::new();
    actl.extend(num_frames.to_be_bytes());
    actl.extend(plays.to_be_bytes());
    chunk(&mut o, b"acTL", &actl);
    let mut seq = 0u32;
    for (i, f) in frames.iter().enumerate() {
        let mut fc = Vec::new();
        for v in [seq, f.w, f.h, f.x, f.y] {
            fc.extend(v.to_be_bytes());
        }
        fc.extend(f.delay_num.to_be_bytes());
        fc.extend(f.delay_den.to_be_bytes());
        fc.extend([f.dispose, f.blend]);
        chunk(&mut o, b"fcTL", &fc);
        seq += 1;
        let z = zlib_stored(&scanlines(&f.rgba, f.w));
        if i == 0 {
            chunk(&mut o, b"IDAT", &z);
        } else {
            let mut fd = seq.to_be_bytes().to_vec();
            fd.extend(z);
            chunk(&mut o, b"fdAT", &fd);
            seq += 1;
        }
    }
    chunk(&mut o, b"IEND", &[]);
    o
}

pub fn apng(w: u32, h: u32, plays: u32, frames: &[ApFrame]) -> Vec<u8> {
    apng_with(w, h, plays, frames.len() as u32, frames)
}

// ---- WebP --------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct WpFrame {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub duration_ms: u32,
    pub dispose_bg: bool,
    /// `true`면 알파 혼합, `false`면 덮어쓰기.
    pub blend: bool,
}

impl WpFrame {
    pub fn solid(
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        c: [u8; 4],
        dispose_bg: bool,
        blend: bool,
    ) -> Self {
        Self {
            x,
            y,
            w,
            h,
            rgba: c.repeat((w * h) as usize),
            duration_ms: 100,
            dispose_bg,
            blend,
        }
    }
}

fn riff_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend(kind);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

fn le24(v: u32) -> [u8; 3] {
    [v as u8, (v >> 8) as u8, (v >> 16) as u8]
}

pub fn webp(w: u32, h: u32, loops: u16, frames: &[WpFrame]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    let mut vp8x = vec![0x12, 0, 0, 0]; // 애니메이션 + 알파
    vp8x.extend(le24(w - 1));
    vp8x.extend(le24(h - 1));
    riff_chunk(&mut body, b"VP8X", &vp8x);
    let mut anim = vec![0, 0, 0, 0];
    anim.extend(loops.to_le_bytes());
    riff_chunk(&mut body, b"ANIM", &anim);
    for f in frames {
        let mut enc = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut enc)
            .write_image(&f.rgba, f.w, f.h, ExtendedColorType::Rgba8)
            .unwrap();
        let mut d = Vec::new();
        d.extend(le24(f.x / 2));
        d.extend(le24(f.y / 2));
        d.extend(le24(f.w - 1));
        d.extend(le24(f.h - 1));
        d.extend(le24(f.duration_ms));
        d.push(u8::from(f.dispose_bg) | (u8::from(!f.blend) << 1));
        d.extend(&enc[12..]); // RIFF 머리(12바이트)를 떼면 VP8L 청크
        riff_chunk(&mut body, b"ANMF", &d);
    }
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}
