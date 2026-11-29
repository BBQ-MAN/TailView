//! M9a 시험용 파일 조립기: 코드로 TIFF·TGA·PNM·ICO·PCX·DDS·CgBI를 바이트 단위로 만든다(저장소에 파일을 두지 않는다).

use std::io::Write as _;

/// 시험 이미지: 가로 x는 R, 세로 y는 G, B는 고정 77. 8비트 RGB 바이트(행 우선).
pub fn rgb_bytes(w: u32, h: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for y in 0..h {
        for x in 0..w {
            v.extend_from_slice(&[
                (x * 255 / w.max(2).saturating_sub(1)) as u8,
                (y * 255 / h.max(2).saturating_sub(1)) as u8,
                77,
            ]);
        }
    }
    v
}

// ---- TIFF -----------------------------------------------------------------------------

#[derive(Clone)]
pub struct TiffSpec {
    pub w: u32,
    pub h: u32,
    pub spp: u16,
    pub bits: u16,
    /// 2 = RGB, 1 = 검정이 0인 회색.
    pub photometric: u16,
    /// 1 없음, 5 LZW, 8 Deflate, 32773 PackBits.
    pub compression: u16,
    /// 비압축 스트립 바이트(행 우선).
    pub raw: Vec<u8>,
    pub orientation: Option<u16>,
    pub icc: Option<Vec<u8>>,
    /// ICC 태그의 TIFF 자료형(1 BYTE, 7 UNDEFINED).
    pub icc_type: u16,
    pub alpha: bool,
    pub big_endian: bool,
    /// StripByteCounts를 이 값으로 속인다.
    pub fake_strip_len: Option<u32>,
}

impl TiffSpec {
    pub fn rgb(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            spp: 3,
            bits: 8,
            photometric: 2,
            compression: 1,
            raw: rgb_bytes(w, h),
            orientation: None,
            icc: None,
            icc_type: 1,
            alpha: false,
            big_endian: false,
            fake_strip_len: None,
        }
    }
}

fn put16(o: &mut Vec<u8>, v: u16, be: bool) {
    o.extend_from_slice(&if be { v.to_be_bytes() } else { v.to_le_bytes() });
}

fn put32(o: &mut Vec<u8>, v: u32, be: bool) {
    o.extend_from_slice(&if be { v.to_be_bytes() } else { v.to_le_bytes() });
}

pub fn packbits(data: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for c in data.chunks(128) {
        o.push((c.len() - 1) as u8);
        o.extend_from_slice(c);
    }
    o
}

/// 표를 만들지 않는 LZW: 200 코드마다 Clear를 넣어 폭이 9비트에 머문다(TIFF: MSB 먼저).
pub fn lzw_literals(data: &[u8]) -> Vec<u8> {
    let mut bits: Vec<(u16, u8)> = vec![(256, 9)];
    for (i, &b) in data.iter().enumerate() {
        if i > 0 && i % 200 == 0 {
            bits.push((256, 9));
        }
        bits.push((u16::from(b), 9));
    }
    bits.push((257, 9));
    let (mut out, mut acc, mut n) = (Vec::new(), 0u32, 0u32);
    for (code, w) in bits {
        acc = (acc << w) | u32::from(code);
        n += u32::from(w);
        while n >= 8 {
            out.push((acc >> (n - 8)) as u8);
            n -= 8;
        }
    }
    if n > 0 {
        out.push((acc << (8 - n)) as u8);
    }
    out
}

