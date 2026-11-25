# 아키텍처 (v2, 2026-11-18, 꼬리뷰/tailview)

ECC 설계 검증: 2026-11-18 완료 — ecc:architect(opus, CRITICAL 2·HIGH 5·MEDIUM 4·LOW 1), ecc:security-reviewer(sonnet, 12건). 전부 아래 "설계 계약"과 `threat-model.md`에 반영. 거부한 지적 없음(M1 범위 조정만: decisions D-29).

## 크레이트

| 크레이트 | 경로 | 역할 | 금지 | 시기 |
|----------|------|------|------|------|
| `tailview-core` | `crates/core` | 디코딩, 캐시·프리페치, 폴더·압축 탐색, 정렬, 명령, 설정·문구 표 | egui·eframe·winit·wgpu·rfd·accesskit 의존, `unsafe` | M1~ |
| `tailview-ui` | `crates/ui-egui` | 창(eframe/wgpu), 그리기, 입력→명령, 텍스처, 파일 대화상자. 바이너리 `tailview` | 디코딩 로직 | M1~ |
| `tailview-platform` | `crates/platform` | OS 디코더(HEIC: ImageIO/WIC), OS 색 프로파일, 휴지통·클립보드 등 OS 호출. **`unsafe`를 허용하는 유일한 크레이트**(lint 예외는 이 크레이트 Cargo.toml에만) | 코어 로직, UI | M10 (D-26) |
| `tailview-cli` | `crates/cli` | 일괄 변환·명령줄 도구. 코어만 사용 | UI 의존 | M13 |
| 썸네일 공급자 | `crates/shell-win`(`tailview-shell-win`), `crates/ffi`(`tailview-ffi`), `macos/QuickLook` | Windows COM DLL(Rust cdylib), macOS Swift 확장 + Rust 정적 라이브러리(C ABI) | - | R2 결과에 따라 M15 (D-27) |

- 계층은 `verify.sh`의 `layers` 단계가 강제한다. 코어는 `tailview-platform`에도 의존하지 않고, 플랫폼 기능은 코어의 트레이트(예: `OsDecoder`)로 주입한다.
- 앱 바이너리를 따로 두지 않았다. UI 크레이트가 하나뿐이라 지금은 이득이 없다(D-03).
- 나중에: `fuzz/`(cargo-fuzz). 새 의존성은 `cargo-deny`(D-28) 통과 후에만.

## 데이터 흐름 (M1~M2 목표)

```
입력(키·마우스·드롭·명령줄) ─▶ UI ─▶ 코어 명령(Command) ─▶ 상태(Viewer)
                                              │
                                              ├─▶ 디코드 요청 ─▶ 작업 스레드 풀 ─▶ RGBA8 + 메타
                                              │                   (상한 검사, catch_unwind)
                                              └─▶ 캐시(바이트 상한, 현재 위치에서 먼 것부터 축출)
UI 프레임 ─▶ 상태 읽기 ─▶ 텍스처(축소본, 8192 넘으면 타일) ─▶ wgpu
```

- 코어는 채널로 결과를 보내고 UI가 `request_repaint`로 깨운다. 코어는 egui를 모른다(깨우기는 `Waker` 콜백으로 주입).
- 취소·우선순위는 아래 "스레드 모델과 취소"를 따른다(세대 번호 하나로 이웃 프리페치를 버리지 않는다).
- 오류도 결과다: `DecodeError`가 화면에 "열 수 없음: <이유>"로 나온다.

## 명령

- 사용자 동작은 모두 코어 명령(id·인자·실행·테스트). 단축키 표, 메뉴, 제어 채널이 같은 명령을 부른다.
- 제어 채널(M1): `127.0.0.1` 포트, JSON 줄. `execute`, `screenshot`, `state`. 평가자·벤치가 쓴다. 기본 꺼짐, 명령줄 플래그로만 켠다.

## 문구·글꼴

- 문구: 키 → 문장 표(ko 기본, en). 누락 키 테스트(D-13).
- 글꼴: eframe `system_fonts`로 OS 한글 글꼴 사용(D-06). 번들은 필요 시 Pretendard(OFL).

## 규칙

