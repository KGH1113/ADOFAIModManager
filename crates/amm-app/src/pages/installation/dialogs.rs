use super::{failure, flow::Answer};
use crate::{
    shell::Shell,
    ui::{theme::*, *},
};
use amm_models::{
    Platform,
    installation::{
        Action, SteamAccount, keeps_own_options, manual_reason_key,
        umm::{Dialog, Kind, Source},
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use gpui::{prelude::*, *};
use std::sync::Arc;

impl Shell {
    pub fn manual_guide(&mut self, cx: &mut Context<Self>) {
        let m = &mut self.installation.manager;
        let reason = m
            .game
            .as_ref()
            .and_then(|g| g.launch.as_ref())
            .and_then(|l| l.reason.as_deref());
        m.update.open_manual(reason);
        cx.notify();
    }
    fn close_installation(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_none() {
            self.launch.dismiss();
            self.installation.close();
            cx.notify();
        }
    }
}

pub(crate) fn overlay(s: &Shell, window: &mut Window, cx: &mut Context<Shell>) -> Option<Div> {
    let state = &s.installation;
    if s.launch.confirm {
        return Some(no_option(s, cx));
    }
    if let Some(action) = state.confirm {
        return Some(confirm(s, action, cx));
    }
    if state.manager.update.details_open {
        return failure::guide(s, window, cx);
    }
    Some(match state.manager.update.dialog? {
        Dialog::Account => accounts(s, cx),
        Dialog::Quit => quit(s, cx),
        Dialog::StillOpen => still_open(s, cx),
        Dialog::Manual => manual(s, cx),
    })
}

pub(super) fn label(s: &Shell, key: &str) -> Div {
    muted(s.t(key))
        .text_size(u(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(u(18.))
}
pub(super) fn actions() -> Div {
    row().flex_shrink_0().justify_end().gap(u(8.)).flex_wrap()
}
pub(super) fn cancel(s: &Shell, key: &str, cx: &mut Context<Shell>) -> impl IntoElement {
    button(
        "install-cancel",
        Variant::Secondary,
        ButtonSize::Normal,
        None,
        s.t(key),
        s.busy.is_none(),
        cx.listener(|s, _, _, cx| s.close_installation(cx)),
    )
}
pub(super) fn numbered(i: usize, text: String) -> Div {
    row()
        .items_start()
        .text_size(u(13.))
        .line_height(u(22.))
        .child(div().w(u(20.)).flex_shrink_0().child(format!(" {}.", i)))
        .child(div().min_w_0().flex_1().child(text))
}
pub(super) fn note(glyph: &str, color: u32, text: String) -> Div {
    row()
        .items_start()
        .gap(u(7.))
        .child(icon(glyph, 16., color))
        .child(muted(text).text_size(u(12.)).line_height(u(18.)).flex_1())
}
pub(super) struct Panel {
    pub title: String,
    pub description: String,
    pub eyebrow: Option<(&'static str, &'static str)>,
    pub body: Option<Div>,
    pub footer: Div,
    pub wide: bool,
}
impl Panel {
    pub(super) fn render(self, s: &Shell, cx: &mut Context<Shell>) -> Div {
        let compact = self.wide && s.compact;
        let locked = s.busy.is_some();
        // Growing the details region must not move the toggle under the pointer.
        let top = s.installation.dialog_top.clone();
        let anchored = s.installation.details && top.get() > px(0.);
        let panel = column()
            .occlude()
            .relative()
            .w(u(if compact { 680. } else { 560. }))
            .max_h(relative(if anchored { 1.0 } else { 0.94 }))
            .when(
                s.installation.manager.update.details_open && !s.installation.details,
                |e| {
                    let top = top.clone();
                    e.child(
                        canvas(
                            move |bounds, _, _| top.set(bounds.origin.y),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                },
            )
            .gap(u(if compact { 14. } else { 21. }))
            .rounded(u(18.))
            .bg(rgb(POPOVER))
            .px(u(24.))
            .py(u(if compact { 18. } else { 24. }))
            .shadow_xl()
            .border_1()
            .border_color(rgba(BORDER))
            .child(
                column()
                    .flex_shrink_0()
                    .gap(u(9.))
                    .when_some(self.eyebrow, |e, (glyph, key)| {
                        e.child(
                            row()
                                .gap(u(8.))
                                .child(icon(glyph, 16., WARNING))
                                .child(label(s, key).text_color(rgb(WARNING))),
                        )
                    })
                    .child(heading(self.title, 20.).pr(u(32.)))
                    .child(muted(self.description).line_height(u(22.))),
            )
            .when_some(self.body, |e, content| {
                e.child(
                    div()
                        .id("install-modal-scroll")
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(content),
                )
            })
            .child(self.footer)
            .when(!locked, |e| {
                e.child(
                    icon_button(
                        "install-close",
                        "close",
                        s.t("common.close"),
                        true,
                        cx.listener(|s, _, _, cx| s.close_installation(cx)),
                    )
                    .absolute()
                    .right(u(16.))
                    .top(u(16.)),
                )
            });
        row()
            .absolute()
            .inset_0()
            .occlude()
            .justify_center()
            .bg(rgba(0x000000a6))
            .when(anchored, |e| e.items_start().pt(top.get()).pb(u(16.)))
            .when(!locked, |e| {
                e.child(
                    div()
                        .id("install-backdrop")
                        .absolute()
                        .inset_0()
                        .on_click(cx.listener(|s, _, _, cx| s.close_installation(cx))),
                )
            })
            .child(panel)
    }
}
fn confirm(s: &Shell, action: Action, cx: &mut Context<Shell>) -> Div {
    let restore = action == Action::Restore;
    Panel {
        title: s.t(if restore {
            "install.restoreTitle"
        } else {
            "install.removeTitle"
        }),
        description: s.t("install.confirmHint"),
        eyebrow: None,
        body: None,
        wide: false,
        footer: actions()
            .child(cancel(s, "common.cancel", cx))
            .child(button(
                "confirm-change",
                Variant::Danger,
                ButtonSize::Normal,
                s.busy.map(|_| "loading"),
                s.t(if restore {
                    "원본 복원"
                } else {
                    "UMM 제거"
                }),
                !s.installation_locked() && s.status["gameRunning"] != true,
                cx.listener(|s, _, _, cx| s.confirm_change(cx)),
            )),
    }
    .render(s, cx)
}
fn no_option(s: &Shell, cx: &mut Context<Shell>) -> Div {
    let (title, body) = if s.unknown() {
        (
            "launch.noOption.unknownTitle",
            "launch.noOption.unknownBody",
        )
    } else {
        ("launch.noOption.title", "launch.noOption.body")
    };
    Panel {
        title: s.t(title),
        description: s.t(body),
        eyebrow: None,
        body: None,
        wide: false,
        footer: actions()
            .child(button(
                "launch-without",
                Variant::Secondary,
                ButtonSize::Normal,
                None,
                s.t("launch.noOption.withoutMods"),
                !s.installation_locked(),
                cx.listener(|s, _, _, cx| s.start_launch(cx)),
            ))
            .child(button(
                "setup-launch",
                Variant::Primary,
                ButtonSize::Normal,
                None,
                s.t("launch.noOption.addAndLaunch"),
                !s.installation_locked(),
                cx.listener(|s, _, _, cx| {
                    s.launch.dismiss();
                    s.start_umm(Source::Page, Kind::Option, true, cx);
                }),
            )),
    }
    .render(s, cx)
}

pub(super) fn avatar(uri: &str) -> Option<Arc<Image>> {
    let (prefix, data) = uri.split_once(',')?;
    let format = match prefix {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        _ => return None,
    };
    if data.len() > (512usize * 1024).div_ceil(3) * 4 {
        return None;
    }
    let bytes = STANDARD.decode(data).ok()?;
    let magic: &[u8] = if format == ImageFormat::Png {
        b"\x89PNG\r\n\x1a\n"
    } else {
        &[0xff, 0xd8, 0xff]
    };
    if bytes.len() > 512 * 1024 || !bytes.starts_with(magic) {
        return None;
    }
    Some(Arc::new(Image::from_bytes(format, bytes)))
}
fn account_row(
    a: &SteamAccount,
    i: usize,
    selected: bool,
    s: &Shell,
    cx: &mut Context<Shell>,
) -> impl IntoElement {
    let id = a.id.clone();
    let mut photo = row()
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(0x233547))
        .justify_center()
        .size(u(36.))
        .flex_shrink_0();
    if let Some(image) = a.avatar.as_deref().and_then(avatar) {
        photo = photo.child(
            img(image)
                .rounded_full()
                .size_full()
                .object_fit(ObjectFit::Cover),
        );
    } else {
        photo = photo.child(heading(
            a.name().chars().take(1).collect::<String>().to_uppercase(),
            13.,
        ));
    }
    let name = column()
        .flex_1()
        .min_w_0()
        .gap(u(2.))
        .child(heading(a.name().to_string(), 13.).truncate())
        .when_some(
            a.account_name
                .as_ref()
                .filter(|login| !login.is_empty() && login.as_str() != a.name()),
            |e, login| {
                e.child(
                    muted(s.locale.format("launch.account.login", &[("name", login)]))
                        .text_size(u(10.))
                        .line_height(u(14.))
                        .truncate(),
                )
            },
        );
    row()
        .id(("account", i))
        .cursor_pointer()
        .gap(u(12.))
        .px(u(14.))
        .py(u(10.))
        .rounded(u(12.))
        .bg(rgb(if selected { 0x262e1d } else { CARD }))
        .border_1()
        .border_color(if selected {
            rgba(0x7ccf00aa)
        } else {
            rgba(BORDER)
        })
        .hover(|el| el.border_color(rgb(RING)))
        .child(photo)
        .child(name)
        .child(
            muted(s.t(if a.most_recent {
                "launch.account.recent"
            } else if a.has_game {
                "launch.account.played"
            } else {
                "launch.account.notPlayed"
            }))
            .text_size(u(10.))
            .when(a.most_recent, |e| e.text_color(rgb(BRAND_TEXT))),
        )
        .on_click(cx.listener(move |s, _, _, cx| {
            s.installation.account = Some(id.clone());
            cx.notify();
        }))
}
fn accounts(s: &Shell, cx: &mut Context<Shell>) -> Div {
    let accounts = s
        .installation
        .manager
        .game
        .as_ref()
        .and_then(|g| g.launch.as_ref())
        .map(|l| l.accounts.as_slice())
        .unwrap_or_default();
    let chosen = accounts
        .iter()
        .find(|a| Some(&a.id) == s.installation.account.as_ref())
        .or_else(|| accounts.iter().find(|a| a.most_recent))
        .or_else(|| accounts.first())
        .map(|a| a.id.clone());
    let body = column()
        .gap(u(8.))
        .children(accounts.iter().enumerate().map(|(i, a)| {
            account_row(a, i, chosen.as_ref() == Some(&a.id), s, cx).into_any_element()
        }))
        .child(
            row()
                .gap(u(4.))
                .mt(u(6.))
                .flex_wrap()
                .child(muted(s.t("launch.account.unsure")).text_size(u(12.)))
                .child(
                    heading(s.t("launch.account.paste"), 12.)
                        .id("paste-instead")
                        .text_color(rgb(BRAND_TEXT))
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| s.umm_answer(Answer::Paste, cx))),
                ),
        );
    Panel {
        title: s.t("launch.account.title"),
        description: s.t("launch.account.body"),
        eyebrow: None,
        body: Some(body),
        wide: false,
        footer: actions()
            .child(cancel(s, "common.cancel", cx))
            .child(button(
                "pick-account",
                Variant::Primary,
                ButtonSize::Normal,
                None,
                s.t("launch.account.confirm"),
                chosen.is_some() && !s.installation_locked(),
                cx.listener(move |s, _, _, cx| {
                    if let Some(id) = &chosen {
                        s.umm_answer(Answer::Account(id.clone()), cx);
                    }
                }),
            )),
    }
    .render(s, cx)
}
fn boxed() -> Div {
    column()
        .p(u(14.))
        .gap(u(6.))
        .rounded(u(10.))
        .bg(rgb(BACKGROUND))
        .border_1()
        .border_color(rgba(BORDER))
}
fn option_line(label: String, value: String) -> Div {
    row()
        .items_start()
        .gap(u(12.))
        .child(muted(label).text_size(u(11.)).min_w(u(34.)))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .font_family(super::mono_font())
                .text_size(u(12.))
                .child(value),
        )
}
fn quit(s: &Shell, cx: &mut Context<Shell>) -> Div {
    let m = &s.installation.manager;
    let launch = m.game.as_ref().and_then(|g| g.launch.as_ref());
    let current = launch
        .and_then(|l| l.current.as_deref())
        .unwrap_or_default()
        .trim();
    let option = launch
        .and_then(|l| l.option.as_deref())
        .filter(|v| !v.is_empty());
    let body = column()
        .gap(u(9.))
        .child(label(s, "launch.quit.effects"))
        .children(
            [
                ("download", "launch.quit.downloads"),
                ("user", "launch.quit.friends"),
                ("play", "launch.quit.games"),
            ]
            .into_iter()
            .map(|(glyph, key)| {
                row()
                    .gap(u(10.))
                    .child(icon(glyph, 18., MUTED))
                    .child(div().text_size(u(13.)).flex_1().child(s.t(key)))
            }),
        )
        .when_some(option, |el, value| {
            el.child(
                boxed()
                    .mt(u(11.))
                    .child(label(s, "launch.quit.optionTitle"))
                    .child(option_line(
                        s.t("launch.quit.now"),
                        if current.is_empty() {
                            s.t("launch.quit.empty")
                        } else {
                            current.to_owned()
                        },
                    ))
                    .child(option_line(s.t("launch.quit.after"), value.to_owned()))
                    .when(!current.is_empty() && keeps_own_options(Some(value)), |e| {
                        e.child(muted(s.t("launch.quit.keep")).text_size(u(12.)))
                    }),
            )
        });
    let key = match m.update.kind {
        Kind::Option => "launch.quit.confirm.option",
        Kind::Repair => "launch.quit.confirm.repair",
        Kind::Install => "launch.quit.confirm.install",
        Kind::Update => "launch.quit.confirm.update",
    };
    Panel {
        title: s.t("launch.quit.title"),
        description: s.t("launch.quit.body"),
        eyebrow: None,
        body: Some(body),
        wide: false,
        footer: actions()
            .child(cancel(s, "common.cancel", cx))
            .child(button(
                "quit-steam",
                Variant::Primary,
                ButtonSize::Normal,
                None,
                s.t(key),
                !s.installation_locked() && s.status["gameRunning"] != true,
                cx.listener(|s, _, _, cx| s.umm_answer(Answer::Quit, cx)),
            )),
    }
    .render(s, cx)
}
fn still_open(s: &Shell, cx: &mut Context<Shell>) -> Div {
    let flatpak = s
        .game_path()
        .is_some_and(|p| p.contains("/.var/app/com.valvesoftware.Steam/"));
    let platform = if s.installation.platform() == Platform::Linux {
        "linux"
    } else {
        "macos"
    };
    let body = column()
        .child(label(s, "umm.failure.stepsTitle").mb(u(8.)))
        .child(numbered(1, s.t("launch.stillOpen.step1")))
        .children(
            (2..=3).map(|i| numbered(i, s.t(&format!("launch.stillOpen.step{i}.{platform}")))),
        )
        .child(note("check", SUCCESS, s.t("launch.stillOpen.state")).mt(u(14.)));
    Panel {
        title: s.t("launch.stillOpen.title"),
        description: s.t(if flatpak {
            "launch.stillOpen.body.flatpak"
        } else {
            "launch.stillOpen.body"
        }),
        eyebrow: Some(("alert", "launch.stillOpen.eyebrow")),
        body: Some(body),
        wide: true,
        footer: actions()
            .child(cancel(s, "common.close", cx))
            .child(button(
                "still-paste",
                Variant::Secondary,
                ButtonSize::Normal,
                None,
                s.t("launch.stillOpen.paste"),
                !s.installation_locked(),
                cx.listener(|s, _, _, cx| s.umm_answer(Answer::Paste, cx)),
            ))
            .child(button(
                "retry-quit",
                Variant::Primary,
                ButtonSize::Normal,
                None,
                s.t("umm.action.retry"),
                !s.installation_locked(),
                cx.listener(|s, _, _, cx| s.umm_answer(Answer::Retry, cx)),
            )),
    }
    .render(s, cx)
}
fn manual(s: &Shell, cx: &mut Context<Shell>) -> Div {
    let m = &s.installation.manager;
    let l = m.game.as_ref().and_then(|g| g.launch.as_ref());
    let reason = m.update.manual_reason.as_deref();
    let not_found = reason == Some("steam_not_found");
    let conflict = reason == Some("steam_option_conflict");
    let has_current = l
        .and_then(|l| l.current.as_deref())
        .is_some_and(|o| !o.trim().is_empty());
    let option = l.and_then(|l| l.option.clone()).unwrap_or_default();
    let desc = format!(
        "{} {}",
        s.t(manual_reason_key(reason)),
        s.t(if m.game.as_ref().is_some_and(|g| g.assembly_patch_kept) {
            "launch.manual.patchKept"
        } else {
            "launch.manual.installed"
        })
    );
    let copied = s.installation.copied;
    let copy = row()
        .ml(u(20.))
        .my(u(7.))
        .p(u(10.))
        .gap(u(10.))
        .bg(rgb(BACKGROUND))
        .rounded(u(10.))
        .border_1()
        .border_color(rgba(BORDER))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(super::mono_font())
                .text_size(u(12.))
                .child(option.clone()),
        )
        .child(button(
            "copy-option",
            Variant::Secondary,
            ButtonSize::Small,
            Some(if copied { "check" } else { "copy" }),
            s.t(if copied {
                "launch.manual.copied"
            } else {
                "launch.manual.copy"
            }),
            !option.is_empty(),
            cx.listener(move |s, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(option.clone()));
                s.installation.copied = true;
                cx.notify();
            }),
        ));
    let body = column()
        .when(not_found, |el| {
            el.child(muted(s.t("launch.manual.notSteam")).mb(u(12.)))
        })
        .child(label(s, "umm.failure.stepsTitle").mb(u(8.)))
        .child(numbered(1, s.t("launch.manual.step1")))
        .child(numbered(2, s.t("launch.manual.step2")))
        .child(copy)
        .when(conflict || has_current, |e| {
            e.child(
                muted(s.t(if conflict {
                    "launch.manual.replaces"
                } else {
                    "launch.manual.keeps"
                }))
                .ml(u(20.))
                .text_size(u(12.))
                .when(conflict, |e| e.text_color(rgb(WARNING))),
            )
        })
        .child(numbered(3, s.t("launch.manual.step3")))
        .child(note("play", MUTED, s.t("launch.manual.after")).mt(u(14.)));
    let footer = actions()
        .when(not_found, |el| {
            el.child(button(
                "manual-game",
                Variant::Secondary,
                ButtonSize::Normal,
                None,
                s.t("launch.manual.chooseGame"),
                true,
                cx.listener(|s, _, _, cx| {
                    s.close_installation(cx);
                    s.choose_game(cx);
                }),
            ))
        })
        .when(s.installation.on_manual_continue.is_some(), |el| {
            el.child(button(
                "manual-close",
                Variant::Secondary,
                ButtonSize::Normal,
                None,
                s.t("common.close"),
                true,
                cx.listener(|s, _, _, cx| {
                    s.close_installation(cx);
                    s.refresh(cx);
                }),
            ))
        })
        .child(
            button(
                "manual-done",
                Variant::Primary,
                ButtonSize::Normal,
                None,
                s.t(if s.installation.on_manual_continue.is_some() {
                    "onboarding.continue"
                } else {
                    "launch.manual.done"
                }),
                true,
                cx.listener(|s, _, _, cx| {
                    let next = s.installation.on_manual_continue;
                    s.close_installation(cx);
                    s.refresh(cx);
                    if let Some(next) = next {
                        next(s, cx);
                    }
                }),
            )
            .when(s.installation.on_manual_continue.is_some(), |e| {
                e.child(icon("right", 18., PRIMARY_TEXT))
            }),
        );
    Panel {
        title: s.t("launch.manual.title"),
        description: desc,
        eyebrow: Some(("info", "launch.manual.eyebrow")),
        body: Some(body),
        wide: false,
        footer,
    }
    .render(s, cx)
}
