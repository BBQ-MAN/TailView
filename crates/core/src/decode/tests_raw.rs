//! M9c RAW(TIFF 계열) 내장 JPEG 미리보기: 판별, 가장 큰 미리보기 선택, 방향, 적대적 IFD(순환·범위 밖·거대 길이·재귀), 퍼징 스모크.
//! 파일은 코드가 IFD를 바이트로 써서 만든다(저장소에 RAW 파일 없음).

use super::tests_m9b2::{all_prefixes_never_panic, assert_no_panic};
use super::*;
use crate::testutil::{Lcg, encode, jpeg};

/// IFD 항목 하나(값 바이트는 리틀 엔디언).
struct Ent {
    tag: u16,
    typ: u16,
    count: u32,
    val: Vec<u8>,
}

fn short(tag: u16, v: u16) -> Ent {
    Ent {
        tag,
        typ: 3,
        count: 1,
        val: v.to_le_bytes().to_vec(),
    }
}

fn long(tag: u16, v: u32) -> Ent {
    Ent {
        tag,
        typ: 4,
        count: 1,
        val: v.to_le_bytes().to_vec(),
    }
}

fn longs(tag: u16, v: &[u32]) -> Ent {
    Ent {
        tag,
        typ: 4,
        count: u32::try_from(v.len()).unwrap(),
        val: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
    }
}

fn ascii(tag: u16, s: &str) -> Ent {
    let mut val = s.as_bytes().to_vec();
    val.push(0);
    Ent {
        tag,
        typ: 2,
        count: u32::try_from(val.len()).unwrap(),
        val,
    }
}

fn dng_version() -> Ent {
    Ent {
        tag: 0xC612,
        typ: 1,
        count: 4,
        val: vec![1, 4, 0, 0],
    }
}

/// 항목 값 중 4바이트를 넘는 것은 IFD 바로 뒤에 둔다.
fn ifd_len(e: &[Ent]) -> u32 {
    let extra: usize = e
        .iter()
        .filter(|x| x.val.len() > 4)
        .map(|x| x.val.len() + x.val.len() % 2)
        .sum();
    u32::try_from(2 + 12 * e.len() + 4 + extra).unwrap()
}

fn ifd(e: &[Ent], at: u32, next: u32) -> Vec<u8> {
    let mut out = u16::try_from(e.len()).unwrap().to_le_bytes().to_vec();
    let mut over = Vec::new();
    let over_at = at + 2 + 12 * u32::try_from(e.len()).unwrap() + 4;
    for x in e {
        out.extend_from_slice(&x.tag.to_le_bytes());
        out.extend_from_slice(&x.typ.to_le_bytes());
        out.extend_from_slice(&x.count.to_le_bytes());
        if x.val.len() <= 4 {
            let mut v = x.val.clone();
            v.resize(4, 0);
            out.extend_from_slice(&v);
        } else {
            out.extend_from_slice(&(over_at + u32::try_from(over.len()).unwrap()).to_le_bytes());
            over.extend_from_slice(&x.val);
            if x.val.len() % 2 == 1 {
                over.push(0);
            }
        }
    }
    out.extend_from_slice(&next.to_le_bytes());
    out.extend(over);
    out
}

fn header(ifd0: u32) -> Vec<u8> {
    let mut h = b"II*\0".to_vec();
    h.extend_from_slice(&ifd0.to_le_bytes());
    h
}

/// DNG·NEF 모양: IFD0(제작사·방향·`SubIFDs`·작은 썸네일) → 하위 IFD(큰 미리보기, 압축 7).
fn sub_ifd_raw(extra0: Vec<Ent>, orientation: Option<u16>, big: &[u8], thumb: &[u8]) -> Vec<u8> {
    let e0 = |sub: u32, th: u32| {
        let mut v = vec![
            longs(0x14A, &[sub]),
            long(0x201, th),
            long(0x202, u32::try_from(thumb.len()).unwrap()),
        ];
        if let Some(o) = orientation {
            v.push(short(0x112, o));
        }
        v.extend(extra0.iter().map(|e| Ent {
            tag: e.tag,
            typ: e.typ,
            count: e.count,
            val: e.val.clone(),
        }));
        v.sort_by_key(|e| e.tag);
        v
    };
    let e1 = |off: u32| {
        vec![
            long(254, 1),
            short(259, 7),
            long(273, off),
            long(279, u32::try_from(big.len()).unwrap()),
        ]
    };
    let sub_at = 8 + ifd_len(&e0(0, 0));
    let big_at = sub_at + ifd_len(&e1(0));
    let thumb_at = big_at + u32::try_from(big.len()).unwrap();
    let mut f = header(8);
    f.extend(ifd(&e0(sub_at, thumb_at), 8, 0));
    f.extend(ifd(&e1(big_at), sub_at, 0));
    f.extend_from_slice(big);
    f.extend_from_slice(thumb);
    f
}