pub fn zlib(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// IFD와 그 뒤 데이터(파일 오프셋 `ifd_off`에서 시작). 다음 IFD 오프셋은 `next`.
pub fn tiff_page(s: &TiffSpec, ifd_off: u32, next: u32) -> Vec<u8> {
    let be = s.big_endian;
    let strip = match s.compression {
        5 => lzw_literals(&s.raw),
        8 => zlib(&s.raw),
        32773 => packbits(&s.raw),
        _ => s.raw.clone(),
    };
    // (태그, 형식, 개수, 값 또는 오프셋 표지)
    enum V {
        Short(u16),
        Long(u32),
        Blob(Vec<u8>, u16, u32),
    }
    let mut tags: Vec<(u16, V)> = vec![
        (256, V::Long(s.w)),
        (257, V::Long(s.h)),
        (
            258,
            if s.spp == 1 {
                V::Short(s.bits)
            } else {
                let mut b = Vec::new();
                for _ in 0..s.spp {
                    put16(&mut b, s.bits, be);
                }
                V::Blob(b, 3, u32::from(s.spp))
            },
        ),
        (259, V::Short(s.compression)),
        (262, V::Short(s.photometric)),
        (273, V::Long(0)), // 아래에서 오프셋을 채운다
        (277, V::Short(s.spp)),
        (278, V::Long(s.h)),
        (279, V::Long(s.fake_strip_len.unwrap_or(strip.len() as u32))),
    ];
    if let Some(o) = s.orientation {
        tags.push((274, V::Short(o)));
    }
    if s.alpha {
        tags.push((338, V::Short(2)));
    }
    if let Some(icc) = &s.icc {
        tags.push((34675, V::Blob(icc.clone(), s.icc_type, icc.len() as u32)));
    }
    tags.sort_by_key(|t| t.0);
    let n = tags.len() as u32;
    let data_start = ifd_off + 2 + 12 * n + 4;
    let mut extra: Vec<u8> = Vec::new();
    let mut ifd = Vec::new();
    put16(&mut ifd, n as u16, be);
    for (tag, v) in tags {
        put16(&mut ifd, tag, be);
        match v {
            V::Short(x) => {
                put16(&mut ifd, 3, be);
                put32(&mut ifd, 1, be);
                put16(&mut ifd, x, be);
                put16(&mut ifd, 0, be);
            }
            V::Long(x) => {
                put16(&mut ifd, 4, be);
                put32(&mut ifd, 1, be);
                // 스트립 오프셋은 모든 부가 데이터 다음(= 스트립을 맨 뒤에 둔다): 나중에 고친다.
                put32(&mut ifd, if tag == 273 { u32::MAX } else { x }, be);
            }
            V::Blob(b, ty, count) => {
                put16(&mut ifd, ty, be);
                put32(&mut ifd, count, be);
                if b.len() <= 4 {
                    let mut c = b.clone();
                    c.resize(4, 0);
                    ifd.extend_from_slice(&c);
                } else {
                    put32(&mut ifd, data_start + extra.len() as u32, be);
                    extra.extend_from_slice(&b);
                    if extra.len() % 2 == 1 {
                        extra.push(0);
                    }
                }
            }
        }
    }
    put32(&mut ifd, next, be);
    let strip_off = data_start + extra.len() as u32;
    // 273의 자리표시자(u32::MAX)를 실제 오프셋으로 바꾼다.
    let mut i = 2;
    while i + 12 <= ifd.len() {
        let tag = if be {
            u16::from_be_bytes([ifd[i], ifd[i + 1]])
        } else {
            u16::from_le_bytes([ifd[i], ifd[i + 1]])
        };
        if tag == 273 {
            let mut v = Vec::new();
            put32(&mut v, strip_off, be);
            ifd[i + 8..i + 12].copy_from_slice(&v);
        }
        i += 12;
    }
    let mut out = ifd;
    out.extend_from_slice(&extra);
    out.extend_from_slice(&strip);
    out
}

pub fn tiff_header(be: bool) -> Vec<u8> {
    let mut h = if be { b"MM".to_vec() } else { b"II".to_vec() };
    put16(&mut h, 42, be);
    put32(&mut h, 8, be);
    h
}

pub fn tiff_bytes(s: &TiffSpec) -> Vec<u8> {
    let mut f = tiff_header(s.big_endian);
    f.extend(tiff_page(s, 8, 0));
    f
}

// ---- TGA ------------------------------------------------------------------------------

/// 18바이트 TGA 머리.
pub fn tga_header(image_type: u8, w: u16, h: u16, depth: u8, descriptor: u8) -> Vec<u8> {
    let mut v = vec![0, 0, image_type, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    v.extend_from_slice(&w.to_le_bytes());
    v.extend_from_slice(&h.to_le_bytes());
    v.push(depth);
    v.push(descriptor);
    v
}

pub const TGA_FOOTER: &[u8; 26] = b"\0\0\0\0\0\0\0\0TRUEVISION-XFILE.\0";

// ---- ICO ------------------------------------------------------------------------------

/// PNG 항목들로 ICO를 만든다. (너비, 높이, 비트 수, PNG 바이트).
pub fn ico_of_pngs(entries: &[(u8, u8, u16, Vec<u8>)]) -> Vec<u8> {
    let mut f = vec![0, 0, 1, 0];
    f.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut off = 6 + 16 * entries.len() as u32;
    for (w, h, bpp, png) in entries {
        f.extend_from_slice(&[*w, *h, 0, 0, 1, 0]);
        f.extend_from_slice(&bpp.to_le_bytes());
        f.extend_from_slice(&(png.len() as u32).to_le_bytes());
        f.extend_from_slice(&off.to_le_bytes());
        off += png.len() as u32;
    }
    for (_, _, _, png) in entries {
        f.extend_from_slice(png);
    }
    f
}

// ---- PCX ------------------------------------------------------------------------------

pub struct PcxSpec {
    pub w: u16,
    pub h: u16,
    pub bpp: u8,
    pub planes: u8,
    pub bytes_per_line: u16,
    pub version: u8,
    pub header_palette: [u8; 48],
    /// 이미 RLE로 부호화된 데이터.
    pub data: Vec<u8>,
    /// 256색 팔레트(0x0C 표지 뒤 768바이트). `None`이면 붙이지 않는다.
    pub palette256: Option<Vec<u8>>,
}

pub fn pcx_bytes(s: &PcxSpec) -> Vec<u8> {
    let mut h = vec![10, s.version, 1, s.bpp];
    h.extend_from_slice(&0u16.to_le_bytes());
    h.extend_from_slice(&0u16.to_le_bytes());
    h.extend_from_slice(&(s.w - 1).to_le_bytes());
    h.extend_from_slice(&(s.h - 1).to_le_bytes());
    h.extend_from_slice(&72u16.to_le_bytes());
    h.extend_from_slice(&72u16.to_le_bytes());
    h.extend_from_slice(&s.header_palette);
    h.push(0);
    h.push(s.planes);
    h.extend_from_slice(&s.bytes_per_line.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.resize(128, 0);
    h.extend_from_slice(&s.data);
    if let Some(p) = &s.palette256 {
        h.push(0x0C);
        h.extend_from_slice(p);
    }
    h
}

/// RLE 부호화(최소): 같은 값이 이어지면 런, 값이 0xC0 이상이면 길이 1 런으로 감싼다.
pub fn pcx_rle(data: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let v = data[i];
        let mut n = 1;
        while i + n < data.len() && data[i + n] == v && n < 63 {
            n += 1;
        }
        if n > 1 || v >= 0xC0 {
            o.push(0xC0 | n as u8);
        }
        o.push(v);
        i += n;
    }
    o
}

// ---- DDS ------------------------------------------------------------------------------

/// DDS 머리 조립 인자.
pub struct DdsHdr<'a> {
    pub w: u32,
    pub h: u32,
    pub depth: u32,
    pub mips: u32,
    pub fourcc: Option<&'a [u8; 4]>,
    /// DX10 머리의 DXGI 형식(`fourcc`가 `DX10`일 때).
    pub dxgi: Option<u32>,
    /// 비압축 R8G8B8A8 마스크.
    pub rgba_masks: bool,
    pub cube: bool,
    /// 머리의 배열 크기(DX10).
    pub array_size: u32,
}

impl Default for DdsHdr<'_> {
    fn default() -> Self {
        Self {
            w: 4,
            h: 4,
            depth: 1,
            mips: 1,
            fourcc: None,
            dxgi: None,
            rgba_masks: false,
            cube: false,
            array_size: 1,
        }
    }
}

