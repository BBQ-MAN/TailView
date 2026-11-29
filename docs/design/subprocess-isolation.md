# 하위 프로세스 격리 디코드 설계 (기능 `svg`·`avif`를 켜기 위한 조건)

상태: 설계만(구현 없음), 잠정 채택 D-179, 2026-11-30. 근거 결정: D-152·D-153·D-158·D-175~D-178.
범위: 기능 `svg`(resvg/usvg)·`avif`(rav1d) 디코드만. 다른 형식은 지금처럼 같은 프로세스에서 돈다.
켜는 기본값(D-152·D-158)은 건드리지 않는다. **이 설계의 구현이 끝난 뒤 사용자가 정한다.**

## 1. 위협과 요구

막아야 할 것(앱 프로세스가 죽거나 묶이면 안 된다):

| 위협 | 사례 | 지금 |
|------|------|------|
| abort | rav1d `extern "C"` 경계 패닉(D-152), resvg 큰 할당 실패(D-176 247 B, D-178 C1 702 B가 7.8~17 GB 요청), 스택 넘침(D-161) | 앱 전체가 죽는다 |
| 메모리 폭탄 | 선검사 밖 레이어·패턴, `probe`가 머리 64 KiB만 보고 잡는 예약(D-158 보안 M3) | 예약 밖으로 커진다 |
| 시간 폭탄 | 상한 안에서도 30초 이상(D-176), resvg 렌더는 취소 지점이 없다 | 10초 뒤 결과만 버리고 스레드·CPU·메모리는 남는다(`max_stuck` 2 + 1) |
| 패닉 | tiny-skia `rect.rs:691` 등(D-176) | `catch_unwind` → `Internal`(이미 막음, 격리 후에도 자식 안에서 유지) |
| 렌더러 메모리 안전 버그 | 알려진 것 없음 | 같은 주소 공간이라 앱 상태를 망칠 수 있다 |

막지 않아도 되는 것: 자식이 사용자 권한으로 할 수 있는 일(샌드박스는 5절에서 이월), 시스템 전체 메모리 압박의 완전 차단(macOS 하드 상한 불가, 3.6), 정상 문서의 화질, 기능 꺼진 빌드(바뀌는 것 없음).

성능 목표(측정은 6절, 미달이면 7절 4단계에서 다룬다):
- 기동 + 빈 왕복: macOS(M4, release) p50 ≤ 30 ms, p95 ≤ 60 ms. Windows는 같은 목표, **실기기 측정 필요**.
- SVG 보통 문서(≤ 1 MB, 텍스트 없음, 화면 2048): 첫 화면 지연이 같은 프로세스 대비 **+60 ms 이내**.
- 결과 왕복 복사: 3840×2160 RGBA(33 MB) 파이프 복사 ≤ 20 ms.
- 텍스트 SVG: 시스템 글꼴 로딩(183~500 MiB·1.7 s, D-176)이 자식마다 든다. 열린 질문 Q1.

## 2. 구조 (추천: ①)

| | ① 자기 재실행 `--decode-worker` | ② 별도 워커 바이너리 | ③ 스레드 + 한도(현행) |
|---|---|---|---|
| abort를 가둠 | 예 | 예 | 아니오 |
| 시간 폭탄 회수(kill) | 예 | 예 | 아니오(스레드 누수) |
| 메모리 하드 상한 | 없음(부모 RSS 폴링) | 워커만 계수 할당기 가능(`unsafe impl GlobalAlloc`) | 없음 |
| `unsafe` | 없음(`std::process`만) | 할당기를 쓰면 워커 크레이트에 lint 예외 | 없음 |
| 새 크레이트 | 없음(코어 모듈 하나) | 1개(`crates/worker`) | 없음 |
| 패키징 | 그대로(바이너리 하나) | 둘: `.app` 안 보조 실행 파일·서명·Windows 설치 | 그대로 |
| 실행 파일 경로 | `current_exe()` 그대로 | `current_exe()`의 폴더 + 이름 | - |
| `layers` 검사 | 유지(`Command`는 std) | 새 규칙 필요 | 유지 |

