//! Read-only installation page. Mutating actions belong to the installation flow.
use crate::{
    shell::Shell,
    ui::{theme::*, *},
};
use gpui::{prelude::*, *};
use serde_json::Value;

#[derive(Default)]
pub struct State {}

fn overview(s: &Shell) -> (&'static str, &'static str) {
    if let Some(error) = s.status_error.as_deref() {
        return (
            "operation.failed",
            match error.split(':').next().unwrap_or_default() {
                "invalid_game" => "error.invalid_game",
                "engine_missing" | "engine_start_failed" => "umm.failure.app_files_missing.reason",
                "engine_timeout" => "umm.failure.engine_timeout.reason",
                _ => "operation.retry",
            },
        );
    }
    if s.status.is_null() {
        return ("설치 상태 확인 중…", "onboarding.game.chooseHint");
    }
    if !s.installed() {
        return ("manager.connect.title", "manager.connect.subtitle");
    }
    let launch = &s.status["launch"];
    if s.status["status"]["assemblyPatchKept"] == true
        && launch["required"] == true
        && launch["state"] != "set"
    {
        return ("launch.kept.title", "launch.kept.subtitle");
    }
    if s.status["ummUpdateAvailable"] == true {
        let subtitle = match s.status["status"]["injectionMethod"].as_str() {
            Some("assembly" | "both") if launch["required"] == true => "launch.outdated.steam",
            Some("assembly" | "both") => "launch.outdated.windows",
            _ => "umm.update.outdatedSubtitle",
        };
        return ("umm.update.outdatedTitle", subtitle);
    }
    if launch["required"] == true {
        if launch["state"] == "unknown" {
            return ("launch.unknown.title", "launch.unknown.subtitle");
        }
        if launch["state"] != "set" {
            return ("launch.missing.title", "launch.missing.subtitle");
        }
    }
    ("manager.connected.title", "manager.connected.subtitle")
}
fn launch_summary(launch: &Value, installed: bool, option_only: bool) -> &'static str {
    let steam = launch["steamRunning"] == true;
    if launch["state"] == "set" {
        "launch.row.set"
    } else if launch["accountAmbiguous"] == true && option_only {
        "launch.unknown.row"
    } else if !launch["reason"].is_null() && launch["reason"] != "steam_account_ambiguous" {
        if installed {
            "launch.row.manual"
        } else {
            "launch.row.manualLater"
        }
    } else {
        match (option_only, installed, steam) {
            (true, _, true) => "launch.row.missingSteam",
            (true, _, false) => "launch.row.missing",
            (false, true, true) => "launch.row.pendingSteam",
            (false, true, false) => "launch.row.pending",
            (false, false, true) => "launch.row.pendingInstallSteam",
            (false, false, false) => "launch.row.pendingInstall",
        }
    }
}
fn detail(glyph: &str, color: u32, label: String, value: impl IntoElement) -> Div {
    row().gap(u(14.)).child(icon(glyph, 25., color)).child(
        column()
            .min_w_0()
            .flex_1()
            .gap(u(3.))
            .child(
                div()
                    .text_size(u(13.))
                    .line_height(u(21.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(value),
    )
}
fn description(text: String) -> Div {
    muted(text).text_size(u(12.)).line_height(u(18.))
}
pub fn render(s: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) -> AnyElement {
    let game = &s.status;
    let status = &game["status"];
    let launch = &game["launch"];
    let installed = s.installed();
    let outdated = installed && game["ummUpdateAvailable"] == true;
    let running = game["gameRunning"] == true;
    let loading = s.status_task.is_some();
    let (title, subtitle) = overview(s);
    let path = if loading {
        s.t("common.loading")
    } else if running {
        s.t("setup.gameRunning")
    } else if game["detected"] == true {
        s.game_path().unwrap_or_default().into()
    } else {
        s.t("onboarding.game.missing")
    };
    let mut summary = if installed {
        s.t(match status["injectionMethod"].as_str() {
            Some("both") => "install.installedWith.both",
            Some("assembly") => "install.installedWith.assembly",
            _ => "install.installedWith.doorstop",
        })
    } else {
        s.t("install.notInstalled")
    };
    if installed && let Some(v) = status["managerVersion"].as_str() {
        summary.push_str(" · ");
        summary.push_str(
            v.strip_suffix(".0")
                .filter(|_| v.matches('.').count() > 2)
                .unwrap_or(v),
        );
    }
    if outdated
        && let Some(v) = game["bundledVersion"].as_str()
        && status["managerVersion"] != v
    {
        summary.push_str(" · ");
        summary.push_str(&s.locale.format("umm.update.newVersion", &[("version", v)]));
    }
    let choose = s.t(if game["detected"] == true {
        "setup.changeFolder"
    } else {
        "onboarding.game.choose"
    });
    let mut details = column()
        .border_t_1()
        .border_color(rgba(BORDER))
        .pt(u(24.))
        .gap(u(20.))
        .child(
            detail(
                "folder",
                if running { WARNING } else { MUTED },
                s.t("얼불춤"),
                sliding_text("game-path", path, window, cx),
            )
            .child(button(
                "choose-game",
                Variant::Secondary,
                ButtonSize::Small,
                Some("folder"),
                choose,
                !s.locked() && !s.preview && !loading,
                cx.listener(|s, _, _, cx| s.choose_game(cx)),
            )),
        )
        .child(detail(
            "puzzle",
            if outdated {
                WARNING
            } else if installed {
                SUCCESS
            } else {
                MUTED
            },
            "Unity Mod Manager".into(),
            description(summary).truncate(),
        ));
    if launch["required"] == true {
        let key = launch_summary(
            launch,
            installed,
            installed && (!outdated || status["assemblyPatchKept"] == true),
        );
        details = details.child(detail(
            "sliders",
            if launch["state"] == "set" {
                SUCCESS
            } else {
                WARNING
            },
            s.t("launch.row.title"),
            description(s.t(key)),
        ));
    }
    let header = row()
        .justify_between()
        .child(
            row()
                .gap(u(8.))
                .child(if outdated {
                    icon("updateAvailable", 18., WARNING)
                } else {
                    icon("ready", 18., MUTED)
                })
                .child(description(s.t("install.status")).font_weight(FontWeight::MEDIUM)),
        )
        .child(icon_button(
            "refresh",
            if loading { "loading" } else { "refresh" },
            s.t("common.refresh"),
            !loading && !s.locked(),
            cx.listener(|s, _, _, cx| s.refresh(cx)),
        ));
    let summary = column()
        .pt(u(20.))
        .pb(u(24.))
        .gap(u(10.))
        .child(heading(s.t(title), 24.))
        .child(muted(s.t(subtitle)).max_w(u(560.)));
    scroll_area("installation")
        .child(page_header(
            "SETUP",
            s.t("manager.install.title"),
            s.t("얼불춤에 UMM을 설치하고 모드를 관리합니다."),
            s.compact,
        ))
        .child(page_body(s.compact).child(card().child(header).child(summary).child(details)))
        .into_any_element()
}
