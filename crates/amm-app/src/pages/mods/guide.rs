//! The move guide uses the model's UMM recovery steps with the _move translations.
use super::{dialogs::*, *};
use crate::platform;
use amm_domain::{
    Platform,
    installation::{
        Failure,
        failure::{Action, FileState},
    },
};
use std::path::Path;

fn key(s: &Shell, base: &str) -> String {
    let specific = format!("{base}_move");
    if s.locale.has(&specific) {
        specific
    } else {
        base.to_owned()
    }
}

pub(super) fn translate(s: &Shell, base: &str) -> String {
    s.t(&key(s, base))
}

fn details(s: &Shell, f: &Failure) -> Vec<(String, String)> {
    let at = chrono::DateTime::from_timestamp_millis(f.at_ms as i64)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_default();
    let mut rows = vec![(
        s.t("umm.failure.detail.task"),
        s.t("umm.failure.taskValue_move"),
    )];
    if let Some(path) = f.path.as_ref() {
        rows.push((s.t("umm.failure.detail.file"), path.clone()));
    }
    rows.push((
        s.t("umm.failure.detail.message"),
        f.detail.as_ref().unwrap_or(&f.message).clone(),
    ));
    rows.push((
        s.t("umm.failure.detail.environment"),
        format!(
            "AMM {} · macOS {} · {at}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH
        ),
    ));
    rows
}

fn act(s: &mut Shell, action: Action, cx: &mut Context<Shell>) {
    if s.locked() {
        return;
    }
    match action {
        Action::Retry | Action::Elevated => moves::run(s, cx),
        Action::CopyDetails => {
            if let Some(f) = &s.mods.moves.failure {
                let mut code = String::new();
                for c in format!("{:?}", f.code).chars() {
                    if c.is_uppercase() && !code.is_empty() {
                        code.push('_');
                    }
                    code.push(c.to_ascii_lowercase());
                }
                let mut report = format!(
                    "{}\n{}: {code}",
                    s.t("umm.failure.reportTitle"),
                    s.t("umm.failure.detail.code")
                );
                for (k, v) in details(s, f) {
                    report.push_str(&format!("\n{k}: {v}"));
                }
                cx.write_to_clipboard(ClipboardItem::new_string(report));
                s.mods.copied = true;
            }
        }
        _ if s.preview => {}
        Action::ChooseGame | Action::Refresh => {
            s.mods.moves.dismiss();
            if action == Action::ChooseGame {
                s.choose_game(cx);
            } else {
                s.refresh(cx);
            }
        }
        Action::OpenGameFolder => {
            if let Some(path) = s.mods.game.as_ref().and_then(|g| g.game_root.as_deref()) {
                let _ = platform::reveal(cx, Path::new(path));
            }
        }
        Action::ManageApp | Action::WindowsSecurity | Action::SteamVerify => {
            let target = match action {
                Action::ManageApp => "app_management",
                Action::SteamVerify => "steam_verify",
                _ => "windows_security",
            };
            let _ = platform::open_system(cx, target, s.game_path());
        }
        Action::Contact | Action::DownloadPage => {
            let url = if action == Action::Contact {
                "https://github.com/KGH1113/ADOFAIModManager/issues/new"
            } else {
                "https://github.com/KGH1113/ADOFAIModManager/releases/latest"
            };
            let _ = platform::open_external(cx, url);
        }
    }
    cx.notify();
}

