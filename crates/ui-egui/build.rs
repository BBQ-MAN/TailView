//! Windows 호스트에서 Windows 대상을 빌드할 때 exe에 아이콘(assets/icon.ico)과 버전 정보를 박는다.
//! 다른 호스트(macOS 등)에서는 아무것도 하지 않는다: 교차 컴파일(`cargo check --target x86_64-pc-windows-msvc`)은
//! 리소스 컴파일러(rc.exe)가 없으므로 아이콘 없이 통과하고, 실제 아이콘은 Windows 실기기 빌드에서 확인한다.
//! 새 경로를 만들거나 명령을 고르는 코드가 없고, 입력은 저장소 안 고정 경로 하나뿐이다.

#[cfg(windows)]
fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/icon.ico")
        .set("ProductName", "TailView")
        .set("FileDescription", "TailView image viewer");
    if let Err(e) = res.compile() {
        // 아이콘을 못 박아도 앱은 동작한다. 빌드를 막지 않고 경고만 낸다.
        println!("cargo:warning=exe 아이콘을 박지 못함: {e}");
    }
}

#[cfg(not(windows))]
fn main() {}
