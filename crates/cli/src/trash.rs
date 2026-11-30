//! 휴지통(`--delete-source`). UI 크레이트의 같은 구현과 같은 규칙: 실패해도 영구 삭제로 대신하지 않는다(그런 코드가 없다).

use std::path::Path;
use tailview_core::{ErrorKind, Trasher, ViewerError};

/// `trash` 크레이트로 휴지통에 보낸다.
#[derive(Debug)]
pub struct SystemTrash {
    ctx: trash::TrashContext,
}

impl SystemTrash {
    pub fn new() -> Self {
        // 기본 Finder 방식은 `osascript`를 띄우고 자동화 권한을 물을 수 있다: 프로세스 안 호출로 바꾼다.
        #[cfg(target_os = "macos")]
        let ctx = {
            use trash::macos::{DeleteMethod, TrashContextExtMacos};
            let mut ctx = trash::TrashContext::default();
            ctx.set_delete_method(DeleteMethod::NsFileManager);
            ctx
        };
        #[cfg(not(target_os = "macos"))]
        let ctx = trash::TrashContext::default();
        Self { ctx }
    }
}

impl Default for SystemTrash {
    fn default() -> Self {
        Self::new()
    }
}

impl Trasher for SystemTrash {
    fn trash(&self, path: &Path) -> Result<(), ViewerError> {
        self.ctx.delete(path).map_err(|e| {
            // 원문은 경로가 섞일 수 있어 버리고 종류만 남긴다. 휴지통이 없는 위치(`Os`·`Unknown`)는 `NoTrash`.
            let kind = match e {
                trash::Error::CouldNotAccess { .. } => ErrorKind::PermissionDenied,
                trash::Error::TargetedRoot => ErrorKind::BadPath,
                trash::Error::Os { .. } | trash::Error::Unknown { .. } => ErrorKind::NoTrash,
                _ => ErrorKind::Io,
            };
            ViewerError::new(kind, "move to trash failed")
        })
    }
}
