# 자산·샘플 출처 기록

규칙: 직접 만든 것만 쓴다. 코드로 생성하거나 Codex CLI로 생성한다. 경쟁 앱·타사 자산 금지. 이미지 안에 글자·로고 금지.

## 생성 방법

| 종류 | 방법 | 위치 | 커밋 |
|------|------|------|------|
| 단위 테스트 이미지 | 테스트 코드가 메모리에서 생성(`image` 크레이트로 인코딩) | 없음(메모리) | 코드만 |
| 벤치 입력 | 고정 시드 노이즈+그라디언트, 품질 90 JPEG. `cargo run --release -p tailview-core --example bench_fixtures -- gen` (24 MP·100 MP). 코어 디코드 시간: `... -- decode <파일> [횟수]` | `target/bench-fixtures/` | 안 함 |
| 압축 벤치(P7·솔리드) | `bench_archive -- gen`이 1400×1000 노이즈 JPEG 200쪽(시드마다 다름, 합계 약 103 MB)을 만들어 `cbz-200.cbz`(zip 저장), `solid-200.7z`(LZMA2 한 블록), `tar-200.tar.gz`·`.tar.xz`·`.tar.zst`로 묶는다. 측정: `bench_archive -- open <파일> [반복]`(목록 → 첫 쪽 디코드, 반복마다 기억한 압축을 비움), `-- page <파일>`(앞에서 뒤로 쪽마다 읽기). 앱: `target/control/release/tailview --control --bench-open <파일>`. 시험의 압축은 모두 `crates/core/src/archive/testgen.rs`가 코드로 만든다(저장소에 바이너리 없음) | `target/bench-fixtures/` | 안 함 |
| 폴더 목록 벤치(P5) | 빈 파일 N개(한글·숫자·대소문자 섞인 이름, 이미지 90%·그 밖 10%)를 코드로 만든다. `cargo run --release -p tailview-core --example bench_list -- [개수=10000] [반복=21]` | `target/bench-fixtures/list-<개수>/` | 안 함 |
| 두 쪽 보기 벤치 | `bench_fixtures -- spread`: 세로로 긴 4000×6000(24 MP) JPEG 12쪽(서로 다른 4장 + 하드 링크). 실행은 `scripts/bench-spread.sh` | `target/bench-fixtures/spread-24mp/` | 안 함 |
| 넘김 벤치(P3·P4·P6) | `bench_fixtures -- flip`: `flip-small`(서로 다른 1280×960 JPEG 105장, 시드마다 다름)과 `flip-24mp`(서로 다른 24 MP JPEG 4장 + 하드 링크 101개). 실행은 `scripts/bench-flip.sh` | `target/bench-fixtures/flip-*` | 안 함 |
| 웹툰 스크롤 벤치(P9) | `bench_fixtures -- webtoon`: 폭 800 · 높이 3600·3800·4000·4200·4400 JPEG(품질 90, 고정 시드 노이즈+그라디언트) 1000장. 서로 다른 5장 + 하드 링크 995개(높이가 섞여 추정 → 확정 보정도 일어난다). 실행은 `scripts/bench-scroll.sh`(`--bench-scroll <폴더> --seconds N --speed 3000`) | `target/bench-fixtures/webtoon-1000/` | 안 함 |
| 웹툰 스크린샷 입력(M5) | `scripts/make_webtoon_fixtures.py`: 폭 400 · 높이 300·500·700·900 PNG 12장(장마다 배경색·큰 순번·위아래 눈금 띠를 코드로 그림)과 같은 장들의 CBZ(저장). 실행은 `scripts/shots-webtoon.sh` | `target/webtoon-fixtures/` | 안 함 |
| 스크린샷 증거 입력(M2) | `scripts/make_shot_fixtures.py`: 한글 이름(`사진 1·2·10.png`)·자연순 확인용(`img2`·`img10`·`photo`) PNG 6장, 장마다 배경색과 순번 숫자를 코드로 그린다. 실행은 `scripts/shots-flow.sh` | `target/shot-fixtures/` | 안 함 |
| 퍼징 말뭉치 | 생성 코드 | `fuzz/corpus/` | 안 함 |
| 아이콘 변환물(M3) | `scripts/make-icons.sh`(macOS 전용): `sips`로 원본 `assets/icon-1024.png`를 줄여 `iconutil`로 `.icns`, 7개 크기(16·24·32·48·64·128·256)를 `scripts/make_ico.py`(표준 라이브러리만, PNG-in-ICO: 헤더 6 B + 항목 16 B씩 + PNG 바이트)로 묶어 `.ico`, 256 px PNG는 창 아이콘용 | `assets/` | 함 |
| 앱 아이콘 등 | `codex exec --skip-git-repo-check -s workspace-write -C . "<영어 프롬프트>. Save ... as <name>.png"` | `assets/` | 함 |

