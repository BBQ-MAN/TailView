//! SVG 선검사(M9c·D-120). `usvg`(roxmltree)가 문서를 읽기 **전에** `quick-xml`로 한 번 훑어 상한을 건다. 훑기는 사건 단위라 메모리가 입력 크기를
//! 넘지 않고 문서 트리를 만들지 않는다:
//! - 요소 수 ≤ `ELEMENTS_MAX`, 중첩 깊이 ≤ `DEPTH_MAX`(usvg의 `max_depth`도 같은 값), 루트는 `svg`.
//! - 크기 선언(`width`·`height`·`viewBox`)은 유한하고 0보다 크며 `SIZE_DECL_MAX` 이하여야 한다(NaN·음수·0·거대 거부). 계산은 f64.
//! - DOCTYPE: 엔티티는 값이 짧고(≤ `ENTITY_VALUE_MAX`) `&`를 품지 않아야 하며(중첩·재귀 팽창 불가) `SYSTEM`·`PUBLIC`(외부 엔티티)은 거부한다.
//!   일반 엔티티 참조(`&이름;`, 미리 정의된 `&amp;` 등과 숫자 참조는 제외)는 문서 전체에서 `ENTITY_REFS_MAX`번까지: 팽창량 ≤ 256 B × 1000.
//! - `<use>` 팽창: 요소의 `id`별 부분 트리 크기를 모아 `use` 연결 그래프로 "펼친 뒤 요소 수"를 계산한다(메모, 순환은 거부). `WEIGHT_MAX` 초과 거부.
//!   usvg는 `use` 부분 트리를 복사해 펼치므로(깊이만 제한) 열 겹 × 열 개 같은 곱셈 팽창을 여기서 막는다.
//! - 머리만 읽은 입력(`!whole`)은 루트 시작 태그에서 멈춘다(크기만 필요한 `probe`).
//!
//! - 참조 그래프(D-158): 모든 속성·`<style>`의 `url(#id)`와 `href="#id"`를 "가장 가까운 `id` 조상 → 대상" 간선으로 모으고(구조 간선은 무게 0), 반복(비재귀) 깊이 우선으로
//!   사슬 깊이 ≤ `CHAIN_MAX`(usvg·resvg는 참조마다 재귀해 사슬이 길면 스택이 넘친다)와 펼친 참조 수 ≤ `WEIGHT_MAX`(분기하는 사슬의 지수 시간)를 잰다.
//! - 레이어(불투명도·마스크·필터·클립·혼합·격리) 중첩 깊이 + 사슬 깊이가 `SvgScan.layers`다(resvg는 레이어마다 캔버스 크기 픽스맵을 만든다: 호출자가 래스터를 줄인다).
//! - 필터·CSS 선검사: 필터 프리미티브 ≤ `FILTER_PRIMS_MAX`, 필터를 거는 요소 ≤ `FILTERED_MAX`, `stdDeviation` ≤ `BLUR_MAX`, `radius` ≤ `MORPH_MAX`, `numOctaves` ≤ `OCTAVES_MAX`,
//!   `<style>` ≤ `STYLE_MAX` 바이트·(규칙 수 × 요소 수) ≤ `WEIGHT_MAX`(usvg의 CSS 맞춤은 이차 시간).
//!
//! 이것으로도 렌더 시간 폭탄을 다 막지는 못한다(필터 영역 크기·CSS 클래스로 거는 레이어는 안 센다; `CancelToken`을 확인할 곳이 없다). 렌더는 작업 스레드에서만 돌고 바깥의 10초 시한이 버린다(D-153·D-158).