- 코드 규칙: `.claude/skills/viewer-engineering-rules/SKILL.md`.
- 의존성: `design/tech-candidates.md` 판정에 있는 것만.

## 설계 계약 (설계 검증 반영, 2026-11-18)

### 이미지 렌더링 (C1)
- 이미지는 egui 텍스처(`TextureHandle`)로 그리지 않는다. `tailview-ui`의 `ImageRenderer`가 `egui_wgpu::CallbackTrait` 페인트 콜백으로 자체 wgpu 파이프라인(자체 텍스처·WGSL)을 그린다. egui 텍스처는 글꼴·아이콘에만 쓴다.
- GPU 텍스처 형식은 `Rgba8Unorm`(sRGB 값, 셰이더에서 선형화)과 `Rgba16Float`. 16비트 정수는 작업 스레드에서 f16으로 바꿔 올린다. 알파는 직선 알파로 올리고 셰이더에서 곱한다.
- 셰이더 한 벌이 방향(회전·뒤집기, EXIF 포함), 확대 필터, 색 변환·톤 매핑 단계의 자리를 갖는다. M1은 방향+통과 단계만 구현.
- 원본이 `max_texture_dimension_2d`를 넘거나 100%를 넘게 확대하면 `TileGrid`(타일 한 변 2048, 보이는 타일만 업로드). **M1은 단일 텍스처(한 변 ≤ 한도, 넘으면 축소)만, `TileGrid`는 M3(D-29).**

### 디코드 결과 (C2)
- `DecodedImage { frames: Frames, width, height, source_width, source_height, color: ColorInfo, orientation: Orientation, level: Level }`(`width·height`는 버퍼 크기, `source_*`는 원본 크기). `Frames = Still(PixelBuffer) | Animated(AnimationHandle)`. `PixelBuffer`는 `PixelFormat = Rgba8 | Rgba16 | RgbaF16`(직선 알파) 태그가 붙은 바이트. M1은 `Rgba8`·`Still`만 만든다(타입은 전부 둔다).
- `ColorInfo`: ICC 바이트(`Option<Arc<[u8]>>`, 상한은 threat-model S7), 전달 함수(sRGB·Linear·PQ·HLG), 게인맵 유무. ICC는 M1부터 채운다.
- EXIF 방향은 픽셀에 적용하지 않고 `orientation`으로 넘긴다(렌더러가 적용). 애니메이션은 스트리밍 디코드, 풀린 프레임은 캐시 예산에 포함.

### 이미지 소스 (H1)
- `SourceId = File { path } | ArchiveEntry { archive, index, raw_name: Vec<u8> } | Memory { id, label }`. 경로는 `PathBuf`(UTF-8 가정 금지).
- 캐시 키 `(SourceId, FileStamp { len, mtime }, Level)`. 파일이 바뀌면 키가 바뀐다.
- 바이트는 `SourceReader::read(&SourceId, limit)`로만 얻는다. 모든 디코더는 경로가 아니라 `&[u8]`과 `Limits`를 받는다.
- **(M2에서 도입. M1은 `find_first_image`로 폴더의 첫 이미지 하나만 연다.)** 탐색 목록은 `Collection` 트레잇(폴더·압축·끌어 놓은 묶음)이 `Entry { id, display_name, stamp }`로 낸다. `display_name`은 NFC로 정규화(macOS NFD 대응; `unicode-normalization` 크레이트는 `tech-candidates.md` 판정 후 추가. 판정 전에는 정렬·표시에서 NFC 변환만 자체 최소 구현 금지, 크레이트 판정을 먼저 받는다). 압축 항목은 원래 바이트를 보존.
- 압축 파일은 `Read + Seek`로 목차만 읽고 항목은 요청 시 메모리로 푼다. 디스크에 풀지 않는다.