## 기록

| 파일 | 방법 | 프롬프트·생성 코드 | 날짜 | 라이선스 |
|------|------|--------------------|------|----------|
| `assets/icon-1024.png` | Codex CLI (2026-11-30 교체본: 사용자 승인 원본 `_inbox/brand/icon-1024.png`, 글자·로고 없음) | "Create a 1024x1024 square app icon for a photo viewer app. Design: a soft rounded fox-like bushy tail, curved in a gentle S shape, in warm orange with a cream-white tip, placed inside a rounded photo-frame (rounded rectangle border) on a deep teal background. Flat modern vector style, subtle shadow, centered with safe margins for a macOS squircle mask. Absolutely no text, no letters, no logos, no trademarks. Do not imitate any existing app icon. Save the result as assets/icon-1024.png" | 2026-11-18(최초) → **2026-11-30 교체** | 직접 생성(타사 자산 없음). 글자·로고 없음 확인(눈으로). 교체본은 Codex CLI 생성(2026-11-30), 사용자 승인. .icns/.ico 변환과 연결은 M3 패키징 |
| `assets/icon.icns` | `scripts/make-icons.sh`(sips + iconutil): 16·32·128·256·512 px와 각 @2x | 위 원본 변환(코드·스크립트) | 2026-11-18 | 원본과 같음(직접 생성) |
| `assets/icon.ico` | `scripts/make_ico.py`: sips로 만든 PNG 7장을 PNG-in-ICO로 조립(새 의존성 없음). Windows exe 아이콘은 `crates/ui-egui/build.rs`(winresource)가 박는다 | 위 원본 변환(코드·스크립트) | 2026-11-18 | 원본과 같음 |
| `assets/icon-256.png` | 같은 스크립트의 256 px 결과. `ViewportBuilder::with_icon`이 `include_bytes!`로 쓴다 | 위 원본 변환(코드·스크립트) | 2026-11-18 | 원본과 같음 |

변환물의 알려진 한계: 원본 `icon-1024.png`가 8비트 RGB(알파 없음, 꽉 찬 정사각형 배경)라 `.icns`·`.ico`도 투명 모서리가 없다. macOS Dock에서 둥근 사각형(squircle) 마스크가 자동으로 안 씌워질 수 있다 → 실기기 확인(M3P-02), 필요하면 M15에서 모서리를 투명하게 다시 만든다.

## README 이미지(2026-11-30)

- `docs/images/readme-hero.png`: Codex CLI 생성(2026-11-30, 사용자 승인 원본 `_inbox/brand/readme-hero.png`), 글자·로고 없음.
- `docs/images/screens/*.png`: 앱 스크린샷(`_workspace/gan/M*/shots/`)을 `sips -Z 720`으로 줄인 것. 입력은 전부 코드가 만든 합성 이미지(개인 파일·경로 없음).

## M4b 두 쪽 보기 시험 입력

타사 이미지 없음. `scripts/make_book_fixtures.py <폴더>`(표준 라이브러리만)가 `target/book-fixtures/`에 세로로 긴 400×600 PNG 6장(`book/page-1.png`…, 쪽마다 배경색이 다르고 쪽 번호를 7세그먼트 모양으로 그림)과 같은 쪽의 압축 없는 `book.cbz`를 만든다(커밋하지 않음). 헤드리스 시험의 PNG·GIF·ZIP은 시험 코드가 만든다. 스크린샷: `scripts/shots-spread.sh <출력 폴더>` → `_workspace/gan/M4/shots/`.

## M7 메타데이터 시험 입력

