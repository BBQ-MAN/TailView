//! EXIF 태그 이름과 값 문자열 만들기. MakerNote는 해석하지 않는다(존재와 크기만).

use super::exif::Ifd;
use super::text::{decode_utf8_or_latin1, decode_utf16, sanitize_line, truncate_chars};

/// 표시 값 한 개의 글자 수 상한.
pub const MAX_DISPLAY_CHARS: usize = 256;
/// 숫자 배열을 풀어 쓰는 개수 상한.
const MAX_LIST: usize = 16;

/// 값 종류(TIFF 타입 번호).
pub const T_BYTE: u16 = 1;
pub const T_ASCII: u16 = 2;
pub const T_SHORT: u16 = 3;
pub const T_LONG: u16 = 4;
pub const T_RATIONAL: u16 = 5;
pub const T_SBYTE: u16 = 6;
pub const T_UNDEFINED: u16 = 7;
pub const T_SSHORT: u16 = 8;
pub const T_SLONG: u16 = 9;
pub const T_SRATIONAL: u16 = 10;
pub const T_FLOAT: u16 = 11;
pub const T_DOUBLE: u16 = 12;
/// IFD 오프셋(TIFF 부속 규격).
pub const T_IFD: u16 = 13;

/// 타입의 한 값 바이트 수. 모르는 타입은 `None`.
pub fn type_size(t: u16) -> Option<usize> {
    Some(match t {
        T_BYTE | T_ASCII | T_SBYTE | T_UNDEFINED => 1,
        T_SHORT | T_SSHORT => 2,
        T_LONG | T_SLONG | T_FLOAT | T_IFD => 4,
        T_RATIONAL | T_SRATIONAL | T_DOUBLE => 8,
        _ => return None,
    })
}

pub const TAG_MAKER_NOTE: u16 = 0x927C;
pub const TAG_USER_COMMENT: u16 = 0x9286;

/// 흔한 태그 이름. 모르는 태그는 `Tag 0x####`.
pub fn tag_name(ifd: Ifd, tag: u16) -> String {
    let known = match ifd {
        Ifd::Gps => gps_name(tag),
        Ifd::Interop => match tag {
            0x0001 => Some("InteroperabilityIndex"),
            0x0002 => Some("InteroperabilityVersion"),
            _ => main_name(tag),
        },
        _ => main_name(tag),
    };
    known.map_or_else(|| format!("Tag 0x{tag:04X}"), str::to_owned)
}

fn gps_name(tag: u16) -> Option<&'static str> {
    Some(match tag {
        0x0000 => "GPSVersionID",
        0x0001 => "GPSLatitudeRef",
        0x0002 => "GPSLatitude",
        0x0003 => "GPSLongitudeRef",
        0x0004 => "GPSLongitude",
        0x0005 => "GPSAltitudeRef",
        0x0006 => "GPSAltitude",
        0x0007 => "GPSTimeStamp",
        0x0008 => "GPSSatellites",
        0x0009 => "GPSStatus",
        0x000A => "GPSMeasureMode",
        0x000B => "GPSDOP",
        0x000C => "GPSSpeedRef",
        0x000D => "GPSSpeed",
        0x000E => "GPSTrackRef",
        0x000F => "GPSTrack",
        0x0010 => "GPSImgDirectionRef",
        0x0011 => "GPSImgDirection",
        0x0012 => "GPSMapDatum",
        0x001D => "GPSDateStamp",
        _ => return None,
    })
}

