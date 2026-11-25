# 결정 기록

사용자 방침: 결정 지점마다 추천안을 **잠정 채택**하고 계속 진행한다. 사용자는 검토 보고서에서 한 번에 확정·변경한다.
상태: **결정**(사용자) / **잠정 채택**(사용자 확인 대기) / **보류**.
마일스톤 번호는 `design/milestones.md` 기준이다(`tech-candidates.md`의 단계 표기와 다를 수 있다).

| ID | 항목 | 상태 | 채택안 | 되돌리는 비용 |
|----|------|------|--------|---------------|
| D-01 | 앱 이름 | **확정(사용자, 2026-11-18)** | 한국어 "꼬리뷰", 영어·식별자 "tailview" | 낮음 |
| D-02 | GUI 스택·eframe 기능 | 잠정 채택 | eframe 0.37 기본 기능(wgpu, glow 없음) | 낮음 |
| D-03 | 크레이트 구조 | 잠정 채택 | core + ui-egui 두 개, 별도 앱 크레이트 없음 | 낮음 |
| D-04 | 품질 관문 형태 | 잠정 채택 | `verify.sh`(xtask 없음) | 낮음 |
| D-05 | 툴체인 고정 | 잠정 채택 | `rust-toolchain.toml` channel = "stable" | 낮음 |
| D-06 | 한글 글꼴 | 잠정 채택 | eframe `system_fonts`(OS 글꼴), 필요 시 Pretendard 번들 | 낮음 |
| D-07 | 앱 코드 라이선스 | 잠정 채택(사용자 결정 대기) | MIT OR Apache-2.0, 결정 전 배포 안 함 | 낮음(첫 외부 기여 전) |
| D-08 | HEIC (2026-11-18 갱신) | 잠정 채택 | M10에 OS 디코더(ImageIO/WIC)를 `tailview-platform`으로. 순수 Rust HEVC(heifer)는 기본 꺼진 기능으로 시제품만, 특허 검토 전 배포 안 함. libheif 제외 | 중간 |
| D-09 | RAR/CBR (2026-11-18 갱신) | 잠정 채택(사용자 결정 대기) | M4 미지원·안내. M16에서 사용자 결정: unrar(C++, UnRAR 라이선스) 또는 계속 미지원. rars·omnizip-rar는 출처 검토 전 미채택 | 중간 |
| D-10 | AVIF | 잠정 채택 | M9에 avif-decode(rav1d, BSD) | 낮음 |
| D-11 | RAW | 잠정 채택 | 내장 JPEG 미리보기만(M9). OS RAW 디코더는 선택 기능으로 보류 | 낮음 |
| D-12 | 색 관리 | 잠정 채택 | MVP sRGB 가정 → M11 내장 ICC→sRGB(moxcms 0.8) → 디스플레이 프로파일은 `tailview-platform` | 중간 |
| D-13 | i18n | 잠정 채택 | 직접 만드는 키 표(ko, en) | 낮음 |
| D-14 | 하네스 기반 | 결정(사용자 지시) | ECC orch-* + gan-style-harness를 감싼 프로젝트 오케스트레이터 | - |
| D-15 | GAN 평가자 | 잠정 채택 | 프로젝트 `viewer-evaluator`(ECC gan-evaluator는 웹 전용) | 낮음 |
| D-16 | 워크플로 스크립트 | 잠정 채택 | 쓰지 않음. 오케스트레이터가 Agent를 직접 호출 | 낮음 |
| D-17 | 인덱싱 lint | 잠정 채택 | `clippy::indexing_slicing = deny`(테스트 제외) | 낮음 |
| D-18 | 메모리 매핑 | 잠정 채택 | memmap2 안 씀(우리 코드에 unsafe 필요) | 낮음 |
| D-19 | 압축 형식 범위 | 잠정 채택 | M4: ZIP·CBZ·7Z·CB7·TAR(gz·xz·zst)·ZSTD. M16: ZIPX·LZH·CAB, ALZ·ISO·UDF는 보류. EGG·ZPAQ는 안내만 | 낮음 |
| D-20 | bzip2-1.0.6 라이선스 | 잠정 채택(사용자 결정 대기) | 허용 목록에 추가(BSD형). 확정 전엔 bz2 기능 끔 | 낮음 |
| D-21 | CLIP(.clip) | 잠정 채택(사용자 결정 대기) | M10에 내장 미리보기만. 자체 CSFCHUNK + 읽기 전용 SQLite 리더. CSP 분석 금지(클린룸) | 낮음 |
| D-22 | HDR 출력 경로 | 잠정 채택 | R1 필수. egui-wgpu 최소 패치로 Rgba16Float + scRGB 시제품 → 업스트림 PR. 실패 시 SDR 톤 매핑만 | 중간~높음 |
| D-23 | HDR 소스·게인맵 | 잠정 채택 | 톤 매핑은 자체 WGSL + gainforge(CPU). ultrahdr-rs 보류. imazen AGPL 크레이트 제외 | 낮음 |
| D-24 | M9 포맷 크레이트 세트 | 잠정 채택 | image 기능 + jxl-oxide + hayro-jpeg2000 + image_dds + resvg + zune-psd + 자체(PSB·32비트·PCX·CgBI). JXR은 jxr(조건부). BPG 제외 | 낮음 |
| D-25 | WebP 손실 인코더 | 잠정 채택 | M13에 webp(libwebp C 빌드). 순수 Rust 후보는 재평가 | 낮음 |
| D-26 | OS FFI 격리 크레이트 | 잠정 채택 | `tailview-platform` 한 곳에만 unsafe 허용(ImageIO·WIC·ICC·RAW). core는 트레잇만 | 중간 |
| D-27 | OS 썸네일 공급자 | 잠정 채택 | R2 시제품. Win `tailview-shell-win`(Rust cdylib, COM). mac Swift .appex + `tailview-ffi`(Rust staticlib) | 높음 |
| D-29 | 설계 검증 반영·M1 범위 조정 | 잠정 채택 | 이미지는 egui 텍스처가 아니라 wgpu 페인트 콜백(`ImageRenderer`)으로 그린다. 결과 타입·소스·스레드·메모리 예산은 architecture.md "설계 계약". M1은 단일 텍스처(한 변 ≤ 한도, 넘으면 축소), `TileGrid`·16비트·셰이더 필터는 뒤로 | 낮음(M1 전) / 높음(M9 이후) |
| D-32 | M1b 의존성(제어 채널·대화상자) | 잠정 채택 | `serde_json`(MIT OR Apache-2.0, 원 출처 crates.io 메타데이터·저장소 serde-rs/json 확인 2026-11-18; derive 없이 `Value`만), `getrandom`(MIT OR Apache-2.0, 토큰용 OS 난수, 이미 전이 의존), `rfd` 0.18(MIT, 저장소 PolyMeilex/rfd; UI 크레이트만). 모두 `cargo deny` 통과가 조건 | 낮음 |
| D-33 | M1b UI 해석 | 잠정 채택(**사용자 검토 대상**) | (1) `Level::Screen` 한 변 상한 = min(장치 텍스처 한도, 6144). 한도 16384를 그대로 넘기면 100 MP JPEG가 결과 256 MiB + 원본 300 MB로 진행 중 상한 512 MiB를 넘어 "메모리 부족"이 된다. 6144는 24 MP(6000 px)를 원본 그대로 두고 100 MP를 6144²(151 MiB)로 연다. 대가: 큰 이미지의 100%는 축소본이라 흐리다(M3 `TileGrid`에서 해결). 코어 `plan` 변경 없이 UI 값만으로 해결. (2) `getrandom` 0.4(전이로 이미 있는 0.3과 다른 버전), `image`는 UI 크레이트에서 `control` 기능일 때만 직접 의존(스크린샷 PNG 인코딩, 코어와 같은 기능 집합). (3) 코어 변경: `MsgKey::FilterImages`(파일 대화상자 필터 이름) 1개 추가. (4) 같은 파일을 다시 열면 `DecodeService`가 끝난 항목을 요구가 같다고 다시 하지 않으므로, UI가 `set_demand(비움)` 후 새 요구를 넘긴다(코어 동작 주의점). (5) 표시 언어는 `TAILVIEW_LANG` → 시스템 로캘(환경변수, 없으면 macOS `defaults read -g AppleLocale`·Windows `reg query`)이 `ko`로 시작하면 한국어, 아니면 영어. Windows 경로는 이 Mac에서 검증 못 함 | 낮음 |
| D-34 | CI actions를 커밋 SHA로 고정 | 채택(2회차 보안 L4) | `.github/workflows/ci.yml`의 `actions/checkout`·`Swatinem/rust-cache`를 태그가 아닌 커밋 SHA로 고정했다. SHA는 `gh api repos/<owner>/<repo>/git/ref/tags/<tag>`(주석 태그는 `git/tags/<sha>`로 한 번 더)로 2026-11-18에 직접 조회: checkout `v4` = `11d5960a…`, rust-cache `v2` = `d1527c8f…`. 이동하는 메이저 태그를 쓰는 한 올릴 때 SHA만 바꾸면 되고, dependabot(github-actions)이 SHA 갱신 PR을 낸다. 같은 이유로 `deny.toml [advisories] yanked = "deny"`를 명시 | 낮음 |
| D-35 | M1 2회차 보안 해석 | 잠정 채택(**사용자 검토 대상**) | (1) PNG iCCP: 압축 길이 × 1032(deflate 최대 압축비)가 ICC 상한(4 MiB)을 넘으면 풀어 보지 않고 그 청크를 건너뛴다(복사 없이 `Spliced` 읽기 도구). 수정 목록의 "압축 1 MiB 초과"는 200 KB가 200 MiB로 풀리는 폭탄을 못 잡아 더 엄격히 했다: 압축 4 KiB 초과 프로파일은 무시되고 sRGB로 열린다(일반 sRGB·P3·AdobeRGB는 3 KB 이하라 유지). iCCP가 둘이면 손상. JPEG·WebP의 ICC·EXIF는 원본 바이트라 증폭이 없고 최대 파일 크기(예약된 파일 바이트)만큼 한 번 더 복사될 수 있어 그대로 둔다. (2) 예약: 파일 바이트를 읽는 동안만 파일 몫을 쥐고, probe 뒤 변환 몫(+프로그레시브 JPEG·WebP 25%)을 같은 예약에 이어 붙인다. 지금 못 이으면 쥔 예약을 풀고 한 몫을 한 번에 기다린다(대기 중 이미 읽은 바이트는 예약 밖에 있다, 작업자 수×파일 크기까지). 합이 한도를 넘으면 기다리지 않고 메모리 부족. (3) 방향키는 기본으로 보기 이동(`view.pan_*`)에 묶었다. M2의 이전·다음과 겹치면 M2에서 이전·다음을 Shift+방향키 등으로 옮기거나 이동에 보조키를 둔다. (4) 시스템 로캘 조회가 실패하거나 비면 한국어(이전: 영어). (5) UI 스레드 패닉은 `catch_unwind`로 잡아 stderr 안내 후 종료 코드 101. Windows release는 콘솔이 없어 안내가 안 보인다(대화상자는 M10). macOS에서 이벤트 루프를 지나는 풀림이 abort가 되는지는 실기기 확인 필요 | 낮음 |
| D-36 | PNG iCCP 4 KiB 초과 프로파일 무시(D-35 (1))의 후속 | 잠정 채택 | 압축 길이로만 판정해 카메라·CMYK 변환용 같은 큰 프로파일이 조용히 무시된다. M1은 색 관리가 없어 무해하다. **M11(색 관리) 전에 한도 있는 해제(`fdeflate` bounded, 풀린 크기 ≤ ICC 상한)로 재설계한다.** 참고: png 0.18은 iCCP 풀림을 `max_alloc`으로 조용히 끊으므로 이 건너뛰기가 없어도 폭탄 비용은 `max_alloc`(512 MiB)까지로 묶인다. 건너뛰기는 그 낭비(시간·메모리)를 없앤다 | 낮음 |
| D-37 | M2a 코어 해석·`trash` 판정 | 잠정 채택(**사용자 검토 대상**) | (1) 방향키 충돌: 방향키는 패닝과 이전·다음에 함께 묶이고(`Keymap`이 한 키에 명령 여럿을 허용), 표 순서상 `enabled`가 참인 첫 명령이 실행된다. 패닝은 그 축으로 이미지가 창보다 크게 보일 때만 켜지므로 맞춤 상태의 좌우는 이전·다음이고 확대하면 패닝이다. D-35 (3)이 말한 "Shift+방향키로 옮기기" 대신 이 규칙을 택했고, 10장 단위는 Shift+방향·Shift+PageUp/Down이다. (2) 캐시는 `Viewer`가 갖고(서비스와 같은 `MemoryBudget`), `Demand`에서는 이미 보여 주는 것·캐시에 있는 것을 뺀다(서비스가 끝난 것으로 기억하지 않게). 캐시가 거절하거나 실패한 소스는 방문할 때 새 세대로 다시 디코드시킨다(영구 "여는 중" 방지). (3) 삭제: `Trasher`는 코어 트레잇이고 구현은 UI 크레이트(`trash` 5.x, 판정은 tech-candidates 6절). 확인창을 띄울 때 `symlink_metadata`로 경로·크기·mtime을 고정하고 실행 직전 다시 확인한다(링크·폴더는 삭제 불가). 휴지통 구현이 없으면 삭제 명령은 꺼진다. 실패해도 영구 삭제 코드는 없다. (4) 키 배치는 자체 설계(경쟁 앱 표 아님): 이전 ←·PgUp, 다음 →·PgDn, 처음 Home, 끝 End, 10장 Shift+←→·PgUp/Dn, 정렬 Alt+1·2·3·0, 하위 폴더 S, 삭제 Del·Backspace, 전체 화면 F11·F, 새 창 Cmd/Ctrl+N, 위치 표시 Cmd/Ctrl+Shift+R. (5) 정렬: 날짜·크기 동률은 방향과 상관없이 이름 오름차순, 이름 내림차순은 오름차순의 정확한 역, mtime을 모르는 파일은 가장 오래된 것. (6) 순회 상한 200,000은 파일·폴더·그 밖 모든 디렉터리 항목 수로 센다(작업량 상한). 끌어 놓은 경로는 사용자가 고른 것이라 링크를 따라간다. (7) 제어 채널은 이동 명령(`nav.*`)만 더 허용한다(S1 "이동"). 정렬·전체 화면·삭제·놓기·새 창은 불허. (8) `trash` 5.4.0은 2026-11-17 릴리스(하루 전)이고 저장소 소유자가 ArturKovacs → Byron으로 바뀌었다(crates.io `repository`는 옛 주소). build.rs·C 없음, 라이선스·취약점 통과. `Cargo.lock`으로 고정하고 올릴 때 변경점을 본다. macOS는 `NsFileManager` 방식을 쓴다(기본 Finder 방식은 `osascript` 실행). 쓰기 싫으면 `Trasher`만 다른 구현으로 바꾸면 된다 | 낮음 |
| D-28 | 라이선스 자동 검사 | 잠정 채택 | M4 첫 코덱 의존성과 함께 cargo-deny 도입(GPL·LGPL·AGPL 차단) | 낮음 |
| D-38 | M2b UI 해석·`trash` 추가 | 잠정 채택(**사용자 검토 대상**) | (1) `trash = "=5.4.0"`을 UI 크레이트에만 추가(코어 그래프에 없음, `layers` 통과). 새로 들어온 전이 의존성은 jiff·jiff-core·jiff-static 1.0.1(Unlicense OR MIT, BurntSushi, build.rs 없음, jiff-static은 proc-macro)과 urlencoding 2.1.3(MIT)이며 `cargo deny` 통과. macOS는 `NsFileManager`(프로세스 안 호출). 이 Mac에서 실제 휴지통 호출을 한 번 확인(`cargo test -p tailview-ui -- --ignored real_trash`, 사용자 휴지통에 작은 파일 하나가 남는다). (2) 삭제 확인은 egui `Modal`: Enter=삭제, Esc=취소(둘 다 코어 `Keymap` 명령), 버튼과 바깥 클릭으로도 같은 명령, 처음 뜰 때 "삭제" 버튼에 초점(Enter와 일치), 닫히면 초점을 캔버스로 돌려준다. 그리기는 한 프레임에 끝나므로 UI 스레드를 막지 않는다(모달 뒤에서도 디코드·스캔 결과가 계속 반영됨). (3) 놓기: 파일 하나(일반)는 `open_path`(폴더면 첫 이미지, 폴더 목록은 스캔), 여럿이거나 Shift면 작업 스레드에서 `entries_from_paths` 후 `Command::Drop`(새 목록 또는 추가). Shift 판정은 egui `modifiers.shift`이며 드래그 중 OS가 보조키를 알려 주는지는 실기기 확인. 폴더를 Shift+놓기 해도 추가되지 않고(파일만), 이미지가 하나도 없으면 아무 일도 없다(피드백 없음: 후속 후보). (4) 폴더 스캔·놓기 준비는 `tailview-scan`·`tailview-drop` 스레드, 새 스캔·새 목록·닫기·종료 때 `CancelToken`으로 취소. 스캔 실패는 알림 `ScanFailed`, 다른 프로그램 실행 실패는 `LaunchFailed`(`MsgKey` 추가, 영구 삭제 대체 없음). (5) 새 이미지를 렌더러에 넘길 때 `reserve_gpu`로 텍스처 바이트를 `Kind::Gpu`에 잡고 텍스처와 같은 수명으로 쥔다(닫으면 0). 못 잡으면 열기 실패(메모리 부족). (6) 파일 관리자: macOS `/usr/bin/open -R <경로>`, Windows `%SystemRoot%\explorer.exe /select, <경로>`(경로는 별도 인자), 새 창은 `current_exe` + 코어 `new_window_args`. 모두 셸 없이 절대 경로 실행 파일, 경로가 `-`로 시작하면 `./`. Windows 쪽은 이 Mac에서 컴파일만 확인. (7) 화면: 이미지 위 왼쪽 아래 상태 줄(파일 이름·"3 / 120"·정렬 방식, 전체 화면에서 커서가 숨으면 같이 숨김), 창 제목은 "<파일 이름> - 꼬리뷰 <버전>". 이전·다음 키는 누르고 있으면 반복(`REPEATABLE`). (8) 벤치 `--bench-flip`: 지연 = 명령을 낸 순간 → 그 새 이미지를 그린 렌더 패스(`ImageCallback::paint`, 창이 안 그려지면 캡처 렌더 강제·횟수 보고). 연속 repaint 상태라 60 Hz에서는 한 프레임(≈16 ms)에 양자화되고 화면 제시 대기는 빠진다. 같은 JSON에 "UI 준비"(명령 → 렌더러에 넘기기로 한 때)를 따로 내 vsync 몫과 구분한다. (9) 제어 채널 `state`에 읽기 전용 필드(file·position·sort·title·notice)를 더했고 허용 명령 목록은 그대로(삭제·전체 화면·정렬·새 창·위치 표시·놓기 원격 불가). (10) 알려진 이월: 파일 열기 대화상자(`rfd`)는 여전히 UI 스레드에서 블로킹 호출이다(M1 구조 그대로) | 낮음 |
| D-39 | M2 2회차: P6 24 MP 미달(원인·추천 조치), 해석 변경, 이월 | 잠정 채택(**사용자 판단 대상**) | (1) **P6 24 MP 연속 넘김은 여전히 미달**이다. 수정 후(performance.md "M2 수정 2회차 재측정", 부하 3.5~8.5): 프리페치 끔 최대 RSS 중앙값 1893·최대 1966 MiB, 켬 1822·1883 MiB(목표 ≤ 1324), peak footprint 1.9~2.0 GiB. 수정 전 기록(1383~1537, 평가자 1456~1760)보다 낮아지지 않았다. 앱 예산이 센 최대 합계는 581~682 MiB로 상한 안이라 **예약 누수가 아니고 예산 밖 메모리**다. `vmmap`: GPU(`IOAccelerator`) 28.6 MiB로 작고 `Malloc Large (empty)` 상주 684 MiB(+압축 427 MiB) = 해제했지만 macOS 할당자가 쥔 큰 블록이 주원인 후보(확정 못 함: 할당자 캐시를 끄는 안전한 수단이 없어 대조 실험 불가). **추천 조치(사용자 선택):** (a) M10 `tailview-platform`(D-26, unsafe 허용 단일 크레이트)에서 디코드 한 건이 끝날 때 `malloc_zone_pressure_relief` 호출, (b) 디코드 큰 버퍼(원본 RGB·축소본)를 작업자별로 재사용하는 풀(M3 `TileGrid`와 함께), (c) JPEG DCT 축소 디코드(1/2~1/8)를 지원하는 디코더 검토(새 의존성이라 `codec-license-analyst` 판정 필요, 원본 RGB 72 MB 자체가 사라짐), (d) 목표 식 조정: "캐시 + 진행 중 + 300 MiB + 할당자 보유분(24 MP 연속 넘김 macOS 약 700 MiB)"으로 정직하게 고치고 지표는 peak footprint 병기. 내 추천은 (d)를 지금 채택하고 (a)·(b)를 M3 전에 시험. (2) D-33 (1) 갱신: `Level::Screen` 한 변 = `min(장치 한도, 6144, max(2048, 뷰포트 물리 픽셀 긴 변 × 1.5))`. 24 MP가 이 창에서 3840×2560(39 MiB)로 열려 P3 24 MP 적중이 p95 51 → 16.5 ms로 좋아졌다. 대가: 창을 크게 키우면(1.5배 넘게) 흐려지고 한 번 디코드된 이웃은 다시 디코드하지 않는다(100% 보기는 M3 `TileGrid`/`Level::Full`). (3) 진행 중 예약은 결과가 소비될 때까지 `Outcome.hold`가 쥔다: 결과를 안 가져가면(UI가 안 그림) 다음 디코드가 그만큼 기다린다(소비자는 매 프레임 `poll`). 파일은 앞 64 KiB만 예약 없이 읽어 `probe`한 뒤 `파일 + 변환`을 한 번에 예약하고 나머지를 읽는다(머리가 64 KiB를 넘는 파일은 전체 예약 → 읽기 → 재판단, 예약을 기다리며 쥔 바이트 없음). (4) 삭제 재확인은 Unix에서 (dev, ino, ctime)까지 비교한다. **Windows 파일 ID(`GetFileInformationByHandle`)는 std 안정판에 없어 M10 `tailview-platform` 크레이트로 이월**한다(그때까지 Windows는 경로·크기·mtime만). (5) 삭제 직후 도착한 낡은 스캔은 "마지막 스캔 요청 뒤 삭제한 경로"로 거른다. 목록은 200,000개(S4)가 상한이고 놓기·병합이 넘으면 `Notice::ListTruncated`. (6) Windows 탐색기는 `explorer.exe /select,"<경로>"` 한 덩어리를 `raw_arg`로 넘긴다(쉼표 경로 대응, `"` 든 경로는 거부). 이 Mac에서는 컴파일·인자 시험만 **[M3 2차 갱신 2026-11-18]** 새 코드에서 다시 쟀지만 **P6 24 MP 연속 넘김은 여전히 미달**이다: 프리페치 끔 RSS 중앙값 1883·최대 1975 MiB, 켬 1901·1916 MiB(목표 ≤ 1324), peak footprint 1991~2060 MiB, 앱 예산 최대 합계 581~682 MiB(상한 안, 예산 밖 메모리). TileGrid·애니메이션·보기 옵션으로 달라진 점은 없다(M2 2회차와 같은 수준). 조치 (a)~(d)는 사용자 선택 대기 그대로이고 내 추천도 (d)(목표 식에 할당자 보유분을 정직하게 넣기)이다. 같은 측정에서 24 MP를 **연 뒤** RSS가 401 → 674 MiB로 늘어난 것은 원인 미조사로 남겼다(performance.md "M3 2차 재측정"). | 낮음 |
| D-40 | M3 TileGrid·Full 상한(D-33 (1)·(2) 대체) | 잠정 채택(**사용자 검토 대상**) | (1) 6144 상한 폐지: `Level::Screen` 한 변 = `max(2048, 뷰포트 물리 긴 변 × 1.5)`(≤ 16384), 장치 텍스처 한도에 묶이지 않는다. 렌더러가 이미지를 한 변 2048(장치 한도 − 2 이하) 타일로 올리고 화면에 보이는 타일만 올린다(GPU에 남는 타일 ≤ 8, 안 보이는 것부터 내보냄). 여러 타일이면 사방 1칸을 덧대 보간이 타일 경계에서도 한 장짜리와 같다(GPU 시험: 1:1 픽셀 정확 일치, 배율 ±2). (2) `Level::Full`은 현재 이미지를 **100% 이상 확대하고 열린 것이 줄인 것일 때만** 요구한다(`needs_full_detail`). 한 장 상한 `max_full_bytes`(기본 512 MiB, 앱은 캐시 상한의 3/4 = 384 MiB로 낮춤)가 S2의 256 MiB 한 장 상한과 별개로 Full에만 적용된다 — **S2 한 장 상한의 의도적 예외**(1 GiB 절대 상한은 그대로). 이유: 100 MP(400 MB)를 흐리지 않게 보려면 한 장이 256 MiB를 넘어야 한다. 8비트 RGB를 줄이지 않고 열 때(≥ 16 MP)는 RGBA 버퍼 안에서 제자리로 늘려 진행 중 예약이 700 MB가 아니라 400 MB다. Full이 오면 축소본을 놓아 예산을 돌려주고(둘을 함께 두면 100 MP급은 예산 초과), 배율이 100% 밑이면 Full을 놓고 축소본을 다시 요구한다. Full을 못 열면(상한·예산·GPU 예약·디코드 실패) 오류 배너 없이 축소본을 유지한다. Full의 GPU 예약 = min(텍스처, 타일 8장 ≈ 129 MiB). (3) 실측(release+control, 기본 설정, M4): 100 MP JPEG 100% → Full 0.71 s, RSS 820 MiB. 100 MP(381.5 MiB) + GPU 129 MiB = 약 510 MiB로 캐시 512 MiB에 **간신히** 든다. 한 변이 이보다 큰 이미지(예 108 MP)는 Full이 상한을 넘어 축소본으로 남는다(흐림). **추천 후속(사용자 선택):** 보이는 영역만 창(window) 디코드해 Full 크기를 상한 안에 두는 방식(JPEG는 전체를 풀어 잘라야 해서 이동 때마다 약 1 s) 또는 캐시 기본값 상향. (4) 애니메이션 Full은 없다(캔버스 ≤ 64 MP, 축소 안 함) | 낮음(상한 값)·중간(창 디코드) |
| D-41 | M3 애니메이션·설정·도움말 해석 | 잠정 채택(**사용자 검토 대상**) | (1) 애니메이션: image 0.25 GIF/APNG/WebP 프레임 디코더를 스트리밍으로 쓴다(새 의존성 없음). 머리 훑기(`animation/scan.rs`)가 프레임 수·지연·반복·캔버스를 읽어 상한(프레임 ≤ 10,000, 캔버스 ≤ 64 MP = 8192², 프레임 > 캔버스 거부, 지연 ≤ 10 ms → 100 ms)을 디코드 전에 검사한다. 보는 동안만 전용 스레드(스택 16 MiB)가 앞에서부터 풀어 링(≤ 8개, ≤ 캐시/4)에 둔다. 뒤로 가거나 링 밖으로 건너뛰면 처음부터 다시 풀고, 한 번의 따라잡기 디코드 시간이 10초를 넘으면 `Timeout`으로 끝낸다(가짜 시계로 시험). 캐시에는 파일 바이트 + 포스터만 센다. 보는 동안 (링 + 디코더 캔버스 3장) × 프레임 바이트를 `MemoryBudget`에서 잡고 못 잡으면 링 1개, 그래도 안 되면 정지 화면(0번 프레임, 재생 명령 꺼짐). GIF에 반복 확장이 없으면 한 번만 재생한다(브라우저 관례). 프레임 이동 명령은 재생을 멈추고 끝에서 처음으로 돌아간다. 키: Space 재생·정지, `.` `,` 다음·이전 프레임, `[` `]` 처음·끝 프레임(전부 원격 불가). (2) 알려진 의존성 결함: image 0.25.10의 APNG 합성은 "배경으로 처분된 프레임 바로 뒤의 이전 처분"이 명세와 다르다(`#[ignore]` 시험으로 기록, GIF·WebP는 정확). WebP 배경 처분은 `set_background_color`를 불러야 지워져서 투명으로 지정했다. (3) 렌더러 잔상 수정: 그릴 픽셀이 없으면 직전 이미지 텍스처를 비우고, GPU 예약은 애니메이션도 캔버스 × 4를 잡는다(이전엔 0). (4) 설정: 자체 `키 = 값` 파일(`settings.txt`, macOS `~/Library/Application Support/tailview`, Windows `%APPDATA%\tailview`, 그 밖 `XDG_CONFIG_HOME`/`~/.config`; 환경변수가 없거나 상대 경로면 저장 안 함). 원자적 쓰기(임시 → `sync_all` → rename), 손상·버전 불일치·잘못된 값 기본값, 상한 깎기. 저장 항목: 언어(없으면 OS), 다크 모드·배경색, 확대 방식, 캐시·버퍼·픽셀 상한, 정렬, 최근 폴더(끄는 옵션, 끄면 기록·저장·읽기 모두 버림), 폴더별 마지막 본 이미지, 창 크기. 비 UTF-8·줄바꿈·탭 든 경로는 저장하지 않는다(S3·S10), 저장 오류 문구에 경로 없음. 변경 1.5초 뒤와 종료 때 저장. **UI가 없어 파일로만 바꾸는 항목:** 언어·다크 모드·배경색·확대 방식·기록 끄기(보기 옵션 #D6·#C는 2차). 확대 방식을 사용자가 고른 것으로 따라가게 하지 않은 것은 M1 계약(새 이미지는 기본 방식으로 시작) 때문. 폴더를 열면 마지막 본 파일을 복원하고(없어졌으면 첫 이미지), 처음 화면에 최근 폴더 5개를 버튼으로 낸다. (5) 도움말: `COMMANDS` 표의 모든 행(48개)을 표 순서로 그대로 보인다(`help_rows`), F1·?로 열고 Esc·F1·?·버튼으로 닫는다. 도움말 행을 표 맨 앞에 둬서 열려 있으면 Esc가 먼저 도움말을 닫는다. 열려 있는 동안 다른 명령은 무시된다(끝내기 제외) | 낮음 |
| D-42 | M3 패키징(macOS .app·아이콘·Windows exe 아이콘) | 잠정 채택(**사용자 확인 대기: 번들 식별자**) | (1) **`CFBundleIdentifier` = `kr.tailview.app`은 임시값**이다(역도메인 규칙상 `kr.tailview`을 소유한 도메인이 있어야 하고, 나중에 바꾸면 설정 위치·키체인·파일 연결이 갈라진다 — 사용자가 도메인·식별자를 정해 달라). (2) 번들 폴더 이름은 파일 시스템 안전을 위해 `tailview.app`, 표시 이름 `CFBundleDisplayName` = "꼬리뷰", `CFBundleName` = tailview, 버전은 워크스페이스 `Cargo.toml`에서. (3) **일부러 뺀 Info.plist 키(M15):** 최소 시스템 버전(`LSMinimumSystemVersion`), `NSHighResolutionCapable`, 이미지 문서 유형·UTI. 특히 `NSHighResolutionCapable` 없이 Retina에서 흐리게 보일 수 있다(실기기 M3P-03, 흐리면 M15 전에 앞당김). (4) 서명은 ad-hoc(`codesign --force --sign -`): 공증·Developer ID 없음 → 다른 Mac에서 처음 실행 때 Gatekeeper 경고(우클릭 → 열기). (5) `scripts/package-macos.sh`는 `control` 기능 없는 release를 만들고 `scripts/check-package-macos.sh`가 구조(Info.plist 키·`.icns` 형식·실행 파일·arm64·서명·바이너리에 `tailview-control` 문자열 없음)를 검사한다. (6) 아이콘: `scripts/make-icons.sh`(sips+iconutil)가 `assets/icon-1024.png`에서 `.icns`·`.ico`(`scripts/make_ico.py`가 PNG-in-ICO로 조립, 새 의존성 없음)·`icon-256.png`(창 아이콘 `with_icon`)를 만든다. **원본이 알파 없는 정사각형이라 둥근 모서리 마스크가 없다**(Dock 모양 실기기 M3P-02). (7) Windows exe 아이콘: `winresource` 0.1.34(MIT, 판정은 tech-candidates 6절)를 UI 크레이트 `[target.'cfg(windows)'.build-dependencies]`로, `build.rs`는 Windows 호스트 빌드에서만 `assets/icon.ico`를 박고 실패해도 경고만 낸다. 이 Mac의 `cargo check --target x86_64-pc-windows-msvc`는 build.rs의 Windows 분기를 실행하지 않는다(그 분기는 따로 떼어 형식 검사만 통과) → Windows 실기기 M3P-04. (8) Apple Silicon: 이 Mac이 aarch64라 `file`이 `Mach-O 64-bit executable arm64`(#N7 확인) | 낮음 |
| D-43 | M3 2차 보기 옵션·접근성·벤치 설정 격리 해석 | 잠정 채택(**사용자 검토 대상**) | (1) 전부 `ViewOptions`(코어, 설정 파일과 오가는 값)와 새 명령 27개, 모두 **원격 불가**·키 있음·도움말 자동 반영. (2) **#C2** "확대 배율 고정"은 "창에 맞춘 배율을 사용자가 못 바꾸는 고정 배율"이 아니라 "`Fit`이 작은 그림도 늘려 꽉 채우되 창 크기를 따라 그때그때 맞춘 값"으로 읽었다(`E`). (3) **#C3** 단계 확대 `Alt+=`/`Alt+-`(2·5·10·25·33·50·66·75·100·150·200·300·400·600·800·1200·1600·2400·3200%), 1% 미세 `Alt+↑/↓`, "꽉 차게" 배율(작은 그림도 늘려 창에 들어가는 값)을 지나치면 거기서 멈춘다: 키는 한 번, 휠은 같은 방향으로 1.2배가 쌓일 때까지(`pause_at_fit`, 설정 파일로 끈다). 단계·1% 확대는 멈춤 없음. (4) **#C4** `center_large`(기본 켬, `C`): 끄면 열 때·보기 모드를 바꿀 때 큰 그림이 왼쪽 위에서 시작, 창보다 작은 축은 가운데. (5) **#C7** 9방향 이동은 자판 모양 `Alt+Q W E / A S D / Z X C`(창보다 작은 그림도 그 가장자리·모서리에 붙는다). 스페이스: 재생 중인 애니메이션이면 재생·정지, 아니면 창 높이 90% 아래로 스크롤하고 **끝이면 다음 사진**(`Shift+Space` 반대, M2 방향키 규칙을 따름). 길게 누르면 스크롤은 반복하되 끝에 닿아도 다음 사진으로 줄줄이 넘어가지 않는다(처음 누를 때만). **이 키 배치는 M2 때 Space가 비어 있었던 것을 쓴 것이라 사용자 확인 필요.** (6) **#C8** 휠 확대 속도 25·50·75·100·150·200·300·400%(`Alt+,`/`Alt+.`), OS 설정은 읽지 않는다. (7) **#D2** 테두리 숨기기 `Cmd/Ctrl+B`는 세션 값이라 저장하지 않는다(복구 불가 상태로 시작하지 않게). **#D3** `W`: 창 안쪽을 지금 배율(맞춤류는 100%)의 그림 크기로, 160~16384 안, 화면 크기를 알면 92% 안으로. (8) **#D4** 줌 컨트롤(`Z`, 오른쪽 아래 [−] 배율 [+])과 스크롤바(`Alt+B`, 읽기 전용 위치 막대). (9) **#D5** 제목줄에 "이름 (너비×높이, 파일 크기) - 꼬리뷰 버전"이 **기본으로 붙는다**(`I`로 끔; M2 제목 시험·평가자 기대 문자열이 바뀐다). 너비·높이는 EXIF 방향 적용 후 원본 크기. (10) **#D6** 다크 모드 `D`(egui 테마 포함), 배경 `B`(테마 기본 → 검정 → 회색 → 흰색 순환), 투명 격자 `G`(그림 자리 뒤에 항상 칠하고 불투명 그림은 덮는다; 색은 설정 `checker_light`·`checker_dark`로만). (11) 설정 키 10개 추가(버전 1 그대로, 없거나 틀리면 항목별 기본값). (12) **접근성 점검에서 고친 것:** 포커스 링을 흰·검정 이중 링으로, 그림 영역에 AccessKit 이름, 도움말 목록 키보드 스크롤(결과는 `design/accessibility.md`). (13) **벤치가 사용자 설정을 읽고 쓰던 결함(M3 1차에서 생김):** 폴더를 열면 마지막 본 파일을 복원하는 기능 때문에 `--bench-flip`이 두 번째 실행부터 끝 근처에서 시작해 `end_of_folder`로 중단했고, 벤치 폴더가 **사용자의 `settings.txt`(최근 폴더·마지막 본 이미지)에 남았다**. 벤치 실행(`--bench-*`)은 이제 설정을 읽지도 쓰지도 않는다(`Args::is_bench`, 시험 있음). 이미 남은 기록(`target/bench-fixtures/...` 3~4줄)은 사용자 파일이라 지우지 않았다 | 낮음 |
| D-44 | M3 수정 2회차: 설정 읽기 실패 처리·저장 재시도·실행 격리 | 잠정 채택(**사용자 검토 대상**) | (1) 설정 읽기를 "없음 / 쓸 수 없음 / 정상"으로 가른다(`load_session`). 쓸 수 없음 = 권한·I/O 오류, 비 UTF-8, 64 KiB 초과, 버전 없음·불일치. 처음 실행(파일 없음)은 정상이다. 쓸 수 없는 원본은 첫 저장 전에 `settings.txt.bak`으로 옮기고, **`.bak`이 이미 있거나 옮기지 못하면 덮어쓰지 않고 그 세션의 저장을 끈다**(옛 백업도 지키려고 일부러 덮어쓰지 않는다: 한 번 망가진 뒤 `.bak`을 치우기 전까지는 설정이 안 저장된다. 사용자가 `.bak`을 지우거나 옮기면 풀린다). 항목별로 복구되는 손상(잘못된 값 등)은 정상으로 보고 저장해도 된다. (2) 쓰기 텍스트도 64 KiB(`MAX_TEXT_BYTES`)를 지킨다: 설정 값은 줄이지 않고 최근 폴더 → 마지막 본 파일 순으로 오래된 것부터 뺀다. (3) 새 창(별도 프로세스) 사이 덮어쓰기: 저장 직전에 파일을 다시 읽어, 읽은 뒤 바뀐 필드를 우리가 안 바꿨다면 가져온다(`save_merged`, 목록은 안 바꿨으면 남의 것·바꿨으면 우리 것 뒤에 합침). 합친 결과는 파일에만 쓰고 화면 상태는 안 바꾼다. 같은 순간의 동시 저장은 마지막이 이기는 최소 구현이다(파일 잠금 없음). 저장 직전 파일이 쓸 수 없는 상태가 됐으면 `.bak`을 만들고 쓰며 못 만들면 저장하지 않는다. (4) 저장이 실패하면 `save_delay` 뒤에 다시 시도하고 연속 실패마다 간격을 두 배로(상한 60초) 늘린다. 알림 배너(`Notice::SettingsSaveFailed`, ko·en, 경로 없음)는 연속 실패에 한 번만이며 종료 때는 간격과 상관없이 한 번 시도한다. (5) 격리: `--control` 실행은 사용자 설정 폴더를 읽지도 쓰지도 않고 `TAILVIEW_SETTINGS_DIR`(절대 경로)이 있으면 그 폴더만 쓴다(없으면 기본값·저장 없음). `--bench-*`는 이 변수가 있어도 설정을 쓰지 않는다(같은 폴더를 반복 실행하므로 마지막 본 이미지 복원이 넘김 횟수를 깎는다). 변수는 일반 실행에도 먹는다(설정 폴더 지정). `scripts/shot.sh`·`shots-flow.sh`·`bench-*.sh`는 `target/settings-XXXXXX`를 만들어 이 변수로 준다(스크립트는 지우지 않는다: `target/` 아래라 `cargo clean`이 치운다). 배선은 `cli::session_settings`라 가짜 HOME으로 시험한다(진짜 홈은 건드리지 않는다). (6) 애니메이션 작업 예약은 작업 스레드가 쥐고 디코더·링을 놓은 뒤에 돌려준다. **대가:** 보던 애니메이션을 떠난 직후 큰 애니메이션을 열면 앞의 스레드가 디코드 한 건을 끝낼 때까지(수십~수백 ms) 예산이 모자라 정지 화면으로 열릴 수 있다(재시도 없음; 다시 열면 된다). (7) GPU 예약은 `min(격자 칸 수, max(8, 화면에 동시에 걸칠 수 있는 칸 수))`로 잡고, 창이 커져 더 필요해지면 늘린다(못 늘리면 그대로 그린다). (8) 느린 디코드의 재생이 영구 실패하지 않게, 보는 프레임이 링에 들어올 때마다 따라잡기 시간(10초)을 새로 센다. 프레임 하나가 한도보다 오래 걸리거나 보는 프레임에 닿지 못하는 따라잡기는 그대로 `Timeout`이다. (9) **#D2 컨트롤 바 자동 숨김은 구현하지 않고 M15로 이월**한다(진행 표 6b·milestones M3 행을 정정). (10) GPU 시험은 어댑터가 없으면 건너뛴다(CI 헤드리스 호환). `TAILVIEW_REQUIRE_GPU=1`이면 어댑터가 없을 때 실패하고, `verify.sh`는 이 변수를 설정하지 않으며 건너뛴 시험 수를 출력한다 | 낮음 |
| D-45 | FIX-1 기준선 verify 복구 | 잠정 채택 | (1) `verify.sh` PATH에 `$HOME/.cargo/bin` 추가(cargo-deny가 거기 있는데 못 찾아 deny 단계 실패). (2) RUSTSEC-2026-0592(`url` 2.5.8 `origin()` 스택 오버플로, 전이 의존: egui-winit→webbrowser)로 deny 실패 → `cargo update -p url --precise 2.5.9`(+form_urlencoded 1.2.3). 우리 코드는 `Url::origin()`을 부르지 않는다. 같은 크레이트(servo/rust-url)의 패치 버전이라 라이선스 변동 없음 | 낮음 |
| D-46 | M4a 압축 의존성 | 잠정 채택 | zip =9.8.2(고정, `unstable::read::ZipIterable` 사용)·sevenz-rust2 0.25.0·tar 0.4.46·flate2 1.1.11·lzma-rust2 0.25.0·ruzstd 0.9.1·encoding_rs 0.8.44. 기본 기능의 C·bzip2·ppmd·aes를 모두 끄고 순수 Rust 코덱만. 원 출처 `Cargo.toml`·LICENSE를 직접 열어 확인(tech-candidates 6절 M4a표) | 낮음 |
| D-47 | M4a 압축 읽기 해석 | 잠정 채택(**사용자 검토 대상**) | 매직 바이트 판별(확장자는 힌트), 이미지·1단계 중첩 압축만 목록에, 위험한 이름은 목록에서 제외, 중복 이름은 모두 유지, 암호 항목은 목록에 두고 열면 "암호 걸림", `SourceId`에 `inner`(중첩)·원 바이트·표 위치, 이름 부호는 전역 하나(`name_encoding`, 키 `k`), 압축 안 프리페치 ±2·합계 256 MiB. 자세히 D-47 절 | 낮음 |
| D-48 | M4a 솔리드·압축 tar 이어 풀기 | 잠정 채택(**사용자 검토 대상**) | 백그라운드 순차 풀기 하나가 대상을 즉시 내주고 뒤쪽을 캐시(압축당 64 MiB(D-51로 96에서 낮춤), 최대 4개 기억, `MemoryBudget` 밖)에 쌓으며 쉬었다 이어 푼다. 측정: 솔리드 7z 첫 쪽 947 → 19 ms, 200쪽 5.4 s → 2.6 s. 위험: 예산 밖 메모리 | 중간 |
| D-49 | verify.sh nocontrol 검사 조정 | 잠정 채택 | zip이 getrandom 0.4를 코어 전이 의존으로 끌어와 "그래프에 getrandom 0.4 없음" 검사가 깨졌다. UI 크레이트의 **직접** 의존만 검사하도록 바꾼다(serde_json은 그래프 전체 그대로, 바이너리 문자열 검사 그대로) | 낮음 |
| D-50 | M4a 알려진 한계 | 잠정 채택 | 압축 tar(gz·xz·zst)는 목록 만들기가 스트림 전체를 풀어야 해 크면 느리다(100 MB tar.gz 목록 208 ms, 열기→첫 쪽 351 ms: P7 목표 밖 형식). 풀림량 2 GiB·시간 10초가 먼저 걸린다. 점진 목록은 M4b·M16 이월 | 낮음 |
| D-51 | M4a 수정 2회차 정정·결정 | 잠정 채택(**사용자 검토 대상**) | (1) 압축률 분모를 헤더 선언값에서 실제 읽은 입력 바이트로(zip·7z), (2) tar 확장 머리글 64 KiB 상한(머리글 걷기를 직접 구현, `tar::Archive`는 쓰지 않음), (3) 7z 헤더·헤더 사전 상한 16 MiB(최악 항목 객체 ≈ 1.5 GiB는 **남는 위험**), (4) 솔리드 캐시 한도 준수·압축당 64 MiB(합계 256 MiB), (5) 이름 바이트 합계 16 MiB·부호 판정 표본·`relabel_entries` 선형, (6) `read_declared` 용량 ≤ 선언, (7) UI 해석 스레드 `catch_unwind`·취소·하나만, (8) 솔리드 스레드 스택 16 MiB, xz 사전 초과는 `ArchiveBomb`. 자세히 D-51 절 | 낮음 |
| D-52 | M4a 수정 2회차에서 건너뛴 것(이월) | 잠정 채택 | LOW 6건(파일 재열기·캐시 키 지문·`optimization` 기능·`aes256`·제로폭 문자·솔리드 바깥 합계)과 7z 최소 파서(HIGH-3의 완전한 해결)를 이월한다. 근거는 D-52 절 | 낮음 |
| D-30 | M1a 코어 해석 | 잠정 채택 | (1) 상한 S2를 둘로 읽는다: 캐시에 남는 결과 한 장 ≤ min(256 MiB, 예산/2), 디코드 중 원본+변환 버퍼 합 ≤ 512 MiB. 그래서 100 MP JPEG는 `Screen`으로 열리고(원본 RGB 300 MB), 256 MP 근처는 거부(메모리 부족). (2) `Fit`은 큰 이미지만 줄이고 작은 이미지는 100%, 폭/높이 맞춤은 확대도 한다. (3) `Full` 요청이 상한을 넘으면 `Screen`으로 내려가고 결과 `level`이 알린다. (4) 캐시 축출은 `Full` 먼저, 그다음 LRU(M2에서 현재 위치 거리 기준으로). (5) `Collection`·`FolderCollection`·`Entry`는 M2, 폴더 인자는 `find_first_image`로 첫 이미지 하나. (6) 제어 채널 소켓·토큰·줄 검사는 JSON 의존성(serde_json)이 허용 목록에 없어 M1b로. 코어에는 허용 목록(`remote_command`)만 | 낮음 |
| D-31 | cargo-deny 예외 | 잠정 채택(**사용자 검토 대상**) | 허용 목록(MIT·Apache-2.0·BSD-2·BSD-3·ISC·Zlib·Unicode-3.0) 밖 라이선스는 전부 eframe 경유(UI 크레이트): `epaint_default_fonts`(OFL-1.1·Ubuntu-font-1.0, 글꼴 데이터), `clipboard-win`·`error-code`(BSL-1.0, Windows 전용). 이 3개 크레이트에만 `deny.toml` `exceptions`로 허용. 코어 그래프에는 없다. 배포 때 글꼴 라이선스 고지 필요. unmaintained 경고 4건(ttf-parser·zvariant·zvariant_derive·zbus_names)은 eframe 전이 의존성이라 ID와 근거로 `ignore`. eframe을 올릴 때 재확인. 거부하려면 해당 기능을 끄거나(`default_fonts`) 대체 | 낮음 |

## D-01 앱 이름 — 확정(사용자, 2026-11-18)

- 한국어 **꼬리뷰**, 영어·식별자 **tailview**. 바이너리 `tailview`, 크레이트 `tailview-core`(`crates/core`)·`tailview-ui`(`crates/ui-egui`, 폴더 이름은 그대로).
- 스킬 이름 `imageviewer-orchestrator`와 폴더 이름 `ImageViewerApp`은 바꾸지 않는다(사용자 허용).
- 옛 후보(봄·한장·펼침)는 폐기. 상표·도메인 충돌은 확인하지 않았다(배포 전 확인 필요).

## D-02 GUI 스택

- 선택지: (a) eframe 기본 기능 (b) 기능 직접 나열(`wgpu`, `accesskit`, `default_fonts`, `system_fonts`, `clipboard`; tech-candidates 추천).
- 채택: (a). eframe 0.37 기본값이 이미 wgpu이고 glow를 켜지 않는다. `wayland`·`x11`은 Linux 전용이라 macOS·Windows 결과물에 영향이 없다. 이미 두 타깃에서 빌드·검사가 통과했다.
- (b)는 `links`·`web_screen_reader`를 뺄 수 있다. 의존성을 줄일 때 바꾼다.

## D-03 크레이트 구조

- 선택지: (a) core + ui-egui(바이너리 포함) (b) core + ui-egui + apps/desktop (deckcraft식).
- 채택: (a). UI가 하나뿐이라 앱 크레이트가 이득이 없다. CLI·벤치용 바이너리가 생기면 (b)로 나눈다.

## D-04 품질 관문

- 선택지: (a) `verify.sh` (b) `cargo xtask ci`.
- 채택: (a). 코드가 적고, JLPT·Timemore 하네스와 같은 종료 코드 규약(0/1/2)을 쓴다. CI의 Windows 러너도 Git Bash로 같은 스크립트를 돈다. 검사가 복잡해지면(라이선스 검사 등) xtask로 옮긴다.

## D-05 툴체인

- 선택지: (a) `channel = "stable"` (b) `channel = "1.99.1"`.
- 채택: (a). (b)는 rustup이 같은 버전을 따로 내려받는다. 재현성이 문제가 되면(CI와 로컬 차이) (b)로 바꾼다.

## D-06 한글 글꼴

- 근거: `tech-candidates.md` 4.4. OS 글꼴을 쓰면 재배포가 없어 라이선스 의무가 없다. M1에서 한글이 실제로 그려지는지 스크린샷으로 확인한다.

## D-07 앱 코드 라이선스 — 사용자 결정 대기

- 추천: MIT OR Apache-2.0(Rust 생태계 관례, 의존성과 호환).
- 다른 선택지: 비공개(배포만), GPL 계열(의존성은 호환되나 기여·재사용 제약).
- 그때까지 `Cargo.toml`에 license 필드를 두지 않고 `publish = false`.

## D-08 HEIC, D-09 RAR, D-10 AVIF, D-11 RAW, D-12 색 관리

- 근거와 선택지: `design/tech-candidates.md` 2.4, 2.6, 2.7, 2.9, 4장.
- D-08 갱신(2026-11-18): 선택지 (a) OS 디코더 (b) 순수 Rust HEVC(heifer·heic-decoder·heif-oxide, 모두 MIT/Apache, 2026년 신생) (c) libheif(LGPL) (d) 미지원.
  - 추천 (a). HEVC 구현을 우리가 배포하지 않는다. macOS는 ImageIO로 Ultra HDR HEIC도 HDR 디코드. Windows는 HEIF·HEVC 확장이 없으면 설치 안내, Ultra HDR은 SDR 기본 이미지만.
  - (b)는 기본 꺼진 기능으로 시제품만. 자체 HEVC 디코더 배포는 특허 풀(Access Advance, 2025-12 Via LA 프로그램 인수) 로열티 대상인지 불명확하다. 배포 전 법률 검토.
  - 되돌리는 비용: 중간. 디코더 트레잇 뒤라 (b)로 바꾸기 쉽다. (a)는 `tailview-platform`(D-26)이 필요하다.
- D-09 갱신: 순수 Rust 후보가 늘었지만(rars 0.13, omnizip-rar) 둘 다 출처가 불명확하다(rars는 unar(LGPL) 등에서 명세 추출, omnizip은 Ruby 원본 포팅). UnRAR 라이선스(무료 사용·배포 허용, RAR 압축기 제작 금지, 수정본 고지 의무, OSI 아님)를 사용자가 받아들이면 M16에 `unrar`(C++ 빌드)를 넣는다.
- D-11: OS RAW 디코더(ImageIO, WIC Raw 확장)는 #G3 화이트 밸런스까지 가능하지만 플랫폼마다 결과가 다르다. 보류.

## D-19 압축 형식 범위

- 넣음(M4): ZIP·CBZ(zip, 순수 Rust 기능만), 7Z·CB7(sevenz-rust2), TAR·TGZ·TXZ·TZST(tar + flate2·lzma-rust2·ruzstd), ZSTD 단일(ruzstd).
- 넣음(M16): ZIPX(zip의 lzma·xz·ppmd·deflate64, zstd 항목은 raw + ruzstd), LZH(delharc), CAB(cab).
- 보류(M16): ALZ(unalz, MIT, 신생 → 자체 퍼징 뒤), ISO·UDF(hadris, 정식판 아님).
- 안내만: EGG(Rust 구현 없음), ZPAQ(C++ 바인딩 또는 출처 불명 포팅), RAR(D-09).
- 되돌리는 비용: 낮음. 아카이브 트레잇 뒤 형식별 모듈.

## D-20 bzip2-1.0.6 라이선스

- bzip2 크레이트 0.6의 기본 백엔드 libbz2-rs-sys가 "bzip2-1.0.6" 라이선스다(LICENSE 확인). BSD형 4조항: 고지 유지, 출처 오인 금지, 수정본 표시, 이름으로 보증 금지. 허용 목록(MIT·Apache·BSD·ISC·Zlib·Unicode·CC0) 밖이다.
- 선택지: (a) 허용 목록에 추가 (b) C 백엔드 bzip2-sys(같은 라이선스라 의미 없음) (c) bz2 미지원(TBZ·ZIP bzip2·ALZ 일부 못 엶).
- 추천: (a). 의무는 고지뿐이다. 확정 전에는 bz2 기능을 끈다.
- 되돌리는 비용: 낮음(기능 플래그).

## D-21 CLIP(.clip)

- 공개 명세 없음. CSP EULA 5.3은 소프트웨어 리버스 엔지니어링 금지, 2절은 "데이터 구조"를 영업비밀이라 주장, 11.2는 사용자 데이터가 사용자 소유라고 한다.
- 선택지: (a) 내장 미리보기만, 자체 파서 (b) clipfile 등 기존 크레이트(rusqlite `bundled` C 빌드) (c) 레이어 합성까지 (d) 미지원.
- 추천: (a). CSP를 설치·분석하지 않는다. 공개 제3자 문서(MIT 프로젝트 문서, sqlite.org 파일 형식)만 근거로 쓰고 코드는 복사하지 않는다. SQLite는 읽기 전용 B-트리 리더를 직접 쓴다(순수 Rust, 퍼징 대상).
- (c)는 형식 해석 범위가 커서 EULA 위험이 커진다. 반디뷰의 "원본 크기 보기"는 맞추지 않는다.
- 사용자 확인 필요: 이 위험 수준을 받아들일지. 법률 판단은 아니다.
- 되돌리는 비용: 낮음(포맷 모듈 하나).

## D-22 HDR 출력 경로

- 사실: wgpu 30은 DX12·Metal에서 scRGB(`ExtendedSrgbLinear`)·HDR10(`Bt2100Pq`) 표면과 `display_hdr_info()`를 지원한다. egui-wgpu 0.37은 8비트 형식을 고르고 `color_space`를 기본값으로 둔다. 바꿀 설정이 없다.
- 선택지: (a) egui-wgpu를 `[patch.crates-io]`로 최소 수정(형식 Rgba16Float, 색공간 scRGB, SDR UI 밝기 배율) 후 업스트림 PR (b) eframe을 버리고 winit + wgpu + egui-winit + egui-wgpu Renderer 직접 통합 (c) 업스트림 지원 대기 (d) HDR 출력 포기, SDR 톤 매핑만.
- 추천: R1에서 (a) 시제품. 안 되면 (b), 그것도 크면 (d)로 내리고 #H1·#H2를 "안내만"으로 바꾼다.
- 톤 매핑: 자체 WGSL 셰이더(BT.2408 계열). SDR 표면에서도 같은 셰이더를 쓴다(M9 #H3).
- 되돌리는 비용: (a) 중간(패치 유지), (b) 높음(D-02 변경).

## D-23 HDR 소스·게인맵

- 추천: gainforge(BSD-3/Apache, CPU 톤 매핑·게인맵 XMP)와 자체 셰이더. Ultra HDR JPEG 게인맵 수식은 공개 명세로 직접.
- ultrahdr-rs(Apache)는 보류. ultrahdr-core 0.5+ 기본 기능 `tonemap`이 AGPL zentone을 끌어온다. 쓰면 `default-features = false`.
- imazen의 zen* 크레이트(zentone·zenjpeg·zenresize·zenwebp·zenraw, AGPL) 제외.
- 되돌리는 비용: 낮음.

## D-24 M9 포맷 크레이트 세트

- 채택: image 기능(tga·pnm·hdr·qoi·ico·exr·tiff), jxl-oxide, avif-decode(D-10), hayro-jpeg2000(forbid unsafe), image_dds(`default-features = false`), resvg, zune-psd(PSD 8/16비트).
- 자체 코드: PSB·32비트 PSD 병합 이미지(Adobe 공개 명세), PCX(pcx 크레이트는 저장소 라이선스 미확인), Apple CgBI PNG, UGOIRA.
- JXR: jxr 크레이트(MIT/Apache, 2026-09 신생). 우리 퍼징 목록을 통과하면 채택, 아니면 Windows WIC 대체(D-26) 또는 미지원.
- BPG: 제외(libbpg LGPL·GPL 혼합 + HEVC 특허). D-08이 순수 Rust HEVC로 가면 재평가.
- 되돌리는 비용: 낮음.

## D-25 WebP 손실 인코더

- 선택지: (a) webp 크레이트(libwebp C 빌드, BSD-3 + Google 특허 허여) (b) image-webp 무손실만 (c) 2026년 신생 순수 Rust(webp-rust 등, 품질 미검증).
- 추천: (a). 손실·sharp YUV(#L1)가 필요하다. 우리 코드에 unsafe는 없다. 순수 Rust 후보는 M13 시작 때 재평가.
- 되돌리는 비용: 낮음.

## D-26 OS FFI 격리 크레이트

- `tailview-platform`(가칭) 하나에만 `unsafe_code`를 허용한다. 워크스페이스 lint를 상속하지 않고 자체 lint(clippy `undocumented_unsafe_blocks` 등)를 둔다. unsafe 블록마다 SAFETY 주석.
- 담는 것: ImageIO(HEIC·RAW), WIC(HEIC·JXR·RAW), 디스플레이 ICC 프로파일, 파일 목록 클립보드.
- core는 디코더·프로파일 트레잇만 안다. platform은 core를 구현한다. `verify.sh`의 계층 검사에 추가.
- 되돌리는 비용: 중간.

## D-27 OS 썸네일 공급자

- Windows: `tailview-shell-win`(Rust `cdylib`, windows-rs `implement`). `IThumbnailProvider` + `IInitializeWithStream`. 탐색기 기본 프로세스 격리(DllHost) 유지. unsafe는 이 크레이트에만.
- macOS: Quick Look 썸네일 확장은 `.appex` 번들(Xcode 타깃, 샌드박스·서명)이다. Swift 얇은 껍데기가 `tailview-ffi`(Rust `staticlib`, C ABI, unsafe 허용)를 부른다.
- 비용: Xcode 빌드·서명이 CI에 들어온다. 등록·해제 실기기 확인 필요. R2에서 시제품 뒤 확정.
- 되돌리는 비용: 높음(빌드·배포 구조).

## D-28 라이선스 자동 검사

- 이유: 허용형 크레이트도 기본 기능이 AGPL(ultrahdr-core → zentone)이나 C 라이브러리(zip → zstd-sys)를 끌어온다. 눈으로는 놓친다.
- 추천: M4에서 첫 코덱 의존성을 넣을 때 cargo-deny(`licenses`, `bans`)를 `verify.sh`에 붙인다. 허용 목록은 이 문서와 같게. 예외(bzip2-1.0.6, UnRAR 등)는 결정 ID를 주석으로.
- 되돌리는 비용: 낮음.

## D-13 i18n

- 선택지: (a) 키 표 (b) fluent.
- 채택: (a). 문장 수가 적고 복수형 규칙이 거의 필요 없다. 늘면 (b).

## D-15, D-16 하네스

- ECC `gan-evaluator`는 Playwright로 웹 앱을 본다. 네이티브 egui 앱에는 맞지 않아 같은 역할의 프로젝트 평가자를 둔다.
- 워크플로 스크립트(Workflow 도구)는 에이전트 수가 많아 사용량이 크다. 마일스톤 루프를 Agent 호출로 돌리고 반복은 최대 3회로 묶는다.

## D-17, D-18 안전 규칙

- 직접 인덱싱 금지는 적대적 입력 방어의 기본이다. 테스트에서는 허용(`clippy.toml`).
- memmap2는 매핑 생성이 `unsafe`라 `forbid`와 충돌한다. 파일은 읽어서 버퍼로 다룬다.

## D-46 M4a 압축 의존성

- 판정 근거와 라이선스·`build.rs`·켠 기능은 `design/tech-candidates.md` 6절 "M4a 채택 의존성 판정"에 있다. 모두 crates.io 원본 소스를 받아 `Cargo.toml`·LICENSE를 직접 열어 확인했다(2026-11-26).
- `zip`은 `unstable` API(`ZipIterable`)를 쓰므로 `=9.8.2`로 고정한다(trash `=5.4.0`과 같은 방식). 올릴 때 `archive/zipfile.rs`와 시험을 다시 본다.
- 개발 의존성: `sevenz-rust2`(`compress`·`aes256`)·`lzma-rust2`(`encoder`)로 시험이 7z·xz를 코드로 만든다. `cargo deny`는 이것도 검사한다(통과).
- 되돌리는 비용: 낮음(코어 `archive` 모듈 안).

## D-47 M4a 압축 읽기 해석

1. **형식 판별:** 앞 512바이트 매직(ZIP `PK`, 7z, gzip, xz, zstd, tar `ustar`/검사합). 확장자는 UI가 "압축 파일로 열어 볼까"를 정하는 힌트(`archive_hint`)일 뿐이다. 이름이 `.cbz`여도 7z 내용이면 7z로 읽는다. RAR·bz2·LZH·CAB·ISO·ACE·ARJ·EGG·ALZ·ZPAQ는 `UnsupportedArchive`("지원하지 않는 압축 형식"). gzip·xz는 안쪽이 tar일 때만 지원, zstd는 tar면 TZST·아니면 단일 파일(`.png.zst`).
2. **목록에 남기는 것:** 이미지 확장자 항목과(1단계) 안쪽 압축 파일. 디렉터리·심볼릭 링크·하드 링크·장치·FIFO·희소 파일·재해석 지점·빈 7z 항목은 뺀다. 경로 탈출(`../x`, `/abs`, `C:\x`, `..\`)·NUL 포함·4,096바이트 초과 이름은 **목록에서 뺀다**(수를 `skipped_unsafe`로 센다). 이름은 어디서도 경로로 쓰지 않으므로 목록에 둬도 위험은 없지만, 미래의 코드가 위험한 이름을 받지 않게 한다. 저장 이름이 필요한 M8·M15는 `generated_file_name`(`entry-<위치>.<허용 확장자>`)을 쓴다.
3. **같은 이름 중복:** 모두 둔다. 식별은 표 위치(`index`)이고 정렬의 마지막 기준도 위치라 입력 순서와 무관하게 결정적이다.
4. **암호:** ZIP 암호 비트·7z AES 블록 항목은 목록에 `encrypted`로 두고, 열면 `EncryptedArchive`("암호가 걸려 있음"). 7z 헤더까지 암호면 압축을 여는 순간 같은 오류. 암호 입력·복호화는 하지 않는다.
5. **`SourceId::ArchiveEntry { archive, index, raw_name, inner }`:** `index`는 압축 안 표 전체의 위치(디렉터리 포함), `raw_name`은 원 바이트, 중첩이면 `index`·`raw_name`은 바깥 압축의 안쪽 압축 항목이고 `inner`가 그 안의 이미지다. 이름 부호를 바꿔도 키가 그대로고 중첩 항목은 바깥 위치가 달라 키가 겹치지 않는다. 지문은 크기 = 선언된 풀린 크기, mtime = 압축 파일의 것(압축이 바뀌면 키가 바뀌고, 같은 자리의 이름이 다르면 `NotFound`).
6. **표시 이름:** 압축 안의 전체 상대 경로(`/`로 통일, 앞의 `./` 제거), NFC, 제어·bidi 문자 제거. 안쪽 압축은 `바깥/안쪽`. 정렬은 기존 자연순 그대로.
7. **한도:** 항목 하나 선언 크기 ≤ 256 MiB(넘으면 한 바이트도 풀지 않고 거부). 압축률 1:200 검사는 풀린 크기 16 MiB 초과 항목만. **(D-51로 정정)** 처음에는 zip은 헤더의 압축 크기, 7z는 헤더의 팩 크기를 분모로 썼으나 헤더가 거짓일 수 있어(압축 크기만 부풀린 zip이 200 MiB까지 풀렸다) 지금은 **zip·7z·tar·zst 모두 풀기 중 지금까지 실제로 읽은 압축 입력 바이트**(`CountRead`)를 분모로 검사한다. 헤더 선언값 검사는 빠른 거부로 남는다. 읽는 쪽은 선언 크기로 자르고(`read_declared`) 선언과 다르면 `Corrupt`, 선언만큼 미리 잡지 않고 읽는 만큼 배증으로 키우되 선언 크기를 넘지 않게 한다(D-51: 용량 ≤ 선언). 한 번 열기·읽기 하나의 풀림량 합계 ≤ 2 GiB(중첩 합산: 바깥 항목을 푼 것도 같은 합계). 작업 시간은 읽기·목록 하나에 10초(디코드 서비스와 같은 마감, 취소 표지도 같은 것). 항목 수 ≤ 100,000: zip은 항목을 훑기 전에 중앙 디렉터리 선언 수로, tar는 훑는 도중 즉시, 7z는 라이브러리가 헤더를 읽은 직후(**D-51로 정정:** 라이브러리는 선언 파일 수만큼 항목 객체를 먼저 만들므로 헤더 상한을 16 MiB로 낮췄다. 아래 D-51 (3)). 항목 이름 바이트 합계 ≤ 16 MiB(D-51). 7z는 블록 선언 풀린 크기 ≤ 1 GiB·LZMA/LZMA2 사전 ≤ 256 MiB를 **풀기 전에** 헤더 선언값으로 거부한다(압축률도 블록 단위로 먼저). xz 사전은 256 MiB, zstd 창은 128 MiB로 라이브러리에 한도를 준다.
8. **이름 부호(코드페이지):** 전역 기본 하나(`ViewOptions.name_encoding`, 설정 키 `name_encoding`), 순환 명령 `list.name_encoding`(기본 키 `k`, 압축 안에서만 켜짐, 원격 불가). 자동(`Auto`)은 UTF-8로 읽히는 이름은 그대로 두고 아닌 이름들만 CP949·Shift_JIS·GBK·Big5 중 "그럴듯한" 점수(완성형 한글·가나·한자, 확장 한글·반각 가타카나·사용자 정의 영역 감점)로 고르고, 모두 아니면 CP437. **한계(`shortcut:` 주석):** GBK와 Big5는 구별하지 않는다(GBK 우선). 앞 바이트가 0xB0~0xC8에만 몰린 짧은 중국어(GB2312) 이름은 한국어로 읽힐 수 있다. 틀리면 `k`로 바꾼다. 바꾸면 목록의 표시 이름·정렬을 다시 만들고 현재 항목은 그대로다(`relabel_entries`).
9. **프리페치:** 압축 안 이미지는 현재 ±2(`-2` 자리는 압축 안에서만 더한다), 이웃들의 선언 크기 합이 256 MiB를 넘으면 그 이웃은 요구하지 않는다(현재 항목은 항상). `Demand` 구조는 그대로다.
10. **UI 연결(4a에서 한 것만):** 열기·인자·끌어 놓기는 확장자 힌트가 있으면 해석 스레드에서 `ArchiveCollection::open`을 하고 결과를 `Command::Drop`(새 목록)으로 연다. 열기 대화상자에 "압축 파일" 필터. 오류는 기존 배너에 이유가 나온다. 두 쪽 보기·도움말 표 등은 M4b.
- 되돌리는 비용: 낮음.

## D-48 M4a 솔리드·압축 tar 이어 풀기

- 문제: 솔리드 7z·압축 tar는 앞을 풀어야 뒤를 읽는다. 쪽마다 처음부터 풀면 넘김이 O(n²)이고 첫 쪽도 느리다.
- 측정(`bench_archive`, release, 1400×1000 JPEG 200쪽 합계 102.8 MB, 코어): ① 항목마다 처음부터 풀기는 시험하지 않았다(명백히 O(n²)). ② **블록 안 순차 캐시(대상 + 뒤 64장을 한 번에 풀어 캐시)**: 솔리드 7z 첫 쪽 947.6 ms, 200쪽 앞→뒤 5,398 ms(최대 정지 2.65 s), tar.gz 첫 쪽 82 ms. ③ **채택: 백그라운드 이어 풀기**: 솔리드 7z 첫 쪽 **19.1 ms**, 200쪽 앞→뒤 **2,624 ms**(= 디코더 속도 약 39 MB/s로 한 번 푼 시간, 쪽 읽기 중앙값 12.9 ms·최대 22.6 ms), tar.gz 첫 쪽 **7.1 ms**, 200쪽 216 ms.
- 방식(`archive/solid.rs`): 요청이 오면 그 위치(− 앞 이웃 3개)부터 패스 스레드 하나가 순차로 풀며 항목을 캐시에 내놓는다. 요청한 쪽은 대상이 캐시에 들어오는 즉시 돌려받는다. 캐시가 차면 패스가 쉬고(보는 위치가 앞으로 가야 자리가 난다: 보는 위치 뒤 8개보다 먼 것부터 내보낸다) 요청이 30초 없으면 끝난다. 패스가 이미 지난 곳으로 되돌아가거나 건너뛴 곳은 패스를 취소하고 새로 시작한다. 패스가 대상을 못 내고 실패하면 기다리던 요청에 그 오류가 간다(멈춰 있지 않는다). 패스마다 자기 취소 표지·풀림량 2 GiB·"10초 안에 진행(항목 하나)이 없으면 시간 초과" 감시를 가진다. 압축이 기억에서 빠질 때(`Drop`) 패스를 취소한다. 스레드를 못 만들면 호출한 쪽에서 대상까지만 동기로 푼다.
- **(D-51로 정정)** 처음 구현은 보는 위치 이하 항목을 자리가 없어도 항상 캐시에 넣어 압축당 상한(96 MiB)을 지키지 못했다(최악 약 1 GiB). 지금은 대상·보는 위치 자신만 멀리 앞쪽 항목을 내보내고 들어가며, 그 앞 이웃은 자리가 날 때만 담고, 어떤 경우에도 캐시 바이트는 한도를 넘지 않는다(시험이 점프 패턴에서 최댓값을 단언). 한도는 압축당 **64 MiB**로 낮춰 기억하는 압축 4개의 합계가 256 MiB다.
- **위험(사용자 검토):** 캐시는 `MemoryBudget`(앱 메모리 예산) **밖**이다. 압축당 64 MiB, 기억하는 압축은 최대 4개(`STORE_MAX`)라 합계 256 MiB + 패스가 캐시에 넣기 직전에 들고 있는 항목 하나(≤ 한도, 압축당) + 패스 디코더 사전(≤ 256 MiB)이 예산에 안 잡힌다. 예산에 연결하려면 코어 `archive`가 `MemoryBudget` 핸들을 받아야 한다(M4b 이월 후보). 캐시보다 큰 항목(> 64 MiB)은 캐시하지 않고 읽을 때마다 순차로 푼다(가장 단순한 방식, 시험 있음).
- 되돌리는 비용: 중간(`solid.rs` 한 파일 + 두 백엔드의 `read_solid`).

## D-49 verify.sh nocontrol 검사

- zip 9.8.2가 `getrandom` 0.4를 무조건(비 wasm) 의존한다. 이미 있던 `getrandom` 0.4(제어 채널 토큰용)가 이제 코어를 거쳐 `tailview-ui`의 일반 그래프에도 나타나, "그래프에 `getrandom v0.4` 없음" 검사(S1)가 실패했다.
- 의도(기능을 끄면 제어 채널 코드·의존성이 없다)를 지키려고 검사를 바꿨다: `serde_json`은 그래프 전체에서, `getrandom v0.4`는 **UI 크레이트의 직접 의존**으로만 검사한다(`--depth 1`; `control` 기능을 켜면 잡히는 것을 확인). 바이너리 문자열(`tailview-control`) 검사는 그대로다.
- 되돌리는 비용: 낮음.

## D-50 M4a 알려진 한계

- 압축 tar(gz·xz·zst)는 **목록 만들기가 스트림 전체를 풀어야 한다**(항목 머리글이 데이터 사이에 있다). 코어 측정(release, 100 MB·200쪽, 중앙값): tar.gz 목록 208 ms(+ 첫 쪽 7 ms; 앱 `--bench-open`으로 첫 표시 351 ms), **tar.xz 목록 2,776 ms**(+ 첫 쪽 20 ms; LZMA 디코드가 약 37 MB/s라 약 370 MB부터 10초 상한에 걸린다), tar.zst 목록 15 ms(+ 첫 쪽 6 ms; 압축기가 안 줄인 입력이라 디코드가 거의 복사다). P7 목표 300 ms는 CBZ 기준이라 이 형식들은 밖이다. 어떤 형식이든 풀림량 2 GiB에서 `ArchiveBomb`이다. 점진 목록(앞에서부터 보이게)은 M4b·M16 이월.
- ZIP은 유니코드 경로 추가 필드(0x7075)를 읽지 않고 일반 목적 비트·원 바이트로 부호를 판정한다. ZIP64 목록은 읽는다(항목 10만 개 시험). 분할(multi-disk)은 라이브러리가 거부하고, 암호(AES·ZipCrypto)는 복호하지 않고 "암호 걸림" 표시만 한다. ZIP의 deflate64·bzip2·lzma·zstd 항목은 열면 "지원하지 않는 압축 형식"이다(M16 ZIPX).
- 7z는 헤더 파싱이 선언된 파일 수만큼 항목 객체를 먼저 만든 뒤 100,000 상한을 확인한다. **(D-51로 정정)** 처음에는 "라이브러리가 헤더 메모리를 256 MiB로 막는다"고 적었으나 막는 것은 헤더 바이트이지 객체 수가 아니다(수십 KB 파일이 GB 단위 할당을 만들 수 있었다). 헤더 상한을 16 MiB로 낮췄고 남은 최악 할당은 D-51 (3)에 계산했다.
- 취소: 풀기는 64 KiB 읽기마다 취소·시간·합계를 확인한다. 코덱 내부의 한 번의 `read` 호출은 중간에 끊을 수 없지만 출력이 그 크기로 끊겨 나온다.

## D-51 M4a 수정 2회차: 정정과 결정

보안 코드 리뷰(HIGH 3·MED 6·LOW 9)와 평가(PASS 7.73)의 지적을 처리했다. 항목마다 실패하는 시험을 먼저 썼다.

1. **압축률 분모(HIGH):** `CountRead`가 압축 입력을 센다. zip은 `with_reader`에 주는 reader를 세고(헤더를 읽은 뒤 0으로 되돌려 헤더 길이는 빼고), 7z는 `BlockDecoder`에 주는 원천을 센다. 항목마다 `Guard::with_ratio`로 풀린 바이트 ÷ 읽은 입력 바이트를 본다(7z 솔리드는 블록 시작부터의 누적 입력이 분모라 항목별로는 관대하고, 합계 2 GiB·항목 256 MiB·10초가 최후 방어다). 시험: 압축 크기를 30 MiB로 거짓 기재한 zip·7z(40 MiB 영벡터)가 `ArchiveBomb`이고 풀린 양이 64 MiB 아래에서 멈춘다. 7z 입력 읽기는 디코더 내부 버퍼만큼(수십 KiB) 앞서 세므로 분모가 실제보다 약간 크다(관대한 쪽, 한도의 수 %).
2. **tar 확장 머리글(HIGH):** `tar` 크레이트의 `Archive`는 GNU 긴 이름(`L`)·PAX(`x`) 데이터를 선언 크기만큼 통째로 읽는다(상한 없음). 그래서 `archive/tarwalk.rs`가 머리글을 직접 걷는다(`tar::Header`·`PaxExtensions`만 빌림). `L`·`K`·`x`가 64 KiB를 넘으면 **데이터를 읽기 전에** `ArchiveBomb`. PAX `path`·`size`가 다음 항목에 적용되고(크레이트와 같은 의미) GNU 희소 확장 블록을 건넌다. 시험: 1 GiB를 선언한 확장 머리글 뒤에 끝없는 데이터를 이어도 정확히 512바이트만 읽고 거부하고, plain·gz·xz·zst 목록이 모두 `ArchiveBomb`이다. 목록·솔리드 읽기·압축 없는 tar가 같은 걷기를 쓴다(속도는 그대로: tar.gz 목록 207→208 ms, tar.xz 2.78 s, tar.zst 11 ms).
3. **7z 파일 수(HIGH, 부분 해결):** sevenz-rust2는 선언 파일 수(≤ 풀린 헤더 바이트 수)만큼 `ArchiveEntry`(96바이트)를 먼저 만든다. 가장 단순한 안 (b)를 택했다: 목록 단계의 헤더 크기·헤더 사전 상한을 블록 풀기 사전 상한(256 MiB)에서 분리해 **16 MiB**(`SEVENZ_MAX_HEADER`)로 낮췄다. 8 MiB는 라이브러리 자체 쓰기 도구가 만든 헤더(LZMA2 사전 ≈ 8 MiB + 오버헤드)를 거부해서 쓸 수 없었고 16 MiB가 그 다음 안전한 값이다. 최악 할당 = 16 MiB × 96 B ≈ **1.5 GiB**(수십 KB 파일로 만들 수 있음, 이전 최악 약 24 GiB). 완전하지 않다: 안 (a)(디코드한 헤더의 파일 수를 객체 생성 전에 읽는 최소 파서)는 암호·단일 코더가 아닌 헤더·StreamsInfo 건너뛰기까지 직접 구현해야 해서(약 200줄, 새 공격 면) 이월하고 D-52에 적는다. 시험: 헤더가 16 MiB를 넘으면 거부, 1 MiB는 통과, 최악 할당이 2 GiB 아래임을 단언.
4. **솔리드 캐시(HIGH):** 「보는 위치 이하는 항상 허용」을 없앴다. 대상·보는 위치 자신만 자리를 만든다(먼 앞쪽 항목부터, 그래도 모자라면 앞쪽도), 그 앞 이웃은 자리가 날 때만 담고 아니면 지나가며, 대상 뒤는 자리가 날 때까지 쉰다. 한도는 압축당 64 MiB로 낮춰 `STORE_MAX`(4)와 곱해 합계 256 MiB(시험이 곱을 단언). `MemoryBudget` 연결은 코어 `archive`가 핸들을 받아야 해 작은 변경이 아니라서 이월(D-48 위험 문구 유지). 캐시에 넣기 직전의 항목 하나는 캐시 바이트에 안 잡힌다. 시험: 한도 6장 분량으로 점프 12번 뒤 `solid_cache_peak ≤ 한도`(옛 동작으로 되돌리면 45,000 > 30,000으로 실패함을 확인).
5. **이름 처리(MED):** 목록에 남기는 이름 바이트 합계 ≤ 16 MiB(`MAX_NAME_TOTAL`, 넘으면 `ArchiveBomb`으로 목록 중단; 이름이 항목당 여러 곳에 복제되어 총 메모리는 약 6배). `relabel_entries`는 `BTreeMap`으로 O(n). 부호 판정은 UTF-8이 아닌 이름 앞 256개·합계 64 KiB 표본만 본다. `k` 키가 UI 스레드에서 오래 막지 않는다(이름 100,000개 시험).
6. **`read_declared`(MED):** 배증 성장이되 선언 크기를 넘지 않는 `try_reserve_exact`로 용량 ≤ 선언. 선언보다 큰지는 한 바이트를 흘려 읽어 본다. 거짓 선언이 큰 할당을 만들지 못한다는 성질은 그대로(읽는 만큼만 키운다).
7. **UI 해석 스레드(MED):** 요청마다 `CancelToken`을 만들어 `ArchiveCollection::open`에 연결하고, 새 요청(또는 열기 실패)이 오면 이전 해석을 취소(동시에 하나), 스레드 본문은 `catch_unwind`로 감싸 패닉을 `Internal` 오류 배너로, 결과 없이 끝나도(`Disconnected`) 같은 배너로 보인다. 시험용으로 해석 함수를 바꿔 끼울 수 있다(`resolver`).
8. **기타:** 솔리드 패스 스레드 스택 4 → 16 MiB(S5). xz 사전·zstd 창 초과(디코더 메모리 한도 오류)는 `ArchiveBomb`으로 분류(전에는 `OutOfMemory`). 규칙 문서(`viewer-engineering-rules` 3절) 항목 한도 512 → 256 MiB로 정정. 시험 보강: 목록 중 취소(zip·plain tar·7z), xz 사전·zstd 창 경계, `MAX_NESTED_ARCHIVES` 256/257.
- 되돌리는 비용: 낮음~중간(`tarwalk.rs`는 새 파일, 나머지는 기존 모듈 안의 국소 변경).

## D-52 M4a 수정 2회차에서 건너뛴 것(이월)

- **7z 최소 파서(HIGH-3 완전 해결):** 위 D-51 (3). 업스트림(sevenz-rust2)에 "최대 파일 수" 인자를 요청하는 편이 낫다. 퍼저(`fuzz/`, M4b 이후)로 RSS를 재 보면서 결정한다.
- **LOW-1 파일마다 경로 재열기(S3):** 한 번 연 `File`을 `Arc`로 쥐고 위치 지정 읽기로 바꾸는 구조 변경이다. 안전 쪽(매번 종류·크기·`is_rejected_path` 재확인, 지문 비교)이라 메모리 문제는 없고 쓰기 권한 공격자의 같은 크기·같은 mtime 바꿔치기만 남는다. M4b 이후.
- **LOW-2 캐시 키 지문:** 압축 파일 길이·항목 CRC를 키에 섞는 일은 `FileStamp`·`SourceId` 계약 변경이라 M4b에서 함께.
- **LOW-3 `lzma-rust2`의 `optimization` 기능(unsafe·어셈블리):** 끄고 속도 차를 재야 한다. 퍼저가 생기기 전에는 결정하지 않는다(켠 채 유지, 의존성 내부 unsafe는 허용: tech-candidates 6절).
- **LOW-4 `aes256` 개발 의존성 차이:** 출시 구성에서 암호화된 7z 헤더가 `PasswordRequired` 대신 "지원하지 않는 방법"이 될 수 있다(보안 영향 없음). 고정 바이트열 시험 자료가 필요해 이월.
- **LOW-5 제로폭·서식 문자:** 표시 위장 수준이다. 유니코드 범주 표를 더하는 일이라 M4b UI 점검 때.
- **LOW-7 솔리드 바깥 압축 합계:** 패스가 자기 합계(2 GiB)로 풀고 호출한 쪽은 `check()`만 한다. 시간 10초가 남는 방어다.
- **MED-1 중 중첩 압축 원 바이트의 예산 밖 보유(≤ 256 MiB씩)·ZIP 항목 메타(CD 비례) 상주:** 이름 합계 상한(D-51 (5))이 이름 몫만 막는다. `MemoryBudget` 연결과 같이 M4b.
- **LOW-9 번갈아 보면 큰 중첩 압축을 되풀이해 풂:** CPU 낭비 수준(호출마다 10초·2 GiB).

## D-53 M4b 두 쪽 보기 쪽 배치 규칙

- **선택지:** (a) 처음 쪽부터 탐욕적으로 쌍을 지어 현재 위치의 쌍을 구한다(앞의 모든 쪽 크기가 필요하고, 안 읽은 쪽의 크기가 도착할 때마다 뒤 쪽 전체의 짝이 뒤집힌다). (b) **리드 쪽을 기준점으로 삼는 국소 규칙(채택).** (c) 홀짝 고정 격자(펼침면을 무시해 가로로 긴 쪽이 반으로 줄어든다).
- **규칙(`core/view/spread.rs`, 입력만으로 정해지는 순수 함수, 표 기반 시험):**
  1. 목록의 현재 위치가 **리드 쪽**이고 보이는 쌍은 항상 리드부터 시작한다: 리드 + 바로 다음 쪽(있고 둘 다 짝지을 수 있을 때), 아니면 리드 혼자. 읽는 순서는 목록 순서이고 `rtl`이면 리드가 오른쪽·짝이 왼쪽이다(좌우 자리만 바뀌고 넘기는 방향은 그대로).
  2. **혼자 서는 쪽:** 표지 따로(`cover_alone`)의 0번, **가로로 긴 쪽(펼침면)**. 가로로 긴 쪽 = EXIF 방향을 적용한 원본 크기에서 **너비 > 높이**(정사각형은 아님, 크기가 0·NaN·무한이면 아님). 한 장 사진 폴더에서는 가로 사진이 모두 혼자 보인다(두 장을 나란히 놓으면 둘 다 작아지므로 의도). 임계값을 1.0이 아니라 1.2 같은 값으로 올리고 싶으면 `is_wide` 한 줄이다.
  3. **크기를 아직 모르는 쪽은 혼자 서는 쪽이 아니다**(짝 자리를 미리 잡는다). 크기는 디코드가 끝난 쪽만 안다(`Viewer.dims`, 방향 적용 크기, 상한 = 목록 상한, 목록을 새로 열면 비움).
  4. **크기 도착 규칙(안정성):** 현재 쌍은 리드와 그 다음 쪽 두 장의 크기에만 달려 있다(시험: 3^7개 크기 조합 × 모든 리드에서 다른 쪽을 "모름"으로 가려도 같은 쌍). 그래서 이웃 쪽 크기가 디코드되어 도착해도 쌍의 **시작은 흔들리지 않는다.** 바뀔 수 있는 것은 하나뿐이다: 짝이 펼침면으로 밝혀지면 짝이 사라지고 리드 혼자 보인다(한 번, 짝 → 없음). 이때 짝 디코드는 이미 끝났으므로 곧바로 바뀌고 요구(`Demand`)가 갱신된다(`take_demand_dirty`).
  5. **다음 쌍** = 리드 + 보이는 쪽 수. **앞 쌍**은 리드 바로 앞 쪽부터 거꾸로 짝을 짓는다(앞 두 쪽 모두 짝지을 수 있으면 둘, 아니면 앞 쪽 혼자). 앞 쪽이 혼자 서야 하는데 지금 쌍과는 짝지을 수 있는 경우(밀린 짝·표지 따로 바로 뒤)는 `lone` 표지를 달아 "혼자" 보인다(아니면 앞 쌍이 현재 쪽을 다시 포함해 겹친다). 시험: 모든 크기 조합에서 `next(prev(p)) == p`이고 겹침·건너뜀이 없다.
  6. **처음·끝·10장 이동**은 현재 짝의 위상(리드 번호 홀짝; 표지 따로의 0번은 홀수 위상)을 지킨다(`snap_lead`): 끝 이동은 마지막 쌍(홀수 장이면 마지막 쪽 혼자)이다. 처음부터 앞으로 넘긴 것과 같은 쌍이 나온다.
  7. **한 장씩 밀기**(어긋난 짝 보정): 리드를 한 장 뒤(`J`)·앞(`Shift+J`)으로 옮긴다. 이후 넘김은 밀린 위상을 따른다. 끝·처음에서 멈춘다.
- **알려진 한계:** 안 읽은 쪽의 크기는 모르므로 가로로 긴 쪽이 책 중간에 있어도 거기를 건너뛰어 점프(끝·10장)한 곳의 짝 위상은 처음부터 넘겨 온 것과 다를 수 있다 → 한 장씩 밀기로 맞춘다. (a)처럼 책 전체를 읽어야만 알 수 있는 문제라서 일부러 고치지 않았다.
- 되돌리는 비용: 낮음(`spread.rs` 한 파일과 시험).

## D-54 M4b 묶음 기하·보기 상태

- **묶음:** 두 장은 하나의 묶음이다. 확대·이동·맞춤(Fit·너비·높이·실제 크기)·휠·핀치·방향키·창 맞추기는 묶음 단위(`Viewer::bundle`이 두 쪽을 공통 높이의 가상 픽셀로 늘어놓은 크기를 낸다). 100%는 묶음의 공통 높이 기준이다.
- **높이가 다를 때:** 공통 높이 = **짧은 쪽의 높이**(긴 쪽을 줄인다. 확대하지 않아 화질이 그대로이고 작은 쪽이 터무니없이 불어나지 않는다). 높이가 같아지므로 위 맞춤과 가운데 맞춤이 같다. 선택지: 긴 쪽 높이에 맞춰 짧은 쪽 확대(작은 표지가 흐려짐), 위 맞춤(아래가 비어 보임). 두 쪽은 틈 없이 붙고 묶음 전체가 창 가운데다. 혼자 보이는 쪽은 창 가운데.
- **회전·뒤집기:** 쪽마다 그 쪽에 적용한다(좌우 배치 순서는 그대로). 두 쪽을 한 덩어리로 돌리는 것은 하지 않았다(쓰임이 드물고 규칙이 복잡하다).
- **짝을 기다리는 동안** `layout()`은 비어 있고 `is_loading()`이 참이다(한쪽만 먼저 그렸다가 짝이 오면 자리가 튀는 것을 막는다; 스피너가 보인다). 짝 디코드가 실패하면 배너 없이 리드만 보인다(이웃의 실패와 같은 규칙, 방문할 때 다시 시도).
- **원본 크기(`Level::Full`)는 두 쪽 보기에서 쓰지 않는다**(`needs_full_detail`이 거짓). 100% 이상 확대해도 축소본(한 변 `max(2048, 뷰포트 긴 변 × 1.5)`)이라 4000 px급 쪽을 200%로 보면 흐릴 수 있다. 쪽마다 원본을 받아 묶음에 맞추는 일은 예산·타일 구조를 바꿔야 한다 → 이월.
- **표시:** 상태 줄 "12-13 / 120"(1부터, 혼자면 "12 / 120"), 창 제목·이름은 리드 쪽 이름. 접근성 이름(AccessKit)도 같은 상태 줄이라 낭독기가 범위를 읽는다.
- 되돌리는 비용: 낮음.

## D-55 M4b 프리페치·애니메이션·렌더러

- **요구(`Demand`):** 보이는 두 쪽(`Visible`) → 다음 쌍의 두 쪽(`Next`) → 앞 쌍의 두 쪽(`Prev`) → 그다음 쌍의 리드(`Other`). 이미 캐시에 있는 쪽은 뺀다(한 장 보기와 같다). 압축 안 쪽은 이웃에만 256 MiB 합계 상한을 걸고 **보이는 짝은 현재 쪽처럼 상한과 상관없이** 요구한다(안 보이면 쓸모없는 일이 아니라 지금 화면에 필요한 일이므로). 캐시 거리(`FOCUS` −2..=3)는 그대로라 다음·앞 쌍이 가까운 순으로 남는다. 한 장 보기의 요구는 그대로다(회귀 시험 통과).
- **애니메이션(#F4):** 두 장 모두 애니메이션이면 둘 다 재생한다(`partner_animation_*`, 한 시계). 링 몫은 쌍일 때 **캐시/8씩(합계 캐시/4)** 이고 링 ≤ 8, 작업 바이트(링 + 디코더 캔버스 3장)는 장마다 `reserve_extra`로 캐시 예산에서 잡는다. 못 잡으면 링 1개 → 그래도 안 되면 그 쪽만 정지 화면(포스터)이고 예산은 넘지 않는다(시험: 캐시 600바이트에서 리드는 재생·짝은 정지). 쌍이 넘어가거나 한 장 보기로 돌아가면 짝의 재생 상태를 놓아 풀기 스레드가 멈추고 예산이 돌아온다("화면 밖이면 멈춤"). 재생·프레임 명령(`Space` `.` `,` `[` `]`)은 두 쪽에 함께 걸린다. 상태 줄의 "프레임 n / m" 정보는 리드 쪽만 보인다. 스레드는 애니메이션 장당 하나(스택 16 MiB)라 두 장이면 둘이다.
- **렌더러:** `ImageRenderer`를 하나 더(`SecondRenderer`, 짝 쪽) 둔다. 각각 타일 상한(8)·GPU 예약(`gpu`·`gpu_bytes`)을 따로 세므로 두 쪽의 GPU 예약은 한 장의 두 배이고 `MemoryBudget`에 합산된다(시험). 이미지 번호는 `1<<62`부터 세어 업로드 실패 알림이 자리를 가른다. 짝이 사라지면 해제 콜백(`ClearSecondCallback`)으로 둘째 텍스처를 놓는다.
- **한계:** 큰 이미지 두 장이 모두 타일 상한(8)까지 올라가면 GPU 쪽 사용이 한 장의 두 배다(예산에는 잡힌다). 100 MP급 두 장 시험은 하지 않았다.
- 되돌리는 비용: 낮음~중간(렌더러 슬롯 하나 추가, 뷰어의 `partner`).

## D-56 M4b 명령·키·설정·스크린샷

- **명령 5개(모두 원격 불가: 보기 방식 변경은 D-43 규칙, 도움말 자동 반영, 키보드만으로 닿음):** `view.spread` `T`(두 쪽 보기), `view.spread_rtl` `Y`(오른쪽→왼쪽), `view.spread_cover` `U`(표지 따로), `view.spread_shift` `J`(한 장 뒤로 밀기), `view.spread_shift_back` `Shift+J`(앞으로). 이 앱 키 표에서 비어 있던 글자를 썼다(경쟁 앱의 키를 보지 않았다). 시험: 표 전체에서 이 키들이 한 번씩만 나온다.
- **모드:** `ViewMode::Spread { rtl, cover_alone }`는 옵션의 사본(`ViewOptions.spread/rtl/cover_alone`이 원본)이고 `keys_mode()`로 단축키 표를 찾는다: 모든 키는 두 모드에서 같다. 방향·표지 옵션은 한 장 보기에서도 바꿀 수 있고 기억된다.
- **설정:** `spread`, `spread_rtl`, `spread_cover_alone`(참/거짓, 버전 1 그대로, 잘못된 값은 항목별 꺼짐, 손상 복구 규칙은 D-41·D-44 그대로). 다음 실행에 두 쪽 보기로 시작한다.
- **방향키는 RTL에서도 바뀌지 않는다:** `→`/`PgDn`/`Space` = 다음 쌍, `←` = 앞 쌍. 오른쪽→왼쪽으로 읽는 사람은 `←`가 다음이길 기대할 수 있으나, 방향키는 패닝과 겹쳐 있어(D-26 이후 규칙) 반전하면 패닝까지 뒤집힌다. 사용자 선택 사항으로 남긴다.
- **스크린샷:** 보기 방식 옵션은 원격 명령이 아니므로(D-43) 새 시작 인자를 만들지 않고 **실행마다 새 설정 폴더의 `settings.txt`에 옵션을 적어 시작한다**(`scripts/shots-spread.sh`, 기존 `TAILVIEW_SETTINGS_DIR` 방식). 제어 채널 `state`에 읽기 전용 `mode`·`spread`·`rects`를 더했다.
- 되돌리는 비용: 낮음.

## D-57 M4b 건너뛰었거나 이월한 것

- RTL에서 좌우 방향키 의미 반전(D-56), 두 쪽 보기의 원본 크기(`Level::Full`, D-54), 두 쪽 한 덩어리 회전(D-54).
- 두 쪽 보기에서 상태 줄에 쪽 이름 둘을 모두 보이는 것(리드 이름만).
- 압축 점진 목록·`MemoryBudget` 연결(D-48·D-50·D-52, M4a 이월 그대로).
- 사용자 검토: 가로로 긴 쪽 판정(너비 > 높이)과 높이 정렬(짧은 쪽에 맞춤)은 실제 만화로 보고 정할 일이다 → 실기기 M4-01.

## D-58 M4 수정 3회차: 고친 것

Rust 리뷰(HIGH 1·MED 9)와 4b 평가 2회차(MED)의 반드시 항목. 항목마다 실패하는 시험을 먼저 만들었다.

1. **H-1 솔리드 실패 기억(`archive/solid.rs`):** `failed`를 하나가 아니라 **위치별 목록**(최대 8개)으로 바꿨다. 요청자는 자기 위치의 실패만 꺼내므로 다른 위치를 기다리는 쪽의 오류가 소비되지 않는다(전에는 깨진 블록을 두 쪽이 요청하면 오류가 사라져 패스가 되풀이되고 `Timeout`이 보였다). 시험: 가짜 솔리드 백엔드 + 서로 다른 위치 두 스레드 × 10회, 둘 다 `Corrupt`·1초 안·패스 ≤ 2.
2. **애니메이션 합산 상한(`view/anim.rs`):** `AnimState`가 시작 때의 링 몫(`share`)을 기억하고, 쌍 상태가 바뀌어 몫이 더 잘게 나뉘면(한 장 → 두 쪽 전환, 짝이 새로 생김) **새 몫으로 다시 시작**한다(재생 위치가 0으로 돌아가는 비용이 한 번). 반대 방향(두 쪽 → 한 장, 짝이 사라짐)은 재시작하지 않고 작은 링을 그대로 쓴다: 낭비일 뿐 합산 상한은 지키고, 재시작하면 짝이 쥔 예산이 비동기로 돌아오기 전에 새 링을 잡으려다 링 1개로 떨어지는 경합이 생긴다(처음 구현이 그랬고 부하 아래 시험이 흔들려 바꿨다). 시험: 캐시 2 KiB에서 한 장 재생 → 두 쪽 켜기 → 합계 ≤ 캐시/4 → 한 장으로 복귀해도 예산 안.
3. **M-4 캐시 거리 창(`view/nav.rs`):** 요구 창 계산을 `prefetch_window()`로 뽑고 `refresh_focus`가 `FOCUS`(−2..=3)에 **그 창의 위치를 더해** 거리를 매긴다. 두 쪽 보기의 다음 쌍 리드(+4)가 거리 `u32::MAX`가 되어 가장 먼저 쫓겨나던 문제를 없앴다. 한 장 보기의 창은 `FOCUS` 안이라 동작이 그대로다(회귀 시험 통과). D-55의 "FOCUS는 그대로" 문장은 이 결정으로 바뀐다.
4. **M-7 열기 중복(`archive/store.rs`):** 키별 "여는 중" 자물쇠(`gate_for`·`open_once`). 같은 압축의 동시 열기는 먼저 연 쪽을 기다렸다가 기억한 것을 쓴다. 전체 잠금은 열기 동안 쥐지 않는다. 한계: 기다리는 쪽은 자기 취소·마감을 보지 못하고 연 쪽이 끝나길 기다린다(연 쪽은 자기 10초 마감이 있다). 열기가 실패하면 기다리던 쪽이 차례로 다시 시도한다. 시험: 2만 항목 tar.gz를 16스레드가 동시에 열어 모두 같은 `Archive`.
5. **M-9 건너뛴 항목 알림:** `Notice::ArchiveSkipped(n)`(ko·en `ArchiveSkipped`), `ArchiveCollection::nested_failed()`·`skipped_total()`(위험한 이름 + 2단계 중첩 + 열지 못한 안쪽 압축: 손상·암호·256개 초과). UI는 압축을 열 때 한 번, 목록 잘림 알림이 없을 때만 띄운다(Esc나 이동으로 사라지는 기존 알림 규칙 그대로). 단위는 "항목"이고 안쪽 압축 하나가 실패하면 1로 센다(그 안의 이미지 수는 모른다).
6. **M-8 솔리드 복사:** `cut`이 `Arc<Vec<u8>>`를 받아 앞쪽만 읽는 경우가 아니면 `Arc::try_unwrap`으로 옮긴다. 캐시 밖 큰 항목은 소유자가 하나라 복사 없이 넘어간다(순간 2배 해소). 캐시에 있던 항목은 공유라 전과 같이 복사한다. 시험: 같은 버퍼 포인터.
7. **L-13:** `want.saturating_sub(have)`, `Read`가 버퍼보다 많이 읽었다고 하면 `min`으로 자른다(무한 루프 제거). 시험: 거짓 길이 `Read`.
8. **L-1·L-2·L-8:** 짝이 실패하면 상태 줄이 "12 / 120"; `resort`·`on_scan`이 `lone`을 풀고 `resort`는 `sync_partner`도 부른다(정렬 뒤 짝이 옛 이웃으로 남던 것까지 같이 고침); 업로드 실패 칸을 **목록**으로 바꿔(상한 8) 두 자리의 같은 프레임 실패가 서로 덮어쓰지 않는다. 시험: 상태 줄·정렬 뒤 재짝·한 프레임 두 실패. `on_scan`의 `lone` 해제는 한 줄이라 별도 시험 없이 `resort`와 같은 근거로 고쳤다(폴더 스캔 시험은 디스크 필요).
10. **성능 기록(평가 MED):** `scripts/bench-spread.sh`(제어 채널 `state` 폴링·`wait4` 최대 RSS)로 두 쪽 보기 첫 화면 시간과 P6(두 장)을 재서 performance.md에 적었다: 24 MP 세로 쪽 한 장 199 ms → 두 쪽 214 ms(중앙값), 최대 RSS 579 → 792 MiB. 100 MP 두 장·실화면 제시 시간은 미측정.
9. **L-3·L-4(쉬운 것, 같이 고침):** `Spread::len/is_empty`를 `pages()`로, "10장" 주석을 코드(10쪽)에 맞춤.

## D-59 M4 수정 3회차: 건너뛴 것(이월, 근거)

- **M-1 `SecondSlot` 필드 맞바꿈 → `[TexSlot; 2]`, M-2 `draw` 265줄·`app.rs`·`renderer.rs` 분할, M-3 짝 재생 복붙:** 회귀 시험은 이미 있어 안전하게 할 수 있으나 `app.rs`·`anim.rs`를 크게 건드리는 구조 정리이고 이번 회차의 동작 수정과 섞으면 diff를 읽기 어렵다. **M4c 시작 전에 한 번에** 한다(리뷰도 같은 권고). 그 사이 위험: `texture_id` 안에 `?`/early return이 생기면 슬롯이 뒤바뀐 채 남는다(지금은 없음).
- **M-5 `sync_partner`의 세대 올림:** 짝이 캐시 상한에 막혀 거절됐다가 다시 짝이 될 때만 일어나고 결과는 중복 디코드 한 번(CPU 낭비)이다. 서비스에 "키 하나만 끝난 목록에서 빼기" API가 필요해 서비스 변경이 따른다 → M4c 이후.
- **M-6 `ViewMode::Spread` payload 사본:** `apply_spread_options`·`set_options`·`fresh_view_state`가 맞춰 주고 시험이 있다. 단위 variant로 바꾸면 설정·명령·UI에 걸쳐 손이 많이 간다 → M-1·M-2와 같은 정리 때.
- **L-5(`bundle` 할당)·L-6(둘째 자리 매 프레임 `Arc`)·L-7(둘째 렌더러 지연 생성):** 측정된 문제가 없다(쪽이 최대 2개, 프레임당 작은 할당). L-7은 시작 비용이 보이면 한다.
- **L-9 GPU 없는 시험 공백(둘째 렌더러 슬롯 라우팅·`ClearSecondCallback`, 짝 업로드 실패 UI 시험):** 어댑터가 있는 기기에서만 도는 시험이라 이 세션에서 만들 수 없었다. 실기기 M4-09·M4-13 몫(`docs/checklists/device-checklist.md`).
- **L-10~L-12(archive 정리·중복 제거·생성자 3단·시험 전용 공개 API), L-14(시험의 벽시계 의존):** 동작 결함이 아니고 변경 범위가 넓다. L-14는 이번에 추가한 시험은 시간 상한을 넉넉히(1~2초) 두어 느린 CI에서 흔들릴 가능성을 줄였다(`two_requests…`는 가짜 백엔드 지연 60 ms, 마감 2 s).
- **L-14 중 `fetch`의 5 ms 폴링:** 동작은 맞고 깨어남 횟수만 많다. `wait_timeout_while`로 바꾸는 것은 성능 측정 뒤.

## D-60 M4 사용자 판단 대상(평가가 올린 것)

- **RTL에서 방향키 의미 미반전(D-56):** 일본 만화 독자에게는 `→`가 읽는 방향과 반대다(`Space`·`PgDn`은 다음). 선택지: (a) 지금처럼 유지, (b) 맞춤 상태에서만 반전, (c) 설정 하나. 이번 회차는 건드리지 않았다. M5 전에 정할 것.
- **두 쪽 보기에서 `Level::Full` 미사용(D-54):** 4000 px 이상 스캔을 200%로 보면 흐리다. 실기기 M4-09 결과를 보고 정한다.
- **두 쪽 보기 첫 화면은 두 장 디코드가 모두 끝나야 나온다(D-54):** 한 장이 아주 느리면(100 MP) 이미 있는 리드도 안 보인다. 일정 시간 뒤 리드만 보여 주는 폴백은 제품 판단이다. 측정은 performance.md의 두 쪽 보기 행.
