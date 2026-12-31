//! A projection of the engine's log tail. Indices refer to that tail, not the entire file.
//! Keep byte ranges into the original text so copying and display use the same lines.
use super::diagnostic::{Continuation, continuation, severity};
use regex::RegexBuilder;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub query: String,
    pub severity: Option<Severity>,
}

impl Filter {
    pub fn active(&self) -> bool {
        !self.query.trim().is_empty() || self.severity.is_some()
    }
}

#[derive(Clone, Debug)]
pub struct Line {
    /// Physical lines in this entry, including any stack trace.
    pub line_count: usize,
    pub number: usize,
    pub text: Range<usize>,
    pub severity: Option<Severity>,
    /// Byte ranges relative to the entire entry, on UTF-8 boundaries.
    pub matches: Vec<Range<usize>>,
}

#[derive(Clone, Debug, Default)]
pub struct Rows {
    /// Physical lines, before grouping or filtering.
    pub total: usize,
    /// Counts include the search term, before the severity filter is applied.
    pub found: usize,
    pub warnings: usize,
    pub errors: usize,
    pub lines: Vec<Line>,
}

/// Parse once per snapshot. Filtering a large log only reruns the literal search.
#[derive(Clone, Debug, Default)]
pub(super) struct Index {
    total: usize,
    entries: Vec<Line>,
}

impl Index {
    pub(super) fn parse(text: &str) -> Self {
        let mut index = Self::default();
        let mut last = None::<usize>;
        let mut start = 0;
        for raw in text.split_inclusive('\n') {
            let line = raw.trim_end_matches(['\r', '\n']);
            let range = start..start + line.len();
            start += raw.len();
            index.total += 1;
            if !line.trim().is_empty() {
                if let Some(i) = last
                    && let Some(part) = continuation(line, &text[index.entries[i].text.clone()])
                {
                    let parent = &mut index.entries[i];
                    let in_trace = parent.line_count > 1 || parent.severity.is_some();
                    let adjacent = parent.number + parent.line_count == index.total;
                    if in_trace || (adjacent && matches!(part, Continuation::Frame(_))) {
                        if let Continuation::Frame(level) = part {
                            parent.severity = parent.severity.or(level);
                        }
                        parent.text.end = range.end;
                        parent.line_count = index.total - parent.number + 1;
                        // Internal blanks belong to the trace only when followed
                        // by another frame. Keep trailing blank lines independent.
                        index.entries.truncate(i + 1);
                        continue;
                    }
                }
                last = Some(index.entries.len());
            }
            index.entries.push(Line {
                number: index.total,
                line_count: 1,
                text: range,
                severity: severity(line),
                matches: Vec::new(),
            });
        }
        index
    }

    pub(super) fn project(&self, text: &str, filter: &Filter) -> Rows {
        let term = filter.query.trim();
        let pattern = (!term.is_empty()).then(|| {
            RegexBuilder::new(&regex::escape(term))
                .case_insensitive(true)
                .build()
        });
        let mut rows = Rows {
            total: self.total,
            ..Rows::default()
        };
        for entry in &self.entries {
            let raw = &text[entry.text.clone()];
            let matches: Vec<_> = match &pattern {
                Some(Ok(re)) => re.find_iter(raw).map(|m| m.range()).collect(),
                // A pasted literal may exceed the regex engine's size limit.
                Some(Err(_)) => raw
                    .match_indices(term)
                    .map(|(i, s)| i..i + s.len())
                    .collect(),
                None => Vec::new(),
            };
            if pattern.is_some() && matches.is_empty() {
                continue;
            }
            rows.found += 1;
            match entry.severity {
                Some(Severity::Warning) => rows.warnings += 1,
                Some(Severity::Error) => rows.errors += 1,
                None => {}
            }
            if filter.severity.is_none() || filter.severity == entry.severity {
                rows.lines.push(Line {
                    matches,
                    ..entry.clone()
                });
            }
        }
        rows
    }
}
