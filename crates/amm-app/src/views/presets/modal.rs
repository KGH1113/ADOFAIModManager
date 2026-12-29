//! Settings-style modal for editing a preset:
//! Tab 1 (`일반`): rename and export (`.amm`).
//! Tab 2 (`모드`): inspect installed mods in this preset.
use super::mods_path;
use crate::{
    store::Store,
    ui::{theme::*, *},
    views::catalog::search::Input as NativeInput,
};
use amm_domain::{Action, presets};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Mods,
}

#[derive(Default)]
pub struct ViewState {
    pub tab: Tab,
    pub rename_draft: String,
    pub editing_id: Option<String>,
    pub name_input: Option<Entity<NativeInput>>,
}

pub fn overlay(s: &mut Store, window: &mut Window, cx: &mut Context<Store>) -> Option<AnyElement> {
    let id = s.app.presets.renaming_id.clone()?;
    let meta = s.app.presets.find(&id)?.clone();

    if s.view.presets.editing_id.as_deref() != Some(id.as_str()) {
        s.view.presets.editing_id = Some(id.clone());
        s.view.presets.tab = Tab::General;
        s.view.presets.rename_draft = meta.name.clone();
        if let Some(input) = &s.view.presets.name_input {
            let name = meta.name.clone();
            input.update(cx, |i, cx| i.set_value(name, cx));
        } else {
            let name = meta.name.clone();
            let input = cx.new(|cx| NativeInput::new(name, cx));
            cx.observe(&input, |s, input, cx| {
                s.view.presets.rename_draft = input.read(cx).value().to_string();
                cx.notify();
            })
            .detach();
            s.view.presets.name_input = Some(input);
        }
    }
    let name_input = s.view.presets.name_input.clone().unwrap();
    let _ = window;

    let tab = s.view.presets.tab;
    let busy = s.app.presets.busy;
    let export_id = meta.id.clone();
    let export_name = meta.name.clone();

    let nav = column()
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
        .child(heading("프리셋 수정", 17.).px(u(12.)).pb(u(14.)))
        .child(
            sidebar_item(
                "preset-tab-general",
                tab == Tab::General,
                icon(
                    "sliders",
                    18.,
                    if tab == Tab::General {
                        PRIMARY_TEXT
                    } else {
                        MUTED
                    },
                ),
                "일반",
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.view.presets.tab = Tab::General;
                cx.notify();
            })),
        )
        .child(
            sidebar_item(
                "preset-tab-mods",
                tab == Tab::Mods,
                icon(
                    "puzzle",
                    18.,
                    if tab == Tab::Mods {
                        PRIMARY_TEXT
                    } else {
                        MUTED
                    },
                ),
                "모드",
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.view.presets.tab = Tab::Mods;
                cx.notify();
            })),
        );

    let panel_title = match tab {
        Tab::General => "일반",
        Tab::Mods => "모드",
    };

    let body: AnyElement = match tab {
        Tab::General => {
            let rename_id = meta.id.clone();
            let draft = s.view.presets.rename_draft.clone();
            let draft_empty = draft.trim().is_empty();
            column()
                .flex_1()
                .gap(u(18.))
                .child(
                    column()
                        .gap(u(8.))
                        .child(heading("프리셋 이름", 14.))
                        .child(
                            row()
                                .gap(u(8.))
                                .items_center()
                                .child(crate::views::catalog::search::render_field(
                                    "preset-name-input",
                                    name_input,
                                    "이름 입력…".to_string(),
                                    window,
                                    cx,
                                ))
                                .child(button(
                                    "preset-modal-save-name",
                                    Variant::Primary,
                                    ButtonSize::Small,
                                    None,
                                    "저장",
                                    !busy && !draft_empty,
                                    cx.listener(move |s, _, _, cx| {
                                        let name = s.view.presets.rename_draft.clone();
                                        s.view.presets.editing_id = None;
                                        s.dispatch(
                                            Action::Presets(presets::Action::Rename {
                                                id: rename_id.clone(),
                                                name,
                                            }),
                                            cx,
                                        );
                                    }),
                                )),
                        ),
                )
                .child(div().h(u(1.)).w_full().bg(rgba(BORDER)))
                .child(
                    row()
                        .items_center()
                        .justify_between()
                        .child(
                            column()
                                .gap(u(2.))
                                .child(heading("현재 모드 가져오기", 14.))
                                .child(
                                    muted("지금 Mods 폴더의 내용을 이 프리셋으로 덮어씁니다.")
                                        .text_size(u(12.5)),
                                ),
                        )
                        .child(button(
                            "preset-modal-sync-current",
                            Variant::Secondary,
                            ButtonSize::Small,
                            Some("download"),
                            "가져오기",
                            !busy && mods_path(s).is_some(),
                            cx.listener({
                                let sync_name = meta.name.clone();
                                move |s, _, _, cx| {
                                    if let Some(mp) = mods_path(s) {
                                        s.dispatch(
                                            Action::Presets(presets::Action::Create {
                                                name: sync_name.clone(),
                                                mods_path: mp,
                                            }),
                                            cx,
                                        );
                                    }
                                }
                            }),
                        )),
                )
                .child(div().h(u(1.)).w_full().bg(rgba(BORDER)))
                .child(
                    row()
                        .items_center()
                        .justify_between()
                        .child(
                            column()
                                .gap(u(2.))
                                .child(heading("프리셋 내보내기", 14.))
                                .child(
                                muted(
                                    "이 프리셋을 .ammpreset 파일로 내보내 공유하거나 보관합니다.",
                                )
                                .text_size(u(12.5)),
                            ),
                        )
                        .child(button(
                            "preset-modal-export",
                            Variant::Secondary,
                            ButtonSize::Small,
                            Some("external"),
                            "내보내기",
                            !busy,
                            cx.listener(move |_s, _, _, cx| {
                                let suggested =
                                    format!("{}.ammpreset", export_name.replace(' ', "_"));
                                let dir = std::env::var_os("USERPROFILE")
                                    .or_else(|| std::env::var_os("HOME"))
                                    .map(std::path::PathBuf::from)
                                    .unwrap_or_default();
                                let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
                                let id = export_id.clone();
                                cx.spawn(async move |this, cx| {
                                    if let Ok(Ok(Some(path))) = rx.await {
                                        let dest_path = path.to_string_lossy().into_owned();
                                        let _ = this.update(cx, |s, cx| {
                                            s.dispatch(
                                                Action::Presets(presets::Action::Export {
                                                    id,
                                                    dest_path,
                                                }),
                                                cx,
                                            );
                                        });
                                    }
                                })
                                .detach();
                            }),
                        )),
                )
                .into_any_element()
        }
        Tab::Mods => {
            let installed = s.app.mods.installed().to_vec();
            let has_mp = mods_path(s).is_some();
            let mut list = column().flex_1().min_h_0().gap(u(8.));
            list = list.child(
                row()
                    .justify_between()
                    .items_center()
                    .child(
                        muted(format!("현재 설치된 모드 {}개", installed.len())).text_size(u(12.5)),
                    )
                    .child(button(
                        "preset-modal-add-mod",
                        Variant::Secondary,
                        ButtonSize::Small,
                        Some("add"),
                        "모드 추가",
                        has_mp,
                        cx.listener(|s, _, _, cx| {
                            s.dispatch(Action::Mods(amm_domain::mods::Action::Add), cx);
                        }),
                    )),
            );
            if installed.is_empty() {
                list = list.child(
                    column()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .child(muted("설치된 모드가 없습니다.").text_size(u(13.))),
                );
            } else {
                list = list.child(scroll_area("preset-modal-mods").flex_1().children(
                    installed.into_iter().enumerate().map(|(i, m)| {
                        let to_remove = m.clone();
                        row()
                            .items_center()
                            .justify_between()
                            .py(u(10.))
                            .border_b_1()
                            .border_color(rgba(BORDER))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(u(13.5))
                                    .text_color(rgb(FOREGROUND))
                                    .child(m.name),
                            )
                            .child(button(
                                ("preset-modal-rm-mod", i),
                                Variant::Ghost,
                                ButtonSize::Small,
                                Some("trash"),
                                "",
                                !busy,
                                cx.listener(move |s, _, _, cx| {
                                    s.dispatch(
                                        Action::Mods(amm_domain::mods::Action::AskRemove(
                                            Box::new(to_remove.clone()),
                                        )),
                                        cx,
                                    );
                                }),
                            ))
                    }),
                ));
            }
            list.into_any_element()
        }
    };

    let dialog = row()
        .w(u(680.))
        .h(u(460.))
        .rounded(u(19.))
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgba(BORDER))
        .shadow_lg()
        .drag_over::<ExternalPaths>(|style, _, _, _| style.border_2().border_color(rgb(PRIMARY)))
        .on_drop(cx.listener(|s, files: &ExternalPaths, _, cx| {
            s.enqueue(crate::platform::archives(files.paths().to_vec()), cx)
        }))
        .child(nav)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .h_full()
                .p(u(24.))
                .gap(u(18.))
                .child(
                    row()
                        .items_center()
                        .justify_between()
                        .child(heading(panel_title, 18.))
                        .child(icon_button(
                            "preset-modal-close",
                            "close",
                            "닫기".to_string(),
                            true,
                            cx.listener(|s, _, _, cx| {
                                s.view.presets.editing_id = None;
                                s.dispatch(Action::Presets(presets::Action::CancelRename), cx);
                            }),
                        )),
                )
                .child(body),
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    Some(
        div()
            .id("preset-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000080))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.view.presets.editing_id = None;
                    s.dispatch(Action::Presets(presets::Action::CancelRename), cx);
                }),
            )
            .child(dialog)
            .into_any_element(),
    )
}
