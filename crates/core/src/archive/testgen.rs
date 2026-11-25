//! 시험 전용: 코드로 압축 파일을 만든다(정상·적대적). 외부 도구나 저장소 안의 바이너리를 쓰지 않는다.

use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
use std::io::{Cursor, Write};

/// ZIP 항목 하나의 명세. 기본은 deflate, 정상 크기.
#[derive(Clone)]
pub struct Z {
    pub name: Vec<u8>,
    pub data: Vec<u8>,
    pub stored: bool,
    /// 일반 목적 비트 플래그에 더할 값(암호 = 1, UTF-8 = 0x800).
    pub flags: u16,
    /// 유닉스 모드(상위 16비트). 0이면 지정 없음.
    pub mode: u32,
    /// 헤더에 거짓으로 적을 풀린 크기.
    pub lie_size: Option<u32>,
    /// 헤더에 거짓으로 적을 압축된 크기(로컬·중앙 헤더 둘 다).
    pub lie_packed: Option<u32>,
}

impl Z {
    pub fn new(name: &str, data: &[u8]) -> Self {
        Self::raw(name.as_bytes(), data)
    }
    pub fn raw(name: &[u8], data: &[u8]) -> Self {
        Self {
            name: name.to_vec(),
            data: data.to_vec(),
            stored: false,
            flags: 0,
            mode: 0,
            lie_size: None,
            lie_packed: None,
        }
    }
    pub fn stored(mut self) -> Self {
        self.stored = true;
        self
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn le16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn le32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// ZIP 파일을 만든다(zip64 없음, 항목 65,535개까지).
pub fn zip(entries: &[Z]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for z in entries {
        let (method, body) = if z.stored {
            (0u16, z.data.clone())
        } else {
            (8u16, deflate(&z.data))
        };
        let crc = crc32(&z.data);
        let usize_ = z.lie_size.unwrap_or(z.data.len() as u32);
        let csize = z.lie_packed.unwrap_or(body.len() as u32);
        let offset = out.len() as u32;
        out.extend_from_slice(b"PK\x03\x04");
        le16(&mut out, 20);
        le16(&mut out, z.flags);
        le16(&mut out, method);
        le16(&mut out, 0);
        le16(&mut out, 0x21);
        le32(&mut out, crc);
        le32(&mut out, csize);
        le32(&mut out, usize_);
        le16(&mut out, z.name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(&z.name);
        out.extend_from_slice(&body);

        central.extend_from_slice(b"PK\x01\x02");
        le16(&mut central, if z.mode != 0 { 0x031E } else { 20 });
        le16(&mut central, 20);
        le16(&mut central, z.flags);
        le16(&mut central, method);
        le16(&mut central, 0);
        le16(&mut central, 0x21);
        le32(&mut central, crc);
        le32(&mut central, csize);
        le32(&mut central, usize_);
        le16(&mut central, z.name.len() as u16);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le32(&mut central, z.mode << 16);
        le32(&mut central, offset);
        central.extend_from_slice(&z.name);
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    let n = entries.len();
    if n >= 0xFFFF {
        // zip64: 끝 디렉터리 레코드와 위치 표지를 더한다.
        let rec = out.len() as u64;
        out.extend_from_slice(b"PK\x06\x06");
        out.extend_from_slice(&44u64.to_le_bytes());
        le16(&mut out, 45);
        le16(&mut out, 45);
        le32(&mut out, 0);
        le32(&mut out, 0);
        out.extend_from_slice(&(n as u64).to_le_bytes());
        out.extend_from_slice(&(n as u64).to_le_bytes());
        out.extend_from_slice(&(central.len() as u64).to_le_bytes());
        out.extend_from_slice(&u64::from(cd_offset).to_le_bytes());
        out.extend_from_slice(b"PK\x06\x07");
        le32(&mut out, 0);
        out.extend_from_slice(&rec.to_le_bytes());
        le32(&mut out, 1);
    }
    out.extend_from_slice(b"PK\x05\x06");
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, n.min(0xFFFF) as u16);
    le16(&mut out, n.min(0xFFFF) as u16);
    le32(&mut out, central.len() as u32);
    le32(&mut out, cd_offset);
    le16(&mut out, 0);
    out
}

/// TAR 항목 하나. `kind`는 typeflag(`0` 보통 파일, `5` 디렉터리, `2` 심볼릭 링크…).
#[derive(Clone)]
pub struct T {
    pub name: Vec<u8>,
    pub data: Vec<u8>,
    pub kind: u8,
    /// 헤더에 거짓으로 적을 크기.
    pub lie_size: Option<u64>,
}

impl T {
    pub fn new(name: &str, data: &[u8]) -> Self {
        Self::raw(name.as_bytes(), data)
    }
    pub fn raw(name: &[u8], data: &[u8]) -> Self {
        Self {
            name: name.to_vec(),
            data: data.to_vec(),
            kind: b'0',
            lie_size: None,
        }
    }
    pub fn kind(mut self, kind: u8) -> Self {
        self.kind = kind;
        self
    }
}

fn tar_header(name: &[u8], size: u64, kind: u8) -> [u8; 512] {
    let mut h = [0u8; 512];
    let n = name.len().min(100);
    h[..n].copy_from_slice(&name[..n]);
    h[100..108].copy_from_slice(b"0000644\0");
    h[108..116].copy_from_slice(b"0000000\0");
    h[116..124].copy_from_slice(b"0000000\0");
    h[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
    h[136..148].copy_from_slice(b"00000000000\0");
    h[148..156].copy_from_slice(b"        ");
    h[156] = kind;
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    let sum: u32 = h.iter().map(|b| u32::from(*b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h
}

/// TAR를 만든다(이름이 100바이트를 넘으면 GNU 긴 이름 항목을 앞에 둔다).
pub fn tar(entries: &[T]) -> Vec<u8> {
    let mut out = Vec::new();
    let pad = |out: &mut Vec<u8>| {
        while !out.len().is_multiple_of(512) {
            out.push(0);
        }
    };
    for t in entries {
        if t.name.len() > 100 {
            let mut long = t.name.clone();
            long.push(0);
            out.extend_from_slice(&tar_header(b"././@LongLink", long.len() as u64, b'L'));
            out.extend_from_slice(&long);
            pad(&mut out);
        }
        let size = t.lie_size.unwrap_or(t.data.len() as u64);
        out.extend_from_slice(&tar_header(&t.name, size, t.kind));
        out.extend_from_slice(&t.data);
        pad(&mut out);
    }
    out.extend_from_slice(&[0u8; 1024]);
    out
}

pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

pub fn xz(data: &[u8]) -> Vec<u8> {
    let mut w =
        lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1)).unwrap();
    w.write_all(data).unwrap();
    w.finish().unwrap()
}

pub fn zstd(data: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(data, ruzstd::encoding::CompressionLevel::Fastest)
}

/// 7z. `solid`면 모든 항목을 한 블록으로, 아니면 항목마다 블록 하나.
pub fn sevenz(entries: &[(&str, &[u8])], solid: bool) -> Vec<u8> {
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    if solid {
        let metas: Vec<ArchiveEntry> = entries
            .iter()
            .map(|(n, _)| ArchiveEntry::new_file(n))
            .collect();
        let readers: Vec<SourceReader<Cursor<Vec<u8>>>> = entries
            .iter()
            .map(|(_, d)| SourceReader::new(Cursor::new(d.to_vec())))
            .collect();
        w.push_archive_entries(metas, readers).unwrap();
    } else {
        for (n, d) in entries {
            w.push_archive_entry(ArchiveEntry::new_file(n), Some(Cursor::new(d.to_vec())))
                .unwrap();
        }
    }
    w.finish().unwrap().into_inner()
}

/// 7z에 윈도 속성(예: 0x400 = 재해석 지점)을 단 항목 하나와 보통 항목 하나.
pub fn sevenz_with_attr(attr: u32) -> Vec<u8> {
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    let mut special = ArchiveEntry::new_file("special.png");
    special.has_windows_attributes = true;
    special.windows_attributes = attr;
    w.push_archive_entry(special, Some(Cursor::new(b"SSS".to_vec())))
        .unwrap();
    w.push_archive_entry(
        ArchiveEntry::new_file("real.png"),
        Some(Cursor::new(b"RRR".to_vec())),
    )
    .unwrap();
    w.finish().unwrap().into_inner()
}

/// 헤더가 `dict` 바이트 사전을 선언하는 7z(내용은 아주 작다).
pub fn sevenz_with_dict(dict: u32) -> Vec<u8> {
    use sevenz_rust2::{EncoderConfiguration, EncoderMethod, encoder_options::Lzma2Options};
    let mut opts = Lzma2Options::from_level(1);
    opts.set_dictionary_size(dict);
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    w.set_content_methods(vec![
        EncoderConfiguration::new(EncoderMethod::LZMA2).with_options(opts.into()),
    ]);
    w.push_archive_entry(
        ArchiveEntry::new_file("a.png"),
        Some(Cursor::new(b"AAA".to_vec())),
    )
    .unwrap();
    w.finish().unwrap().into_inner()
}

/// 손으로 쓴 7z: 코더 하나(`coder_id` 한 바이트, 속성 `props`), 선언한 풀린 크기 `unpack`, 압축 쪽 바이트 `packed`,
/// 항목 하나 `a.png`. 데이터를 만들지 않고 헤더 선언만 시험할 때 쓴다(헤더는 압축하지 않은 채 쓴다).
pub fn sevenz_raw(coder_id: u8, props: &[u8], unpack: u64, packed: &[u8]) -> Vec<u8> {
    sevenz_raw_padded(coder_id, props, unpack, packed, 0)
}

/// `sevenz_raw`에 파일 정보 끝에 `dummy` 바이트의 패딩 속성(kDummy)을 더해 헤더를 부풀린다.
pub fn sevenz_raw_padded(
    coder_id: u8,
    props: &[u8],
    unpack: u64,
    packed: &[u8],
    dummy: usize,
) -> Vec<u8> {
    let num = |v: &mut Vec<u8>, n: u64| {
        v.push(0xFF);
        v.extend_from_slice(&n.to_le_bytes());
    };
    let mut h = vec![0x01, 0x04, 0x06];
    num(&mut h, 0); // 팩 위치
    num(&mut h, 1); // 팩 스트림 수
    h.push(0x09);
    num(&mut h, packed.len() as u64);
    h.push(0x00);
    h.extend_from_slice(&[0x07, 0x0B]);
    num(&mut h, 1); // 폴더 수
    h.push(0); // 외부 아님
    num(&mut h, 1); // 코더 수
    h.push(0x20 | 0x01);
    h.push(coder_id);
    num(&mut h, props.len() as u64);
    h.extend_from_slice(props);
    h.push(0x0C);
    num(&mut h, unpack);
    h.push(0x00); // 풀기 정보 끝
    h.extend_from_slice(&[0x08, 0x00]); // 하위 스트림: 폴더마다 하나
    h.push(0x00); // 스트림 정보 끝
    h.push(0x05);
    num(&mut h, 1); // 파일 수
    h.push(0x11);
    let name: Vec<u8> = "a.png\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    num(&mut h, name.len() as u64 + 1);
    h.push(0); // 외부 아님
    h.extend_from_slice(&name);
    if dummy > 0 {
        h.push(0x19);
        num(&mut h, dummy as u64);
        h.resize(h.len() + dummy, 0);
    }
    h.push(0x00);
    h.push(0x00);
    let mut start = Vec::new();
    start.extend_from_slice(&(packed.len() as u64).to_le_bytes());
    start.extend_from_slice(&(h.len() as u64).to_le_bytes());
    start.extend_from_slice(&crc32(&h).to_le_bytes());
    let mut out = vec![0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0x00, 0x04];
    out.extend_from_slice(&crc32(&start).to_le_bytes());
    out.extend_from_slice(&start);
    out.extend_from_slice(packed);
    out.extend_from_slice(&h);
    out
}
