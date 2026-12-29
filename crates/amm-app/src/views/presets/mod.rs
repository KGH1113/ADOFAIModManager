//! The Presets page: matches the Mods page layout and keeps each row minimal:
//! name (active badge) on the left, apply / rename / delete on the right.
mod modal;
pub use modal::{ViewState, overlay};

use crate::{
    store::Store,
    ui::{theme::*, *},
};
use amm_domain::{
    Action,
    presets::{self, PresetMeta, state::Notice},
};
use gpui::{prelude::*, *};

fn mods_path(s: &Store) -> Option<String> {
    s.app.mods.game.mods_path.clone().or_else(|| {
        s.app
            .game
            .status
            .as_ref()
            .and_then(|st| st.status.as_ref())
            .and_then(|info| info.mods_path.clone())
    })
}

pub fn render(s: &mut Store, _: &mut Window, cx: &mut Context<Store>) -> AnyElement {
    if !s.app.presets.loaded && !s.app.presets.loading {
        s.dispatch(Action::Presets(presets::Action::Load), cx);
    }

    let busy = s.app.presets.busy;
    let game_running = s.app.game.game_running();
    let has_mods_path = mods_path(s).is_some();
    let presets_list = s.app.presets.presets.clone();
    let active_id = s.app.presets.active_id.clone();
    let error = s.app.presets.error.clone();
    let notice = s.app.presets.notice.clone();

    let header = column()
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgba(BORDER))
        .pt(u(if s.app.ui.compact { 32. } else { 48. }))
        .px(u(if s.app.ui.compact { 24. } else { 28. }))
        .pb(u(if s.app.ui.compact { 10. } else { 24. }))
        .child(
            div()
                .text_size(u(11.))
                .line_height(u(16.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(MUTED))
                .child("MOD PRESETS"),
        )
        .child(
            row()
                .mt(u(6.))
                .justify_between()
                .child(heading("프리셋", 26.).line_height(u(32.5)))
                .child(
                    row()
                        .gap(u(8.))
                        .child(button(
                            "preset-import",
                            Variant::Secondary,
                            ButtonSize::Small,
                            Some("download"),
                            "가져오기",
                            !busy,
                            cx.listener(|_s, _, _, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: Some("프리셋 파일(.ammpreset) 선택".into()),
                                });
                                cx.spawn(async move |this, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(path) = paths.into_iter().next() {
                                            let src_path = path.to_string_lossy().into_owned();
                                            let _ = this.update(cx, |s, cx| {
                                                s.dispatch(
                                                    Action::Presets(presets::Action::Import {
                                                        src_path,
                                                    }),
                                                    cx,
                                                );
                                            });
                                        }
                                    }
                                })
                                .detach();
                            }),
                        ))
                        .child(button(
                            "preset-create",
                            Variant::Primary,
                            ButtonSize::Small,
                            Some("add"),
                            "새 프리셋",
                            !busy,
                            cx.listener(|s, _, _, cx| {
                                let n = s.app.presets.presets.len() + 1;
                                let name = format!("프리셋 {n}");
                                s.dispatch(
                                    Action::Presets(presets::Action::Create {
                                        name,
                                        mods_path: String::new(),
                                    }),
                                    cx,
                                );
                            }),
                        )),
                ),
        )
        .child(
            muted(format!("{}개의 프리셋", presets_list.len()))
                .mt(u(8.))
                .text_size(u(13.))
                .line_height(u(19.5)),
        );

    let content = if presets_list.is_empty() {
        column()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(u(8.))
            .child(muted("아직 저장된 프리셋이 없습니다.").text_size(u(14.)))
            .child(muted("우측 상단의 '새 프리셋'으로 프리셋을 만들어 보세요.").text_size(u(12.5)))
            .into_any_element()
    } else {
        scroll_area("preset-list")
            .flex_1()
            .px(u(28.))
            .py(u(8.))
            .children(presets_list.into_iter().enumerate().map(|(i, meta)| {
                let is_active = active_id.as_deref() == Some(meta.id.as_str());
                preset_row(i, meta, is_active, busy, game_running, has_mods_path, cx)
            }))
            .into_any_element()
    };

    let toast_el = if let Some(err) = error {
        Some(
            row()
                .flex_shrink_0()
                .justify_center()
                .pt(u(4.))
                .pb(u(18.))
                .child(toast(
                    "preset-err-dismiss",
                    "오류".to_string(),
                    err,
                    "닫기".to_string(),
                    cx.listener(|s, _, _, cx| {
                        s.dispatch(Action::Presets(presets::Action::DismissError), cx)
                    }),
                )),
        )
    } else if let Some(n) = notice {
        let (title, msg) = match n {
            Notice::Saved(name) => (
                "프리셋 저장 완료",
                format!("'{name}' 프리셋으로 백업했습니다."),
            ),
            Notice::Applied(name) => (
                "프리셋 적용 완료",
                format!("'{name}' 프리셋을 적용했습니다."),
            ),
            Notice::Renamed(name) => (
                "이름 변경 완료",
                format!("이름을 '{name}'(으)로 변경했습니다."),
            ),
            Notice::Deleted(name) => (
                "프리셋 삭제 완료",
                format!("'{name}' 프리셋을 삭제했습니다."),
            ),
            Notice::Exported(path) => ("내보내기 완료", path),
            Notice::Imported(name) => ("가져오기 완료", format!("'{name}' 프리셋을 가져왔습니다.")),
        };
        Some(
            row()
                .flex_shrink_0()
                .justify_center()
                .pt(u(4.))
                .pb(u(18.))
                .child(toast(
                    "preset-notice-dismiss",
                    title.to_string(),
                    msg,
                    "닫기".to_string(),
                    cx.listener(|s, _, _, cx| {
                        s.dispatch(Action::Presets(presets::Action::DismissNotice), cx)
                    }),
                )),
        )
    } else {
        None
    };

    column()
        .size_full()
        .child(header)
        .child(content)
        .children(toast_el)
        .into_any_element()
}