fn dng(orientation: Option<u16>) -> Vec<u8> {
    sub_ifd_raw(
        vec![dng_version()],
        orientation,
        &jpeg(64, 48),
        &jpeg(16, 12),
    )
}

fn dec(bytes: &[u8]) -> DecodedImage {
    decode(bytes, &DecodeOptions::default()).unwrap()
}

fn kind_of(bytes: &[u8]) -> ErrorKind {
    decode(bytes, &DecodeOptions::default())
        .expect_err("거부돼야 한다")
        .kind
}

// ---- 판별 ------------------------------------------------------------------------------------

#[test]
fn raw_files_are_recognized_by_content_and_plain_tiff_stays_tiff() {
    let (big, thumb) = (jpeg(64, 48), jpeg(16, 12));
    assert_eq!(guess_format(&dng(None)), Some(Format::Raw), "DNGVersion");
    for make in [
        "NIKON CORPORATION",
        "SONY",
        "PENTAX Corporation",
        "Panasonic",
    ] {
        let f = sub_ifd_raw(vec![ascii(0x10F, make)], None, &big, &thumb);
        assert_eq!(guess_format(&f), Some(Format::Raw), "{make}");
    }
    // 제작사만으로는 부족하다(하위 IFD가 없는 스캔·사진 TIFF).
    let plain = encode(
        &image::DynamicImage::ImageRgb8(image::RgbImage::new(4, 4)),
        image::ImageFormat::Tiff,
    );
    assert_eq!(guess_format(&plain), Some(Format::Tiff));
    let mut cr2 = header(16);
    cr2.extend_from_slice(b"CR\x02\0");
    cr2.extend_from_slice(&0u32.to_le_bytes());
    cr2.extend(ifd(&[short(0x112, 1)], 16, 0));
    assert_eq!(guess_format(&cr2), Some(Format::Raw), "CR2 표지");
    for magic in [&b"IIRO"[..], b"IIRS", b"II\x55\0"] {
        let mut f = magic.to_vec();
        f.extend_from_slice(&8u32.to_le_bytes());
        f.extend(ifd(&[], 8, 0));
        assert_eq!(guess_format(&f), Some(Format::Raw), "{magic:?}");
    }
}

// ---- 정상 --------------------------------------------------------------------------------------

#[test]
fn the_largest_jpeg_preview_is_decoded_and_probe_reports_raw_with_its_size() {
    let f = dng(None);
    let img = dec(&f);
    assert_eq!(
        (img.width, img.height),
        (64, 48),
        "썸네일(16x12)이 아니라 큰 미리보기"
    );
    let info = ImageDecoder.probe(&f, &Limits::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Raw, 64, 48)
    );
}

#[test]
fn the_raw_orientation_wins_over_the_previews_own() {
    assert_eq!(dec(&dng(Some(6))).orientation, Orientation::Rotate90);
    assert_eq!(dec(&dng(Some(3))).orientation, Orientation::Rotate180);
    assert_eq!(dec(&dng(None)).orientation, Orientation::Normal);
    assert_eq!(
        dec(&dng(Some(99))).orientation,
        Orientation::Normal,
        "범위 밖 값은 무시"
    );
}

