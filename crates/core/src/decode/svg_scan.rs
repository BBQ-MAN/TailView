//! SVG 선검사 1단계(M9c·D-120·D-177). `usvg`(roxmltree)가 문서를 읽기 **전에** `quick-xml`로 한 번 훑어 **파싱 비용**에 상한을 건다. 훑기는 사건 단위라 메모리가
//! 입력 크기를 넘지 않고 문서 트리를 만들지 않는다. **렌더 비용**(필터·패턴·레이어 크기)은 여기서 글자로 짐작하지 않는다: 파서가 푼 트리를 `svg_tree.rs`가 잰다(2단계).
//! - 이 훑기가 보는 값은 파서(roxmltree)가 보는 값과 같아야 한다(D-177): 속성 값은 `normalized_value`로(미리 정의된 엔티티·문자 참조 `&#56;`·공백 정규화), `<style>` 글은
//!   `Text`·`CData`·`GeneralRef`를 이어 붙여 푼 뒤에만 본다. DOCTYPE 엔티티는 값이 짧고(≤ `ENTITY_VALUE_MAX`) `&`·`<`를 품지 않아야 하며(재귀 팽창·엔티티가 만드는 요소 불가)
//!   `SYSTEM`·`PUBLIC`은 거부하고, **`xmlns*` 속성 밖의 속성 값과 `<style>` 안에서는 사용자 정의 엔티티 참조를 거부한다**(`xmlns="&ns_svg;"`만 허용: Illustrator식 문서).
//! - 요소 수 ≤ `ELEMENTS_MAX`, 중첩 깊이 ≤ `DEPTH_MAX`(usvg의 `max_depth`도 같은 값), 루트는 `svg`.
//! - 크기 선언(`width`·`height`·`viewBox`)은 유한하고 0보다 크며 `SIZE_DECL_MAX` 이하여야 한다(NaN·음수·0·거대 거부). 계산은 f64.
//! - 일반 엔티티 참조(`&이름;`, 미리 정의된 `&amp;` 등과 숫자 참조는 제외)는 문서 전체에서 `ENTITY_REFS_MAX`번까지: 팽창량 ≤ 256 B × 1000.
//! - `<use>` 팽창: 요소의 `id`별 부분 트리 크기를 모아 `use` 연결 그래프로 "펼친 뒤 요소 수"를 계산한다(메모, 순환은 거부). `WEIGHT_MAX` 초과 거부.
//! - 참조 그래프(D-158): 모든 속성·`<style>`의 `url(#id)`와 `href="#id"`를 "가장 가까운 `id` 조상 → 대상" 간선으로 모으고(구조 간선은 무게 0), 반복(비재귀) 깊이 우선으로
//!   사슬 깊이 ≤ `CHAIN_MAX`(usvg·resvg는 참조마다 재귀해 사슬이 길면 스택이 넘친다)와 펼친 참조 수 ≤ `WEIGHT_MAX`(분기하는 사슬의 지수 시간)를 잰다.
//! - 파싱 시간·메모리(D-175·D-177): `style` 속성·`<style>` 규칙 하나의 선언 ≤ `STYLE_DECLS_MAX`(usvg 파싱이 이차 시간), 문서 전체 `style` 속성 바이트 ≤
//!   `STYLE_ATTR_TOTAL_MAX`, `<style>` ≤ `STYLE_MAX` 바이트·(규칙 수 × 요소 수) ≤ `WEIGHT_MAX`(usvg의 CSS 맞춤은 이차 시간), 괄호 `(` 수(속성 값 하나 ≤ `PARENS_VALUE_MAX`,
//!   문서 ≤ `PARENS_TOTAL_MAX`: `filter` 값의 함수 하나가 파서에서 프리미티브 하나가 되므로 이것이 파싱 메모리의 상한이다).
//! - 머리만 읽은 입력(`!whole`)은 루트 시작 태그에서 멈춘다(크기만 필요한 `probe`).

use super::err;
use crate::error::{ErrorKind, ViewerError};
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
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
/// `style` 속성·`<style>` 규칙 하나의 선언 수 상한(usvg 파싱이 선언 수에 이차 시간).
const STYLE_DECLS_MAX: u64 = 256;
/// 문서 전체 `style` 속성 바이트 상한(요소당 상한이 있어 선형이다: Inkscape식 요소마다 `style`을 허용하는 넉넉한 값).
const STYLE_ATTR_TOTAL_MAX: usize = 8 << 20;
const STYLE_MAX: usize = 256 * 1024;
/// 속성 값 하나·문서 전체의 `(` 수(함수 호출 하나가 파서에서 필터 프리미티브·변환 하나가 된다).
const PARENS_VALUE_MAX: usize = 4096;
const PARENS_TOTAL_MAX: usize = 1 << 20;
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
    /// 동시에 살 수 있는 캔버스 크기 레이어 수의 어림과 캔버스 한 장 크기 픽셀 처리 횟수의 어림(`svg_tree::Cost`). 1단계는 0이고 2단계가 채운다.
    pub(super) layers: u32,
    pub(super) work: f64,
    pub(super) work_k2: f64,
}

