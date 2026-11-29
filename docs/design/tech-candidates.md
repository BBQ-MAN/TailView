# 기술 후보 비교 (이미지 뷰어)

## 1. 개요

- 조사일: 2026-11-03, **갱신 2026-11-18**(반디뷰 PRO 기능 전부 목표에 맞춰 포맷·압축·HDR·CLIP·OS 통합 추가).
- 대상: Rust 네이티브 + egui/eframe(wgpu). Windows, macOS.
- 방법: crates.io API(`/api/v1/crates/<name>`, `/<ver>`, `/<ver>/dependencies`)로 최신 버전·라이선스 필드·기능·의존성을 봤다. 저장소 라이선스는 GitHub API(`repos/<o>/<r>/license`, 루트 파일 목록)로 LICENSE/COPYING 파일을 직접 읽었다. C 라이브러리는 업스트림 COPYING/README를 읽었다.
- "확인" = 저장소 LICENSE 파일을 직접 읽음. "필드만" = crates.io 필드만 봄. **원 출처를 확인 못 한 것은 "미확인→미채택"**.
- 판정 규칙(위가 우선):
  1. 라이선스. 허용: MIT/Apache-2.0/BSD-2·3/ISC/Zlib/Unicode/CC0. MPL-2.0은 의존성으로만. GPL/LGPL/AGPL 코드는 복사·링크하지 않는다(LGPL 동적 링크는 결정 항목). 비OSI 조건부 라이선스는 결정 항목.
  2. 순수 Rust. 우리 크레이트는 `unsafe_code = "forbid"`. 의존성 내부 unsafe는 허용. 우리 코드가 unsafe를 써야 하는 API(OS FFI, COM, C ABI)는 격리 크레이트에서만(D-26, D-27).
  3. 속도·성숙도.
- 판정: 추천 = 해당 마일스톤에 채택. 보류 = 조건부/검토 필요. 제외 = 규칙 위반 또는 더 나은 대안 있음.
- 단계 표기는 `milestones.md` 재계획 v2 기준(M1~M16, R1 HDR 조사, R2 OS 썸네일 조사).
- 특허는 법률 판단이 아니다. 공개 자료 요약이다.

## 2. 영역별 비교표

### 2.1 UI 프레임워크

| 후보 | 최신(조사일) | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 속도·성숙도 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| eframe | 0.37.0 (2026-10-15) | MIT OR Apache-2.0 (확인) | 예 | 내부만 | 기본 렌더러 wgpu. MSRV 1.95 | 추천 | https://github.com/emilk/egui |
| egui-wgpu | 0.37.0 | MIT OR Apache-2.0 (확인) | 예 | 내부만 | wgpu ^30. `max_texture_dimension_2d: 8192` 기본. 표면 형식은 8비트(Rgba8/Bgra8Unorm) 우선, `color_space`는 wgpu 기본(Auto) 고정. HDR 설정 수단 없음(2.8) | 추천(간접) | https://github.com/emilk/egui/blob/0.37.0/crates/egui-wgpu/src/lib.rs |
| wgpu | 30.0.2 (2026-11-12) | MIT OR Apache-2.0 (확인) | 예 | 내부만 | 30.0부터 표면 색공간 선택(HDR) 지원. 2.8 참조 | 추천(간접) | https://github.com/gfx-rs/wgpu/blob/trunk/CHANGELOG.md |
| egui_extras | 0.37.0 | MIT OR Apache-2.0 | 예 | 내부만 | 이미지 로더가 뷰어 파이프라인엔 부족 | 제외 | https://crates.io/crates/egui_extras |

### 2.2 기본 디코딩 (M1~M3)

| 후보 | 최신(조사일) | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 속도·성숙도 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| image | 0.25.10 (2026-03-10) | MIT OR Apache-2.0 (확인) | 예(avif-native 제외) | 내부만 | JPEG는 zune-jpeg. GIF/WebP/APNG 애니. `orientation()`, `icc_profile()`. 기본 기능 `default-formats`는 ravif 인코더 등을 끌어오므로 끄고 필요한 것만 켠다 | 추천 | https://github.com/image-rs/image |
| zune-jpeg / zune-png | 0.5.15 / 0.5.2 | MIT OR Apache-2.0 OR Zlib (확인) | 예 | 내부 SIMD | image가 이미 사용. 직접 호출은 프로파일 뒤 | 보류 | https://github.com/etemesi254/zune-image |
| fast_image_resize | 6.1.0 | MIT OR Apache-2.0 (필드), 저장소 Apache 감지 | 예 | 내부 SIMD | 표시용 축소. image resize보다 빠름(저장소 벤치) | 추천 | https://github.com/cykooz/fast_image_resize |

### 2.3 포맷 확장 (M9)

| 포맷 | 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI·적대적 입력 | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|---|
| AVIF | avif-decode + rav1d | 3.0.0 / 1.1.0 | BSD-3 (확인) / BSD-2 (확인) | 예(rav1d는 dav1d의 Rust 포트) | rav1d 내부 unsafe 많음. dav1d급 퍼징 이력 | rav1d 기본 `asm` 켜짐 → x86 nasm 필요 여부 첫 빌드로 확인 | 추천(M9) | https://github.com/kornelski/avif-decode |
| AVIF | image `avif-native` | 0.25.10 | dav1d BSD-2, mp4parse MPL-2.0 | 아니오 | FFI(시스템 libdav1d) | 사용자 PC에 dav1d 배포 필요 | 보류 | https://github.com/videolan/dav1d |
| AVIF | zenavif, rav1d-safe | 0.1.x | AGPL-3.0 OR 상용 | — | — | AGPL | 제외 | crates.io |
| JXL | jxl-oxide | 0.12.6 | MIT OR Apache-2.0 (확인) | 예 | 내부. 컬러 관리는 `moxcms` 기능 | 유일한 실용 순수 Rust JXL. DNG 1.7 JXL 미리보기에도 사용 | 추천(M9) | https://github.com/tirr-c/jxl-oxide |
| JXL | jpegxl-rs | 0.16.0 | GPL-3.0-or-later | 아니오 | FFI | GPL | 제외 | crates.io |
| TIFF | tiff (image `tiff`) | 0.11.3 | MIT (확인) | 예 | 내부 | 여러 쪽은 tiff 크레이트 직접 호출 | 추천(M1 기본, 여러 쪽 M9) | https://github.com/image-rs/image-tiff |
| PSD | zune-psd | 0.5.1 | MIT OR Apache-2.0 OR Zlib (확인) | 예, `forbid(unsafe_code)` | 없음 | 병합 이미지만. **버전 1(PSD)·8/16비트만**(소스 확인). PSB·32비트 미지원 | 추천(M9, PSD 8/16) | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-psd |
| PSB·32비트 PSD | 자체 병합 이미지 리더 | — | 자체 코드(Adobe 공개 명세 기반) | 예 | 없음. 길이 필드 checked 연산 | PSB는 길이 8바이트·RLE 4바이트 차이뿐. 수백 줄 | 추천(M9) | Adobe Photoshop File Formats Specification |
| PSD | psd | 0.3.5 (2024-01) | MIT/Apache-2.0 (확인) | 예 | 내부 | 2년 가까이 릴리스 없음 | 보류 | https://github.com/chinedufn/psd |
| SVG | resvg | 0.50.0 | Apache-2.0 OR MIT (확인) | 예, `forbid(unsafe_code)` | 없음(우리 쪽) | 표준. 텍스트는 fontdb 시스템 글꼴 | 추천(M9) | https://github.com/linebender/resvg |
| EXR | exr (image `exr`) | 1.74.3 | BSD-3 (LICENSE.md 확인) | 예, `forbid(unsafe_code)` | 없음 | 멀티파트·멀티뷰는 exr 직접 호출 | 추천(M9) | https://github.com/johannesvollmer/exrs |
| DDS | image `dds` | 0.25.10 | MIT OR Apache-2.0 | 예 | — | DXT1/3/5만 | 보류(보조) | image `src/codecs/dds.rs` |
| DDS | image_dds (`default-features = false`, `ddsfile`,`image`) | 0.7.2 | MIT (확인). bcdec_rs MIT, ddsfile MIT (확인) | 예(기본 `encode`는 intel_tex_2 C++ → 끔) | 내부 | BC1~7, BC6H(HDR) | 추천(M9) | https://github.com/ScanMountGoat/image_dds |
| DDS | texture2ddecoder | 0.1.2 | MIT OR Apache-2.0 (확인) | 예 | 내부 | BCn·ASTC·ETC 디코드만 | 보류(대안) | https://github.com/UniversalGameExtraction/texture2ddecoder |
| JP2/J2K | hayro-jpeg2000 | 0.5.0 | Apache-2.0 OR MIT (확인) | 예, `forbid(unsafe_code)` | 없음 | PDF 렌더러 hayro의 일부. 다운로드 700만 | 추천(M9) | https://github.com/LaurenzV/hayro |
| JP2 | openjp2 | 0.7.2 | BSD-2 (OpenJPEG 원문 확인) | 예(C→Rust 기계 변환) | unsafe 많음 | jpeg2k가 사용 | 보류 | https://github.com/Neopallium/openjp2 |
| JXR | jxr | 0.5.1 (2026-09 생성) | MIT OR Apache-2.0 (LICENSE 확인) | 예. 공개 API `forbid(unsafe)`, 퍼징 대상 있음(README) | 내부 미확인 | Main 프로필만. 별 1개, 신생 | 보류→잠정 추천(M9, 자체 퍼징 통과 조건, D-24) | https://github.com/frames-sg/jxr |
| JXR | jpegxr | 0.3.1 (2024) | BSD-3 (필드) | 아니오 | FFI(jxrlib C 빌드) | C 빌드 | 보류 | https://github.com/brion/jpegxr |
| JXR | openreadout-jpegxr | 0.4.0 | 필드 BSD-2, 저장소 루트는 MIT/Apache → 불일치 | 예 | — | 실험 기기 판독 도구의 일부 | 미확인→미채택 | https://github.com/openreadout/openreadout |
| QOI | qoi (image `qoi`) | 0.4.1 | MIT/Apache-2.0 (확인) | 예 | 내부 | — | 추천(M9) | https://github.com/aldanor/qoi-rust |
| ICO | image `ico` | 0.25.10 | MIT OR Apache-2.0 | 예 | — | ico 크레이트(MIT, 확인)는 쓰기 필요 시 | 추천(M9) | image |
| TGA·PNM·Radiance HDR | image `tga`/`pnm`/`hdr` | 0.25.10 | MIT OR Apache-2.0 | 예 | — | 별도 의존성 없음 | 추천(M9) | image Cargo.toml |
| PCX | pcx | 0.2.5 | MIT OR Apache-2.0 OR WTFPL (필드만) | 예 | — | image에서 PCX 빠짐 | 미확인→미채택. 자체 디코더(RLE, 수십 줄) 추천(M9) | https://github.com/kryptan/pcx |
| BPG | libbpg | — | 라이브러리 LGPL·BSD 혼합, 인코더 x265 GPL | 아니오 | FFI | HEVC 특허(2.4) | 제외. HEVC 경로(D-08) 확정 뒤 재평가 | https://bellard.org/bpg/ |
| Apple CgBI PNG | 자체 코드 | — | 자체 | 예 | 없음 | 청크 제거·raw deflate·BGRA 교환. 수십 줄 | 추천(M9) | — |
| UGOIRA | 자체 코드 | — | 자체 | 예 | 없음 | ZIP(이미 있음) + 프레임 시간 JSON | 추천(M9) | — |

