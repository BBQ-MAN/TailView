//! M7 수정 2회차 시험(D-78~): 프롬프트 파서 시간 상한·텍스트 청크 개수·서비스 데드라인·정화 문자·경계값.

use super::report::read_meta_bytes;
use super::samples::*;
use std::time::{Duration, Instant};

/// 시간 상한은 release 기준 1 s이고 디버그에서도 안정적이도록 넉넉히 잡는다(고치기 전 입력은 수십 초~수 분).
const BUDGET: Duration = Duration::from_secs(3);

fn within(max: Duration, f: impl FnOnce()) {
    let t = Instant::now();
    f();
    eprintln!("elapsed {:?}", t.elapsed()); // --nocapture로 실제 시간을 본다(고치기 전 release: 41 s·12 s)
    assert!(t.elapsed() < max, "{:?}", t.elapsed());
}

fn png_with_text(keyword: &str, text: &str) -> Vec<u8> {
    png_with_chunks(&png_image(2, 2), &[text_chunk(keyword, text)])
}

// ---- 1. 프롬프트 파서 시간 ----------------------------------------------------------------------------------

#[test]
fn webui_settings_line_with_many_commas_is_linear() {
    for filler in [", a", ", a: b", ", a: \"x", ", \"", ", Model hash"] {
        let text = format!(
            "p\nSteps: 1{}",
            filler.repeat(1_040_000 / filler.len() - 10)
        );
        let png = png_with_text("parameters", &text);
        within(BUDGET, || {
            let r = read_meta_bytes(&png);
            assert!(r.prompt.is_some(), "{filler}");
        });
    }
}