### 보기 상태와 배치 (H2)
- `Viewer`는 창마다 하나. `ViewState { mode: ViewMode, zoom: ZoomMode, scale, offset, rotation }`(논리 픽셀). UI가 매 프레임 `Viewport { size, pixels_per_point }`를 넘긴다.
- `ViewMode = Single | Spread { rtl, cover_alone } | Webtoon { gap } | Grid`. 렌더러는 `Placement { source, rect, level, orientation }`만 그린다. **M1은 `Single`만 구현하고 `Viewer::layout() -> Vec<Placement>`가 그것을 만든다(`Layout` 트레잇은 없다). 모드별 `Layout` 트레잇(`Collection` 입력)은 M2 이후.**
- 디코드 요청은 보이는 `Placement`와 모드별 프리페치 정책에서 나온다. 디코드 서비스와 캐시는 프로세스에 하나이고 모든 창이 공유.

### 스레드 모델과 취소 (H3)
- `DecodeService`는 프로세스에 하나. 본 작업자 `min(코어 수 - 1, 4)`개, 썸네일 작업자 따로 2개(M6). 작업자 스택 크기 명시(16 MiB, S5).
- 요청은 큐에 쌓지 않고 `Demand`(원하는 `(SourceId, Level)` 집합 + 우선순위)를 통째로 바꾼다. 작업자는 최신 `Demand`에서 우선순위가 가장 높은 것을 꺼낸다(보이는 것 > 다음 > 이전 > 나머지). `Demand.generation`은 열기(`Open`)마다 올라가며 값이 바뀌면 끝난 결과를 모두 버리고 진행 중 작업을 취소해 같은 항목도 다시 디코드한다("강제 새로고침", 한 번의 호출). 취소된 작업은 성공해도 결과를 내지 않는다. 스레드 생성 실패는 작업자 수에서 빼고, 작업자가 0개이거나 감시 스레드가 없으면 대기 항목을 `Internal` 오류로 끝낸다(영구 로딩 금지).
- 진행 중 작업은 `CancelToken`을 단계 사이(읽기 → 디코드 → 축소)에서 확인. 완료 알림은 주입한 `Waker`. 코어는 전역 스레드를 만들지 않는다. CLI·썸네일 공급자는 동기 함수 `decode(&[u8], &DecodeOptions)`를 직접 부른다.

### 메모리 예산 (H4)
- `MemoryBudget` 하나가 캐시 버퍼, 진행 중 디코드 예약분(중간 사본 포함), GPU 텍스처 바이트를 함께 센다. 한 장 상한은 min(256 MiB, 예산/2)(threat-model S2; 1 GiB는 설정으로만).
- 디코드 전에 `checked_mul`로 계산해 예약. 안 되면 먼 캐시 항목부터 내보내고, 그래도 안 되면 축소 디코드, 마지막으로 "메모리 부족으로 열 수 없음".
- 캐시 수준: `Level::Screen`(화면 맞춤 축소본, 프리페치 대상)·`Level::Full`(현재 이미지만, 예산이 모자라면 가장 먼저 버림). `performance.md` P6의 RSS에는 GPU 텍스처를 포함한다.

### 제어 채널 (H5, 보안)
- 카고 기능 `control`(개발·벤치·평가자 빌드)로만 컴파일하고 배포 빌드에 넣지 않는다. 세부는 threat-model S1(임시 포트·토큰 인증·허용 명령 목록·screenshot은 소켓으로 반환).

### 명령·단축키 (M1)
- `CommandId`는 바뀌지 않는 문자열(예 `view.zoom_in`). 설정·사용자 단축키·제어 채널·도움말이 이 id를 쓴다.
- 명령 표 `COMMANDS` 한 곳에 id, 문구 키, 기본 단축키, 적용 모드, `enabled(&Viewer)`, `remote_allowed`. 메뉴·도움말·단축키 표는 이 표에서 만든다.
- `Keymap`은 `(ViewMode, KeyChord) → CommandId` 데이터. `KeyChord`는 코어 타입, UI가 egui 키를 바꿔 넣는다. 같은 모드 안 충돌은 불러올 때 오류.
- `Viewer::execute(Command) -> Vec<Effect>`. 대화상자·전체 화면·새 창·클립보드 등 UI·OS가 할 일은 `Effect`로 돌려준다.

