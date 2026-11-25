//! 메타 파서의 정확성 시험: 샘플 필드·GPS·XMP·PNG 텍스트·AI 프롬프트·정화. 상한·손상 시험은 `tests_hostile.rs`,
//! 서비스 시험은 `tests_service.rs`.

use super::exif::{Ifd, exif_parse};
use super::gps::GpsPosition;
use super::prompt::{PromptKind, ai_prompt};
use super::report::{MetaFormat, MetaNote, MetaTab, read_meta_bytes};
use super::samples::*;
use super::xmp::xmp_parse;
use super::{MetaError, png_text_parse};

fn jpeg_with(ifd: &IfdSpec, le: bool) -> Vec<u8> {
    jpeg_with_exif(&jpeg_image(24, 16), ifd, le)
}

// ---- EXIF 필드 ------------------------------------------------------------------------------------------------

#[test]
fn exif_camera_fields_are_exact_little_and_big_endian() {
    for le in [true, false] {
        let info = exif_parse(&build_tiff(&camera_ifd(), le)).unwrap();
        assert_eq!(info.little_endian, le);
        assert_eq!(info.get(Ifd::Primary, 0x010F), Some("ACME"));
        assert_eq!(info.get(Ifd::Primary, 0x0110), Some("ACME Cam X100"));
        assert_eq!(info.orientation, Some(6));
        assert_eq!(info.get(Ifd::Exif, 0x829A), Some("1/250 s"));
        assert_eq!(info.get(Ifd::Exif, 0x829D), Some("f/2.8"));
        assert_eq!(info.get(Ifd::Exif, 0x8827), Some("200"));
        assert_eq!(info.get(Ifd::Exif, 0x920A), Some("50 mm"));
        assert_eq!(info.get(Ifd::Exif, 0xA002), Some("6000"));
        assert_eq!(info.get(Ifd::Primary, 0x0112), Some("Rotate 90 CW (6)"));
        let s = info.summary();
        assert_eq!(s.date_time.as_deref(), Some("2026:11:26 14:03:09"));
        assert_eq!(s.camera.as_deref(), Some("ACME Cam X100"));
        assert_eq!(s.lens.as_deref(), Some("ACME 50mm F1.8"));
        assert_eq!(
            s.exposure.as_deref(),
            Some("1/250 s  f/2.8  ISO 200  50 mm")
        );
        assert_eq!(s.software.as_deref(), Some("tailview-sample 1.0"));
        assert_eq!(s.pixel_size, Some((6000, 4000)));
        assert!(!info.limits_hit);
        assert_eq!(info.skipped, 0);
    }
}

#[test]
fn exif_prefix_is_optional_and_tags_are_named_by_ifd() {
    let mut with_prefix = b"Exif\0\0".to_vec();
    with_prefix.extend(build_tiff(&camera_ifd(), true));
    let a = exif_parse(&with_prefix).unwrap();
    let b = exif_parse(&build_tiff(&camera_ifd(), true)).unwrap();
    assert_eq!(a.tags, b.tags);
    let make = a.tags.iter().find(|t| t.tag == 0x010F).unwrap();
    assert_eq!((make.ifd, make.name.as_str()), (Ifd::Primary, "Make"));
    let iso = a.tags.iter().find(|t| t.tag == 0x8827).unwrap();
    assert_eq!((iso.ifd, iso.name.as_str()), (Ifd::Exif, "ISOSpeedRatings"));
    // 하위 IFD 포인터 자체는 목록에 없다.
    assert!(a.tags.iter().all(|t| t.tag != 0x8769 && t.tag != 0x8825));
}

#[test]
fn unknown_tag_gets_hex_name() {
    let spec = IfdSpec {
        tags: vec![(0xBEEF, V::Short(vec![7]))],
        ..IfdSpec::default()
    };
    let info = exif_parse(&build_tiff(&spec, true)).unwrap();
    assert_eq!(
        info.tags.first().map(|t| t.name.as_str()),
        Some("Tag 0xBEEF")
    );
}