타사 이미지 없음. 전부 코드로 만든다: `tailview_core::meta::samples`(시험·예제만 부르는 생성기: TIFF/EXIF 빌더 `build_tiff`·`IfdSpec`, `jpeg_with_exif`·`jpeg_with_xmp`·`png_with_chunks`·`text_chunk`/`ztxt_chunk`/`itxt_chunk`, A1111·ComfyUI·NovelAI 본문). `cargo run --release -p tailview-core --example meta_fixtures -- gen target/meta-fixtures`가 `exif-camera.jpg`(EXIF·내장 썸네일), `gps-seoul.jpg`(북·동), `gps-buenos-aires.jpg`(남·서), `xmp.jpg`, `long-korean.jpg`(긴 한글 UserComment), `sd-a1111.png`·`comfy.png`·`novelai.png`·`raw-text.png`, 손상 `broken-exif.jpg`·`truncated.png`·`ztxt-bomb.png`(32 MiB 0을 압축), `pair/a.jpg`·`pair/b.jpg`를 만든다(커밋하지 않음). 촬영 일시·카메라 이름 등은 모두 가상 값("ACME"). `meta_fixtures -- bench`는 12 MiB 24 MP JPEG를 임시 폴더에 만들어 읽기 시간을 잰다. 스크린샷: `scripts/shots-meta.sh <폴더>`.

## M6a 썸네일·감시 시험 입력

타사 이미지 없음. 전부 코드로 만든다: 시험은 `crate::testutil`(`png`·`jpeg`·`jpeg_with_orientation`·`png_with_size`·`jpeg_with_size`)과 `archive::testgen`(압축 항목·압축 폭탄 시늉: 0으로 채운 32 MiB 항목)로, 압축 항목 뒤쪽 EXIF 시험은 `meta::samples`의 `png_with_chunks`로 5 MiB 알 수 없는 청크 뒤에 `eXIf`를 붙여 만든다. 벤치 예제 `crates/core/examples/bench_thumbs.rs`는 고정 시드 노이즈 + 그라디언트 JPEG(품질 90)를 `target/bench-fixtures/thumbs-<장수>-<가로>x<세로>/`에 만든다(커밋하지 않음, `bench_fixtures`의 `make_jpeg`와 같은 방식).

## M6b 썸네일 시험·스크린샷 입력

타사 이미지 없음. 전부 코드로 만든다: 헤드리스 시험은 시험 코드가 PNG를 만든다(같은 30×40 PNG를 복사해 1000장 폴더 등). 벤치 입력은 `cargo run --release -p tailview-core --example bench_fixtures -- thumbs`가 `target/bench-fixtures/thumbs-1000/`(1600×1200·2000×1500·2400×1600·2400×2000·2800×2100 JPEG 품질 90, 고정 시드 노이즈 + 그라디언트 5종 + 하드 링크 995개)를 만든다(커밋하지 않음). 스크린샷 입력은 `scripts/make_thumbs_fixtures.py <폴더> [24mp.jpg]`(표준 라이브러리만): `many/p0001.png … p1000.png`(128×96·96×128·96×96 PNG를 돌려 가며 장마다 다른 배경색 + 큰 순번 숫자(7세그먼트) + 노란 테두리, `p0498`·`p0503`은 일부러 깨뜨린 파일)와 `slow/s01.jpg … s36.jpg`(`bench_fixtures -- gen`의 24 MP JPEG 하드 링크 + 깨진 `s05.jpg`). 실행은 `scripts/shots-thumbs.sh <출력 폴더>`(두 쪽·웹툰 장면은 M4b·M5b 입력 `target/book-fixtures`·`target/webtoon-fixtures`를 다시 쓴다) → `_workspace/gan/M6/shots/`.

## M9a 포맷 시험 입력

타사 이미지 없음. 전부 코드로 만든다(저장소에 파일 없음): `crates/core/src/decode/testgen.rs`가 TIFF(IFD·태그를 직접 써서 비압축·LZW(표 없는 9비트 코드)·Deflate·PackBits·두 바이트 순서·방향·ICC·여러 쪽·순환)·TGA 머리·ICO(PNG 항목)·PCX(RLE·팔레트)·DDS(머리·BC1 단색·BC7 mode 6 단색·BC6H mode 11 단색)·애플 CgBI PNG(순수 deflate·BGRA·미리 곱한 알파·필터 0~4)를 바이트로 조립한다. QOI·HDR·EXR·ICO·TIFF 일부는 `image` 인코더로 만든 뒤 바이트를 고쳐(EXR 창·청크 크기) 적대적 입력으로 쓴다.

## M9b 포맷 시험 입력

