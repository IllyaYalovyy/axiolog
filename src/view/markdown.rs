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

// Link the rendered image only. Preserve the original Markdown for editing,
// including images already linked by the author and literal code examples.
fn clickable_images(text: &str) -> (String, Vec<String>) {
    use ::markdown::mdast::Node;
    fn wrap(node: &Node, output: &mut String, targets: &mut Vec<String>) {
        match node {
            Node::Link(_) | Node::LinkReference(_) => (),
            Node::Image(image) if !web_link(&image.url) => {
                if let Some(position) = &image.position {
                    // GPUI's native Markdown parser accepts dimensions on an
                    // inline image tag. Keep oversized screenshots out of task rows.
                    let src = image
                        .url
                        .replace('&', "&amp;")
                        .replace('"', "&quot;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    output.replace_range(
                        position.start.offset..position.end.offset,
                        &format!(
                            r#"[<img src="{src}" width="80" height="46" />](#image-{})"#,
                            targets.len()
                        ),
                    );
                    targets.push(image.url.clone());
                }
            }
            _ => {
                if let Some(children) = node.children() {
                    for child in children.iter().rev() {
                        wrap(child, output, targets);
                    }
                }
            }
        }
    }
    let mut output = text.to_owned();
    let mut targets = vec![];
    if text.contains("![")
        && let Ok(tree) = ::markdown::to_mdast(text, &::markdown::ParseOptions::default())
    {
        wrap(&tree, &mut output, &mut targets);
    }
    (output, targets)
}

impl super::Links {
    pub(super) fn prose(&self, id: String, text: &str) -> gpui::AnyElement {
        use ::markdown::mdast::Node;
        use gpui::{InteractiveElement as _, StatefulInteractiveElement as _, StyledImage as _};

        if text.starts_with("![")
            && let Ok(Node::Root(root)) =
                ::markdown::to_mdast(text, &::markdown::ParseOptions::default())
            && let [Node::Paragraph(paragraph)] = root.children.as_slice()
            && let [Node::Image(image)] = paragraph.children.as_slice()
            && let Some(path) = self.image(&image.url)
        {
            let sink = self.events.clone();
            let preview = super::Event::Preview(Some((path.clone(), 100)));
            return div()
                .flex()
                .items_start()
                .overflow_hidden()
                .child(
                    img(path)
                        .id(SharedString::from(id))
                        .max_w_full()
                        .max_h(px(196.))
                        .object_fit(gpui::ObjectFit::Contain)
                        .cursor_pointer()
                        .with_fallback(|| div().child("Image unavailable").into_any_element())
                        .on_click(move |_, window, app| {
                            app.stop_propagation();
                            sink.send(preview.clone(), window, app);
                        }),
                )
                .into_any_element();
        }
        self.rich(id, text).into_any_element()
    }

    pub(super) fn rich(&self, id: String, text: &str) -> TextView {
        let images = self.clone();
        let links = self.clone();
        let (source, targets) = clickable_images(text);
        TextView::markdown(SharedString::from(id), source)
            .selectable(false)
            .scrollable(false)
            .image_source(move |url| {
                images
                    .image(url)
                    .map_or_else(|| "icons/image.svg".into(), Into::into)
            })
            .on_link_click(move |url, _, window, app| {
                app.stop_propagation();
                if web_link(url) {
                    app.open_url(url);
                    return;
                }
                let image = url
                    .strip_prefix("#image-")
                    .and_then(|i| i.parse::<usize>().ok())
                    .and_then(|i| targets.get(i));
                let Some(path) = links.file(image.map_or(url.as_ref(), String::as_str)) else {
                    return;
                };
                let event = if !path.is_file() {
                    super::Event::FileError(format!("File unavailable. {}", path.display()))
                } else if image.is_some() {
                    super::Event::Preview(Some((path, 100)))
                } else {
                    app.open_with_system(&path);
                    return;
                };
                links.events.send(event, window, app);
            })
    }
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

#[test]
fn only_unlinked_local_images_get_viewer_links() {
    let untouched = "`![code](a.png)` [![icon](b.png)](help.pdf) ![web](https://example.org/c.png)";
    let (source, targets) =
        clickable_images(&format!("α ![a](first.png) {untouched} ![b](second.png)"));
    assert!(source.contains(untouched));
    assert!(source.starts_with("α [<img "));
    assert!(source.ends_with("](#image-0)"));
    assert_eq!(targets, ["second.png", "first.png"]);
}
