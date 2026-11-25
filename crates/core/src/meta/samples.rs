//! 코드로 만드는 메타데이터 샘플(시험·스크린샷·퍼징 시드). 실제 사진을 쓰지 않는다(`docs/assets.md`). 이 모듈은 파일을
//! 읽는 경로에 쓰이지 않는다: 앱 코드는 부르지 않고 시험·`examples/meta_fixtures.rs`만 부른다.

use image::{DynamicImage, ImageFormat, RgbaImage};
use std::io::{Cursor, Write};

/// 값 하나(TIFF 타입별).
#[derive(Clone, Debug)]
pub enum V {
    Ascii(String),
    Byte(Vec<u8>),
    Undefined(Vec<u8>),
    Short(Vec<u16>),
    Long(Vec<u32>),
    Rational(Vec<(u32, u32)>),
    SRational(Vec<(i32, i32)>),
}

impl V {
    pub fn ascii(s: &str) -> Self {
        Self::Ascii(s.to_owned())
    }

    fn type_and_count(&self) -> (u16, usize) {
        match self {
            Self::Ascii(s) => (2, s.len() + 1),
            Self::Byte(b) => (1, b.len()),
            Self::Undefined(b) => (7, b.len()),
            Self::Short(v) => (3, v.len()),
            Self::Long(v) => (4, v.len()),
            Self::Rational(v) => (5, v.len()),
            Self::SRational(v) => (10, v.len()),
        }
    }

    fn bytes(&self, le: bool) -> Vec<u8> {
        let u16b = |x: u16| if le { x.to_le_bytes() } else { x.to_be_bytes() };
        let u32b = |x: u32| if le { x.to_le_bytes() } else { x.to_be_bytes() };
        match self {
            Self::Ascii(s) => s.bytes().chain(std::iter::once(0)).collect(),
            Self::Byte(b) | Self::Undefined(b) => b.clone(),
            Self::Short(v) => v.iter().flat_map(|x| u16b(*x)).collect(),
            Self::Long(v) => v.iter().flat_map(|x| u32b(*x)).collect(),
            Self::Rational(v) => v
                .iter()
                .flat_map(|(n, d)| [u32b(*n), u32b(*d)].concat())
                .collect(),
            Self::SRational(v) => v
                .iter()
                .flat_map(|(n, d)| [u32b(*n as u32), u32b(*d as u32)].concat())
                .collect(),
        }
    }
}

/// IFD 하나의 설계도.
#[derive(Clone, Debug, Default)]
pub struct IfdSpec {
    pub tags: Vec<(u16, V)>,
    /// `Some`이면 ExifIFD 포인터(0x8769)로 단다.
    pub exif: Option<Box<IfdSpec>>,
    /// GPS IFD 포인터(0x8825).
    pub gps: Option<Box<IfdSpec>>,
    /// IFD0에만: IFD1에 달리는 JPEG 썸네일.
    pub thumbnail: Option<Vec<u8>>,
}

fn put16(buf: &mut [u8], at: usize, v: u16, le: bool) {
    let b = if le { v.to_le_bytes() } else { v.to_be_bytes() };
    if let Some(s) = buf.get_mut(at..at + 2) {
        s.copy_from_slice(&b);
    }
}

fn put32(buf: &mut [u8], at: usize, v: u32, le: bool) {
    let b = if le { v.to_le_bytes() } else { v.to_be_bytes() };
    if let Some(s) = buf.get_mut(at..at + 4) {
        s.copy_from_slice(&b);
    }
}

/// IFD를 `buf` 끝에 쓰고 시작 오프셋을 돌려준다(하위 IFD·큰 값은 그 뒤에 붙는다).
fn write_ifd(buf: &mut Vec<u8>, spec: &IfdSpec, le: bool) -> u32 {
    let mut entries: Vec<(u16, u16, usize, Vec<u8>)> = Vec::new();
    for (tag, v) in &spec.tags {
        let (typ, count) = v.type_and_count();
        entries.push((*tag, typ, count, v.bytes(le)));
    }
    // 하위 IFD 포인터는 아래에서 오프셋을 알게 된 뒤 채운다.
    let sub: Vec<(u16, &IfdSpec)> = [
        (0x8769u16, spec.exif.as_deref()),
        (0x8825, spec.gps.as_deref()),
    ]
    .into_iter()
    .filter_map(|(t, s)| Some((t, s?)))
    .collect();
    let n = entries.len() + sub.len();
    let table = buf.len();
    buf.resize(table + 2 + n * 12 + 4, 0);
    put16(buf, table, n as u16, le);
    let mut slot = table + 2;
    entries.sort_by_key(|e| e.0);
    for (tag, typ, count, data) in &entries {
        put16(buf, slot, *tag, le);
        put16(buf, slot + 2, *typ, le);
        put32(buf, slot + 4, *count as u32, le);
        if data.len() <= 4 {
            if let Some(s) = buf.get_mut(slot + 8..slot + 8 + data.len()) {
                s.copy_from_slice(data);
            }
        } else {
            if buf.len() % 2 == 1 {
                buf.push(0);
            }
            let at = buf.len() as u32;
            buf.extend_from_slice(data);
            put32(buf, slot + 8, at, le);
        }
        slot += 12;
    }
    for (tag, child) in sub {
        let off = write_ifd(buf, child, le);
        put16(buf, slot, tag, le);
        put16(buf, slot + 2, 4, le);
        put32(buf, slot + 4, 1, le);
        put32(buf, slot + 8, off, le);
        slot += 12;
    }
    if let Some(thumb) = &spec.thumbnail {
        let data_at = buf.len() as u32;
        buf.extend_from_slice(thumb);
        if buf.len() % 2 == 1 {
            buf.push(0);
        }
        let ifd1 = IfdSpec {
            tags: vec![
                (0x0201, V::Long(vec![data_at])),
                (0x0202, V::Long(vec![thumb.len() as u32])),
            ],
            ..IfdSpec::default()
        };
        let off = write_ifd(buf, &ifd1, le);
        put32(buf, table + 2 + n * 12, off, le);
    }
    table as u32
}