타사 이미지 없음. 전부 코드로 만들거나, 코드가 만든 이미지를 도구로 인코딩한 작은 바이트 배열이다(저장소에 파일은 없다).
- **PSD·PSB**: `crates/core/src/decode/testgen_m9b.rs`가 머리·구역·RLE(PackBits)·ZIP·예측기·리소스(ICC)를 바이트로 직접 조립한다(Adobe 공개 명세 기준). 시험 이미지는 수식(`val(c, x, y)`)으로 만든다.
- **JPEG 2000·JPEG XL**: `crates/core/src/decode/testvec.rs`의 바이트 배열(각 1 KB 이내). 수식으로 만든 8x4·40x24 이미지를 **무손실**로 인코딩한 결과다(픽셀 값이 배열 위 주석의 식 그대로). 도구: JPEG 2000 = Pillow 13.0.0(OpenJPEG 2.5.4, `irreversible=False`, 타일은 `tile_size=(16,16)`), JPEG XL = `imagecodecs` 2026.11.11(libjxl, `lossless=True`, 컨테이너·16비트·float32 포함). 2026-11-29, 임시 가상환경(`target/eval-tmp/`)에서 만들고 지웠다. 라이선스: 이미지 내용이 수식이라 저작권 대상이 아니다.
- **JPEG XR**: 시험이 `jxr` 크레이트의 인코더(`jxr::encode`, 무손실)로 만든다. 바이트 배열 없음.
- **JXL 머리 변조**(`jxl_head`·`jxl_head_with_icc`·`jxl_head_xyb_space`·`jxl_with_orientation`: 원본 머리 비트에 방향 칸을 끼워 다시 조립)와 **J2K SIZ 변조**(`j2k_siz`)·**JP2 박스 조립**(`jp2_wrap`)은 시험 코드가 비트·바이트 단위로 쓴다.
- 퍼징 중 찾은 회귀 입력 1개(`JXL_FEED_LOOP_REGRESSION`, 267바이트)는 위 JXL 벡터를 변이시킨 것이다.
- 측정용 큰 파일(4096x3072 등)은 같은 도구로 `target/eval-tmp/`에 만들어 계수 할당기로 잰 뒤 지웠다(커밋 안 함).
- **2회차 수정 시험**(`tests_m9b3.rs`, 파일·바이트 배열 추가 없음): JXL 프레임 머리·TOC를 비트로 직접 쓰고(`jxl_frame`: 실제 프레임 129바이트와 **바이트 단위로 같은 출력**을 먼저 확인), 원본 프레임의 자료 123바이트를 재사용해 참조 사슬 파일을 만든다. 3 GiB를 푸는 brotli 폭탄(`brotli_zero_bomb`: 기호 하나짜리 접두 부호, 메타블록 하나가 16 MiB)·내장 ICC 엔트로피 스트림(`jxl_icc_stream`)·J2K COD·COC·SOT(`j2k_cod`·`j2k_coc`·`j2k_stream`)·JXR 머리 플래그 변조는 전부 시험 코드가 비트·바이트로 쓴다. 측정용 4096×3072 회색·노이즈 RGBA 파일은 imagecodecs·Pillow로 `target/eval-tmp/samples2/`에 만들어 잰 뒤 남겨 두었다(커밋 안 함, 삭제 훅 방침상 지우지 않음).

## M9c 포맷 시험 입력

