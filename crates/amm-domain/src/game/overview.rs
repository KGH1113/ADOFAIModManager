//! 설치 카드, Steam 옵션 행 및 첫 실행 화면의 표시 조건.
use super::{
    installation::{Installation, manual_reason_key},
    umm::{Kind, Phase, UmmUpdate},
};
use crate::{
    Platform,
    engine::{InjectionMethod, LaunchState},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    Account,
    HowTo,
    Add,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchRow {
    pub text: &'static str,
    pub action: Option<RowAction>,
}
impl Installation {
    pub fn launch_row(&self, phase: Phase) -> Option<LaunchRow> {
        let l = self.launch.as_ref().filter(|l| l.required)?;
        let open = phase == Phase::Idle && l.steam_running;
        let only = self.installed && (!self.update_available || self.assembly_patch_kept);
        let (text, action) = if l.state == LaunchState::Set {
            ("launch.row.set", None)
        } else if l.account_ambiguous && only {
            ("launch.unknown.row", Some(RowAction::Account))
        } else if !l.writable() {
            if self.installed {
                ("launch.row.manual", Some(RowAction::HowTo))
            } else {
                ("launch.row.manualLater", None)
            }
        } else if only {
            (
                if open {
                    "launch.row.missingSteam"
                } else {
                    "launch.row.missing"
                },
                Some(RowAction::Add),
            )
        } else {
            (
                match (self.installed, open) {
                    (true, true) => "launch.row.pendingSteam",
                    (true, false) => "launch.row.pending",
                    (false, true) => "launch.row.pendingInstallSteam",
                    _ => "launch.row.pendingInstall",
                },
                None,
            )
        };
        Some(LaunchRow { text, action })
    }
    pub fn welcome_action(&self) -> Option<Kind> {
        if !self.installed {
            Some(Kind::Install)
        } else if self.update_available && !self.kept() {
            Some(Kind::Update)
        } else if self.needs_option() {
            Some(Kind::Option)
        } else {
            None
        }
    }
    pub fn can_continue(&self, manual_seen: bool) -> bool {
        self.welcome_action().is_none()
            || self.kept()
            || (self.installed && self.needs_option() && manual_seen)
    }
    pub fn summary_key(&self) -> &'static str {
        if !self.installed {
            return "install.notInstalled";
        }
        match self.injection {
            InjectionMethod::Both => "install.installedWith.both",
            InjectionMethod::Assembly => "install.installedWith.assembly",
            InjectionMethod::Doorstop => "install.installedWith.doorstop",
            InjectionMethod::None if self.doorstop_installed => "install.installedWith.doorstop",
            _ => "onboarding.mods.installed",
        }
    }
    pub fn warning_key(&self, update: &UmmUpdate) -> Option<&str> {
        if update.restore_inexact && update.after_install() {
            Some("launch.restore.body")
        } else if self.injection == InjectionMethod::Both {
            Some("install.bothMethods")
        } else {
            self.warning
                .as_deref()
                .filter(|w| self.installed && w.contains("Config.xml"))
        }
    }
    pub fn overview(&self, update: &UmmUpdate, platform: Platform) -> (&'static str, &'static str) {
        let launch = self.launch.as_ref();
        let required = launch.is_some_and(|l| l.required);
        if !self.installed {
            return ("manager.connect.title", "manager.connect.subtitle");
        }
        if update.after_install()
            && !self.update_available
            && launch.is_some_and(|l| l.required && l.state == LaunchState::Set)
        {
            return (
                "launch.done.title",
                if launch.unwrap().proton {
                    "launch.done.subtitle.proton"
                } else if platform == Platform::Linux {
                    "launch.done.subtitle.linux"
                } else {
                    "launch.done.subtitle.macos"
                },
            );
        }
        if self.kept() {
            return ("launch.kept.title", "launch.kept.subtitle");
        }
        if self.update_available {
            return (
                "umm.update.outdatedTitle",
                match (self.patched(), required) {
                    (true, true) => "launch.outdated.steam",
                    (true, false) => "launch.outdated.windows",
                    _ => "umm.update.outdatedSubtitle",
                },
            );
        }
        if let Some(l) = launch
            && l.state == LaunchState::Unknown
        {
            return (
                "launch.unknown.title",
                if l.account_ambiguous {
                    "launch.unknown.subtitle"
                } else {
                    manual_reason_key(l.reason.as_deref())
                },
            );
        }
        if self.needs_option() {
            return ("launch.missing.title", "launch.missing.subtitle");
        }
        ("manager.connected.title", "manager.connected.subtitle")
    }
}
impl UmmUpdate {
    fn after_install(&self) -> bool {
        self.phase != Phase::Updating && self.completed.is_some_and(|k| k != Kind::Option)
    }
}
