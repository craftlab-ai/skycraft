//! Model provider adapters used by the Rust brain runtime.
//!
//! The adapters stream SSE text as it arrives and deliberately avoid vendor
//! SDKs. Errors never include response bodies or request URLs, so credentials
//! and provider-echoed secrets cannot leak through diagnostics.

use std::io::{BufRead, BufReader};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};

use reqwest::blocking::{Client as HttpClient, Response};
use reqwest::redirect::Policy;
use serde_json::{Value, json};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(90);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderMessage {
    pub role: String,
    pub content: String,
}

impl ProviderMessage {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}

/// A JPEG/PNG already base64 encoded by the capture layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderImage {
    pub media_type: String,
    pub base64: String,
}

impl ProviderImage {
    pub fn new(media_type: impl Into<String>, base64: impl Into<String>) -> Self {
        Self {
            media_type: media_type.into(),
            base64: base64.into(),
        }
    }
}

/// Credentials and endpoint overrides. Keep this type non-Debug so accidental
/// diagnostics cannot print API keys.
pub struct ProviderSettings {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub timeout: Duration,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        Self {
            api_key: None,
            base_url: None,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSpec {
    pub vendor: String,
    pub model: String,
}

impl ProviderSpec {
    pub fn parse(spec: &str) -> Result<Self, ProviderError> {
        let (vendor, model) = spec
            .trim()
            .split_once(':')
            .ok_or_else(|| ProviderError::InvalidSpec("provider spec must be vendor:model".into()))?;
        let vendor = vendor.trim().to_ascii_lowercase();
        let model = model.trim();
        if vendor.is_empty() || model.is_empty() {
            return Err(ProviderError::InvalidSpec(
                "provider spec needs a vendor and model".into(),
            ));
        }
        let vendor = match vendor.as_str() {
            "claude" => "anthropic",
            "google" => "gemini",
            other => other,
        };
        if !matches!(
            vendor,
            "openai"
                | "anthropic"
                | "gemini"
                | "mistral"
                | "openrouter"
                | "deepseek"
                | "vercel"
                | "openai-compatible"
                | "ollama"
                | "lmstudio"
                | "vllm"
        ) {
            return Err(ProviderError::InvalidSpec(format!(
                "unsupported provider vendor {vendor:?}"
            )));
        }
        Ok(Self {
            vendor: vendor.into(),
            model: model.into(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WireFormat {
    OpenAiCompatible,
    Anthropic,
    Gemini,
}

/// Provider that supports streaming text through an SSE endpoint.
pub struct Provider {
    spec: ProviderSpec,
    wire: WireFormat,
    base_url: String,
    api_key: Option<String>,
    required_key_env: Option<&'static str>,
    http: HttpClient,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    InvalidSpec(String),
    UnsafeBaseUrl,
    MissingApiKey(&'static str),
    InvalidConfiguration,
    Transport,
    HttpStatus(u16),
    InvalidStream,
    ProviderRejected,
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSpec(reason) => write!(f, "{reason}"),
            Self::UnsafeBaseUrl => write!(f, "provider base URL is not allowed"),
            Self::MissingApiKey(env) => write!(f, "missing provider API key (set {env})"),
            Self::InvalidConfiguration => write!(f, "invalid provider configuration"),
            Self::Transport => write!(f, "provider connection failed"),
            Self::HttpStatus(status) => write!(f, "provider returned HTTP {status}"),
            Self::InvalidStream => write!(f, "provider returned an invalid text stream"),
            Self::ProviderRejected => write!(f, "provider rejected the generation request"),
        }
    }
}

impl std::error::Error for ProviderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamMetrics {
    pub headers_after: Duration,
    pub first_token_after: Option<Duration>,
    pub completed_after: Duration,
}

impl Provider {
    /// Build a provider from explicit settings. `from_environment` is the
    /// convenience constructor for the standard Freefall environment names.
    pub fn new(spec: ProviderSpec, settings: ProviderSettings) -> Result<Self, ProviderError> {
        let (wire, default_base, required_key_env) = provider_defaults(&spec.vendor)?;
        let base_url = settings.base_url.unwrap_or_else(|| default_base.to_string());
        validate_base_url(&base_url)?;

        let mut builder = HttpClient::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(settings.timeout)
            .redirect(Policy::none())
            .user_agent("freefall-rust/0.1");
        if is_loopback_http(&base_url) {
            builder = builder.no_proxy();
        }
        let http = builder.build().map_err(|_| ProviderError::InvalidConfiguration)?;

        Ok(Self {
            spec,
            wire,
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: settings.api_key,
            required_key_env,
            http,
        })
    }

    pub fn from_environment(spec: &str) -> Result<Self, ProviderError> {
        let spec = ProviderSpec::parse(spec)?;
        let (_, default_base, _) = provider_defaults(&spec.vendor)?;
        let base_env = format!(
            "FREEFALL_{}_BASE_URL",
            spec.vendor.replace('-', "_").to_ascii_uppercase()
        );
        let base_url = std::env::var(base_env).ok().filter(|s| !s.trim().is_empty());
        let api_key = api_key_envs(&spec.vendor)
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|key| !key.is_empty()));
        Self::new(
            spec,
            ProviderSettings {
                api_key,
                base_url: base_url.or_else(|| Some(default_base.to_string())),
                ..ProviderSettings::default()
            },
        )
    }

    pub fn name(&self) -> String {
        format!("{}:{}", self.spec.vendor, self.spec.model)
    }

    /// Send one streamed generation. Every non-empty text delta is delivered
    /// immediately, allowing the command parser to act before completion.
    pub fn stream(
        &self,
        messages: &[ProviderMessage],
        images: &[ProviderImage],
        max_tokens: u32,
        mut on_delta: impl FnMut(&str),
    ) -> Result<StreamMetrics, ProviderError> {
        if let Some(env) = self.required_key_env
            && self.api_key.as_deref().is_none_or(str::is_empty)
        {
            return Err(ProviderError::MissingApiKey(env));
        }
        if max_tokens == 0 {
            return Err(ProviderError::InvalidConfiguration);
        }

        let started = Instant::now();
        let (url, payload) = self.request_parts(messages, images, max_tokens)?;
        let mut request = self.http.post(url).json(&payload);
        request = match self.wire {
            WireFormat::OpenAiCompatible => {
                if let Some(key) = self.api_key.as_deref() {
                    request.bearer_auth(key)
                } else {
                    request
                }
            }
            WireFormat::Anthropic => {
                let key = self
                    .api_key
                    .as_deref()
                    .ok_or(ProviderError::MissingApiKey("ANTHROPIC_API_KEY"))?;
                request
                    .header("x-api-key", key)
                    .header("anthropic-version", "2023-06-01")
            }
            WireFormat::Gemini => {
                let key = self
                    .api_key
                    .as_deref()
                    .ok_or(ProviderError::MissingApiKey("GEMINI_API_KEY"))?;
                request.header("x-goog-api-key", key)
            }
        };

        let response = request.send().map_err(|_| ProviderError::Transport)?;
        let status = response.status();
        if !status.is_success() {
            return Err(ProviderError::HttpStatus(status.as_u16()));
        }
        let headers_after = started.elapsed();
        let first_token_after = self.read_stream(response, started, &mut on_delta)?;
        Ok(StreamMetrics {
            headers_after,
            first_token_after,
            completed_after: started.elapsed(),
        })
    }

    fn request_parts(
        &self,
        messages: &[ProviderMessage],
        images: &[ProviderImage],
        max_tokens: u32,
    ) -> Result<(String, Value), ProviderError> {
        match self.wire {
            WireFormat::OpenAiCompatible => {
                let messages = openai_messages(messages, images);
                let mut payload = json!({
                    "model": self.spec.model,
                    "messages": messages,
                    "stream": true,
                    "max_tokens": max_tokens,
                    "temperature": 0.2,
                    "stream_options": {"include_usage": true}
                });
                match self.spec.vendor.as_str() {
                    "openrouter" => {
                        payload["reasoning"] = json!({"enabled": false});
                        payload["usage"] = json!({"include": true});
                    }
                    "deepseek" => payload["thinking"] = json!({"type": "disabled"}),
                    "ollama" => {
                        payload["reasoning_effort"] = json!("none");
                        payload["think"] = json!(false);
                    }
                    _ => {}
                }
                Ok((format!("{}/chat/completions", self.base_url), payload))
            }
            WireFormat::Anthropic => {
                let system = messages
                    .iter()
                    .filter(|message| message.role == "system")
                    .map(|message| message.content.as_str())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                let mut conversation: Vec<Value> = messages
                    .iter()
                    .filter(|message| message.role != "system")
                    .map(
                        |message| json!({"role": message.role, "content": [{"type": "text", "text": message.content}]}),
                    )
                    .collect();
                append_anthropic_images(&mut conversation, images);
                let mut payload = json!({
                    "model": self.spec.model,
                    "max_tokens": max_tokens,
                    "messages": conversation,
                    "stream": true
                });
                if !system.is_empty() {
                    payload["system"] = json!(system);
                }
                Ok((format!("{}/messages", self.base_url), payload))
            }
            WireFormat::Gemini => {
                let system = messages
                    .iter()
                    .filter(|message| message.role == "system")
                    .map(|message| json!({"text": message.content}))
                    .collect::<Vec<_>>();
                let mut contents: Vec<Value> = messages
                    .iter()
                    .filter(|message| message.role != "system")
                    .map(|message| {
                        let role = if message.role == "assistant" { "model" } else { "user" };
                        json!({"role": role, "parts": [{"text": message.content}]})
                    })
                    .collect();
                append_gemini_images(&mut contents, images);
                let mut payload = json!({
                    "contents": contents,
                    "generationConfig": {"maxOutputTokens": max_tokens, "temperature": 0.2}
                });
                if !system.is_empty() {
                    payload["systemInstruction"] = json!({"parts": system});
                }
                let model = self.spec.model.strip_prefix("models/").unwrap_or(&self.spec.model);
                let model = encode_path_segment(model);
                Ok((
                    format!("{}/models/{model}:streamGenerateContent?alt=sse", self.base_url),
                    payload,
                ))
            }
        }
    }

    fn read_stream(
        &self,
        response: Response,
        started: Instant,
        on_delta: &mut impl FnMut(&str),
    ) -> Result<Option<Duration>, ProviderError> {
        let mut reader = BufReader::new(response);
        let mut data = Vec::<String>::new();
        let mut got_event = false;
        let mut first_token_after = None;
        let mut line = String::new();

        loop {
            line.clear();
            let count = reader.read_line(&mut line).map_err(|_| ProviderError::Transport)?;
            if count == 0 {
                if !data.is_empty() {
                    flush_event(
                        &self.wire,
                        &data,
                        &mut got_event,
                        &mut first_token_after,
                        started,
                        on_delta,
                    )?;
                }
                break;
            }
            let line = line.trim_end_matches(['\r', '\n']);
            if line.is_empty() {
                if !data.is_empty() {
                    let done = flush_event(
                        &self.wire,
                        &data,
                        &mut got_event,
                        &mut first_token_after,
                        started,
                        on_delta,
                    )?;
                    data.clear();
                    if done {
                        break;
                    }
                }
            } else if let Some(value) = line.strip_prefix("data:") {
                data.push(value.trim_start().to_string());
            }
        }
        if !got_event {
            return Err(ProviderError::InvalidStream);
        }
        Ok(first_token_after)
    }
}

fn api_key_envs(vendor: &str) -> &'static [&'static str] {
    match vendor {
        "openai" => &["OPENAI_API_KEY"],
        "anthropic" => &["ANTHROPIC_API_KEY", "CLAUDE_API_KEY"],
        "gemini" => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        "mistral" => &["MISTRAL_API_KEY"],
        "openrouter" => &["OPENROUTER_API_KEY"],
        "deepseek" => &["DEEPSEEK_API_KEY"],
        "vercel" => &["AI_GATEWAY_API_KEY"],
        "openai-compatible" | "ollama" | "lmstudio" | "vllm" => &["OPENAI_COMPATIBLE_API_KEY"],
        _ => &[],
    }
}

fn provider_defaults(vendor: &str) -> Result<(WireFormat, &'static str, Option<&'static str>), ProviderError> {
    let defaults = match vendor {
        "openai" => (
            WireFormat::OpenAiCompatible,
            "https://api.openai.com/v1",
            Some("OPENAI_API_KEY"),
        ),
        "anthropic" => (
            WireFormat::Anthropic,
            "https://api.anthropic.com/v1",
            Some("ANTHROPIC_API_KEY"),
        ),
        "gemini" => (
            WireFormat::Gemini,
            "https://generativelanguage.googleapis.com/v1beta",
            Some("GEMINI_API_KEY"),
        ),
        "mistral" => (
            WireFormat::OpenAiCompatible,
            "https://api.mistral.ai/v1",
            Some("MISTRAL_API_KEY"),
        ),
        "openrouter" => (
            WireFormat::OpenAiCompatible,
            "https://openrouter.ai/api/v1",
            Some("OPENROUTER_API_KEY"),
        ),
        "deepseek" => (
            WireFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            Some("DEEPSEEK_API_KEY"),
        ),
        "vercel" => (
            WireFormat::OpenAiCompatible,
            "https://ai-gateway.vercel.sh/v1",
            Some("AI_GATEWAY_API_KEY"),
        ),
        "ollama" => (WireFormat::OpenAiCompatible, "http://localhost:11434/v1", None),
        "lmstudio" => (WireFormat::OpenAiCompatible, "http://localhost:1234/v1", None),
        "vllm" => (WireFormat::OpenAiCompatible, "http://localhost:8000/v1", None),
        "openai-compatible" => (WireFormat::OpenAiCompatible, "http://localhost:8000/v1", None),
        _ => return Err(ProviderError::InvalidSpec("unsupported provider vendor".into())),
    };
    Ok(defaults)
}

fn openai_messages(messages: &[ProviderMessage], images: &[ProviderImage]) -> Vec<Value> {
    let mut out: Vec<Value> = messages
        .iter()
        .map(|message| json!({"role": message.role, "content": message.content}))
        .collect();
    if images.is_empty() {
        return out;
    }
    let user = match out.last_mut() {
        Some(last) if last["role"] == "user" => last,
        _ => {
            out.push(json!({"role": "user", "content": ""}));
            out.last_mut().expect("just pushed user message")
        }
    };
    let text = user["content"].as_str().unwrap_or_default().to_string();
    let mut parts: Vec<Value> = images
        .iter()
        .map(|image| {
            json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", image.media_type, image.base64)}})
        })
        .collect();
    if !text.is_empty() {
        parts.push(json!({"type": "text", "text": text}));
    }
    user["content"] = json!(parts);
    out
}

fn append_anthropic_images(conversation: &mut Vec<Value>, images: &[ProviderImage]) {
    if images.is_empty() {
        return;
    }
    if conversation.last().is_none_or(|message| message["role"] != "user") {
        conversation.push(json!({"role": "user", "content": []}));
    }
    let content = conversation.last_mut().expect("user message exists")["content"]
        .as_array_mut()
        .expect("messages are built with block arrays");
    let mut blocks: Vec<Value> = images
        .iter()
        .map(|image| {
            json!({"type": "image", "source": {"type": "base64", "media_type": image.media_type, "data": image.base64}})
        })
        .collect();
    blocks.append(content);
    *content = blocks;
}

fn append_gemini_images(contents: &mut Vec<Value>, images: &[ProviderImage]) {
    if images.is_empty() {
        return;
    }
    if contents.last().is_none_or(|message| message["role"] != "user") {
        contents.push(json!({"role": "user", "parts": []}));
    }
    let parts = contents.last_mut().expect("user content exists")["parts"]
        .as_array_mut()
        .expect("contents are built with parts arrays");
    let mut image_parts: Vec<Value> = images
        .iter()
        .map(|image| json!({"inlineData": {"mimeType": image.media_type, "data": image.base64}}))
        .collect();
    image_parts.append(parts);
    *parts = image_parts;
}

fn flush_event(
    wire: &WireFormat,
    data: &[String],
    got_event: &mut bool,
    first_token_after: &mut Option<Duration>,
    started: Instant,
    on_delta: &mut impl FnMut(&str),
) -> Result<bool, ProviderError> {
    let raw = data.join("\n");
    if raw == "[DONE]" {
        return Ok(true);
    }
    let event: Value = serde_json::from_str(&raw).map_err(|_| ProviderError::InvalidStream)?;
    *got_event = true;
    if event.get("error").is_some() || event["type"] == "error" {
        return Err(ProviderError::ProviderRejected);
    }
    let texts = match wire {
        WireFormat::OpenAiCompatible => event["choices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|choice| choice["delta"]["content"].as_str())
            .map(str::to_string)
            .collect(),
        WireFormat::Anthropic => {
            if event["type"] == "content_block_delta" && event["delta"]["type"] == "text_delta" {
                vec![
                    event["delta"]["text"]
                        .as_str()
                        .ok_or(ProviderError::InvalidStream)?
                        .to_string(),
                ]
            } else {
                Vec::new()
            }
        }
        WireFormat::Gemini => event["candidates"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|candidate| candidate["content"]["parts"].as_array().into_iter().flatten())
            .filter_map(|part| part["text"].as_str())
            .map(str::to_string)
            .collect(),
    };
    for text in texts.into_iter().filter(|text| !text.is_empty()) {
        first_token_after.get_or_insert_with(|| started.elapsed());
        on_delta(&text);
    }
    Ok(false)
}

fn validate_base_url(url: &str) -> Result<(), ProviderError> {
    let (scheme, remainder) = url.split_once("://").ok_or(ProviderError::UnsafeBaseUrl)?;
    if !matches!(scheme, "https" | "http") || remainder.is_empty() {
        return Err(ProviderError::UnsafeBaseUrl);
    }
    let authority = remainder.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || url.contains('#') || url.contains('?') {
        return Err(ProviderError::UnsafeBaseUrl);
    }
    if scheme == "http"
        && !is_loopback_host(authority)
        && std::env::var("FREEFALL_ALLOW_CLEARTEXT_BASE_URL").as_deref() != Ok("1")
    {
        return Err(ProviderError::UnsafeBaseUrl);
    }
    Ok(())
}

fn is_loopback_http(url: &str) -> bool {
    url.starts_with("http://") && validate_base_url(url).is_ok()
}

fn is_loopback_host(authority: &str) -> bool {
    let host = if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<IpAddr>().is_ok_and(|ip| match ip {
        IpAddr::V4(ip) => ip.is_loopback(),
        IpAddr::V6(ip) => ip == Ipv6Addr::LOCALHOST || ip.to_ipv4().is_some_and(|v4| v4.is_loopback()),
    }) || host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

fn encode_path_segment(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn provider_specs_normalize_aliases_and_reject_unknown_vendors() {
        assert_eq!(ProviderSpec::parse("  claude:sonnet ").unwrap().vendor, "anthropic");
        assert_eq!(ProviderSpec::parse("google:gemini-test").unwrap().vendor, "gemini");
        assert_eq!(
            ProviderSpec::parse("mistral:ministral-8b-2512").unwrap().vendor,
            "mistral"
        );
        assert!(ProviderSpec::parse("unknown:model").is_err());
        assert!(ProviderSpec::parse("openai:").is_err());
        assert_eq!(api_key_envs("anthropic"), &["ANTHROPIC_API_KEY", "CLAUDE_API_KEY"]);
        assert_eq!(api_key_envs("mistral"), &["MISTRAL_API_KEY"]);
        assert_eq!(api_key_envs("ollama"), &["OPENAI_COMPATIBLE_API_KEY"]);
    }

    #[test]
    fn base_urls_refuse_credentials_remote_cleartext_queries_and_fragments() {
        assert!(validate_base_url("https://api.example.test/v1").is_ok());
        assert!(validate_base_url("http://127.0.0.1:11434/v1").is_ok());
        assert!(validate_base_url("http://[::1]:8000/v1").is_ok());
        assert!(validate_base_url("http://example.test/v1").is_err());
        assert!(validate_base_url("https://user:pass@example.test/v1").is_err());
        assert!(validate_base_url("https://example.test/v1?key=secret").is_err());
        assert!(validate_base_url("https://example.test/v1#fragment").is_err());
    }

    #[test]
    fn image_payloads_follow_each_vendor_wire_shape() {
        let messages = [
            ProviderMessage::new("system", "rules"),
            ProviderMessage::new("user", "inspect"),
        ];
        let images = [ProviderImage::new("image/jpeg", "aGVsbG8=")];
        let openai = openai_messages(&messages, &images);
        assert_eq!(
            openai[1]["content"][0]["image_url"]["url"],
            "data:image/jpeg;base64,aGVsbG8="
        );
        let spec = ProviderSpec::parse("mistral:ministral-8b-2512").unwrap();
        let provider = Provider::new(spec, ProviderSettings::default()).unwrap();
        let (url, mistral) = provider.request_parts(&messages, &images, 200).unwrap();
        assert_eq!(url, "https://api.mistral.ai/v1/chat/completions");
        assert_eq!(
            mistral["messages"][1]["content"][0]["image_url"]["url"],
            "data:image/jpeg;base64,aGVsbG8="
        );

        let spec = ProviderSpec::parse("anthropic:claude-test").unwrap();
        let provider = Provider::new(spec, ProviderSettings::default()).unwrap();
        let (_, anthropic) = provider.request_parts(&messages, &images, 200).unwrap();
        assert_eq!(anthropic["messages"][0]["content"][0]["type"], "image");
        assert_eq!(anthropic["system"], "rules");
        let spec = ProviderSpec::parse("gemini:gemini-test").unwrap();
        let provider = Provider::new(spec, ProviderSettings::default()).unwrap();
        let (url, gemini) = provider.request_parts(&messages, &images, 200).unwrap();
        assert!(url.ends_with("/models/gemini-test:streamGenerateContent?alt=sse"));
        assert_eq!(
            gemini["contents"][0]["parts"][0]["inlineData"]["mimeType"],
            "image/jpeg"
        );
    }

    #[test]
    fn openai_compatible_response_streams_deltas_before_finishing() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                socket.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let headers = String::from_utf8_lossy(&request);
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|n| n.parse::<usize>().ok())
                })
                .unwrap_or(0);
            let mut body = vec![0; content_length];
            socket.read_exact(&mut body).unwrap();
            let payload = concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"click 10 20\\n\"}}]}\n\n",
                "data: [DONE]\n\n"
            );
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}", payload.len()).unwrap();
        });
        let provider = Provider::new(
            ProviderSpec::parse("openai-compatible:test-model").unwrap(),
            ProviderSettings {
                base_url: Some(format!("http://{address}/v1")),
                timeout: Duration::from_secs(5),
                ..ProviderSettings::default()
            },
        )
        .unwrap();
        let mut deltas = String::new();
        let metrics = provider
            .stream(&[ProviderMessage::new("user", "test")], &[], 100, |delta| {
                deltas.push_str(delta)
            })
            .unwrap();
        server.join().unwrap();
        assert_eq!(deltas, "click 10 20\n");
        assert!(metrics.first_token_after.is_some());
        assert!(metrics.completed_after >= metrics.headers_after);
    }

    #[test]
    fn provider_errors_never_include_response_body_or_key() {
        let error = ProviderError::HttpStatus(401).to_string();
        assert!(error.contains("401"));
        assert!(!error.contains("secret"));
        assert!(
            ProviderError::MissingApiKey("OPENAI_API_KEY")
                .to_string()
                .contains("OPENAI_API_KEY")
        );
    }
}
