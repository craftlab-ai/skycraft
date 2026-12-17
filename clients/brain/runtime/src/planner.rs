//! Incremental planner output pipeline: provider text becomes validated
//! command lines as soon as their newline arrives, matching Freefall's
//! one-command-at-a-time streaming behavior.

use freefall_lines::commands::PIXELS;
use freefall_lines::{Elements, LineParser, Parsed};

use crate::providers::{Provider, ProviderError, ProviderImage, ProviderMessage, StreamMetrics};

#[derive(Debug, Clone)]
pub struct PlannerOptions {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub coordinate_space: String,
    pub elements: Option<Elements>,
    pub windows_keys: bool,
}

impl Default for PlannerOptions {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            coordinate_space: PIXELS.into(),
            elements: None,
            windows_keys: false,
        }
    }
}

/// Parser for streamed provider text. Complete lines are returned right away;
/// an unterminated final line is only returned by `finish` after a successful
/// provider response.
pub struct StreamPlanParser {
    parser: LineParser,
    characters: usize,
}

impl StreamPlanParser {
    pub fn new(options: PlannerOptions) -> Result<Self, String> {
        let parser = LineParser::new(
            options.width,
            options.height,
            &options.coordinate_space,
            options.elements,
            options.windows_keys,
        )?;
        Ok(Self { parser, characters: 0 })
    }

    pub fn feed(&mut self, delta: &str) -> Vec<Parsed> {
        self.characters += delta.chars().count();
        self.parser.feed(delta)
    }

    pub fn finish(&mut self) -> Vec<Parsed> {
        self.parser.flush()
    }

    pub fn prose(&self) -> &[String] {
        &self.parser.prose
    }

    pub fn characters(&self) -> usize {
        self.characters
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerOutput {
    pub metrics: StreamMetrics,
    pub prose: Vec<String>,
    pub characters: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannerError {
    InvalidOptions(String),
    Provider(ProviderError),
}

impl std::fmt::Display for PlannerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidOptions(reason) => write!(f, "invalid planner options: {reason}"),
            Self::Provider(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PlannerError {}

/// Stream one generation and emit each complete parsed line immediately.
///
/// This layer parses and validates syntax only. Every returned line still has
/// to pass the Rust safety gate, mode checks, and client acknowledgement flow
/// before it can be acted on.
pub fn stream_plan(
    provider: &Provider,
    messages: &[ProviderMessage],
    images: &[ProviderImage],
    max_tokens: u32,
    options: PlannerOptions,
    mut on_line: impl FnMut(Parsed),
) -> Result<PlannerOutput, PlannerError> {
    let mut parser = StreamPlanParser::new(options).map_err(PlannerError::InvalidOptions)?;
    let provider_result = provider.stream(messages, images, max_tokens, |delta| {
        for line in parser.feed(delta) {
            on_line(line);
        }
    });

    // On transport/provider failure, discard a possibly incomplete command
    // tail. Already-delivered newline-terminated lines remain observable to
    // the caller, which must still run them through the safety gate.
    let metrics = provider_result.map_err(PlannerError::Provider)?;
    for line in parser.finish() {
        on_line(line);
    }
    Ok(PlannerOutput {
        metrics,
        prose: parser.prose().to_vec(),
        characters: parser.characters(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_complete_lines_during_stream_and_flushes_the_final_line() {
        let mut parser = StreamPlanParser::new(PlannerOptions {
            width: Some(100),
            height: Some(100),
            ..PlannerOptions::default()
        })
        .unwrap();
        assert!(parser.feed("click 10 ").is_empty());
        let lines = parser.feed("20\ntype \"hi\"");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].to_json()["verb"], "click");
        let last = parser.finish();
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].to_json()["verb"], "type");
        assert_eq!(parser.characters(), "click 10 20\ntype \"hi\"".chars().count());
    }

    #[test]
    fn preserves_parser_rejections_and_non_command_prose() {
        let mut parser = StreamPlanParser::new(PlannerOptions {
            width: Some(100),
            height: Some(100),
            ..PlannerOptions::default()
        })
        .unwrap();
        let output = parser.feed("hello there\ntype \"unterminated\n");
        assert_eq!(output.len(), 1);
        assert!(matches!(output[0], Parsed::Rejected(_)));
        assert_eq!(parser.prose(), &["hello there"]);
    }

    #[test]
    fn normalised_coordinates_need_a_valid_frame() {
        let error = StreamPlanParser::new(PlannerOptions {
            coordinate_space: "norm1000".into(),
            ..PlannerOptions::default()
        })
        .err()
        .unwrap();
        assert!(error.contains("needs the frame width and height"));
    }
}
