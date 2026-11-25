//! AI 생성 이미지의 프롬프트(#J4). PNG 텍스트 청크(`parameters` = Stable Diffusion WebUI 형식, `prompt` = ComfyUI JSON,
//! `Comment` = NovelAI JSON)와 JPEG/WebP의 EXIF UserComment(WebUI 형식)를 구분해 필드로 나눈다. 모르는 형식은 `None`이고
//! 호출자는 원문 텍스트 청크를 그대로 보인다. ComfyUI는 최선 노력이다(그래프 해석 실패 시 `None`). JSON은 대신 `json.rs`의 작은 읽기(깊이 64·노드 20만 상한)로, 입력은 이미 1 MiB 이하다.

use super::MetaClock;
use super::json::{self, Json};
use super::png::TextChunk;
use super::text::{sanitize_block, sanitize_line, truncate_chars};
use std::collections::HashMap;
use std::time::Duration;

const MAX_SETTINGS: usize = 64;
const SETTING_CHARS: usize = 512;
/// ComfyUI에서 긍정·부정 글을 찾아 보는 KSampler 수(풀린 JSON 크기에 비례하는 반복을 막는다).
const MAX_SAMPLER_TRIES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    /// Stable Diffusion WebUI(AUTOMATIC1111 계열) `parameters`.
    StableDiffusionWebUi,
    ComfyUi,
    NovelAi,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiPrompt {
    pub kind: PromptKind,
    pub positive: String,
    pub negative: String,
    /// `Steps`·`Sampler`·`CFG scale`·`Seed`·`Size`·`Model` 같은 이름-값 쌍(원문 순서).
    pub settings: Vec<(String, String)>,
}

impl AiPrompt {
    pub fn approx_bytes(&self) -> usize {
        self.positive.len()
            + self.negative.len()
            + self
                .settings
                .iter()
                .map(|(k, v)| k.len() + v.len() + 16)
                .sum::<usize>()
    }
}

/// 텍스트 청크·UserComment에서 프롬프트를 찾는다. 순서: WebUI `parameters` → ComfyUI `prompt` → NovelAI `Comment` → UserComment.
pub fn ai_prompt(texts: &[TextChunk], user_comment: Option<&str>) -> Option<AiPrompt> {
    ai_prompt_with(
        texts,
        user_comment,
        &MetaClock::new(Duration::from_millis(500)),
    )
}

/// `ai_prompt`에 시계를 넘긴다. 시간이 다 되면 그때까지 읽은 설정만 담는다.
pub fn ai_prompt_with(
    texts: &[TextChunk],
    user_comment: Option<&str>,
    clock: &MetaClock,
) -> Option<AiPrompt> {
    let by_key = |k: &str| texts.iter().find(|t| t.keyword == k);
    if let Some(t) = by_key("parameters") {
        return Some(parse_webui_with(&t.text, clock));
    }
    if let Some(p) = by_key("prompt").and_then(|t| parse_comfy(&t.text, clock)) {
        return Some(p);
    }
    if let Some(p) = by_key("Comment").and_then(|t| parse_novelai(&t.text)) {
        return Some(p);
    }
    user_comment
        .filter(|c| looks_like_webui(c))
        .map(|c| parse_webui_with(c, clock))
}

fn looks_like_webui(s: &str) -> bool {
    s.contains("\nSteps: ") || s.starts_with("Steps: ") || s.contains("Negative prompt: ")
}

/// WebUI 형식: `<긍정>\nNegative prompt: <부정>\nSteps: 20, Sampler: Euler a, …`.
pub fn parse_webui(text: &str) -> AiPrompt {
    parse_webui_with(text, &MetaClock::new(Duration::from_millis(500)))
}