fn main_name(tag: u16) -> Option<&'static str> {
    Some(match tag {
        0x00FE => "NewSubfileType",
        0x0100 => "ImageWidth",
        0x0101 => "ImageLength",
        0x0102 => "BitsPerSample",
        0x0103 => "Compression",
        0x0106 => "PhotometricInterpretation",
        0x010E => "ImageDescription",
        0x010F => "Make",
        0x0110 => "Model",
        0x0112 => "Orientation",
        0x0115 => "SamplesPerPixel",
        0x011A => "XResolution",
        0x011B => "YResolution",
        0x011C => "PlanarConfiguration",
        0x0128 => "ResolutionUnit",
        0x0131 => "Software",
        0x0132 => "DateTime",
        0x013B => "Artist",
        0x013E => "WhitePoint",
        0x013F => "PrimaryChromaticities",
        0x0201 => "JPEGInterchangeFormat",
        0x0202 => "JPEGInterchangeFormatLength",
        0x0211 => "YCbCrCoefficients",
        0x0213 => "YCbCrPositioning",
        0x0214 => "ReferenceBlackWhite",
        0x8298 => "Copyright",
        0x829A => "ExposureTime",
        0x829D => "FNumber",
        0x8822 => "ExposureProgram",
        0x8827 => "ISOSpeedRatings",
        0x8830 => "SensitivityType",
        0x8832 => "RecommendedExposureIndex",
        0x9000 => "ExifVersion",
        0x9003 => "DateTimeOriginal",
        0x9004 => "DateTimeDigitized",
        0x9010 => "OffsetTime",
        0x9011 => "OffsetTimeOriginal",
        0x9012 => "OffsetTimeDigitized",
        0x9101 => "ComponentsConfiguration",
        0x9102 => "CompressedBitsPerPixel",
        0x9201 => "ShutterSpeedValue",
        0x9202 => "ApertureValue",
        0x9203 => "BrightnessValue",
        0x9204 => "ExposureBiasValue",
        0x9205 => "MaxApertureValue",
        0x9206 => "SubjectDistance",
        0x9207 => "MeteringMode",
        0x9208 => "LightSource",
        0x9209 => "Flash",
        0x920A => "FocalLength",
        0x927C => "MakerNote",
        0x9286 => "UserComment",
        0x9290 => "SubSecTime",
        0x9291 => "SubSecTimeOriginal",
        0x9292 => "SubSecTimeDigitized",
        0x9C9B => "XPTitle",
        0x9C9C => "XPComment",
        0x9C9D => "XPAuthor",
        0x9C9E => "XPKeywords",
        0x9C9F => "XPSubject",
        0xA000 => "FlashpixVersion",
        0xA001 => "ColorSpace",
        0xA002 => "PixelXDimension",
        0xA003 => "PixelYDimension",
        0xA20E => "FocalPlaneXResolution",
        0xA20F => "FocalPlaneYResolution",
        0xA210 => "FocalPlaneResolutionUnit",
        0xA217 => "SensingMethod",
        0xA300 => "FileSource",
        0xA301 => "SceneType",
        0xA401 => "CustomRendered",
        0xA402 => "ExposureMode",
        0xA403 => "WhiteBalance",
        0xA404 => "DigitalZoomRatio",
        0xA405 => "FocalLengthIn35mmFilm",
        0xA406 => "SceneCaptureType",
        0xA407 => "GainControl",
        0xA408 => "Contrast",
        0xA409 => "Saturation",
        0xA40A => "Sharpness",
        0xA40C => "SubjectDistanceRange",
        0xA420 => "ImageUniqueID",
        0xA430 => "CameraOwnerName",
        0xA431 => "BodySerialNumber",
        0xA432 => "LensSpecification",
        0xA433 => "LensMake",
        0xA434 => "LensModel",
        0xA435 => "LensSerialNumber",
        _ => return None,
    })
}

fn unsigned_at(data: &[u8], le: bool, size: usize, i: usize) -> Option<u64> {
    let start = i.checked_mul(size)?;
    let b = data.get(start..start.checked_add(size)?)?;
    Some(match (size, b) {
        (1, [a]) => u64::from(*a),
        (2, [a, c]) => u64::from(if le {
            u16::from_le_bytes([*a, *c])
        } else {
            u16::from_be_bytes([*a, *c])
        }),
        (4, [a, c, d, e]) => {
            let x = [*a, *c, *d, *e];
            u64::from(if le {
                u32::from_le_bytes(x)
            } else {
                u32::from_be_bytes(x)
            })
        }
        _ => return None,
    })
}

/// 정수형 값 `i`번째(부호 없는 형은 그대로, 부호 있는 형은 `signed_at`).
pub fn uint(typ: u16, data: &[u8], le: bool, i: usize) -> Option<u64> {
    match typ {
        T_BYTE | T_UNDEFINED => unsigned_at(data, le, 1, i),
        T_SHORT => unsigned_at(data, le, 2, i),
        T_LONG | T_IFD => unsigned_at(data, le, 4, i),
        _ => None,
    }
}

fn signed_at(typ: u16, data: &[u8], le: bool, i: usize) -> Option<i64> {
    let raw = unsigned_at(data, le, type_size(typ)?, i)?;
    Some(match typ {
        T_SBYTE => i64::from(i8::from_ne_bytes([raw as u8])),
        T_SSHORT => i64::from(raw as u16 as i16),
        _ => i64::from(raw as u32 as i32),
    })
}