#[test]
fn a_short_list_longer_than_the_read_cap_is_read_from_its_offset_not_inline() {
    // 방향 항목: SHORT 3개(6바이트라 값 칸에는 오프셋). 읽는 개수 상한이 1이어도 인라인으로 착각하면 오프셋의 낮은 16비트(6)를 읽는다.
    const AT: usize = 65_542; // 낮은 16비트가 6
    let list = Ent {
        tag: 0x112,
        typ: 3,
        count: 3,
        val: u32::try_from(AT).unwrap().to_le_bytes().to_vec(),
    };
    let mut f = sub_ifd_raw(
        vec![dng_version(), list],
        None,
        &jpeg(64, 48),
        &jpeg(16, 12),
    );
    f.resize(AT, 0);
    f.extend_from_slice(&[3, 0, 0, 0, 0, 0]);
    assert_eq!(dec(&f).orientation, Orientation::Rotate180);
}

#[test]
fn a_cr2_shaped_file_skips_the_lossless_raw_stream_and_takes_the_preview() {
    // IFD0 = 미리보기(압축 6), IFD1 = 썸네일(513), IFD3 = RAW 자료(무손실 JPEG, 가장 큼): 마지막은 고르지 않는다.
    let (prev, thumb) = (jpeg(80, 60), jpeg(20, 15));
    let mut lossless = vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0, 0, 0xFF, 0xC3, 0x00, 0x0B, 8, 0, 16, 0, 16, 1, 1,
        0x11, 0,
    ];
    lossless.resize(prev.len() * 3, 0x55);
    let e0 = |o: u32, n: u32| vec![short(259, 6), long(273, o), long(279, n), short(0x112, 8)];
    let e1 = |n: u32| {
        vec![
            long(0x201, n),
            long(0x202, u32::try_from(thumb.len()).unwrap()),
        ]
    };
    let e3 = |o: u32, n: u32| vec![short(259, 6), long(273, o), long(279, n)];
    let (l0, l1, l3) = (ifd_len(&e0(0, 0)), ifd_len(&e1(0)), ifd_len(&e3(0, 0)));
    let (a1, a3) = (16 + l0, 16 + l0 + l1);
    let prev_at = a3 + l3;
    let thumb_at = prev_at + u32::try_from(prev.len()).unwrap();
    let raw_at = thumb_at + u32::try_from(thumb.len()).unwrap();
    // CR2는 IFD0 → IFD1 → IFD2(없음) 사슬이고 IFD3는 `0xC5D8`이 가리키지만, 여기서는 IFD1의 다음으로 잇는다.
    let mut f = header(16);
    f.extend_from_slice(b"CR\x02\0");
    f.extend_from_slice(&a3.to_le_bytes());
    f.extend(ifd(
        &e0(prev_at, u32::try_from(prev.len()).unwrap()),
        16,
        a1,
    ));
    f.extend(ifd(&e1(thumb_at), a1, a3));
    f.extend(ifd(
        &e3(raw_at, u32::try_from(lossless.len()).unwrap()),
        a3,
        0,
    ));
    f.extend_from_slice(&prev);
    f.extend_from_slice(&thumb);
    f.extend_from_slice(&lossless);
    assert_eq!(guess_format(&f), Some(Format::Raw));
    let img = dec(&f);
    assert_eq!((img.width, img.height), (80, 60));
    assert_eq!(img.orientation, Orientation::Rotate270);
}

#[test]
fn no_preview_or_only_lossless_data_is_unsupported_with_a_clear_reason() {
    let mut f = header(8);
    f.extend(ifd(&[dng_version(), short(259, 1)], 8, 0));
    let e = decode(&f, &DecodeOptions::default()).unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnsupportedFormat);
    assert!(e.detail.contains("preview"), "{}", e.detail);
}

// ---- 적대적 ------------------------------------------------------------------------------------

#[test]
fn ifd_cycles_and_deep_or_wide_sub_ifd_lists_end_without_looping() {
    let big = jpeg(32, 24);
    // IFD0의 다음이 자신, `SubIFDs`가 자신·서로를 가리킨다.
    let e0 = |th: u32| {
        vec![
            dng_version(),
            longs(0x14A, &[8, 8, 8, 8]),
            long(0x201, th),
            long(0x202, u32::try_from(big.len()).unwrap()),
        ]
    };
    let l0 = ifd_len(&e0(0));
    let mut f = header(8);
    f.extend(ifd(&e0(8 + l0), 8, 8));
    f.extend_from_slice(&big);
    assert_eq!(dec(&f).width, 32, "순환이어도 처음 IFD의 미리보기는 쓴다");
    // 100,000개짜리 `SubIFDs` 목록은 16개까지만 따른다(값 칸이 파일 밖이라 읽히지도 않는다).
    let wide = |n: u32| {
        let mut v = header(8);
        v.extend(ifd(
            &[
                dng_version(),
                Ent {
                    tag: 0x14A,
                    typ: 4,
                    count: n,
                    val: 0x0100_0000u32.to_le_bytes().to_vec(),
                },
            ],
            8,
            0,
        ));
        v
    };
    assert_eq!(kind_of(&wide(100_000)), ErrorKind::UnsupportedFormat);
}

