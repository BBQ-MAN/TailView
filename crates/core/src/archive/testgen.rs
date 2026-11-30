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
    /// 압축 방식 번호와 이미 압축된 본문을 그대로 쓴다(ZIPX: LZMA 14·XZ 95·PPMd 98·Deflate64 9).
    pub packed: Option<(u16, Vec<u8>)>,
    /// 헤더에 거짓으로 적을 CRC-32.
    pub lie_crc: Option<u32>,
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
            packed: None,
            lie_crc: None,
        }
    }
    pub fn stored(mut self) -> Self {
        self.stored = true;
        self
    }
    /// 이미 압축된 본문을 방식 번호와 함께 쓴다.
    pub fn packed(mut self, method: u16, body: Vec<u8>) -> Self {
        self.packed = Some((method, body));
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
        let (method, body) = if let Some((m, b)) = &z.packed {
            (*m, b.clone())
        } else if z.stored {
            (0u16, z.data.clone())
        } else {
            (8u16, deflate(&z.data))
        };
        let crc = z.lie_crc.unwrap_or_else(|| crc32(&z.data));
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

// ---- M16: ZIPX(LZMA·XZ·PPMd·Deflate64) ----

/// ZIP 압축 방식 번호.
pub const ZIP_DEFLATE64: u16 = 9;
pub const ZIP_LZMA: u16 = 14;
pub const ZIP_XZ: u16 = 95;

/// ZIP의 LZMA 본문: 버전 2바이트 + 속성 크기(5) + 속성 바이트 + 사전 u32 + 원시 LZMA 스트림(끝 표지 없음).
pub fn lzma_body(data: &[u8], dict_header: u32) -> Vec<u8> {
    let mut opts = lzma_rust2::LzmaOptions::with_preset(1);
    opts.dict_size = 1 << 20;
    let mut w = lzma_rust2::LzmaWriter::new_no_header(Vec::new(), &opts, false).unwrap();
    w.write_all(data).unwrap();
    let props = w.props();
    let raw = w.finish().unwrap();
    let mut out = vec![0x14, 0x00, 0x05, 0x00, props];
    out.extend_from_slice(&dict_header.to_le_bytes());
    out.extend_from_slice(&raw);
    out
}

/// ZIP의 XZ 본문(방식 95): 보통 .xz 스트림이다.
pub fn xz_body(data: &[u8]) -> Vec<u8> {
    xz(data)
}

/// Deflate64 본문: 저장 블록(BTYPE=00)은 Deflate와 같은 바이트라 손으로 쓴다(65,535바이트까지, 마지막 블록).
pub fn deflate64_stored_body(data: &[u8]) -> Vec<u8> {
    let n = u16::try_from(data.len()).unwrap();
    let mut out = vec![0x01];
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&(!n).to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// zip 크레이트의 쓰기로 PPMd(방식 98) 항목을 담은 ZIP을 만든다. `level`은 사전·차수를 정한다(1이면 메모리 1 MiB).
pub fn zip_ppmd(entries: &[(&str, &[u8])], level: i64) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::PPMD)
        .compression_level(Some(level));
    for (n, d) in entries {
        w.start_file(*n, opts).unwrap();
        w.write_all(d).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// 첫 항목 본문(로컬 헤더 바로 뒤)의 시작 위치.
pub fn first_body_at(zip: &[u8]) -> usize {
    let le = |at: usize| usize::from(u16::from_le_bytes([zip[at], zip[at + 1]]));
    30 + le(26) + le(28)
}

/// 헤더가 `dict` 바이트 사전을 선언하는 xz 스트림 머리와 첫 블록 머리(본문은 없다). `dict_code`는 LZMA2 사전 코드.
pub fn xz_declaring_dict(dict_code: u8) -> Vec<u8> {
    let mut out = vec![0xFD, b'7', b'z', b'X', b'Z', 0x00, 0x00, 0x04];
    out.extend_from_slice(&crc32(&[0x00, 0x04]).to_le_bytes());
    // 블록 머리: 크기 바이트(12바이트 = 2), 플래그(필터 1개), 필터 LZMA2(0x21)·속성 1바이트·사전 코드, 패딩, CRC32.
    let block = [0x02, 0x00, 0x21, 0x01, dict_code, 0x00, 0x00, 0x00];
    out.extend_from_slice(&block);
    out.extend_from_slice(&crc32(&block).to_le_bytes());
    out.extend_from_slice(&[0x00]); // LZMA2 끝
    out
}

// ---- M16: LZH/LHA ----

/// LZH 항목 하나. 기본은 `-lh0-`(무압축)·헤더 수준 0.
#[derive(Clone)]
pub struct L {
    /// 이름 바이트 그대로. 수준 0·1은 이 바이트를 파일 이름 칸에 쓰고(구분자도 그대로), 수준 2는 마지막 `/` 앞을 경로
    /// 확장 헤더(구분자 0xFF)로 나눈다.
    pub name: Vec<u8>,
    pub data: Vec<u8>,
    pub method: [u8; 5],
    pub level: u8,
    /// 이미 압축된 본문(없으면 `data` 그대로).
    pub body: Option<Vec<u8>>,
    pub lie_size: Option<u32>,
    pub lie_crc: Option<u16>,
    /// MS-DOS 속성(디렉터리 0x10).
    pub attr: u8,
    /// 수준 2의 유닉스 권한 확장 헤더(0x50)에 쓸 값(파일 종류 비트 포함).
    pub perm: Option<u16>,
}

impl L {
    pub fn new(name: &str, data: &[u8]) -> Self {
        Self::raw(name.as_bytes(), data)
    }
    pub fn raw(name: &[u8], data: &[u8]) -> Self {
        Self {
            name: name.to_vec(),
            data: data.to_vec(),
            method: *b"-lh0-",
            level: 0,
            body: None,
            lie_size: None,
            lie_crc: None,
            attr: 0x20,
            perm: None,
        }
    }
    pub fn level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }
    pub fn method(mut self, m: &[u8; 5], body: Vec<u8>) -> Self {
        self.method = *m;
        self.body = Some(body);
        self
    }
}

/// LHA의 CRC-16(다항식 0xA001 반사, 초깃값 0).
pub fn crc16(data: &[u8]) -> u16 {
    let mut c = 0u16;
    for b in data {
        c ^= u16::from(*b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xA001
            } else {
                c >> 1
            };
        }
    }
    c
}