### 2.4 HEIC/HEIF (M10, D-08)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| macOS ImageIO (objc2-image-io) | 0.3.2 | Zlib OR Apache-2.0 OR MIT (확인) | 아니오 | FFI, 우리 쪽 unsafe | OS 내장. HEVC 특허는 OS가 처리. Ultra HDR(게인맵) HEIC는 `kCGImageSourceDecodeRequest = kCGImageSourceDecodeToHDR`로 HDR 디코드(Apple 문서) | 추천(M10, `tailview-platform`) | https://developer.apple.com/documentation/coregraphics/adopting-advancements-in-hdr-image-rendering |
| Windows WIC (windows) | 0.62.2 | MIT OR Apache-2.0 (확인) | 아니오 | FFI/COM, 우리 쪽 unsafe | "HEIF 이미지 확장"(무료) + "HEVC 비디오 확장"(유료 $0.99 또는 제조사판 무료)이 있어야 열림(제3자 안내 다수, MS 공식 문서 미확인). 게인맵 보조 이미지를 WIC로 얻을 수 있는지 미확인 → Windows는 SDR 기본 이미지만 가정 | 추천(M10, `tailview-platform`, 확장 없으면 설치 안내) | https://apps.microsoft.com/detail/9pmmsr1cgpwg |
| heifer (+heifer-hevc-dec) | 0.5.1 (2026-10-08 생성, 6주에 38판) | MIT OR Apache-2.0 (LICENSE 확인) | 예, `unsafe_code = "forbid"` | 없음 | HEVC 적합성 스트림 62/62 ffmpeg 일치, 크기 상한, CI 퍼징(README). 별 4개 | 보류(기본 꺼진 기능으로 M10 시제품, 특허 검토 뒤) | https://github.com/HarpeLm/Heifer |
| heic-decoder | 0.1.1 | MIT OR Apache-2.0 (확인) | 예, `forbid(unsafe)` | 없음 | HM 참조 디코더와 비트 일치 주장. 2026-10 생성 | 보류(추적) | https://github.com/Multipad-cyber/heic-decoder-rust |
| heif-oxide + rust_h265 | 0.1.0 / 0.4.1 | MIT OR Apache-2.0 (확인) | 예 | 없음 주장 | rust_h265는 "포팅 아닌 새 구현"(README). heif-oxide 63개 중 44개만 디코드, FFmpeg보다 약 5배 느림(README) | 보류 | https://github.com/dan335/heif-oxide |
| oxideav-heif | 0.0.15 | MIT (확인) | 예 | — | 컨테이너만. 픽셀은 별도 코덱 등록 | 보류 | https://github.com/OxideAV/oxideav-heif |
| libheif-rs + libheif/libde265 | 3.0.0 / 1.23.1 | 바인딩 MIT, libheif·libde265 LGPL-3.0 (COPYING 확인) | 아니오 | FFI | LGPL 동적 링크 + 번들 배포 부담 | 제외(결정 없이는) | https://github.com/strukturag/libheif |
| heic (imazen) | 0.1.6 | AGPL-3.0 OR 상용 | — | — | AGPL | 제외 | crates.io |

HEVC 특허 요약(법률 판단 아님):
- 풀: Access Advance(HEVC Advance). 2025-12-15 Via LA의 HEVC/VVC 프로그램도 인수했다. 풀 밖 특허권자도 있다.
- Access Advance 현행 페이지: "장치와 따로 **판매되는** HEVC 소프트웨어"에 로열티. 2016년 정책은 "장치 판매 뒤 내려받는 응용 소프트웨어 HEVC 기능은 로열티 청구 안 함"이었으나 현행 유효 여부 미확인.
- Via LA 요율표: 처음 10만 단위 0원(2026-01-01부터).
- 결론: OS 디코더를 쓰면 우리는 HEVC 구현을 배포하지 않는다. 자체 HEVC 디코더 배포는 무료 앱이라도 위험이 0이 아니다 → 기본 꺼짐, 배포 전 법률 검토.