/// DDS 머리(128바이트) + 선택적 DX10 머리(20바이트).
pub fn dds_header(d: &DdsHdr) -> Vec<u8> {
    let mut v = b"DDS ".to_vec();
    let mut flags = 0x1 | 0x2 | 0x4 | 0x1000; // CAPS|HEIGHT|WIDTH|PIXELFORMAT
    if d.mips > 1 {
        flags |= 0x2_0000;
    }
    if d.depth > 1 {
        flags |= 0x80_0000;
    }
    for x in [124u32, flags, d.h, d.w, 0, d.depth, d.mips] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v.extend_from_slice(&[0u8; 44]); // reserved1[11]
    v.extend_from_slice(&32u32.to_le_bytes()); // DDS_PIXELFORMAT
    if let Some(cc) = d.fourcc {
        v.extend_from_slice(&4u32.to_le_bytes()); // DDPF_FOURCC
        v.extend_from_slice(cc);
        v.extend_from_slice(&[0u8; 20]);
    } else if d.rgba_masks {
        v.extend_from_slice(&0x41u32.to_le_bytes()); // RGB|ALPHAPIXELS
        v.extend_from_slice(&0u32.to_le_bytes());
        for m in [32u32, 0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000] {
            v.extend_from_slice(&m.to_le_bytes());
        }
    } else {
        v.extend_from_slice(&[0u8; 24]);
    }
    let caps2 = if d.cube { 0xFE00 | 0x200 } else { 0 };
    for x in [0x1000u32, caps2, 0, 0, 0] {
        v.extend_from_slice(&x.to_le_bytes()); // caps, caps2, caps3, caps4, reserved2
    }
    if let Some(dxgi) = d.dxgi {
        let dim = if d.depth > 1 { 4u32 } else { 3 }; // TEXTURE3D / TEXTURE2D
        let misc = if d.cube { 4u32 } else { 0 };
        for x in [dxgi, dim, misc, d.array_size, 0] {
            v.extend_from_slice(&x.to_le_bytes());
        }
    }
    v
}

