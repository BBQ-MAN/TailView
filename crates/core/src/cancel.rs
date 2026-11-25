//! 취소 표지. 작업은 단계 사이(읽기 → 디코드 → 축소)에서 확인한다.

use crate::error::{ErrorKind, ViewerError};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 복제해서 나눠 쓰는 취소 표지.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// 취소를 요청한다.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// 취소되었는가.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// 취소되었으면 `Cancelled` 오류.
    pub fn check(&self) -> Result<(), ViewerError> {
        if self.is_cancelled() {
            Err(ViewerError::new(ErrorKind::Cancelled, "cancelled"))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_the_flag() {
        let a = CancelToken::default();
        let b = a.clone();
        assert!(a.check().is_ok());
        b.cancel();
        assert!(a.is_cancelled());
        assert_eq!(a.check().unwrap_err().kind, ErrorKind::Cancelled);
    }
}