pub(super) fn render(s: &Shell, w: &mut Window, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let failure = s.mods.moves.failure.as_ref()?;
    let guide = failure.guide(Platform::Macos);
    let vars = guide
        .values
        .iter()
        .map(|(k, v)| (*k, v.as_str()))
        .collect::<Vec<_>>();
    let reason = s.locale.format(&key(s, &guide.reason_key), &vars);
    let header = column()
        .child(
            row()
                .gap(u(6.))
                .mb(u(6.))
                .child(icon("alert", 16., WARNING))
                .child(label(s.t("appMods.failed")).text_color(rgb(WARNING))),
        )
        .child(title(translate(s, &format!("{}.title", guide.key))))
        .child(description_line(reason).mb(u(12.)));
    let (state, color) = match failure.state {
        FileState::Partial => ("umm.failure.partial", WARNING),
        FileState::Unknown => ("umm.failure.unknownState", WARNING),
        _ => ("umm.failure.kept", SUCCESS),
    };
    let mut body = column()
        .child(label(s.t("umm.failure.stepsTitle")))
        .child(
            column()
                .mt(u(6.))
                .pl(u(8.))
                .children((1..=guide.steps).map(|i| {
                    let step = translate(s, &format!("{}.step{i}", guide.key));
                    div()
                        .text_size(u(13.))
                        .line_height(u(22.))
                        .child(format!("{i}. {step}"))
                })),
        )
        .child(
            row()
                .gap(u(8.))
                .mt(u(12.))
                .child(icon(
                    if color == WARNING { "info" } else { "check" },
                    16.,
                    color,
                ))
                .child(muted(translate(s, state)).text_size(u(12.)).min_w_0()),
        )
        .child(
            row()
                .id("move-details")
                .cursor_pointer()
                .mt(u(12.))
                .gap(u(6.))
                .child(label(s.t("umm.failure.details")))
                .child(icon(if s.mods.details { "up" } else { "down" }, 15., MUTED))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.mods.details = !s.mods.details;
                    cx.notify()
                })),
        );
    if s.mods.details {
        for (i, (name, value)) in details(s, failure).into_iter().enumerate() {
            let entry = if i == 1 && failure.path.is_some() {
                div()
                    .flex_1()
                    .min_w_0()
                    .child(sliding_text("move-error-path", value, w, cx))
            } else {
                muted(value).text_size(u(12.)).flex_1().min_w_0()
            };
            body = body.child(
                row()
                    .items_start()
                    .gap(u(10.))
                    .mt(u(6.))
                    .child(label(name).w(u(90.)))
                    .child(entry),
            );
        }
        body = body.child(
            row()
                .gap(u(6.))
                .mt(u(8.))
                .child(button(
                    "move-copy",
                    Variant::Ghost,
                    ButtonSize::Small,
                    Some("copy"),
                    s.t(if s.mods.copied {
                        "umm.failure.copied"
                    } else {
                        "umm.failure.copy"
                    }),
                    true,
                    cx.listener(|s, _, _, cx| act(s, Action::CopyDetails, cx)),
                ))
                .child(button(
                    "move-logs",
                    Variant::Ghost,
                    ButtonSize::Small,
                    Some("file"),
                    s.t("umm.failure.logs"),
                    true,
                    cx.listener(|s, _, _, cx| {
                        escape(s, cx);
                        s.navigate(Page::Logs, cx)
                    }),
                )),
        );
    }
    let mut buttons = footer().mt(u(12.)).child(close(s, "common.close", cx));
    for (i, &action) in guide.actions.iter().enumerate() {
        let variant = if i + 1 == guide.actions.len() {
            Variant::Primary
        } else {
            Variant::Secondary
        };
        let text = if action == Action::CopyDetails && s.mods.copied {
            s.t("umm.failure.copied")
        } else {
            translate(s, action.key())
        };
        let external = matches!(
            action,
            Action::ManageApp
                | Action::WindowsSecurity
                | Action::SteamVerify
                | Action::Contact
                | Action::DownloadPage
        );
        buttons = buttons.child(
            button(
                ("move-recovery", i),
                variant,
                ButtonSize::Normal,
                None,
                text,
                !s.locked(),
                cx.listener(move |s, _, _, cx| act(s, action, cx)),
            )
            .when(external, |e| {
                e.child(icon(
                    "external",
                    16.,
                    if variant == Variant::Primary {
                        PRIMARY_TEXT
                    } else {
                        FOREGROUND
                    },
                ))
            }),
        );
    }
    Some(panel(
        s,
        if s.compact { 680. } else { 560. },
        header,
        body,
        buttons,
        w,
        cx,
    ))
}
