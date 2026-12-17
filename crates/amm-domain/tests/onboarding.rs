use amm_domain::onboarding::{
    Event::*, Recommendation as Mod, Route as R, State, Step, Step::*, alpha::*,
};
fn at(step: Step) -> State {
    State {
        step,
        ..Default::default()
    }
}
fn walk(s: State, e: &[amm_domain::onboarding::Event]) -> State {
    e.iter().fold(s, |s, &e| s.transition(e, false, true))
}
fn visit(mut s: State) -> Vec<Step> {
    let mut r = vec![s.step];
    while s.step != Ready {
        assert!(r.len() < 16);
        s = walk(s, &[Next]);
        r.push(s.step)
    }
    r
}
#[test]
fn shows_the_mod_menu_after_umm_then_asks_for_a_route_and_walks_the_all_in_one_route() {
    assert_eq!(walk(at(Welcome), &[Continue, Returning]).step, Ready);
    let s = walk(at(Welcome), &[New, Next, Next]);
    assert_eq!(s.step, ModSettings);
    let s = walk(s, &[Next]);
    assert_eq!(s.step, Route);
    assert_eq!(walk(s, &[Back]).step, ModSettings);
    let s = walk(s, &[Choose(R::Element)]);
    assert_eq!(s.route, Some(R::Element));
    assert_eq!(walk(s, &[Back]).step, Route);
    assert_eq!(visit(s), [Element, ElementKeys, TufIntro, Tuf, More, Ready]);
    assert_eq!(walk(at(More), &[Next, Back]).step, More);
    assert_eq!(walk(at(Installation), &[Defer, Back]).step, Installation);
}
#[test]
fn introduces_the_jrp_routes_mods_with_the_effect_remover_after_the_chatter_blocker() {
    let s = walk(at(Route), &[Choose(R::Jrp)]);
    assert_eq!(s.route, Some(R::Jrp));
    assert_eq!(
        visit(s),
        [
            Jrp,
            KeyBindings,
            Chatter,
            Effects,
            TufIntro,
            Tuf,
            More,
            Ready
        ]
    );
    assert_eq!(walk(at(Effects), &[Back]).step, Chatter);
    assert_eq!(walk(s, &[Back]).step, Route);
    assert_eq!(s.transition(Next, false, false).step, Chatter);
}
#[test]
fn skips_straight_to_tuf_and_comes_back_to_the_route_page() {
    let s = walk(at(Route), &[Choose(R::Skip)]);
    assert_eq!((s.step, s.route), (TufIntro, Some(R::Skip)));
    assert_eq!(walk(s, &[Back]).step, Route);
    let steps = R::Skip.steps(true, true);
    assert!(!steps.contains(&Element) && !steps.contains(&Jrp));
}
#[test]
fn keeps_each_routes_pages_out_of_the_other_route() {
    let a = R::Element.steps(true, true);
    let b = R::Jrp.steps(true, true);
    assert!(
        !a.contains(&Jrp)
            && !a.contains(&Effects)
            && !b.contains(&ElementKeys)
            && !b.contains(&Element)
    );
    assert_eq!(at(Chatter).route(), R::Jrp);
    assert_eq!(at(Route).route(), R::Element);
}
#[test]
fn skips_an_installed_alpha_in_both_directions_and_after_a_refresh() {
    assert_eq!(
        at(Experience).transition(New, true, true).step,
        Installation
    );
    assert_eq!(
        at(Installation).transition(Back, true, true).step,
        Experience
    );
    assert_eq!(walk(at(Installation), &[Back]).step, Alpha);
    assert_eq!(at(Alpha).transition(Next, true, true).step, Installation);
}
#[test]
fn identifies_recommendations_by_tuf_slug_instead_of_a_display_name() {
    assert_eq!(Mod::Element.info().slug, "element");
    assert_eq!(Mod::Element.info().installed_id, "Element");
    assert_eq!(Mod::Jrp.info().slug, "jrp");
}
#[test]
fn lists_the_effect_remover_among_more_mods_only_when_nothing_else_covers_it() {
    for route in [R::Element, R::Skip] {
        assert!(route.more(false).contains(&Mod::Effects));
    }
    for keys in [R::Element.more(true), R::Jrp.more(false)] {
        assert_eq!(keys, [Mod::Countdown, Mod::Calibration, Mod::Youtube]);
    }
}
fn project(g: Guide, x: f64, y: f64) -> (f64, f64) {
    let (w, h) = g.screen.size();
    let v = g.view(ASPECT);
    (
        v.x + v.scale * x / w * 100.,
        (v.y + v.scale * y / h * 100.) * h / w * ASPECT,
    )
}
fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-9);
}
#[test]
fn walks_through_the_steam_switch_in_order() {
    assert_eq!(
        STEPS.map(|s| s.key),
        ["properties", "betas", "code", "select", "update"]
    );
}
#[test]
fn centers_each_focus_region_and_keeps_it_inside_the_frame() {
    for g in STEPS {
        let f = g.focus;
        let (x, y) = project(g, f.x + f.width / 2., f.y + f.height / 2.);
        near(x, 50.);
        near(y, 50.);
        let (x, y) = project(g, f.x, f.y);
        let (u, v) = project(g, f.x + f.width, f.y + f.height);
        assert!(x >= -1e-9 && y >= -1e-9 && u <= 100. + 1e-9 && v <= 100. + 1e-9);
    }
}
#[test]
fn draws_the_target_where_the_scaled_screenshot_shows_it() {
    for g in STEPS {
        let r = g.view(ASPECT).target;
        let t = g.target;
        let (x, y) = project(g, t.x, t.y);
        let (u, v) = project(g, t.x + t.width, t.y + t.height);
        near(r.x, x);
        near(r.y, y);
        near(r.x + r.width, u);
        near(r.y + r.height, v);
    }
}
#[test]
fn highlights_controls_that_exist_in_the_screenshots() {
    for g in STEPS {
        let (w, h) = g.screen.size();
        let t = g.target;
        let f = g.focus;
        assert!(
            t.x >= 0_f64.max(f.x)
                && t.y >= 0_f64.max(f.y)
                && t.x + t.width <= w.min(f.x + f.width)
                && t.y + t.height <= h.min(f.y + f.height)
        );
    }
}
#[test]
fn parks_a_hidden_screenshot_on_the_step_that_shows_it_next() {
    use Screen::*;
    assert_eq!([0, 3, 4].map(|i| Versions.scene_step(i)), [1, 3, 3]);
    assert_eq!(Library.scene_step(0), 4);
    assert_eq!(Properties.scene_step(4), 0);
}
#[test]
fn installs_element_alone_on_the_all_in_one_route_and_leaves_the_effect_remover_out() {
    assert_eq!(R::Element.mods(), [Mod::Element]);
    assert_eq!(
        walk(at(Route), &[Choose(R::Element), Next]).step,
        ElementKeys
    );
    use amm_domain::{
        Platform,
        onboarding::{
            element::SavedKeys,
            keys::{KeyEditor, KeyViewerStyle::*},
        },
    };
    let mut saved = SavedKeys::default();
    let (tab, keys, foot) = saved.seed().unwrap();
    assert_eq!(foot, "foot-0k");
    saved.tab = Some(tab.into());
    saved.layouts.insert(tab.into(), keys);
    let mut e = KeyEditor::open(saved.merged(), None);
    e.select(8);
    assert_eq!(e.active().unwrap().label, "leftThumb");
    e.capture("KeyV", false, Platform::Macos);
    e.style(Key16);
    assert_eq!(e.draft.layouts[&Key16].len(), 16);
    e.style(Key10);
    let (tab, keys) = e.save_hand().unwrap();
    assert_eq!(tab, "hand-10k");
    assert_eq!(
        keys,
        [
            "TAB",
            "1",
            "2",
            "E",
            "P",
            "EQUALS",
            "BACKSPACE",
            "BACKSLASH",
            "V",
            "21"
        ]
    );
    saved.layouts.insert(tab.into(), keys);
    let e = KeyEditor::open(saved.merged(), Some(&e));
    assert_eq!(e.draft.layouts[&Key10][8], "V");
    assert_eq!(walk(at(ElementKeys), &[Next, Back]).step, ElementKeys);
    assert!(!R::Element.more(true).contains(&Mod::Effects));
}
#[test]
fn offers_to_continue_without_alpha_until_a_completed_alpha_update_is_detected() {
    let mut g = amm_domain::installation::Installation::from(
        amm_domain::engine::parse(serde_json::json!({"ok":true,"detected":true})).unwrap(),
    );
    assert!(!ready(Some(&g), false));
    g.alpha_installed = true;
    assert!(ready(Some(&g), false) && !ready(Some(&g), true));
    assert_eq!(at(Alpha).progress(true, false).0, Some(2));
    assert_eq!(walk(at(Experience), &[New]).step, Alpha);
    assert_eq!(walk(at(Alpha), &[Next]).step, Installation);
}
#[test]
fn still_skips_the_guide_when_alpha_is_already_installed_before_setup_begins() {
    assert_eq!(
        at(Experience).transition(New, true, true).step,
        Installation
    );
    assert!(!R::Element.steps(true, true).contains(&Alpha));
}

