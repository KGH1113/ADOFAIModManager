use super::*;

/// Mods owns downloads and tokens, including inspection and confirmation.
fn active_id(s: &Store) -> Option<&str> {
    #[cfg(debug_assertions)]
    if s.preview && s.app.ui.busy == Some("catalog.downloading") {
        return preview::downloading();
    }
    s.app.mods.download().map(|download| download.id.as_str())
}

fn cancel(s: &mut Store, cx: &mut Context<Store>) {
    // A preview scene has no download to stop: it only ends the "downloading" row.
    if s.preview {
        s.app.ui.busy = None;
        cx.notify();
        return;
    }
    s.dispatch(
        amm_domain::Action::Mods(mods::action::Action::CancelDownload),
        cx,
    );
}

pub(super) fn progress(s: &Store, cx: &Context<Store>) -> Option<Div> {
    let id = active_id(s)?;
    let name = s
        .app
        .catalog
        .items()
        .iter()
        .find(|m| m.id == id)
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
                muted(
                    s.app
                        .settings
                        .locale
                        .format("catalog.downloading", &[("name", name)]),
                )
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
    s: &Store,
    m: &CatalogMod,
    installed: Option<&InstalledMod>,
    card: Option<bool>,
    cx: &Context<Store>,
) -> Stateful<Div> {
    let current = installed.is_some_and(|i| mods::same_version(&i.version, &m.version));
    let pending = active_id(s) == Some(m.id.as_str());
    let enabled = m.can_download(
        installed.map(|i| i.version.as_str()),
        s.app.game.detected(),
        s.app.game.game_running(),
        s.locked() || s.app.game.loading,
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
        cx.listener(move |s, _, _, cx| {
            s.dispatch(
                amm_domain::Action::Mods(mods::action::Action::DownloadFromCatalog {
                    slug: item.id.clone(),
                    version: item.version.clone(),
                    url: item.url.clone(),
                }),
                cx,
            )
        }),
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