fn corrupt(why: &str) -> ViewerError {
    err(ErrorKind::Corrupt, why.to_owned())
}

fn too_large(what: &str) -> ViewerError {
    err(ErrorKind::TooLarge, what.to_owned())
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
                st.close()?;
                if !whole {
                    break;
                }
            }
            Ok(Event::End(_)) => st.close()?,
            Ok(Event::Text(t)) => st.text(&String::from_utf8_lossy(t.as_ref()))?,
            Ok(Event::CData(t)) => st.text(&String::from_utf8_lossy(t.as_ref()))?,
            Ok(Event::GeneralRef(r)) => st.reference(&r)?,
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
        st.limits_ok()?;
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
    style: bool,
}

/// 훑는 중의 상태: 요소·깊이 수, `id` 부분 트리 크기, `use` 연결, 참조 그래프, CSS·괄호 개수.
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
    /// 지금 읽는 `<style>`의 풀린 글(끝나면 한 번에 본다).
    css: String,
    style_bytes: usize,
    style_rules: u64,
    style_attr_bytes: usize,
    parens: usize,
}

impl State {
    fn open(&mut self, e: &BytesStart<'_>, root: Option<SvgScan>) -> Result<SvgScan, ViewerError> {
        self.elements += 1;
        if self.elements > ELEMENTS_MAX {
            return Err(too_large("SVG has too many elements"));
        }
        if self.stack.len() >= usize::try_from(DEPTH_MAX).unwrap_or(usize::MAX) {
            return Err(too_large("SVG nesting is too deep"));
        }
        let name = e.local_name();
        let name = name.as_ref();
        let attrs = Attrs::of(e)?;
        if root.is_none() && name != b"svg" {
            return Err(err(ErrorKind::UnsupportedFormat, "not an SVG document"));
        }
        self.has_text |= name == b"text";
        self.style_attr_bytes = self.style_attr_bytes.saturating_add(attrs.style_bytes);
        self.parens = self.parens.saturating_add(attrs.parens);
        if attrs.style_decls > STYLE_DECLS_MAX
            || self.style_attr_bytes > STYLE_ATTR_TOTAL_MAX
            || attrs.parens > PARENS_VALUE_MAX
            || self.parens > PARENS_TOTAL_MAX
        {
            return Err(too_large("SVG attribute values are too large"));
        }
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
        self.stack.push(Frame {
            id: attrs.id.clone(),
            count: 1,
            first,
            style: name == b"style",
        });
        match root {
            Some(r) => Ok(r),
            None => root_size(&attrs.width, &attrs.height, &attrs.view_box),
        }
    }

