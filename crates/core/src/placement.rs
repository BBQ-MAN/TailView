//! 창 배치와 렌더러 선택의 순수 함수(M15 #A2 #D7 #D9): `--pos X,Y`·`--size W,H` 해석, 저장된 창 위치의 화면 밖 보정,
//! `--renderer` 이름과 플랫폼별 허용. 창·GPU는 UI가 다룬다.

use crate::settings::Os;

/// 창 좌표 절댓값 상한(터무니없는 값 거부).
pub const POS_LIMIT: i32 = 100_000;
/// 창 한 변 범위(설정 파일과 같다).
pub const SIZE_RANGE: (u32, u32) = (200, 16_384);

fn pair(text: &str) -> Option<(i64, i64)> {
    let (a, b) = text.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// `X,Y`(음수 가능: 왼쪽·위쪽 모니터). 범위 밖이면 `None`.
pub fn parse_pos(text: &str) -> Option<(i32, i32)> {
    let (x, y) = pair(text)?;
    let ok = |v: i64| {
        i32::try_from(v)
            .ok()
            .filter(|v| (-POS_LIMIT..=POS_LIMIT).contains(v))
    };
    Some((ok(x)?, ok(y)?))
}

/// `W,H`(논리 픽셀, `SIZE_RANGE` 안). 범위 밖이면 `None`.
pub fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = pair(text)?;
    let ok = |v: i64| {
        u32::try_from(v)
            .ok()
            .filter(|v| (SIZE_RANGE.0..=SIZE_RANGE.1).contains(v))
    };
    Some((ok(w)?, ok(h)?))
}

/// 모니터 하나의 논리 좌표 영역.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// 창을 잡을 수 있는 최소 겹침(가로·세로).
const GRAB: (i64, i64) = (64, 32);

/// 창이 어느 모니터에서도 잡을 수 없게 밖에 있으면 첫 모니터(주 모니터) 안으로 옮긴다. 제목줄이 모니터 위쪽 위로 나간 것도 밖이다.
/// 모니터 목록이 비면 그대로 둔다.
pub fn fit_on_screens(pos: (i32, i32), size: (u32, u32), monitors: &[Monitor]) -> (i32, i32) {
    let (x, y) = (i64::from(pos.0), i64::from(pos.1));
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let reachable = |m: &Monitor| {
        let (mx, my) = (i64::from(m.x), i64::from(m.y));
        let (mw, mh) = (i64::from(m.w), i64::from(m.h));
        let across = (x + w).min(mx + mw) - x.max(mx);
        let down = (y + h).min(my + mh) - y.max(my);
        across >= GRAB.0.min(w) && down >= GRAB.1.min(h) && y >= my
    };
    let Some(primary) = monitors.first() else {
        return pos;
    };
    if monitors.iter().any(reachable) {
        return pos;
    }
    let fit = |v: i64, size: i64, start: i32, len: u32| {
        let (start, len) = (i64::from(start), i64::from(len));
        let max = (start + len - size).max(start);
        i32::try_from(v.clamp(start, max)).unwrap_or(0)
    };
    (
        fit(x, w, primary.x, primary.w),
        fit(y, h, primary.y, primary.h),
    )
}

/// 창이 **주 모니터에서 모니터 크기의 두 배 넘게** 떨어져 있는가. 시작 직후에는 주 모니터만 알 수 있어(다른 모니터의 위치는 창이 뜬 뒤에야
/// 알 수 있다) 옆 모니터에 둔 창을 잘못 끌어오지 않도록, 확실히 어느 모니터에도 없을 만큼 멀 때만 참이다.
pub fn is_stray(pos: (i32, i32), size: (u32, u32), primary: Monitor) -> bool {
    let (x, y) = (i64::from(pos.0), i64::from(pos.1));
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let (pw, ph) = (i64::from(primary.w), i64::from(primary.h));
    let (px, py) = (i64::from(primary.x), i64::from(primary.y));
    x + w < px - 2 * pw || x > px + 3 * pw || y + h < py - 2 * ph || y > py + 3 * ph
}

/// 렌더러(wgpu 백엔드) 선택.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RendererChoice {
    #[default]
    Auto,
    Metal,
    Dx12,
    Vulkan,
    Gl,
}

