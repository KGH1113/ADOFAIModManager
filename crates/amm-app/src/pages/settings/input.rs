use super::{State, activate};
use crate::{
    shell::Shell,
    updates::{self, Control},
};
use amm_domain::settings::{LANGS, Settings};
use gpui::{Context, FocusHandle, KeyDownEvent, Window};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    General,
    Updates,
    About,
}

impl Tab {
    pub(super) const ALL: [Self; 3] = [Self::General, Self::Updates, Self::About];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::General => "settings.general",
            Self::Updates => "settings.updates",
            Self::About => "settings.about",
        }
    }

    pub(super) fn show_dot(self, active: Self, pending: bool) -> bool {
        pending && self == Self::Updates && self != active
    }

    fn next(self, back: bool) -> Self {
        Self::ALL[step(self as usize, Self::ALL.len(), back)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Focus {
    Tab(Tab),
    Language,
    Replay,
    Close,
    Update(Control),
}

pub(super) fn index(prefs: &Settings) -> usize {
    LANGS
        .iter()
        .position(|&lang| lang == prefs.language)
        .unwrap_or_default()
}

pub(super) fn choose(prefs: &mut Settings, i: usize) -> bool {
    let Some(&lang) = LANGS.get(i) else {
        return false;
    };
    if prefs.language == lang {
        return false;
    }
    prefs.language = lang.into();
    true
}

fn step(index: usize, count: usize, back: bool) -> usize {
    (index + if back { count - 1 } else { 1 }) % count
}

impl State {
    pub(super) fn begin(&mut self, previous: Option<FocusHandle>) {
        self.tab = std::mem::take(&mut self.next_tab);
        self.cursor = None;
        self.previous = previous;
        self.notes_scroll = Default::default();
    }

    fn move_tab(&mut self, back: bool) {
        self.tab = self.tab.next(back);
        self.cursor = Some(Focus::Tab(self.tab));
    }

    fn cycle(&mut self, back: bool, locked: bool, updates: &[Control]) {
        let mut targets = vec![Focus::Tab(self.tab)];
        match self.tab {
            Tab::General => {
                targets.push(Focus::Language);
                if !locked {
                    targets.push(Focus::Replay)
                }
            }
            Tab::Updates => targets.extend(updates.iter().copied().map(Focus::Update)),
            Tab::About => {}
        }
        targets.push(Focus::Close);
        let i = targets
            .iter()
            .position(|t| Some(*t) == self.cursor)
            .map_or(if back { targets.len() - 1 } else { 0 }, |i| {
                step(i, targets.len(), back)
            });
        self.cursor = Some(targets[i]);
    }

    pub(super) fn focus(&self, w: &mut Window) {
        let handle = if self.cursor == Some(Focus::Language) {
            &self.language
        } else {
            &self.dialog
        };
        if let Some(handle) = handle {
            w.focus(handle);
        }
    }
}

pub(super) fn key_down(
    s: &mut Shell,
    event: &KeyDownEvent,
    w: &mut Window,
    cx: &mut Context<Shell>,
) {
    let k = &event.keystroke;
    if k.modifiers.platform || k.modifiers.control || k.modifiers.alt {
        return;
    }
    // Pointer selection can focus the catalog select without using Tab first.
    if s.settings
        .language
        .as_ref()
        .is_some_and(|h| h.is_focused(w))
    {
        s.settings.cursor = Some(Focus::Language);
    }
    match k.key.as_str() {
        "escape" => super::close(s, w, cx),
        "tab" => {
            let controls = if s.settings.tab == Tab::Updates {
                updates::controls(s, cx)
            } else {
                Vec::new()
            };
            s.settings.cycle(k.modifiers.shift, s.locked(), &controls);
            s.settings.focus(w);
        }
        "up" | "down" | "left" | "right" => {
            s.settings.move_tab(matches!(k.key.as_str(), "left" | "up"));
            s.settings.focus(w);
        }
        "pageup" | "pagedown" | "home" | "end" if s.settings.tab == Tab::Updates => {
            let scroll = &s.settings.notes_scroll;
            let mut offset = scroll.offset();
            offset.y = match k.key.as_str() {
                "pageup" => offset.y + scroll.bounds().size.height,
                "pagedown" => offset.y - scroll.bounds().size.height,
                "home" => gpui::px(0.),
                _ => -scroll.max_offset().height,
            };
            scroll.set_offset(offset);
        }
        "space" | "enter" => {
            if let Some(target) = s.settings.cursor {
                activate(s, target, w, cx);
            }
        }
        _ => return,
    }
    cx.stop_propagation();
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notice_targets_updates_only_for_the_next_open() {
        let mut state = State::default();
        state.begin(None);
        assert_eq!(state.tab, Tab::General);
        state.next_tab = Tab::Updates;
        state.begin(None);
        assert_eq!(state.tab, Tab::Updates);
        state.begin(None);
        assert_eq!(state.tab, Tab::General);
        assert_eq!(state.cursor, None);
    }

    #[test]
    fn only_an_inactive_updates_tab_can_have_a_dot() {
        for active in Tab::ALL {
            for tab in Tab::ALL {
                assert!(!tab.show_dot(active, false));
                assert_eq!(
                    tab.show_dot(active, true),
                    tab == Tab::Updates && active != Tab::Updates
                );
            }
        }
    }

    #[test]
    fn switch_tabs_in_both_directions() {
        let mut state = State::default();
        for tab in [Tab::Updates, Tab::About, Tab::General] {
            state.move_tab(false);
            assert_eq!(state.cursor, Some(Focus::Tab(tab)));
            assert_eq!(state.tab, tab);
        }
        state.move_tab(true);
        assert_eq!(state.tab, Tab::About);
    }

    #[test]
    fn keyboard_focus_cycles_visible_actions_and_skips_disabled_actions() {
        let mut state = State::default();
        for target in [
            Focus::Tab(Tab::General),
            Focus::Language,
            Focus::Replay,
            Focus::Close,
        ] {
            state.cycle(false, false, &[]);
            assert_eq!(state.cursor, Some(target));
        }
        state.cycle(true, true, &[]);
        assert_eq!(state.cursor, Some(Focus::Language));
        state.move_tab(false);
        state.cycle(false, false, &[Control::Automatic, Control::Check]);
        assert_eq!(state.cursor, Some(Focus::Update(Control::Automatic)));
        state.move_tab(false);
        state.cycle(true, false, &[]);
        assert_eq!(state.cursor, Some(Focus::Close));
    }

    #[test]
    fn selecting_language_applies_once_without_touching_other_preferences() {
        use amm_domain::i18n::Locale;
        let mut prefs = Settings {
            language: "ko".into(),
            auto_update: false,
            ..Default::default()
        };
        assert_eq!(index(&prefs), 1);
        for (i, label) in [(2, "General"), (4, "常规"), (3, "General"), (1, "일반")] {
            assert!(choose(&mut prefs, i));
            assert_eq!(index(&prefs), i);
            assert_eq!(
                Locale::new(&prefs.language, None).t(Tab::General.label()),
                label
            );
            assert!(!choose(&mut prefs, i));
            assert!(!prefs.auto_update);
        }
        assert!(choose(&mut prefs, 0));
        assert!(!choose(&mut prefs, LANGS.len()));
        assert_eq!(prefs.language, "system");
    }
}