#[test]
fn out_of_range_offsets_and_gigantic_lengths_are_dropped_not_followed() {
    for (off, len) in [
        (u32::MAX, 10),
        (8, u32::MAX),
        (u32::MAX, u32::MAX),
        (1_000_000, 100),
        (0, 0),
    ] {
        let mut f = header(8);
        f.extend(ifd(
            &[dng_version(), long(0x201, off), long(0x202, len)],
            8,
            0,
        ));
        assert_eq!(kind_of(&f), ErrorKind::UnsupportedFormat, "{off} {len}");
    }
    // 머리만 읽은 입력에서 구간이 머리 밖이면 서비스가 전체를 읽고 다시 보도록 `Corrupt`.
    let f = sub_ifd_raw(vec![dng_version()], None, &jpeg(64, 48), &jpeg(16, 12));
    assert_eq!(
        raw::find_preview(&f[..f.len() - jpeg(16, 12).len() - 40], false)
            .map(|_| ())
            .unwrap_err()
            .kind,
        ErrorKind::Corrupt
    );
}

#[test]
fn a_preview_that_is_not_a_jpeg_or_that_is_another_raw_file_is_refused_not_recursed() {
    let inner = dng(None);
    let e = |off: u32, len: u32| vec![dng_version(), long(0x201, off), long(0x202, len)];
    let l = ifd_len(&e(0, 0));
    let mut f = header(8);
    f.extend(ifd(&e(8 + l, u32::try_from(inner.len()).unwrap()), 8, 0));
    f.extend_from_slice(&inner);
    assert_eq!(kind_of(&f), ErrorKind::UnsupportedFormat, "RAW 안의 RAW");
    let mut g = header(8);
    g.extend(ifd(&e(8 + l, 20), 8, 0));
    g.extend_from_slice(b"GIF89a-not-a-jpeg-at-all");
    assert_eq!(kind_of(&g), ErrorKind::UnsupportedFormat);
}

#[test]
fn a_corrupt_preview_fails_that_file_only() {
    let mut bad = jpeg(64, 48);
    let n = bad.len();
    for b in bad.iter_mut().skip(n / 2) {
        *b = 0xAA;
    }
    let f = sub_ifd_raw(vec![dng_version()], None, &bad, &jpeg(16, 12));
    let e = decode(&f, &DecodeOptions::default());
    assert!(e.is_err() || e.is_ok(), "패닉 없이 끝난다");
    if let Err(e) = e {
        assert_ne!(e.kind, ErrorKind::Internal);
    }
}

// ---- 퍼징 스모크 ---------------------------------------------------------------------------------

#[test]
fn raw_prefix_truncation_and_random_mutations_never_panic_or_hang() {
    let good = dng(Some(6));
    all_prefixes_never_panic(&good);
    let mut rng = Lcg(0x4A57_0001);
    let muts: Vec<Vec<u8>> = (0..1100)
        .map(|_| {
            let mut m = good.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(m.len().min(160)); // IFD 구역에 집중한다
                if let Some(b) = m.get_mut(i) {
                    *b = rng.next() as u8;
                }
            }
            m
        })
        .collect();
    super::testgen::limited(move || {
        for (n, m) in muts.iter().enumerate() {
            assert_no_panic(decode(m, &DecodeOptions::default()), "decode", n);
            assert_no_panic(
                ImageDecoder.probe(
                    m.get(..m.len().min(crate::service::HEADER_PEEK))
                        .unwrap_or_default(),
                    &Limits::default(),
                ),
                "probe",
                n,
            );
        }
    });
}

// ---- RAF·CR3·CRW(합성 파일: 실제 카메라 파일 벡터 없음, device-checklist M9-04) ----------------------------