// ── Moved from the old guide page's tests in the app crate ──

mod guide {
    use amm_domain::{
        Platform,
        engine::parse_for,
        installation::{
            Installation, Manager,
            umm::{Kind, Step as InstallStep, UmmUpdate},
        },
        onboarding::{
            self, Event, Recommendation as Mod, Route, Step, install, present,
            recommendations::{Effect, Flow},
        },
        settings::Settings,
    };
    use serde_json::json;

    fn game(keys: &[Mod]) -> Installation {
        let mods = keys.iter().map(|k| {
            let id=k.info().installed_id.to_lowercase();
            json!({"id":id,"name":id,"installed":true,"enabled":true,"version":"1","status":"installed","path":id})
        }).collect::<Vec<_>>();
        parse_for(
            "status",
            json!({"ok":true,"detected":true,"mods":mods,
                "status":{"managerInstalled":true,"doorstopInstalled":true,"appPath":"/fixture"},
                "launch":{"required":true,"state":"missing","steamFound":true}
            }),
            0,
        )
        .unwrap()
        .into()
    }

    #[test]
    fn first_launch_is_once_even_if_closed_before_completion() {
        for (welcome_seen, completed) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let prefs = Settings {
                welcome_seen,
                completed,
                ..Default::default()
            };
            assert_eq!(onboarding::first_run(&prefs), !welcome_seen && !completed);
        }
    }

    #[test]
    fn returning_and_deferred_routes_both_retain_the_update_and_go_back_to_their_origin() {
        let mut g = game(&[]);
        g.update_available = true;
        let mut state = onboarding::State::default().transition(Event::Continue, false, false);
        for (event, origin) in [
            (Event::Returning, Step::Experience),
            (Event::Defer, Step::Installation),
        ] {
            state.step = origin;
            let ready = state.transition(event, false, false);
            assert_eq!(ready.step, Step::Ready);
            let (progress, count) = ready.progress(false, false);
            assert_eq!(progress, Some(count - 1));
            assert!(install::outdated(&g));
            assert_eq!(ready.transition(Event::Back, false, false).step, origin);
        }
        g.assembly_patch_kept = true;
        assert!(!install::outdated(&g));
    }

    #[test]
    fn installation_uses_a_single_notice_and_requires_an_option_or_manual_acknowledgement() {
        let mut g = game(&[]);
        let mut u = UmmUpdate::default();
        let notice = |g: &Installation, u: &UmmUpdate| install::notice(g, u, Platform::Macos);
        assert_eq!(notice(&g, &u), "onboarding.launch.noMods");
        assert!(!g.can_continue(false));
        u.open_manual(None);
        assert!(u.close_dialog(true));
        assert!(g.can_continue(true));
        g.update_available = true;
        assert_eq!(notice(&g, &u), "onboarding.install.outdated");
        u.kind = Kind::Update;
        for (step, expected) in [
            (InstallStep::Quit, "quit"),
            (InstallStep::Install, "update"),
            (InstallStep::Relaunch, "relaunch"),
        ] {
            u.step = Some(step);
            assert_eq!(
                notice(&g, &u),
                format!("onboarding.install.progress.{expected}")
            );
        }
    }

    #[test]
    fn alpha_and_jrp_status_refreshes_change_the_route_without_skipping_the_active_guide() {
        let state = onboarding::State::default().transition(Event::New, false, false);
        assert_eq!(state.step, Step::Alpha);
        assert_eq!(state.progress(true, false).0, Some(2));
        let installed = state.transition(Event::Next, true, false);
        assert_eq!(installed.step, Step::Installation);
        assert_eq!(
            installed.transition(Event::Back, true, false).step,
            Step::Experience
        );
        let shortcut = installed.transition(Event::Next, true, false);
        assert_eq!(shortcut.step, Step::ModSettings);
        let route = shortcut.transition(Event::Next, true, false);
        assert_eq!(route.step, Step::Route);
        for (r, first, next) in [
            (Route::Jrp, Step::Jrp, Step::KeyBindings),
            (Route::Element, Step::Element, Step::ElementKeys),
            (Route::Skip, Step::TufIntro, Step::Tuf),
        ] {
            let selected = route.transition(Event::Choose(r), true, false);
            assert_eq!(selected.step, first);
            assert_eq!(
                selected
                    .transition(Event::Next, true, present(&game(&[Mod::Jrp]), Mod::Jrp))
                    .step,
                next
            );
            assert_eq!(
                selected.transition(Event::Back, true, false).step,
                Step::Route
            );
            if r == Route::Jrp {
                assert_eq!(
                    selected.transition(Event::Next, true, false).step,
                    Step::Chatter
                );
            }
        }
    }

    #[test]
    fn navigation_and_install_actions_remain_independent_and_retry_only_pending_mods() {
        let mut flow = Flow::default();
        for k in Route::Jrp.mods() {
            let busy = flow.buttons(&game(&[]), *k, true);
            assert!(busy.install_disabled && busy.navigation_disabled);
            let ready = flow.buttons(&game(&[*k]), *k, false);
            assert!(ready.install_disabled && !ready.navigation_disabled);
            assert_eq!(ready.navigation_key, "onboarding.continue");
        }
        let mut manager = Manager {
            game: Some(game(&[Mod::Tuf])),
            ..Default::default()
        };
        assert!(matches!(
            flow.begin(&mut manager, &Mod::TUF, true),
            Some(Effect::Load(_))
        ));
        assert_eq!(flow.active.unwrap().key, Mod::TufLite);
        assert!(matches!(flow.fail("offline"), Effect::Cleanup(_)));
        assert_eq!(flow.cleaned(&mut manager), Effect::Finished(false));
        assert_eq!(flow.failed, Some(Mod::TufLite));
        assert!(flow.begin(&mut manager, &Mod::TUF, true).is_some());
        assert_eq!(flow.active.unwrap().key, Mod::TufLite);
        assert!(!Route::Element.more(true).contains(&Mod::Effects));
        assert!(Route::Skip.more(false).contains(&Mod::Effects));
    }
}