use super::err;
use crate::error::{ErrorKind, ViewerError};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) const ELEMENTS_MAX: u64 = 100_000;
pub(super) const DEPTH_MAX: u32 = 128;
const SIZE_DECL_MAX: f64 = 1_048_576.0;
const ENTITY_VALUE_MAX: usize = 256;
const ENTITIES_MAX: usize = 32;
const ENTITY_REFS_MAX: usize = 1000;
const DOCTYPE_MAX: usize = 16 * 1024;
const WEIGHT_MAX: u64 = 1_000_000;
/// 참조 사슬 깊이 상한(정상 문서는 한 자리 수).
const CHAIN_MAX: u32 = 32;
/// 참조 간선(속성·`<style>`에서 나온 것) 총수 상한.
const REFS_MAX: usize = 200_000;
const FILTER_PRIMS_MAX: u64 = 512;
const FILTERED_MAX: u64 = 512;
const BLUR_MAX: f64 = 256.0;
const MORPH_MAX: f64 = 64.0;
const OCTAVES_MAX: f64 = 8.0;
const STYLE_MAX: usize = 256 * 1024;
/// 크기를 정하지 못하면 usvg와 같이 100x100.
const DEFAULT_SIDE: f64 = 100.0;

/// 훑기 결과.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SvgScan {
    /// 고유 크기(CSS 픽셀, 반올림 전).
    pub(super) width: f64,
    pub(super) height: f64,
    /// `<text>`가 있다(시스템 글꼴 목록이 필요하다).
    pub(super) has_text: bool,
    /// 동시에 살 수 있는 캔버스 크기 레이어 수의 어림(레이어 중첩 + 참조 사슬). 머리만 본 훑기는 0.
    pub(super) layers: u32,
}

fn corrupt(why: &str) -> ViewerError {
    err(ErrorKind::Corrupt, why.to_owned())
}

/// 입력 전체(`whole`) 또는 머리를 훑는다. `text`는 UTF-8 문서(BOM 없음).
pub(super) fn scan(text: &str, whole: bool) -> Result<SvgScan, ViewerError> {
    let mut reader = Reader::from_str(text);
    let mut st = State::default();
    let mut root: Option<SvgScan> = None;
    loop {
        match reader.read_event() {
            Ok(Event::DocType(d)) => doctype_ok(&d)?,
            Ok(Event::Start(e)) => {
                root = Some(st.open(&e, root)?);
                if !whole {
                    break;
                }
            }
            Ok(Event::Empty(e)) => {
                root = Some(st.open(&e, root)?);
                st.close();
                if !whole {
                    break;
                }
            }
            Ok(Event::End(_)) => st.close(),
            Ok(Event::Text(t)) => st.text(t.as_ref())?,
            Ok(Event::CData(t)) => st.text(t.as_ref())?,
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => return Err(corrupt("SVG XML is not well-formed")),
        }
    }
    let mut scan = root.ok_or_else(|| corrupt("SVG root element not found"))?;
    scan.has_text = st.has_text;
    if whole {
        refs_ok(text.as_bytes())?;
        st.expansion_ok()?;
        scan.layers = st.limits_ok()?;
    }
    Ok(scan)
}

/// 열린 요소 하나.
struct Frame {
    id: Option<String>,
    /// 지금까지 센 부분 트리 요소 수.
    count: u64,
    /// 이 `id`를 처음 연 요소다(usvg의 `id_map`은 문서 순서 첫 요소).
    first: bool,
    layer: bool,
    style: bool,
}

/// 훑는 중의 상태: 요소·깊이 수, `id` 부분 트리 크기, `use` 연결, 참조 그래프, 필터·CSS 개수.
#[derive(Default)]
struct State {
    elements: u64,
    stack: Vec<Frame>,
    has_text: bool,
    sizes: HashMap<String, u64>,
    seen: HashSet<String>,
    /// 출발 `id`(자기 `id`를 처음 가진 요소는 그 `id`, 아니면 가장 가까운 `id` 조상, 없으면 빈 문자열 = 최상위) → 그 `use` 대상들. 정렬된 맵이라 순환 문서의 판정이 실행마다 같다.
    uses: BTreeMap<String, Vec<String>>,
    use_total: u64,
    /// 같은 키 → (대상 `id`, 무게). 참조(`url(#id)`·`href`)는 무게 1, `id` 요소의 구조상 자식은 무게 0.
    adj: BTreeMap<String, Vec<(String, u32)>>,
    ref_total: usize,
    layer_depth: u32,
    layer_max: u32,
    filter_prims: u64,
    filtered: u64,
    style_bytes: usize,
    style_rules: u64,
}

