//! M9b 시험용 파일 조립기: 코드로 PSD·PSB와 JPEG 2000 JP2 컨테이너를 바이트 단위로 만든다(저장소에 파일을 두지 않는다).

use super::testgen::{packbits, zlib};

/// PSD·PSB 한 장. `planar`는 채널 우선(채널 0의 모든 줄, 채널 1의 …) 큰 엔디언 원본 바이트.
#[derive(Clone)]
pub struct PsdSpec {
    pub psb: bool,
    pub w: u32,
    pub h: u32,
    pub depth: u16,
    pub mode: u16,
    pub channels: u16,
    /// 0 원본, 1 RLE, 2 ZIP, 3 ZIP + 예측.
    pub compression: u16,
    pub planar: Vec<u8>,
    pub color_data: Vec<u8>,
    pub icc: Option<Vec<u8>>,
    /// `None`이면 레이어 구역이 비어 있다. `Some(n)`이면 레이어 수 칸이 n(음수 = 첫 알파가 투명도).
    pub layer_count: Option<i16>,
    /// ICC(1039) 말고 더 넣을 이미지 리소스(ID, 자료).
    pub resources: Vec<(u16, Vec<u8>)>,
}

impl PsdSpec {
    pub fn new(mode: u16, depth: u16, channels: u16, w: u32, h: u32, planar: Vec<u8>) -> Self {
        Self {
            psb: false,
            w,
            h,
            depth,
            mode,
            channels,
            compression: 0,
            planar,
            color_data: Vec::new(),
            icc: None,
            layer_count: None,
            resources: Vec::new(),
        }
    }
    pub fn row_bytes(&self) -> usize {
        (self.w as usize * usize::from(self.depth)).div_ceil(8)
    }
}

fn u32be(v: u32) -> [u8; 4] {
    v.to_be_bytes()
}

/// 길이 칸(PSD 4바이트, PSB 8바이트).
fn len_field(psb: bool, v: u64) -> Vec<u8> {
    if psb {
        v.to_be_bytes().to_vec()
    } else {
        u32be(v as u32).to_vec()
    }
}

/// ZIP 예측기(줄마다): 8비트는 바이트 차분, 16비트는 u16 차분, 32비트 부동소수는 바이트 평면으로 섞은 뒤 바이트 차분.
fn predict(row: &[u8], depth: u16, w: usize) -> Vec<u8> {
    match depth {
        16 => {
            let v: Vec<u16> = row
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect();
            let mut out = Vec::new();
            for i in 0..v.len() {
                let d = v[i].wrapping_sub(if i > 0 { v[i - 1] } else { 0 });
                out.extend_from_slice(&d.to_be_bytes());
            }
            out
        }
        32 => {
            let mut shuffled = vec![0u8; row.len()];
            for x in 0..w {
                for k in 0..4 {
                    shuffled[k * w + x] = row[x * 4 + k];
                }
            }
            let mut out = shuffled.clone();
            for i in (1..out.len()).rev() {
                out[i] = shuffled[i].wrapping_sub(shuffled[i - 1]);
            }
            out
        }
        _ => {
            let mut out = row.to_vec();
            for i in (1..out.len()).rev() {
                out[i] = row[i].wrapping_sub(row[i - 1]);
            }
            out
        }
    }
}

/// 병합 이미지 구역(압축 칸 + 데이터).
pub fn psd_image_data(s: &PsdSpec) -> Vec<u8> {
    let rb = s.row_bytes();
    let rows: Vec<&[u8]> = s.planar.chunks(rb.max(1)).collect();
    let mut o = s.compression.to_be_bytes().to_vec();
    match s.compression {
        0 => o.extend_from_slice(&s.planar),
        1 => {
            let packed: Vec<Vec<u8>> = rows.iter().map(|r| packbits(r)).collect();
            for p in &packed {
                if s.psb {
                    o.extend_from_slice(&u32be(p.len() as u32));
                } else {
                    o.extend_from_slice(&(p.len() as u16).to_be_bytes());
                }
            }
            for p in &packed {
                o.extend_from_slice(p);
            }
        }
        _ => {
            let raw: Vec<u8> = if s.compression == 3 {
                rows.iter()
                    .flat_map(|r| predict(r, s.depth, s.w as usize))
                    .collect()
            } else {
                s.planar.clone()
            };
            o.extend_from_slice(&zlib(&raw));
        }
    }
    o
}

/// 머리 26바이트.
pub fn psd_header(s: &PsdSpec) -> Vec<u8> {
    let mut o = b"8BPS".to_vec();
    o.extend_from_slice(&(if s.psb { 2u16 } else { 1u16 }).to_be_bytes());
    o.extend_from_slice(&[0; 6]);
    o.extend_from_slice(&s.channels.to_be_bytes());
    o.extend_from_slice(&u32be(s.h));
    o.extend_from_slice(&u32be(s.w));
    o.extend_from_slice(&s.depth.to_be_bytes());
    o.extend_from_slice(&s.mode.to_be_bytes());
    o
}

