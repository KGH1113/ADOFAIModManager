//! Settings are mounted by the shell for both the keyboard and sidebar paths.
//! Only the title-strip notice requests a different initial tab.
mod input;
use crate::{
    PRODUCT,
    shell::Shell,
    ui::{theme::*, *},
    updates,
};
use gpui::{prelude::*, *};
use input::{Focus, Tab};

pub(crate) const RULE: u32 = 0xffffff14;

pub struct State {
    next_tab: Tab,
    tab: Tab,
    cursor: Option<Focus>,
    previous: Option<FocusHandle>,
    dialog: Option<FocusHandle>,
    language: Option<FocusHandle>,
    pub(crate) notes_scroll: ScrollHandle,
}

impl Default for State {
    fn default() -> Self {
        let next_tab = match updates::preview().as_deref() {
            Some("61-about") => Tab::About,
            Some("61-settings" | "61-general" | "61-language") => Tab::General,
            Some(scene)
                if scene.starts_with("61-")
                    || matches!(scene, "63-settings" | "63-check-error" | "64-settings") =>
            {
                Tab::Updates
            }
            _ => Tab::General,
        };
        Self {
            next_tab,
            tab: Tab::General,
            cursor: None,
            previous: None,
            dialog: None,
            language: None,
            notes_scroll: ScrollHandle::new(),
        }
    }
}

pub(crate) fn open_updates(s: &mut Shell, cx: &mut Context<Shell>) {
    s.settings.next_tab = Tab::Updates;
    s.settings_open = true;
    cx.notify();
}

fn close(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    s.settings_open = false;
    if let Some(focus) = s.settings.previous.take() {
        window.focus(&focus);
    }
    cx.notify();
}

fn activate(s: &mut Shell, target: Focus, window: &mut Window, cx: &mut Context<Shell>) {
    match target {
        Focus::Tab(tab) => {
            s.settings.tab = tab;
            s.settings.focus(window);
        }
        Focus::Language => s.settings.focus(window),
        Focus::Replay if !s.locked() => {
            close(s, window, cx);
            crate::pages::onboarding::replay(s, cx);
        }
        Focus::Replay => {}
        Focus::Close => close(s, window, cx),
        Focus::Update(control) => updates::activate_control(s, control, cx),
    }
    cx.notify();
}

fn click(
    target: Focus,
    cx: &Context<Shell>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |s, _, window, cx| {
        s.settings.cursor = None;
        activate(s, target, window, cx);
    })
}

pub(crate) fn ring(el: Stateful<Div>, focused: bool) -> Stateful<Div> {
    // Overlaying the ring keeps each control at its original size.
    el.when(focused, |e| {
        e.child(
            div()
                .absolute()
                .inset_0()
                .rounded(u(9.))
                .border_1()
                .border_color(rgb(RING)),
        )
    })
}