### 오류·문구·설정 (M2)
- 문구 키는 `enum MsgKey`. `text(Lang, MsgKey)`는 언어마다 모든 키를 다루는 `match`(빠진 키는 컴파일 오류). 인자는 `tr(lang, key, &[("name", v)])`.
- `ViewerError { kind: ErrorKind, detail: String }`. 화면 문구는 `ErrorKind → MsgKey`, `detail`(라이브러리 원문)은 "자세히"에만.
- `Settings`에 `version` 필드. 읽기 실패·잘못된 값은 기본값, 상한 항목은 읽을 때 기본 상한 이하로 깎는다.

### Never crash 보강 (M3)
- 어떤 프로필에도 `panic = "abort"` 금지(`verify.sh`가 검사). 큰 버퍼는 `try_reserve_exact`. 재귀 파서에는 깊이 상한.
- `tailview-platform`·`tailview-ffi`·`tailview-shell-win`의 모든 `extern` 함수는 본문 전체를 `catch_unwind`로 감싸고 오류 코드를 돌려준다.
- 신생·자체 파서(CLIP SQLite·jxr·PSB)는 `Decoder` 트레잇 뒤에 둔다. 별도 프로세스 디코드는 M9 시작 때 정한다.

### 성능 경로 (M4)
- 파일 인자가 있으면 그 파일 디코드를 먼저 보낸다. 폴더 목록·정렬은 뒤에서 만들고 끝나면 현재 위치만 맞춘다(P2).
- 프리페치 적중 = 다음 항목의 `Level::Screen`이 캐시에 있고 다음 1장은 GPU 텍스처까지 올라간 상태. 넘기는 프레임에서는 CPU 변환을 하지 않는다(P3).
- P7은 ZIP 기준. 솔리드 7z는 따로 측정. P8(썸네일)은 M6.

### 계층 검사 (L1)
- `layers`: core → ui·platform 의존 없음, cli·platform → egui·eframe 의존 없음. `tailview-cli`는 core와 platform에 의존할 수 있다.

## M1 설계 계약 (코어 공개 타입·트레잇)

1. `SourceId`/`FileStamp`, `find_first_image`. (`Entry`·`Collection`·`FolderCollection`은 M2.)
2. `SourceReader`: 상한을 지키며 바이트만 꺼낸다.
3. `Decoder` 트레잇(`probe(&[u8], &Limits) -> Result<ImageInfo, ViewerError>`, `decode(&[u8], &DecodeOptions) -> Result<DecodedImage, ViewerError>`)과 `Limits`(기본 상한, 낮추기만 가능).
4. `DecodedImage`/`Frames`/`PixelBuffer`/`PixelFormat`/`ColorInfo`/`Orientation`/`Level`.
5. `DecodeService`(`Demand`, `CancelToken`, `Waker`)와 `ImageCache` + `MemoryBudget`.
6. `Viewer`/`ViewState`/`ViewMode`/`Viewport`, `Viewer::layout() -> Vec<Placement>`(M1은 `Single`. `Layout` 트레잇은 M2 이후).
7. `CommandId`/`COMMANDS`/`Keymap`/`KeyChord`, `Viewer::execute -> Vec<Effect>`.
8. `ViewerError`/`ErrorKind`/`MsgKey`/`Lang`/`tr`.
9. `Settings`(version, 기본값 복구, 상한 깎기).
10. UI: `ImageRenderer`(egui_wgpu 페인트 콜백). 제어 채널은 `control` 기능 안에만.