/// 확장 헤더 조각 하나: `[id][내용][다음 조각 길이 u16]`.
fn ext_chunk(id: u8, data: &[u8], next: usize) -> Vec<u8> {
    let mut c = vec![id];
    c.extend_from_slice(data);
    c.extend_from_slice(&(next as u16).to_le_bytes());
    c
}

/// 항목 하나의 헤더 바이트(본문 앞).
fn lzh_header(l: &L, body_len: usize) -> Vec<u8> {
    let crc = l.lie_crc.unwrap_or_else(|| crc16(&l.data));
    let orig = l.lie_size.unwrap_or(l.data.len() as u32);
    let mut base = l.method.to_vec();
    let packed = body_len as u32;
    let time = 0x5A21_0000u32;
    let tail = |h: &mut Vec<u8>, level: u8| {
        h.extend_from_slice(&orig.to_le_bytes());
        h.extend_from_slice(&time.to_le_bytes());
        h.push(l.attr);
        h.push(level);
    };
    match l.level {
        0 => {
            base.extend_from_slice(&packed.to_le_bytes());
            tail(&mut base, 0);
            base.push(l.name.len() as u8);
            base.extend_from_slice(&l.name);
            base.extend_from_slice(&crc.to_le_bytes());
            let mut out = vec![base.len() as u8, sum8(&base)];
            out.extend_from_slice(&base);
            out
        }
        1 => {
            base.extend_from_slice(&packed.to_le_bytes());
            tail(&mut base, 1);
            base.push(l.name.len() as u8);
            base.extend_from_slice(&l.name);
            base.extend_from_slice(&crc.to_le_bytes());
            base.push(b'M');
            base.extend_from_slice(&[0, 0]); // 다음 헤더 크기 0
            let mut out = vec![base.len() as u8, sum8(&base)];
            out.extend_from_slice(&base);
            out
        }
        _ => {
            base.extend_from_slice(&packed.to_le_bytes());
            tail(&mut base, 2);
            base.extend_from_slice(&crc.to_le_bytes());
            base.push(b'U');
            let (dir, file) = match l.name.iter().rposition(|b| *b == b'/') {
                Some(i) => (Some(&l.name[..=i]), &l.name[i + 1..]),
                None => (None, &l.name[..]),
            };
            let mut raw: Vec<(u8, Vec<u8>)> = vec![(0x01, file.to_vec())];
            if let Some(d) = dir {
                raw.push((
                    0x02,
                    d.iter()
                        .map(|b| if *b == b'/' { 0xFF } else { *b })
                        .collect(),
                ));
            }
            if let Some(p) = l.perm {
                raw.push((0x50, p.to_le_bytes().to_vec()));
            }
            let sizes: Vec<usize> = raw.iter().map(|(_, d)| d.len() + 3).collect();
            let chunks: Vec<Vec<u8>> = raw
                .iter()
                .enumerate()
                .map(|(i, (id, d))| ext_chunk(*id, d, sizes.get(i + 1).copied().unwrap_or(0)))
                .collect();
            base.extend_from_slice(&(sizes[0] as u16).to_le_bytes());
            let total = 2 + base.len() + chunks.iter().map(Vec::len).sum::<usize>();
            let mut out = (total as u16).to_le_bytes().to_vec();
            out.extend_from_slice(&base);
            for c in chunks {
                out.extend_from_slice(&c);
            }
            out
        }
    }
}