fn raf(jpeg_at: u32, jpeg_len: u32, jpeg: &[u8]) -> Vec<u8> {
    let mut f = b"FUJIFILMCCD-RAW 0201".to_vec();
    f.resize(84, 0);
    f.extend_from_slice(&jpeg_at.to_be_bytes());
    f.extend_from_slice(&jpeg_len.to_be_bytes());
    f.resize(160, 0);
    f.extend_from_slice(jpeg);
    f.extend_from_slice(&[0x77; 64]);
    f
}

fn cr3(extra_head: usize, prvw: &[u8], thmb: &[u8]) -> Vec<u8> {
    let bx = |kind: &[u8; 4], body: &[u8]| {
        let mut v = u32::try_from(body.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    };
    let pre = |j: &[u8]| {
        let mut b = vec![0, 0, 0, 1, 0, 8, 0, 6, 0, 0, 0, 0]; // 크기·시간 칸(읽지 않는다)
        b.extend_from_slice(&u32::try_from(j.len()).unwrap().to_be_bytes());
        b.extend_from_slice(j);
        b
    };
    let mut uuid = vec![
        0xEA, 0xF4, 0x2B, 0x5E, 0x1C, 0x98, 0x4B, 0x88, 0xB9, 0xFB, 0xB7, 0xDC, 0x40, 0x6E, 0x4D,
        0x16,
    ];
    uuid.extend(vec![0u8; extra_head]);
    uuid.extend(bx(b"THMB", &pre(thmb)));
    uuid.extend(bx(b"PRVW", &pre(prvw)));
    let mut f = bx(b"ftyp", b"crx \0\0\0\x01crx isom");
    f.extend(bx(b"moov", &bx(b"uuid", &uuid)));
    f.extend(bx(b"mdat", &[0x55; 32]));
    f
}

fn crw(records: &[(u16, &[u8])]) -> Vec<u8> {
    // 머리 26바이트 → 힙: [레코드 데이터들][레코드 표][표 위치(4)].
    let mut f = b"II".to_vec();
    f.extend_from_slice(&26u32.to_le_bytes());
    f.extend_from_slice(b"HEAPCCDR");
    f.resize(26, 0);
    let mut table = u16::try_from(records.len()).unwrap().to_le_bytes().to_vec();
    let mut data = Vec::new();
    for (typ, d) in records {
        table.extend_from_slice(&typ.to_le_bytes());
        table.extend_from_slice(&u32::try_from(d.len()).unwrap().to_le_bytes());
        table.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        data.extend_from_slice(d);
    }
    let table_at = u32::try_from(data.len()).unwrap();
    f.extend(data);
    f.extend(table);
    f.extend_from_slice(&table_at.to_le_bytes());
    f
}

#[test]
fn raf_cr3_and_crw_previews_are_extracted_from_their_own_containers() {
    let (big, thumb) = (jpeg(48, 32), jpeg(12, 8));
    let raf_file = raf(160, u32::try_from(big.len()).unwrap(), &big);
    assert_eq!(guess_format(&raf_file), Some(Format::Raw));
    assert_eq!(dec(&raf_file).width, 48);
    for extra in [0, 8] {
        let f = cr3(extra, &big, &thumb);
        assert_eq!(guess_format(&f), Some(Format::Raw), "CR3 {extra}");
        let img = dec(&f);
        assert_eq!(
            (img.width, img.height),
            (48, 32),
            "큰 쪽(PRVW)을 고른다 {extra}"
        );
    }
    let f = crw(&[(0x2005, &vec![0x33; 400]), (0x2008, &thumb), (0x2007, &big)]);
    assert_eq!(guess_format(&f), Some(Format::Raw));
    assert_eq!(
        (
            dec(&f).width,
            ImageDecoder.probe(&f, &Limits::default()).unwrap().format
        ),
        (48, Format::Raw)
    );
}

#[test]
fn bad_raf_cr3_and_crw_inputs_are_unsupported_or_corrupt_never_panics() {
    let big = jpeg(48, 32);
    for (name, f) in [
        ("raf 범위 밖", raf(u32::MAX, 100, &big)),
        ("raf 거대 길이", raf(160, u32::MAX, &big)),
        ("raf JPEG 아님", raf(160, 20, b"not a jpeg at all....")),
        ("cr3 미리보기 없음", cr3(0, b"nothing", b"here")),
        ("crw 레코드 없음", crw(&[])),
        ("crw 범위 밖", {
            let mut f = crw(&[(0x2007, &big)]);
            let at = f.len() - 4 - 10 + 6;
            f[at..at + 4].copy_from_slice(&0x00FF_FFFFu32.to_le_bytes());
            f
        }),
    ] {
        let k = kind_of(&f);
        assert!(
            matches!(k, ErrorKind::UnsupportedFormat | ErrorKind::Corrupt),
            "{name}: {k:?}"
        );
    }
}

#[test]
fn raf_cr3_and_crw_prefixes_and_mutations_never_panic_or_hang() {
    let big = jpeg(24, 16);
    let files = [
        raf(160, u32::try_from(big.len()).unwrap(), &big),
        cr3(0, &big, &jpeg(8, 8)),
        crw(&[(0x2007, &big), (0x2800, &[0; 4])]),
    ];
    let mut rng = Lcg(0x4A57_0002);
    let mut cases: Vec<Vec<u8>> = Vec::new();
    for f in &files {
        cases.extend((0..f.len()).map(|n| f.get(..n).unwrap_or_default().to_vec()));
        for _ in 0..400 {
            let mut m = f.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(m.len().min(220));
                if let Some(b) = m.get_mut(i) {
                    *b = rng.next() as u8;
                }
            }
            cases.push(m);
        }
    }
    super::testgen::limited(move || {
        for (n, m) in cases.iter().enumerate() {
            assert_no_panic(decode(m, &DecodeOptions::default()), "decode", n);
        }
    });
}

