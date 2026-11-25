# 접근성 점검 (M3 2차, 2026-11-18)

범위: 한국어 문구, 키보드만으로 접근, 포커스 표시, AccessKit 이름(egui 위젯), 색 대비. 방법은 전부 시험으로 고정했다(`cargo test`, 파일은 맨 아래). `ecc:a11y-architect` 리뷰는 오케스트레이터가 따로 부른다. **실제 화면 낭독기(VoiceOver·NVDA)로 읽어 본 것은 아니다**: 이 Mac 세션에서는 AccessKit 트리를 헤드리스로 읽었을 뿐이므로 실기기 항목(M3A-01~)으로 남긴다.

## 결과 요약

| # | 점검 | 결과 | 증명 |
|---|------|------|------|
| 1 | 한국어 문구 누락 | **통과.** `MsgKey` 123개 모두 ko·en이 있다(`match`라 빠지면 컴파일 오류). ko에 한글이 있고 en과 다르며 en에 한글이 섞이지 않는다(예외 4개: 숫자·자리표시자만 있는 `StatusLine`·`TitleInfo`·`TitleInfoNoSize`·`ZoomPercent`). 자리표시자도 두 언어가 같다 | `i18n::tests::korean_texts_are_really_korean_and_differ_from_the_english_ones`, `every_key_is_non_empty_in_both_languages`, `placeholders_match_between_languages` |
| 2 | 키보드만으로 모든 기능 | **통과, 단 기본 키가 없는 명령 4개**(아래). 나머지 71개는 모두 단축키가 있고 도움말(F1·?)이 같은 표에서 나온다. 도움말 목록 자체도 이제 키보드로 스크롤된다(↑↓·PgUp/PgDn·Home/End; 이전에는 열려 있는 동안 모든 명령이 꺼져 마우스 휠만 가능했다 = **이번에 고친 결함**) | `a11y::every_function_without_a_default_key_has_a_documented_keyboard_route`, `a11y::the_help_list_scrolls_with_the_keyboard…`, `command::…every_new_option_command…`, `input::every_default_shortcut_is_reachable_from_egui` |
| 3 | 포커스 표시 | 캔버스는 첫 프레임부터 키보드 초점을 갖고 링이 그려진다. 삭제 확인 모달은 "삭제" 버튼에 처음 초점. **결함 발견·수정:** 링이 egui 선택 색 하나라 다크 테마 + 흰 배경(B 키로 고른 색)에서 1.4:1, 라이트 테마 + 검정 배경에서 2.5:1로 안 보였다 → 흰색·검정 **이중 링**(어떤 배경에서도 둘 중 하나가 4.5:1 이상). 버튼(`열기…`·모달·줌 컨트롤)은 egui 기본 초점 표시를 따른다(egui 기본 대비는 이번에 재지 않았다) | `a11y::the_canvas_has_keyboard_focus_from_the_first_frame`, `a11y::the_focus_ring_is_visible_against_every_canvas_background` |
| 4 | AccessKit 이름 | 시작 화면의 `열기…` 버튼·안내 문구, 삭제 확인의 `삭제`·`취소`, 줌 컨트롤의 기호 버튼(`−`·`+`)은 명령 문구("축소"·"확대")로 이름을 준다(기호만 읽히지 않게 `widget_info`로 지정). **결함 수정:** 그림 영역이 이름 없는 위젯이었다 → 역할 Image, 이름 "<파일 이름>   3 / 120 …"(없으면 안내 문구) | `a11y::the_start_screen_exposes_named_buttons…`, `…symbol_buttons_of_the_zoom_controls…`, `…the_delete_dialog_buttons_are_named`, `…the_image_area_is_named_after_the_file…` |
| 5 | 색 대비(WCAG) | 오류 띠 흰 글씨 10.6:1, 알림 띠 7.4:1, 상태 줄(검정 70% 위 흰 글씨) 최악 배경(흰 그림)에서 7.5:1 — 모두 AA(4.5:1) 이상 | `a11y::text_colors_meet_wcag_aa_on_the_banners_and_the_status_strip` |

## 키가 없는 명령 4개와 키보드 대체 경로

`COMMANDS`에서 `keys`가 빈 명령: `file.open`(경로 인자 = 제어 채널·명령줄), `file.drop`(끌어 놓기), `view.zoom_at`(휠·핀치), `view.pan`(끌기). 같은 일을 하는 키보드 경로가 각각 `Cmd/Ctrl+O`(열기 대화상자), 같은 키, `+`/`-`, 방향키다. 시험이 이 대응표와 표를 대조한다(새 키 없는 명령을 추가하면 시험이 실패해 대체 경로를 쓰게 한다).

## 남은 것·사용자 판단

- **실기기:** VoiceOver(macOS)·NVDA(Windows)로 시작 화면·그림 영역·삭제 모달·도움말이 읽히는지, 도움말 표(Grid)가 "표"로 읽히는지, 줌 컨트롤 초점 이동(Tab) 순서. macOS에서 Alt+글자(위치 이동 Q W E/A S D/Z X C)가 글자 입력으로 가로채이지 않는지(M3P-07).
- **도움말 표 접근성:** `egui::Grid`는 AccessKit에서 행·열 관계 없이 Label 나열로 나온다. 화면 낭독기는 "이름 … 키 …" 순서로 읽을 뿐 표 탐색은 안 된다(알려진 한계, egui 쪽).
- **키 충돌 위험:** `Space`는 이제 재생·정지 → 한 페이지 스크롤 → 다음 사진 순이다(`Shift+Space` 반대). 스위치·음성 입력 사용자는 단순 키 배치가 유리하나 이번에는 바꾸지 않았다.
- **줌 컨트롤·스크롤바:** 스크롤바는 위치 표시일 뿐 끌 수 없다(키·휠·끌기로 이동). 줌 컨트롤 버튼은 마우스용 보조이고 키보드 경로는 `+`/`-`.
- **색:** 사용자 지정 배경 위의 상태 줄·줌 컨트롤은 자체 반투명 바탕을 쓰므로 위 대비가 유지된다. 투명 격자 색(설정 `checker_light`·`checker_dark`)은 사용자가 바꿀 수 있고 대비 검사 대상이 아니다.
- 모션: 애니메이션은 자동 재생이 기본이다(정지: `Space`). 모션 감소 설정(OS)을 읽는 코드는 없다 → M14 후보.

## 파일

`crates/ui-egui/src/app/tests/a11y.rs`(AccessKit·초점·대비·키보드 경로·도움말 스크롤), `crates/core/src/i18n.rs`(문구 시험), `crates/core/src/view/options_tests.rs`(새 명령은 키가 있고 원격 불가), `crates/ui-egui/src/app/chrome.rs`(초점 링·줌 컨트롤), `crates/ui-egui/src/app/help.rs`(도움말 키보드 스크롤).
