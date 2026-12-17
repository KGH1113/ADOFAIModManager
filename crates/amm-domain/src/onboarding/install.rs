//! The wording of the install step: one notice, picked from what the game and the UMM job say.
use crate::{
    Platform,
    engine::LaunchState,
    game::{
        Installation,
        installation::manual_reason_key,
        umm::{Kind, Step as InstallStep, UmmUpdate},
    },
};

/// UMM is installed but older than the one the app carries.
pub fn outdated(g: &Installation) -> bool {
    g.welcome_action() == Some(Kind::Update)
}

/// The i18n key of the one line under the install step's title.
pub fn notice(g: &Installation, update: &UmmUpdate, platform: Platform) -> &'static str {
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
