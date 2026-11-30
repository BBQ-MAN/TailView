# 마일스톤 (재계획 v2, 2026-11-18)

상태: `todo` / `in-progress` / `done` / `awaiting-device`(코드 완료, 실기기 확인 남음) / `blocked`.
완료 조건은 자동 테스트나 측정으로 확인할 수 있게 쓴다. 성능 목표 id는 [performance.md](performance.md).

**범위 열의 `#C6`·`#H1` 같은 표기는 [기능 전수 목록](../benchmark/feature-inventory.md)(반디뷰 v8.05, A~O 15개 영역)의 항목 ID다.**
영역 글자 + 항목 번호. 마일스톤 번호(M1…)와 헷갈리지 않게 항목 ID에는 `#`를 붙인다(슬라이드쇼 영역 M은 `#M1`, `#M2`).
한 항목이 둘로 나뉘면 괄호로 어느 부분인지 적는다(`#A1(열기)` / `#A1(하위 폴더)`). **전수 목록의 모든 항목이 아래 표 어딘가에 있어야 한다**(맨 아래 "추적 점검").
사용자 방침(2026-11-18): 반디뷰 유료(PRO) 기능까지 전부 목표. 광고 없음·무료·Windows+macOS. 클린룸(기능 이름·동작만, 단축키·문구·아이콘은 따로).

## 일정 표

MVP = M1~M3. 이후는 아래 순서. `R*`은 기술 조사 마일스톤(코드 대신 조사·시제품·결정 기록)이고, 앞선 결정 항목이 풀려야 뒤 마일스톤이 시작된다.

