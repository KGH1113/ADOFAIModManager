use super::*;
use crate::pages::installation;
use amm_models::installation::{
    LaunchState, manual_reason_key,
    umm::{Dialog, Kind, Phase, Source, Step as InstallStep, UmmUpdate},
};

pub(super) fn outdated(g: &Installation) -> bool {
    g.welcome_action() == Some(Kind::Update)
}
pub(super) fn update(s: &mut Shell, cx: &mut Context<Shell>) -> AnyElement {
    installation::update_button(s, cx)
}

fn notice(g: &Installation, update: &UmmUpdate, platform: Platform) -> &'static str {
    if let Some(step) = update.step {
        return match step {
            InstallStep::Quit => "onboarding.install.progress.quit",
            InstallStep::Relaunch => "onboarding.install.progress.relaunch",
            InstallStep::Install => match update.kind {
                Kind::Update => "onboarding.install.progress.update",
                Kind::Option => "onboarding.install.progress.option",
                _ => "onboarding.install.progress.install",
            },
        };
    }
    if outdated(g) {
        return "onboarding.install.outdated";
    }
    if g.kept() {
        return "onboarding.launch.kept";
    }
    let Some(l) = g.launch.as_ref().filter(|l| l.required) else {
        return "onboarding.install.subtitle";
    };
    if g.installed && l.needs_option() && !g.patched() {
        return if l.state != LaunchState::Unknown {
            "onboarding.launch.noMods"
        } else if l.account_ambiguous {
            "launch.unknown.subtitle"
        } else {
            manual_reason_key(l.reason.as_deref())
        };
    }
    if g.installed && !l.needs_option() {
        if l.proton {
            "onboarding.install.doneSteam.proton"
        } else if platform == Platform::Linux {
            "onboarding.install.doneSteam.linux"
        } else {
            "onboarding.install.doneSteam.macos"
        }
    } else {
        "onboarding.install.subtitleSteam"
    }
}
fn actions(s: &mut Shell, g: &Installation, cx: &mut Context<Shell>) -> Div {
    let u_state = &s.installation.manager.update;
    let mut line = row().gap(u(20.)).justify_end().mt(u(20.)).min_h(u(36.));
    let pending = u_state.phase == Phase::Updating;
    if u_state.steam_not_back && !pending {
        line = line.child(
            row()
                .flex_1()
                .gap(u(8.))
                .child(icon("alert", 16., WARNING))
                .child(muted(s.t("onboarding.launch.steamNotBack")).text_color(rgb(WARNING)))
                .child(button(
                    "reopen-steam",
                    Variant::Secondary,
                    ButtonSize::Small,
                    None,
                    s.t("onboarding.launch.openSteam"),
                    !s.locked(),
                    cx.listener(|s, _, _, cx| s.reopen_steam(cx)),
                )),
        );
    }
    if u_state.step == Some(InstallStep::Quit) {
        line.child(button(
            "cancel-quit",
            Variant::Secondary,
            ButtonSize::Normal,
            None,
            s.t("common.cancel"),
            true,
            cx.listener(|s, _, _, cx| s.cancel_steam_quit(cx)),
        ))
    } else if outdated(g) {
        line.child(button(
            "continue-old",
            Variant::Secondary,
            ButtonSize::Normal,
            None,
            s.t("onboarding.continue"),
            !s.locked(),
            cx.listener(|s, _, _, cx| send(s, Event::Next, cx)),
        ))
        .child(update(s, cx))
    } else if g.can_continue(s.onboarding.manual_seen) {
        line.child(
            row()
                .gap(u(8.))
                .text_size(u(12.))
                .text_color(rgb(SUCCESS))
                .child(icon("check", 18., SUCCESS))
                .child(s.t("onboarding.mods.installed")),
        )
        .child(advance(
            s,
            cx,
            "onboarding.continue",
            Event::Next,
            Variant::Primary,
        ))
    } else {
        let (kind, glyph, key) = if g.installed {
            let l = g.launch.as_ref();
            (
                Kind::Option,
                "sliders",
                if pending {
                    "launch.running"
                } else if l.is_some_and(|l| l.account_ambiguous) {
                    "launch.account.choose"
                } else if l.is_some_and(|l| l.writable()) {
                    "launch.action.add"
                } else {
                    "launch.action.howTo"
                },
            )
        } else {
            (Kind::Install, "download", "onboarding.umm.install")
        };
        line.child(button(
            "welcome-install",
            Variant::Primary,
            ButtonSize::Normal,
            Some(if pending { "loading" } else { glyph }),
            s.t(key),
            !s.locked() && g.detected && !g.game_running && s.status_task.is_none(),
            cx.listener(move |s, _, _, cx| s.start_umm(Source::Page, kind, false, cx)),
        ))
    }
}
pub(super) fn render(
    s: &mut Shell,
    g: &Installation,
    a: Area,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    s.installation.on_manual_continue = Some(continue_installation);
    let state = &s.installation.manager.update;
    s.onboarding.manual_seen |= state.dialog == Some(Dialog::Manual);
    let key = notice(g, state, platform(s));
    let line = description(s, key)
        .h(u(if s.compact { 44. } else { 48. }))
        .mb(u(if s.compact { 14. } else { 24. }));
    let card = installation::compact_card(s, w, cx);
    let buttons = actions(s, g, cx);
    scroll_area("welcome-installation")
        .child(
            column()
                .w(u(690.))
                .mx_auto()
                .pt(u(((a.height - 668.) / 2.).max(0.)))
                .child(heading(s.t("onboarding.install.title"), a.title))
                .child(line)
                .child(card)
                .child(buttons),
        )
        .into_any_element()
}