impl State {
    fn open(&mut self, e: &BytesStart<'_>, root: Option<SvgScan>) -> Result<SvgScan, ViewerError> {
        self.elements += 1;
        if self.elements > ELEMENTS_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG has too many elements"));
        }
        if self.stack.len() >= usize::try_from(DEPTH_MAX).unwrap_or(usize::MAX) {
            return Err(err(ErrorKind::TooLarge, "SVG nesting is too deep"));
        }
        let name = e.local_name();
        let name = name.as_ref();
        let attrs = Attrs::of(e);
        if root.is_none() && name != b"svg" {
            return Err(err(ErrorKind::UnsupportedFormat, "not an SVG document"));
        }
        self.has_text |= name == b"text";
        self.filter_checks(name, &attrs)?;
        let ancestor = self.container();
        let first = attrs
            .id
            .as_ref()
            .is_some_and(|id| self.seen.insert(id.clone()));
        // 첫 `id` 요소의 참조는 그 요소에서 출발하는 간선이다(중복 `id`는 usvg가 첫 요소만 쓰므로 조상에 붙인다).
        let owner = match (&attrs.id, first) {
            (Some(id), true) => id.clone(),
            _ => ancestor.clone(),
        };
        for to in &attrs.refs {
            self.add_ref(&owner, to.clone())?;
        }
        if name == b"use" {
            self.add_use(&owner, attrs.href());
        }
        if let (true, Some(id)) = (first, &attrs.id) {
            self.adj.entry(ancestor).or_default().push((id.clone(), 0));
        }
        if attrs.layer {
            self.layer_depth += 1;
            self.layer_max = self.layer_max.max(self.layer_depth);
        }
        self.stack.push(Frame {
            id: attrs.id.clone(),
            count: 1,
            first,
            layer: attrs.layer,
            style: name == b"style",
        });
        match root {
            Some(r) => Ok(r),
            None => root_size(&attrs.width, &attrs.height, &attrs.view_box),
        }
    }

    /// 요소를 닫는다: 부분 트리 크기를 부모에 더하고, `id`가 있으면 기록한다(문서 순서 첫 요소가 이긴다).
    fn close(&mut self) {
        let Some(f) = self.stack.pop() else {
            return;
        };
        if f.layer {
            self.layer_depth = self.layer_depth.saturating_sub(1);
        }
        if let Some(parent) = self.stack.last_mut() {
            parent.count = parent.count.saturating_add(f.count);
        }
        if let (true, Some(id)) = (f.first, f.id) {
            self.sizes.insert(id, f.count);
        }
    }

    /// 가장 가까운 `id` 조상(없으면 빈 문자열).
    fn container(&self) -> String {
        self.stack
            .iter()
            .rev()
            .find_map(|f| f.id.clone())
            .unwrap_or_default()
    }

    fn add_ref(&mut self, from: &str, to: String) -> Result<(), ViewerError> {
        self.ref_total += 1;
        if self.ref_total > REFS_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG has too many references"));
        }
        self.adj.entry(from.to_owned()).or_default().push((to, 1));
        Ok(())
    }

    /// `<style>` 안 글: 바이트·규칙 수를 세고 `url(#id)`를 참조로 모은다.
    fn text(&mut self, raw: &[u8]) -> Result<(), ViewerError> {
        if !self.stack.last().is_some_and(|f| f.style) {
            return Ok(());
        }
        self.style_bytes = self.style_bytes.saturating_add(raw.len());
        if self.style_bytes > STYLE_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG style sheet is too large"));
        }
        self.style_rules += raw.iter().filter(|c| **c == b'{').count() as u64;
        let container = self.container();
        for to in url_ids(&String::from_utf8_lossy(raw)) {
            self.add_ref(&container, to)?;
        }
        Ok(())
    }

    /// 필터 프리미티브·필터를 거는 요소 수와 비용 매개변수(`stdDeviation`·`radius`·`numOctaves`) 상한.
    fn filter_checks(&mut self, name: &[u8], a: &Attrs) -> Result<(), ViewerError> {
        if name.starts_with(b"fe") {
            self.filter_prims += 1;
        }
        if a.filtered {
            self.filtered += 1;
        }
        let too = |what: &str| err(ErrorKind::TooLarge, format!("SVG {what} is too large"));
        if self.filter_prims > FILTER_PRIMS_MAX || self.filtered > FILTERED_MAX {
            return Err(too("filter count"));
        }
        if a.std_dev > BLUR_MAX {
            return Err(too("blur radius"));
        }
        if a.radius > MORPH_MAX {
            return Err(too("morphology radius"));
        }
        if a.octaves > OCTAVES_MAX {
            return Err(too("turbulence octaves"));
        }
        Ok(())
    }

    fn add_use(&mut self, container: &str, href: Option<String>) {
        let Some(target) = href.and_then(|h| h.strip_prefix('#').map(str::to_owned)) else {
            return;
        };
        self.use_total += 1;
        if self.use_total <= ELEMENTS_MAX {
            self.uses
                .entry(container.to_owned())
                .or_default()
                .push(target);
        }
    }

    /// 펼친 뒤 요소 수 합계(`use`마다 대상 부분 트리와 그 안의 `use` 펼침을 더한다)가 `WEIGHT_MAX` 이하인가.
    fn expansion_ok(&self) -> Result<(), ViewerError> {
        let mut memo: HashMap<&str, Option<u64>> = HashMap::new();
        let mut total = self.elements;
        for target in self.uses.values().flatten() {
            total = total.saturating_add(self.expanded(target, &mut memo, 0)?);
            if total > WEIGHT_MAX {
                return Err(err(ErrorKind::TooLarge, "SVG <use> expansion is too large"));
            }
        }
        Ok(())
    }

    /// `id` 요소를 한 번 펼친 크기. 재귀 중에 다시 만나면 순환이다.
    fn expanded<'a>(
        &'a self,
        id: &'a str,
        memo: &mut HashMap<&'a str, Option<u64>>,
        depth: u32,
    ) -> Result<u64, ViewerError> {
        match memo.get(id) {
            Some(Some(v)) => return Ok(*v),
            Some(None) => return Err(corrupt("SVG <use> reference cycle")),
            None => {}
        }
        if depth > 2 * DEPTH_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG <use> chain is too deep"));
        }
        memo.insert(id, None);
        let own = self.sizes.get(id).copied().unwrap_or(0);
        let sum = own.saturating_add(self.extra(id, memo, depth + 1)?);
        memo.insert(id, Some(sum));
        Ok(sum)
    }

    /// `id` 부분 트리 안(자식 `id` 요소 포함)의 `use`가 더하는 펼침 크기.
    fn extra<'a>(
        &'a self,
        id: &'a str,
        memo: &mut HashMap<&'a str, Option<u64>>,
        depth: u32,
    ) -> Result<u64, ViewerError> {
        if depth > 2 * DEPTH_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG <use> chain is too deep"));
        }
        let mut sum = 0u64;
        for t in self.uses.get(id).into_iter().flatten() {
            sum = sum.saturating_add(self.expanded(t, memo, depth + 1)?);
        }
        for (child, _) in self.adj.get(id).into_iter().flatten().filter(|e| e.1 == 0) {
            sum = sum.saturating_add(self.extra(child, memo, depth + 1)?);
        }
        if sum > WEIGHT_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG <use> expansion is too large"));
        }
        Ok(sum)
    }

    /// 끝 검사: CSS 이차 시간, 참조 사슬 깊이·펼친 참조 수. 돌려주는 값은 레이어 수 어림(중첩 + 사슬).
    fn limits_ok(&self) -> Result<u32, ViewerError> {
        if self.style_rules.saturating_mul(self.elements) > WEIGHT_MAX {
            return Err(err(
                ErrorKind::TooLarge,
                "SVG style rules times elements is too large",
            ));
        }
        let (chain, expansions) = self.reference_graph();
        if chain > CHAIN_MAX {
            return Err(err(ErrorKind::TooLarge, "SVG reference chain is too deep"));
        }
        if expansions > WEIGHT_MAX {
            return Err(err(
                ErrorKind::TooLarge,
                "SVG reference expansion is too large",
            ));
        }
        Ok(self.layer_max.saturating_add(chain))
    }

    /// 참조 그래프의 (최장 사슬 무게, 펼친 참조 수). 반복 깊이 우선·메모. 순환은 되돌아오는 간선을 무시한다(usvg도 순환 참조를 끊는다).
    fn reference_graph(&self) -> (u32, u64) {
        // 끝낸 노드 → (사슬, 펼친 수)
        let mut done: HashMap<&str, (u32, u64)> = HashMap::new();
        let mut on_path: HashSet<&str> = HashSet::new();
        let (mut longest, mut worst) = (0u32, 0u64);
        for start in self.adj.keys().map(String::as_str) {
            if done.contains_key(start) {
                continue;
            }
            // (노드, 다음 간선 위치, 지금까지의 (사슬, 펼친 수))
            let mut path: Vec<(&str, usize, (u32, u64))> = vec![(start, 0, (0, 0))];
            on_path.insert(start);
            while let Some(&(node, next, _)) = path.last() {
                let edges = self.adj.get(node).map_or(&[][..], Vec::as_slice);
                if let Some((to, w)) = edges.get(next) {
                    let to = to.as_str();
                    if let Some(top) = path.last_mut() {
                        top.1 += 1;
                    }
                    let gain = |top: &mut (u32, u64), (c, n): (u32, u64)| {
                        top.0 = top.0.max(c.saturating_add(*w));
                        top.1 = top.1.saturating_add(n).saturating_add(u64::from(*w));
                    };
                    if let Some(&d) = done.get(to) {
                        if let Some(top) = path.last_mut() {
                            gain(&mut top.2, d);
                        }
                    } else if on_path.contains(to) {
                        // 순환: 무시
                    } else if self.adj.contains_key(to) {
                        on_path.insert(to);
                        path.push((to, 0, (0, 0)));
                    } else if let Some(top) = path.last_mut() {
                        gain(&mut top.2, (0, 0));
                    }
                } else {
                    let Some((node, _, total)) = path.pop() else {
                        break;
                    };
                    on_path.remove(node);
                    done.insert(node, total);
                    longest = longest.max(total.0);
                    worst = worst.max(total.1);
                    if let Some(parent) = path.last_mut() {
                        let w = self
                            .adj
                            .get(parent.0)
                            .and_then(|e| e.get(parent.1.saturating_sub(1)))
                            .map_or(0, |e| e.1);
                        parent.2.0 = parent.2.0.max(total.0.saturating_add(w));
                        parent.2.1 = parent
                            .2
                            .1
                            .saturating_add(total.1)
                            .saturating_add(u64::from(w));
                    }
                }
            }
        }
        (longest, worst)
    }
}