#[test]
fn comfy_samplers_pointing_at_a_huge_non_string_node_stay_fast() {
    let big = format!("[{}0]", "0,".repeat(150_000));
    let mut json = format!(r#"{{"1":{{"class_type":"CLIPTextEncode","inputs":{{"text":{big}}}}}"#);
    for i in 0..3000 {
        json.push_str(&format!(
            r#","s{i}":{{"class_type":"KSampler","inputs":{{"seed":{i},"positive":["1",0],"negative":["1",0]}}}}"#
        ));
    }
    json.push('}');
    assert!(json.len() < 1_000_000, "{}", json.len());
    let png = png_with_text("prompt", &json);
    within(BUDGET, || {
        let r = read_meta_bytes(&png);
        // 글자 텍스트가 없으니 프롬프트는 없다. 중요한 것은 시간이다.
        assert!(r.prompt.is_none());
    });
}

// ---- 2. 내장 썸네일 미리보기 ---------------------------------------------------------------------------------

fn jpeg_with_thumb(thumb: Vec<u8>) -> Vec<u8> {
    let mut ifd = camera_ifd();
    ifd.thumbnail = Some(thumb);
    jpeg_with_exif(&jpeg_image(24, 16), &ifd, true)
}

#[test]
fn small_thumbnail_becomes_a_downscaled_rgba_preview_and_the_jpeg_is_dropped() {
    let r = read_meta_bytes(&jpeg_with_thumb(jpeg_image(400, 300)));
    let t = r.exif.and_then(|e| e.thumbnail).unwrap();
    let p = t.preview.unwrap();
    assert!(
        p.width.max(p.height) <= 192 && p.width > 0,
        "{}x{}",
        p.width,
        p.height
    );
    assert_eq!(p.rgba.len(), (p.width * p.height * 4) as usize);
    assert_eq!(t.dimensions, Some((400, 300)));
    assert!(t.jpeg.is_empty());
}

#[test]
fn absurd_declared_thumbnail_sizes_make_no_preview_and_do_not_crash() {
    let mut tested = 0;
    for (w, h) in [
        (65_535, 64),
        (64, 65_535),
        (2049, 8),
        (8192, 8),
        (16_384, 16),
    ] {
        let thumb = jpeg_solid(w, h);
        if thumb.len() > 64 * 1024 {
            continue; // 값 상한(64 KiB) 때문에 어차피 담기지 않는다
        }
        let r = read_meta_bytes(&jpeg_with_thumb(thumb));
        let t = r.exif.and_then(|e| e.thumbnail).unwrap();
        assert!(t.preview.is_none(), "{w}x{h}");
        assert_eq!(t.dimensions, Some((w, h)));
        tested += 1;
    }
    assert!(tested >= 2, "{tested}");
}

#[test]
fn undecodable_thumbnail_has_no_preview() {
    let mut bad = jpeg_image(40, 30);
    bad.truncate(bad.len() / 2);
    let r = read_meta_bytes(&jpeg_with_thumb(bad));
    let t = r.exif.and_then(|e| e.thumbnail).unwrap();
    assert!(t.preview.is_none());
}

// ---- 4. source_label 정화 ----------------------------------------------------------------------------------

#[test]
fn labels_never_carry_newlines_or_bidi_controls() {
    use crate::source::SourceId;
    let entry = |name: &str| SourceId::ArchiveEntry {
        archive: std::path::PathBuf::from("/x/y.cbz"),
        index: 1,
        raw_name: name.as_bytes().to_vec(),
        inner: None,
    };
    let label = crate::source_label(&entry("dir/a\nb\u{202E}gpj.exe\r\n# fake: header"));
    assert!(!label.contains(['\n', '\r', '\u{202E}']), "{label:?}");
    assert!(label.starts_with("ab"), "{label:?}");
    let mem = SourceId::Memory {
        id: 1,
        label: "m\nx\u{2066}y\u{E0041}".into(),
    };
    let label = crate::source_label(&mem);
    assert!(
        !label.contains(['\n', '\u{2066}', '\u{E0041}']),
        "{label:?}"
    );
    #[cfg(unix)]
    {
        let p = std::path::PathBuf::from("/tmp/a\nb\u{202E}.jpg");
        let label = crate::source_label(&SourceId::File { path: p });
        assert!(!label.contains(['\n', '\u{202E}']), "{label:?}");
    }
}

// ---- 7. 정화 누락 문자 ---------------------------------------------------------------------------------------

#[test]
fn invisible_formatting_characters_are_removed() {
    use super::text::{sanitize_block, sanitize_line};
    let nasty = [
        '\u{E0041}',
        '\u{E0000}',
        '\u{E007F}',
        '\u{206A}',
        '\u{206F}',
        '\u{180E}',
        '\u{00AD}',
        '\u{034F}',
        '\u{FE00}',
        '\u{FE0F}',
        '\u{115F}',
        '\u{1160}',
        '\u{3164}',
        '\u{FFA0}',
    ];
    for c in nasty {
        let s = format!("a{c}b");
        assert_eq!(sanitize_line(&s), "ab", "U+{:04X}", c as u32);
        assert_eq!(sanitize_block(&s), "ab", "U+{:04X}", c as u32);
    }
    // 일반 글은 그대로: 한글 음절·이모지(ZWJ·변이 선택자 없는 것)·가나.
    assert_eq!(sanitize_line("한글 カメラ 😀"), "한글 カメラ 😀");
}

// ---- 5. 텍스트 청크 개수 상한 --------------------------------------------------------------------------------

#[test]
fn a_flood_of_empty_text_chunks_keeps_a_small_report_and_the_exif_after_it() {
    let mut chunks: Vec<Vec<u8>> = (0..90_000).map(|_| text_chunk("k", "")).collect();
    chunks.push(png_chunk(b"eXIf", &build_tiff(&camera_ifd(), true)));
    let png = png_with_chunks(&png_image(2, 2), &chunks);
    let r = read_meta_bytes(&png);
    assert!(r.texts.len() <= 64, "{}", r.texts.len());
    assert!(r.exif.is_some(), "뒤에 있는 EXIF를 잃지 않는다");
    assert!(r.notes.contains(&super::MetaNote::Truncated));
    assert!(r.approx_bytes() < 64 * 1024, "{}", r.approx_bytes());
}

#[test]
fn exactly_the_cap_of_text_chunks_is_kept_without_a_truncation_note() {
    let lim = super::MetaLimits::default();
    let chunks: Vec<Vec<u8>> = (0..lim.max_text_chunks)
        .map(|i| text_chunk(&format!("k{i}"), "v"))
        .collect();
    let r = read_meta_bytes(&png_with_chunks(&png_image(2, 2), &chunks));
    assert_eq!(r.texts.len(), lim.max_text_chunks);
    assert!(!r.notes.contains(&super::MetaNote::Truncated));
    let chunks: Vec<Vec<u8>> = (0..=lim.max_text_chunks)
        .map(|i| text_chunk(&format!("k{i}"), "v"))
        .collect();
    let r = read_meta_bytes(&png_with_chunks(&png_image(2, 2), &chunks));
    assert_eq!(r.texts.len(), lim.max_text_chunks);
    assert!(r.notes.contains(&super::MetaNote::Truncated));
}

// ---- 6. 한계 경계값(±1)·청크 길이 거짓·GPS 경도 ------------------------------------------------------------------

use super::container::{jpeg_blocks, webp_blocks};
use super::exif::exif_parse_with;
use super::png::png_text_walk;
use super::tests_hostile::{ifd_le, tiff_le};
use super::{ByteSource, MetaLimits};

/// 요청한 바이트 수를 세는 소스(청크 길이를 속인 입력이 실제로 읽히지 않는지 본다).
struct Counting {
    data: Vec<u8>,
    requested: usize,
}

impl ByteSource for Counting {
    fn size(&self) -> u64 {
        self.data.len() as u64
    }

    fn read_at(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        self.requested += len;
        let mut s: &[u8] = &self.data;
        s.read_at(offset, len)
    }
}

#[test]
fn png_chunks_longer_than_their_cap_are_not_read() {
    let lim = MetaLimits::default();
    let big = lim.max_text_total + 4096;
    for chunk in [
        text_chunk("k", &"a".repeat(big)),
        png_chunk(b"eXIf", &vec![0u8; lim.max_exif_block + 4096]),
    ] {
        let mut src = Counting {
            data: png_with_chunks(&png_image(2, 2), &[chunk]),
            requested: 0,
        };
        let t = png_text_walk(&mut src, &lim);
        assert!(t.truncated && t.texts.is_empty() && t.exif.is_none());
        assert!(src.requested < 64 * 1024, "읽은 바이트 {}", src.requested);
    }
}

fn riff_chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

#[test]
fn webp_exif_and_xmp_chunks_longer_than_their_cap_are_not_read() {
    let lim = MetaLimits::default();
    for (id, cap) in [(b"EXIF", lim.max_exif_block), (b"XMP ", lim.max_xmp)] {
        let mut data = b"RIFF\0\0\0\0WEBP".to_vec();
        data.extend(riff_chunk(id, &vec![b'a'; cap + 4096]));
        let mut src = Counting { data, requested: 0 };
        let b = webp_blocks(&mut src, &lim);
        assert!(b.truncated && b.exif.is_none() && b.xmp.is_none());
        assert!(src.requested < 64 * 1024, "읽은 바이트 {}", src.requested);
    }
}

#[test]
fn jpeg_exif_and_xmp_over_a_lowered_cap_are_not_read() {
    let lim = MetaLimits {
        max_exif_block: 100,
        max_xmp: 100,
        ..MetaLimits::default()
    };
    let mut exif = b"Exif\0\0".to_vec();
    exif.extend(vec![0u8; 400]);
    let mut src = Counting {
        data: jpeg_with_app1(&jpeg_image(8, 8), &exif),
        requested: 0,
    };
    let b = jpeg_blocks(&mut src, &lim);
    assert!(b.truncated && b.exif.is_none());
    assert!(src.requested < 4096, "{}", src.requested);
}

fn chain(n: u32) -> Vec<u8> {
    let mut body = Vec::new();
    for i in 0..n {
        body.extend(ifd_le(&[], if i + 1 == n { 0 } else { 8 + (i + 1) * 6 }));
    }
    tiff_le(&body)
}

#[test]
fn ifd_visit_limit_is_exact() {
    for cap in [5usize, 64] {
        let lim = MetaLimits {
            max_ifds: cap,
            ..MetaLimits::default()
        };
        let at = exif_parse_with(&chain(cap as u32), &lim).unwrap();
        assert!(!at.limits_hit, "정확히 {cap}개는 허용");
        let over = exif_parse_with(&chain(cap as u32 + 1), &lim).unwrap();
        assert!(over.limits_hit, "{} 번째에서 멈춘다", cap + 1);
    }
}

/// 깊이 0..len-1의 ExifIFD 사슬. 마지막 IFD에만 Orientation이 있다.
fn nested(len: u32) -> Vec<u8> {
    let mut body = Vec::new();
    for i in 0..len {
        if i + 1 == len {
            body.extend(ifd_le(&[(0x0112, 3, 1, 1)], 0));
        } else {
            body.extend(ifd_le(&[(0x8769, 4, 1, 8 + (i + 1) * 18)], 0));
        }
    }
    tiff_le(&body)
}

#[test]
fn nesting_depth_limit_is_exact() {
    for max_depth in [2usize, 4] {
        let lim = MetaLimits {
            max_depth,
            ..MetaLimits::default()
        };
        let ok = exif_parse_with(&nested(max_depth as u32 + 1), &lim).unwrap();
        assert_eq!(ok.tags.len(), 1, "깊이 {max_depth}는 허용");
        assert!(!ok.limits_hit);
        let cut = exif_parse_with(&nested(max_depth as u32 + 2), &lim).unwrap();
        assert!(
            cut.tags.is_empty() && cut.limits_hit,
            "깊이 {} 는 자른다",
            max_depth + 1
        );
    }
}

#[test]
fn value_size_limit_is_exact() {
    let lim = MetaLimits {
        max_value_bytes: 16,
        ..MetaLimits::default()
    };
    let with_len = |n: u32| {
        let mut body = ifd_le(&[(0x010F, 2, n, 26)], 0);
        body.extend(vec![b'a'; n as usize]);
        exif_parse_with(&tiff_le(&body), &lim).unwrap()
    };
    let at = with_len(16);
    assert_eq!(at.tags.len(), 1);
    assert!(!at.limits_hit);
    let over = with_len(17);
    assert!(over.limits_hit);
    assert!(
        over.tags.iter().all(|t| t.value.contains("too large")),
        "값은 읽지 않고 자리표시만: {:?}",
        over.tags
    );
}

#[test]
fn the_clock_is_checked_inside_a_long_ifd_not_only_between_ifds() {
    // UserComment 60 KB짜리 태그 1000개가 든 IFD 하나. 시계 상한 1 ms: IFD 안 256번째 태그에서 멈춰야 한다.
    let n = 1000u32;
    let data_at = 8 + 2 + n * 12 + 4;
    let entries: Vec<(u16, u16, u32, u32)> = (0..n).map(|_| (0x9286, 7, 60_000, data_at)).collect();
    let mut body = ifd_le(&entries, 0);
    let mut blob = b"ASCII\0\0\0".to_vec();
    blob.extend(vec![b'x'; 60_000 - 8]);
    body.extend(blob);
    let lim = MetaLimits {
        max_time: Duration::from_millis(1),
        ..MetaLimits::default()
    };
    let info = exif_parse_with(&tiff_le(&body), &lim).unwrap();
    assert!(info.limits_hit);
    assert!(info.tags.len() < n as usize, "{}", info.tags.len());
}

#[test]
fn gps_longitude_past_180_is_rejected_at_the_boundary() {
    use super::GpsPosition;
    let pos = |lon: [f64; 3]| GpsPosition::from_exif(Some('N'), [0.0; 3], Some('E'), lon, None);
    assert!(pos([180.0, 0.0, 0.0]).is_some());
    assert!(pos([180.0, 30.0, 0.0]).is_none());
    assert!(pos([179.0, 59.0, 59.0]).is_some());
    let lat = |d: [f64; 3]| GpsPosition::from_exif(Some('N'), d, Some('E'), [0.0; 3], None);
    assert!(lat([90.0, 0.0, 0.0]).is_some());
    assert!(lat([90.0, 0.0, 1.0]).is_none());
    assert!(GpsPosition::new(0.0, -180.000001, None).is_none());
}

// ---- 11. read_range 길이 상한 ------------------------------------------------------------------------------------

#[test]
fn read_range_never_returns_more_than_its_cap() {
    use crate::archive::ReadCtx;
    use crate::source::{MAX_RANGE_BYTES, SourceId, SourceReader};
    let dir = crate::testutil::TempDir::new();
    let path = dir.write("big.bin", &vec![7u8; MAX_RANGE_BYTES + 4096]);
    let ctx = ReadCtx::new(
        crate::cancel::CancelToken::default(),
        Instant::now() + Duration::from_secs(10),
    );
    let mut open = SourceReader
        .open_with(&SourceId::File { path }, 1 << 30, &ctx)
        .unwrap();
    assert_eq!(
        open.read_range(0, usize::MAX).unwrap().len(),
        MAX_RANGE_BYTES
    );
    assert_eq!(open.read_range(10, 5).unwrap().len(), 5);
}

// ---- 3. 단계마다 중단 확인 -------------------------------------------------------------------------------------

fn rich_jpeg() -> Vec<u8> {
    let mut ifd = camera_ifd();
    ifd.thumbnail = None;
    let with_exif = jpeg_with_exif(&jpeg_image(24, 16), &ifd, true);
    jpeg_with_xmp(&with_exif, &xmp_packet("t", "c", 3, &["k"], "tool"))
}

fn read_stopping_at(call: usize) -> super::MetaReport {
    let calls = std::cell::Cell::new(0usize);
    let stop = || {
        calls.set(calls.get() + 1);
        calls.get() >= call
    };
    let bytes = rich_jpeg();
    let mut src: &[u8] = &bytes;
    super::read_meta_with(&mut src, &MetaLimits::default(), &stop)
}

#[test]
fn the_stop_condition_is_checked_between_stages_and_keeps_what_was_read() {
    use super::MetaNote::Truncated;
    let full = read_stopping_at(usize::MAX);
    assert!(full.exif.is_some() && full.xmp.is_some() && !full.notes.contains(&Truncated));
    let none = read_stopping_at(1); // 컨테이너 읽기 전
    assert!(none.exif.is_none() && none.xmp.is_none() && none.notes.contains(&Truncated));
    let before_exif = read_stopping_at(2);
    assert!(before_exif.exif.is_none() && before_exif.xmp.is_none());
    let before_xmp = read_stopping_at(3);
    assert!(before_xmp.exif.is_some() && before_xmp.xmp.is_none());
    assert!(before_xmp.notes.contains(&Truncated));
    let last = read_stopping_at(4); // 프롬프트 단계 전
    assert!(last.exif.is_some() && last.xmp.is_some() && last.notes.contains(&Truncated));
}

// ---- 10. 프롬프트 설정 값 정화·중복 ----------------------------------------------------------------------------------

#[test]
fn prompt_setting_values_are_sanitized_in_every_format() {
    let webui = "p\nSteps: 20, Sampler: Eu\u{202E}ler\u{0}a, Size: 5\u{2066}12x512";
    let r = read_meta_bytes(&png_with_text("parameters", webui));
    let comfy = r#"{"1":{"class_type":"KSampler","inputs":{"seed":1,"sampler_name":"eu\u202eler\n","positive":["2",0],"negative":["2",0]}},
        "2":{"class_type":"CLIPTextEncode","inputs":{"text":"a"}}}"#;
    let c = read_meta_bytes(&png_with_text("prompt", comfy));
    let nai = r#"{"prompt":"a","uc":"b","sampler":"k\u202e_euler\u0000"}"#;
    let n = read_meta_bytes(&png_with_text("Comment", nai));
    for rep in [r, c, n] {
        let p = rep.prompt.unwrap();
        assert!(!p.settings.is_empty());
        for (k, v) in &p.settings {
            let bad = |s: &str| {
                s.chars().any(|c| {
                    c.is_control() || ('\u{202A}'..='\u{202E}').contains(&c) || c == '\u{2066}'
                })
            };
            assert!(!bad(k) && !bad(v), "{k:?}={v:?}");
        }
    }
}

#[test]
fn comfy_settings_are_collected_once_even_when_samplers_have_no_resolvable_links() {
    let mut json = String::from("{");
    for i in 0..20 {
        json.push_str(&format!(
            r#""s{i}":{{"class_type":"KSampler","inputs":{{"seed":{i},"steps":20,"positive":["x",0]}}}},"#
        ));
    }
    json.push_str(r#""t":{"class_type":"CLIPTextEncode","inputs":{"text":"hello"}}}"#);
    let p = read_meta_bytes(&png_with_text("prompt", &json))
        .prompt
        .unwrap();
    assert_eq!(p.positive, "hello");
    let seeds = p.settings.iter().filter(|(k, _)| k == "seed").count();
    assert_eq!(seeds, 1, "{:?}", p.settings);
}
