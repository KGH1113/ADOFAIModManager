use crate::{shell::Shell, ui::page_header};
use gpui::{prelude::*, *};

#[derive(Default)]
pub struct State {}

pub fn render(s: &mut Shell, _: &mut Window, _: &mut Context<Shell>) -> AnyElement {
    page_header(
        "TUF MODS",
        s.t("모드 찾기"),
        s.t("manager.discover.subtitle"),
        s.compact,
    )
    .into_any_element()
}