#[test]
fn maker_note_is_flagged_but_never_interpreted() {
    let info = exif_parse(&build_tiff(&camera_ifd(), true)).unwrap();
    assert!(info.has_maker_note);
    let note = info.get(Ifd::Exif, 0x927C).unwrap();
    assert!(
        note.contains("10 bytes") && note.contains("not interpreted"),
        "{note}"
    );
}

#[test]
fn gps_signs_and_conversion_through_exif() {
    let mut ifd = camera_ifd();
    ifd.gps = Some(Box::new(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41])));
    let p = exif_parse(&build_tiff(&ifd, true)).unwrap().gps.unwrap();
    assert!((p.lat - (37.0 + 33.0 / 60.0 + 59.0 / 3600.0)).abs() < 1e-6);
    assert!((p.lon - (126.0 + 58.0 / 60.0 + 41.0 / 3600.0)).abs() < 1e-6);
    let mut ifd = camera_ifd();
    ifd.gps = Some(Box::new(gps_ifd("S", [33, 51, 35], "W", [151, 12, 40])));
    let p = exif_parse(&build_tiff(&ifd, false)).unwrap().gps.unwrap();
    assert!(p.lat < 0.0 && p.lon < 0.0, "{p:?}");
}

#[test]
fn gps_out_of_range_or_missing_parts_are_rejected() {
    for (lat, lon) in [
        ([91, 0, 0], [10, 0, 0]),
        ([10, 0, 0], [181, 0, 0]),
        ([10, 61, 0], [10, 0, 0]),
    ] {
        let mut ifd = camera_ifd();
        ifd.gps = Some(Box::new(gps_ifd("N", lat, "E", lon)));
        assert_eq!(
            exif_parse(&build_tiff(&ifd, true)).unwrap().gps,
            None,
            "{lat:?} {lon:?}"
        );
    }
    // 위도만 있다.
    let mut ifd = camera_ifd();
    let mut g = gps_ifd("N", [10, 0, 0], "E", [10, 0, 0]);
    g.tags.retain(|(t, _)| *t != 4);
    ifd.gps = Some(Box::new(g));
    assert_eq!(exif_parse(&build_tiff(&ifd, true)).unwrap().gps, None);
    // 분모 0(NaN이 될 값).
    let mut ifd = camera_ifd();
    let mut g = gps_ifd("N", [10, 0, 0], "E", [10, 0, 0]);
    g.tags[1].1 = V::Rational(vec![(1, 0), (0, 1), (0, 1)]);
    ifd.gps = Some(Box::new(g));
    assert_eq!(exif_parse(&build_tiff(&ifd, true)).unwrap().gps, None);
}

#[test]
fn gps_url_from_a_real_file_contains_only_validated_numbers() {
    let mut ifd = camera_ifd();
    ifd.gps = Some(Box::new(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41])));
    let report = read_meta_bytes(&jpeg_with(&ifd, true));
    let url = report.exif.unwrap().gps.unwrap().map_url();
    assert!(
        url.starts_with("https://www.openstreetmap.org/?mlat=37.56"),
        "{url}"
    );
    assert!(url.is_ascii() && !url.contains(' '));
}

#[test]
fn ascii_values_are_sanitized_and_truncated_in_the_list() {
    let hostile = format!("a\u{202E}b\u{0007}c{}", "x".repeat(1000));
    let spec = IfdSpec {
        tags: vec![(0x010E, V::Ascii(hostile))],
        ..IfdSpec::default()
    };
    let info = exif_parse(&build_tiff(&spec, true)).unwrap();
    let v = &info.tags.first().unwrap().value;
    assert!(v.starts_with("ab c"), "{v}");
    assert!(!v.chars().any(|c| c.is_control() || c == '\u{202E}'));
    assert!(v.chars().count() <= 256, "{}", v.chars().count());
}