### 2.5 CLIP (.clip, M10, D-21)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| 자체 파서: CSFCHUNK 컨테이너 + 읽기 전용 SQLite 리더 → `CanvasPreview` PNG | — | 자체 코드 | 예 | 없음 | SQLite 파일 형식은 sqlite.org 공개 문서. 미리보기 BLOB은 오버플로 페이지에 걸쳐 있어 B-트리 순회가 필요 | 추천(M10) | https://www.sqlite.org/fileformat2.html |
| clipfile | 1.2.0 (2026-07) | MIT (확인) | 아니오(SQLite는 rusqlite `bundled` C 빌드) | 내부 | "공개 명세 없음, 실제 파일에서 관찰"(README). 참고 문서로만 | 보류 | https://github.com/Aodaruma/clipfile-rs |
| clip2preview | 0.1.0 | MIT OR Apache-2.0 (필드만) | 아니오(rusqlite bundled) | — | 가장 큰 미리보기 행 반환 | 미확인→미채택 | https://docs.rs/crate/clip2preview/0.1.0 |
| csp-format | 0.1.0 | MIT (확인) | 아니오(libz-sys, rusqlite bundled, libc) | — | 다운로드 72 | 제외 | https://github.com/nanikasheila/CLIP_STUDIO_PAINT_Format |
| rusqlite `bundled` | 0.43.0 | MIT (필드). SQLite 본체는 퍼블릭 도메인(허용 목록 밖) | 아니오(C 빌드) | 내부 | 자체 리더 대안 | 보류 | https://github.com/rusqlite/rusqlite |

CLIP 위험:
- 공개 명세가 없다. 제3자 프로젝트가 실제 파일을 관찰해 문서화했다.
- CLIP STUDIO PAINT EULA 5.3: 소프트웨어의 리버스 엔지니어링·디컴파일 금지. 2절: "소프트웨어와 그 데이터 구조"는 영업비밀이라고 주장. 11.2: 사용자가 만든 데이터는 사용자 소유.
- 클린룸 조건: 우리는 CSP를 설치·분석하지 않는다(EULA 당사자가 되지 않는다). 공개된 제3자 문서만 근거로 쓰고 코드는 복사하지 않는다. 사용자 파일을 읽기만 한다(상호운용).
- 범위: 내장 미리보기만. 레이어 합성("원본 크기 보기")은 하지 않는다. 미리보기 해상도가 원본보다 작을 수 있다.
- 테스트 파일: 자체 작성기로 합성. 실제 파일 검증은 사용자 제공 파일로만.

### 2.6 RAW (D-11)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| 내장 JPEG 미리보기 자체 추출 | — | 자체 | 예 | 없음 | TIFF 계열 IFD 순회. CR3/RAF는 별도 파서. DNG 1.7 JXL 미리보기는 jxl-oxide | 추천(M9) | — |
| OS RAW 디코더(ImageIO / WIC Raw 확장) | — | OS | 아니오 | FFI | 전체 현상·화이트 밸런스가 OS 몫. 플랫폼마다 결과 다름 | 보류(M9 이후, `tailview-platform`) | — |
| rawler / rawloader / quickraw / imagepipe | 0.8.0 / 0.37.2 / … | LGPL-2.1 / LGPL-3.0 | 예 | — | LGPL | 제외 | https://github.com/dnglab/dnglab |
| zenraw | 0.2.0 | AGPL-3.0 OR 상용 | — | — | AGPL | 제외 | crates.io |
| LibRaw | — | LGPL-2.1 또는 CDDL-1.0 | 아니오 | FFI | C 빌드 | 보류 | https://github.com/LibRaw/LibRaw |
| rawkit (Graphite) | 0.1.0 | MIT OR Apache-2.0 | 예 | — | Sony ARW만 | 보류 | https://github.com/GraphiteEditor/Graphite |

### 2.7 압축 파일 (M4, M16, D-09, D-19)

| 형식 | 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|---|
| ZIP/CBZ | zip (`default-features = false`) | 9.7.0 (2026-11-17) | MIT (확인) | 기능 선택 시 예 | 내부 | 기본 기능 `zstd`가 C(zstd-sys) → 끈다 | 추천(M4) | https://github.com/zip-rs/zip2 |
| ZIPX | zip `lzma`,`xz`(lzma-rust2 Apache 확인), `ppmd`(ppmd-rust CC0 확인), `deflate64`(MIT 확인), `bzip2`(D-20) | — | 위 | 예 | 내부 | zstd 항목은 `by_index_raw` + ruzstd로 직접. AES 암호는 범위 밖 | 추천(M16) | 위 |
| 7Z/CB7 | sevenz-rust2 | 0.25.0 (2026-11-06) | Apache-2.0 (확인) | 예 | 내부 | 솔리드 지원 | 추천(M4) | https://github.com/hasenbanck/sevenz-rust |
| TAR/TGZ/TBZ/TXZ/TZST | tar + flate2(zlib-rs) + bzip2 + lzma-rust2 + ruzstd | 0.4.46 / 1.1.11 / 0.6.1 / 0.25.0 / 0.9.1 | 모두 MIT/Apache 계열 (확인). bzip2 백엔드는 D-20 | 예 | 내부 | 메모리 스트림만, 디스크에 안 풂 | 추천(M4, bz2는 D-20 뒤) | https://github.com/composefs/tar-rs |
| ZSTD(.zst 단일) | ruzstd | 0.9.1 | MIT (확인) | 예 | 내부 | 디코더 순수 Rust. zstd 크레이트는 C | 추천(M4) | https://github.com/KillingSpark/zstd-rs |
| bzip2 | bzip2 0.6(기본 libbz2-rs-sys) | 0.6.1 / 0.2.6 | 바인딩 MIT OR Apache-2.0. libbz2-rs-sys는 **bzip2-1.0.6**(LICENSE 확인, BSD형 4조항) → 허용 목록 밖 | 예 | 내부 | D-20 | 보류(D-20) | https://github.com/trifectatechfoundation/libbzip2-rs |
| LZH/LHA | delharc | 0.8.0 | MIT OR Apache-2.0 (확인) | 예 | 내부 | lh1~lh7 등 기능 선택 | 추천(M16) | https://github.com/royaltm/rust-delharc |
| CAB | cab (+lzxd) | 0.6.0 (2024) / 0.2.7 | MIT (확인) / MIT OR Apache-2.0 (필드) | 예(flate2 rust_backend) | 내부 | MSZIP·LZX. Quantum 미지원 | 추천(M16) | https://github.com/mdsteele/rust-cab |
| ISO | hadris-iso | 3.0.0-rc.3 | MIT (LICENSE-MIT 확인) | 예 | 내부 | 정식판 아님 | 보류(M16) | https://github.com/hxyulin/hadris |
| ISO | iso9660_simple | 0.2.7 | 필드 MIT, 저장소에 LICENSE 파일 없음 | 예 | — | — | 미확인→미채택 | https://github.com/NDRAEY/iso9660_simple |
| ISO | cdfs | 0.2.3 (2023) | 필드 MIT OR Apache-2.0, 저장소 미확인(sr.ht) | 예 | — | — | 미확인→미채택 | https://git.sr.ht/~az1/iso9660-rs |
| UDF | hadris-udf | 3.0.0-rc.3 | MIT (확인) | 예 | 내부 | 정식판 아님 | 보류(M16) | 위 |
| ALZ | unalz | 0.2.1 (2026-07) | MIT (확인) | 예 | 내부 미확인 | Store·Deflate·ALZ 변형 Bzip2, CP949 이름, 분할. 별 8개. bzip2 의존(D-20) | 보류(M16, 자체 퍼징 뒤) | https://github.com/alkegi/unalz |
| ALZ | newtua-alz / newtua-core | 0.1.2 / 0.3.0 | LGPL-3.0-or-later | — | — | LGPL | 제외 | https://github.com/new-the-unarchiver/newtua-core |
| EGG | — | — | — | — | — | crates.io에 Rust 구현 없음 | 미지원(안내만) | crates.io 검색 "egg" |
| ZPAQ | zpaq_rs | 1.0.4 | CC0 (확인), 내부 libzpaq C++ 라이선스 미확인 | 아니오 | FFI(C++ 빌드) | — | 미확인→미채택 | https://github.com/turtle261/zpaq-rs |
| ZPAQ | omnizip-zpaq | 0.21.117 | MIT OR Apache-2.0 (확인) | 예 | `forbid` 주장 | Ruby 원본(omnizip) 줄 단위 포팅. 원본 출처 미검토. 3개월에 237판 | 보류(출처) | https://github.com/omnizip/omnizip-rs |
| RAR/CBR | unrar | 0.5.8 (2025-02) | 바인딩 MIT OR Apache-2.0, 내장 C++는 UnRAR 라이선스(비OSI, 4.2) | 아니오 | FFI(C++ 빌드) | 실사용 표준 | 보류(D-09) | https://github.com/muja/unrar.rs |
| RAR/CBR | rars | 0.13.0 (2026-11-17) | Apache-2.0 (COPYING 확인) | 예, `forbid` | 없음 | RAR1~7. "에이전트 개발 실험"으로 시작(README). 저자 블로그: 명세를 unar(LGPL) 등 소스에서 추출 → 파생 여부 불명 | 보류(출처 검토 전 미채택) | https://bitplane.net/log/2026/05/rars/ |
| RAR | omnizip-rar | — | MIT OR Apache-2.0 | 예 | — | Ruby 원본 포팅. 원본의 RAR 구현 출처 미검토 | 보류(출처) | 위 omnizip |
| 여럿 | compress-tools | 0.16.1 | MIT OR Apache-2.0 | 아니오 | FFI(libarchive) | Windows 배포 부담 | 제외 | crates.io |