**채택 ①.** 근거: `unsafe` 0·새 크레이트 0·패키징 변화 0으로 abort와 시간 폭탄을 모두 가둔다. ②의 유일한 이점(워커 전용 할당기)은 `unsafe` 예외를 부르고, 하드 상한은 어차피 플랫폼 FFI 영역이다(3.6).
되돌리는 비용: 낮음~중간. 프로토콜·러너는 코어 모듈 하나다. ②로 옮길 때 바꾸는 곳은 `WorkerCmd`(실행 명령)와 `main.rs` 분기뿐이다.

## 3. 프로토콜

**3.1 기동.** `Command::new(exe).arg("--decode-worker")`. `exe`는 부모가 서비스를 만들 때 한 번 얻은 `current_exe()`다. 셸·PATH 검색 없음. `env_clear()`, 작업 디렉터리 `temp_dir()`, stdin·stdout은 파이프, stderr는 `null`(S10). `main.rs`는 첫 줄에서 `--decode-worker`를 보면 eframe·설정을 건드리지 않고 `tailview_core::isolate::worker_main(stdin, stdout)`의 종료 코드로 끝난다(창·Dock 아이콘 없음).

**3.2 입력 = 바이트(경로 아님).** 근거: 압축 안 항목에는 경로가 없다. 서비스가 이미 예약 안에서 한 번 열어 읽고 지문(stamp)을 확인했다(S3). 자식이 파일을 열 필요가 없어 권한이 준다. 비용은 파이프 복사 1회(SVG ≤ 20 MiB).
요청(리틀 엔디언): `TVW1`, 버전 u16, 형식 u8(SVG 1·AVIF 2), 수준 u8, `screen_max_side` u32, 한도 6개 u64(`max_side`·`max_pixels`·`max_buffer_bytes`·`max_full_bytes`·`max_inflight_bytes`·`max_icc_bytes`), 입력 길이 u64, 입력 바이트. 자식도 길이를 `max_file_bytes` 이하로 보고 `take`로 읽는다.
색 정책은 보내지 않는다. 자식은 색 변환 없이 디코드해 ICC·전달 함수·채널 수를 돌려주고, 부모가 `color::to_target`을 부른다(모니터 프로파일 4 MiB를 넘기지 않는다).

**3.3 출력.** `TVR1`, 상태 u8. 오류면 `ErrorKind` 번호 u8 + 상세(≤ 200 B, UTF-8 아니면 버림). 성공이면 결과 w·h u32, 원본 w·h u32, 수준 u8, 방향 u8, 전달 함수 u8, 채널 u8, ICC 길이 u32, 픽셀 길이 u64, ICC, 픽셀(RGBA8, 미리 곱하지 않음). **파이프만 쓴다.** 공유 메모리는 FFI, 임시 파일은 권한·정리 문제가 늘고 이득이 작다.

**3.4 검증(자식 출력도 적대적).** 고정 머리를 `read_exact`로 먼저 읽는다. 마법·버전·열거값 범위, w·h > 0, 픽셀 길이 = w × h × 4(`checked_mul`), 그 값 ≤ 수준 상한(`Full`은 `max_full_bytes`, 아니면 `max_buffer_bytes`), ICC ≤ `max_icc_bytes`. 모두 맞은 뒤에만 `try_reserve_exact`로 할당한다. 남는 바이트가 있으면 거부(`take(기대 + 1)`). 위반은 `Internal`("decode worker protocol").