#[test]
fn user_comment_ascii_and_unicode() {
    let mut ascii = b"ASCII\0\0\0".to_vec();
    ascii.extend_from_slice(b"hello\nworld");
    let mut uni = b"UNICODE\0".to_vec();
    uni.extend("한글 코멘트".encode_utf16().flat_map(u16::to_be_bytes));
    for (le, body, want) in [(true, ascii, "hello\nworld"), (false, uni, "한글 코멘트")] {
        let spec = IfdSpec {
            exif: Some(Box::new(IfdSpec {
                tags: vec![(0x9286, V::Undefined(body))],
                ..IfdSpec::default()
            })),
            ..IfdSpec::default()
        };
        let info = exif_parse(&build_tiff(&spec, le)).unwrap();
        assert_eq!(info.user_comment.as_deref(), Some(want), "le={le}");
    }
}

#[test]
fn thumbnail_range_dimensions_and_bytes() {
    let thumb = jpeg_image(16, 12);
    let mut ifd = camera_ifd();
    ifd.thumbnail = Some(thumb.clone());
    let info = exif_parse(&build_tiff(&ifd, true)).unwrap();
    let t = info.thumbnail.unwrap();
    assert_eq!(t.len, thumb.len());
    assert_eq!(t.dimensions, Some((16, 12)));
    assert_eq!(t.jpeg, thumb);
    assert!(t.offset > 8);
}

#[test]
fn thumbnail_pointing_outside_the_block_is_dropped() {
    let spec = IfdSpec {
        tags: vec![(0x010F, V::ascii("X"))],
        thumbnail: Some(vec![0xFF, 0xD8, 0xFF, 0xD9]),
        ..IfdSpec::default()
    };
    let mut tiff = build_tiff(&spec, true);
    tiff.truncate(tiff.len().saturating_sub(40)); // 썸네일 IFD가 잘려 나간다
    let info = exif_parse(&tiff).unwrap();
    assert!(info.thumbnail.is_none());
}

#[test]
fn not_tiff_is_an_error() {
    assert_eq!(exif_parse(b"").unwrap_err(), MetaError::Corrupt);
    assert_eq!(exif_parse(b"II").unwrap_err(), MetaError::Corrupt);
    assert_eq!(
        exif_parse(b"XX*\0\x08\0\0\0").unwrap_err(),
        MetaError::Corrupt
    );
    assert_eq!(exif_parse(b"II*\0").unwrap_err(), MetaError::Corrupt);
}

// ---- 컨테이너 -------------------------------------------------------------------------------------------------

#[test]
fn jpeg_exif_xmp_and_dimensions_via_read_meta() {
    let with_exif = jpeg_with(&camera_ifd(), true);
    let packet = xmp_packet("제목", "홍길동", 4, &["a", "b"], "Tool 1");
    let file = jpeg_with_xmp(&with_exif, &packet);
    let r = read_meta_bytes(&file);
    assert_eq!(r.format, MetaFormat::Jpeg);
    assert_eq!(r.file_len, file.len() as u64);
    assert_eq!(r.dimensions, Some((24, 16)));
    assert_eq!(r.exif.as_ref().unwrap().orientation, Some(6));
    let x = r.xmp.unwrap();
    assert_eq!(x.title.as_deref(), Some("제목"));
    assert_eq!(x.creator.as_deref(), Some("홍길동"));
    assert_eq!(x.rating.as_deref(), Some("4"));
    assert_eq!(x.keywords, vec!["a", "b"]);
    assert_eq!(x.creator_tool.as_deref(), Some("Tool 1"));
    assert!(x.raw.contains("xmpmeta"));
    assert!(r.notes.is_empty(), "{:?}", r.notes);
}

#[test]
fn plain_jpeg_png_webp_gif_bmp_have_no_metadata_but_still_report() {
    let samples = [
        (jpeg_image(8, 8), MetaFormat::Jpeg),
        (png_image(8, 8), MetaFormat::Png),
        (webp_image(8, 8), MetaFormat::WebP),
    ];
    for (bytes, fmt) in samples {
        let r = read_meta_bytes(&bytes);
        assert_eq!(r.format, fmt);
        assert!(!r.has_metadata(), "{fmt:?}");
        assert_eq!(r.dimensions, Some((8, 8)), "{fmt:?}");
    }
    assert_eq!(read_meta_bytes(b"GIF89a....").format, MetaFormat::Gif);
    assert_eq!(read_meta_bytes(b"BM......").format, MetaFormat::Bmp);
    assert_eq!(read_meta_bytes(b"hello").format, MetaFormat::Unknown);
    assert_eq!(read_meta_bytes(b"").format, MetaFormat::Unknown);
}