fn parse_webui_with(text: &str, clock: &MetaClock) -> AiPrompt {
    let lines: Vec<&str> = text.lines().collect();
    // 설정 줄: 마지막 `Steps: `로 시작하는 줄.
    let settings_at = lines.iter().rposition(|l| l.starts_with("Steps: "));
    let head: Vec<&str> = lines
        .iter()
        .take(settings_at.unwrap_or(lines.len()))
        .copied()
        .collect();
    let neg_at = head.iter().position(|l| l.starts_with("Negative prompt:"));
    let positive = head
        .iter()
        .take(neg_at.unwrap_or(head.len()))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let negative = neg_at
        .map(|i| {
            let mut v: Vec<&str> = head.iter().skip(i).copied().collect();
            if let Some(first) = v.first_mut() {
                *first = first
                    .strip_prefix("Negative prompt:")
                    .unwrap_or(first)
                    .trim_start();
            }
            v.join("\n")
        })
        .unwrap_or_default();
    let settings = settings_at
        .and_then(|i| lines.get(i))
        .map(|l| parse_settings_line(l, clock))
        .unwrap_or_default();
    AiPrompt {
        kind: PromptKind::StableDiffusionWebUi,
        positive: sanitize_block(positive.trim()),
        negative: sanitize_block(negative.trim()),
        settings,
    }
}

/// `Steps: 20, Sampler: Euler a, Lora hashes: "a: 1, b: 2", Size: 512x512` → 쌍. 따옴표 값 안의 쉼표는 나누지 않는다.
fn parse_settings_line(line: &str, clock: &MetaClock) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = line.trim();
    while !rest.is_empty() && out.len() < MAX_SETTINGS && !clock.expired() {
        let Some((key, after)) = rest.split_once(": ") else {
            break;
        };
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') {
            match quoted.find('"') {
                Some(end) => (
                    quoted.get(..end).unwrap_or(""),
                    quoted.get(end + 1..).unwrap_or("").trim_start_matches(", "),
                ),
                None => (quoted, ""),
            }
        } else {
            // 다음 `, 키: ` 앞까지.
            let mut cut = after.len();
            let mut from = 0;
            while let Some(i) = after.get(from..).and_then(|s| s.find(", ")) {
                let at = from + i;
                if after.get(at + 2..).is_some_and(starts_with_setting_key) {
                    cut = at;
                    break;
                }
                from = at + 2;
            }
            (
                after.get(..cut).unwrap_or(""),
                after.get(cut..).unwrap_or("").trim_start_matches(", "),
            )
        };
        let key = truncate_chars(&sanitize_line(key.trim()), 64);
        if !key.is_empty() {
            out.push((
                key,
                truncate_chars(&sanitize_line(value.trim()), SETTING_CHARS),
            ));
        }
        rest = next;
    }
    out
}

/// `키: `로 시작하는가. 키는 48바이트 이하이므로 앞 50바이트만 본다(꼬리 전체를 훑으면 `", "`마다 제곱 시간이 된다).
fn starts_with_setting_key(tail: &str) -> bool {
    let window = tail
        .as_bytes()
        .get(..tail.len().min(50))
        .unwrap_or_default();
    window
        .windows(2)
        .position(|w| w == b": ")
        .and_then(|p| tail.get(..p))
        .is_some_and(is_setting_key)
}

fn is_setting_key(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= 48
        && k.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.' | '/'))
}

fn setting(k: &str, v: &Json) -> Option<(String, String)> {
    let v = v.scalar()?;
    Some((
        truncate_chars(&sanitize_line(k), 64),
        truncate_chars(&sanitize_line(&v), SETTING_CHARS),
    ))
}

/// NovelAI `Comment` JSON: `prompt`·`uc`(부정) + 나머지 스칼라는 설정.
fn parse_novelai(text: &str) -> Option<AiPrompt> {
    let v = json::parse(text)?;
    let obj = v.as_object()?;
    let field = |k: &str| obj.iter().find(|(n, _)| n == k).map(|(_, v)| v);
    let positive = field("prompt")?.as_str()?;
    let negative = field("uc").and_then(Json::as_str).unwrap_or("");
    let settings = obj
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "prompt" | "uc"))
        .filter_map(|(k, v)| setting(k, v))
        .take(MAX_SETTINGS)
        .collect();
    Some(AiPrompt {
        kind: PromptKind::NovelAi,
        positive: sanitize_block(positive),
        negative: sanitize_block(negative),
        settings,
    })
}

