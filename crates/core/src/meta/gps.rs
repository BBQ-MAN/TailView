//! GPS 좌표(#J5): EXIF의 도·분·초 + 방위 → 십진 도, 범위·유한성 검증, 지도 URL. URL은 **고정 템플릿에 검증된 숫자만**
//! 넣어 만든다(파일에서 온 문자열은 URL에 들어가지 않는다).

/// 검증된 위치(위도 −90..90, 경도 −180..180, 둘 다 유한).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpsPosition {
    pub lat: f64,
    pub lon: f64,
    /// 해발 고도(m). 없거나 이상하면 `None`.
    pub altitude_m: Option<f64>,
}

/// 도·분·초 → 십진 도(음수 입력·60 초과 분·초·NaN은 거부).
pub fn dms_to_degrees(dms: [f64; 3]) -> Option<f64> {
    let [d, m, s] = dms;
    let ok = |v: f64, max: f64| v.is_finite() && (0.0..=max).contains(&v);
    if !(ok(d, 180.0) && ok(m, 60.0) && ok(s, 3600.0)) {
        return None;
    }
    Some(d + m / 60.0 + s / 3600.0)
}

/// 방위 글자(`N`/`S`/`E`/`W`, 대소문자 무시)로 부호를 정한다. 짝이 맞지 않거나 모르는 글자면 `None`.
fn signed(value: f64, reference: Option<char>, positive: char, negative: char) -> Option<f64> {
    match reference?.to_ascii_uppercase() {
        c if c == positive => Some(value),
        c if c == negative => Some(-value),
        _ => None,
    }
}

impl GpsPosition {
    /// EXIF 값에서 만든다. 방위가 없거나 범위 밖·비유한이면 `None`(위도·경도 하나라도 나쁘면 위치 전체를 버린다).
    pub fn from_exif(
        lat_ref: Option<char>,
        lat: [f64; 3],
        lon_ref: Option<char>,
        lon: [f64; 3],
        altitude_m: Option<f64>,
    ) -> Option<Self> {
        let lat = signed(dms_to_degrees(lat)?, lat_ref, 'N', 'S')?;
        let lon = signed(dms_to_degrees(lon)?, lon_ref, 'E', 'W')?;
        Self::new(lat, lon, altitude_m)
    }

    /// 십진 도로 만든다(범위·유한성 검증).
    pub fn new(lat: f64, lon: f64, altitude_m: Option<f64>) -> Option<Self> {
        let valid = lat.is_finite()
            && lon.is_finite()
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon);
        valid.then_some(Self {
            lat,
            lon,
            altitude_m: altitude_m.filter(|a| a.is_finite() && a.abs() < 100_000.0),
        })
    }

    /// 지도 URL. 숫자(고정 소수 6자리)만 들어가므로 파일 내용이 URL 구조를 바꿀 수 없다.
    pub fn map_url(&self) -> String {
        format!(
            "https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=16/{lat:.6}/{lon:.6}",
            lat = self.lat,
            lon = self.lon
        )
    }

    /// 사람이 읽는 줄: `37.566500, 126.978000`.
    pub fn display(&self) -> String {
        let mut s = format!("{:.6}, {:.6}", self.lat, self.lon);
        if let Some(a) = self.altitude_m {
            s.push_str(&format!(" ({a:.1} m)"));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(lat_ref: char, lat: [f64; 3], lon_ref: char, lon: [f64; 3]) -> Option<GpsPosition> {
        GpsPosition::from_exif(Some(lat_ref), lat, Some(lon_ref), lon, None)
    }

    #[test]
    fn converts_degrees_minutes_seconds() {
        let p = pos('N', [37.0, 33.0, 59.4], 'E', [126.0, 58.0, 40.8]).unwrap();
        assert!((p.lat - 37.5665).abs() < 1e-6, "{}", p.lat);
        assert!((p.lon - 126.978).abs() < 1e-6, "{}", p.lon);
    }

    #[test]
    fn southern_and_western_hemispheres_are_negative() {
        let p = pos('S', [33.0, 51.0, 0.0], 'W', [151.0, 12.0, 0.0]).unwrap();
        assert!(p.lat < 0.0 && p.lon < 0.0);
        assert!((p.lat + 33.85).abs() < 1e-9);
        let lower = pos('s', [1.0, 0.0, 0.0], 'w', [1.0, 0.0, 0.0]).unwrap();
        assert!(lower.lat < 0.0 && lower.lon < 0.0);
    }

    #[test]
    fn rejects_missing_or_wrong_reference() {
        assert!(GpsPosition::from_exif(None, [1.0; 3], Some('E'), [1.0; 3], None).is_none());
        assert!(pos('E', [1.0, 0.0, 0.0], 'E', [1.0, 0.0, 0.0]).is_none());
        assert!(pos('N', [1.0, 0.0, 0.0], 'N', [1.0, 0.0, 0.0]).is_none());
        assert!(pos('X', [1.0, 0.0, 0.0], 'E', [1.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn rejects_out_of_range_and_non_finite() {
        assert!(pos('N', [91.0, 0.0, 0.0], 'E', [0.0; 3]).is_none());
        assert!(pos('N', [0.0; 3], 'E', [181.0, 0.0, 0.0]).is_none());
        assert!(pos('N', [f64::NAN, 0.0, 0.0], 'E', [0.0; 3]).is_none());
        assert!(pos('N', [0.0; 3], 'E', [f64::INFINITY, 0.0, 0.0]).is_none());
        assert!(pos('N', [10.0, 61.0, 0.0], 'E', [0.0; 3]).is_none());
        assert!(pos('N', [-1.0, 0.0, 0.0], 'E', [0.0; 3]).is_none());
        assert!(GpsPosition::new(f64::NAN, 0.0, None).is_none());
        assert!(GpsPosition::new(90.000001, 0.0, None).is_none());
        assert!(GpsPosition::new(90.0, -180.0, None).is_some());
    }

    #[test]
    fn map_url_has_fixed_shape_with_numbers_only() {
        let p = GpsPosition::new(37.5665, 126.978, None).unwrap();
        assert_eq!(
            p.map_url(),
            "https://www.openstreetmap.org/?mlat=37.566500&mlon=126.978000#map=16/37.566500/126.978000"
        );
        let n = GpsPosition::new(-33.85, -151.2, None).unwrap();
        assert!(n.map_url().contains("mlat=-33.850000&mlon=-151.200000"));
    }

    #[test]
    fn map_url_contains_only_url_safe_characters_for_any_valid_position() {
        let cases = [
            (0.0, 0.0),
            (90.0, 180.0),
            (-90.0, -180.0),
            (-0.0, 0.0),
            (1e-9, 1e-9),
        ];
        for (lat, lon) in cases {
            let url = GpsPosition::new(lat, lon, Some(12.5)).unwrap().map_url();
            let tail = url
                .strip_prefix("https://www.openstreetmap.org/?mlat=")
                .unwrap();
            assert!(
                tail.chars()
                    .all(|c| c.is_ascii_digit() || "-.&=#/mlonap".contains(c)),
                "{url}"
            );
        }
    }

    #[test]
    fn implausible_altitude_is_dropped() {
        assert_eq!(
            GpsPosition::new(0.0, 0.0, Some(f64::NAN))
                .unwrap()
                .altitude_m,
            None
        );
        assert_eq!(
            GpsPosition::new(0.0, 0.0, Some(1e9)).unwrap().altitude_m,
            None
        );
        assert_eq!(
            GpsPosition::new(0.0, 0.0, Some(35.5)).unwrap().altitude_m,
            Some(35.5)
        );
    }
}