fn sum8(b: &[u8]) -> u8 {
    b.iter().fold(0u8, |a, x| a.wrapping_add(*x))
}

/// LZH 파일을 만든다(끝에 0 바이트).
pub fn lzh(entries: &[L]) -> Vec<u8> {
    let mut out = Vec::new();
    for l in entries {
        let body = l.body.clone().unwrap_or_else(|| l.data.clone());
        out.extend_from_slice(&lzh_header(l, body.len()));
        out.extend_from_slice(&body);
    }
    out.push(0);
    out
}

/// 비트 단위 기록기(상위 비트 먼저).
#[derive(Default)]
pub struct Bits {
    bytes: Vec<u8>,
    used: u32,
}

impl Bits {
    pub fn put(&mut self, value: u32, n: u32) {
        for i in (0..n).rev() {
            if self.used.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if (value >> i) & 1 == 1 {
                let last = self.bytes.len() - 1;
                self.bytes[last] |= 0x80 >> (self.used % 8);
            }
            self.used += 1;
        }
    }
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
}

/// `-lh5-` 본문: 기호가 하나뿐인 트리는 부호 길이가 0비트라, 블록 하나(65,535 기호 × 길이 256 일치)가 7바이트 안에서
/// 16,776,960바이트(공백)로 풀린다. 압축 폭탄·디코더 시험용.
pub fn lh5_zero_bit_blocks(blocks: usize) -> Vec<u8> {
    let mut b = Bits::default();
    for _ in 0..blocks {
        b.put(0xFFFF, 16); // 블록 기호 수
        b.put(0, 5); // 코드 길이 트리: 기호 하나
        b.put(0, 5);
        b.put(0, 9); // 문자·길이 트리: 기호 하나(509 = 길이 256 일치)
        b.put(509, 9);
        b.put(0, 4); // 위치 트리: 기호 하나(0 = 거리 1)
        b.put(0, 4);
    }
    b.finish()
}
/// `lh5_zero_bit_blocks` 블록 하나가 풀리는 바이트 수.
pub const LH5_BLOCK_OUT: u64 = 65_535 * 256;

// ---- M16: CAB ----

/// CAB 폴더의 압축 방식.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CabMethod {
    None,
    MsZip,
    /// LZX: 32 KiB 프레임마다 무압축 블록 하나(손으로 쓴 비트열, 창 32 KiB).
    Lzx,
}

/// CAB 항목 하나(한 폴더 안에 이어 놓인다).
#[derive(Clone)]
pub struct C {
    pub name: Vec<u8>,
    pub data: Vec<u8>,
    /// 몇 번째 폴더에 들어가는가(폴더 번호는 0부터 빠짐없이).
    pub folder: u16,
    /// 헤더에 거짓으로 적을 크기·폴더 안 위치.
    pub lie_size: Option<u32>,
    pub lie_offset: Option<u32>,
}

