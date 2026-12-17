//! Every scene name that the capture scripts use must resolve, and filling its state must not
//! panic. The names are in `scenes.txt`: `AMM_PREVIEW`, `AMM_ONBOARDING`, `AMM_UPDATE_PREVIEW`.
use adofai_mod_manager::EffectsMode;
use amm_dev::{Profile, Vars, resolve};
use amm_domain::{i18n::Locale, settings::Settings};

fn profile(language: &str) -> (Settings, Locale) {
    let prefs = Settings {
        language: language.into(),
        ..Settings::default()
    };
    let locale = Locale::new(language, None);
    (prefs, locale)
}

#[test]
fn every_scene_name_resolves_to_an_offline_run() {
    let names = include_str!("scenes.txt");
    let mut count = 0;
    for language in ["ko", "en"] {
        let (prefs, locale) = profile(language);
        for line in names
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let mut part = line.split('\t').map(|p| (p != "-").then(|| p.to_owned()));
            let vars = Vars {
                preview: part.next().unwrap(),
                onboarding: part.next().unwrap(),
                update: part.next().unwrap(),
                size: None,
            };
            let options = resolve(
                &vars,
                &Profile {
                    prefs: &prefs,
                    locale: &locale,
                },
            )
            .unwrap_or_else(|| panic!("{line:?} is not a scene"));
            assert_eq!(options.effects, EffectsMode::Offline, "{line:?}");
            assert!(options.initial.is_some(), "{line:?}");
            count += 1;
        }
    }
    assert!(count > 600, "{count} scenes");
}

#[test]
fn a_name_that_is_not_a_scene_resolves_to_nothing() {
    let (prefs, locale) = profile("ko");
    let profile = Profile {
        prefs: &prefs,
        locale: &locale,
    };
    for name in ["", "mods", "70-list", "installation", "41-"] {
        let vars = Vars {
            preview: Some(name.into()),
            ..Vars::default()
        };
        // `41-` is a Mods scene with an empty state, and "" is not one: only the last two differ.
        let expected = name == "41-";
        assert_eq!(resolve(&vars, &profile).is_some(), expected, "{name:?}");
    }
    assert!(resolve(&Vars::default(), &profile).is_none());
}