/// 한 요소에서 쓰는 속성만.
#[derive(Default)]
struct Attrs {
    id: Option<String>,
    /// 접두사 없는 `href`와 `xlink:href`(usvg는 접두사 없는 쪽을 순서와 무관하게 우선한다).
    href_plain: Option<String>,
    href_xlink: Option<String>,
    width: Option<String>,
    height: Option<String>,
    view_box: Option<String>,
    /// 모든 속성의 `url(#id)`와 `href="#id"`가 가리키는 `id`.
    refs: Vec<String>,
    /// 오프스크린 레이어를 만든다(`opacity`≠1·`mask`·`filter`·`clip-path`·`mix-blend-mode`·`isolation`, `style` 속성 안의 같은 속성 포함).
    layer: bool,
    /// `filter` 속성이 있다.
    filtered: bool,
    std_dev: f64,
    radius: f64,
    octaves: f64,
}

impl Attrs {
    fn of(e: &BytesStart<'_>) -> Self {
        let mut a = Self::default();
        for attr in e.attributes().flatten() {
            let Ok(value) = std::str::from_utf8(&attr.value) else {
                continue;
            };
            let key = attr.key.as_ref();
            let local = attr.key.local_name();
            // 첫 값이 이긴다.
            let slot = match (local.as_ref(), key) {
                (b"id", _) => Some(&mut a.id),
                (b"href", b"href") => Some(&mut a.href_plain),
                (b"href", _) => Some(&mut a.href_xlink),
                (b"width", _) => Some(&mut a.width),
                (b"height", _) => Some(&mut a.height),
                (b"viewBox", _) => Some(&mut a.view_box),
                _ => None,
            };
            if let Some(slot) = slot {
                slot.get_or_insert_with(|| value.to_owned());
            }
            if local.as_ref() == b"href" {
                if let Some(id) = value.trim().strip_prefix('#') {
                    a.refs.push(id.trim().to_owned());
                }
            } else {
                a.refs.extend(url_ids(value));
            }
            a.note(local.as_ref(), value);
        }
        a.id = a.id.take().filter(|s| !s.is_empty());
        a
    }

