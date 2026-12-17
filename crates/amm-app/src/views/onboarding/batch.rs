//! The recommended-mods install: the buttons that start and cancel it, and the dialog that shows
//! why it failed. The plan, the downloads and the engine calls are `amm_domain::onboarding`'s
//! and `amm_effects`'.
use super::*;

pub(super) fn start(s: &mut Shell, keys: &[Mod], all: bool, cx: &mut Context<Shell>) {
    if s.locked() {
        return;
    }
    #[cfg(debug_assertions)]
    if s.preview {
        preview::install(s, keys, cx);
        return;
    }
    let keys = keys.to_vec();
    s.dispatch(Action::Onboarding(Guide::Install { keys, all }), cx);
}
pub(super) fn cancel(s: &mut Shell, cx: &mut Context<Shell>) {
    s.dispatch(Action::Onboarding(Guide::Cancel), cx);
}

pub(super) fn error_dialog(s: &Shell, cx: &Context<Shell>) -> Option<AnyElement> {
    let b = &s.app.onboarding.batch;
    let (message, detail) = b.error.as_ref()?;
    let weak = cx.weak_entity();
    let body = column()
        .gap(u(14.))
        .when(*message != "operation.failed", |e| {
            e.child(muted(s.t(message)))
        })
        .child(
            row()
                .id("recommendation-details")
                .gap(u(4.))
                .cursor_pointer()
                .child(icon(
                    if b.details { "down" } else { "right" },
                    14.,
                    FOREGROUND,
                ))
                .child(s.t("operation.details"))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.dispatch(Action::Onboarding(Guide::ToggleErrorDetails), cx)
                })),
        )
        .when(b.details, |e| {
            e.child(
                scroll_area("failure-details")
                    .max_h(u(160.))
                    .h_auto()
                    .child(muted(detail.clone())),
            )
        })
        .child(row().justify_end().child(button(
            "close-failure",
            Variant::Secondary,
            ButtonSize::Normal,
            None,
            s.t("common.close"),
            true,
            cx.listener(|s, _, _, cx| s.dispatch(Action::Onboarding(Guide::CloseError), cx)),
        )));
    Some(
        dialog(
            s.t("operation.failed"),
            s.t("common.close"),
            body,
            false,
            move |_, cx| {
                let _ = weak.update(cx, |s, cx| {
                    s.dispatch(Action::Onboarding(Guide::CloseError), cx)
                });
            },
        )
        .into_any_element(),
    )
}
