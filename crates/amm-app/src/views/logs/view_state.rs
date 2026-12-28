use super::*;
use crate::ui::search_input::Input;
use std::{collections::HashMap, ops::Range};

#[derive(Default)]
struct Position {
    scroll: ScrollHandle,
    page: Option<usize>,
    traces: HashMap<usize, bool>,
}

// Limit GPUI layout work without splitting a trace across two pages.
pub(super) struct Page {
    pub index: usize,
    pub count: usize,
    pub entries: Range<usize>,
}

impl Page {
    const MAX_ENTRIES: usize = 200;

    fn size(len: usize) -> usize {
        // Balance the pages so a newly appended message never sits on a page by itself.
        len.div_ceil(len.div_ceil(Self::MAX_ENTRIES).max(1)).max(1)
    }

    fn new(len: usize, requested: Option<usize>, filtered: bool) -> Self {
        let size = Self::size(len);
        let count = len.div_ceil(size).max(1);
        let index = requested
            .unwrap_or(if filtered { 0 } else { count - 1 })
            .min(count - 1);
        let start = index * size;
        Self {
            index,
            count,
            entries: start..(start + size).min(len),
        }
    }
}

/// Each tab keeps its reading position. The temporary context view has its own scroll
/// handle so returning to results restores the previous offset, including horizontal scroll.
#[derive(Default)]
pub struct ViewState {
    tabs: [Position; 2],
    context: Position,
    epoch: u32,
    updated_ms: Option<u64>,
    source: LogSource,
    pub(super) search: Option<Entity<Input>>,
    pub(super) no_wrap: bool,
    pub(super) center: Option<usize>,
}

impl ViewState {
    fn position(&self, logs: &logs::State) -> &Position {
        if logs.context.is_some() {
            &self.context
        } else {
            &self.tabs[logs.source as usize]
        }
    }

    fn position_mut(&mut self, logs: &logs::State) -> &mut Position {
        if logs.context.is_some() {
            &mut self.context
        } else {
            &mut self.tabs[logs.source as usize]
        }
    }

    pub(super) fn scroll(&self, logs: &logs::State) -> &ScrollHandle {
        &self.position(logs).scroll
    }

    pub(super) fn page(&self, logs: &logs::State) -> Page {
        Page::new(
            logs.rows.lines.len(),
            self.position(logs).page,
            logs.filter().active(),
        )
    }

    pub(super) fn expanded(&self, logs: &logs::State, number: usize, default: bool) -> bool {
        self.position(logs)
            .traces
            .get(&number)
            .copied()
            .unwrap_or(default)
    }

    pub(super) fn set_expanded(&mut self, logs: &logs::State, number: usize, expanded: bool) {
        self.position_mut(logs).traces.insert(number, expanded);
    }
}

pub(super) fn change_page(s: &mut Store, page: usize, cx: &mut Context<Store>) {
    let position = s.view.logs.position_mut(&s.app.logs);
    position.page = Some(page);
    position.scroll.set_offset(Point::default());
    cx.notify();
}

pub(super) fn jump(s: &mut Store, up: bool, cx: &mut Context<Store>) {
    let page = s.view.logs.page(&s.app.logs);
    change_page(s, if up { 0 } else { page.count - 1 }, cx);
    if !up {
        s.view.logs.scroll(&s.app.logs).scroll_to_bottom();
    }
}

pub(super) fn sync(s: &mut Store, cx: &mut Context<Store>) {
    let (logs, view) = (&s.app.logs, &mut s.view.logs);
    if view.epoch != logs.epoch {
        if view.source == logs.source {
            view.tabs = Default::default();
        }
        view.epoch = logs.epoch;
        view.center = None;
    }
    view.source = logs.source;
    if logs.updated_ms != view.updated_ms {
        view.updated_ms = logs.updated_ms;
        let tab = &mut view.tabs[logs.source as usize];
        tab.traces.clear();
        if !logs.filter().active()
            && logs.rows.lines.len() > Page::MAX_ENTRIES
            && tab.scroll.bounds().size.height == px(0.)
        {
            tab.scroll.scroll_to_bottom();
        }
    }
    let value = &logs.filter().query;
    if let Some(input) = &view.search {
        if input.read(cx).value() != value {
            input.update(cx, |editor, cx| editor.set_value(value, cx));
        }
        return;
    }
    let input = cx.new(|cx| Input::new(value.clone(), cx));
    cx.observe(&input, |s, input, cx| {
        let query = input.read(cx).value();
        if s.app.logs.open && query != s.app.logs.filter().query {
            let mut filter = s.app.logs.filter().clone();
            filter.query = query.to_owned();
            change_filter(s, filter, cx);
        }
    })
    .detach();
    view.search = Some(input);
}

pub(super) fn change_filter(s: &mut Store, filter: logs::Filter, cx: &mut Context<Store>) {
    dispatch(s, logs::Action::Filter(filter), cx);
    let logs = &s.app.logs;
    let position = s.view.logs.position_mut(logs);
    *position = Position::default();
    if !logs.filter().active() && logs.rows.lines.len() > Page::MAX_ENTRIES {
        position.scroll.scroll_to_bottom();
    }
}

pub(super) fn show_context(s: &mut Store, number: usize, cx: &mut Context<Store>) {
    dispatch(s, logs::Action::Context(Some(number)), cx);
    if s.app.logs.context != Some(number) {
        return;
    }
    // The line number refers to the raw file. Scroll handles index grouped entries.
    let entries = &s.app.logs.rows.lines;
    let index = entries.partition_point(|line| line.number < number);
    let size = Page::size(entries.len());
    s.view.logs.context = Position {
        page: Some(index / size),
        ..Default::default()
    };
    let local = index % size;
    s.view
        .logs
        .context
        .scroll
        .scroll_to_top_of_item(local.saturating_sub(2));
    s.view.logs.center = Some(local);
}

pub(crate) fn key_down(
    s: &mut Store,
    event: &KeyDownEvent,
    w: &mut Window,
    cx: &mut Context<Store>,
) -> bool {
    let Some(input) = &s.view.logs.search else {
        return false;
    };
    let key = &event.keystroke;
    match key.key.as_str() {
        "f" if (key.modifiers.platform || key.modifiers.control)
            && !key.modifiers.alt
            && !key.modifiers.shift
            && s.app.logs.rows.total > 0 =>
        {
            input.update(cx, |editor, cx| editor.focus_all(w, cx));
            w.refresh();
        }
        "escape" if !input.read(cx).composing() => {
            if s.app.logs.context.is_some() {
                dispatch(s, logs::Action::Context(None), cx);
            } else if s.app.logs.filter().active() {
                change_filter(s, logs::Filter::default(), cx);
            } else {
                return false;
            }
            w.focus(&s.focus);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn paging_keeps_every_group_reachable_after_filtering_or_refreshing() {
        for len in [0, 1, 200, 201, 400, 401, 3055, 10_000] {
            let latest = Page::new(len, None, false);
            assert_eq!(latest.entries.end, len);
            assert_eq!(Page::new(len, None, true).entries.start, 0);
            assert_eq!(Page::new(len, Some(99), false).entries, latest.entries);
            let mut next = 0;
            for index in 0..latest.count {
                let page = Page::new(len, Some(index), false);
                assert_eq!(page.entries.start, next);
                assert!(page.entries.len() <= Page::MAX_ENTRIES);
                next = page.entries.end;
                for item in page.entries {
                    assert_eq!(item / Page::size(len), index);
                }
            }
            assert_eq!(next, len);
        }
    }
}