impl RendererChoice {
    pub const ALL: [Self; 5] = [Self::Auto, Self::Metal, Self::Dx12, Self::Vulkan, Self::Gl];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Metal => "metal",
            Self::Dx12 => "dx12",
            Self::Vulkan => "vulkan",
            Self::Gl => "gl",
        }
    }

    /// 이름(소문자 그대로)에서. 모르는 이름은 `None`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == text)
    }

    /// 이 운영체제에서 쓸 수 있는가(자동·GL은 어디서나, Metal은 macOS만, DX12는 Windows만, Vulkan은 macOS가 아닌 곳).
    pub fn supported_on(self, os: Os) -> bool {
        match self {
            Self::Auto | Self::Gl => true,
            Self::Metal => os == Os::MacOs,
            Self::Dx12 => os == Os::Windows,
            Self::Vulkan => os != Os::MacOs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M1: Monitor = Monitor {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    const LEFT: Monitor = Monitor {
        x: -1280,
        y: 0,
        w: 1280,
        h: 1024,
    };

    #[test]
    fn pos_and_size_parse_only_valid_pairs() {
        assert_eq!(parse_pos("10,20"), Some((10, 20)));
        assert_eq!(parse_pos(" -1280 , -5 "), Some((-1280, -5)));
        assert_eq!(parse_pos("-100000,100000"), Some((-100_000, 100_000)));
        assert_eq!(parse_size("800,600"), Some((800, 600)));
        for bad in [
            "",
            "1",
            "1,2,3",
            "a,b",
            "1,",
            ",2",
            "1.5,2",
            "100001,0",
            "0,-100001",
            "99999999999,0",
            "１,２",
            "0x10,1",
            "-2147483648,0",
            "0,-2147483648",
            "2147483647,0",
            "0,2147483647",
            "-2147483649,0",
        ] {
            assert_eq!(parse_pos(bad), None, "{bad:?}");
        }
        for bad in [
            "",
            "800",
            "199,600",
            "800,199",
            "16385,600",
            "800,16385",
            "-800,600",
            "0,0",
            "800,600,1",
            "9999999999999,600",
        ] {
            assert_eq!(parse_size(bad), None, "{bad:?}");
        }
        assert_eq!(parse_size("200,16384"), Some((200, 16384)));
        assert_eq!(parse_pos("100000,-100000"), Some((100_000, -100_000)));
    }

    #[test]
    fn a_reachable_window_is_left_alone_on_any_monitor() {
        assert_eq!(fit_on_screens((100, 100), (800, 600), &[M1]), (100, 100));
        assert_eq!(
            fit_on_screens((-1000, 50), (800, 600), &[M1, LEFT]),
            (-1000, 50)
        );
        // 반쯤 걸쳐 있어도 잡을 수 있으면 둔다.
        assert_eq!(
            fit_on_screens((1900 - 400, 100), (800, 600), &[M1]),
            (1500, 100)
        );
    }

    #[test]
    fn a_window_outside_every_monitor_comes_back_onto_the_first_one() {
        assert_eq!(fit_on_screens((5000, 100), (800, 600), &[M1]), (1120, 100));
        assert_eq!(fit_on_screens((-5000, 5000), (800, 600), &[M1]), (0, 480));
        // 떼어낸 모니터 쪽에 있던 창: 그 모니터가 없으면 주 모니터로.
        assert_eq!(fit_on_screens((-1200, 100), (800, 600), &[M1]), (0, 100));
        // 제목줄이 위로 나간 창.
        assert_eq!(fit_on_screens((100, -300), (800, 600), &[M1]), (100, 0));
        // 모니터보다 큰 창은 모니터 시작점.
        assert_eq!(fit_on_screens((9000, 9000), (4000, 3000), &[M1]), (0, 0));
    }

    #[test]
    fn only_a_window_far_from_the_primary_monitor_counts_as_stray() {
        let size = (800, 600);
        assert!(!is_stray((100, 100), size, M1));
        assert!(!is_stray((-1500, 0), size, M1), "왼쪽 옆 모니터");
        assert!(!is_stray((1900, 0), size, M1), "오른쪽 옆 모니터");
        assert!(!is_stray((0, 1900), size, M1), "아래 모니터");
        assert!(is_stray((9000, 0), size, M1));
        assert!(is_stray((-9000, 0), size, M1));
        assert!(is_stray((0, 9000), size, M1));
        assert!(is_stray((0, -9000), size, M1));
        let _ = is_stray((i32::MAX, i32::MIN), (u32::MAX, u32::MAX), M1);
    }

    #[test]
    fn no_monitor_list_or_extreme_values_never_panic() {
        assert_eq!(fit_on_screens((5, 6), (800, 600), &[]), (5, 6));
        for pos in [(i32::MIN, i32::MIN), (i32::MAX, i32::MAX), (0, i32::MIN)] {
            let got = fit_on_screens(pos, (u32::MAX, u32::MAX), &[M1]);
            assert_eq!(got, (0, 0));
        }
    }

    #[test]
    fn renderer_names_round_trip_and_each_platform_allows_only_its_backends() {
        for c in RendererChoice::ALL {
            assert_eq!(RendererChoice::parse(c.as_str()), Some(c));
        }
        for bad in ["", "Metal", "METAL", "d3d12", "auto ", "opengl"] {
            assert_eq!(RendererChoice::parse(bad), None, "{bad:?}");
        }
        assert_eq!(RendererChoice::default(), RendererChoice::Auto);
        let allowed = |os| {
            RendererChoice::ALL
                .into_iter()
                .filter(|c| c.supported_on(os))
                .map(RendererChoice::as_str)
                .collect::<Vec<_>>()
        };
        assert_eq!(allowed(Os::MacOs), ["auto", "metal", "gl"]);
        assert_eq!(allowed(Os::Windows), ["auto", "dx12", "vulkan", "gl"]);
        assert_eq!(allowed(Os::Other), ["auto", "vulkan", "gl"]);
    }
}