    /// 레이어·필터·비용 속성을 본다.
    fn note(&mut self, name: &[u8], v: &str) {
        let v = v.trim();
        match name {
            b"opacity" => self.layer |= v.parse::<f64>() != Ok(1.0),
            b"mask" | b"clip-path" => self.layer |= v != "none",
            b"filter" => {
                self.filtered |= v != "none";
                self.layer |= v != "none";
            }
            b"mix-blend-mode" => self.layer |= v != "normal",
            b"isolation" => self.layer |= v == "isolate",
            b"stdDeviation" => self.std_dev = self.std_dev.max(max_number(v)),
            b"radius" => self.radius = self.radius.max(max_number(v)),
            b"numOctaves" => self.octaves = self.octaves.max(max_number(v)),
            b"style" => {
                for decl in v.split(';') {
                    // `style` 키는 되부르지 않는다: `style:style:…`가 입력 길이만큼 재귀해 스택이 넘친다.
                    if let Some((k, val)) =
                        decl.split_once(':').filter(|(k, _)| k.trim() != "style")
                    {
                        self.note(k.trim().as_bytes(), val);
                    }
                }
            }
            _ => {}
        }
    }

    /// `use`가 가리키는 값(앞뒤 공백은 usvg처럼 자른다).
    fn href(&self) -> Option<String> {
        self.href_plain
            .as_ref()
            .or(self.href_xlink.as_ref())
            .map(|h| h.trim().to_owned())
    }
}