fn preset_row(
    idx: usize,
    meta: PresetMeta,
    is_active: bool,
    busy: bool,
    game_running: bool,
    has_mods_path: bool,
    cx: &mut Context<Store>,
) -> Div {
    let apply_id = meta.id.clone();
    let rename_id = meta.id.clone();
    let delete_id = meta.id.clone();
    let can_apply = !busy && !game_running && has_mods_path;

    row()
        .items_center()
        .justify_between()
        .py(u(14.))
        .border_b_1()
        .border_color(rgba(BORDER))
        .child(
            row()
                .gap(u(8.))
                .items_center()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(FOREGROUND))
                        .child(meta.name),
                )
                .when(is_active, |r| {
                    r.child(
                        div()
                            .px(u(7.))
                            .py(u(1.))
                            .rounded(u(999.))
                            .bg(rgba(0x7ccf0024))
                            .text_size(u(11.))
                            .text_color(rgb(BRAND_TEXT))
                            .child("활성"),
                    )
                }),
        )
        .child(
            row()
                .gap(u(6.))
                .items_center()
                .when(!is_active, |r| {
                    r.child(button(
                        ("preset-apply", idx),
                        Variant::Primary,
                        ButtonSize::Small,
                        None,
                        "적용",
                        can_apply,
                        cx.listener(move |s, _, _, cx| {
                            if let Some(mp) = mods_path(s) {
                                s.dispatch(
                                    Action::Presets(presets::Action::Apply {
                                        id: apply_id.clone(),
                                        mods_path: mp,
                                    }),
                                    cx,
                                );
                            }
                        }),
                    ))
                })
                .child(
                    button(
                        ("preset-rename", idx),
                        Variant::Ghost,
                        ButtonSize::Small,
                        Some("sliders"),
                        "",
                        !busy,
                        cx.listener(move |s, _, _, cx| {
                            s.dispatch(
                                Action::Presets(presets::Action::StartRename(rename_id.clone())),
                                cx,
                            );
                        }),
                    )
                    .tooltip(tooltip("이름 수정")),
                )
                .child(
                    button(
                        ("preset-delete", idx),
                        Variant::Ghost,
                        ButtonSize::Small,
                        Some("trash"),
                        "",
                        !busy,
                        cx.listener(move |s, _, _, cx| {
                            s.dispatch(
                                Action::Presets(presets::Action::Delete(delete_id.clone())),
                                cx,
                            );
                        }),
                    )
                    .tooltip(tooltip("삭제")),
                ),
        )
}
