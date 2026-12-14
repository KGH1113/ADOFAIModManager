use crate::{
    pages::Page,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_models::installation::{
    failure::short_version,
    umm::{Kind, Phase, Source, Step},
};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn umm_notice(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.installation.notice = Some((
            key,
            cx.spawn(async move |this, cx| {
                Timer::after(std::time::Duration::from_millis(
                    amm_models::installation::umm::DONE_MS,
                ))
                .await;
                let _ = this.update(cx, |s, cx| {
                    s.installation.notice = None;
                    cx.notify();
                });
            }),
        ));
        cx.notify();
    }
}
fn toast_kind(s: &Shell) -> Option<Kind> {
    let m = &s.installation.manager;
    let page = match s.page {
        Page::Installation => amm_models::Page::Install,
        Page::Catalog => amm_models::Page::Catalog,
        Page::Mods => amm_models::Page::Mods,
        Page::Logs => amm_models::Page::Logs,
    };
    m.update.toast(m.game.as_ref()?, page, s.onboarding_open)
}

pub fn has_status(s: &Shell) -> bool {
    !s.onboarding_open && (s.installation.manager.launch.failed || toast_kind(s).is_some())
}
pub(crate) fn status_bar(s: &Shell, cx: &mut Context<Shell>) -> Option<Div> {
    let toast = update_toast(s, cx);
    let done = s.installation.notice.as_ref().map(|(key, _)| {
        row()
            .bg(rgb(POPOVER))
            .rounded(u(14.))
            .border_1()
            .border_color(rgba(INPUT))
            .gap(u(10.))
            .px(u(18.))
            .py(u(8.))
            .child(icon("check", 16., FOREGROUND))
            .child(div().text_size(u(12.)).child(s.t(key)))
    });
    let status = toast.or(done)?;
    Some(
        column()
            .items_center()
            .flex_shrink_0()
            .pt(u(4.))
            .pb(u(if s.compact { 12. } else { 22. }))
            .gap(u(6.))
            .child(status),
    )
}
fn update_toast(s: &Shell, cx: &mut Context<Shell>) -> Option<Div> {
    let m = &s.installation.manager;
    let game = m.game.as_ref()?;
    let update = &m.update;
    let kind = toast_kind(s);
    let enabled = !s.installation_locked() && !game.game_running;
    let mut actions = row().gap(u(4.)).ml(u(10.));
    let (glyph, color, title, hint) = match (kind, update.phase) {
        (None, _) if m.launch.failed => {
            actions = actions
                .child(button(
                    "launch-error-dismiss",
                    Variant::Ghost,
                    ButtonSize::Small,
                    None,
                    s.t("common.close"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        s.installation.manager.launch.failed = false;
                        cx.notify();
                    }),
                ))
                .child(button(
                    "launch-error-retry",
                    Variant::Primary,
                    ButtonSize::Small,
                    None,
                    s.t("umm.action.retry"),
                    enabled,
                    cx.listener(|s, _, _, cx| s.start_launch(cx)),
                ));
            (
                "alert",
                WARNING,
                "launch.toast.failedTitle",
                s.t("launch.toast.failedHint"),
            )
        }
        (None, _) => return None,
        (Some(k), Phase::Failed) => {
            let failure = update.failure.as_ref()?;
            actions = actions
                .child(button(
                    "umm-solution",
                    Variant::Primary,
                    ButtonSize::Small,
                    None,
                    s.t("umm.update.solution"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        s.installation.manager.update.details_open = true;
                        cx.notify();
                    }),
                ))
                .child(icon_button(
                    "umm-dismiss",
                    "close",
                    s.t("umm.update.close"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        s.installation.manager.update.dismiss();
                        cx.notify();
                    }),
                ));
            (
                "alert",
                WARNING,
                super::failure::eyebrow(k, true),
                s.t(&format!(
                    "{}.toast",
                    failure.guide(s.installation.platform()).key
                )),
            )
        }
        (Some(k), Phase::Updating) => {
            let key = match update.step {
                Some(Step::Quit) => "launch.toast.quitting",
                Some(Step::Relaunch) => "launch.toast.relaunching",
                _ if k == Kind::Option => "launch.running",
                _ => "umm.update.updatingTitle",
            };
            (
                "loading",
                BRAND_TEXT,
                key,
                s.t(if update.step == Some(Step::Quit) {
                    "launch.toast.quittingHint"
                } else {
                    "umm.update.updatingHint"
                }),
            )
        }
        (Some(k), Phase::Done) => (
            "check",
            SUCCESS,
            if k == Kind::Option {
                "launch.toast.optionDone"
            } else {
                "umm.update.doneTitle"
            },
            if game.launch.as_ref().is_some_and(|l| l.required) {
                s.t("launch.toast.steamHint")
            } else {
                short_version(game.version.as_deref()).to_owned()
            },
        ),
        (Some(k), Phase::Idle) => {
            let option = k == Kind::Option;
            actions = actions
                .child(button(
                    "umm-later",
                    Variant::Ghost,
                    ButtonSize::Small,
                    None,
                    s.t("umm.update.later"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        s.installation.manager.update.dismiss();
                        cx.notify();
                    }),
                ))
                .child(button(
                    "umm-now",
                    Variant::Primary,
                    ButtonSize::Small,
                    None,
                    s.t(if option {
                        "launch.toast.add"
                    } else {
                        "umm.update.now"
                    }),
                    enabled,
                    cx.listener(move |s, _, _, cx| s.start_umm(Source::Toast, k, false, cx)),
                ));
            if option && game.kept() {
                (
                    "sliders",
                    WARNING,
                    "launch.toast.keptTitle",
                    s.t("launch.toast.keptHint"),
                )
            } else if option {
                (
                    "sliders",
                    WARNING,
                    "launch.toast.missingTitle",
                    s.t("launch.toast.missingHint"),
                )
            } else {
                (
                    "download",
                    BRAND_TEXT,
                    "umm.update.title",
                    if game.game_running {
                        s.t("umm.update.closeGame")
                    } else {
                        game.update_description()
                    },
                )
            }
        }
    };
    let toast = row()
        .bg(rgb(POPOVER))
        .border_1()
        .border_color(rgba(INPUT))
        .rounded(u(14.))
        .shadow_lg()
        .pl(u(15.))
        .pr(u(8.))
        .py(u(8.))
        .min_h(u(50.))
        .gap(u(10.))
        .max_w(relative(0.96))
        .when_else(
            glyph == "loading",
            |el| el.child(super::spinner("toast-spinner", 17., color)),
            |el| el.child(icon(glyph, 17., color)),
        )
        .child(heading(s.t(title), 13.).flex_shrink_0())
        .child(
            muted(hint)
                .text_size(u(12.))
                .min_w_0()
                .line_height(u(17.))
                .when(game.game_running && kind == Some(Kind::Update), |e| {
                    e.text_color(rgb(WARNING))
                }),
        )
        .child(actions.flex_shrink_0());
    Some(toast)
}
