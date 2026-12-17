//! Scenarios for the settings and the modal that shows them, run through `amm_domain::update`.
use amm_domain::{
    Action, AppState, Effect, Env, Platform,
    i18n::Locale,
    settings::{self, LANGS, Settings},
    ui, update,
};

const ENV: Env = Env {
    now_ms: 0,
    platform: Platform::Macos,
    preview: false,
};

fn app(prefs: Settings) -> AppState {
    AppState {
        settings: settings::State::new(prefs, Some("ko-KR".into())),
        ..Default::default()
    }
}

fn settings(app: &mut AppState, action: settings::Action) -> Vec<Effect> {
    update(app, Action::Settings(action), &ENV)
}

fn saves(effects: &[Effect]) -> Vec<(&Settings, u64)> {
    effects
        .iter()
        .filter_map(|e| match e {
            Effect::Settings(settings::Effect::Save { settings, seq }) => Some((settings, *seq)),
            _ => None,
        })
        .collect()
}

fn index(app: &AppState) -> usize {
    LANGS
        .iter()
        .position(|&lang| lang == app.settings.prefs.language)
        .unwrap_or_default()
}

#[test]
fn selecting_language_applies_once_without_touching_other_preferences() {
    let mut app = app(Settings {
        language: "ko".into(),
        auto_update: false,
        ..Default::default()
    });
    assert_eq!(index(&app), 1);
    for (i, label) in [(2, "General"), (4, "常规"), (3, "General"), (1, "일반")] {
        let effects = settings(&mut app, settings::Action::ChooseLanguage(i));
        assert_eq!(saves(&effects).len(), 1);
        assert_eq!(index(&app), i);
        assert_eq!(app.settings.t("settings.general"), label);
        // Picking the language that is already chosen is not a change.
        assert!(settings(&mut app, settings::Action::ChooseLanguage(i)).is_empty());
        assert!(!app.settings.prefs.auto_update);
    }
    assert_eq!(
        saves(&settings(&mut app, settings::Action::ChooseLanguage(0))).len(),
        1
    );
    assert!(settings(&mut app, settings::Action::ChooseLanguage(LANGS.len())).is_empty());
    assert_eq!(app.settings.prefs.language, "system");
}

#[test]
fn system_language_follows_the_operating_system() {
    let mut app = app(Settings::default());
    assert_eq!(app.settings.locale.language(), "ko");
    settings(&mut app, settings::Action::ChooseLanguage(2));
    assert_eq!(app.settings.locale.language(), "en");
    settings(&mut app, settings::Action::ChooseLanguage(0));
    assert_eq!(app.settings.locale.language(), "ko");
    assert_eq!(Locale::new("system", Some("ko-KR")).language(), "ko");
}

#[test]
fn every_change_saves_the_whole_file_in_order() {
    let mut app = app(Settings::default());
    let mut expected = Settings::default();

    let effects = settings(&mut app, settings::Action::ToggleAutoUpdate);
    expected.auto_update = false;
    assert_eq!(saves(&effects)[0].1, 1);
    assert!(!saves(&effects)[0].0.auto_update);

    let effects = settings(&mut app, settings::Action::ToggleUpdateNotify);
    expected.update_notify = false;
    assert_eq!(saves(&effects)[0].1, 2);
    assert!(!saves(&effects)[0].0.update_notify);

    let effects = settings(
        &mut app,
        settings::Action::RememberGame("/g/Game.app".into()),
    );
    assert_eq!(
        saves(&effects)[0].0.game_path.as_deref(),
        Some("/g/Game.app")
    );

    let effects = settings(
        &mut app,
        settings::Action::RememberAccount {
            path: "/g/Game.app".into(),
            id: "42".into(),
        },
    );
    assert_eq!(
        saves(&effects)[0].0.account_for(Some("/g/Game.app")),
        Some("42")
    );

    let effects = settings(&mut app, settings::Action::SeeWelcome);
    let seen = saves(&effects)[0].0;
    assert!(seen.welcome_seen && !seen.completed);

    let effects = settings(&mut app, settings::Action::CompleteGuide);
    let (done, seq) = saves(&effects)[0];
    assert!(done.completed && done.welcome_seen);
    assert_eq!(seq, 6);
    // Each toggle turns the value back.
    settings(&mut app, settings::Action::ToggleAutoUpdate);
    assert!(app.settings.prefs.auto_update);
}

#[test]
fn a_failed_save_tells_the_user_and_a_good_one_says_nothing() {
    let mut app = app(Settings::default());
    assert!(settings(&mut app, settings::Action::Saved(Ok(()))).is_empty());
    let effects = settings(&mut app, settings::Action::Saved(Err("disk full".into())));
    assert!(matches!(
        effects.as_slice(),
        [Effect::Settings(settings::Effect::SaveFailed)]
    ));
}

#[test]
fn replaying_the_welcome_closes_the_dialog_and_starts_the_guide() {
    let mut app = app(Settings::default());
    update(&mut app, Action::Ui(ui::Action::OpenSettings), &ENV);
    assert!(app.ui.settings_open);
    let effects = settings(&mut app, settings::Action::Replay);
    assert!(!app.ui.settings_open);
    // The guide starts again through the flow; the settings ask for nothing outside.
    assert!(app.onboarding.open);
    assert!(effects.is_empty());
}

#[test]
fn the_dialog_opens_and_closes() {
    let mut app = AppState::default();
    assert!(!app.ui.settings_open);
    update(&mut app, Action::Ui(ui::Action::OpenSettings), &ENV);
    assert!(app.ui.settings_open);
    update(&mut app, Action::Ui(ui::Action::CloseSettings), &ENV);
    assert!(!app.ui.settings_open);
}
