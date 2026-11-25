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