fn navigation(s: &Shell, cx: &Context<Shell>) -> Div {
    let dot = s.updates.show_indicator(cx);
    column()
        .w(u(188.))
        .h_full()
        .flex_shrink_0()
        .py(u(22.))
        .px(u(12.))
        .gap(u(4.))
        .border_r_1()
        .border_color(rgba(0xffffff0f))
        .rounded_l(u(19.))
        .bg(rgb(SIDEBAR))
        .child(heading(s.t("settings.title"), 17.).px(u(12.)).pb(u(14.)))
        .children(Tab::ALL.map(|tab| {
            let selected = tab == s.settings.tab;
            let target = Focus::Tab(tab);
            let glyph = match tab {
                Tab::General => "settingsGeneral",
                Tab::Updates => "settingsUpdates",
                Tab::About => "info",
            };
            let el = sidebar_item(
                tab.label(),
                selected,
                icon(glyph, 17., if selected { PRIMARY_TEXT } else { MUTED }),
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .child(s.t(tab.label())),
            )
            .text_size(u(14.))
            .when(!selected, |e| e.text_color(rgb(0xe5e5e5)))
            .when(tab.show_dot(s.settings.tab, dot), |e| {
                e.child(
                    div()
                        .size(u(6.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(PRIMARY)),
                )
            })
            .on_click(click(target, cx));
            ring(el, s.settings.cursor == Some(target))
        }))
}

fn languages(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> Stateful<Div> {
    let labels = vec![
        s.t("settings.system"),
        "한국어".into(),
        "English".into(),
        "Español (Latinoamérica)".into(),
        "简体中文".into(),
    ];
    let weak = cx.weak_entity();
    let (field, focus) = select_with_focus(
        "settings-language",
        labels,
        input::index(&s.prefs),
        SelectLayout::Dialog,
        window,
        cx,
        move |i, _, cx| {
            let _ = weak.update(cx, |s, cx| {
                if input::choose(&mut s.prefs, i) {
                    s.save_preferences(cx);
                }
            });
        },
    );
    s.settings.language = Some(focus);
    ring(field, s.settings.cursor == Some(Focus::Language))
}

fn divider() -> Div {
    div().h(px(1.)).flex_shrink_0().bg(rgba(RULE))
}

pub(crate) fn labels(title: String, subtitle: String) -> Div {
    column()
        .min_w_0()
        .flex_1()
        .gap(u(4.))
        .child(heading(title, 14.))
        .child(muted(subtitle).line_height(u(19.5)))
}

fn general(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> Div {
    let replay = button(
        "replay",
        Variant::Secondary,
        ButtonSize::Small,
        None,
        s.t("settings.replay"),
        !s.locked(),
        click(Focus::Replay, cx),
    )
    .h(u(34.))
    .text_size(u(13.))
    .font_weight(FontWeight::SEMIBOLD)
    .pl(u(14.))
    .pr(u(10.))
    .gap(u(6.))
    .child(icon("right", 12., FOREGROUND));
    column()
        .mt(u(14.))
        .child(
            row()
                .min_h(u(66.))
                .gap(u(16.))
                .child(labels(
                    s.t("settings.language"),
                    s.t("settings.languageHint"),
                ))
                .child(languages(s, window, cx)),
        )
        .child(divider())
        .child(
            row()
                .min_h(u(72.))
                .gap(u(16.))
                .child(labels(
                    s.t("onboarding.settings.welcome"),
                    s.t("settings.welcomeHint"),
                ))
                .child(ring(replay, s.settings.cursor == Some(Focus::Replay))),
        )
}

fn about(s: &Shell, cx: &App) -> Div {
    column()
        .mt(u(18.))
        .child(heading(PRODUCT, 15.))
        .child(muted(s.t("settings.aboutHint")).mt(u(6.)))
        .child(divider().mt(u(18.)))
        .child(
            row()
                .min_h(u(52.))
                .justify_between()
                .gap(u(16.))
                .child(heading(s.t("catalog.version"), 14.))
                .child(muted(s.updates.running(cx))),
        )
}

pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    // Keyed state is dropped when the dialog leaves the tree, including on shell Esc.
    let focus = window.use_keyed_state("settings-session", cx, |w, cx| {
        s.settings.begin(w.focused(cx));
        let handle = cx.focus_handle();
        w.focus(&handle);
        handle
    });
    s.settings.dialog = Some(focus.read(cx).clone());
    s.settings.language = None;
    let tab = s.settings.tab;
    let close_button = icon_button(
        "settings-close",
        "close",
        s.t("common.close"),
        true,
        click(Focus::Close, cx),
    )
    .mr(u(-4.))
    .size(u(28.))
    .rounded(u(8.));
    let content = match tab {
        Tab::General => general(s, window, cx),
        Tab::Updates => {
            let focused = match s.settings.cursor {
                Some(Focus::Update(c)) => Some(c),
                _ => None,
            };
            updates::settings(s, focused, cx)
        }
        Tab::About => about(s, cx),
    };
    let right = column()
        .h_full()
        .flex_1()
        .min_w_0()
        .pt(u(22.))
        .px(u(28.))
        .pb(u(24.))
        .child(
            row()
                .flex_shrink_0()
                .justify_between()
                .child(heading(s.t(tab.label()), 20.).font_weight(FontWeight::BOLD))
                .child(ring(close_button, s.settings.cursor == Some(Focus::Close))),
        )
        .child(content);
    let dialog = row()
        .id("settings-panel")
        .track_focus(focus.read(cx))
        .on_key_down(cx.listener(input::key_down))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|s, _, _, cx| {
                if s.settings.cursor.take().is_some() {
                    cx.notify();
                }
            }),
        )
        .occlude()
        .overflow_hidden()
        .w(u(720.))
        .h(u(464.))
        .max_w(relative(0.96))
        .max_h(relative(0.96))
        .rounded(u(20.))
        .border_1()
        .border_color(rgba(0xffffff1f))
        .bg(rgb(0x1e1e1e))
        .shadow_xl()
        .child(navigation(s, cx))
        .child(right);
    row()
        .absolute()
        .inset_0()
        .occlude()
        .justify_center()
        .bg(rgba(0x00000099))
        .child(
            div()
                .id("settings-backdrop")
                .absolute()
                .inset_0()
                .on_click(click(Focus::Close, cx)),
        )
        .child(dialog)
        .into_any_element()
}
