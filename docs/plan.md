# 제품 계획

> 상태: 준비 단계(2026-11-03). 하네스와 빈 앱 골격만 있다. 기능 코드는 없다.

## 앱 정의

- Windows·macOS용 이미지 뷰어. Rust 네이티브 + egui/eframe(wgpu 렌더러).
- 한국어 UI 우선, 영어를 같은 구조로 지원.
- 벤치마킹 대상: 반디뷰. 조사 결과는 [benchmark/bandiview.md](benchmark/bandiview.md). 클린룸(기능 이름 수준).
- 이름은 꼬리뷰(영어·식별자 tailview)로 확정([decisions.md](decisions.md) D-01).

## 핵심 가치

1. **빠르다.** 열기·넘김 지연을 숫자로 정하고 잰다([design/performance.md](design/performance.md)).
2. **죽지 않는다.** 손상·거대·악성 파일에도 오류로 끝난다([design/fuzzing-plan.md](design/fuzzing-plan.md)).
3. **두 OS에서 같다.** macOS도 1급 지원(반디뷰는 Windows 전용).
4. **깨끗하다.** 퍼미시브 라이선스 의존성, 광고 없음.

## MVP 범위 (M1~M3)

- 열기: 파일·폴더, 명령줄 인자, 끌어다 놓기.
- 탐색: 이전/다음/처음/끝, 정렬(이름 자연순·날짜·크기), 미리 디코드.
- 보기: 창 맞춤, 100%, 마우스 위치 기준 휠 확대, 끌어서 이동, 전체 화면, 보기 회전·뒤집기, EXIF 방향 반영.
- 포맷: JPG, PNG, GIF(애니메이션), WebP(정지·애니메이션), BMP.
- 파일: 휴지통으로 삭제(확인 후).
- 단축키 표와 도움말, 한국어 UI, HiDPI.

MVP 밖(이후 마일스톤): 압축·만화 보기, 두 쪽·오른쪽→왼쪽, 썸네일, 슬라이드쇼, EXIF 패널, AVIF·JXL·HEIC·PSD·RAW, 색 관리, 편집·변환, 웹툰 모드.

## 마일스톤

[design/milestones.md](design/milestones.md)가 기준이다(상태 열 포함).

## 관련 문서

| 문서 | 내용 |
|------|------|
| [design/architecture.md](design/architecture.md) | 크레이트 계층, 데이터 흐름 |
| [design/tech-candidates.md](design/tech-candidates.md) | 라이브러리 비교와 추천안 |
| [design/performance.md](design/performance.md) | 성능 목표와 측정 방법 |
| [design/fuzzing-plan.md](design/fuzzing-plan.md) | 적대적 입력 테스트·퍼징 |
| [decisions.md](decisions.md) | 결정 기록(잠정 채택 포함) |
| [assets.md](assets.md) | 자산·샘플 출처 |
| [checklists/device-checklist.md](checklists/device-checklist.md) | 실기기 확인 항목 |
