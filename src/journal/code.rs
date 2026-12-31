//! Keep Markdown as the editable source. The SVG is a disposable local preview.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    pub language: String,
    pub source: String,
    pub markdown: String,
    pub diagram: Option<String>,
}

impl CodeBlock {
    pub(super) fn parse(markdown: String, closed: bool) -> Self {
        let (first, body) = markdown.split_once('\n').unwrap_or((&markdown, ""));
        let language = first
            .trim_start()
            .trim_start_matches(['~', '`'])
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let source = if closed {
            body.rsplit_once('\n').map_or("", |(code, _)| code)
        } else {
            body
        }
        .to_owned();
        let diagram = if closed
            && language == "mermaid"
            && source.len() <= 32768
            && source.lines().count() <= 300
        {
            std::panic::catch_unwind(|| mermaid_rs_renderer::render(&source))
                .ok()
                .and_then(Result::ok)
        } else {
            None
        };
        Self {
            language,
            source,
            markdown,
            diagram,
        }
    }
}
