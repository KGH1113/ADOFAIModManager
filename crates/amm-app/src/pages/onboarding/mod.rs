use crate::{shell::Shell, ui::page_header};
use gpui::{prelude::*, *};

#[derive(Default)]
pub struct State {}

pub fn render(s: &mut Shell, _: &mut Window, _: &mut Context<Shell>) -> AnyElement {
    page_header(
        "",
        s.t("ADOFAI Mod Manager"),
        s.t("onboarding.welcome.subtitle"),
        s.compact,
    )
    .into_any_element()
}