**3.5 취소·시간.** 작업 스레드가 자식을 기다린다. 입력 쓰기·출력 읽기는 `thread::scope`의 보조 스레드 둘(막힌 파이프가 시한 검사를 막지 않게). 대기 루프는 20 ms마다 `try_wait`·`cancel.is_cancelled()`·시한(작업의 `deadline`)·RSS(3.6)를 본다. 취소·시한·RSS 초과면 `kill()` + `wait()`(좀비 회수). 작업 스레드가 시한에 스스로 끝나므로 **"멈춘 작업자"가 생기지 않는다**(D-158의 스레드 누수 해소). 자식에는 자체 시한 스레드를 둔다: `2 × decode_timeout` 뒤 `process::exit`(부모가 먼저 죽은 고아 대비).

**3.6 메모리 상한(플랫폼별 사실).**

| 방법 | macOS | Windows | `unsafe` | 판정 |
|------|-------|---------|----------|------|
| `setrlimit(RLIMIT_AS/DATA)` | RLIMIT_AS 강제 안 됨, 호출 자체가 libc FFI | 해당 없음 | 필요 | 안 씀 |
| 부모 RSS 폴링 | `ps -o rss= -p <pid>`(호출당 수 ms) | `tasklist /FI "PID eq n" /FO CSV /NH`(느림, **실기기 측정**) | 없음 | **채택(연한 상한)** |
| 계수 할당기 | 가능 | 가능 | 필요 | ①에선 UI 프로세스에도 걸려 안 씀 |
| Job Object 메모리 한도 + KILL_ON_JOB_CLOSE | - | 하드 상한(커밋 기준) | FFI → `tailview-platform`(D-26) | 이월, **실기기 필요** |
| 프로세스별 하드 상한 | 공개 API 없음(불가) | - | - | 불가 |

RSS 상한은 고정 1 GiB(`max_inflight_bytes` 512 MiB + 바탕·글꼴 512 MiB), 폴링 100 ms. 한계(정직하게): 폴링은 "큰 할당 후 빠르게 채우기"를 한 주기 동안 놓친다(D-178 M1과 같은 성질). 놓쳐도 결과는 시스템 메모리 압박(스왑)이지 앱 abort가 아니다. 수 TB 요청은 OS가 거부해 자식만 abort한다.

**3.7 자식 수·재사용.** 동시 자식 ≤ 2(전역 계수, 주 디코드·썸네일 공유). 자리를 기다리는 것도 작업의 시한 안이다. **재사용 없음(일회용)**: 상태 오염이 없고 kill이 곧 정리다. 대가는 매번의 기동·글꼴 비용(Q1).

## 4. 서비스 통합

- **갈라지는 지점**: `ImageDecoder::decode_inner`의 `guess` 직후. `Format::Svg` 분기와 `Format::Avif`의 `open` 앞에서 `isolate::run(bytes, format, opts)`로 간다. UGOIRA 프레임은 JPEG·PNG뿐(`frame_size`)이고 RAW 미리보기는 JPEG뿐이라 다른 길로 resvg·rav1d에 닿지 않는다.
- **선택 값**: `DecodeOptions.isolation: Isolation { InProcess, Worker(Arc<WorkerCmd>) }`(기능 `svg`·`avif` 중 하나라도 켜졌을 때만 있음). `DecodeOptions::default()` = `InProcess`(자식 자신과 기존 시험). `ServiceConfig::default()` = `Worker(current_exe)`라서 주 디코드와 썸네일 서비스(둘 다 `ServiceConfig::default()` 바탕)가 **기본으로 격리**된다. 같은 프로세스로 대신 돌리는 대체 경로는 두지 않는다.
- **예약**: 그대로. 부모의 `probe`는 같은 프로세스에 남는다(SVG는 quick-xml 훑기, AVIF는 컨테이너 훑기뿐, resvg·rav1d를 부르지 않는다). `plan.transient_bytes` 예약은 자식 몫까지 "시스템 예산"으로 본다(부모가 실제로 쥐는 것은 입력 + 결과라 보수적이다). 자식의 실제 크기는 RSS 상한이 묶는다: D-158 보안 M3(머리 기준 예약)가 여기서 해소된다.
- **실패 종류**:

