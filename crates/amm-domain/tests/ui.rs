//! Scenarios for the window's own state (page, toast, size class, what holds the window) and
//! for the rules that connect it to the other features, run through `amm_domain::update`.
use amm_domain::{Action, AppState, Effect, Env, Page, Platform, logs, ui, update};

const ENV: Env = Env {
    now_ms: 0,
    platform: Platform::Macos,
    preview: false,
};

fn go(app: &mut AppState, action: ui::Action) -> Vec<Effect> {
    update(app, Action::Ui(action), &ENV)
}

fn notify(app: &mut AppState, title: &'static str) -> Vec<Effect> {
    go(
        app,
        ui::Action::Notify {
            title,
            message: "operation.retry",
        },
    )
}

fn ticks(effects: &[Effect]) -> Vec<(u64, u64)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::After { delay_ms, then } => match **then {
                Action::Ui(ui::Action::NoticeTick(seq)) => Some((*delay_ms, seq)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn the_window_starts_on_the_install_page_without_a_toast() {
    let app = AppState::default();
    assert_eq!(app.ui.page, Page::Install);
    assert!(app.ui.notice.is_none() && !app.ui.compact && !app.ui.settings_open);
    assert_eq!(app.busy(), None);
}

#[test]
fn navigating_changes_the_page_and_remembers_the_one_before() {
    let mut app = AppState::default();
    go(&mut app, ui::Action::Navigate(Page::Mods));
    assert_eq!((app.ui.page, app.ui.previous), (Page::Mods, Page::Install));
    go(&mut app, ui::Action::Navigate(Page::Logs));
    assert_eq!((app.ui.page, app.ui.previous), (Page::Logs, Page::Mods));
}

#[test]
fn leaving_a_page_closes_it_and_the_new_page_opens() {
    let mut app = AppState::default();
    go(&mut app, ui::Action::Navigate(Page::Mods));
    assert!(app.mods.open && !app.logs.open && !app.catalog.open);
    go(&mut app, ui::Action::Navigate(Page::Logs));
    assert!(!app.mods.open && app.logs.open);
    go(&mut app, ui::Action::Navigate(Page::Catalog));
    assert!(!app.logs.open && app.catalog.open);
    go(&mut app, ui::Action::Navigate(Page::Install));
    assert!(!app.catalog.open && !app.mods.open && !app.logs.open);
}

#[test]
fn navigating_tells_the_features_in_a_fixed_order() {
    let mut app = AppState::default();
    go(&mut app, ui::Action::Navigate(Page::Logs));
    assert_eq!(
        app.ui.applied,
        ["Game::Navigated", "Logs::Open", "Game::DismissPrompt"]
    );
    go(&mut app, ui::Action::Navigate(Page::Mods));
    assert_eq!(
        app.ui.applied,
        [
            "Game::Navigated",
            "Logs::Close",
            "Mods::Open",
            "Game::DismissPrompt"
        ]
    );
    go(&mut app, ui::Action::Navigate(Page::Catalog));
    assert_eq!(
        app.ui.applied,
        [
            "Game::Navigated",
            "Mods::Close",
            "Catalog::Open",
            "Game::DismissPrompt"
        ]
    );
    go(&mut app, ui::Action::Navigate(Page::Install));
    assert_eq!(
        app.ui.applied,
        ["Game::Navigated", "Catalog::Close", "Game::DismissPrompt"]
    );
}

#[test]
fn opening_the_catalog_asks_for_its_list_and_again_when_it_is_already_shown() {
    let mut app = AppState::default();
    let first = go(&mut app, ui::Action::Navigate(Page::Catalog));
    assert!(first.iter().any(|e| matches!(e, Effect::Catalog(_))));
    // The page is the same, but the catalog still gets its `Open`.
    go(&mut app, ui::Action::Navigate(Page::Catalog));
    assert!(app.catalog.open);
}

#[test]
fn a_page_that_stays_open_is_not_closed_and_reopened() {
    let mut app = AppState::default();
    go(&mut app, ui::Action::Navigate(Page::Logs));
    app.logs.copied = true;
    go(&mut app, ui::Action::Navigate(Page::Logs));
    // `Open` would have started a new read; the copy mark is still there.
    assert!(app.logs.open && app.logs.copied);
}

#[test]
fn navigating_closes_the_game_menu_and_dismisses_its_prompt() {
    let mut app = AppState::default();
    app.game.menu = true;
    go(&mut app, ui::Action::Navigate(Page::Mods));
    assert!(!app.game.menu);
}

#[test]
fn a_notice_shows_and_asks_for_a_timer() {
    let mut app = AppState::default();
    let effects = notify(&mut app, "operation.failed");
    let notice = app.ui.notice.as_ref().unwrap();
    assert_eq!(
        (notice.title, notice.message),
        ("operation.failed", "operation.retry")
    );
    assert_eq!(ticks(&effects), [(ui::NOTICE_MS, notice.seq)]);
}

#[test]
fn the_timer_takes_down_its_own_notice_and_no_other() {
    let mut app = AppState::default();
    let old = ticks(&notify(&mut app, "operation.failed"))[0].1;
    let new = ticks(&notify(&mut app, "error.invalid_game"))[0].1;
    assert_ne!(old, new);
    // The first notice was replaced: its timer must not take down the second.
    go(&mut app, ui::Action::NoticeTick(old));
    assert_eq!(app.ui.notice.as_ref().unwrap().title, "error.invalid_game");
    go(&mut app, ui::Action::NoticeTick(new));
    assert!(app.ui.notice.is_none());
}

#[test]
fn a_dismissed_notice_stays_gone_when_its_timer_fires() {
    let mut app = AppState::default();
    let seq = ticks(&notify(&mut app, "operation.failed"))[0].1;
    go(&mut app, ui::Action::DismissNotice);
    assert!(app.ui.notice.is_none());
    go(&mut app, ui::Action::NoticeTick(seq));
    assert!(app.ui.notice.is_none());
}

#[test]
fn the_size_class_follows_the_window() {
    let mut app = AppState::default();
    go(&mut app, ui::Action::SetCompact(true));
    assert!(app.ui.compact);
    go(&mut app, ui::Action::SetCompact(false));
    assert!(!app.ui.compact);
}

#[test]
fn the_settings_dialog_opens_and_closes() {
    let mut app = AppState::default();
    go(&mut app, ui::Action::OpenSettings);
    assert!(app.ui.settings_open && app.modal());
    go(&mut app, ui::Action::CloseSettings);
    assert!(!app.ui.settings_open && !app.modal());
}

#[test]
fn what_holds_the_window_comes_from_the_features_and_the_scene() {
    let mut app = AppState::default();
    assert!(!app.locked());
    app.onboarding.operation = Some("onboarding.recommend.installing");
    assert_eq!(app.busy(), Some("onboarding.recommend.installing"));
    assert!(app.locked());
    app.onboarding.operation = None;
    app.ui.busy = Some("preview");
    assert_eq!(app.busy(), Some("preview"));
}

#[test]
fn mods_learns_what_holds_the_window_from_any_action() {
    let mut app = AppState::default();
    assert!(!app.mods.gate.held());
    go(&mut app, ui::Action::OpenSettings);
    assert!(app.mods.gate.modal);
    go(&mut app, ui::Action::CloseSettings);
    assert!(!app.mods.gate.held());
    app.ui.busy = Some("preview");
    go(&mut app, ui::Action::SetCompact(false));
    assert!(app.mods.gate.busy);
    app.ui.busy = None;
    update(&mut app, Action::Logs(logs::Action::Close), &ENV);
    assert!(!app.mods.gate.busy);
}

#[test]
fn an_app_update_install_waits_while_the_window_is_held() {
    let mut app = AppState::default();
    assert!(!app.app_update.busy.engine);
    app.ui.busy = Some("preview");
    go(&mut app, ui::Action::SetCompact(false));
    assert!(app.app_update.busy.engine);
    app.ui.busy = None;
    go(&mut app, ui::Action::SetCompact(false));
    assert!(!app.app_update.busy.engine);
}

#[test]
fn an_app_update_install_waits_while_a_game_status_is_read() {
    let mut app = AppState::default();
    app.game.loading = true;
    go(&mut app, ui::Action::SetCompact(false));
    assert!(app.app_update.busy.engine);
    app.game.loading = false;
    go(&mut app, ui::Action::SetCompact(false));
    assert!(!app.app_update.busy.engine);
}