타사 이미지 없음. 전부 코드로 만들거나, 코드가 만든 그림을 도구로 한 번 인코딩한 작은 바이트 배열이다(저장소에 파일은 없다).
- **AVIF**: `crates/core/src/decode/testvec_avif.rs`의 바이트 배열 3개(AV1 항목 59바이트 둘 + 알파 있는 완전한 AVIF 488바이트). 가로 빨강·세로 초록 그러데이션 16×8(파랑 128, 알파 있는 쪽은 가로로 알파 감소)을 **ravif 0.13.0(rav1e 0.8.1, 속도 10·화질 70, 8·10비트)**으로 인코딩한 결과다. 도구는 `target/eval-tmp/avifgen/`의 임시 크레이트(워크스페이스 의존성·개발 의존성 아님, `cargo build --release --offline`로 레지스트리 캐시만 썼다)였고 이미지 내용이 수식이라 저작권 대상이 아니다. 컨테이너는 `testgen_avif.rs`가 `ftyp`·`meta`(`hdlr`·`pitm`·`iloc`·`iinf`·`iprp`·`ipco`·`ipma`)·`mdat`를 바이트로 조립한다(`irot`·`imir`·`colr` 등 속성은 시험이 끼운다). 측정용 큰 파일(4096×2048·2048×1024 노이즈·알파 노이즈 등)은 같은 도구로 `target/eval-tmp/avif/`에 만들어 잰 뒤 남겨 두었다(커밋 안 함, 삭제 훅 방침상 지우지 않음).
- **SVG**: 시험이 문자열로 쓴다(`tests_svg.rs`). svgz는 `flate2` 인코더, 데이터 URL 그림은 `image`의 PNG 인코더 + 자체 base64. 외부 참조 시험은 `target/eval-tmp/svg-ext/`에 PNG 한 장을 쓰고 읽히지 않음을 확인한다. 측정용 4.7 MB SVG(경로 45,000개)는 `target/eval-tmp/big.svg`(Python 한 번, 커밋 안 함).
- **격리 측정 입력(ISO-4)**: `crates/core/examples/bench_isolate.rs`가 아이콘·Inkscape식·45,000 경로 SVG를 코드로 만들고(`svg3`·`folder`·`text`), `noise-png`가 고정 시드 노이즈 PNG를 만든다. 12 MP AVIF는 그 PNG를 시스템에 설치된 `avifenc -s 10 -q 60`으로 한 번 인코딩한 것이다(`target/eval-tmp/iso/`, 커밋 안 함). 702 B 필터 안 필터 SVG(T1)는 `crates/core/tests/isolate.rs`의 `nested_filter_svg()`가 평가 006 C1의 구조 그대로 문자열로 만든다. T1 AVIF 한 바이트 변조는 `testvec_avif.rs`의 벡터 오프셋 14를 0x5A로 바꾼 것이다(`tests/isolate.rs`·`crates/ui-egui/tests/worker.rs`가 코어의 `testgen_avif.rs`·`testvec_avif.rs`를 `#[path]`로 가져다 쓴다).
- **UGOIRA**: `archive::testgen::zip`(ZIP 조립) + `image` PNG 인코더 + 시험이 쓴 `animation.json`(`tests_ugoira.rs`).
- **RAW**: `tests_raw.rs`가 TIFF IFD(DNG·NEF 모양, CR2 모양)·RAF 머리·CR3 상자·CRW CIFF 힙을 **바이트로 직접 조립**하고 미리보기 JPEG은 `testutil::jpeg`(image 인코더). 실제 카메라 파일이 아니다.


## M13a 일괄 변환 시험 입력

타사 이미지 없음. 전부 코드로 만든다(저장소에 파일은 없다).
- **코어 시험**(`crates/core/src/convert/tests_*.rs`): `testutil`의 그라디언트·JPEG(방향 태그는 `jpeg_with_orientation`)·거짓 크기 PNG·JPEG(`png_with_size`·`jpeg_with_size`)와 `image` 인코더가 만든 PNG·GIF(프레임 3개)·TIFF. 여러 쪽 TIFF는 한 쪽짜리 TIFF의 첫 IFD를 끝에 한 벌 더 붙이고 연결해 만든다(`two_page_tiff`). 압축이 안 되는 큰 출력이 필요한 취소 시험은 고정 시드 선형 합동 난수 무늬 PNG(400×400). EXIF는 시험이 TIFF 머리·IFD를 직접 조립한다(`exif_with_orientation`: 방향 태그 하나, 두 바이트 순서).
- **명령줄 시험**(`crates/cli/src/tests_run.rs`·`tests/cli.rs`): `image` 크레이트로 만든 작은 PNG. 임시 파일은 `target/eval-tmp/`에만 만들고 시험이 끝나면 지운다.
- **P11 벤치**(`crates/core/examples/bench_convert.rs`): 6000×4000 JPEG 20장을 고정 시드 노이즈 + 그라디언트로 만들고 화질 90으로 인코딩한다(`target/bench-fixtures/convert-20-6000x4000/`, 커밋 안 함; `bench_thumbs`와 같은 생성 방식).
- **일괄 변환 대화상자 시험·스크린샷**(M13b, `crates/ui-egui/src/app/tests/convert.rs`·`scripts/make_convert_fixtures.py`·`scripts/shots-convert.sh`): 시험은 `image`로 만든 그라디언트·고정 시드 노이즈 PNG와 깨진 PNG 한 줄. 스크린샷 샘플은 표준 라이브러리(`zlib`)만으로 만든 그라디언트 PNG 5장 + 깨진 PNG 1장, 진행 화면은 `os.urandom` 노이즈 2400×2400 PNG 12장이다. 모두 `target/eval-tmp/` 아래에 만들고 끝나면 지운다(저장소에 이미지 파일 없음).
