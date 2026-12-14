use super::*;
use crate::platform;
use catalog::Version;

fn link(s: &Shell, id: &'static str, url: &str) -> Stateful<Div> {
    let url = url.to_owned();
    button(
        id,
        Variant::Ghost,
        ButtonSize::Small,
        Some("external"),
        s.t(id),
        true,
        move |_, _, cx| {
            let _ = platform::open_external(cx, &url);
        },
    )
}
fn stats(s: &Shell, m: &CatalogMod) -> Div {
    let metric =
        |name: &str, text: String| row().gap(u(6.)).child(icon(name, 16., MUTED)).child(text);
    row()
        .gap(u(20.))
        .text_size(u(12.))
        .text_color(rgb(MUTED))
        .child(metric(
            "download",
            count(s, "catalog.downloads", m.download_count),
        ))
        .child(metric("heart", count(s, "catalog.likes", m.likes)))
        .child(metric("calendar", date(s, m.uploaded_at)))
}

fn description(s: &Shell, item: &CatalogMod, release: Option<&Version>) -> Div {
    let mut body = column().gap(u(20.)).pr(u(14.)).child(markdown::render(
        "description",
        if item.description.is_empty() {
            s.t("catalog.noDescription")
        } else {
            item.description.clone()
        }
        .as_str(),
    ));
    if let Some(r) = release {
        body = body.child(
            column()
                .gap(u(10.))
                .border_t_1()
                .border_color(rgba(BORDER))
                .pt(u(16.))
                .child(heading(
                    format!("{} · {}", s.t("catalog.releaseNotes"), r.version),
                    12.,
                ))
                .child(markdown::render(
                    "release",
                    if r.notes.is_empty() {
                        s.t("catalog.noReleaseNotes")
                    } else {
                        r.notes.clone()
                    }
                    .as_str(),
                )),
        );
    }
    column()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .gap(u(14.))
        .items_start()
        .child(heading(s.t("catalog.description"), 15.))
        .child(scroll_area("mod-description").flex_1().child(body))
        .when_some(item.project_url.as_deref(), |e, url| {
            e.child(link(s, "catalog.website", url))
        })
}

