//! Settings are mounted by the root view for both the keyboard and sidebar paths.
//! Only the title-strip notice requests a different initial tab.
mod input;
mod view_state;
use crate::{
    PRODUCT,
    store::Store,
    ui::{theme::*, *},
    views::app_update,
};
use amm_domain::{Action, settings, ui};
use gpui::{prelude::*, *};
use input::Focus;
pub use input::Tab;
pub use view_state::ViewState;

pub(crate) const RULE: u32 = 0xffffff14;

/// Open the dialog on the Updates tab, for the title-strip notice and the new-version toast.
pub(crate) fn open_updates(s: &mut Store, cx: &mut Context<Store>) {
    s.view.settings.show_updates_next();
    s.dispatch(Action::Ui(ui::Action::OpenSettings), cx);
}

/// Hand the focus back to what had it before the dialog opened.
fn restore_focus(s: &mut Store, window: &mut Window) {
    if let Some(focus) = s.view.settings.previous.take() {
        window.focus(&focus);
    }
}

fn close(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) {
    restore_focus(s, window);
    s.dispatch(Action::Ui(ui::Action::CloseSettings), cx);
}

fn activate(s: &mut Store, target: Focus, window: &mut Window, cx: &mut Context<Store>) {
    match target {
        Focus::Tab(tab) => {
            s.view.settings.tab = tab;
            s.view.settings.focus(window);
        }
        Focus::Language => s.view.settings.focus(window),
        Focus::Replay if !s.locked() => {
            // The flow closes the dialog; the guide opens in the store.
            restore_focus(s, window);
            s.dispatch(Action::Settings(settings::Action::Replay), cx);
        }
        Focus::Replay => {}
        Focus::Close => close(s, window, cx),
        Focus::Update(control) => app_update::activate_control(s, control, cx),
    }
    cx.notify();
}

fn click(
    target: Focus,
    cx: &Context<Store>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |s, _, window, cx| {
        s.view.settings.cursor = None;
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

fn navigation(s: &Store, cx: &Context<Store>) -> Div {
    let dot = app_update::show_indicator(s);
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
            let selected = tab == s.view.settings.tab;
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
            .when(tab.show_dot(s.view.settings.tab, dot), |e| {
                e.child(
                    div()
                        .size(u(6.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(PRIMARY)),
                )
            })
            .on_click(click(target, cx));
            ring(el, s.view.settings.cursor == Some(target))
        }))
}

fn languages(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> Stateful<Div> {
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
        input::index(&s.app.settings.prefs),
        SelectLayout::Dialog,
        window,
        cx,
        move |i, _, cx| {
            let _ = weak.update(cx, |s, cx| {
                s.dispatch(Action::Settings(settings::Action::ChooseLanguage(i)), cx);
            });
        },
    );
    s.view.settings.language = Some(focus);
    ring(field, s.view.settings.cursor == Some(Focus::Language))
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

fn general(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> Div {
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
                .child(ring(replay, s.view.settings.cursor == Some(Focus::Replay))),
        )
}

fn about(s: &Store) -> Div {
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
                .child(muted(s.app.app_update.running.to_string())),
        )
}

pub fn render(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    // Keyed state is dropped when the dialog leaves the tree, including on the root view's Esc.
    let focus = window.use_keyed_state("settings-session", cx, |w, cx| {
        s.view.settings.begin(w.focused(cx));
        let handle = cx.focus_handle();
        w.focus(&handle);
        handle
    });
    s.view.settings.dialog = Some(focus.read(cx).clone());
    s.view.settings.language = None;
    let tab = s.view.settings.tab;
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
            let focused = match s.view.settings.cursor {
                Some(Focus::Update(c)) => Some(c),
                _ => None,
            };
            app_update::settings(s, focused, cx)
        }
        Tab::About => about(s),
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
                .child(ring(
                    close_button,
                    s.view.settings.cursor == Some(Focus::Close),
                )),
        )
        .child(content);
    let dialog = row()
        .id("settings-panel")
        .track_focus(focus.read(cx))
        .on_key_down(cx.listener(input::key_down))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|s, _, _, cx| {
                if s.view.settings.cursor.take().is_some() {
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
