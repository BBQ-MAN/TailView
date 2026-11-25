//! 쪽 배치 표 기반 시험: 표지 따로 × 장수(0·1·2·홀·짝) × 가로로 긴 쪽 × 경계 × 한 장씩 밀기 × 크기 도착.

use super::*;

const P: Option<(f32, f32)> = Some((600.0, 900.0)); // 세로로 긴 쪽
const W: Option<(f32, f32)> = Some((1800.0, 900.0)); // 가로로 긴 쪽(펼침면)
const U: Option<(f32, f32)> = None; // 아직 모른다

type Size = Option<(f32, f32)>;

fn pages<R>(sizes: &[Option<(f32, f32)>], cover_alone: bool, f: impl FnOnce(Pages<'_>) -> R) -> R {
    let lookup = |i: usize| sizes.get(i).copied().flatten();
    f(Pages {
        total: sizes.len(),
        cover_alone,
        sizes: &lookup,
    })
}

/// 처음부터 앞으로 걸으며 만난 쌍들("0" 혼자, "0-1" 짝).
fn walk(sizes: &[Option<(f32, f32)>], cover_alone: bool) -> Vec<String> {
    pages(sizes, cover_alone, |p| {
        let mut out = Vec::new();
        let mut lead = Some(0usize);
        while let Some(l) = lead {
            let Some(s) = p.spread_at(l, false) else {
                break;
            };
            out.push(match s.trail {
                Some(t) => format!("{l}-{t}"),
                None => format!("{l}"),
            });
            lead = p.next_lead(l, false);
            if out.len() > sizes.len() + 1 {
                out.push("loop".into());
                break;
            }
        }
        out
    })
}

#[test]
fn the_wide_rule_is_width_greater_than_height_and_ignores_bad_sizes() {
    assert!(is_wide(1800.0, 900.0));
    assert!(is_wide(901.0, 900.0));
    assert!(!is_wide(900.0, 900.0), "정사각형은 펼침면이 아니다");
    assert!(!is_wide(600.0, 900.0));
    for (w, h) in [
        (0.0, 900.0),
        (900.0, 0.0),
        (f32::NAN, 1.0),
        (f32::INFINITY, 1.0),
        (-5.0, -9.0),
        (5.0, f32::NAN),
    ] {
        assert!(!is_wide(w, h), "{w}x{h}");
    }
}

#[test]
fn walking_forward_tiles_the_book_by_cover_and_page_count() {
    // (장수, 표지 따로) → 기대하는 쌍
    let table: &[(usize, bool, &[&str])] = &[
        (0, false, &[]),
        (0, true, &[]),
        (1, false, &["0"]),
        (1, true, &["0"]),
        (2, false, &["0-1"]),
        (2, true, &["0", "1"]),
        (3, false, &["0-1", "2"]),
        (3, true, &["0", "1-2"]),
        (4, false, &["0-1", "2-3"]),
        (4, true, &["0", "1-2", "3"]),
        (5, false, &["0-1", "2-3", "4"]),
        (5, true, &["0", "1-2", "3-4"]),
        (6, true, &["0", "1-2", "3-4", "5"]),
    ];
    for (n, cover, want) in table {
        let sizes = vec![P; *n];
        assert_eq!(walk(&sizes, *cover), *want, "{n}장, 표지 따로 {cover}");
    }
}

#[test]
fn a_wide_page_stands_alone_and_the_pairing_continues_after_it() {
    let table: &[(&[Size], bool, &[&str])] = &[
        (&[P, P, W, P, P], false, &["0-1", "2", "3-4"]),
        (&[P, W, P, P], false, &["0", "1", "2-3"]),
        (&[W, P, P], false, &["0", "1-2"]),
        (&[P, P, P, W], false, &["0-1", "2", "3"]),
        (&[W, W, W], false, &["0", "1", "2"]),
        // 표지 따로 + 첫 쪽이 펼침면이어도 혼자다(한 번만 혼자 서고 다음은 새로 짝을 짓는다).
        (&[W, P, P, P], true, &["0", "1-2", "3"]),
        (&[P, P, W, P], true, &["0", "1", "2", "3"]),
    ];
    for (sizes, cover, want) in table {
        assert_eq!(walk(sizes, *cover), *want, "{sizes:?} 표지 따로 {cover}");
    }
}

#[test]
fn pages_of_unknown_size_are_not_treated_as_alone() {
    // 아직 디코드하지 않은 이웃도 짝 자리를 미리 잡는다: 모르는 쪽을 혼자로 보면 크기가 도착할 때 쌍이 흔들린다.
    assert_eq!(walk(&[U, U, U, U, U], false), ["0-1", "2-3", "4"]);
    assert_eq!(walk(&[U, U, U, U, U], true), ["0", "1-2", "3-4"]);
    assert_eq!(walk(&[P, U, P], false), ["0-1", "2"]);
}

#[test]
fn out_of_range_leads_have_no_spread_and_edges_stop() {
    pages(&[P, P, P], false, |p| {
        assert_eq!(p.spread_at(3, false), None);
        assert_eq!(p.spread_at(usize::MAX, false), None);
        assert_eq!(p.next_lead(2, false), None, "마지막 쌍 다음은 없다");
        assert_eq!(p.next_lead(0, false), Some(2));
        assert_eq!(p.prev_lead(0), None, "처음 앞은 없다");
        assert_eq!(p.prev_lead(usize::MAX), None);
        assert_eq!(p.shift_lead(2, true), None);
        assert_eq!(p.shift_lead(0, false), None);
        assert_eq!(p.shift_lead(usize::MAX, true), None);
    });
    pages(&[], false, |p| {
        assert_eq!(p.spread_at(0, false), None);
        assert_eq!(p.next_lead(0, false), None);
        assert_eq!(p.prev_lead(0), None);
        assert_eq!(p.snap_lead(5, 0), 0);
    });
}

#[test]
fn going_back_pairs_from_the_page_before_the_current_one_and_returns_to_where_it_came_from() {
    // 표지 따로 없음: 4,5,6 → 앞은 (2,3)
    pages(&[P; 8], false, |p| {
        assert_eq!(p.prev_lead(4), Some((2, false)));
        assert_eq!(p.prev_lead(2), Some((0, false)));
        // 한 장 밀려서 홀수 리드(1)에서: 앞 쪽 0은 혼자인데 1과는 짝지을 수 있다 → 혼자 보이기(겹침 방지).
        assert_eq!(p.prev_lead(1), Some((0, true)));
        assert_eq!(
            p.spread_at(0, true),
            Some(Spread {
                lead: 0,
                trail: None
            })
        );
        assert_eq!(p.next_lead(0, true), Some(1));
    });
    // 표지 따로: 3 → (1,2), 1 → 표지(혼자, 겹치지 않는다), 2(밀림) → 1 혼자
    pages(&[P; 8], true, |p| {
        assert_eq!(p.prev_lead(3), Some((1, false)));
        assert_eq!(p.prev_lead(1), Some((0, false)));
        assert_eq!(p.prev_lead(2), Some((1, true)));
    });
    // 앞 쪽이 펼침면이면 혼자
    pages(&[P, W, P, P], false, |p| {
        assert_eq!(p.prev_lead(2), Some((1, false)));
        assert_eq!(p.prev_lead(1), Some((0, false)));
    });
}

/// 결정적 의사난수(시험 입력 생성용).
fn lcg(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed >> 33
}

#[test]
fn next_after_prev_always_returns_to_the_same_lead_and_never_overlaps() {
    let mut seed = 7u64;
    for round in 0..300 {
        let n = 1 + (lcg(&mut seed) % 14) as usize;
        let sizes: Vec<_> = (0..n)
            .map(|_| match lcg(&mut seed) % 4 {
                0 => W,
                1 => U,
                _ => P,
            })
            .collect();
        for cover in [false, true] {
            pages(&sizes, cover, |p| {
                for lead in 1..n {
                    let (q, lone) = p.prev_lead(lead).expect("앞이 있다");
                    let s = p.spread_at(q, lone).expect("범위 안");
                    assert_eq!(
                        q + s.pages(),
                        lead,
                        "겹치거나 건너뛴다: round {round} {sizes:?} 표지 {cover} 리드 {lead}"
                    );
                    assert_eq!(p.next_lead(q, lone), Some(lead));
                }
            });
        }
    }
}

#[test]
fn walking_forward_then_back_visits_the_same_spreads_in_reverse_for_uniform_books() {
    for n in 1..12 {
        for cover in [false, true] {
            let sizes = vec![P; n];
            pages(&sizes, cover, |p| {
                let mut forward = vec![(0usize, false)];
                while let Some(&(l, lone)) = forward.last() {
                    let Some(n) = p.next_lead(l, lone) else { break };
                    forward.push((n, false));
                }
                let mut back = vec![*forward.last().expect("하나 이상")];
                while let Some(&(l, _)) = back.last() {
                    let Some(prev) = p.prev_lead(l) else { break };
                    back.push(prev);
                }
                back.reverse();
                let leads = |v: &[(usize, bool)]| v.iter().map(|x| x.0).collect::<Vec<_>>();
                assert_eq!(leads(&back), leads(&forward), "{n}장 표지 {cover}");
            });
        }
    }
}

#[test]
fn sizes_arriving_for_other_pages_never_change_the_current_spread() {
    // 안정성: 현재 쌍은 리드와 그 다음 쪽의 크기에만 달려 있다. 3^7개 조합 × 모든 리드.
    let kinds = [U, P, W];
    for code in 0..3usize.pow(7) {
        let sizes: Vec<_> = (0..7)
            .map(|i| kinds.get(code / 3usize.pow(i) % 3).copied().flatten())
            .collect();
        for cover in [false, true] {
            for lead in 0..7usize {
                let known = pages(&sizes, cover, |p| p.spread_at(lead, false));
                // 리드와 다음 쪽 말고는 전부 "모름"이어도 같은 쌍이다.
                let masked: Vec<_> = sizes
                    .iter()
                    .enumerate()
                    .map(|(i, s)| if i == lead || i == lead + 1 { *s } else { U })
                    .collect();
                assert_eq!(
                    pages(&masked, cover, |p| p.spread_at(lead, false)),
                    known,
                    "{sizes:?} 표지 {cover} 리드 {lead}"
                );
            }
        }
    }
}

#[test]
fn the_arrival_of_the_trail_size_changes_the_spread_at_most_once_and_only_to_alone() {
    pages(&[P, U, P], false, |p| {
        assert_eq!(p.spread_at(0, false).map(|s| s.trail), Some(Some(1)));
    });
    // 짝의 크기가 세로로 도착: 그대로.
    pages(&[P, P, P], false, |p| {
        assert_eq!(p.spread_at(0, false).map(|s| s.trail), Some(Some(1)));
    });
    // 짝이 펼침면으로 도착: 리드 혼자로 한 번 바뀐다(리드는 그대로).
    pages(&[P, W, P], false, |p| {
        assert_eq!(
            p.spread_at(0, false),
            Some(Spread {
                lead: 0,
                trail: None
            })
        );
    });
    // 리드의 크기가 펼침면으로 도착해도 리드 자리는 그대로, 혼자가 된다.
    pages(&[W, P, P], false, |p| {
        assert_eq!(
            p.spread_at(0, false),
            Some(Spread {
                lead: 0,
                trail: None
            })
        );
    });
}

#[test]
fn left_and_right_follow_the_reading_direction_and_a_lone_page_stays_centered() {
    let pair = Spread {
        lead: 4,
        trail: Some(5),
    };
    assert_eq!(pair.sides(false), (4, Some(5)), "왼쪽→오른쪽: 리드가 왼쪽");
    assert_eq!(pair.sides(true), (5, Some(4)), "오른쪽→왼쪽: 리드가 오른쪽");
    let lone = Spread {
        lead: 3,
        trail: None,
    };
    assert_eq!(lone.sides(false), (3, None));
    assert_eq!(lone.sides(true), (3, None));
    assert_eq!((pair.pages(), lone.pages()), (2, 1));
}

#[test]
fn shifting_moves_the_lead_by_one_page_and_stops_at_both_ends() {
    pages(&[P; 5], false, |p| {
        assert_eq!(p.shift_lead(0, true), Some(1));
        assert_eq!(p.shift_lead(3, true), Some(4));
        assert_eq!(p.shift_lead(4, true), None);
        assert_eq!(p.shift_lead(4, false), Some(3));
        assert_eq!(p.shift_lead(0, false), None);
        // 밀린 뒤의 쌍: 0 | 1-2 | 3-4
        assert_eq!(p.spread_at(1, false).map(|s| s.trail), Some(Some(2)));
        assert_eq!(p.next_lead(1, false), Some(3));
    });
}

#[test]
fn jumps_keep_the_pairing_phase_of_the_current_lead() {
    // (장수, 표지 따로, 목표, 기준 리드) → 리드
    let table: &[(usize, bool, usize, usize, usize)] = &[
        (9, false, 8, 0, 8),  // 짝수 위상: 마지막 쪽 8
        (10, false, 9, 0, 8), // 짝수 위상: (8,9)
        (10, true, 9, 0, 9),  // 표지 따로의 0번 = 홀수 위상: 마지막 쪽 9 혼자
        (10, true, 8, 1, 7),  // 홀수 위상: 8 → 7
        (10, false, 5, 2, 4),
        (10, false, 5, 1, 5), // 밀려서 홀수 위상이면 5
        (10, false, 0, 4, 0),
        (4, false, 99, 0, 2), // 목표가 범위를 넘으면 끝으로 당긴다
    ];
    for (n, cover, target, reference, want) in table {
        let sizes = vec![P; *n];
        let got = pages(&sizes, *cover, |p| p.snap_lead(*target, *reference));
        assert_eq!(
            got, *want,
            "{n}장 표지 {cover} 목표 {target} 기준 {reference}"
        );
    }
}

#[test]
fn a_hundred_thousand_pages_cost_nothing_per_query() {
    // 쌍 계산은 이웃 몇 쪽의 크기만 본다(목록 길이에 비례하지 않는다).
    let lookups = std::cell::Cell::new(0usize);
    let sizes = |_i: usize| {
        lookups.set(lookups.get() + 1);
        P
    };
    let p = Pages {
        total: 100_000,
        cover_alone: true,
        sizes: &sizes,
    };
    let s = p.spread_at(99_998, false).expect("범위 안");
    assert_eq!(s.trail, Some(99_999));
    let _ = p.prev_lead(99_998);
    let _ = p.next_lead(50_000, false);
    assert!(lookups.get() < 40, "크기 조회 {}번", lookups.get());
}
