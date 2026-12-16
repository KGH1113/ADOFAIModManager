use super::{
    State, act,
    view::{DOWNLOAD_PAGE, Display, LAST_APPIMAGE, message, migration_link},
};
use crate::{
    PRODUCT,
    pages::settings::{RULE, labels, ring},
    platform,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_effects::updater::{
    AUTO_UPDATE_HINT_KEY, AUTO_UPDATE_KEY, LinuxPackage, NOTES_KEY, NOTIFY_HINT_KEY, NOTIFY_KEY,
    Phase,
};
use gpui::{prelude::*, *};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Restart,
    Download,
    Retry,
    Migration,
    Automatic,
    Notify,
    Check,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Known(u8),
    Indeterminate,
}

impl Progress {
    fn from_bytes(progress: Option<(u64, Option<u64>)>) -> Self {
        match progress {
            Some((done, Some(total))) if total > 0 => {
                Self::Known(((u128::from(done) * 100 / u128::from(total)).min(100)) as u8)
            }
            _ => Self::Indeterminate,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Panel {
    spinner: bool,
    progress: Option<Progress>,
    action: Option<Control>,
    can_check: bool,
    notes: bool,
}

// The second sentence in the legacy hint points to a button below the row.
fn automatic_hint(hint: &str) -> &str {
    hint.split_inclusive(['.', '。']).next().unwrap_or_default()
}

fn has_indicator(phase: Phase) -> bool {
    matches!(phase, Phase::Available | Phase::Downloading | Phase::Ready)
}

impl Panel {
    fn new(d: &Display) -> Self {
        let failed = d.status == "updates.error";
        Self {
            spinner: d.phase == Phase::Checking,
            progress: (d.phase == Phase::Downloading).then(|| Progress::from_bytes(d.progress)),
            action: if failed {
                Some(Control::Retry)
            } else if d.phase == Phase::Ready {
                Some(Control::Restart)
            } else if d.phase == Phase::Available {
                Some(Control::Download)
            } else {
                None
            },
            // The controller also disallows a new check while a verified release is staged.
            can_check: d.enabled && matches!(d.phase, Phase::Idle | Phase::Error),
            notes: has_indicator(d.phase) && d.notes.is_some(),
        }
    }
}

impl State {
    pub(crate) fn show_indicator(&self, cx: &App) -> bool {
        has_indicator(self.display(cx).phase)
    }
    fn password_notice(&self) -> bool {
        matches!(
            super::PACKAGE.installed,
            Some(LinuxPackage::Deb | LinuxPackage::Rpm)
        ) || matches!(self.preview.as_deref(), Some("63-linux" | "61-linux"))
    }
}

pub(crate) fn controls(s: &Shell, cx: &App) -> Vec<Control> {
    let d = s.updates.display(cx);
    let panel = Panel::new(&d);
    panel.controls(d.enabled, s.updates.appimage)
}

impl Panel {
    fn controls(&self, enabled: bool, appimage: bool) -> Vec<Control> {
        let mut controls = Vec::new();
        if let Some(control) = self.action
            && enabled
        {
            controls.push(control)
        }
        if appimage {
            controls.push(Control::Migration)
        }
        controls.push(Control::Automatic);
        controls.push(Control::Notify);
        if self.can_check {
            controls.push(Control::Check)
        }
        controls
    }
}

pub(crate) fn activate_control(s: &mut Shell, control: Control, cx: &mut Context<Shell>) {
    // Both keyboard and pointer actions revalidate against the current phase.
    if !controls(s, cx).contains(&control) {
        return;
    }
    match control {
        Control::Automatic => {
            s.prefs.auto_update = !s.prefs.auto_update;
            s.save_preferences(cx);
        }
        Control::Notify => {
            s.prefs.update_notify = !s.prefs.update_notify;
            s.save_preferences(cx);
        }
        Control::Migration => {
            let _ = platform::open_external(cx, DOWNLOAD_PAGE);
        }
        Control::Restart | Control::Download | Control::Retry | Control::Check => act(s, false, cx),
    }
}

fn click(
    control: Control,
    cx: &Context<Shell>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |s, _, _, cx| activate_control(s, control, cx))
}

fn track(progress: Progress) -> Div {
    let bar = div().h_full().rounded(u(2.)).bg(rgb(PRIMARY));
    let track = div()
        .mt(u(8.))
        .flex_shrink_0()
        .h(u(4.))
        .rounded(u(2.))
        .bg(rgb(0x2c2c2c))
        .overflow_hidden();
    match progress {
        Progress::Known(value) => track.child(bar.w(relative(f32::from(value) / 100.))),
        Progress::Indeterminate => track.child(bar.w(relative(0.32)).with_animation(
            "download-pending",
            Animation::new(Duration::from_millis(1600)).repeat(),
            |e, t| e.ml(relative(0.68 * (1. - (2. * t - 1.).abs()))),
        )),
    }
}

fn status(
    s: &Shell,
    d: &Display,
    panel: &Panel,
    focused: Option<Control>,
    cx: &Context<Shell>,
) -> Div {
    let mut line = row()
        .mt(u(10.))
        .min_h(u(36.))
        .flex_shrink_0()
        .gap(u(16.))
        .text_size(u(14.))
        .line_height(u(20.))
        .text_color(rgb(0xd4d4d4))
        .when(panel.spinner, |e| {
            e.child(icon("loading", 16., MUTED).with_animation(
                "checking-update",
                Animation::new(Duration::from_millis(950)).repeat(),
                |icon, t| icon.with_transformation(Transformation::rotate(percentage(t))),
            ))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(message(s, d.status, d.version.as_deref())),
        );
    if let Some(Progress::Known(value)) = panel.progress {
        line = line.child(muted(format!("{value}%")).flex_shrink_0());
    }
    if let Some(control) = panel.action {
        let restart = matches!(control, Control::Restart | Control::Download);
        let action = button(
            "settings-update-action",
            if restart {
                Variant::Primary
            } else {
                Variant::Secondary
            },
            ButtonSize::Normal,
            None,
            "",
            d.enabled,
            click(control, cx),
        )
        .pl(u(12.))
        .pr(u(14.))
        .when(restart, |b| {
            b.font_weight(FontWeight::BOLD).child(icon(
                if control == Control::Download {
                    "download"
                } else {
                    "refresh"
                },
                15.,
                PRIMARY_TEXT,
            ))
        })
        .child(s.t(match control {
            Control::Restart => "updates.restart",
            Control::Download => "updates.download",
            _ => "updates.retry",
        }));
        line = line.child(ring(action, focused == Some(control)));
    }
    line
}

fn toggle(
    id: &'static str,
    checked: bool,
    label: String,
    hint: String,
    focused: bool,
    control: Control,
    cx: &Context<Shell>,
) -> Stateful<Div> {
    row()
        .id(id)
        .min_w_0()
        .items_start()
        .gap(u(12.))
        .cursor_pointer()
        .child(
            checkbox(SharedString::from(format!("{id}-box")), checked, true)
                .mt(u(1.))
                .size(u(20.))
                .rounded(u(5.))
                .when(focused, |e| {
                    e.child(
                        div()
                            .absolute()
                            .inset(u(-3.))
                            .border_1()
                            .border_color(rgb(RING))
                            .rounded(u(7.)),
                    )
                })
                .when(!checked, |e| e.bg(rgba(0)).border_color(rgba(0xffffff4d))),
        )
        .child(labels(label, hint))
        .on_click(click(control, cx))
}

fn preferences(s: &Shell, panel: &Panel, focused: Option<Control>, cx: &Context<Shell>) -> Div {
    let toggles = column()
        .min_w_0()
        .flex_1()
        .gap(u(12.))
        .child(toggle(
            "auto-update",
            s.prefs.auto_update,
            s.t(AUTO_UPDATE_KEY),
            automatic_hint(&s.t(AUTO_UPDATE_HINT_KEY)).to_owned(),
            focused == Some(Control::Automatic),
            Control::Automatic,
            cx,
        ))
        .child(toggle(
            "update-notify",
            s.prefs.update_notify,
            s.t(NOTIFY_KEY),
            s.t(NOTIFY_HINT_KEY),
            focused == Some(Control::Notify),
            Control::Notify,
            cx,
        ));
    let color = if panel.can_check {
        FOREGROUND
    } else {
        0x5c5c5c
    };
    let check = button(
        "manual-update",
        Variant::Secondary,
        ButtonSize::Small,
        None,
        "",
        panel.can_check,
        click(Control::Check, cx),
    )
    .h(u(34.))
    .pl(u(12.))
    .pr(u(14.))
    .opacity(1.)
    .text_size(u(13.))
    .font_weight(FontWeight::SEMIBOLD)
    .text_color(rgb(color))
    .child(icon("refresh", 14., color))
    .child(s.t("updates.check"));
    row()
        .items_end()
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgba(RULE))
        .pt(u(16.))
        .gap(u(16.))
        .child(toggles)
        .child(ring(check, focused == Some(Control::Check)))
}

pub(crate) fn settings(s: &Shell, focused: Option<Control>, cx: &Context<Shell>) -> Div {
    let d = s.updates.display(cx);
    let panel = Panel::new(&d);
    let mut top = column()
        .mt(u(18.))
        .flex_1()
        .min_h_0()
        .child(
            row()
                .flex_shrink_0()
                .justify_between()
                .gap(u(12.))
                .child(heading(PRODUCT, 14.))
                .child(muted(s.updates.running(cx))),
        )
        .child(status(s, &d, &panel, focused, cx))
        .children(panel.progress.map(track));
    if d.phase == Phase::Ready && s.updates.password_notice() {
        top = top.child(muted(s.t("updates.confirmAdmin")).mt(u(8.)).flex_shrink_0());
    }
    if s.updates.appimage {
        top = top.child(
            row()
                .flex_shrink_0()
                .mt(u(10.))
                .gap(u(12.))
                .child(
                    muted(message(s, "migration.settings", Some(LAST_APPIMAGE)))
                        .min_w_0()
                        .flex_1(),
                )
                .child(ring(
                    migration_link(s, true),
                    focused == Some(Control::Migration),
                )),
        );
    }
    if panel.notes
        && let Some(text) = d.notes
    {
        let label = d.version.as_ref().map_or_else(
            || s.t(NOTES_KEY),
            |version| format!("{} · {version}", s.t(NOTES_KEY)),
        );
        top = top.child(
            div()
                .mt(u(16.))
                .pt(u(14.))
                .pb(u(12.))
                .border_t_1()
                .border_color(rgba(RULE))
                .flex_1()
                .min_h_0()
                .child(
                    scroll_area("settings-notes")
                        .track_scroll(&s.settings.notes_scroll)
                        .child(muted(label).font_weight(FontWeight::SEMIBOLD))
                        .child(super::notes::render(text).mt(u(8.))),
                ),
        );
    }
    column()
        .flex_1()
        .min_h_0()
        .child(top)
        .child(preferences(s, &panel, focused, cx))
}

#[cfg(test)]
mod tests {
    use super::{
        AUTO_UPDATE_HINT_KEY, Control, Display, Panel, Progress, automatic_hint, has_indicator,
    };

    #[test]
    fn automatic_hint_uses_the_first_localized_sentence() {
        for lang in ["ko", "en", "es", "zh"] {
            let hint = amm_domain::i18n::Locale::new(lang, None).t(AUTO_UPDATE_HINT_KEY);
            let short = automatic_hint(&hint);
            assert!(short.ends_with(if lang == "zh" { '。' } else { '.' }));
            assert!(short.len() < hint.len());
        }
    }

    #[test]
    fn states_show_the_expected_status_and_valid_actions() {
        for (scene, key, spinner, indicator, progress, action, can_check) in [
            (
                "61-current",
                "updates.current",
                false,
                false,
                None,
                None,
                true,
            ),
            (
                "61-unchecked",
                "updates.hint",
                false,
                false,
                None,
                None,
                true,
            ),
            (
                "61-checking",
                "updates.checking",
                true,
                false,
                None,
                None,
                false,
            ),
            (
                "61-download",
                "updates.downloading",
                false,
                true,
                Some(Progress::Known(42)),
                None,
                false,
            ),
            (
                "61-unknown",
                "updates.downloading",
                false,
                true,
                Some(Progress::Indeterminate),
                None,
                false,
            ),
            (
                "61-ready",
                "updates.ready",
                false,
                true,
                None,
                Some(Control::Restart),
                false,
            ),
            (
                "61-installing",
                "updates.installing",
                false,
                false,
                None,
                None,
                false,
            ),
            (
                "61-error",
                "updates.error",
                false,
                false,
                None,
                Some(Control::Retry),
                true,
            ),
            (
                "61-retry",
                "updates.error",
                false,
                true,
                None,
                Some(Control::Retry),
                false,
            ),
        ] {
            let d = Display::fixture(scene, "ko", false);
            assert_eq!(d.status, key, "{scene}");
            assert_eq!(has_indicator(d.phase), indicator, "{scene}");
            assert_eq!(
                Panel::new(&d),
                Panel {
                    spinner,
                    progress,
                    action,
                    can_check,
                    notes: indicator
                },
                "{scene}"
            );
        }
    }

    #[test]
    fn release_notes_show_without_disclosure_and_do_not_reserve_empty_space() {
        for scene in ["61-ready", "61-download"] {
            let mut d = Display::fixture(scene, "ko", false);
            assert!(Panel::new(&d).notes);
            d.notes = None;
            assert!(!Panel::new(&d).notes);
            assert!(has_indicator(d.phase));
        }
    }

    #[test]
    fn disabled_updates_preserve_preferences_and_migration_actions() {
        let d = Display::fixture("61-disabled", "en", false);
        let panel = Panel::new(&d);
        assert_eq!(
            panel.controls(d.enabled, false),
            [Control::Automatic, Control::Notify]
        );
        assert_eq!(
            panel.controls(d.enabled, true),
            [Control::Migration, Control::Automatic, Control::Notify]
        );
    }

    #[test]
    fn restart_and_install_retry_respect_activity_locks() {
        for (scene, control) in [("61-ready", Control::Restart), ("61-retry", Control::Retry)] {
            for busy in [true, false] {
                let d = Display::fixture(scene, "ko", busy);
                let panel = Panel::new(&d);
                let controls = panel.controls(d.enabled, false);
                assert_eq!(controls.contains(&control), !busy);
                assert!(controls.contains(&Control::Automatic));
                assert!(!controls.contains(&Control::Check));
            }
        }
    }

    #[test]
    fn a_found_release_offers_download_and_marks_the_tab() {
        let d = Display::fixture("61-available", "ko", false);
        assert_eq!(d.status, "updates.available");
        assert!(has_indicator(d.phase));
        let panel = Panel::new(&d);
        assert_eq!(panel.action, Some(Control::Download));
        assert!(panel.notes && !panel.can_check);
        assert_eq!(
            panel.controls(d.enabled, false),
            [Control::Download, Control::Automatic, Control::Notify]
        );
        let text = amm_domain::i18n::Locale::new("ko", None)
            .format(d.status, &[("version", d.version.as_deref().unwrap())]);
        assert_eq!(text, "0.3.3 버전을 받을 수 있어요.");
    }

    #[test]
    fn idle_hints_follow_the_update_options() {
        for (scene, key) in [
            ("61-unchecked", "updates.hint"),
            ("61-notify", "updates.hintNotify"),
            ("61-manual", "updates.hintManual"),
        ] {
            let d = Display::fixture(scene, "ko", false);
            assert_eq!(d.status, key);
            assert!(Panel::new(&d).can_check);
        }
    }

    #[test]
    fn progress_handles_unknown_totals_rounding_and_overflow() {
        use Progress::{Indeterminate, Known};
        assert_eq!(Progress::from_bytes(None), Indeterminate);
        assert_eq!(Progress::from_bytes(Some((123, None))), Indeterminate);
        assert_eq!(Progress::from_bytes(Some((123, Some(0)))), Indeterminate);
        assert_eq!(Progress::from_bytes(Some((5, Some(12)))), Known(41));
        assert_eq!(Progress::from_bytes(Some((999, Some(1000)))), Known(99));
        assert_eq!(Progress::from_bytes(Some((u64::MAX, Some(1)))), Known(100));
    }
}
