use axiolog::CodeBlock;
use gpui::{
    App, ClickEvent, ClipboardItem, Image, ImageFormat, IntoElement, ParentElement as _,
    SharedString, Styled as _,
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        text::TextView,
    },
    div, img, px,
};
use retrowork_workbench::{
    semantics::{Control, Role},
    views::Observer,
};
use std::{
    ops::Range,
    sync::{Arc, LazyLock},
};
use two_face::{
    re_exports::syntect::{easy::HighlightLines, parsing::SyntaxSet},
    theme::{EmbeddedLazyThemeSet, EmbeddedThemeName},
};

type Spans = Vec<(Range<usize>, gpui::HighlightStyle)>;
type Highlighter = Arc<dyn Fn(&gpui::base::text::CodeBlock) -> Spans + Send + Sync>;

fn highlight(lang: &str, code: &str, dark: bool) -> Spans {
    static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);
    static THEMES: LazyLock<EmbeddedLazyThemeSet> = LazyLock::new(two_face::theme::extra);
    if code.len() > 65536 || lang.is_empty() {
        return vec![];
    }
    let Some(syntax) = SYNTAXES.find_syntax_by_token(lang) else {
        return vec![];
    };
    let theme = THEMES.get(if dark {
        EmbeddedThemeName::OneHalfDark
    } else {
        EmbeddedThemeName::Github
    });
    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut spans = vec![];
    let mut offset = 0;
    for line in code.split_inclusive('\n') {
        let Ok(tokens) = highlighter.highlight_line(line, &SYNTAXES) else {
            return vec![];
        };
        for (style, token) in tokens {
            let c = style.foreground;
            let color = gpui::rgb(u32::from_be_bytes([0, c.r, c.g, c.b]));
            spans.push((
                offset..offset + token.len(),
                gpui::HighlightStyle {
                    color: Some(color.into()),
                    ..Default::default()
                },
            ));
            offset += token.len();
        }
    }
    spans
}

fn highlighter(dark: bool) -> Highlighter {
    static LIGHT: LazyLock<Highlighter> =
        LazyLock::new(|| Arc::new(|b| highlight(&b.lang().unwrap_or_default(), &b.code(), false)));
    static DARK: LazyLock<Highlighter> =
        LazyLock::new(|| Arc::new(|b| highlight(&b.lang().unwrap_or_default(), &b.code(), true)));
    if dark { DARK.clone() } else { LIGHT.clone() }
}

#[test]
fn highlights_code_with_unicode() {
    let src = "fn main() { let msg = \"你好\"; }";
    let spans = highlight("rust", src, false);
    assert!(spans.iter().any(|(_, s)| s.color != spans[0].1.color));
    assert_eq!(spans.last().unwrap().0.end, src.len());
}

pub(super) fn rich(id: String, text: &str) -> TextView {
    TextView::markdown(SharedString::from(id), text.to_owned())
        .selectable(false)
        .scrollable(false)
        .image_source(|_| "icons/image.svg".into())
        .on_link_click(|url, _, _, app| {
            app.stop_propagation();
            if web_link(url) {
                app.open_url(url);
            }
        })
}

fn web_link(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, rest)| {
        (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            && !rest.is_empty()
            && !rest.contains(char::is_whitespace)
    })
}

pub(super) fn code(
    id: &str,
    block: &CodeBlock,
    observer: &Observer,
    app: &App,
) -> impl IntoElement {
    let text = block.source.clone();
    let label = match (block.language.as_str(), block.diagram.is_some()) {
        ("", _) => "Code",
        ("mermaid", false) => "Mermaid · showing source",
        (lang, _) => lang,
    };
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .px_2()
        .text_xs()
        .text_color(app.theme().muted_foreground)
        .child(label.to_owned())
        .child(
            div()
                .relative()
                .child(
                    Button::new(SharedString::from(format!("copy-{id}")))
                        .ghost()
                        .small()
                        .label("Copy code")
                        .on_click(move |_: &ClickEvent, _, app| {
                            app.stop_propagation();
                            app.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                        }),
                )
                .child(observer.observe(Control::new(
                    format!("copy-{id}"),
                    Role::Button,
                    "Copy code",
                ))),
        );
    let body = if let Some(svg) = &block.diagram {
        let image = Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec());
        div()
            .flex()
            .justify_center()
            .bg(gpui::white())
            .p_2()
            .child(img(Arc::new(image)).max_w_full().max_h(px(420.)))
    } else {
        div().text_size(px(13.)).child(
            gpui::base::TextView::markdown(
                SharedString::from(format!("code-{id}")),
                block.markdown.clone(),
            )
            .scrollable(false)
            .selectable(false)
            .shared_code_block_highlighter(highlighter(app.theme().is_dark()))
            .code_block_actions(|_, _, _| div()),
        )
    };
    div()
        .rounded_md()
        .bg(app.theme().muted)
        .child(header)
        .child(body)
}

#[test]
fn only_open_web_links() {
    assert!(web_link("https://example.org/a#title"));
    assert!(web_link("http://example.org"));
    assert!(!web_link("file:///"));
    assert!(!web_link("data:text/plain,hello"));
}