/// 유리수 `i`번째를 `(분자, 분모)`로(부호 있는 형은 분자만 부호 있음). 분모 0이면 `None`.
pub fn rational(typ: u16, data: &[u8], le: bool, i: usize) -> Option<(f64, f64)> {
    let start = i.checked_mul(8)?;
    let part = data.get(start..start.checked_add(8)?)?;
    let (n, d) = part.split_at(4);
    let n = unsigned_at(n, le, 4, 0)?;
    let d = unsigned_at(d, le, 4, 0)?;
    let num = if typ == T_SRATIONAL {
        f64::from(n as u32 as i32)
    } else {
        n as f64
    };
    (d != 0).then_some((num, d as f64))
}

/// 유리수를 `f64`로.
pub fn rational_value(typ: u16, data: &[u8], le: bool, i: usize) -> Option<f64> {
    let (n, d) = rational(typ, data, le, i)?;
    Some(n / d)
}

fn trim_float(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

fn enum_name(ifd: Ifd, tag: u16, v: u64) -> Option<&'static str> {
    let _ = ifd;
    Some(match (tag, v) {
        (0x0112, 1) => "Normal",
        (0x0112, 2) => "Mirror horizontal",
        (0x0112, 3) => "Rotate 180",
        (0x0112, 4) => "Mirror vertical",
        (0x0112, 5) => "Mirror horizontal, rotate 270 CW",
        (0x0112, 6) => "Rotate 90 CW",
        (0x0112, 7) => "Mirror horizontal, rotate 90 CW",
        (0x0112, 8) => "Rotate 270 CW",
        (0x0128 | 0xA210, 2) => "inches",
        (0x0128 | 0xA210, 3) => "cm",
        (0x8822, 0) => "Not defined",
        (0x8822, 1) => "Manual",
        (0x8822, 2) => "Program AE",
        (0x8822, 3) => "Aperture priority",
        (0x8822, 4) => "Shutter priority",
        (0x9207, 0) => "Unknown",
        (0x9207, 1) => "Average",
        (0x9207, 2) => "Center weighted",
        (0x9207, 3) => "Spot",
        (0x9207, 5) => "Multi-segment",
        (0x9207, 6) => "Partial",
        (0xA001, 1) => "sRGB",
        (0xA001, 0xFFFF) => "Uncalibrated",
        (0xA402, 0) => "Auto exposure",
        (0xA402, 1) => "Manual exposure",
        (0xA402, 2) => "Auto bracket",
        (0xA403, 0) => "Auto",
        (0xA403, 1) => "Manual",
        (0xA406, 0) => "Standard",
        (0xA406, 1) => "Landscape",
        (0xA406, 2) => "Portrait",
        (0xA406, 3) => "Night",
        _ => return None,
    })
}

fn flash_text(v: u64) -> String {
    let fired = v & 1 == 1;
    format!("{} (0x{v:X})", if fired { "Fired" } else { "Did not fire" })
}

/// 정화된 한 줄 문자열(자르기 포함).
pub fn display_text(s: &str) -> String {
    truncate_chars(&sanitize_line(s), MAX_DISPLAY_CHARS)
}

/// 값 바이트(`data`는 `count × 타입 크기` 바이트)를 사람이 읽는 문자열로.
pub fn format_value(ifd: Ifd, tag: u16, typ: u16, count: u32, data: &[u8], le: bool) -> String {
    if tag == TAG_MAKER_NOTE {
        return format!("(MakerNote, {} bytes, not interpreted)", data.len());
    }
    if tag == TAG_USER_COMMENT {
        return display_text(&decode_user_comment(data, le));
    }
    if (0x9C9B..=0x9C9F).contains(&tag) && typ == T_BYTE {
        return display_text(&decode_utf16(data, true));
    }
    match typ {
        T_ASCII => {
            let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
            display_text(&decode_utf8_or_latin1(data.get(..end).unwrap_or(&[])))
        }
        T_UNDEFINED => undefined_text(tag, data),
        T_RATIONAL | T_SRATIONAL => rational_text(ifd, tag, typ, count, data, le),
        T_FLOAT | T_DOUBLE => {
            let size = type_size(typ).unwrap_or(4);
            let items: Vec<String> = (0..usize::try_from(count).unwrap_or(0).min(MAX_LIST))
                .filter_map(|i| {
                    let b = data.get(i.checked_mul(size)?..)?;
                    let v = if size == 4 {
                        let a: [u8; 4] = b.get(..4)?.try_into().ok()?;
                        f64::from(if le {
                            f32::from_le_bytes(a)
                        } else {
                            f32::from_be_bytes(a)
                        })
                    } else {
                        let a: [u8; 8] = b.get(..8)?.try_into().ok()?;
                        if le {
                            f64::from_le_bytes(a)
                        } else {
                            f64::from_be_bytes(a)
                        }
                    };
                    Some(trim_float(v, 4))
                })
                .collect();
            items.join(", ")
        }
        _ => integer_text(ifd, tag, typ, count, data, le),
    }
}