| ID | 제목 | 범위(전수 목록 ID) | 완료 조건(요약) | 성능 | UI | 상태 |
|----|------|--------------------|-----------------|------|----|------|
| M0 | 골격·하네스 | 워크스페이스, verify.sh, CI 초안, 헤드리스 스모크 | `./verify.sh --windows` 통과, 빈 창 실행 | - | 예 | awaiting-device |
| M1 | 한 장 열기·보기 | #A1(열기·닫기) #A2(파일·폴더 인자) #A3(끌어다 놓기) #C1 #C3(휠 확대·마우스 기준) #C8(끌어서 이동) #D8 #D11 #E4 #G1(JPG·PNG·BMP·WebP·GIF 첫 프레임) #N6(ko·en 문구 표). 그 밖에: 대화상자 열기, 오류 표시, 한글 글꼴, 입력 상한, 제어 채널+스크린샷, 벤치 도구 | 포맷별 디코드 테스트, 적대적 입력 목록(fuzzing-plan 1절 M1) 통과, 누락 키 테스트, 스크린샷으로 한글 "꼬리뷰" 확인 | P1, P2, P6 | 예 | awaiting-device |
| M2 | 폴더 탐색 | #A3(Shift 놓기 추가) #A1(하위 폴더·새 창) #B1 #B5(자연순·날짜·크기) #D1 #K1(휴지통 삭제·확인). 그 밖에: 프리페치·바이트 상한 캐시 | 정렬 테스트, 캐시 상한 테스트, 삭제 확인 대화 테스트, 넘김 벤치 | P3, P4, P5, P6 | 예 | awaiting-device |
| M3 | MVP 마감 | #F1(GIF·WebP·APNG) #F2 #F3 #A8 #C2 #C3(단계·1% 미세·꽉 차게 멈춤) #C4 #C7 #C8(휠 스크롤 속도) #D2(창 테두리 숨기기만. **컨트롤 바 자동 숨김은 M15로 이월**) #D3 #D4 #D5 #D6 #N7(macOS Apple Silicon). 그 밖에: 단축키 표·도움말 화면, 설정 저장, 접근성 점검, 패키징(macOS .app, Windows .exe, 앱 아이콘) | 애니메이션 프레임 타이밍 테스트, 단축키 표=도움말 테스트, `ecc:a11y-architect` 지적 반영 | P1~P6 재측정 | 예 | awaiting-device |
| M4 | 압축·만화 | #A5(ZIP·CBZ·7Z·CB7·TAR/TGZ·중첩·솔리드·코드페이지) #C5 #F4(두 장 보기에서 재생). 두 쪽 보기, 오른쪽→왼쪽, 표지 따로 | 압축 폭탄·경로 탈출·항목 수 상한 테스트, 쪽 배치 테스트 | P7 | 예 | awaiting-device |
| M5 | 웹툰 모드 | #C6 #F4(웹툰에서 재생). 세로 연속 스크롤, 간격, 위치 고정, 파일 단위 이동, PSD/PSB/CLIP 저장 반영(포맷은 M9·M10 뒤 연결) | 가상화 스크롤 테스트(1000장 폴더 메모리 상한), 스크롤 프레임 벤치 | P9(신규) | 예 | awaiting-device |
| M6 | 썸네일·파일 선택창·정렬 확장 | #B2 #B3 #B4 #B5(확장) #A6 #A7 #A11. 썸네일 목록 | 썸네일 생성 벤치, 폴더 감시 테스트, 목록 캐시 무효화 테스트 | P8 | 예 | awaiting-device |
| M7 | 메타데이터 | #J1 #J2(포맷별은 M9 이후 채움) #J3 #J4 #J5 | EXIF·XMP 손상 입력 테스트, AI 프롬프트 파서 테스트 | - | 예 | awaiting-device |
| M8 | 파일 관리 | #A4 #A10 #K1(완전 삭제·긴 경로) #K2 #K3 #K4 #K5 #K6 #K7 #K8 #J6 | 덮어쓰기·이동 안전 테스트(원본 보존), 클립보드 왕복 테스트 | - | 예 | awaiting-device |
| M9 | 포맷 확장 | #G1(PSD·DDS·JXR·J2K·JP2·TGA·TIFF·PCX·PNM·BPG·CgBI) #G2 #G3 #G4 #F1(AVIF·BPG 애니·UGOIRA) #H3(HDR 이미지를 SDR로 톤 매핑) | 포맷별 디코드·손상 테스트, 크레이트 라이선스 판정 | P1 | 아니오 | awaiting-device (M9a·M9b·M9c 커밋. AVIF·SVG는 기본 꺼짐 기능 `avif`·`svg`(D-152·D-158, 켜는 조건은 사용자 판단). 미지원·이월: BPG·애니 AVIF·TIFF 여러 쪽·DNG JXL 미리보기·실물 RAW 확인 — D-132·D-144·D-157·D-161) |
| M10 | HEIC·CLIP | #G6 #G7 (HEIC 방식·CLIP 해석 범위는 `tech-candidates.md` 판정을 따른다) | 포맷별 디코드·손상 테스트, 특허·라이선스 결정 기록 | P1 | 아니오 | todo |
| M11 | 색 관리·보기 처리 | #I1 #I2 #I3 #E1 #E2 #E3 #E5 #E6 (보기용, 파일 안 바뀜) | 색 변환 정확도 테스트, 필터 셰이더 골든 이미지 테스트 | P10(신규) | 예 | awaiting-device (평가 PASS 8.1. 보기 처리·ICC→sRGB 변환·모니터 프로파일 파일 지정 완료. 이월: OS 모니터 프로파일 자동 감지(#I2)·색 정책 실시간 전환·애니메이션/HDR ICC — D-169. Display 모드 내보내기·섬네일 정합은 M11b에서 해결: D-197·D-198) |
| R1 | 조사: HDR 출력 경로 | egui/wgpu HDR 표면(Windows DXGI·macOS EDR) 시제품, 톤 매핑 방식. #H1 #H2의 선행 | 시제품 스크린샷·결정 기록 | - | 예 | todo |
| M12 | HDR 출력 | #H1 #H2 (R1 결과에 따라 범위 조정) | HDR/SDR 혼합 표시 골든 테스트, 톤 매핑 단위 테스트 | - | 예 | todo |
| M13 | 일괄 변환·명령줄 도구 | #L1 #L2 #L3 #L4 #L5 #L6 #L7(명령줄) #L8(고속·HEIC·CLIP 변환). 크레이트 `tailview-cli` 추가 | 변환 왕복 테스트, 덮어쓰기 안전 테스트, 처리량 벤치 | P11(신규) | 예 | awaiting-device (평가 PASS 8.78. 코어 convert·tailview-cli·대화상자 완료. 미도입·이월: AVIF·손실 WebP·TIFF 여러 쪽·Ctrl+C·Windows 화면 보호기·HEIC·CLIP 변환 — D-199·D-204·D-211~D-218) |
| M14 | 슬라이드쇼·키오스크 | #M1 #M2 | 타이머 테스트, 키오스크 자동 실행 테스트 | - | 예 | awaiting-device (평가 PASS 8.58. 슬라이드쇼·키오스크·명령줄 완료. 이월: Windows 화면 보호기·OS 키·다중 모니터·키오스크 일시정지 영구 — D-219~D-235) |
| R2 | 조사: OS 썸네일 공급자·리모컨 | Windows 셸 확장(IThumbnailProvider)·macOS Quick Look 확장, 외부 제어 방식. #N4 #N5의 선행 | 시제품·결정 기록, unsafe 격리 크레이트 방안 | - | 아니오 | done(조사) (2026-11-30: Windows 썸네일 가능·조건부(마일스톤 2개, `tailview-shell-win` cdylib, svg·avif 제외), macOS Quick Look 가능하나 보류(서명 환경·시스템 UTI 충돌, `.appex`+`tailview-ffi`), 외부 제어 최소안 가능(명령줄+단일 인스턴스, 기존 loopback 채널 재사용, 새 의존성 0). `docs/design/os-integration-r2.md`·D-260~D-263) |
| M15 | 설정·단축키 사용자 지정·OS 통합 | #N1 #N2 #N3 #N4 #N5 #A2(창 위치·바로가기 스위치) #A9 #D7 #D9 #D10 #K9 #K10 #L7(우클릭 변환) #N7(Windows ARM64) | 단축키 충돌 테스트, 설정 내보내기·가져오기 왕복 테스트, 파일 연결 등록·해제 실기기 확인 | - | 예 | awaiting-device (평가 PASS 8.1. 단축키 키맵·설정 내보내기/가져오기·OS 통합 생성물(.reg·plist·Quick Action)·확장자 목록·--pos/--size/--renderer·창 위치 복원 완료. 실제 레지스트리·LaunchServices·ARM64 컴파일은 실기기. 이월: #N4·#N5(R2)·#D10·#K9·#K10·#D2·마우스 단축키·.lnk — D-236~D-246) |
| M16 | 압축 확장·플러그인 | #A5(RAR·LZH·ALZ·EGG·CAB·ISO·UDF·ZPAQ·ZIPX·ZSTD) #G5(런타임 플러그인) (라이선스 결정에 따라 일부는 안내만) | 형식별 압축 안전 테스트, 플러그인 격리 방식 결정 기록 | - | 아니오 | awaiting-device (평가 1회차 PASS 8.6 → 보안·Rust 리뷰 반영(CRITICAL·HIGH 0) → 재평가 PASS 8.95. 실기기 M16-01~04 남음. 2026-11-30: ZIPX(LZMA·XZ·PPMd·Deflate64)·LZH/LHA·CAB 읽기와 안전 시험·전수 훑기, 지원 밖 형식 이름을 넣은 안내 문구. ZSTD는 M4a에서 완료. 안내만: RAR(D-09)·ALZ·EGG·ISO·UDF·ZPAQ(D-252). 플러그인은 구현 없음(D-253). 이월: 실제 WinZip·makecab·lha 파일 확인. — D-249~D-259) |