impl C {
    pub fn new(name: &str, data: &[u8]) -> Self {
        Self::raw(name.as_bytes(), data)
    }
    pub fn raw(name: &[u8], data: &[u8]) -> Self {
        Self {
            name: name.to_vec(),
            data: data.to_vec(),
            folder: 0,
            lie_size: None,
            lie_offset: None,
        }
    }
    pub fn in_folder(mut self, folder: u16) -> Self {
        self.folder = folder;
        self
    }
}

/// CAB의 CFDATA 검사합(4바이트씩 XOR, 남는 1~3바이트는 위쪽 바이트부터 채운다).
pub fn cab_checksum(data: &[u8]) -> u32 {
    let mut c = 0u32;
    let (words, rest) = data.as_chunks::<4>();
    for w in words {
        c ^= u32::from_le_bytes(*w);
    }
    let mut last = 0u32;
    match rest {
        [a, b, d] => last = u32::from(*a) << 16 | u32::from(*b) << 8 | u32::from(*d),
        [a, b] => last = u32::from(*a) << 8 | u32::from(*b),
        [a] => last = u32::from(*a),
        _ => {}
    }
    c ^ last
}

/// LZX 프레임 하나(무압축 블록): 첫 프레임만 E8 표지 비트가 있다.
fn lzx_frame(raw: &[u8], first: bool) -> Vec<u8> {
    let mut b = Bits::default();
    if first {
        b.put(0, 1); // E8 변환 없음
    }
    b.put(3, 3); // 블록 종류 3 = 무압축
    b.put(raw.len() as u32, 24);
    let mut bytes = b.finish();
    // 비트열을 16비트 단어 경계까지 채운다(단어는 리틀엔디언, 단어 안은 위쪽 비트부터).
    if bytes.len() % 2 == 1 {
        bytes.push(0);
    }
    let mut out = Vec::new();
    for w in bytes.chunks(2) {
        out.extend_from_slice(&[w[1], w[0]]);
    }
    for _ in 0..3 {
        out.extend_from_slice(&1u32.to_le_bytes()); // R0·R1·R2
    }
    out.extend_from_slice(raw);
    if raw.len() % 2 == 1 {
        out.push(0);
    }
    out
}

/// 폴더 안 풀린 바이트를 방식에 맞게 CFDATA 블록(압축 본문, 풀린 크기)들로 만든다.
fn cab_blocks(folder: &[u8], method: CabMethod) -> Vec<(Vec<u8>, u16)> {
    let step = if method == CabMethod::None {
        60_000
    } else {
        32_768
    };
    let mut out = Vec::new();
    for (i, raw) in folder.chunks(step).enumerate() {
        let body = match method {
            CabMethod::None => raw.to_vec(),
            CabMethod::MsZip => {
                // 최대 압축: 폭탄 시험이 1:200을 확실히 넘도록(공격자는 가장 작게 만든다).
                let mut e =
                    flate2::write::DeflateEncoder::new(b"CK".to_vec(), flate2::Compression::best());
                e.write_all(raw).unwrap();
                e.finish().unwrap()
            }
            CabMethod::Lzx => lzx_frame(raw, i == 0),
        };
        out.push((body, raw.len() as u16));
    }
    out
}

