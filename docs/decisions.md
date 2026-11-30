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
| D-83 | M6a 썸네일 서비스·캐시 | 잠정 채택 | `core/thumb/`: 긴 변 ≤ 256 px RGBA8(방향 적용), `DecodeService` 인스턴스 하나 재사용(작업자 2, 전용 진행 중 예산 256 MiB) + 앞단 스레드, 메모리 LRU 64 MiB(`MemoryBudget` 밖), 디스크 캐시 `설정 폴더/thumbs/`(256 MiB·10,000개, 항목당 파일 하나, 압축 안 항목은 저장 안 함). 새 의존성 없음. JPEG 축소 디코드·EXIF 썸네일은 쓰지 않음(측정으로 충분) | 낮음 |
| D-84 | M6a 폴더 감시 = 폴링(`notify` 미채택) | 잠정 채택 | 1초 폴링 서명(폴더 이름 해시·개수 / 압축 파일 지문) + 디바운스(마지막 변화 뒤 ≥ 300 ms, 최대 5초) + 30초 강제 훑기. `notify` 8.2.0은 CC0-1.0(허용 목록 밖)·fsevent-sys 등 FFI·네트워크 폴더 이벤트 없음으로 쓰지 않았다 | 낮음 |
| D-85 | M6a 비동기 스캔·다시 훑기 병합 | 잠정 채택 | `ScanTask`(작업 스레드·첫 N개·취소·지연 주입 훅), `Viewer::scanning`·`on_scan_progress`, `FileList::apply_rescan`·`Viewer::on_rescan_folder/entries`(증분 병합, 보던 파일 유지, 사라지면 이웃+알림, 지문 바뀌면 캐시 무효화·재디코드) | 낮음 |
| D-86 | M6a 탐색 확장 | 잠정 채택 | 다음/이전 폴더·압축(`Cmd/Ctrl+↓↑`, 형제 찾기는 UI가 작업 스레드에서), 무작위 다음/이전(`N`/`Shift+N`, 가방 셔플·히스토리 1,000·시드 가능 xorshift64*), 파일 관리자 순서(`Alt+4`, 순수 Rust 근사), 설정 `keep_sort`·`watch_folder`·`thumb_disk_cache` | 낮음 |
| D-87 | M6a 이월 처리 | 잠정 채택 | D-82 압축 항목 4 MiB 잘림 알림 해소, 7z 파일 수(D-52)는 `sevenz-rust2` 0.25.0에 훅이 없어 이번에도 최소 파서 안 함(근거 재기록), L-1(프로브 5초 마감·waker 패닉·큐 비우기)·L-2(reset 세대) 해소, D-72 비현재 장 실패는 상태 줄 개수로 알림 | 낮음 |
| D-88 | M6a 이월·미완(M6b 몫 포함) | 잠정 채택 | UI 연결(썸네일 패널·감시·ScanTask 전환·설정 UI)·스크린샷·`--bench-thumbs`·제어 채널 state는 M6b. 코어 쪽 미구현·한계는 D-88 절 | 낮음 |
| D-89 | M6b 썸네일 띠·파일 선택창: 상태·명령·키 | 잠정 채택 | 띠 = 옵션 `thumb_strip`(저장), 선택창 = 세션 값(코어 `Viewer`가 커서·한 줄 칸 수를 쥠). 명령 14개(`ui.thumbs` `L`, `ui.picker` `Cmd/Ctrl+L`, `picker.*` 8행(방향·Home/End·Enter·Esc, 열려 있을 때만), `nav.goto`(클릭), `list.watch` `Alt+F`, `ui.thumb_cache` `Alt+T`, `ui.thumb_cache_clear` `Alt+Shift+T`), 모두 원격 불가. 설정 창은 없고(앱에 설정 UI가 원래 없다) 명령·키·도움말이 설정 UI다 | 낮음 |
| D-90 | M6b 패널 구현: 가상화·텍스처 풀 ≤ 64·접근성·뷰포트 | 잠정 채택 | 보이는 칸 + 여유만 `ThumbService`에 요구(서명이 같으면 안 보냄), 칸 크기를 키워 보이는 칸 ≤ 64 보장, egui 텍스처 풀 ≤ 64(LRU), `Panel::bottom`이 보기 영역을 줄임, 칸마다 `ListBoxOption` 이름·실패·만드는 중 표시 | 낮음 |
| D-91 | M6b 감시·스캔 연결과 알림 | 잠정 채택 | UI 스캔을 `ScanTask`로 교체(첫 200개 먼저), 감시 신호 → 다시 훑기(폴더는 `ScanTask`, 압축은 다시 열기) → `on_rescan_*`, 지문이 바뀐 소스는 텍스처만 놓고 요구를 다시 보냄(`ThumbService::invalidate`는 부르지 않는다), `set_default_sort`는 시작 때 설정 값 | 낮음 |
| D-92 | M6b 제어 채널·스크린샷·P8 벤치 | 잠정 채택 | `state.thumbs` 읽기 전용, `--picker`·`--bench-thumbs`, 스크린샷 5장, P8 앱 몫 수치(콜드 159 ms·디스크 적중 10 ms) | 낮음 |
| D-93 | M6b 시험 정정·이월 | 잠정 채택 | 흔들리던 UI 시험 정리, M6b에서 못 한 것(선택창 이름 검색 칸 등) | 낮음 |
| D-94 | M6 수정 2회차: 썸네일 서비스 선형화·패닉 방어·세대 의미 | 잠정 채택 | 디코드가 끝날 때마다 요구 전체를 훑던 제곱 시간을 없앰(요구가 바뀔 때만 훑고 디코드 서비스에는 앞쪽 16개만 맡김), 앞단 스레드 `catch_unwind`(항목·바퀴·waker), 세대 변경 = 메모리·실패 기록 버리고 다시 만듦, 바쁨·시간 초과 실패는 영구가 아님, LRU 항목당 +256 B | 낮음 |
| D-95 | 썸네일 디스크 캐시를 캐시 위치로(M-4) | 잠정 채택 | macOS `~/Library/Caches/tailview/thumbs`, Windows `%LOCALAPPDATA%\tailview\thumbs`, 그 밖 `$XDG_CACHE_HOME`·`~/.cache`. `TAILVIEW_SETTINGS_DIR`가 있으면 그 아래 `thumbs/`. 명령 문구에 "사진 축소본 저장" 안내. 이동식·네트워크 볼륨 제외 옵션은 이월 | 낮음 |
| D-96 | 디스크 캐시 방어·삭제 연동(M-5, L-1, L-2) | 잠정 채택 | 슬롯을 `O_NONBLOCK`·`O_NOFOLLOW`로 열고, 파일 0600·기존 폴더는 0700으로 조임, 앱에서 지운 사진의 썸네일은 `Effect::ForgetThumb`로 메모리·디스크에서 제거 | 낮음 |
| D-97 | 감시·다시 훑기·탐색 보강(M-2, M-3, L-7~L-9, L-12, L-13) | 잠정 채택 | `FolderCollection::incomplete`(읽기 실패는 "사라짐"이 아님), 다시 훑기 최소 간격 max(2 s, 마지막 훑기×10), 감시 주기 하한 250 ms, 형제 찾기 취소·지원 안 하는 압축 건너뜀, 되돌린 파일은 훑기 시작 시점(`delete_epoch`)으로 구분, 벤치 임시 폴더 | 낮음 |
| D-98 | M6 수정 2회차 이월 | 잠정 채택 | 하지 않은 LOW(L-3·L-4·L-10·L-11·L-14, 평가 7·9)와 근거 | 낮음 |
| D-99 | M6 수정 3회차 | 잠정 채택 | 같은 길이로 바뀐 목록에서 썸네일 요구 서명이 못 알아보던 HIGH 수정(`list_changed`), 창에서 끝난 항목 건너뛰기, `catch_unwind` 시험 구멍 메움, 다시 훑기 시작 실패 알림·재시도, ForgetThumb UI 시험, `job_tests` 문으로 결정화. 리뷰 M-2·M-3·M-5·M-6·M-7과 LOW는 이월 | 낮음 |
| D-100 | M8a 파일 관리 구조 | 잠정 채택 | 코어 `fileops/`(계획 `Plan`→실행 `run`→결과 `Report`, 작업 스레드 `FileOpTask`), `Viewer`는 `Effect::RunFileOp`을 내고 `on_fileop_done`으로 결과를 받아 목록·캐시·북마크를 고친다. 목록이 바뀌면 `Effect::ListChanged`+`Viewer::list_revision()`(M6 H-1). 새 의존성 없음 | 낮음 |
| D-101 | 쓰기 안전·덮어쓰기 금지 | 잠정 채택 | 같은 폴더 임시 파일(`create_new`, `.tailview-tmp-…`) → 쓰기 → `sync_all` → (선택) 되읽기 검증 → **하드 링크로 확정**(이미 있으면 `AlreadyExists`, 링크가 안 되는 파일 시스템은 존재 확인 뒤 rename). 이름 겹침은 ` (2)`.. 접미사, 목적지가 링크면 따라 쓰지 않음. 다른 볼륨 이동 = 복사+검증 뒤 원본 삭제(원본이 바뀌었으면 사본을 버리고 원본 보존) | 낮음 |
| D-102 | 이름 검증·이름 바꾸기(K2) | 잠정 채택 | `validate_file_name`(빈 이름·`.`/`..`·구분자·금지 문자·bidi·예약 이름·끝 점/공백·255바이트), 압축 항목 이름은 `sanitize_entry_name`으로 평평하게. 확장자 없이 입력하면 원래 확장자 유지, 대소문자만 바뀌면 임시 이름을 거친 두 번 바꾸기, 덮어쓰기 금지. 묶음(RAW) 짝 이름 바꾸기는 이월 | 낮음 |
| D-103 | 완전 삭제(K1)·휴지통 없음 | 잠정 채택 | `Shift+Delete`→확인(`ConfirmDelete.permanent`): **Enter = 취소**, 확정은 `Shift+Enter`(`file.delete_permanent_confirm`) 별도 명령. 휴지통이 없는 위치(`ErrorKind::NoTrash`)는 알림 + 완전 삭제 확인으로 바꿔 다시 묻는다(기본 취소). 확인 뒤 파일이 바뀌면(크기·mtime·신원) 지우지 않음. 긴 경로는 `long_path`(Windows `\\?\`) | 낮음 |
| D-104 | 사진 보관함 4곳(K3) | 잠정 채택 | 설정 `library_1..4`·`library_mode`(복사 기본). 쓰기 직전 `usable_dir`로 재확인(설정 파일 값은 믿지 않음), 이동이면 다음 장으로, 같은 폴더·링크·폴더는 거부, 압축 안 항목은 풀어 저장(복사만, 이름 정화·256 MiB)·"옮기기" 모드여도 복사로 알림 | 낮음 |
| D-105 | RAW+JPG 묶기(K4) | 잠정 채택 | 옵션 `group_files`(기본 꺼짐) + 우선순위 `group_priority`(기본 jpg…tiff 뒤 RAW 8종). 목록에 넣을 때(스캔·진행·다시 훑기) 대표만 남기고(지금 연 파일은 항상 남음) 숨은 짝은 삭제·이동 때 디스크에서 찾는다(`members_on_disk`, ≤ 32). 놓은 목록(드롭)은 묶지 않음. RAW는 M9 전까지 목록에 들어오지 않아 지금 효과는 JPG+PNG 짝에서만 보인다 | 낮음 |
| D-106 | 북마크(K5) | 잠정 채택 | 설정 폴더 `bookmarks.txt`(자체 줄 형식, 상한 1,000개·경로 4 KiB·파일 256 KiB), 손상은 `.bak` 보존 + 알림. 압축 북마크 = 압축 경로 + 항목 표시 이름(같은 이름 항목이 둘이면 첫 것). 이름 바꾸기가 북마크를 따라감 | 낮음 |
| D-107 | 외부 편집기(K6) | 잠정 채택 | 최대 5개, `validate_editor`(절대 경로·있는 일반 파일·실행 비트·`.bat/.cmd/.lnk/.com/.vbs/.ps1…` 거부, macOS `.app`은 `open -a`), 인자 틀은 공백 토큰·`{file}`(파일은 정확히 한 인자, `-` 시작이면 `./`), 압축 안은 `TempArea`(0700 폴더·0600 파일·`tailview-<난수>.<이미지 확장자>`, 이름은 경로에 안 씀). 난수는 std `RandomState`(getrandom 직접 의존 안 함). **OS 드래그로 다른 앱에 넘기기는 하지 않음**(egui/winit에 드래그 소스 API 없음; 대안 "파일 복사"·"경로 복사"·"위치 열기") | 낮음 |
| D-108 | 클립보드(K7)·클립보드 이미지 열기(A4) | 잠정 채택 | 코어는 `ClipImage`(RGBA8)·`from_clipboard`(0 크기·stride·모자란 데이터·`Limits` 할당 전 거부)·`render_visible`(보이는 영역만 잘라 방향 적용·화면 픽셀 크기)만. 실제 클립보드는 UI(`arboard` 3.7.0, 소스 확인: `Set::file_list` 있음 → 파일 복사 가능, 후보표의 "미지원"은 낡음). 클립보드 비트맵은 **PNG 임시 파일(`TempArea`)로 열어** 일반 디코드·상한 경로를 그대로 쓴다(`SourceId::Memory`는 열 수 없음) | 낮음 |
| D-109 | 보이는 그대로 저장(K8) | 잠정 채택 | `save_image`(PNG·JPEG 92, 확장자가 형식, 메타데이터 없음, 투명은 흰색 합성, 원자적 쓰기, 덮어쓰기는 `replace`로 UI 확인 뒤만, 원본 경로 거부). 한 장 보기에서만(두 쪽·웹툰 제외) | 낮음 |
| D-110 | M8a 키·명령·한계·이월 | 잠정 채택 | 새 명령 30행(전부 원격 불가), 키는 빈 키만(`F2`·`Shift+Delete`·`Ctrl+Shift+1~4`·`Alt+Shift+G`·`Ctrl+D`·`Ctrl+Shift+B`·`Alt+Shift+1~5`·`Ctrl+C` 등). 미완·이월은 D-110 절 | 낮음 |
| D-116 | M9 MSRV 상승 | 잠정 채택 | 워크스페이스 `rust-version` 1.95 → **1.99**(M9b에 jxr, M9c에 avif-decode를 넣는 커밋에서). jxr·j2k-core 1.99, avif-decode 1.98 | 낮음 |
| D-117 | M9a 포맷 의존성 | 잠정 채택 | image `=0.25.10`에 `tiff`·`tga`·`pnm`·`hdr`·`qoi`·`ico`·`exr`, `image_dds =0.7.2`(`default-features = false`, `ddsfile`·`image`), PCX·CgBI 자체 | 낮음 |
| D-118 | M9b 포맷 의존성 | 잠정 채택 | `zune-psd =0.5.1`, `hayro-jpeg2000 =0.5.0`, `jxl-oxide =0.12.6`(+`moxcms`), PSB·32비트 자체. JXR은 `jxr =0.5.2` **조건부**(우리 퍼징 통과 뒤 기본 켬) | 낮음 |
| D-119 | M9c 정지 AVIF | 잠정 채택 | `avif-decode =3.0.0`(`default-features = false`) + rav1d 1.1.0. x86_64 빌드에 nasm ≥ 2.14 필수. deny 예외 3건(avif-parse MPL-2.0, to_method CC0-1.0, paste 경고 무시) | 낮음 |
| D-120 | M9c SVG | 잠정 채택 | `resvg =0.50.0`, `default-features = false` + `text`·`system-fonts`·`svgz`·`raster-images`(`memmap-fonts` 끔), 외부 파일 참조 차단, 크기 상한 | 낮음 |
| D-121 | 애니메이션·grid AVIF, BPG 애니 | 잠정 채택 | M9는 미지원 안내만. BPG(애니 포함) 제외 유지 | 낮음 |
| D-122 | M9 HDR→SDR 톤 매핑(#H3) CPU 경로 | 잠정 채택 | gainforge 추가 안 함. 자체 CPU 연산자 하나(M12 셰이더와 같은 식). D-23의 M9 부분을 대체 | 낮음 |
| D-123 | M9 코덱 특허 위험 | 잠정 채택(사용자 확인 대상) | AVIF·J2K·JXR·JXL·DDS 모두 넣는다. AV1은 무상 허락(AOMedia)과 유료 풀 주장(Sisvel 등)이 공존함을 기록 | 낮음 |
| D-124 | M9a 형식 판별 기준 | 잠정 채택 | 내용(매직)으로만 판별. PNM은 `P1`~`P7` 뒤에 공백 문자, PCX는 128바이트 머리 전부 규격 안, TGA는 푸터 또는 엄격한 머리일 때만. 확장자 목록은 `IMAGE_EXTENSIONS` 한 곳(20개) | 낮음 |
| D-125 | M9a TIFF | 잠정 채택 | 첫 쪽만(쪽 수 표시·쪽 이동은 이월). ICC는 한도를 걸기 전에 미리 읽는다(image 0.25.10 우회). IFD 순환은 오류(Corrupt)로 끝난다 | 낮음 |
| D-126 | M9a 애플 CgBI PNG | 잠정 채택 | 자체 처리: 8비트 RGB·RGBA 비인터레이스만, 줄 단위 스트리밍 필터 복원, 직선 알파로 되돌림. 일반 PNG 경로는 그대로 | 낮음 |
| D-127 | M9a DDS | 잠정 채택 | 첫 면·첫 밉(큐브맵은 첫 면, 3D는 첫 슬라이스). 머리는 `ddsfile`로 직접 읽고 표면은 복사 없이 빌려 `image_dds`로 푼다. 모르는 형식은 `UnsupportedFormat`. 데이터가 모자라면 버퍼 전에 거부 | 낮음 |
| D-128 | M9a HDR→SDR 톤 매핑 식과 f32 계획 | 잠정 채택 | 무릎 0.75 + 확장 Reinhard 어깨(8.0에서 1.0), 채널별, 노출은 선형 배수 인자(기본 1.0). `ImageInfo.float`·`scratch_bytes` 추가 | 낮음 |
| D-129 | M9a EXR | 잠정 채택 | `image` 구현 그대로: 첫 RGB(A) 헤더·최대 해상도·표시 창 크기. 알파는 선형 그대로. DWAA/DWAB·크로마 서브샘플링은 지원 밖 | 낮음 |
| D-130 | M9a ICO | 잠정 채택 | `image`의 선택 규칙(색 깊이 우선, 같으면 면적)을 쓰고 항목 수 상한 256. "무조건 가장 큰 한 장" 자체 선택은 이월 | 낮음 |
| D-131 | M9a PCX | 잠정 채택 | 자체 디코더: 비트×면 곱 ≤ 8 팔레트 + 8비트 3면 트루컬러. 1비트는 검정·흰색, 2~4비트는 머리 팔레트, 5~8비트는 끝의 256색 팔레트 필수 | 낮음 |
| D-132 | M9a 이월·알려진 한계 | 잠정 채택 | 아래 절 | 낮음 |
| D-133 | M9a 2회차: 외부 크레이트가 머리를 읽기 전 머리 상한(HDR·EXR·ICO 안 PNG)과 CgBI 지연 탐색 | 잠정 채택 | 아래 절 | 낮음 |
| D-134 | M9a 2회차: 선언 크기 대비 입력 길이 선검사(TGA·PNM·QOI·HDR)와 DDS 픽셀 수 상한 | 잠정 채택 | 아래 절 | 낮음 |
| D-135 | M9a 2회차: DDS `scratch_bytes` 계수 재확인, 4096² BC6H는 거부(상한 설계) | 잠정 채택 | 아래 절 | 낮음 |
| D-136 | M9a 3회차: 큰 TIFF 메타(IFD 구역 읽기)와 Rust 리뷰 구조 정리 | 잠정 채택 | 아래 절 | 낮음 |
| D-137 | M9a 3회차 이월(리뷰 L1·L6·L8·L9·L11) | 잠정 채택 | 아래 절 | 낮음 |
| D-138 | M9b PSD·PSB·32비트 PSD 경로 | 잠정 채택 | **zune-psd 미채택, 자체 병합 이미지 리더 하나로 통일**(PSD 8/16도 자체). 버전 1·2, 깊이 1·8·16·32, 압축 0~3, 모드 비트맵·회색·듀오톤·색인·RGB·CMYK·Lab. 구역은 길이만 읽고 건너뜀, ICC(리소스 1039)만 추출 | 낮음 |
| D-139 | M9b 스레드·rayon·직접 의존 추가 | 잠정 채택 | JXL은 `JxlThreadPool::none()`(jxl-oxide 기본 `rayon` 기능 끔), JXR는 전용 2스레드 풀(`rayon =1.12.0` 직접 의존). 헤더 검사용 `jxl-bitstream =1.1.0`·`jxl-oxide-common =1.0.0` 직접 의존(이미 전이) | 낮음 |
| D-140 | M9b JPEG XL: 첫 프레임, 색·HDR 경로, 상한 | 잠정 채택 | 아래 절 | 낮음 |
| D-141 | M9b JPEG XR 판정: 기본 켬, MSRV 1.99 실행 | 잠정 채택 | 아래 절 | 낮음 |
| D-142 | M9b JPEG 2000: 8비트 한계, 선검사, ICC 거부 | 잠정 채택 | 아래 절 | 낮음 |
| D-143 | M9b 예약 계수 실측과 알려진 한계(큰 JXL·JP2) | 잠정 채택 | 아래 절 | 낮음 |
| D-144 | M9b 이월·알려진 한계 | 잠정 채택 | 아래 절 | 낮음 |
| D-145 | M9b 2회차: JXL 컨테이너를 우리가 푼다(brob 폭탄), ICC 복원 크기, 오류 종류 분류, 직접 의존 `jxl-color`·`jxl-grid` | 잠정 채택 | 아래 절 | 낮음 |
| D-146 | M9b 2회차: JXL 첫 키프레임 전 프레임 수 상한 32(참조 사슬 스택 오버플로) | 잠정 채택 | 아래 절 | 낮음 |
| D-147 | M9b 2회차: JXL 스플라인 프레임 거부, **JXL은 기본 기능 유지** | 잠정 채택 | 아래 절 | 낮음 |
| D-148 | M9b 2회차: J2K COD·COC 구조 선검사, JXR 타일 수·계수 한도 | 잠정 채택 | 아래 절 | 낮음 |
| D-149 | M9b 2회차: 예약 계수 재실측(D-143 정정), 추적기 한도 사실 | 잠정 채택 | 아래 절 | 낮음 |
| D-170 | M9b 재평가 수정: 애니메이션 JXL 회귀(D-146 정정)·JXR 반정밀·회색 부동소수(D-141 정정)·PSD 투명도(흰 매트·별색)·JXL 노이즈 예약 | 잠정 채택 | 아래 절 | 낮음 |
| D-175 | M9c 재평가 004 수정: `style` 선언 수·기울인 변환 아래 필터·필터 결과 메모리·CSS 필터·`imir` 축(D-153·D-158·D-152 정정) | 잠정 채택 | 아래 절 | 낮음 |
| D-176 | M9c 켠 빌드 사실 정정(abort·시간·메모리 폭탄이 남는다)·퍼징 사실·이월 | 잠정 채택(기본 꺼짐 유지, 사용자 판단 대기) | 아래 절 | 낮음 |
| D-177 | M9c 재평가 005 수정: 선검사를 글자 휴리스틱에서 **파서가 푼 트리 검사(닫힌 목록)**로: 문자 참조·CSS·`use` 누적 변환·패턴 타일·큰 경계 상자·일감 예산, 거부 범주 목록, 못 막는 것 | 잠정 채택(기본 꺼짐 유지, 사용자 판단 대기) | 아래 절 | 낮음 |
| D-179 | 하위 프로세스 격리 디코드 설계(`svg`·`avif`): 자기 재실행 `--decode-worker` + 파이프, 부모 RSS 폴링, 구현 없음 | 잠정 채택(켜는 기본값은 구현 뒤 사용자 판단) | 아래 절, `design/subprocess-isolation.md` | 낮음~중간 |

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
- 안내만: EGG(Rust 구현 없음 → 2026-11-30 unegg가 생겼지만 안내만 유지, D-252), ZPAQ(C++ 바인딩 또는 출처 불명 포팅), RAR(D-09).
- M16 구현 직전 판정(2026-11-30): LZH D-249, CAB D-250, ZIPX D-251, ALZ·ISO·UDF·EGG·ZPAQ D-252.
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

## D-61 M5a 웹툰 모드: 배치·앵커·가상화 규칙(잠정 채택)

- **선택지:** (a) 장마다 독립 스크롤 영역(egui `ScrollArea`)에 맡긴다(위치 고정·가상화가 UI에 흩어져 코어 시험이 안 된다). (b) **코어의 순수 함수 + `Viewer`의 앵커 상태(채택).** (c) 장 하나의 `Viewer`를 N개 둔다(상태·예산·재생이 N배, 한 장 보기와 코드가 갈라진다).
- **배치(`core/view/webtoon.rs`, 상태·시간·디코드 없는 순수 함수, 표 시험):** `Strip::build(n, 비율(i), 폭, 간격)`이 윗선 목록을 만든다. 장 높이 = 높이/너비 비율 × 폭, **최소 1 px**(납작한 이미지 수천 장이 한 화면에 걸리는 것 방지). **크기를 모르는 장은 아는 장 비율의 중앙값**(짝수 개면 위쪽 가운데), 하나도 모르면 기본 비율 2.0. 쓸 수 없는 비율(0·음수·NaN·무한)은 모르는 것으로 보고, 폭·간격은 유한 값으로 정리한다(상한 1e7·1e6). **위치는 `f64`**: 20만 장 × 65,535 px 합계(≈1.3e13 px)에서 `f32`(24비트)는 수십 px 단위로 뭉개진다(시험이 소수 둘째 자리까지 왕복을 단언).
- **앵커:** 스크롤 위치 = `ScrollAnchor { index, px }`("화면 맨 위선이 index번 장 윗선에서 px 아래"). 절대 위치 `y`는 줄이 바뀔 때마다 앵커에서 계산한다. 그래서 **위쪽 장의 높이가 추정 → 확정으로 바뀌어도 앵커 장은 화면에서 제자리**이고 스크롤 위치(`y`)만 보정된다. 앵커 장 자신의 높이가 바뀌어도 장 윗선은 그대로(장 안 오프셋은 px 그대로). **창 폭 변경은 오프셋을 폭 비율로 곱한다**(알려진 장 높이가 폭에 비례하므로 장 안 상대 위치가 같다). 간격 변경은 장 안 오프셋을 그대로 두고, 모드 전환은 같은 장의 맨 위(`px = 0`)다(한 장 보기의 확대·이동 오프셋은 웹툰으로 가져오지 않는다). 기준선을 화면 맨 위로 한 이유: "현재 장"(상태 줄 "37 / 1000"·제목·삭제 대상)·"다음 장 맨 위로" 이동과 같은 선이라 개념이 하나다. 단점: 장이 반 넘게 지나가도 그 장이 현재다.
- **가상화(`window`):** 보이는 장 + 위아래 **한 화면** 여유, 합계 최대 **16장**(`WEBTOON_MAX_PAGES`; 보이는 장이 우선이고 남는 자리는 아래쪽부터 번갈아 채운다). 보이는 장이 16을 넘으면(아주 납작한 장) 위에서 16장만 다룬다. 창을 벗어난 장은 이미지(`Arc`)를 내려놓고 캐시는 거리 순으로 비운다(`refresh_distances`의 거리 창을 웹툰 창으로 넓혔다).
- **옵션·설정:** `ViewOptions.webtoon`(켬), `webtoon_gap`(논리 px, 0~400, 단계 0·8·16·32·64·128·256·400), `webtoon_width`(창 폭 대비 %, 10~400, 단계 25·33·50·66·75·100·125·150·200·300·400). 설정 키 `webtoon`·`webtoon_gap`·`webtoon_width`(버전 1 그대로, 범위 밖은 상한·하한으로, 잘못된 값은 항목별 기본값). **웹툰이 두 쪽 보기보다 앞서고**(`ViewMode::Webtoon`), 두 쪽 옵션 값은 기억만 한다.
- **한계:** 줄 재구성이 O(n)이고 크기 도착마다 한다(측정: release 1000장 71 µs, 20만 장 4.3 ms). 프레임당 갱신은 값 비교뿐이다(0.1 µs). 한 화면에 16장을 넘게 걸치는 납작한 장은 위 16장만 그려진다.
- 되돌리는 비용: 낮음(웹툰은 새 파일 둘 + 옵션 세 개, 한 장·두 쪽 경로는 분기 몇 곳).

## D-62 M5a 웹툰: 디코드 요구·크기 조회·변경 감지·애니메이션(잠정 채택)

- **요구:** 보이는 장(`Visible`, 위에서부터) → 아래 여유(`Next`) → 위 여유(`Prev`, 가까운 쪽부터), 모두 `Level::Screen`. `Level::Full`은 쓰지 않는다(한 장 단위라 맞지 않다; 두 쪽 보기와 같다). 현재 장(화면 맨 위선의 장) = `list.current` = `source` = `image`라 상태 줄·제목·삭제·이름 표시는 그대로 쓴다. 캐시가 거절한 장은 쥐지 않는다(예산 밖 메모리 방지; 현재 장만 한 장 보기처럼 예외). 시험: 1000장에서 스크롤하며 요구가 늘 16장 이하·현재 장 근처, 벗어난 장은 요구하지 않음, 캐시 3 MiB·1000장 400번 이동에서 `used(Cache) ≤ 상한`·쥔 장 ≤ 16.
- **`Level::Screen` 한도(`screen_max_side`):** 웹툰은 폭에 맞춘 **긴 세로 이미지**라 창 크기 기준 한도(≈ 창 긴 변 × 1.5)로는 가로가 뭉개진다. 창 안 장들의 (추정 포함) 표시 높이 중 가장 긴 것을 물리 픽셀로 바꾼 값을 쓴다(1024~16384). 디코더는 줄이기만 하므로 원본이 더 작으면 그대로다. 한계: 한 번 요구의 한도가 하나라서 창에 아주 긴 장이 하나 있으면 다른 장도 원본 해상도까지 내려와 폭 대비 과해질 수 있다(캐시 상한·장당 상한이 막는다). 16384 px을 넘는 장은 그만큼으로 줄어 흐려진다(타일 경로의 `Full` 디코드는 한 장 단위라 쓰지 않았다) → 실기기 M5 확인.
- **크기 조회(`core/probe.rs`, `SizeProbe`):** 먼 장의 높이를 모르면 스크롤 길이·위치가 추정에 머문다. 스레드 하나가 대기열(앞쪽 먼저)의 파일 머리 64 KiB만 읽어(`SourceReader::open_with` + `Decoder::probe`, 디코드 서비스와 같은 열기 검사·시간 상한) 헤더의 크기를 낸다. 픽셀·예산 없음, 실패(깨짐·모르는 형식·없음·폴더)는 조용히 건너뛴다(디코드가 오면 거기서 오류가 보인다). **압축 안 장은 조회하지 않는다**(풀어야 해서 디코드와 같은 비용이고 압축 읽기 경로를 이중으로 걸게 된다; 가까운 장은 디코드가 크기를 낸다). 헤더의 크기는 EXIF 방향 적용 전이라 90° 회전 사진은 디코드가 올 때 맞춰진다(앵커가 화면을 붙든다). 뷰어 쪽: `probe_wanted(max)`(현재 장에서 가까운 순·같으면 아래 먼저, 앞뒤 256장 안, 일반 파일만, 모르는 장만) → `SizeProbe::set_wanted` → `poll` → `on_probed`. 같은 장은 다시 조회하지 않는다(`tried`, 4096개 넘으면 비움; `reset`).
- **변경 감지(작업 중 파일 갱신):** `tick_webtoon(now)`가 **1초 주기**로 보이는 장의 `FileStamp`(길이·수정 시각)를 `stat`으로만 본다(`source::stat_stamp`: 거부 경로·일반 파일 아님·읽기 실패는 변화 없음으로 본다). 바뀐 장은 목록 지문을 갱신하고 캐시·쥔 이미지·재생을 내려놓고, **새 세대**로 요구한다(서비스가 끝난 것으로 아는 옛 결과를 버림; 캐시에 있는 다른 장은 요구에서 빠져 다시 풀지 않는다 — 시험이 요구가 바뀐 장 하나임을 단언). 한계: 폴더 감시(새 파일·삭제)는 M6. 압축 안 장은 감시하지 않는다. 진행 중이던 다른 장 디코드도 새 세대 때문에 한 번 취소·재시작될 수 있다(낭비일 뿐).
- **애니메이션(#F4):** 보이는 장 중 위에서부터 **최대 4장**(`WEBTOON_ANIM_SLOTS`)만 재생한다(애니메이션 장당 스레드 하나, 스택 16 MiB). 링 몫은 **고정 캐시/4/4**라 스크롤로 재생 장이 늘고 줄어도 다시 시작하지 않는다(한 장 보기 캐시/4, 두 쪽 장당 캐시/8과 같은 합산 상한 캐시/4). 한 프레임이 몫에 안 들어가거나 예산을 못 잡으면 그 장은 정지 화면이다(시험: 캐시 512 B에서 전부 정지·예산 초과 없음). 화면 밖으로 나간 장은 재생 상태를 놓아 풀기 스레드가 멈추고 예산이 돌아온다. 재생·정지·프레임 이동 명령은 재생 중인 모든 장에 걸린다.
- 되돌리는 비용: 낮음~중간(`probe.rs`·`webtoon_view.rs`는 새 파일, 요구 창·애니메이션은 기존 함수 안의 분기).

## D-63 M5a 웹툰: 명령·키·이동 규칙(잠정 채택)

- **명령 5개(모두 원격 불가: 보기 방식 변경은 D-43 규칙, 도움말·i18n 자동):** `view.webtoon` `M`(웹툰 모드), `view.webtoon_gap_up` `Alt+]`·`view.webtoon_gap_down` `Alt+[`(간격 단계), `view.webtoon_width_up` `Alt+→`·`view.webtoon_width_down` `Alt+←`(폭 배율 단계; 웹툰에서만 켜짐). 이 앱 키 표에서 비어 있던 조합이다(경쟁 앱의 키를 보지 않았다; 시험이 세 모드 모두에서 키가 한 명령에만 걸림을 단언).
- **웹툰에서 기존 명령의 뜻(`webtoon_execute`가 가로챈다):** `Pan`·`↑↓`(키 한 번 = 64 px × 휠 속도 %, "스크롤 속도 설정 재사용")·`PageUp/Down`·`Space`(한 쪽 = 창 높이의 90%)·`Home/End`(맨 위·맨 아래; `MoveTo` 위·아래도 같다) = **스크롤**. `Next/Prev`(→·←는 가로로 밀 수 없을 때, Shift+→/PgUp 10장) = **다음·이전 장의 맨 위로**(쪽 중간에서 뒤로는 먼저 이 장의 맨 위; 줄 끝(최대 스크롤)에서 멈추고 `has_next`는 거짓). `+/-`·`ZoomIn/Out`·단계/미세 확대·`ZoomAt`(Ctrl+휠·핀치) = **폭 배율**(단계 표를 오르내림, `ZoomAt`은 곱하기), `Fit`·`Actual`·`FitWidth`·`FitHeight`·`ResetView` = 폭 100%, `MoveTo` 좌우 = 가로 위치. 폭이 창보다 넓으면 가로로 밀 수 있다(`pannable_x`). **회전·뒤집기·창 맞추기는 웹툰에서 아무 일도 하지 않는다**(장마다 크기가 달라 뜻이 없다). **휠·트랙패드는 UI가 `Pan` 명령으로 보낸다**(5b; 코어는 `Pan`의 y를 세로 스크롤로 받는다).
- **키 표 변경:** `PageUp`·`PageDown`은 웹툰에서만 스크롤(`webtoon.page_up/down` 행이 `nav.prev/next`보다 앞서고 웹툰일 때만 켜짐)이고 한 장·두 쪽 보기는 그대로 이전·다음 사진이다. 그래서 **공유 키가 5개 → 7개**가 됐다(시험 갱신). 웹툰에서는 `Space`가 스크롤이라 재생·정지를 `P`(`anim.play_pause` 행)로도 건다(한 장 보기에서는 `Space`가 그대로 먼저 재생·정지).
- 되돌리는 비용: 낮음.

## D-64 M5a 구조 정리(M4 리뷰 M-6·M-3)

- **M-6 `ViewMode` payload 제거:** `ViewMode::{Single, Spread, Webtoon}`(단위 variant). 오른쪽→왼쪽·표지 따로는 `ViewOptions`가 단일 출처이고 `bundle()`은 `options.rtl`을 읽는다. `keys_mode()`와 `ALL_MODES`의 `Spread{false,false}` 우회가 사라졌다(키 표는 모드별 정확히 일치). 바뀐 시험: `spread_view_tests`(모드 값 비교를 단위 variant로, 키 시험의 모드 목록에 `Webtoon` 추가), UI `tests/spread.rs`(같은 비교). 이유: 타입이 바뀜. 단언의 뜻은 그대로다.
- **M-3 재생 상태 목록:** `Viewer.anim`·`Partner.anim` 두 칸과 리드/짝 복붙 함수쌍(`sync_anim`/`sync_partner_anim`, `tick_*`, `anim_apply`의 두 블록)을 **`anims: Vec<AnimSlot{source, state}>` 하나와 `sync_anims`·`tick_animation`·`anim_apply`의 한 루프**로 합쳤다. 리드·짝·웹툰의 보이는 장이 같은 코드를 탄다(`wanted_anims`가 지금 재생해야 할 (소스, 핸들)을 낸다). 기존 접근자(`animation_frame`·`partner_animation_*`·`animation_status`)는 소스로 찾아 그대로 동작하고 `animation_frame_of`·`animation_status_of`가 더해졌다. 기존 애니메이션 시험(한 장·두 쪽 합산 상한·쌍 전환)은 **무수정으로 통과**한다. 동작 차이 하나: 쌍 바꿈 때 놓는 시점이 "짝 구조체가 버려질 때"에서 `release_partner_anim`·다음 `tick`으로 옮겨졌다(`forget_images`는 즉시 비운다).
- **M-1 (`SecondSlot` → N슬롯 `TexSlot`)·M-2 (`draw()` 분할, `app.rs`·`renderer.rs` 800줄 안팎)는 UI 크레이트라 5b로 넘긴다**(이번 5a에서 건드리지 않았다).
- 되돌리는 비용: 낮음.

## D-65 M5a 미결·사용자 판단·알려진 한계

- **사용자 판단(잠정 채택 후 계속):** (1) 웹툰 기준선을 화면 맨 위로 한 것(D-61) — 읽는 사람은 화면 가운데 장을 현재로 느낄 수 있다(상태 줄 숫자가 한 박자 늦게 보임). (2) `Alt+→/←`를 폭 배율에 쓴 것(macOS에서 단어 이동과 겹치지만 앱에 글자 입력 칸이 없다) — 맘에 안 들면 키 표 한 줄. (3) 폭 100%가 기본이고 `Fit`류가 100%로 돌린다. (4) D-60 이월(RTL 방향키 의미)은 웹툰과 무관해 건드리지 않았다.
- **한계:** 압축 안 웹툰(CBZ)은 크기 조회가 없어 먼 장 높이는 추정이다(디코드가 오는 대로 앵커가 보정). 폴더 감시 없음(M6). 한 화면에 16장을 넘게 걸치는 납작한 장은 일부만 그린다. 16384 px을 넘는 긴 장은 줄어든다(D-62). 아주 많은 장(20만)에서 크기 도착마다 줄 재구성 4.3 ms. 삭제(`Delete`)는 `show_current` 경로로 웹툰에서도 현재 장 기준으로 동작하도록 훅을 걸었으나 웹툰 전용 시험은 없다. 회전·뒤집기는 웹툰에서 막혔다.
- **5b로 넘기는 것:** 렌더러 N슬롯(`TexSlot`)·`draw()` 분할(D-64), UI가 `layout()`의 N개 `Placement`를 그리기, 웹툰 휠 → `Command::Pan`, `webtoon_pages()`로 자리 표시, 매 프레임 `tick_webtoon(now)`와 `webtoon_check_due(now)`로 재그리기 예약, `SizeProbe` 연결(`probe_wanted` → `set_wanted` → `poll` → `on_probed`; 목록을 새로 열면 `reset`), `animation_frame_of(source)`로 보이는 애니메이션 장의 프레임 올리기, 스크린샷·P9 측정·실기기 체크리스트.

## D-66 M5b 텍스처 슬롯 풀(`TexSlot`)·페이지 그리기(M4 리뷰 M-1·M-2, 잠정 채택)

- **구조:** 렌더러는 `SlotPool`(`CallbackResources`에 하나; 슬롯 0은 `install`이 만들고 나머지는 처음 쓸 때 슬롯 0과 **파이프라인·샘플러를 나눠 쓰는** 빈 `ImageRenderer`를 만든다. `SLOT_COUNT = WEBTOON_MAX_PAGES = 16`, 밖의 번호는 무시). `ImageCallback { slot }`·`ClearCallback { slots }`가 번호로 가린다(`SecondRenderer`·`ClearSecondCallback`·`second: bool` 삭제). 앱은 `slots: [TexSlot; 16]`(슬롯마다 `source`·`shown`·`shown_frame`·`image_gen`·GPU 예약 `gpu`/`gpu_prev`/`gpu_bytes`·`gen_at`·`first_paint`·`paints`)와 `next_gen`(이미지 번호 발급기: **슬롯 사이에서 유일**하다. 예전 `SECOND_GEN_BASE = 1<<62` 우회 삭제). `swap_slots`·`in_second` 삭제. 업로드 실패 알림은 번호로 슬롯을 찾아 그 슬롯이 보여 주던 `source`의 실패로 올린다.
- **슬롯 배정(`assign_slots`, 순수 함수·표 시험):** 한 장·두 쪽 보기는 자리 고정(리드 = 슬롯 0, 나머지 = 1…; RTL로 짝이 왼쪽이어도 리드는 0이라 넘김 벤치·시험이 읽는 슬롯 0이 그대로), **웹툰은 같은 장을 쥔 슬롯 그대로 + 새 장은 비는 가장 낮은 슬롯**(스크롤해도 보이는 장의 텍스처를 다시 올리지 않는다). 이번 프레임에 안 쓰인 슬롯은 텍스처·예약을 놓고 `ClearCallback`을 한 번 낸다(웹툰에서 벗어난 장·두 쪽 보기 끝·이미지 닫음이 같은 코드).
- **동작 차이(둘, 둘 다 의도):** (1) `Full` 예약 실패 때 `deny_full`로 축소본으로 돌아가는 분기를 **`image.level == Full`일 때만** 탄다(M4 리뷰가 지적한 "둘째 슬롯에서 리드의 `deny_full`이 불릴 수 있다"를 없앰). (2) 두 쪽 보기에서 **짝이 아직 안 와 `layout()`이 비는 동안 리드의 슬롯도 놓인다**(예전엔 `viewer.image()`가 있으면 리드 텍스처를 남겼다). 짝이 오면 리드를 다시 올린다. 새 쌍으로 넘길 때는 어차피 새 이미지라 차이가 없고, 같은 쌍에서 옵션을 바꿔 짝이 잠시 비는 드문 경우에만 한 번 더 올린다.
- **시험 변경(무수정 통과가 기준이었으나 필드 경로가 바뀜):** `app/tests.rs`·`tests/nav.rs`·`tests/spread.rs`·`tests/bench.rs`의 `h.app.shown`·`image_gen`·`gpu`·`paints`·`second.image_gen` → `h.app.slots[0].…`·`slots[1].image_gen`(단언의 뜻은 그대로). `renderer/tests.rs`: `ImageCallback { second: false }` → `slot: 0`, `resources.insert(ImageRenderer)` → `SlotPool::new(..)`, `ClearCallback` → `{ slots: vec![0] }`(이유: 타입이 바뀜). **`renderer.rs` 분리 때 `mod tests;` 선언을 한동안 빠뜨려 렌더러 시험이 컴파일되지 않고 지나간 것을 발견해 되살렸다**(시험 수가 204 → 240으로 돌아온 이유; 되살린 시험은 모두 통과).
- **새 시험:** 슬롯 배정 표 2개(고정 역할·웹툰 고정 배정), 렌더러 N슬롯 GPU 시험 4개(슬롯별 독립 업로드·한 슬롯만 비움, 상한 밖 슬롯 무시, 한 슬롯의 실패가 다른 슬롯을 해치지 않음, 여러 슬롯을 한 패스에 각자 자리에 그리기). GPU 어댑터가 있으면 실제로 돈다(`TAILVIEW_REQUIRE_GPU=1`로 확인).
- **파일 분리(M-2):** `app.rs` 1063 → 661줄(`app/canvas.rs` 입력·캔버스, `app/pages.rs` 슬롯·그리기, `app/webtoon.rs` 프레임 연동), `renderer.rs` 972 → 608줄(`renderer/tiles.rs` 순수 계산, `renderer/callback.rs` 콜백·슬롯 풀). `draw()`는 `begin_frame`(끝난 일 반영·시계) → `banners` → 캔버스 → `overlays` → `end_frame`(요구 알림·대화상자·종료)으로 쪼갰다(265줄 → 20줄 안팎).
- 되돌리는 비용: 낮음~중간(슬롯 풀은 한 장·두 쪽 경로와 같은 코드를 타서 되돌리면 M4 구조로 돌아간다).

## D-67 M5b 웹툰 UI 연동(잠정 채택)

- **입력:** 웹툰에서 휠·트랙패드(`smooth_scroll_delta`)는 `Command::Pan`(휠 속도 % 곱, "스크롤 속도 설정 재사용"), 핀치·Ctrl+휠(`zoom_delta`)은 `ZoomAt`(폭 배율). 끌기는 기존대로 `Pan`. 한 장·두 쪽 보기의 휠 = 확대는 그대로. 눌러 반복 허용 목록에 `webtoon.page_up/down`을 더했다(PageUp/Down 길게 누르기).
- **프레임 연동(`app/webtoon.rs`):** 웹툰이면 매 프레임 `tick_webtoon(now)`(바뀌면 다시 그리기) → `webtoon_check_due`로 다음 확인 시각에 다시 그리기 예약(하한 16 ms) → `probe_wanted(64)` → `SizeProbe::set_wanted` → `poll` → `on_probed`. `SizeProbe::reset`은 `Open`·`Close`·`Drop{append:false}`에서. 캔버스의 입력이 바꾼 요구는 같은 프레임 끝(`end_frame`)에서 서비스에 알린다(예전엔 다음 프레임).
- **그리기:** 장마다 `Placement`(= 이미지가 온 보이는 장)를 슬롯에 올려 그리고, 안 온 장은 **조용한 회색 칸**(배경 위 알파 14 흰/검정, 스피너 없음)으로 추정 높이 자리를 채운다. 스크롤바는 기존 옵션(`ui.scrollbars`)을 따르고 웹툰은 세로 막대가 **줄 전체 길이(추정 포함) 안의 스크롤 위치**다(`webtoon_scroll`). 상태 줄은 코어 `status_line`("37 / 1000 …")이 그대로 나온다. 이미지 자체는 코어 `webtoon_image(source)`(새 공개 접근자 + 시험)로 얻고 애니메이션 프레임은 `animation_frame_of(source)`(한 장·짝도 같은 길).
- **아주 긴 장:** 코어가 `Level::Screen`을 최대 16384 px로 디코드하고(D-62), 렌더러는 기존 `TileGrid`(2048 타일, 보이는 타일만 업로드)로 그대로 올린다. 한 장 GPU 예약은 기존 `gpu_bytes_for`(전체 텍스처와 상주 타일 상한 중 작은 쪽)다. **한계:** 16384 px을 넘는 장은 줄어 흐려진다(D-62), 한 장이 `Screen` 한도에서 타일 8개(≈2048×8)를 넘어 상주하려 하면 보이는 칸만 올라간다.
- **크기 조회 수정(코어, 시험 포함):** `SizeProbe::set_wanted`가 **대기열에 넣는 순간** 장을 "조회했음"으로 기억해서, 차례가 오기 전에 부탁 목록이 바뀌면(빠른 스크롤은 프레임마다 바뀐다) 빠진 장이 영영 조회되지 않았다. 이제 **워커가 꺼낸 장만** 기억한다(시험 `a_source_dropped_from_the_queue_before_its_turn_is_probed_when_asked_again`가 고치기 전에 실패함을 확인).
- **한계(2회차 수정 뒤: (1)은 D-71, (2)는 D-69로 해소):** (1) 크기 조회가 영영 실패하는 파일(깨진·모르는 형식)이 가까이 64개 넘게 이어지면 그 뒤 장은 부탁 목록에 못 들어간다(`probe_wanted`가 아는 장만 빼고 앞에서 64개를 고른다; 시도한 장을 코어가 모른다). (2) 업로드가 아니라 **GPU 예약**이 실패한 비현재 장은 코어가 현재 장이 아니면 `rejected`에만 올려서 매 프레임 같은 시도를 되풀이한다(그리지는 못함, 배너 없음). (3) 줌 컨트롤의 배율 표시는 웹툰에서도 `zoom_percent`를 그대로 쓴다(웹툰의 폭 %가 아니다; 스크린샷에서 확인 후 D-68에 기록).
- 되돌리는 비용: 낮음.

## D-68 M5b 벤치·스크린샷 방식과 P9 결과(잠정 채택)

- **`--bench-scroll <폴더> [--seconds N=30] [--speed px/s=3000]`(control 빌드):** 폴더를 열어 웹툰으로 바꾸고 1초 가라앉힌 뒤 일정 속도로 `Pan`(프레임 간격 × 속도)한 다음, 멈춘 뒤 보이는 장이 모두 와서 한 프레임 그려질 때까지(화면 채움)를 잰다. 보고(JSON 한 줄): 프레임 간격(UI 패스 시작 사이)·**프레임 작업 시간**(`draw` CPU + 렌더 스레드 `prepare`(텍스처 올리기) CPU)·**렌더 패스 간격**(이미지가 렌더 패스에 그려진 시각 사이)·못 채운 채 보인 프레임 수·화면 채움·예산 최대 합계·쥔 장·슬롯 수. 최대 RSS·footprint는 `scripts/bench-scroll.sh`가 `time -l`로 잰다. 입력은 `bench_fixtures -- webtoon`(docs/assets.md).
- **창이 합성기에 안 그려지는 세션이면**(이 세션이 그렇다: M3 2차와 같다) 지난 프레임 이후 그려진 것이 없을 때마다 캡처 렌더를 강제한다(JSON `forced_captures`). 이때 프레임 간격에는 캡처 읽기(GPU 동기 대기)가 들어가고 제시·vsync 대기는 빠진다.
- **스크린샷:** 원격 허용 목록(D-43)에는 스크롤이 없으므로 **허용 목록을 건드리지 않고** `nav.next`(다음 장 맨 위로)·`view.zoom_out`(폭 배율 한 단계)으로 장 경계가 보이게 했다. 웹툰 켬·간격·폭은 실행마다 새 설정 폴더의 `settings.txt`에 적는다(`scripts/shots-webtoon.sh`, 입력은 `scripts/make_webtoon_fixtures.py`). 제어 채널 `state`에 읽기 전용 `webtoon {y, total, resident}`를 더했다.
- **스크린샷 결과(`_workspace/gan/M5/shots/`, 직접 봄):** 01 첫 화면(100% 폭, 위 노란 띠·눈금·숫자 1, 상태 줄 "p01.png 1 / 12"), 02 장 경계(폭 50%, 갈색 장 아래 어두운 띠 → 다음 장의 노란 띠와 초록 배경이 틈 없이 이어짐, "2 / 12"), 03 간격 128(첫 장과 둘째 장 사이에 배경색 빈 칸), 04 `view.zoom_out` 3번으로 폭 100 → 50%(02와 같은 배치), 05 CBZ(폴더와 같은 배치; 줄 길이만 추정이라 `total` 7680 vs 폴더 9216). 이상한 점은 보지 못했다. **보지 못한 것:** 스크롤바(기본 꺼짐이라 화면에 없다), 줌 컨트롤의 배율 문구(기본 꺼짐; D-67 한계 (3) 그대로 미확인), 회색 자리 칸(디코드가 빨라 캡처에 안 걸림), 휠·트랙패드의 실제 느낌(헤드리스 시험만).

## D-69 M5 수정 2회차: 실패한 장의 재시도 멎음·캐시 밖 장의 상한 정책(리뷰 H-1·M-4, 잠정 채택)

- **H-1 원인:** 업로드·GPU 예약이 실패한 장이 현재 장이 아니면 코어 `on_failed`가 `rejected`에만 올려 그 장이 `web.pages`에 남았다. 렌더러는 실패 때 이미지를 비우므로 다음 프레임이 같은 이미지를 다시 올려 또 실패하고, 실패마다 `request_repaint`가 다음 프레임을 불러 vsync 속도의 무한 재시도가 됐다(예약 실패도 같은 모양).
- **고침:** 웹툰의 `on_failed`는 현재 장 여부와 무관하게 그 장을 `web.pages`에서 내리고 `WebState.failed`에 올린다. 실패한 장은 창 안에서 캐시에서 다시 쥐지 않고(`webtoon_set_keep`)·새 디코드가 와도 쥐지 않는다(`webtoon_arrived`); **창을 벗어나면 기록을 지우므로 돌아왔을 때 한 번 다시 시도한다**(일시적 GPU 부족 복구). 파일이 바뀌면(`tick_webtoon`) 지운다. 현재 장이면 배너, 그 밖에는 배너 없이 **회색 자리 칸**(`loaded == false`)으로 남는다. 렌더러 콜백은 실패를 **새로 기록할 때만** `request_repaint`한다(칸이 찬 뒤 되풀이돼도 재그리기를 부르지 않는다).
- **한 번 알림은 하지 않았다:** 비현재 장의 실패를 알릴 `Notice`·문구 키(ko/en)를 새로 만들어야 해서 건너뛴다(자리 칸만). 상태 줄·접근성 이름에 표시하는 안은 M6 전에 결정(평가 LOW 11 그대로).
- **시험:** 코어 3(비현재 장 실패가 내려간다·창 안에서 되돌아오지 않는다/벗어났다 돌아오면 한 번 더/현재 장 실패는 배너+되돌아오지 않음), UI 1(렌더러처럼 "그려지는 장마다 실패를 남기는" 시늉으로 30프레임: 고치기 전 30번, 후 1번, 재그리기 요청 ≤ 2, 회색 칸·슬롯 해제). **GPU 예약 실패의 UI 주입 시험은 만들지 못했다:** 비현재 장은 항상 자기 캐시 항목을 내보내(자기 몫이 예약 몫 이상) 예약이 성공하므로 헤드리스에서 실패를 만들 수 없다. 예약 실패는 같은 `on_failed` 경로라 코어 시험이 덮는다.
- **M-4 정책(캐시 밖 Arc):** 화면에 **보이지 않는**(위아래 여유) 장은 캐시에 있을 때만 쥔다(`webtoon_release_uncached`가 갱신마다 확인). **화면에 보이는 장·현재 장은 캐시가 내보낸 뒤에도 쥔다**(그리고 있고 GPU 텍스처가 있어 놓으면 깜박이거나 되풀이해 다시 푼다). 예산 밖 메모리 상한 = 보이는 장 수 × 장당 디코드 버퍼(min(256 MiB, 캐시/2)); 보이는 장이 많다는 것은 장이 납작하다는 뜻이라 실제로는 2~4장이다. 리뷰가 지적한 "여유 포함 16장이 예산 밖" 경우는 없앴다. 시험은 `Arc::strong_count`로 본다. 한계: 보이는 장이 많고 큰 목록에서 P6 식을 보이는 장 수만큼 넘을 수 있다(미측정).

## D-70 M5 수정 2회차: 낮은 한도로 풀려 흐린 장을 다시 푼다(리뷰 H-2, 잠정 채택)

- **원인:** 크기를 모르는 장은 추정 높이(폭 × 2)로 `Level::Screen` 한도가 정해지고, 크기를 안 뒤에도 같은 캐시 키가 요구에서 빠져 다시 풀지 않았다(800×15000 장이 폭 2000 물리 px에 늘려 그려져 영구히 흐림). 한 장 보기에서 창 크기 기준 한도로 풀어 둔 이미지를 M으로 웹툰에 들어갈 때 그대로 쥐는 경우(시나리오 B)·늦게 온 크기 조회(C)도 같다.
- **고침:** 장을 쥘 때(`webtoon_set_keep`의 캐시 꺼내기·`webtoon_arrived`) **필요한 긴 변**(표시 높이·폭 중 긴 쪽 × 배율, 1024~16384)과 이미지의 긴 변을 비교한다. **원본보다 줄었고**(`width < source_width || height < source_height`, `needs_full_detail`과 같은 판정) **필요의 80%에 못 미치면** 캐시에서 빼고 새 세대(`open_generation`)로 다시 요구한다. 현재 장이면 `image`·`screen_img`를 비워 요구에 들게 하되, **선명한 것이 올 때까지 화면의 `pages`는 그대로 흐린 것을 보여 준다**. 한도 계산은 `needed_side` 한 곳으로 모았다(`webtoon_screen_max_side`도 같은 식).
- **무한 재요구 방지:** 장마다 다시 요구한 때의 한도를 `asked`에 적고, **필요가 그 값을 넘을 때만** 다시 요구한다(디코더가 버퍼 상한 min(256 MiB, 캐시/2)으로 필요보다 작게 줄이면 한 번 뒤에 멈춘다. 시험이 400×7500 결과를 연달아 먹여 세대가 안 오름을 본다). 창을 벗어나면 지운다(돌아오면 다시 시도할 수 있다).
- **비용:** 열자마자 크기를 모르는 첫 장(들)은 한 번 다시 풀린다(크기 조회가 먼저 끝난 이웃은 처음부터 맞다). 새 세대라 진행 중이던 이웃 디코드도 한 번 취소·재시작된다(낭비일 뿐). 흐린 장은 선명한 것이 올 때까지 보인다. 한 번 요구의 한도가 하나라는 D-62 한계는 그대로다(창의 가장 큰 장 기준).
- **시험:** 코어 4(800×15000을 1600으로 줄여 푼 장이 다시 요구된다·선명한 것이 오면 멈춘다/버퍼 상한으로 작은 결과는 되풀이하지 않는다/한 장 보기에서 풀린 장이 웹툰 전환 때 다시 요구된다/줄지 않았거나 80% 이상이면 그대로).

## D-71 M5 수정 2회차: 크기 조회 결과 모으기·실패 건너뛰기·거리 다시 매기기(리뷰 M-1·M-2·M-3, 잠정 채택)

- **M-1:** `Viewer::on_probed_batch(&[ProbeResult])`가 한 프레임에 쌓인 결과를 받아 `dims`에 넣고 **줄을 한 번만** 다시 만든다(UI `drive_webtoon`이 `probe.poll()` 결과를 통째로 넘긴다). 단건 `on_probed`는 한 개짜리 배치로 남겼다(기존 시험·호출). 시험: 512개 배치에 `Strip::build` 1회(`WebState.builds`, `#[cfg(test)]` 카운터). `webtoon_arrived`의 `index_of` 선형 탐색(20만 장 약 1 ms)은 도착 빈도가 낮아 이월.
- **M-2:** `ProbeResult`가 `size: Option<(u32, u32)>`가 되어 **읽지 못한 장도 결과로 알린다**(waker도 깨운다). 뷰어는 `probe_failed`에 기록해 `probe_wanted`에서 빼므로 가까운 실패 64장 이상이 창을 영구 점유하지 않고 먼 장도 조회된다(시험: 70장 실패 뒤에도 64장이 모두 70번 이후). 조회 스레드의 `tried`와 짝이라 **모드 전환에는 남기고 닫기·목록 새로 놓기에서만 비운다**(UI가 같은 때 `reset`). 디코드가 와서 크기를 알면 `dims`가 채운다. **보강(머리 64 KiB 안에 크기가 없는 큰 ICC·XMP JPEG를 1 MiB까지 다시 읽기)은 하지 않았다:** 그런 장은 디코드가 올 때까지 추정 높이다(이월).
- **M-3:** `webtoon_set_keep` 끝에서 `refresh_distances()`를 부른다. 현재 장이 그대로인 채(긴 장 안 스크롤) 창에 새로 들어온 캐시 항목이 거리 `u32::MAX`로 남아 예산이 모자랄 때 첫 퇴출 대상이 되던 것이 없어진다(시험: 현재 0, 장 5가 창에 들어올 때 거리 9. `ImageCache::distance_of`는 `#[cfg(test)]`).

## D-72 M5 수정 2회차: 위로 스크롤해 추정 높이 장으로 들어갈 때 화면이 튀지 않게(평가 MED 6, 잠정 채택)

- **고침:** 앵커가 (장, 윗선에서 px)라서 위로 스크롤해 추정 높이의 윗장에 들어간 뒤 실제 크기가 오면 보던 자리가 장 안에서 옮겨졌다. 이제 **위로 스크롤하다 윗장으로 들어간 장**을 `from_below`로 기억하고, 그 장이 앵커인 채 줄을 다시 만들 때(폭·쪽 수 그대로) `px += 새 높이 − 옛 높이`로 **장의 아래쪽을 붙든다**(아래 장이 제자리라 윗장의 아래쪽이 이어 보인다). 아래로 스크롤·이동·점프·확대 명령은 기억을 지운다(아래로 읽으며 들어온 장은 예전처럼 윗선 기준).
- **시험:** 장 0(추정 800)이 4000으로 오는 동안 장 1의 윗선이 화면 300에 그대로/점프(`Home`) 뒤에는 장 0의 윗선 유지/아래로 읽으며 들어온 장은 윗선 유지.
- **남는 한계:** 위로 스크롤한 뒤 같은 장 안에서 아래로 조금 내려가면 기억이 지워져(방향이 바뀌면) 그 뒤 크기가 오면 예전처럼 윗선 기준이다. 폭·쪽 수가 같이 바뀌는 갱신은 해당 없음. 실기기 M5-09(CBZ)에서 정도를 본다.

## D-73 M5 수정 2회차: 시험 보강·P9 문구·이월(평가 MED 시험 구멍, 리뷰 LOW)

- **시험 보강(웹툰_fix 파일):** 캐시가 거절한 장·창 밖 도착 장을 쥐지 않음, 현재 장 예외, `regenerate` 복구(세대 상승), `SizeProbe::reset`(같은 경로 재조회), 압축 항목 제외(실제 ZIP 안 PNG로 조회·`probe_wanted` 양쪽), `ZoomAt` 폭 10~400·NaN·음수, `Level::Screen` 한도 1024~16384. 뮤테이션(작업 트리 복사 없이 한 줄씩 바꿔 `cargo test -p tailview-core --lib`)은 최종 보고에 적었다.
- **P9:** performance.md의 프레임 시간 판정을 **"미판정(측정 한계: 창이 제시되지 않아 캡처 강제 렌더)"**로 통일하고 평가의 근거 (a)~(d)를 붙였다. 실기기 절차는 device-checklist **M5-14**(`forced_captures == 0`일 때만 판정, 120 s 이상 RSS 추세). 먼 이동 뒤 화면 채움·1000장 전체 훑기 RSS는 **미측정으로 남긴다**(M5-03·M5-10·M5-14).
- **리뷰 LOW 9건 처리:** 고침 — L-9의 `assign_slots` 죽은 분기 삭제. **이월(근거):** L-1(프로브 열기 시간 제한·waker 패닉·웹툰 끈 뒤 큐 비우기: 크래시가 아니고 추정으로 계속 동작; M6 전에), L-2(reset 뒤 이전 목록 결과 유입·FIFO 시험: `MAX_LIST_ENTRIES`로 막힘, 열기는 `open_with` 시험에 의존), L-3(프레임당 할당·`queue.contains` 선형: µs 단위), L-4(`max_scroll + 1e-9` 절대 오차: 수천 장에서 낭비일 뿐 값은 안정), L-5(`dims`를 열기에서 비우지 않음: `Open`마다 비우면 같은 폴더 재조회가 늘어 별도 결정), L-6(EXIF 방향 미적용 크기: 디코드가 오면 맞춰짐), L-7(UI 스레드 `stat` I/O·바뀐 장이 전체 취소: 장별 세대는 `Demand` 형식 변경이라 별도), L-8(f32 극단 정밀도: 이음새만 어긋남, 크래시 아님), L-9의 나머지(`///` 문서·`#[must_use]`·파일 크기·uvbox 중복 8줄).
- 앞선 한계 갱신: D-67 한계 (1)(조회가 계속 실패하는 파일이 창 점유)은 D-71로, (2)(GPU 예약 실패 장의 매 프레임 재시도)는 D-69로 해소됐다.

## D-74 M7 메타데이터: EXIF는 자체 파서, XMP는 quick-xml 0.41.0, JSON은 serde_json(잠정 채택)

- **EXIF(자체 구현, `crates/core/src/meta/exif.rs`):** kamadak-exif(BSD-2) 후보는 쓰지 않았다. 이유: (1) S7 상한(IFD 방문 ≤ 64·깊이 ≤ 4·IFD당 태그 ≤ 4,096·값 ≤ 64 KiB·방문 오프셋 집합·시간)을 파서 안에서 세어야 하는데 외부 크레이트는 안쪽 순회에 이 상한을 걸 수 없어 감싸도 순환·거대 개수를 우리가 막지 못한다, (2) 다운로드된 소스를 이 세션에서 받아 `Cargo.toml`·`LICENSE`·`build.rs`를 확인하지 못했다(로컬 레지스트리에 없음, 원 출처 미확인 의존성 금지), (3) 필요한 부분(TIFF IFD·타입 12종·GPS·썸네일 오프셋·UserComment)이 약 400줄이다. 모든 읽기는 `get`으로 범위를 확인하고 헤더의 개수·길이로 미리 할당하지 않는다. 추가 상한: 전체 태그 8,192·EXIF 블록 1 MiB·파싱 시간 500 ms(시험이 낮출 수 있는 `MetaLimits`). 값 표시는 256자로 자르고 제어·bidi 문자를 정화한다. MakerNote는 해석하지 않고 존재·크기만 보인다.
- **XMP:** `quick-xml` **0.41.0**(MIT). 이미 `Cargo.lock`에 전이 의존성(memchr만 끌어옴)이어서 같은 버전을 직접 의존으로 올렸다(새 크레이트 0). 후보표의 0.42.0이 아니라 0.41.0인 이유는 두 벌 빌드를 피하려는 것이다. 로컬 레지스트리의 소스에서 `Cargo.toml`(`license = "MIT"`, `build = false`, 기본 기능 없음)·`LICENSE-MIT.md`를 직접 확인했다(tech-candidates 6절). **DTD(`<!DOCTYPE`)가 있으면 문서를 통째로 거부**하고, 엔티티는 미리 정의된 5개와 숫자 참조만 푼다(`GeneralRef`에서 직접 처리, 사용자 정의 엔티티는 확장하지 않는다). UTF-16·NUL 포함·1 MiB 초과는 거부, 이벤트 20만·중첩 64·시간 상한. 확장 XMP(여러 APP1 조각)는 읽지 않는다.
- **JSON(AI 프롬프트, 자체 `meta/json.rs`):** `serde_json`을 코어에 쓰면 배포 빌드 그래프에 들어가 `verify.sh nocontrol`(S1: 제어 채널용 serde_json 금지)을 어기므로(처음 시도해 실패로 확인) 쓰지 않고 작은 JSON 읽기(깊이 64·노드 20만·규격 밖 거부)를 직접 썼다. 입력은 풀림 합계 1 MiB 이하.
- **PNG 청크 순회기(자체):** `flate2`(기존)로 풀고 `flate2::Crc`로 CRC를 검사한다. 청크 10만·CRC 불일치 16회·텍스트 풀림 합계 1 MiB·풀린 크기가 64 KiB를 넘는 zTXt/iTXt의 압축률 100:1(deflate 이론 최대가 약 1032:1이라 1000은 의미가 없다) 상한.
- **파일 읽기:** 컨테이너 순회기는 `ByteSource`(구간 읽기) 위에서 동작해 파일 전체를 올리지 않는다(`OpenSource::read_range` 추가: 파일은 `seek`+`take`, 압축 항목은 앞쪽 4 MiB를 `read_prefix`로 메모리에 풀어 같은 순회기에 준다). WebP의 EXIF·XMP는 이미지 데이터 뒤에 있으므로 RIFF 청크를 건너뛰며 간다.
- **한계:** GIF·BMP는 EXIF·XMP를 싣지 않는 것으로 보고 기본 정보(크기·파일 크기)만 보인다(GIF 주석 확장은 읽지 않음). PNG `eXIf`·iTXt XMP·WebP·JPEG APP1만.

## D-75 M7 사진 정보: 명령·키·모달·설정(잠정 채택)

- 명령(모두 원격 불가, `COMMANDS` 표 행 → 도움말 자동 포함): `meta.summary`(**X**) 요약 켜기/끄기, `meta.window`(**Shift+X**) 정보 창, `meta.close`(Esc, 표 앞쪽: 도움말 닫기 다음), `meta.tab_next/prev`(→/←, 창이 열려 있을 때만 켜짐: 표 순서상 패닝·이동보다 앞이지만 `enabled`가 가른다), `meta.copy`(Ctrl/Cmd+C), `meta.map`(Shift+G, 위치가 있을 때만). X·Shift+X·Shift+G는 이 앱 표에서 비어 있던 키이고 경쟁 앱 키를 따르지 않았다.
- 창은 도움말처럼 **모달**: 열려 있는 동안 정보 명령·끝내기·열기/놓기/닫기만 받는다(다른 파일을 열면 정보가 따라간다). 글자 입력 칸(검색)에 초점이 있으면 `handle_keys`가 키를 건너뛴다(`text_edit_focused`).
- 요약 켜기는 `ViewOptions::meta_summary`(설정 키 `meta_summary`, 기본 꺼짐)로 저장된다. 창 열림·탭은 세션 값이다.
- 읽을 장: 한 장·웹툰은 현재 장, 두 쪽 보기는 리드+짝(나란히 두 칸). 요약·창이 모두 꺼져 있으면 서비스 목록이 비어 아무것도 읽지 않는다.
- **효과:** `Effect::CopyText`(UI가 `ctx.copy_text`, 새 크레이트 없음, 정화·256 KiB 상한 적용 뒤), `Effect::OpenUrl`(UI가 셸 없이 macOS `/usr/bin/open <url>`, Windows `%SystemRoot%\explorer.exe <url>`). **URL은 코어가 만든 고정 템플릿에 검증된 숫자(6자리 소수)만** 들어가고(`GpsPosition::map_url`), UI의 `open_url_spec`이 한 번 더 모양(호스트·숫자 문자만·`&mlon=`·`#map=16/` 각 1회)을 검사해 어긋나면 실행하지 않는다. 앱은 네트워크를 부르지 않는다. 두 쪽 보기의 지도 버튼은 파일마다 있고(`MetaOpenMap(n)`), 키는 위치가 있는 첫 파일을 연다.
- **시작 인자 `--meta-tab <exif|xmp|prompt>`**(제어 채널 빌드만): 스크린샷용으로 시작하자마자 정보 창을 연다. `state`에 읽기 전용 `meta`(요약·창·탭·파일별 상태와 짧은 필드)를 추가했다.

## D-76 M7 메타 서비스: 캐시·무효화·취소(잠정 채택)

- `MetaService`(스레드 1개, 디코드 서비스와 분리, 스택 4 MiB, `catch_unwind`). 캐시는 바이트 상한 4 MiB LRU, 키 = `SourceId` + `FileStamp`. **보고 하나가 상한의 절반(2 MiB)을 넘으면 `TooLarge` 실패로 돌려** 두 쪽 보기의 두 장이 항상 들어가게 하고(재읽기 진동 방지), 원하는 장은 마지막에 내보낸다.
- `set_wanted`가 같은 목록이면 세대를 올리지 않는다. 읽는 중인 장이 목록에서 빠지면 취소 표지를 켜고 결과는 버린다. 파일 변경은 `revalidate`(`stat_stamp` 비교, `set_wanted`가 1초에 한 번 부른다). **압축 항목은 지문을 다시 확인하지 않는다**(압축 파일 자체의 변경 감지는 M6, 웹툰 D-65와 같은 한계).

## D-77 M7 이월·미완(잠정 채택)

- **#J2(PSD·JXL·TIFF·DNG·DDS·RAW 메타)는 M9 이후로 이월.** 연결 자리: `meta::report::MetaFormat`과 `read_meta`의 `match`(포맷별 추출 칸), 그 포맷의 블록이 TIFF 구조이면 `exif_parse`를 그대로 쓴다. HEIC 메타는 M10.
- 미구현: GIF 주석, 확장 XMP, MakerNote 해석(금지 사항), 태그 이름의 한국어 번역(기술 이름 그대로 보인다), 값의 단위 변환(조리개 값 APEX 등은 원시 값), 내장 썸네일은 방향을 적용하지 않고 보인다, 두 쪽 보기가 아닌 웹툰에서 "보이는 모든 장" 메타.
- 퍼저(`cargo-fuzz`) 하네스는 만들지 않았다(fuzz/ 디렉터리는 계획 그대로 미생성). 같은 함수(`exif_parse`·`xmp_parse`·`png_text_parse`·`read_meta_bytes`)를 결정적 변이 시험이 부른다.
- 성능 목표 24 MP JPEG EXIF ≤ 20 ms는 첫 측정(45 µs 읽기, 서비스 왕복 70 µs)이 훨씬 아래라 그대로 두되, 실제 카메라 EXIF(MakerNote 수십 KB·태그 100여 개)는 실기기 M7-01에서 다시 잰다.

## D-78 M7 수정 2회차: 프롬프트 파서 시간 상한(평가 HIGH-1·보안 H1, 잠정 채택)

- **원인:** WebUI 설정 줄의 값 끝 찾기가 `", "`마다 꼬리 전체에서 `": "`를 다시 찾아 입력 크기에 제곱 시간이었다(PNG 1 MiB `Steps: 1` + `", a"`×340,000 → release 41.0 s). ComfyUI는 `input()`이 노드 입력을 `.cloned()`로 복제하고 KSampler마다 반복해 큰 배열 노드를 가리키는 3,000개에서 12.4 s였다.
- **고침:** (1) 키 판정은 앞 50바이트 창만 본다(키는 48바이트 이하·`:`를 못 담으므로 결과는 같다). 설정 줄 전체가 한 번의 선형 스캔이다. (2) ComfyUI는 노드를 `HashMap<&str, &Json>`(같은 번호가 겹치면 처음 것)로 두고 복제 없이 참조만 쓰며, 글을 찾아 보는 KSampler는 8개까지·설정은 첫 KSampler에서만 모은다(같은 설정이 노드 수만큼 중복되던 평가 LOW 10도 해소). 연결을 못 찾은 그래프에서 둘째 이후 KSampler의 링크를 따라가던 동작은 8개로 줄었다(그 뒤는 CLIPTextEncode 순서 대체). (3) `ai_prompt_with(texts, uc, &MetaClock)`가 설정 줄 반복·ComfyUI 노드 순회마다 시계(`MetaLimits::max_time` 500 ms)를 확인하고, 다 되면 그때까지의 설정만 담는다. `ai_prompt`는 기본 시계의 얇은 껍데기.
- **측정(release, 같은 입력):** 고치기 전 41.0 s·12.4 s → 고친 뒤 webui 변형 5종 2~10 ms(`", a"`·`", a: b"`·`", a: "x`·`", "`·`", Model hash"`), ComfyUI 8.7 ms. 시험은 디버그에서도 안정되게 `within(3 s)`(고치기 전 실패)로 건다.

## D-79 M7 수정 2회차: 내장 썸네일은 메타 스레드에서 한 번 줄인다(보안 H2, 잠정 채택)

- `read_meta`가 EXIF 썸네일(JPEG ≤ 64 KiB)을 **선언 크기가 불명이거나 한 변 2048·픽셀 400만을 넘으면 풀지 않고**, 아니면 `Level::Screen`(긴 변 ≤ 192)으로 풀어 `Thumbnail::preview`(RGBA8)에 담고 원본 JPEG은 비운다(캐시 절약). UI는 UI 스레드에서 풀지 않고 이 RGBA를 텍스처로만 올리며, 크기가 `max_texture_side`를 넘거나 바이트 수가 `w×h×4`와 다르면 만들지 않는다. 시험: 선언 16384×16·65535×64(후자는 JPEG이 64 KiB를 넘어 EXIF APP1에 들어갈 수 없어 이미 썸네일 단계에서 버려진다)·잘린 JPEG에서 미리보기 없음·크래시 없음, 작은 썸네일은 ≤ 192 텍스처.

## D-80 M7 수정 2회차: 메타 서비스 데드라인·취소·실패 지문(보안 M2, 평가 LOW 8·MED 시험 구멍, 잠정 채택)

- **데드라인 8 s(`META_DEADLINE`):** 장 하나 읽기를 읽기 스레드(스택 4 MiB, `catch_unwind`)에서 돌리고 워커는 마감(+250 ms 말미)까지만 기다린다. 넘으면 취소 표지를 걸고 결과를 버리며 그 장을 `Failed(Timeout)`로 기록한 뒤 **다음 요청을 계속한다**(멈춘 읽기 스레드는 남지만 워커를 막지 않는다). 남은 스레드가 4개면 새 읽기를 시작하지 않고 `Busy`로 처리해 스레드가 쌓이지 않는다. 협조적 중단: `Adapter::read_at`이 취소·마감 뒤에는 `None`을 주고, `read_meta_with(src, lim, stop)`가 컨테이너 읽기·EXIF·XMP·프롬프트 단계가 시작될 때마다 `stop()`을 확인해 지금까지 모은 것을 `Truncated` 알림과 함께 돌려준다(단계별 시계 500 ms 합 ≤ 약 2.5 s와 별개의 전체 상한). 취소 표지는 요청마다 새로 만든다.
- **한계(정직하게):** 운영체제 읽기에 막힌 스레드는 되살릴 수 없다(느린 SMB·끊긴 장치): 4개가 막히면 그 세션의 새 메타 읽기는 `Busy`이고 이미지 디코드는 별도 서비스라 영향이 없다.
- **실패 지문:** 열기에 실패한 장은 실제 `stat` 지문을 항목에 남기고(`stat`도 안 되면 "지문 없음" 표지), `revalidate`는 지문 없음 항목을 다시 읽지 않는다. 이전에는 `{0, None}`이라 매초 재시도하는 루프였다(파일이 바뀌어야 재시도, 사라진 파일은 목록에서 빠질 때까지 실패로 남는다).
- `set_wanted`는 4개까지만 받는다. `OpenSource::read_range`는 한 번에 16 MiB까지만 돌려준다(`MAX_RANGE_BYTES`).
- 시험이 비어 있던 곳을 채웠다: 읽는 중 목록에서 뺀 장(취소 표지·결과 버림·캐시 바이트 불변), 캐시가 가득 찰 때 원하는 장 보존(읽기 횟수로 확인), 멈춘 읽기 타임아웃 후 다음 장 처리·`Busy` 상한, 실패 재시도 루프, 청크 길이를 크게 속인 PNG·WebP·JPEG(요청 바이트 수를 세는 `ByteSource`로 상한 이하), `MetaLimits`를 낮춘 경계값 ±1(IFD 방문·깊이·값 크기·IFD 안 시계), GPS 경도 `180°30'` 거부. 뮤테이션 12건(서비스 5·exif 4·png/webp/gps 3) 모두 시험이 잡았다.

## D-81 M7 수정 2회차: 표시 문자열·텍스트 청크·UI 정리(잠정 채택)

- `source_label`은 압축 항목명을 `clean_display`로, 모든 이름을 `sanitize_line`으로 정화한다(복사 텍스트 `# 이름` 머리줄 위조·RLO 방지). 정화 문자 추가: Tag U+E0000–E007F, U+206A–206F, U+180E, U+00AD, U+034F, 변이 선택자 U+FE00–FE0F·E0100–E01EF, 한글 채움 U+115F·1160·3164·FFA0. **부작용:** U+FE0F를 지워 이모지가 글자 모양으로 보일 수 있다(보이지 않는 글자 숨김 방지가 우선).
- PNG 텍스트 청크는 64개까지(`MetaLimits::max_text_chunks`; 넘는 청크는 읽지 않고 `Truncated`, 뒤의 eXIf·XMP는 계속 찾는다). 빈 청크 9만 개 PNG도 EXIF를 잃지 않는다.
- UI: `--meta-tab` 맞춤 루프를 최대 3번으로(`while` 제거), 알림 "읽을 수 없음"이 있으면 "EXIF 없음" 줄을 숨기고, 표 안 MakerNote 값은 문구 표(`MetaMakerNoteCell`)로 한국어화한다(복사 텍스트에는 영어 원문이 남는다). 07 스크린샷은 다시 찍지 않았다(오케스트레이터가 `scripts/shots-meta.sh`로 갱신).

## D-82 M7 수정 2회차: 이월(근거 한 줄씩, 잠정 채택)

- **GPS 외부 전송 안내:** 지도 버튼은 위치 숫자를 외부 브라우저 주소로 보낸다. 앱은 네트워크를 부르지 않지만 사용자에게 이 사실을 알리는 안내문·확인 대화상자를 둘지는 **사용자 판단 대상**(문구·기본 동작 결정이 필요하다).
- **압축 항목 4 MiB 밖 메타:** 앞쪽 4 MiB 밖의 EXIF·XMP는 조용히 안 보인다. `Truncated` 알림으로 알리는 일은 압축 항목 어댑터가 "잘렸다"를 보고하게 해야 해서 M6로 미룬다.
- **`open_url_spec` 문자 집합:** 지금도 호스트·숫자 모양 고정 + 코어가 한 번 더 검사하는 이중 방어라 허용 문자를 더 좁히는 일은 이월(실제 우회 경로 없음).
- **XMP Creator 이어붙임 상한·JSON `\u+123` 엄격화:** 입력이 1 MiB로 이미 묶여 있어(표시도 256자) 이월.
- **검색 칸 초점 중 전역 키(Cmd+Q·Ctrl+W 등):** 창 닫기 버튼은 되고 Esc 첫 번은 초점만 푼다. 동작이 egui 규칙이라 고치지 않고 여기에 문서화한다(도움말 문구는 그대로).

## D-83 M6a 썸네일 서비스·메모리/디스크 캐시(잠정 채택)

- **구조(`crates/core/src/thumb/`)**: `make.rs`(디코드 결과 → `Thumb`: 긴 변 ≤ 256 px로 `fast_image_resize` 쌍선형 축소, EXIF 방향을 픽셀에 적용(`Orientation::apply`), 알파는 곱하지 않은 그대로, 애니메이션은 포스터 프레임, 버퍼 크기가 선언과 다르면 `Corrupt`·`Rgba8`이 아니면 `UnsupportedFormat`로 인덱싱 없이 거절), `mem.rs`(`ThumbCache`: 소스당 하나, 지문이 다르면 없는 것, 바이트 상한 LRU, 보이는 항목(`pinned`)은 화면 밖을 다 내보낸 뒤에야 내보내고 보이지 않는 새 항목이 보이는 것을 밀어내지 못한다), `disk.rs`, `service.rs`.
- **엔진**: `DecodeService`를 한 인스턴스 더 만들어 재사용한다(작업자 2개, `Level::Screen` 한 변 256, `catch_unwind`·시간 상한 10초·취소·압축 상한·소스 열기 검사 그대로). 전용 `MemoryBudget`(진행 중 합계 256 MiB; 주 디코드의 512 MiB와 따로 센다: 썸네일이 현재 이미지 디코드를 굶기지 않게). 그 앞에 스레드 하나(`tailview-thumb`)가 디스크 캐시 조회·결과 변환·메모리/디스크 쓰기를 한다. 락 규칙: 이 서비스의 락을 쥔 채 `DecodeService`를 부르지 않는다(그쪽 waker가 같은 락을 잡는다).
- **요청**: `ThumbDemand { items: [ThumbItem{source, stamp, priority: Visible|Near}], generation }`을 통째로 바꾼다(`Demand`와 같은 방식). 보이는 것 → 가까운 것 순, 새 요구에서 빠진 진행 중 작업은 취소, 시작 안 한 것은 버려진다. **한 번에 받는 수는 `capacity()` = 메모리 상한 ÷ (256²×4) = 256**(최대 4,096): 다 들어갈 수 있는 수만 받아야 서로 밀어내며 계속 다시 만드는 일이 없다. UI는 보이는 칸 + 여유를 이 수 안에서 요구한다.
- **메모리 상한 64 MiB를 `MemoryBudget`에 안 잡은 이유**: `Cache`·`Gpu` 몫은 현재 이미지 캐시와 같은 상한을 나눠 쓴다. 썸네일이 거기 들어가면 이웃 이미지 캐시를 밀어내거나 거꾸로 밀린다. 자체 바이트 상한 LRU로 두고 P6 식에 **+64 MiB**를 더한다(최대 RSS 목표 = P6 식 + 썸네일 64 MiB + 진행 중 썸네일 디코드 ≤ 256 MiB).
- **키·무효화·실패**: 메모리는 소스당 (지문, 썸네일) 하나. 요구한 지문과 같을 때만 적중(바뀐 지문은 낡은 그림을 보여 주지 않고 다시 만든다). `invalidate(source)`는 즉시 버리고 새 세대로 다시. 실패는 (소스, 지문) → `ErrorKind`로 기억해 같은 지문에서는 다시 시도하지 않는다(상한 10만): UI는 `ThumbStatus::Failed(kind)`로 실패 칸을 그린다(조용히 빈칸 금지).
- **JPEG 축소 디코드(DCT 스케일)·내장 EXIF 썸네일은 쓰지 않았다**: `image` 0.25의 JPEG 디코더에 스케일 API가 없어 쓰려면 새 디코더(금지)다. EXIF 썸네일(D-79)은 카메라 사진에만 있고 대개 160×120이라 256 px 칸에서 흐리다. 측정(아래)이 목표에 충분해 필요 없다고 판단했다. **한계**: 원본이 크면(디코드 진행 중 예약 = 파일 + 변환 > 256 MiB, 대략 100 MP 이상 JPEG) 썸네일은 `OutOfMemory` 실패 칸이 된다(주 디코드는 512 MiB까지 연다).
- **디스크 캐시(#A11) `disk.rs`**: 위치 `thumbs_dir()` = `settings_dir_for(...)/thumbs/`. 항목당 파일 하나 `<키 128비트 16진>.tvt`, 키 = FNV-1a 64 두 가지 시드로 (경로 바이트·길이·mtime)을 해시(암호용 아님; 키가 머리에도 있어 이름이 바뀐 파일을 거절). 머리 52바이트: 매직 `TVTH`·버전 1·플래그(1 = RGB)·너비·높이·원본 너비·원본 높이·픽셀 길이·키 16·검사값 8(머리+픽셀의 FNV-64). 픽셀은 알파가 모두 255이면 RGB(25% 절약), 아니면 RGBA8. **읽기**: 열린 핸들로 일반 파일·길이(머리 52 ~ 52+262,144)를 먼저 확인하고, 매직·버전·플래그·1~256 크기·키·길이 = 선언과 일치·검사값을 본 뒤에야 픽셀 버퍼(≤ 256 KiB)를 할당한다. 불일치·잘림·손상은 지우고 없는 것으로 본다(다시 만든다). **쓰기**: `tmp-<pid>-<seq>.part`에 쓰고 `rename`(같은 폴더, 원자적; 동시 쓰기·읽기에서 찢어진 파일이 읽히지 않음을 시험). 총량 256 MiB·파일 10,000개 상한을 넘으면 폴더를 다시 읽어 상한의 90%까지 mtime이 오래된 것부터 지운다(방금 쓴 것은 남긴다). 적중하면 mtime이 한 시간 넘은 것만 갱신(LRU 근사, 쓰기 I/O 절약). 열 때 한 시간 넘은 `tmp-*`를 정리한다. Unix는 폴더를 0700으로 만든다. 권한 오류 등으로 쓰기가 연속 8번 실패하면 이번 실행에서는 디스크 쓰기를 끈다(통계 `disk_write_errors`). 폴더를 못 열면 메모리만으로 동작한다(`disk_available()`).
- **개인정보**: 캐시는 **이미지 내용을 담는다**(256 px 축소본). 위치 = 위 폴더, 지우는 법 = 앱의 "캐시 지우기"(`ThumbService::clear_disk()`, M6b가 UI를 단다) 또는 폴더 삭제, 끄기 = 설정 `thumb_disk_cache`(기본 켬; 끄면 읽지도 쓰지도 않고 파일은 그대로). **압축 안 항목(`ArchiveEntry`)과 메모리 소스는 디스크에 저장하지 않는다**(`put`이 `BadPath`로 거절): 압축 안 사진은 사용자가 풀지 않은 내용이라 디스크에 남기지 않고, 압축 파일 안 항목의 키(경로 + 항목 색인 + 압축 파일 시각)를 파일 하나에 안정적으로 묶기 어렵다. 압축 항목 썸네일은 메모리 LRU에만 있다.
- **측정(코어 예제 `bench_thumbs`, Apple M4, release, 코드로 만든 JPEG, OS 파일 캐시 warm)**: 3.8 MP(2400×1600) 300장 중 보이는 30칸 콜드 **255 ms**(8.5 ms/장, 작업자 2개), 256장 전체 2.1 s, 디스크 캐시 적중(새 서비스) 보이는 30칸 **9 ms**(디코드 0), 디스크 31.9 MiB(256장, 장당 약 125 KB). 5.9 MP(2800×2100): 30칸 콜드 356 ms(11.9 ms/장), 적중 9 ms. P8 목표(보이는 영역 ≤ 1 s)를 코어 몫에서 통과한다. 앱 벤치(`--bench-thumbs`, 프레임 시간)는 M6b.

## D-84 M6a 폴더 감시: 폴링을 택하고 `notify`는 쓰지 않았다(잠정 채택)

- **`notify`를 안 쓴 근거(소스 직접 확인)**: 로컬 레지스트리의 `notify-8.2.0`(후보표의 8.2.1이 아님)의 `Cargo.toml`·`LICENSE-CC0`를 열었다. 라이선스 `CC0-1.0`은 `deny.toml` 허용 목록(MIT·Apache-2.0·BSD·ISC·Zlib·Unicode-3.0) 밖이라 예외 항목이 필요하고, 기본 기능 `macos_fsevent`가 `fsevent-sys`(C 프레임워크 바인딩, FFI)를 끌어오며 Linux는 `inotify`, Windows는 `windows-sys`, 공통으로 `walkdir`·`libc`·`log`·`notify-types`를 더한다(`crossbeam-channel`·`flume`은 선택 기능). 이벤트 기반이라도 **네트워크 폴더(SMB·NFS)에서는 이벤트가 오지 않아** 폴링 보조가 어차피 필요하다(명세 3번). 즉 새 의존성·FFI·예외를 들여 얻는 것은 반응 속도(≈0.3초 vs 폴링 1.3초) 정도라서 폴링 하나로 간다. `build.rs`는 `notify` 8.2.0에 없다(디렉터리 목록: `Cargo.toml`·`LICENSE-CC0`·`README.md`·`src`). tech-candidates 2.11의 "추천(M6)" 판정을 "미채택(D-84)"로 바꿨다.
- **동작(`core/watch/`)**: `FolderWatcher::start(target, cfg, waker)`가 스레드 하나(`tailview-watch`)로 1초마다 서명을 본다. 폴더 서명 = (이름 해시의 순서 무관 합, 항목 수; 하위 폴더 포함 옵션이면 깊이 32·20만 항목까지 같이), 압축 파일 = (길이, mtime 해시). 값이 바뀌면 **디바운스**: 마지막 변화 뒤 `debounce`(기본 300 ms, 코드가 300 ms 미만으로 낮출 수 없다: 시험 빌드만 10 ms)만큼 조용해지면, 또는 처음 변화로부터 `max_wait`(5초)이 지나면 신호 하나를 세우고 `Waker`를 **한 번** 부른다(이벤트가 수천 개여도 하나, 시험: 400 ms 동안 계속 바뀌는 조사 → 신호 1). 서명이 같아도 `rescan_every`(30초, 조사 시간의 60배 이상)마다 강제 신호: 파일 내용만 제자리에서 바뀐 경우(디렉터리 서명이 안 변한다)를 이 주기가 잡는다. 느린 마운트는 조사 시간의 4배로 간격을 늘린다(상한 30초). 조사 함수·waker의 패닉은 감시를 죽이지 않는다. 버리면 멈춘다(`Drop`). 스레드를 못 만들면 `is_alive() == false`(자동 갱신 없이 동작).
- **한계**: 반응이 1.3초 안팎(폴링 1초 + 디바운스 0.3초). 이름·개수가 같은 채 파일 내용·mtime만 바뀐 경우는 최대 30초 뒤(강제 훑기)에 잡힌다. 압축 파일 감시는 `known: None`으로 시작해 감시를 시작한 뒤의 변화만 본다(항목 지문에는 압축 파일 mtime만 있고 길이가 없다).

## D-85 M6a 비동기 스캔·다시 훑기 병합(잠정 채택)

- **#A6**: 폴더 스캔은 이미 UI의 작업 스레드(`tailview-scan`)였다(확인). 코어에 같은 일을 하는 `ScanTask`를 더했다(`FolderCollection::scan` 그대로 + `found`·첫 N개 + 지연 주입 훅 `ScanHook` + 취소·`Drop` 취소 + 패닉 → `Internal` + waker 패닉 무시). 호출은 즉시 돌아온다(시험: 느린 `read_dir` 시늉에서 < 100 ms). `Viewer`는 `scanning()`(= `Some(지금까지 찾은 수)`)·`on_scan_progress`(첫 N개를 목록에 먼저 반영, 현재 파일 유지)·`on_scan_failed`를 갖고 상태 줄에 "폴더 읽는 중… N개"를 붙인다. UI가 `ScanTask`로 갈아타는 일은 M6b.
- **병합(`FileList::apply_rescan`)**: 새로 읽은 항목에서 (1) 새 파일은 정렬 위치에 들어간다(총 순서라 결과가 입력 순서와 무관), (2) 사라진 파일은 빠진다 — **스캔이 상한에서 잘렸다면(`truncated`) 사라진 것으로 보지 않는다**, (3) 지문이 바뀐 파일은 지문만 새것이 되고 `changed`에 담긴다, (4) 같은 `SourceId`가 여럿이면 처음 것, (5) 목록 상한을 넘는 새 파일은 정렬 순서 앞에서부터 남기고 `truncated`, (6) 바뀐 것이 없으면 정렬도 안 하고 효과도 없다.
- **`Viewer::on_rescan_folder(&FolderCollection)`·`on_rescan_entries(entries, truncated)`** → `RescanOutcome { effects, report }`: 요청한 폴더(와 재귀 여부)가 아닌 결과는 무시, 이 앱이 휴지통으로 보낸 경로(`deleted`)는 낡은 스캔에서 되살리지 않음. 보던 파일이 사라지면 다음 이웃(없으면 이전)을 보여 주고 `Notice::CurrentFileRemoved`, 목록이 비면 닫는다. 지문이 바뀐 파일은 디코드 캐시·웹툰 기록·재생·크기 기록을 버리고, 보던 파일이면 그림을 내려놓고 새 세대로 다시 디코드시킨다. 추가·삭제가 있으면(다른 알림이 없을 때) `Notice::FolderUpdated{added, removed}`. 압축 파일이 다시 쓰이면 UI가 압축을 다시 열어 같은 `on_rescan_entries`에 넘긴다(항목 지문의 mtime이 달라져 모두 `changed`: 시험).
- **감시 연결 API**: `Viewer::watch_target()`(폴더 목록이면 폴더(+재귀), 압축 안이면 압축 파일, 그 밖은 `None`), 설정 `watch_folder`(기본 켬). 신호 → `ScanTask` → `on_rescan_*` 연결은 M6b.

## D-86 M6a 탐색 확장(#B2 #B3 #B5, 잠정 채택)

- **키(이 앱 표의 빈 키, 경쟁 앱 키 비교 없음, 모두 원격 불가)**: `nav.next_folder` **Cmd/Ctrl+↓**, `nav.prev_folder` **Cmd/Ctrl+↑**, `nav.random_next` **N**, `nav.random_prev` **Shift+N**, `list.sort_file_manager` **Alt+4**. 도움말·i18n(ko/en)·키 충돌 시험은 기존 일반 시험이 그대로 덮는다(`COMMANDS` 행 5개 추가).
- **다음/이전 폴더**: 코어 `find_sibling(from, forward, kind, cancel)`가 같은 부모의 형제 폴더를 `NaturalKey`(폴더 이름 자연순)로 정렬해 이미지가 있는 첫 폴더를 고른다(비었거나 이미지 없는·못 여는 폴더·점으로 시작하는 폴더는 건너뛰고, 링크는 따라가지 않으며, 끝에서 멈춘다: `Ok(None)` → `Notice::NoMoreFolders`). 지금 폴더가 이미 사라졌어도 이름 순서 자리로 이웃을 찾는다. 후보 폴더 이미지 확인은 2,000개까지. 압축 안이면 같은 폴더의 다음/이전 **압축 파일**(`archive_hint`가 인식하는 일반 파일, 이미지 유무는 확인하지 않음 → 열어서 이미지가 없으면 열기 오류가 보인다). 흐름: 명령 → `Effect::FindSibling{from, forward, kind}`(UI가 작업 스레드에서 `find_sibling`) → `Viewer::on_sibling` → `Effect::OpenPath`(일반 열기 경로 해석). 최소 UI 연결은 이번에 해 두었다(`effects.rs`의 `start_sibling`·`poll_sibling`).
- **정렬 유지 옵션**: `ViewOptions::keep_sort`(설정 `keep_sort`, 기본 켬). 끄면 `on_sibling`이 새 폴더를 열기 전에 `Viewer::set_default_sort`의 기본 정렬로 되돌린다(UI가 설정의 정렬을 `set_default_sort`에 넘겨야 한다: M6b).
- **무작위(#B3)**: 가방(= 이번 바퀴에 안 본 장)을 Fisher–Yates로 섞어 뒤에서 뽑고, 비면 현재를 뺀 전체로 다시 섞는다(같은 장이 연달아 나오지 않고, 한 바퀴에 모든 장이 한 번씩). 히스토리(상한 1,000)에는 손으로 옮긴 이동도 들어가고 "이전 = 직전에 본 것"으로 되짚으며 가장 오래된 기록에서 멈춘다. 되짚은 뒤의 "다음"은 기록을 따라 앞으로 가고 기록이 끝나면 새로 뽑는다(되짚은 뒤 다른 곳으로 가면 앞쪽 기록을 버린다). 목록에서 사라진 장은 건너뛴다. 새 파일은 다음 바퀴부터 들어간다(가방은 바퀴마다 새로 채운다). RNG = xorshift64*(외부 크레이트 없음), `Viewer::set_random_seed`로 고정(기본 시드 = 시계·프로세스 번호). 두 쪽 보기는 `spread_jump`로 쌍 위상에 맞춰 가고 웹툰은 목록 위치로 간다. 새 목록(열기·놓기·닫기)은 기록을 비운다. 한 장 이하면 아무 일도 하지 않는다.
- **파일 관리자 순서(#B5) `NaturalKey::file_manager`**: 순수 Rust **근사**(OS API 호출 없음). 숫자 덩어리는 값으로, 대소문자·라틴 악센트를 무시("é" = "e"), 공백·문장부호는 숫자·글자보다 앞, 값이 같은 숫자는 앞자리 0이 적은 쪽이 먼저(키 끝 꼬리표), 마지막은 이름 바이트·경로로 총 순서. **한계**: Windows `StrCmpLogicalW`의 하이픈·아포스트로피 무시 규칙, 로캘별 조합(스웨덴어 å 등)·한자 획순, macOS Finder의 로캘 정렬(`localizedStandardCompare`)과 다를 수 있다. 실기기에서 같은 폴더를 탐색기·Finder와 비교한다(device-checklist M6-09).

## D-87 M6a 이월 처리(잠정 채택)

- **D-82 해소**: 압축 항목 어댑터가 앞쪽 4 MiB만 메모리로 풀므로, 읽는 쪽이 그 밖(선언 크기가 더 큰데 `head` 밖)을 찾았으면 `MetaNote::Truncated`를 붙인다(`Adapter::cut_short`). 시험: 5 MiB 알 수 없는 PNG 청크 뒤에 `eXIf`가 있는 압축 항목 → EXIF 없음 + `Truncated`, 작은 압축 항목·같은 파일을 일반 파일로 읽을 때(구간 읽기)는 `Truncated` 아님.
- **D-52 7z 파일 수(최소 파서)는 이번에도 하지 않는다**: `sevenz-rust2` **0.25.0 소스를 직접 확인**했다. "최대 파일 수" 인자·훅은 없다. `Archive::read_with_memory_limit(reader, password, memory_limit_kb)`뿐이고, 내부 `bounded_count`는 선언 개수를 **풀린 헤더 바이트 수**(= 그 메모리 한도 안)로만 묶으며 `try_vec`가 그 개수만큼 `ArchiveEntry`를 먼저 만든다. 즉 지금의 `SEVENZ_MAX_HEADER` 16 MiB(최악 ≈ 1.5 GiB, D-51)가 이 크레이트로 낼 수 있는 가장 낮은 상한이다(라이브러리 자체 쓰기 도구가 만드는 헤더가 이보다 작은 한도를 거부한다). 직접 파서(안 a)는 인코딩된 헤더를 우리가 먼저 풀고 PackInfo·UnpackInfo·SubStreamsInfo를 건너뛰어 FilesInfo의 개수를 읽어야 해서(약 200줄, 새 공격 면, 적대적 입력 시험 수백 건 필요) 이월한다. **권고**: 업스트림에 "최대 항목 수" 인자를 요청한다. 최악 할당 시험은 그대로(변경 없음).
- **L-1(프로브)**: 장 하나의 열기·읽기·분석을 별도 스레드(스택 2 MiB, `catch_unwind`)에서 돌리고 **5초 마감**(`PROBE_DEADLINE`)까지만 기다린다. 넘기면 "읽지 못함"(`size: None`)으로 알리고 다음 장으로 간다. 멈춘 채 남은 읽기 스레드가 4개면 새 읽기를 시작하지 않고 바로 "읽지 못함"(스레드가 쌓이지 않는다). **waker 패닉은 `catch_unwind`로 삼킨다.** **웹툰을 끈 뒤 큐 비우기**: `set_wanted(빈 목록)`이 대기열이 비어 있으면 아무것도 안 하고(프레임마다 불려도 값싸다), UI `drive_webtoon`이 웹툰이 아닐 때 빈 목록을 넘긴다(한 줄).
- **L-2**: `SizeProbe`에 세대 번호를 두고 `reset`마다 올린다. 조회를 시작할 때의 세대와 끝났을 때가 다르면(조회 중에 새 목록이 열렸다) 결과를 버린다(시험: 멈춘 조회 중 reset → 이전 목록 결과가 오지 않음).
- **D-72(비현재 장 실패를 알릴 방법) 결정**: **상태 줄에 개수로 알린다**("열지 못한 장 N개", 웹툰에서만, `Viewer::webtoon_failed_pages()`). 새 `Notice`를 띄우지 않는 이유: 비현재 장의 실패는 스크롤하는 동안 계속 생길 수 있어 알림이 덮어쓰며 깜박이고, 배너가 현재 장 실패와 헷갈린다. 접근성 이름은 같은 상태 줄 문자열을 읽으므로 따로 추가하지 않는다(상태 줄이 그림 영역의 접근성 이름에 들어 있음: M5-12). 자리의 회색 칸·재시도 규칙은 D-71·D-69 그대로.

## D-88 M6a 이월·미완(잠정 채택)

- **M6b로 남긴 것(명세 7~10번)**: 썸네일 목록·파일 선택창 UI(가상화·텍스처 풀 ≤ 64·접근성·두 쪽/웹툰 공존), 감시 연결(신호 → `ScanTask` → `on_rescan_*` → 썸네일·메인 갱신, 알림 표시), 설정 UI(감시 켬/끔·썸네일 패널·디스크 캐시 켬/끔·지우기), 제어 채널 `state`의 썸네일 상태, 스크린샷, `--bench-thumbs`·스크롤 프레임 시간(P8 앱 몫), UI가 `ScanTask`로 갈아타기, `Viewer::set_default_sort`·`ThumbService`에 설정 연결, 설정의 `thumbs_dir()`로 `DiskConfig` 만들기.
- **코어에서 안 한 것**: 썸네일 JPEG DCT 축소 디코드·EXIF 내장 썸네일 활용(D-83), 디스크 캐시 무손실 압축(RGB 변환만 있고 이후 flate2 등은 안 씀: 장당 약 125 KB라 256 MiB에 ≈ 2,000장 — 큰 폴더는 이 상한이 빨리 찬다; 사용자가 크기를 정하는 설정은 M15), 감시의 이름·개수가 같은 제자리 수정의 즉시 감지(30초 강제 훑기로만), 압축 파일 감시의 시작 시 비교 기준(`known: None`), 새로 생긴 파일을 무작위 가방에 즉시 넣기(다음 바퀴부터), 형제 압축 파일의 이미지 유무 확인, 파일 관리자 순서의 OS 일치(D-86 한계).
- **사용자 판단 대기 항목(D-60·D-82 GPS 안내·D-09·D-39·D-40·D-31·D-07)은 건드리지 않았다.**

## D-89 M6b 썸네일 띠·파일 선택창: 상태·명령·키(잠정 채택)

- **둘은 한 패널이다**: 창 아래 `Panel::bottom`. **띠**(가로 한 줄, 높이 122 논리 px)는 `ViewOptions::thumb_strip`(설정 `thumb_strip`, 기본 꺼짐), **선택창**(같은 칸을 큰 격자로, 창 높이의 약 60% + 머리줄)은 세션 값이다(`Viewer::picker`: 목록 위치 커서 + UI가 알려 주는 한 줄 칸 수). 선택창이 열려 있으면 띠 대신 격자가 보이고 보던 그림은 위쪽 남은 영역에 계속 보인다.
- **명령(전부 원격 불가: D-43 규칙, 상태는 `state.thumbs`로 읽기만)**: `ui.thumbs` **`L`**(띠 켜기/끄기; 선택창이 열려 있으면 그것만 닫는다), `ui.picker` **`Cmd/Ctrl+L`**(선택창 열기/닫기: 커서는 보던 파일에서 시작), 선택창이 열려 있는 동안에만 켜지는 `picker.left/right/up/down/home/end`(**방향키·Home·End**: 커서만 옮긴다, 보던 파일은 안 바뀐다)·`picker.open`(**Enter**: 커서의 파일로 가고 닫는다)·`picker.close`(**Esc**: 바꾸지 않고 닫는다), `nav.goto`(키 없음: 썸네일 클릭. 키보드 대체 경로는 선택창, a11y 시험 갱신), `list.watch` **`Alt+F`**(폴더 감시 켜기/끄기), `ui.thumb_cache` **`Alt+T`**(디스크 캐시 켜기/끄기), `ui.thumb_cache_clear` **`Alt+Shift+T`**(캐시 지우기 → `Effect::ClearThumbCache`, 알림 "썸네일 캐시를 지웠습니다 (N개 파일)"). 이 앱 키 표의 빈 키이고 경쟁 앱 키를 보지 않았다.
- **키 충돌 시험 갱신**: `picker.*` 행이 표 앞쪽(도움말 뒤)에 있어 방향키·Home/End·Enter·Esc의 공유 키가 7개 → 12개가 됐다(`only_the_documented_keys_are_shared…`, `no_two_commands_share…`에 Enter 추가, `arrow_keys_pan…`은 선택창이 먼저임을 단언). 한 장 보기 띠에서는 기존 `←→`·Home/End가 그대로 이전·다음·처음·끝이므로 띠 전용 키는 없다.
- **`GoTo(n)`**: 두 쪽 보기는 `spread_jump`(쌍 위상 유지), 웹툰은 그 장으로 스크롤, 한 장 보기는 `set_index + show_current`. 이미 보는 파일·범위 밖은 아무 일도 안 한다(시험 12개: `view/thumbs_tests.rs`).
- **한계(선택 사항으로 미룬 것)**: 선택창의 이름 검색·필터 칸은 안 만들었다(D-93). 선택창에서 마우스로 칸을 누르면 그 파일로 가고 닫는다(커서만 옮기는 마우스 동작은 없다). 선택창이 열려 있어도 다른 키(`N`·`Delete` 등)는 보통대로 동작한다(모달이 아니다).

## D-90 M6b 패널 구현: 가상화·텍스처 풀·접근성·뷰포트(잠정 채택)

- **가상화**: 배치는 순수 함수(`app/thumbs/layout.rs`, 시험 포함). 보이는 칸 `[first, end)`와 앞뒤 여유(≤ 96칸씩, 서비스 `capacity()` 256 안)만 `ThumbDemand`로 요구하고(`Visible`/`Near`), 요구 서명(구간·목록 길이·양 끝 소스)이 같으면 다시 보내지 않는다. 시험: 1000장 폴더에서 요구 ≤ 256, 끝까지 휠로 굴려도 텍스처 ≤ 64. 패널이 안 보이면 요구를 비워(진행 중 작업 취소) 텍스처를 놓는다(메모리·디스크 캐시는 남는다). 서비스(스레드 3개)는 패널을 처음 열 때 만든다.
- **텍스처 풀 ≤ 64**: 보이는 칸 수가 어떤 창 크기에서도 64 이하가 되게 칸을 키운다(띠: 칸 폭 ≥ 창 폭/62, 격자: 반복해 칸 폭을 1.1배씩 키움; 7680×4320·NaN·음수 입력 시험). 썸네일 하나는 egui 텍스처 하나(`ctx.load_texture`, 선형 필터, 알파는 곱하지 않은 그대로), 풀은 소스별 하나이고 `Arc<Thumb>`가 같으면 다시 올리지 않으며, 프레임 끝에 64개를 넘으면 가장 오래 안 쓴 것부터 놓는다. 아틀라스는 안 했다. **GPU 바이트는 `MemoryBudget`에 안 잡는다**: 최대 64 × 256 KiB = 16 MiB로 고정이고 현재 이미지 예산과 섞이면 서로 밀어낸다(D-83과 같은 이유). 길이가 안 맞는 썸네일 버퍼는 `ColorImage`(패닉)에 넣기 전에 걸러 실패 칸으로 그린다.
- **칸 모양**: 그림 자리(비율 유지, 확대는 원본 크기까지) + 왼쪽 위 번호 배지 + 아래 파일 이름 한 줄(말줄임, `source_label` 정화 이름). 보던 파일 = 파란 2 px 테두리, 선택창 커서 = 흰·검정 이중 링(기존 초점 링 `FOCUS_RING`). **만드는 중** = 흐린 칸 + "…", **실패** = 붉은 칸 + 붉은 원 안 "!"(빈칸으로 두지 않는다), 길이가 안 맞는 버퍼도 같은 실패 칸.
- **접근성**: 패널 `ListBox`("썸네일 목록"/"파일 선택"), 칸마다 `ListBoxOption`("N번째, 이름" + 만드는 중·"썸네일 실패: 이유" + 보던 칸이면 ", 보는 중", `selected` 표시). 칸의 `Sense`는 `CLICK`만(초점을 받지 않는다): 키보드는 코어 명령이 맡고, 초점 칸에서 Space가 클릭과 `nav.next`로 두 번 동작하는 일을 막는다. 문구는 `MsgKey`(ko/en, 누락 키 시험).
- **뷰포트 공존**: 패널이 `CentralPanel`보다 먼저 자리를 잡아 캔버스가 그만큼 작다(`set_viewport`가 그 크기를 받는다). 시험: 한 장 보기(그림이 위로 올라감)·두 쪽 보기(두 쪽 모두 패널 위)·웹툰(장이 패널 위 영역에만)·GoTo 동작. 줌 컨트롤은 패널 높이만큼 위로 비킨다. 전체 화면에서도 같은 키로 켜고 끈다.

## D-91 M6b 감시·스캔 연결과 알림(잠정 채택)

- **스캔 교체**: UI의 자체 스캔 스레드를 코어 `ScanTask`로 바꿨다(첫 200개가 나오면 `on_scan_progress`로 목록을 먼저 보여 이웃으로 넘길 수 있고, "읽는 중… N개"는 0.1초마다 갱신, 새 스캔·닫기·놓기는 이전 것을 취소). 시험 훅 `scan_hook`으로 느린 `read_dir`을 흉내 낸 시험: 420장 폴더에서 읽는 도중 첫 묶음 200+장이 보이고 프레임 최악 < 150 ms(UI 비차단).
- **감시**: 설정 `watch_folder`(기본 켬)이면 `Viewer::watch_target()`이 바뀔 때마다 `FolderWatcher`를 다시 만든다(폴더 + 재귀 옵션, 압축 안이면 압축 파일). 신호는 한 번에 하나만 처리한다(도는 중에 또 오면 끝난 뒤 한 번 더; 첫 읽기·경로 해석 중에는 시작 안 함). 폴더는 `ScanTask`, 압축은 작업 스레드에서 다시 열어 `on_rescan_folder`/`on_rescan_entries`에 넘기고, 읽기 실패는 `ScanFailed` 알림(취소는 조용히). 알림 문구는 M6a 것(`폴더가 바뀜: N개 추가…`, `보던 파일이 사라져 이웃 파일로…`)을 그대로 상태 배너에 보인다. 시험: 새 파일이 정렬 위치에 들어감·보던 파일 유지, 현재 파일 삭제 → 이웃 + 알림, 같은 이름의 다른 내용 → 그 칸 썸네일이 다시 만들어짐(정확히 한 번 더), 끄면 감시자가 없고 켜면 되살아남, 바뀐 것이 없으면 조용함.
- **바뀐 소스의 썸네일**: `report.changed`의 소스는 텍스처를 놓고 요구를 다시 보낸다. **`ThumbService::invalidate`는 부르지 않는다**: 캐시가 (소스, 지문) 키라 지문이 바뀌면 저절로 새로 만들고, `invalidate`는 요구가 바뀌기 전의 옛 지문으로 한 번 더 만들었다(시험에서 디코드 6회로 드러남, 릴리스 부하에서만 재현). 
- **설정**: 사용자 정렬 유지 옵션용 `Viewer::set_default_sort`는 **시작 때의 설정 정렬**을 한 번 넘긴다(이후 손으로 고른 정렬이 기본값이 되면 옵션이 의미가 없다). 썸네일 디스크 캐시는 `설정 폴더/thumbs/`(격리 실행·시험은 설정 폴더가 없으면 메모리만), 켬/끔은 `thumb_disk_cache`, 캐시 지우기는 서비스가 없어도 폴더를 직접 비운다.

## D-92 M6b 제어 채널·스크린샷·P8 벤치(잠정 채택)

- **`state.thumbs`(읽기 전용)**: `strip`·`picker`·`picker_cursor`·`open`·`visible`[first,end)·`ready/loading/failed`·`textures`/`pool_max`/`peak_textures`·서비스 통계(requested·mem_hits·disk_hits·decoded·failed·pending·disk_writes·mem_*)·`watching`·`rescanning`·`scanning`. 켜고 끄는 명령은 원격 불가(시험이 단언). 선택창은 새 제어 명령 대신 제어 빌드 전용 인자 `--picker`(목록이 갖춰지면 한 번 연다)로 스크린샷에 쓴다. 띠·두 쪽·웹툰은 설정 파일로 켠다(M5와 같은 방식).
- **스크린샷(직접 열어 봄, `_workspace/gan/M6/shots/`, `scripts/shots-thumbs.sh`)**: 01 띠 1000장(p0500에서 열어 현재 칸이 가운데·파란 테두리, 양옆 칸은 그림, **p0498·p0503 실패 칸은 붉은 칸 + "!"**), 02 격자 선택창(머리줄 "파일 선택 500 / 1000 + 안내", 3줄 중 가운데 줄에 보던 칸(흰 이중 링 커서), 맨 윗줄은 스크롤로 반쯤 잘림, 실패 칸 둘), 03 두 쪽 보기 + 띠(두 쪽 모두 패널 위, 6칸, 보던 칸 1), 04 **만드는 중(…) 6칸 + 준비된 4칸 + 실패 1칸**(24 MP JPEG라 디코드가 느린 폴더, 제어 채널이 `ready>0·loading>0·failed>0`일 때 찍음), 05 웹툰 + 띠(장 경계·간격이 패널 위 영역에만). 이상한 점은 보지 못했다. **보지 못한 것**: 스크롤 중 화면(정지 화면만), 고해상도(2×) 모니터가 아닌 환경에서의 선명도(캡처는 2048×1536, 칸 그림 선명함은 눈으로 괜찮았으나 M6-13 실기기 확인), 라이트 테마 패널, 영어 UI 화면(문구는 시험이 두 언어를 확인).
- **P8 앱 벤치 결과(Apple M4, release+control, 5회 중앙값, performance.md)**: 1000장(2~6 MP JPEG) 선택창 격자 보이는 18칸 **콜드 159 ms**(목표 ≤ 1 s), **디스크 적중 재열기 10 ms**(디스크 적중 48장 포함), 스크롤(1500 px/s·8초) 중 칸이 안 찬 채 보인 프레임 **0**, 텍스처 최대 18/64, 최대 RSS 378 MiB, `draw` CPU p95 0.04 ms. 프레임 시간은 P9와 같은 환경 한계(창이 합성기에 안 그려져 캡처 렌더 강제 → 렌더 패스 간격 p95 19.8 ms는 캡처 읽기 포함·vsync 빠짐, 순수 목표 ≤ 16.7 ms와 비교할 수 없음; 실기기 M6-12).

## D-93 M6b 시험 정정·이월(잠정 채택)

- **흔들리던 UI 시험(`meta::clicking_a_tab_selects_it`)**: 원인 가설 = 글자 자리가 누르는 사이에 옮겨 감. 사진 정보 창은 메타를 비동기로 읽는 동안 작다가 읽고 나면 커지므로, `until_text`가 탭 글자를 본 뒤 6프레임을 기다려도(메타 읽기가 부하로 늦으면) 창이 다시 커지며 탭이 움직여 누름이 빗나간다. 고침: (1) 시험이 메타 읽기가 끝날 때까지 기다린 뒤 누른다, (2) 공용 `Harness::click_text`가 글자 자리가 두 프레임 연속 같을 때까지(최대 12프레임) 돌린 뒤 누른다. **재현은 못 했다**(디버그 ≈ 140회·부하 80회·릴리스 190회 모두 통과): 고침이 효과가 있는지는 앞으로 더 지켜봐야 한다.
- **같은 날 내 새 시험의 흔들림**: `a_replaced_file…`이 릴리스 병렬 실행에서 약 절반 실패 → 위 D-91의 `invalidate` 중복 만들기 원인을 찾아 고침(그 뒤 릴리스 전체 40회 병렬 0 실패).
- **이월·미완**: (1) 선택창 이름 검색·필터 칸(선택 사항), (2) 선택창에서 마우스로 커서만 옮기기·마우스 호버 이름 도구 설명, (3) 띠 칸의 EXIF 방향은 썸네일에 이미 적용돼 있으나 애니메이션 GIF의 포스터 프레임만 보인다, (4) 압축 안 항목은 디스크에 안 남기므로(D-83) 압축 폴더의 재열기는 메모리 캐시뿐, (5) 설정 파일에 띠 상태가 저장되지만 선택창 열림은 저장하지 않음, (6) 실기기 M6-11~M6-15, (7) 스크롤 중 프레임 시간의 비캡처(실제 vsync) 측정, (8) 진행 표(`docs/progress.md`) 갱신과 커밋은 오케스트레이터 몫.

## D-94 M6 수정 2회차: 썸네일 서비스 선형화·패닉 방어·세대 의미(잠정 채택)

- **제곱 시간(평가 HIGH-1·2)**: 원인이 둘이었다. (1) 앞단 스레드가 디코드가 하나 끝날 때마다 요구 전체를 다시 훑었다(항목마다 락·디스크 조회·`set_demand`) → 이제 **요구가 바뀔 때(`seq` 변화)만 훑고**, 디코드가 끝났을 때는 결과만 거둔다(디스크 조회는 요구 변경당 한 번). (2) 훑은 뒤 `DecodeService`에 항목 전부를 맡기면 그쪽의 고르기(`pick`)가 항목 수에 비례해 느려진다(4096개 × 4096번) → 앞단이 우선순위 순 대기 목록을 쥐고 **앞쪽 `WINDOW` = 16개만** 맡기며 끝날 때마다 다음 몫을 채운다(창은 **끝나지 않은 항목만** 뽑고, 끝난 머리는 하나씩 걷으며, 멈춘 머리 뒤에 끝난 항목이 창의 4배 넘게 쌓이면 한꺼번에 걷는다: 3회차, 머리 하나가 멈춰도 그 뒤 항목이 굶지 않는다. 시험: 40칸 중 첫 디코드가 막힌 채 39칸 Ready). 측정(디버그, 없는 파일 N개 모두 실패까지): 1024개 약 0.1 s·2048개 약 0.2 s로 선형(이전: 2048개 2.6 s·4096개 9.1 s). 시험: 훑은 횟수 ≤ 2(`ThumbStats::demand_passes`: 요구가 바뀔 때만 늘어야 한다, 결정적), 2배 크기 → 시간 3배 미만(세 번 중 최소값), 실제 앱 크기(`capacity` 255) 10,000건 요구. 부하 상태에서 `./verify.sh` 반복 통과로 확인했다(보고 참조).
- **세대 의미(평가 3b)**: `ThumbDemand::generation`이 바뀌면 **메모리 썸네일·실패 기록을 버리고** 진행 중 디코드를 취소해(낡은 파일을 읽었을 수 있다) 요구한 것을 처음부터 다시 만든다(디스크 캐시는 지문이 맞으면 그대로 쓴다). 문서와 동작을 일치시켰다(이전: 메모리에 있는 것은 세대가 바뀌어도 다시 만들지 않았다). UI는 0만 보낸다. 시험: 같은 세대는 다시 만들지 않음, 세대 변경은 다시 만듦(메모리·실패), 진행 중 디코드가 취소되고 다시 읽음.
- **패닉 방어(보안 M-1)**: 앞단 `tailview-thumb`의 (a) 결과 하나의 처리, (b) 한 바퀴 전체, (c) waker 호출을 `catch_unwind`로 감싼다. (a)의 패닉은 그 항목만 `Internal` 실패, (b)의 패닉은 그 요구의 미완 항목을 `Internal` 실패로 두고 계속한다(영구 "만드는 중" 방지). 시험용 고장 주입(`#[cfg(test)]`)과 패닉하는 waker로 세 경로를 시험한다.
- **취소 경로(평가 3a)**: `DecodeService`는 낡은 결과를 앞단에 전달하지 않는다(`finish`의 `stale`). 그래서 앞단의 `Cancelled` 분기는 방어 경로로 남기고(`ThumbService::deliver`로 직접 시험), 스크롤로 빠졌다 돌아온 항목이 Loading → Ready가 되는 것을 행동으로 시험한다. 지문 비교(`status`)·디스크 끄기(읽지도 쓰지도 않음)·연속 8번 쓰기 실패 시 자동 끄기도 시험을 추가했다.
- **일시 실패(보안 L-5)**: `Busy`·`Timeout`은 실패 칸으로 보이되(조용히 빈칸 금지) **영구 기록이 아니다**: 화면에서 빠졌다 다시 요구에 들어오면 한 번 더 시도한다(같은 요구를 다시 주는 것으로는 재시도하지 않아 느린 파일을 계속 두드리지 않는다).
- **LRU 항목 몫(보안 L-6)**: 항목마다 256 B를 더해 센다(`SLOT_OVERHEAD`). `capacity()`도 이를 반영해 기본 설정에서 256 → **255**다(D-83의 256은 이 값으로 읽는다).
- **뮤테이션 확인(3회차 정정)**: 2회차에 "서비스 11건 중 9건은 처음부터 잡았다"고 적었으나 틀렸다. 평가에서 항목 단위 `catch_unwind`(결과 하나의 패닉이 다른 미완 항목을 실패로 만들지 않는가)와 `wake()`의 `catch_unwind`(waker 패닉이 미완 항목을 실패로 만들지 않는가)가 시험 구멍으로 드러났다(앞단이 죽는 것만 보던 시험이라 바퀴 단위 수습이 가려 줬다). 3회차에 두 시험을 더했고(`a_panic_on_one_result_leaves_the_other_pending_item_alone`: 한 칸을 문으로 막은 채 다른 칸에 패닉 주입 → 막힌 칸은 실패가 아니라 만드는 중; `a_panicking_waker_does_not_fail_the_items_that_are_still_pending`), 두 `catch_unwind`를 지운 뮤턴트를 각각 그 시험이 잡는 것을 확인했다. `Cancelled` 분기·호출자 세대 증가는 2회차에 시험을 더해 잡았다.

## D-95 썸네일 디스크 캐시를 캐시 위치로(보안 M-4, 잠정 채택)

- 이전에는 설정 폴더 아래(`%APPDATA%`(로밍)·`Library/Application Support`)였다. 256 MiB 이미지 캐시가 로밍 프로필·백업에 들어가므로 **캐시 위치**로 옮긴다: macOS `~/Library/Caches/tailview/thumbs`, Windows `%LOCALAPPDATA%\tailview\thumbs`(`%APPDATA%`만 있고 `LOCALAPPDATA`가 없으면 로밍에 쓰지 않고 디스크 캐시 없이 산다), 그 밖 `$XDG_CACHE_HOME` 또는 `~/.cache`의 `tailview/thumbs`. 환경변수가 상대 경로면 거부(기존 규칙).
- **`TAILVIEW_SETTINGS_DIR` 호환**: 있으면 이전처럼 그 폴더 아래 `thumbs/`(격리 실행·시험·스크립트가 사용자 캐시를 건드리지 않는다). 실제 실행의 위치 결정은 `from_creation`(`thumb_cache_dir`)에서만 하고 `with_settings`(시험 경로)는 설정 폴더 아래를 그대로 써서 시험이 사용자 캐시를 쓰지 않는다. 저장이 막힌 실행(설정 폴더 없음)은 디스크 캐시도 없다.
- **고지**: 명령 이름에 "사진 축소본이 이 컴퓨터에 저장됩니다"(영어 "small copies of your pictures are stored on this computer")·지우기에 "저장된 사진 축소본 삭제"를 넣었다(도움말·명령 목록에 보인다). 시험 `the_thumbnail_cache_commands_say_that_picture_copies_are_stored`.
- **옮기기**: 이전 위치의 캐시는 옮기거나 지우지 않는다(M6은 아직 커밋 전이라 사용자 환경에 이전 위치 캐시가 없다). 실기기 확인은 device-checklist M6-16.
- **이월**: 이동식·네트워크 볼륨의 사진은 디스크에 남기지 않는 옵션(경로 앞부분·드라이브 종류 판정이 필요하고 Windows 판정은 M10 `tailview-platform` 몫).

## D-96 디스크 캐시 방어·삭제 연동(보안 M-5·L-1·L-2, 잠정 채택)

- **슬롯 열기(L-1)**: 캐시 파일을 `O_NONBLOCK | O_NOFOLLOW`로 연다(FIFO를 슬롯에 놓아 읽기 스레드를 멈추거나 링크로 다른 파일을 읽게 하지 못한다. 종류는 열린 핸들로 한 번 더 확인). `mtime` 갱신 열기도 같은 옵션. 시험: 유효 항목을 가리키는 심볼릭 링크는 따라가지 않음, FIFO가 읽기를 막지 않음(5초 안에 돌아옴).
- **권한(L-2)**: 임시 파일을 0600으로 만든다(umask에 기대지 않음). 이미 있던 캐시 폴더가 그룹·기타 권한을 가지면 0700으로 조인다(우리 것이 아니라 못 조이면 열기 실패 → 메모리만). Windows는 사용자 프로필의 ACL을 따른다.
- **삭제 연동(M-5)**: `confirm_delete`가 성공하면 `Effect::ForgetThumb { id, stamp }`(지운 파일의 지문)를 낸다. UI는 텍스처를 놓고 `ThumbService::forget`(메모리·실패 기록·디스크 항목 제거)을 부른다. 서비스가 아직 없으면 캐시를 열지 않고(폴더를 훑지 않음) `DiskCache::remove_in`으로 그 파일만 지운다. 휴지통 이동에 실패하면 아무것도 지우지 않는다. 앱 밖에서 지운 파일의 썸네일은 키(지문)가 안 맞아 쓰이지 않다가 상한 정리로 나간다.
- **뮤테이션**: 슬롯 열기 옵션 둘·0600·폴더 조이기·머리 키 검사·mtime 갱신·삭제 사용량 갱신 모두 시험이 잡는다(이전에 생존한 D4·D10 포함).

## D-97 감시·다시 훑기·탐색 보강(보안 M-2·M-3·L-7·L-8·L-9·L-12·L-13, 평가 4·5·6, 잠정 채택)

- **불완전한 훑기(M-2)**: `FolderCollection::incomplete()` = 하위 폴더 `read_dir`·항목·`file_type` 오류, 사라진 것이 아닌 `metadata`·`dir_id` 오류가 있었다. `Viewer::on_rescan_folder*`는 `truncated() || incomplete()`를 `apply_rescan`에 넘겨 **못 읽은 것을 "사라짐"으로 병합하지 않는다**(chmod 000 하위 폴더 시험). 읽는 중 사라진 항목(`NotFound`)은 오류가 아니다.
- **최소 간격(M-3)**: 다시 훑기 사이에 `max(2 s, 마지막 훑기에 걸린 시간 × 10)`를 둔다(`ViewerApp::rescan_min_gap`, `Watch::last_start·last_took`). 기다리는 동안 신호는 `again`으로 남고 `request_repaint_after`로 다시 확인한다. 첫 훑기는 바로.
- **주기 하한(L-7)**: `WatchConfig::poll`은 250 ms 아래로 내려가지 않는다(0을 줘도 CPU를 태우지 않음. 시험 빌드만 1 ms).
- **형제 찾기(L-8·L-9)**: `Open`·`Close`·`Drop`(새 목록)이면 진행 중인 형제 찾기를 취소한다. 압축 형제는 **지원하는 형식만** 후보(RAR 같은 미지원 압축에서 멈춰 그 뒤로 못 가는 문제 제거)이고 거부 경로를 건너뛴다. 후보 폴더의 이미지 확인(`find_first_image_cancellable`)에도 취소가 듣는다.
- **되돌린 파일(L-12)**: `deleted`에 지운 시점의 `delete_epoch`를 함께 기록한다. 다시 훑기는 시작할 때의 `delete_epoch`를 들고 가서(`on_rescan_folder_started_at`) **그보다 나중에 지운 파일만** 낡은 결과로 보고 거르고, 그 전에 지운 파일(휴지통에서 되돌렸을 수 있다)은 훑기를 믿어 되살리고 기록을 걷는다. 지문(길이·mtime)으로는 복원한 파일을 가려낼 수 없어 시작 시점 비교를 택했다.
- **벤치 폴더(L-13)**: `--bench-thumbs` 임시 폴더는 예측 가능한 이름을 `remove_dir_all`하지 않고, 시각이 든 새 이름에 `create_dir`(0700)로만 만든다.
- **시험 정정(평가 4·5·6)**: waker가 한 번 패닉해도 다음 변화를 알리는지(W5), `ch1·ch2·ch3·ch4`에서 이전 폴더가 바로 앞(B3)·숨김 폴더가 답이 되는 배치(B2), `job_tests`의 시간 단언을 상태(`found()==0`에서 막힌 채 `spawn`이 돌아옴, 취소 뒤 +1개 이내)로 바꿈.
- **남은 생존 뮤턴트(알고 둠)**: UI의 훑기 시작 `delete_epoch` 전달 한 줄(코어 의미는 시험함; 3회차에 UI 삭제 흐름 시험은 더했지만 되돌린 파일 경로는 안 함), `find_first_image_cancellable`에 안쪽 취소를 넘기는 인자(바깥 반복이 같은 토큰을 이미 확인해 관찰할 수 없음).

## D-98 M6 수정 2회차 이월(잠정 채택)

하지 않은 항목과 근거(모두 LOW, 사용자 판단 대기 항목은 건드리지 않았다):

| 항목 | 이월 근거 |
| --- | --- |
| L-3 키에 파일 ID·앞뒤 해시 | 키(경로·길이·mtime) 충돌은 같은 경로·같은 길이·같은 mtime의 다른 내용뿐이다. 공격자가 쓸 수 있는 건 자기 파일의 낡은 썸네일을 보게 하는 정도이고, 파일 ID는 Windows 쪽 API가 M10 몫이다 |
| L-4 `DiskCache::open`을 UI 스레드 밖으로 | 열기는 폴더 하나를 훑는 정도(≤ 10,000개)이고 서비스는 처음 썸네일을 켤 때 한 번 만든다. 실기기에서 느리면(M6-12) 그때 옮긴다 |
| L-10 무작위 `in_list` 선형 탐색 | 목록 상한(수만)에서 한 번 이동에 O(n)이고 사람 속도라 체감되지 않는다 |
| L-11 막힌 스캔·감시 스레드 수 상한 | 새 훑기는 이전 것을 취소하고 한 번에 하나만 돌린다. 막힌 파일 시스템에서 취소가 듣지 않는 스레드가 쌓일 수 있으나 `Drop`이 기다리지 않는 구조라 UI는 멈추지 않는다. 쌓이는 수 상한은 M10 플랫폼 층에서 한다 |
| L-14 상한 초과 폴더의 서명 순서 의존 | 20만 개를 넘는 폴더는 `read_dir` 순서에 서명이 달라질 수 있어 불필요한 훑기가 날 뿐이다(정확성 영향 없음) |
| 평가 7 압축 대상 30초 강제 훑기 | 큰 압축을 네트워크에서 볼 때 헤더를 30초마다 다시 읽는다. 길이·mtime 서명이 있으므로 압축 대상은 강제 훑기를 빼도 되지만, 제자리 수정 감지 정책과 같이 정해야 해서 M10 전에 사용자 판단 후 한다 |
| 평가 9 C2·R7·N5 | 나머지 작은 생존 뮤턴트(`meta` 4 MiB 뒤 EXIF 조건, 중복 ID 첫 항목 유지, 무작위 되짚기 기록). 동작에 영향이 작고 각 모듈 시험을 늘릴 때 같이 한다(D4·D10은 이번에 시험을 더함) |
| 이동식·네트워크 볼륨 제외(M-4) | D-95 |
| 솔리드 7z·tgz에서 작업자 2개의 O(n²) 재풀기(보안 미확인) | 실제 솔리드 압축으로 CPU를 재야 해서 실기기 몫(M4 압축 성능 측정과 함께 본다) |

## D-99 M6 수정 3회차(잠정 채택)

- **[HIGH] 요구 서명이 같은 길이의 변경을 못 알아봄(Rust 리뷰 H-1)**: `Sent`(처음·끝·길이·머리·꼬리 `SourceId`)는 이름 바꾸기나 디바운스 안의 "하나 사라지고 하나 생김"처럼 **길이·양끝이 그대로인 변경**에서 같아 새 `SourceId`가 요구되지 않았고 칸이 영구 Loading이었다. 고침: 스캔이 반영될 때(`poll_scan`의 `on_scan`)와 다시 훑기가 바뀐 것이 있을 때(`poll_rescan`, `!report.is_noop()`) `ThumbUi::list_changed()`로 `sent`를 비운다(다음 프레임에 요구 한 번 더; 서비스는 (소스, 지문)이 같은 것을 다시 만들지 않는다). 회귀 시험: 보이는 칸 안에서 파일 이름을 바꾸면 새 칸이 Ready(뮤턴트 = `list_changed`를 비움 → 시험이 잡음).
- **[MED] 막힌 머리가 창 뒤 항목을 굶김(평가 MED-1)**: D-94 참조. 평가자 탐침을 단언형 시험(`one_stuck_decode_at_the_head_does_not_starve…`)으로 가져왔다.
- **[MED] `catch_unwind` 시험 구멍(평가 MED-2)**: D-94의 정정 문단 참조.
- **[MED] 다시 훑기 시작 실패(리뷰 M-4)**: `ScanTask::spawn`·작업 스레드 생성이 실패하면 조용히 넘기지 않고 `Notice::ScanFailed(Internal)`을 알리며 신호(`watch.again`)를 남겨 최소 간격 뒤에 다시 시도한다. 시험은 `Watch::fail_spawn`(`#[cfg(test)]`)으로 실패를 만들고, 풀면 다시 시도해 목록이 갱신되는 것까지 본다.
- **[LOW]** `ForgetThumb` UI 시험(패널을 연 앱·연 적 없는 앱 둘 다 디스크 파일이 지워짐), `job_tests`의 남은 시간 의존(느린 `sleep`)을 문(`Gate`)으로 교체(13번째 항목 앞에서 막아 "아직 읽는 중", 6번째 항목 앞에서 막은 채 취소).
- **이월(하지 않음)과 근거**:
  - 리뷰 M-2(다시 훑기 병합의 O(n) 복제): 병합은 훑기 한 번에 목록 길이 O(n) 한 번이고(디바운스·최소 간격으로 초당 한 번 미만) 목록 상한(수만)에서 수 ms다. 측정 없이 구조를 바꾸지 않는다.
  - 리뷰 M-3(무작위 가방 O(n)): 사람이 키를 누르는 속도에서 O(n)이라 체감되지 않는다(D-98 L-10과 같은 근거).
  - 리뷰 M-5(프레임당 할당)·M-6(`paint` 180줄 분할): 동작·정확성 영향이 없고 실기기 프레임 시간(M6-12)에서 문제가 보이면 그때 한다. 분할은 스크린샷 비교 시험과 같이 해야 안전하다.
  - 리뷰 M-7(시간 의존 시험): 남은 것은 상한이 넉넉한(10초 대기·수십 ms 간격) 대기 루프뿐이고 부하 속 `./verify.sh` 3회 통과로 확인했다. 새로 흔들리는 시험이 나오면 문으로 바꾼다.
  - 리뷰 LOW 전부: 동작·보안 영향이 없는 정리 성격이라 M10 전 정리 때 한꺼번에 본다.

## D-100 M8a 파일 관리 구조(잠정 채택)

- **계획 먼저**: 모든 파일 변경은 `Plan`(`Step::Copy/Move/Rename/Erase/Extract`, 이미 정한 최종 경로 포함)으로 먼저 만든다. 만드는 일은 파일 시스템을 바꾸지 않는다(dry-run: `Plan::steps()`). 같은 계획 안의 이름 겹침은 `Namer`가 푼다(같은 이름이 N번 와도 확인 O(N), 대소문자 무시). 실행은 `Plan::run(cancel, progress)`: 단계마다 성공·실패를 모으고 취소하면 남은 단계를 하지 않는다(한 단계 실패가 다른 단계를 막지 않는다).
- **효과 모델**: `Viewer`는 파일 시스템을 직접 만지지 않고 `Effect::RunFileOp { id, plan }`을 낸다. UI가 `FileOpTask::spawn`(작업 스레드, 패닉은 모든 단계 `Internal` 실패로, 버리면 취소)으로 돌리고 끝나면 `Viewer::on_fileop_done(id, &report)`를 부른다. 한 번에 작업 하나(`FileOpBusy`), 낡은 번호는 무시, UI가 시작하지 못하면 `fileop_failed_to_start`. 진행은 `FileOpTask::progress()`(바이트·단계), 취소는 `Command::CancelFileOp` → `Effect::CancelFileOp(id)`.
- **변경 신호(M6 H-1)**: 이름 바꾸기·옮기기·지우기·묶기 전환·스캔·다시 훑기·놓기가 목록을 바꾸면 `Viewer::list_revision()`이 오르고 `Effect::ListChanged`가 나간다(UI는 `thumbs.list_changed()`를 부름 — 이미 연결). 길이·양끝이 그대로인 이름 바꾸기도 신호가 나가는 시험이 있다. 기존 휴지통 삭제도 같은 신호를 낸다(`nav_tests`의 기대 효과에 `ListChanged`를 더함).
- **스캔 되살림 방지**: 이름 바꾸기·옮기기로 사라진 옛 경로는 휴지통 삭제와 같은 `deleted` 기록에 올려, 그 전에 읽기 시작한 낡은 스캔이 옛 이름을 되살리지 않는다.
- **새 `ErrorKind` 6개**: `DiskFull`(io `StorageFull`·`QuotaExceeded`), `AlreadyExists`, `BadName`, `SameFile`, `SourceChanged`, `NoTrash`(문구 ko/en).
- **새 의존성 없음**: `Cargo.toml`·`Cargo.lock` 변경 없음(`image` 인코더·`fast_image_resize`는 기존). arboard는 UI 몫이며 M8b에서 연결하고 6절에 판정 행만 먼저 적었다.

## D-101 쓰기 안전·덮어쓰기 금지(잠정 채택)

- **확정 방식**: 임시 파일을 하드 링크로 목적지 이름에 붙인 뒤 임시 이름을 지운다. `link(2)`는 목적지가 있으면(링크 포함) 실패하므로 **원자적 비덮어쓰기**다. 하드 링크를 못 쓰는 파일 시스템(FAT 계열·일부 네트워크 폴더)은 `Unsupported` 등으로 실패하니 존재 확인(`symlink_metadata`) 뒤 `rename`으로 폴백한다 — 이 폴백에는 확인과 rename 사이에 같은 이름이 생길 수 있는 좁은 창이 남는다(기록된 한계, 시험은 폴백에서도 기존 파일이 안 덮이는 정상 경로를 본다).
- **덮어쓰기(`Collision::Replace`)** 는 K8 저장에서 사용자가 확인한 뒤에만(`replace: true`) 쓰고, 목적지가 링크·폴더면 거부한다.
- **교차 볼륨 이동**: `link`/`rename`이 `CrossesDevices`이면 복사(+검증) 후 원본 삭제. 검증은 FNV-1a 64(비암호, 짧게 써짐·I/O 오류용)로 쓴 파일을 다시 읽어 길이·검사값을 확인한다. 복사 중 원본 길이가 달라지거나(자라는 파일: 기대 길이를 넘는 즉시 중단) 끝난 뒤 (길이, mtime)이 다르면 사본을 버리고 `SourceChanged`, 원본은 그대로. 원본 삭제만 실패하면 사본을 남기고 오류를 알린다(데이터를 잃지 않는다).
- **원본 열기**: `open_regular`(거부 경로 검사 → Unix `O_NONBLOCK`으로 열기 → 핸들로 일반 파일 확인)로 FIFO·장치·링크에 멈추지 않는다(시험 포함). 크기는 상한 없이 덩어리(256 KiB)마다 취소·진행을 본다.
- **권한·용량**: io 오류는 `PermissionDenied`·`DiskFull`로 사용자에게 보이고(문구 ko/en), 오류 문구에 경로를 넣지 않는다.
- **이름**: 복사·이동의 목적지 이름은 원본 이름이 규칙을 통과하면 그대로, 아니면 `sanitize_entry_name`으로 바꾼다(Unix에 있는 `a:b.png`를 거부하지 않고 안전한 이름으로). 비 UTF-8 이름은 손실 변환된다(드문 경우).

## D-102 이름 검증·이름 바꾸기(잠정 채택)

- `validate_file_name`은 가장 엄격한 Windows 규칙을 모든 OS에 같이 적용한다(예약 이름은 기존 `is_reserved_device_name`). 입력창 아래에 이유를 보일 `NameProblem`(문구 ko/en)과 `RenameError`(이름 문제·이미 있음·그 밖).
- 입력의 앞뒤 공백은 지우고, 확장자가 없으면 원래 확장자를 붙인다(`complete_extension`: "확장자 유지"가 기본, 확장자를 없애는 이름은 못 만든다 — 드문 요구라 이번엔 두지 않음). 이름이 그대로면 아무 일 없이 닫힌다.
- 대소문자만 다른 이름: 이름이 이미 "있는" 것으로 보이는 대소문자 무시 파일 시스템에서는 같은 파일(`same_file`)이면 임시 이름을 거쳐 두 번 바꾸고 실패하면 되돌린다. 대소문자 구분 파일 시스템은 보통의 이름 바꾸기다.
- 바꾼 뒤: 목록 항목 교체·재정렬(현재 파일 추적), 디코드 캐시·`dims`·거절 기록 제거, `Effect::ForgetThumb`(옛 이름의 썸네일), 북마크 경로 갱신(`SaveBookmarks`), 현재 파일이면 새 이름으로 다시 열기(디코드 캐시는 새 경로로 못 옮겨 한 번 다시 디코드한다). 압축 항목은 `RenameArchive` 알림으로 거부.
- **이월**: RAW+JPG 짝을 같이 이름 바꾸기(명세에는 삭제·이동만 있어 뺐다. `members_on_disk`가 있어 붙이기 쉽다).

## D-103 완전 삭제(K1)·휴지통 없는 위치(잠정 채택)

- 명령 `file.delete_permanent`(`Shift+Delete`)는 휴지통과 같은 확인 상태(`ConfirmDelete`)를 `permanent`로 연다. `default_is_cancel()`이 참이고, 표에서 `file.delete_confirm`(Enter)은 `permanent`일 때 꺼져 **Enter가 `file.delete_cancel`로 간다**; 확정은 `Shift+Enter`(`file.delete_permanent_confirm`)뿐이다. 확인창을 연 뒤 파일이 바뀌면(`DeleteTarget::is_unchanged`: 크기·mtime·Unix 신원) 실행 단계에서 `SourceChanged` → `Notice::DeleteChanged`.
- 완전 삭제는 `Plan::erase`(작업 스레드)이고 이 모듈 밖에 영구 삭제 코드가 없다. `delete.rs`의 "영구 삭제 코드 없음" 설명은 휴지통 경로 한정이다.
- 휴지통이 없는 위치: `Trasher`가 `ErrorKind::NoTrash`를 돌려주면(M8b가 `trash` 크레이트 오류를 이 종류로 바꾼다) `Notice::TrashUnavailable`과 함께 같은 확인이 완전 삭제 확인(`no_trash`)으로 바뀌어 다시 묻는다. 휴지통 오류를 영구 삭제로 **대신하는** 일은 여전히 없다.
- 묶기가 켜져 있으면 숨은 짝(RAW 등)이 `ConfirmDelete.extras`에 같이 잡혀 한 번에 휴지통/삭제된다(`count()`로 개수를 보인다).
- 긴 경로: `extended_path_text`(순수 문자열, 모든 OS에서 시험)가 240자 이상 드라이브·UNC 절대 경로를 `\\?\` 형태로(`/`→`\`, `.`·`..` 정리, 루트 위 `..`는 변환 안 함) 바꾸고 `long_path`가 **파일 시스템을 부르는 자리**(`SourceReader::open`, `DeleteTarget::capture`, `fileops` 전부)에서만 쓴다. 검증·표시·저장에는 원래 경로. Windows 실행 시험은 못 했고 `cargo check --target x86_64-pc-windows-msvc`와 문자열 시험만 했다(체크리스트 M8-05).

## D-104 보관함 4곳(K3)(잠정 채택)

- `Settings.files.library`(4칸)·`library_move`. 값은 **UI 대화상자에서 고른 것만** `Viewer::set_library_dir`/`FileSettings::set_library`로 저장하고(`usable_dir`: 거부 경로 아님·폴더·읽기 전용 아님), 설정 파일에서 읽은 값(절대 경로만 받음)은 보낼 때마다 `usable_dir`로 재확인한다 — 실패하면 `Notice::LibraryUnavailable(n)`.
- 빈 칸이면 `Effect::PickLibraryFolder(n)`(UI가 폴더 대화상자). 같은 폴더면 `SameFile`, 링크·폴더 원본은 `NotRegularFile`, 이름 겹침은 접미사. 이동이면 성공한 원본만 목록에서 빼고 다음 장(없으면 이전)으로 간다(`file_gone`).
- 압축 안 항목은 항상 `Plan::extract`(메모리로 푼 뒤 쓰기, 항목 ≤ 256 MiB, 이름은 마지막 요소를 정화): 모드가 "옮기기"여도 복사로 처리하고 `Notice::SentFromArchive`.

## D-105 RAW+JPG 묶기(K4)(잠정 채택)

- 그룹 = (같은 폴더, 소문자 이름 몸통). 대표 = 우선순위 목록에서 가장 앞(목록에 없는 확장자는 뒤, 그들끼리는 확장자 글자 순이라 결정적). 한 번의 선형 훑기(5만 항목 시험). 지금 연 파일이 숨겨질 짝이면 그 그룹의 대표가 된다(열린 파일이 사라지지 않음).
- 적용 지점: `on_scan`·`on_scan_progress`·`on_rescan_entries`. 놓은 파일 묶음(`Drop`)은 사용자가 고른 그대로라 묶지 않는다. 켜고 끌 때(`Alt+Shift+G`)는 폴더 목록이면 다시 스캔(`ScanFolder`), 놓은 목록이면 켤 때만 지금 목록을 다시 거른다(끌 때 숨긴 항목을 되돌릴 수는 없다).
- RAW 확장자는 아직 `IMAGE_EXTENSIONS`에 없어 스캔에 안 잡힌다(M9). 그래서 지금 눈에 보이는 효과는 같은 이름의 JPG+PNG 짝이고, 삭제·이동 때 `members_on_disk`가 디스크에서 RAW 등 숨은 짝(우선순위·RAW·코어 이미지 확장자, 일반 파일만, 링크·폴더 제외)을 찾아 같이 처리한다.

## D-106 북마크(K5)(잠정 채택)

- 저장: `bookmarks.txt`(설정 폴더) 한 줄 `b = <시각>\t<경로>\t<항목|->\t<이름>`, 필드 안의 `\`·탭·줄바꿈 이스케이프. 상한은 명세 그대로(항목 1,000·경로 4 KiB·파일 256 KiB, 이름 255바이트). 줄 단위로 나쁜 줄만 건너뛰고(`b = 5` 같은 필드 부족·알 수 없는 이스케이프·중복), 파일 전체가 손상(크기·버전·UTF-8)이면 `.bak`(이미 있으면 그대로 둠)으로 옮기고 빈 목록 + `Notice::BookmarksDamaged`. 비 UTF-8 경로는 저장하지 않는다. 쓰기는 `write_bytes(Replace)`(원자적), 너무 크면 오래된 것부터 버린다.
- 명령: 추가·빼기 토글(`Ctrl+D`), 목록 창(`Ctrl+Shift+B`: `bookmark.up/down/open/remove/close`, 창이 떠 있는 동안 다른 명령은 막힘), 최근 N개 열기 = 목록(새것이 앞)에서 `BookmarkOpen(Some(n))`. 열 때 파일이 없거나 일반 파일이 아니면 `BookmarkMissing`.
- 압축(만화 이어 읽기): 압축 경로 + 항목 **표시 이름**으로 저장하고, 열 때 `OpenPath(압축)` 뒤 UI가 `Drop`으로 목록을 만들면 `drop_files`가 그 이름의 항목에서 시작한다(`entry_hint`). 한계: 같은 표시 이름이 둘이면 첫 것, 압축 안이 바뀌어 이름이 없어지면 첫 항목.
- 디스크 읽기·쓰기(`bookmark::load/save`)와 `Viewer::set_bookmarks`/`Effect::SaveBookmarks` 연결은 M8b.

## D-107 외부 편집기(K6)(잠정 채택)

- 검증(`validate_editor`, 등록·실행 때 모두): 이름 1~64자·제어 문자 없음, 인자 틀 ≤ 1 KiB·토큰 ≤ 16·제어 문자 없음, 실행 파일은 절대 경로·`.bat .cmd .lnk .com .vbs .ps1 .scr .pif .msi .js .wsf` 거부(모든 OS·대소문자 무시)·거부 경로 아님·일반 파일(링크는 가리키는 파일)·Unix 실행 비트. macOS는 `.app` 폴더를 받아 `open -a <app> <파일>`로 연다(셸 아님).
- 실행: `prepare_launch`(UI 작업 스레드가 부른다)가 다시 검증하고 인자를 만든다: 인자 틀을 공백으로 나눈 토큰, `{file}` 든 토큰은 파일 경로로(경로가 `-`로 시작하면 `./` 접두, 토큰 안에서도 같음), 파일이 없으면(이미지 없이 실행) 그 토큰만 뺀다. 파일은 항상 인자 하나라 셸 문자(`; $() | &` 등)는 문자 그대로다. UI는 `Command::new(exe).args(args)`만 쓴다.
- 압축 안 항목: 표시 이름의 확장자가 이미지 확장자일 때만(그 밖은 `UnsupportedFormat`) `SourceReader`로 풀어(≤ 256 MiB) `TempArea`에 `tailview-<16자리 16진>.<확장자>`로 쓴다. 폴더는 `root/tailview-<난수>`(Unix 0700)·파일 0600, `cleanup()`/`Drop`이 **우리가 만든 파일**과 빈 폴더만 지운다. 앱 종료·닫기 때 부르는 것은 M8b. 앱이 비정상 종료하면 임시 폴더가 남을 수 있다(시작 때 낡은 `tailview-*` 정리는 이월).
- 난수: `std::hash::RandomState`(OS가 시드) + 시각·프로세스 번호·카운터를 섞은 64비트. 보안용 난수가 아니라(폴더가 0700이고 `create_new`/`DirBuilder`가 충돌을 막는다) 이름 충돌 방지용이라 `getrandom` 직접 의존을 만들지 않았다.
- **드래그로 다른 앱에 넘기기(K6 둘째 행)는 하지 않는다**: egui 0.37·winit 어느 쪽에도 OS 드래그 소스(파일을 끌어 내보내기) API가 없고, 만들려면 플랫폼별 unsafe FFI(`tailview-platform`, D-26 범위)가 필요하다. 대안은 "파일 복사"(탐색기 붙여넣기)·"경로 복사"·"위치 열기"(이미 있음)다.

## D-108 클립보드(K7)·클립보드 이미지 열기(A4)(잠정 채택)

- **arboard 3.7.0 소스 확인(2026-11-29, `~/.cargo/registry/src/*/arboard-3.7.0`)**: `Cargo.toml` `license = "MIT OR Apache-2.0"`, `repository = https://github.com/1Password/arboard`, `LICENSE-MIT.txt`·`LICENSE-APACHE.txt` 있음, `build = false`(build.rs 없음), 기본 기능 `image-data`, macOS는 objc2 계열·Windows는 clipboard-win·windows-sys, Linux는 x11rb(+선택 wayland). **`Set::file_list`가 macOS·Windows·Linux에 구현**돼 있어 후보표(tech-candidates 2.11)의 "파일 목록 복사 미지원"은 낡았다 → 파일 복사는 OS 파일 목록 복사로 할 수 있다. 이미 `Cargo.lock`에 같은 버전이 egui-winit 경유로 들어 있어 deny는 이미 통과 중이다. 직접 의존 추가·연결은 M8b(UI 전용).
- 코어는 클립보드를 모르고 `Effect`로만 말한다: `CopyImage(Arc<ClipImage>)`, `CopyFiles(Vec<PathBuf>)`, `CopyText`(경로·EXIF는 기존 `MetaCopy`/`CopyText` 재사용), `ReadClipboardImage`. 성공 알림은 UI가 실제 복사 뒤 `Viewer::note_copied`로 올린다.
- 이미지 복사는 **지금 가진 가장 큰 버퍼**(`Level::Full`이 있으면 그것, 아니면 화면 맞춤 해상도)에 방향(EXIF×사용자 회전)을 적용한다. 큰 사진을 맞춤으로 보다가 복사하면 화면 맞춤 해상도(긴 변 ≥ 뷰포트×1.5, D-40)로 복사된다 — 원본 해상도 복사(UI가 `Level::Full`을 따로 디코드)는 M8b 과제로 이월한다. 상한은 `Limits::default()`(256 MiB 버퍼·256 MP·한 변 65,535).
- **클립보드 이미지 열기**: `ClipImage::from_clipboard`가 줄 간격(stride)을 풀어 촘촘하게 만들되 **할당 전에** 0 크기·한 변·픽셀 수·버퍼 상한·stride·모자란 데이터를 검사한다(`u32::MAX` 선언·`usize::MAX` stride 시험). 열기는 `SourceId::Memory`(디코드 서비스가 못 연다) 대신 **`to_png()` → `TempArea` 임시 파일**로 하고 일반 파일처럼 연다: 디코드 상한·`catch_unwind`·10초가 그대로 걸리고 새 소스 종류가 필요 없다. 그 파일은 사용자 폴더가 아닌 0700 임시 폴더에 있고 종료 때 지워진다(M8b가 연결).
- 보이는 그대로(`clip.visible`·`file.save_visible`)는 한 장 보기에서만 켜진다: 보이는 영역만 원본 버퍼에서 잘라(큰 이미지도 메모리를 아낀다) 방향을 적용하고 `fast_image_resize` 쌍선형으로 화면 물리 픽셀 크기(논리 × 배율)로 맞춘다. 영역 계산은 `visible_region`(비정상 값·상한 초과는 `None`).

## D-109 보이는 그대로 저장(K8)(잠정 채택)

- `Command::SaveVisible` → `Effect::ShowSaveDialog { suggested }`(`<이름>-view.png`, 정화) → UI가 저장 대화상자에서 고른 경로로 `SaveVisibleTo { path, replace }` → 코어는 원본 파일과 같은 경로면 `SaveFailed(SameFile)`, 아니면 `Effect::SaveImage`를 낸다. UI가 작업 스레드에서 `save_image`(확장자 → PNG/JPEG 92, 인코더는 기존 `image`, EXIF·GPS 없음, 투명은 흰색 합성, `write_bytes` 원자적, `replace == false`면 이미 있을 때 `AlreadyExists` → UI가 덮어쓰기를 물은 뒤 `replace: true`로 다시).
- 시험이 PNG 무손실 왕복·메타데이터 부재(`eXIf`·`Exif`·`iTXt`·`tEXt`·`GPS` 문자열 없음)·JPEG 투명 합성을 본다.

## D-110 M8a 키·명령·한계·이월(잠정 채택)

- **새 명령 30행**(전부 `remote_allowed: false`, 도움말·i18n ko/en 자동): `file.rename`(F2)·`file.rename_apply`·`file.rename_cancel`(Esc)·`file.delete_permanent`(Shift+Delete)·`file.delete_permanent_confirm`(Shift+Enter)·`file.library_1..4`(Ctrl/Cmd+Shift+1..4)·`list.group_files`(Alt+Shift+G)·`file.op_cancel`(Esc)·`bookmark.toggle`(Ctrl/Cmd+D)·`bookmark.window`(Ctrl/Cmd+Shift+B)·`bookmark.up/down/open/remove/close`(창이 열려 있을 때)·`file.editor_1..5`(Alt+Shift+1..5, 등록된 칸만)·`clip.image`(Ctrl/Cmd+C, 사진 정보 창이 열려 있으면 `meta.copy`가 먼저)·`clip.visible`(Ctrl/Cmd+Shift+C)·`clip.file`(Alt+Shift+C)·`clip.path`(Ctrl/Cmd+Alt+C)·`clip.paste_open`(Ctrl/Cmd+V)·`file.save_visible`(Ctrl/Cmd+Shift+S)·`file.save_visible_to`(키 없음: 저장 대화상자 뒤). 키는 이 앱 표의 빈 키만 썼다.
- **기존 시험을 바꾼 곳(의도한 변화)**: 공유 키 시험(12→14: Ctrl+C·Delete가 열려 있을 때만 켜지는 짝으로 늘었고 Enter·Esc·방향키 짝에 새 행이 붙음), `options_tests`의 허용 공유 키에 Delete·C, 삭제 시험의 기대 효과에 `ListChanged`, `every_command_executes…` 효과 없는 명령 목록에 대화상자만 여는 명령, UI 쪽 `F2` 키 매핑·접근성 대체 경로 2건·도움말 시험의 창 높이(8000)와 안정화 조건(표가 145행으로 늘어 줄이 프레임마다 늘어난다).
- **UI 임시 연결(M8b가 교체)**: `ListChanged`는 실제로 연결됐다. 나머지 새 효과는 UI가 아직 처리하지 않아 `RunFileOp`는 `fileop_failed_to_start`로 바로 실패 처리(작업이 "돌고 있는 채"로 남지 않음), 클립보드·편집기·대화상자 효과는 `FileOpFailed(Internal)` 알림, `SaveBookmarks`·`CancelFileOp`는 아무것도 안 한다. 즉 이번 코어만으로는 키를 눌러도 파일이 바뀌지 않는다.
- **이월(조용히 뺀 것 없음)**: (1) UI 전부(이름 입력창·확인 대화·북마크 창·보관함 선택·진행 표시·편집기 등록·클립보드 연결·저장 대화상자·제어 채널 `state` 필드·스크린샷), (2) 묶음 짝 이름 바꾸기, (3) 원본 해상도 이미지 복사, (4) 설정 파일 읽기 쪽 편집기·보관함 등록 UI(값은 쓰기 전 재확인만), (5) 낡은 임시 폴더(`tailview-*`) 시작 때 정리, (6) 휴지통 오류 → `NoTrash` 변환(UI의 `Trasher`), (7) 드래그로 내보내기(근거 D-107), (8) Windows 실행 확인(긴 경로 등, 체크리스트 M8-05).


## D-111 M8b UI 연결: 작업 스레드·클립보드·임시 폴더·북마크(잠정 채택)

- **의존성**: `arboard = "=3.7.0"`을 워크스페이스에 고정하고 `tailview-ui`만 직접 의존한다(기본 기능 `image-data`). 원 출처 확인·판정은 D-108·tech-candidates 6절(이미 lock에 있던 버전, `Cargo.lock`은 ui 의존 목록 한 줄만 바뀜), `./verify.sh --windows`의 deny 통과. 클립보드는 `clip::ClipboardPort`(이미지·파일 목록·비트맵 읽기) 뒤에 두어 시험이 바꿔 끼운다. 핸들은 호출마다 새로 연다.
- **작업 흐름**(`app/files.rs`): `RunFileOp` → `FileOpTask::spawn(plan, waker)`, 매 프레임 `take_report()` → `Viewer::on_fileop_done`(효과 재적용), `CancelFileOp(id)` → `task.cancel()`, 스레드를 못 만들면 `fileop_failed_to_start`. 편집기 준비(압축 풀기)·이미지 저장·클립보드 비트맵 → PNG → 임시 파일은 작업 스레드(`spawn_bg`, 패닉은 `BgDone::Panicked` → 알림)에서 하고 채널로 돌려받는다. 시험은 시간이 아니라 상태(`fileop` 없음, 파일 있음, 알림)까지 프레임을 돌린다.
- **북마크 저장**: 설정 저장처럼 UI 스레드에서 그 자리에서 쓴다(≤ 256 KiB, 원자적). 앞선 저장이 뒤늦게 덮는 경쟁이 없다. 시작 때 `bookmark::load`, 손상이면 `BookmarksDamaged`. 설정 폴더가 없는 실행(시험)은 쓰지 않는다.
- **편집기 실행**: `prepare_launch`(재검증)를 작업 스레드에서 부르고 기존 `launcher`(`system::spawn`)로 `Command::new(exe).args(args)`만 실행. 임시 영역은 `Arc<Mutex<TempArea>>`(뿌리 = OS 임시 폴더). **`Command::Close`·`on_exit`에서 `cleanup`**. 편집기가 쥔 임시 사본이 닫기에 지워지는 것은 명세(종료·닫기 때 삭제)대로다. 붙여넣어 연 이미지는 `<임시>/tailview-<16진>/`에 있고 최근 폴더·마지막으로 본 파일 기록에서 뺀다(`is_temp_path`).
- **붙여넣기(A4)**: `get_image`(UI 스레드, arboard가 OS 비트맵을 `Vec`으로 변환) → 작업 스레드에서 `ClipImage::from_clipboard`(할당 전 0 크기·한 변·픽셀·버퍼·stride·모자란 데이터 검사)·`to_png`·임시 파일. **한계**: 상한 검사는 arboard가 비트맵을 이미 읽은 뒤라 아주 큰 클립보드 비트맵은 읽는 동안 UI가 멈추고 메모리를 쓴다(우리 쪽 할당 전에 거부는 함). 실기기 항목 M8-15.
- **복사 알림 종류**: `Effect::CopyImage`는 이미지·보이는 그대로가 같아서 `run()`이 복사 명령 종류(`clip_kind`)를 기억해 성공 알림(`ClipboardCopied(kind)`)을 가른다. 경로 복사는 egui `copy_text` 뒤 같은 방식으로 알린다.
- **대화상자**: 폴더(보관함)·저장·편집기 실행 파일은 프레임 끝(`end_frame`)에서 `rfd`로 연다(열기 대화상자와 같은 방식, `dialogs=false`인 시험은 건너뜀). 보관함 칸이 비어 `PickLibraryFolder`가 오면 고른 뒤 이어서 보낸다. 저장은 `ShowSaveDialog` → `SaveVisibleTo{replace:false}` → 이미 있으면 **덮어쓰기 확인 모달(기본 취소, Esc 취소)** → `replace:true`. 편집기는 대화상자로 고른 파일만 `add_editor`(검증 실패는 `EditorFailed`).
- **휴지통 → `NoTrash`**: `trash::Error::Os`·`Unknown`을 `NoTrash`로 본다(네트워크·외장 볼륨에서 나는 모양). 같은 모양의 다른 실패도 이리 오지만 확인(기본 취소)을 다시 거치고 영구 삭제로 **대신하지 않는다**. 정확한 구분은 실기기 확인(M8-14).
- **목록 파생 상태**: `ListChanged` 효과에 더해 매 프레임 `list_revision` 변화를 보고 `thumbs.list_changed()`(요구 서명 `sent` 비움)를 부른다(이름 바꾸기 시험이 `seen_list_rev`로 확인).
- **설정 연결**: `viewer.file_settings() != settings.files`이면 복사하고 저장 예약(보관함·편집기·모드). 묶기 켜기는 기존 보기 옵션(`group_files`)이 맡는다.

## D-112 M8b 화면·키·접근성(잠정 채택)

- **코어에 더한 것(UI 필요)**: `Command::FileSettingsToggle`(`file.settings`, `Ctrl/Cmd+Shift+F`)·`FileSettingsClose`(`file.settings_close`, Esc), `Viewer::file_settings_open`, `Notice::ClipboardNoImage`, 문구 ko/en(창 제목·버튼·힌트). 설정 창은 모달(뒤의 사진·삭제·이름 바꾸기는 막힘, 묶기 토글과 열기·닫기·끝내기만 허용)이고 북마크·도움말·선택창·정보 창 위에는 열리지 않는다. 둘 다 `remote_allowed: false`.
- **창**: 이름 바꾸기(모달 입력: 초점을 얻은 다음 프레임에 확장자를 뺀 몸통을 선택 — 초점 전 선택은 egui가 지움, Enter 확정·Esc 취소·버튼, 오류 이유는 입력 칸 아래), 완전 삭제 확인(취소가 기본 초점, 확정은 `완전 삭제` 버튼 클릭 또는 `Shift+Enter`; 짝 개수·휴지통 없음 안내), 북마크 목록 창(↑↓·Enter·Delete·Esc는 코어 키표, 행 클릭=열기, 행마다 지우기 버튼, 이동하면 스크롤로 따라감), 파일 관리 설정 창(보관함 4곳 폴더 고르기·비우기·복사/옮기기, 편집기 목록·인자 칸(초점을 잃을 때 `validate_editor`로 확정, 어긋나면 되돌리고 알림)·추가, 묶기 체크박스), 진행 줄(아래 파란 띠: `n / m`·바이트·막대·취소 버튼, 100 ms마다 다시 읽음), 덮어쓰기 확인.
- **키보드 한계(알고 둠)**: 완전 삭제 확인에서 `완전 삭제` 버튼에 Tab으로 초점을 옮겨 Enter를 눌러도 키표의 `Enter = 취소`가 먼저 돌아 취소된다(안전 쪽). 확정은 `Shift+Enter`가 키보드 경로다. 북마크 행에 Tab 초점이 있어도 Enter는 키표 커서의 행을 연다.
- **접근성**: 입력 칸은 `TextInput` 역할·이름(`이름 바꾸기`), 모든 버튼·체크박스·라디오가 문구 이름을 갖는다(a11y 시험으로 이름·트리 확인). 입력 칸에 초점이 있으면 키표가 쉬므로 Esc는 이름 바꾸기·설정 창이 직접 받는다.
- **제어 채널 `state.files`**(읽기 전용, 경로 없음): `window`(none·rename·delete·delete_permanent·bookmarks·settings·replace), `bookmarks`·`bookmark_cursor`·`pending_op`·`progress`(steps·bytes)·`libraries`(설정된 칸 수)·`library_move`·`editors`·`group_files`·`list_revision`. 파일을 바꾸는 명령은 모두 원격 불가이고 시험이 목록으로 확인한다.
- **스크린샷**(`_workspace/gan/M8/shots/`, `scripts/shots-files.sh`, 시작 인자 `--ui <rename|delete|bookmarks|settings|error>`는 `control` 빌드에서만): 01 이름 바꾸기, 02 완전 삭제 확인, 03 북마크 목록, 04 보관함·편집기 설정, 05 오류 알림(쓸 수 없는 보관함). 직접 열어 확인: 배치·글자 모두 정상, 긴 경로는 `…`로 줄고 버튼은 안 찌그러짐. 보인 약점 두 가지: (a) 01에서 몸통 선택이 안 보인다(캡처 창이 비활성이라 초점 표시가 없음 — 시험이 선택 동작을 확인하고 실제 창은 M8-11에서 눈으로 확인), (b) 모달 제목이 어두운 배경에서 흐릿한 회색(기존 삭제 확인 창과 같은 egui 모달 스타일, 대비 개선은 이월).

## D-113 M8b 이월·미완(조용히 뺀 것 없음, 잠정 채택)

1. 진행 줄은 헤드리스 시험으로 비율 계산만 확인하고 화면(스크린샷)에는 못 찍었다(작은 샘플은 순식간에 끝남). 큰 복사는 실기기 M8-13.
2. 원본 해상도 이미지 복사(D-108의 이월)는 아직: 큰 사진을 화면 맞춤으로 보다 복사하면 맞춤 해상도다.
3. 묶음 짝 이름 바꾸기, 낡은 `tailview-*` 임시 폴더의 시작 때 정리, 드래그로 내보내기(D-107 근거)는 이월.
4. 보관함 "보내기" 전용 메뉴·선택창은 만들지 않았다: 키(`Ctrl/Cmd+Shift+1~4`)와 설정 창이 그 역할(메뉴 줄 자체가 이 앱에 없음).
5. 시작 인자 `--ui`의 영어 스크린샷은 안 찍음(문구 누락은 i18n 시험이 잡는다).
6. 클립보드 읽기(`get_image`)·복사는 UI 스레드에서 한다(D-111 한계).
7. 실기기: M8-11~M8-17 추가(기존 M8-01~10도 그대로).

## D-114 M8 수정 2회차: 보안·평가 지적 처리(잠정 채택)

처리한 것(시험이 각각 지킨다):
- **H1 완전 삭제 확정 게이트**: 확인 창이 **그려진 프레임 수**(`Viewer::note_confirm_drawn`, UI가 모달을 그릴 때마다 호출, 새 확인이 뜰 때 0으로)가 `CONFIRM_ARM_FRAMES`(20, 60 fps에서 약 0.33 s)가 되기 전의 `DeletePermanentConfirm`은 무시한다. 시계가 아니라 프레임 수라 시험이 결정적이다. 한 프레임에 Shift+Delete·Shift+Enter가 같이 와도(열기 직후 확정) 그려지기 전이라 무시되고, 열기 키를 쥔 채 누른 Enter도 마찬가지다. 위험 버튼은 빨간 바탕이고 게이트가 열리기 전에는 비활성이다. 창에 "Enter·Esc = 취소 · Shift+Enter = 완전 삭제" 안내 줄이 있다(키 경로를 일관되게 한 가지로: Shift+Enter 또는 버튼 클릭). 그려지기 전의 Shift+Enter는 초점이 있는 `취소` 버튼을 egui가 눌러 창이 닫힐 수 있다(안전한 쪽). 시험: 코어 2(`a_permanent_confirm_before_the_dialog_was_drawn…`, 새 확인은 다시 미무장), UI 1(한 프레임 Shift+Delete+Shift+Enter → 지워지지 않음, 버튼 비활성, 충분히 그린 뒤 Shift+Enter로 지움).
- **M1** `place_no_clobber`: 링크 폴백은 목적지를 `create_new`로 **먼저 예약**한 뒤 rename(실패하면 예약을 지움). 폴백은 없는 폴더·용량·읽기 전용·메모리·중단 같은 오류에는 쓰지 않는다. 시험 3.
- **M2** 설정 파일의 편집기: 셸·인터프리터·실행 도우미(`sh bash zsh … python* perl ruby node osascript powershell cmd … sudo`, 이름 몸통 기준·모든 OS·대소문자 무시)를 편집기로 **등록·실행 모두 거부**(`validate_editor`). 인자를 `{file}`로 강제하면 UI에서 고친 인자가 재시작 뒤 사라져서 이쪽을 택했다. `prepare_launch`의 재검증 시험: 실행 비트 제거·삭제·`.cmd` 변경 → `Err` + 임시 영역에 아무것도 없음. L6: 끝 점·공백·`:`로 금지 확장자를 숨기지 못한다.
- **M3** 클립보드 읽기를 작업 스레드로(`catch_unwind` → `ClipboardFailed(Internal)`, 오염된 자물쇠도 다시 씀), `bitmap_to_png`와 코어의 복사·저장(`Viewer::set_limits`)이 **설정 한도**를 쓴다. 시험: 패닉하는 가짜 클립보드, 낮춘 `max_pixels`. **Windows 위험(남음)**: arboard가 클립보드 PNG/DIB를 한계 없이 디코드한 **뒤에야** 우리 검사가 돈다. 작업 스레드라 UI는 멈추지 않고 패닉은 잡지만, 아주 큰 비트맵은 그동안 메모리를 쓴다(헤더 선검사는 arboard가 미리보기 API를 주지 않아 못 한다). macOS는 TIFF 디코드가 같은 모양이다. 실기기 M8-15.
- **M4** 묶음 삭제 확인에 짝 파일 이름 최대 5개(+ "…외 N개"), `is_member_ext`·`parse_priority`는 이미지·RAW·기본 우선순위 확장자만(`docx` 등은 묶이지 않는다), 첫 단계(대표)가 실패하면 나머지 단계를 하지 않는다(시험).
- **M5** 휴지통 실패 문구를 중립으로("휴지통으로 보내지 못했습니다 … 완전히 삭제하시겠습니까?", `ReasonNoTrash`·`TrashUnavailable`도).
- **평가 MED 3** 썸네일 요구 무효화: 요구를 실제로 보낸 횟수(`ThumbUi::sends`)로 `ListChanged` 효과와 `list_revision` 동기화를 **각각** 지우면 깨지는 시험 2(둘 다 뮤테이션으로 확인). 이름 바꾸기만으로는 `ForgetThumb`도 서명을 비워서 어느 한쪽 지움을 못 잡는다. **MED 4** M6의 시간 시험은 `#[ignore]` 벤치로(결정적 단언 `finishing_decodes_does_not_rescan…`가 있다).
- **쉬운 LOW**: L2(`same_entry`: 링크를 따라가지 않는 대소문자 이름 바꾸기 판정), L4(COM¹²³·LPT¹²³·`CONIN$`·`CONOUT$`·ZWSP·ZWJ·U+2028/2029·FEFF·태그 문자), L5(자른 뒤 끝 점·공백 재제거), L7(북마크 열기에서 `is_rejected_path`를 metadata 앞에), L9(`RenameDialog.path`로 대상 고정), 평가 4a(점 든 새 이름에 원래 확장자 보존: `2024.01.05` → `2024.01.05.jpg`), 4b(압축 파일 자체로 저장 거부), 5(대소문자 이름 바꾸기 되돌리기 시험), 8(북마크 경로 `…`), 9(문서 오기), 10(패닉 Report에 끝난 단계 보존 `Plan::run_into`, 그룹 짝 비교를 파일 이름으로), 허용 명령 시험을 `assert_eq`(정확한 원격 허용 집합).

이월(근거):
- **L1** `O_NOFOLLOW`: 원본이 링크인 사진(흔하다)을 복사·이동하려면 링크를 따라가야 한다고 보았고, 열린 핸들로 일반 파일을 확인하고 이동은 (길이·mtime)을 다시 본다. 막으려면 사용자 요구 확인이 필요하다(사용자 판단).
- **L3** 원본 mode·mtime 승계, **L8** 북마크 읽기 O_NONBLOCK·0600 저장, **L10** 임시 총량 상한, **L11** 이동 실패 알림에 "사본은 만들어졌음": 데이터 안전에 영향이 없거나(권한·시각) 문구·상한 설계가 필요해 다음 회차.
- 평가 LOW 6(교차 볼륨 검증을 끄는 뮤턴트 T6)·A6(링크 뒤 임시 이름 삭제 실패): `Fs` 이음새가 링크·rename만 덮고 쓰기·삭제는 못 덮어 시험하려면 쓰기 이음새가 더 필요하다. LOW 7(UI 스레드의 동기 stat·`read_dir`·북마크 fsync), `group.rs` 평가 LOW 7·10 나머지: 로컬에서 수 ms이고 네트워크 폴더 개선은 `FileOpTask`가 계획 만들기까지 맡도록 바꾸는 큰 변경이라 이월.

## D-115 M8 Rust 리뷰 처리(잠정 채택)

처리(시험이 각각 지킨다):
- **M-1** `Step::Move`가 계획 때의 원본 mtime을 담는다(`mtime`). `on_fileop_done`은 이동이 끝난 뒤 원본을 다시 stat하지 않고 그 값으로 `ForgetThumb`의 지문을 만든다. 시험: 이동 뒤 `ForgetThumb.stamp`가 이동 전 `stat_stamp`와 같다.
- **M-2** 보던 파일이 바뀌는 `open`·`close`·`drop_files`·(다른 파일로의) `show_current`에서 이름 입력창을 닫는다. `apply_rename_text`의 대상 불일치 분기는 조용히 닫지 않고 `FileOpFailed(SourceChanged)`로 알린다. 시험: F2 → Open/Close/Drop → `rename_dialog()`가 `None`.
- **M-3** `prepare_launch`를 `stage_launch`(재검증·압축 항목 풀기, 임시 영역을 안 쥠)와 `finish_launch`(임시 영역에 쓰기, 짧음) 두 단계로 갈랐다(`prepare_launch`는 둘을 이은 것). UI의 `cleanup_temp`는 `try_lock`이고 막히면 보류 표지를 세워 다음 프레임에 다시 한다(종료 때만 기다려서 지움). 시험: 임시 영역을 쥔 채 `Close` → 정리 보류 → 풀리면 지워짐.
- **M-5·M-7** UI의 클립보드 쓰기(`with_clipboard`)는 `try_lock`(붙여넣기 스레드가 쥐면 `ClipboardFailed(Busy)`)과 `catch_unwind`(`Internal`)를 거친다. 시험 2. `ClipImage` 필드 비공개화는 `from_buffer`·`from_clipboard`·시험 구성 지점이 많아 이월하고, 대신 `to_png`·`to_jpeg`가 크기와 버퍼 길이가 어긋난 값을 인코더 패닉 전에 `Corrupt`로 거른다(시험).
- **M-8** `save_image`: 덮어쓰지 않는 저장은 이름이 이미 있으면 인코딩 전에 `AlreadyExists`(인코딩이 실패할 이미지로 시험).
- **LOW** `confirm_armed()`는 완전 삭제 확인이 열려 있을 때만 참이다.

이월(하지 않음, 근거):
- **M-4** 종료 때 작업 스레드 join: `FileOpTask`는 버리면 취소하고 파일 쓰기는 임시 파일 → 원자적 확정이라 중간 종료가 원본을 해치지 않는다(남는 것은 `.tailview-tmp-*` 임시 파일뿐). join은 종료를 늦출 수 있어 시작 때 임시 정리(D-113)와 함께 다음에.
- **M-6** 북마크 창의 `items().to_vec()` 복제·행 가상화: 상한 1,000개라 프레임당 복제가 작고, 가상화는 측정(성능 목표) 없이 넣지 않는다.
- 나머지 LOW 전부: 데이터 안전·보안에 영향이 없는 정리·문구·구조 항목이라 다음 정리 회차에.

## D-116 M9 MSRV 상승(잠정 채택)

- 사실(crates.io `rust_version`, 2026-11-29): avif-decode 3.0.0 = 1.98(2.0.0도 1.98, 1.0.2는 libaom C 바인딩 aom-decode라 불가), jxr 0.5.2·jxr-core 0.5.1·jxr-native 0.5.2·j2k-core 0.14.0 = 1.99, jxr-math 0.2.1 = 1.96. 우리 `rust-version = "1.95"`. 로컬 stable 1.99.1, `rust-toolchain.toml`은 `stable`.
- 선택지: (a) `rust-version`을 1.99로 올린다 (b) 1.95를 지키고 jxr·AVIF를 뺀다 (c) 그대로 두고 선언만 틀리게 둔다.
- 채택: (a). jxr·avif-decode를 넣는 커밋에서 같이 올린다(M9a는 1.95로 충분). (c)는 선언이 거짓이 된다.
- 되돌리는 비용: 낮음(한 줄). 단 두 크레이트를 빼야 내릴 수 있다.

## D-117 M9a 포맷 의존성(잠정 채택)

- 채택: `image = "=0.25.10"`(최신, 회수 없음)에 `tiff`·`tga`·`pnm`·`hdr`·`qoi`·`ico`·`exr` 추가. `image_dds = { version = "=0.7.2", default-features = false, features = ["ddsfile", "image"] }`(최신 0.7.2, 2025-03). PCX(pcx 크레이트는 라이선스 필드만 확인돼 미채택 유지)·CgBI는 자체.
- 근거: 임시 크레이트에서 우리 `deny.toml`로 `cargo deny check` 통과, 호스트 빌드 성공. 새 전이 의존성은 모두 MIT/Apache/BSD-3/Zlib 계열이고 C 빌드 없음. image_dds의 crates.io 배포본에는 LICENSE 파일이 없지만 저장소 LICENSE(MIT, "Copyright (c) 2023 SMG")를 읽었다. ddsfile은 0.5.2(0.6.0이 최신이지만 image_dds가 ^0.5).
- 선택지: DDS를 image `dds`(DXT1/3/5만) 또는 texture2ddecoder로. BC6H·BC7이 필요해 image_dds.
- 되돌리는 비용: 낮음(기능 플래그·포맷 모듈).

## D-118 M9b 포맷 의존성(잠정 채택)

- 채택: `zune-psd = "=0.5.1"`(PSD 8/16비트), PSB·32비트 자체, `hayro-jpeg2000 = "=0.5.0"`(기본 기능), `jxl-oxide = { version = "=0.12.6", features = ["moxcms"] }`(moxcms 0.8.1 = image와 같은 판).
- JXR: `jxr = "=0.5.2"`. MIT OR Apache-2.0(LICENSE 원문, THIRD_PARTY_NOTICES: ITU-T T.832 표 전사, jxrlib 코드 없음). 공개 크레이트 전부 `forbid(unsafe_code)`, 전이 j2k-core만 OS 메모리 조회 unsafe. 별 1개·3주에 4판·MSRV 1.99라 **조건부**: fuzzing-plan의 JXR 목록을 통과해야 기본으로 켠다. 실패하면 미지원 안내(Windows WIC 대체는 D-26 이후).
- 위험: hayro-jpeg2000은 출력을 8비트로 줄인다. jxr·jxl-oxide가 rayon을 끌어온다(새 전이 의존성, 전역 풀).
- 되돌리는 비용: 낮음.

## D-119 M9c 정지 AVIF(잠정 채택)

- 채택: `avif-decode = { version = "=3.0.0", default-features = false }`(기본 `binary`는 lodepng 실행 파일용이라 끔) + rav1d 1.1.0(BSD-2, COPYING 확인).
- 사실: avif-decode는 x86/x86_64에서 rav1d를 **기본 기능(asm 포함)**으로, 그 밖에서는 `default-features = false`(`bitdepth_8`·`bitdepth_16`)로 의존한다. 그래서 x86_64 빌드는 nasm ≥ 2.14가 필수다(x86_64-apple-darwin·x86_64-pc-windows-msvc `cargo check`가 "NASM build failed"로 실패 확인). arm64는 순수 Rust. C 소스 컴파일은 없다. rav1d 공개 API는 dav1d C-ABI(unsafe fn)라 우리가 직접 부르면 unsafe가 필요하다 → avif-decode를 쓴다.
- deny 예외(크레이트 단위, D-31 방식): `avif-parse` MPL-2.0(의존성으로만, 고치지 않음, 배포 고지에 소스 위치), `to_method` CC0-1.0(rav1d 전이), 권고 `RUSTSEC-2024-0436`(paste unmaintained, 빌드 시간 proc-macro, 취약점 아님) 무시.
- 선택지: (a) 위 + 개발기·CI에 nasm (b) avif-decode 대신 격리 크레이트(D-26 방식)에서 rav1d를 `default-features = false`로 직접 호출(unsafe 수백 줄) (c) OS 디코더(ImageIO·WIC AV1 확장) (d) AVIF 미지원.
- 채택: (a). nasm은 빌드 도구라 배포물에 들어가지 않는다.
- 되돌리는 비용: 낮음(포맷 모듈 하나). nasm 설치 안내는 README·CI에 남는다.

## D-120 M9c SVG(잠정 채택)

- 채택: `resvg = { version = "=0.50.0", default-features = false, features = ["text", "system-fonts", "svgz", "raster-images"] }`. #G2 범위(bandiview.md G2).
- `memmap-fonts`를 끈다: 글꼴 파일을 mmap한 채 파일이 잘리면 SIGBUS로 프로세스가 죽고 catch_unwind로 못 잡는다(Never crash).
- 구현 조건: SVG 안 외부 파일 참조 차단(리소스 폴더 없음, href 해석기는 data URL만), 렌더 크기는 `Limits` 안으로, 시스템 글꼴 목록은 텍스트가 있는 첫 SVG에서 한 번 로드.
- 근거: deny 통과, resvg·usvg `forbid(unsafe_code)`, C 없음. 우리 lock의 tiny-skia 0.11.4(eframe 경유)와 별도로 0.12.0이 들어온다(빌드 시간만).
- 되돌리는 비용: 낮음.

## D-121 애니메이션·grid AVIF, BPG 애니(잠정 채택)

- 사실: avif-parse 2.1.0이 `ftyp` 주 브랜드 `avis`와 `grid` 항목을 `Unsupported`로 거부한다(소스 확인). avif-decode에는 프레임 단위 공개 API가 없다.
- 선택지: (a) M9는 미지원 안내 (b) 자체 ISOBMFF 표본 표 파서 + 격리 크레이트에서 rav1d 직접 호출(unsafe) (c) OS 디코더(macOS ImageIO·Windows WIC, D-26) — OS별 애니메이션 AVIF 지원 여부 미확인.
- 채택: (a). (b)·(c)는 M10 이후 `tailview-platform`이 생길 때 다시 본다. BPG는 애니 포함 제외 유지(D-24).
- 되돌리는 비용: 낮음.

## D-122 M9 HDR→SDR 톤 매핑 CPU 경로(잠정 채택, D-23 일부 대체)

- 사실: gainforge 최신 0.5.2(2026-11-22, 다운로드 65)부터 moxcms ^0.9 → image의 0.8과 두 벌. 0.5.0은 0.8. 약 7,500줄, 내부 SIMD unsafe. 우리 M9 필요(#H3)는 HDR 소스(EXR·Radiance HDR·JXL·AVIF PQ/HLG·BC6H)를 SDR로 보이는 연산자 하나다. 게인맵(Ultra HDR)은 M12.
- 선택지: (a) 자체 CPU 연산자(확장 Reinhard 또는 BT.2408 EETF 하나, f32 버퍼에서 노출 조절 시 다시 적용) (b) gainforge `=0.5.0` (c) gainforge 0.5.2(moxcms 두 벌).
- 채택: (a). M12 WGSL 셰이더와 같은 식이라 썸네일(CPU)과 화면(GPU) 결과가 같다. gainforge는 M12 게인맵 때 (b) 또는 image가 moxcms 0.9로 올린 뒤 다시 본다.
- 되돌리는 비용: 낮음(연산자 함수 하나).

## D-123 M9 코덱 특허 위험(잠정 채택, 사용자 확인 대상)

- 공개 자료 요약(법률 판단 아님, 출처는 tech-candidates 끝 절):
  - AV1: AOMedia Patent License 1.0은 모든 AV1 구현에 무상 허락. 그러나 Sisvel AV1 풀·Access Advance 풀이 따로 있고 소송도 있다. 소프트웨어 단독 배포 요율 여부는 미확인.
  - JPEG 2000: 로열티 없음 목표, 공식 보증 아님(특허권자 17곳, 풀 없음).
  - JPEG XR: Microsoft Community Promise(2010~). 제3자 특허는 보증 안 함.
  - JPEG XL: Google 허락은 libjxl에만. Microsoft rANS 특허(2022) 존재, 해당 여부는 다툼.
  - DDS: S3TC(BC1~3) 특허 2017·2018 만료. BC4~7 특허 주장은 미확인.
- 선택지: (a) 다섯 포맷 모두 넣는다 (b) AVIF만 기능 플래그로 끌 수 있게 (c) AVIF 제외.
- 채택: (a) + 포맷별 기능 플래그 구조는 유지(되돌리기 쉽게). HEVC(D-08)와 달리 무상 허락 문서가 있고 주요 브라우저·OS가 AV1 디코더를 배포 중이다. 배포 전 법률 검토 항목에 AV1 풀을 적는다.
- 되돌리는 비용: 낮음(포맷 모듈·기능 플래그).

## D-124 M9a 형식 판별 기준(잠정 채택)

- 규칙: 형식은 **내용**으로만 판별한다(확장자 무시). `image::guess_format`이 아는 것(JPEG·PNG·GIF·WebP·BMP·TIFF·ICO·HDR·EXR·QOI·DDS)에 더해 TGA·PCX를 직접 본다. 표지가 약한 TGA·PCX·PNM은 **오탐(아무 파일이나 그 형식으로 열기)을 막으려고 엄격하게** 받는다.
  - PNM: `image`는 "P1"로 시작하기만 해도 PNM이라 하므로, `P` + `1`~`7` + 공백 문자(스페이스·탭·개행·VT·FF)일 때만(`Plan`·`P9` 같은 글은 아님).
  - PCX(128바이트 머리): 제조사 10, 버전 {0,2,3,4,5}, 부호화 1, 비트 {1,2,4,8}, 면 1~4, 예약 칸 0, 창 xmax ≥ xmin·ymax ≥ ymin, 줄 바이트 수 ≥ ⌈폭 × 비트 ÷ 8⌉.
  - TGA: (1) 끝 26바이트가 TGA 2.0 푸터(`TRUEVISION-XFILE.\0`)이면 받는다. (2) 푸터가 없으면 18바이트 머리가 모두 엄격히 유효할 때만: 색표 형식 {0,1}, 종류 {1,2,3,9,10,11}, 색표 종류에는 색표가 있고 항목 크기 {15,16,24,32}·인덱스 {8,16}비트, 트루컬러는 색표 0·깊이 {15,16,24,32}, 회색조는 색표 0·깊이 {8,16}, 폭·높이 ≥ 1, 설명자 상위 2비트 0·알파 비트 ≤ 8.
  - 푸터만으로 진입한다(머리 값은 검증하지 않는다). 이후 검증은 `image`의 TGA 디코더가 머리를 다시 확인하고, 다른 판별이 모두 실패한 파일에만 적용되므로 위험은 없다(보안 리뷰 L5).
  - 푸터는 파일 끝에 있어 머리만 읽은 64 KiB(`probe`)로는 보이지 않는다: 머리 값이 유효하지 않은 푸터 TGA는 서비스가 전체를 읽은 뒤 다시 `probe`할 때 잡힌다(웹툰 크기 조회에서는 "읽지 못함").
- 확장자 목록(폴더 스캔·압축 목록·파일 선택창 필터·이름 바꾸기·임시 파일)은 `collection::IMAGE_EXTENSIONS` **한 곳**: jpg jpeg png bmp webp gif tif tiff tga pnm pbm pgm ppm pam qoi ico hdr exr dds pcx. UI 대화상자 필터도 이것을 그대로 쓴다.
- 선택지: (a) 위 (b) TGA를 확장자 힌트로만 받는다(내용 판별 원칙 위반) (c) TGA 제외.
- 되돌리는 비용: 낮음.

## D-125 M9a TIFF(잠정 채택)

- 첫 쪽만 연다. 쪽 수(IFD 수)는 정보 창에 표시하지 않고 **이월**한다(`tiff` 크레이트를 직접 불러야 해서 D-117의 의존성 목록 밖). 여러 쪽 파일은 첫 쪽이 열리는 것을 시험으로 확인.
- 압축(LZW·Deflate·PackBits)·16비트·CMYK(RGB로)·EXIF 방향·바이트 순서 둘은 `image`의 tiff 디코더가 처리한다. 부동소수점 TIFF(RGB·RGBA 32비트)는 f32 경로로 톤 매핑된다.
- **우회**: image 0.25.10의 `ImageReader::into_decoder`는 `set_limits` 뒤에 TIFF ICC 태그를 읽지 못한다(한도 값과 무관, 원시 `TiffDecoder`는 읽음). 그래서 TIFF만 `TiffDecoder`를 직접 만들어 ICC를 먼저 읽고 한도를 건 뒤 `Prefetched` 껍데기로 돌려준다. ICC는 `ColorInfo.icc`(≤ 4 MiB, 자료형 BYTE·UNDEFINED 둘 다 읽힘).
- IFD가 서로를 가리키는 순환은 `tiff` 크레이트가 감지해 `Corrupt`로 끝난다(첫 쪽도 열지 않음). 정상 파일에는 순환이 없다.
- 계획: TIFF 디코더는 전체를 자기 버퍼에 읽고(CMYK는 4채널) 우리 버퍼로 복사한다 → `scratch_bytes = 원본 × 4/3`.
- 메타(M7): TIFF 파일의 앞 1 MiB(EXIF 블록 상한)를 기존 EXIF 파서에 그대로 준다.
- 되돌리는 비용: 낮음.

## D-126 M9a 애플 CgBI PNG(잠정 채택)

- 첫 청크가 `CgBI`인 PNG만 자체 경로(`decode/cgbi.rs`). IDAT는 zlib 머리·adler 없는 순수 deflate, 픽셀은 BGR(A)·알파 미리 곱함. 8비트 RGB(2)·RGBA(6)·비인터레이스만 지원하고 그 밖은 `UnsupportedFormat`.
- 줄 단위로 풀며 필터(0~4)를 복원하고 RGBA로 바꾼 뒤 알파를 곱하기 전으로 되돌린다(알파 0은 색 0). 풀 크기는 높이 × (1 + 너비 × 채널)로 정해져 더 읽지 않는다(압축 폭탄 상한). 청크 길이는 입력 범위 안에서만 따른다. 디코드(`whole`)에서는 IDAT 합계 × 1032(deflate 최대 압축비)가 선언 크기보다 작으면 버퍼를 잡기 전에 `Corrupt`.
- 일반 PNG 경로(`image` png 디코더)는 바뀌지 않는다(`CgBI`가 서명 다음 첫 청크일 때만 갈린다). 청크 CRC는 확인하지 않는다.
- 되돌리는 비용: 낮음.

## D-127 M9a DDS(잠정 채택)

- `ddsfile`의 `Header::read`·`Header10::read`로 머리만 읽어(`Dds::read`는 파일 전체를 복사한다) 크기·형식을 `ImageInfo`로 알리고, `plan`이 디코드 전에 상한을 검사한다. 표면 바이트는 파일 안에서 빌려 `image_dds::Surface`(깊이 1·면 1·밉 1로 고쳐 쓴다)에 넣는다. 그래서 큐브맵은 첫 면(+X), 배열은 첫 요소, 3D는 첫 슬라이스, 밉 체인은 첫 밉만 풀고, **밉 수·면 수·배열 크기가 u32::MAX여도 영향 없다**.
- 지원: BC1~BC7(BC6H 포함)·비압축 형식(R8·RG8·RGBA8·BGRA8·BGR8·16비트·부동소수점 등 `image_dds`가 푸는 것 전부). BC6H·부동소수점 형식은 RGBA32F로 풀어 톤 매핑(D-128), 나머지는 RGBA8. `dds_image_format`이 모르는 형식(FourCC·DXGI)은 `UnsupportedFormat`.
- 거부: 첫 밉 표면이 입력보다 길면(디코드 시) 버퍼 전에 `Corrupt`. 크기 0·u32::MAX·곱셈 넘침은 `plan`(`TooLarge`)·`Corrupt`.
- 계획: `image_dds`는 표면을 디코드 벡터와 합친 벡터로 두 번 들고 있다 → `scratch_bytes = 원본 × 2`.
- 되돌리는 비용: 낮음(포맷 모듈 하나).

## D-128 M9a HDR→SDR 톤 매핑 식과 f32 계획 계수(잠정 채택)

- 식(`core/src/tonemap.rs`, D-122의 "연산자 하나"): 입력 c(선형 장면값, 노출 배수 적용 후)에 대해 c ≤ `KNEE`(0.75)면 그대로, 그 위는 `KNEE + (1-KNEE)·x(1 + x/xw²)/(1+x)`, x = (c-KNEE)/(1-KNEE), xw = (`WHITE`-KNEE)/(1-KNEE), `WHITE` = 8.0에서 1.0에 닿고 이후는 1.0. 채널별. 이어서 sRGB 전달 함수(4096칸 표). 알파는 선형 그대로 8비트.
- 이유: (1) SDR 범위(≤ 0.75)의 내용이 변하지 않는다 → 선형 1.0 흰색이 약 243으로 나오고 "어두운 얼룩"(감마 없이 그대로)도 "탄 얼룩"(1.0 위를 잘라 냄)도 없다. (2) 무릎에서 값·기울기가 이어져 단조다. (3) 순수 함수라 M12 WGSL 셰이더가 같은 식을 쓴다.
- 입력 정리: NaN·음수 → 0, +Inf·`MAX_SCENE`(65,504, half 최댓값) 초과 → `MAX_SCENE`. 어떤 입력도 유한한 0..=255가 나온다. 노출은 인자(기본 1.0), UI·f32 재적용은 M12.
- 색역 변환은 하지 않는다(소스가 Rec.709/sRGB 원색이라 가정; 색 관리는 별도 항목).
- **f32 계획 계수**: `ImageInfo.float`(원본이 f32: HDR·EXR·BC6H·부동소수점 TIFF)면 원본 버퍼(8비트의 3~4배: RGB 12 B/px·RGBA 16 B/px)에 더해 톤 매핑한 8비트 중간 버퍼(원본 크기 × 4 B)를 `transient`에 더한다(줄여 열어도 중간 버퍼는 원본 크기). `scratch_bytes`는 디코더가 원본 버퍼 밖에 따로 쥐는 임시 버퍼: EXR 1×(내부 f32 사본), TIFF 4/3×, DDS 2×. 그 결과 100 MP RGBA f32(1.6 GB)는 `OutOfMemory`로 거부된다(진행 중 합계 512 MiB).
- 되돌리는 비용: 낮음(함수 하나·계수).

## D-129 M9a OpenEXR(잠정 채택)

- `image` 0.25.10의 구현을 그대로 쓴다: 첫 **깊이 없는** 헤더(부분) 중 R·G·B 채널이 있는 첫 것·가장 큰 해상도 레벨(밉맵 아님)·표시 창 크기의 이미지(데이터 창 밖은 버려지고 검게 나온다). R/G/B가 없으면(회색·Y 채널·깊이만) 오류(Corrupt). 알파(A)는 있으면 선형 그대로 8비트로, 없으면 불투명.
- 지원 밖: DWAA/DWAB 압축·크로마 서브샘플링(`exr` 크레이트), 여러 부분·레이어 중 고르기(첫 것만).
- 입력 검사: 표시 창 크기가 `ImageInfo`로 알려져 `plan`이 디코드 전에 상한(한 변 65,535·256 MP·진행 중 512 MiB)을 건다. 청크 크기 선언이 거대(i32::MAX)하거나 창이 i32 끝까지여도 시험에서 최대 RSS 9 MB로 오류가 났다(`exr` 크레이트가 안전하게 읽는다). image가 디코드 중 f32 사본을 하나 더 만들므로 `scratch_bytes = 원본`.
- 되돌리는 비용: 낮음.

## D-130 M9a ICO(잠정 채택)

- 한 장만 연다. 어느 것인가는 `image` 0.25.10의 `best_entry`: **색 깊이(비트 수)가 큰 것, 같으면 면적이 큰 것**(PNG 안장 이미지·BMP 모두). 보통 가장 큰 이미지와 같지만 "8비트 256×256보다 32비트 16×16을 고른다". 규칙을 자체로 바꾸려면 디렉터리를 다시 쓴 바이트를 만들어야 해서 **이월**.
- 디렉터리 항목 수 상한 256(규격은 65,535). 넘으면 `Corrupt`. 항목 크기 칸과 안장 이미지 크기가 다르면 image가 거부한다. 안장 PNG는 RGBA여야 한다(image 규칙).
- 되돌리는 비용: 낮음.

## D-131 M9a PCX(잠정 채택)

- 자체 디코더(`decode/pcx.rs`, 외부 `pcx` 크레이트 미채택 유지). 지원: 비트×면 ≤ 8인 팔레트 이미지(1·2·4·8비트 한 면, 1비트 2~4면 EGA 등)와 8비트 3면 트루컬러. 8비트 4면(RGBA)·4비트 3면 같은 조합은 `UnsupportedFormat`.
- 팔레트: 1비트 한 면은 0 = 검정·1 = 흰색(머리 팔레트 무시), 2~4비트는 머리의 16색 팔레트, 5~8비트는 파일 끝 769바이트(`0x0C` + 768)가 **있어야** 한다(없거나 짧으면 `Corrupt`).
- RLE: 줄마다 정확히 `줄 바이트 × 면`만 만든다(런이 줄을 넘어도 이어 읽음, 길이 0 런은 무시). 선언 크기를 넘는 데이터는 읽지 않는다(압축 폭탄 상한). 디코드(`whole`)에서는 입력이 선언 크기를 낼 수 없을 만큼 짧으면(RLE 최대 2바이트 → 63바이트) 버퍼 전에 `Corrupt`.
- 되돌리는 비용: 낮음.

## D-132 M9a 이월·알려진 한계(잠정 채택)

- TIFF 쪽 수 표시·쪽 이동, BigTIFF(`II+\0`), 여러 쪽 중 선택.
- ICO "가장 큰 한 장" 자체 선택(D-130). EXR 여러 부분·레이어 선택 UI, DWAA/DWAB. DDS 밉·큐브맵 면·3D 슬라이스 선택 UI, BC4/BC5 시각화(채널을 그대로 R/RG로 보임).
- 톤 매핑 노출 조절 UI·f32 보관 후 재적용·색역 변환·게인맵은 M12. 화면(GPU)과 썸네일(CPU)이 같은 식을 쓰게 하는 것도 M12.
- Radiance `#?RGBE` 머리(image가 `#?RADIANCE`만 받는다).
- 웹툰 크기 조회(`SizeProbe`)는 머리 64 KiB만 읽으므로 IFD가 파일 끝에 있는 TIFF·푸터로만 식별되는 TGA·끝에 팔레트가 있는 PCX는 "읽지 못함"이 되어 추정 크기로 간다(열면 정상).
- 퍼저는 실행하지 않았다: 시험 목록을 `fuzzing-plan.md`에 기록(M9a 절).
- 관찰(M9a 범위 밖, 기존 동작): `animation::scan_apng`가 IHDR의 캔버스가 64 MP를 넘으면 정지 PNG에도 `TooLarge`를 낸다(애니메이션 상한이 정지 PNG에 적용됨). 이번에 고치지 않았다.
- 되돌리는 비용: 낮음.

## D-133 M9a 2회차: 외부 크레이트가 머리를 읽기 전의 머리 상한, ICO 안 PNG, CgBI 지연 탐색(잠정 채택)

- 배경(보안 리뷰 H1~H3·M1·L2): `image`/`exr`는 `plan`보다 먼저 머리 전체를 읽고, 선언 크기(표시 창)와 실제로 할당하는 크기(EXR 자료 창 기준 블록 버퍼)가 달라 `plan`이 못 막는 구멍이 있었다. `max_alloc`은 `image` 0.25.10에서 TIFF에만 효과가 있다(`image_limits` 주석에 적음).
- 규칙(`decode/precheck.rs`(D-136 전에는 `sniff.rs`), `open`의 HDR·EXR·ICO 분기 맨 앞에서 호출, 모든 읽기는 `get`·checked, 거부는 `Corrupt`/`TooLarge`):
  - HDR: 머리는 입력 앞 64 KiB 안에 빈 줄(`\n\n`)로 끝나야 하고, 그 뒤 해상도 줄은 256바이트 안에 끝나야 한다. 정상 파일은 수백 바이트라 64 KiB 넘는 머리는 지원하지 않는다.
  - EXR: 머리 구역 합계 ≤ 256 KiB, 머리 ≤ 8개, 속성 합계 ≤ 512개, 자료 창 한 변 ≤ `max_side`(i64 계산), 채널 ≤ 16개, 타일 한 변 ≤ 4096, 타일 수 ≤ 2²⁰(추가), 블록 하나의 풀린 바이트(너비 × 줄 수 × 채널 바이트 합, 타일은 가로 × 세로 × 채널 바이트 합) ≤ 64 MiB. 모르는 압축 번호는 가장 큰 줄 수(256)로 본다. 버전 칸이 2가 아니면 `Corrupt`.
  - "아직 안 끝남"과 "상한까지 읽었는데 안 끝남"의 구별: 입력이 상한(HDR 64 KiB, EXR 256 KiB)보다 짧게 끝나면 잘린 파일이라 통과시키고(그 입력은 상한 이하라 증폭도 작고 크레이트가 짧은 입력으로 실패한다), 상한 이상을 읽었는데 머리가 안 끝났을 때만 거부한다. `probe`가 받는 64 KiB는 HDR에선 상한과 같아 그대로 거부, EXR에선 구역 상한 전이라 통과하지만 속성 개수·자료 창 규칙은 읽은 만큼 적용한다. 서비스는 `probe` 실패 시 전체를 읽어 다시 `probe`하므로 전체 입력에서 최종 판정된다.
  - ICO: 디렉터리 항목마다 `[오프셋, 오프셋 + 크기)`(파일 끝까지로 줄임)에 `guard::iccp_skip_range`를 적용해 iCCP 폭탄(압축 길이 × 1032 > ICC 상한)이나 iCCP 중복이면 `Corrupt`. 건너뛰기는 항목 오프셋을 고쳐야 해서 하지 않고 거부한다. PNG가 아닌 항목은 해당 없음.
- CgBI(M1): `idat_parts` 슬라이스 목록을 없애고 `next_idat`가 청크를 하나씩 찾는다(폭탄 검사는 합계만 센다, `Chain`은 현재 조각 하나만 쥔다). 길이 0 IDAT 수백만 개에서도 추가 메모리가 없다.
- 시험: `tests_hardening.rs`(보고서 재현 입력을 바이트 조립해 `open`이 `Err`임을 단언: 거부가 `open`에서 일어나므로 본체 버퍼 전·외부 크레이트 본체 읽기 전이다. 계수 할당기는 쓰지 않았다). 정상 EXR·HDR·ICO는 계속 열린다.
- 되돌리는 비용: 낮음(검사 함수 둘과 분기 한 줄씩).

## D-134 M9a 2회차: 선언 크기 대비 입력 길이 선검사와 DDS 픽셀 수 상한(잠정 채택)

- 배경(평가 MED-1·보안 L1): PCX·DDS·CgBI에만 있던 "입력이 선언 크기를 낼 수 있는가" 검사를 `image` 경유 형식에도 넣는다. 작은 파일이 큰 크기를 선언하면 예약기를 거쳐 수백 MB를 0으로 채운 뒤 `Corrupt`로 끝나던 문제.
- 규칙(`precheck::data_len_ok`, `open`에서 `whole`일 때만, 가능한 최대 압축비로 구한 **하한**이라 정상 파일을 거부하지 않는다): TGA 비압축 = 머리 18 + ID + 색표 + 픽셀 수 × ⌈깊이/8⌉, TGA RLE = ⌈픽셀 수/128⌉ × (1 + 픽셀 바이트); PNM P4~P6·P7(PAM) = 정확한 래스터 바이트, P1~P3 = 표본 수(글자 하나가 표본 하나); QOI = ⌈픽셀 수/62⌉(런 한 바이트가 최대 62픽셀); HDR = 줄마다 rgbe 한 개(4바이트) × 스캔라인 수(해상도 두 수 중 작은 쪽, 방향이 회전형이어도 하한이 된다). 머리를 읽지 못하거나 모르는 형태면 통과(디코더가 거부).
- `probe`(머리만)는 검사하지 않는다: 길이를 모르기 때문이다. 거부는 `decode`의 `open`에서, 본체 버퍼(`alloc`) 전에 일어난다. 그 사이 폴더 썸네일 등은 `plan` 예약을 잠시 쥘 수 있다(가용성만, 한도 안).
- DDS: `DdsDecoder::new`가 `width × height > u32::MAX`를 `TooLarge`로 거부한다(`image_dds`가 u32로 곱한다, 보안 L3).
- `fuzzing-plan.md`의 "무할당" 표기를 사실대로 고쳤다: PNM·DDS는 "본체 버퍼 전에 거부"이고, 입력이 선언 크기를 실제로 담고 있는 한도 안 파일은 당연히 할당한다.
- 시험: `tests_hardening.rs`(`P6 11000 11000 255` + 3바이트 등 10종이 `open(whole=false)`는 통과하고 `open(whole=true)`가 `Corrupt`, 경계 길이 ±1바이트).
- 되돌리는 비용: 낮음.

## D-135 M9a 2회차: DDS `scratch_bytes` 계수 재확인, 4096² BC6H는 거부(잠정 채택)

- 재확인(보안 리뷰의 계수 할당기 실측 표): `plan.transient`와 실제 힙 최고점이 DDS RGBA8 8192×4096 402.7 대 402 MB, BC6H 3072² 490.7 대 452 MB, RGBA16F 2800² 407.7 대 376 MB. `image_dds`가 표면을 디코드 벡터와 합친 벡터로 두 번 들고 있고 우리 버퍼가 하나 더이므로 최고점 = 원본 × 3(원본 + `scratch` 2배)이다: 계수 2는 과대가 아니라 정확하다. "힙 최고점 ≤ plan" 관계가 거의 여유 없이 성립하므로 줄이지 않았다.
- 결과: BC6H(RGBA32F, 픽셀당 16 B) 4096² = 원본 268 MB + scratch 537 MB = 805 MB > 진행 중 합계 512 MiB라 `OutOfMemory`로 **거부한다**(상한 설계). 2048²(원본 67 MB, 합계 약 230 MB)까지 열린다. 한도를 올리는 것은 사용자 설정(메모리 상한)이나 M12의 축소 디코드(밉 선택)에서 다룬다.
- `image_dds` 버전을 올릴 때는 "힙 최고점 ≤ plan" 회귀 측정을 다시 한다(보안 리뷰 권고).
- 되돌리는 비용: 낮음.

## D-136 M9a 3회차: 큰 TIFF 메타와 Rust 리뷰 정리(잠정 채택)

- 동작 변화는 TIFF 메타 하나(리뷰 M1). 나머지는 구조·시험 정리로 시험은 계속 녹색이다.
- TIFF 메타: IFD0 오프셋(머리 8바이트)이 `max_exif_block`(1 MiB) 이상이면(그림 데이터 뒤에 IFD를 두는 libtiff·`image` 인코더의 흔한 배치) 그 오프셋부터 `max_exif_block`만큼만 받아 파서(`exif_parse_window`)에 넘긴다. TIFF 안의 오프셋은 파일 기준이라 `Tiff`에 구역 시작(`base`)을 두어 `base` 미만이거나 구역 밖이면 건너뛴 것으로 센다(범위 검사는 `checked_sub`·`get`). IFD가 1 MiB 안이면 기존처럼 앞 1 MiB를 준다. 구역을 못 읽거나 IFD가 깨지면 `ExifUnreadable`.
  - 한계: 큰 TIFF에서 IFD0보다 **앞**에 놓인 값·하위 IFD(EXIF·GPS)는 구역 밖이라 건너뛴다(IFD 뒤에 쓰는 인코더가 대부분이라 흔치 않다). 구역은 1 MiB로 자른다(`max_exif_block` 그대로).
  - 크기: IFD가 `DIM_PEEK`(256 KiB) 밖이라 머리 `probe`가 크기를 못 얻으면 IFD0의 `ImageWidth`·`ImageLength` 태그로 채운다. 웹툰 크기 조회(`SizeProbe`)의 한계는 D-132 그대로.
  - 시험: IFD가 1 MiB 앞뒤(경계 ±)인 TIFF·실제 인코더의 600×600 TIFF·깨진 IFD의 알림(`tests_m9.rs`).
- 그 밖: `Format`을 가르는 `match`에서 `_ =>`를 없앴다(`heavy`·`scratch_bytes`). `MetaFormat`은 `From<Format>`으로 디코더 판별을 한 곳에서 쓴다(앞쪽 JPEG·PNG·WebP·GIF·BMP 바이트 비교 삭제; JPEG는 이제 `FF D8 FF`, GIF는 `GIF87a/89a`를 요구한다). 자체 디코더 3벌의 `corrupt`·`hint`·`read_image_boxed`·`usize→u64` 캐스트를 `decode_err`·`boxed_read_image!`·`len64`로 모았다. `sniff.rs`는 판별만, 머리 상한과 길이 선검사는 `precheck.rs`(동작 불변; EXR 타일 칸의 음수는 이제 `TooLarge`가 아니라 `Corrupt`). 시험의 벽시계 단언을 없애고 `limited`(30초)에 맡겼다, 시험 임시 폴더는 `testutil::TempDir` 하나로, `image_dds`의 `image` 기능을 껐다(`Cargo.lock`에서 `image`와 맞물리던 항목 제거 확인), ICO 검사는 같은 (오프셋, 길이)를 한 번만 보고 `iccp_skip_range`의 상세 오류를 접두와 함께 남긴다. PCX 문서의 결정 번호를 D-131로, `tonemap` 순수 함수에 `#[must_use]`.
- 되돌리는 비용: 낮음.

## D-137 M9a 3회차 이월(잠정 채택)

- 이월: L1(`Chain::read`를 `&[u8]: Read`로 단순화), L6(`tone_map_f32` 픽셀 단위 순회·LUT 한 번 받기: f32 벤치가 없어 측정 후), L8(`ImageInfo::new` 생성자: 다음 필드 추가 때), L9(`probe` 실패 시 결정적 거부 종류는 전체 읽기를 건너뜀: 기존 동작), L11(`limited` 이름·시험 소소한 것). L7의 `tonemap` `pub(crate)` 축소는 M12 전까지 두 크레이트 경계를 보고 결정(D-128 쪽), 지금은 `#[must_use]`만.
- 되돌리는 비용: 낮음.

## D-138 M9b PSD·PSB·32비트 PSD: 자체 리더로 통일(잠정 채택)

- 선택지: (a) PSD 8/16비트는 `zune-psd`, 나머지(PSB·32비트·CMYK 등)만 자체 (b) 자체 리더 하나. D-118은 (a)였으나 구현 중 **(b)로 바꿨다**.
- 근거(zune-psd 0.5.1 소스 확인): 회색·RGB·알파만(CMYK·Lab·색인·비트맵 불가), 머리의 크기로 `vec![0; w*h*채널 + 10]`을 **데이터 길이를 보기 전에** 잡는다(M9a 보안 리뷰 H1과 같은 모양: 작은 파일이 큰 할당을 요구), ICC 추출 없음. PSB·32비트·모든 모드를 어차피 자체로 써야 해서 두 경로를 유지하면 검증할 표면이 둘이 된다. 의존성 하나가 줄고(`zune-psd` 제거) `Cargo.lock`에 `zune-core`도 안 들어온다.
- 구현(`decode/psd.rs`): 머리 26바이트(채널 ≤ 56, 한 변 ≤ 30,000(PSB 300,000), 깊이·모드 조합), 색 모드 자료·이미지 리소스·레이어/마스크는 **길이 칸만 읽고 건너뜀**(구역이 파일을 넘으면 `Corrupt`), 예외 둘: ICC 리소스(1039)를 찾으려 리소스 블록 머리만 훑고(≤ 4096개, 할당 없음, 값 ≤ `max_icc_bytes`), 레이어 수 칸 2바이트를 읽어 알파 여부를 정한다. 데이터 길이 선검사(`whole`): 원본 = 정확한 크기, RLE = 줄 길이 표(채널 × 높이 × 2/4바이트)가 입력에 들어가고 줄 하나 ≤ `줄 바이트 × 2 + 2`·합계 ≤ 남은 입력, ZIP = 입력 × 1032 ≥ 선언 크기. 출력은 줄 단위로 선언 크기에 고정(RLE 런이 줄을 넘으면 자름, ZIP은 선언한 줄 수만 읽음).
- 의미: 첫 여분 채널은 **레이어 정보가 비었거나 레이어 수 칸이 음수일 때만** 알파다(명세: 음수 = 첫 알파가 병합 결과의 투명도). 레이어가 있고 양수면 여분 채널은 저장한 선택 영역일 수 있어 무시한다. CMYK는 반전 저장(255 = 잉크 없음)이라 R = C·K/255(ICC 없이 단순식), Lab은 D50에서 sRGB(브래드퍼드 포함 행렬), 듀오톤은 회색, 16비트 CMYK·Lab은 8비트로 줄임, 32비트는 회색·RGB만(회색은 R·G·B로 복제), 32비트는 `tonemap`으로 SDR(PSD의 32비트 채널은 선형 장면값). 멀티채널(7)·32비트 CMYK/Lab·1비트 ZIP 예측은 `UnsupportedFormat`.
- 예약: CMYK·Lab·색인은 8비트 채널 임시 버퍼(원본 크기의 2배까지)를 `scratch_bytes`로 잡는다. 나머지는 원본 버퍼 하나뿐이라 0.
- 시험: `tests_m9b.rs` 20개(정확한 픽셀 값: 압축 4종·PSB·모드 6종·16비트·32비트 골든, ICC, probe 26바이트, 거대 선언·구역 길이·RLE 폭탄·ZIP 폭탄, 접두 잘림·변이). 변이 퍼징 스모크는 시드 6종 × 1,000건 이상(`tests_m9b2.rs`).
- 되돌리는 비용: 낮음(`zune-psd`를 다시 넣고 8/16비트 RGB·회색만 위임).

## D-139 M9b 스레드 예산·rayon·직접 의존 추가(잠정 채택)

- 사실: jxl-oxide는 기본 `rayon` 기능으로 전역 풀(`rayon_global`)을 쓴다. `jxr`(jxr-native)는 항상 rayon을 쓰고 끄는 공개 API가 없다(`CpuCapabilities::on_calling_thread`는 jxr-native 안쪽이고 `JxrDecoder::new`가 `detect()`로 고정한다). rayon 1.12.0·rayon-core 1.13.0은 MIT OR Apache-2.0, `cargo deny` 통과(새 예외 없음).
- 채택: (1) jxl-oxide는 `default-features = false, features = ["moxcms"]`로 rayon 기능을 끄고 `JxlThreadPool::none()`을 넘긴다: 디코드는 **우리 작업 스레드 안에서만** 돈다. (2) JXR는 `rayon::ThreadPoolBuilder`로 **2스레드 전용 풀**(`tailview-jxr-N`)을 처음 쓸 때 만들고 `install`로 디코드를 돌린다: 전역 풀이 CPU 수만큼 생기지 않는다. 직접 의존 `rayon = "=1.12.0"`은 `jxr` 기능에서만 켜진다.
- 실측(`ps -M`, 4096×3072 파일): JXR 3스레드(메인 + 풀 2), JXL·J2K 1스레드. 풀이 안 만들어지면(`build` 실패) 그 자리에서 돈다.
- `jxl-bitstream =1.1.0`·`jxl-oxide-common =1.0.0`을 직접 의존으로 올렸다(둘 다 jxl-oxide의 전이 의존이라 `Cargo.lock` 판 그대로): `ImageHeader`를 디코더에 입력을 먹이기 전에 읽어 크기·ICC·채널 수를 검사하는 데 쓴다.
- `moxcms`는 `Cargo.lock`에 **0.8.1 한 벌**(image·hayro-jpeg2000·jxl-oxide가 공유)이다.
- 2회차(D-145)에 `jxl-color =0.11.0`·`jxl-grid =0.6.2`를 같은 방식으로 직접 의존으로 올렸다.
- 되돌리는 비용: 낮음.

## D-140 M9b JPEG XL(잠정 채택)

- 첫 프레임만: 애니메이션 JXL도 첫 키프레임을 정지 이미지로 연다(안내 문구 없음). 입력은 256 KiB씩 먹이다 첫 키프레임이 적재되면 멈춘다(나머지 프레임은 먹이지 않는다).
- 방향: jxl-oxide의 출력 스트림이 이미 적용하고 `width()/height()`도 방향 적용 값이라 `orientation()`은 항상 `NoTransforms`(이중 회전 방지).
- 색: 8·16비트 정수 색 이미지는 파일의 인코딩 그대로 받고 ICC는 `rendered_icc()`(sRGB CICP면 생략, 불필요한 변환 방지). **부동소수·PQ·HLG 색 이미지**는 선형 sRGB(`srgb_linear`)로 요청해 f32로 받아 우리 톤 매핑(D-122)으로 SDR 8비트를 만든다(ICC 없음, 이미 sRGB). CMYK는 sRGB로 요청. 한계: 회색 부동소수는 16비트로 받아 1.0에서 잘린다(L32F 형식이 없다).
- 선검사(`jxl::precheck`, jxl-oxide와 같은 `ImageHeader` 파서로 입력을 먹이기 **전**): 한 변·픽셀 수(`Limits`) → `TooLarge`, 여분 채널 ≤ 16(`UnsupportedFormat`), **내장 ICC 부호화 크기 > `max_icc_bytes`면 `TooLarge`**(jxl-oxide는 선언 크기(최대 256 MiB)만큼 버퍼를 추적기 밖에서 잡아 채운다). `AllocTracker`에 `max_inflight_bytes` 상한. 컨테이너는 `jxlc`/`jxlp` 박스에서 첫 코드스트림 조각만 찾고(박스 ≤ 64개) 못 찾으면 거부.
- 퍼징이 찾아 고친 결함 둘: (1) 입력을 끝까지 줘도 `feed_bytes`가 0을 소비하면 첫 프레임 적재 루프가 끝나지 않았다(30초 시한에서 걸림) → 소비 0이면 조각을 키우고, 끝까지 줬는데도 0이면 `Corrupt`(회귀: `JXL_FEED_LOOP_REGRESSION`). (2) jxl-color의 ICC 합성이 XYB 색 공간·모르는 전달 함수에서 `todo!()`/`panic!()` → 그 호출만 `catch_unwind`로 감싸 ICC 없이(sRGB) 연다(회귀: `jxl_head_xyb_space`).
- ~~알려진 위험(미확인): 내장 ICC 복원 출력~~ → **2회차에서 해결·정정(D-145)**: 복원 크기(`output_size`)는 입력 × 약 24배까지 채워질 수 있고(명령당 최대 24 B), `decode_icc`는 선언 크기만큼 `with_capacity`를 먼저 요청한다(최대 256 MiB, 134바이트 스트림으로 재현됨). `precheck`가 이제 복원 크기 선언도 `max_icc_bytes`로 거른다. 또 이 결정의 "컨테이너는 `jxlc`/`jxlp`에서 첫 조각만 찾는다"는 D-145가 **모든 조각을 이어 붙이는 방식으로 대체**했다.
- 방향은 시험이 `JXL_RGB_8X4`의 머리 비트를 다시 조립해(`jxl_with_orientation`: `extra_fields`·방향 3비트·톤 매핑 칸 삽입, 프레임은 그대로) 방향 6에서 크기가 4×8로 바뀌고 픽셀이 (3 − y, x)로 가며 우리 쪽 방향은 `Normal`임을 확인한다.
- 시험 벡터가 없어 검증하지 못한 경로: ~~애니메이션 JXL~~(재평가가 libjxl 대조로 확인, 시험 벡터는 D-170이 비트로 조립), PQ·HLG(재평가에서 열림만 확인), ICC가 sRGB가 아닌 파일의 색 통과(인코더가 색 공간을 안 줘서).
- **알려진 한계(M9b 재평가 2026-11-30 L1·L2·L3, D-170에서 문서화, 고치지 않음)**: (L3) JXL P3 **손실**(XYB) 파일은 libjxl+LittleCMS 대비 최대 123·p99 34(화소 21%가 3 초과)로 다르다(`cjxl -d 1 -x color_space=RGB_D65_DCI_Rel_SRG`, 포화 노이즈 시료). 무손실 P3는 0이다. 색역 밖 값 처리 차이(크레이트·moxcms)로 보인다. (L1) J2K 구조 어림(D-148)은 실제의 5~10배라 작은 정밀 구역·코드블록(`-c [64,64] -b 32,32 -r 20` 4096×3072, `-c [32,32] -b 16,16` 2048×1536부터)의 정상 파일이 `TooLarge`로 거부된다(실측 1024×768 [32,32]/16: 예약 59.8 MB vs 최고 33.5 MB). 일반 JP2(기본·256·128 정밀 구역)는 통과. 계수를 실측으로 낮추거나 문턱을 `max_inflight_bytes/2`로 올리는 것은 이월. (L2) JXR 미지원: Y 전용 부표본(`JxrEncApp -d 0`) RGB(크레이트가 Annex-A 구성 수 검사에서 `InvalidSyntax`로 거부해 우리 쪽에서는 손상과 구분되지 않아 `Corrupt`로 보인다), 1비트 흑백, RGBA128 고정소수는 `UnsupportedFormat`/`Corrupt`로 끝난다.
- 되돌리는 비용: 낮음.

## D-141 M9b JPEG XR 판정과 MSRV 상승 실행(잠정 채택)

- 판정(D-118의 조건): **기본으로 켠다**(`default = ["jxr"]`). 우리 퍼징 기준 결과: 시드 파일 5종(RGB·RGBA·회색·16비트·f32, 48×32)의 접두 잘림 전부 + 무작위 변이 3,000건 × 3 시드 = **64,977건, 패닉(`catch_unwind`가 잡은 것 포함) 0, 무한 루프 0(건당 5초 제한, 최악 1.4 ms), 시험 바이너리 최대 RSS 11.7 MB(바탕 6.1 MB, 증가 5.6 MB)**. 가로·세로를 속인 파일(65,535²·16,384²·한 변 65,535·8192² + 데이터 없음)은 `DecodeLimits`가 할당 전에 `TooLarge`/`OutOfMemory`로 거부하거나 데이터 부족 `Corrupt`로 끝난다. 시험: `jxr_full_fuzz_3000_x_3_seeds`(`--ignored`, 위 수치), 상시 회귀는 접두 잘림 + 변이 300건 × 3(`jxr_prefix_truncation_and_mutations_never_panic`)과 스모크 1,000건.
- 한계(2회차 갱신, D-148): 머리 파서(`JxrView::parse`)는 한도를 받지 못하지만 **타일 수는 우리가 머리 비트에서 먼저 읽어** 거른다(색인 `Vec` 용량 요청). 그 밖의 머리 필드는 여전히 퍼징과 입력 길이 상한에 기댄다. 신생 크레이트(`=0.5.2` 고정, 올릴 때마다 변경점과 이 퍼징을 다시 한다). 우리 시험 벡터는 `jxr`의 인코더가 만든 것뿐이라 Windows·카메라·HD Photo 도구의 실제 파일은 검증하지 못했다(실기기 M9-03).
- 출력: ≤ 8비트 → 8비트, 9~16비트 → 16비트, 부동소수·고정소수 → f32(톤 매핑, ICC 없음), 회색 고정소수는 16비트. **정정(D-170)**: 이 줄의 "부동소수 → f32 톤 매핑"은 단정밀 RGB(A)만 사실이었고 **반정밀(half) RGB·RGBA·회색과 단정밀 회색 부동소수는 열리지 않았다**(크레이트가 `F32` 출력으로의 반정밀 변환과 회색 부동소수 → RGB 변환을 지원하지 않아 `UnsupportedCombination`; 재평가가 `JxrEncApp`·`imagecodecs`로 재현). 이제 반정밀은 `F16` 비트(IEEE binary16)로 받아 우리가 f32로 넓히고, 회색 부동소수(반정밀·단정밀)는 `Luma`로 받아 R=G=B로 복제한 RGB f32로 낸다(1.0에서 잘리지 않는다). CMYK·N성분·YUVK·RGBE는 `UnsupportedFormat`. 알파는 `Preserve`(직선). 방향은 `orientation()`(EXIF 코드 1~8 매핑, 실제 방향 파일은 검증 못 함). ICC(Annex A)는 정수 경로에서 통과.
- 기능을 끈 빌드(`--no-default-features`): 서명은 알아보고 `UnsupportedFormat`("JPEG XR support is not built in")으로 끝난다("미지원 안내"). 시험이 두 빌드 모두 통과한다.
- **MSRV 상승 실행(D-116)**: 워크스페이스 `rust-version`을 1.95 → **1.99**로 올렸다. `rust-toolchain.toml`은 `stable`(로컬 1.99.1)이라 그대로, README의 Rust 행에 "최소 1.99"를 적었다, CI는 `rust-toolchain.toml`을 따르므로 문구 수정 없음(`.github/workflows/ci.yml`에 버전 고정 없음 확인).
- 되돌리는 비용: 낮음(`default`에서 `jxr`를 빼면 된다. MSRV는 jxr·M9c의 avif-decode를 모두 빼야 내릴 수 있다).

## D-142 M9b JPEG 2000(잠정 채택)

- `hayro-jpeg2000 =0.5.0`의 `Image`가 `image::ImageDecoder`를 직접 구현한다(`open`이 그대로 반환). **출력은 8비트**(16비트 JP2·J2K도 8비트로 줄어든다: D-118 위험 항목 7, 시험이 윗바이트 근사를 확인). 크레이트 내부에 `unwrap`·인덱싱이 있어 패닉 가능하지만 변이 퍼징(시드 5종 × 1,000건 + 접두 잘림)에서는 0건이었다(`catch_unwind`는 안전망으로 유지).
- 선검사(`j2k::precheck`, 크레이트가 머리를 읽기 전): JP2 박스 훑기(최상위 ≤ 1024·`jp2h` 안 ≤ 64, `jp2c` 앞 박스는 입력 안), `ihdr` 크기(`Limits`), `pclr` 항목 ≤ 1024, **`colr` ICC가 `max_icc_bytes`를 넘으면 `TooLarge`로 거부**(크레이트가 박스를 통째로 복사해서 건너뛸 수 없다. S7의 "ICC > 4 MiB는 무시하고 sRGB"와 다른 점: 이 형식만 이미지째 거부), SIZ: 크기·성분 1~16·깊이 1~16·**부표본화 없음(1:1만, 아니면 `UnsupportedFormat`)**·타일 격자·**타일 수 ≤ 16,384**. 모두 u64.
- 팔레트(`pclr`)·알파(`cdef`)·CMYK→sRGB 변환은 크레이트가 되는 만큼(알파 시험 있음, 팔레트·CMYK는 시험 벡터 없음). `.jpx`(Part 2)는 지원 범위 밖이라 확장자에 넣지 않았다(`.jpf`는 Part 1 호환 파일만 열린다).
- 메모리: 성분마다 f32 평면(타일 계수 포함) + `cdef`가 있으면 크레이트가 성분을 복제해 정렬한다. 계수는 D-143.
- 되돌리는 비용: 낮음.

## D-143 M9b 예약 계수 실측과 알려진 한계(잠정 채택)

- 방법(M9a 보안 리뷰와 같다): 계수 할당기(`GlobalAlloc`로 현재·최고 바이트)를 단 별도 릴리스 크레이트(`target/eval-tmp/mem`, 끝나고 지움)가 파일을 읽은 뒤 `probe` → `plan`, `decode`를 돌려 "파일 바이트 위 힙 최고점"과 `plan.transient_bytes`를 비교. 4096×3072(PSD는 3000² 32비트)·2048×1536(f32·cdef RGBA)의 Pillow·imagecodecs·`jxr` 인코더 파일. 값은 MB, 최고점/plan.
- 결과(정한 계수로 다시 잰 값): PSD RGB8 원본 1.00·ZIP 1.00·RGBA8 1.00·RGB16 0.69·32비트 3000² 0.94·CMYK 0.54 / JXR RGB8 0.76·RGBA8 0.92·RGB16 0.59·f32 0.75 / JXL 손실 RGB 0.90·무손실 0.55·RGBA 0.91·16비트 0.83·f32(2048×1536) 0.91 / J2K 손실 0.78·무손실 JP2 0.78·타일 0.49·`cdef` RGBA(2048×1536) 0.95. ~~**전부 ≤ 1.00**~~ **사실과 달랐다**: 평가가 회색 손실 JXL 1.92배·J2K 회색 1.08~1.09배·JXR RGBA 1.07배·JXL RGBA 노이즈 1.004배를 찾았다(위 표는 이 입력들을 재지 않았다). 정정한 계수와 새 표는 **D-149**.
- 계수(`info_of`의 `scratch_bytes`): PSD 변환 모드는 원본의 2배, JXR는 원본의 0.75배 + (16비트·f32 출력이면 원본 1배: 타입 있는 임시 버퍼), JXL은 채널·픽셀당 8 B(부동소수 11 B), J2K는 성분·픽셀당 8 B(`cdef` 박스가 있으면 11 B). 첫 계수는 JXL RGBA 1.36배·J2K `cdef` RGBA 2.27배·JXR RGBA 1.61배로 계획을 넘어서 위 값으로 올렸다(`cdef`가 성분을 복제하는 것이 J2K 쪽 원인).
- **알려진 한계(상한 설계, 크래시 아님)**: 진행 중 합계 512 MiB 안에 못 드는 큰 JXL·JP2는 `OutOfMemory`로 안 열린다. 대략 RGB 8비트 JXL은 17 MP, JP2는 `cdef` 없으면 약 17 MP·`cdef` RGBA면 약 9 MP까지(4096×3072 JXL·JP2 RGB는 열림, 4096×3072 `cdef` RGBA JP2는 안 열림). 카메라 24 MP JXL은 열리지 않는다. 풀려면 사용자 설정 메모리 상한 또는 M12 축소·영역 디코드(jxl-oxide는 `set_image_region`)가 필요하다. PSD·JXR는 원본 크기 위주라 큰 파일도 열린다.
- 되돌리는 비용: 낮음(`info_of` 계수).

## D-144 M9b 이월·알려진 한계(잠정 채택)

- 이월: PSD의 EXIF(1058)·XMP(1060) 리소스와 JXL의 `Exif`·`xml ` 박스는 읽지 않는다(정보 창은 형식 이름·크기만, 기존 파서 재사용은 M9c 이후). PSD 레이어 개별 보기·투명도 레이어 선택, 멀티채널·32비트 CMYK/Lab, 듀오톤 색 곡선, CMYK ICC 변환(단순식만). JXL 애니메이션 재생(첫 프레임만), 회색 HDR 부동소수, 프리뷰 프레임 사용. JP2 16비트 출력·부표본화 성분·`.jpx`. JXR 방향 있는 실제 파일·CMYK·N성분.
- 시험 벡터가 없어 코드 경로만 있는 것: 애니메이션 JXL, PQ·HLG JXL, sRGB가 아닌 JXL의 ICC 통과, JP2 팔레트·CMYK, JXR 방향.
- 확인: `cargo tree -d`의 중복(`miniz_oxide` 0.8.9·0.9.1, `thiserror` 1·2, `syn`)은 M9a 커밋(HEAD)의 `Cargo.lock`에도 있다. 이번 의존 추가가 만든 중복은 없다(`moxcms`는 0.8.1 한 벌).
- 되돌리는 비용: 낮음.

## D-145 M9b 2회차: JXL 컨테이너를 우리가 푼다, ICC 복원 크기, 오류 종류 분류(잠정 채택)

- 문제(평가 H1, 재현됨): jxl-oxide 0.12.6의 `aux_box.rs`는 코드스트림이 아닌 **모든** 박스(`Exif`·`xml `·알 수 없는 종류, `brob`이면 brotli)를 상한 없이 풀어 `Vec`에 모은다(추적기 밖, `plan`에도 안 보임). 585 KB 파일이 4.1 GiB를 요청했고 크기는 선형이라 상한이 없다(abort 가능). 첫 화면용 64 KiB 머리 `probe`에서도 시작된다.
- 채택: **크레이트에 컨테이너를 주지 않는다.** `jxl::codestream_of`가 박스 머리를 훑어(≤ 4096개, 길이 칸 0·1·확장 길이 모두 `checked`) `jxlc` 전체·`jxlp`의 4바이트 순번 뒤 조각만 모아 **맨 코드스트림**으로 먹인다. `brob`·Exif·xml·`jbrd`·알 수 없는 박스는 내용을 읽지 않는다(건너뜀). 조각이 하나면 입력을 빌려 복사가 없고, `jxlp`가 여럿이면 이어 붙인다(상한 `max_inflight_bytes/2`, 넘으면 `TooLarge`). 전체 파일·머리 64 KiB `probe`가 같은 경로다. 부수 효과: `jxlp` 조각이 머리에 걸쳐도 열린다(평가 L3 해결), 보조 박스 개수 한도 64가 4096으로(건너뛰는 박스는 값이 싸다). 대가: JPEG 재구성(`jbrd`)·Exif·XMP를 이 경로로는 못 읽는다(D-144 이월 그대로, 필요하면 그때 상한 있는 읽기를 우리가 쓴다).
- 증거: 시험 `jxl_container_boxes_other_than_the_codestream_are_never_given_to_the_crate`(3 GiB를 푸는 brotli 폭탄 박스 2.3 KB를 코드스트림 앞·뒤·알 수 없는 종류로 넣어도 `codestream_of`가 코드스트림만 돌려주고 디코드·머리 `probe` 성공), 평가의 재현 파일 `jxl_brob_3gib.jxl`·`jxl_brob_exif_bomb.jxl`은 최고 할당 0.02 MB(이전 2~4 GiB)로 열렸다. 같은 파일의 앞 64 KiB를 코드스트림 앞 폭탄 한가운데서 자른 입력은 코드스트림이 없어 `Corrupt`(풀지 않음). brotli 폭탄 생성기는 시험이 비트 쓰개로 직접 만든다(기호 하나짜리 접두 부호 → 메타블록 16 MiB가 약 12바이트).
- **ICC 복원 크기(보안 M1, 평가 L2·D-140 "미확인" 정정)**: `decode_icc`는 선언 `output_size`(≤ 2^28)만큼 `Vec::with_capacity`를 먼저 요청한다(보안 리뷰가 부호화 ICC 134바이트로 256 MiB 요청을 재현). 복원 크기는 부호화 스트림 첫 LEB128 값이므로 `precheck`가 부호화 크기(`read_icc`가 그 크기로 버퍼를 늘리기 전에 복제본으로 먼저 확인)와 `jxl_color::icc::read_icc`로 읽은 복원 크기 선언을 둘 다 `max_icc_bytes`와 비교해 `TooLarge`로 거부한다. ICC가 한도(4 MiB)를 넘으면 JXL은 **이미지째 거부**(D-140 그대로, S7의 "ICC 무시하고 sRGB"와 다른 점). 시험: 엔트로피 부호화 ICC 스트림을 비트로 조립(`jxl_icc_stream`), 복원 크기 2^28-1 → `TooLarge`, 작은 선언은 과잉 거부 없음.
- **오류 종류 분류(평가 M2)**: 문자열("memory"·"alloc" 포함 검사) 대신 `source()` 사슬을 걸으며 `jxl_grid::OutOfMemory`·`TryReserveError` **형**을 찾아 `OutOfMemory`로, 그 밖은 `Corrupt`로 분류한다. 읽기 경로(`read_image`)의 오류는 `ErrorKind`를 `image` 오류 종류(`Limits`·`Unsupported`)로 옮겨 `map_image_err`가 되돌린다(이전엔 전부 `Decoding` = 손상으로 보였다). 이전의 "unsupported" 문구 검사는 실제 문구("not supported")와 맞지 않아 쓰이지 않았으므로 지웠다. 시험: 형이 같고 문구가 다른 오류·문구만 같은 오류.
- **직접 의존 둘 추가(새 패키지 아님)**: `jxl-color =0.11.0`(ICC 복원 선검사)·`jxl-grid =0.6.2`(오류 형 분류). 둘 다 jxl-oxide의 전이 의존이고 기능이 없으며 `Cargo.lock` 패키지·버전은 그대로이고 `tailview-core`의 의존 목록만 늘었다(D-139의 `jxl-bitstream`·`jxl-oxide-common`과 같은 방식). 새 라이선스·예외 없음(`cargo deny` 통과). **사용자가 "새 의존성 금지"를 전이 의존의 승격까지 포함해 읽었다면 되돌릴 수 있다**(ICC 선검사 대신 "ICC가 있는 JXL은 부호화 크기 ≤ 1 MiB" 같은 거친 상한, 분류는 문구 기반으로 복귀).
- 되돌리는 비용: 낮음.

## D-146 M9b 2회차: JXL 첫 키프레임 전 프레임 수 상한(잠정 채택)

- 문제(보안 C1, 재현됨·이번에 시험이 같은 abort를 재현): 앞 프레임을 참조하는 비키프레임을 이은 파일(프레임당 약 129바이트, 1만 개 ≈ 1.3 MB)을 그리면 `render_frame(0)`이 참조 프레임의 `run_with_image()`를 재귀로 불러 스택이 넘친다(`fatal runtime error: stack overflow`, abort, `catch_unwind` 불가). 우리는 `JxlThreadPool::none()`이라(D-139) 풀이 프레임을 미리 그려 재귀를 얕게 해 주는 일이 없다. 썸네일 작업자(16 MiB 스택)도 같다.
- 채택: `load_first_frame`이 입력을 한 조각(256 KiB) 먹일 때마다(그리고 첫 조각 전에) `num_loaded_frames()`를 보고 **`FRAMES_MAX = 32`를 넘으면 `Corrupt`("too many frames before the first keyframe")로 거부**한다. 적재(`feed_bytes`)는 반복문이라 스택에 안전하고 그리기 전에 멈추므로 재귀 깊이는 32 이하다. 정상 파일의 LF·참조 프레임은 한 자리 수(libjxl 진행형 프레임 5개 안팎)이고 32는 그 위에 넉넉한 여유다. 조각 크기 때문에 검사 전에 적재되는 프레임은 한 조각 분량(수천 개)이지만 메모리·시간이 작다. 작업자 스택을 키우는 것은 해결이 아니다(선형으로 늘 뿐).
- **정정(D-170, 평가 H1 회귀)**: 위 검사는 키프레임 확인보다 먼저, **적재된 모든 프레임 수**를 봐서 모든 프레임이 키프레임인 애니메이션(작은 움짤·GIF 변환 JXL은 거의 다, 프레임 33개 이상)을 "손상"으로 거부했다. `render_frame(0)`이 그리는 것은 첫 키프레임과 그 **앞** 프레임뿐이므로 한도는 **첫 키프레임의 프레임 색인**(`frame_by_keyframe(0).index()`)에만 건다. 키프레임이 아직 없으면(`frame_by_keyframe(keyframes.len())`이 적재 중인 프레임을 돌려주므로 그 색인 = 적재 수) 예전과 같다. 사슬 1만 개·40개는 여전히 거부된다.
- 증거: 시험이 프레임 머리 비트를 직접 조립한다(`jxl_frame`: 실제 프레임 129바이트와 **바이트 단위로 같은 출력을 내는지 먼저 시험**한 쓰개). 1만 개 사슬은 거부, 40개도 거부, 3개는 열린다. 한도를 풀면(RED) 같은 시험이 `stack overflow, aborting`으로 프로세스를 죽이는 것을 확인했다.
- 되돌리는 비용: 낮음.

## D-147 M9b 2회차: JXL 스플라인 프레임 거부, JXL은 기본 기능 유지(잠정 채택)

- 근거 확인(소스, 재현은 하지 않았다): `jxl-render` `render_spline`의 `get_samples`는 선 길이 1 단위마다 12바이트 `SplineArc`를 `Vec`에 `push`하고(위 길이는 제어점 변위에서 나온다) 이 `Vec`는 `AllocTracker` 밖이며 호출부(`render.rs:201`)에도 상한이 없다. 유일한 방어는 `jxl-frame`의 `estimate_area`(= Σ 폭 추정 × `manhattan_distance`) ≤ `min(2^42, 1024 × 픽셀 + 2^32)`인데, 폭 추정이 `log_color`(= 색 DCT 계수 합의 log2)에 비례해 **색 계수가 전부 0이면 `log_color = 0`, 면적 0으로 길이와 무관하게 통과**한다(`log2_ceil(1 + 0) = 0`). 보안 리뷰의 가설이 코드 읽기로 확인됐다. 이 입력의 완전한 재현(엔트로피 부호화 스플라인 구역 조립)은 비용이 커서 하지 않았다.
- 우리 쪽에서 막을 신호가 있다: 스플라인이 있는 프레임은 **프레임 머리 `flags`의 스플라인 비트**(`FrameHeader::flags.splines()`, jxl-oxide가 공개)가 켜진다. 그리기 전에 적재된 모든 프레임(적재 중인 것의 머리 포함)의 비트를 보고 켜진 것이 있으면 **`UnsupportedFormat`**("splines are not supported")으로 거부한다. 보안 리뷰 수정안 (1)과 같다.
- **판단: JXL은 기본 기능으로 유지한다**(`jxl` 기능 플래그로 가르지 않음). 이유: 스플라인은 일반 사진·그래픽에 거의 없는 기능이고(일반 인코더는 보통 만들지 않는다) 거부 신호가 공개 API로 있어 위험이 닫힌다. 비기본으로 두려면 JXL 전체를 잃는데 닫을 수 있는 위험 하나 때문에 그럴 이유가 없다. 재도입 조건 대신 **재허용 조건**: 상류가 `estimate_area`에 `max(1, log_color)` 하한 또는 샘플 수 상한을 넣거나 `get_samples`가 추적기를 거치게 되면 크레이트 버전을 올리며 이 거부를 푼다.
- ~~한계: 스플라인이 필요 없는 프레임(나중 프레임 등)이 스플라인을 쓰더라도 그 프레임이 적재돼 있으면 거부된다(정상 사진에서는 없다).~~ **D-170에서 해소**: 스플라인 검사도 첫 키프레임까지의 프레임(그리는 것)으로 좁혔다. 나중 프레임의 스플라인은 정지 첫 장을 막지 않는다. 첫 키프레임까지의 프레임에 스플라인이 있으면 여전히 `UnsupportedFormat`이다. 시험은 스플라인 비트만 켠 프레임 머리 + 잘린 자료(적재 중인 프레임의 머리만 읽힌 상태)로 `UnsupportedFormat`을 확인하고, 비트만 끈 같은 잘린 파일은 `Corrupt`임을 대조로 확인한다(실제 스플라인 구역이 있는 파일은 인코더가 없어 만들지 못했다: 시험 벡터 한계).
- 되돌리는 비용: 낮음.

## D-148 M9b 2회차: J2K COD·COC 구조 선검사, JXR 타일 수·계수 한도(잠정 채택)

- **J2K 문제(보안 H1, 재현됨)**: 크레이트는 COD의 정밀 구역 지수·코드블록 크기·계층 수로 정밀 구역·태그 트리·코드블록·계층 구조를 **데이터를 읽기 전에** 만든다. 데이터 없는 102바이트 파일(4096², 지수 1, 4x4 블록, 계층 32)이 수 GiB를 요청한다(abort). `plan`은 성분·픽셀당 8 B만 잡았다.
- 채택: `j2k::structure_bytes`(`precheck`가 `siz_ok` 뒤에 호출). 주 머리의 COD·COC와 **모든 타일 파트 머리의 COD·COC 재정의**(SOT 뒤 SOD까지 마커 ≤ 64개, 타일 파트 ≤ 65,536, 세그먼트 합계 ≤ 4,096)를 훑어, 가장 큰 스타일이 모든 성분·모든 타일에 적용된다고 보고 구조 바이트를 어림한다: 해상도마다 정밀 구역 수 × 256 B + 코드블록 수 × (192 B + 24 B × 계층). 코드블록 수는 (부대역 블록 수 + 정밀 구역 수)의 곱으로 넉넉히 센다(실측의 수 배). **`max_inflight_bytes`의 1/4(128 MiB)를 넘으면 `TooLarge`**, 분해 수 > 32·블록 지수·계층 > 32는 `Corrupt`. 통과한 어림은 `scratch_bytes`에 더해 `plan`이 예약한다(정상 8192² 계층 12 구조는 약 8 MB). 계수는 보안 리뷰 H1 표의 실측(1024² 1계층 230 MiB, 32계층 974 MiB)에서 거꾸로 맞췄다.
- 시험: 4096² 한 성분 데이터 없는 코드스트림(200바이트 미만)에서 지수 1·4x4 블록 계층 32와 1을, **주 머리 COD·COC·타일 파트 머리 COD·COC** 네 곳에 두어 모두 `TooLarge`(디코드·머리 `probe` 둘 다), 분해 33·계층 33은 `Corrupt`. 정상 스타일(기본 정밀 구역·256·128 정밀 구역, 계층 12)은 8192²에서도 통과.
- **못 줄인 것(사실대로)**: 평가 L1의 "676 B J2K의 SIZ만 4096²로 고치면 402 MB를 쓰고 123 ms"는 **그대로**다. J2K는 빈 패킷이 패킷당 1바이트라 정상 파일도 입력 대비 수천 배로 풀릴 수 있어 입력 길이로 선검사를 할 근거가 없다(4096² RGB 한 타일의 패킷 머리가 수십 바이트일 수 있다). 이 입력은 `plan` 예약 안에서 일어나므로 abort는 아니고 폴더에 수백 개 두면 썸네일 예약이 포화된다. 이월(M12 영역 디코드 또는 사용자 설정 메모리 상한).
- **JXR 타일 수(보안 M3)**: `jxr_dec::declared_tiles`가 머리(맨 코드스트림이면 처음, 컨테이너면 IFD의 `IMAGE_OFFSET`)의 T.832 비트 필드(타일 사용·짧은 머리·크기·열−1·행−1, 서명 뒤 상위 비트부터)를 읽어 열 × 행이 16,384를 넘으면 머리 파서(`JxrView::parse`)에 넘기기 전에 `TooLarge`. 머리 파서는 이 값으로 색인 `Vec` 용량을 잡는다(최대 4096×4096 타일 → 수백 MiB 요청). 시험: 4096×4096 타일 선언(서명 + 플래그 + 크기 + 타일 필드, 인코더가 만든 플래그 바이트 기반) 맨 코드스트림·컨테이너 둘 다 `TooLarge`(이전엔 "Truncated" `Corrupt`), 정상 파일은 열림.
- **JXR 계수 한도(보안 M4)**: `DecodeLimits`의 `max_coefficient_bytes`(기본 4 GiB)를 `max_inflight_bytes`로 낮췄다(`max_host_allocation_bytes`는 이미 그랬다). 이제 모든 필드를 명시하므로 `..Default` 줄을 지웠다(새 필드가 생기면 컴파일이 알려 준다). 큰 JXR(18 MB)의 **머리 `probe` 실패(평가 L4)는 이월**: `JxrView::parse`가 64 KiB 앞부분으로 성공하지 못하는 크레이트 쪽 동작이고 결과가 "크기 모름"(안전)이다.
- 되돌리는 비용: 낮음.

## D-149 M9b 2회차: 예약 계수 재실측(D-143 정정), 추적기 한도의 사실(잠정 채택)

- 정정: D-143은 "전부 ≤ 1.00"이라 했으나 평가가 입력을 넓혀 반증했다(회색 손실 JXL 1.92배, J2K 회색 1.08·1.09배, JXR RGBA 1.07배, JXL RGBA 노이즈 1.004배). 새 계수(`info_of`):
  - **JXL**: 채널·픽셀당 8 → **9 B**(부동소수 11 → **12 B**), **회색 손실(헤더 `xyb_encoded`)은 채널 수를 +2**(내부가 XYB 색 3채널; 알파는 따로). 머리를 못 읽으면 XYB로 본다(보수적). `jxl::scratch_bytes`.
  - **J2K**: 회색(성분 1개) 8 → **10 B**, 그 밖 8 B, `cdef` 있으면 11 B(그대로) + 구조 어림(D-148).
  - **JXR**: 작업 공간 원본의 0.75 → **0.875배**(+ 16비트·f32는 원본 1배, 그대로).
- 새 표(같은 방법: 계수 할당기 `GlobalAlloc`, 파일 바이트 제외, 결과 버퍼 포함, 최고점 / `plan.transient_bytes`, 4096×3072, 정정 후 코드로 이번에 다시 재음): 회색 손실 JXL **0.78**(이전 1.92)·RGBA 손실 노이즈 JXL **0.90**(1.004)·회색 무손실 JXL 0.41·RGB 손실 JXL 0.79·J2K 회색(JP2·J2K 코드스트림) **0.94**(1.08)·RGB JP2 0.78·타일 J2K 0.48. 회색 J2K는 이전과 같은 시료 계열을 새로 만들어 쟀다(Pillow). **재측정하지 못한 것**: JXR RGBA(평가의 최고점 89.8 MB를 새 계획값 94.3 MB(원본 50.3 + 0.875배)에 대 0.95로 계산한 추정), 16비트 회색 J2K(2048×1536, 이전 1.09배에 계수 8→10 비율을 곱해 0.87로 계산한 추정), JXL f32(11→12 B로 올림만: 이전 0.91). 나머지 PSD·JXR RGB 계열은 계수를 바꾸지 않았으므로 D-143의 값이 유효하다.
- **JXL 노이즈 프레임(평가 M3, D-170)**: `cjxl -d 1 --photon_noise_iso=6400` 4096×3072 RGB는 최고점 508.7 MB / 예약 427.8 MB = **1.19**였고 4400×3300은 예약을 통과한 뒤 추적기 한도(`OutOfMemory`)에서 늦게 실패했다. 첫 프레임 머리의 노이즈 플래그가 켜져 있으면 예약에 **화소당 8 B**를 더한다(초과분 80.9 MB ÷ 12.58 MP ≈ 6.4 B/px에 여유 약 25%). 표 행: JXL 노이즈 | +8 B/px | 4096×3072 RGB 손실 + 광자 노이즈: 예약 427.8 → 약 528 MB, 평가가 잰 최고점 508.7 MB 기준 약 0.96. **다시 재지 못했다**(노이즈 JXL 인코더가 이 환경에 없다: 위 값은 평가의 실측을 계수로 옮긴 계산이다). 놓치는 경우: 첫 프레임이 아닌 프레임의 노이즈, 미리보기 프레임이 있는 파일, 머리를 못 읽는 접두(`probe` 64 KiB).
- **추적기 상한(보안 M2) 사실 기록, 코드는 바꾸지 않음**: jxl-oxide의 `AllocTracker` 상한(= `max_inflight_bytes` 512 MiB)은 `plan`의 예약과 **별도로** 더해진다(TOC가 선언한 그룹 크기의 입력 사본·내부 격자도 추적기에 잡힌다). 한 건이 예약보다 더 쓸 수 있고(추적기가 막아 `OutOfMemory`로 끝난다: abort 아님), 작업자가 여럿이면 곱해진다. 상한을 예약 남은 몫으로 줄이면 정상 큰 파일이 우리 어림 오차로 열리지 않을 수 있어 하지 않았다(위 새 표의 여유 10~60% 안에서는 걸리지 않는다). 이월: 사용자 설정 메모리 상한(M12) 때 추적기를 `plan` 남은 몫에 묶는다.
- 되돌리는 비용: 낮음(계수 숫자).

## D-150 M9b 3회차: Rust 리뷰 반영(구조·오류 길·공용화), 동작 변화 없음(잠정 채택)

- **H1 `PsdDecoder::read_image` 분할 + 측정**: 117줄·중첩 7단을 `open_rows`(읽개 만들기)·`store_bitmap`·`store_derived`·`store_direct`(+`scatter`)·`read_plane`(채널 평면 하나)과 44줄짜리 본체로 나눴다. 출력 줄을 `chunks_exact_mut`로 미리 잘라 경계 검사가 **줄마다 한 번**이다(표본마다 `get`·`y * w + x` 곱이 없다. `get`·checked 규칙은 그대로). 10,000×10,000(100 MP) 합성 PSD의 `read_image`만 release 빌드로 3회씩 2번 잰 최솟값(`cargo test --release -p tailview-core psd_read_image_speed -- --ignored --nocapture`, 시험 `tests_m9b.rs`, 출력만 하고 단언하지 않음): 고치기 전 RGB8 원본 306 ms·RGB8 RLE 309·RGBA8 410·RGB16 238·CMYK8(색 변환) 245 → 고친 뒤 **97·98·130·143·160 ms**(각 0.32·0.32·0.32·0.60·0.65배). 회귀 없음. 첫 시도(표본마다 `copy_sample` 슬라이스 패턴 `match`를 줄 단위 `chunks_exact_mut`와 함께 쓴 형태)는 RGB8이 306 → 505 ms로 **느려졌고**, 반복자 `skip(oc).step_by(out_ch)`에 `as_chunks`로 N바이트 표본을 건너 쓰는 `scatter<N>`으로 바꿔 빨라졌다(측정 없이 하지 말라는 리뷰의 경고가 맞았다). 부수: `px * nch` 곱은 `checked_mul`을 한 번만 하고, 임시 버퍼 할당 실패는 `carry`로 `OutOfMemory`가 된다(이전엔 `decode_err` = `Corrupt`).
- **M2 오류 길 하나**: `decode/mod.rs`에 `carry(ViewerError) -> ImageError`(`DecodingError`에 `ViewerError`를 그대로 실음)와 `map_image_err`의 되꺼내기(`source()`가 `ViewerError`면 `clone`)를 두었다. JXL·JXR은 안쪽을 `ViewerError`로 끝까지 가고 `read_image` 경계에서 `carry`로 **한 번만** 싣는다. `jxl::io_err`(36줄)·왕복 우회는 삭제. 효과: JXL 오류 문구의 `Format error decoding JPEG XL: Corrupt: …` 접두 겹침이 없고 `TooLarge` 상세가 남는다. JXR은 디코드 때 걸리는 한도 초과(`LimitExceeded`)·미지원이 이전엔 `Corrupt`("파일이 손상됨")였으나 이제 `TooLarge`·`UnsupportedFormat`이다(오류 종류만 바뀐 동작 변화: 의도된 수정). 시험: `jxr_limit_exceeded_at_decode_time_keeps_its_kind`(진행 중 합계를 64 B로 낮춘 한도로 `read_image`의 종류를 확인, 이전 코드로 되돌리면 `Corrupt`로 실패함을 확인), `a_viewer_error_survives_the_image_error_round_trip_unchanged`, JXR 한도 시험의 `[TooLarge, OutOfMemory]` 허용을 한 종류씩으로 좁힘(65,535²는 `plan` 픽셀 수 상한 = `TooLarge`, 16,384²는 원본 버퍼가 진행 중 합계 초과 = `OutOfMemory`).
- **M3**: JXR 전용 풀에 `.stack_size(16 MiB)`(서비스 작업자 기본값과 같다. `install`이 클로저를 풀 스레드에서 돌리므로 디코드 본체가 이 스택을 쓴다). 문서 주석에 (a) 풀을 못 만들면 그 자리에서 돌려 크레이트가 rayon 전역 풀로 후퇴하고 실패를 영구 기억한다, (b) 10초 시한 뒤 작업자를 교체해도 `install`된 디코드는 취소할 수 없어 풀 스레드를 쥐고, 그동안 다음 JXR 디코드는 대기열에서 막힌다(다른 형식은 영향 없음)를 적었다. 스택 크기는 설정값이라 별도 시험은 없다(`jxr-native`의 재귀 깊이는 확인하지 못했다).
- **M4**: JXR의 16비트·f32 임시 버퍼를 `try_zeroed`(`try_reserve_exact` + `resize`, 형 일반)로. 메모리 부족은 abort가 아니라 `OutOfMemory`. JXL 줄 버퍼 셋(`vec![0u8; if … { n } else { 0 }]` 꼴)은 `enum RowBuf { U8, U16, F32 }`가 표본 종류 하나만 만들고 같은 헬퍼를 쓴다.
- **M1 `jxl::map_err`**: 사슬 걷기를 `iter::successors(..).take(16).any(is::<jxl_grid::OutOfMemory>)` 한 줄로. 소스로 확인한 사실을 사실대로 적었다(주석·여기): `jxl-frame`은 `TryReserveError`의 원인을 버리고 단위 변형 `Error::OutOfMemory`(`source()`가 `None`)로 바꾸는 데다 `jxl-frame`·`jxl-render`가 직접 의존이 아니라 형을 이름으로 검사할 수 없으므로, **`TryReserveError` 검사는 이 경로에서 절대 참이 될 수 없는 죽은 분기라 지웠다.** 그 경로(frame 적재·렌더 중 `try_reserve` 실패)의 할당 실패는 `Corrupt`로 분류된다(한계, 이월). 추적기 한도(`jxl_grid::OutOfMemory`)만 `OutOfMemory`다. 시험은 직접 만든 `Wrapped` 대신 **실제 크레이트 사슬**: 작은 `JXL_RGB_8X4`를 `max_inflight_bytes` 1 B~32 KiB(2의 거듭제곱 16단계)로 `JxlDecoder::new`+`read_image`까지 돌려 한도가 작으면 `OutOfMemory`가 나오고 `Corrupt`는 하나도 없으며(실제로는 1 KiB 이하에서 거절, 2 KiB부터 열림), 넉넉하면 열림을 확인한다(분류 검사를 다른 형으로 바꾸면 이 시험이 실패함을 확인: 판이 갈라져 형이 달라지는 경우를 잡는다). 문구와 형을 가르는 시험(`Wrapped`)은 이름을 바꿔 남겼다.
- **M5·M6 공용화**(M9c가 같은 코드를 또 복사하지 않게): `decode/bytes.rs`(`be16/32/64`·`le16/32`, `first_chunk` 한 줄), `decode/bmff.rs`(JP2·JXL 박스 머리 하나: `len == 0`/`1` 처리 동일함을 확인하고 합침, 호출부 모두 입력 길이를 한계로 써서 `limit` 매개변수 삭제), `mod.rs`의 `Sample`·`color_type(gray, alpha, Sample)`(10팔 표 한 벌, 회색 F32도 명시 팔), `precheck.rs`의 `TILES_MAX`·`COMPONENTS_MAX`(J2K·JXR·`DecodeLimits.max_components`의 리터럴 16), `bad()` 네 벌(`psd`·`j2k`·`jxl`·`precheck`)을 `decode::err`로(JXR의 `.to_owned()` 6곳 포함). 형식 판별(`is_psd`·`is_jp2`·`is_j2k`·`is_jxl`·`is_jxr`)과 표지 상수는 모두 `sniff.rs`로: `is_jxr`가 `jxr` 기능과 무관해져 `jxr_magic` 함수 둘과 `#[cfg]` 쌍·`mod.rs:343`의 바이트 리터럴 복사본을 지웠다(`cfg`는 `open`의 `Format::Jxr` 팔 둘에만 남는다).
- **M7 사실 기록**: (a) ICC 합성은 이제 `icc_profile`이 처음 불릴 때만 한 번 돈다(이전: `JxlDecoder::new`, 곧 `probe`마다 + 디코드 때 한 번 더). `probe`는 부르지 않는다. 재사용 구조는 `want_icc` 플래그 + `take`(`rendered_icc`·`rendered_cicp`는 `&self`만 써서 안쪽 `catch_unwind` 뒤에도 `image`를 써도 된다). (b) `jxlp` 조각이 둘 이상이면 이어 붙인 코드스트림 복사본(≤ `max_inflight/2`)이 `open`에서 생기고 `info_of`의 예약(`scratch_bytes`)에 들어가지 않으며 디코드 내내 쥔다: **예약 밖**(D-145 때와 같음, 고치지 않음). 256 MiB가 넘는 정상 다조각 JXL이 `TooLarge`가 되는 것도 그대로. 고치려면 `ranges`를 차례로 먹이는 구조(복사·`Cow` 제거)가 필요해 이월.
- **M8 쪼갠 큰 함수**: `PsdDecoder::read_image`(H1), `JxlDecoder::new` 80줄 → 20줄(`init_image`·`request_output`·`feed_step`: 머리 먹이기와 `load_first_frame`에 두 벌이던 "먹이고 소비 0이면 조각을 키운다"를 `feed_step` 하나로), `JxlWithInput::read_image` 70줄 → `render_first_frame`+`RowBuf`, `JxrDecoder::new` 72줄 → 약 40줄(`decode_limits`·`color_type`), `psd::parse_header`(`mode_of`·`depth_ok`), `psd::check_data`(`check_rle`), `j2k::siz_ok`(`siz_components_ok`).
- **LOW 반영**: L1 `psd::out_color`의 `_ =>`를 모드 열거로(+`pick`), `mod.rs::open`의 `_ => {}`를 변형 나열로(새 형식이 생기면 컴파일이 묻는다), `jxl.rs`의 `as` 캐스트·무검사 곱을 `try_from`·`checked_mul`로, `for_each` 부작용 → `for`, `"JPEG XL"` 리터럴 → `FMT`, 모듈 문서의 "첫 조각만"(D-145 이후 틀림)·mod.rs 1~2줄(M9b 형식 누락)·JXR 문서의 회색 16비트 한계·JXR 예약식을 포화 연산으로(L7).
- 시험 수: `tailview-core` 1238 → **1241**(+3: JXL 실제 사슬·왕복·JXR 디코드 시 한도 종류. 기존 `jxl_memory_errors…` 1건은 둘로 나뉨) 통과, 무시 3 → 4(PSD 속도 측정). `--no-default-features`(JXR 끔) 1233 → 1235. `./verify.sh`·`./verify.sh --windows` 통과.
- 되돌리는 비용: 낮음(구조 변경이라 되돌릴 이유는 없다).

## D-151 M9b 3회차: 이월한 리뷰 항목(잠정 채택)

3회차에서 고치지 않고 이월한 것(M9c 이후 또는 M12 사용자 설정 메모리 상한 때):
- **M7(b)** `jxlp` 이어 붙임의 예약 밖 복사·256 MiB 상한: 위 D-150 참조(구조 변경 필요).
- **M1 한계** `jxl-frame`의 `Error::OutOfMemory`(`try_reserve` 실패)는 `Corrupt`로 보인다(상류가 원인을 지운다). 크레이트 판 업그레이드 때 다시 본다.
- **M8** 남은 큰 함수 `style_bytes`(52줄). 파일 크기 `decode/mod.rs`(약 890줄)·`tests_m9b2.rs`(약 975줄)의 800줄 권고 초과와 시험 파일 이름이 마일스톤 번호인 것(`tests_psd`·`tests_jxl`·`tests_j2k_jxr` 등으로)·`decode/formats/`·`decode/tests/` 하위 디렉터리 분리(L12): M9c(AVIF) 전에 하는 편이 싸다.
- **M5 나머지** `meta/container.rs`·`meta/png.rs`·`thumb/disk.rs`의 비슷한 바이트 읽개·`bad()`(decode 밖이라 건드리지 않았다).
- **LOW** L2 PSD 32비트 예측기 `x * 4 + k` 문서화, L3 PSD 32비트 예측기의 줄마다 `to_vec`, L4 `codestream_ranges`의 `Vec` 반복자화·`catch_unwind` 패닉 삼킴(현 상태 유지), L5 `exif_code` 변환 경로·5/6/10/12비트 JXR 소스 시험, L6 J2K 박스 걷기 세 벌(`boxes()` 반복자)·`scratch_bytes`의 `unwrap_or(0)` 문서·`jpf` 확장자 문구, L7 PSD/J2K 문서의 이력 문구·`first_extra_is_alpha`의 `unzip`, L8 `MetaFormat`의 `Jpeg2000`·`Jxr` `///` 누락, L9 `service/tests.rs`의 `jxr_sample()`이 인코드 실패를 삼키는 것·퍼징 시드 메시지, L10 `cargo tree -d`에 `jxl-*` 중복이 없는지 `verify.sh` 정책 한 줄·루트 `Cargo.toml`의 MSRV 이유 주석, L11 `hayro-jpeg2000`의 `simd` 기능이 D-138 표에 적혔는지 확인.
- 되돌리는 비용: 해당 없음(미작업).


## D-152 M9c 정지 AVIF: 기본 꺼진 기능 `avif`로 둔다(rav1d가 깨진 입력에서 프로세스를 abort, 잠정 채택, 사용자 확인 대상)

- **사실(재현 가능)**: AVIF 파일의 AV1 자료에서 **프레임 머리 한 바이트(`AV1_RGB8_16X8`의 오프셋 14: `0x66` → `0x5A`)만 바꿔도** rav1d 1.1.0의 `dav1d_send_data`(`extern "C"`, `decode.rs:4997`의 `Option::unwrap()`)가 패닉하고, `extern "C"` 경계는 풀 수 없어 **`catch_unwind`가 못 잡은 채 프로세스가 SIGABRT로 죽는다**("panic in a function that cannot unwind"). 변이 퍼징(`avif_random_mutations…`를 AV1 자료까지 흔들었을 때 600건 중 첫 시도에서 발견)이 찾았다. 릴리스 빌드도 같다(`unwrap`은 디버그 전용이 아니다). 재현: `tests_avif.rs`의 `rav1d_aborts_the_process_on_a_one_byte_corruption_of_the_frame_header`(`#[ignore]`, 돌리면 시험 프로세스가 죽는다). 이것은 Never crash 위반이고 우리가 막을 방법이 없다(AV1은 자체 검증 불가능한 비트스트림이라 선검사로 이 경로를 배제할 수 없다).
- 선택지: (a) AVIF를 기능 `avif`(코어)·`avif`(UI 통과) 뒤에 두고 **기본 꺼짐**: 코드·시험·`deny` 예외는 모두 들어 있고 `./verify.sh`의 `avif` 단계가 켠 채로 clippy·test를 돈다. 꺼진 빌드는 AVIF를 알아보고 "지원 안 함(기능 꺼짐)"으로 안내한다. (b) 디코드를 **하위 프로세스**(D-26 방식, 자기 실행 파일을 `--avif-worker`로 다시 실행해 stdin/stdout으로 주고받음)로 격리해 abort를 그 프로세스에서 끝낸다: 정공법이나 UI 크레이트·패키징·시험이 걸려 M9c 범위를 넘는다. (c) 전역 패닉 후크가 "cannot unwind" 패닉을 보면 그 스레드를 영원히 재워 바깥 10초 시한이 결과를 버리게 한다(프로세스는 산다): 전역 후크가 앱 전체의 패닉 처리에 영향을 주고 스레드·rav1d 메모리가 새며 `Busy` 상한에 닿으면 AVIF가 막힌다. (d) AVIF 제외.
- 채택: (a). 켜는 조건(사용자 판단 대기): (b) 격리 구현, 또는 rav1d가 abort 경로를 고친 판(`=` 고정을 올리고 이 시험을 `#[ignore]` 없이 통과시킴). D-119·D-123의 "기능 플래그 구조는 유지" 결정과 이어진다.
- 구현된 것(`--features avif`로 시험 19개 통과·1개 `#[ignore]`): 컨테이너 선검사(`avif_scan.rs`: 상자 중첩은 `meta`·`iprp`·`ipco` 세 단계만, 최상위 ≤ 64·자식 ≤ 64·`iloc` 항목 ≤ 256·범위 ≤ 16·속성 ≤ 128·연결 ≤ 64, 모든 길이 `checked`, 입력 끝까지 닫히지 않는 최상위 상자는 거부(`avif-parse`가 디버그 빌드에서 단언 실패), `ispe` 크기를 `Limits`로, **AV1 항목의 모든 순서 머리**(`AV1Metadata`)의 최대 프레임 크기도 같은 상한으로, 항목 자료가 파일 안인지), `irot`·`imir` → 방향(속성 순서대로 합성), `colr` ICC(상한 초과는 무시)·nclx 전달 함수(PQ·HLG는 선형 장면값 f32로 바꿔 `tonemap`이 SDR로: ST 2084·ARIB STD-B67·BT.2020→BT.709 행렬·기준 흰색 203 니트, `ColorInfo.transfer`에는 원본 값), 알파(`auxC`), 단색, 8·10·12비트. 애니메이션(`avis`)·`grid`는 `UnsupportedFormat` + "animated/grid AVIF is not supported"(D-121). 직접 의존 `avif-parse =2.1.0`을 추가했다(이미 `avif-decode` 전이, 같은 저장소: 순서 머리 해석에만 씀).
- **빌드·nasm 사실**: 이 Mac은 arm64라 순수 Rust로 빌드된다. `cargo check --features avif --target x86_64-pc-windows-msvc`는 **nasm이 없어서 실패한다**(rav1d `build.rs:304` "NASM build failed", 2026-11-30 재확인). 기본 빌드(`--features avif` 없음)는 nasm을 쓰지 않으므로 `./verify.sh --windows`는 nasm 없이 통과한다. README에 한 줄, CI 초안에는 Windows에서 `choco install nasm`을 더했다. `./verify.sh`는 `avif` 단계(clippy·test, 기능 켠 채)를 새로 가졌고 x86_64 CI 러너에서는 nasm이 있어야 한다(`--windows` 확인에는 넣지 않았다).
- deny 예외 3건(`deny.toml`, 크레이트 단위·근거 주석, D-119 그대로): `avif-parse` MPL-2.0(의존성으로만, 고치지 않음), `to_method` CC0-1.0, 권고 `RUSTSEC-2024-0436`(paste). `cargo deny check` 통과(`all-features = true`라 기능이 꺼져도 검사한다).
- 예약 계수(`avif::scratch_bytes`) **실측**(계수 할당기 `GlobalAlloc` 별도 릴리스 크레이트 `target/eval-tmp/mem`, 파일 바이트 제외·결과 버퍼 포함, 최고점 / `plan.transient_bytes`): 8비트 RGB 노이즈 4096×2048(파일 9.5 MB) **0.52**·알파 있는 노이즈 2048×1024 **0.78**·10비트 RGB 노이즈 2048×1024 **0.58**, 256×128 **0.65~0.96**·16×8은 상수(약 150~500 KB)가 지배한다(고정 2 MiB를 더해 덮는다). 계수: 8비트 12 B·10비트 이상 20 B(픽셀당, 순서 머리와 `ispe` 중 큰 쪽) + 파일 사본 2배(avif-parse의 `mdat` 복사 + 주 항목 복사; rav1d 입력 복사는 한 번 더 있으나 0.78의 여유 안) + 2 MiB. **재측정하지 못한 것**: PQ·HLG(f32 출력)의 실제 큰 파일, 12비트, 단색(ravif가 만들지 못함), 앞의 0.78보다 알파 비중이 큰 입력.
- **한계**: rav1d 스레드 수를 크레이트가 정한다(논리 CPU 수, 최대 32, 건마다 새로 만든다). `clap`(자르기)·`grid`·`iovl`·ICC 없는 P3 등 BT.2020 외 원색의 색역 변환·게인맵(Ultra HDR)은 적용하지 않는다. EXIF 항목은 읽지 않는다. 시험 벡터는 `ravif 0.13.0`이 만든 8·10비트 4:4:4 16×8뿐이다(실제 카메라·휴대폰·웹 AVIF는 실기기 M9-04). 시간 폭탄: rav1d 디코드 안에서 취소할 수 없다(작업 스레드의 10초 시한이 버린다).
- 되돌리는 비용: 낮음(기능 켜기 = `--features avif`).

## D-153 M9c SVG(잠정 채택)

- 채택: D-120 그대로 `resvg =0.50.0`(`text`·`system-fonts`·`svgz`·`raster-images`, `memmap-fonts` 끔). 항상 켜짐(`ImageDecoder`를 거치지 않는 자체 경로: `svg.rs`·`svg_scan.rs`).
- 판별: 내용(BOM·`<?xml?>`·주석·DOCTYPE(내부 부분집합 포함) 뒤 첫 요소가 `svg`·`svg:svg`), `.svgz`는 gzip 머리 후 앞 16 KiB를 풀어 같은 검사. 표지가 약해 `guess`의 마지막에 본다. 입력 ≤ 20 MiB(풀린 크기 기준, 초과는 `TooLarge`).
- 래스터 크기: 고유 크기(`width`·`height`·`viewBox`, 단위 px·pt·pc·mm·cm·in·em·ex, %는 viewBox로)를 긴 변 **2048까지 키운 값을 "원본 크기"**로 하고(아이콘 SVG도 선명하게), 8192와 `Limits`로 줄인다. `plan`이 화면 크기(`Level::Screen`)·버퍼 상한으로 다시 줄이고 **그 크기로 직접 그린다**(축소 복사 없음). `Level::Full`은 원본 크기(최대 8192 긴 변)까지. 배경은 투명 RGBA8(미리 곱하지 않은 값으로 되돌림).
- 선검사(`svg_scan.rs`, quick-xml 사건 단위 한 번 훑기): 요소 ≤ 100,000·깊이 ≤ 128(usvg `max_depth`도 같은 값)·루트 `svg`·**크기 선언은 유한·양수·≤ 2²⁰, NaN·음수·0·거대·모르는 단위 거부**(f64)·DOCTYPE 엔티티는 값 ≤ 256 B·`&` 없음(중첩 불가)·≤ 32개·`SYSTEM`·`PUBLIC` 거부·일반 엔티티 참조 총수 ≤ 1000(곱셈 팽창 ≤ 256 KiB)·**`<use>` 팽창**: `id`별 부분 트리 크기 + `use` 그래프로 펼친 요소 수를 메모 계산해 ≤ 1,000,000, 순환 거부(usvg는 `use`를 복사해 펼쳐 깊이만 제한한다).
- **외부 참조 차단(시험이 지킨다)**: `resources_dir` 없음, `<image href>` 문자열 해석기는 항상 `None`(상대 경로·절대 경로·`file://`·`http(s)://` 모두 읽히지 않음), 데이터 URL만 받고 래스터는 `image`의 머리 읽기로 한 변·픽셀 수를 `Limits`에 대조한 뒤에만 넘긴다(resvg는 렌더 때 전체를 푼다: 60,000² 선언 PNG 폭탄 차단), 중첩 SVG 이미지는 거부.
- 글꼴: `<text>`가 있는 첫 SVG에서 `OnceLock`으로 시스템 글꼴을 한 번 불러 공유한다(없는 SVG는 빈 DB).
- **한계(결정 사항)**: 필터·패턴·마스크의 렌더 시간 폭탄은 막지 못한다(`resvg::render`에 취소 지점이 없다). 렌더는 작업 스레드에서만 돌고 바깥 10초 시한이 결과를 버린다. 필터 영역은 resvg가 캔버스로 자른다(`fit_to_rect`, 시험은 반경 1e9 블러·0.0001 패턴이 패닉 없이 끝남을 확인). `probe`(머리 64 KiB)는 요소 수를 몰라 트리 예약을 입력 길이 기준으로 어림한다(머리 길이 × 16 + 4 MiB): 큰 파일은 `decode_inner`의 `plan`이 다시 거부한다.
- 예약 계수 실측(같은 방법, 4.7 MB·45,000 경로·그라디언트·투명도 3000×2000): 최고점 / 계획 **0.65**(트리 약 9배 입력, 계수 16). 재측정하지 못한 것: 텍스트 많은 SVG(시스템 글꼴 로딩 포함).
- 이월: 정보 창의 SVG 크기는 래스터 원본 크기(2048 기준)로 보인다(고유 크기 아님).
- **D-158이 바꾼 것**: SVG는 기본 꺼진 기능 `svg`가 됐고, resvg의 `raster-images`는 꺼졌다(데이터 URL `<image>`는 그려지지 않는다: 위 "데이터 URL만 받고…" 줄은 폐기), 선검사가 참조 사슬·레이어·필터·CSS를 더 본다.
- **정정(D-175·D-176)**: 위 "필터 영역은 resvg가 캔버스로 자른다"는 기울인 변환 아래에서 사실이 아니었다(247바이트 문서가 8.6 TB를 요청해 프로세스가 abort). resvg는 변환의 회전·기울임 부분으로 되돌린 공간에서 경계 상자를 캔버스 5×5배로 자르므로 전단이 클수록 넓어진다. 선검사가 이제 막는다(D-175).
- 되돌리는 비용: 낮음.

## D-154 M9c UGOIRA(잠정 채택)

- 구조: ZIP 한 개가 애니메이션 한 장이다. `animation/ugoira.rs`가 `AnimFormat::Ugoira`와 프레임 원본(`FrameSource`: ZIP에서 프레임을 하나씩 꺼내 JPEG·PNG 정지 경로 `decode_still`로 푼다)을 더하고 기존 `AnimationHandle`·`Streamer`·상한(프레임 10,000·캔버스 64 MP·지연 보정)을 그대로 쓴다. `Format::Ugoira`는 ZIP 머리(`PK\x03\x04`)로 판별하고 UGOIRA인지는 중앙 디렉터리(파일 끝)로 `scan`이 가른다(아니면 이전과 같은 `UnsupportedFormat`).
- 압축 목록: `ArchiveCollection::open`이 ZIP에서 `is_ugoira_file`(목차 + `animation.json` ≤ 1 MiB만 읽음)이 참이면 **항목 하나(ZIP 파일 자체, `SourceId::File`)**를 돌려준다. 없으면 평소처럼 쪽 목록. JSON이 깨졌거나 쓸 프레임이 둘 미만이면 UGOIRA가 아니다(쪽 목록).
- 규칙: `animation.json`의 `frames[].file`(Pixiv 형식 객체 또는 맨 배열)·`delay`(ms, 0~60,000으로 자르고 `fix_delay`; 없으면 100 ms). JSON은 기존 `meta::json`(serde_json 없음: 깊이 64·노드 20만). `file`은 ZIP 안 이름으로만 찾는다: `..`·절대 경로·드라이브·NUL·`\` 시작 이름(`is_unsafe_name`), jpg·jpeg·png 아닌 확장자, ZIP에 없는 이름은 **건너뛴다**. 프레임 항목 ≤ 64 MiB·16 MiB 초과는 압축률 1:200 이하·실제 읽은 바이트 확인(압축 폭탄은 `ArchiveBomb`). 내용은 JPEG·PNG여야 하고 크기가 캔버스(0번 프레임)와 같아야 한다(다르면 그 프레임에서 `Corrupt`). 프레임이 ZIP이면 정지 경로가 거부한다(재귀 없음).
- 한계: 압축 ZIP 바이트 전체를 메모리에 쥔다(`decode_animated`의 한 장 상한 안). 실제 pixiv 파일은 실기기 M9-05.
- 되돌리는 비용: 낮음.

## D-155 M9c RAW(TIFF 계열): 내장 JPEG 미리보기(잠정 채택)

- 구조: `Format::Raw`. IFD를 훑어(`raw.rs`) 표준 태그만으로 JPEG 구간을 찾고 기존 JPEG 경로(`decode_inner`: 가드·상한·ICC 그대로)로 푼다. 외부 크레이트 없음. 판별은 내용: CR2 표지, ORF(`IIRO`·`IIRS`)·RW2(`II`+0x55) 머리, IFD0의 `DNGVersion`, 또는 제작사(`Make`: NIKON·SONY·PENTAX·RICOH·OLYMPUS·OM DIGITAL·LEICA·PANASONIC·FUJIFILM·SAMSUNG·CANON·HASSELBLAD·PHASE ONE·MINOLTA) + `SubIFDs`. 그냥 TIFF는 `Tiff`로 남는다.
- 상한: IFD 방문 ≤ 32·`SubIFDs` 깊이 ≤ 3·값 ≤ 16·IFD당 항목 ≤ 512·같은 오프셋 한 번만(순환 거부)·값·오프셋·길이 `checked`. 후보 = `JPEGInterchangeFormat`+길이, 또는 `StripOffsets`·`StripByteCounts`가 하나씩이고 `Compression` 6·7. 구간은 입력 안·`FF D8 FF`·첫 SOF가 0·1·2(**무손실 SOF3인 RAW 자료와 다른 컨테이너(RAW 재귀)는 거른다**). 가장 긴 것을 고른다. 방향은 IFD0 `Orientation`(1~8)이 있으면 JPEG 자신의 방향을 이긴다.
- **MakerNote 미리보기는 보지 않는다**(제작사 비공개 구조). 그래서 ORF(올림푸스 큰 미리보기는 MakerNote)·RW2(`JpgFromRaw` 0x002E는 파나소닉 전용 태그)는 표준 태그의 작은 썸네일만 얻거나 "미리보기 없음"(`UnsupportedFormat`)이다. DNG 1.7 JXL 미리보기는 이월(`jxl.rs` 경로 재사용 가능하나 시험 벡터 없음).
- `probe`: 미리보기가 머리(64 KiB) 밖이면 `Corrupt`라 서비스가 전체를 읽고 다시 본다(그동안 크기 조회는 비어 있다). 정보 창: 메타는 TIFF와 같은 EXIF 파서를 쓴다(IFD0의 EXIF).
- 되돌리는 비용: 낮음.

## D-156 M9c RAW(비TIFF 3종: RAF·CR3·CRW)(잠정 채택, 실제 파일 미검증)

- `raw_other.rs`: **RAF**(`FUJIFILMCCD-RAW ` + 머리 84·88바이트의 큰 엔디언 JPEG 위치·길이), **CR3**(`ftyp` 주 브랜드 `crx `; 최상위·`moov`·`uuid`(앞 16 또는 24바이트 뒤) 안 상자를 깊이 3·256개까지 훑어 `PRVW`·`THMB`, 내용 앞 64바이트 안의 JPEG 시작 표지부터 상자 끝), **CRW**(CIFF: `II` + 힙 위치 + `HEAPCCDR`, 힙 끝 4바이트의 레코드 표, 레코드 `0x2005`·`0x2007`·`0x2008`, 하위 디렉터리 `0x2800`·`0x3000` 깊이 3, 표당 ≤ 256). 구간 검사는 TIFF 계열과 같은 `accept`(입력 안·baseline JPEG).
- **불확실성(사실대로)**: 이 세 형식의 구조는 공개된 제3자 문서(exiftool 태그표·LibRaw 문서)에서 읽은 기억에 기대 클린룸으로 작성했고 **실제 카메라 파일로 확인하지 못했다**. 시험 파일은 우리가 같은 이해로 조립한 합성이라 이해가 틀렸으면 시험은 통과해도 실제 파일은 안 열린다(CR3의 `uuid` 안 머리 길이, CRW 레코드 종류 비트, RAF 오프셋). 그래서 안전하게 실패하도록 짰다: 구간이 JPEG이 아니면 `UnsupportedFormat`. 실기기 M9-04.
- 되돌리는 비용: 낮음.

## D-157 M9c 연결·이월 요약(잠정 채택)

- (D-158 갱신: `avif`는 기능 `avif`, `svg`·`svgz`는 기능 `svg`가 켜졌을 때만 목록에 든다: 기본 빌드 42개, 둘 다 켜면 45개.) `IMAGE_EXTENSIONS` 30 → 45개: `avif`·`svg`·`svgz`·`cr2`·`nef`·`nrw`·`arw`·`sr2`·`orf`·`rw2`·`pef`·`dng`·`cr3`·`raf`·`crw`(`heic`·`heif`는 넣지 않았다: M10). `group.rs`의 `RAW_EXTENSIONS`(RAW+JPG 묶기)는 그대로다: RAW가 이제 이미지로도 보이지만 묶기 규칙은 확장자 표를 따로 쓴다.
- `Format` 열거에 `Avif`·`Svg`·`Ugoira`·`Raw`, `MetaFormat`에 같은 칸(이름 AVIF·SVG·UGOIRA·RAW). `Format` match에 `_ =>`는 없다(컴파일러가 빠진 칸을 알린다).
- 공용 헬퍼: `precheck::size_within`(J2K의 `size_ok`도 이것을 부른다)·`bmff::box_head`·`bytes.rs`(`le16`·`le32`의 `jxr` 기능 제한을 풀었다)·`sniff::brands`·`tests_m9b2`의 `assert_no_panic` 등.
- 이월: AVIF 기본 켜기(D-152), DNG JXL 미리보기, ORF·RW2·SR2의 MakerNote 큰 미리보기, 실제 카메라·pixiv·휴대폰 파일 검증(M9-04~06), SVG 고유 크기 표시와 큰 텍스트 SVG 실측, 애니메이션·grid AVIF(D-121), 이름·정보 창의 SVG·RAW 문구 다듬기.
- 되돌리는 비용: 낮음.

## D-158 M9c 수정 2회차: SVG를 기본 꺼진 기능 `svg`로, 값싼 선검사 방어는 모두 구현(잠정 채택, 사용자 판단 대기)

- **방침**: resvg는 렌더를 **취소할 수 없고**(시간 폭탄은 스레드와 메모리를 쥔 채 남는다) 선검사만으로 모든 폭탄을 열거할 수 없다. 그래서 SVG는 AVIF(D-152)와 같게 기능 `svg`(코어·UI 크레이트, 기본 꺼짐) 뒤에 둔다. 기능이 꺼지면 `resvg`는 의존 그래프에 없고(`cargo tree`), `IMAGE_EXTENSIONS`에 `svg`·`svgz`가 없고, SVG 파일을 열면 `ErrorKind::FeatureOff`("이 빌드에서는 지원하지 않는 형식" / "Format not supported in this build")로 끝난다(판별 `svg_sniff.rs`는 기능과 무관). AVIF도 같은 `FeatureOff`로 바꿨고 `avif`는 기능이 켜졌을 때만 확장자 목록에 든다. `verify.sh`의 `avif` 단계는 `--features avif,svg`로 clippy·test를 돈다.
- **켜는 조건(사용자 판단 대기)**: 렌더를 하위 프로세스로 격리(D-26 방식)하거나 resvg에 취소 지점이 생길 때. 그 전에는 켠 빌드를 사용자에게 내보내지 않는다.
- 선검사(`svg_scan.rs`, 모두 반복·비재귀, 시험 `tests_svg.rs`):
  - **참조 그래프(C1)**: 모든 속성·`<style>`의 `url(#id)`·`href="#id"`를 "가장 가까운 `id` 조상 → 대상" 간선(무게 1)으로, `id` 요소의 구조상 자식은 무게 0으로 모아 최장 사슬 ≤ 32·펼친 참조 수 ≤ 1,000,000을 메모 DFS로 잰다(순환은 되돌아오는 간선을 무시: usvg도 순환을 끊는다). 마스크·클립·패턴·`feImage` 필터 사슬 40개·7,000개가 `TooLarge`(보고서 재현: 7,000 마스크 = 스택 오버플로), 마스크가 앞 마스크를 두 번 참조하는 25단(2^25)도 `TooLarge`. 참조 간선 총수 ≤ 200,000. 한계: CSS 규칙(클래스 선택자)으로 거는 참조·레이어는 간선에 닿지 않는다(`<style>` 안의 `url(#id)`는 그 `<style>`의 `id` 조상에 귀속).
  - **레이어 메모리(평가 H1)**: `opacity`≠1·`mask`·`filter`·`clip-path`·`mix-blend-mode`·`isolation`(`style` 속성 안 포함) 요소의 **중첩 깊이 + 참조 사슬 깊이**를 레이어 수 어림으로 하고(resvg는 레이어마다 캔버스 크기 픽스맵을 만들되 동시에 사는 것은 중첩 경로뿐이다), (레이어 + 1) × 캔버스 바이트 ≤ 256 MiB가 되도록 **래스터를 줄인다**(내림). 8겹 `opacity` 8192² 280바이트 문서는 2730×2730(예전 8192² × 9장 ≈ 2.2 GB)이고 시험이 곱의 상한과 "평평한 문서는 그대로 8192"를 지킨다. `scratch_bytes`에 레이어 × 캔버스를 더한다. **RSS는 직접 재지 않았다**(산술 상한만 시험). D-153의 예약 계수 0.65는 평평한 문서만 잰 값이라 레이어 항이 따로 붙는다. 어림은 중첩 깊이 기준이라 `use`가 같은 레이어 그룹을 겹쳐 펼치는 경우·CSS 클래스 레이어는 못 센다.
  - **필터·CSS(평가 H2·보안 H2)**: 필터 프리미티브(`fe*`) ≤ 512·`filter`를 거는 요소 ≤ 512·`stdDeviation` ≤ 256(NaN은 무한대로 취급해 거부)·`feMorphology` `radius` ≤ 64·`numOctaves` ≤ 8(크레이트가 클램프하지 않아 초과는 거부)·`<style>` 총 ≤ 256 KiB·(규칙 수 × 요소 수) ≤ 1,000,000(usvg의 CSS 맞춤은 이차 시간: 2,000 × 2,000이 `TooLarge`). 임계값은 보고서 실측(요소당 약 9 ms)에서 정했고 상한 안에서도 시간은 수 초까지 갈 수 있다.
  - **남는 시간 폭탄(사실)**: 필터 **영역 크기**는 세지 않는다(캔버스 전체 영역 블러 512개 ≈ 4.6초 @512 화면, 예전 측정 환산), 큰 `Level::Full`에서는 더 걸린다. 렌더 취소가 없어 시한(10초) 뒤 작업자는 끝날 때까지 스레드·CPU·예약을 쥔다: **스레드 누수 최대치 = `max_stuck`(2) + 1개 작업자**, 그 뒤 새 요청은 `Busy`. 선검사 통과 문서의 메모리는 레이어 어림 + `TREE_FACTOR`(16)·입력 길이 기준이다. 시스템 글꼴 로딩(첫 `<text>` SVG에서 약 400~500 MiB·1.6~2 s, 프로세스 수명)은 이번에도 해결하지 못했다(평가 M1): 기능이 꺼져 있어 기본 빌드에는 없다.
- **H3 데이터 URL 래스터**: resvg의 `raster-images`를 끄고(`Cargo.toml`) 우리 해석기는 데이터 URL·문자열 모두 `None`이다. `<image>`는 그려지지 않고 문서의 나머지는 그려진다. JPEG 16384²·PNG iCCP 폭탄·WebP·`use` 100번 반복 재디코드 경로가 사라진다(시험: 데이터 URL 이미지 자리가 투명하고 옆 도형은 그려짐·60,000² 선언 PNG·중첩 SVG). `raster_within`·`DATA_IMAGE_MAX`는 지웠다.
- **보안 M1(`use` 팽창 우회)**: 접두사 없는 `href` 우선(`xlink:href`와 함께 있을 때)·앞뒤 공백 자르기·`id`는 문서 순서 첫 요소(열 때 기록)·`use` 펼침에 자식 `id` 요소 안의 `use`까지 합산(`extra`). 세 우회 모양과 대조가 시험에 있다. **L(`em`·`ex`)**: 단위 분리를 지수 `e`(뒤에 숫자·부호)와 구분해 고쳤다(`5em`·`4ex`·`1e1`이 시험).
- **보안 M3(예약이 머리 64 KiB 기준)**: 고치지 않았다(사실 기록). `probe`(머리)는 요소·레이어 수를 몰라 예약이 `4 MiB + 16 × 읽은 길이`이고, 디코드의 `plan`(전체)만 레이어 몫을 더한다. 서비스가 머리 `probe`로 먼저 예약하므로 큰 SVG의 실제 사용이 예약보다 클 수 있다. 근본 해결은 `probe`가 파일 길이를 받는 것(서비스 계약 변경)이거나 SVG를 하위 프로세스로 격리하는 것.
- **정정(D-175·D-176)**: (1) "선검사 통과 문서의 메모리는 레이어 어림 + `TREE_FACTOR`·입력 길이 기준"은 사실이 아니었다: 필터 프리미티브 결과는 캔버스(영역) 한 장씩 필터가 끝날 때까지 예약 밖에 쌓였다(30 KB 문서가 8 GB). D-175가 (프리미티브 + 1) × 영역 배수를 레이어 어림에 넣었다. (2) "상한 안에서도 시간은 수 초까지"는 실측과 달랐다: 상한 안에서도 30초를 넘는 문서가 있다(D-176). (3) **켠 빌드는 선검사를 모두 통과해도 시간·메모리 폭탄이 남을 수 있고, 거기서 프로세스 abort가 가능한 입력이 알려져 있었다**(D-175의 N1 문서). 켜는 조건(하위 프로세스 격리)은 유지.
- 되돌리는 비용: 낮음(기능 한 줄).

## D-159 M9c 수정 2회차: CRW 레코드 훑기 예산(잠정 채택)

- `raw_other.rs::records`: 하위 디렉터리는 **부모 범위 안에 엄격히**(`rlen < len`, 끝이 부모 끝 이하) 들어갈 때만 따라가고(자기·부모를 가리키는 순환 거부), 이미 훑은 `(힙 시작, 길이)`는 건너뛰며, 표 ≤ 64개·방문한 레코드 총수 ≤ 1,024(CR3의 상자 예산과 같은 구조), 깊이 ≤ 3. 후보는 가장 긴 하나만 쥔다(`found` 벡터 → `best`): 후보 수에 비례한 메모리 증폭이 없다. 시험은 벽시계가 아니라 방문 카운터(`crw_visits`)로 단언한다: 2.6 KB 자기 참조(레코드 256개)는 256 이하(예전 최대 256^4), 중첩·혼합 변형도 1,024 이하. 실제 CRW 파일은 여전히 미검증(D-156).
- 되돌리는 비용: 낮음.

## D-160 M9c 수정 2회차: UGOIRA ZIP 중앙 디렉터리 선검사·CI nasm 고정·못 한 것(잠정 채택)

- **ZIP 선검사(보안 M2 일부)**: `ugoira.rs::directory_ok`가 `ZipArchive::new` 전에 파일 끝 64 KiB에서 EOCD(필요하면 ZIP64 로케이터·레코드 56바이트)의 항목 수 ≤ 100,000·중앙 디렉터리 크기 ≤ 16 MiB를 직접 읽어 거른다(`open_zip`·`is_ugoira_file` 둘 다). 구조를 읽지 못하면 UGOIRA가 아니다. 시험: ZIP64로 500,000항목·64 MiB 디렉터리를 주장하는 가짜 ZIP이 거부되고 정상 ZIP은 통과, 모든 접두 잘림이 패닉 없음.
- **고치지 못한 것(이월)**: (1) `guess`가 모든 `PK\x03\x04`를 `Format::Ugoira`로 보는 것: 머리(64 KiB)만으로는 UGOIRA인지 알 수 없어(중앙 디렉터리는 끝에 있다) 바꾸면 서비스의 머리 `probe` 순서를 건드린다. 위 선검사로 메모리 위험은 막혔고 비UGOIRA ZIP은 `UnsupportedFormat`으로 끝난다. (2) `ugoira_info`·`scan_ugoira`가 0번 프레임 항목 전체(≤ 64 MiB)를 풀어 크기만 얻는 것(예약 밖 64 MiB): 앞 64 KiB만 읽어 `into_dimensions`하도록 바꾸는 일이 남았다. (3) `is_ugoira_file`이 `ReadCtx`를 안 거치는 것(L2·L3).
- **CI nasm(보안 M4)**: `choco install nasm --version=2.16.03`으로 고정하고 설치 뒤 `nasm -v`를 찍는다. 이 환경에서는 그 버전이 Chocolatey에 있는지·패키지 해시를 확인하지 못했다(Windows CI에서 처음 돌 때 확인). 해시 고정은 못 했다(패키지가 설치 파일 해시를 검사한다는 점에 기댄다). `avif` 단계는 기본 꺼짐 기능이라 배포물에는 영향이 없다.
- 되돌리는 비용: 낮음.

## D-161 M9c 수정 3회차: SVG 선검사 재귀·간선 귀속, AVIF 다중 extent 거부, 이월(잠정 채택)
- **H1 `style` 속성 재귀**: `Attrs::note`가 `style` 값 안의 `style` 키를 되부르지 않는다(깊이 최대 2). `style="style:style:…"` 한 속성이 입력 길이만큼 재귀해 스택이 넘쳐 프로세스가 abort되던 문제. 시험: 5만·50만 번 반복 문서가 멈춤·크래시 없이 끝남(고치기 전에는 SIGABRT로 시험 프로세스가 죽음을 확인).
- **H2 참조 간선 귀속**: 자기 `id`를 처음 가진 요소의 `url(#…)`·`href` 참조와 `use`는 그 요소의 `id`에서 출발하는 간선이다(예전에는 바깥 조상에 붙어 평평한 사슬이 끊겼다). 중복 `id`는 usvg가 첫 요소만 쓰므로 조상 귀속 그대로. 시험: 평평한 `mask`·`clipPath`·`pattern href`·`filter`·`use` 40·7,000겹이 `TooLarge`, 4겹은 통과. 참조 그래프(`adj`)와 `use` 표(`uses`)는 `BTreeMap`이라 순환 문서의 판정이 실행마다 같다(LOW 9의 순회 순서).
- **H3 AVIF extent·알파 항목**: 주 항목과 알파 보조 항목(`auxC` 알파, 여럿이면 모두)이 **여러 extent**로 쪼개져 있으면 `UnsupportedFormat`으로 거부한다(`avif-parse`가 이어 붙여 디코더에 주므로 첫 extent만 검사하면 둘째의 순서 머리를 놓친다. 이어 붙여 검사하는 쪽은 최대 파일 크기만큼 복사해야 해 단순한 거부를 택했다. 실제 인코더 출력은 extent 하나다). 알파 항목에도 같은 순서 머리 선검사를 하고, 예약(`seq_max`)은 주·알파 중 큰 쪽을 쓴다. 시험: 둘째 extent에 큰 순서 머리 → `UnsupportedFormat`, 알파 항목에 큰 순서 머리 → `TooLarge`, 작은 알파는 통과(시험 생성기 `AvifSpec`에 `second_extent`·`alpha` 추가).
- **M5**: `raw::Tiff::numbers`는 값 칸 인라인 여부를 선언된 `count`로 가른다(읽는 개수만 `cap`). 시험: SHORT 3개(오프셋에 있음)의 방향 항목을 `cap` 1로 읽을 때 오프셋 쪽 값을 읽음.
- **쉬운 것**: `raw_info`/`feature_off` 문서 주석 제자리, `group.rs`의 `RAW_EXTENSIONS` 삭제(구성원 판정은 `IMAGE_EXTENSIONS` 한 목록: 이로써 `nrw`·`sr2`·`pef`·`crw`도 RAW+JPG 묶기 대상이다. D-158 갱신 줄의 "묶기 규칙은 따로 쓴다"는 이 결정으로 대체), 낡은 모듈 주석 수정, `ugoira::open`을 `catch_unwind` 안으로(`open_frames`).
- **이월(고치지 않음)**: M1 ugoira 상수·읽기 검사 복제, M2 `svg::text_of` 복사, M3 AVIF 변환 루프 단형화, M4 다중 훑기(AVIF 3회·UGOIRA `plan`·`guess`의 `is_raw` 2회), M6 긴 함수(`open`·`info_of`·`decode_inner`·`reference_graph`) 분할, 시험 폴링(`wait_frame`), LOW 3·5·6·7·8·10·11과 `#[ignore]` abort 시험의 별도 게이트. 사유: 동작·안전에 영향이 없고 변경 범위가 커 이번 수정 3회차의 H1~H3 회귀 위험을 키운다.
- 되돌리는 비용: 낮음.

## D-170 M9b 재평가 수정: 애니메이션 JXL 회귀, JXR 반정밀·회색 부동소수, PSD 투명도, JXL 노이즈 예약(잠정 채택)

재평가(PASS 7.28, `_workspace/gan/M9b/feedback-004.md`)가 외부 도구 파일로 찾은 결함을 고쳤다. 시험을 먼저 쓰고 실패(RED)를 본 뒤 고쳤다.

- **H1 애니메이션 JXL 오거부(회귀)**: D-146·D-147을 정정했다(위 각 절). `check_frames`가 첫 키프레임이 있으면 그 색인까지만 한도·스플라인을 본다. 시험: 애니메이션 머리 + 키프레임 1·32·33·40·100개 → 모두 열림(컨테이너·머리 `probe` 포함), 사슬 1만·40개는 여전히 거부, 나중 프레임의 스플라인은 열림·첫 키프레임의 스플라인은 `UnsupportedFormat`. 시험용 애니메이션 머리는 `jxl_with_orientation`의 비트 재조립에 애니메이션 칸을 넣는 `jxl_with_fields`로, 키프레임은 프레임 쓰개의 `Fk::Key`(지속 시간 칸 + 참조 저장 칸)로 만든다.
- **M2 JXR 반정밀·회색 부동소수**: D-141을 정정했다(위). 반정밀은 `F16` 비트 → `half_to_f32`(비정규·무한·NaN 포함) → 톤 매핑, 회색 부동소수는 `Luma`(+알파) → R=G=B 복제 RGB(A) f32. 인코더가 회색+알파 부동소수를 못 만들어 그 복제는 함수 단위 시험이다. 예약: 기존 "16비트·f32 출력은 원본 1배 임시 버퍼" 안에 든다(임시 버퍼는 출력보다 작다). 시험 파일은 `jxr` 인코더가 만든 half RGB·RGBA·회색, f32 회색(무손실이라 비트 일치로 IEEE binary16 해석이 맞음을 확인). **실제 Windows HDR 캡처(.jxr)는 아직 열어 보지 못했다**: `docs/checklists/device-checklist.md` M9-03에 적었다. Y 전용 부표본 RGB를 `UnsupportedFormat`으로 분류하는 것은 **못 했다**: 크레이트가 파싱 단계(`JxrView::parse`)에서 Annex-A 구성 수 불일치를 `InvalidSyntax`로 돌려줘 진짜 손상과 가를 신호가 없다(회색 파일의 GUID·출력 색 필드를 RGB로 고친 합성 파일로 같은 오류를 확인). D-140의 한계 목록에 적었다.
- **M1 PSD 투명도**: 실제 Photoshop·GIMP·psd-tools 표본 파일 11개(psd-tools 저장소 `tests/psd_files`, MIT, 아래)의 리소스를 읽어 정했다.
  - 확인한 사실: Photoshop의 투명도 병합 이미지는 알파 식별자(1053) = (0), 표시 정보(1077) 종류 1, 알파 이름 "Transparency"(1006), 레이어 수 음수이고 버전 정보(1057)의 만든 프로그램이 "Adobe Photoshop…"이다(5개). 색은 흰색에 합성돼 있다: 32비트 `transparentbg.psd`는 검정 레이어가 알파 a에서 c = 1 − a, 완전 투명은 1.0(흰색)이다(최소 c − (1 − a) = −3e-8). GIMP 파일(`transparentbg-gimp.psd`)은 1053·1057이 없고 매트도 없다. psd-tools가 저장한 파일은 1057의 만든 프로그램이 "psd-tools …"다. 별색은 1077의 종류 2(`cmyk-spot.psd`: 1053 없음·레이어 0·1077 종류 2 셋), 저장한 알파+별색(`cmyk-alpha-spot.psd`)은 1053 = (3, 2)로 0이 없다. 명세 쪽 근거는 "레이어 수가 음수면 첫 알파가 병합 결과의 투명도"뿐이고 **흰 매트는 공개 명세에 없는 Photoshop의 동작**이다(관찰 근거: 위 표본).
  - (a) 매트 제거: `c' = clamp((c − (max − a)) · max / a)`(a = 0이면 0, 8·16비트는 정수 반올림, 32비트는 부동소수·음수와 NaN은 0·위는 자르지 않음). **적용 조건 = 알파를 쓰고, 첫 알파 ID가 0이며, 만든 프로그램이 "Adobe Photoshop"으로 시작할 때만.** 구분 못 하는 파일을 망치지 않는 선택이다: 선언 없는 파일(GIMP·psd-tools·기타)은 값을 그대로 둔다. 한계: Photoshop을 흉내 내 1053·1057을 똑같이 쓰는 다른 프로그램은 같은 처리를 받고(매트 여부를 알 수 없다), 1057이 없는 아주 오래된 Photoshop 파일은 매트가 남는다(예전과 같다).
  - (b) 알파 오인: 첫 여분 채널이 투명도인가를 1) 1053이 있으면 첫 ID == 0 2) 레이어 수 음수면 알파·양수면 아님 3) 레이어 정보가 비면 알파(단 1077의 첫 여분 채널이 별색(종류 2)이면 아님, 식별 정보가 없는 평면 RGBA는 예전처럼 알파) 순으로 정한다. `cmyk-spot.psd`·`cmyk-alpha-spot.psd`는 이제 불투명(평균 알파 255)이고 실제 Photoshop 투명도 파일은 `background-red-opacity-80.psd` (255, 0, 0, 204)(psd-tools 값과 같다)·`opacity-fill.psd` (255, 0, 0, 115)·`transparentbg.psd` (0, 0, 0, a)·`transparentbg-gimp.psd` 변화 없음으로 확인했다. **한계**: 투명도 ID 0이 첫 여분 채널이 아닌 파일(별색·알파가 앞에 있는 경우)은 불투명으로 열린다(앞 채널을 건너 읽는 구조가 필요: ZIP 스트림은 건너뛸 수 없다). 1053이 있는데 짧으면(4바이트 미만) 레이어 규칙으로 넘어간다.
  - 시험: 매트 흰색 합성 화소(알파 204·0·255·128)의 기대값, 16비트·32비트, 선언이 없거나 프로그램이 다르거나 ID가 0이 아니면 그대로, 별색·저장 채널 + 레이어 0 → 불투명, 짧은·거대 선언 리소스에서 패닉 없음. 평가 표본 파일은 저장소에 두지 않았다(다운로드해 `target/eval-tmp/`에서만 확인, 임시 시험은 지움).
- **M3 JXL 노이즈 예약**: D-149 표에 행을 더했다(+8 B/px, 첫 프레임 머리의 `flags.noise()`를 `ImageHeader` → ICC → 바이트 맞춤 → `FrameHeader::parse` 순서로 읽는다). 시험은 노이즈 비트만 켠 프레임 머리로 정확히 `8 × 화소` 증가를 확인한다. 다시 재지는 못했다(위).
- **새 직접 의존 없음**: `jxl_oxide::FrameHeader`·`jxl_color::icc::read_icc`는 이미 있는 의존이다.
- 되돌리는 비용: 낮음.

## D-175 M9c 재평가 004 수정: `style` 선언 수·기울인 변환 아래 필터·필터 결과 메모리·CSS 필터·`imir` 축(잠정 채택)

> **D-177이 N1·N2·N4의 선검사 방식(글자 휴리스틱: 조건수 4·CSS 선언 문자열 찾기·영역 배수 어림)을 대체했다**(트리로 계산). N3(`style` 선언 수)·N5(`imir`)와 "고치지 못한 것"은 그대로다. 아래 본문은 당시 기록이다.

재평가 004(`_workspace/gan/M9c/feedback-004.md`, 6.80 FAIL)의 N1~N5 수정. 시험은 `decode/tests_svg2.rs`(기능 `svg`)와 `tests_avif.rs`. 모두 **선검사가 `Err`를 돌려주는지**로 단언한다(abort 입력은 렌더까지 가면 시험 프로세스가 죽는다).
- **N3 `style` 속성 선언 수**: 요소당 선언(`;` 수 + 1) ≤ 256, 문서 전체 `style` 속성 바이트 ≤ 8 MiB(요소당 상한이 있어 선형이므로 요소마다 `style`을 단 Inkscape식 문서를 허용하는 값: 보고서의 256 KiB 안은 정상 문서를 거부한다). 넘으면 `TooLarge`. 선언을 하나씩 읽기 전에 센다. 시험: 4만 선언(`opacity:1;`·`x:y;`·`style:style;`·`fill:red;`)이 선검사에서 거부(5초 안), 255개 통과·300개 거부, 요소 5,000개 × 200선언(약 9 MB)은 거부.
- **N5 AVIF `imir`**: `mode` 0 → `FlipV`(상하), 1 → `FlipH`(좌우). 근거: 평가가 libavif 1.4.2(`avifenc --imir 0` → "top-to-bottom", Pillow EXIF 4)·ffmpeg 9.1(실제로 그린 화소 차이 7,392 대 좌우 443,924)과 대조했다. HEIF 1판 문구("vertical axis")와 그 뒤 개정판의 차이이고 구현들은 개정판을 따른다. **이 환경에서 우리가 다시 대조하지는 않았다**(평가의 값을 시험 기대값으로 옮겼다). `irot`+`imir`는 속성 순서대로 합성하고(기존) 기준값이 맞는다: irot 1 + imir 0 = EXIF 5(Transpose), irot 1 + imir 1 = EXIF 7(Transverse). 시험 기대값 수정: `tests_avif.rs`의 `irot_and_imir_become_the_exif_orientation_in_property_order`. D-152의 "`imir` → 방향" 서술에서 "0 = 세로축 기준(좌우)"였던 해석을 대체한다.
- **N1 기울인 변환 아래 필터**: 원인은 resvg `render_group`이 필터 레이어를 변환의 회전·기울임 부분(`rest`: 열을 단위 길이로 맞춘 선형 변환)으로 되돌린 공간에서 만들고 캔버스 5×5배 상자를 `rest`의 역변환으로 넓히는 것이다(전단 `t`면 `(1+t)·√(1+t²)`배). 선검사: 조상에서 곱해 내려가는 선형 부분의 조건수(`|열1|·|열2| / |행렬식|`, 직교면 1, `skewX(30)` 1.15, `skewX(75)` 3.9, `scale(1 50) rotate(45)` 25)가 요소 하나라도 **4**를 넘고 문서에 필터(`<filter`·`filter` 속성·CSS 선언)가 있으면 `TooLarge`. `transform` 속성·`style` 속성·**`<style>` 규칙의 `transform` 선언**(문법 퍼징이 찾았다: `.a{transform:skewY(89.9)}` + 필터)을 모두 읽고, 변환 문법은 `svgtypes` 대신 직접 읽는다(새 의존성 없음; 못 읽는 호출은 건너뛰어 usvg보다 더 많이 센다). 필터가 없는 가파른 기울임·`rotate(45)`·`skewX(30)`·`skewX(-30)`·`matrix(1 0 .5 1 0 0)`·`rotate(45) skewX(30)` 필터 문서는 그대로 그려진다(시험). **한계**: `use` 여러 겹의 변환 곱(각각은 4 미만)은 세지 못한다, `rotate`가 경계 상자를 최대 2배로 넓히는 것은 세지 않는다.
- **N2 필터 결과 메모리**: 필터 하나의 프리미티브(`fe*`와 `filter` 값의 함수 호출) ≤ 64(전체 ≤ 512는 그대로)로 하고, 필터가 더하는 레이어 수를 `SvgScan.layers`에 넣는다: `((프리미티브 + 1) × 영역 배수 × 기울임 배수) - 1`(`filter_layers`). 영역 배수 = `<filter>`의 `width`·`height`가 캔버스(`userSpaceOnUse`, `viewBox` 단위)·경계 상자(기본, 캔버스만 하다고 가정)의 몇 배 넓이인지(기본 120% × 120% = 1.44, 상한 25 = resvg의 5×5), 기울임 배수는 위 `(1+t)·√(1+t²)`. 그러면 기존 규칙((레이어 + 1) × 캔버스 ≤ 256 MiB)이 래스터를 줄인다. **실측(`/usr/bin/time -l`, 시험 바이너리 직접, 기준 약 25 MB)**: 프리미티브 60개·영역 = 캔버스·8192² 선언 → 1032², RSS 276 MB(예산 256 MiB + 바탕 약 25 MB); 영역 10,000배(캔버스 밖)·프리미티브 5·60개 → 664²·209², 106 MB 안; `skewX(75)`·프리미티브 30(영역 캔버스·10,000배) → 343²·68², 80 MB 안; 평범한 5개 체인(영역 = 캔버스) → 2048², 127 MB. (고치기 전 같은 문서: 영역이 캔버스보다 크면 프리미티브 5개로 0.9~1.9 GB.) 시험: 500개 `feFlood result` 문서 `TooLarge`, 60개·영역 캔버스/10,000배가 래스터 축소로 예산 안, 5개 체인은 2048 그대로, 기울인 문서는 레이어 수가 늘고 예산 안. **한계**: 경계 상자가 캔버스보다 큰 요소(기본 영역)는 못 센다(최대 25배), 필터 결과 수는 문서의 가장 큰 필터 기준이라 여러 필터가 겹쳐 사는 경우(중첩 필터 그룹)는 레이어 중첩 항으로만 센다.
- **N4 CSS로 거는 필터·함수·체인**: `<style>`과 `style` 속성·`filter` 속성의 필터 함수(`blur()`·`drop-shadow()`)는 반경(수치, 지수 표기·단위 접미사 포함) ≤ 256(`stdDeviation`과 같은 상한)과 호출 수(프리미티브로 센다: 한 필터 ≤ 64, 전체 ≤ 512)를 속성 필터와 같게 검사한다. 규칙(`<style>`)의 `filter` 선언이 하나라도 있으면 선택자를 해석하지 않으므로 **모든 요소를 필터 후보**로 보아 (필터 속성 수 + 요소 수) ≤ 512를 요구한다(클래스 하나에 걸린 필터가 요소 500개에 닿는 우회를 막는다. 대신 큰 문서의 CSS 필터는 거부된다). `feConvolveMatrix` `order` ≤ 7(보고서의 255). 시험: `rect{filter:blur(100000px)}`·`1e5px`·`9999`, 속성·`style` 속성의 `blur(100000px)`·`drop-shadow(… 1e5px …)`, 500개 요소 × 2단 함수, 함수 100단, 요소 600개 + 클래스 규칙 거부 / 5개 통과, `order` 255·`8 8` 거부 / 3 통과, 255쌍 체인 거부, 필터 10개 × 30개는 통과.
- **고치지 못한 것(사실)**: 상한 안에서도 시간이 길다. 캔버스 전체 블러 510개(필터 속성 ≤ 512)·프리미티브 64개 × `order` 7 합성곱 같은 문서는 30초를 넘길 수 있다(렌더 취소 불가, 바깥 10초 시한이 버리고 작업자는 끝날 때까지 스레드·CPU·메모리를 쥔다). 이것은 D-176에 적는다.
- **새 직접 의존 없음.** 예약 계수는 바꾸지 않았다(`layers`가 커졌을 뿐: 필터 문서의 래스터가 더 줄 수 있다).
- 되돌리는 비용: 낮음.

## D-176 M9c 켠 빌드의 알려진 위험(정정)·퍼징 사실·이월(잠정 채택, 기본 꺼짐 유지, 사용자 판단 대기)

D-152·D-158의 번호와 본문은 그대로 두고 이 항목이 사실을 덧붙인다.
- **켠 빌드(`--features avif,svg`)는 선검사를 모두 통과해도 시간·메모리 폭탄이 남을 수 있고, 프로세스 abort가 가능한 입력이 알려져 있다.** (1) rav1d: AV1 자료의 프레임 머리 한 바이트 변조로 `extern "C"` 경계에서 패닉 → SIGABRT(D-152, 아직 `#[ignore]` 재현 시험이 있다). (2) SVG: 247바이트 `<svg width="500" height="500"><filter id="f" filterUnits="userSpaceOnUse" x="-1e6" y="-1e6" width="2e6" height="2e6"><feFlood/></filter><rect transform="skewX(89.9)" filter="url(#f)" width="9" height="9"/></svg>`이 resvg에서 8.6 TB 할당을 요청해 abort(할당 한도가 있을 때) 또는 OS가 SIGKILL(한도 없을 때). **D-175의 선검사는 이 입력의 글자 그대로만 거부했고, 같은 부류의 변형은 D-175 이후에도 abort했다**(평가 005: XML 문자 참조로 쓴 각도 `skewX(&#56;9.9)`, `use` 5겹 `skewX(70)` 누적 기울임, 필터 없이 큰 `<pattern>` 타일 `width="1e5"` 240바이트 → 4.19 TB 요청). 이 사실을 정정한다: 글자를 보는 휴리스틱은 파서와 다르게 읽어 우회됐고, **D-177이 선검사를 파서가 푼 트리 기반으로 바꿔 알려진 변형들을 막는다**. 그래도 선검사로 모든 폭탄을 열거할 수 없고(D-177의 "못 막는 것") 의존 크레이트 패닉은 `catch_unwind`로 `Internal`로 끝나도 abort는 못 막는다. 시간 폭탄(상한 안 30초 이상)과 시스템 글꼴 로딩(183 MiB·1.7 초)도 그대로다.
- **켜는 조건 = 하위 프로세스 격리**(D-26 방식) 또는 rav1d·resvg 쪽 수정. 이 결과로 더 강하게 뒷받침된다. **켠 빌드를 사용자에게 내보내지 않는다.** 기본 꺼짐은 바꾸지 않았다.
- **tiny-skia 내부 패닉(사실)**: SVG 렌더 중 의존 크레이트가 `Option::unwrap()`에서 패닉하는 입력이 있다. 평가가 문법 기반 무작위 문서 2,000건 중 6건에서 `tiny-skia-0.12.0/src/alpha_runs.rs:189`를 봤다(이 환경의 생성기에서는 재현하지 못했다). 우리 생성기에서는 `tiny-skia-path-0.12.0/src/rect.rs:691`(`NonZeroRect::bbox_transform`의 `from_xywh(..).unwrap()`)이 30,000건 중 24건(0.08%)이다. 둘 다 `catch_unwind`가 받아 `ErrorKind::Internal`("decoder panicked")로 끝나고 프로세스는 산다(`extern "C"` 경계가 아니다).
- **문법 기반 SVG 퍼징(N6)**: `tests_svg2.rs`의 생성기가 유효한 XML에 무작위 요소(도형·그룹·`use`·텍스트)·`defs`(그라디언트·클립·마스크·필터 프리미티브 10종·패턴)·참조(존재하지 않는 id 포함)·`transform`·`style`·CSS 규칙을 짠다(시드 고정, 적대적 값은 40분의 1). 회귀 시험은 **300건**(통과 195 안팎, 거부 100 안팎, 패닉 `Internal` 0~몇 건 허용)이고 `Internal`은 허용하되 abort·멈춤은 안 된다. 긴 변형 `grammar_fuzz_long`(`#[ignore]`, `TAILVIEW_SVG_FUZZ`·`TAILVIEW_SVG_SEED`)으로 이 환경에서 시드 1·2·3(3,000건씩)·11·12·21(30,000건씩) 약 99,000건을 최종 코드로 돌렸고 **abort·30초 멈춤 없음**(`Internal` 3~28건씩). 이 퍼징은 처음에 **`<style>` 규칙의 `transform`**이 기울임 선검사를 우회함을 찾았다(고침). **한계(정정, D-177)**: 이 99,000건은 큰 패턴 크기·`patternTransform`·XML 문자 참조·CSS 주석·중첩 `use` 누적 기울임·큰 경계 상자를 만들지 못하는 생성기였다. 평가 005가 다른 생성기로 3,600건을 돌려 abort 18건(0.5%, 15건이 큰 패턴 타일)·30초 초과 2건을 찾았다. "abort·멈춤 없음"은 그 생성기가 만드는 문서에 한한 사실이다. 생성기는 abort 재현 입력(위 247바이트 문서의 부류)이 선검사에서 거부된다는 전제로 돌고, 화면 48 픽셀·`Level::Screen`만 쓴다. 최고 RSS 약 610 MB(시험 프로세스 전체). `decode_file_from_env`(`#[ignore]`)로 파일 하나의 최고 메모리를 잰다.
- **이월(기록만)**: AVIF 4:2:0 크로마를 최근접으로 확대(화질, 낮음: libavif 기본 쌍선형과 고주파 색 경계에서 최대 차이 85·평균 0.96), RAW "미리보기 없음"·grid·애니메이션 AVIF 안내의 영어 상세 문구(한국어 상세 없음), 시스템 글꼴 로딩 183 MiB·1.7 s, RAF·CR3·CRW·ORF·RW2 실물 미검증(M9-04), Rust 리뷰 MEDIUM 이월(D-161).
- 되돌리는 비용: 낮음.

## D-177 M9c 재평가 005 수정: 선검사를 파서가 푼 트리 위에서(닫힌 목록)·거부 범주·못 막는 것(잠정 채택, 기본 꺼짐 유지, 사용자 판단 대기)

재평가 005(`_workspace/gan/M9c/feedback-005.md`, 6.93 FAIL)의 C1·C2·H1·M1 수정. 근본 원인은 D-175까지의 선검사가 **원문 글자를 훑어 변환·CSS·필터 숫자를 짐작**했다는 것이다. 파서(roxmltree·usvg)는 XML 문자 참조·엔티티를 풀고, CSS 주석을 무시하고, `use`·조상의 변환을 곱하고, 단위를 환산한다. 글자 검사는 파서와 **다른 값**을 보므로 우회가 다섯 번 나왔다(문자 참조 `skewX(&#56;9.9)`, CSS 주석 `filter/**/:`, `use` 5겹 누적 기울임, 큰 `<pattern>` 타일, 큰 경계 상자). 우회를 하나씩 막으면 다음 우회가 나오므로 검사 위치를 바꿨다.
- **구조(2단계)**. 1단계 `svg_scan.rs`(quick-xml, **파싱 비용만**): 속성 값은 `normalized_value`(미리 정의된 엔티티·문자 참조·공백 정규화)로, `<style>` 글은 `Text`·`CData`·`GeneralRef`(quick-xml 0.41은 `&…;`를 따로 낸다)를 이어 풀어서 본다. 사용자 정의 엔티티는 **`xmlns*` 속성 밖의 속성 값과 `<style>` 안에서 거부**(`Corrupt`; `xmlns="&ns_svg;"` Illustrator식은 통과), DOCTYPE 엔티티 값에 `<`가 있으면 거부(엔티티가 요소를 만들면 훑기가 못 본다), 알 수 없는 엔티티·잘못된 문자 참조도 `Corrupt`(roxmltree도 거부). 상한: 요소 수·깊이·크기 선언·`use` 팽창·참조 사슬(기존), `style` 속성과 `<style>` **규칙 하나**의 선언 ≤ 256(규칙 쪽이 새로 추가), `<style>` ≤ 256 KiB·규칙 수 × 요소 수 ≤ 10⁶(기존, 풀린 글 기준), 괄호 `(` 수: 속성 값 하나 ≤ 4,096·문서 ≤ 1,048,576(`filter` 함수 하나가 파서에서 필터 하나가 되므로 이것이 파싱 메모리의 상한이다). `url(`은 대소문자를 가리지 않고 찾는다. 2단계 `svg_tree.rs`(**렌더 비용**): usvg가 푼 트리(`Group::abs_transform`·`filters()`·`layer_bounding_box()`·`Pattern::rect/transform`)를 **명시적 스택**으로 걸어(재귀 없음) resvg가 실제로 만드는 픽스맵을 잰다. 순서는 `scan` → `usvg 파싱` → `트리 검사` → `plan` → 렌더(파싱을 `plan` 앞으로 옮겼다). 글자 휴리스틱(`parse_transform`·`filter_functions`·CSS `filter`/`transform` 문자열 찾기·조건수·영역 배수)은 **삭제**했다(약 300줄).
- **레이어·필터(H1)**. resvg `render_layer`를 따라, 격리 그룹마다 `min(객체 상자, 상자 상한)`의 넓이를 캔버스 대비 배수(`ratio`)로 잰다. 필터가 있으면 레이어를 `rest`(누적 변환의 열을 단위 길이로 맞춘 선형 부분)의 역변환 공간에서 만들고 상자 상한(캔버스 5×5배)도 그 역변환으로 넓어진다(`skewX(89.9)` 수백 배). 필터 그룹의 `ratio` > 64이면 `TooLarge`(이 한 줄이 기울임·`use` 누적·큰 필터 영역·큰 경계 상자를 같은 식으로 처리한다), 아니면 레이어 수에 `(프리미티브 + 1 + 마스크·클립 체인) × max(1, ratio)`를 더하고 조상 합으로 최댓값(동시에 사는 수)을 잰다(≤ 2,048). **사용자가 추천한 "필터·패턴·마스크·클립이 있는 문서에서 skew·비직교 변환 거부" 대신 정확 계산을 골랐다**: 트리에는 `use`·조상·CSS·`style`이 곱해진 `abs_transform`이 이미 있어 근사가 필요 없고, 단순 규칙은 Inkscape·Illustrator의 회전 + 비균일 확대 + 필터 문서(정상)를 거부하며, 같은 abort 부류는 `ratio` 상한이 똑같이 막는다. 객체가 작으면(실제 레이어가 작으면) 가파른 기울임도 그려진다(`skewX(75)` 9×9 + 필터).
- **패턴(C1)**. 타일 픽스맵은 resvg `render_pattern_pixmap`대로 `rect × get_scale(칠하는 변환 × patternTransform)`이다. 캔버스 대비 한 변 ≤ 2배·넓이 ≤ 4배, 패턴 안의 패턴은 바깥 타일 넓이를 곱해서 본다(`Item.scale`). 단위(`%`·`em`·`ex`·`objectBoundingBox`·`patternContentUnits`)는 파서가 이미 환산한 값이라 따로 해석하지 않는다. 넘으면 `TooLarge`, 아니면 레이어에 `max(1, 넓이)`를 더한다.
- **일감 예산(시간 폭탄의 일부)**. 필터 프리미티브·패턴 타일마다 "캔버스 한 장 크기 픽셀 처리 횟수"(1회 = 10 ns/픽셀)를 `ratio`와 곱해 더하고(`work`), `feMorphology`는 반경 픽셀의 **제곱**에 비례하므로(반경 × 누적 변환의 배율 × 래스터 배율 `k`) `k²` 몫(`work_k2`)을 따로 둔다. `native_size`가 (레이어 메모리, 일감 × 픽셀 ≤ 2²⁸ ≈ 2.7초) 중 빡빡한 쪽에 맞춰 래스터를 **이분 탐색**으로 줄인다(`k²` 몫은 변 길이의 네제곱으로 줄어 되풀이 곱셈은 지나치게 줄인다). **실측(2048² 전체 영역, release, `/usr/bin/time`)**: 흐림 약 40 ns/픽셀, 난수 옥타브당 약 20, 7×7 합성곱 약 90, 그림자 약 55, 채우기 약 1, 형태 연산 `(2r+1)²` × 0.1~0.75 ns(퍼징 문서에서 0.75를 봤다: 계수 0.4 = 4r² × 1 ns / 10 ns). 예전에 30초를 넘기던 문서(이 환경, 5개 퍼징을 같이 돌리는 중): `feMorphology radius=5`(100단위 캔버스 전체) 17.9초 → 718²·0.65초(반경 1은 2.1초 → 1597²·0.6초, 반경 60 → 207²·0.2초), `blur(250px)` 510개 → 162²·1.5초, CSS `rect{filter:url(#f)}` 500개 → 273²·1.9초. 정상 문서(시험의 Inkscape식 400 경로 + 흐림 필터·회전·기울임, 평범한 필터 1~3개)는 2048 그대로다.
- **퍼징이 찾은 모형 구멍(고침, 시험 `filters_inside_pattern_tiles…`·`morphology_cost…`)**: 첫 격리 퍼징(5개 병렬, 구멍을 찾을 때마다 끊고 다시 돌렸다)이 12개를 찾았고 모두 시간·메모리 초과였다(abort 아님; 34초·2.4 GB가 최악). 원인 네 가지: ① 형태 연산 반경에 `viewBox`·조상 `scale` 배율을 안 곱했다(선언 3000px·100단위 문서에서 900배 모자람). ② 패턴 내용의 `abs_transform()`은 `objectBoundingBox`·`viewBox` 단위일 때 낡은 값이다(usvg 소스 `push_pattern_transform`의 TODO: "자손의 abs_transform도 갱신해야 한다"): 그룹마다 `transform()`을 곱해 내려가도록 바꿨다(resvg `render_group`과 같다). ③ resvg는 패턴 내용 안 레이어의 상자 상한을 타일이 아니라 **실제 캔버스**의 5×5배(`ctx.max_bbox`를 그대로 넘긴다)로 두므로 작은 타일 안의 큰 영역 필터도 캔버스 25장까지 커진다: 타일 안 레이어도 실제 캔버스 대비로 잰다. ④ 형태 연산의 실제 비용이 큰 레이어에서 0.3 ns가 아니라 0.75 ns/칸이다(계수 0.12 → 0.4).
- **거부하도록 바꾼 범주(실제 SVG 일부가 거부될 수 있다; README에도 한 줄)**: ① DOCTYPE 사용자 정의 엔티티를 `xmlns*` 밖의 속성 값·`<style>`에서 쓰는 문서, 엔티티 값에 `<`가 있는 문서(`Corrupt`). ② `style` 속성 또는 CSS 규칙 하나에 선언 256개 초과, 괄호 많은 속성(값 하나 4,096개·문서 1,048,576개 초과)(`TooLarge`). ③ 필터를 거는 그룹 512개 초과(`use`로 펼친 것 포함), 필터 하나의 프리미티브 64개 초과, 한 그룹의 필터(함수 사슬) 64개 초과, 흐림 반경 256·형태 연산 반경 64·난수 옥타브 8·합성곱 7×7 초과. ④ 필터 레이어가 캔버스의 64배 넓이를 넘는 문서(가파른 기울임 + 큰 영역·큰 객체). ⑤ 패턴 타일 한 변이 캔버스의 2배 또는 넓이가 4배(중첩은 곱)를 넘는 문서. ⑥ 동시 레이어 > 2,048, 방문 노드(`use`·패턴·마스크를 펼친 뒤) > 2,000,000. **D-175에서 거부하던 것 중 이제 그려지는 것**: 필터 없는 곳의 `skewX(80)` + 다른 곳의 blur 문서, 80/800개에 CSS `drop-shadow`를 건 문서(실제 필터 그룹 수만 센다), 작은 객체의 가파른 기울임 + 필터. 평범한 문서(Inkscape식·그라디언트·`blur`·`rotate`·`skewX(30)`·텍스트·255 선언 `style`)는 그대로 그려진다(`tests_svg3.rs`).
- **시험 기대값을 바꾼 것(이유)**: `tests_svg2`의 `a_filter_under_a_steep_skew…`는 영역 2e6 필터로 바꿨다(작은 객체 + 기본 영역은 실제 레이어가 작아 이제 그려진다). `convolve_matrix…`는 `kernelMatrix`를 `order`에 맞춰 냈다(파서는 개수가 안 맞는 합성곱을 버리므로 비용이 없다: 선검사는 파서가 읽은 값을 본다). `css_filters…`는 함수 2단 × 500개(예전 "프리미티브 총수 512") 대신 600개를 쓴다. `tests_svg`의 `blur("NaN")`은 파서가 무시하므로 통과가 정상이고, 쓰이지 않는 600-프리미티브 필터는 참조하도록 고쳤다. 새 시험은 `tests_svg3.rs` 14개(문자 참조 8종·`&#59;`·`&#123;`·CDATA, 사용자 정의 엔티티, CSS 주석·대소문자·이스케이프를 **파서가 적용하는 만큼만** 거부, 패턴 15종 거부·5종 통과·중첩 곱, `use` 5겹 누적·큰 경계 상자, 일감·형태 연산 예산, 정상 문서). 모두 **`svg::precheck`가 `Err`인지**로 단언한다(abort 입력을 렌더하지 않는다). 2단계(`svg_tree::cost`)를 꺼 보면 새·기존 시험 15개가 실패한다(시험이 2단계를 실제로 시험한다).
- **못 막는 것(사실)**: (1) 일감 모형은 **필터·패턴 타일만** 센다. 경로·획·점선·그라디언트·글꼴·마스크 내용의 시간은 모형 밖이다(4,000 경로 문서 2.2초는 측정했고 100,000 경로는 모른다). 일감 상수는 이 환경의 실측 어림이고 `k`에 의존하는 항은 형태 연산만 모델링한다. (2) 트리 검사는 resvg 렌더의 **재구현이 아니다**: 필터 그룹 안의 중첩 레이어가 물려받는 넓어진 상자 상한, `clipPath` 자신의 `transform`, `feImage` 내용·패턴 내용의 좌표계(`viewBox`·콘텐츠 단위)는 걸린 요소의 변환으로 근사한다. (3) 1단계의 판정(참조 사슬·`use` 팽창·CSS 규칙 수·선언 수·괄호 수)은 quick-xml의 해석이다. quick-xml과 roxmltree가 같게 읽는다고 가정한다(비표준 입력에서 어긋나면 값이 달라질 수 있다). 2단계는 이 문제가 없다. (4) 파싱 자체의 시간·메모리: `(` 상한 안에서 필터 함수가 파서에서 필터 수십만 개가 될 수 있다(실측하지 않았다). 시스템 글꼴 로딩 183 MiB·1.7초. (5) 의존 크레이트의 패닉(tiny-skia `rect.rs:691`은 `Internal`로 끝나고 프로세스는 산다)·알려지지 않은 abort(resvg·rav1d). (6) 아래 퍼징은 **그 생성기가 만드는 문서**에 한한 사실이다. **"켜는 조건 = 하위 프로세스 격리"는 그대로이고 켠 빌드를 내보내지 않는다.** 기본 꺼짐은 바꾸지 않았다.
- **퍼징(5)**. 생성기(`tests_svg_fuzz.rs`, 평가 005 지적대로 확장): `<pattern>` 큰 크기(`1e5`)·`patternTransform`(`scale(300)`·`rotate(30) scale(500 1)`)·`patternUnits`/`patternContentUnits`, 숫자·키워드·참조를 **XML 문자 참조**(`&#56;`·`&#x38;`)로 쓰기(값의 6분의 1), **CSS 주석·대문자·이스케이프**(선언의 8분의 3), 중첩 `use` + `skewX`(2~6겹), 큰 경계 상자(`1e6` 도형)+필터, `blur(100000px)` CSS 함수, 적대 비율을 시드마다 40·20·8분의 1로. 회귀 시험은 300건 × 2프로필(같은 프로세스, 시드 고정). **긴 변형 `grammar_fuzz_isolated`는 하위 프로세스로 격리한다**: 부모 시험이 같은 시험 바이너리(`current_exe`)를 묶음(1,000건)마다 자식으로 다시 실행하고(`grammar_fuzz_child`, 16 MiB 스택 스레드), 자식이 문서마다 표준 오류에 `DOC <번호>`를 찍는다. 부모는 ① 자식이 비정상 종료(SIGABRT·SIGKILL)하면 마지막 문서 번호를 abort로, ② 문서 하나가 30초 넘게 걸리면 자식을 죽이고 30 s 초과로, ③ `ps`로 본 자식 RSS가 2 GB를 넘으면 죽이고 메모리 초과로 기록하고, 해당 문서를 `target/eval-tmp/fuzz-<시드>-<적대>-<번호>.svg`에 다시 만들어 저장한 뒤 그다음 문서부터 이어 돌린다(하나라도 있으면 시험 실패). 메모리 상한 방식(`ulimit -v`·`setrlimit`·계수 할당기)은 쓰지 않았다(macOS는 RLIMIT_AS를 강제하지 않고 `unsafe`가 금지다). 결과: 최종 코드로 **22,000건**(5개 격리 실행을 병렬로: 시드 31 적대 1/40 화면 1024 6,000건 / 시드 32 1/8 1024 5,000 / 시드 33 1/20 1024 5,000 / 시드 34 1/40 화면 2048 4,000 / 시드 35 1/12 2048 2,000): 통과 15,926, 거부 6,061, `Internal`(포착된 tiny-skia 패닉) 13, **abort 0·문서 하나 30초 초과 0·자식 RSS 2 GB 초과 0**(실패 0). 구멍을 고치기 전 첫 실행은 같은 구성에서 시간·메모리 초과 12건을 냈다(위 "모형 구멍").
- 되돌리는 비용: 낮음(`svg_tree.rs`를 지우고 `svg_scan.rs`의 D-175 휴리스틱으로 돌아가면 되지만 우회가 되살아난다).

## D-178 (2026-11-30, 5회차): M9c 수정 3회차 평가 PASS 7.60, 남은 CRITICAL은 기능 `svg`를 켜기 전 첫 일
- 상황: M9c 재평가 FAIL 6.80(004) → 6.93(005) → 수정 3회차(D-175·D-177) 뒤 **PASS 7.60**(006). 기본 빌드는 영향 없음(모든 SVG·AVIF는 `FeatureOff`).
- 알려진 미해결(평가 006 C1): 필터 그룹 **안에** 필터가 든 702 B 문서에서 `svg_tree.rs`가 안쪽 필터 레이어를 resvg와 다른 좌표계로 재서 7.8~17 GB를 요청하고 abort한다(HEAD도 같다). D-177 "못 막는 것"에 이 사실을 덧붙인다. 퍼징 하네스는 RSS를 `ps`로 읽어 이런 한 번의 큰 요청을 놓칠 수 있다(평가 006 M1).
- 채택(잠정): 기능 `svg`는 기본 꺼짐 유지(D-158 사용자 판단 대기는 그대로). C1·M1은 **SVG를 켜는 작업(하위 프로세스 격리 설계·구현)의 첫 항목**으로 이월한다. 켠 빌드를 내보내지 않는다는 D-176·D-177은 유지.
- 되돌리는 비용: 없음(기록).

## D-162 M11 보기 처리는 화면에서만: 파일·섬네일·복사·저장은 원본 기준, `ViewAdjust` 정의(잠정 채택)

- **불변 규칙**: 반전·감마·흑백·세피아·밝기·대비·채도·채널 보기·확대 필터·알파 무시는 **그릴 때만** 적용한다. `DecodedImage`·`PixelBuffer`·섬네일(`make_thumb`은 보기 옵션을 받지 않는다)·클립보드 복사·"다른 이름 저장"은 원본 픽셀이다. 코어 시험 `view_adjustments_never_reach_copy_save_or_thumbnails`가 모든 처리를 켠 채 복사(`CopyImage`·`CopyVisible`)·저장 파일·섬네일·디코드 결과가 처리 전과 같음을 확인한다.
- **`view/adjust.rs`(코어, egui 무관)**: `ViewAdjust`는 정수 단계만 가진다(`Eq` 유지, 설정의 적대적 값은 `clamp()`로 끝): 밝기·대비·채도 -100..=100, 감마 -10..=10, 반전·흑백·세피아 불리언, 채널 `All|R|G|B`. 기본값이면 항등(`is_identity`, `apply_rgba8`은 입력 그대로).
- **순서(하나로 고정)**: 채널 선택(그 채널을 회색으로) → 흑백(Rec.709 가중 0.2126·0.7152·0.0722, sRGB 값에 그대로) → 세피아(표준 3×3) → 채도(`luma + (c-luma)·(1+s/100)`) → 밝기(`+b/100`) → 대비(0.5 기준 `×(1+c/100)`) → 감마(`c^(2^(-g/10))`) → 반전. 단계마다 [0,1]로 자른다. 알파는 그대로, 직선 알파 sRGB 값에 적용한다(곱한 알파는 그 뒤).
- 기준 구현 = `ViewAdjust::apply_rgb`/`apply_rgba8`(CPU). GPU 골든은 D-163.
- 되돌리는 비용: 낮음.

## D-163 M11 셰이더: 같은 식을 유니폼으로, 골든 ±1, 항등은 비트 동일(잠정 채택)

- **구조**: 타일 매개변수 유니폼을 48 → 96 B로 늘려(`fx0`·`fx1`·`fx2` vec4 셋, 가시성 정점+픽셀) 슬롯 렌더러가 `Fx`(`renderer/fx.rs`)를 쥐고 **매 `prepare`마다 타일 매개변수에 쓴다**. 텍스처는 원본 그대로라 필터를 바꿔도 다시 올리지 않는다(시험 `changing_the_adjustment_recolours_without_uploading_again`: 같은 번호에 다른 픽셀을 줘도 원래 텍스처에 새 처리만 적용). 애니메이션 프레임은 같은 경로(`animation_frames_take_the_same_adjustment_in_place`, E6).
- **골든(GPU 어댑터 없으면 건너뜀, `TAILVIEW_REQUIRE_GPU`는 기존 방식)**: 18개 조합(항목별 ± 극단 + 복합)을 16×16 색 램프에 그려 코어 `apply_rgb`와 **±1/255**. 근거: 텍스처 샘플은 `v/255`로 정확, 셰이더 산술은 f32이고 `pow`만 GPU 근사(수 ULP) → 8비트 반올림 경계에서만 한 단계 어긋난다. 같은 비교를 직선 알파 128(곱한 값)·sRGB 표면(선형 변환 뒤 하드웨어 인코딩)에서도 한다. 측정: 모두 ±1 안(이 GPU).
- **항등은 기존 출력과 비트 단위로 같다**: `fx2.w`(처리 켜짐)가 0이면 기존 식(`t.rgb * t.a`, sRGB 표면은 `linear_from_gamma(t.rgb) * t.a`)만 탄다. 셰이더를 고치기 **전** 코드와 고친 뒤 코드로 7×5 → 23×31(90도 회전·알파 섞임)을 렌더해 FNV-1a 해시를 비교했다: Unorm `011043252a8ebbd5`, sRGB `0425b735603b37c6`, **두 쪽 모두 같다**(1회성 확인이고 GPU마다 값이 달라 시험에 못 박지 않는다. 영구 시험은 1:1 항등이 원본 바이트 그대로임·선형에서 선명도 값이 무관함을 본다).
- **확대 필터(E1)**: 최근접은 `textureLoad`(샘플러 없음), 선형은 기본(회귀 없음), 선명하게 = 선형 + 언샤프 마스크(`c + 0.5·단계·(c - 4탭 평균)`, 선명도 1~5, 탭은 **±0.5 텍셀**이라 덧댄 타일 1칸 안의 보간 범위에 든다). 시험 `tiled_render_equals_the_single_texture_render_with_filters_and_adjustments`: 64 px 타일 6장으로 2배 확대해도 한 장짜리와 **바이트 같음**(세 필터 구성).
- **알파(E5)**: `AlphaMode { Background(기본), Checker, Solid, Ignore }`로 기존 `checker` 불리언을 대체한다(`ToggleChecker`는 Checker↔Background). Ignore는 셰이더가 알파를 1로, Solid·Checker는 그림 자리 뒤에 egui로 칠한다. **옛 설정 호환**: `checker = true`는 `alpha_mode = checker`로 읽히고(새 키가 있으면 새 키가 이김) 시험이 있다.
- 되돌리는 비용: 중간(셰이더·유니폼 배치).

## D-164 M11 UI·설정·명령·단축키(잠정 채택)

- **명령 17개**(모두 원격 불가, 표 하나에서 키·도움말 자동): `adjust.window`(A), `adjust.invert`(Shift+A), `adjust.grayscale`(Shift+Y), `adjust.sepia`(Shift+E), `adjust.channel_all`(Shift+0)·`_r`(7)·`_g`(8)·`_b`(9), `adjust.brightness_down/up`(1/2), `adjust.contrast_down/up`(3/4), `adjust.gamma_down/up`(5/6), `adjust.reset`(Ctrl+Shift+A), `ui.alpha`(Shift+K), `ui.upscale`(Shift+U). 시험이 모든 모드에서 이 키들이 다른 명령과 겹치지 않음을 확인한다(기존 키 덮어쓰기 없음). 일반 `0`키는 "키 없이는 명령이 안 걸린다"는 기존 시험이 있어 전체 채널은 Shift+0으로 했다.
- **보기 처리 창**(`app/adjust.rs`): 체크·슬라이더·라디오·"초기화"·한국어/영어. 슬라이더 값은 명령 한 번으로 나타낼 수 없어 **창이 `set_options`로 직접 쓴다**(범위는 코어가 깎는다) — "모든 동작은 코어 명령" 규칙의 좁은 예외로 기록한다(단축키·초기화·창 열기는 명령).
- **세션 값 기본**: 보기 처리는 `remember_adjust`("다음 실행에도 기억", 기본 꺼짐)를 켠 때만 설정 파일에 저장·읽는다(꺼져 있으면 파일에 값이 있어도 무시). 확대 필터·선명도·알파 처리·알파 단색은 보기 설정이라 항상 저장한다.
- **표식**: 보기 처리·확대 필터(선형 아님)·알파 무시 중이면 상태 줄에 글자 "보기 처리 중"/"View adjusted"를 붙인다(색만으로 알리지 않는다). 스크린샷: `_workspace/gan/M11/shots/`(`scripts/shots-adjust.sh`, 창은 `--ui adjust`).
- 설정 키: `alpha_mode`·`alpha_solid`·`upscale`·`sharpen`·`color_mode`·`remember_adjust`·`adjust_*`·`display_profile`. 모두 항목별 기본값 복구, 정수는 범위로 깎는다(시험).
- 되돌리는 비용: 낮음.

## D-165 M11 색 변환: 디코드 스레드의 CPU 변환 (a), `moxcms` 직접 의존(잠정 채택)

- **지점 결정**: (a) 디코드 작업 스레드 안에서 `PixelBuffer`를 sRGB로 바꿔 캐시한다. 이유: 캐시·텍스처·섬네일·복사·저장·내보내기가 **같은 픽셀**을 쓰고 셰이더는 그대로이며(GPU LUT는 섬네일·복사에 따로 구현해야 한다), 측정 비용이 작다(아래). 취소는 띠(1 MiB)마다 `CancelToken`으로 확인한다.
- **의존성**: `moxcms =0.8.1`(BSD-3-Clause OR Apache-2.0)을 직접 의존으로 올렸다. 이미 jxl-oxide 경유로 들어 있던 같은 판·같은 기능이라 `Cargo.lock`에는 **한 벌**이다(`name = "moxcms"` 1건 확인). `deny`·출처는 `verify.sh deny`가 본다.
- **순서**: 16비트·HDR → 8비트(톤 매핑 포함, 기존 경로) → ICC. **HDR 전달 함수(PQ·HLG·선형)는 ICC를 무시하고 기존 톤 매핑 그대로(이월)**. 애니메이션은 이번에 ICC 변환하지 않는다(이월; 정지 이미지 경로만).
- **보수적 동작**: RGB·회색 입력 ICC(장치·입력·출력·색공간 종류)만 변환한다. CMYK·Lab·DeviceLink·Abstract·**깨진·잘린·거대(>4 MiB)·변이 ICC**·변환 실패·외부 크레이트 패닉은 **오류가 아니라 원본 픽셀 그대로**(`catch_unwind`), 오류는 취소뿐. 해석 상한은 `max_profile_size` 4 MiB·CLUT 2 MB.
- **sRGB 판별(건너뛰기)**: 이름이 아니라 **값**으로 본다. 입력 프로파일 → 목적지 실행기를 만들어 고정 표본(채널 {0,64,128,192,255}의 125색, 회색은 17단계)을 통과시켜 모두 ±1이면 "사실상 같다"(`SameAsTarget`, 픽셀 바이트 그대로: 시험 오차 0). ICC가 없고 모드가 `Srgb`면 모듈이 즉시 돌아온다(**비용 0**, 표본도 안 만든다).
- **쓴 프로파일은 버린다**: 변환했거나 sRGB와 같으면 `ColorInfo.icc = None`(캐시 바이트 절약, 이중 변환 방지). 못 한 입력은 ICC를 남긴다.
- **큰 이미지**: 1 MiB 띠 단위로 변환해 같은 버퍼를 덮어쓴다. 변환 시점에 중간 버퍼(원본·`buf8`)는 이미 풀려 있어 임시 메모리는 결과 + 띠 하나 + 변환 표라서 `plan.transient_bytes`(원본 + 변환 사본 + 결과)의 **정점보다 작다**(`plan` 수정 없음). 정확도: Display P3·AdobeRGB를 독립 참조(XYZ 행렬·표준 전달 함수)와 ±1, 회색 감마 2.2를 ±1, 띠 변환 = 한 번에 변환(바이트 같음), 변이·접두 잘림 3,000여 건 패닉 0.
- 되돌리는 비용: 낮음(`decode_inner`의 한 호출).

## D-166 M11 I3: JXL·AVIF 내장 ICC — 이중 변환 없음, 기존 시험 한 건의 기대 변경(잠정 채택)

- **JXL**: 디코더(`jxl.rs`)는 픽셀을 sRGB로 바꾸지 않고 **그려진 색공간의 ICC를 합성해 돌려준다**(`rendered_icc`, sRGB CICP면 None). 그래서 우리 변환이 **유일한** 변환이다(이중 변환 없음).
- **기존 시험의 기대를 바꿨다(정직한 기록)**: `jxl_decodes_exact_pixels_for_every_sample_kind`의 16비트 파일은 `Rgb_Relative_D65_Srgb_Linear`(**선형** sRGB) ICC를 달고 있다. 이전 동작은 선형 값을 sRGB인 양 보여 어둡게 나왔다(210 → 화면 210이지만 의미는 선형 0.82). 이제 기본은 감마 부호화(210 → 234)이고, 표본 그대로를 보는 단언은 `ColorMode::Off`에서 한다(`color.icc`가 남음도 확인). 실제 사용자에게는 **개선**이지만 "기존 시험 기대 변경"이므로 여기 적는다.
- **AVIF(기능 `avif`, 기본 꺼짐)**: 같은 `decode_inner` 경로의 `icc_profile()`을 거치므로 코드는 맞췄고, **켠 빌드의 ICC 시험은 이번에 새로 만들지 않았다**(이월; 켠 빌드는 D-176 때문에 내보내지 않는다). `./verify.sh`의 avif 단계는 기존 시험이 그대로 통과하는지만 본다.
- 되돌리는 비용: 낮음.

## D-167 M11 성능: P1 회귀 없음·ICC 24 MP 비용·P10(잠정 채택, 수치는 performance.md)

- **P1**(`--bench-open`, 새·옛 바이너리를 **같은 실행에서 번갈아**, n=10, 첫 1회 버림, 부하 5~6): 24 MP JPEG(ICC 없음) 옛 222 / 새 219 ms(중앙값), 디코드 완료 214 / 211 ms → **회귀 없음**(ICC 없는 파일은 변환 코드가 즉시 돌아온다). 같은 파일에 Display P3 ICC를 박으면(화면 수준 디코드 ≈ 600만 화소) 219 → 228 ms(+9 ms, +4%).
- **24 MP 원본 크기 변환**(코어 단독, release, 6000×4000): P3 26 ms, AdobeRGB 25 ms, 회색 감마 2.2 20 ms, sRGB 프로파일(건너뜀) 0.1 ms.
- **P10**(새 지표, 보기 처리를 켠 프레임의 GPU 시간): 3840×2160 오프스크린에 600만 화소 한 장, 제출 → 완료 대기. 처리 없음 0.80 ms, 보기 처리 전부 1.08 ms, 선명하게 1.04 ms, 선명하게 + 전부 1.28 ms, 최대 1.46 ms(목표 16.7 ms의 8% 이내). **한계**: 창 제시·vsync가 없는 오프스크린이고 Apple M4 한 대 값이다(P3·P9와 같은 한계).
- 되돌리는 비용: 없음(기록).

## D-168 M11 B3: 모니터 프로파일은 파일 지정·시작 때 적용, OS 자동 감지는 이월(잠정 채택)

- `ColorMode { Off, Srgb(기본), Display }`와 설정 `display_profile = <절대 경로>`(창의 "파일 선택…"으로 고름). `color::load_display_profile`이 **일반 파일·0 < 크기 ≤ 4 MiB·RGB 프로파일·sRGB에서 변환 가능**을 확인하고 하나라도 어긋나면 `None` → sRGB로 간다(안내 문구 표시, 경로는 오류 문구에 싣지 않는다). `Display` 모드에서는 ICC 없는(sRGB로 보는) 이미지도 모니터 프로파일로 변환한다.
- **적용 시점**: 색 정책은 `DecodeService` 시작 때 설정에서 만든다(`ServiceConfig.color`). 바꾸면 **다시 시작해야 적용**된다(창에 문구). 캐시 키에 색 정책이 없어 실시간 전환은 캐시 비우기·다시 열기가 필요해 이월했다. 벤치는 설정을 읽지 않으므로 항상 기본 정책이다.
- **OS 자동 감지(I2)는 이월**: macOS `CGDisplayCopyColorSpace`·Windows `GetICMProfile`은 FFI·unsafe라 코어 금지이고 실기기가 필요하다. `platform` 크레이트(M10)는 아직 없어 코어에 `DisplayProfileSource` 트레이트 자리만 두었다(구현 없음, 검증 규칙 시험). 실기기 항목 M11-01~.
- 되돌리는 비용: 낮음.

## D-169 M11 이월·한계 요약(잠정 채택)

이번에 **하지 않은 것**(조용히 빼지 않는다): (1) OS 모니터 프로파일 자동 감지·창 이동 시 갱신(D-168, M11-02). (2) 색 정책 실시간 전환(재시작 필요). (3) 애니메이션 프레임 ICC 변환·HDR(PQ·HLG) ICC. (4) 16비트 원본은 8비트로 줄인 뒤 ICC(**한계**: 선형·광색역 프로파일에서 어두운 영역 밴딩 가능. 변환 정확도 시험은 8비트 입력 기준이라 이 손실을 못 본다. `create_transform_16bit` 경로는 이월). (5) 렌더링 의도·검은점 보정은 라이브러리 기본: 외부 대조(LittleCMS 지각·상대 의도 둘 다)에서 **행렬형 프로파일은 의도 차이 없음 확인, LUT형은 미확인**. (6) CMYK ICC·Lab·DeviceLink 입력은 변환하지 않는다(`Srgb` 모드: 원본 픽셀·ICC 그대로. `Display` 모드: ICC 없는 이미지처럼 sRGB로 보고 모니터 변환만, 이때 ICC는 버린다). Gray 프로파일이 컬러 원본(채널 3·4)에 붙은 불일치도 같은 취급이다(`to_target`이 `to_8bit` 채널 수를 받는다; RGB 프로파일 + 회색 원본은 변환). (7) 켠 빌드(`avif`)의 ICC 시험(D-166). (8) 외부 도구가 만든 실제 ICC 파일 확인(평가자의 몫; 이번 시험은 모두 moxcms가 직렬화한 합성 프로파일). (9) 선명하게 필터의 4탭 반경은 화면 배율과 무관한 ±0.5 텍셀이라 축소·큰 확대에서 효과가 달라진다(단순한 방식). (10) 슬라이더는 `set_options` 직접(D-164). (11) 단색·격자는 egui 사각형이라 웹툰·두 쪽 보기에서 장마다 따로 깔린다(기존 격자와 같다). 사용자 판단 대기 항목은 건드리지 않았다.

- **내보내기·섬네일 한계(평가 2)**: `Display` 모드에서는 캐시 픽셀이 모니터 색공간이라 복사·"보이는 영역 저장"이 프로파일 없는 모니터 색공간 픽셀을 내보낸다(다른 앱에서 모니터 보정이 두 번 걸린 색). 섬네일 서비스는 `ServiceConfig::default()`라 **항상 sRGB 정책**이고(`Off`·`Display`를 골라도 섬네일은 ICC→sRGB), 디스크 섬네일 캐시 키에 색 정책이 없어 M11 이전에 만든 섬네일은 변환 전 색으로 남는다(`thumb/disk.rs` `VERSION` 그대로). 모두 이월. **해결(D-197, M11b): 복사·저장 정합, 섬네일 표시 정합, 디스크 섬네일 캐시 `VERSION` 2.** 아래 "남은 한계"는 D-197에 적었다.
- **정확도 허용 오차(평가 4)**: LittleCMS 대비 **±2**(Display P3·AdobeRGB·Generic RGB·ProPhoto·ITU-2020·ITU-709·ACEScg 최대 1, DCI-P3·회색 감마 1.8 최대 2). macOS ColorSync(`sips`)는 ITU-709(최대 28)·ITU-2020(93)·DCI-P3(12)에서 해석이 달라 크게 벌어지나 LittleCMS와는 ±1이라 ColorSync의 비디오 프로파일 해석 차이로 본다.
- **성능 이월(리뷰 M5)**: `Display` 모드는 디코드마다 모니터 프로파일(최대 4 MiB)을 다시 파싱하고 sRGB→모니터 실행기를 다시 만든다. 파싱·실행기 캐시는 이월(`Display`는 기본값이 아니다, 측정 안 함).
- **미확인(평가 5)**: 실제 JXL 파일로 이중 변환 없음을 외부 도구와 대조하지 못했다(cjxl 없음). 생성자 시험과 JXL 시험 기대 변경으로만 확인.
- **수정(평가 1·리뷰 M1·M3)**: 위 (6)의 Gray 불일치·`Display` 모드 sRGB 간주, `load_display_profile`이 열기 전에 `metadata().is_file()`로 FIFO·폴더를 거른다(시험 `a_fifo_display_profile_path_does_not_block`).

## D-179 (2026-11-30): 하위 프로세스 격리 디코드 설계(잠정 채택, 구현 없음, 켜는 기본값은 사용자 판단 대기)
- 선택지: ① 자기 실행 파일을 `--decode-worker`로 다시 실행(stdin 요청·stdout 응답) ② 별도 워커 바이너리 ③ 스레드 + 한도(현행). 메모리 상한: 부모 RSS 폴링 / 자식 계수 할당기 / Windows Job Object.
- 채택: ①. 입력은 바이트, 출력은 검증한 RGBA8 + ICC(파이프만), 시한·취소는 자식 kill, 동시 자식 ≤ 2·일회용, RSS 연한 상한 1 GiB(폴링 100 ms). 분기는 `decode_inner`의 `Format::Svg`·`Format::Avif` 앞, `ServiceConfig::default()`가 격리, `probe`는 같은 프로세스. 자식 abort → `Corrupt`, RSS 초과 → `TooLarge`, 시한 → `Timeout`. 샌드박스·Job Object는 이월.
- 근거: `std::process`만으로 abort·시간 폭탄을 가둔다(`unsafe`·새 크레이트·패키징 변화 0, `layers` 유지). 시한 때 자식을 죽여 멈춘 작업자 누수(D-158)와 머리 기준 예약(D-158 보안 M3)이 풀린다. macOS는 공개 API로 하드 메모리 상한이 없어 폴링이 한 주기의 순간 할당을 놓칠 수 있다(사실).
- 다음: ISO-1(D-178 C1·M1) → ISO-2(코어 `isolate`) → ISO-3(연결) → ISO-4(측정·Windows 실기기). D-152·D-158의 켜는 기본값은 이 구현이 끝난 뒤 사용자가 정한다. 자세히는 `docs/design/subprocess-isolation.md`.
- 되돌리는 비용: 낮음~중간(코어 모듈 하나 + `main.rs` 분기, ②로 옮길 때는 `WorkerCmd`와 분기만 바꾼다).

## D-180 (2026-11-30): ISO-2 코어 `isolate` 모듈 구현(잠정 채택, 연결은 ISO-3)
- 범위: `crates/core/src/isolate/`(기능 `svg`·`avif` 중 하나라도 켜졌을 때만 컴파일, `lib.rs` 등록). 프로토콜·검증(`protocol.rs`), 자식 본체(`worker.rs`: `worker_main`·시험용 `worker_main_with_timeout`), 러너(`runner.rs`: `run`·`WorkerCmd`·전역 자리 2개), RSS 측정(`rss.rs`: `rss_kib`). 새 의존성·`unsafe` 없음. 켜는 기본값·`ServiceConfig`·`decode_inner` 분기·`main.rs`는 건드리지 않았다(ISO-3).
- API: `isolate::run(&WorkerCmd, bytes, Format, &DecodeOptions, deadline: Instant) -> Result<Isolated, ViewerError>`. `Isolated { image: DecodedImage, channels: u8 }`은 **색 변환 전** 결과(ICC·전달 함수·원본 채널 수 포함)라 부모가 `color::to_target`을 부른다. `WorkerCmd { exe, args, extra_env }`, `WorkerCmd::for_exe(exe)` = `exe --decode-worker` + (유닛스) `HOME` 하나.
- **`deadline`을 인자로 받는다**(설계의 "작업의 deadline"): `DecodeOptions`에 시한이 없고, 서비스 감시자는 작업 **시작 시각** 기준으로 `decode_timeout`을 넘기면 "멈춘 작업자"(`stuck`)로 센다. ISO-3은 감시자와 같은 시작점에서 계산한 시한(또는 감시자보다 조금 이른 값)을 넘겨야 `stuck_workers()`가 늘지 않는다.
- 기존 코드 변경 한 곳(동작 보존): `decode/mod.rs`의 `decode_inner`를 `decode_plain`(색 변환 전까지)과 색 변환 단계로 쪼갰다. 자식은 `decode_for_worker`(요청한 형식 확인 → SVG는 `svg::decode`·채널 4, AVIF는 `decode_plain`)를 쓴다. 기존 시험 전부 그대로 통과. 자식의 `DecodeOptions`는 `..DecodeOptions::default()`라 ISO-3이 `isolation` 필드를 더하면 기본값 `InProcess`가 그대로 온다(자식이 다시 자식을 만들지 않는다).
- 퍼저는 `rss_kib`만 `isolate::rss_kib`로 바꿨다(폴링 간격 100 ms·`/usr/bin/time -l`·ISO-1은 하지 않음, 이월 그대로).
- 되돌리는 비용: 낮음(모듈 하나 + `decode_inner` 쪼갬).

## D-181 (2026-11-30): 시험용 가짜 워커 진입 = `harness = false` 통합 시험 바이너리(잠정 채택)
- 선택지: (a) libtest 시험을 `--exact --nocapture`로 다시 실행(`tests_svg_fuzz.rs` 방식) (b) 시험 전용 `WorkerCmd` 접두 무시·응답 앞 잡음 허용 (c) `harness = false` 통합 시험 `crates/core/tests/isolate.rs`(`[[test]]`): 그 바이너리의 `main`이 `--decode-worker`를 보면 환경 변수 `TV_FAKE`로 가짜 자식이 된다.
- 채택 (c). 근거: libtest는 stdout에 "running 1 test"를 찍어 응답 머리(`TVR1`)를 오염시킨다. (a)를 쓰려면 프로토콜이 앞 잡음을 건너뛰어야 하는데, 그것은 운영 프로토콜의 엄격함(머리가 곧바로 마법)을 시험 편의로 풀어 자식 출력 검증을 약하게 만든다. (c)는 운영 코드를 한 줄도 바꾸지 않는다. 시험 `t4_stdout_noise_breaks_the_protocol_on_purpose`가 잡음 한 줄만으로도 응답이 거부됨을 고정한다.
- 대가: 이 바이너리는 libtest가 아니라서 이름 필터(`cargo test --test isolate <부분 문자열>`)와 종료 코드만 직접 구현했다(시험 20개, 각 시험은 `Result<(), String>`). 가짜 응답은 우리 인코더가 아니라 시험 파일이 손으로 짠다(인코더 버그가 시험을 같이 속이지 않는다). 기능이 꺼진 빌드에서는 "건너뜀"을 찍고 0으로 끝난다. 임시 파일은 `target/eval-tmp/isolate-<pid>/`에만 두고 끝에 지운다. 가짜 자식은 어떤 모드든 60초 뒤 스스로 끝난다(시험이 죽어도 고아가 남지 않게).
- 프로토콜·검증의 단위 시험(`tests_protocol.rs`)과 같은 프로세스 자식 본체 시험(`tests_worker.rs`, Cursor 입출력)은 일반 libtest 단위 시험이다.
- 되돌리는 비용: 낮음.

## D-182 (2026-11-30): 응답 검증·결과 종류 세부(설계 3.4·4절을 구체화, 잠정 채택)
- 읽기 실패를 둘로 나눈다: `Eof`(모자라게 끝남·파이프 오류 → 자식이 죽었는지는 **종료 상태**가 가른다) / `Bad`(내용 위반 → 즉시 kill, `Internal`). 종료 상태가 0이 아니면 응답 내용과 무관하게 `Corrupt("decoder process crashed")`, 0인데 응답이 모자라거나 없으면 `Internal`("decode worker protocol: truncated"). 비정상 종료 직전의 EOF와 종료 상태 확인이 어긋나는 창(파이프는 닫혔으나 아직 못 회수)을 없애려고 `Eof`는 kill하지 않고 자식이 스스로 끝나길 기다린다(시한은 그대로).
- 응답 검사 순서: 마법·상태 → 수준·방향(1~8)·전달 함수·채널(1~4) 범위 → 크기 > 0 → 한 변 ≤ `max_side`·픽셀 수 ≤ `max_pixels` → `checked_mul` 일치 → 수준별 상한(`Full`은 `max_full_bytes`, 아니면 `max_buffer_bytes`) → ICC ≤ `max_icc_bytes` → 그 뒤에만 `try_reserve_exact`·읽기 → 남는 바이트 거부. 요청한 수준보다 높은(`Screen` 요청에 `Full`) 응답도 위반. 머리만 읽고 거절하는지는 읽은 바이트 수로 시험한다(37 B).
- **자식이 `Cancelled`·`Busy`를 말하면 `Internal`로 바꾼다.** 서비스는 `Cancelled` 결과를 "낡은 결과"로 버리고 끝난 것으로도 치지 않아 같은 항목을 곧바로 다시 디코드한다: 적대적(또는 버그난) 자식이 한 파일에서 자식을 끝없이 띄우게 만들 수 있다. 번호 범위 밖도 `Internal`. 오류 상세는 ≤ 200 B(글자 경계)·UTF-8 아니면 버린다.
- 요청 쪽(자식이 부모를 믿지 않는다): 한도는 기본값을 **낮추기만** 한다(`lower_*`), 입력 길이 ≤ 1 GiB(기본 `max_file_bytes`), 입력은 `by_ref().take(길이)`로 읽고 모자라면 거절, 한 번에 길이만큼 잡지 않는다. `decode_timeout`은 프로토콜에 없다(설계 3.2의 한도 6개): 자식의 자체 시한은 기본 `decode_timeout`의 2배(20초)다.
- 자식은 디코드를 16 MiB 스택 스레드에서 돌린다(Windows 주 스레드 1 MiB에서 깊은 재귀가 넘친다, D-161). 자체 시한 스레드를 못 만들면 디코드하지 않고 종료 코드 2.
- 되돌리는 비용: 낮음.

## D-183 (2026-11-30): 대기 루프 5 ms·RSS는 별도 스레드·RSS 측정의 한계(측정, 잠정 채택)
- **설계의 20 ms 주기를 5 ms로**: T5(취소 → `run` 복귀, kill+wait 포함) 측정. 20 ms 주기는 부하 3인 M4에서 중앙값 70~80 ms·최대 160 ms였다(코드상 지연 요인은 kill+wait 0.3 ms뿐: 원인은 macOS 타이머가 주기보다 수십 ms 늦게 깨우는 것). 같은 기계에서 5 ms는 중앙값 10~27 ms·최대 35~45 ms. 깨어 하는 일은 원자 변수 읽기와 `try_wait` 하나라 비용은 무시할 만하다.
- **RSS 측정을 대기 루프에서 떼어 100 ms 주기 별도 스레드로**: `ps` 한 번이 수십 ms라 같은 스레드에서 재면 그동안 취소를 못 본다(측정: 이 변경 전 T5 중앙값 71 ms). 스레드를 못 만들면 메모리 감시 없이 시한만 건다. 스레드는 `run`이 끝나면 곧 끝난다(보내는 쪽 drop).
- **RSS 폴링의 한계(새로 확인)**: macOS의 RSS는 메모리 압축기·스왑으로 내려간 페이지를 세지 않는다. 시험(T3, 2 GiB를 채우는 자식)이 부하 있는 기계(여유 메모리 ~700 MB)에서 `0`으로 채운 페이지는 압축되어 1 GiB를 못 넘기고 시한(`Timeout`)으로 끝났다. 시험 쪽 대응: 무작위 페이지로 채우고 채운 뒤에도 계속 읽어 뜨겁게 둔다(이후 같은 기계에서 6회 연속 통과, 일부 2~5초). **시스템 메모리가 아주 모자란 기계에서는 T3이 `Timeout`으로 흔들릴 수 있다**(시한이 막는다는 점은 그대로: 격리의 약속은 "앱이 죽거나 묶이지 않는다"이지 "정확히 1 GiB에서 죽인다"가 아니다). 더 정확한 지표(`footprint`·`phys_footprint`)는 외부 도구·FFI라 이월.
- `WorkerCmd::for_exe`는 유닛스에서 `HOME` 하나를 넘긴다: fontdb(resvg 0.50의 0.24)가 `$HOME/Library/Fonts`(macOS)·`~/.local/share/fonts` 등 사용자 글꼴 폴더를 `HOME`으로 찾는다(소스 확인). `env_clear` 뒤에 안 넘기면 사용자 글꼴이 텍스트 SVG에서 사라진다. 이 한 변수 외에는 넘기지 않는다(시험 `env_and_cwd_are_cleaned`: PATH·USER·SHELL·TMPDIR 새지 않음, 작업 디렉터리 = `temp_dir()`). Windows `SystemRoot`는 **실기기 확인**(ISO-4 체크리스트).
- 자리(전역 동시 자식 2개)는 자식을 회수한 **뒤에** 돌려준다. 자리 대기는 취소·시한을 같은 주기로 본다. 시험이 상수가 아니라 리터럴 2를 쥔다(상수를 바꿔도 시험이 따라 통과하지 않게; `MAX_CHILDREN`을 3으로 바꿔 보니 상수를 따라가는 시험은 통과해서 고쳤다).
- 되돌리는 비용: 없음(기록·상수).

## D-184 (2026-11-30): ISO-2 시험 결과·남은 일·미해결 위험
- 시험: 단위 `isolate::` 37개(프로토콜 22·자식 본체 4+SVG 2+AVIF 2·RSS 4·러너 3) + 통합 `--test isolate` 20개(T2 3·T3 1·T4 7·T5 2·T6 2·환경·자체 시한·왕복·실제 자식 SVG 2). 변이 확인: 위반 즉시 kill 제거 → T4 스트림 시험 실패, `env_clear` 제거 → 환경 시험 실패.
- T5 허용 여유: 중앙값 ≤ 50 ms(설계 목표), 최댓값 ≤ 250 ms(측정 최대 45 ms의 5배: 부하 있는 개발 기계의 스케줄러 지연). 실제 값은 출력한다.
- 이월·남은 일(조용히 빼지 않는다): (1) ISO-3 연결(`Isolation`·`ServiceConfig` 기본값·`decode_inner` 분기·`main.rs` 분기·부모 쪽 `to_target`·T1·다른 경로 점검). (2) ISO-4 측정(P-iso1~5)·Windows 실기기(기동·`tasklist` 열·`SystemRoot`·콘솔 창 없음·kill·고아·macOS 글꼴 `HOME`)·체크리스트 항목. (3) ISO-1(`svg_tree` 필터 안 필터)·퍼저 M1 이월 그대로. (4) 샌드박스·Windows Job Object·`phys_footprint` 이월 그대로.
- 미해결 위험: (a) Windows 경로(`tasklist` 파싱·`CREATE_NO_WINDOW`·`TerminateProcess`)는 컴파일만 확인했고 실행 시험이 없다. (b) `deadline` 시작점 문제(D-180): ISO-3이 맞추지 않으면 시한에 서비스 감시자가 먼저 `stuck`을 센다. (c) 한 파이프 응답이 완전히 온 뒤에도 자식이 stdout을 닫지 않고 멈추면(적대적 자식) 끝 확인 읽기가 막혀 시한(`Timeout`)까지 간다: 결과는 안전하지만 응답이 버려진다(우리 자식은 곧 끝난다). (d) T3 흔들림 가능성(D-183).

## D-185 (2026-11-30): ISO-3 연결 구현(잠정 채택)
- **선택 값**: `DecodeOptions.isolation: Isolation { InProcess, Worker(Arc<WorkerCmd>) }`(`Worker`는 기능 `svg`·`avif` 중 하나라도 켠 빌드에만 있다. 꺼진 빌드는 `InProcess`뿐이고 필드·동작은 바뀌지 않는다). `DecodeOptions::default()` = `InProcess`(직접 호출·자식 자신·기존 시험). `ServiceConfig.isolation`의 기본값은 기능을 켠 빌드에서 `Worker(WorkerCmd::for_exe(current_exe()))`라 주 디코드와 썸네일 서비스(둘 다 `ServiceConfig::default()` 바탕)가 **기본으로 격리**된다. `current_exe()`가 실패하면 빈 경로라 기동이 `Internal`("decode worker spawn")로 끝난다: 같은 프로세스로 대신 푸는 길은 두지 않는다(격리를 조용히 잃지 않는다). 켜는 기본값(Cargo feature `svg`·`avif` 꺼짐)은 그대로다.
- **갈라지는 지점**: `ImageDecoder::decode_inner`가 `guess` 직후 `Worker`이고 `is_isolated(format)`(그 형식의 기능이 켜졌을 때만: AVIF만 켠 빌드의 SVG는 `FeatureOff` 그대로)이면 `isolate::run`으로 간다. 돌려받은 결과(색 변환 전·ICC·전달 함수·원본 채널 수)에 부모가 `color::to_target`을 부른다(`convert_color`, 같은 프로세스 경로와 한 함수를 쓴다). 시험이 ICC(Display P3) AVIF가 같은 프로세스 결과와 같음(= 부모 변환)을 못박는다. 부모 `probe`·메타는 그대로(SVG는 quick-xml 훑기, AVIF는 컨테이너 훑기, resvg·rav1d 안 부름).
- **시한 연결(D-180·D-184 (b)의 위험 해소)**: 서비스가 `Job.started`(감시자가 "멈춘 작업자"를 재는 `Running.started`와 **같은 값**)에서 `deadline = started + decode_timeout`을 계산하고(이전에는 `process_inner` 시작 시각이라 감시자보다 µs~ms 늦었다), `DecodeOptions.deadline`에는 `deadline − min(limit/10, 1 s)`(10초 한도면 9초)를 넘긴다. 여유는 `run`이 시한을 알아채고 kill·wait·복귀하는 시간(대기 루프 5 ms + 부하 있는 기계의 수십 ms)이다. 여유가 없으면(= 같은 시점) 감시자(5 ms 주기)가 그 사이에 작업자를 `stuck`으로 센다: 시험 `iso3_a_hung_child_times_out_in_the_service_without_a_stuck_worker`가 여유를 0으로 바꾸면 3회 중 2회 `stuck_workers() reached 1`로 실패(변이 확인), 여유 있을 때 연속 8회 통과(서비스 `Timeout`이 한도 2 s에서 1.80~1.84 s). 격리 작업의 실제 한도는 10초가 아니라 9초다(문서화). `deadline`이 `None`이면(서비스가 아닌 직접 호출) 호출 시각 + `decode_timeout`.
- **`main.rs`**: 첫 줄에서 `--decode-worker`를 보면 `silence_panic_messages`·설정·eframe보다 앞서 `tailview_core::isolate::worker_main(stdin, stdout)`의 종료 코드로 끝난다(`#[cfg(any(feature = "svg", feature = "avif"))]`, 꺼진 빌드에는 분기가 없다). `crates/ui-egui/tests/worker.rs`(앱 바이너리 `CARGO_BIN_EXE_tailview`를 자식으로: SVG 같은 결과·나쁜 문서 오류 종류·AVIF abort 격리, 창이 떠서 기다리면 `Timeout`) RED(창이 떠 20 s 시한 `Timeout` 3개 실패) → GREEN. `verify.sh`의 `avif` 단계에 UI 크레이트 clippy와 이 시험을 더했다(코어만 돌던 단계가 앱 바이너리의 자식 진입을 못 봤다).
- **기존 시험**: 서비스 경유로 SVG·AVIF를 도는 기존 시험은 없었다(기능을 켠 코어 시험 전부가 `ServiceConfig::default()`의 `Worker`로도 통과했다). 그래서 어느 시험도 `InProcess`로 바꾸지 않았다. libtest 바이너리는 `--decode-worker`를 못 받으므로 서비스+실제 자식 시험(T1 등)은 D-181의 `harness = false` 바이너리(`tests/isolate.rs`)에 더했다(`cmd("real", dir)` = 시험 바이너리가 `worker_main`이 된다). AVIF 입력은 코어의 `testgen_avif.rs`·`testvec_avif.rs`를 `#[path]`로 가져온다(파일 복제·바이너리 파일 없음, `dead_code` 허용은 그 두 `mod`에만).
- 되돌리는 비용: 낮음(필드 셋 + `decode_inner` 분기 + `main.rs` 분기).

## D-186 (2026-11-30): T1 결과 — 702 B 문서는 자식에서 "성공"할 수 있다, RSS 폴링은 점유를 못 본다(측정, 잠정 채택)
- **T1 시험**(`tests/isolate.rs`, `#[ignore]` 없음, `avif,svg` 단계에서 돈다): (1) 필터 안 필터 701 B SVG를 `DecodeService`(Worker) 경유로 → 시험 프로세스 최대 RSS 6 MiB(50 ms 간격으로 잼, 상한 256 MiB), `stuck_workers()` 0, 자식 회수. (2) 한 바이트 변조 AVIF(`payload[14] = 0x5A`) → `Corrupt`("decoder process crashed"), 시험 프로세스 생존·RSS 6 MiB, 이어서 정상 AVIF가 같은 서비스에서 풀린다. 둘 다 RED(자식 없이 같은 프로세스: AVIF는 시험 바이너리가 SIGABRT, 라우팅 시험은 "decoded without the worker") → GREEN.
- **스펙과 다른 점(사실)**: 스펙은 702 B 문서가 `Corrupt`·`TooLarge`로 끝나야 한다고 했다. 이 Mac(16 GB)에서 **debug 시험 바이너리 자식**은 처음에 문서를 **성공으로 풀었다**(3/3, 2.3~2.9 s, 24×2048): `/usr/bin/time -l` 최대 거주 1,247 MB·**peak memory footprint 8,206 MB**. RSS가 폴링 시점마다 1 GiB(1,048,576 KiB) 아래였다(메모리 압축기·스왑이 페이지를 RSS 밖으로 옮긴다, D-183과 같은 성질). 같은 시험을 약 10분 뒤(`./verify.sh`·벤치가 돌고 난 기계)에 다시 돌리니 **같은 바이너리가 `TooLarge`**로 끝났다(3/3, 0.21·0.26·0.30 s, 시험 프로세스 RSS 10~36 MiB). **release 앱 바이너리 자식**도 `TooLarge`(3/3, 0.24·0.28·1.82 s). 곧 이 문서의 결과는 같은 코드·같은 기계에서도 메모리 압박 상태에 따라 성공 ↔ `TooLarge`로 갈린다. `footprint -p`를 50 ms마다 읽어 보면 점유가 28 MB → 7.8 GB로 오르는 동안 `ps rss`는 1.6 GB에서 멈춘다. 그래서 T1(SVG) 시험은 "결과 종류"가 아니라 격리가 보장하는 것을 못박는다: 시험 프로세스 RSS < 256 MiB(같은 프로세스로 풀면 1.2 GB가 오른다), 실패면 `Corrupt`·`TooLarge`·`Timeout` 중 하나, `stuck_workers()` 0, 자식 회수. **메모리가 적은 기계에서는 할당 실패 abort로 `Corrupt`가 된다**(평가 006 C1 재현, 이 Mac에서는 보지 못했다). 결과 종류를 고정하려면 ISO-1(선검사)이나 점유 기준 감시가 필요하다.
- **의미**: 격리는 "앱이 죽지 않는다"를 지키지만 이 문서 하나가 시스템에 8 GB 점유를 만들 수 있다(16 GB Mac에서 압박·스왑). 이월 그대로: (a) ISO-1(`svg_tree`가 필터 안 필터를 잰다: 702 B 문서가 선검사에서 `TooLarge`가 된다), (b) RSS 대신/함께 `footprint -p <pid>`(호출 10 ms, 외부 명령·`unsafe` 없음)로 점유를 읽고 점유 상한을 따로 정한다(7절 4단계 후보). 둘 다 이번에 하지 않았다(범위 밖: ISO-1은 D-179 조정, (b)는 제안만).
- **퍼저 M1 이월 그대로**. D-152·D-158의 켜는 기본값은 손대지 않았다: 이 위험이 남아 있으므로 켜는 판단 때 같이 알린다.
- 되돌리는 비용: 없음(기록·시험 기준).

## D-187 (2026-11-30): resvg·rav1d에 닿는 다른 경로 재확인(ISO-3 2항)
- 확인 방법: `Format::Svg`·`Format::Avif`·`svg::`·`avif::`·`decode_inner`·`decode_plain`·`decode_still`·`decode_routed`·`decode_vec`·`decode(`·`ImageDecoder` 사용처를 비테스트 코드 전체에서 찾았다.
  - **UGOIRA 프레임**(`animation/ugoira.rs` `decode_frame` → `decode_still` → `decode_inner`): 프레임마다 `frame_size`가 `guess_format`이 JPEG·PNG일 때만 통과시키므로 SVG·AVIF는 닿지 않는다. 그 호출의 옵션은 `..DecodeOptions::default()`(`InProcess`)라 닿는다 해도 같은 프로세스다(아래 meta와 같은 성질). 안전.
  - **RAW 미리보기**(`decode_raw` → `decode_inner(jpeg, opts)`): `raw::find_preview`가 `FF D8 FF` JPEG만 내놓는다. 서비스 옵션(`Worker`)이 그대로 가지만 JPEG라 분기 밖. 안전.
  - **애니메이션 `decode_animated`**: `scan`이 GIF·APNG·WebP·UGOIRA만 애니메이션으로 가른다(AVIF는 `AvifDecoder::new`가 애니메이션을 거부). 나머지는 `decode_inner`로 간다. 안전.
  - **섬네일**: `ThumbService`는 `DecodeService::with_decoder(ServiceConfig { ..default() })`라 자동으로 `Worker`다(전역 자식 ≤ 2가 폴더 훑기 폭주를 막는다). 시험 디코더(`FnDecoder`)는 격리와 무관. 안전.
  - **`decode_vec`**(서비스 → `decode_routed` → `decode_inner`)와 **`probe`·`meta::probe_dimensions`**: 전자는 위 분기를 지나고 후자는 SVG를 quick-xml 훑기(`svg::probe`)로, AVIF를 컨테이너 훑기로만 읽어 resvg·rav1d를 부르지 않는다. `svg::precheck`(usvg 파싱)는 `decode`에서만 불린다(자식 안).
  - **빈틈 하나 발견·수정**: `meta/report.rs`의 `thumb_preview`가 EXIF 내장 썸네일을 `decode()`(같은 프로세스)로 푼다. 썸네일은 `FF D8` 두 바이트로만 걸렀는데 `FF D8 00 00 ftypavif…`는 `guess`가 **AVIF**로 읽는다(확인함). 박스 길이가 4 GB급이라 실제로 rav1d까지 가지는 못하지만(파서가 거부) 격리 우회의 문이 열려 있었다. `guess_format(&t.jpeg) == Some(Format::Jpeg)`를 더 요구한다(회귀 시험 `a_thumbnail_that_only_starts_like_a_jpeg_is_not_decoded`: 가짜 AVIF·SVG 썸네일은 풀지 않는다. 고치기 전에도 풀리지 않아 RED는 아니고 문을 닫는 방어다).
  - 시험·예제(`bench_*`)와 `tests_svg_fuzz`의 자기 재실행 퍼저는 같은 프로세스 경로를 일부러 쓴다(기록용). 앱 코드에서 위 둘 밖으로 resvg·rav1d에 닿는 길은 없다.
- 되돌리는 비용: 없음(기록, 한 줄 방어).

## D-188 (2026-11-30): ISO-3·ISO-4 결과·이월·위험
- **시험**(`./verify.sh` 로그): 코어 단위 기능 켠 1,443개 통과·8 무시(`isolate::` 38 = ISO-2의 37 + `worker` 1, 새 단위는 서비스 3·`worker` 1·`report` 1), 기본(기능 꺼진) 빌드 코어 단위 1,338개 통과·4 무시(새 서비스 3·`report` 1 포함) + 통합 `--test isolate` 27개(ISO-2 20 + ISO-3 7: 라우팅·시한·취소·SVG 같은 결과·AVIF 같은 결과(3종, ICC 포함)·T1 SVG·T1 AVIF) + UI 크레이트 `--test worker` 3개. 기본 빌드(기능 꺼짐) 동작·시험 수 변화 없음. 변이 확인 3: 시한 여유 0 → `stuck_workers()` 시험 실패 2/3, 라우팅 제거 → 라우팅·같은 결과·T1 시험 실패(RED), `main.rs` 분기 없음 → UI 시험 3개 `Timeout`(RED).
- **측정(ISO-4, macOS, `performance.md` "ISO-4" 절)**: 빈 왕복 p50 4.0~4.2 ms·p95 4.3~8.9 ms(목표 30/60 통과), SVG 보통 문서 +13~+18 ms(목표 +60 통과), 33 MB 결과: 순수 파이프 복사 8.4 ms(통과)·격리 전체 추가분 +19~+21 ms(경계), AVIF 12 MP +31 ms, 폴더 섬네일 200장 +658 ms(장당 +3.3 ms), 텍스트 SVG는 자식마다 글꼴 ≈ 200 ms(연속 10장 +61%). 도구: 예제 `crates/core/examples/bench_isolate.rs`(새 의존성 없음). 7절 4단계 후보(제안만): 재사용 워커(글꼴·섬네일), 점유(`footprint`) 감시, 큰 결과 복사 줄이기.
- **Windows**: `./verify.sh --windows` 컴파일 확인만. 실기기 항목(기동·`tasklist` 파싱·`env_clear` 뒤 `SystemRoot`·콘솔 창 없음·kill·고아·macOS fontdb `HOME`·Dock·서명·메모리 폭탄)은 `docs/checklists/device-checklist.md` ISO 절 ISO-W01~W07·ISO-M01~M03.
- **이월(조용히 빼지 않는다)**: ISO-1(`svg_tree` 필터 안 필터, D-186 (a)), 퍼저 M1, 점유 기준 메모리 감시(D-186 (b)), 재사용 워커(Q1·P-iso5), P-iso2 4.7 MB 문서는 +70 ms(보통 문서 밖), 샌드박스·Job Object(D-179 5절). 사용자 결정 대기: 켜는 기본값(D-152·D-158), 설계 열린 질문 Q1~Q3(추천안 그대로 진행 중).
- **미해결 위험**: (1) Windows 경로 실행 시험 없음(D-184 (a) 그대로). (2) 격리 작업의 한도가 9초로 줄었다(문서화, 설정으로 못 바꾼다). (3) T1(SVG)의 결과 종류가 환경 몫(성공 ↔ `TooLarge`, 메모리가 적으면 `Corrupt`)이라 시험이 "무엇이든 앱은 멀쩡"만 본다(D-186): ISO-1 전까지 8 GB 점유 문서가 존재한다. (4) 33 MB 결과 복사 +19~+21 ms는 목표 경계. (5) `ServiceConfig::default()`가 바뀐 것: 기능을 켠 빌드의 서비스는 libtest 바이너리처럼 `--decode-worker`를 못 받는 실행 파일에서는 SVG·AVIF를 못 푼다(`Internal`). 이 저장소의 시험 중 해당하는 것은 없었다. (6) 한 파이프 응답이 완전히 온 뒤 자식이 stdout을 안 닫고 멈추는 경우(D-184 (c))는 그대로.
- 되돌리는 비용: 없음(기록).

## D-189 (2026-11-30): ISO 2회차 — 자식 자리 우선순위(M1, 잠정 채택)
- 근거: 보안 리뷰 M1·평가 지적 4. 시간 폭탄 SVG 둘이 든 폴더에서 섬네일 작업자 둘이 전역 자리 2개를 9초씩 연달아 쥐면 주 화면·이웃 미리 읽기의 SVG·AVIF가 `Timeout("waiting for decode worker")`이 되고 결과가 `finished`로 굳는다. 재현: 가짜 자식 둘이 자리를 쥔 채 정상 SVG를 `run` → `Timeout` 3.0 s(리뷰).
- 채택(리뷰 권장안 중 **가장 단순한 것**): `DecodeOptions.background: bool`(기본 `false`) + 러너의 자리 계수를 `(live, background)` 둘로. 낮은 우선순위(`background`)는 **동시에 `MAX_BACKGROUND = 1`개까지만** 쥔다(`live < 2 && background < 1`). 곧 리뷰의 "주 화면 전용 1자리 예약"과 같은 효과를 계수 하나와 조건 하나로 얻는다(우선순위별 자리 풀·FIFO·우선순위 큐를 두지 않았다). 자리를 돌려줄 때 `notify_all`(기다리는 쪽의 조건이 달라 하나만 깨우면 엉뚱한 쪽이 깰 수 있다).
- **대가(정직하게)**: 주 화면 작업이 없을 때도 섬네일·미리 읽기는 한 자리만 쓴다(예약 자리는 놀아도 못 쓴다). 격리 형식(SVG·AVIF) 섬네일의 벽시계 시간이 최대 2배까지 늘 수 있다(P-iso4의 200 SVG 폴더 +658 ms는 자리 둘로 잰 값이고 **한 자리로는 다시 재지 않았다**). 격리 밖 형식(JPEG 등) 섬네일은 자식이 없어 영향이 없다.
- 무엇이 낮은 우선순위인가: (1) 섬네일 서비스 전체(`ServiceConfig.background = true`, `thumb::service::decode_config`) (2) 주 서비스에서 `Priority::Visible`이 아닌 작업(`Next`·`Prev`·`Other` = 이웃 미리 읽기: `Job.background`). 섬네일 `Visible` 칸도 낮은 우선순위다("보이는 섬네일"은 "주 화면 이미지"가 아니다).
- 섬네일 격리 시한 3초: `ServiceConfig.isolated_timeout: Option<Duration>`(작업 시작부터, `None`이면 종전과 같다)을 섬네일 서비스만 `Some(3 s)`로 둔다. 서비스 전체 `decode_timeout`을 줄이지 않고 **격리 자식의 시한만** 줄인다(JPEG 등 격리 밖 형식의 동작은 그대로: 기본 빌드 동작 변화 없음). `min(시작 + 3 s, 감시자 시한 − 여유)`라 감시자보다 먼저 끝난다(`stuck_workers()` 안 는다: 시험 `m1_a_thumbnail_service_cuts_its_children_short`). 폭탄 N개 폴더를 섬네일이 다 치우는 총 시간은 약 4.5N s(자리 둘 × 9 s) → 3N s(자리 하나 × 3 s)로 줄고, 그동안 주 화면은 영향이 없다.
- 시험: `m1_background_runs_cannot_take_every_child_slot`(run 수준: 폭탄 둘이 낮은 우선순위로 오면 한 번에 하나만 뜨고 주 화면 `run`이 곧 자리를 얻는다), `m1_time_bomb_thumbnails_do_not_delay_the_main_view`(폴더에 폭탄 SVG 둘 + 정상 SVG 하나: 섬네일 서비스가 폭탄 둘을 도는 동안 주 서비스의 정상 SVG가 9 ms에 열린다. 고치기 전 같은 시험은 5 s 안에 결과 없음), `m1_prefetch_work_cannot_starve_the_visible_image`(`Next`·`Prev` 폭탄 둘이 도는 동안 `Visible`이 열린다), `m1_a_thumbnail_service_cuts_its_children_short`(`isolated_timeout` 600 ms → 0.6 s에 `Timeout`), 단위 `the_thumbnail_decode_service_is_background_work_with_a_short_isolation_limit`(실제 섬네일 설정 값; `background: false`로 바꾸면 실패하는 것을 변이 확인). 앞의 네 시험은 고치기 전 모두 RED(결과 없음·"no bomb started"·"child was not cut short").
- **하지 않은 것(이월)**: 리뷰 (c) "자리 대기를 메모리 예약 전에": 자리를 기다리는 낮은 우선순위 작업자는 진행 중 예약(파일 + 변환 몫)을 쥔 채 기다리므로 폭탄 뒤에 줄 선 미리 읽기가 최대 9초(섬네일은 3초) 예약을 붙든다. 서비스의 예약·읽기 순서를 바꾸는 구조 변경이라 이번 범위 밖(예약은 512 MiB 상한 안이고 주 화면은 영향이 없다). 리뷰 (d) 자리 획득 직후 시한 확인은 `supervise` 첫 바퀴가 이미 하므로(자식을 띄우고 곧 죽이는 낭비뿐) 안 했다. 같은 자리 하나를 섬네일과 이웃 미리 읽기가 나눠 쓴다: 폭탄 뒤의 미리 읽기가 섬네일 폭탄을 기다릴 수 있다(주 화면은 영향 없음).
- 되돌리는 비용: 낮음(필드 셋 + 계수 하나).

## D-190 (2026-11-30): ISO 2회차 — RSS 측정 실패가 드러나고 시한이 줄어든다(M2, 잠정 채택)
- 근거: 보안 리뷰 M2·평가 지적 3. `rss_kib`가 `None`이면 "초과 아님"이라 감시가 조용히 꺼진다(PATH 조작·`ps` 실행 불가, Windows `tasklist` 출력이 로캘의 OEM 코드 페이지라 `from_utf8` 실패 또는 `Ko`·NBSP로 허용 글자 밖).
- **fail-safe**: 측정이 **연속 5번**(100 ms 주기 = 0.5초) 실패하면 그 작업을 "눈먼" 것으로 보고 격리 시한을 **작업 시작부터 3초**로 줄인다(`min(시한, 시작 + 3 s)`; 이미 3초를 넘겼으면 곧 `Timeout`). 한 번이라도 재 성공하면 연속 횟수와 눈먼 상태를 풀어 준다(드문 실패가 정상 작업의 시한을 줄이지 않는다). 감시 스레드를 못 만든 경우도 눈먼 것으로 친다. 값 3초는 M1의 섬네일 시한과 같다: 메모리 상한이 안 걸리는 동안 폭탄이 쥘 수 있는 시간을 정상 문서가 끝나는 시간 근처로 맞췄다.
- **상태로 드러낸다**: `isolate::diagnostics() -> Diagnostics { rss_samples_failed, blind_runs }`(프로세스 누적 원자 계수). 자식이 사라진 뒤의 측정 실패는 세지 않는다(`run`이 끝나면 감시 스레드를 먼저 멈춘다). 예제 `bench_isolate`가 끝에 `isolate diagnostics: …`를 찍는다(정상이면 둘 다 0; Windows 체크리스트 ISO-W02가 이 값을 본다). **앱의 제어 채널 상태 출력에는 잇지 않았다**: 상태 출력이 이 계수를 소비하는 자리가 아직 없고 새 필드는 UI·제어 크레이트까지 번지는 변경이라 범위 밖(한 줄: `diagnostics()`를 부르면 된다).
- **`tasklist` 파싱을 바이트·마지막 칸 ASCII 숫자만으로**: `parse(&[u8])`는 `from_utf8`을 안 쓴다. CSV 줄이면 마지막 `","` 뒤 칸의 ASCII 숫자만 모으고(쉼표·점·공백·NBSP(UTF-8 `C2 A0`·CP850 `FF`)·단위 `K`/`KB`/`Ko` 무시) 다른 칸(로캘 문자열, UTF-8이 아닐 수 있다)은 읽지 않는다. CSV가 아닌 줄(`ps` 출력)은 숫자·공백뿐일 때만 받고, "INFO: …"·CP949 안내 문장은 `None`. 20자리 넘는 값은 오버플로라 `None`. 시험: `parses_tasklist_csv_with_any_digit_grouping`(쉼표·점·공백·단위 없음)·`locale_bytes_do_not_blind_the_parser`(프랑스어 NBSP·`Ko`, CP850 `FF`, CP949 세션 이름 `C4 DC BC D6`)·`a_message_instead_of_a_row_is_not_a_measurement`.
- 시험(러너 단위, 유닉스 `/bin/sleep`을 가짜 자식으로, 측정 함수와 주기·기준값을 주입): `a_run_whose_measuring_keeps_failing_gets_a_short_limit_and_is_counted`(3 s 시한이 0.3 s 눈먼 시한으로: RED 3.01 s → GREEN), `a_healthy_measure_keeps_the_full_deadline`·`failures_that_are_not_consecutive_never_go_blind`(정상·산발 실패는 시한을 줄이지 않는다). 리뷰가 권한 Job Object는 이월 그대로(D-195).
- 되돌리는 비용: 낮음.

## D-191 (2026-11-30): ISO 2회차 — 손자 프로세스가 `run`을 못 묶게(L1, 잠정 채택)
- 근거: 보안 리뷰 L1. 자식이 코드 실행에 이르러 손자를 만들고 파이프(stdout·stdin)를 쥔 채 남으면 `thread::scope`가 읽기·쓰기 스레드를 반드시 join하므로 `run`이 시한을 넘겨 멈췄다(재현: `sh -c 'cat >/dev/null; (exec sleep 4) & exit 0'`, 시한 0.5 s → `run`이 **4.13 s** 뒤 반환. 같은 방식으로 손자 `sleep 30`은 30.1 s). 자리(`_slot`)도 같이 묶인다.
- 고침: (1) `thread::scope`를 소유 스레드로 바꾸고 **기다리지 않고 놓아 준다**. 그래서 입력을 `Arc<Vec<u8>>`로 받는다: `run(cmd, input: Arc<Vec<u8>>, …)`. 서비스 경로는 이미 소유한 `Vec`(`decode_vec`)라 **복사가 없다**: `decode_inner`가 `Cow<[u8]>`를 받게 했다(소유면 `into_owned`는 이동, 빌린 입력만 한 번 복사: 직접 호출·RAW 미리보기·시험). (2) 자식의 읽기 대기는 자식이 끝난 뒤에도 취소·시한을 본다(이전: 자식이 끝나면 응답을 시한까지 막아 기다렸다). 손자가 파이프를 쥐어 응답이 안 오면 시한에 `Timeout`으로 돌아온다. (3) 유닉스: `CommandExt::process_group(0)`(안전 API)으로 자식을 새 프로세스 그룹의 우두머리로 만들고, **아직 회수 전인 자식을 죽일 때만** `/bin/kill -KILL -- -<pgid>`로 그룹 전체를 죽인다(회수 뒤에는 그룹 번호가 다른 프로세스에 재사용될 수 있어 보내지 않는다). `unsafe`·새 의존성 없이 갈 수 있는 길은 외부 `kill` 하나라 이것을 골랐다(kill마다 수 ms가 더 든다: 취소→복귀 중앙값 19.9 ms·최대 43 ms, 목표 50 ms 그대로 통과).
- **한계(정직하게)**: ① 새 세션(`setsid`)·새 그룹으로 빠져나가는 손자는 못 잡는다(코드가 실행된 자식은 어차피 사용자 권한: 설계 5절). ② Windows는 직계 자식만 죽인다(손자는 남는다. Job Object `KILL_ON_JOB_CLOSE`는 `tailview-platform`에서, 이월). ③ 자식이 **정상 종료한 뒤**에도 남은 손자는 못 죽인다(회수 뒤라 그룹 kill을 안 한다). 파이프를 쥔 보조 스레드는 그 손자가 끝날 때까지 남는다(누수는 이 병적인 경우에만, 메모리는 `Arc` 입력 몫). ④ 터미널의 Ctrl-C가 자식 그룹에는 가지 않는다(부모가 죽이고, 자식에는 자체 시한이 있다).
- 시험(RED → GREEN, 유닉스 러너 단위): `a_grandchild_holding_the_pipes_cannot_stall_run`(4.13 s → 시한 + 여유 안), `killing_the_child_takes_its_process_group_with_it`(30.1 s → 손자가 시한 뒤 2초 안에 사라진다; 시험이 끝나면 `/bin/kill`로 정리). 입력 `Arc`화는 기존 시험 전부(`run` 호출 변경)가 통과한다.
- 되돌리는 비용: 중간(`run` 시그니처·`decode_inner` 시그니처). 이미 쓰는 곳은 서비스 경로·예제·시험뿐이다.

## D-192 (2026-11-30): ISO 2회차 — 응답은 부모의 계획 안(L2), 오류 종류 허용 목록·상세 정화(L3)
- **L2**: `run`에 `expect: Option<Expect { width, height, bytes }>`를 넘긴다. `read_image`가 한도 검사 **바로 뒤, ICC·픽셀을 읽기 전**에 `width ≤ expect.width`·`height ≤ expect.height`·`pixel_len ≤ expect.bytes`를 보고 넘으면 위반(`Internal` "decode worker protocol: result exceeds the plan", 즉시 kill). `Expect`는 `decode_inner`가 만든다: 부모의 `probe`(SVG는 quick-xml 훑기, AVIF는 컨테이너 훑기, resvg·rav1d 안 부름) + `plan`(서비스가 예약에 쓰는 것과 같은 계산) → `out_width`·`out_height`·`retained_bytes`. **더 단순한 안**: 서비스가 계획을 `run`까지 실어 나르지 않고 `decode_inner`가 한 번 더 `probe`+`plan`을 한다(머리 훑기는 수 ms 이하, 직접 호출에도 같은 검사가 걸린다). SVG의 부모 `probe`는 머리만 봐서 레이어 수를 몰라 자식(전체를 본 크기)보다 크거나 같다 = 위 상한이라 정상 결과가 거부되지 않는다(`iso3_svg_through_the_service_matches_the_same_process`·AVIF 3종이 통과). 계획을 못 세우면(`probe`·`plan` 실패) `None`: 자식이 같은 이유로 실패하고 한도 검사는 그대로 걸린다. 원본 크기(`source_width/height`)의 부모 값 대조는 하지 않았다(SVG는 부모 값이 머리 기준이라 같지 않을 수 있고, 값이 화면에 쓰이는 곳은 표시 배율뿐이다: 크기·메모리에 닿지 않는다). 시험: 단위 `an_answer_larger_than_the_plan_is_rejected_before_its_pixels_are_read`(머리 37 B만 읽고 거절)·`an_answer_inside_the_plan_passes`, 통합 `l2_a_result_beyond_the_expected_output_is_rejected`(가짜 자식 64x64 vs 계획 8x8)·`l2_the_service_derives_the_expected_output_from_the_plan`(서비스: 화면 한 변 8이면 64x64 결과 거절, 128이면 통과).
- **L3**: 자식이 말할 수 있는 오류 종류는 허용 목록 `{UnsupportedFormat, FeatureOff, Corrupt, TooLarge, OutOfMemory, Timeout, Internal}`뿐이고 그 밖(`NotFound`·`PermissionDenied`·`Io`·`DiskFull`·`SourceChanged` …, 범위 밖 번호, `Cancelled`·`Busy` 포함)은 `Internal`이다(이전 D-182는 `Cancelled`·`Busy`만 바꿨다). 자식 상세는 **제어 문자와 방향 바꿈 문자(U+061C·U+200E/F·U+202A~E·U+2066~9)를 뺀다**(고정 문구로 바꾸지 않았다: 디코더 오류의 문서 내용 단서는 진단에 쓸모가 있고, 빼기만으로 이스케이프 시퀀스·줄바꿈·글 뒤집기는 막힌다). 시험: `only_the_kinds_a_decoder_can_honestly_report_pass_through`(17종 → `Internal`), `control_and_bidirectional_characters_are_stripped_from_a_childs_detail`(`ab\x1b[0mc\u{202E}d\n…` → `ab[0mcd…`, 한글·기호는 그대로), 기존 `failure_kinds_round_trip_through_the_encoder`(허용 7종은 그대로).
- 되돌리는 비용: 낮음.

## D-193 (2026-11-30): ISO 2회차 — 도구 경로·작업 디렉터리·환경(L4·L5·L6, 잠정 채택)
- **L4 절대 경로**: `ps`는 `/bin/ps`, `tasklist`는 `%SystemRoot%\System32\tasklist.exe`(환경 값이 없으면 `C:\Windows\System32`, `rss::windows_system_dir`). PATH·앱 실행 파일 폴더의 가짜가 측정을 속이지 못한다(재현: 가짜 `ps`가 1 KiB라고 말해 감시 무력화). 시험 `the_measuring_programs_are_run_by_absolute_path`·`the_windows_system_folder_comes_from_systemroot_or_the_default`(Windows 경로 계산은 시험에서 유닛스에서도 돈다). 한계: App Sandbox 배포에서 `/bin/ps`·`/bin/kill` 실행 가능 여부는 **실기기 확인**(체크리스트 ISO-M04).
- **L5 작업 디렉터리**: 유닉스 `/`, Windows `%SystemRoot%\System32`(기능 영향 없음: 자식은 파일을 열지 않는다). 실행 파일 폴더를 고르지 않은 이유: 휴대용 zip을 사용자 쓰기 가능 폴더에 풀면 그 폴더가 DLL 검색의 현재 디렉터리가 되어 L5가 말한 문제가 그대로 남는다. 시스템 폴더는 항상 있고 일반 사용자가 쓸 수 없다. 시험: 단위 `the_child_starts_in_the_root_folder_not_a_temp_folder`(RED: 임시 폴더 `/private/var/folders/…/T`), 통합 `env_and_cwd_are_cleaned`(작업 디렉터리 `/`).
- **L6 Windows 환경**: `env_clear()` 뒤에 `SystemRoot`·`USERPROFILE` 둘만 넘긴다(유닉스는 `HOME` 하나). 허용 목록은 상수(`PASS_ENV_UNIX`·`PASS_ENV_WINDOWS`)이고 시험이 값을 못박는다(Windows 목록은 유닉스에서도 단언). 통합 환경 시험은 OS별 허용 목록 + 시험이 넘긴 `TV_FAKE`·`TV_DIR` + 재귀 방지 표지(D-194) **밖의 변수가 하나도 없음**을 단언한다(이전에는 4개 이름만 보았다). Windows는 컴파일 확인만(`cargo check --features svg --target x86_64-pc-windows-msvc`); 실제 기동·글꼴은 체크리스트 ISO-W03.
- 되돌리는 비용: 없음.

## D-194 (2026-11-30): ISO 2회차 — 자식이 자식을 못 띄운다(L7, 잠정 채택)
- 근거: 보안 리뷰 L7. `ServiceConfig::default()`는 "자기 실행 파일 = 자식"이라 `--decode-worker`를 처리하지 않는 다른 바이너리가 기능을 켜고 서비스로 SVG·AVIF를 풀면 자기 자신을 다시 띄운다(그 바이너리가 인자와 무관하게 같은 일을 하면 프로세스마다 새 자리 둘의 재귀).
- 채택: 부모가 자식의 환경에 **`TAILVIEW_DECODE_WORKER=1`**을 넣고(`env_clear` 뒤, 허용 목록과 별도), `run`은 **자기 프로세스에 그 표지가 있으면 자식을 띄우지 않고 `Internal`("a decode worker may not start another worker")**로 끝난다. 확인 자리를 `default_isolation()`이 아니라 `run` 입구로 한 이유: `run`을 지나지 않고는 자식이 뜨지 않으므로 사용자 지정 `WorkerCmd`까지 한 곳에서 막고, `Isolation`에 "거부" 변종을 더하지 않아도 된다(코드 한 줄·`cfg` 분기 없음). 앱 자신의 `worker_main`은 `InProcess`로 풀어 `run`을 부르지 않는다(기존 시험 `the_child_never_isolates_again`). 사용자가 셸에 이 변수를 직접 내보내 두면 격리가 `Internal`로 실패한다(변수 이름이 특정적이라 감수; 문서화).
- 시험: `l7_a_worker_process_cannot_start_workers`(가짜 자식이 `WorkerCmd::for_exe(자기 exe)`로 `run`을 부른다 → `Internal|… another worker`, 손자 pid 파일 없음; RED: 표지 없이 `Corrupt|decoder process crashed` = 실제로 손자가 떴다), `env_and_cwd_are_cleaned`(표지가 자식에게 간다).
- 되돌리는 비용: 없음.

## D-195 (2026-11-30): ISO 2회차 — 이월 확인(M3·평가 지적 2)과 결과
- **M3 이월(구현하지 않음)**: RSS는 점유(footprint)를 못 본다(D-183·D-186: 702 B 문서가 `ps rss` 1.6 GB에서 멈춘 동안 점유 7.8~8.2 GB, 결과가 성공 ↔ `TooLarge`). 리뷰 재현은 무작위 1.5 GiB를 쥔 자식이 2 s 시점 RSS 283 MB라 `TooLarge`가 아니라 `Timeout`. 폴더 증폭: 폭탄 N개 폴더를 열면 약 N/2 × 9 s 동안 최대 2 × 수 GB 점유(썸네일 크기 256에서 같은 점유가 나는지는 **측정 필요**). 이번 회차 M1(섬네일 낮은 우선순위 한 자리 + 3초)이 그 증폭을 동시 1개·폭탄당 3초로 줄인다(총 약 3N s, 위험이 없어지지는 않는다). **켜는 기본값(D-152·D-158) 전 조건으로 올린다**(오케스트레이터 잠정안, 사용자 확정 아님): ① ISO-1(`svg_tree`가 필터 안 필터를 잰다) ② `footprint`(`phys_footprint`) 기반 점유 감시 ③ Windows Job Object 메모리 한도(`tailview-platform`). 셋 모두 구현은 이월이다. **이로써 설계 8절 Q2("Job Object를 켜는 조건에 넣을지, 추천: 넣지 않는다")의 추천이 뒤집힌다**: 더 보수적인 쪽(켜기 전에 막는다)을 잠정 채택하고 설계 문서에 표시했다. Q2는 여전히 사용자 판단 대기다. 사용자 결정 대기 항목(켜는 기본값)에도 이 조건을 같이 알린다.
- **평가 지적 2**(T1 SVG 시험이 결과 종류를 못 박지 못함, `tests/isolate.rs` `t1_nested_filter_svg`): ISO-1 뒤에 **`TooLarge`로 고정**한다(그때 성공·`Timeout`·`Corrupt`를 받아 주는 완화를 지운다). 지금은 환경 몫이라 고정하지 못한다(D-186).
- **평가 지적 4**(자리 우선순위): D-189(M1)로 해결.
- **시험 수(기능 `avif,svg` 켠 빌드)**: 코어 단위 1,443 → **1,458**(+15: `isolate::` 38 → 52 = RSS 4·프로토콜 4·러너 6, 섬네일 설정 1), 통합 `--test isolate` 27 → **34**(+7: L7 1·L2 2·M1 4), UI `--test worker` 3(그대로). 기본(기능 꺼진) 빌드 코어 단위 1,338 → **1,339**(섬네일 설정 시험 1, 격리 시험은 그대로 "skipped"). Windows는 `cargo check --locked -p tailview-core --features svg --target x86_64-pc-windows-msvc`(+ `--tests --examples`)와 `-p tailview-ui` 시험 컴파일만(avif는 이 Mac에 nasm이 없어 못 했다; `isolate` 모듈은 `svg` 하나만 켜도 컴파일된다). 이 Windows 확인에서 `crates/core/src/editor.rs:190`의 `unused_mut` 경고 하나가 나오는데 이번 변경 밖이고 `-D warnings` clippy만 못 통과시킨다(`./verify.sh --windows`는 check).
- **남은 일**: ISO-1·`footprint` 감시·Job Object(켜기 전 조건), D-189의 자리 대기 전 예약 놓기(c), 앱 제어 채널 상태에 `diagnostics()` 잇기, 재사용 워커·샌드박스(D-188 이월 그대로), Windows 실기기(체크리스트 ISO-W01~W09·ISO-M01~M04).
- 되돌리는 비용: 없음(기록).

## D-196 (2026-11-30): ISO Rust 리뷰 반영(CRITICAL·HIGH 0, MEDIUM 6·LOW 12 중 3건 수정, 나머지 이월)
- **수정**: (1) 자식이 돌려준 원본 크기(`source_width/height`)도 부모의 한 변 한도(`max_side`) 밖이면 프로토콜 위반(`Internal`, 시험 `zero_or_over_limit_dimensions_are_rejected`). 보기 배치에 쓰이는 값이라 부풀릴 수 없게 한다. (2) `tests/isolate.rs` `t6`의 대기 루프에 120 s 보호 시한(러너 스레드가 패닉해도 무한 루프가 되지 않는다). (3) 손자 프로세스: 자식이 **정상 종료한 뒤** 남은 손자는 그룹 kill로 잡히지 않는다(회수 전에만 그룹 kill, 프로세스 그룹 번호 재사용 위험 때문). 부모는 파이프를 기다리지 않고 시한에 돌아오므로 앱은 멈추지 않는다. 한계로 둔다(Windows는 Job Object 이월과 함께).
- **이월(MEDIUM·LOW)**: 100 ms 폴링의 최선 노력 한계(D-183·D-195 M3와 같은 뿌리), 50줄 초과 함수 `run_with`·`supervise` 분할(동작 변화 없는 정리, 다음 손질 때), 시간 상한 시험의 느린 CI 흔들림(여유 근거는 시험 주석), 무제한 `mpsc`·`read_input` 배가 증가·시한 지난 뒤 기동 등 LOW 12건은 `_workspace/gan/ISO/review-rust.md`에 남김.
- 되돌리는 비용: 없음.

## D-197 (2026-11-30): M11b — `Display` 모드의 복사·저장·섬네일 정합(잠정 채택)
- 근거: D-169 "내보내기·섬네일 한계". `Display` 모드의 캐시 픽셀은 모니터 색공간이라 (1) 복사·"보이는 영역 저장"이 프로파일 없는 모니터 색 픽셀을 내보내 다른 앱에서 색이 두 번 보정되고, (2) 섬네일(늘 sRGB)이 큰 이미지와 색이 어긋나고, (3) M11 이전 디스크 섬네일은 변환 전 색이었다.
- **코어 순수 함수 둘**(`color`): `display_to_srgb(px, width, policy, cancel)`(모니터→sRGB, 내보내기)와 `srgb_to_display`(sRGB→모니터, 섬네일 화면용). 둘 다 `Result<Cow<[u8]>, ViewerError>`: **입력을 바꾸지 않고**, 할 일이 없거나(모드가 `Display`가 아님·프로파일 없음·깨짐·RGB 아님·sRGB와 사실상 같음·모양 이상) 실패·외부 크레이트 패닉이면 `Cow::Borrowed`(= 원본 그대로), 바꿨으면 새 버퍼(`Owned`). 오류는 취소뿐이고 그때도 입력은 그대로다. 제자리 변환이 아니라 새 버퍼에 쓰는 이유: 띠 중간에 취소돼도 원본이 안 상하게(spec "취소·실패 시 원본 그대로"). 대가: 변환하는 동안 임시 메모리가 입력 크기만큼 더 든다(전체 크기 복사 때만 큼: 24 MP = 96 MB; 보이는 영역 저장·섬네일은 화면 크기 이하). `to_target`·두 함수가 같은 `display_profile(policy)`(`Display` + 해석됨 + RGB·장치 종류)를 쓴다: 이전에는 `to_target`이 RGB 검사 없이 프로파일을 썼고 이제는 검사한다(회색·CMYK 프로파일이 `Display`로 직접 들어와도 `Srgb`처럼 간다. `load_display_profile`을 거친 값은 원래 통과 못 했다).
- **언제 되돌리나(표지)**: `ColorInfo.display_space`(새 필드, 기본 거짓). `decode::convert_color`가 `to_target`이 `Skipped`가 아니고 `policy.display_active()`일 때만 참으로 둔다. 되돌릴지를 정책만으로 정하면 틀린 경우가 있어서다: 애니메이션 프레임·SVG(인-프로세스)·변환을 못 한 이미지(`Skipped`: HDR 전달 함수·8비트 RGBA가 아닌 버퍼·변환 실패)는 모니터 색으로 바꾸지 않았는데 되돌리면 색이 어긋난다. `Viewer::shown_buffer`가 표지를 같이 돌려주고(애니메이션 포스터는 늘 거짓), `copy_image`(전체 크기)·`visible_image`(`CopyVisible`·`SaveVisible`이 같이 쓴다)가 `ClipImage`를 만든 뒤 표지가 참이면 `display_to_srgb`로 바꾼다. ClipImage를 만드는 곳은 이 둘뿐이라 다른 내보내기 길은 없다(grep). 변환은 UI 스레드에서 돈다(보이는 영역은 화면 크기라 수 ms 이하; 전체 크기 복사는 24 MP에서 약 수십 ms: `to_target`과 같은 비용 등급, 측정은 D-167).
- **정책 전달**: `Viewer::set_color_policy`(시작 때 UI가 `color_policy(&settings)`를 서비스·뷰어·섬네일 UI에 같이 준다; 모니터 프로파일 파일은 한 번만 읽는다). 정책을 바꾸면 다시 시작해야 적용(D-168)은 그대로다.
- **섬네일**: 서비스·메모리 LRU·**디스크 캐시는 항상 sRGB 섬네일**(서비스 설정은 그대로 `ColorPolicy::default()`). `Display`일 때만 UI가 텍스처로 올리는 순간(`thumbs::upload_image`) 사본을 `srgb_to_display`로 바꾼다(작은 이미지라 0.13 ms/장, release·P3; 풀 상한 64장). 다른 모드는 같은 바이트(`Cow::Borrowed`)라 비트 단위로 같다(시험이 올라간 텍스처 픽셀을 직접 본다). 섬네일 위에 ICC→sRGB는 서비스 디코드가 이미 했고, 그 위에 모니터 변환을 한 번만 더한다(이중 변환 없음).
- **디스크 캐시 `VERSION` 1 → 2**: M11 이전에 만든 섬네일은 ICC를 변환하지 않은 색이다. 읽을 때 버전이 다르면 없는 것으로 보고 지우며 오류는 없다(기존 경로). 버전 1의 온전한 파일(검사값까지 맞춰 흉내 낸 것)이 조용히 버려지고 같은 자리에 다시 쓰이는 것을 시험이 본다. 사용자는 폴더를 처음 열 때 섬네일을 한 번 다시 만든다(비용: 장당 디코드).
- **정확도**: sRGB → 모니터 → sRGB 왕복(합성 P3·AdobeRGB, 125색 격자 + 회색 256단계). 근거 있는 허용 오차: 모든 채널이 가장자리(0·255)가 아닌 색은 **±2**, sRGB 색 영역 가장자리(한 채널 0 + 다른 채널 255 근처)는 측정 최대 **±5**(P3의 파랑 채널). 원인은 변환 버그가 아니라 중간값을 8비트로 둔 반올림의 증폭이다(되돌림 행렬 계수 합 ≈ 1.45 × 어두운 채널의 부호화 기울기가 큼): 같은 시험이 라이브러리의 되돌림 결과를 **독립 행렬 참조**가 같은 중간값에서 만든 값과 ±1로 맞춰 보인다(P3). 8비트 출력인 한 줄일 수 없는 한계다.
- **한계(문서화)**: (1) 모니터 색 영역이 sRGB보다 넓으면(P3·AdobeRGB) 모니터 색 중 sRGB 밖의 색은 되돌릴 때 sRGB 가장자리로 잘린다(시험 `a_monitor_color_outside_srgb_is_clipped_not_wrapped`). 그 색을 보려는 사람은 `Display` 모드에서 큰 색 영역을 내보낼 수 없다(내보내기는 늘 sRGB; 프로파일을 박아 내보내는 것은 이월). (2) 모니터 프로파일이 sRGB와 ±1 안으로 같으면 변환하지 않는다. (3) 변환 도중 임시 메모리 한 벌(위). (4) 복사·저장 길에서 원본 ICC는 이미 버려진 뒤라 되살리지 않는다(sRGB로 내보내므로 맞다).
- 시험: 코어 `color_tests` 10건(왕복·독립 참조·잘림·불변 8경우×2함수·퇴화 입력·취소·띠 = 한 번에 변환·적대 프로파일 변이 약 1,000건·`display_active`·디코드 표지), `tests_disk` 1건(버전), `fileops_tests` 2건(내보내기 세 길 × 5경우), UI `tests/export.rs` 5건(앱 전체 길: 설정 → 복사·저장이 원본 sRGB 픽셀(±2), `Srgb`는 비트 같음, 섬네일 텍스처 픽셀, 서비스·디스크 섬네일 sRGB). UI 시험의 모니터 프로파일은 시험 안에서 손으로 만든 ICC v2 행렬형이다(UI 크레이트는 `moxcms`를 직접 쓰지 않는다: 새 의존성 없음). RED 확인: 변환 스텁(원본 그대로)에서 코어 6건·섬네일 버전 1건·fileops 1건·UI 3건이 실패한 것을 보고 구현했다.
- **이월(조용히 빼지 않는다)**: (a) OS 모니터 프로파일 자동 감지·창 이동 시 갱신(D-168 그대로), (b) 색 정책 실시간 전환(재시작 필요, 그대로), (c) 애니메이션 프레임·SVG의 `Display` 변환(표지가 거짓이라 안전하게 sRGB 그대로 보이고 내보낸다), (d) 내보내기에 ICC 프로파일을 박는 것, (e) 실기기: 실제 모니터 ICC로 복사한 이미지를 다른 앱에 붙여 색 비교(체크리스트 M11-02), (f) 섬네일 변환용 실행기 캐시는 만들지 않았다(장마다 만들어도 0.13 ms라 불필요).
- 되돌리는 비용: 낮음(`ColorInfo` 필드 하나·코어 함수 둘·뷰어 한 줄·UI 한 지점·`VERSION` 한 숫자).

## D-198 (2026-11-30): M11b 평가 PASS 9.15·Rust 리뷰(CRITICAL·HIGH 0) 이월 정리(잠정 채택)
- 평가: `sips`와 순방향 ±1, 왕복 ±2(가장자리 최대 ±4), 변이 4건 모두 시험이 잡음. 리뷰 MEDIUM 6건은 동작 결함이 아니라 구조·비용 지적이라 **이월**한다(`_workspace/gan/M11b/review-rust.md`).
- 이월: (1) 정보 창(`app/meta.rs:445`)의 미리보기 섬네일은 `Display`에서 변환하지 않는다. (2) 전체 크기 복사의 sRGB 되돌림이 UI 스레드·취소 불가·임시 메모리 3N(24 MP 약 25~35 ms, 64 MP 약 91 ms): 매우 큰 이미지는 비동기로. (3) `display_space` 표지가 정책에서 다시 유도되고(`set_color_policy` 누락 시 조용히 모니터 색), 변환에 쓴 프로파일 `Arc`를 표지에 담는 구조 개선 + 디코드·섬네일 업로드마다 프로파일 재파싱 제거(행렬형 0.13 ms, LUT형 모니터 프로파일은 실측 못 함). (4) 내보내기 변환 실패·패닉은 오류 없이 모니터 색 그대로 나간다(Never crash 우선). (5) 격리(SVG·AVIF) 경로의 `display_space` 시험은 기능 켠 빌드에 없다(코드로는 부모 `convert_color`가 표지를 정한다). (6) `through_display` 55줄.
- 되돌리는 비용: 없음(기록).

## D-199 (2026-11-30): M13a — 일괄 변환 구조(코어 `convert` + 새 크레이트 `tailview-cli`), 새 의존성 0, AVIF·손실 WebP 미도입(**사용자 판단 대기**)
- **구조**: 코어 `crates/core/src/convert/`(egui 무관)가 옵션(`ConvertOptions`·`OutFormat`·`ResizeSpec`·`Padding`·`OnExists`·`ResizePreset`)·계획(`plan_batch`)·실행(`run_batch`, 작업 스레드 풀)·진행 채널(`Event`)·결과(`BatchReport`·`ItemReport`·`Note`·`SourceFate`)·취소(`CancelToken`)·UI용 손잡이(`ConvertTask`)·입력 모으기(`collect_inputs`)·낡은 임시 파일 청소(`clean_stale_temps`)를 낸다. M13b(대화상자)는 이 공개 API만 쓰면 된다. `crates/cli`(`tailview-cli`, 바이너리 `tailview-cli`)는 코어와 `trash`(휴지통, UI 크레이트와 같은 판)에만 의존한다. **Cargo.lock 변화는 `tailview-cli` 패키지 한 줄뿐**(새 외부 패키지 없음, `image` 기능 추가 없음) → `cargo deny` 영향 없음. CI(`.github/workflows/ci.yml`)는 `./verify.sh`를 부르고 verify는 `--workspace`라 새 크레이트가 빠지지 않는다(`layers`가 `tailview-cli`의 UI 의존도 검사한다).
- **출력 포맷**: JPEG(화질 1~100)·PNG·WebP(**무손실만**)·GIF(정지 한 장)·BMP·TIFF·QOI(전부 `image`가 이미 켠 인코더).
- **AVIF 출력·손실 WebP·"WebP 선명한 YUV" — 미도입, 사용자 판단 대기(잠정안 = 미도입)**. 선택지: (a) 미도입(채택, 잠정). (b) 손실 WebP를 `webp`(libwebp C 바인딩) 크레이트로: 코덱 라이선스·C 빌드(Windows MSVC·크로스) 판정(`codec-license-analyst`)이 먼저다. (c) AVIF 인코더(`rav1e` 순수 Rust, 기능 `avif`로 `image`에): 컴파일 시간·바이너리 크기가 크고 `nasm`·전이 의존성 다수, 라이선스 BSD-2 판정 필요. 근거: spec이 새 의존성(rav1e·libwebp)이 필요하면 넣지 말고 올리라고 했다. 되돌리는(= 나중에 켜는) 비용: 새 `OutFormat` 변형 하나 + `encode.rs` 한 갈래 + 판정·deny 통과(중간).
- **이월(조용히 빼지 않는다)**: (1) "HDR 원본은 HDR AVIF로 저장" — AVIF 미도입에 묶인다. (2) **#L8 HEIC·CLIP 입력 변환** — M10(HEIC)·CLIP 디코더가 아직 없다(변환은 `decode` 경로를 그대로 쓰므로 디코더가 생기면 자동으로 된다). (3) 압축 파일 안 항목 변환은 이번 범위 밖(파일·폴더만). (4) UI 대화상자 = M13b.
- 되돌리는 비용: 낮음(새 모듈·새 크레이트, 기존 코드 변경은 `fileops::TEMP_PREFIX` 상수 하나·`Settings.convert_presets` 필드 하나).

## D-200 (2026-11-30): M13a — 덮어쓰기 안전·충돌·이름·출력 폴더 규칙(잠정 채택)
- **같은 파일 거부(옵션 무관)**: 출력 경로가 입력과 `same_file`(inode·`canonicalize`: 같은 경로·`a/../b`·심볼릭·하드 링크·대소문자 다른 철자)이면 **`Skip`·`Rename`·`Overwrite` 모두** 그 항목을 `SameFile`로 거부하고 나머지는 계속한다(`Rename`은 안전하게 비켜 갈 수도 있지만 spec이 "옵션과 무관"이라 했다). 계획 단계와 **쓰기 직전**에 두 번 본다(계획 뒤 같은 이름이 입력의 링크가 되는 경주: 시험 `an_output_name_that_becomes_a_link_to_the_input_after_planning_is_refused`). 확정은 `fileops::write_new`(임시 → 덮어쓰지 않는 확정)라 입력 바이트는 어떤 경우에도 쓰이지 않는다.
- **충돌 정책**: `Skip`(기본, 쓸 때 `Collision::Fail`이라 계획 뒤에 생긴 파일도 안 덮고 "건너뜀") / `Rename`(` (2)`…, 쓸 때 `Collision::Suffix`) / `Overwrite`(명시 옵션만, `Collision::Replace`: 일반 파일만 원자적으로 교체, 링크·폴더는 거부). `Overwrite`도 **같은 일감의 다른 입력**을 덮지 않는다(`x.jpg → x.png`인데 `x.png`가 입력이면 `SameFile`로 거부).
- **한 일감 안의 이름 충돌(`a.png`·`a.jpg` → `a.webp`)**: 입력 순서대로 **미리** 정한다(병렬 실행이 이름을 다투지 않게 하고 스레드 1·N의 결과를 바이트 단위로 같게 한다): `Skip`이면 뒤의 것을 "건너뜀(앞선 입력이 같은 이름)", `Rename`·`Overwrite`면 뒤의 것이 ` (2)`를 받는다. 같은 이름 판정은 폴더·대소문자·유니코드 정규화(NFC)를 접은 열쇠다(대소문자를 구분하는 볼륨에서는 불필요하게 비켜 갈 수 있다: 안전한 쪽). 같은 입력 파일이 두 번 있으면 한 번만(`DuplicateInput`).
- **이름**: `접두 + 원본 이름 몸통 + 접미 + 확장자`. spec의 "새 확장자"는 **출력 포맷의 확장자**(`jpg`·`png`·`webp`·`gif`·`bmp`·`tif`·`qoi`)로 구현했다(따로 확장자를 고르는 옵션은 두지 않았다: 포맷과 어긋난 확장자는 열리지 않는 파일을 만든다). 접두·접미는 옵션 검증에서 구분자·제어·금지 문자를 거부하고(`validate_file_name`), 항목마다 완성된 이름을 다시 `validate_file_name`(예약 이름·255바이트·끝 점)으로 본다. 원본 이름이 글자가 아니면(Unix 비 UTF-8) 그 항목만 `BadName`.
- **출력 폴더**: 있으면 폴더여야 한다(파일이면 일감 전체 `BadPath`). 없으면 **마지막 한 단계만** 만든다(상위가 없으면 `NotFound`: 오타가 폴더 트리를 만들지 않게). UNC·장치 경로는 거부(Windows). 계획(`--dry-run`)은 폴더를 만들지 않는다. 읽기 전용 폴더는 항목마다 `PermissionDenied`이고 아래 D-201의 연속 실패 상한에서 멈춘다.
- 시험: 변이 확인 7건 중 6건을 시험이 잡았고(계획 same_file 제거·Skip→Replace·검증 제거·연속 실패 제거·Overwrite 보호 제거·원본 변경 검사 제거), 남은 1건(쓰기 직전 same_file)은 위 시험을 더해 잡게 했다.
- 되돌리는 비용: 낮음(정책 한 모듈 `plan.rs`).

## D-201 (2026-11-30): M13a — 쓰기 실패·취소·원본 삭제(잠정 채택)
- **쓰기 실패**(디스크 부족·권한·경로·읽기 전용·폴더 사라짐): 그 항목만 `Failed`, 임시 파일은 `write_new`가 지운다. **같은 종류(`DiskFull`·`PermissionDenied`·`Io`·`NotFound`)가 쓰기 단계에서 5회 연속**(`MAX_WRITE_FAILURES`)이면 일감을 멈추고(`StopReason::RepeatedFailure`) 남은 항목은 `Aborted`(CLI 종료 코드 3). 중간에 성공이 한 번이라도 있으면 세기를 처음부터 다시 한다. 읽기·디코드 실패는 세지 않는다(손상 파일이 많아도 계속). 가짜 `Fs`(`hard_link`·`rename`이 `StorageFull`) 시험: 임시 0·원본 그대로·확정 호출 5회에서 멈춤.
- **취소**(`CancelToken`): 시작 전·항목 사이·디코드 뒤·인코드 뒤·쓰기 덩어리 사이에서 본다. 도중이면 임시 파일을 지우고 `Cancelled`, 끝난 항목은 온전, 원본 불변, 취소 뒤 출력 폴더에 반쯤 쓴 파일이 없다(시험 `cancelling_in_the_middle_of_writing_removes_the_temp_file`: 출력이 한 덩어리 256 KiB보다 큰 무작위 PNG, 임시 파일이 생긴 뒤 단계 콜백에서 취소). 디코드 자체는 중간에 끊을 수 없다(스틸 이미지 디코더는 취소를 보지 않는다): 취소는 디코드가 끝난 뒤에 듣는다.
- **원본 삭제**(`--delete-source`, 기본 꺼짐): **출력을 쓰고 → 다시 열어 크기·디코드(가로·세로 일치) 검증 → 원본이 시작 때 모습(`DeleteTarget`: 경로·크기·mtime·inode)과 같음 → 출력과 같은 파일 아님 → 취소 아님 → `Trasher`(휴지통)** 순서의 모든 관문을 통과한 항목만 휴지통으로 보낸다. 하나라도 어긋나면 변환 결과는 남기고 원본은 그대로 두며 `SourceFate::TrashFailed(오류)`로 알린다(요약·종료 코드 1). 건너뜀·거부·쓰기 실패 항목은 휴지통을 부르지 않는다. 휴지통이 없는 환경·오류도 영구 삭제로 대신하지 않는다(그런 코드가 없다). 쓰기 때 `verify=true`(임시 파일 검사값)도 켠다.
- 되돌리는 비용: 낮음.

## D-202 (2026-11-30): M13a — 픽셀·메타 처리 규칙(잠정 채택)
- **풀 크기만**: 디코드가 상한 때문에 줄여서 열었다면(`Level::Screen`·크기 불일치) 조용히 작은 그림을 내보내지 않고 `TooLarge`로 그 항목을 실패시킨다. 풀 크기 상한은 기존 `Limits`(버퍼 한 장 512 MiB 등)다. 형식은 `Rgba8`만(`Rgba16`·`RgbaF16` 디코드 경로는 아직 없다). 색: 디코드 기본 정책이 ICC를 sRGB로 바꾸므로 **출력은 sRGB이고 ICC를 넣지 않는다**(`Display` 모드 변환은 쓰지 않는다).
- **크기**: 비율 유지(`fit_size`: 정수 연산, 각 변 최소 1), 기본은 **키우지 않음**(`--upscale`일 때만), 최대 변·폭×높이 상자(한쪽만 지정도 됨), 축소·확대는 Lanczos3(곧은 알파는 곱해서 섞어 가장자리가 물들지 않는다: 시험). 출력(여백 포함) 상한: 한 변 32,768(`MAX_OUT_SIDE`)·포맷 한계(WebP 16,383·JPEG/GIF 65,535)·화소 수·바이트(기존 `Limits`). 디코드 전에 두 방향(가로·세로 맞바꿈) 모두 불가능하면 거부하고, 디코드 뒤 실제 방향으로 다시 본다. 프리셋: `ResizePreset`(이름 ≤ 64바이트·폭·높이 1~32,768·방식 `Fit`/`MaxSide`)·최대 32개·이름 중복(대소문자 무시) 금지·**설정 파일에 저장**(`resize_preset = 이름⇥폭⇥높이⇥fit|max` 줄, 읽을 때 개수·이름·값 재검사, 병합 `merge_external` 포함).
- **여백**: 사방 px(0~32,768)·색(직선 RGBA, 투명도 포함). 알파를 담지 않는 포맷(JPEG·BMP·GIF)이면 마지막에 배경색(기본 흰색) 위에 합성하고 **결과에 `AlphaFlattened` 표시**(GIF의 1비트 투명은 보존하지 않는다: 이월).
- **회전값 정리**: 기본으로 EXIF 방향을 픽셀에 반영한다(`fix_orientation` 기본 참). 방향 태그를 그대로 실어 보낼 수 있을 때(`--copy-exif`이고 출력이 JPEG·PNG·WebP이고 원본에 EXIF가 있음)만 `--no-fix-orientation`으로 픽셀을 돌리지 않을 수 있다 — 그 밖에는 방향 정보가 사라지므로 설정과 무관하게 돌린다(시험). 픽셀을 돌리고 EXIF를 복사하면 복사본의 방향 태그를 1로 고친다(`set_exif_orientation`: 머리·IFD·태그 모양을 검사하고 이상하면 복사하지 않고 `Malformed`로 알린다).
- **EXIF 복사**(`--copy-exif`, **기본 꺼짐**: GPS가 따라간다): 꺼낼 수 있는 원본 = JPEG·WebP·PNG, 넣을 수 있는 출력 = JPEG·PNG·WebP(`image` 인코더의 `set_exif_metadata`). 안 되는 조합은 **`Note::MetaNotCopied(이유)`로 보고**한다: 출력이 TIFF·BMP·GIF·QOI(`TargetUnsupported`), 원본이 TIFF·RAW(`SourceUnsupported`: EXIF가 파일 자체의 IFD라 꺼내지 못한다), JPEG에서 65,000바이트 초과(`TooLarge`: APP1 한 조각 한계, `image` 인코더가 길이를 u16로 자르므로 막는다), 깨진 블록(`Malformed`). 원본에 EXIF가 없으면 복사할 것이 없어 표시도 없다. **한계(문서화)**: 복사한 EXIF의 크기 태그(`PixelXDimension` 등)는 고치지 않고, 내장 EXIF 섬네일(IFD1)은 원래 방향 그대로다. "화질값 기록 안 함"은 이월(출력에 우리 표지를 넣지 않는다).
- **#L5 TIFF 여러 쪽 분리 — 이월**: 디코더가 여러 쪽을 풀지 않는다(D-132·D-144·D-157). 첫 쪽만 변환하고 원본이 여러 쪽이면(IFD 고리를 세는 `tiff_page_count`, 상한 4,096) **`Note::FirstPageOnly(쪽 수)`**로 표시한다. 애니메이션(GIF·WebP·APNG)도 첫 프레임만 변환하고 두 프레임 이상이면 `Note::FirstFrameOnly`.
- 되돌리는 비용: 낮음.

## D-203 (2026-11-30): M13a — 병렬·메모리·화면 보호기(잠정 채택)
- **스레드 풀**: `ConvertOptions.jobs`(0 = 자동 = 코어 수 - 1, 1~20 상한). 항목 사이는 독립이고 호출 스레드도 한 몫을 한다(스레드를 못 만들어도 끝난다). 결과(`BatchReport.items`)는 **입력 순서**, 진행 이벤트는 끝나는 순서(항목 번호·`done`/`total` 포함). 항목마다 패닉은 `catch_unwind`로 그 항목의 `Internal`, 스레드 바깥 패닉은 마지막 안전망(나머지 항목은 이어서 한다). 스레드 1·4·8 출력이 **바이트 단위로 같다**(시험 `one_thread_and_many_threads_write_byte_identical_outputs_in_input_order`).
- **메모리 예산(`ConvertEnv::budget`, 기본 1 GiB = `DEFAULT_MEMORY_BYTES`)**: 항목마다 한 번에 **파일 + 디코드 + 방향 사본 + 크기·여백 사본 + 인코드 결과**가 쥐는 최대(머리 정보로 단계별 합의 최댓값; 가로·세로 두 방향 중 큰 쪽)를 `MemoryBudget`(진행 중 항목)에서 예약하고, 자리가 없으면 5 ms 간격으로 기다리며(취소를 본다) 혼자서도 예산을 넘으면 `OutOfMemory`로 그 항목만 실패한다. 그래서 큰 사진은 자동으로 직렬에 가까워지고(24 MP는 약 190 MB라 1 GiB에 약 5장) 작은 사진은 코어 수만큼 돈다. 파일을 읽기 전에(머리 64 KiB로 크기를 알 때) 예약하므로 기다리는 동안 큰 바이트를 쥐지 않는다(머리가 길어 크기를 못 읽는 파일은 파일 + 256 MiB를 먼저 잡고 읽은 뒤 늘린다). **기본값을 앱의 진행 중 디코드 예산(512 MiB)보다 크게 한 근거**: 일괄 변환은 큰 사진 몇 장을 동시에 다루는 일이 본업이고 512 MiB면 24 MP가 2장 남짓뿐이다(P11: 4~5장이 한계). 설정 UI·`--memory`는 이번에 두지 않았다(`ConvertEnv::with_memory`로 코드에서만): 필요하면 M13b에서 설정으로.
- **화면 보호기·잠자기 막기**: `KeepAwake`(코어): macOS는 `/usr/bin/caffeinate -i -w <pid>`를 절대 경로·셸 없이 하위 프로세스로 띄우고(실패해도 변환에는 영향 없음, 우리가 죽으면 `-w`로 스스로 끝남, 끝나면 `Drop`이 죽이고 거둔다), `run_batch`가 `ConvertEnv::keep_awake`(기본 참)일 때 일감 동안 쥔다. **Windows는 `SetThreadExecutionState`가 `unsafe`라 이월**(체크리스트 M13-04: 변환 중 PC가 잠드는지 확인).
- 되돌리는 비용: 낮음.

## D-204 (2026-11-30): M13a — 명령줄 `tailview-cli convert`(잠정 채택)
- **문법**: `tailview-cli convert <입력...> --to <형식> [--out|-o <폴더>] [--quality N] [--max-side N | --resize WxH] [--upscale] [--pad N] [--pad-color RRGGBB[AA]] [--background RRGGBB] [--prefix S] [--suffix S] [--on-exists skip|rename|overwrite] [--delete-source] [--copy-exif] [--no-fix-orientation] [--jobs N] [--recursive|-r] [--dry-run|-n] [--json] [--lang ko|en]`, `--help`(ko·en: `--lang`·`TAILVIEW_LANG`·`LC_ALL`·`LANG`, 기본 한국어)·`--version`·`--` 뒤는 모두 경로. 인자 파서는 **새 의존성 없이 직접**(`ui-egui/src/cli.rs`와 같은 방식): `--옵션=값`·`--옵션 값` 둘 다, 값 자리에 `--…`가 오면 "값 없음", 플래그에 값을 붙이면 `BadValue`, 알 수 없는 옵션·범위 밖·`--max-side`와 `--resize` 동시는 모두 **사용법 오류(종료 코드 2)**이고 아무것도 안 쓴다. `--help`·`-h`는 다른 오류보다 먼저다.
- **입력**: 파일은 확장자와 무관하게 그대로, 폴더는 이미지 확장자 파일만(`--recursive`면 하위 폴더까지, 깊이 32·링크 폴더는 따라가지 않음·항목 수 `MAX_BATCH_ITEMS` = 50,000, 이름은 자연순). 없는 파일 같은 입력 문제는 나머지를 계속하고 **실패로 센다**(종료 코드 1). 폴더가 비었으면 "변환할 파일 없음", 종료 코드 0.
- **종료 코드**: 0 모두 성공(건너뜀 포함) / 1 일부 실패(변환 실패·입력 문제·원본 삭제를 요청하고 못 함·출력 폴더 오류) / 2 사용법 오류 / 3 취소·중단(연속 쓰기 실패 포함).
- **`--dry-run`**: 계획만(`plan_batch`) 보여 주고 **디스크에 아무것도 쓰지 않는다**(출력 폴더도, 낡은 임시 파일 청소도). 거부가 있으면 종료 코드 1.
- **`--json`**: stdout에 **JSON 문서 하나**(자체 작성 이스케이프, `serde_json`은 배포 그래프에 없다): `{"version":1,"dry_run":false,"exit_code":N,"stopped":null|"cancelled"|"repeated_failure:<코드>","truncated":false,"summary":{converted,skipped,failed,cancelled,aborted,trash_failed,bytes_out},"elapsed_ms":N,"items":[…],"input_problems":[…]}`. 항목: `converted`(`output`·`bytes`·`width`·`height`·`notes`[`meta_not_copied:<이유>`·`first_frame_only`·`first_page_only:N`·`alpha_flattened`]·`source_fate`[`kept`·`trashed`·`trash_failed`+`source_error`]) / `skipped`(`reason`·`dest`) / `failed`(`error`(snake_case 종류)·`message`(현지화)) / `cancelled` / `aborted`. `--dry-run --json`은 `action`(`write`·`skip`·`reject`). JSON 모드는 사용법 오류 말고는 stderr에 쓰지 않는다. 사람이 읽는 모드는 항목마다 끝나는 대로 stdout(변환·건너뜀)·stderr(실패·경고)에 한 줄씩 낸다.
- **Ctrl+C = 이월(D-204)**: `std`에는 신호 처리가 없고 `unsafe`·새 의존성(`ctrlc` 등)이 필요하다. spec의 대안대로 **시작할 때 낡은 임시 파일을 치운다**(`clean_stale_temps`: 출력 폴더(없으면 입력들의 폴더)의 `.tailview-tmp-*` 일반 파일 중 마지막 수정이 **10분** 넘은 것만; 다른 프로세스가 쓰는 중인 최근 것은 건드리지 않는다). 따라서 Ctrl+C 직후 바로 다시 실행하면 남아 있다(체크리스트 M13-06). 취소(종료 코드 3)는 UI·라이브러리의 `CancelToken`에서 온다.
- **휴지통**: `--delete-source`는 `trash`(UI 크레이트와 같은 판·같은 macOS `NsFileManager` 방식) — 새 패키지 없음.
- 되돌리는 비용: 낮음(크레이트 하나).

## D-205 (2026-11-30): M13a — P11 처리량 벤치·시험 요약·이월 목록
- **P11**(`docs/design/performance.md`): 24 MP JPEG 20장 → JPEG·PNG·WebP, 스레드 1·2·4·N(=9). 이 Mac(부하 있음, 1회 측정): N에서 **5.3(JPEG)·6.3(PNG)·12.4(WebP 무손실) 장/초**, 4스레드/1스레드 **2.5~2.9배**, 최대 RSS 860~1,827 MiB. 목표는 첫 측정 뒤 정했다(잠정: N에서 ≥ 4 장/초·4스레드가 1스레드의 ≥ 2배·RSS ≤ 예산 2배, **한가한 기계에서 재측정 필요**). 24 MP는 예산(1 GiB)이 약 5장에서 막아 스레드 N이 4보다 크게 늘지 않는다. GIF 24 MP 한 장은 19 s(색 양자화).
- **시험 수**(새로 더한 것): 코어 `convert` 114건(옵션·계획·덮어쓰기 안전 23, 픽셀 계산 15, EXIF 6, 인코드 10, 입력 모으기 8, 화면 보호기 3(macOS 기준), 실행·취소·삭제·병렬·적대 입력·메모리 49) + 설정 프리셋 5건 + 명령줄 라이브러리 36건(파서 12·실행 24 + `main` 0) + 명령줄 이진 8건 = **163건**. 코어 단위 합계 기본 빌드 **1,471**(4 ignored), 기능 `avif,svg` 빌드 **1,590**(8 ignored); `tests/isolate.rs` 34·`--test worker` 3은 그대로. `./verify.sh --windows`: fmt·clippy·test·gpu(건너뜀 0)·control·avif·deny·policy·layers·nocontrol·build·windows·winctl 모두 통과(Windows는 컴파일 확인).
- **이월 요약**: M13b(대화상자·i18n 키·접근성), Windows 화면 보호기(`SetThreadExecutionState`, unsafe), Ctrl+C 신호 처리(D-204), AVIF·손실 WebP·"WebP 선명한 YUV"·HDR AVIF(D-199, 사용자 판단 대기), TIFF 여러 쪽 분리(D-202, 첫 쪽만 + 표시), HEIC·CLIP 입력(M10·CLIP 디코더 이후), 압축 안 항목, GIF 투명 보존, EXIF 크기 태그·내장 섬네일 갱신, 화질값 기록, `--memory` 옵션, 실기기(체크리스트 M13-01~08).
- 되돌리는 비용: 없음(기록).

## D-206 (2026-11-30): M13b — 일괄 변환 대화상자 구조·입력·진행(잠정 채택)
- **구조**: 코어 명령 `ConvertOpen`(`convert.open`, Cmd/Ctrl+Shift+E, 도움말 표 "일괄 변환…")·`ConvertClose`(`convert.close`, Esc: 오류 띠·전체 화면 끝내기보다 먼저)와 `Viewer::convert_open()`만 코어에 있다. 대화상자는 `egui::Modal`로 UI 크레이트에 있다: `app/convert_form.rs`(칸 글자 ↔ `ConvertOptions` 검사, egui 무관) · `convert_ui.rs`(상태·입력 모으기·`ConvertTask` 시작·진행·취소·프리셋) · `convert_view.rs`(그리기) · `convert_control.rs`(제어 채널). **UI에는 디코드·인코드·파일 쓰기 로직이 없다**(`ConvertTask`·`collect_inputs`만 부른다). 열려 있는 동안 코어가 닫기·끝내기·열기·닫기(파일) 말고는 명령을 받지 않아 뒤의 그림이 키로 움직이지 않는다. 다른 창·확인이 떠 있으면(도움말·이름 바꾸기·북마크·파일 관리 설정·사진 정보·선택창·삭제 확인) 열리지 않는다. 이미지가 없어도 열린다(끌어 놓기로 채우려고).
- **입력**: "현재 목록 전체(N장)" 또는 "현재 파일만", 거기에 끌어 놓은 파일·폴더를 더한다. spec의 "현재 폴더"를 **지금 보고 있는 목록**(`Viewer::list`: 폴더 하나일 수도, 하위 폴더 포함·끌어 놓은 묶음일 수도 있다)으로 구현했다: 사용자가 화면에서 본 그 파일들이 변환되고, 디스크를 다시 훑지 않는다(UI 스레드 I/O 없음). 압축 안 항목은 뺀다(코어 범위 밖). 더하는 입력은 작업 스레드에서 `collect_inputs`(폴더는 **하위 폴더를 따라가지 않는다**, 이미지 확장자만, 50,000개 상한·쓸 수 없는 입력 수 표시)로 모은다; 이미 있는 경로는 더하지 않는다. 대화상자가 떠 있을 때의 끌어 놓기는 파일을 열지 않고 입력에 더한다.
- **기본값**: 형식 **PNG**(무손실; JPEG가 기본이면 흔한 JPEG 폴더가 "원본 옆"에서 전부 원본과 같은 파일로 거부된다), 화질 90, 크기 그대로, 여백 없음, 저장 위치 = 각 원본 옆, 접두·접미 없음, 충돌 = **건너뜀**, 원본 삭제·EXIF 복사·확대 꺼짐. 출력이 원본과 같은 파일이 되는 항목은 코어가 `SameFile`로 거부하고 결과 목록에 "원본과 같은 파일"로 보인다(시작 전 미리 보기는 두지 않았다: 계획이 디스크를 만진다).
- **진행**: 작업 스레드의 `ConvertTask` 이벤트를 프레임마다 비워 "변환 중… n / m"과 진행 막대를 그린다(이벤트에는 깨우개가 없어 50 ms 간격으로 다시 그린다). 끝나면 결과를 한 번 꺼내 요약 줄(변환·건너뜀·실패·합계 크기)·취소/중단 줄·휴지통 줄·"건너뜀·실패·알림" 목록(항목별 이유, 실패는 빨강, 상한 1,000줄 중 200줄 표시 + "…외 N개")을 보인다. 취소·연속 실패 중단·휴지통 실패 항목도 요약에 나온다. 계획 단계 거부(출력 폴더 오류 등)는 옵션 화면으로 돌아가 이유를 보인다. 문구는 i18n 키(ko·en, 누락 키·자리표시자 시험 통과); 건너뜀 이유·알림(메타 복사 안 됨·첫 프레임만·첫 쪽만·투명 합성)도 같은 표에 있다(명령줄 `text.rs`와 문장이 같다).
- **환경**: `ConvertEnv::new()`(메모리 예산 1 GiB·`keep_awake`), 휴지통은 앱의 `SystemTrash`와 같은 것(`set_trasher`가 둘 다 바꾼다). 새 의존성 0.
- 되돌리는 비용: 낮음(UI 파일 4개 + 코어 명령 2개).

## D-207 (2026-11-30): M13b — 안전한 값·설정 기억(잠정 채택)
- **원본 삭제는 매번 꺼진 채 열린다**: 설정에 쓰지도 읽지도 않는다(손으로 적어도 무시: 시험). 켜면 칸 아래에 "원본은 완전 삭제하지 않고 휴지통으로 보냅니다. 변환 결과를 다시 읽어 확인한 파일만 보냅니다."가 늘 보인다(코어 D-201의 관문을 그대로 쓴다). **"덮어씀"도 기억하지 않는다**(저장·읽기 모두 건너뜀으로): 켜면 경고 문구("원본 파일은 어떤 경우에도 덮어쓰지 않습니다")가 보인다. 출력 폴더도 기억하지 않는다(경로를 설정에 더 쌓지 않는다, S10).
- **기억하는 것**(`Settings.convert_last: ConvertOptions`, 줄 `convert_format|quality|resize|upscale|pad|copy_exif|prefix|suffix|on_exists`): 읽을 때 값마다 범위·접두 접미 이름 검사를 다시 하고 틀린 줄은 그 값만 기본값으로 둔다. 여백은 사방 같은 값만(색은 흰색). 앞뒤 공백이 있는 접두·접미는 설정 줄 형식 때문에 기억하지 못한다(알려진 한계). 시작하거나 닫을 때 저장 대기에 올린다(기존 저장 경로·`merge_external`). **프리셋**은 D-202의 `convert_presets`를 쓴다: 이름·크기를 칸에서 저장(같은 이름은 바꿈)·고르기·지우기, `validate_presets`(개수 32·이름 중복·값 범위)를 거친다.
- 되돌리는 비용: 낮음.

## D-208 (2026-11-30): M13b — 실행 중 닫기=취소 확인·앱 종료(잠정 채택)
- 변환이 도는 중(`ConvertTask`가 있고 아직 취소 전)에 `ConvertClose`(Esc·닫기·명령)가 오면 `ViewerApp::run`이 가로채 대화상자 안에 "변환을 취소할까요?"를 보인다. **기본 선택은 "계속 변환"**(Enter가 일을 버리지 않는다). "취소하고 닫기"는 `ConvertTask::cancel()`을 부르고 닫는다. 닫힌 뒤에도 작업은 임시 파일을 지우고 끝날 때까지 결과를 받는다(다시 열면 진행 중이면 그 화면, 끝났으면 새 옵션 화면). 확인이 떠 있을 때 Esc는 "계속 변환"이다(키표와 대화상자가 같은 프레임에 Esc를 받아도 결과가 같게 `confirm_drawn`으로 가른다). 취소 버튼은 닫지 않고 "취소하는 중…"을 보인다.
- 앱 끝내기(`on_exit`): 돌고 있으면 취소하고 **최대 3초** 결과를 기다린다(코어가 임시 파일을 지운다). 시험: 종료 뒤 임시 파일 0.
- 되돌리는 비용: 낮음.

## D-209 (2026-11-30): M13b — 제어 채널의 일괄 변환(잠정 채택, D-43과 다른 점)
- 평가자가 종단 시험·스크린샷을 하도록(오케스트레이터 지시, 사용자 확정 아님) `state.convert`(열림·단계·진행·칸 값·요약·항목별 상태: **파일 이름만, 경로 없음**)와 요청 `convert.set`(`키=값` 줄: format·quality·resize=`none|max:N|fit:WxH`·pad·prefix·suffix·on_exists·copy_exif·upscale·out·mode·add·clear_added)·`convert.start`·`convert.cancel`을 더했다(`control` 기능 빌드만; 배포 빌드에는 없다: `nocontrol` 검사). **대화상자를 원격으로 여는 요청은 없다**(D-43 유지: `--ui convert`로만, 코어 명령 `convert.open|close`는 원격 불가). 변경점: 파일을 쓰는 일을 원격이 시킬 수 있다 — 그래서 **`delete_source=true`·`on_exists=overwrite`는 원격으로 켜지 못한다**(`not_allowed`)(원격은 새 파일을 쓰는 일까지만), 쓰기 안전 규칙(SameFile 거부·건너뜀 기본)은 UI와 같은 코어 경로다. 닫혀 있으면 모두 `convert_closed`로 거부한다. 스크린샷: `scripts/shots-convert.sh`(옵션·결과·진행 3장, `_workspace/gan/M13/shots/`).
- 되돌리는 비용: 낮음(`convert_control.rs`·프로토콜 요청 3개).

## D-210 (2026-11-30): M13b — 시험 요약·이월(잠정 채택)
- **시험**: 코어 명령·모달·열기 조건 3 + 설정 마지막 옵션 4(+ 알려진 키 목록 갱신) + UI 대화상자 22(열기·닫기, 안전한 기본값, 실제 변환·원본 불변·요약, 진행, 건너뜀·새 이름, 손상 항목 줄, 취소 → 임시 파일 0, 닫기 확인·계속 변환·취소하고 닫기, 앱 종료, 휴지통(켰을 때만·검증한 항목만), 끌어 놓기, 현재 파일만·빈 대화상자, 잘못된 값, 출력 폴더 상위 없음, 기억, 프리셋, 크기 줄이기, 영어, 접근성·키보드) + 제어 채널 5(기능 `control` 빌드) + 프로토콜 1. 합계 코어 단위 1,479(기본 빌드, 전 1,471)·UI 단위 344(전 322)·`control` 빌드 UI의 대화상자 시험 27. 시험 폴더는 `target/eval-tmp/`.
- **이월(조용히 빼지 않는다)**: (1) 진행 중 현재 항목 이름·단계(`Stage`)·남은 시간 표시 없음. (2) 여백 색·투명 합성 배경색·방향 정리 끄기·작업 스레드 수·메모리 예산 칸 없음(코어·명령줄에는 있다). (3) 변환 전 계획 미리 보기("이 이름들로 저장됩니다") 없음. (4) 결과 화면에 "출력 폴더 열기" 버튼 없음. (5) 프리셋 순서 바꾸기·이름 바꾸기 없음(지우고 다시 저장). (6) 폴더를 끌어 놓을 때 하위 폴더 옵션 없음(명령줄 `--recursive`만). (7) 진행 막대·요약의 화면 낭독기 읽기는 실기기 확인(M13-11). (8) 압축 안 항목·HEIC·CLIP·AVIF 등은 D-199의 이월 그대로. 실기기: 체크리스트 M13-09~13.
- 되돌리는 비용: 없음(기록).

## D-211 (2026-11-30): M13 수정 2회차 — 정보를 잃은 변환은 원본을 지우지 않는다(보안 H-1, 잠정 채택)
- **관문 추가**: 결과에 `Note`가 하나라도 있으면(`Note::loses_information()`: 첫 프레임만·첫 쪽만·투명 합성·메타데이터 못 옮김 **전부**) 원본 삭제를 요청했어도 휴지통을 부르지 않고 `SourceFate::TrashFailed(ErrorKind::InfoLost)`로 남긴다(검증·휴지통 호출 0). 문구: "변환에서 정보가 사라져 원본을 남김"/"Information was lost in the conversion, so the original was kept"(`ReasonInfoLost`, 명령줄·UI 같은 표). 종료 코드는 기존 `trash_failed`와 같다(1). `match`가 빠짐없이라 새 `Note`를 더하면 컴파일이 정하게 한다.
- **알파 합성도 막는다**: 투명 PNG→JPEG는 흔하지만 투명은 되돌릴 수 없다. 사용자 문구("검증한 파일만 휴지통")가 안전하다고 읽히므로 보수적으로 남긴다. 풀고 싶으면 `loses_information`의 한 줄이다.
- 새 `ErrorKind` 2개(`InfoLost`, `WriteDenied`)는 격리 프로토콜 `KINDS` 끝에 붙였다(자식이 낼 수 없는 종류라 `Internal`로 읽힌다). JSON 코드: `info_lost`, `write_denied`.

## D-212 (2026-11-30): M13 수정 2회차 — 임시 파일 청소는 우리 이름 전체 모양만(보안 M-1, 잠정 채택)
- `fileops::is_temp_name`: `.tailview-tmp-<10진>-<10진>-<16진>` 전체가 맞을 때만 참. 쓰기(`temp_name("tmp")`)와 청소(`clean_stale_temps`)가 이 판정 하나를 공유하고, 시험이 "우리가 만든 이름은 판정이 참, `.tailview-tmp-notes.txt`·`-1-2-zz`·`-1-2-3f-4` 등은 거짓"을 고정한다. `.tailview-rename-*`(이름 바꾸기 임시)는 이 판정 밖이다(이월 L-3 그대로).

## D-213 (2026-11-30): M13 수정 2회차 — Rename 계획 상수 시간·취소(보안 M-2, 잠정 채택)
- 계획자가 이름(`claim_key`)별 다음 ` (n)` 번호를 기억한다(확보한 이름은 늘기만 하므로 건너뛴 번호는 다시 비지 않는다). 같은 이름 6,000개: 수십 초(제곱) → 0.3 s(debug). `RefCell` 우회 제거.
- `plan_batch_with(job, &CancelToken)`이 항목 사이마다 취소를 본다(`plan_batch`는 취소 없는 호출). `run_batch`는 계획 도중 취소면 "모든 항목 취소됨 + `Cancelled`" 보고서를 돌려주고 **출력 폴더도 만들지 않는다**(이전엔 폴더를 만든 뒤 취소). 시험 시한 2 s는 느슨한 상한이다.

## D-214 (2026-11-30): M13 수정 2회차 — 일괄 변환의 SVG·AVIF 격리(보안 M-3, 잠정 채택)
- `ConvertEnv::new()`의 격리 기본을 뷰어와 같은 `service::default_isolation()`(공개로 바꿈)으로 한다: 기능 `svg`/`avif` 빌드는 자기 재실행 자식, 기본 빌드는 `InProcess`(동작 불변). UI는 `ConvertEnv::new()`를 그대로 써서 같은 길이다.
- **명령줄은 거부 쪽을 골랐다**: `tailview-cli`는 `--decode-worker`를 모르는 실행 파일이라 `product_env()`가 `InProcess`를 고르고, 코어는 "격리 없음 + SVG·AVIF 입력 + 기능 켜짐"이면 `FeatureOff`("이 빌드에서는 지원하지 않는 형식")로 거부한다(같은 프로세스에서 풀지 않는다). 기본 빌드는 원래 같은 오류라 사용자에게 보이는 동작은 같다. 시험: 환경 기본값(두 빌드), `svg` 빌드의 거부.
- `run.rs` 주석을 사실대로 고쳤다.

## D-215 (2026-11-30): M13 수정 2회차 — 시험이 진짜 휴지통·`caffeinate`를 쓰지 않게(평가 1, Rust M-3, 잠정 채택)
- `ConvertEnv::new()`의 `keep_awake` 기본을 **꺼짐**으로, `with_keep_awake()` 추가. 제품 경로만 켠다: 명령줄 `product_env`, UI `convert_env()`. 명령줄 이진을 부르는 통합 시험은 `TAILVIEW_KEEP_AWAKE=0`을 준다(이 환경 변수는 사용자도 쓸 수 있는 끄기 스위치이고 도움말에는 싣지 않았다).
- UI 시험 빌드의 앱 기본 휴지통은 `system::ForbiddenTrash`(부르면 횟수를 세고 `NoTrash`로 거절). `Harness`가 끝날 때 횟수가 0이 아니면 시험을 실패시킨다("`set_trasher`로 가짜를 꽂아라"). 이 방어를 켠 첫 실행에서 `the_last_options_are_remembered…` 한 시험만 걸렸고(나머지 UI 시험은 이미 가짜를 썼다) 가짜 휴지통을 꽂고 "켜 둔 삭제가 이번 실행에서만 일어났다"를 단언한다. `ConvertUi.env_hook`(시험 빌드 한정)이 단계 훅·환경을 손본다.
- UI 취소·닫기·종료 시험 4개는 시간 경주에서 결정적으로: `Hold`(첫 `Stage::Write`에서 임시 파일이 만들어진 채 문이 열릴 때까지 항목을 붙잡음)로 "진행 중"을 보장한 뒤 취소·닫기를 하고 문을 연다. 입력은 12장×700²에서 4장×16×12로 줄어 모듈 시험이 1.6 s에 끝난다. 코어 `a_spawned_task…can_be_cancelled`는 이름대로 실제 취소하고(첫 쓰기에서 붙잡은 뒤 취소) 결과 기다림에 10 s 시한을 둔다.
- **못 한 것**: `~/.Trash` 목록 비교는 이 환경에서 목록 읽기가 막혀(`Operation not permitted`, macOS 개인정보 보호) 하지 못했다. 대신 위 방어로 UI 시험이 진짜 휴지통을 부르면 실패함을 확인했고, 코어·명령줄 시험은 처음부터 가짜 휴지통을 쓴다(진짜 휴지통 시험은 `#[ignore]`).

## D-216 (2026-11-30): M13 수정 2회차 — 명령줄 출력·쓰기 권한 문구·원자적 `convert.set`·오류 처리(잠정 채택)
- **제어 문자 이스케이프**(평가 2): 사람이 읽는 출력의 모든 이름·경로·사용법 오류의 사용자 입력은 `text::plain`을 거친다: 제어 문자는 `\x1b`·`\n`·`\r`·`\t`·`\x07`, 그 밖의 제어·방향 바꿈 문자는 `\u{202e}`처럼. JSON 모드는 이미 안전해 그대로다.
- **쓰기 권한**(평가 3): 쓰기 단계(`Failure::Write`·출력 폴더 만들기)의 `PermissionDenied`는 `ErrorKind::WriteDenied`("쓸 권한이 없음"/"No permission to write")로 바꾼다(`ViewerError::as_write`). 원본 읽기 권한은 그대로 "읽을 권한이 없음". 연속 실패 상한 대상에도 포함. UI·명령줄이 같은 표를 쓴다.
- **`convert.set` 원자적**(평가 5): 모든 줄을 칸 사본에 먼저 적용해 보고, 하나라도 거절되면 상태·입력 목록을 바꾸지 않는다(입력 모으기 같은 칸 밖의 일은 모든 줄이 통과한 뒤에 한다).
- **`--no-fix-orientation`**은 `--copy-exif` 없이 주면 사용법 오류(종료 2, `UsageError::Requires`): 도움말에 이미 "함께일 때만"이라고 적혀 있다.
- **패닉**(Rust H-1): `ConvertTask`의 항목 밖 패닉은 빈 성공 보고서가 아니라 `BatchError::Internal`이다: 명령줄 종료 1("오류: internal error", JSON `error:"internal"`), UI는 "변환을 시작하지 못함: 내부 오류"를 보인다. 시험을 위해 `ConvertTask::spawn_runner`(크레이트 안 공개)로 실행 함수를 끼운다. `BatchError::Cancelled`도 더했다(계획 중 취소, `run_batch`는 보고서로 바꿔 돌려주고 명령줄 `batch_error`는 종료 3).
- **stdout 쓰기 오류**(Rust M-5): `run_with_env`가 stdout을 포장해 쓰기 오류를 기억하고, 그 밖에 성공(0)이었다면 종료 1로 바꾼다(`BrokenPipe` 포함). stderr는 알릴 곳이 없어 무시. `run`은 제품 환경, `run_with_env`는 환경을 받는다(시험).

## D-217 (2026-11-30): M13 수정 2회차 — EXIF를 못 실을 때 방향·메모리(Rust M-1·M-2, 잠정 채택)
- **방향 태그**: `--copy-exif --no-fix-orientation`에서 방향 태그를 "실어 보낼 수 있다"는 판단을 `can_carry_exif(포맷, EXIF 길이)`(JPEG 65,000 B 상한 포함, `attach_exif`와 같은 함수)로 한다. 못 실으면 픽셀을 돌리고(방향 정보가 사라진 눕힌 그림 방지) `MetaNotCopied(TooLarge)` 알림이 붙는다. 인코더가 상한 안의 블록을 거부하는 드문 경우는 알림(`MetaNotCopied`)이 남을 뿐 다시 인코드하지 않는다.
- **메모리**: `write_new` 바로 뒤에 `drop(reader); drop(encoded)`로 검증이 출력을 다시 읽기 전에 인코드 결과를 놓는다(항목당 최대 3a → 2a). `stage_peak`의 마지막 항이 JPEG·GIF·BMP에서 알파를 뺀 RGB 사본(3/4)을 센다(2a → 2.75a, 시험으로 고정). 출력 `Vec` 증가 순간의 겹침(`with_capacity`)과 `flatten`·`rgb_of` 한 패스 합치기는 이월.

## D-218 (2026-11-30): M13 수정 2회차 — 시험 수·이월(기록)
- **시험**(새로 더한 것): 코어 16(+`svg` 빌드 1) · 명령줄 9 · UI 5(제어 채널 1 포함). 바꾼 것: 코어 `cancelling_before_the_start…`(출력 폴더를 만들지 않음)·읽기 전용 폴더(`WriteDenied`)·`a_spawned_task…`(둘로 나눔), 명령줄 취소 시험, UI 취소·닫기·종료·기억 시험 5개.
- **이월(조용히 빼지 않는다)**: (1) 보안 L-2 제어 채널 `convert.start`가 사용자가 켜 둔 삭제·덮어쓰기를 막지 않음, L-3 UI가 임시 파일을 청소하지 않음·`.tailview-rename-*` 청소 없음, L-4 Windows(하드 링크·8.3 별칭·`identity`), L-5 메모리 예산 1 GiB 고정·`--memory` 없음, L-7 출력 파일 권한이 원본을 따르지 않음, L-8 입력 모으기 상한. (2) 평가 4 오류 문구가 실제 원인과 어긋남(`-o <파일>`의 "허용되지 않는 경로", 0바이트 "지원하지 않는 형식", 덮을 뻔한 입력의 "원본과 같은 파일")·평가 7 불투명 원본도 RGBA로 씀(`has_translucent`로 해결 가능)·평가 8 실제 ENOSPC 위치 주입 시험. (3) Rust M-4 오류 코드를 `Debug` 이름에서 만든 점과 같은 표가 두 곳(`SameFile` 판별이 `detail` 문자열), M-6 큰 함수 둘(`convert_write` 155줄·`parse_convert` 175줄), M-7 설정이 위험 필드를 담은 타입을 쥠, M-8 `grow`의 `Busy` 처리·`reserve_wait` 5 ms 폴링, 그 밖의 LOW(진행 이벤트 순서·`results` 구조·수집 오류 조용히 삼킴 등). (4) 이 환경에서 `~/.Trash` 비교 불가(D-215).
- 되돌리는 비용: 낮음(대부분 한 줄 판정·시험).

## D-219 (2026-11-30): M14 슬라이드쇼 코어 — 주입 시계 타이머와 "준비된 시간만 잰다"(잠정 채택)
- 코어 `slideshow` 모듈(egui 무관): `Slideshow`가 `tick(now, &Probe) -> Tick`을 받는다. 시계를 읽지 않고, `Probe`는 호출자가 매 프레임 알려 주는 화면의 사실(소스·준비됨·실패·모달 열림·목록 수·애니메이션)이다. 시험은 시간을 직접 흘린다.
- **간격은 "준비된 장을 보여 준 시간"만 잰다**: 디코드·로딩 중, 모달 창(도움말·선택창·정보·이름 입력·북마크·설정·변환·삭제 확인)이 떠 있는 동안, 최소화 중, 일시정지 중에는 멈춘다(경과 시간은 보존). 느린 장 때문에 건너뛰거나 몰아서 넘기지 않는다. 절전 복귀 같은 큰 시간 점프는 경과가 간격을 넘어도 **한 번만** 넘긴다(넘긴 뒤 경과 0). 시계가 거꾸로 가면 0으로 본다.
- **사용자 직접 이동**은 명령마다 걸지 않고 "소스가 바뀌었다 = 타이머 처음부터"로 한 곳에서 잡는다(키·휠·클릭·선택창·놓기·열기 모두). 손상 휴지(아래)도 이때 풀린다.
- 간격: 0.1초 단위(반올림), 0.1~600초, 기본 3초. 올리기·내리기 걸음은 1초 미만 0.1·10초 미만 0.5·그 위 5초이고 내릴 때는 한 칸 아래 구간 걸음이라 오르내림이 대칭이다. 줄이면 이미 지난 경과가 있으니 즉시 반영된다.
- 애니메이션: 설정 "한 바퀴 끝나면 넘김"(기본 켬)은 **간격이 지났고 한 바퀴를 끝냈을 때**(또는 60초 상한) 넘긴다(짧은 GIF가 간격보다 먼저 끊기지 않게). 간격이 60초보다 길면 간격이 이긴다. 꺼 두면 간격만. 멈춘 애니메이션·프레임을 풀지 못한 장은 기다리지 않는다. `Playback::passes()` 추가.
- 순서: 목록 순 / 무작위(기존 `random_step` 재사용: 첫 N장은 모두 다르고 이웃 반복 없음; 다음 바퀴는 방금 본 장만 뺀 가방). 끝 동작: 처음부터 반복(기본)/멈춤+알림. 무작위·반복 없음은 한 바퀴(목록 장 수)를 채우면 끝. 한 장뿐이면 반복=그대로 유지, 반복 없음=끝. 0장이면 시작 불가 알림. **폴더를 읽는 중(`scanning`)이면 목록이 2장 미만이어도 끝내지 않고 기다린다**(파일 하나를 연 직후 빈 목록 버그 방지). 두 쪽 보기는 `Next`/`First`를 그대로 불러 쌍 단위로 넘긴다. **웹툰은 시작 불가 알림**(재생 중 웹툰을 켜면 멈춤).
- 목록이 비면(삭제·감시) 일반 슬라이드쇼는 멈춘다, 키오스크는 기다린다(D-224). 되돌리는 비용: 낮음(타이머는 한 파일).

## D-220 (2026-11-30): M14 명령·단축키 — 숫자 키 1~9가 재생 중에만 간격 선택으로 가로챈다(잠정 채택)
- 새 명령 18개(모두 원격 불가): `show.toggle`(F5), `show.pause`(Space), `show.interval_up/down`(Shift+↑/↓), `show.interval_1~9`(숫자 1~9), `show.loop`(Shift+L), `show.order`(Shift+O), `show.progress`(Shift+B), `show.anim_wait`(Shift+W), `kiosk.quit`(Ctrl+Shift+Q). F5는 `input.rs`에 매핑을 더했다(옛 시험은 F6을 "모르는 키"로 쓴다).
- **충돌 규칙**: 스페이스(애니메이션 재생·한 페이지 스크롤·다음 사진)와 숫자 1~9(보기 처리 단계 키 `adjust.*`)는 표 앞쪽의 `show.*`가 **슬라이드쇼가 재생·일시정지 중일 때만** 먼저 걸린다(`enabled = show_active`). 재생이 아니면 기존 키가 그대로다(시험으로 확인). 재생 중에는 보기 처리 단계 키가 가려지지만 보기 처리 창(Y)·초기화는 그대로 쓸 수 있다. 시험의 "공유 키" 표가 14 → 23개가 됐고 옛 시험(`options_tests`·`command/tests`)에 이 예외를 적었다.
- Space 길게 눌러 반복은 이미 막혀 있다(처음 누를 때만). 되돌리는 비용: 낮음(표 행·키).

## D-221 (2026-11-30): M14 설정·명령줄 — 세션 한정 덮어쓰기와 사용법 오류(잠정 채택)
- 설정 저장: `slideshow_interval`(초, 소수 한 자리)·`slideshow_loop`·`slideshow_order`·`slideshow_wait_anim`·`slideshow_progress`. 읽을 때 간격은 0.1~600으로 깎고 손상·모르는 값은 기본값. 다른 창이 바꾼 값은 기존 규칙으로 합친다.
- 명령줄 `--slideshow --interval <초> --kiosk --random --no-loop`: **범위 밖·숫자 아님·값 없음은 깎지 않고 사용법 오류**(종료 코드 2·창 안 열림·stdout 비움·stderr에 이유+사용법). 사용자가 적은 값은 제어 문자·방향 바꿈 문자를 `\x1b`·`\u{202e}` 꼴로 이스케이프(M13 교훈). 충돌: `--interval/--random/--no-loop`는 `--slideshow`나 `--kiosk` 없이 쓰면 오류, `--kiosk`는 경로 없이 쓰면 오류(풀 방법이 없는 잠긴 창을 막는다). 알 수 없는 `--옵션` 경고도 같은 이스케이프. `--` 뒤는 모두 경로.
- 명령줄 값은 **이번 실행만**: `settings.slideshow`에 옮기지 않고, 사용자가 슬라이드쇼 설정을 직접 바꿀 때에야(그때의 전체 값이) 저장된다 — (D-233에서 고침: 사용자가 바꾼 필드만 저장한다.) `--no-loop`는 저장된 "반복"을 끌 뿐 켜지는 않는다(`--loop`는 없다). `--interval`을 두 번 적으면 오류 없이 **마지막 값**을 쓴다(별칭 위에 덧붙이는 관례, D-233; 뒤쪽 값이 범위 밖이면 사용법 오류). 되돌리는 비용: 낮음.

## D-222 (2026-11-30): M14 키오스크 — 허용 목록 하나를 코어 실행 지점에 둔다(잠정 채택)
- `slideshow::kiosk::allows`가 **유일한 허용 목록**: `KioskQuit`·`SlideshowPause`·`Next`·`Prev`·`First`·`Last`. 목록에 없는 명령은 전부 막힌다(새 명령이 생겨도 기본은 막힘). `Viewer::execute`(키·메뉴·제어 채널·끌어 놓기의 공통 지점)가 먼저 거르고, 앱이 스스로 하는 일(경로 해석 뒤 열기·시작 전체 화면·빈 폴더 재시도)만 `Viewer::execute_trusted`를 쓴다. UI의 `run`은 허용 목록에 걸리면 스캔 취소 같은 부수 효과도 하기 전에 돌아간다.
- UI가 `execute`를 거치지 않는 입구도 같은 `kiosk_allows`로 막았다: 끌어 놓기(`handle_drop`, 파일을 읽기 전), 제어 채널의 `file.open`(직접 `open_path`를 부르던 길)과 일괄 변환 요청(`ConvertSet/Start/Cancel`, 응답 `kiosk`). 빈 화면의 열기 버튼·최근 폴더는 키오스크에서 그리지 않는다. 시험이 키·`run`·드롭·제어 요청을 모두 확인하고, 허용 목록 검사를 껐을 때 시험이 실패함을 눈으로 확인했다(변이 시험).
- 시작 상태: 전체 화면+테두리 없음(창 만들 때 `with_fullscreen`·`with_decorations(false)`, 앱도 한 번 더), 커서 늘 숨김, 컨트롤 바·섬네일 띠·스크롤바·사진 요약·상태 줄·진행 막대·오류/알림 배너·포커스 링 없음, 웹툰·두 쪽 보기 끔, 폴더 감시 켬, 슬라이드쇼 자동 시작(첫 이미지가 준비되면; 첫 파일이 손상이면 목록이 알려진 뒤). 일시정지 표시는 키오스크에서도 보인다.
- **종료**: Ctrl+Shift+Q(macOS는 Cmd+Shift+Q 표기 `Ctrl`→`Cmd` — 단 **macOS는 Cmd+Shift+Q를 OS가 로그아웃에 쓰므로 앱에 오지 않는다**: macOS의 실제 종료 키는 Alt+Shift+Q와 Esc 2초 길게, D-232) 또는 Esc 2초 길게(떼면 처음부터; 코어 `HoldKey`, 주입 시계). 일시정지는 Space. 창 닫기 요청(Alt+F4·닫기 단추)은 종료 키가 아니면 `CancelClose`로 무시한다. **OS 수준 키(Cmd+Q·Cmd+Tab·Windows 키)는 막지 못한다** — 체크리스트 M14-05, 이월.
- 앞뒤 이동(방향키·Page·Home/End)은 허용한다(방문자가 넘겨 봐도 해가 없고 타이머가 다시 시작된다). 확대·회전 같은 보기 변경은 막는다(다음 장에서 어차피 초기화됨). 되돌리는 비용: 낮음(목록 한 줄).

## D-223 (2026-11-30): M14 키오스크 세션 한정 — 설정 파일·북마크·썸네일 캐시를 쓰지 않는다(잠정 채택)
- 키오스크이면 저장 폴더를 `None`으로 둔다: 설정 저장(최근 폴더·마지막 본 파일·창 크기·슬라이드쇼 값)·북마크 읽기/쓰기·썸네일 디스크 캐시가 모두 꺼진다. 설정 파일은 `main`이 시작 때 **읽기만** 한다(언어·캐시 크기 등). 시험이 설정 폴더가 비어 있음을 확인한다.

## D-224 (2026-11-30): M14 키오스크 빈 폴더·손상 파일 — 빈 화면 + 3초 재시도, 10번 건너뛰고 10초 쉼(잠정 채택)
- 보여 줄 것이 없을 때(목록 비고 이미지 없고 바쁘지 않음) `Retry`(코어, 주입 시계)가 3초마다 명령줄 경로를 다시 연다. 폴더가 비었다가 새 사진이 생기면 자동 반영되어 슬라이드쇼가 다시 시작한다(`arm`). 도는 중 폴더가 비어도(`close()`가 감시 대상을 지우므로 감시만으로는 못 돌아온다) 같은 재시도가 되살린다. 오류 배너·대화상자 없음.
- 손상 파일: 간격을 기다리지 않고 바로 건너뛰며(일반 슬라이드쇼도 동일) **연속 10번**을 넘으면 10초 쉰 뒤 다시 한다(전부 손상인 폴더에서 바쁘게 돌지 않는다). 한 장뿐인 손상 파일은 다시 디코드를 시도한다. 사용자가 직접 옮기면 쉼이 풀린다. 디코드 패닉은 기존 `catch_unwind`가 그 파일만 실패로 만든다.
- `--no-loop` 키오스크가 끝에 닿으면 멈춘 채 마지막 장을 보인다(자동 재시작하지 않는다 — 끝이 의도다).

## D-225 (2026-11-30): M14 화면 연결 — 화면 보호기 막기는 제품 경로만, 최소화는 일시정지(잠정 채택)
- 화면 보호기·절전 막기: 재생 중일 때만(일시정지·정지에서는 푼다) 기존 `KeepAwake`를 쓰되 슬라이드쇼·키오스크는 `start_display`(macOS `caffeinate -d -i -w <pid>`: 디스플레이 잠자기·화면 보호기까지, D-230), 일괄 변환은 `start`(`-i -w <pid>`: 시스템 유휴 잠자기만)다. **앱의 시작 함수 `keep_awake_start`는 기본 비어 있고** 제품 경로(`from_creation`)만 꽂는다(`TAILVIEW_KEEP_AWAKE=0`이면 끔) — M13 D-215 교훈: UI 시험·평가 스크립트가 진짜 `caffeinate`를 띄우지 않는다(시험은 가짜 함수를 꽂아 시작·해제만 센다). Windows는 `unsafe` 필요 → 이월(D-227).
- 창이 최소화되면 일시정지가 아니라 "시계 정지(suspend)"다: 사용자가 건 일시정지와 섞이지 않고 돌아오면 자동 재개한다. 남은 시간은 보존.
- 진행 막대: 캔버스 아래 3 px 줄(바탕 반투명 검정 + 흰 채움), 재생 중·설정 켬·키오스크 아님일 때만. 일시정지: 오른쪽 위 둥근 판+세로 막대 둘(도형이라 글꼴 의존 없음). 다시 그리기는 막대가 있을 때 `max(간격/화면 폭 px, 100 ms)`(D-229), 없으면 다음 깨우기 시각에 맞춘다. 접근성: 그림 영역 라벨이 상태 줄을 따르므로 "… 슬라이드쇼 재생 중, 간격 3초"가 읽힌다(ko·en 키, 기존 누락 키 시험이 지킨다). 상태 문구에 무작위·반복 안 함이 덧붙는다.
- 제어 채널 `state`에 읽기 전용 `slideshow` 객체(상태·설정·진행·문구·키오스크·전체 화면·보호기 막기)를 더했다(평가·스크린샷용).

## D-226 (2026-11-30): M14 시험 수·검증(기록)
- 코어: 타이머 24(`slideshow::tests`)·키오스크 3(`kiosk_tests`)·뷰어 연동 30(`view::show_tests`: 순서·끝·무작위 한 바퀴·사용자 이동·느린 디코드·큰 점프·모달·최소화·목록 변경·손상·두 쪽·웹툰·애니메이션·허용 목록·트러스티드·3000장 순환 메모리)·설정 3·도움말 1. UI: 헤드리스 21(`app::tests::show`; control 기능 포함)·명령줄 파서 5·실행 파일 통합 2(`tests/slideshow_cli.rs`: 종료 코드 2·stdout 비움·이스케이프). 옛 시험 5개의 공유 키 목록을 D-220대로 고쳤다.
- 스크린샷: `_workspace/gan/M14/shots/01-playing.png`(진행 막대 45%)·`02-kiosk.png`(전체 화면, 컨트롤 없음); 키오스크의 `file.open`·`view.zoom_in`은 제어 채널이 `kiosk`로 거부함을 같은 실행에서 확인. 스크립트: `scripts/shots-slideshow.sh`.

## D-227 (2026-11-30): M14 이월(조용히 빼지 않는다)
(1) Windows 화면 보호기·절전 막기(`SetThreadExecutionState`는 `unsafe`·D-203과 같은 이유). (2) OS 수준 키(Cmd+Q·Cmd+Tab·Windows 키·Ctrl+Alt+Del)는 앱이 막지 못함·다중 모니터 선택(어느 모니터에 뜨는가) — 체크리스트 M14-03·05. (3) ~~명령줄 값이 저장 설정을 덮은 채로 사용자가 다른 슬라이드쇼 설정을 바꾸면 그 값도 같이 저장됨~~ — D-233에서 해소. (4) 슬라이드쇼 전용 설정 창은 없다(키·상태 문구 알림으로만; 메뉴 막대가 없는 앱 구조). (5) 대형 목록(3000장+) 무작위 이동은 `random_step`의 선형 조회 때문에 장당 ~ms(디버그 6 s/6000회) — 기존 코드·성능 목표 밖이라 손대지 않았다. (6) 목록이 2장 미만인 읽는 중에 폴더 읽기가 끝나지 않으면(느린 마운트) 재생은 계속 기다린다.

## D-228 (2026-11-30): M14 보류한 결정(추천안 채택 기록)
- 종료 키 추천안(Ctrl+Shift+Q 또는 Esc 2초, 일시정지 Space)을 그대로 채택. 웹툰 시작 불가 알림 채택. 최소화 시 일시정지 채택(시계 정지 방식, D-225).

## D-229 (2026-11-30): M14 수정 2회차 — 장을 넘긴 직후에도 다음 깨우기를 예약한다(H1, 잠정 채택)
- 원인: `Advance` 직후 타이머는 `counting=false`라 `due_in()`이 `None`이었다. 다음 장이 캐시에 있으면 `show_current`가 동기로 채워 깨울 디코드 결과가 없어, 마우스를 움직일 때까지 그 장에서 멈출 수 있었다(진행 막대를 끈 설정·한 장 반복·두 번째 바퀴에서 특히).
- 고침: `Slideshow::due_in`이 재생 중·가려지지 않음이면 아직 세지 않는 순간(방금 넘김·재개·디코드 대기·손상 쉼)에도 `POLL`(100 ms)을 돌려준다. 모달 창이 떠 있는 동안만 `None`(입력이 깨운다; 틱이 `held`를 기억). 다시 그리기 예약은 `drive_show`(키 처리 전)에서 `draw` 맨 끝의 `schedule_show_repaint`로 옮겼다: 같은 프레임의 키(F5 시작·Space 재개)와 넘김이 끝난 뒤의 상태를 보므로 입력 없이도 다음 프레임이 온다.
- 진행 막대 주기: 50 ms → `max(간격 / 화면 폭(물리 px), 100 ms)`(`bar_period`). 평소 초당 10번 이하, 600초 간격에서는 ~3번. 되돌리는 비용: 낮음.

## D-230 (2026-11-30): M14 수정 2회차 — 슬라이드쇼·키오스크는 `caffeinate -d -i`(H2, 잠정 채택)
- `caffeinate -i`는 시스템 유휴 잠자기만 막고 화면 꺼짐·화면 보호기는 `-d`가 막는다. `KeepAwake::start_display()`(`-d -i -w <pid>`)를 만들어 제품 경로의 `keep_awake_start`에 꽂았다. 일괄 변환(M13)은 `start()`(`-i -w <pid>`) 그대로(화면은 꺼져도 되는 작업). 인자는 순수 함수 `caffeinate_args`로 만들어 시험하고, 시험은 진짜 `caffeinate`를 띄우지 않는다(수명 관리는 `sleep` 가짜 프로그램으로). 실기기에서 `pmset -g assertions`에 `PreventUserIdleDisplaySleep`이 보이는지 M14-02에 적었다. Windows는 여전히 이월(D-227 (1)).

## D-231 (2026-11-30): M14 수정 2회차 — "키오스크인가"는 코어 한 곳, 신뢰 입구는 좁게(M1, 잠정 채택)
- UI의 `is_kiosk()`는 코어 `Viewer::kiosk_active()`를 읽는다(별도 표시 제거). 종료 키 길게 누르기·재시도 시계는 늘 있는 `KioskState`가 들고 키오스크일 때만 돈다(그래서 코어만 켜도 잠금이 반쪽이 되지 않는다).
- `open_path`는 맨 앞에서 허용 목록(`Command::Open`)을 보고 키오스크면 거부한다(열기 단추·최근 폴더·끌어 놓기·제어 채널·`Effect::OpenPath`가 모두 이 입구). 앱이 스스로 여는 두 곳(시작 때 명령줄 경로·빈 폴더 재시도)만 `open_path_trusted`. 코어 `execute_trusted`는 임의 명령을 받지 않고 `Open`·`Drop`·`ToggleFullscreen`만 실행한다.
- 허용 집합 전수 시험: 코어 `kiosk_tests`는 `COMMANDS` 전 행과 인자 변형 목록(`command::tests::every_command`, 181개)을 돌며 허용이 정확히 6개(`kiosk.quit`·`show.pause`·`nav.next/prev/first/last`)임을 단정, UI는 키오스크 하네스에서 표의 나머지 모든 행을 `run`으로 불러 아무것도 바뀌지 않음을 단정한다. 새 명령이 생겨 허용 집합이 바뀌면 시험이 깨진다.

## D-232 (2026-11-30): M14 수정 2회차 — macOS 키오스크 종료 키(M3, 잠정 채택)
- macOS는 Cmd+Shift+Q를 OS가 앱보다 먼저 가로채 로그아웃 창을 띄운다. 종료 키는 **Ctrl+Shift+Q(Windows)** 또는 **Alt+Shift+Q(어디서나; macOS의 보조 키)** 또는 **Esc 2초 길게(어디서나, 가장 확실)**. `kiosk.quit` 행에 Alt+Shift+Q를 더했고 도움말 문구가 macOS의 Cmd+Shift+Q는 로그아웃 키라고 안내한다. 실기기: M14-05(Option+Shift+Q가 macOS에서 앱에 오는지).

## D-233 (2026-11-30): M14 수정 2회차 — 명령줄이 덮은 값은 저장하지 않는다·`--interval` 중복(M2, 잠정 채택)
- 설정 저장 때 `SlideshowSettings::with_changes`가 사용자가 **바꾼 필드만** 저장된 설정에 옮긴다(명령줄 간격·순서가 다른 필드를 바꿀 때 딸려 저장되던 D-227 (3) 해소). `--interval`을 두 번 적으면 마지막 값(오류 아님, 뒤쪽이 틀리면 오류).

## D-234 (2026-11-30): M14 수정 2회차 — 키오스크의 손상 쉼 동안 마지막 정상 장을 보인다(잠정 채택)
- 손상 파일이 연속 10번을 넘어 10초 쉴 때(D-224) 키오스크는 빈 화면 대신 **마지막으로 정상 표시한 장**으로 돌아가 쉬는 동안 보여 준다(`Slideshow::take_rest_target`·`adopt_source`, 뷰어가 이동). 쉼이 끝나면 그 장을 간격만큼 보이고 이어서 돈다. 정상으로 보인 장이 없으면 옛 동작(빈 화면), 일반 슬라이드쇼는 옛 동작(손상 장의 오류 배너).

## D-235 (2026-11-30): M14 수정 2회차 — 시험의 시간 의존 제거·이월
- 시험: UI 시험의 슬라이드쇼 시계는 만든 때 + `skew`만 간다(실제 시간이 새지 않음: `tick_secs(1.9)` 같은 여유 100 ms 문제 해소). 끌어 놓기·전부 손상 시험은 짧은 고정 대기 대신 "해석이 시작조차 안 됨"·프레임마다 불변 조건을 단정한다. `tests/slideshow_cli.rs`는 자식에 10초 시한을 두고 넘으면 죽여 오류로 돌려준다(회귀해도 진짜 전체 화면 창이 시험을 멈추지 않는다).
- 이월(조용히 빼지 않는다): (1) 키오스크에서 일시정지가 영원히 풀리지 않고 화면 보호기 막기도 풀림(M4: 자동 재개 60초 같은 결정 필요). (2) 무작위 순환 비용 O(n)/장(L1, 10만 장 규모는 바퀴 경계에서 수십 ms). (3) 간격 0.1초는 초당 10번 전체 화면 교체(WCAG 2.3.1; 최소값·경고 결정 필요, L2). (4) 같은 프레임에 간격 만기와 사용자 `Next`가 겹치면 두 장 넘어감(L3). (5) `Command::id()`의 `SlideshowInterval(_)` 와일드카드·`TAILVIEW_KEEP_AWAKE`가 `0` 외 값을 켬·모달이 열린 동안 Space·숫자 키가 슬라이드쇼를 먼저 만짐·Esc 길게 누르는 중 표시 없음·`scripts/shots-slideshow.sh`의 `trap`이 앱을 거두지 않음(L4·L5·L7·L8·L9).
- 검증(기록): `./verify.sh --windows` 통과, 시험 4148 → 4192개(+44: 코어 타이머 깨우기 4·설정 변경분 1·키오스크 전수 2·뷰어 연동 5·awake 인자 5(옛 3 대체), UI 깨우기·막대 주기·단일 진실·입구·저장·전수 8 등). 변이로 확인: 깨우기를 `None`으로 되돌리면 코어 5·UI 4개가 실패, 허용 목록에 `MetaOpenMap` 추가는 전수 시험 2개가 잡고, `open_path` 검사 제거는 UI 2개가 잡는다.

## D-236 (2026-11-30): M15 단축키 사용자 지정 — 코어 `KeyOverrides`, 입력·도움말이 한 곳(잠정 채택)
- 기본 표(`COMMANDS`) 위에 명령별 덮어쓰기: 덮어쓴 명령은 기본 키를 모두 잃고 지정한 키만 갖는다(빈 목록 = "끔", 초기화 = 항목 삭제). 한 명령 최대 4키. 키맵(`KeyOverrides::keymap`)·도움말(`help_rows_with`)·UI 목록이 모두 `keys_for` 한 곳에서 나온다(시험: 표시된 키 ⇔ 동작하는 키 양방향 대조). 안 바꾸면 기본 키맵과 모든 모드·키에서 동일(시험).
- 충돌 = 같은 모드에서 이미 다른 명령이 쓰는 키(보고는 표에서 앞선 명령). 예외: 기본 표가 이미 겹쳐 쓰는 키(방향키 패닝/이전·다음 등)를 **그 명령이 기본으로 되돌려 받는 것**. 새 겹침은 만들 수 없다. 전수 시험: 모든 명령 A × 다른 명령 B의 기본 키.
- 예약: Esc(보조키 없이)와 `kiosk.quit`의 키는 지정 불가. Esc가 걸린 명령은 덮어써도 Esc를 잃지 않는다. `kiosk.quit`는 덮어쓸 수 없다(`Locked`). 키오스크 허용 목록은 `Viewer::execute`가 거부 기본으로 지키므로 키맵이 무엇을 가리켜도 풀리지 않는다(M14 `allows` 그대로, 시험). 환경 설정 열기(`ui.preferences`, Cmd/Ctrl+,)는 키오스크에서 막힌다.
- 설정 저장: `bind = <id>\t<키>…` 줄(키 이름은 `primary+shift+alt+<키>`, 플랫폼 무관). 읽을 때 항목별 복구: 모르는 명령·못 읽는 키·키 5개 이상 항목 무시, 같은 명령 중복은 뒤의 것, 충돌·예약 키는 버림(전부 거부되면 "끔"이 아니라 기본 유지), 512바이트 넘는 줄 무시. 마우스(휠·가운데 단추)는 이번에 지정 불가(**이월**). 입력 쪽: F1~F12 전부 egui→코어로 매핑.
- 되돌리는 비용: 낮음(`bind` 줄만 지우면 기본). 새 명령 `ui.preferences`(Effect::ShowPreferences) 추가.

## D-237 (2026-11-30): M15 설정 내보내기·가져오기(잠정 채택)
- 형식: 고정 머리(`export_version`·`export_history`·`export_length`·`export_checksum`=FNV-1a 64, 손상 검출용이지 서명 아님) + `---` + 설정 본문. 머리는 우리가 쓴 모양 그대로여야 한다(주석·모르는 줄 거부). 전체 상한 64 KiB+512, 제어 문자(\n·\t 외)·비 UTF-8·버전·길이·검사값·본문 형식 중 하나라도 틀리면 통째로 거부(부분 적용 없음). 시험: 한 글자 변경·모든 지점 잘림이 전부 거부.
- 가져오기는 검증 → 적용 설정 계산 → 현재 설정 백업(`settings.import-backup.txt`, 하나만 유지) → 원자적 저장. 기계마다 다르거나 위험한 값은 **내보내지도 가져오지도 않는다**: 외부 편집기(실행 파일 경로), 보관함 경로·옮기기 모드, 모니터 프로필, 메모리 상한(`max_buffer_bytes`·`max_pixels`), 원본 삭제(변환 마지막 옵션은 원래 안 읽음). 최근 폴더·마지막 본 이미지·창 위치는 내보낼 때 선택(기본 제외)이고 파일에 없으면 지금 값을 둔다.
- 앱 안에서 가져오면 **다시 시작해야 적용**된다: 실행 중 화면(보기 옵션·슬라이드쇼·키맵 등)을 반쯤 바꾸지 않고, 그 세션은 이후 저장을 멈춘다(메모리의 옛 값이 가져온 파일을 덮지 않게). 되돌리기: 백업 파일을 `settings.txt`로 복사. 명령줄 `--export-settings <파일>`(있는 파일은 덮어쓰지 않음, 종료 코드 1)·`--import-settings <파일>`: 창 없이 끝나고 출력에 경로·파일 이름을 넣지 않는다(0 성공, 1 실패, 2 사용법). GUI 내보내기는 OS 저장 대화상자가 덮어쓰기를 물었으므로 교체한다.
- 원자 쓰기는 `store.rs`의 `write_atomic`로 합쳤다(덮어쓰기 금지는 하드 링크로 틈 없이, 링크 불가 파일 시스템이면 없을 때만 rename).

## D-238 (2026-11-30): M15 OS 통합 = 생성물만(잠정 채택)
- 코어 `os_integration`(순수 문자열): Windows `.reg` 설치·제거(HKCU 전용, **기본 연결을 바꾸지 않는다**: `OpenWithProgids` 후보 + 기능 등록(기본 앱 목록) + `SystemFileAssociations`의 우클릭 "꼬리뷰로 열기"·"꼬리뷰로 변환…"), macOS `Info.plist`(문서 유형, `LSHandlerRank=Alternate`) 생성, "꼬리뷰로 변환…" Quick Action(`.workflow`: 고정 템플릿, 파일 경로는 셸 인자 `"$@"`로만, 앱은 번들 id로 찾음 `open -b`). `.reg`는 UTF-16LE+BOM+CRLF로 쓴다.
- 입력 검증(주입 거부): 실행 파일은 `C:\…\이름.exe`(드라이브 글자, `..`·빈 구간·`" % / < > | * ?`·제어·방향 바꿈 문자 거부, 240자), 번들 id·버전·확장자도 허용 글자만. 이스케이프로 때우지 않고 만들지 않는다.
- 확장자는 디코더 표(`IMAGE_EXTENSIONS`)+사용자 규칙. 시험: 골든 파일(`os_integration_golden/`), 제거 = 설치의 정확한 역(키·값 집합 비교, 남의 `OpenWithProgids` 값은 안 건드림), 확장자 = 표, plist 키·태그, **패키징 스크립트가 손으로 쓴 plist 없이 생성기를 쓴다**(`package-macos.sh`는 이제 `tailview-cli os-integration plist`로 `Info.plist`를 만든다. `LSMinimumSystemVersion=11.0`(잠정)·`NSHighResolutionCapable` 추가 — 번들 서명 영향은 M15-04에서 확인).
- `tailview-cli os-integration print|plist`: 파일만 쓰고(하나라도 있으면 `--overwrite` 없이는 아무것도 안 씀) 레지스트리·LaunchServices는 건드리지 않는다. `--convert`(앱): 첫 이미지가 뜨면 변환 대화상자를 연다(우클릭 "변환…"이 쓴다). 실제 등록·해제는 실기기 체크리스트 M15-01~05. 되돌리는 비용: 낮음(생성물 삭제; 등록한 쪽은 제거 `.reg`).
- 이월: Quick Action 여러 장 선택(첫 장만 넘어감), `document.wflow`의 실제 Automator 호환(기기 확인 M15-05), 설치기(MSI/NSIS)·기본 앱 지정 UI.

## D-239 (2026-11-30): M15 #A9 확장자 규칙·#A2 `--pos/--size`·#D7 창 위치·#D9 렌더러(잠정 채택)
- 확장자 규칙(`ExtRules`): 추가·무시 각 최대 32개, 소문자 ASCII 영숫자 1~16자, 점 제거·중복 제거, **무시 > 추가 > 기본 표**. `is_image_path`가 프로세스 전역 규칙을 보므로 폴더 스캔·압축 목록·끌어 놓기·변환 수집이 모두 따른다(압축 안: 같은 함수). 전역이라 창을 만드는 제품 경로(`from_creation`)와 환경 설정 변경 때만 바꾸고, 바꾸면 폴더 감시에 재훑기를 요청한다. 디코더가 못 푸는 추가 확장자는 평소의 "열 수 없음"(시험). 한계(shortcut): 전역 상태라 시험은 겹치지 않는 확장자만 쓰고 한 번에 하나씩(뮤텍스) 돈다. 압축 안 적용은 같은 함수 공유로 보장하되 별도 압축 시험은 안 만들었다.
- `--pos X,Y`(|값| ≤ 100000)·`--size W,H`(200~16384)·`--renderer auto|metal|dx12|vulkan|gl`(이 OS에 없는 값은 사용법 오류): 잘못된 값은 종료 코드 2, 창 안 열림, 출력은 제어 문자 이스케이프. 명령줄 값은 저장하지 않는다(위치·크기 모두).
- 창 위치(D7): 설정 `remember_window`(기본 켜짐)·`window_pos`(논리 좌표). 순수 함수 `fit_on_screens`(여러 모니터 목록 → 잡을 수 있는 최소 겹침 아니면 주 모니터 안으로)는 시험까지 마쳤지만, eframe은 창이 뜨기 전에 모니터 목록을 주지 않아 시작 직후에는 주 모니터 크기만 안다. 그래서 **첫 프레임에 한 번, 주 모니터에서 모니터 크기의 2배 넘게 먼 위치(`is_stray`)일 때만** 주 모니터로 옮긴다(옆 모니터의 창을 잘못 끌어오지 않으려는 보수적 타협). 완전한 다중 모니터 보정은 **이월**(M15-08에서 확인).
- 렌더러(D9): 설정 `renderer`(읽을 때 이 OS에 없으면 자동), `wgpu_backends` 매핑(시험), 일반 탭 선택(다시 시작해야 적용 안내), 시작 실패 시 자동으로 한 번 재시도. 환경 설정에 "일반" 탭 추가.
- #A2 바로가기: 심볼릭 링크는 이미 열린다(시험, unix). **이월**: macOS 별칭(Finder alias, 북마크 데이터)·Windows `.lnk`(이진 파서 = 적대적 입력)는 이번엔 안 한다.

## D-240 (2026-11-30): M15 ARM64·이번에 하지 않은 것(이월 기록)
- #N7: `verify.sh --windows`에 `aarch64-pc-windows-msvc` `cargo check`를 **타깃이 설치된 경우에만** 도는 선택 단계(`winarm`)로 넣었다(이 PC엔 타깃이 없어 "건너뜀"으로 통과 — 즉 **ARM64 컴파일은 아직 확인하지 못했다**). CI 초안(`ci.yml`)에는 타깃을 직접 설치해 도는 단계를 추가했다(미실행).
- 이월(이번엔 하지 않음): #N4·#N5(R2 조사 선행), #D10 효과음(오디오 의존성), #K9 바탕화면(Windows unsafe), #K10 인쇄, **#D2 컨트롤 바 자동 숨김**(예산상 시작 전에 포기), 마우스 단축키 지정, 설정 가져오기의 실행 중 즉시 적용(재시작 방식), 키 지정 UI의 "한 번에 여러 키 녹음"(지정·추가 버튼으로 대신), 압축 안 확장자 규칙 전용 시험, 다중 모니터 완전 보정, 별칭·`.lnk`.
- 시험 시간 의존 없음: 확장자 전역 규칙 시험은 뮤텍스로 직렬화하고 기본 확장자를 무시하지 않는다(처음 시도에서 PNG를 무시해 병렬 아카이브 시험이 흔들린 것을 고쳤다). 임시 파일은 `target/eval-tmp/`(CLI 시험)·시스템 임시 폴더(코어 `TempDir` 기존 관례)이며 끝나면 지운다.

## D-241 (2026-11-30): M15 수정 2회차 — 가져오기 백업은 디스크 원본 그대로·내보내기는 기본값을 조용히 내지 않는다(평가 HIGH, 보안 M-2, 잠정 채택)
- 가져오기(`import_into`)는 검증을 마친 뒤 **디스크의 `settings.txt` 바이트를 그대로** `settings.import-backup.txt`로 원자적으로 복사한다(손상·다른 버전·비 UTF-8 원본도 보존, 최대 16 MiB). 원본이 없으면 백업하지 않고(`Imported.backed_up=false`) 안내문도 "백업했다"고 하지 않는다. 원본을 읽을 수 없거나(폴더·FIFO·권한) 백업을 쓰지 못하면 **저장 전에 중단**한다(`Io`, 디스크 불변). 앱 안 두 번째 가져오기의 백업도 이제 디스크 상태다(L-7 해결).
- `--export-settings`는 저장된 설정 파일을 읽는다(`load_for_export`): 없으면 `NoSettings`, 손상·다른 버전·너무 큼이면 `OwnUnusable`, 설정 폴더를 못 정하면 `Io` — 모두 종료 1, 파일을 쓰지 않는다(앱 안 내보내기는 메모리의 지금 설정이라 해당 없음).
- 시험: 손상·다른 버전·비 UTF-8·거대 원본의 바이트 대조, 원본 없음, 원본이 폴더, 백업 이름이 폴더, FIFO(unix), CLI 문구·종료 코드.

## D-242 (2026-11-30): M15 수정 2회차 — 가져오기가 개인정보 켜기를 따르지 않는다·기록 항목·무시 목록(보안 M-4, 평가 MED, 잠정 채택)
- 가장 작은 안전한 해법: 검사값은 위조할 수 있으므로 파일을 믿지 않는다. `recent_enabled`·`thumb_disk_cache`(섬네일 디스크 캐시)·`convert_copy_exif`(GPS 포함 EXIF 복사)는 가져와도 **끄는 쪽만** 반영하고 켜기는 지금 값을 유지한다(`apply_import`가 `&=`). 기존 규칙(편집기·보관함·프로필·메모리 상한·원본 삭제)과 함께, 파일에 있었지만 반영하지 않은 항목은 `Imported.ignored`(설정 키 이름)로 돌려주고 결과 안내문에 "무시한 항목: …"으로 보인다(파일 값이 기본값도 지금 값도 아닐 때만 나열해 평범한 가져오기는 목록이 비어 있다). 미리보기·확인 대화상자는 만들지 않았다(이월 가능).
- `export_history=false` 파일의 `recent`·`last_seen`·`window`·`window_pos`는 `parse_export`가 지운다 → 기존 최근 폴더·창 위치 보존.
- 확장자 추가 목록의 실행 형식 거부는 D-244.

## D-243 (2026-11-30): M15 수정 2회차 — 패닉·FIFO·방향 바꿈 글자·`--옵션=값`·키 캡처 (보안 M-1·M-3·L-8·L-6·N-1, 평가 MED, 잠정 채택)
- `parse_pos`: `abs()` 대신 `(-POS_LIMIT..=POS_LIMIT).contains`(i32::MIN 패닉·범위 우회 제거). x·y 양쪽 `±2^31` 시험, 가져오기·설정 읽기·`--pos` 경로 모두.
- 가져오기 파일·원본 열기는 `open_regular`(Unix `O_NONBLOCK` + 열린 핸들 `is_file`, 기존 S3 방식)로 열고 `take`로 상한 읽기. FIFO 시험(코어 + 실제 바이너리 `--import-settings fifo`, 10초 한도).
- `os_integration::unsafe_char`(제어 + 방향 바꿈 + 제로폭·줄/문단 구분·소프트 하이픈·BOM)를 설정 읽기의 `line_safe`와 가져오기 거부 검사(`parse_export`)가 함께 쓴다. 기존 설정 파일의 그런 글자가 든 값은 이제 무시된다(의도).
- GUI 명령줄이 `--pos=…`·`--size=…`·`--renderer=…`·`--export-settings=…`·`--import-settings=…` 꼴을 읽는다(틀린 값은 종료 2·창 안 열림). `--` 뒤는 경로. 모르는 `--옵션`은 이전처럼 경고 후 창을 연다. `--interval=값` 꼴은 **이월**.
- 키 캡처는 창을 닫을 때(닫기 단추)와 열 때 풀린다.
- 시험 하니스 방어: `m15_cli.rs`는 실행 전에 `TAILVIEW_SETTINGS_DIR`가 실제 사용자 설정 폴더 아래이면 실패한다(주입이 없으면 존재하지 않는 폴더).

## D-244 (2026-11-30): M15 수정 2회차 — OS 통합 입력 보강·확장자(보안 L-1·L-2, 잠정 채택)
- Windows exe 경로: 드라이브 글자 뒤 `:`(대체 스트림)·구간 끝의 공백/점·장치 이름(CON·PRN·AUX·NUL·COM1~9·LPT1~9, 확장자가 붙어도)·유니코드 제로폭/구분 글자 거부.
- 확장자 추가 목록에서 실행·스크립트·바로가기·설치 형식(exe com bat cmd scr pif lnk url reg msi msp ps1 psm1 vbs vbe js jse wsf wsh hta dll sys cpl jar inf scf app command sh dmg pkg appx gadget)을 거부한다(무시 목록은 상관없음). 버린 항목은 원문 그대로 돌려주고(`ExtRules::parse_report`) `tailview-cli`가 stderr로, 환경 설정이 상태 줄로 알린다(조용히 사라지지 않음). 종료 코드는 0.
- 제거 `.reg`의 확장자는 `removal_extensions` = **기본 표 전체 + 사용자 추가 목록**(무시 목록은 적용하지 않음)이라 설치 때와 무시 목록이 달라도 설치한 키가 남지 않는다. 한계: 설치 때 쓴 추가 목록과 다른 추가 목록으로 제거 파일을 만들면 빠진 추가 확장자 키는 남는다(같은 `--extra-ext`를 다시 줄 것).

## D-245 (2026-11-30): M15 수정 2회차 — 이월(이번에 고치지 않음)
- 평가 #7 단축키 탭 레이아웃 폭·Esc 행의 "끔" 숨김·충돌 경고 강조, #9 확장자 칸이 글자마다 적용·재훑기(포커스 잃을 때 적용으로) 및 시험의 재훑기 단언, #10 `fuzzing-plan.md`에 M15 입력 경로 추가·CRLF 내보내기 파일 거부 문서화.
- 보안 L-3 `os-integration print --out` 중간 폴더 링크 추종, L-4 링크 불가 매체에서 `write_atomic` 틈, L-5 `keys_for` 호출당 전체 계산(키맵 캐시), L-9 `os-integration plist` 표준 출력 쓰기 오류 무시, M-3의 나머지(GUI 가져오기를 작업 스레드로), `clippy::arithmetic_side_effects` 검토, 가져오기 미리보기·확인 대화상자.
- TDD 기록: 시험을 구현보다 먼저 썼지만 **실행해서 RED를 확인한 것은 키맵 되돌리기 충돌과 `parse_pos`(i32::MIN 패닉) 둘뿐**이다. 나머지(백업·FIFO·기록 무시·개인정보·방향 바꿈·확장자·exe 경로·CLI `=` 꼴·키보드 지정 흐름·캡처 해제·키오스크 단언)는 새 API가 있어야 컴파일되거나 구현과 함께 써서 GREEN만 확인했다. 키오스크 단언은 상태 전체 비교 + 같은 키가 키오스크 밖에서는 상태를 바꾼다는 대조 시험을 추가했다(`rotation`이 `Orientation`이라 뒤집기도 담지만 대조가 없어 무의미할 수 있었다).

## D-246 (2026-11-30): M15 재평가 PASS 8.1 — 마지막 수정과 이월(잠정 채택)
- 재평가 지적 1(MEDIUM)은 커밋 전에 고쳤다: 기존 `settings.txt` 자리에 FIFO가 있으면 시작·가져오기·내보내기가 `store::read_file`의 `File::open`에서 멈췄다. 이제 `read_file`도 `transfer::open_regular`(O_NONBLOCK + 일반 파일만)를 쓰고 FIFO는 "쓸 수 없음"이다. 시험 `a_fifo_in_place_of_the_settings_file_never_hangs_loading_or_exporting`.
- **이월**: (a) 방향 바꿈 글자와 함께 U+200C·U+200D(제로폭 비결합·결합자)도 거부 목록에 있어, 이모지 연속·페르시아어 같은 폴더 이름은 설정 읽기에서 최근 폴더·마지막 본 이미지 항목이 조용히 버려진다 — 이름이 정상적으로 쓰는 ZWJ/ZWNJ만 풀고 RLO·제로폭 공백만 거부하도록 좁히기. (b) 가져오기의 "무시한 항목" 안내에 `extra_ext`(실행 파일 확장자를 버림)와 `cache_bytes` 4 GiB(상한 안이라 적용)가 나오지 않는다. (c) ARM64: `verify.sh --windows`의 `winarm` 단계는 이 Mac에 타깃이 없어 건너뛰고 "ok"를 낸다 — 실제 컴파일 확인은 안 됐다(`rustup target add aarch64-pc-windows-msvc` 뒤 확인).
- 되돌리는 비용: 없음(기록).

## D-247 (2026-11-30): 이름을 꼬리보기(TailView)로 변경 + 아이콘·README 이미지 교체 (사용자 결정)
- 사용자 표시 이름: 한국어 `꼬리보기`, 영어 `TailView`(기존 `꼬리뷰`/`tailview` 대체). 적용: 창 제목·정보 창·문구 표(`AppName` 등)·macOS `CFBundleDisplayName`(꼬리보기)/`CFBundleName`(TailView)·Windows 리소스 `ProductName`/`FileDescription`·`.reg` 표시 문구·Quick Action 이름·CLI 도움말·README·CLAUDE.md 제목.
- **바꾸지 않은 것**: 크레이트·바이너리(`tailview`, `tailview-cli`)·설정/캐시 폴더·번들 ID `kr.tailview.app`·레지스트리 키(`Software\tailview`, `tailview.image`)·명령줄 사용법 문구 속 실행 파일 이름. 과거 문서(결정·진행표·검토 보고서·벤치마킹)의 옛 표기는 기록이라 그대로 둔다.
- 아이콘은 사용자 승인 원본으로 교체하고 `scripts/make-icons.sh`로 `.icns`·`.ico`·256 px을 다시 만들었다(둥근 모서리 투명화는 하지 않음, 기존 방식 유지).
- **결정 대기 D-248(사용자)**: 크레이트·바이너리·설정 폴더·번들 ID·레지스트리 키도 `tailview`에서 바꿀 것인가. 바꾸면 기존 설정·캐시 경로가 달라져 마이그레이션이 필요하다. 추천: 바꾸지 않는다(영문 소문자 식별자는 이름과 별개로 유지).
- 되돌리는 비용: 낮음(문자열 치환).

## D-249 (2026-11-30): M16 LZH/LHA — delharc 기능 묶음 (잠정 채택)
- 번호: D-248은 D-247 안의 사용자 결정 대기 항목(식별자 변경)이 이미 쓰고 있어 D-249부터 잇는다.
- 선택지: (a) 기본 기능(`std`,`lh1`,`lz`,`pm`) (b) **최소 묶음** `std`,`lh1`,`no-unsafe-assertions` (c) 전부(+`lhx`).
- 추천 (b): `delharc = { version = "=0.8.0", default-features = false, features = ["std", "lh1", "no-unsafe-assertions"] }`. lh0·lh4·lh5·lh6·lh7·lz4·pm0은 기능 없이 항상 켜진다. lh1은 옛 일본 LZH에 흔해서 켠다. lzs·lz5(LArc)·pm1·pm2(CP/M PMarc)·lhx(UNLHA32 확장)는 이미지 묶음에 드물어 끄고 "지원하지 않는 압축 방식"으로 안내(공격면 축소).
- 근거: MIT OR Apache-2.0(crates.io 필드 + LICENSE 두 파일). 순수 Rust, C 빌드 없음, MSRV 1.95. 릴리스 빌드에서 `core::hint::assert_unchecked`를 쓰는 `unsafe_assert!`가 여러 디코더에 있어, 가정이 틀린 적대적 입력이면 정의되지 않은 동작이 된다 → `no-unsafe-assertions`로 끈다(검사 없는 디버그 단언과 같아짐). `next_file()`은 미초기화 버퍼를 `Read`에 넘기므로 `seek_next_file()`만 쓴다. 남는 unsafe(헤더 읽기의 미초기화 여유 공간, ASCII 확인 뒤 `from_utf8_unchecked`)는 std `File`/`Cursor` 리더에서는 문제없다.
- 조건: catch_unwind 격리, 항목 수·입력 크기 상한 먼저, 이름 바이트는 우리가 Shift_JIS/CP949로 해석(기존 encoding_rs), 퍼징 목표 추가.
- 되돌리는 비용: 낮음(기능 플래그, 형식 모듈 하나).

## D-250 (2026-11-30): M16 CAB — cab 0.6.0 + lzxd, 패닉 격리 조건부 (잠정 채택)
- 선택지: (a) **cab 0.6.0 그대로 + 격리·사전 검사** (b) 저장소 main(고침 2건 포함)을 git 의존으로 — `deny.toml`이 git 출처를 막는다 (c) CAB 컨테이너를 직접 파싱하고 lzxd·flate2만 쓰기 (d) 보류.
- 추천 (a): `cab = "=0.6.0"`(전이 lzxd 0.2.7, time 0.3.55, flate2는 이미 `rust_backend`). 지원은 무압축·MSZIP·LZX. Quantum·여러 CAB에 걸친 폴더는 안내만.
- 근거: cab MIT, lzxd MIT OR Apache-2.0(LICENSE 원문 확인). 순수 Rust, cab의 unsafe는 Windows 시험 코드뿐, lzxd는 unsafe 없음. 블록 크기가 u16이라 블록당 메모리는 64 KiB, LZX 창은 최대 2 MiB.
- 특허(법률 판단 아님): MSZIP은 Deflate. LZX는 1995년 공개, 1996년쯤 CAB 도입 → 그 무렵 출원 특허는 만료. 특정 특허 번호는 찾지 못했고 MS-CAB은 Microsoft OSP·Community Promise 목록에 없다. Quantum은 구현하지 않는다. 출처는 tech-candidates 2.7 "M16 구현 직전 판정".
- 위험: cab 0.6.0(2024-04)에 알려진 패닉 2건 — 빈 폴더 읽기 인덱스 초과(#41, 2026-07 고침 미출시), 조작 CAB의 뺄셈 넘침(#43, 릴리스에서도 슬라이스 패닉). lzxd GitHub 저장소는 보관됨(Codeberg 이전). → catch_unwind 안에서만 호출, 퍼징 필수, 새 cab 출시 때 재판정.
- 되돌리는 비용: 낮음~중간. (c)로 바꾸면 컨테이너 파서(헤더·CFFOLDER·CFFILE·CFDATA 체크섬)를 새로 써야 한다.

## D-251 (2026-11-30): M16 ZIPX — zip 기능과 ppmd-rust 라이선스 예외 (잠정 채택)
- 선택지: (a) **`lzma`·`xz`·`ppmd`·`deflate64` 켜기, bzip2·zstd·aes-crypto·legacy-zip 끔** (b) (a)에서 ppmd 빼기(deny 예외 없음, PPMd ZIPX 못 엶) (c) bzip2까지(D-20 확정 뒤).
- 추천 (a): `zip = { version = "=9.8.2", default-features = false, features = ["deflate-flate2", "lzma", "xz", "ppmd", "deflate64"] }`. zstd 항목은 지금처럼 `by_index_raw` + ruzstd. `deny.toml`에 `{ crate = "ppmd-rust", allow = ["CC0-1.0"] }` 추가(cargo deny에서 유일한 실패).
- 근거: 새 전이는 ppmd-rust 1.5.2(CC0-1.0 OR MIT-0, `forbid(unsafe_code)`, 7-Zip PPMd 포팅, 원본 둘 다 퍼블릭 도메인)와 deflate64 0.1.12(MIT, .NET 런타임 MIT 코드 포팅, `forbid(unsafe_code)`). lzma-rust2 0.25.0은 이미 있다. C 빌드 없음. zip 9.8.2는 RustSec 9건 모두 해결된 판(최신 9.9.0, 이번엔 올리지 않음). 특허: PPMd 알려진 주장 없음. Deflate64는 PKWARE APPNOTE 6.3.10에서 특허 표시 대상이 아니고 상표만 → 화면 문구는 설명용 이름으로만.
- 조건: zip이 PPMd 메모리(헤더가 1~256 MiB 지정)·LZMA 사전 크기(최대 약 4 GiB)를 제한 없이 디코더에 넘긴다. 열기 전에 raw 앞부분으로 읽어 디코드 버퍼 상한을 넘으면 거부(시험 필수). legacy-zip(Shrink·Reduce·Implode)은 범위 밖.
- 되돌리는 비용: 낮음(기능 플래그·deny 한 줄).

## D-252 (2026-11-30): M16 ALZ·ISO·UDF 보류 유지, EGG·ZPAQ·RAR 안내만 (잠정 채택)
- ALZ(unalz 0.2.1): 보류. MIT·unsafe 없음은 좋지만 bzip2가 필수 의존이라 D-20 확정 전엔 deny를 통과 못 하고, `rpassword`·`chrono/clock`도 끌려오며, API가 파일 전체를 메모리에 올린다. 신생(내려받기 1.6천). D-20 확정 + 자체 퍼징 뒤 재평가.
- ISO·UDF(hadris 2.5.0 / 3.0.0-rc.4): 보류. MIT지만 석 달 사이 2.2→2.5→3.0 rc 4개로 API가 흔들린다. 3.0 정식판 뒤 재평가. 이미지 뷰어에서 수요도 낮다.
- EGG: 안내만 유지하되 근거를 바꾼다. "Rust 구현 없음"은 더는 사실이 아니다 — unegg 0.2.1(MIT, AZO는 libazo MIT, 참고 원본 xunazo는 zlib)이 2026-08에 나왔다. 그러나 bzip2·aes·rpassword·filetime이 필수 의존이고, 신생이며, AZO 특허 여부를 조사하지 않았다. ALZ와 같은 저자라 함께 재평가.
- ZPAQ: 안내만 유지(변경 근거 없음. zpaq_rs는 C++ 빌드, omnizip-zpaq는 Ruby 원본 포팅 출처 미검토).
- RAR/CBR: D-09 사용자 결정 대기. 판정하지 않음, 안내만.
- 되돌리는 비용: 없음(기록).

## D-253 (2026-11-30): M16 런타임 플러그인(#G5) 격리 방식 — 이번 회차는 "안내만", 구현은 사용자 판단 대기 (잠정 채택)
- 선택지: (a) 네이티브 DLL·dylib을 앱 프로세스에 로드 (b) 사용자가 설치한 외부 실행 파일을 하위 프로세스로(6회차 `isolate` 재사용) (c) WASM 샌드박스(순수 Rust 런타임, 호스트 함수·WASI 권한 없음, 메모리·연료 상한) (d) 플러그인 없이 정적 포함만(M16의 LZH·CAB·ZIPX가 이 방식).
- 추천: **(d) 지금, (c) 나중.** (a)는 threat-model M16 행대로 지원하지 않는다(적대적 입력을 푸는 코드가 앱과 같은 주소 공간·권한). (b)는 격리는 되지만 임의 실행 파일 신뢰·서명·배포 경로(어디서 받는가)가 새 위협이고, 6회차 프로토콜은 RGBA 결과 전용이라 압축 목록·항목 스트림용 프로토콜을 새로 만들어야 한다. (c)는 순수 Rust 런타임(wasmi 등)의 라이선스·성숙도 판정(`codec-license-analyst`)과 플러그인 ABI 설계가 먼저다.
- 이번 회차 구현: 없음. 플러그인 설치·내려받기·로드 경로를 만들지 않는다(벤치마킹 #G5의 "받아서 처리"는 미구현으로 남긴다). 지원하지 않는 형식은 형식 이름을 넣은 안내 문구를 보인다.
- 사용자 판단 대기: (c) WASM 플러그인을 로드맵에 넣을지, 넣는다면 플러그인 출처(번들만 / 사용자 폴더 / 내려받기)와 서명. 되돌리는 비용: 없음(미구현).

## D-254 (2026-11-30): M16 ZIPX 읽기 — 본문 앞 선검사·XZ 직접 풀기·오류 분류 (잠정 채택)
- 번호: D-254~D-259는 M16 구현이 쓴다(D-260~D-263은 같은 날 R2 조사가 먼저 잡았다).
- 구현: zip 기능 `lzma`·`xz`·`ppmd`·`deflate64`만 켠다(D-251대로. 새 전이: ppmd-rust·deflate64뿐, `Cargo.lock`에 bzip2·zstd·aes 없음). 확장자 `.zipx`는 힌트·중첩 압축 이름에만 더했다(내용은 ZIP 매직).
- **선검사(디코더가 메모리를 잡기 전)**: 항목을 읽을 때 본문 앞 9바이트를 먼저 읽는다. LZMA(14)의 사전 > `SEVENZ_MAX_DICT`(256 MiB), PPMd(98)의 메모리 > `ZIPX_MAX_PPMD_MEM`(**128 MiB**)이면 `ArchiveBomb`. PPMd 상한을 256 MiB로 두면 헤더 최대값이 256 MiB라 검사가 의미 없어 절반으로 잡았다. 근거: PPMd는 선언한 메모리를 데이터와 상관없이 잡고, lzma-rust2도 첫 사용 때 선언한 사전 전체를 `try_reserve`한다(소스 주석 기준). **위험**: 128 MiB 넘는 PPMd 메모리를 고른 ZIPX는 열리지 않는다(WinZip의 PPMd 기본 메모리는 확인하지 못했다. 실기기 확인 M16-03). **또 하나**: PPMd는 선언한 메모리를 읽을 때마다 0으로 채워 접촉하므로, 작업자·썸네일·메타 서비스가 PPMd ZIPX를 동시에 읽으면 128 MiB × 동시 읽기 수가 `MemoryBudget`(파일 몫 예약) 밖에서 순간 점유된다(보안 리뷰 L-3). 상한을 낮추거나 디코더 메모리를 예산에 선언하는 것은 이월.
- **XZ(95)는 zip에 맡기지 않고 직접 푼다**: zip은 `XzReader::new`(메모리 한도 없음)를 쓰고 사전은 블록마다 선언되므로 첫 블록만 보는 선검사로는 뒤 블록을 못 막는다. tar.xz와 같은 `XzReader::new_mem_limit`(256 MiB, 모든 블록)로 `Take(압축 크기)`를 풀고, zip 크레이트가 하던 CRC-32 대조는 전체를 읽었을 때 중앙 디렉터리 값과 직접 한다(xz 자체 검사도 있다).
- **`from_io` 분류 변경(archive/guard.rs)**: 디코더 크레이트가 깨진 입력을 `io::Error::other`로 올리므로 `Other`를 `Corrupt`로, `Unsupported`를 `UnsupportedArchive`로 분류한다(이전엔 `Io` "읽기 오류"). 7z·tar에도 적용된다(기존 시험 통과). 읽기 장치 오류는 이 종류로 오지 않는다.
- **같은 크레이트를 직접 쓰는 UGOIRA 경로도 막는다(M16 보안 리뷰 M-1)**: 기능 플래그가 크레이트 전체에 켜져 `animation/ugoira.rs`의 `zip.by_index`가 PPMd 256 MiB 선언 `animation.json`(132바이트)을 검사 없이 풀었다. `read_entry`가 저장·Deflate 외 방식을 `Corrupt`로 거부한다(프레임·JSON은 ZIPX 방식을 쓸 이유가 없다). 목록 백엔드의 `read`도 `contained`로 감싼다(L-4).
- 시험 한계: PPMd·XZ는 zip 크레이트 쓰기, LZMA는 lzma-rust2 인코더 + 헤더 손코딩, Deflate64는 저장 블록(Deflate와 바이트가 같다)만 만들 수 있다. Deflate64 고유 부호(길이 부호 285 = 16비트 확장)·폭탄은 시험이 없다(진짜 WinZip 파일은 실기기 확인).
- 되돌리는 비용: 낮음(기능 플래그·상수 둘·`read_xz` 한 함수).

## D-255 (2026-11-30): M16 LZH/LHA 읽기 — 머리만 훑는 목차·머리 읽기 예산·잘림 검사 (잠정 채택)
- 구현(`archive/lzh.rs`): delharc(D-249 기능 묶음). 목차는 `seek_next_file`로 머리만 훑고(본문은 건너뛴다) 항목마다 머리 위치를 적는다. 읽을 때는 그 위치로 가서 머리를 다시 읽고(선언 크기가 목록과 다르면 `Corrupt`) 푼다. 파일 CRC-16은 전체를 읽었을 때만 대조한다(앞쪽 읽기는 계산이 끝나지 않는다). **솔리드가 아니다**(항목마다 독립이라 `read`만).
- **머리 하나를 읽는 동안의 입력 예산 1 MiB**(`LZH_HEADER_MAX`): delharc는 수준 3 머리 길이(u32)나 수준 1 확장 헤더 사슬이 가리키는 만큼 파일 크기까지 메모리로 읽을 수 있어(1 GiB 입력이면 1 GiB), 입력을 감싼 `Metered`가 머리 파싱 중 읽기를 세고 넘으면 `ArchiveBomb`로 끝낸다(본문 읽기 중엔 제한 없음, 풀린 양·압축률은 `Guard`). 같은 감싸개가 읽을 때마다 취소·마감을 본다.
- **잘림**: LZH에는 색인이 없고 delharc는 머리 자리의 파일 끝을 정상 끝으로 본다. 마지막 본문이 파일 끝을 넘으면(`next_start > 파일 길이`) `Corrupt`. 끝 표지(0 바이트)가 없는 파일은 정상이다.
- 항목: 디렉터리·`-lhd-`·볼륨·SYMLINK 속성·유닉스 권한의 링크/특수 종류는 목록에서 뺀다. 이름은 바이트 그대로(수준 2·3은 경로 확장 헤더 + 파일 이름 확장 헤더를 합친다), 경로 구분자 0xFF만 `/`로 바꿔 `is_unsafe_name`이 `..`를 본다. 인코딩은 사용자 선택(`decode_names`). 지원 밖 방식(lzs·lz5·pm1·pm2·lhx·모르는 방식)은 **목록에 두고 읽을 때** `UnsupportedArchive`. 헤더 수는 디렉터리 포함으로 세어 100,000개째 다음 머리부터 `TooManyEntries`(깨진 뒤쪽을 읽지 않는다).
- 폭탄 시험 방법: lh5는 문자·위치 트리가 기호 하나뿐이면 부호 길이가 0비트라, 손으로 쓴 7바이트 블록이 16,776,960바이트로 풀린다(블록 3개 = 21바이트 → 50 MiB). 이 스트림이 실제 디코더 경로를 지나는 것도 확인했다(공백 16 MiB 왕복).
- 패닉 격리: 목록·읽기 모두 `contained`(catch_unwind → `Corrupt`). 머리 수준·크기·검사합을 바꿔 쓴 전수 훑기(아래 D-258)에서 **잡힌 패닉 0**이다(안전망은 허가가 아니다).
- 알려진 한계: (1) `keep_kind`가 `\`로 이름을 잘라 확장자를 보므로 Shift_JIS의 두 번째 바이트 0x5C(표·能 등) 바로 뒤의 `.png`는 이미지로 안 본다(ZIP·7z도 같은 기존 한계, 일본 LZH에서 더 두드러짐 — 남은 일). (2) lh1·lh4·lh6·lh7은 시험 벡터(실제 압축기 산출물)가 없다. (3) 내 측정에서 lh5 16 MiB 디코드는 약 0.4 s(성능 목표 밖 형식).
- 되돌리는 비용: 낮음(형식 모듈 하나·`Magic::Lzh`).

## D-256 (2026-11-30): M16 CAB 읽기 — 솔리드 미사용·앞쪽 풀기 어림·패닉 격리 (잠정 채택)
- 구현(`archive/cab.rs`): cab 0.6.0. 목록은 `Cabinet::new`(전체 CFFILE를 읽는다) 뒤 폴더별 파일을 훑는다. 읽기는 `Cabinet`을 새로 열고 `read_file(이름)`.
- **`is_solid`/`read_solid`를 쓰지 않는다(이유)**: 폴더는 앞에서부터 풀어야 하지만 cab API가 항목 하나를 읽는 `read_file(이름)`뿐이라(`FileReader`는 자기 범위만 읽고, 폴더 위치·`FolderReader`는 crate 비공개) 한 번의 순차 풀기로 이웃을 함께 꺼낼 수 없다. 이웃마다 `read_file`을 부르면 폴더 앞쪽을 이웃 수만큼 되풀이해 풀어 솔리드 캐시의 이득이 없다.
- **비용을 막는 법**: (1) 목록 단계에서 `cab`이 실제로 seek하는 **CFFILE의 폴더 안 위치(`uoffFolderStart`)**와 같은 폴더의 앞선 파일들의 선언 크기 합 중 큰 쪽(`folder_prefix`)을 적는다(cab 0.6.0은 위치를 공개하지 않아 CFFILE 표를 직접 읽는 소형 파서 `cffile_positions`가 이름→위치를 만든다. 선언 크기 합만 보면 위치만 ~2 GiB로 적은 CAB이 우회했다, 리뷰 L-1) 읽기 **전에** `ctx.charge(folder_prefix)`로 합계 상한(2 GiB)에 올린다: 앞 항목이 거대하다고 선언한 CAB은 풀지 않고 `ArchiveBomb`. (2) 입력 감싸개 `CtxRead`가 읽을 때마다 취소·마감(10초)을 본다: `cab` 안에서 폴더 앞쪽을 푸는 동안에도 멈춘다(시험은 백엔드를 직접 불러 확인). (3) 압축률은 `read_file`이 돌아온 뒤 읽은 입력으로 센다. 측정(성능 문서): 100 MiB·100개 폴더에서 첫 항목 5 ms, 50번째 118~126 ms, 마지막 228~245 ms(무압축·MSZIP·LZX 같음). 즉 넘김 한 번 = 폴더 앞쪽 전부 풀기라 큰 CAB의 뒤쪽 쪽수는 느리다(결과를 캐시하는 위층의 프리페치에 맡긴다).
- **패닉 격리**: 목록·읽기 모두 `contained`. 알려진 패닉 두 곳이 실제로 난다: `folder.rs:134`(폴더 끝 너머 위치로 옮길 때 인덱스 초과)와 `folder.rs:232`(블록 안 오프셋 뺄셈 넘침). 훑기 시험(약 7천 건 변이)에서 171건(2.4%)이 이 두 곳이었고 전부 `Corrupt`로 끝났다. 새 cab 출시 때 재판정(D-250).
- **지원 밖**: 헤더 플래그(오프셋 30)의 이전·다음 CAB 비트가 하나라도 있으면 `UnsupportedArchive`(cab이 폴더 이어짐을 못 푼다. 이어짐이 없는 집합 CAB도 같이 거부하는 보수적 판정), Quantum 폴더도 `UnsupportedArchive`, 알 수 없는 압축 종류는 `Corrupt`.
- **파일 수가 최대(65,535개)일 때 비용(release, 측정 `measure_m16_cab_max_files`, 각 파일 64바이트 MSZIP, 2 MiB, 7회 중앙값)**: 열기 23.9 ms, 항목 읽기는 매번 `Cabinet::new`로 CFFILE 65,535개를 다시 파싱해 위치와 상관없이 약 9~10 ms(#0 8.9·#32767 9.7·#65534 10.5), 앞에서부터 20장 연속 175 ms. 최적화는 하지 않았다(`Cabinet`을 백엔드가 쥐면 `Sync`가 깨져 구조를 바꿔야 한다).
- 이름: cab이 UTF-8 손실 변환해 주므로 Shift_JIS 원 바이트는 복원되지 않는다(깨진 문자 U+FFFD가 들어갈 수 있다). 이름이 겹치는 항목은 `read_file`이 첫 것만 읽으므로 **겹치는 이름 전부를 목록에서 뺀다**(엉뚱한 데이터를 읽는 것보다 낫다). 항목 수 상한: CFFILE 수 칸이 u16(최대 65,535)이라 `MAX_ENTRIES`(100,000)에 닿을 수 없다(65,535개 목록이 0.2초 안에 끝나는 시험으로 확인).
- 되돌리는 비용: 낮음~중간(앞쪽 풀기 비용이 문제가 되면 D-250 (c): 컨테이너를 직접 파싱해 폴더를 한 번 순차로 풀며 이웃을 캐시).

## D-257 (2026-11-30): M16 지원하지 않는 형식의 안내 문구 — 형식 이름을 넣는다 (잠정 채택)
- 규약: `ErrorKind::UnsupportedArchive`의 `detail`이 `UNSUPPORTED_FORMAT_PREFIX`(`"unsupported format: "`)로 시작하면 뒤는 형식 이름이고, `ViewerError::message`가 문구 키 `ReasonUnsupportedArchiveNamed`("{name} 형식은 아직 지원하지 않습니다" / "{name} format is not supported yet")로 보인다. 이름이 없으면 기존 문구("지원하지 않는 압축 형식"). 종류(`ErrorKind`)·문구 키 표·`notice` 쪽은 바꾸지 않았다.
- 이름 판별: 열 때 머리 바이트의 매직이 먼저(RAR `Rar!`·bz2 `BZh1~9`·ACE 오프셋 7 `**ACE**`·ARJ `60 EA`·ALZ `ALZ\x01`·EGG `EGGA`·ZPAQ `7kSt`), 없으면 파일 확장자(ISO·UDF는 머리 512바이트에 표지가 없다: rar·cbr→RAR, bz2·tbz·tbz2→bz2, iso, ace·cba, arj, egg, alz, zpaq). **확장자만으로 지원 밖이라 알면 파일을 열지 않는다**(기존 동작 유지: `.rar`가 실은 ZIP이어도 안내로 끝난다). 반대로 이름이 `.zip`인 RAR은 매직으로 이름을 안다.
- 문구 구조는 최소로 더했다(키 1개, 규약 상수 1개). `LZH`·`CAB`는 이제 지원이라 목록에서 빠졌다(힌트 `Supported`, 파일 대화상자 확장자·중첩 압축 이름에 더함).
- 되돌리는 비용: 낮음.

## D-258 (2026-11-30): M16 시험·퍼징·측정 (잠정 채택)
- 시험 데이터는 전부 코드로 만든다(`archive/testgen.rs`): ZIPX(방식 번호·본문·거짓 CRC를 직접 쓰는 `Z::packed`), LZH(`L`: 수준 0·1·2 머리·거짓 크기·CRC·유닉스 권한 확장·손코딩 lh5 비트열 `lh5_zero_bit_blocks`), CAB(`C`·`cab`: 무압축·MSZIP(최대 압축)·LZX(프레임마다 무압축 블록을 비트로 손코딩, 창 32 KiB), CFDATA 검사합 올바름/거짓). 저장소에 바이너리 없음, 외부 도구 없음(`docs/assets.md` 추가 없음).
- **전수 훑기**(`tests/m16.rs`): 형식별로 앞 N바이트(ZIPX 160·LZH 200·CAB 220)를 1비트씩 전부(8×N건) + 모든 길이로 자르기 + 고정 시드 무작위 뒤집기 300건. 허용 결과는 성공 또는 `Corrupt`·`UnsupportedArchive`·`ArchiveBomb`·`EncryptedArchive`·`TooManyEntries`·`NotFound`뿐, 시간 상한 30~60초 안. `contained`가 잡은 패닉을 스레드별로 세어(`CONTAINED_PANICS`, 시험 빌드 전용) **LZH는 0건을 요구**하고 CAB은 건수를 출력만 한다(알려진 cab 패닉, D-256).
- 퍼징 목표: `fuzz/` 디렉터리가 아직 없다(fuzzing-plan.md 3절 그대로 "없음"). 퍼저 대상 `archive_list`·`archive_read`는 `Archive::open`을 지나므로 새 형식을 **코드 변경 없이** 먹는다(매직 판별 → 형식별 목차). 시드 파일은 만들지 않았다: 시험 생성기(`mk::lzh`·`mk::cab`·`zip_ppmd`·`lzma_body`)가 시드 후보이고, `fuzz/`가 생길 때 말뭉치 생성에 그대로 쓴다.
- 측정(`measure_m16_open_and_read_times`, `#[ignore]`): `docs/design/performance.md` M16 절.
- 시험 수: ZIPX 14(+ `declared_memory` 단위 1) · LZH 19 · CAB 18 · 공통 1(`contained`) · 안내 이름 2 + `error` 1. 코어 전체 1,682 통과·5 무시.

## D-259 (2026-11-30): M16 구현이 확인한 것 — D-249~D-252 판정과 다르거나 보태는 사실 (보고)
- **D-250 정정(1회차 리뷰 L-2로 거부 처리함)**: "LZX 창은 최대 2 MiB"는 cab 0.6.0 실제와 다르다. `CompressionType::from_bitfield`는 창 코드 15~25(**32 KiB~32 MiB**)를 받고 `Lzxd::new`가 그 창을 할당한다. 호출당 최대 32 MiB를 `vec![0; 창]`(실패 시 abort)로 잡는다. CAB 명세의 LZX 창은 15~21이라 **창 22~25 폴더는 목록 단계에서 `UnsupportedArchive`로 거부한다**(실파일 영향 없음).
- D-249 확인: delharc는 `chrono` 0.4.45(+ `iana-time-zone`)를 끌어온다(tech-candidates 판정에 이미 있음, Cargo.lock에 추가). `next_file()`은 쓰지 않았고(`seek_next_file`만), 머리 파서·`read`의 `unwrap`/`expect`/슬라이싱은 입력 때문에 패닉할 수 있어 `contained`가 감싼다(훑기에서 실제로는 0건).
- D-251 확인: Cargo.lock 변경은 예상한 묶음뿐이다(cab·chrono·deflate64·delharc·deranged·iana-time-zone(-haiku)·lzxd·num-conv·powerfmt·ppmd-rust·time·time-core, 모두 추가만). `deny.toml` 변경은 ppmd-rust CC0-1.0 예외 한 줄.
- **D-249 판정에 없던 두 가지(보고, 사용자·오케스트레이터 판단 대기)**: (a) **`cargo deny` advisories 실패**: `RUSTSEC-2026-0543`(chrono 0.4.45 unmaintained, 모든 판 영향, 안전한 업그레이드 없음)이 delharc → chrono로 걸린다. D-249 판정은 `licenses bans sources`만 돌려 놓쳤다. `deny.toml`은 D-249~D-251이 정한 변경 밖이라 **고치지 않았다**(이후 D-264로 오케스트레이터가 무시 항목을 넣음): `./verify.sh`는 다른 모든 단계(fmt·clippy·test·gpu·control·avif·policy·layers·nocontrol·build)가 통과하고 `deny` 한 단계만 이 건으로 실패한다. 임시 사본으로 `ignore`에 `{ id = "RUSTSEC-2026-0543", reason = "chrono unmaintained: delharc(LZH) 경유 전이 의존성, 취약점 아님(M16, D-249)" }` 한 줄을 더하면 `advisories ok, bans ok, licenses ok, sources ok`가 되는 것을 확인했다(기존 unmaintained 5건과 같은 방식). 대안: LZH를 안내만으로 되돌리기(delharc 제거) 또는 chrono 없는 LZH 구현. (b) **delharc `std` 기능이 `chrono/clock`을 켜서 macOS에서 `iana-time-zone` → CoreFoundation이 코어 시험 바이너리에 링크된다.** 그러면 CoreFoundation이 자식 프로세스 안에서 스스로 `__CF_USER_TEXT_ENCODING`을 설정해(부모에서 지워도 나온다) `crates/core/tests/isolate.rs`의 `env_and_cwd_are_cleaned`(자식 환경 허용 목록)가 실패했다. 이 시험의 macOS 허용 목록에 그 변수 하나만 더했다(실제 앱 자식은 이미 CoreFoundation을 링크한 UI 바이너리라 같다). 러너가 부모의 변수를 새게 하는지 보는 시험의 의미는 그대로다.
- 남은 위험: (1) WinZip·makecab·lha가 만든 **실제 파일**로는 열어 보지 못했다(LZX·lh1·lh4~lh7·PPMd 실파일, Deflate64 실파일, device-checklist M16-01~03). (2) CAB의 뒤쪽 쪽수는 폴더 앞쪽을 매번 푼다(D-256). (3) 128 MiB 넘는 PPMd 메모리 ZIPX는 거부(D-254). (4) CAB 이름 원 바이트 복원 불가, 겹치는 이름 제외.

- **이월(구현 안 함, 2회차 재평가·Rust 리뷰 지적)**: (M-4) 지원 밖 형식 이름을 `detail` 접두사 문자열로 싣는 방식(D-257)은 전용 필드·`ErrorKind` 변형이 더 견고하다. (M-1) 목록 작성 블록이 형식마다 5곳(zip·7z·tar·lzh·cab)에 비슷하게 반복된다(공통 루프로 합칠 수 있다). (M-5) cab 훑기에서 `contained`가 잡는 패닉은 기본 패닉 훅이 stderr에 위치를 찍는다(앱은 `crash.rs`가 훅을 비워 조용하나, `archive_list` 퍼저·시험 로그는 시끄럽다). `from_io`의 `Other`→`Corrupt`(D-254)는 장치 오류가 `Other`로 오는 플랫폼에서 `Corrupt`로 오분류될 수 있다(보안 영향 없음).
## D-260 (2026-11-30): R2 Windows 썸네일 공급자 — `tailview-shell-win`(cdylib) 스트림 초기화, 격리 유지, `.reg` 등록 (잠정 채택)
- 선택지: (a) **`IThumbnailProvider` + `IInitializeWithStream` COM DLL, `DisableProcessIsolation` 미설정, `regsvr32` 없이 `.reg` 생성물로 HKCU 등록** (b) `IInitializeWithItem`/`IInitializeWithFile`(경로 받기, 격리를 끄는 경우가 생김) (c) `DisableProcessIsolation = 1`로 탐색기 안에서 실행 (d) MSIX `desktop2:ThumbnailHandler` (e) 하지 않음(안내만).
- 추천 (a). 상세·스케치: `docs/design/os-integration-r2.md` 1절, `docs/design/r2-sketches/shell-win-thumbnail.rs.txt`.
- 근거(MS Learn 원문 확인): 핸들러는 기본으로 별도 프로세스에서 돈다. 스트림 초기화가 "더 안전하고 안정적"이고 `DisableProcessIsolation`은 옛 핸들러용이라 새 코드에서 피하라고 한다. `ThreadingModel`은 `Apartment` 필수. 비트맵은 32bpp DIB 섹션. `windows` 0.62.2(MIT OR Apache-2.0, 로컬 레지스트리 확인)에 `IThumbnailProvider_Impl`·`IInitializeWithStream_Impl`이 있고 이미 Cargo.lock에 있어 새 의존성은 없다.
- 크레이트: `crates/shell-win`은 워크스페이스 lint를 상속하지 않고(D-26 방식) 자체 lint(`unsafe_op_in_unsafe_fn`·`undocumented_unsafe_blocks` deny)를 둔다. `unsafe`는 내보내기·클래스 팩터리·DIB 쓰기·`IStream::Read`에 한정(스케치 기준 약 100~150줄). `tailview-core`는 `forbid(unsafe_code)` 그대로, 코어는 shell-win을 모른다. 비 Windows 호스트에서는 `#![cfg(windows)]`로 비운다. `verify.sh` `layers`에 unsafe 허용 크레이트 목록 규칙을 추가해야 한다(R2에서는 수정하지 않음).
- 제한: 코어 기능은 기본(`jxr`)만, **`svg`·`avif`는 DLL에서 끈다**(D-152·D-158: 취소·abort 문제인데 코어의 하위 프로세스 격리는 자기 exe를 다시 실행하는 방식이라 `dllhost.exe` 안에서는 쓸 수 없다). 입력 128 MiB 상한(스케치 값). 시스템이 이미 썸네일을 주는 확장자(.jpg·.png 등)에는 등록하지 않는다. 64비트(x64·ARM64) DLL만.
- 미확인(실기기·후속): 미리 곱한 알파 여부, HKCU 핸들러 로드·시스템 핸들러 우선순위, DLL 교체·해제 절차, 격리 프로세스 동시 요청·메모리, 64비트 탐색기와 32비트 DLL(MS 문서 못 찾음), DLL 크기(컴파일 금지라 측정 못 함).
- 규모: 마일스톤 2개(① 크레이트·COM·변환·시험·크기 측정 ② `.reg` 생성물·실기기). M15 이월 #N4의 Windows 절반. 사용자 승인 후 시작한다.
- 되돌리는 비용: 중간(크레이트 하나와 `.reg` 두 개. 배포한 뒤에는 사용자 PC에 해제 안내가 필요).

## D-261 (2026-11-30): R2 macOS Quick Look 썸네일 확장 — 보류 쪽 잠정 채택, 조건이 갖춰지면 `.appex` + `tailview-ffi` (잠정 채택, **사용자 판단 대상**)
- 선택지: (a) **조건부: Swift `.appex`(Xcode 타깃) + Rust `staticlib` `tailview-ffi`(C ABI 두 함수, Swift가 바이트만 넘김)** (b) Rust만으로 `.appex`(`objc2-quick-look-thumbnailing` 0.3.2) (c) Preview 확장(`QLPreviewProvider`)까지 (d) 하지 않음.
- 추천: **지금은 (d) 유지, 아래 조건이 모두 갖춰지면 (a).** 조건: (1) Developer ID 서명·공증 환경(현재 `package-macos.sh`는 ad-hoc 서명), (2) macOS가 못 그리는 형식 목록이 실기기로 확인됨. (c)는 (a) 뒤에 선택.
- 근거: Apple 문서에서 `QLSupportedContentTypes`는 **정확한 UTI만**(부모 UTI 불가), 포럼 DTS 답은 "시스템 기본 UTI가 우선"이고 App Store 검증은 시스템 지원 형식을 거부한다(iOS 사례). macOS가 이미 그리는 형식(JPEG·PNG·HEIC·WebP 등)은 얻을 게 없고, 대상은 시스템이 모르는 형식으로 줄어든다. 공증은 Developer ID 인증서·하드닝된 런타임·`notarytool`·스테이플링(Apple 문서). 앱 확장 샌드박스 필요는 포럼 답으로만 확인(공식 문서 아님). App Group은 쓰지 않는 것으로 보지만 문서로 확인하지 못했다.
- (b) 불채택: 예제를 못 찾았고 크레이트 라이선스를 원 출처로 확인하지 않았다(채택 원칙).
- 미확인: `NSExtensionPointIdentifier` 문서 본문 확인, ad-hoc 서명 `.appex` 동작, macOS Developer ID 배포에서의 시스템 UTI 검증, 확장의 메모리·시간 한도, 연회비 금액, `swiftc` 단독 빌드 가능 여부. 시험은 `pluginkit`·`qlmanage`·LaunchServices를 쓰지 않고 실기기 수동 확인으로만 한다(포럼에 `qlmanage -t`가 불안정하다는 보고).
- 규모: 조건 충족 시 마일스톤 2개(① `tailview-ffi`+헤더+Rust 시험 ② Xcode·Swift·서명·CI·실기기), Preview 확장은 +1개. 스케치: `docs/design/r2-sketches/quicklook-thumbnail.swift.txt`, `tailview-ffi.rs.txt`.
- 사용자 판단 대기: Apple 개발자 계정·Developer ID 서명·공증을 이 앱에 쓸지.
- 되돌리는 비용: 높음(D-27 그대로: Xcode 프로젝트·서명·CI가 빌드·배포 구조를 바꾼다). 그래서 조건 전에는 짓지 않는다.

## D-262 (2026-11-30): R2 외부 제어(#N5) — 최소안은 명령줄 + 단일 인스턴스 전달, 전송은 기존 loopback 제어 채널 재사용 (잠정 채택)
- 선택지: (a) 명령줄만(현재) (b) **명령줄 + loopback TCP 엔드포인트 파일(기능 `remote`, 새 의존성 없음)** (c) Unix 도메인 소켓 + Windows 이름 있는 파이프 (d) OS 서비스(URL 스킴·Apple Events·`WM_COPYDATA`).
- 추천 (b). 열린 창에 `file.open` 한 건을 넘기는 단일 인스턴스 전달과 `tailview --remote <명령 id> [인자]`. 기본 꺼짐 설정 스위치 `remote.enabled`가 켜져야 서버가 선다. 꺼져 있으면 지금처럼 새 창.
- 근거(저장소 읽기 전용 확인): `control` 기능이 이미 127.0.0.1 임시 포트·256비트 토큰·토큰 파일 0600·연결 1개·줄 ≤ 64 KiB·비 JSON 첫 줄 끊기·코어 `remote_allowed` 허용 목록을 갖췄다. 단일 인스턴스는 없다(`launch.rs`: 새 창 = 새 프로세스). 반디뷰의 공식 명령줄 도움말(범주: 경로 열기·클립보드/파이프 입력·명령 파일·변환기·창 제어·탐색·보기·압축 암호)에는 리모컨·IPC·단일 인스턴스가 없다. 방식은 추정하지 않고 우리 필요로 정한다.
- 새로 만들 것: 엔드포인트 파일(설정 폴더 옆 `run/`, 0700 폴더·0600 파일, 원자 교체)과 **배포용 좁은 허용 목록**(열기·이동·확대·슬라이드쇼 시작/정지. 삭제·쓰기·변환·스크린샷·실행 불가, threat-model S1 유지), 요청 속도 상한. `control` 기능 자체는 개발·평가용으로 그대로 둔다(배포 빌드 제외, `nocontrol` 단계 유지).
- (c) 불채택: Windows 쪽이 새 의존성 또는 platform 크레이트의 unsafe를 요구한다. `interprocess` 2.4.10은 저장소 README가 `0BSD OR Apache-2.0`이라고 하나 LICENSE 원문·전이 의존·unsafe 범위를 확인하지 못해 채택하지 않는다(`uds_windows` 1.2.1 `MIT`는 로컬 `Cargo.toml` 확인, 이미 Cargo.lock에 zbus 경유로 있으나 직접 사용은 미검토). (d)는 플랫폼별 unsafe라 보류.
- 보안: 같은 사용자의 다른 프로세스는 이미 같은 권한이라 경계 밖. 막는 대상은 다른 사용자·웹 페이지(교차 프로토콜). 열기 경로는 기존 S3 검사를 그대로 지난다. 소켓 소유자 확인(`SO_PEERCRED`)은 unsafe라 하지 않는다. 비 UTF-8 경로는 전달하지 않고 새 창(lossy 변환 금지). 여러 파일 선택은 첫 파일만(이월).
- 규모: 마일스톤 1개. 실기기: 파일 연결 연타·다중 모니터 포커스·Windows 방화벽 알림 여부(미확인). 스케치: `docs/design/r2-sketches/control-ipc.rs.txt`.
- 되돌리는 비용: 낮음(기능 플래그·설정 스위치 끄기, 엔드포인트 파일은 종료 때 삭제).

## D-263 (2026-11-30): R2 결과 요약 — 판정·순서·milestones 반영 (잠정 채택)
- 판정: Windows 썸네일 = 가능(조건부, 실기기 필요), macOS Quick Look = 가능하나 조건부·보류(서명 환경·대상 형식 확인 전), 외부 제어 = 가능(최소안, 새 의존성 없음).
- 권장 순서: ① 외부 제어 최소안(1개, 가장 싸고 의존성 없음) ② Windows 썸네일(2개) ③ macOS(조건 충족 시 2개 + Preview 1개).
- 새 의존성 후보 중 **라이선스를 원 출처로 확인하지 못해 채택하지 않은 것**: `objc2-quick-look-thumbnailing`(0.3.2), `interprocess`(LICENSE 원문 미확인), `uds_windows`(직접 사용 미검토). `windows` 0.62.2·`windows-implement` 0.60.2는 로컬 레지스트리 소스에서 `MIT OR Apache-2.0` 확인(이미 Cargo.lock에 있음). 새 의존성은 후속 마일스톤 어디서도 필요하지 않다.
- `docs/design/milestones.md`: R2 행 상태만 `done(조사)`로 바꾸고 결과 한 줄을 달았다. 다른 행은 수정하지 않았다. 후속 마일스톤 번호는 오케스트레이터가 정한다.
- 실기기 항목은 `docs/checklists/device-checklist.md`의 "R2 후속 구현 실기기 확인"에 덧붙였다.
- 되돌리는 비용: 없음(문서·스케치뿐).

## D-264 (2026-11-30): M16 LZH — chrono unmaintained 경고 무시와 시험 허용 변수 (잠정 채택)
- 사실: D-249 판정은 `cargo deny`의 `licenses bans sources`만 돌려서 놓쳤다. delharc 0.8.0은 chrono(필수 의존, `std` 기능이 `chrono/clock`)를 끌어오고 chrono는 RUSTSEC-2026-0543(unmaintained, 취약점 아님, "all versions are affected")이다. 코드 쓰임은 LZH 헤더의 시각 필드 변환뿐이다(우리는 시각을 쓰지 않는다).
- 선택지: (a) **deny.toml 무시 목록에 사유와 함께 추가**(eframe 경유 unmaintained 4건·paste와 같은 방식) (b) LZH 보류(delharc의 다른 대안 없음) (c) delharc 포크·패치(git 의존이라 sources 규칙 위반).
- 채택 (a). delharc·chrono를 올릴 때 다시 확인한다(chrono 후계 jiff·time으로 바뀌면 무시 항목 삭제).
- 부수 영향: `chrono/clock`이 macOS에서 CoreFoundation을 링크해, 코어 시험 바이너리의 자식에 `__CF_USER_TEXT_ENCODING`이 생긴다. `crates/core/tests/isolate.rs`의 `env_and_cwd_are_cleaned` macOS 허용 목록에 그 변수 하나만 추가했다(운영 `WorkerCmd`는 `env_clear()` 그대로).
- 되돌리는 비용: 낮음(LZH 기능 제거 시 deny 한 줄·허용 변수 한 줄).