    /// 요소를 닫는다: 부분 트리 크기를 부모에 더하고, `id`가 있으면 기록한다(문서 순서 첫 요소가 이긴다). `<style>`이면 모은 글을 본다.
    fn close(&mut self) -> Result<(), ViewerError> {
        let Some(f) = self.stack.pop() else {
            return Ok(());
        };
        if let Some(parent) = self.stack.last_mut() {
            parent.count = parent.count.saturating_add(f.count);
        }
        if f.style {
            self.css_done()?;
        }
        if let (true, Some(id)) = (f.first, f.id) {
            self.sizes.insert(id, f.count);
        }
        Ok(())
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
            return Err(too_large("SVG has too many references"));
        }
        self.adj.entry(from.to_owned()).or_default().push((to, 1));
        Ok(())
    }

    /// `<style>` 안 글(풀린 것)을 모은다.
    fn text(&mut self, s: &str) -> Result<(), ViewerError> {
        if !self.stack.last().is_some_and(|f| f.style) {
            return Ok(());
        }
        self.style_bytes = self.style_bytes.saturating_add(s.len());
        if self.style_bytes > STYLE_MAX {
            return Err(too_large("SVG style sheet is too large"));
        }
        self.css.push_str(s);
        Ok(())
    }

    /// `<style>` 안의 엔티티·문자 참조: 문자 참조와 미리 정의된 다섯 개는 풀어서 모으고 사용자 정의 엔티티는 거부한다.
    fn reference(&mut self, r: &BytesRef<'_>) -> Result<(), ViewerError> {
        if !self.stack.last().is_some_and(|f| f.style) {
            return Ok(());
        }
        let ch = match r.resolve_char_ref() {
            Ok(Some(c)) => c,
            Ok(None) => match &**r {
                b"amp" => '&',
                b"lt" => '<',
                b"gt" => '>',
                b"quot" => '"',
                b"apos" => '\'',
                _ => return Err(corrupt("SVG style sheet uses an entity")),
            },
            Err(_) => {
                return Err(corrupt(
                    "SVG style sheet has an invalid character reference",
                ));
            }
        };
        self.text(ch.encode_utf8(&mut [0u8; 4]))
    }

    /// `<style>` 한 개가 끝났다: 규칙 수·규칙마다 선언 수·괄호·`url(#id)` 참조.
    fn css_done(&mut self) -> Result<(), ViewerError> {
        let css = std::mem::take(&mut self.css);
        self.style_rules += css.matches('{').count() as u64;
        // 규칙 하나의 선언 수: `}`로 끊은 조각마다 `;` 수 + 1(조각 하나가 선언 수의 상한을 넘지 않는다).
        if css
            .split('}')
            .any(|rule| rule.matches(';').count() as u64 + 1 > STYLE_DECLS_MAX)
        {
            return Err(too_large("SVG style rule has too many declarations"));
        }
        self.parens = self.parens.saturating_add(css.matches('(').count());
        if self.parens > PARENS_TOTAL_MAX {
            return Err(too_large("SVG attribute values are too large"));
        }
        let container = self.container();
        for to in url_ids(&css) {
            self.add_ref(&container, to)?;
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

    /// 끝 검사: CSS 이차 시간, 참조 사슬 깊이·펼친 참조 수.
    fn limits_ok(&self) -> Result<(), ViewerError> {
        if self.style_rules.saturating_mul(self.elements) > WEIGHT_MAX {
            return Err(too_large("SVG style rules times elements is too large"));
        }
        let (chain, expansions) = self.reference_graph();
        if chain > CHAIN_MAX {
            return Err(too_large("SVG reference chain is too deep"));
        }
        if expansions > WEIGHT_MAX {
            return Err(too_large("SVG reference expansion is too large"));
        }
        Ok(())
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

/// 한 요소에서 쓰는 속성만(값은 파서가 보는 것: 엔티티·문자 참조를 푼 뒤).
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
    /// `style` 속성의 선언 수·바이트, 모든 속성 값의 `(` 수 가운데 가장 큰 값.
    style_decls: u64,
    style_bytes: usize,
    parens: usize,
}

impl Attrs {
    fn of(e: &BytesStart<'_>) -> Result<Self, ViewerError> {
        let mut a = Self::default();
        for attr in e.attributes().flatten() {
            let key = attr.key.as_ref();
            // 네임스페이스 선언은 쓰지 않는다(`xmlns="&ns_svg;"` 같은 DOCTYPE 엔티티를 허용하는 유일한 자리).
            if key.starts_with(b"xmlns") {
                continue;
            }
            // 파서와 같은 값: 미리 정의된 엔티티·문자 참조를 풀고 줄바꿈·탭을 공백으로. 사용자 정의 엔티티·잘못된 참조는 거부한다.
            let Ok(value) = attr.normalized_value(XmlVersion::Implicit1_0) else {
                return Err(corrupt(
                    "SVG attribute has an unknown entity or character reference",
                ));
            };
            let value: &str = &value;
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
            a.parens = a.parens.max(value.matches('(').count());
            if local.as_ref() == b"style" {
                a.style_bytes = a.style_bytes.saturating_add(value.len());
                a.style_decls += value.matches(';').count() as u64 + 1;
            }
        }
        a.id = a.id.take().filter(|s| !s.is_empty());
        Ok(a)
    }

    /// `use`가 가리키는 값(앞뒤 공백은 usvg처럼 자른다).
    fn href(&self) -> Option<String> {
        self.href_plain
            .as_ref()
            .or(self.href_xlink.as_ref())
            .map(|h| h.trim().to_owned())
    }
}

/// 글 안의 `url(#id)`들의 `id`(`url(`은 대소문자를 가리지 않고 찾는다: 모자라게 세는 쪽으로 틀리지 않는다).
fn url_ids(s: &str) -> Vec<String> {
    let lower = s.to_ascii_lowercase();
    lower
        .match_indices("url(")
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
        work: 0.0,
        work_k2: 0.0,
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
        // `<`: 엔티티가 요소를 만들면 선검사가 못 본다.
        if value.len() > ENTITY_VALUE_MAX || value.contains(['&', '<']) {
            return Err(corrupt(
                "SVG entity value is too long, nested or has markup",
            ));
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
