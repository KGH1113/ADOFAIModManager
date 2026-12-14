//! Render text spans only. Skip raw HTML and never fetch inline images.
use crate::{
    platform,
    ui::{column, theme::*},
};
use amm_models::catalog::secure_url;
use gpui::{prelude::*, *};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

static DISCORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(?:a?:(\w+):\d+|@!?\d+|#\d+)>").unwrap());
static HTTPS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https://[^\s<>"\[\]]+"#).unwrap());

#[derive(Default)]
struct Block {
    text: String,
    spans: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
    heading: Option<u8>,
    code: bool,
    quote: bool,
    rule: bool,
    indent: usize,
}

#[derive(Default)]
struct Inline {
    bold: bool,
    italic: bool,
    strike: bool,
    link: Option<String>,
    in_link: bool,
    image: bool,
}

impl Block {
    fn push(&mut self, text: &str, style: &Inline, code: bool, url: Option<&str>) {
        if text.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(text);
        let range = start..self.text.len();
        let mut highlight = HighlightStyle {
            font_weight: style.bold.then_some(FontWeight::BOLD),
            font_style: style.italic.then_some(FontStyle::Italic),
            background_color: code.then(|| rgb(ACCENT).into()),
            color: style.image.then(|| rgb(MUTED).into()),
            strikethrough: style.strike.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: None,
            }),
            ..Default::default()
        };
        if let Some(url) = url.and_then(|v| secure_url(Some(v))) {
            self.links.push((range.clone(), url));
            highlight.color = Some(rgb(BRAND_TEXT).into());
            highlight.underline = Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            });
        }
        self.spans.push((range, highlight));
    }
    fn text(&mut self, text: &str, style: &Inline) {
        if style.in_link || style.image || self.code {
            self.push(text, style, false, style.link.as_deref());
            return;
        }
        let mut offset = 0;
        for found in HTTPS.find_iter(text) {
            self.push(&text[offset..found.start()], style, false, None);
            let url = found
                .as_str()
                .trim_end_matches(['.', ',', ';', ')', '!', '?']);
            self.push(url, style, false, Some(url));
            offset = found.start() + url.len();
        }
        self.push(&text[offset..], style, false, None);
    }
    fn flush(&mut self, blocks: &mut Vec<Self>) {
        if !self.text.trim().is_empty() || self.rule {
            blocks.push(std::mem::take(self))
        } else {
            *self = Self::default()
        }
    }
}

fn parse(text: &str) -> Vec<Block> {
    let normalized = DISCORD.replace_all(text, |c: &regex::Captures| match c.get(1) {
        Some(name) => format!(":{}:", name.as_str()),
        None if c[0].starts_with("<@") => "@user".into(),
        _ => "#channel".into(),
    });
    let mut blocks = Vec::new();
    let mut line = Block::default();
    let mut inline = Inline::default();
    let mut lists = Vec::new();
    let mut quoted = 0usize;
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;
    for event in Parser::new_ext(&normalized, options) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => line.heading = Some(level as u8),
            Event::Start(Tag::BlockQuote(_)) => quoted += 1,
            Event::End(TagEnd::BlockQuote(_)) => quoted = quoted.saturating_sub(1),
            Event::Start(Tag::List(start)) => {
                line.flush(&mut blocks);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                line.indent = lists.len().saturating_sub(1);
                if let Some(Some(n)) = lists.last_mut() {
                    line.text = format!("{n}.  ");
                    *n = n.saturating_add(1)
                } else {
                    line.text = "•  ".into()
                }
            }
            Event::Start(Tag::Strong | Tag::TableHead) => inline.bold = true,
            Event::End(TagEnd::Strong) => inline.bold = false,
            Event::Start(Tag::Emphasis) => inline.italic = true,
            Event::End(TagEnd::Emphasis) => inline.italic = false,
            Event::Start(Tag::Strikethrough) => inline.strike = true,
            Event::End(TagEnd::Strikethrough) => inline.strike = false,
            Event::Start(Tag::Link { dest_url, .. }) => {
                inline.link = secure_url(Some(&dest_url));
                inline.in_link = true;
            }
            Event::End(TagEnd::Link) => {
                inline.link = None;
                inline.in_link = false;
            }
            Event::Start(Tag::Image { .. }) => {
                inline.image = true;
                line.text.push('[');
            }
            Event::End(TagEnd::Image) => {
                inline.image = false;
                if line.text.ends_with('[') {
                    line.text.pop();
                } else {
                    line.text.push(']');
                }
            }
            Event::Start(Tag::CodeBlock(_)) => line.code = true,
            Event::Start(Tag::TableCell) if !line.text.is_empty() => line.text.push_str("   │   "),
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Item
                | TagEnd::Heading(_)
                | TagEnd::CodeBlock
                | TagEnd::TableRow
                | TagEnd::TableHead,
            ) => {
                line.quote = quoted > 0;
                line.flush(&mut blocks);
                inline = Inline::default();
            }
            Event::TaskListMarker(done) => line.text.push_str(if done { "☑ " } else { "☐ " }),
            Event::Text(t) => line.text(&t, &inline),
            Event::Code(t) => line.push(&t, &inline, true, inline.link.as_deref()),
            Event::SoftBreak => line.text.push(' '),
            Event::HardBreak => line.text.push('\n'),
            Event::Rule => {
                line.rule = true;
                line.flush(&mut blocks);
            }
            _ => {}
        }
    }
    line.flush(&mut blocks);
    blocks
}

