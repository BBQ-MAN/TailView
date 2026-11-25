//! 테스트 전용 도우미: 임시 폴더, 코드로 만든 이미지·손상 변형.

use image::{DynamicImage, ImageFormat, RgbaImage};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// 드롭할 때 지워지는 임시 폴더.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "tailview-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 가로 x는 R, 세로 y는 G로 변하는 그라디언트. 알파는 `alpha`.
pub fn gradient(w: u32, h: u32, alpha: u8) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([
            (x * 255 / w.max(2).saturating_sub(1)) as u8,
            (y * 255 / h.max(2).saturating_sub(1)) as u8,
            77,
            alpha,
        ])
    })
}

pub fn encode(img: &DynamicImage, fmt: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, fmt).unwrap();
    out.into_inner()
}

pub fn png(w: u32, h: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageRgba8(gradient(w, h, 255)),
        ImageFormat::Png,
    )
}

pub fn jpeg(w: u32, h: u32) -> Vec<u8> {
    encode(
        &DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(gradient(w, h, 255)).to_rgb8()),
        ImageFormat::Jpeg,
    )
}

/// JPEG SOI 바로 뒤에 APP 세그먼트(마커 `0xE0 + n`)를 끼워 넣는다.
pub fn jpeg_with_segment(jpeg: &[u8], marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8, 0xFF, marker];
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// 방향 태그 하나만 가진 리틀엔디언 EXIF APP1 페이로드.
pub fn exif_orientation_payload(value: u16) -> Vec<u8> {
    let mut p = b"Exif\0\0".to_vec();
    p.extend_from_slice(&[b'I', b'I', 42, 0, 8, 0, 0, 0]); // TIFF 머리, IFD0 오프셋 8
    p.extend_from_slice(&1u16.to_le_bytes()); // 항목 수
    p.extend_from_slice(&0x0112u16.to_le_bytes());
    p.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    p.extend_from_slice(&1u32.to_le_bytes());
    p.extend_from_slice(&value.to_le_bytes());
    p.extend_from_slice(&[0, 0]);
    p.extend_from_slice(&0u32.to_le_bytes()); // 다음 IFD 없음
    p
}

pub fn jpeg_with_orientation(w: u32, h: u32, value: u16) -> Vec<u8> {
    jpeg_with_segment(&jpeg(w, h), 0xE1, &exif_orientation_payload(value))
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// PNG IHDR의 너비·높이를 바꾸고 CRC를 고친다(거짓 크기 입력).
pub fn png_with_size(mut png: Vec<u8>, w: u32, h: u32) -> Vec<u8> {
    png[16..20].copy_from_slice(&w.to_be_bytes());
    png[20..24].copy_from_slice(&h.to_be_bytes());
    let crc = crc32(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    png
}

/// 24비트 BMP 머리만 있고 데이터가 없는 파일(거짓 크기 입력).
pub fn bmp_header_only(w: i32, h: i32) -> Vec<u8> {
    let mut b = b"BM".to_vec();
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&h.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&[0; 24]);
    b
}

/// 1x1 PNG에 ICC 프로파일을 iCCP로 넣는다(인코더가 압축한다).
pub fn png_with_icc(profile: Vec<u8>) -> Vec<u8> {
    use image::{ExtendedColorType, ImageEncoder};
    let mut out = Vec::new();
    let mut enc = image::codecs::png::PngEncoder::new(&mut out);
    enc.set_icc_profile(profile).unwrap();
    enc.write_image(&[10, 20, 30, 255], 1, 1, ExtendedColorType::Rgba8)
        .unwrap();
    out
}

/// JPEG의 SOF(프레임 머리) 높이·너비를 바꾼다(거짓 크기 입력).
pub fn jpeg_with_size(mut jpeg: Vec<u8>, w: u16, h: u16) -> Vec<u8> {
    let mut pos = 2;
    while pos + 9 <= jpeg.len() {
        let marker = jpeg[pos + 1];
        if (0xC0..=0xC2).contains(&marker) {
            jpeg[pos + 5..pos + 7].copy_from_slice(&h.to_be_bytes());
            jpeg[pos + 7..pos + 9].copy_from_slice(&w.to_be_bytes());
            return jpeg;
        }
        pos += 2 + usize::from(u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]));
    }
    panic!("SOF 없음");
}

fn riff(chunks: &[u8]) -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&((chunks.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(chunks);
    out
}

fn riff_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut c = kind.to_vec();
    c.extend_from_slice(&(data.len() as u32).to_le_bytes());
    c.extend_from_slice(data);
    if data.len() % 2 == 1 {
        c.push(0);
    }
    c
}

/// 머리만 있는 손실(VP8) WebP: 키프레임 태그 + 시작 코드 + 14비트 크기.
pub fn webp_lossy_header(w: u16, h: u16) -> Vec<u8> {
    let mut d = vec![0x10, 0x02, 0x00, 0x9d, 0x01, 0x2a];
    d.extend_from_slice(&w.to_le_bytes());
    d.extend_from_slice(&h.to_le_bytes());
    riff(&riff_chunk(b"VP8 ", &d))
}

/// 머리만 있는 무손실(VP8L) WebP: 14비트(크기-1) 둘.
pub fn webp_lossless_header(w: u32, h: u32) -> Vec<u8> {
    let header = (w - 1) | ((h - 1) << 14);
    let mut d = vec![0x2f];
    d.extend_from_slice(&header.to_le_bytes());
    riff(&riff_chunk(b"VP8L", &d))
}

/// VP8X 캔버스 크기(24비트, 값-1)를 과대하게 적은 WebP. 안의 VP8L 조각은 1x1이다.
pub fn webp_with_canvas(w: u32, h: u32) -> Vec<u8> {
    let mut x = vec![0u8; 10];
    x[4..7].copy_from_slice(&(w - 1).to_le_bytes()[..3]);
    x[7..10].copy_from_slice(&(h - 1).to_le_bytes()[..3]);
    let mut chunks = riff_chunk(b"VP8X", &x);
    chunks.extend(riff_chunk(b"VP8L", &[0x2f, 0, 0, 0, 0, 0]));
    riff(&chunks)
}

/// 논리 화면 크기를 과대하게 적고 1x1 프레임 하나만 있는 GIF.
pub fn gif_with_screen(w: u16, h: u16) -> Vec<u8> {
    let mut g = b"GIF89a".to_vec();
    g.extend_from_slice(&w.to_le_bytes());
    g.extend_from_slice(&h.to_le_bytes());
    g.extend_from_slice(&[0x80, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF]); // 전역 색표 2칸
    g.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]); // 프레임 1x1
    g.extend_from_slice(&[0x02, 0x02, 0x44, 0x01, 0x00, 0x3B]); // LZW 데이터, 끝
    g
}

/// 고정 시드 선형 합동 난수(속성 테스트용).
pub struct Lcg(pub u64);

impl Lcg {
    pub fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
}

/// 시험용 문. `wait()`는 열어 주거나(`send`) 보내는 쪽을 버릴 때까지 멈춘다(10초는 안전 시한일 뿐).
/// 슬립 대신 이것으로 "작업이 아직 안 끝난 상태"를 결정적으로 만든다.
pub struct Gate(Mutex<mpsc::Receiver<()>>);

impl Gate {
    pub fn new() -> (mpsc::Sender<()>, Arc<Self>) {
        let (tx, rx) = mpsc::channel();
        (tx, Arc::new(Self(Mutex::new(rx))))
    }
    pub fn wait(&self) {
        let _ = self.0.lock().unwrap().recv_timeout(Duration::from_secs(10));
    }
}
