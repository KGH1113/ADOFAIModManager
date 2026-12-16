use super::{
    dialogs::*,
    flow::{Answer, can_elevate},
};
use crate::{
    pages::Page,
    platform,
    shell::Shell,
    ui::{theme::*, *},
};
use amm_domain::{
    Platform,
    installation::{
        Code, Failure,
        failure::{Action, FileState, short_version},
        umm::Kind,
    },
};
use gpui::{prelude::*, *};
use std::path::Path;

const DOWNLOAD: &str = "https://github.com/KGH1113/ADOFAIModManager/releases/latest";
const ISSUES: &str = "https://github.com/KGH1113/ADOFAIModManager/issues/new";

pub(super) fn eyebrow(kind: Kind, toast: bool) -> &'static str {
    match kind {
        Kind::Option => "umm.failure.eyebrowOption",
        Kind::Update if toast => "umm.update.failedTitle",
        Kind::Update => "umm.failure.eyebrow",
        _ => "umm.failure.eyebrowInstall",
    }
}
fn context(s: &Shell, key: &str, values: &[(&str, &str)]) -> String {
    if matches!(
        s.installation.manager.update.kind,
        Kind::Install | Kind::Repair
    ) {
        let install = format!("{key}_install");
        if s.locale.has(&install) {
            return s.locale.format(&install, values);
        }
    }
    s.locale.format(key, values)
}
fn code_name(code: Code) -> &'static str {
    match code {
        Code::GameRunning => "game_running",
        Code::ControlledFolderAccess => "controlled_folder_access",
        Code::AccessDenied => "access_denied",
        Code::AppManagement => "app_management",
        Code::FileInUse => "file_in_use",
        Code::DiskFull => "disk_full",
        Code::GameNotFound => "game_not_found",
        Code::GameFilesInvalid => "game_files_invalid",
        Code::AppFilesMissing => "app_files_missing",
        Code::LaunchUnverified => "launch_unverified",
        Code::SteamRunning => "steam_running",
        Code::LoaderConflict => "loader_conflict",
        Code::EngineTimeout => "engine_timeout",
        Code::ElevationCancelled => "elevation_cancelled",
        Code::Unknown => "unknown",
    }
}
fn report_rows(s: &Shell, f: &Failure) -> Vec<(String, String)> {
    let game = s.installation.manager.game.as_ref();
    let version = |v: Option<&str>| {
        let v = short_version(v);
        if v.is_empty() {
            "?".to_string()
        } else {
            v.to_string()
        }
    };
    let from = version(game.and_then(|g| g.version.as_deref()));
    let to = version(game.and_then(|g| g.bundled_version.as_deref()));
    let mut rows = vec![(
        s.t("umm.failure.detail.task"),
        context(s, "umm.failure.taskValue", &[("from", &from), ("to", &to)]),
    )];
    if let Some(path) = &f.path {
        rows.push((s.t("umm.failure.detail.file"), path.clone()));
    }
    let platform = match s.installation.platform() {
        Platform::Macos => "macOS",
        Platform::Linux => "Linux",
        Platform::Windows => "Windows",
    };
    let date = chrono::DateTime::from_timestamp_millis(f.at_ms as i64)
        .unwrap_or_default()
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let env = format!(
        "AMM {} · {platform} {} · {date}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH
    );
    rows.push((
        s.t("umm.failure.detail.message"),
        f.detail.as_ref().unwrap_or(&f.message).clone(),
    ));
    rows.push((s.t("umm.failure.detail.environment"), env));
    rows
}
fn act(s: &mut Shell, action: Action, cx: &mut Context<Shell>) {
    use Action::*;
    if s.locked() {
        return;
    }
    let Some(f) = s.installation.manager.update.failure.as_ref() else {
        return;
    };
    match action {
        Retry => s.umm_answer(Answer::Retry, cx),
        Elevated => s.umm_answer(Answer::Elevated, cx),
        CopyDetails => {
            let mut lines = vec![
                s.t("umm.failure.reportTitle"),
                format!("{}: {}", s.t("umm.failure.detail.code"), code_name(f.code)),
            ];
            lines.extend(
                report_rows(s, f)
                    .into_iter()
                    .map(|(k, v)| format!("{k}: {v}")),
            );
            cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
            s.installation.copied = true;
        }
        ChooseGame | Refresh => {
            s.installation.close();
            s.installation.manager.update.cancel();
            if action == ChooseGame {
                s.choose_game(cx);
            } else {
                s.refresh(cx);
            }
        }
        _ if s.preview => {}
        WindowsSecurity | ManageApp | SteamVerify => {
            let target = if action == SteamVerify {
                "steam_verify"
            } else if action == ManageApp {
                "app_management"
            } else {
                "windows_security"
            };
            let _ = platform::open_system(cx, target, s.game_path());
        }
        OpenGameFolder => {
            if let Some(path) = s
                .installation
                .manager
                .game
                .as_ref()
                .and_then(|g| g.game_root.as_ref())
                .or(f.path.as_ref())
            {
                let _ = platform::reveal(cx, Path::new(path));
            }
        }
        DownloadPage | Contact => {
            let _ = platform::open_external(cx, if action == Contact { ISSUES } else { DOWNLOAD });
        }
    }
    cx.notify();
}