pub(super) fn summary(text: &str) -> String {
    parse(text)
        .into_iter()
        .map(|b| b.text)
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn render(id: &'static str, text: &str) -> Div {
    column()
        .gap(u(10.))
        .text_size(u(13.))
        .line_height(u(21.))
        .children(parse(text).into_iter().enumerate().map(|(i, b)| {
            if b.rule {
                return div().h(px(1.)).bg(rgba(BORDER));
            }
            let (ranges, urls): (Vec<_>, Vec<_>) = b.links.into_iter().unzip();
            let styled = StyledText::new(b.text).with_highlights(b.spans);
            div()
                .w_full()
                .pl(u(14. * b.indent.min(6) as f32))
                .when_some(b.heading, |e, h| {
                    e.font_weight(FontWeight::SEMIBOLD)
                        .text_size(u((22. - h as f32 * 2.).max(14.)))
                        .line_height(u(26.))
                })
                .when(b.code, |e| {
                    e.font_family("monospace")
                        .bg(rgb(CARD))
                        .rounded(u(8.))
                        .p(u(8.))
                })
                .when(b.quote, |e| {
                    e.border_l_2()
                        .border_color(rgb(MUTED))
                        .pl(u(10.))
                        .text_color(rgb(MUTED))
                })
                .child(
                    InteractiveText::new((id, i), styled).on_click(ranges, move |idx, _, cx| {
                        let _ = platform::open_external(cx, &urls[idx]);
                    }),
                )
        }))
}

#[cfg(test)]
mod tests {
    use super::{parse, summary};
    #[test]
    fn untrusted_markdown_keeps_text_and_only_https_links() {
        let doc = parse(
            "# Title\n\n**bold** [ok](https://example.org/) [bad](http://example.org) [x](file:///tmp/a) ![alt](https://img.example.org) <@!123> <#48> <:bird:456> <b>safe</b>\n\n<script>danger()</script>",
        );
        assert_eq!(doc[0].heading, Some(1));
        assert_eq!(doc[1].links.len(), 1);
        assert_eq!(doc[1].links[0].1, "https://example.org/");
        assert_eq!(
            doc[1].text,
            "bold ok bad x [alt] @user #channel :bird: safe"
        );
        assert_eq!(doc.len(), 2);
    }
    #[test]
    fn versions_and_tables_are_readable() {
        assert_eq!(
            summary("**Hello** [there](https://example.org)"),
            "Hello there"
        );
        let doc = parse("| a | b |\n|---|---|\n|1|2|\n\n- [x] https://example.org/");
        assert!(doc[0].text.contains('│'));
        assert!(doc[2].text.contains('☑'));
        assert_eq!(doc[2].links.len(), 1);
    }
}