| 자식 결과 | `ErrorKind` | 근거 |
|-----------|-------------|------|
| 자식이 보낸 오류(패닉 포함 `Internal`) | 그대로(범위 밖 번호는 `Internal`) | 같은 프로세스와 같은 결과 |
| 비정상 종료·응답 없음(abort·시그널) | `Corrupt`("decoder process crashed") | 원인은 입력이다. `Internal`은 우리 버그로 읽힌다 |
| 시한 초과(부모가 죽임) | `Timeout` | 지금 문구 그대로 |
| RSS 상한 초과(부모가 죽임) | `TooLarge` | 메모리 폭탄 = 너무 큰 입력 |
| 취소 | `Cancelled` | 화면에 안 뜬다 |
| 기동 실패·프로토콜 위반 | `Internal` | 우리 쪽 문제 |
| 자식 자리 대기 중 시한 | `Timeout`("waiting for decode worker") | |

  안내 문구는 기존 종류별 문구를 그대로 쓴다(새 문구 없음).
- **섬네일**: 같은 `DecodeService`라 자동으로 격리된다. 전역 자식 수 상한이 폴더 훑기 폭주를 막는다. SVG 많은 폴더의 총 시간은 측정한다(P-iso4).
- **메타·조회**(`probe.rs`, `meta::probe_dimensions`): `probe`만 쓰므로 같은 프로세스 그대로.
- **빌드 차이**: `isolate` 모듈과 `main.rs` 분기는 `#[cfg(any(feature = "svg", feature = "avif"))]`. 꺼진 빌드는 지금과 같다(`FeatureOff`).

## 5. 보안 경계

- 실행 파일: `current_exe()` 하나. 인자 고정(`--decode-worker`), 셸·PATH 없음. 실행 중 바이너리를 바꿀 쓰기 권한이 있는 공격자는 범위 밖(이미 앱을 바꿀 수 있다).
- 환경: `env_clear()`. 확인 대상 둘(1단계): macOS fontdb가 사용자 글꼴 폴더에 `HOME`을 쓰는지, Windows가 `SystemRoot` 없이 기동하는지(**실기기**). 필요하면 그 변수 하나만 넘긴다.
- 자식은 stdin 밖의 파일을 열지 않는다(SVG 외부 참조 차단은 이미 있다). 예외는 시스템 글꼴 읽기.
- **샌드박스는 이번 범위 밖, 이월**: macOS `sandbox-exec`(폐기 예정)·App Sandbox 보조 실행 파일, Windows AppContainer·낮은 무결성 수준. 렌더러 취약점이 코드 실행이 되면 자식은 사용자 권한을 가진다. 지금(같은 프로세스)보다 나빠지지 않는다.
- 부모가 죽은 뒤 남는 자식: 자체 시한으로 끝난다. Windows Job Object의 KILL_ON_JOB_CLOSE는 `tailview-platform` 때 이월.

## 6. 시험 계획