/// 공백·쉼표로 나눈 숫자 중 가장 큰 값(숫자가 아니면 0, 비유한이면 무한대로 보아 상한에 걸린다).
fn max_number(v: &str) -> f64 {
    v.split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|s| s.parse::<f64>().ok())
        .map(|n| if n.is_nan() { f64::INFINITY } else { n.abs() })
        .fold(0.0, f64::max)
}

/// 글 안의 `url(#id)`들의 `id`.
fn url_ids(s: &str) -> Vec<String> {
    s.match_indices("url(")
        .filter_map(|(i, _)| {
            let rest = s
                .get(i + 4..)?
                .trim_start_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'');
            let rest = rest.strip_prefix('#')?;
            let end = rest
                .find(|c: char| c == ')' || c == '"' || c == '\'' || c.is_whitespace())
                .unwrap_or(rest.len());
            Some(rest.get(..end)?.to_owned())
        })
        .collect()
}

/// 루트의 크기: `width`·`height`(단위 있는 길이) 또는 `viewBox`. 선언이 있으면 유한·양수·상한 이하여야 한다.
fn root_size(
    width: &Option<String>,
    height: &Option<String>,
    view_box: &Option<String>,
) -> Result<SvgScan, ViewerError> {
    let vb = view_box.as_deref().map(parse_view_box).transpose()?;
    let w = width.as_deref().map(length).transpose()?.flatten();
    let h = height.as_deref().map(length).transpose()?.flatten();
    let (w, h) = match (w, h, vb) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some((vw, vh))) => (w, w * vh / vw),
        (None, Some(h), Some((vw, vh))) => (h * vw / vh, h),
        (None, None, Some(v)) => v,
        (Some(w), None, None) => (w, DEFAULT_SIDE),
        (None, Some(h), None) => (DEFAULT_SIDE, h),
        (None, None, None) => (DEFAULT_SIDE, DEFAULT_SIDE),
    };
    let ok = |v: f64| v.is_finite() && v > 0.0 && v <= SIZE_DECL_MAX;
    if !ok(w) || !ok(h) {
        return Err(corrupt("SVG size is out of range"));
    }
    Ok(SvgScan {
        width: w,
        height: h,
        has_text: false,
        layers: 0,
    })
}