#[test]
fn webp_exif_and_xmp_chunks_after_the_image_data() {
    let mut webp = webp_image(8, 8);
    let mut exif = b"Exif\0\0".to_vec();
    exif.extend(build_tiff(&camera_ifd(), true));
    let xmp = xmp_packet("t", "c", 1, &[], "x");
    for (id, data) in [(b"EXIF", exif), (b"XMP ", xmp.into_bytes())] {
        webp.extend_from_slice(id);
        webp.extend_from_slice(&(data.len() as u32).to_le_bytes());
        webp.extend_from_slice(&data);
        if data.len() % 2 == 1 {
            webp.push(0);
        }
    }
    let riff = (webp.len() - 8) as u32;
    webp[4..8].copy_from_slice(&riff.to_le_bytes());
    let r = read_meta_bytes(&webp);
    assert_eq!(r.format, MetaFormat::WebP);
    assert_eq!(
        r.exif.unwrap().summary().camera.as_deref(),
        Some("ACME Cam X100")
    );
    assert_eq!(r.xmp.unwrap().title.as_deref(), Some("t"));
}

#[test]
fn png_exif_chunk_is_read() {
    let tiff = build_tiff(&camera_ifd(), false);
    let png = png_with_chunks(&png_image(8, 8), &[png_chunk(b"eXIf", &tiff)]);
    let r = read_meta_bytes(&png);
    assert_eq!(r.exif.unwrap().orientation, Some(6));
}

// ---- XMP -----------------------------------------------------------------------------------------------------

#[test]
fn xmp_elements_attributes_and_entities() {
    let packet = "<x:xmpmeta xmlns:x='adobe:ns:meta/' xmlns:rdf='r' xmlns:dc='d' xmlns:xmp='x'>\
<rdf:RDF><rdf:Description xmp:Rating='5'>\
<xmp:CreatorTool>Edit &amp; Co &#x41;&#66; &lt;1&gt;</xmp:CreatorTool>\
<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>T1</rdf:li><rdf:li xml:lang='ko'>T2</rdf:li></rdf:Alt></dc:title>\
<dc:description><rdf:Alt><rdf:li>desc</rdf:li></rdf:Alt></dc:description>\
</rdf:Description></rdf:RDF></x:xmpmeta>";
    let x = xmp_parse(packet.as_bytes()).unwrap();
    assert_eq!(x.rating.as_deref(), Some("5"));
    assert_eq!(x.creator_tool.as_deref(), Some("Edit & Co AB <1>"));
    assert_eq!(x.title.as_deref(), Some("T1"));
    assert_eq!(x.description.as_deref(), Some("desc"));
    assert!(x.keywords.is_empty() && x.creator.is_none());
}

#[test]
fn xmp_custom_entities_are_never_expanded_and_doctype_is_rejected() {
    let bomb = "<?xml version='1.0'?><!DOCTYPE lolz [<!ENTITY lol 'lol'><!ENTITY lol2 '&lol;&lol;&lol;&lol;&lol;'>]>\
<x:xmpmeta xmlns:x='a'><dc:title>&lol2;</dc:title></x:xmpmeta>";
    assert_eq!(xmp_parse(bomb.as_bytes()).unwrap_err(), MetaError::Rejected);
    // DOCTYPE 없이 모르는 엔티티: 확장하지 않고(빈 문자열) 계속한다.
    let plain = "<x:xmpmeta xmlns:x='a' xmlns:dc='d'><dc:title><rdf:Alt><rdf:li>a&lol;b</rdf:li></rdf:Alt></dc:title></x:xmpmeta>";
    let x = xmp_parse(plain.as_bytes()).unwrap();
    assert!(
        x.title.as_deref().is_none_or(|t| !t.contains("lol")),
        "{:?}",
        x.title
    );
}