### 2.8 HDR 출력·톤 매핑 (R1, M12, D-22, D-23)

wgpu 30.0(2026-07-01)부터 `SurfaceConfiguration.color_space`와 `Surface::display_hdr_info()`(휘도·EDR 헤드룸·`tone_map_headroom()`)가 있다. 백엔드 지원(wgpu CHANGELOG):

| 색공간 | DX12 | Metal | 용도 |
|---|---|---|---|
| `ExtendedSrgbLinear` (scRGB, Rgba16Float) | 예 | 예 | Windows DXGI scRGB, macOS EDR(CAMetalLayer extended linear) 공통 경로 |
| `Bt2100Pq` (HDR10) | 예 | 예 | 대안 |
| `ExtendedSrgb`, `DisplayP3` | 아니오 | 예 | mac 전용 |

- 30.0.2에서 PQ/HLG/ExtendedDisplayP3 설정 시 mac 크래시 수정. 30.0.1·30.0.2 모두 Metal 색공간 관련 수정이 이어졌다 → 아직 다듬어지는 중.
- **egui-wgpu 0.37의 막힘**: 표면 형식을 `Rgba8Unorm/Bgra8Unorm` 우선으로 고르고, `get_default_config`로 `color_space = Auto`(HDR 아님)를 쓴다. `WgpuConfiguration`에는 형식·색공간을 바꿀 필드가 없다(소스 확인). eframe만으로는 HDR 출력이 안 된다.
- 따라서 기술 조사 R1이 **필요하다**. 선택지는 D-22.

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|
| 자체 WGSL 톤 매핑 셰이더 | — | 자체 | 예 | BT.2408 EETF 또는 확장 Reinhard. `tone_map_headroom()`을 유니폼으로. SDR 표면에서도 같은 셰이더로 톤 매핑 | 추천(M9 SDR 톤 매핑, M12 HDR) | wgpu CHANGELOG |
| gainforge | 0.5.1 | BSD-3 OR Apache-2.0 (LICENSE.md 확인) | 예 | CPU 톤 매핑(Rec.2408 등), `uhdr` 기능으로 게인맵 XMP. moxcms 저자. 변환·내보내기용 | 추천(M9, CPU 경로) | https://github.com/awxkee/gainforge |
| ultrahdr-rs / ultrahdr-core | 0.3.5 / 0.6.0 | Apache-2.0 (LICENSE 확인) | 예 | Ultra HDR JPEG 게인맵. **ultrahdr-core 0.5+ 기본 기능 `tonemap`이 zentone(AGPL)을 끌어옴**. ultrahdr-rs 0.3.5는 core ^0.4(안전) | 보류(쓰면 `default-features = false`) | https://github.com/imazen/ultrahdr |
| zentone, zenjpeg, zenresize, zenwebp | — | AGPL-3.0 OR 상용 | 예 | AGPL | 제외 | crates.io |
| ultrahdr (libultrahdr 바인딩) | 0.1.5 | — | 아니오 | C++ FFI | 제외 | crates.io |

### 2.9 색 관리 (M11, D-12)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| moxcms | 0.9.2 (2026-11-07) | BSD-3 OR Apache-2.0 (LICENSE.md 확인) | 예 | 내부 SIMD | image 0.25.10이 `^0.8`에 의존. 같은 0.8을 써 두 벌 빌드를 피한다 | 추천(M11) | https://github.com/awxkee/moxcms |
| lcms2 | 6.2.0 | MIT | 아니오 | FFI(C 빌드) | 정확도 표준 | 보류 | https://github.com/mm2/Little-CMS |
| qcms | 0.3.0 (2024-01) | MIT (필드) | 예 | — | 릴리스 정체 | 보류 | https://github.com/FirefoxGraphics/qcms |

디스플레이 프로파일: macOS `NSScreen.colorSpace`/ColorSync(objc2), Windows `GetICMProfileW`(windows). 둘 다 `tailview-platform`(D-26).

### 2.10 메타데이터 (M7)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|
| kamadak-exif | 0.6.2 (2026-11-05) | BSD-2 (확인) | 예 | EXIF 표시·복사. GPS | 추천(M7) | https://github.com/kamadak/exif-rs |
| quick-xml | 0.42.0 | MIT (LICENSE-MIT.md 확인) | 예 | XMP 파싱. 엔티티 확장 없음(XXE 걱정 적음) | 추천(M7) | https://github.com/tafia/quick-xml |
| nom-exif | 3.8.0 | 필드 "non-standard", LICENSE 파일 MIT (확인) | 예 | HEIC·CR3·영상 메타데이터 | 보류(M10 HEIC EXIF) | https://github.com/mindeng/nom-exif |
| png 텍스트 청크(AI 프롬프트) | png 0.18.1 | MIT OR Apache-2.0 | 예 | `tEXt/iTXt "parameters"` 읽기. image가 이미 의존 | 추천(M7) | https://github.com/image-rs/image-png |