/// 이미지 리소스 블록 하나(8BIM, 빈 이름).
pub fn psd_resource(id: u16, data: &[u8]) -> Vec<u8> {
    let mut o = b"8BIM".to_vec();
    o.extend_from_slice(&id.to_be_bytes());
    o.extend_from_slice(&[0, 0]); // 빈 파스칼 이름 + 짝수 채움
    o.extend_from_slice(&u32be(data.len() as u32));
    o.extend_from_slice(data);
    if data.len() % 2 == 1 {
        o.push(0);
    }
    o
}

/// 구역(머리 뒤)을 모두 붙인 파일.
pub fn psd_bytes(s: &PsdSpec) -> Vec<u8> {
    let mut o = psd_header(s);
    o.extend_from_slice(&u32be(s.color_data.len() as u32));
    o.extend_from_slice(&s.color_data);
    let mut res = Vec::new();
    if let Some(icc) = &s.icc {
        res.extend(psd_resource(1039, icc));
    }
    for (id, data) in &s.resources {
        res.extend(psd_resource(*id, data));
    }
    o.extend_from_slice(&u32be(res.len() as u32));
    o.extend_from_slice(&res);
    match s.layer_count {
        None => o.extend_from_slice(&len_field(s.psb, 0)),
        Some(n) => {
            let mut lm = len_field(s.psb, 2); // 레이어 정보 길이
            lm.extend_from_slice(&n.to_be_bytes());
            lm.extend_from_slice(&u32be(0)); // 전역 마스크 길이
            o.extend_from_slice(&len_field(s.psb, lm.len() as u64));
            o.extend_from_slice(&lm);
        }
    }
    o.extend_from_slice(&psd_image_data(s));
    o
}

/// 채널 우선 평면 바이트: 채널 c의 (x, y) 값을 `f`로 만든다(8비트).
pub fn planes8(w: u32, h: u32, channels: u16, f: impl Fn(u16, u32, u32) -> u8) -> Vec<u8> {
    let mut v = Vec::new();
    for c in 0..channels {
        for y in 0..h {
            for x in 0..w {
                v.push(f(c, x, y));
            }
        }
    }
    v
}

// ---- JPEG 2000 JP2 컨테이너 -------------------------------------------------------------------

fn jp2_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut o = u32be(8 + payload.len() as u32).to_vec();
    o.extend_from_slice(kind);
    o.extend_from_slice(payload);
    o
}

/// J2K 코드스트림을 JP2 파일로 감싼다. `ihdr`의 크기·성분 수·비트 수와 `colr`(열거 색 공간 또는 ICC)을 넣는다.
pub fn jp2_wrap(
    codestream: &[u8],
    w: u32,
    h: u32,
    nc: u16,
    bpc: u8,
    enum_cs: u32,
    icc: Option<&[u8]>,
) -> Vec<u8> {
    let mut f = jp2_box(b"jP  ", &[0x0D, 0x0A, 0x87, 0x0A]);
    f.extend(jp2_box(b"ftyp", b"jp2 \0\0\0\0jp2 "));
    let mut ihdr = u32be(h).to_vec();
    ihdr.extend_from_slice(&u32be(w));
    ihdr.extend_from_slice(&nc.to_be_bytes());
    ihdr.extend_from_slice(&[bpc.saturating_sub(1), 7, 0, 0]);
    let mut jp2h = jp2_box(b"ihdr", &ihdr);
    let mut colr = Vec::new();
    match icc {
        None => {
            colr.extend_from_slice(&[1, 0, 0]);
            colr.extend_from_slice(&u32be(enum_cs));
        }
        Some(p) => {
            colr.extend_from_slice(&[2, 0, 0]);
            colr.extend_from_slice(p);
        }
    }
    jp2h.extend(jp2_box(b"colr", &colr));
    f.extend(jp2_box(b"jp2h", &jp2h));
    f.extend(jp2_box(b"jp2c", codestream));
    f
}

/// SIZ 구역만 있는 J2K 머리(뒤는 잘렸다): 선언 값 검사 시험용.
pub fn j2k_siz(
    xsiz: u32,
    ysiz: u32,
    xtsiz: u32,
    ytsiz: u32,
    comps: &[(u8, u8, u8)],
    ox: u32,
    oy: u32,
) -> Vec<u8> {
    let mut o = vec![0xFF, 0x4F, 0xFF, 0x51];
    o.extend_from_slice(&(38 + 3 * comps.len() as u16).to_be_bytes());
    o.extend_from_slice(&[0, 0]); // Rsiz
    for v in [xsiz, ysiz, ox, oy, xtsiz, ytsiz, 0, 0] {
        o.extend_from_slice(&u32be(v));
    }
    o.extend_from_slice(&(comps.len() as u16).to_be_bytes());
    for &(ssiz, xr, yr) in comps {
        o.extend_from_slice(&[ssiz, xr, yr]);
    }
    o
}
