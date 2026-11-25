//! 입력 상한(threat-model S2·S3·S7). 기본값이 곧 최댓값이고 낮추기만 할 수 있다.

use std::time::Duration;

const MIB: u64 = 1024 * 1024;

/// 사용자 설정으로도 넘을 수 없는 버퍼 한 장 절대 상한(1 GiB).
pub const ABSOLUTE_BUFFER_CAP: u64 = 1024 * MIB;

macro_rules! limits {
    ($($(#[$doc:meta])* $field:ident, $lower:ident: $ty:ty = $default:expr;)*) => {
        /// 입력 상한 묶음. 필드는 비공개이고 `lower_*`로 낮추기만 한다.
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct Limits { $($field: $ty,)* }

        impl Default for Limits {
            fn default() -> Self { Self { $($field: $default,)* } }
        }

        impl Limits {
            $(
                $(#[$doc])*
                pub fn $field(&self) -> $ty { self.$field }
                /// 값을 낮춘다(현재 값보다 크면 무시).
                #[must_use]
                pub fn $lower(mut self, v: $ty) -> Self { self.$field = self.$field.min(v); self }
            )*
        }
    };
}

limits! {
    /// 이미지 한 변 최대 픽셀.
    max_side, lower_max_side: u32 = 65_535;
    /// 이미지 픽셀 수 최대(256 MP).
    max_pixels, lower_max_pixels: u64 = 268_435_456;
    /// 캐시에 남는 디코드 결과 한 장의 바이트 최대.
    max_buffer_bytes, lower_max_buffer_bytes: u64 = 256 * MIB;
    /// `Level::Full`(원본 크기, 현재 이미지를 100% 이상 확대해 볼 때만) 결과 한 장의 바이트 최대. D-40: 한 장 상한
    /// `max_buffer_bytes`보다 클 수 있고, 앱은 캐시 상한의 3/4로 더 낮춘다. 1 GiB(절대 상한)를 넘지 못한다.
    max_full_bytes, lower_max_full_bytes: u64 = 512 * MIB;
    /// 진행 중 디코드 합계(원본 버퍼 + 변환 사본) 최대.
    max_inflight_bytes, lower_max_inflight_bytes: u64 = 512 * MIB;
    /// 입력 파일 크기 최대.
    max_file_bytes, lower_max_file_bytes: u64 = 1024 * MIB;
    /// 이 크기를 넘는 ICC는 무시하고 sRGB로 연다.
    max_icc_bytes, lower_max_icc_bytes: u64 = 4 * MIB;
    /// 디코드 한 건의 시간 상한.
    decode_timeout, lower_decode_timeout: Duration = Duration::from_secs(10);
}

impl Limits {
    /// 사용자 설정으로만 버퍼 상한을 올린다(1 GiB까지).
    #[must_use]
    pub fn with_user_buffer_cap(mut self, bytes: u64) -> Self {
        self.max_buffer_bytes = bytes.min(ABSOLUTE_BUFFER_CAP);
        self.max_full_bytes = self.max_full_bytes.max(self.max_buffer_bytes);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_rules_table() {
        let l = Limits::default();
        assert_eq!(l.max_side(), 65_535);
        assert_eq!(l.max_pixels(), 256 * 1024 * 1024);
        assert_eq!(l.max_buffer_bytes(), 256 * MIB);
        assert_eq!(l.max_inflight_bytes(), 512 * MIB);
        assert_eq!(l.max_full_bytes(), 512 * MIB);
        assert_eq!(l.max_file_bytes(), 1024 * MIB);
        assert_eq!(l.max_icc_bytes(), 4 * MIB);
        assert_eq!(l.decode_timeout(), Duration::from_secs(10));
    }

    #[test]
    fn can_only_lower() {
        let l = Limits::default()
            .lower_max_side(100)
            .lower_max_side(1_000_000);
        assert_eq!(l.max_side(), 100);
        let l = Limits::default().lower_decode_timeout(Duration::from_secs(60));
        assert_eq!(l.decode_timeout(), Duration::from_secs(10));
    }

    #[test]
    fn user_buffer_cap_is_capped_at_one_gib() {
        assert_eq!(
            Limits::default()
                .with_user_buffer_cap(u64::MAX)
                .max_buffer_bytes(),
            ABSOLUTE_BUFFER_CAP
        );
        assert_eq!(
            Limits::default()
                .with_user_buffer_cap(64 * MIB)
                .max_buffer_bytes(),
            64 * MIB
        );
    }
}