#[test]
fn xmp_rejects_utf16_nul_oversize_and_non_xml() {
    assert_eq!(
        xmp_parse(&[0xFF, 0xFE, b'<', 0]).unwrap_err(),
        MetaError::Unsupported
    );
    assert_eq!(xmp_parse(b"<a>\0</a>").unwrap_err(), MetaError::Unsupported);
    assert_eq!(
        xmp_parse(&vec![b'a'; 1024 * 1024 + 1]).unwrap_err(),
        MetaError::TooLarge
    );
    assert_eq!(xmp_parse(b"just text").unwrap_err(), MetaError::Corrupt);
    assert_eq!(xmp_parse(b"").unwrap_err(), MetaError::Corrupt);
}

#[test]
fn xmp_invalid_utf8_is_lossy_and_raw_is_sanitized() {
    let mut p = b"<x:xmpmeta xmlns:x='a' xmlns:xmp='b'><xmp:CreatorTool>ab".to_vec();
    p.extend_from_slice(&[0xFF, 0xFE, 0xFD]);
    p.extend_from_slice("\u{202E}cd\u{7}</xmp:CreatorTool></x:xmpmeta>".as_bytes());
    let x = xmp_parse(&p).unwrap();
    let tool = x.creator_tool.unwrap();
    assert!(tool.starts_with("ab") && tool.ends_with("cd"), "{tool}");
    assert!(!x.raw.chars().any(|c| c == '\u{202E}' || c == '\u{7}'));
}

// ---- PNG 텍스트 ----------------------------------------------------------------------------------------------

fn png_with_texts(chunks: &[Vec<u8>]) -> Vec<u8> {
    png_with_chunks(&png_image(8, 8), chunks)
}

#[test]
fn png_text_ztxt_itxt_and_keywords() {
    let png = png_with_texts(&[
        text_chunk("Title", "plain"),
        ztxt_chunk("Zipped", "압축된 글\n두 줄"),
        itxt_chunk("Raw", "utf8 한글", false),
        itxt_chunk("Packed", "compressed itxt", true),
    ]);
    let t = png_text_parse(&png);
    let by = |k: &str| {
        t.texts
            .iter()
            .find(|c| c.keyword == k)
            .map(|c| c.text.as_str())
    };
    assert_eq!(by("Title"), Some("plain"));
    assert_eq!(by("Zipped"), Some("압축된 글\n두 줄"));
    assert_eq!(by("Raw"), Some("utf8 한글"));
    assert_eq!(by("Packed"), Some("compressed itxt"));
    assert!(!t.truncated && t.crc_errors == 0);
}

#[test]
fn png_text_latin1_fallback_and_control_cleanup() {
    let mut d = b"k\0caf".to_vec();
    d.push(0xE9);
    d.extend_from_slice(b"\x07x\xE2\x80\xAEy");
    let t = png_text_parse(&png_with_texts(&[png_chunk(b"tEXt", &d)]));
    let c = t.texts.first().unwrap();
    // 유효한 UTF-8이 아니므로 Latin-1로 읽는다. 제어·bidi는 사라진다.
    assert!(c.text.starts_with("caf\u{e9}"), "{:?}", c.text);
    assert!(!c.text.chars().any(|ch| ch.is_control() || ch == '\u{202E}'));
}

#[test]
fn png_xmp_itxt_is_returned_as_xmp() {
    let packet = xmp_packet("ptitle", "p", 3, &[], "t");
    let png = png_with_texts(&[itxt_chunk("XML:com.adobe.xmp", &packet, false)]);
    let r = read_meta_bytes(&png);
    assert_eq!(r.xmp.unwrap().title.as_deref(), Some("ptitle"));
    assert!(r.texts.is_empty());
}

// ---- AI 프롬프트 ---------------------------------------------------------------------------------------------

fn texts_of(chunks: &[Vec<u8>]) -> Vec<super::TextChunk> {
    png_text_parse(&png_with_texts(chunks)).texts
}