/// TIFF(= EXIF) 블록. `Exif\0\0` 접두는 붙이지 않는다.
pub fn build_tiff(ifd0: &IfdSpec, le: bool) -> Vec<u8> {
    let mut buf = if le {
        b"II*\0".to_vec()
    } else {
        b"MM\0*".to_vec()
    };
    buf.extend_from_slice(&[0; 4]);
    let off = write_ifd(&mut buf, ifd0, le);
    put32(&mut buf, 4, off, le);
    buf
}

/// 흔한 카메라 EXIF 한 벌(GPS는 서울 시청 근처, 남·서반구 시험은 `gps_ifd`로).
pub fn camera_ifd() -> IfdSpec {
    IfdSpec {
        tags: vec![
            (0x010F, V::ascii("ACME")),
            (0x0110, V::ascii("ACME Cam X100")),
            (0x0112, V::Short(vec![6])),
            (0x0131, V::ascii("tailview-sample 1.0")),
            (0x0132, V::ascii("2026:11:26 14:03:09")),
        ],
        exif: Some(Box::new(IfdSpec {
            tags: vec![
                (0x829A, V::Rational(vec![(1, 250)])),
                (0x829D, V::Rational(vec![(28, 10)])),
                (0x8827, V::Short(vec![200])),
                (0x9003, V::ascii("2026:11:26 14:03:09")),
                (0x920A, V::Rational(vec![(50, 1)])),
                (0xA434, V::ascii("ACME 50mm F1.8")),
                (0xA002, V::Long(vec![6000])),
                (0xA003, V::Long(vec![4000])),
                (0x927C, V::Undefined(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10])),
            ],
            ..IfdSpec::default()
        })),
        ..IfdSpec::default()
    }
}

/// GPS IFD(`lat_ref`·`lon_ref`는 `N`/`S`·`E`/`W`).
pub fn gps_ifd(lat_ref: &str, lat: [u32; 3], lon_ref: &str, lon: [u32; 3]) -> IfdSpec {
    let rats = |d: [u32; 3]| V::Rational(vec![(d[0], 1), (d[1], 1), (d[2] * 10, 10)]);
    IfdSpec {
        tags: vec![
            (0x0001, V::ascii(lat_ref)),
            (0x0002, rats(lat)),
            (0x0003, V::ascii(lon_ref)),
            (0x0004, rats(lon)),
        ],
        ..IfdSpec::default()
    }
}

fn gradient(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba([
            (x * 255 / w.max(1)) as u8,
            (y * 255 / h.max(1)) as u8,
            90,
            255,
        ])
    }))
}

fn encode(img: &DynamicImage, fmt: ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    // 인코딩 실패는 빈 바이트(시험이 곧 알아챈다).
    let _ = img.write_to(&mut out, fmt);
    out.into_inner()
}

/// 평범한 JPEG(메타데이터 없음).
pub fn jpeg_image(w: u32, h: u32) -> Vec<u8> {
    encode(&gradient(w, h).to_rgb8().into(), ImageFormat::Jpeg)
}

/// 한 색으로 칠한 JPEG(아주 작은 파일이 큰 선언 크기를 가질 수 있다: 썸네일 폭탄 시험용).
pub fn jpeg_solid(w: u32, h: u32) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, image::Rgba([120, 120, 120, 255]));
    encode(
        &DynamicImage::ImageRgba8(img).to_rgb8().into(),
        ImageFormat::Jpeg,
    )
}

pub fn png_image(w: u32, h: u32) -> Vec<u8> {
    encode(&gradient(w, h), ImageFormat::Png)
}

pub fn webp_image(w: u32, h: u32) -> Vec<u8> {
    encode(&gradient(w, h), ImageFormat::WebP)
}

/// JPEG의 SOI 바로 뒤에 APP1 세그먼트를 끼운다(`payload`는 65,533바이트 이하여야 한다).
pub fn jpeg_with_app1(jpeg: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = jpeg.get(..2).unwrap_or(&[]).to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(jpeg.get(2..).unwrap_or(&[]));
    out
}