fn parse_view_box(v: &str) -> Result<(f64, f64), ViewerError> {
    let nums: Vec<f64> = v
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().unwrap_or(f64::NAN))
        .collect();
    match nums.as_slice() {
        [_, _, w, h]
            if [*w, *h]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0 && *v <= SIZE_DECL_MAX) =>
        {
            Ok((*w, *h))
        }
        _ => Err(corrupt("SVG viewBox is invalid")),
    }
}

/// 길이 속성 → CSS 픽셀. 백분율은 `None`(크기를 정하지 못한다). 숫자가 아니거나 모르는 단위는 오류.
fn length(v: &str) -> Result<Option<f64>, ViewerError> {
    let v = v.trim();
    if v.ends_with('%') {
        return Ok(None);
    }
    // 단위의 시작: 지수 `e`·`E`(뒤에 숫자·부호)는 숫자의 일부, `em`·`ex`의 `e`는 단위의 일부.
    let exponent = |i: usize| {
        v.get(i + 1..)
            .and_then(|r| r.chars().next())
            .is_some_and(|n| n.is_ascii_digit() || n == '+' || n == '-')
    };
    let split = v
        .char_indices()
        .find(|&(i, c)| c.is_ascii_alphabetic() && !(matches!(c, 'e' | 'E') && exponent(i)))
        .map_or(v.len(), |(i, _)| i);
    let (num, unit) = v.split_at(split);
    let n: f64 = num
        .trim()
        .parse()
        .map_err(|_| corrupt("SVG length is not a number"))?;
    let scale = match unit.trim() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "mm" => 96.0 / 25.4,
        "cm" => 96.0 / 2.54,
        "in" => 96.0,
        "em" => 16.0,
        "ex" => 8.0,
        _ => return Err(corrupt("SVG length unit is unknown")),
    };
    Ok(Some(n * scale))
}

/// DOCTYPE 안 엔티티 선언 검사(위 규칙). 엔티티가 없으면 통과한다.
fn doctype_ok(d: &quick_xml::events::BytesText<'_>) -> Result<(), ViewerError> {
    let raw: &[u8] = d.as_ref();
    if raw.len() > DOCTYPE_MAX {
        return Err(err(ErrorKind::TooLarge, "SVG DOCTYPE is too large"));
    }
    let text = String::from_utf8_lossy(raw);
    let mut count = 0usize;
    for decl in text.split("<!ENTITY").skip(1) {
        count += 1;
        let upper = decl.to_ascii_uppercase();
        if count > ENTITIES_MAX || upper.contains("SYSTEM") || upper.contains("PUBLIC") {
            return Err(corrupt("SVG entity declaration is not allowed"));
        }
        let value = decl
            .find(['"', '\''])
            .and_then(|i| {
                let quote = decl.get(i..i + 1)?;
                let rest = decl.get(i + 1..)?;
                rest.find(quote).and_then(|j| rest.get(..j))
            })
            .unwrap_or_default();
        if value.len() > ENTITY_VALUE_MAX || value.contains('&') {
            return Err(corrupt("SVG entity value is too long or nested"));
        }
    }
    Ok(())
}

/// 일반 엔티티 참조의 총수를 센다(미리 정의된 다섯 개와 `&#`은 팽창이 없어 건너뛴다).
fn refs_ok(b: &[u8]) -> Result<(), ViewerError> {
    let mut count = 0usize;
    for (i, _) in b.iter().enumerate().filter(|(_, c)| **c == b'&') {
        let rest = b.get(i + 1..).unwrap_or_default();
        let plain = [&b"amp;"[..], b"lt;", b"gt;", b"quot;", b"apos;", b"#"]
            .iter()
            .any(|p| rest.starts_with(p));
        if !plain {
            count += 1;
            if count > ENTITY_REFS_MAX {
                return Err(err(
                    ErrorKind::TooLarge,
                    "SVG has too many entity references",
                ));
            }
        }
    }
    Ok(())
}