// ── Scenarios through `amm_domain::update`, like the app runs them ──

mod scenarios {
    use amm_domain::{
        Action, AppState, Effect, Env, Platform, engine,
        onboarding::{
            Event, Recommendation as Mod, Step,
            action::{Action as Guide, KeyPress, Reply},
            editor::Data,
            effect::Effect as Run,
            intro::{Navigation, Slide},
            keys::{KeyBindings, KeyEditor, KeyViewerStyle},
            recommendations::Effect as Install,
        },
        settings, update,
    };
    use serde_json::json;

    const ENV: Env = Env {
        now_ms: 0,
        platform: Platform::Macos,
        preview: false,
    };

    fn run(app: &mut AppState, action: Guide) -> Vec<Effect> {
        update(app, Action::Onboarding(action), &ENV)
    }
    fn names(effects: &[Effect]) -> Vec<&'static str> {
        effects.iter().map(Effect::name).collect()
    }
    /// An app whose game is detected at /game, with UMM installed and these mods in it.
    fn app_with(mods: &[Mod], running: bool) -> AppState {
        let mut app = AppState::default();
        let mods: Vec<_> = mods
            .iter()
            .map(|k| {
                let id = k.info().installed_id;
                json!({"id":id,"name":id,"installed":true,"enabled":true,"version":"1","status":"installed","path":id})
            })
            .collect();
        let status = engine::parse(json!({
            "ok":true,"detected":true,"gameRunning":running,"mods":mods,
            "status":{"managerInstalled":true,"doorstopInstalled":true,"appPath":"/game"},
            "launch":{"required":true,"state":"set","steamFound":true}
        }))
        .unwrap();
        app.game.replace(status);
        app
    }
    fn press(key: &str, code: &str) -> KeyPress {
        KeyPress {
            key: key.into(),
            code: code.into(),
            shift: false,
            control: false,
            alt: false,
            platform: false,
            held: false,
        }
    }
    /// Open the guide on `step`, with the game seen by the guide.
    fn open_at(app: &mut AppState, step: Step) {
        run(app, Guide::Open);
        app.onboarding.flow.step = step;
    }

    #[test]
    fn a_first_run_opens_the_guide_once_and_remembers_it_was_seen() {
        let mut app = AppState::default();
        let effects = run(&mut app, Guide::Started);
        assert!(app.onboarding.open && app.settings.prefs.welcome_seen);
        assert!(!app.settings.prefs.completed);
        assert!(names(&effects).contains(&"Settings::Save"));
        // A person who finished the guide, or only saw it, does not get it again.
        for (seen, completed) in [(true, false), (false, true)] {
            let mut app = AppState::default();
            app.settings.prefs.welcome_seen = seen;
            app.settings.prefs.completed = completed;
            run(&mut app, Guide::Started);
            assert!(!app.onboarding.open);
        }
        // A preview scene opens its own guide.
        let mut app = AppState::default();
        let preview = Env {
            preview: true,
            ..ENV
        };
        update(&mut app, Action::Onboarding(Guide::Started), &preview);
        assert!(!app.onboarding.open);
    }

    #[test]
    fn replaying_from_the_settings_restarts_the_guide_and_closes_the_dialog() {
        let mut app = app_with(&[], false);
        app.ui.settings_open = true;
        app.settings.prefs.completed = true;
        update(&mut app, Action::Settings(settings::Action::Replay), &ENV);
        assert!(app.onboarding.open && !app.ui.settings_open);
        assert_eq!(app.onboarding.flow.step, Step::Welcome);
        // Something holds the window: the guide waits.
        let mut busy = app_with(&[], false);
        busy.onboarding.operation = Some("onboarding.keys.saving");
        update(&mut busy, Action::Settings(settings::Action::Replay), &ENV);
        assert!(!busy.onboarding.open);
    }

    #[test]
    fn finishing_remembers_the_guide_and_returns_to_the_pages() {
        let mut app = app_with(&[], false);
        open_at(&mut app, Step::Ready);
        let effects = run(&mut app, Guide::Finish);
        assert!(!app.onboarding.open && app.settings.prefs.completed);
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Onboarding(Run::Navigate { installed: true })))
        );
        assert_eq!(app.onboarding.flow.step, Step::Welcome);
    }

    #[test]
    fn a_step_change_keeps_the_old_step_for_the_fade_and_watches_the_beta_guide() {
        let mut app = AppState::default();
        open_at(&mut app, Step::Experience);
        let moves = app.onboarding.moves;
        let effects = run(&mut app, Guide::Go(Event::New));
        assert_eq!(app.onboarding.flow.step, Step::Alpha);
        assert_eq!(app.onboarding.moves, moves.wrapping_add(1));
        let leaving = app.onboarding.leaving.as_ref().unwrap();
        assert_eq!(leaving.flow.step, Step::Experience);
        // The status is read now, and the watch's timer comes back with its own number.
        let listed = names(&effects);
        assert!(listed.contains(&"Game::LoadStatus") && listed.contains(&"After"));
        let watch = app.onboarding.watch;
        let tick = update(&mut app, Action::Onboarding(Guide::AlphaTick(watch)), &ENV);
        assert!(names(&tick).contains(&"After"));
        // A tick of an older watch, or after the step was left, does nothing.
        let stale = update(
            &mut app,
            Action::Onboarding(Guide::AlphaTick(watch.wrapping_sub(1))),
            &ENV,
        );
        assert!(stale.is_empty());
        run(&mut app, Guide::Go(Event::Next));
        let late = update(&mut app, Action::Onboarding(Guide::AlphaTick(watch)), &ENV);
        assert!(late.is_empty());
    }

    #[test]
    fn nothing_moves_while_something_holds_the_window() {
        let mut app = AppState::default();
        open_at(&mut app, Step::Experience);
        app.onboarding.operation = Some("onboarding.keys.saving");
        assert!(run(&mut app, Guide::Go(Event::New)).is_empty());
        assert_eq!(app.onboarding.flow.step, Step::Experience);
    }

    #[test]
    fn the_install_goes_step_by_step_and_drops_an_answer_for_another_run() {
        let mut app = app_with(&[], false);
        open_at(&mut app, Step::Jrp);
        let started = run(
            &mut app,
            Guide::Install {
                keys: vec![Mod::Jrp],
                all: false,
            },
        );
        let Effect::Onboarding(Run::Install { run: id, step }) = &started[0] else {
            panic!("{started:?}")
        };
        assert!(matches!(step, Install::Load(path) if path == "/game"));
        assert_eq!(
            app.onboarding.operation,
            Some("onboarding.recommend.installing")
        );
        assert!(app.onboarding.locked());
        // The answer of an older run is dropped.
        let stale = run(
            &mut app,
            Guide::Replied {
                run: id.wrapping_sub(1),
                result: Err("late".into()),
            },
        );
        assert!(stale.is_empty() && app.onboarding.operation.is_some());
        // The engine says the game is not there any more: the run ends with the failure shown.
        let ended = run(
            &mut app,
            Guide::Replied {
                run: *id,
                result: Err("offline".into()),
            },
        );
        assert!(matches!(
            &ended[0],
            Effect::Onboarding(Run::Install {
                step: Install::Cleanup(_),
                ..
            })
        ));
        let cleaned = run(
            &mut app,
            Guide::Replied {
                run: *id,
                result: Ok(Reply::Cleaned),
            },
        );
        assert!(app.onboarding.operation.is_none());
        assert_eq!(app.onboarding.batch.flow.failed, Some(Mod::Jrp));
        assert!(app.onboarding.batch.error.is_some());
        // The game status is read again to show what is installed.
        assert!(names(&cleaned).contains(&"Game::LoadStatus"));
        run(&mut app, Guide::CloseError);
        assert!(app.onboarding.batch.error.is_none());
    }

    #[test]
    fn the_install_does_not_start_while_the_game_runs_or_umm_is_missing() {
        let mut running = app_with(&[], true);
        open_at(&mut running, Step::Jrp);
        let none = run(
            &mut running,
            Guide::Install {
                keys: vec![Mod::Jrp],
                all: false,
            },
        );
        assert!(none.is_empty() && running.onboarding.operation.is_none());
        let mut absent = AppState::default();
        open_at(&mut absent, Step::Jrp);
        let none = run(
            &mut absent,
            Guide::Install {
                keys: vec![Mod::Jrp],
                all: false,
            },
        );
        assert!(none.is_empty());
    }

    #[test]
    fn the_mods_an_install_reports_reach_the_game_status_before_the_next_step() {
        let mut app = app_with(&[], false);
        open_at(&mut app, Step::Jrp);
        assert!(app.game.mods().is_empty());
        let revision = app.game.revision;
        // `update` leaves the list in the outbox, and `flow` hands it to the game.
        let installed = app_with(&[Mod::Chatter], false);
        app.onboarding.outbox.mods = Some(installed.game.mods().to_vec());
        run(&mut app, Guide::CloseInfo);
        assert_eq!(app.game.mods().len(), 1);
        assert_ne!(app.game.revision, revision);
        assert!(app.onboarding.outbox.mods.is_none());
        // The guide's own copy of the game follows, so the buttons see the mod at once.
        assert!(app.onboarding.present(Mod::Chatter));
    }

    #[test]
    fn the_key_editor_claims_a_key_only_while_it_listens() {
        let mut app = app_with(&[Mod::Jrp], false);
        open_at(&mut app, Step::KeyBindings);
        app.onboarding.keys.jrp = Some(KeyEditor::open(
            KeyBindings {
                style: KeyViewerStyle::Key4,
                layouts: Default::default(),
            },
            None,
        ));
        run(&mut app, Guide::Key(press("a", "KeyA")));
        assert!(!app.onboarding.claimed);
        run(&mut app, Guide::SelectKey(0));
        assert!(app.onboarding.listening());
        run(&mut app, Guide::Key(press("e", "KeyE")));
        assert!(app.onboarding.claimed);
        assert_eq!(app.onboarding.keys.selected, None);
        // A key that repeats because it is held is taken and ignored.
        run(&mut app, Guide::SelectKey(1));
        let held = KeyPress {
            held: true,
            ..press("e", "KeyE")
        };
        run(&mut app, Guide::Key(held));
        assert!(app.onboarding.claimed && app.onboarding.keys.selected == Some(1));
        // Escape gives the slot up.
        run(&mut app, Guide::Key(press("escape", "Escape")));
        assert!(app.onboarding.claimed && app.onboarding.keys.selected.is_none());
    }

    #[test]
    fn a_running_game_stops_the_key_capture_and_the_save() {
        let mut app = app_with(&[Mod::Jrp], true);
        open_at(&mut app, Step::KeyBindings);
        app.onboarding.keys.path = Some("/game".into());
        app.onboarding.keys.jrp = Some(KeyEditor::open(
            KeyBindings {
                style: KeyViewerStyle::Key4,
                layouts: Default::default(),
            },
            None,
        ));
        run(&mut app, Guide::SelectKey(0));
        // The guide settles the capture away as soon as the game is seen running.
        assert!(app.onboarding.keys.selected.is_none());
        assert!(run(&mut app, Guide::SaveKeys).is_empty());
        assert!(app.onboarding.operation.is_none());
    }

    #[test]
    fn saving_the_keys_holds_the_window_and_goes_on_when_the_engine_agrees() {
        let mut app = app_with(&[Mod::Jrp], false);
        open_at(&mut app, Step::KeyBindings);
        let loaded = run(&mut app, Guide::LoadKeys);
        let Effect::Onboarding(Run::LoadKeys { seq, game_path, .. }) = &loaded[0] else {
            panic!("{loaded:?}")
        };
        assert_eq!(game_path.as_deref(), Some("/game"));
        let keys = KeyBindings {
            style: KeyViewerStyle::Key4,
            layouts: Default::default(),
        };
        // An answer for an older read is dropped.
        run(
            &mut app,
            Guide::Loaded {
                seq: seq.wrapping_sub(1),
                result: Ok(Data::Jrp(keys.clone())),
            },
        );
        assert!(app.onboarding.keys.jrp.is_none() && app.onboarding.keys.loading);
        run(
            &mut app,
            Guide::Loaded {
                seq: *seq,
                result: Ok(Data::Jrp(keys)),
            },
        );
        assert!(app.onboarding.keys.jrp.is_some() && !app.onboarding.keys.loading);
        let saving = run(&mut app, Guide::SaveKeys);
        assert!(matches!(
            &saving[0],
            Effect::Onboarding(Run::SaveJrp { game_path, style: KeyViewerStyle::Key4, keys })
                if game_path == "/game" && keys.len() == 4
        ));
        assert_eq!(app.onboarding.operation, Some("onboarding.keys.saving"));
        // The engine refuses: the editor stays and says so.
        run(&mut app, Guide::JrpSaved(Err("access_denied".into())));
        assert!(app.onboarding.operation.is_none());
        assert!(app.onboarding.keys.jrp.as_ref().unwrap().save_failed);
        assert_eq!(app.onboarding.flow.step, Step::KeyBindings);
        // The retry succeeds: the guide goes on.
        run(&mut app, Guide::SaveKeys);
        run(&mut app, Guide::JrpSaved(Ok(())));
        assert_eq!(app.onboarding.flow.step, Step::Chatter);
        assert!(app.onboarding.keys.jrp.is_none());
    }

    #[test]
    fn leaving_a_step_drops_the_keys_that_were_still_being_read() {
        let mut app = app_with(&[Mod::Jrp], false);
        open_at(&mut app, Step::KeyBindings);
        let loaded = run(&mut app, Guide::LoadKeys);
        let Effect::Onboarding(Run::LoadKeys { seq, .. }) = &loaded[0] else {
            panic!()
        };
        run(&mut app, Guide::Go(Event::Back));
        run(
            &mut app,
            Guide::Loaded {
                seq: *seq,
                result: Ok(Data::Jrp(KeyBindings {
                    style: KeyViewerStyle::Key4,
                    layouts: Default::default(),
                })),
            },
        );
        assert!(app.onboarding.keys.jrp.is_none());
    }

    #[test]
    fn the_tuf_slides_follow_the_arrow_keys_and_the_last_one_ends_the_tour() {
        let mut app = app_with(&[], false);
        open_at(&mut app, Step::TufIntro);
        assert!(app.onboarding.listening());
        run(&mut app, Guide::Key(press("right", "ArrowRight")));
        assert!(app.onboarding.claimed);
        assert_eq!(app.onboarding.tuf.intro.slide(), Slide::Levels);
        assert_eq!(app.onboarding.tuf.moves, 1);
        assert!(app.onboarding.tuf.from.is_some());
        for _ in 0..3 {
            run(&mut app, Guide::Slide(Navigation::Next));
        }
        assert_eq!(app.onboarding.tuf.intro.slide(), Slide::Community);
        run(&mut app, Guide::Slide(Navigation::Next));
        assert_eq!(app.onboarding.flow.step, Step::Tuf);
        // A modifier held with the key leaves it to the window.
        open_at(&mut app, Step::TufIntro);
        let control = KeyPress {
            control: true,
            ..press("right", "ArrowRight")
        };
        run(&mut app, Guide::Key(control));
        assert!(!app.onboarding.claimed);
    }

    #[test]
    fn a_dialog_or_a_menu_takes_escape_before_anything_else() {
        let mut app = app_with(&[], false);
        open_at(&mut app, Step::Experience);
        run(&mut app, Guide::ToggleLanguage);
        assert!(app.onboarding.language && app.onboarding.listening());
        run(&mut app, Guide::Key(press("escape", "Escape")));
        assert!(app.onboarding.claimed && !app.onboarding.language);
        app.onboarding.batch.error = Some(("operation.failed", "details".into()));
        run(&mut app, Guide::Key(press("a", "KeyA")));
        assert!(app.onboarding.claimed && app.onboarding.batch.error.is_some());
        run(&mut app, Guide::Key(press("escape", "Escape")));
        assert!(app.onboarding.batch.error.is_none());
    }

    #[test]
    fn a_dialog_of_another_feature_leaves_the_keys_to_it() {
        let mut app = app_with(&[], false);
        open_at(&mut app, Step::TufIntro);
        update(
            &mut app,
            Action::Ui(amm_domain::ui::Action::OpenSettings),
            &ENV,
        );
        assert!(app.ui.settings_open && app.onboarding.gate.modal);
        run(&mut app, Guide::Key(press("right", "ArrowRight")));
        assert!(!app.onboarding.claimed);
        assert_eq!(app.onboarding.tuf.intro.slide(), Slide::Home);
    }
}