// ---- 서비스와 같은 순서(머리 probe → 실패면 전체 probe → plan → decode) -------------------------------

/// `DecodeService`가 하는 일을 그대로: 머리 64 KiB로 `probe`, 실패하고 파일이 더 길면 전체로 다시 `probe`, `plan`, `decode`.
fn like_the_service(bytes: &[u8]) -> Result<(ImageInfo, DecodedImage), ViewerError> {
    let head = bytes.get(..crate::service::HEADER_PEEK).unwrap_or(bytes);
    let limits = Limits::default();
    let info = match ImageDecoder.probe(head, &limits) {
        Ok(i) => i,
        Err(_) if head.len() < bytes.len() => ImageDecoder.probe(bytes, &limits)?,
        Err(e) => return Err(e),
    };
    plan(&info, &DecodeOptions::default())?;
    Ok((info, decode(bytes, &DecodeOptions::default())?))
}

#[test]
fn a_raw_whose_preview_lies_beyond_the_head_opens_through_the_service_sequence() {
    // 70 KiB 문자열 태그(0x010E)가 IFD 뒤에 와서 미리보기가 머리 밖으로 밀린다.
    let f = sub_ifd_raw(
        vec![dng_version(), ascii(0x010E, &"x".repeat(70_000))],
        Some(6),
        &jpeg(64, 48),
        &jpeg(16, 12),
    );
    assert!(f.len() > crate::service::HEADER_PEEK);
    assert!(
        ImageDecoder
            .probe(&f[..crate::service::HEADER_PEEK], &Limits::default())
            .is_err()
    );
    let (info, img) = like_the_service(&f).unwrap();
    assert_eq!((info.format, info.width, img.width), (Format::Raw, 64, 64));
    assert_eq!(img.orientation, Orientation::Rotate90);
}

#[cfg(feature = "svg")]
#[test]
fn an_svg_opens_through_the_service_sequence() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"20\"><rect width=\"30\" height=\"20\" fill=\"#123456\"/></svg>";
    let (info, img) = like_the_service(svg.as_bytes()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Svg, 2048, 1365)
    );
    assert!(img.still().is_some());
}

