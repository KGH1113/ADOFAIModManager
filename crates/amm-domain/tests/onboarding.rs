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