가짜 워커: 시험 바이너리를 자식 진입 시험 이름으로 다시 실행한다(`tests_svg_fuzz.rs`와 같은 방식). 환경 변수로 동작을 고른다: 정상·abort·멈춤·메모리 채우기·거짓 응답.
- T1 abort 격리(실제 입력): `rav1d_aborts…`의 한 바이트 변조 AVIF와 D-178 C1 702 B 문서를 `DecodeService` 경유로 → `Corrupt`, 시험 프로세스 생존. 이 시험은 `#[ignore]` 없이 `verify.sh`의 `avif` 단계에서 돈다. 기존 `#[ignore]` 재현 시험은 같은 프로세스 경로 기록용으로 둔다.
- T2 시간: 멈춤 워커 → `Timeout`, 자식 회수 확인, `stuck_workers()` = 0.
- T3 메모리: 2 GB 채우는 워커 → `TooLarge`(macOS). Windows는 실기기 항목.
- T4 프로토콜 적대: 거대 w·h, 길이 불일치, `u64::MAX`, 남는 바이트, 잘림, 마법 틀림 → `Internal`, 상한 비교 전 할당 없음.
- T5 취소: 디코드 중 `set_demand` 변경 → 자식 kill ≤ 50 ms.
- T6 자식 수: 동시 요청 8 → 동시 자식 ≤ 2.
- 퍼징: `grammar_fuzz_isolated`(묶음 1,000건을 자식 하나가 돈다)는 일회용 러너와 모양이 달라 러너로 바꾸지 않는다. 대신 (a) RSS 함수(`rss_kib`)를 `isolate`로 올려 같이 쓰고 폴링을 500 → 100 ms로, (b) M1 대응: macOS에서 자식을 `/usr/bin/time -l`로 감싸 종료 시 최고 RSS를 읽어 폴링이 놓친 순간 최고값을 사후에 잡는다(시험 전용), (c) 실제 경로 모드를 더한다: 문서마다 `isolate::run`(1문서 1자식, 결과 종류별로 센다).
- 성능(기록은 `performance.md`): P-iso1 빈 왕복 100회 p50·p95, P-iso2 SVG 3종(아이콘 5 KB·Inkscape식 400 경로·4.7 MB 45,000 경로) 같은 프로세스 대비 첫 화면 차, P-iso3 AVIF 12 MP 왕복 복사, P-iso4 SVG 200개 폴더 섬네일 총 시간, P-iso5 텍스트 SVG 연속 10장.

## 7. 구현 마일스톤(다음 회차)

| 단계 | 내용 | 완료 조건 | 규모 |
|------|------|-----------|------|
| ISO-1 | **D-178 C1**: `svg_tree.rs`가 필터 그룹 안 필터 레이어를 resvg와 같은 좌표계로 잰다. **M1**: 퍼저 RSS 100 ms + `/usr/bin/time -l` 최고 RSS | 702 B 문서 `TooLarge`(RED → GREEN), 격리 퍼징 22,000건 실패 0 | 소~중(200~400줄) |
| ISO-2 | 코어 `isolate`: 프로토콜·검증, `worker_main`, 러너(시한·취소·kill·자식 수·RSS 폴링) | T2~T6 통과, `./verify.sh` 통과(`layers` 그대로) | 중(500~800줄 + 시험) |
| ISO-3 | 연결: `Isolation`·`ServiceConfig` 기본값, `decode_inner` 분기, `main.rs` 분기, 부모 쪽 색 변환 | T1 통과, 꺼진 빌드 동작 변화 없음 | 중(300~500줄) |
| ISO-4 | 측정·Windows: P-iso1~5, 실기기(기동·`tasklist`·`env_clear`·콘솔 창 없음·kill), Q1 결론 반영 | `performance.md`·실기기 체크리스트 기록 | 소 + 실기기 |

선행 결정: 없음(Q1~Q3는 ISO-4 전까지 추천안으로 진행). Job Object 하드 상한은 `tailview-platform`(M10)과 함께 따로.
**켜는 기본값(D-152·D-158)은 ISO-4가 끝난 뒤 사용자가 정한다.**

## 8. 열린 질문(사용자 판단)

1. **텍스트 SVG 글꼴 비용**(자식마다 1.7 s·183~500 MiB). 추천: 일회용으로 시작하고 P-iso5가 목표를 넘으면 재사용 워커 1개(성공한 뒤에만 재사용, 오류·시한·RSS 초과면 버림)를 더한다. 대안: 텍스트를 그리지 않음(정확도 손해).
2. **Windows 메모리 하드 상한(Job Object)을 켜는 조건에 넣을지.** 추천: 넣지 않는다. 폴링 + 시한으로 켜고 Job Object는 `tailview-platform` 때 더한다(실기기 필요).
3. **샌드박스 이월을 받아들일지.** 추천: 이월. 격리만으로 abort·시간·메모리 폭탄은 막고, 권한은 지금보다 넓어지지 않는다.