/// 4x4 BC1 블록: 단색(RGB565 색 하나, 인덱스 0).
pub fn bc1_solid(rgb565: u16) -> [u8; 8] {
    let c = rgb565.to_le_bytes();
    [c[0], c[1], c[0], c[1], 0, 0, 0, 0]
}

/// BC7 mode 6 단색 블록: 끝점 두 개가 같고(각 7비트 + p비트) 인덱스는 0 → 모든 픽셀이 (r,g,b,a) 그대로(8비트 값의 LSB는 p비트).
pub fn bc7_solid(r: u8, g: u8, b: u8, a: u8) -> [u8; 16] {
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |v: u32, n: u32| {
        for i in 0..n {
            bits.push((v >> i) & 1 == 1);
        }
    };
    put(0b100_0000, 7); // mode 6: 0 0 0 0 0 0 1 (LSB 먼저)
    for c in [r, g, b, a] {
        put(u32::from(c >> 1), 7); // 끝점 0
        put(u32::from(c >> 1), 7); // 끝점 1
    }
    // 위 루프는 채널별로 (끝점0, 끝점1)을 번갈아 넣었다: 규격 순서도 R0 R1 G0 G1 B0 B1 A0 A1.
    put(u32::from(r & 1), 1); // p비트 둘(끝점 0·1). 규격상 p비트가 마지막 비트를 정한다.
    put(u32::from(r & 1), 1);
    while bits.len() < 128 {
        bits.push(false);
    }
    let mut out = [0u8; 16];
    for (i, b) in bits.iter().enumerate().take(128) {
        if *b {
            out[i / 8] |= 1 << (i % 8);
        }
    }
    out
}

/// BC6H mode 11(`00011`, 끝점 10비트 둘, 파티션 없음) 단색 블록: 끝점 0 = (r,g,b) 10비트 값, 인덱스 모두 0.
pub fn bc6h_solid(r: u16, g: u16, b: u16) -> [u8; 16] {
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |v: u32, n: u32| {
        for i in 0..n {
            bits.push((v >> i) & 1 == 1);
        }
    };
    put(0b00011, 5);
    for c in [r, g, b] {
        put(u32::from(c), 10); // rw gw bw
    }
    for c in [r, g, b] {
        put(u32::from(c), 10); // rx gx bx (두 번째 끝점, 인덱스 0이라 쓰이지 않는다)
    }
    while bits.len() < 128 {
        bits.push(false);
    }
    let mut out = [0u8; 16];
    for (i, b) in bits.iter().enumerate().take(128) {
        if *b {
            out[i / 8] |= 1 << (i % 8);
        }
    }
    out
}

