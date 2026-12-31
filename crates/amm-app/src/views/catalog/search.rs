use super::*;
pub(super) use crate::ui::search_input::Input;

pub(super) fn setup(s: &mut Store, cx: &mut Context<Store>) {
    if s.view.catalog.search.is_some() {
        return;
    }
    let value = s.app.catalog.browser.filter().search.clone();
    let input = cx.new(|cx| Input::new(value, cx));
    cx.observe(&input, |s, input, cx| {
        let value = input.read(cx).value().to_owned();
        if value != s.app.catalog.browser.filter().search {
            dispatch(s, Action::Search(value), cx);
        }
    })
    .detach();
    s.view.catalog.search = Some(input);
}
pub(super) fn clear(s: &Store, cx: &mut App) {
    if let Some(input) = &s.view.catalog.search {
        input.update(cx, |i, cx| i.set_value("", cx));
    }
}

pub(super) fn render(s: &Store, w: &Window, cx: &Context<Store>) -> Stateful<Div> {
    let input = s.view.catalog.search.clone().unwrap();
    search_input::field("catalog-search", input, s.t("catalog.search"), w, cx).when(
        !s.app.catalog.browser.filter().search.is_empty(),
        |e| {
            e.child(
                icon_button(
                    "clear-search",
                    "close",
                    s.t("manager.clearSearch"),
                    true,
                    cx.listener(|s, _, _, cx| clear(s, cx)),
                )
                .size(u(20.)),
            )
        },
    )
}