#[test]
fn a_large_ugoira_opens_through_the_service_sequence() {
    // 프레임 PNG가 큰 UGOIRA ZIP(64 KiB 초과): 머리 probe는 실패하고 전체 probe가 받는다.
    let noise = |seed: u64| {
        let mut rng = Lcg(seed);
        let img = image::RgbImage::from_fn(96, 96, |_, _| {
            image::Rgb([rng.next() as u8, rng.next() as u8, rng.next() as u8])
        });
        encode(
            &image::DynamicImage::ImageRgb8(img),
            image::ImageFormat::Png,
        )
    };
    let list = "{\"frames\":[{\"file\":\"a.png\",\"delay\":50},{\"file\":\"b.png\",\"delay\":60},{\"file\":\"c.png\",\"delay\":70}]}";
    let z = crate::archive::testgen::zip(&[
        crate::archive::testgen::Z::new("a.png", &noise(1)).stored(),
        crate::archive::testgen::Z::new("b.png", &noise(2)).stored(),
        crate::archive::testgen::Z::new("c.png", &noise(3)).stored(),
        crate::archive::testgen::Z::new("animation.json", list.as_bytes()),
    ]);
    assert!(z.len() > crate::service::HEADER_PEEK);
    assert!(
        ImageDecoder
            .probe(&z[..crate::service::HEADER_PEEK], &Limits::default())
            .is_err()
    );
    let (info, img) = like_the_service(&z).unwrap();
    assert_eq!(
        (info.format, info.width, info.height, info.animated),
        (Format::Ugoira, 96, 96, true)
    );
    assert_eq!(img.animation().map(|a| a.frame_count()), Some(3));
}

/// CRW 레코드 표를 직접 쓴다: 레코드 (형식, 길이, 오프셋) 목록, 표는 힙 `[0..len-4-표]` 뒤.
fn crw_table(recs: &[(u16, u32, u32)], tail: &[u8]) -> Vec<u8> {
    let mut f = b"II".to_vec();
    f.extend_from_slice(&26u32.to_le_bytes());
    f.extend_from_slice(b"HEAPCCDR");
    f.resize(26, 0);
    let mut heap = tail.to_vec();
    let table_at = u32::try_from(heap.len()).unwrap();
    heap.extend_from_slice(&u16::try_from(recs.len()).unwrap().to_le_bytes());
    for (t, l, o) in recs {
        heap.extend_from_slice(&t.to_le_bytes());
        heap.extend_from_slice(&l.to_le_bytes());
        heap.extend_from_slice(&o.to_le_bytes());
    }
    heap.extend_from_slice(&table_at.to_le_bytes());
    f.extend(heap);
    f
}

#[test]
fn a_self_referencing_crw_directory_ends_within_the_visit_budget() {
    // 보고서의 2.6 KB 파일: 하위 디렉터리 레코드 256개가 전부 힙 전체(오프셋 0)를 가리킨다. 예전에는 256^4걸음.
    let heap_len = 256 * 10 + 2 + 4;
    let selfref = vec![(0x2800u16, u32::try_from(heap_len).unwrap(), 0u32); 256];
    let f = crw_table(&selfref, &[]);
    assert!(f.len() < 3000);
    assert!(raw_other::crw_visits(&f) <= 256, "표를 한 번만 훑는다");
    assert!(matches!(
        ImageDecoder
            .decode(&f, &DecodeOptions::default())
            .map_err(|e| e.kind),
        Err(ErrorKind::UnsupportedFormat)
    ));
    // 서로 다른 하위 범위가 많이 중첩돼도 방문 예산(1,024)이 막는다: 부모보다 1바이트씩 짧은 범위.
    let heap = 256 * 10 + 2 + 4 + 8;
    let nested: Vec<(u16, u32, u32)> = (0..256u32)
        .map(|i| (0x2800, u32::try_from(heap).unwrap() - 1 - i, 0))
        .collect();
    let g = crw_table(&nested, &[0xFF, 0xD8, 0xFF, 0xC0, 0, 0, 0, 0]);
    assert!(raw_other::crw_visits(&g) <= 1024);
    // 하위 디렉터리 + JPEG 후보 혼합: 후보를 하나만 쥐므로 메모리가 후보 수에 비례하지 않는다.
    let mixed: Vec<(u16, u32, u32)> = (0..256)
        .map(|i| {
            if i % 2 == 0 {
                (0x2800, 100, 0)
            } else {
                (0x2005, 8, 0)
            }
        })
        .collect();
    let h = crw_table(&mixed, &[0xFF, 0xD8, 0xFF, 0xC0, 0, 0, 0, 0]);
    assert!(raw_other::crw_visits(&h) <= 1024);
    let r = ImageDecoder.decode(&h, &DecodeOptions::default());
    assert!(r.is_err());
}
