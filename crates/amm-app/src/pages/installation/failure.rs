use super::{
    dialogs::*,
    flow::{Answer, can_elevate},
};
use crate::{shell::Shell, ui::*};
use amm_models::installation::umm::Kind;
use gpui::{prelude::*, *};

pub(super) fn guide(s: &Shell, cx: &mut Context<Shell>) -> Option<Div> {
    let update = &s.installation.manager.update;
    let f = update.failure.as_ref()?;
    let platform = s.installation.platform();
    let guide = f.guide(platform);
    let values: Vec<_> = guide.values.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let eyebrow = match update.kind {
        Kind::Option => "umm.failure.eyebrowOption",
        Kind::Update => "umm.failure.eyebrow",
        _ => "umm.failure.eyebrowInstall",
    };
    let body = column().child(label(s, "umm.failure.stepsTitle")).children(
        (1..=guide.steps).map(|i| numbered(i.into(), s.t(&format!("{}.step{i}", guide.key)))),
    );
    let footer = actions()
        .child(cancel(s, "common.close", cx))
        .child(button(
            "retry-umm",
            Variant::Secondary,
            ButtonSize::Normal,
            None,
            s.t("umm.action.retry"),
            !s.locked(),
            cx.listener(|s, _, _, cx| s.umm_answer(Answer::Retry, cx)),
        ))
        .when(can_elevate(platform, update.kind, Some(f)), |e| {
            e.child(button(
                "admin-umm",
                Variant::Primary,
                ButtonSize::Normal,
                None,
                s.t("umm.action.elevated"),
                !s.locked(),
                cx.listener(|s, _, _, cx| s.umm_answer(Answer::Elevated, cx)),
            ))
        });
    Some(
        Panel {
            title: s.t(&format!("{}.title", guide.key)),
            description: s.locale.format(&guide.reason_key, &values),
            eyebrow: Some(("alert", eyebrow)),
            body: Some(body),
            footer,
            wide: true,
        }
        .render(s, cx),
    )
}