fn integer_text(ifd: Ifd, tag: u16, typ: u16, count: u32, data: &[u8], le: bool) -> String {
    let n = usize::try_from(count).unwrap_or(usize::MAX);
    let get = |i: usize| -> Option<String> {
        if matches!(typ, T_SBYTE | T_SSHORT | T_SLONG) {
            signed_at(typ, data, le, i).map(|v| v.to_string())
        } else {
            uint(typ, data, le, i).map(|v| v.to_string())
        }
    };
    if n == 1 {
        let Some(v) = uint(typ, data, le, 0) else {
            return get(0).unwrap_or_default();
        };
        if tag == 0x9209 {
            return flash_text(v);
        }
        return match enum_name(ifd, tag, v) {
            Some(name) => format!("{name} ({v})"),
            None => v.to_string(),
        };
    }
    let items: Vec<String> = (0..n.min(MAX_LIST)).filter_map(get).collect();
    let mut s = items.join(", ");
    if n > MAX_LIST {
        s.push_str(&format!(", … ({n} values)"));
    }
    s
}

fn rational_text(ifd: Ifd, tag: u16, typ: u16, count: u32, data: &[u8], le: bool) -> String {
    let n = usize::try_from(count).unwrap_or(usize::MAX);
    let one = |i: usize| -> Option<String> {
        let (num, den) = rational(typ, data, le, i)?;
        let v = num / den;
        let fixed = n == 1 && ifd != Ifd::Gps;
        Some(match tag {
            0x829A if fixed && v > 0.0 && v < 1.0 => format!("1/{} s", trim_float(den / num, 0)),
            0x829A if fixed => format!("{} s", trim_float(v, 3)),
            0x829D if fixed => format!("f/{}", trim_float(v, 1)),
            0x920A if fixed => format!("{} mm", trim_float(v, 1)),
            0x9204 if fixed => format!("{} EV", trim_float(v, 2)),
            _ => trim_float(v, 4),
        })
    };
    let items: Vec<String> = (0..n.min(MAX_LIST)).filter_map(one).collect();
    let mut s = items.join(", ");
    if n > MAX_LIST {
        s.push_str(&format!(", … ({n} values)"));
    }
    s
}

fn undefined_text(tag: u16, data: &[u8]) -> String {
    // 버전 태그(4바이트 ASCII 숫자).
    if matches!(tag, 0x9000 | 0xA000) && data.len() == 4 && data.iter().all(u8::is_ascii_digit) {
        return decode_utf8_or_latin1(data);
    }
    if tag == 0x9101 {
        return data
            .iter()
            .map(|b| b.to_string())
            .collect::<Vec<_>>()
            .join(", ");
    }
    let head: Vec<String> = data.iter().take(8).map(|b| format!("{b:02X}")).collect();
    let mut s = head.join(" ");
    if data.len() > 8 {
        s.push_str(&format!(" … ({} bytes)", data.len()));
    }
    s
}

/// UserComment: 앞 8바이트가 문자 부호 표지(`ASCII`, `UNICODE`, `JIS`, 0). 전체 글자(상한은 호출자가 이미 건 값 길이).
pub fn decode_user_comment(data: &[u8], le: bool) -> String {
    let (code, body) = data.split_at(data.len().min(8));
    let trim = |s: String| s.trim_end_matches(['\0', ' ']).to_owned();
    if code.starts_with(b"UNICODE") {
        return trim(decode_utf16(body, le));
    }
    if code.starts_with(b"ASCII") || code.iter().all(|&b| b == 0) || code.starts_with(b"JIS") {
        return trim(decode_utf8_or_latin1(body));
    }
    // 표지가 없는 비규격 값: 통째로 본다.
    trim(decode_utf8_or_latin1(data))
}