## 비 목표

- #O(에디션 차이): 꼬리뷰는 에디션이 없다. 모두 무료·광고 없음.

## 의존·순서 메모

- 플랫폼 제약이 큰 항목(HDR 출력·OS 썸네일 공급자·리모컨)은 R1·R2에서 기술 조사를 먼저 하고 결정 항목으로 남긴다. 조사 결과 불가능하면 해당 항목은 "안내만"으로 바꾸고 `decisions.md`에 기록한다.
- M5(웹툰)·M7(메타데이터)·M8(파일 관리)은 M4 이후 순서를 바꿔도 된다. M9·M10 포맷은 M5·M7의 일부(PSD 실시간 반영, 포맷별 메타)가 뒤에서 채워진다.
- 성능 목표 P9~P11은 해당 마일스톤을 시작할 때 `performance.md`에 숫자를 정한다.
- 각 마일스톤은 오케스트레이터 4~6단계(GAN 루프 + TDD + ECC 리뷰)를 거친다. 입력 파일을 읽는 마일스톤은 `ecc:security-reviewer`를 부른다.

## 추적 점검

전수 목록의 모든 항목 ID가 이 문서에 있는지 확인한다(빈 목록이어야 한다). 스크립트: `docs/design/check_inventory.py`.

```
python3 -I docs/design/check_inventory.py
```