## M2 연결 메모
- **M2a(코어, 구현됨):** `Collection`/`FolderCollection`/`Entry`(`collection/`), `FileList`(정렬된 목록·현재 위치, `list/`), 순회 S4(`collection/scan.rs`), 자연순·날짜·크기 정렬, 탐색·정렬·하위 폴더·놓기·삭제·전체 화면·위치 표시·새 창 명령과 `Effect`, `Trasher`/`ConfirmDelete`(`delete.rs`), `Fullscreen`(`fullscreen.rs`), `new_window_args`(`launch.rs`), `Notice`. `Viewer`가 `ImageCache`를 갖고(`Viewer::with_budget`) 서비스와 같은 `MemoryBudget`을 쓴다. 캐시 축출은 현재 위치에서 먼 것부터(앞쪽 이웃이 뒤쪽보다 가깝다), GPU 바이트는 `Viewer::reserve_gpu`(`Kind::Gpu`).
- **M2b(UI, 구현됨; 결정은 D-38):** `ui-egui/src/app/effects.rs`(Effect 처리·스캔/놓기 스레드·취소), `app/dialog.rs`(삭제 확인 모달·알림 띠·상태 줄), `system.rs`(`SystemTrash`·파일 관리자·새 창 인자·실행), 제목줄·커서 숨김(`sync_window`), GPU 예약(`gpu_id`), `--bench-flip`(`app/bench.rs`). 코어에는 `Viewer::status_line`·`set_notice`와 `Notice::LaunchFailed`·`ScanFailed`만 더했다. 아래는 M2b 시작 때의 이어 붙일 목록(기록용).
- **M2b가 이어 붙일 것(시작 시점 목록):** `Effect::ScanFolder`를 스레드에서 처리(`FolderCollection::scan` + `CancelToken`, 끝나면 `Viewer::on_scan`; 파일 인자는 디코드가 먼저, 스캔은 뒤), `Effect::SetFullscreen`·커서 숨김(`Viewer::update_cursor` 매 프레임, `time_until_cursor_hide`로 다시 그리기 예약), `Effect::Reveal`·`NewWindow`(`Command::new(current_exe).args(args)`), 삭제 확인 대화(`Viewer::pending_delete`, 한글 문구는 `MsgKey::Delete*`)와 알림(`Viewer::notice`), `Trasher` 구현(`trash` 5.x, macOS `NsFileManager`)을 `Viewer::set_trasher`로 꽂기, 놓기(`entries_from_paths` → `Command::Drop`, 파일 하나만 놓으면 `Command::Open`, Shift면 `append`), 텍스처를 올릴 때 `Viewer::reserve_gpu`로 받은 예약을 텍스처와 같은 수명으로 쥐기, 이전·다음 키 반복 허용(`REPEATABLE`), 제목줄·상태 표시(`Viewer::display_name`, `list().position()`).
- 방향키는 패닝과 이전·다음에 함께 묶인다. `Keymap::resolve`가 표 순서상 `enabled`가 참인 첫 명령을 고른다(패닝은 이미지가 그 축으로 창보다 클 때만 켜짐; D-37).

## M3 1차 연결 메모
- **애니메이션:** `crates/core/src/animation/`(`scan` 머리 훑기·상한, `Playback` 시간 인자 상태기계, `Streamer`+링, `AnimationHandle`). `Viewer`가 `AnimState`(재생 + 예산 예약)를 쥐고 UI가 매 프레임 `tick_animation(now)`. 렌더러는 `Source::{Still, Frame, Keep}`으로 프레임을 올린다(같은 크기면 텍스처 제자리 갱신). 결정은 D-41.
- **TileGrid·Full:** `renderer.rs`(`tile_grid`·`tile_ndc`·`prepare_image`), 코어 `view/detail.rs`(`needs_full_detail`·`deny_full`), `Limits::max_full_bytes`, `MemoryBudget::max_full_bytes`. 결정은 D-40.
- **설정:** `crates/core/src/settings/`(`mod.rs` 모델·텍스트, `store.rs` 위치·원자적 저장), UI `app/prefs.rs`. **도움말:** `core/src/help.rs` + UI `app/help.rs`.

## M3 2차 연결 메모
- **보기 옵션:** 코어 `view/options.rs`(`ViewOptions`·`Anchor`·계산·명령), `Settings::view_options`/`set_view_options`가 설정과 오간다(다크 모드·배경은 `Settings`의 기존 필드). UI는 `app/chrome.rs`(투명 격자·스크롤바·줌 컨트롤·초점 링·창 크기 맞추기)와 `prefs.rs`(옵션 → 설정·egui 테마)만 안다. 새 `Effect`: `ResizeWindow`·`SetDecorations`. 결정은 D-43.
- **패키징:** `scripts/package-macos.sh`·`check-package-macos.sh`·`make-icons.sh`·`make_ico.py`, `crates/ui-egui/build.rs`(Windows 호스트에서만 winresource). 결정은 D-42.
- **벤치 격리:** `--bench-*` 실행은 사용자 설정을 읽지도 쓰지도 않는다(`Args::is_bench`).