#[test]
fn webui_parameters_split_into_fields() {
    let t = texts_of(&[text_chunk("parameters", &webui_parameters())]);
    let p = ai_prompt(&t, None).unwrap();
    assert_eq!(p.kind, PromptKind::StableDiffusionWebUi);
    assert_eq!(
        p.positive,
        "a lighthouse on a cliff at dawn, volumetric light, highly detailed"
    );
    assert_eq!(p.negative, "blurry, low quality, watermark");
    let get = |k: &str| {
        p.settings
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(get("Steps"), Some("28"));
    assert_eq!(get("Sampler"), Some("DPM++ 2M Karras"));
    assert_eq!(get("CFG scale"), Some("7"));
    assert_eq!(get("Seed"), Some("1234567890"));
    assert_eq!(get("Size"), Some("512x768"));
    assert_eq!(get("Model"), Some("sample-model-v1"));
    assert_eq!(get("Lora hashes"), Some("detail: abc123, style: def456"));
    assert_eq!(get("Version"), Some("v1.9.0"));
}

#[test]
fn webui_without_negative_and_with_multiline_prompt() {
    let p = ai_prompt(
        &texts_of(&[text_chunk(
            "parameters",
            "line one\nline two\nSteps: 10, Seed: 5",
        )]),
        None,
    )
    .unwrap();
    assert_eq!(p.positive, "line one\nline two");
    assert_eq!(p.negative, "");
    assert_eq!(p.settings.len(), 2);
    // 설정 줄이 없는 `parameters`도 프롬프트로 보인다.
    let p = ai_prompt(
        &texts_of(&[text_chunk("parameters", "only a prompt")]),
        None,
    )
    .unwrap();
    assert_eq!(p.positive, "only a prompt");
    assert!(p.settings.is_empty());
}

#[test]
fn comfyui_prompt_follows_the_sampler_links() {
    let t = texts_of(&[text_chunk("prompt", &super::samples::comfy_prompt_json())]);
    let p = ai_prompt(&t, None).unwrap();
    assert_eq!(p.kind, PromptKind::ComfyUi);
    assert_eq!(p.positive, "a red fox in the snow");
    assert_eq!(p.negative, "lowres, bad anatomy");
    let get = |k: &str| {
        p.settings
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(get("steps"), Some("20"));
    assert_eq!(get("seed"), Some("42"));
    assert_eq!(get("sampler_name"), Some("euler"));
    assert_eq!(get("model"), Some("sample.safetensors"));
    assert_eq!(get("size"), Some("832x1216"));
}

#[test]
fn comfyui_without_links_falls_back_to_text_nodes_and_garbage_is_none() {
    let json = r#"{"1":{"class_type":"CLIPTextEncode","inputs":{"text":"first"}},"2":{"class_type":"CLIPTextEncode","inputs":{"text":"second"}}}"#;
    let p = ai_prompt(&texts_of(&[text_chunk("prompt", json)]), None).unwrap();
    assert_eq!(p.kind, PromptKind::ComfyUi);
    assert!(!p.positive.is_empty());
    // 노드 그래프가 아니거나 JSON이 아니면 프롬프트가 아니다(원문 텍스트 청크로 보인다).
    for bad in [
        "not json",
        "[1,2,3]",
        "{\"1\":{\"class_type\":\"Other\",\"inputs\":{}}}",
        "{",
    ] {
        assert_eq!(
            ai_prompt(&texts_of(&[text_chunk("prompt", bad)]), None),
            None,
            "{bad}"
        );
    }
    // workflow 청크는 해석하지 않는다.
    assert_eq!(
        ai_prompt(&texts_of(&[text_chunk("workflow", json)]), None),
        None
    );
}

#[test]
fn novelai_comment_fields() {
    let t = texts_of(&[text_chunk(
        "Comment",
        &super::samples::novelai_comment_json(),
    )]);
    let p = ai_prompt(&t, None).unwrap();
    assert_eq!(p.kind, PromptKind::NovelAi);
    assert_eq!(p.positive, "1girl, cherry blossoms, masterpiece");
    assert_eq!(p.negative, "lowres, text");
    assert!(p.settings.iter().any(|(k, v)| k == "steps" && v == "28"));
    assert!(p.settings.iter().all(|(k, _)| k != "prompt" && k != "uc"));
}

#[test]
fn unknown_chunks_stay_raw_text_chunks() {
    let r = read_meta_bytes(&png_with_texts(&[
        text_chunk("Author", "me"),
        text_chunk("Comment", "hello"),
    ]));
    assert!(r.prompt.is_none());
    assert_eq!(r.texts.len(), 2);
    assert!(r.has_metadata());
    assert_eq!(r.tab_text(MetaTab::Prompt), "Author: me\nComment: hello\n");
}

#[test]
fn webui_text_in_a_jpeg_user_comment() {
    let mut body = b"ASCII\0\0\0".to_vec();
    body.extend_from_slice(webui_parameters().as_bytes());
    let mut ifd = camera_ifd();
    ifd.exif
        .as_mut()
        .unwrap()
        .tags
        .push((0x9286, V::Undefined(body)));
    let r = read_meta_bytes(&jpeg_with(&ifd, true));
    let p = r.prompt.unwrap();
    assert_eq!(p.kind, PromptKind::StableDiffusionWebUi);
    assert!(p.positive.starts_with("a lighthouse"));
    // 평범한 UserComment는 프롬프트가 아니다.
    let mut plain = b"ASCII\0\0\0".to_vec();
    plain.extend_from_slice(b"just a note");
    let mut ifd = camera_ifd();
    ifd.exif
        .as_mut()
        .unwrap()
        .tags
        .push((0x9286, V::Undefined(plain)));
    assert!(read_meta_bytes(&jpeg_with(&ifd, true)).prompt.is_none());
}

// ---- 복사·알림 -----------------------------------------------------------------------------------------------

#[test]
fn copy_text_lists_tags_gps_and_is_capped_and_clean() {
    let mut ifd = camera_ifd();
    ifd.gps = Some(Box::new(gps_ifd("N", [37, 33, 59], "E", [126, 58, 41])));
    let r = read_meta_bytes(&jpeg_with(&ifd, true));
    let t = r.tab_text(MetaTab::Exif);
    assert!(
        t.contains("Make: ACME\n") && t.contains("GPS: 37.56"),
        "{t}"
    );
    assert!(!t.chars().any(|c| c.is_control() && c != '\n'));
    assert_eq!(r.tab_text(MetaTab::Xmp), "");
    // 큰 XMP도 256 KiB로 잘린다.
    let big = format!(
        "<x:xmpmeta xmlns:x='a'>{}</x:xmpmeta>",
        "가".repeat(300_000)
    );
    let x = xmp_parse(big.as_bytes()).unwrap();
    let mut rep = read_meta_bytes(&jpeg_image(8, 8));
    rep.xmp = Some(x);
    let copied = rep.tab_text(MetaTab::Xmp);
    assert!(
        copied.len() <= 256 * 1024 && copied.len() > 200_000,
        "{}",
        copied.len()
    );
    assert!(std::str::from_utf8(copied.as_bytes()).is_ok());
}

#[test]
fn broken_blocks_become_notes_not_panics() {
    let file = jpeg_with_app1(&jpeg_image(8, 8), b"Exif\0\0not a tiff at all");
    let r = read_meta_bytes(&file);
    assert!(r.exif.is_none());
    assert!(r.notes.contains(&MetaNote::ExifUnreadable));
    let file = jpeg_with_xmp(&jpeg_image(8, 8), "plain text, no xml");
    assert!(
        read_meta_bytes(&file)
            .notes
            .contains(&MetaNote::XmpUnreadable)
    );
}

#[test]
fn tab_cycle_visits_all_tabs() {
    let mut t = MetaTab::Exif;
    let mut seen = vec![t];
    for _ in 0..2 {
        t = t.next();
        seen.push(t);
    }
    assert_eq!(seen, MetaTab::ALL);
    assert_eq!(t.next(), MetaTab::Exif);
    assert_eq!(MetaTab::Exif.prev(), MetaTab::Prompt);
    assert_eq!(MetaTab::Prompt.prev().next(), MetaTab::Prompt);
}

#[test]
fn gps_position_type_is_reexported() {
    assert!(GpsPosition::new(1.0, 2.0, None).is_some());
}