/// EXIF를 넣은 JPEG.
pub fn jpeg_with_exif(jpeg: &[u8], ifd0: &IfdSpec, le: bool) -> Vec<u8> {
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(&build_tiff(ifd0, le));
    jpeg_with_app1(jpeg, &payload)
}

/// XMP 패킷을 넣은 JPEG.
pub fn jpeg_with_xmp(jpeg: &[u8], packet: &str) -> Vec<u8> {
    let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    payload.extend_from_slice(packet.as_bytes());
    jpeg_with_app1(jpeg, &payload)
}

/// 제목·작성자·평점·키워드·도구를 담은 XMP 패킷.
pub fn xmp_packet(title: &str, creator: &str, rating: u8, keywords: &[&str], tool: &str) -> String {
    let kw: String = keywords
        .iter()
        .map(|k| format!("<rdf:li>{k}</rdf:li>"))
        .collect();
    format!(
        "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
xmp:CreatorTool=\"{tool}\" xmp:Rating=\"{rating}\">\
<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{title}</rdf:li></rdf:Alt></dc:title>\
<dc:creator><rdf:Seq><rdf:li>{creator}</rdf:li></rdf:Seq></dc:creator>\
<dc:subject><rdf:Bag>{kw}</rdf:Bag></dc:subject>\
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    )
}

fn crc(kind: &[u8], data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(kind);
    c.update(data);
    c.sum()
}

/// PNG 청크 하나(길이·종류·데이터·CRC).
pub fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc(kind, data).to_be_bytes());
    out
}

/// PNG의 IHDR 바로 뒤(첫 IDAT 앞)에 청크들을 끼운다.
pub fn png_with_chunks(png: &[u8], chunks: &[Vec<u8>]) -> Vec<u8> {
    // 서명 8 + IHDR(길이 4 + 종류 4 + 데이터 13 + CRC 4).
    let split = 8 + 25;
    let mut out = png.get(..split).unwrap_or(&[]).to_vec();
    for c in chunks {
        out.extend_from_slice(c);
    }
    out.extend_from_slice(png.get(split..).unwrap_or(&[]));
    out
}

pub fn text_chunk(keyword: &str, text: &str) -> Vec<u8> {
    let mut d = keyword.as_bytes().to_vec();
    d.push(0);
    d.extend_from_slice(text.as_bytes());
    png_chunk(b"tEXt", &d)
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = e.write_all(data);
    e.finish().unwrap_or_default()
}

pub fn ztxt_chunk(keyword: &str, text: &str) -> Vec<u8> {
    let mut d = keyword.as_bytes().to_vec();
    d.extend_from_slice(&[0, 0]);
    d.extend_from_slice(&deflate(text.as_bytes()));
    png_chunk(b"zTXt", &d)
}

/// iTXt(`compressed`면 본문을 zlib으로 압축).
pub fn itxt_chunk(keyword: &str, text: &str, compressed: bool) -> Vec<u8> {
    let mut d = keyword.as_bytes().to_vec();
    d.extend_from_slice(&[0, u8::from(compressed), 0, 0, 0]);
    if compressed {
        d.extend_from_slice(&deflate(text.as_bytes()));
    } else {
        d.extend_from_slice(text.as_bytes());
    }
    png_chunk(b"iTXt", &d)
}

/// Stable Diffusion WebUI 형식 `parameters` 본문.
pub fn webui_parameters() -> String {
    "a lighthouse on a cliff at dawn, volumetric light, highly detailed\n\
Negative prompt: blurry, low quality, watermark\n\
Steps: 28, Sampler: DPM++ 2M Karras, CFG scale: 7, Seed: 1234567890, Size: 512x768, Model hash: 6ce0161689, \
Model: sample-model-v1, Lora hashes: \"detail: abc123, style: def456\", Version: v1.9.0"
        .to_owned()
}

/// ComfyUI `prompt` JSON(KSampler가 긍정·부정 CLIPTextEncode를 가리킨다).
pub fn comfy_prompt_json() -> String {
    r#"{
"3":{"class_type":"KSampler","inputs":{"seed":42,"steps":20,"cfg":7.5,"sampler_name":"euler","scheduler":"normal","denoise":1,"positive":["6",0],"negative":["7",0],"model":["4",0],"latent_image":["5",0]}},
"4":{"class_type":"CheckpointLoaderSimple","inputs":{"ckpt_name":"sample.safetensors"}},
"5":{"class_type":"EmptyLatentImage","inputs":{"width":832,"height":1216,"batch_size":1}},
"6":{"class_type":"CLIPTextEncode","inputs":{"text":"a red fox in the snow","clip":["4",1]}},
"7":{"class_type":"CLIPTextEncode","inputs":{"text":"lowres, bad anatomy","clip":["4",1]}}
}"#
    .to_owned()
}

/// NovelAI `Comment` JSON.
pub fn novelai_comment_json() -> String {
    r#"{"prompt":"1girl, cherry blossoms, masterpiece","steps":28,"height":1216,"width":832,"scale":5.0,"seed":777,"sampler":"k_euler","uc":"lowres, text"}"#
        .to_owned()
}