/// 폴더마다 파일을 이어 담은 CAB을 만든다. `csum`이 `Some`이면 모든 CFDATA 검사합 칸에 그 값을 쓴다(`Some(0)` = 검사 안 함,
/// `None` = 올바른 값).
pub fn cab(entries: &[C], method: CabMethod, csum: Option<u32>) -> Vec<u8> {
    let nfolders = entries.iter().map(|c| c.folder).max().map_or(1, |m| m + 1);
    let ctype: u16 = match method {
        CabMethod::None => 0,
        CabMethod::MsZip => 1,
        CabMethod::Lzx => 3 | (15 << 8),
    };
    // 폴더별 풀린 바이트와 파일의 폴더 안 위치.
    let mut folders: Vec<Vec<u8>> = vec![Vec::new(); usize::from(nfolders)];
    let mut offsets = Vec::new();
    for c in entries {
        let f = &mut folders[usize::from(c.folder)];
        offsets.push(f.len() as u32);
        f.extend_from_slice(&c.data);
    }
    let files_len: usize = entries.iter().map(|c| 16 + c.name.len() + 1).sum();
    let coff_files = 36 + 8 * usize::from(nfolders);
    let data_at = coff_files + files_len;
    let mut folder_recs = Vec::new();
    let mut data = Vec::new();
    for f in &folders {
        let blocks = cab_blocks(f, method);
        le32(&mut folder_recs, data_at as u32 + data.len() as u32);
        le16(&mut folder_recs, blocks.len() as u16);
        le16(&mut folder_recs, ctype);
        for (body, unc) in blocks {
            let sum = csum.unwrap_or_else(|| {
                cab_checksum(&body) ^ (body.len() as u32 | u32::from(unc) << 16)
            });
            le32(&mut data, sum);
            le16(&mut data, body.len() as u16);
            le16(&mut data, unc);
            data.extend_from_slice(&body);
        }
    }
    let total = data_at + data.len();
    let mut out = b"MSCF".to_vec();
    le32(&mut out, 0);
    le32(&mut out, total as u32);
    le32(&mut out, 0);
    le32(&mut out, coff_files as u32);
    le32(&mut out, 0);
    out.extend_from_slice(&[3, 1]); // 버전 1.3
    le16(&mut out, nfolders);
    le16(&mut out, entries.len() as u16);
    le16(&mut out, 0); // 플래그
    le16(&mut out, 0x1234);
    le16(&mut out, 0);
    out.extend_from_slice(&folder_recs);
    for (c, off) in entries.iter().zip(&offsets) {
        le32(&mut out, c.lie_size.unwrap_or(c.data.len() as u32));
        le32(&mut out, c.lie_offset.unwrap_or(*off));
        le16(&mut out, c.folder);
        le16(&mut out, 0x5A21); // 날짜
        le16(&mut out, 0x6000); // 시각
        le16(&mut out, 0x20); // 속성(UTF-8 이름 표지 없음)
        out.extend_from_slice(&c.name);
        out.push(0);
    }
    out.extend_from_slice(&data);
    out
}

/// 폴더 하나에 32 KiB 0 블록(MSZIP, 최대 압축) `blocks`개를 담고 `files`(이름, 선언 크기, 선언 폴더 안 위치)를 적은 CAB.
/// 풀린 크기를 메모리에 만들지 않고도 폴더 앞쪽을 많이 풀게 하는 입력이다(블록 65,535개 = 풀면 약 2 GiB). CFDATA 검사합은 0.
pub fn cab_zero_folder(blocks: u16, files: &[(&str, u32, u32)]) -> Vec<u8> {
    let zeros = vec![0u8; 32_768];
    let body = cab_blocks(&zeros, CabMethod::MsZip).pop().unwrap().0;
    let files_len: usize = files.iter().map(|(n, _, _)| 16 + n.len() + 1).sum();
    let coff_files = 36 + 8;
    let data_at = coff_files + files_len;
    let block_len = 8 + body.len();
    let total = data_at + block_len * usize::from(blocks);
    let mut out = b"MSCF".to_vec();
    le32(&mut out, 0);
    le32(&mut out, total as u32);
    le32(&mut out, 0);
    le32(&mut out, coff_files as u32);
    le32(&mut out, 0);
    out.extend_from_slice(&[3, 1]);
    le16(&mut out, 1);
    le16(&mut out, files.len() as u16);
    le16(&mut out, 0);
    le16(&mut out, 0x1234);
    le16(&mut out, 0);
    le32(&mut out, data_at as u32);
    le16(&mut out, blocks);
    le16(&mut out, 1);
    for (name, size, off) in files {
        le32(&mut out, *size);
        le32(&mut out, *off);
        le16(&mut out, 0);
        le16(&mut out, 0x5A21);
        le16(&mut out, 0x6000);
        le16(&mut out, 0x20);
        out.extend_from_slice(name.as_bytes());
        out.push(0);
    }
    for _ in 0..blocks {
        le32(&mut out, 0);
        le16(&mut out, body.len() as u16);
        le16(&mut out, 32_768);
        out.extend_from_slice(&body);
    }
    out
}