fn details(s: &Shell, f: &Failure, window: &mut Window, cx: &mut Context<Shell>) -> Div {
    let table = column()
        .p(u(12.))
        .gap(u(6.))
        .rounded(u(10.))
        .bg(rgb(BACKGROUND))
        .border_1()
        .border_color(rgba(BORDER))
        .children(report_rows(s, f).into_iter().map(|(key, value)| {
            row()
                .gap(u(10.))
                .items_start()
                .child(muted(key).text_size(u(11.)).w(u(58.)).line_height(u(18.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .font_family(super::mono_font())
                        .text_size(u(12.))
                        .line_height(u(18.))
                        .child(if f.path.as_ref() == Some(&value) {
                            sliding_text("umm-failure-path", value, window, cx).into_any_element()
                        } else {
                            value.into_any_element()
                        }),
                )
        }));
    column().gap(u(6.)).mt(u(4.)).child(table).child(
        actions()
            .child(button(
                "copy-failure",
                Variant::Ghost,
                ButtonSize::Small,
                Some("copy"),
                s.t(if s.installation.copied {
                    "umm.failure.copied"
                } else {
                    "umm.failure.copy"
                }),
                !s.locked(),
                cx.listener(|s, _, _, cx| act(s, Action::CopyDetails, cx)),
            ))
            .child(button(
                "failure-logs",
                Variant::Ghost,
                ButtonSize::Small,
                Some("file"),
                s.t("umm.failure.logs"),
                !s.locked(),
                cx.listener(|s, _, _, cx| {
                    s.installation.close();
                    s.navigate(Page::Logs, cx);
                }),
            )),
    )
}

pub(super) fn guide(s: &Shell, window: &mut Window, cx: &mut Context<Shell>) -> Option<Div> {
    let update = &s.installation.manager.update;
    let f = update.failure.as_ref()?;
    let platform = s.installation.platform();
    let guide = f.guide(platform);
    let values: Vec<_> = guide.values.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (state, color, glyph) = match f.state {
        FileState::Partial => ("umm.failure.partial", WARNING, "info"),
        FileState::Unknown => ("umm.failure.unknownState", WARNING, "info"),
        _ => ("umm.failure.kept", SUCCESS, "check"),
    };
    let body = column()
        .child(label(s, "umm.failure.stepsTitle").mb(u(7.)))
        .children(
            (1..=guide.steps)
                .map(|i| numbered(i.into(), context(s, &format!("{}.step{i}", guide.key), &[]))),
        )
        .child(note(glyph, color, context(s, state, &[])).mt(u(15.)))
        .child(
            row()
                .id("details-toggle")
                .cursor_pointer()
                .mt(u(12.))
                .gap(u(6.))
                .child(label(s, "umm.failure.details"))
                .child(icon(
                    if s.installation.details { "up" } else { "down" },
                    16.,
                    MUTED,
                ))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.installation.details = !s.installation.details;
                    cx.notify();
                })),
        )
        .when(s.installation.details, |e| {
            e.child(details(s, f, window, cx))
        });
    let mut footer = actions().child(cancel(s, "common.close", cx));
    let allowed = guide
        .actions
        .iter()
        .copied()
        .filter(|a| *a != Action::Elevated || can_elevate(platform, update.kind, Some(f)))
        .collect::<Vec<_>>();
    for (idx, &action) in allowed.iter().enumerate() {
        let external = matches!(
            action,
            Action::WindowsSecurity
                | Action::ManageApp
                | Action::SteamVerify
                | Action::DownloadPage
                | Action::Contact
        );
        let key = if action == Action::CopyDetails && s.installation.copied {
            "umm.failure.copied"
        } else {
            action.key()
        };
        let primary = idx + 1 == allowed.len();
        footer = footer.child(
            button(
                ("failure-action", idx),
                if primary {
                    Variant::Primary
                } else {
                    Variant::Secondary
                },
                ButtonSize::Normal,
                None,
                context(s, key, &[]),
                !s.locked(),
                cx.listener(move |s, _, _, cx| act(s, action, cx)),
            )
            .when(external, |e| {
                e.child(icon(
                    "external",
                    16.,
                    if primary { PRIMARY_TEXT } else { FOREGROUND },
                ))
            }),
        );
    }
    Some(
        Panel {
            title: context(s, &format!("{}.title", guide.key), &[]),
            description: context(s, &guide.reason_key, &values),
            eyebrow: Some(("alert", eyebrow(update.kind, false))),
            body: Some(body),
            footer,
            wide: true,
        }
        .render(s, cx),
    )
}