### 2.11 파일 관리·OS 기본 (M2, M8)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| rfd | 0.18.0 (2026-11-07) | MIT (확인) | 예(OS API) | 내부 | 0.17 → 0.18 올라감. 변경점 확인 후 갱신 | 추천 | https://github.com/PolyMeilex/rfd |
| trash | 5.4.0 (2026-11-17) | MIT (확인) | 예(OS API) | 내부 | macOS 기본 `DeleteMethod::Finder`는 추가 권한을 물을 수 있음 → `NsFileManager` 검토(되돌리기 메뉴 없음) | 추천(M2) | https://github.com/ArturKovacs/trash |
| arboard | 3.7.0 | MIT OR Apache-2.0 (확인) | 예(OS API) | 내부 | 이미지·텍스트 클립보드. 파일 목록 복사(#K7)는 미지원 → 필요 시 `tailview-platform` | 추천(M8) | https://github.com/1Password/arboard |
| notify | 8.2.1 | CC0-1.0 (확인) | 예 | 내부 | 폴더 동기화(#A7) | **미채택(D-84, M6a 2026-11-29)**: 허용 목록 밖 라이선스·FFI·네트워크 폴더 이벤트 없음 → 폴링으로 구현. 아래 6절 "M6a 판정" | https://github.com/notify-rs/notify |

### 2.12 일괄 변환 (M13)

| 후보 | 최신 | 라이선스(원 출처) | 순수 Rust | 메모 | 판정 | 근거 |
|---|---|---|---|---|---|---|
| rayon | 1.12.0 | MIT OR Apache-2.0 (확인) | 예 | 파일 단위 병렬. 스레드 수 상한은 풀 크기로 | 추천(M13) | https://github.com/rayon-rs/rayon |
| image 인코더(JPEG·PNG·GIF·BMP·TIFF) | 0.25.10 | MIT OR Apache-2.0 | 예 | JPEG 인코더는 image 내장 | 추천(M13) | image |
| jpeg-encoder | 0.7.1 | (MIT OR Apache-2.0) AND **IJG** (필드) | 예 | IJG는 허용 목록 밖 | 제외 | crates.io |
| ravif (+rav1e) | 0.13.0 / 0.8.1 | BSD-3 (확인) / BSD-2 (필드) | 예 | 10비트(HDR AVIF) 가능. 기본 `asm`은 nasm 필요 | 추천(M13) | https://github.com/kornelski/cavif-rs |
| image-webp | 0.2.4 | MIT OR Apache-2.0 (확인) | 예 | **무손실 인코더만** | 추천(무손실) | https://github.com/image-rs/image-webp |
| webp (libwebp-sys) | 0.3.1 / 0.14.4 | 바인딩 MIT OR Apache-2.0 (확인), libwebp BSD-3 (확인) + Google 특허 허여 | 아니오(C 빌드) | 손실·sharp YUV(#L1) | 잠정 추천(M13, D-25) | https://github.com/webmproject/libwebp |
| webp-rust, tiny-webp, fast-webp | 0.5.0 / 0.1.1 / 0.1.1 | MIT 등 (필드만) | 예 | 2026년 신생, 품질 미검증 | 보류(재평가) | crates.io |
| zenwebp | 0.4.6 | AGPL-3.0 OR 상용 | 예 | AGPL | 제외 | crates.io |

### 2.13 OS 썸네일 공급자 (R2, M15, D-27)

| 방식 | 언어·크레이트 | 라이선스 | unsafe | 메모 | 판정 |
|---|---|---|---|---|---|
| Windows `IThumbnailProvider` + `IInitializeWithStream` COM DLL | Rust `cdylib`, windows-rs `implement` | MIT OR Apache-2.0 (확인) | **필요**(`DllGetClassObject` 내보내기, `#[unsafe(no_mangle)]`, 포인터 출력) | 기본으로 탐색기가 별도 DllHost.exe에서 돌린다(격리). `DisableProcessIsolation`은 쓰지 않는다(MS 지침). 적대적 파일이 탐색기 미리보기로 들어오므로 core의 상한·catch_unwind를 그대로 | 추천(R2 시제품): 격리 크레이트 `tailview-shell-win` |
| macOS Quick Look 썸네일 확장(`QLThumbnailProvider`) | Swift `.appex`(Xcode 타깃) + Rust `staticlib`(C ABI) | Apple SDK | Rust 쪽 C ABI 내보내기에 **필요** | 앱 확장 번들·샌드박스·서명 필요. 옛 qlgenerator는 폐기. objc2-quick-look-thumbnailing(0.3.2)으로 Rust만으로 만드는 예는 찾지 못함 | 추천(R2 시제품): Swift 얇은 껍데기 + 격리 크레이트 `tailview-ffi` |

근거: https://learn.microsoft.com/windows/win32/shell/thumbnail-providers , https://developer.apple.com/documentation/quicklookthumbnailing

### 2.14 비동기 디코드·캐시·표시

| 후보 | 최신(조사일) | 라이선스(원 출처) | 순수 Rust | unsafe/FFI | 속도·성숙도 | 판정 | 근거 |
|---|---|---|---|---|---|---|---|
| std::thread + crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 | 예 | 내부 | MPMC 작업 큐 | 추천 | https://github.com/crossbeam-rs/crossbeam |
| 자체 거리 기반 캐시 | — | 자체 | 예 | 없음 | HashMap + 바이트 예산. 먼 항목부터 퇴출 | 추천 | — |
| lru / quick_cache | 0.19.0 / 0.7.0 | MIT | 예 | 내부 | 바이트 예산은 직접 | 보류 | crates.io |
| moka | 0.12.16 | (MIT OR Apache-2.0) AND Apache-2.0 | 예 | — | 서버용. 과함 | 제외 | crates.io |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 | 예 | `Mmap::map`이 unsafe fn → forbid 충돌 | `std::fs::read`로 충분(D-18) | 제외 | https://github.com/RazrFalcon/memmap2-rs |

GPU 업로드 메모:
- egui-wgpu 0.37은 `max_texture_dimension_2d: 8192`를 요청한다. `NativeOptions`의 wgpu 설정으로 올릴 수 있다.
- 한도를 넘는 텍스처는 생성 실패. 업로드 전 `max_texture_side`로 검사한다. 100% 이상 확대는 8192 이하 타일로.
- 8192² RGBA8 한 장은 256 MiB. 캐시 예산은 디코드 버퍼와 텍스처를 따로 센다.

### 2.15 i18n·글꼴

| 후보 | 최신(조사일) | 라이선스(원 출처) | 순수 Rust | 판정 | 근거 |
|---|---|---|---|---|---|
| 자체 키 테이블 | — | 자체 | 예 | 추천 | — |
| fluent-bundle / fluent | 0.16.0 / 0.17.0 | Apache-2.0 OR MIT (필드) | 예 | 보류 | https://github.com/projectfluent/fluent-rs |
| eframe `system_fonts` | 0.37.0 | MIT OR Apache-2.0 | 예 | 추천(MVP) | eframe Cargo.toml |
| Pretendard 번들 | — | OFL-1.1 (확인) | — | 보류 | https://github.com/orioncactus/pretendard |
| Noto Sans CJK KR | — | OFL-1.1 (확인) | — | 보류 | https://github.com/notofonts/noto-cjk |
| 나눔고딕 | — | 본체 원 출처 미확인 | — | 미확인→미채택 | https://github.com/naver/nanumfont |

egui 0.37 기본 글꼴에는 한글이 없다.

## 3. 영역별 추천안

| 영역 | 추천 한 줄 | 단계 | 결정 | 되돌리는 비용 |
|---|---|---|---|---|
| UI | eframe 0.37 + wgpu | M0 | D-02 | 높음 |
| 기본 디코딩 | image 0.25.10, 필요한 포맷만 | M1 | — | 중간 |
| 포맷 확장 | image(tga·pnm·hdr·qoi·ico·exr·tiff) + jxl-oxide + avif-decode + hayro-jpeg2000 + image_dds + resvg + zune-psd + 자체(PSB·32비트 PSD·PCX·CgBI·UGOIRA) + jxr(조건부). BPG 제외 | M9 | D-10, D-24 | 낮음 |
| HEIC | OS 디코더(ImageIO·WIC) 격리 크레이트. 순수 Rust HEVC는 기본 꺼짐 시제품 | M10 | D-08 | 중간 |
| CLIP | 내장 미리보기만, 자체 파서 | M10 | D-21 | 낮음 |
| RAW | 내장 JPEG 미리보기. OS 디코더는 선택 | M9 | D-11 | 낮음 |
| 압축 | M4: ZIP·7Z·TAR·ZSTD. M16: ZIPX·LZH·CAB(+ALZ·ISO·UDF 보류). EGG·ZPAQ 안내만. RAR 결정 대기 | M4, M16 | D-09, D-19, D-20 | 중간 |
| HDR 출력 | R1에서 egui-wgpu 최소 패치 시제품(scRGB) → 업스트림 PR. 톤 매핑은 자체 WGSL | R1, M12 | D-22 | 중간~높음 |
| HDR 소스·게인맵 | gainforge(CPU) + 자체 셰이더 | M9, M12 | D-23 | 낮음 |
| 색 관리 | moxcms 0.8(image와 같은 판). 디스플레이 프로파일은 platform | M11 | D-12 | 중간 |
| 메타데이터 | kamadak-exif + quick-xml + png 텍스트 청크 | M7 | — | 낮음 |
| 파일 관리 | trash, arboard, rfd | M2, M8 | — | 낮음 |
| 일괄 변환 | rayon + image 인코더 + ravif + webp(libwebp) | M13 | D-25 | 낮음 |
| OS FFI | `tailview-platform` 한 곳에만 unsafe | M10~ | D-26 | 중간 |
| OS 썸네일 | Win `tailview-shell-win`(cdylib), mac Swift .appex + `tailview-ffi` | R2, M15 | D-27 | 높음 |
| 라이선스 자동 검사 | cargo-deny로 GPL·LGPL·AGPL 차단 | M4 | D-28 | 낮음 |

## 4. 위험·결정 대기 항목

결정의 선택지·추천·되돌리는 비용은 `docs/decisions.md`(D-08~D-12, D-19~D-28)에 있다. 여기엔 원문 요약만 둔다.

### 4.1 HEIC 경로
2.4 참조. 핵심: OS 디코더는 HEVC 구현을 우리가 배포하지 않는다. Windows는 확장이 없으면 안내만. Windows Ultra HDR HEIC는 미지원 가정.

### 4.2 UnRAR 라이선스 원문 요약 (unrar.rs 동봉 license.txt)
- 허용: 어떤 소프트웨어에서든 RAR 처리용으로 무료·무제한 사용. 배포·동봉 가능. 수정본 배포 가능.
- 금지: UnRAR 소스로 RAR 호환 압축기 개발, RAR 압축 알고리즘 재현.
- 조건: 수정본 배포 시 "UnRAR source code"로 시작하는 단락 전문을 문서와 소스 주석에 포함.
- 무보증. OSI 승인 아님. GPL 비호환으로 알려짐(우리 앱엔 직접 영향 없음).

### 4.3 AVIF
- avif-decode + rav1d. x86에서 rav1d 기본 `asm`이 nasm을 요구하는지 첫 빌드로 확인. 필요하면 CI에 nasm 또는 asm 끄기(속도 손해).

### 4.4 글꼴
- MVP는 OS 글꼴 폴백. 섞여 보이면 Pretendard 서브셋 번들(OFL 고지, RFN 검토).

### 4.5 CLIP
2.5 참조. EULA는 소프트웨어 분석을 금지하고 데이터 구조를 영업비밀이라 주장한다. 우리는 CSP를 분석하지 않고 공개 제3자 문서로 사용자 파일을 읽기만 한다. 법률 판단은 아니다.

### 4.6 HDR
2.8 참조. eframe 0.37은 HDR 표면을 못 연다. R1 없이 M12를 시작하지 않는다.

## 5. MVP 최소 의존성

MSRV: eframe 0.37은 `rust-version = 1.95`.

```toml
[workspace.lints.rust]
unsafe_code = "forbid"

[dependencies]
eframe = { version = "0.37.0", default-features = false, features = ["wgpu", "accesskit", "default_fonts", "system_fonts", "clipboard"] }
image = { version = "0.25.10", default-features = false, features = ["rayon", "jpeg", "png", "gif", "webp", "bmp", "tiff"] }
fast_image_resize = { version = "6.1.0", features = ["rayon"] }
crossbeam-channel = "0.5.17"
rfd = "0.18.0"
zip = { version = "9.7.0", default-features = false, features = ["deflate-flate2-zlib-rs"] }
```

메모:
- 실제 채택은 D-02(eframe 기본 기능)를 따른다. 위 줄은 기능을 줄일 때의 참고다.
- image `default-formats`는 ravif 인코더·exr 등을 끌어온다. 끄고 필요한 포맷만 켠다.
- zip 기본 기능은 C 라이브러리 zstd-sys와 bzip2(D-20)를 포함한다. 끄고 순수 Rust deflate만 켠다.
- MVP에서 뺀 것은 각 마일스톤에서 추가한다(3장 단계 열).

## 6. M1 채택 의존성 판정 (2026-11-18, 평가자 지적 R5 반영)

원 출처: crates.io 메타데이터와 저장소 URL(2026-11-18 조회), `build.rs`는 레지스트리 소스를 직접 읽어 확인. 전이 라이선스는 `cargo deny check`(verify.sh)가 강제한다.

| 크레이트 | 버전 | 라이선스(원 출처) | 순수 Rust | `build.rs`·C 빌드 검토 | 쓰는 곳 | 판정 |
|----------|------|-------------------|-----------|------------------------|---------|------|
| image | 0.25.10 | MIT OR Apache-2.0 — https://github.com/image-rs/image | 예 | 없음 | core(JPG·PNG·BMP·WebP·GIF, default-features=false) | 채택 |
| fast_image_resize | 6.1.0 | MIT OR Apache-2.0 — https://github.com/cykooz/fast_image_resize | 예 | 없음 | core(Level::Screen 축소) | 채택 |
| rfd | 0.18.0 | MIT — https://github.com/PolyMeilex/rfd | 예(macOS AppKit 링크) | `build.rs`: cfg 설정과 macOS AppKit 프레임워크 링크만 | ui(파일 대화상자) | 채택 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 — https://github.com/serde-rs/json | 예 | `build.rs`: 대상 아키텍처로 cfg 설정만 | ui `control` 기능에서만(`Value`만, derive 없음) | 채택 |
| getrandom | 0.4.3 | MIT OR Apache-2.0 — https://github.com/rust-random/getrandom | 예 | `build.rs`: rustc를 호출해 대상 지원 여부를 탐지, cfg만 설정 | ui `control` 기능(토큰용 OS 난수) | 채택 |
| libc | 0.2.191 | MIT OR Apache-2.0 — https://github.com/rust-lang/libc (crates.io 메타데이터 2026-11-18) | 예(C 라이브러리 바인딩 선언만, C 컴파일 없음) | `build.rs`: rustc 버전·대상에 따른 cfg 설정만(`cc` 호출 없음), 레지스트리 소스 직접 확인 | core, Unix에서만(`O_NONBLOCK` 상수; unsafe 호출 없음). 이미 전이 의존성이던 것을 직접 의존으로 올림(S3 FIFO TOCTOU) | 채택 |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 — https://github.com/unicode-rs/unicode-normalization (crates.io 메타데이터 2026-11-18: 공개 2015-04, 다운로드 약 6.9억, 0.1.26은 2026-10-16 게시·회수 안 됨, 게시자 Manishearth) | 예 | `build = false`(build.rs 없음, C 없음). 전이 `tinyvec` 1.13.3(Zlib OR Apache-2.0 OR MIT)·`tinyvec_macros`도 build.rs 없음. 크레이트 안에 `unsafe` 9곳(우리 코드는 없음) | core: `Entry` 표시 이름 NFC(`collection`), 이름 정렬 키(`NaturalKey`) | **채택(M2에서 추가함, `cargo deny` 통과)** |
| trash | 5.4.0 | MIT — https://github.com/ArturKovacs/trash (crates.io `repository` 값. GitHub가 https://github.com/Byron/trash-rs 로 넘겨 준다: 저장소 소유자가 바뀜. 2026-11-18 조회: 공개 2019-07, 다운로드 약 450만, 5.4.0은 2026-11-17 게시(하루 전)·게시자 Byron(Sebastian Thiel)·회수 안 됨) | 예(OS API 호출) | `build = false`(build.rs 없음, C 없음). 의존성은 macOS `objc2`·`objc2-foundation`·`percent-encoding`(전부 MIT 또는 MIT/Apache), Windows `windows` 0.62·`scopeguard`, Linux는 선택 기능(`zbus` 등)이라 우리 타깃(macOS·Windows)에는 없다. `cargo deny`(우리 `deny.toml`, 전 타깃 그래프)에서 라이선스·취약점·출처·금지 모두 통과(2026-11-18, 임시 프로젝트에서 확인). macOS 기본 `DeleteMethod::Finder`는 `osascript`를 실행하므로(자동화 권한 대화상자 가능) `NsFileManager`(프로세스 안 호출)로 바꿔 쓴다. 코어는 `Trasher` 트레잇만 알고 이 크레이트에는 **의존하지 않는다**(`layers` 규칙) | **UI 크레이트**(M2b)가 `Trasher`를 구현(Windows는 COM 호출을 하므로 장기적으로 `tailview-platform`으로 옮길 후보) | **채택(M2b에서 UI에 추가)**. 판정 주의: 5.4.0이 하루 전 릴리스이고 저장소 소유자가 바뀌었다 → `Cargo.lock`으로 고정하고 올릴 때마다 변경점을 본다. 사용자 확인 대상(decisions D-37) |
| (전이) `trash` 5.4.0 경유 | jiff·jiff-core·jiff-static 1.0.1, urlencoding 2.1.3, objc2 0.6.5·objc2-foundation 0.3.2(macOS), windows 0.62.2(Windows) | jiff 계열 `Unlicense OR MIT`(BurntSushi), urlencoding `MIT`, objc2 계열 `MIT`, windows `MIT OR Apache-2.0` (레지스트리 Cargo.toml 확인 2026-11-18, `cargo deny` 통과) | 예(OS API, C 빌드 없음) | `build = false`: jiff 계열·objc2-foundation·windows·urlencoding. **objc2 0.6.5만 build.rs가 있다**(39줄, `TARGET`을 읽어 `cfg`만 켠다: 명령 실행·C 컴파일 없음). jiff-static은 proc-macro | UI 크레이트(`trash`를 통해서만, 코어 그래프에 없음) | 채택(직접 의존 `trash`에 딸림, decisions D-38) |

| winresource | 0.1.34 (정확히 고정) | MIT — https://github.com/BenjaminRi/winresource (로컬 레지스트리의 Cargo.toml 확인 2026-11-18: `license = "MIT"`, `repository` 위 주소, LICENSE는 "Copyright 2016 Max Resch" = 원 `winres`의 후속 포크. 이 세션은 crates.io 네트워크 조회가 안 돼 게시일·다운로드 수는 확인 못 함) | 예 | **크레이트 자체에 `build.rs` 없음**(`build = false`), 의존성은 `version_check`(MIT/Apache-2.0, build.rs 없음) 하나(`default-features = false`로 `toml` 제외). 빌드 중 하는 일: Windows 호스트에서 `rc.exe`(없으면 레지스트리 `reg query`로 SDK 위치 조회)나 `windres`를 실행해 `OUT_DIR`에 리소스를 만든다. **우리 `build.rs`는 `cfg(windows)`(호스트) 대상에서만** 고정 경로 `assets/icon.ico` 하나와 `ProductName`·`FileDescription` 두 문자열을 넣고, 실패하면 경고만 내고 빌드는 계속한다. macOS 호스트의 빌드 그래프에는 이 크레이트가 없다(`cargo tree`로 확인) | UI 크레이트 `[target.'cfg(windows)'.build-dependencies]`(exe 아이콘 연결) | **채택(M3 패키징)**. 같은 목적의 후보: `embed-resource` 3.0.12(MIT, nabijaczleweli, 더 많은 의존성), `tauri-winres` 0.3.7(MIT, winres 포크). 아이콘·버전 정보만 필요해 의존성이 가장 적은 winresource를 골랐다. Windows 호스트 빌드는 이 Mac에서 실행할 수 없다(build.rs의 Windows 분기는 따로 떼어 형식 검사만 통과) → 실기기 체크리스트 M3P-04 |

### M4a 채택 의존성 판정 (2026-11-26, 압축 읽기, decisions D-46)

원 출처: **crates.io 소스 압축 파일(`static.crates.io`)을 받아 `Cargo.toml`·`LICENSE*`·`build.rs`를 직접 열어 확인**했다(2026-11-26, 버전은 아래). 라이선스는 `cargo deny check`(verify.sh)가 전이까지 강제한다. 허용 목록 밖이거나 확인 못 한 크레이트는 없다. 코어는 이 크레이트들로 **디스크에 풀지 않고** 메모리로만 푼다(`zip`·`tar`의 압축 풀기·`nix`·`filetime` 코드는 부르지 않는다).

| 크레이트 | 버전 | 라이선스(원 출처) | 순수 Rust | `build.rs`·C 빌드 검토 | 켠 기능 | 쓰는 곳 | 판정 |
|----------|------|-------------------|-----------|------------------------|---------|---------|------|
| zip | **=9.8.2**(정확히 고정) | MIT — https://github.com/zip-rs/zip2 (LICENSE "Copyright (c) 2014 Mathijs van de Nes") | 예 | `build = false`. C 의존성 없음. 기본 기능(`aes-crypto`·`bzip2`·`deflate64`·`lzma`·`ppmd`·`time`·`zstd`·`xz`·`deflate`)은 **전부 끈다** | `deflate-flate2`(flate2 순수 Rust 백엔드) | core: ZIP·CBZ 목차(`zip::unstable::read::ZipIterable`)와 항목 읽기 | 채택. **`unstable` API라 정확히 고정**하고 올릴 때마다 `archive/zipfile.rs`를 다시 본다. 이 API는 항목 수를 목차 읽기 전에 알려 주고(100,000 초과 즉시 거부) 이름이 같은 항목을 보존한다. 비직접 전이: `constant_time_eq` 0.6.2(CC0-1.0 OR MIT-0 OR Apache-2.0, **Apache-2.0 쪽으로 허용**, `build.rs`는 `rustversion`으로 cfg만), `typed-path` 0.13.0(MIT OR Apache-2.0), `zeroize` 1.9.2·`zeroize_derive` 1.5.0(Apache-2.0 OR MIT), `nix` 0.32.0(MIT, `build.rs`는 `cfg_aliases`로 cfg만, **macOS·BSD 타깃에서만**, 추출용이라 우리가 부르지 않는다), `getrandom` 0.4.3(이미 `control` 기능이 쓰던 것: 이제 코어 전이로도 들어와 `verify.sh` nocontrol 검사를 직접 의존 검사로 바꿨다, D-49) |
| sevenz-rust2 | 0.25.0 | Apache-2.0 — https://github.com/hasenbanck/sevenz-rust (LICENSE 확인) | 예 | `build = false`. 기본 기능(`aes256`·`bzip2`·`compress`·`ppmd`·`util`)을 **끈다**: LZMA·LZMA2·BCJ·Delta·COPY만 | (없음) | core: 7Z·CB7 목차·블록 풀기. 헤더 메모리 한도 `read_with_memory_limit` 256 MiB | 채택. 개발 의존성에서만 `compress`·`aes256`을 켠다(시험이 7z를 코드로 만든다. `aes256`은 `aes`·`cbc`·`cipher`·`inout`·`block-padding`·`cpubits` 0.x(모두 MIT OR Apache-2.0, `build = false`, RustCrypto)를 **개발 그래프에만** 끌어온다) |
| tar | 0.4.46 | MIT OR Apache-2.0 — https://github.com/composefs/tar-rs (LICENSE-MIT·LICENSE-APACHE 확인) | 예 | `build = false`. 기본 기능 `xattr`을 **끈다** | (없음) | core: TAR 머리글 순회·항목 읽기(`unpack`은 부르지 않는다) | 채택. 전이 `filetime` 0.2.30(MIT/Apache-2.0, `build.rs`는 `rustc --version`으로 cfg만) |
| flate2 | 1.1.11 | MIT OR Apache-2.0 — https://github.com/rust-lang/flate2-rs | 예(`rust_backend` = miniz_oxide. 그래프의 다른 크레이트가 `zlib-rs`를 켜면 그쪽이 쓰인다: 둘 다 순수 Rust) | `build = false` | `rust_backend`(`default-features = false`) | core: gzip(`MultiGzDecoder`)·zip deflate | 채택(이미 전이로 있던 것을 직접 의존으로 올림, 1.1.10 → 1.1.11) |
| lzma-rust2 | 0.25.0 | Apache-2.0 — https://github.com/hasenbanck/lzma-rust2 (LICENSE 확인) | 예 | `build = false` | `std`·`xz`·`optimization`(`encoder`는 개발 의존성에서만) | core: xz(`XzReader::new_mem_limit` 256 MiB). sevenz-rust2·zip도 같은 버전을 쓴다. 전이 `sha2` 0.11.2(MIT OR Apache-2.0)와 RustCrypto(`digest`·`block-buffer`·`crypto-common`·`hybrid-array`·`typenum`·`const-oid`·`cpufeatures`: 모두 MIT OR Apache-2.0, `build = false`) | 채택 |
| ruzstd | 0.9.1 | MIT — https://github.com/KillingSpark/zstd-rs (LICENSE "Copyright (c) 2019 Moritz Borcherding") | 예 | `build = false` | `std`(`hash`·`dict_builder` 끔: 체크섬은 검증하지 않는다) | core: zstd 디코드. `StreamingDecoder::new_with_max_window_size` 128 MiB. 압축기는 개발(시험) 코드가 쓴다 | 채택(C 라이브러리 `zstd`·`zstd-sys`는 쓰지 않는다) |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause — https://github.com/hsivonen/encoding_rs (COPYRIGHT·LICENSE-WHATWG(BSD-3 문구) 확인) | 예 | `build.rs`: `rustversion`으로 cfg 하나(`slow_mm_packus_epi16`)만 설정 | 기본(`alloc`) | core: ZIP·TAR 이름의 CP949(EUC-KR)·Shift_JIS·GBK·Big5 복원(CP437은 표를 직접 둔다: WHATWG에 없다) | 채택. 전이 `core_detect` 1.0.0(MIT/Apache-2.0)·`multiversion_no_op` 1.0.0(Apache-2.0 OR MIT), x86에서 `simdutf8` 0.1.5 |

C/C++를 빌드하는 크레이트는 없다. `build.rs`가 있는 새 크레이트(`constant_time_eq`·`filetime`·`nix`·`encoding_rs`)는 모두 `cfg`만 설정한다(소스 확인). RAR·bz2는 의존성에 없다(D-09·D-19·D-20).

`image`의 디코더 `zune-jpeg`·`image-webp`는 순수 Rust이고 `build.rs`가 없다(레지스트리 소스 확인 2026-11-18).

공개 6개월 미만·채택 적은 크레이트 없음(`trash`는 7년 된 크레이트이나 최신 릴리스가 하루 전이라 위에 주의를 적었다). C/C++를 빌드하는 크레이트 없음.

### M7 채택·미채택 판정 (2026-11-26, 메타데이터, decisions D-74)

| 크레이트 | 버전 | 라이선스(원 출처) | 순수 Rust | `build.rs`·C 빌드 검토 | 쓰는 곳 | 판정 |
|----------|------|-------------------|-----------|------------------------|---------|------|
| quick-xml | **0.41.0**(`default-features = false`) | MIT — https://github.com/tafia/quick-xml (로컬 레지스트리 소스의 `Cargo.toml` `license = "MIT"`·`repository`, `LICENSE-MIT.md` "Copyright (c) 2016 Johann Tuffe" 직접 확인 2026-11-26) | 예 | `build = false`. 의존성은 `memchr`뿐(선택 기능 `encoding`·`serialize`·`async-tokio` 등은 모두 끔). 이미 `Cargo.lock`에 전이 의존성으로 있던 버전을 직접 의존으로 올림(새 크레이트·새 전이 의존성 없음) | core `meta/xmp.rs`: XMP 요약. **DTD 거부**, 사용자 정의 엔티티 미확장 | 채택 |
| serde_json | — | — | — | — | — | **core에 쓰지 않음**: 배포 빌드 의존성 그래프에는 제어 채널용 serde_json이 없어야 한다(verify.sh nocontrol, S1). ComfyUI·NovelAI JSON은 자체 읽기(`meta/json.rs`)로 처리 |
| kamadak-exif | 0.6.2 | BSD-2 | 예 | **미확인**: 이 세션에서 원본 소스를 받아 `Cargo.toml`·`LICENSE`·`build.rs`를 열어 보지 못했다 | — | **미채택**: S7 상한(IFD 방문·깊이·오프셋 집합·시간)을 안쪽 순회에 걸 수 없고 소스 확인이 안 돼서 EXIF는 자체 파서(`meta/exif.rs`, 약 400줄)로 쓴다(D-74). 나중에 M9~M10에서 HEIC·RAW용 파서가 필요하면 그때 소스를 확인하고 다시 판단 |
| `png` 텍스트 청크 | — | — | — | — | — | 쓰지 않음: `png` 0.18의 텍스트 읽기는 상한·CRC 정책을 우리가 바꿀 수 없어 청크 순회기를 자체로 쓰고 `flate2`(기존)·`flate2::Crc`만 쓴다 |

### M6a 채택·미채택 판정 (2026-11-29, 썸네일·폴더 감시, decisions D-83·D-84)

**새 의존성 없음**(`Cargo.toml`·`Cargo.lock` 변경 없음). 썸네일은 기존 디코드 서비스·`fast_image_resize`와 표준 라이브러리(파일·`rename`·`set_modified`)만 쓴다. 무작위 이동의 난수는 xorshift64*(외부 크레이트 없음).

| 크레이트 | 버전 | 라이선스(원 출처) | 순수 Rust | `build.rs`·C 빌드 검토 | 쓰는 곳 | 판정 |
|----------|------|-------------------|-----------|------------------------|---------|------|
| notify | **8.2.0**(로컬 레지스트리 소스. 후보표의 8.2.1이 아니다) | `license = "CC0-1.0"`, `LICENSE-CC0`, `repository = https://github.com/notify-rs/notify.git` (로컬 소스의 `Cargo.toml` 직접 확인 2026-11-29) | 부분(macOS 기본 기능 `macos_fsevent` = `fsevent-sys` C 바인딩, Linux `inotify`, Windows `windows-sys`, BSD `kqueue`) | `build.rs` 없음(소스 폴더: `Cargo.toml`·`LICENSE-CC0`·`README.md`·`src`). 의존성: `libc`·`log`·`notify-types`·`walkdir`(+ 선택 `crossbeam-channel`·`flume`) | — | **미채택**: (1) `CC0-1.0`은 `deny.toml` 허용 목록 밖이라 예외가 필요하다, (2) 기본 구성이 FFI(`fsevent-sys`)를 끌어온다, (3) 네트워크 폴더(SMB·NFS)에서는 이벤트가 안 와서 폴링 보조가 어차피 필요하다(명세 3번), (4) 폴링(1초 + 디바운스 0.3초)만으로 목표 반응(1~2초)을 얻는다. `core/watch/`가 표준 라이브러리만으로 폴링한다 |
| sevenz-rust2 | 0.25.0(기존 의존성) | 이미 6절·M4a 판정 | 예 | — | core | **소스 재확인(D-87)**: "최대 파일 수" 인자·훅 없음(`read_with_memory_limit`의 `memory_limit_kb`뿐). 최소 헤더 파서는 이번에도 이월 |

### M8a 판정 (2026-11-29, 파일 관리, decisions D-100~D-110)

**M8a(코어)는 새 의존성이 없다**(`Cargo.toml`·`Cargo.lock` 변경 없음): 쓰기는 표준 라이브러리, 보이는 그대로 저장은 기존 `image` 인코더(png·jpeg 기능은 이미 켜져 있음)·`fast_image_resize`, 난수는 `std::hash::RandomState`다. 아래는 M8b가 UI 크레이트에 **직접 의존**으로 올릴 크레이트를 소스까지 확인한 기록이다.

| 크레이트 | 버전 | 라이선스(원 출처) | 순수 Rust | `build.rs`·C 빌드 검토 | 쓰는 곳 | 판정 |
|----------|------|-------------------|-----------|------------------------|---------|------|
| arboard | 3.7.0(이미 `Cargo.lock`에 egui-winit 경유로 있음) | `license = "MIT OR Apache-2.0"`, `repository = https://github.com/1Password/arboard`, `LICENSE-MIT.txt`("Copyright (c) 2022 The Arboard contributors")·`LICENSE-APACHE.txt` (로컬 레지스트리 소스 `Cargo.toml` 직접 확인 2026-11-29) | 예(OS API 호출: macOS objc2 계열, Windows `clipboard-win`·`windows-sys`, Linux `x11rb`; C 컴파일 없음) | **`build = false`, build.rs 없음**. 기본 기능 `image-data`(= `image` png·bmp·tiff 디코드/인코드만, 이미 그래프에 있는 `image` 0.25). 전이: macOS `objc2`·`objc2-app-kit`·`objc2-core-graphics`·`objc2-core-foundation`·`objc2-foundation`(레지스트리 소스 확인: `Zlib OR Apache-2.0 OR MIT`, 평가 LOW-9 정정), Windows `clipboard-win` 5.4.3·`error-code` 3.4.0(BSL-1.0, deny 예외 이미 있음: D-31), Linux `log`·`parking_lot`·`percent-encoding`·`x11rb`(선택 `wayland-data-control`은 켜지 않는다) — 전부 현재 lock에 있고 `./verify.sh`의 deny가 통과 중 | ui(`arboard::Clipboard`): 이미지·텍스트·**`Set::file_list`(OS 파일 목록 복사: macOS·Windows·Linux 구현 확인)**·`Get::image`(A4) | 채택(M8b에서 직접 의존 추가 완료: 워크스페이스 `arboard = "=3.7.0"`·`tailview-ui`만, `Cargo.lock`의 arboard 항목은 그대로이고 ui 의존 목록에만 추가, deny 통과 D-111). 2.11의 "파일 목록 복사 미지원"은 낡은 기록이다 |

