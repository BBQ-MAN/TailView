# 진행 표 (꼬리뷰 MVP 작업, 2026-11-18)

끊겨도 이어서 할 수 있게 단계마다 갱신한다. 상태: `todo` / `doing` / `done` / `blocked`.

| # | 단계 | 담당(모델) | 상태 | 메모 |
|---|------|-----------|------|------|
| 0 | model-routing.md, progress.md | 직접 | done | |
| 1 | 이름 바꾸기(D-01) + verify | 직접 | done | verify 통과(2026-11-18) |
| 2a | bandiview.md v8.05 갱신 | benchmark-researcher(sonnet) | done | 단계 열은 제안(M1~M15 기준). milestones.md가 기준. R-01~R-07 조사 항목 신설 |
| 2b | tech-candidates.md 갱신(HEIC·RAR·CLIP·HDR) | codec-license-analyst(opus) | done | D-19~D-28 추가. 사용자 결정 대기: D-09 RAR, D-20 bzip2 라이선스, D-21 CLIP |
| 2c | milestones.md 재작성(inventory 전 항목 추적) | 직접 | done | inventory 91항목 전부 추적(check_inventory.py) |
| 3 | 설계 검증(architect + security-reviewer) | opus + sonnet | done | 반영: architecture.md 설계 계약, threat-model.md(S1~S10), SKILL 상한, D-29 |
| 4a | M1a 코어 구현 | tdd-guide(sonnet) | done | 코어 테스트 99개, verify --windows 통과. D-30·D-31(사용자 검토: deny 예외 3개 크레이트)·D-32. 코어 디코드 24MP≈195~250ms, 100MP≈500~650ms(P1 전체는 M1b) | spec: _workspace/gan/M1/spec.md |
| 4b | M1b UI·제어 채널·벤치 | tdd-guide(sonnet) | done | UI 테스트 기본 50·control 87. P1 24MP 212ms/p95 258, 100MP 928ms, P2 118ms, RSS 빈창 106MiB(캡처 렌더 기준, 창 미제시 한계). D-33 | |
| 4c | M1 평가·리뷰 | sonnet | done | 평가 2회차 PASS 8.63, 리뷰 지적(HIGH 1·MED 6) 3회차에서 반영, verify 통과(직접 확인). M1 상태 awaiting-device(창 제시·제목·초점 링·대화상자·실화면 벤치는 실기기) |
| 5a | M2a 코어(목록·정렬·캐시·프리페치·삭제 모델) | tdd-guide(sonnet) | done | 코어 테스트 230, verify --windows 통과, P5 22.2ms(1만 개, 목표 300). D-37(trash 5.4.0 소유자 변경·어제 릴리스 → Cargo.lock 고정). 벤치 픽스처 target/bench-fixtures/list-200000(빈 파일 20만 개)은 삭제 확인 훅에 막혀 남음, 사용자가 지워도 됨 | spec: _workspace/gan/M2/spec.md |
| 5b | M2b UI(전체 화면·삭제 대화·드롭·bench-flip) | tdd-guide(sonnet) | done | 재개 후 완료. 코어 233·UI 108(control 136). P3 15.7/16.5ms(vsync 양자화), P4 133ms, P5 16~22ms. 스크린샷 _workspace/gan/M2/shots/. 실기기 M2B-01~15 |
| 5c | M2 평가·리뷰 | sonnet | done | 평가 1회차 PASS 7.58(성능 5.5: P6 24MP RSS 미달). 보안 리뷰 CRITICAL/HIGH 없음·MED 3. 수정 2회차 반영(fixlist-002.md), verify 통과(직접 확인). **P6 24MP 미달은 D-39로 사용자 판단**(RSS 1.8~1.9GiB vs 목표 1324; 앱 예산 합계는 상한 안, macOS 할당자 보유분 의심). M2 상태 awaiting-device |
| 6a | M3 1차(애니메이션·TileGrid·설정·도움말) | tdd-guide(sonnet) | done | 코어 332·UI ~150, verify --windows 통과. D-40(Full 한 장 상한 S2 예외, 사용자 판단)·D-41. 알려진 결함: APNG "배경 처분 직후 이전 처분"(image 0.25.10, #[ignore] 테스트), 108MP 초과는 Full 상한 밖. 도움말 스크린샷 못 찍음(원격 불가 명령) |
| 6b | M3 2차(패키징·보기 옵션·성능 재측정·접근성) | tdd-guide(sonnet) | done | #D2 컨트롤 바 자동 숨김은 M15로 이월. 바이너리 19,100,912 B(arm64). D-42·D-43 |
| 6c | M3 평가·리뷰 | sonnet | done | 평가 1회차 PASS 7.28, rust-reviewer HIGH 2(설정) → 수정 2회차(fixlist-002) 반영, verify --windows 통과(직접 확인). 수정 뒤 재평가는 하지 않음. M3 상태 awaiting-device |
| 7 | 앱 아이콘(Codex) | 직접 | done | assets/icon-1024.png, .icns/.ico/창 아이콘, exe 아이콘 연결(컴파일 확인), docs/assets.md |
| 8 | 보고서·체크리스트 | 직접 | done | docs/review/tailview-review-20261119.html, device-checklist 갱신 |
| 9a | M4a 압축 코어 | tdd-guide(sonnet) | done | ZIP·7Z(솔리드)·TAR/TGZ/TXZ/TZST·코드페이지, 중첩 1단계. 평가 PASS 7.73, 보안 리뷰 HIGH 3 수정(7z 파일 수 선언은 부분 해결, D-52 이월). D-45~D-52. 커밋 d5f4389 |
| 9b | M4b 두 쪽 보기 | tdd-guide(sonnet) | done | Spread·RTL·표지 따로·한 장씩 밀기·두 장 애니메이션. 평가 PASS 7.73, Rust 리뷰 HIGH 1(솔리드 실패 소비) 수정 3회차. D-53~D-60(D-60 사용자 판단: RTL 방향키·Full 레벨·첫 화면 대기). 구조 이월(M-1·M-2·M-3·M-6)은 M5에서 처리. 실기기 M4-01~13 |
| 10a | M5a 웹툰 코어 + 구조 정리 | tdd-guide(sonnet) | done | 세로 이음 배치·앵커·가상화·SizeProbe·변경 감지, ViewMode 단위 variant, anims 통합. D-61~D-65 |
| 10b | M5b 렌더러 N슬롯·UI·벤치 | tdd-guide(sonnet) | done | TexSlot 풀(≤16), app.rs 1063→665줄 분할, --bench-scroll, 스크린샷 5장. D-66~D-68. P9 프레임 시간은 **미판정**(창이 제시되지 않아 캡처 강제 렌더) |
| 10c | M5 평가·리뷰·수정 | sonnet | done | 평가 PASS 7.43, Rust 리뷰 HIGH 2(비현재 장 실패 폭주·긴 장 영구 흐림) 수정 2회차 반영, verify 통과(직접 확인). D-69~D-73. M5 상태 awaiting-device(실기기 M5-01~14) |
| 11a | M7 메타데이터 | tdd-guide(sonnet) | done | 자체 EXIF·PNG 청크·XMP(quick-xml)·AI 프롬프트(A1111·ComfyUI·NovelAI) 파서, 메타 서비스·정보 창·요약·GPS 지도·복사. kamadak-exif·serde_json 미사용(D-74). D-74~D-77 |
| 11b | M7 평가·보안 리뷰·수정 | sonnet | done | 1회차 평가 FAIL 7.4(프롬프트 파서 제곱 시간 41 s)+보안 HIGH 2(썸네일 텍스처 패닉 가능) → 수정 2회차(28 ms, 메타 스레드 썸네일 축소, 서비스 데드라인) → 재평가 PASS 8.3. D-78~D-82(D-82: GPS 외부 전송 안내 사용자 판단). #J2는 M9 이후. 실기기 M7-01~08. 07 스크린샷은 수정 뒤 다시 안 찍음 |
| 12 | 2회차 보고서 | 직접 | done | docs/review/tailview-review-20261126.html. 다음: M6 또는 M8(독립), 사용자 판단 D-60·D-82·D-09·D-20, 실기기 M4·M5·M7 |
| 13a | M6a 코어(썸네일·디스크 캐시·폴링 감시·비동기 스캔·폴더/무작위/파일 관리자 정렬·이월) | tdd-guide(sonnet) | done | 코어 +115 시험. D-83~D-88. 감시는 notify 대신 폴링(D-84). 7z 파일 수 훅 없음 재확인(D-87) |
| 13b | M6b UI(띠·선택창·감시 연결·--bench-thumbs) | tdd-guide(sonnet) | done | 스크린샷 5장. D-89~D-93. P8 콜드 159 ms·적중 10 ms |
| 13c | M6 평가·리뷰·수정 | sonnet | done | 1회차 FAIL(verify 시험 시간 초과, 제곱 시간) → 수정 2회차 → 재평가 PASS 8.2. 보안 리뷰 MED 5 수정, Rust 리뷰 HIGH 1(같은 길이 목록 변경 시 칸 영구 Loading)·MED 수정 3회차. D-94~D-99. 이월은 D-98·D-99. M6 상태 awaiting-device(실기기 M6-01~16) |
| 14a | M8a 코어(fileops 원자적 쓰기·이름 검증·복사/이동·북마크·편집기·클립보드 모델·묶기) | tdd-guide(sonnet) | done | 코어 +143 시험. D-100~D-110. 새 의존성 없음(arboard는 UI 전용) |
| 14b | M8b UI(이름 바꾸기·완전 삭제·보관함·북마크·편집기·클립보드·저장) | tdd-guide(sonnet) | done | 스크린샷 5장. D-111~D-113. arboard =3.7.0 |
| 14c | M8 평가·보안 리뷰·수정 | sonnet | done | 평가 1회차 PASS 8.0, 보안 리뷰 HIGH 1(완전 삭제 Shift+Enter 우회)·MED 5 수정 2회차 반영, verify 통과(직접 확인). D-114(이월). 수정 뒤 재평가는 하지 않음. M8 상태 awaiting-device(실기기 M8-01~17) |
| 14d | FIX-1 M8 Rust 리뷰 반영 | tdd-guide(sonnet) | done | MED 6건(이동 썸네일 키·이름 창 닫힘·편집기 락·클립보드 락/패닉·저장 선검사). D-115. 커밋 63ebf51 |
| 15 | 3회차 보고서 | 직접 | done | docs/review/tailview-review-20261129.html. M9 이후는 예산 판단으로 시작하지 않음(라이선스 검토부터 포맷 10여 종). 다음: 실기기 확인 → M9, 사용자 판단 D-114·D-95·D-84 |
| 16a | M9 라이선스·특허 판정 | codec-license-analyst(opus) | done | D-116~D-123. 커밋 7eb2f8d. 사용자 확인 대상: D-123 코덱 특허(AV1 풀 등), D-116 MSRV 1.99 |
| 16b | M9a TIFF·TGA·PNM·QOI·ICO·HDR·EXR·DDS·PCX·CgBI·톤 매핑 | tdd-guide(sonnet) | done | 평가 1회차 PASS 7.95, 보안 HIGH 3(EXR 자료 창 96 GB abort·HDR/EXR 머리 증폭·ICO 안 PNG iCCP 폭탄)·MED 1 → 2회차 수정, Rust 리뷰 MED 5 → 3회차. D-124~D-137. 코어 시험 1089→1180. 커밋 5480693 |
| 16c | M9b PSD·PSB·J2K/JP2·JXL·JXR | tdd-guide(sonnet) | done | 평가 1회차 **FAIL 6.98**(JXL brotli 박스 폭탄 등), 보안 CRITICAL 1(JXL 프레임 사슬 스택 오버플로)·HIGH 2 → 2회차 수정, Rust 리뷰 HIGH 1(구조) → 3회차. 수정 뒤 재평가는 하지 않음. D-138~D-151. rust-version 1.99, 바이너리 +18.6%. 코어 1241. 커밋 385eedb |
| 16d | M9c AVIF·SVG·UGOIRA·RAW 미리보기 | tdd-guide(sonnet) | done | 평가 1회차 **FAIL 6.85**, 보안 CRITICAL 1(SVG 참조 사슬)·HIGH 3 → 2회차, Rust 리뷰 HIGH 3(style 재귀 abort 등) → 3회차. **AVIF(rav1d abort)·SVG(렌더 취소 불가)는 기본 꺼짐 기능**. 수정 뒤 재평가는 하지 않음. D-152~D-161. 코어 기본 1274·기능 켬 1319. 커밋 8db87d6 |
| 17 | M10 HEIC·CLIP | - | 미착수 | CLIP은 D-21 사용자 판단 대기, HEIC는 OS 디코더용 unsafe 격리 크레이트(D-26)·실기기 필요. 예산 판단으로 시작하지 않음 |
| 18 | M11 색 관리·보기 처리 | - | 5회차에서 완료 | 21행 참조 |
| 19 | 4회차 보고서 | 직접 | done | docs/review/tailview-review-20261130.html |
| 20a | M9b 재평가·수정 | viewer-evaluator·tdd-guide(sonnet) | done | 재평가 PASS 7.28(외부 도구 파일로 JXR·JXL 기본 켬 유지 확인) → 수정(애니메이션 JXL 회귀·PSD 투명도·JXR half·노이즈 예약, D-170) 재평가 PASS 7.98. 커밋 ddb1e38 |
| 20b | M9c 재평가·수정 | viewer-evaluator·tdd-guide(sonnet) | done | 재평가 FAIL 6.80 → 수정 2회차 FAIL 6.93 → 수정 3회차(SVG 검사를 usvg 트리 기준 닫힌 목록으로) PASS 7.60. D-175~D-178. 남은 CRITICAL: 켠 빌드의 필터 안 필터 702 B abort(D-178, 기본 꺼짐이라 영향 없음). 커밋 400f400 |
| 21 | M11 색 관리·보기 처리 | tdd-guide(sonnet) | done | 평가 PASS 8.1, Rust 리뷰 CRITICAL·HIGH 없음, 평가·리뷰 지적 3건 수정. D-162~D-169. 코어 1334·UI 317. awaiting-device(M11-01~03). 커밋 3d57cde |
| 22 | AVIF·SVG 격리 설계 문서 | general-purpose(opus) | done | docs/design/subprocess-isolation.md, D-179. 구현은 다음 회차. 커밋 f900f35 |
| 23 | 5회차 보고서 | 직접 | done | docs/review/tailview-review-20261130-3.html |
| 24 | AVIF·SVG 하위 프로세스 격리(ISO-2·3, ISO-4 macOS) | tdd-guide(sonnet) 2회 + 수정 1회 | done | 평가 PASS 8.65 → 보안 리뷰(opus) CRITICAL·HIGH 0·MEDIUM 3·LOW 7 수정 → 재평가 PASS 8.88, Rust 리뷰 반영. D-180~D-196. 코어(기능 켬) 1,458·통합 34·UI worker 3. 기본값 꺼짐 유지, 켜기 전 조건 D-195(ISO-1·footprint·Job Object, 이월). 커밋 b00cfb1 |
| 25 | M11b Display 모드 복사·저장·섬네일 정합 | tdd-guide(sonnet) | done | 평가 PASS 9.15, Rust 리뷰 CRITICAL·HIGH 0(MEDIUM 6 이월). D-197·D-198. 코어 1,352·UI 322. 커밋 cc48fa4 |
| 26 | 6회차 보고서 | 직접 | done | docs/review/tailview-review-20261130-4.html |
| 27 | M13 일괄 변환·명령줄 도구(+UI 대화상자) | tdd-guide(sonnet) 3회 | done | M13a 코어·CLI·벤치(D-199~D-205), M13b 대화상자(D-206~D-210). 평가 1회차 PASS 8.35(변이 8/8)+보안 HIGH 1·MED 3(원본 삭제 관문·임시 파일 청소·Rename O(n²)·격리 우회)·Rust HIGH 1 → 수정 13건(D-211~D-218) → 재평가 PASS 8.78. 코어 1,495·UI 348·CLI 45+8. AVIF 인코더 등은 사용자 판단 대기(D-199). 실기기 M13-01~13 |
| 28 | M14 슬라이드쇼·키오스크 | tdd-guide(sonnet) 2회 | done | 주입 시계 타이머·명령·설정·진행 막대·명령줄·키오스크(허용 목록 하나로 모든 경로 차단). 평가 1회차 PASS 7.85 + Rust 리뷰 HIGH 2(넘긴 직후 재그리기 누락·디스플레이 잠자기 미차단) → 수정 9건(D-229~D-235) → 재평가 PASS 8.58. 코어 1,569·UI 381(전체 4,192). 실기기 M14-01~11 |
| 29 | M15 설정·단축키 사용자 지정·OS 통합 | tdd-guide(sonnet) 2회 | done | 키맵·단축키 탭, 설정 내보내기·가져오기(백업·검증 먼저), OS 통합 생성물(실제 등록 안 함), #A9, --pos/--size/--renderer, 창 위치 복원. 평가 1회차 PASS 7.5 + 보안·Rust 합동 리뷰 MEDIUM 4 → 수정 8건(D-241~D-245) → 재평가 PASS 8.1, FIFO 설정 파일 정지 1건 직접 수정(D-246). 전체 4,383(코어 1,627·UI 413). 실기기 M15-01~10 |
| 30 | 7회차 보고서 | 직접 | done | docs/review/tailview-review-20261130-5.html. M13~M15 커밋 ee309a1·c975f3f·692e9c0. 사고 알림 포함(휴지통·실제 설정 파일·pkill) |
| 31 | M16 압축 확장(ZIPX·LZH·CAB)·R2 조사 | codec-license-analyst(opus), tdd-guide(sonnet) 3회, general-purpose(sonnet, R2) | done | 판정 D-249~D-252(chrono 놓침 D-264), 평가 1회차 PASS 8.6 + 보안 MEDIUM 1(UGOIRA의 ZIPX 우회)·Rust MEDIUM 5 → 수정 → 재평가 PASS 8.95. 플러그인은 구현 없음(D-253). R2: D-260~D-263(문서·스케치만). 시험 workspace 2,169. 커밋 c0b9a23·e0dc2dc·15aaf26. 실기기 M16-01~04 |
| 32 | 8회차 보고서 | 직접 | done | docs/review/tailview-review-20261130-6.html |

## 메모
- 4회차: `target/eval-tmp/`(5.7 GB)와 리뷰어가 `/tmp`에 만든 161 MB는 끝에 삭제함. 삭제 훅(Fact-Forcing Gate)은 사실을 적은 뒤 **같은 명령을 한 번 더 보내면** 통과시킨다(첫 시도 직후 사실 제시만으로는 막힘). 하위 에이전트는 이를 우회하지 않고 남겼다.
- 4회차: M9b·M9c는 수정 뒤 전체 재평가를 하지 않았다 → 5회차에서 재평가·수정 완료(20a·20b).
- 5회차: 평가 PASS 뒤에만 커밋(M9b·M9c 수정, M11). 삭제 훅은 사실(대상·되돌리기·사용자 지시 원문)을 적고 같은 명령을 다시 보내면 통과.
- 6회차: 평가 PASS 뒤에만 커밋(ISO, M11b). 보안 리뷰(opus)는 격리에만. 생성자가 `/tmp`의 옛 백업으로 `thumb/service.rs`를 덮어쓴 일이 있어(복구·diff 확인) 하위 에이전트 프롬프트에 `/tmp` 백업 금지를 넣을 것. 삭제 훅은 대상·되돌리는 방법·사용자 지시 원문을 적고 같은 명령 재전송.
- 7회차: M13~M15를 평가 PASS(재평가) 뒤에만 커밋. 리뷰는 예산 때문에 M14는 Rust만, M15는 보안·Rust 합동 1회. 하위 에이전트가 시험·재현에서 실제 사용자 휴지통·실제 설정 폴더를 건드린 일이 있었다 → 프롬프트에 `TAILVIEW_SETTINGS_DIR` 주입·실제 휴지통 금지·pkill 금지·stdin 대기 명령 금지를 넣을 것. 삭제 훅은 대상·되돌리기·사용자 지시 원문을 적고 같은 명령 재전송(재전송 때 파일·Edit 훅도 같음: 사실 제시 후 같은 호출).
- 8회차: 삭제 훅·Edit 훅은 사실 제시 뒤 같은 호출 재전송. 에이전트 대기는 10분 단위 폴링이라 비용이 늘어난다(대기 호출 한 번에 약 $1~2) → 다음엔 긴 구현 대기를 줄이도록 한 번에 큰 단위로 맡길 것. M16 재평가 뒤 시험·문서만 보강하고 평가자 재확인 없이 verify로 확인했다.