/// ComfyUI `prompt` JSON(노드 번호 → `{class_type, inputs}`). KSampler의 positive/negative 연결을 따라 CLIPTextEncode의
/// `text`를 고르고, 연결을 못 찾으면 텍스트 노드를 순서대로 긍정·부정으로 둔다. 하나도 못 찾으면 `None`. 노드는 복제하지
/// 않고 참조로만 다루며(시간·메모리가 입력 크기에 비례), 글을 찾아 보는 KSampler는 8개까지, 설정은 첫 KSampler에서만 모은다.
fn parse_comfy(text: &str, clock: &MetaClock) -> Option<AiPrompt> {
    let v = json::parse(text)?;
    let nodes = v.as_object()?;
    let mut by_id: HashMap<&str, &Json> = HashMap::new();
    for (k, n) in nodes {
        by_id.entry(k.as_str()).or_insert(n); // 같은 번호가 겹치면 처음 것(기존 `find`와 같다)
    }
    fn class(n: &Json) -> &str {
        n.get("class_type").and_then(Json::as_str).unwrap_or("")
    }
    fn input<'a>(n: &'a Json, k: &str) -> Option<&'a Json> {
        n.get("inputs").and_then(|i| i.get(k))
    }
    let text_of = |id: &str| -> Option<String> {
        let n = by_id.get(id)?;
        input(n, "text")?.as_str().map(str::to_owned)
    };
    // 연결은 `[노드 번호, 출력 번호]`(번호는 글자 또는 숫자).
    let link = |l: Option<&Json>| -> Option<String> { l?.as_array()?.first()?.scalar() };
    let mut positive = None;
    let mut negative = None;
    let mut settings: Vec<(String, String)> = Vec::new();
    let mut samplers = 0;
    for (_, n) in nodes {
        if clock.expired() {
            break;
        }
        let c = class(n);
        if c.contains("KSampler") && positive.is_none() && samplers < MAX_SAMPLER_TRIES {
            positive = link(input(n, "positive")).and_then(|id| text_of(&id));
            negative = link(input(n, "negative")).and_then(|id| text_of(&id));
            if samplers == 0 {
                for k in [
                    "seed",
                    "noise_seed",
                    "steps",
                    "cfg",
                    "sampler_name",
                    "scheduler",
                    "denoise",
                ] {
                    if let Some(s) = input(n, k).and_then(|v| setting(k, v)) {
                        settings.push(s);
                    }
                }
            }
            samplers += 1;
        } else if c.starts_with("CheckpointLoader") {
            if let Some(s) = input(n, "ckpt_name").and_then(|v| setting("model", v)) {
                settings.push(s);
            }
        } else if c == "EmptyLatentImage" {
            let size = input(n, "width")
                .zip(input(n, "height"))
                .and_then(|(w, h)| Some(format!("{}x{}", w.scalar()?, h.scalar()?)));
            if let Some(size) = size {
                settings.push(("size".into(), truncate_chars(&sanitize_line(&size), 64)));
            }
        }
    }
    if positive.is_none() {
        // 연결을 못 찾았다: 텍스트 노드를 순서대로.
        let mut texts = nodes
            .iter()
            .filter(|(_, n)| class(n).starts_with("CLIPTextEncode"))
            .filter_map(|(_, n)| input(n, "text")?.as_str().map(str::to_owned));
        positive = texts.next();
        negative = negative.or_else(|| texts.next());
    }
    let positive = positive?;
    settings.truncate(MAX_SETTINGS);
    Some(AiPrompt {
        kind: PromptKind::ComfyUi,
        positive: sanitize_block(&positive),
        negative: sanitize_block(&negative.unwrap_or_default()),
        settings,
    })
}
