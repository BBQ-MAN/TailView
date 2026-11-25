//! 방향(EXIF 1~8)과 8가지 회전·뒤집기의 합성. 픽셀에는 적용하지 않고 렌더러가 적용한다.

/// 저장된 픽셀을 화면에 놓는 방법. 값은 EXIF 방향 번호 1~8과 같다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Orientation {
    #[default]
    Normal,
    FlipH,
    Rotate180,
    FlipV,
    /// 주 대각선 기준 뒤집기(EXIF 5).
    Transpose,
    /// 시계 방향 90도(EXIF 6).
    Rotate90,
    /// 보조 대각선 기준 뒤집기(EXIF 7).
    Transverse,
    /// 시계 방향 270도(EXIF 8).
    Rotate270,
}

impl Orientation {
    /// EXIF 방향 값. 1~8이 아니면(손상·9 이상) 기본값.
    pub fn from_exif(v: u16) -> Self {
        match v {
            2 => Self::FlipH,
            3 => Self::Rotate180,
            4 => Self::FlipV,
            5 => Self::Transpose,
            6 => Self::Rotate90,
            7 => Self::Transverse,
            8 => Self::Rotate270,
            _ => Self::Normal,
        }
    }

    /// EXIF 방향 값(1~8).
    pub fn to_exif(self) -> u8 {
        match self {
            Self::Normal => 1,
            Self::FlipH => 2,
            Self::Rotate180 => 3,
            Self::FlipV => 4,
            Self::Transpose => 5,
            Self::Rotate90 => 6,
            Self::Transverse => 7,
            Self::Rotate270 => 8,
        }
    }

    /// 2x2 정수 행렬 (a, b, c, d): x' = a·x + b·y, y' = c·x + d·y (y는 아래쪽).
    fn matrix(self) -> (i8, i8, i8, i8) {
        match self {
            Self::Normal => (1, 0, 0, 1),
            Self::FlipH => (-1, 0, 0, 1),
            Self::Rotate180 => (-1, 0, 0, -1),
            Self::FlipV => (1, 0, 0, -1),
            Self::Transpose => (0, 1, 1, 0),
            Self::Rotate90 => (0, -1, 1, 0),
            Self::Transverse => (0, -1, -1, 0),
            Self::Rotate270 => (0, 1, -1, 0),
        }
    }

    const ALL: [Orientation; 8] = [
        Self::Normal,
        Self::FlipH,
        Self::Rotate180,
        Self::FlipV,
        Self::Transpose,
        Self::Rotate90,
        Self::Transverse,
        Self::Rotate270,
    ];

    /// `first`를 먼저 적용하고 `self`를 나중에 적용한 결과.
    pub fn compose(self, first: Self) -> Self {
        let (a1, b1, c1, d1) = self.matrix();
        let (a2, b2, c2, d2) = first.matrix();
        let m = (
            a1 * a2 + b1 * c2,
            a1 * b2 + b1 * d2,
            c1 * a2 + d1 * c2,
            c1 * b2 + d1 * d2,
        );
        Self::ALL
            .into_iter()
            .find(|o| o.matrix() == m)
            .unwrap_or_default()
    }

    /// 화면 기준 시계 방향 90도를 더한다.
    #[must_use]
    pub fn rotate_cw(self) -> Self {
        Self::Rotate90.compose(self)
    }

    /// 화면 기준 반시계 방향 90도를 더한다.
    #[must_use]
    pub fn rotate_ccw(self) -> Self {
        Self::Rotate270.compose(self)
    }

    /// 화면 기준 좌우 뒤집기를 더한다.
    #[must_use]
    pub fn flip_h(self) -> Self {
        Self::FlipH.compose(self)
    }

    /// 화면 기준 상하 뒤집기를 더한다.
    #[must_use]
    pub fn flip_v(self) -> Self {
        Self::FlipV.compose(self)
    }

    /// 가로·세로가 바뀌는 방향인가(5~8).
    pub fn swaps_axes(self) -> bool {
        self.matrix().0 == 0
    }

