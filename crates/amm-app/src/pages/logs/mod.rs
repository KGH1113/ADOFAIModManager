use crate::{shell::Shell, ui::page_header};
use gpui::{prelude::*, *};

#[derive(Default)]
pub struct State {}

pub fn render(s: &mut Shell, _: &mut Window, _: &mut Context<Shell>) -> AnyElement {
    page_header("GAME LOGS", s.t("로그"), s.t("게임 실행 기록"), s.compact).into_any_element()
}