// ---- CgBI PNG -------------------------------------------------------------------------

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut c = (data.len() as u32).to_be_bytes().to_vec();
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    let crc = crate::testutil::crc32(&body);
    c.extend_from_slice(&body);
    c.extend_from_slice(&crc.to_be_bytes());
    c
}

/// 순수 deflate(zlib 머리·adler 없음).
pub fn raw_deflate(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// 애플 CgBI PNG: `pixels`는 straight RGBA(행 우선). BGRA·미리 곱한 알파로 바꾸고 필터 0을 붙여 순수 deflate로 싼다.
/// `color_type`이 2면 RGB(알파 없음, BGR 순서), 6이면 RGBA.
pub fn cgbi_png(w: u32, h: u32, color_type: u8, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..h {
        raw.push(0); // 필터 없음
        for x in 0..w {
            let [r, g, b, a] = pixels[(y * w + x) as usize];
            let pm = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
            if color_type == 6 {
                raw.extend_from_slice(&[pm(b), pm(g), pm(r), a]);
            } else {
                raw.extend_from_slice(&[b, g, r]);
            }
        }
    }
    cgbi_png_raw(w, h, color_type, &raw_deflate(&raw))
}

/// 압축된 IDAT 바이트를 그대로 넣는 CgBI PNG.
pub fn cgbi_png_raw(w: u32, h: u32, color_type: u8, idat: &[u8]) -> Vec<u8> {
    let mut f = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    f.extend(png_chunk(b"CgBI", &[0x50, 0x00, 0x20, 0x06]));
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
    f.extend(png_chunk(b"IHDR", &ihdr));
    f.extend(png_chunk(b"IDAT", idat));
    f.extend(png_chunk(b"IEND", &[]));
    f
}

// ---- 공통 --------------------------------------------------------------------------------

/// 시한 안에 끝나지 않으면(멈춤) 시험을 실패시킨다.
pub fn limited<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .expect("시한 안에 끝나지 않음(멈춤 또는 패닉)")
}

/// PNG 필터를 적용한다(복원의 반대): `kind` 0~4.
pub fn png_filter(kind: u8, cur: &[u8], prev: &[u8], bpp: usize) -> Vec<u8> {
    let paeth = |a: i32, b: i32, c: i32| {
        let p = a + b - c;
        let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
        if pa <= pb && pa <= pc {
            a
        } else if pb <= pc {
            b
        } else {
            c
        }
    };
    (0..cur.len())
        .map(|i| {
            let a = if i >= bpp { i32::from(cur[i - bpp]) } else { 0 };
            let b = i32::from(prev[i]);
            let c = if i >= bpp {
                i32::from(prev[i - bpp])
            } else {
                0
            };
            let pred = match kind {
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => paeth(a, b, c),
                _ => 0,
            };
            (i32::from(cur[i]) - pred) as u8
        })
        .collect()
}

/// `cgbi_png`와 같되 줄마다 필터 종류를 돌려 가며(0,1,2,3,4,…) 쓴다.
pub fn cgbi_png_filtered(w: u32, h: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut prev = vec![0u8; (w * 4) as usize];
    for y in 0..h {
        let mut row = Vec::new();
        for x in 0..w {
            let [r, g, b, a] = pixels[(y * w + x) as usize];
            let pm = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
            row.extend_from_slice(&[pm(b), pm(g), pm(r), a]);
        }
        let kind = (y % 5) as u8;
        raw.push(kind);
        raw.extend(png_filter(kind, &row, &prev, 4));
        prev = row;
    }
    cgbi_png_raw(w, h, 6, &raw_deflate(&raw))
}
