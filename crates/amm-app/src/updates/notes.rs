//! Release notes are untrusted, even when the update package is signed.
//! Keep them in one wrapping text layout so a long list scrolls with its pane.
use crate::{platform, ui::theme::*};
use gpui::{prelude::*, *};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

#[derive(Default)]
struct Notes {
    text: String,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
}

#[derive(Default)]
struct Style {
    strong: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

impl Notes {
    fn newline(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
    }
    fn append(&mut self, value: &str, style: &Style, code: bool) {
        if value.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(value);
        let range = start..self.text.len();
        let mut highlight = HighlightStyle {
            font_weight: style.strong.then_some(FontWeight::SEMIBOLD),
            font_style: style.italic.then_some(FontStyle::Italic),
            background_color: (code || style.code).then(|| rgb(ACCENT).into()),
            strikethrough: style.strike.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: None,
            }),
            ..Default::default()
        };
        if let Some(url) = &style.link {
            self.links.push((range.clone(), url.clone()));
            highlight.color = Some(rgb(BRAND_TEXT).into());
            highlight.underline = Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            });
        }
        self.highlights.push((range, highlight));
    }
}

fn parse(source: &str) -> Notes {
    let mut notes = Notes::default();
    let mut style = Style::default();
    let mut lists = Vec::new();
    let flags = Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    for event in Parser::new_ext(source, flags) {
        match event {
            Event::Start(Tag::Heading { .. } | Tag::Strong) => style.strong = true,
            Event::End(TagEnd::Strong) => style.strong = false,
            Event::Start(Tag::Emphasis) => style.italic = true,
            Event::End(TagEnd::Emphasis) => style.italic = false,
            Event::Start(Tag::Strikethrough) => style.strike = true,
            Event::End(TagEnd::Strikethrough) => style.strike = false,
            Event::Start(Tag::CodeBlock(_)) => style.code = true,
            Event::Start(Tag::Link { dest_url, .. }) => {
                style.link = amm_models::catalog::secure_url(Some(&dest_url));
            }
            Event::End(TagEnd::Link) => style.link = None,
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                notes.newline();
                notes
                    .text
                    .push_str(&"  ".repeat(lists.len().saturating_sub(1).min(6)));
                if let Some(Some(i)) = lists.last_mut() {
                    notes.text.push_str(&format!("{i}.  "));
                    *i = i.saturating_add(1);
                } else {
                    notes.text.push_str("•  ");
                }
            }
            Event::TaskListMarker(checked) => {
                notes.text.push_str(if checked { "☑ " } else { "☐ " })
            }
            Event::Start(Tag::BlockQuote(_)) => notes.text.push_str("›  "),
            Event::Text(text) => notes.append(&text, &style, false),
            Event::Code(code) => notes.append(&code, &style, true),
            Event::SoftBreak => notes.text.push(' '),
            Event::HardBreak | Event::Rule => notes.newline(),
            Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock | TagEnd::Item,
            ) => {
                style = Style::default();
                notes.newline();
            }
            _ => {}
        }
    }
    if notes.text.ends_with('\n') {
        notes.text.pop();
        if let Some((last, _)) = notes.highlights.last_mut() {
            last.end = last.end.min(notes.text.len());
        }
    }
    notes
}

pub(super) fn render(source: &str) -> Div {
    let notes = parse(source);
    let (ranges, urls): (Vec<_>, Vec<_>) = notes.links.into_iter().unzip();
    let text = StyledText::new(notes.text).with_highlights(notes.highlights);
    div()
        .text_size(u(13.))
        .line_height(u(22.1))
        .text_color(rgb(0xd4d4d4))
        .child(
            InteractiveText::new("release-notes", text).on_click(ranges, move |i, _, cx| {
                let _ = platform::open_external(cx, &urls[i]);
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn renders_lists_and_emphasis_with_utf8_link_ranges() {
        let notes =
            parse("## 변경 사항\n\n- **A**\n- [안내](https://example.org/docs)\n\n1. B\n2. C");
        assert_eq!(notes.text, "변경 사항\n•  A\n•  안내\n1.  B\n2.  C");
        assert_eq!(&notes.text[notes.links[0].0.clone()], "안내");
        assert_eq!(notes.links[0].1, "https://example.org/docs");
        assert!(
            notes
                .highlights
                .iter()
                .any(|(range, style)| &notes.text[range.clone()] == "A"
                    && style.font_weight.is_some())
        );
    }

    #[test]
    fn ignores_html_images_and_non_https_destinations() {
        let notes = parse(
            "[local](file:///tmp/file) [http](http://example.org) [user](https://user@example.org) ![alt](https://img.example.org/)\n\n<script>hidden()</script>",
        );
        assert!(notes.links.is_empty());
        assert_eq!(notes.text, "local http user alt");
    }
}