fn version_panel(
    s: &Shell,
    q: &Query<Detail>,
    installed: Option<&InstalledMod>,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> Stateful<Div> {
    let width = if s.compact { 240. } else { 280. };
    let pad = if s.compact { 14. } else { 20. };
    let hint = |key: &str| muted(s.t(key)).text_size(u(12.)).line_height(u(18.));
    let mut panel = column()
        .w_full()
        .gap(u(10.))
        .child(heading(s.t("catalog.versions"), 15.))
        .child(hint("catalog.versionsHint"));
    let id = s.catalog.browser.version_id.as_deref();
    if q.failed {
        panel = panel.child(hint("catalog.versionsError")).child(button(
            "retry-detail",
            Variant::Secondary,
            ButtonSize::Small,
            None,
            s.t("operation.retry"),
            true,
            cx.listener(|s, _, _, cx| {
                if let Some(id) = s.catalog.browser.selected_id.clone() {
                    load_detail(s, id, true, cx)
                }
            }),
        ));
    } else if let Some(d) = &q.data {
        if let Some(selected) = d.selected(id) {
            let labels = d
                .versions
                .iter()
                .map(|v| {
                    if v.version == d.latest_version {
                        format!("{} · {}", v.version, s.t("catalog.latest"))
                    } else {
                        v.version.clone()
                    }
                })
                .collect();
            let idx = d
                .versions
                .iter()
                .position(|v| v.id == selected.id)
                .unwrap_or_default();
            let ids = d.versions.iter().map(|v| v.id.clone()).collect::<Vec<_>>();
            let weak = cx.weak_entity();
            let select = select(
                "versions",
                labels,
                idx,
                width - 2. * pad - 2.,
                w,
                cx,
                move |i, _, cx| {
                    let _ = weak.update(cx, |s, cx| {
                        s.catalog.browser.version_id = Some(ids[i].clone());
                        cx.notify();
                    });
                },
            )
            .into_any_element();
            let blocked = if s.status["detected"] != true {
                Some("error.choose_game")
            } else if s.status["gameRunning"] == true {
                Some("error.game_running")
            } else {
                None
            };
            let item = d.download(id).unwrap();
            panel = panel
                .child(
                    column()
                        .gap(u(6.))
                        .mt(u(8.))
                        .child(hint("catalog.version").text_size(u(11.)))
                        .child(select),
                )
                .when(selected.released_at > 0, |e| {
                    e.child(
                        muted(s.locale.format(
                            "catalog.released",
                            &[("date", &date(s, selected.released_at))],
                        ))
                        .text_size(u(12.)),
                    )
                })
                .child(download::button_for(s, &item, installed, None, cx).mt(u(4.)))
                .when_some(blocked, |e, key| e.child(hint(key)))
                .when_some(selected.project_url.as_deref(), |e, url| {
                    e.child(link(s, "catalog.releaseSource", url))
                });
        } else {
            panel = panel.child(hint("catalog.versionsEmpty"));
        }
    } else {
        panel = panel.child(hint("catalog.versionsLoading"));
    }
    div()
        .id("version-panel")
        .w(u(width))
        .max_h_full()
        .overflow_y_scroll()
        .flex_shrink_0()
        .bg(rgb(CARD))
        .rounded(u(14.))
        .border_1()
        .border_color(rgba(BORDER))
        .p(u(pad))
        .child(panel)
}

pub(super) fn render(
    s: &Shell,
    summary: &CatalogMod,
    installed: Option<&InstalledMod>,
    w: &mut Window,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let query = &s.catalog.details[&summary.id];
    let item = query.data.as_ref().map_or(summary, |d| &d.item);
    let selected = query
        .data
        .as_ref()
        .and_then(|d| d.selected(s.catalog.browser.version_id.as_deref()));
    let pad = if s.compact { 20. } else { 28. };
    let gap = if s.compact { 12. } else { 20. };
    let nav = row()
        .h(u(if s.compact { 79. } else { 91. }))
        .pt(u(28.))
        .px(u(pad))
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgba(BORDER))
        .child(button(
            "back",
            Variant::Ghost,
            ButtonSize::Small,
            Some("left"),
            s.t("catalog.back"),
            true,
            cx.listener(|s, _, w, cx| {
                s.catalog.browser.select(None);
                if let Some(focus) = &s.catalog.title {
                    w.focus(focus);
                }
                cx.notify();
            }),
        ));
    let header = row()
        .gap(u(16.))
        .child(artwork::render(s, item, 64.))
        .child(
            column()
                .min_w_0()
                .gap(u(6.))
                .child(
                    row()
                        .gap(u(10.))
                        .child(
                            heading(item.name.clone(), 26.)
                                .truncate()
                                .min_w_0()
                                .when_some(s.catalog.title.as_ref(), |e, f| e.track_focus(f)),
                        )
                        .when(item.pinned, |e| e.child(pinned(s))),
                )
                .child(
                    row()
                        .gap(u(4.))
                        .child(
                            muted(fallback(&item.author).to_owned())
                                .truncate()
                                .min_w_0(),
                        )
                        .when_some(installed, |e, i| {
                            e.child(
                                muted(format!(
                                    "· {}",
                                    version(s, "catalog.installedVersion", &i.version)
                                ))
                                .text_color(rgb(BRAND_TEXT))
                                .flex_shrink_0(),
                            )
                        }),
                ),
        );
    let columns = row()
        .flex_1()
        .min_h_0()
        .items_start()
        .border_t_1()
        .border_color(rgba(BORDER))
        .pt(u(gap))
        .gap(u(if s.compact { 16. } else { 28. }))
        .child(description(s, item, selected))
        .child(version_panel(s, query, installed, w, cx));
    let body = column()
        .px(u(pad))
        .py(u(if s.compact { 16. } else { 28. }))
        .gap(u(gap))
        .flex_1()
        .min_h_0()
        .child(header)
        .child(stats(s, item))
        .when(!item.tags.is_empty(), |e| e.child(tags(item)))
        .when_some(item.deprecated_after.as_deref(), |e, v| {
            e.child(deprecation(s, v))
        })
        .child(columns);
    column()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(nav)
        .child(body)
        .into_any_element()
}
