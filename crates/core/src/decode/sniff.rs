//! 형식 판별 보조(M9a). `image::guess_format`이 모르는 TGA·PCX와, 느슨한 PNM 판별을 바로잡는 검사. 모두 앞쪽 몇십 바이트만
//! 보고 입력 범위 밖은 읽지 않는다. 오탐(아무 파일이나 이 형식으로 여는 것)을 막는 것이 목적이다(D-124).
//! 판별만 한다: 머리 상한·길이 선검사는 `precheck.rs`(D-133·D-134). PSD·JPEG 2000·JPEG XL·JPEG XR 표지도 여기에 둔다(D-150).

/// PNM 머리 표지(`P1`~`P7`) 바로 뒤에 공백 문자가 있는가. `image::guess_format`은 "P1"로 시작하기만 하면 PNM이라 한다.
pub(super) fn is_pnm(b: &[u8]) -> bool {
    matches!(
        b.get(..3),
        Some([
            b'P',
            b'1'..=b'7',
            b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c
        ])
    )
}

/// PSD·PSB 머리 표지: `8BPS` + 버전 1(PSD) 또는 2(PSB).
pub(super) fn is_psd(b: &[u8]) -> bool {
    b.starts_with(b"8BPS") && matches!(b.get(4..6), Some([0, 1 | 2]))
}

const JP2_SIGNATURE: [u8; 12] = [
    0, 0, 0, 0x0C, b'j', b'P', b' ', b' ', 0x0D, 0x0A, 0x87, 0x0A,
];
/// J2K 코드스트림의 첫 마커 둘: SOC·SIZ.
pub(super) const SOC_SIZ: [u8; 4] = [0xFF, 0x4F, 0xFF, 0x51];

/// JPEG 2000 JP2 컨테이너 서명 박스.
pub(super) fn is_jp2(b: &[u8]) -> bool {
    b.starts_with(&JP2_SIGNATURE)
}

/// JPEG 2000 맨 코드스트림.
pub(super) fn is_j2k(b: &[u8]) -> bool {
    b.starts_with(&SOC_SIZ)
}

/// JPEG XL 맨 코드스트림 서명(두 바이트뿐이라 판별은 맨 마지막에 한다).
pub(super) const JXL_CODESTREAM: [u8; 2] = [0xFF, 0x0A];
/// JPEG XL 컨테이너 서명 박스.
pub(super) const JXL_CONTAINER: [u8; 12] = [
    0, 0, 0, 0x0C, b'J', b'X', b'L', b' ', 0x0D, 0x0A, 0x87, 0x0A,
];

pub(super) fn is_jxl(b: &[u8]) -> bool {
    b.starts_with(&JXL_CODESTREAM) || b.starts_with(&JXL_CONTAINER)
}

/// JPEG XR 맨 코드스트림(이미지 머리) 표지.
pub(super) const JXR_WAVELET: &[u8] = b"WMPHOTO\0";
/// JPEG XR 컨테이너(TIFF 비슷한 IFD) 표지.
const JXR_CONTAINER: [u8; 4] = [0x49, 0x49, 0xBC, 0x01];

/// 기능 `jxr`이 꺼진 빌드도 JPEG XR을 알아봐야 "미지원"으로 안내할 수 있어 이 판별은 기능과 무관하다.
pub(super) fn is_jxr(b: &[u8]) -> bool {
    b.starts_with(&JXR_CONTAINER) || b.starts_with(JXR_WAVELET)
}

const TGA_FOOTER_TAG: &[u8] = b"TRUEVISION-XFILE.\0";

/// TGA인가: 끝에 TGA 2.0 푸터(`TRUEVISION-XFILE.\0`)가 있거나, 18바이트 머리 값이 모두 엄격히 유효할 때만 받는다.
/// 푸터는 파일 끝에 있어 머리만 읽은 64 KiB로는 못 본다(그때는 전체를 읽고 다시 본다).
pub(super) fn is_tga(b: &[u8]) -> bool {
    if b.len() >= 18 + 26 && b.ends_with(TGA_FOOTER_TAG) {
        return true;
    }
    let Some(
        &[
            _id_len,
            cmap_type,
            image_type,
            _first_lo,
            _first_hi,
            len_lo,
            len_hi,
            entry_bits,
            _x0,
            _x1,
            _y0,
            _y1,
            w_lo,
            w_hi,
            h_lo,
            h_hi,
            depth,
            descriptor,
        ],
    ) = b.get(..18).and_then(|s| <&[u8; 18]>::try_from(s).ok())
    else {
        return false;
    };
    let cmap_len = u16::from_le_bytes([len_lo, len_hi]);
    let size_ok = u16::from_le_bytes([w_lo, w_hi]) > 0 && u16::from_le_bytes([h_lo, h_hi]) > 0;
    // 7·6번 비트는 예약, 알파 비트 수는 8 이하.
    let descriptor_ok = descriptor & 0xC0 == 0 && descriptor & 0x0F <= 8;
    let kind_ok = match image_type {
        // 색표 이미지: 색표가 있고 항목 크기가 규격 값, 인덱스는 8·16비트.
        1 | 9 => {
            cmap_type == 1
                && cmap_len > 0
                && matches!(entry_bits, 15 | 16 | 24 | 32)
                && matches!(depth, 8 | 16)
        }
        // 트루컬러.
        2 | 10 => cmap_type == 0 && cmap_len == 0 && matches!(depth, 15 | 16 | 24 | 32),
        // 회색조.
        3 | 11 => cmap_type == 0 && cmap_len == 0 && matches!(depth, 8 | 16),
        _ => false,
    };
    size_ok && descriptor_ok && kind_ok
}