    /// 점 (x, y)(중심 기준, y 아래)가 놓이는 자리.
    pub fn apply(self, (x, y): (i32, i32)) -> (i32, i32) {
        let (a, b, c, d) = self.matrix();
        (
            i32::from(a) * x + i32::from(b) * y,
            i32::from(c) * x + i32::from(d) * y,
        )
    }

    /// 방향을 적용한 뒤의 (너비, 높이).
    pub fn display_size<T>(self, w: T, h: T) -> (T, T) {
        if self.swaps_axes() { (h, w) } else { (w, h) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Orientation; 8] = [
        Orientation::Normal,
        Orientation::FlipH,
        Orientation::Rotate180,
        Orientation::FlipV,
        Orientation::Transpose,
        Orientation::Rotate90,
        Orientation::Transverse,
        Orientation::Rotate270,
    ];

    #[test]
    fn exif_values_1_to_8_round_trip_and_others_are_normal() {
        for (i, o) in ALL.iter().enumerate() {
            let v = (i + 1) as u16;
            assert_eq!(Orientation::from_exif(v), *o);
            assert_eq!(o.to_exif(), v as u8);
        }
        for bad in [0u16, 9, 10, 255, 256, 0xFFFF] {
            assert_eq!(Orientation::from_exif(bad), Orientation::Normal, "{bad}");
        }
    }

    #[test]
    fn rotate_cw_four_times_is_identity_and_swaps_axes() {
        let mut o = Orientation::Normal;
        for _ in 0..4 {
            o = o.rotate_cw();
        }
        assert_eq!(o, Orientation::Normal);
        assert_eq!(Orientation::Normal.rotate_cw(), Orientation::Rotate90);
        assert_eq!(Orientation::Normal.rotate_ccw(), Orientation::Rotate270);
        assert!(Orientation::Rotate90.swaps_axes());
        assert!(Orientation::Transpose.swaps_axes());
        assert!(!Orientation::Rotate180.swaps_axes());
    }

    #[test]
    fn flips_are_involutions() {
        for o in ALL {
            assert_eq!(o.flip_h().flip_h(), o);
            assert_eq!(o.flip_v().flip_v(), o);
        }
    }

    #[test]
    fn compose_is_associative_has_identity_and_closed() {
        for a in ALL {
            assert_eq!(a.compose(Orientation::Normal), a);
            assert_eq!(Orientation::Normal.compose(a), a);
            for b in ALL {
                for c in ALL {
                    assert_eq!(a.compose(b).compose(c), a.compose(b.compose(c)));
                }
            }
        }
    }

    #[test]
    fn apply_maps_a_corner_like_the_exif_table() {
        // y 아래쪽 좌표. 오른쪽 점(1,0): 시계 방향 90도면 아래(0,1), 좌우 뒤집기면 왼쪽(-1,0).
        assert_eq!(Orientation::Rotate90.apply((1, 0)), (0, 1));
        assert_eq!(Orientation::Rotate270.apply((1, 0)), (0, -1));
        assert_eq!(Orientation::FlipH.apply((1, 0)), (-1, 0));
        assert_eq!(Orientation::FlipV.apply((0, 1)), (0, -1));
        assert_eq!(Orientation::Transpose.apply((1, 0)), (0, 1));
        assert_eq!(Orientation::Transverse.apply((1, 0)), (0, -1));
        assert_eq!(Orientation::Rotate180.apply((1, 2)), (-1, -2));
    }

    #[test]
    fn exif6_then_user_rotate_cw_is_180() {
        let exif = Orientation::from_exif(6);
        assert_eq!(
            Orientation::Normal.rotate_cw().compose(exif),
            Orientation::Rotate180
        );
    }

    #[test]
    fn display_size_swaps_for_quarter_turns() {
        assert_eq!(Orientation::Rotate90.display_size(30, 10), (10, 30));
        assert_eq!(Orientation::FlipH.display_size(30, 10), (30, 10));
    }
}
