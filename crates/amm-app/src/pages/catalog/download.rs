use super::*;

use crate::pages::mods as imports;

/// Mods owns downloads and tokens, including inspection and confirmation.
fn active_id(s: &Shell) -> Option<&str> {
    #[cfg(debug_assertions)]
    if s.catalog.preview && s.busy == Some("catalog.downloading") {
        return preview::downloading();
    }
    s.mods.download().map(|download| download.id.as_str())
}

fn cancel(s: &mut Shell, cx: &mut Context<Shell>) {
    #[cfg(debug_assertions)]
    if s.catalog.preview {
        s.busy = None;
        cx.notify();
        return;
    }
    imports::cancel_download(s, cx);
}

pub(super) fn progress(s: &Shell, cx: &Context<Shell>) -> Option<Div> {
    let id = active_id(s)?;
    let name = s
        .catalog
        .list
        .data
        .as_ref()
        .and_then(|items| items.iter().find(|m| m.id == id))
        .map_or(id, |m| &m.name);
    Some(
        row()
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgba(BORDER))
            .h(u(57.))
            .px(u(28.))
            .justify_between()
            .child(
                muted(s.locale.format("catalog.downloading", &[("name", name)]))
                    .min_w_0()
                    .truncate(),
            )
            .child(button(
                "cancel",
                Variant::Ghost,
                ButtonSize::Small,
                None,
                s.t("common.cancel"),
                true,
                cx.listener(|s, _, _, cx| cancel(s, cx)),
            )),
    )
}

pub(super) fn button_for(
    s: &Shell,
    m: &CatalogMod,
    installed: Option<&InstalledMod>,
    card: Option<bool>,
    cx: &Context<Shell>,
) -> Stateful<Div> {
    let current = installed.is_some_and(|i| mods::same_version(&i.version, &m.version));
    let pending = active_id(s) == Some(m.id.as_str());
    let enabled = m.can_download(
        installed.map(|i| i.version.as_str()),
        s.status["detected"] == true,
        s.status["gameRunning"] == true,
        s.locked() || s.status_task.is_some(),
    );
    let label = if current {
        "catalog.installed"
    } else if card == Some(true) {
        "common.install"
    } else {
        "catalog.download"
    };
    let item = m.clone();
    button(
        "download",
        if current {
            Variant::Secondary
        } else {
            Variant::Primary
        },
        if card.is_some() {
            ButtonSize::Small
        } else {
            ButtonSize::Normal
        },
        None,
        "",
        enabled,
        cx.listener(move |s, _, _, cx| imports::from_catalog(s, &item, cx)),
    )
    .when(card.is_some(), |e| {
        e.min_w_0().flex_1().px(u(4.)).gap(u(5.)).text_size(u(11.))
    })
    .when_else(
        pending,
        |e| {
            e.child(icon("loading", 16., PRIMARY_TEXT).with_animation(
                "spinner",
                Animation::new(Duration::from_secs(1)).repeat(),
                |svg, delta| svg.with_transformation(Transformation::rotate(percentage(delta))),
            ))
        },
        |e| {
            e.child(if current {
                icon("check", 16., BRAND_TEXT)
            } else {
                icon("download", 16., PRIMARY_TEXT)
            })
        },
    )
    .child(div().min_w_0().truncate().child(s.t(label)))
    .tooltip(tooltip(if current {
        version(s, "catalog.installedVersion", &m.version)
    } else {
        s.t("catalog.download")
    }))
}