/// PCX인가: 128바이트 머리의 표지·버전·부호화·비트 수·면 수·창·줄 바이트 수·예약 칸이 모두 규격 안일 때만.
pub(super) fn is_pcx(b: &[u8]) -> bool {
    pcx_header(b).is_some()
}

/// 검증된 PCX 머리.
#[derive(Clone, Copy, Debug)]
pub(super) struct PcxHeader {
    pub bpp: u8,
    pub planes: u8,
    pub width: u32,
    pub height: u32,
    pub bytes_per_line: u32,
}

pub(super) fn pcx_header(b: &[u8]) -> Option<PcxHeader> {
    let h: &[u8; 128] = b.get(..128).and_then(|s| <&[u8; 128]>::try_from(s).ok())?;
    let u16at = |i: usize| -> Option<u32> {
        let p = h.get(i..i + 2)?;
        Some(u32::from(u16::from_le_bytes([*p.first()?, *p.get(1)?])))
    };
    let (manufacturer, version, encoding, bpp) = (*h.first()?, *h.get(1)?, *h.get(2)?, *h.get(3)?);
    let (planes, reserved) = (*h.get(65)?, *h.get(64)?);
    let (xmin, ymin, xmax, ymax) = (u16at(4)?, u16at(6)?, u16at(8)?, u16at(10)?);
    let bpl = u16at(66)?;
    if manufacturer != 10
        || !matches!(version, 0 | 2 | 3 | 4 | 5)
        || encoding != 1
        || !matches!(bpp, 1 | 2 | 4 | 8)
        || !(1..=4).contains(&planes)
        || reserved != 0
        || xmax < xmin
        || ymax < ymin
    {
        return None;
    }
    let width = xmax - xmin + 1;
    let height = ymax - ymin + 1;
    // 한 면의 한 줄은 픽셀을 다 담아야 한다.
    let min_bpl = (width * u32::from(bpp)).div_ceil(8);
    (bpl >= min_bpl).then_some(PcxHeader {
        bpp,
        planes,
        width,
        height,
        bytes_per_line: bpl,
    })
}

/// ICO 디렉터리 항목 수(머리 6바이트의 `count`). ICO가 아니면 `None`.
pub(super) fn ico_entry_count(b: &[u8]) -> Option<u16> {
    let h = b.get(..6)?;
    matches!(h.get(..4)?, [0, 0, 1, 0]).then_some(())?;
    Some(u16::from_le_bytes([*h.get(4)?, *h.get(5)?]))
}

const BRANDS_MAX: usize = 64;

/// AVIF인가: 첫 상자가 `ftyp`이고 주 브랜드나 호환 브랜드에 `avif`·`avis`가 있다(`heic`·`mif1`만은 아니다, M10).
/// 판별은 기능 `avif`와 무관하다(꺼진 빌드도 "지원 안 함"으로 안내한다).
pub(super) fn is_avif(b: &[u8]) -> bool {
    brands(b).is_some_and(|(major, compat)| {
        major == *b"avif"
            || major == *b"avis"
            || compat
                .as_chunks::<4>()
                .0
                .iter()
                .any(|c| c == b"avif" || c == b"avis")
    })
}

/// `ftyp`의 주 브랜드와 호환 브랜드 바이트열(앞 `BRANDS_MAX`개).
pub(super) fn brands(b: &[u8]) -> Option<([u8; 4], &[u8])> {
    let h = super::bmff::box_head(b, 0).filter(|h| h.kind == *b"ftyp")?;
    let body = b.get(h.start..h.end.min(b.len()))?;
    let major: [u8; 4] = body.get(..4)?.try_into().ok()?;
    let compat = body.get(8..).unwrap_or_default();
    Some((major, compat.get(..BRANDS_MAX * 4).unwrap_or(compat)))
}
