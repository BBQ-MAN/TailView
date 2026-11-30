# R2 조사: OS 썸네일 공급자·외부 제어 (2026-11-30)

범위: 문서와 컴파일하지 않는 스케치만. 코드·`Cargo.toml`·`deny.toml`·`verify.sh`는 건드리지 않았다. 시스템에 아무것도 등록하지 않았다(레지스트리·pluginkit·Quick Look·`regsvr32` 실행 없음).
스케치: `docs/design/r2-sketches/` (`.txt`라서 cargo가 보지 못한다).
결정 기록: `docs/decisions.md` D-260~D-263. 관련 선행: D-26(unsafe 격리 크레이트), D-27(썸네일 공급자 방침).

## 요약

| 항목 | 판정 | 규모 | 실기기 | 새 의존성 |
|---|---|---|---|---|
| Windows `IThumbnailProvider` | 가능(조건부: 실기기에서 알파·등록·DLL 교체 확인) | 마일스톤 2개 | 필요(Windows) | 없음 (`windows` 0.62.2는 이미 Cargo.lock에 있다) |
| macOS Quick Look 썸네일 확장 | 가능, 조건부(서명 환경이 있어야 의미 있음) | 마일스톤 2개(+Preview 확장 1개 선택) | 필요(macOS + Xcode) | 없음 (Rust 쪽), Xcode·Apple 개발자 계정 |
| 외부 제어(#N5) 최소안 | 가능 | 마일스톤 1개 | 필요(Windows·macOS 각각 간단히) | 없음 |

조사에서 새로 드러난 사실 셋.
- macOS는 **시스템이 이미 아는 형식(UTI)을 확장으로 가로채기 어렵다.** 효과는 시스템이 모르는 형식에 한정된다(2절).
- 탐색기 안의 썸네일 DLL에서는 **코어의 하위 프로세스 격리(`isolate`)를 쓸 수 없다.** 자기 실행 파일이 `dllhost.exe`이기 때문이다. SVG·AVIF는 DLL에서 끈다(1절).
- 제어 채널(`control`)은 이미 허용 목록·토큰·길이 상한을 갖췄다. 새로 만들 것은 **고정 엔드포인트 파일과 배포용 좁은 허용 목록**뿐이다(3절).

---

## 1. Windows: `IThumbnailProvider`

### 1.1 최소 구조

- 셸 확장 DLL(COM 인프로세스 서버)이다. 내보내는 함수는 `DllGetClassObject`, `DllCanUnloadNow`. 문서는 `DllMain`도 든다. (출처 A)
- 객체는 `IThumbnailProvider`와 초기화 인터페이스 하나를 구현한다. 초기화는 `IInitializeWithStream`·`IInitializeWithItem`·`IInitializeWithFile` 중 하나. **`IInitializeWithStream`을 첫 선택으로 하라**고 문서가 말한다. (출처 B)
- `GetThumbnail(cx, *HBITMAP, *WTS_ALPHATYPE)`: `cx`는 가로·세로 최대값이다. 반환 비트맵은 **DIB 섹션, 32bpp**여야 한다. 비율은 유지하고 패딩하지 않는다. 알파는 `WTSAT_ARGB`로 알린다. (출처 C)
- 캐시 크기는 32·96·256·1024다. 문서는 "바뀔 수 있으니 가정하지 말라"고 한다. (출처 D)
- 우리 쪽 흐름: `Initialize`에서 스트림을 상한까지 읽어 `Vec<u8>`로 보관 → `GetThumbnail`에서 `tailview_core::decode(&[u8], &DecodeOptions)` → `make_thumb(img, cx)` → BGRA DIB. 코어의 동기 함수가 이미 이 용도로 설계돼 있다(architecture.md "스레드 모델과 취소").

### 1.2 Rust로 쓰는 방법과 unsafe 범위

- `windows` 크레이트의 `#[implement(IInitializeWithStream, IThumbnailProvider)]` 매크로로 객체를, 별도 `#[implement(IClassFactory)]`로 클래스 팩터리를 만든다. 로컬 레지스트리 소스(windows 0.62.2)에서 `IThumbnailProvider_Impl`·`IInitializeWithStream_Impl` 트레잇과 `WTS_ALPHATYPE`·`SHCreateMemStream`·`CreateDIBSection` 선언을 직접 확인했다. `windows`·`windows-implement`는 `MIT OR Apache-2.0`(로컬 `Cargo.toml` 필드, `license-mit` 파일 머리 확인).
- 공식 `windows-rs` 예제 중 이 용도의 완성본은 찾지 못했다(검색 결과는 제3자 크레이트뿐). 스케치는 매크로 문서와 트레잇 선언에서 직접 짠 것이다.
- unsafe가 필요한 곳(스케치 기준 약 100~150줄):
  - `DllGetClassObject`·`DllCanUnloadNow` 내보내기(`#[unsafe(no_mangle)] extern "system"`, 원시 포인터 인자).
  - `IClassFactory::CreateInstance`의 출력 포인터 쓰기.
  - `GetThumbnail`의 출력 포인터 쓰기, `CreateDIBSection`이 준 버퍼에 픽셀 쓰기.
  - `IStream::Read` 호출.
- 모든 내보내기 함수는 본문 전체를 `catch_unwind`로 감싼다(architecture.md "Never crash 보강"에 이미 있는 규칙). 릴리스 프로파일 `panic = "unwind"`는 이미 강제돼 있다.
- DLL 쪽 `build`는 호스트 독립이다: 다른 OS에서는 `#![cfg(windows)]`로 비워 `cargo build --workspace`를 깨지 않게 한다. `members = ["crates/*"]`라서 `crates/shell-win`을 만들면 자동으로 멤버가 된다.

### 1.3 크레이트 분리안 (`unsafe_code = forbid`와의 조화)

| 크레이트 | 역할 | lint | unsafe |
|---|---|---|---|
| `tailview-core` | 디코드·축소(기능은 기본 `jxr`만) | 워크스페이스 상속(forbid 유지) | 없음 |
| `tailview-shell-win` (`crates/shell-win`, `cdylib`) | COM·DLL 내보내기·DIB 변환 | **상속 안 함**(D-26 방식): `unsafe_op_in_unsafe_fn`, `undocumented_unsafe_blocks`, `unwrap/expect/indexing` deny | 이 크레이트에만. 블록마다 SAFETY 주석 |

- 코어가 `shell-win`을 알면 안 된다(방향은 shell-win → core). `verify.sh`의 `layers` 단계에 "unsafe를 허용하는 크레이트 목록 = platform·ffi·shell-win"을 추가해야 한다(이번 R2에서는 수정하지 않음, 후속 마일스톤).
- `tailview-platform`(D-26)과 합칠 수도 있지만 **합치지 않는다.** 설치 단위가 다르다(DLL은 탐색기에, platform은 앱에 링크). 다만 platform이 아직 없어 이 판단은 M10 이후 다시 본다.

### 1.4 등록·해제

- 레지스트리(출처 E·F):
  - `HKCU\Software\Classes\CLSID\{우리 CLSID}\InprocServer32` 기본값 = DLL 경로, `ThreadingModel = Apartment`(**Apartment 필수**, 아니면 간헐적 교착·크래시라고 문서에 있다).
  - `HKCU\Software\Classes\.확장자\shellex\{E357FCCD-A995-4576-B01F-234630154E96}` 기본값 = 우리 CLSID.
  - 등록·변경 뒤 `SHChangeNotify(SHCNE_ASSOCCHANGED)`를 부르지 않으면 재부팅 전까지 안 보일 수 있다.
- **`regsvr32`/`DllRegisterServer`를 쓰지 않는다.** 코드가 줄고 등록 때 우리 코드가 실행되지 않는다. M15가 이미 만든 `.reg` 생성물(`os_integration.rs`, 문자열만 생성) 방식에 썸네일 항목을 더한다. 해제 = 같은 키 삭제용 `.reg`.
- HKCU(현재 사용자)만 쓴다. 파일 형식 등록이 "현재 사용자에게만 보이게" 하려면 HKCU\Software\Classes라고 문서에 있다(출처 G). **HKCU 아래 셸 확장 핸들러가 탐색기에서 실제로 로드되는지는 문서에서 확인하지 못했다. 실기기 확인.**
- 이미 시스템이 썸네일을 주는 확장자(.jpg·.png 등)에는 등록하지 않는다. 다른 앱·시스템 핸들러와 충돌한다. 등록 대상은 "윈도우가 못 그리는 형식"으로 한정한다(목록은 실기기에서 정한다).
- MSIX로 묶을 때는 `desktop2:ThumbnailHandler`(`FileTypeAssociation` 아래, `windows.FullTrustApplication`에서만, Windows 10 1703+)가 레지스트리 대신이다(출처 H). 우리는 지금 MSIX를 쓰지 않는다. 조사만.
- 해제·교체 때 DLL 파일이 탐색기·`dllhost`에 물려 있어 지워지지 않을 수 있다. 문서는 "참조 수가 0이 되면 리소스를 즉시 풀어야 한다"고만 한다(출처 I). 실제 교체 절차는 실기기 확인.

### 1.5 격리 실패가 탐색기에 미치는 영향

- 문서: 핸들러는 **기본으로 별도 프로세스**에서 돈다. 스트림 초기화를 쓰면 "더 안전하고 안정적"이다. `DisableProcessIsolation = 1`은 "옛 핸들러용이며 새 코드에서는 피하라"고 한다. (출처 B, D)
- 우리: `DisableProcessIsolation`을 **설정하지 않는다.** 스트림 초기화만 쓴다.
- 결과(추정, 문서에 `dllhost` 이름은 없다): 디코더가 죽으면 격리 프로세스가 죽고 그 파일은 일반 아이콘으로 남는다. 탐색기는 산다. 이 "별도 프로세스 이름·재시작 동작"은 제3자 설명이라 실기기에서 확인한다.
- 그래도 DLL이 죽는 일이 반복되면 한 폴더를 열 때 격리 프로세스가 연속으로 죽는다. 코어 상한(S2~S5)과 `catch_unwind`를 그대로 쓰고, **abort를 일으키는 코덱(rav1d = AVIF, D-152)은 DLL에서 끈다.** `svg`도 끈다(D-158: 렌더를 취소할 수 없음).
- 코어의 `isolate`(자기 exe를 자식으로 다시 실행, D-181·D-185)는 DLL 안에서는 쓸 수 없다. 그래서 위 두 형식은 **Windows 썸네일에서 제외**하고, 일반 아이콘으로 둔다.
- 관리형(.NET) 확장은 지원 대상이 아니라고 문서가 못 박는다(출처 J). 우리는 네이티브라서 해당 없다.

### 1.6 디코드 한도·비트 수·의존성 크기

- 문서에 **시간·메모리 수치 상한은 없다**(찾지 못함). 우리 쪽 상한을 정한다: 입력 128 MiB(스케치 값), 디코드는 코어 상한(한 장 256 MiB 등)과 썸네일 전용 작은 `Level`, 10초 시한은 코어 규칙을 따른다. 폴더 하나에서 격리 프로세스가 동시에 몇 개 도는지는 실기기에서 측정한다.
- 비트 수: 64비트 윈도우의 탐색기는 64비트다. 따라서 **x64(와 ARM64)용 DLL만** 만든다. 이 문장은 MS 문서에서 확인하지 못했다(조사 중 해당 문서를 찾지 못함). 실기기 확인.
- 크기: 코어는 `image`·`jxl-oxide`·`hayro-jpeg2000`·`jxr`·`zip` 등을 끌고 온다. **DLL 크기는 측정하지 않았다**(컴파일 금지). 후속 마일스톤 첫 작업이 `cargo build --release -p tailview-shell-win` 크기 측정이다. 크기가 크면 형식별 기능으로 코어를 쪼갠다.
- 알파: 문서는 `WTSAT_ARGB`("유효한 알파 채널")만 말하고 **미리 곱한 알파인지는 말하지 않는다.** 코어 `Thumb`은 직선 알파다. 실기기에서 반투명 PNG·WebP로 가장자리를 확인한다.

### 1.7 추천·잠정 채택·되돌리는 비용

- 추천: `tailview-shell-win`(cdylib) + `.reg` 생성물 + 스트림 초기화 + `DisableProcessIsolation` 미설정. SVG·AVIF 제외. 등록 대상은 시스템이 못 그리는 형식만. `regsvr32` 안 씀.
- 잠정 채택: 이 안으로 **후속 마일스톤 2개**(번호는 오케스트레이터가 정한다)를 열 수 있다. M15 이월 항목 #N4의 Windows 절반.
  - 마일스톤 1: 크레이트·COM 골격·BGRA 변환·`catch_unwind`·단위 시험(Windows 러너 또는 실기기). `layers` 규칙 추가. DLL 크기 측정.
  - 마일스톤 2: `.reg` 생성물(등록·해제), 실기기 확인(알파·시스템 핸들러 충돌·DLL 교체·동시 요청).
- 되돌리는 비용: **중간.** 크레이트 하나와 `.reg` 두 개를 지우면 된다. 사용자 PC에는 등록 해제용 `.reg`가 남아야 해서, 한 번 배포한 뒤에는 해제 안내가 필요하다.

---

## 2. macOS: Quick Look 썸네일·Preview 확장

### 2.1 구조

- 썸네일 확장은 **앱 번들 안의 `.appex`** 다. Xcode에서 앱 프로젝트에 "Thumbnail Extension" 타깃을 더하면 `QLThumbnailProvider` 서브클래스와 `Info.plist`가 생긴다. (출처 K)
- `Info.plist`의 `QLSupportedContentTypes`는 **정확한 UTI만** 받는다. 부모 UTI로는 호출되지 않는다. `QLThumbnailMinimumDimension`으로 작은 요청을 막을 수 있다. (출처 K)
- 구현 메서드: `provideThumbnail(for: QLFileThumbnailRequest, _:)`. 응답은 그리기 블록 두 가지 또는 이미지 파일 URL 하나. (출처 K, L)
- Preview(스페이스바): 데이터 기반은 `QLPreviewProvider` + `QLPreviewingController.providePreview(for:completionHandler:)`, `Info.plist`에 `QLIsDataBasedPreview = true`와 `QLSupportedContentTypes`. macOS 12+. (출처 M, N)
- **시스템 UTI 문제:** 포럼의 DTS 답은 "시스템 기본 UTI가 우선한다"이며, App Store 검증은 `QLSupportedContentTypes`에 시스템 지원 형식(`public.jpeg-2000` 사례)을 넣으면 거부한다(iOS 사례). macOS Developer ID 배포에서 같은 검증이 도는지는 확인하지 못했다. (출처 O)
  - 결론: JPEG·PNG·HEIC·WebP처럼 macOS가 이미 그리는 형식에서는 **얻을 게 없고 막힐 수 있다.** 대상은 macOS가 모르는 형식(CLIP·PSB·QOI·JXR·CBZ 등, 일부는 UTI를 우리가 `UTExportedTypeDeclarations`로 선언해야 함)이다. **어떤 형식이 여기 드는지는 실기기에서 `mdls`·Finder로 확인해 정한다.**
- 구조 안: Xcode 프로젝트 `macos/QuickLook`(Swift 얇은 껍데기) + `tailview-ffi`(Rust `staticlib`, C ABI 두 함수, 스케치 `tailview-ffi.rs.txt`). Swift가 파일을 읽어 **바이트만** Rust에 넘긴다(경로를 넘기지 않는다). Rust는 코어 `decode`·`make_thumb`로 RGBA를 돌려주고 Swift가 `CGImage`로 그린다.
- 빌드: `cargo build --release -p tailview-ffi`를 두 타깃(arm64·x86_64)으로 만들어 `lipo`로 합치고 Xcode가 링크한다. Rust 쪽 새 의존성은 없다.
- Rust만으로 `.appex`를 만드는 길(`objc2-quick-look-thumbnailing` 0.3.2)은 예제를 찾지 못했고 라이선스를 원 출처로 확인하지 않았으므로 **채택하지 않는다.**

### 2.2 샌드박스·권한

- 앱 확장은 App Sandbox가 필요하다는 포럼 답이 있다(Apple 공식 문서가 아니라 포럼 글. 확장이 샌드박스 없이 거부된 사례). 공식 샌드박스 문서는 `com.apple.security.app-sandbox`와 "사용자 선택 파일" 항목을 든다. (출처 P, Q)
- 확장이 읽는 파일은 요청 객체(`request.fileURL`)로 시스템이 준다. **App Group은 필요 없다**고 본다(호스트 앱과 데이터를 나누지 않으므로). 이 추정은 문서로 확인하지 못했다. 실기기 확인.
- 확장의 메모리·시간 한도 수치는 문서에서 찾지 못했다. 실기기에서 큰 이미지(100 MP 등)로 측정한다.

### 2.3 서명·공증·등록·CI 비용

- Developer ID 배포 앱은 **공증이 필요**하다(macOS 10.15 이후). Developer ID 인증서·하드닝된 런타임·보안 타임스탬프·`notarytool`·스테이플링. 공증은 보통 한 시간 안에 끝난다고 문서에 있다. (출처 R)
- 개발자 프로그램 가입이 필요하다. **연회비 금액은 Apple 페이지에서 확인하지 못했다**(비교 페이지에 금액 없음).
- 현재 `scripts/package-macos.sh`는 **ad-hoc 서명**(`codesign --sign -`)이다. ad-hoc 서명 번들의 `.appex`가 Finder에서 호출되는지는 확인하지 못했다. 실기기 확인. 안 되면 Developer ID 서명이 선행 조건이다.
- 등록: `.appex`는 앱을 설치·실행하면 시스템(LaunchServices/pluginkit)이 찾는다. **우리는 `pluginkit`·`qlmanage`·LaunchServices를 시험에서 실행하지 않는다.** 포럼 보고에 `qlmanage -t`가 확장을 호출하지 않고 재부팅 뒤에야 Finder에서 동작한 사례가 있다. 시험은 전부 실기기 수동 확인이다. (출처 S)
- Xcode: `.appex` 타깃·서명은 Xcode 프로젝트가 가장 안전하다. `swiftc` 단독 빌드로 가능한지는 확인하지 못했다. CI에는 macOS 러너 + `xcodebuild` + 서명 비밀(인증서·`notarytool` 키체인 프로필)이 들어온다. 이번 저장소의 CI 초안은 이를 아직 갖지 않는다.

### 2.4 추천·잠정 채택·되돌리는 비용

- 추천: **보류 쪽 잠정 채택(조건부 가능).** Windows 먼저 만든다. macOS는 (1) 공증 가능한 서명 환경, (2) "macOS가 못 그리는 형식" 목록이 실기기로 확인된 뒤에 연다.
- 진행 조건이 갖춰지면 마일스톤 2개: ① `tailview-ffi` 크레이트 + 헤더 + Rust 시험(코어 호출·널·상한·패닉), ② Xcode 프로젝트·Swift 확장·서명·실기기 확인. Preview 확장은 +1개(선택).
- 되돌리는 비용: **높음**(D-27 그대로). Xcode 프로젝트·서명·CI가 들어오면 빌드·배포 구조가 바뀐다. 그래서 조건이 갖춰질 때까지 짓지 않는다.

---

## 3. 외부 제어 (#N5, "리모컨")

### 3.1 반디뷰의 방식 (클린룸, 기능 이름 수준)

- 공식 명령줄 도움말 페이지에 나오는 **범주**는 경로 열기, 클립보드·파이프 입력, 명령 파일 실행, 이미지 변환기, 창 제어(앞으로·최대화·전체 화면·위치), 탐색(하위 폴더·페이지 이동·파일 선택), 보기(모드·슬라이드쇼), 압축 암호다. (출처 T)
- 같은 페이지에 **리모컨·IPC·단일 인스턴스 언급은 없다.** 벤치마킹 목록의 "#N5 외부 제어(리모컨)"은 내부 전수 목록의 항목 이름이고, 방식은 공개 자료로 확인하지 못했다. 방식은 추정하지 않는다.
- 우리는 반디뷰 방식을 모방하지 않는다. 우리 쪽 필요(서버·스크립트가 열린 창을 조종)로 정한다.

### 3.2 우리 쪽 현재 구현 (읽기 전용 확인)

- `control` 기능(`crates/ui-egui/Cargo.toml`, 기본 꺼짐): `127.0.0.1:0` 임시 포트, 실행마다 256비트 토큰, 토큰 파일 `create_new` + 유닉스 0600(`temp_dir`), 연결 1개, 줄 ≤ 64 KiB, 인증 5초·유휴 시한, `GET `·`POST ` 같은 비 JSON 첫 줄은 끊기.
- 요청: `execute`(코어 `remote_allowed` 허용 목록의 명령, `file.open`만 경로 인자), `state`, `screenshot`, `convert.set/start/cancel`. 포트·토큰 파일 위치는 **stderr로만** 알린다(발견 수단 없음).
- 배포 빌드에는 들어가지 않는다(threat-model S1, `verify.sh`의 `nocontrol` 단계).
- 단일 인스턴스는 **없다.** "새 창"은 새 프로세스다(`launch.rs`). 파일 연결로 두 번째 파일을 열면 새 프로세스가 뜬다.
- 명령줄: `tailview [경로]`와 `--pos --size --renderer --convert`, 일괄 변환은 `tailview-cli`. 열린 창을 조종하는 명령줄은 없다.

### 3.3 후보 비교

| 후보 | 장점 | 단점 | 새 의존성 |
|---|---|---|---|
| A. 명령줄만(현재) | 이미 있음 | 열린 창을 조종 못 함 | 없음 |
| **B. 명령줄 + loopback TCP 엔드포인트 파일(`remote` 기능)** | 현재 `control` 코드·시험을 재사용. 양 OS 같은 코드 | 같은 PC 다른 사용자도 포트에는 닿는다(토큰으로 거부) | 없음 |
| C. Unix 도메인 소켓(macOS) + 이름 있는 파이프(Windows) | 네트워크 스택에 안 보임, 파일·ACL로 사용자 격리 | Windows 쪽은 새 의존성 또는 platform의 unsafe가 필요 | `interprocess` 2.4.10(저장소 README: `0BSD OR Apache-2.0`. LICENSE 원문·전이 의존·unsafe 범위 **미확인 → 채택 안 함**) 또는 `uds_windows` 1.2.1(`MIT`, 로컬 `Cargo.toml`, 이미 Cargo.lock에 zbus 경유로 있음. 직접 사용 가능 여부 미확인) |
| D. OS 서비스(URL 스킴·Apple Events·`WM_COPYDATA`) | OS 통합 | 창 핸들·unsafe, 플랫폼별 코드 | 없음 또는 platform |

### 3.4 보안 (같은 사용자만)

- 신뢰 경계: 같은 사용자의 다른 프로세스는 이미 같은 권한이라 막지 않는다. 막는 대상은 **다른 사용자**와 **웹 페이지(교차 프로토콜로 loopback 포트에 쏘기)**.
- 방어: (1) 256비트 토큰(첫 줄), (2) JSON이 아닌 첫 줄은 즉시 끊기, (3) 엔드포인트 파일은 사용자 전용 폴더 0700 + 파일 0600(Windows는 프로필 폴더 기본 ACL), (4) 줄 ≤ 64 KiB(기존 상한), 연결 1개, 인증 5초·유휴 30초, 요청 속도 상한(새로), (5) **허용 목록은 열기·이동·확대·슬라이드쇼 시작/정지만.** 삭제·쓰기·변환·스크린샷·실행은 원격 불가(S1 유지). 열기 경로는 기존 파일 검사(S3: 일반 파일·크기·UNC 거부)를 그대로 지난다.
- 토큰이 든 파일을 `temp_dir`에 두는 현재 방식은 개발용이다. 배포용은 사용자 전용 폴더로 옮긴다.
- 소켓 소유자 확인(`SO_PEERCRED` 등)은 unsafe가 필요해 하지 않는다. 폴더·파일 권한으로 갈음한다.
- 낡은 엔드포인트 파일(비정상 종료)은 연결 실패로 무시하고 새 인스턴스가 된다. 두 번째 실행이 둘이 동시에 뜨는 경쟁은 "연결 성공이면 전달, 아니면 서버 열기" 한 곳에서만 정하고 rename으로 파일을 원자 교체한다. 경쟁 창은 남는다(실기기 확인).

### 3.5 추천 최소안

1. **단일 인스턴스 열기 전달**: 두 번째 `tailview <경로>`가 엔드포인트 파일을 읽어 `file.open` 한 건을 보내고 종료한다. 실패하면 지금처럼 새 창. 기본 꺼짐 설정 스위치 `remote.enabled`(켜져 있어야만 서버가 선다).
2. **`tailview --remote <명령 id> [인자]`**: 같은 길로 허용 목록 명령 하나를 보내고 결과 코드로 종료. 스크립트용.
3. 전송은 B. 새 의존성 0. C는 B가 현장에서 문제를 보이면 재검토.
- 여러 파일 선택은 첫 파일만(이월). 비 UTF-8 경로는 전달하지 않고 새 창(lossy 변환 금지, S3).

### 3.6 추천·잠정 채택·되돌리는 비용

- 추천: 3.5의 B. 기능 `remote`는 코어를 건드리지 않고(`remote_allowed` 목록 재사용 + 배포용 하위 집합 상수 하나) UI 크레이트에 둔다.
- 규모: 마일스톤 1개(서버 일반화·엔드포인트 파일·`--remote`·시험(프로토콜 단위 시험은 기존 것 재사용, 소켓 시험은 임시 폴더 주입)). 실기기: 파일 연결 더블클릭 연타·다중 모니터 포커스·Windows 방화벽 알림 여부(loopback는 보통 없음, 미확인).
- 되돌리는 비용: **낮음.** 기능 플래그와 설정 스위치를 끄면 된다. 엔드포인트 파일은 종료 때 지운다.

---

## 출처 (확인한 원 출처, 2026-11-30 조회)

A. https://learn.microsoft.com/en-us/windows/win32/shell/handlers (DLL 내보내기 함수 목록, 핸들러 등록, `SHChangeNotify`)
B. https://learn.microsoft.com/en-us/windows/win32/shell/building-thumbnail-providers (`IInitializeWithStream` 우선, `DisableProcessIsolation` 새 코드에서 피할 것)
C. https://learn.microsoft.com/en-us/windows/win32/api/thumbcache/nf-thumbcache-ithumbnailprovider-getthumbnail (DIB 섹션·32bpp·`cx`·`WTS_ALPHATYPE`)
D. https://learn.microsoft.com/en-us/windows/win32/shell/thumbnail-providers (기본 별도 프로세스, 캐시 크기 32·96·256·1024, 패딩 금지, `E357FCCD-…` GUID)
E. https://learn.microsoft.com/windows/win32/shell/reg-shell-exts (`InprocServer32`, `ThreadingModel = Apartment` 필수, 핸들러 하위 키 표)
F. 위 A의 "Registering Shell Extension Handlers"
G. https://learn.microsoft.com/en-us/windows/win32/shell/fa-file-types (HKCU\Software\Classes = 현재 사용자만, 해제 시 정리)
H. https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop2-thumbnailhandler (MSIX `desktop2:ThumbnailHandler`)
I. https://learn.microsoft.com/en-us/windows/win32/shell/shell-and-managed-code (인프로세스 확장 지침, 썸네일 핸들러는 참조 수 0에서 즉시 해제)
J. 위 I의 "Microsoft recommends against writing managed in-process extensions"
K. https://developer.apple.com/documentation/quicklookthumbnailing/providing-thumbnails-of-your-custom-file-types (확장 추가, `QLSupportedContentTypes` 정확한 UTI, `QLThumbnailMinimumDimension`)
L. https://developer.apple.com/documentation/quicklookthumbnailing/qlthumbnailprovider
M. https://developer.apple.com/documentation/quicklookui/qlpreviewprovider (`QLIsDataBasedPreview`, macOS 12+)
N. https://developer.apple.com/documentation/quicklookui/qlpreviewingcontroller
O. https://developer.apple.com/forums/thread/745820 (시스템 UTI는 `QLSupportedContentTypes` 불가·검증 거부, DTS: 시스템 기본 UTI 우선)
P. https://developer.apple.com/documentation/xcode/configuring-the-macos-app-sandbox
Q. 포럼 검색 결과: "앱 확장은 샌드박스가 필요하다"는 답(공식 문서 아님, 확인 필요)
R. https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
S. https://developer.apple.com/forums/thread/784488 (`qlmanage -t`·`pluginkit` 시험이 불안정, 재부팅 뒤 Finder에서 동작)
T. https://it.bandisoft.com/bandiview/help/command-line-parameter/ (명령줄 범주만 확인)
U. `windows` 0.62.2·`windows-implement` 0.60.2·`uds_windows` 1.2.1: 로컬 `~/.cargo/registry` 소스의 `Cargo.toml`·라이선스 파일. `interprocess`: https://github.com/kotauskas/interprocess (README 라이선스 문구) 와 crates.io 필드.

## 확인하지 못한 것 (후속에서 실기기·추가 조사)

- 반투명 썸네일에 미리 곱한 알파가 필요한가(Windows).
- HKCU 등록 핸들러가 탐색기에서 로드되는가, 시스템 핸들러가 있는 확장자와의 우선순위, DLL 교체·해제 절차.
- Windows 격리 프로세스의 이름·재시작 동작·동시 요청 수·메모리 상한(문서에 수치 없음). 64비트 탐색기가 32비트 DLL을 안 읽는다는 MS 문서.
- 코어를 링크한 DLL 크기(컴파일하지 않음).
- macOS: `NSExtensionPointIdentifier`의 문서 본문 확인, ad-hoc 서명 `.appex` 동작, macOS Developer ID 배포에서 시스템 UTI 검증, 확장의 메모리·시간 한도, App Group 불필요, 연회비, `swiftc` 단독 빌드.
- `interprocess`·`objc2-quick-look-thumbnailing`·`uds_windows` 직접 사용: LICENSE 원문·전이 의존·unsafe 범위(채택하지 않으므로 미조사).
