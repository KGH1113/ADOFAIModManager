use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct Active {
    id: String,
    request: String,
    cancelled: bool,
}
fn start(s: &mut Shell, item: &CatalogMod, cx: &mut Context<Shell>) {
    if s.locked()
        || s.status["detected"] != true
        || s.status["gameRunning"] == true
        || item.url.is_empty()
    {
        return;
    }
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let request = format!("catalog-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let active = Active {
        id: item.id.clone(),
        request: request.clone(),
        cancelled: false,
    };
    if s.catalog.preview {
        s.busy = Some("catalog.downloading");
        s.catalog.download = Some(active);
        cx.notify();
        return;
    }
    let backend = s.backend.clone();
    let url = item.url.clone();
    if s.operate(
        "catalog.downloading",
        cx,
        async move { amm_core::download_mod(&backend, url, request).await },
        |s, result, cx| {
            let cancelled = s.catalog.download.take().is_none_or(|d| d.cancelled);
            match result {
                Ok(token) if cancelled => discard(s, token),
                Ok(token) => handoff(s, token, cx),
                Err(error) if !cancelled && error != "cancelled" => {
                    s.notify_user("operation.failed", "error.download_unavailable", cx)
                }
                _ => {}
            }
        },
    ) {
        s.catalog.download = Some(active);
    }
}

fn discard(s: &Shell, token: String) {
    let backend = s.backend.clone();
    s.io.spawn(async move {
        let _ = amm_core::discard_download(&backend, token).await;
    });
}

/// Temporary token boundary until the Mods page lands. Replace start/cancel
/// with mods::from_catalog and mods::cancel_download; that host then owns the
/// request, inspection and confirmation. Never install without confirmation.
fn handoff(s: &mut Shell, token: String, cx: &mut Context<Shell>) {
    discard(s, token);
    s.notify_user("operation.failed", "operation.retry", cx);
}

fn cancel(s: &mut Shell, cx: &mut Context<Shell>) {
    let Some(active) = &mut s.catalog.download else {
        return;
    };
    if s.catalog.preview {
        s.catalog.download = None;
        s.busy = None;
    } else {
        active.cancelled = true;
        let request = active.request.clone();
        let backend = s.backend.clone();
        s.io.spawn(async move {
            let _ = amm_core::cancel_download(&backend, request).await;
        });
    }
    cx.notify();
}

pub(super) fn progress(s: &Shell, cx: &Context<Shell>) -> Option<Div> {
    let download = s.catalog.download.as_ref()?;
    let name = s
        .catalog
        .list
        .data
        .as_ref()
        .and_then(|items| items.iter().find(|m| m.id == download.id))
        .map_or(&download.id, |m| &m.name);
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
                !download.cancelled,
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
    let pending = s.catalog.download.as_ref().is_some_and(|d| d.id == m.id);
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
        cx.listener(move |s, _, _, cx| start(s, &item, cx)),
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

#[cfg(debug_assertions)]
pub(super) fn mock(s: &mut Shell, id: &str, cx: &mut Context<Shell>) {
    let m = s
        .catalog
        .list
        .data
        .as_ref()
        .unwrap()
        .iter()
        .find(|m| m.id == id)
        .unwrap()
        .clone();
    start(s, &m, cx)
}
