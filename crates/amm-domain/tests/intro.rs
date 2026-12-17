use Navigation::*;
use amm_domain::onboarding::{intro::*, keys::shortcut_pressed};
fn at(n: usize) -> Intro {
    let mut intro = Intro::default();
    for _ in 0..n {
        intro.navigate(Next, false, false);
    }
    intro
}
#[test]
fn opens_community_and_resource_links_and_locks_them_during_operations() {
    assert_eq!(
        Link::Community.url(false),
        Some("https://discord.gg/TKdpbUUfUa")
    );
    assert_eq!(
        Link::Resources.url(false),
        Some("https://tuforums.com/resources")
    );
    assert!(Link::Community.url(true).is_none() && Link::Resources.url(true).is_none());
}
#[test]
fn navigates_with_chevrons_and_arrow_keys() {
    let mut i = at(0);
    assert_eq!(i.navigate(Previous, false, false), Transition::Stay);
    i.navigate(Next, false, false);
    assert_eq!(i.slide(), Slide::Levels);
    i.navigate(Previous, false, false);
    assert_eq!(i.slide(), Slide::Home);
    let mut i = at(4);
    i.navigate(Left, false, false);
    assert_eq!(i.slide(), Slide::Scores);
    i.navigate(Right, false, false);
    assert_eq!(i.slide(), Slide::Community);
}
#[test]
fn continues_to_tuf_mods_through_the_last_slides_right_chevron() {
    let mut i = at(4);
    assert_eq!(i.navigate(Right, false, false), Transition::Stay);
    assert_eq!(i.navigate(Next, false, false), Transition::Continue);
}
#[test]
fn preserves_keyboard_navigation_when_the_focused_slide_control_unmounts() {
    let mut i = at(0);
    for s in [Slide::Levels, Slide::Difficulty] {
        assert_eq!(
            i.navigate(Right, false, false),
            Transition::Move {
                focus_heading: true
            }
        );
        assert_eq!(i.slide(), s)
    }
}
#[test]
fn opens_the_real_tuf_homepage_through_the_desktop_api() {
    assert_eq!(Link::Home.url(false), Some("https://tuforums.com"));
}
#[test]
fn leaves_slider_arrow_keys_available_without_changing_the_slide() {
    let mut i = at(2);
    for e in [Left, Right] {
        assert_eq!(i.navigate(e, false, true), Transition::Stay);
        assert_eq!(i.slide(), Slide::Difficulty)
    }
    i.difficulty.change(Control::Value(11), false);
    assert_eq!(i.difficulty.icon(), "P11");
}
#[test]
fn updates_official_icons_and_ranges_for_pgu_quantum_and_special_ratings() {
    let mut d = Difficulty::default();
    assert_eq!(d.icon(), "P10");
    d.change(Control::Tier(Tier::G), false);
    assert_eq!(d.icon(), "G10");
    assert_eq!(d.range().unwrap(), "G1 — G20");
    d.change(Control::Mode(Mode::Quantum), false);
    assert_eq!(d.icon(), "GQ2");
    assert_eq!(d.range().unwrap(), "G9 — G12");
    assert!(!d.tiers().contains(&Tier::P));
    assert_eq!(d.slider(), Some((0, 4)));
    d.change(Control::Value(4), false);
    d.change(Control::Tier(Tier::U), false);
    assert_eq!(d.icon(), "UQ4");
    assert_eq!(d.range().unwrap(), "U17 — U20");
    d.change(Control::Home, false);
    assert_eq!(d.icon(), "U10");
    assert_eq!(d.slider(), Some((1, 20)));
    d.change(Control::End, false);
    assert_eq!(
        d.special_key().unwrap(),
        "onboarding.tufIntro.difficulty.P0.name"
    );
    d.change(Control::Special(Special::Qq), false);
    assert_eq!(d.icon(), "Qq");
    assert_eq!(
        d.special_key().unwrap(),
        "onboarding.tufIntro.difficulty.Qq.name"
    );
    assert_eq!(d.slider(), None);
}
#[test]
fn disables_navigation_and_external_links_while_locked() {
    let mut i = at(0);
    for e in [Left, Right, Previous, Next] {
        assert_eq!(i.navigate(e, true, false), Transition::Stay)
    }
    assert_eq!(i.slide(), Slide::Home);
    assert!(Link::Home.url(true).is_none());
}
#[test]
fn locks_the_interactive_difficulty_controls_and_final_continue_action() {
    let mut i = at(2);
    for c in [
        Control::Right,
        Control::Tier(Tier::G),
        Control::Value(18),
        Control::End,
    ] {
        i.difficulty.change(c, true)
    }
    assert_eq!(i.difficulty.mode(), Mode::Main);
    assert_eq!(i.difficulty.icon(), "P10");
    assert_eq!(at(4).navigate(Next, true, false), Transition::Stay);
}
#[test]
fn skips_the_introduction_on_initial_playback_and_every_repeat_preserving_source_timestamps() {
    let p = playback(2.4, 0., true, false, false);
    assert!(!p.autoplay && !p.looping && !p.play);
    let p = playback(2.4, 0., true, true, false);
    assert_eq!(p.seek, Some(2.4));
    assert!(p.play);
    let time = 177. / 60.;
    assert_eq!(playback(2.4, time, true, true, false).seek, None);
    assert!(shortcut_pressed(time, false, false));
    let p = playback(2.4, 6.233333, true, true, true);
    assert_eq!(p.seek, Some(2.4));
    assert!(p.play);
}
#[test]
fn keeps_ordinary_recommendation_videos_on_native_autoplay_and_looping() {
    let p = playback(0., 0., true, false, false);
    assert!(p.looping && p.autoplay && p.play && p.seek.is_none());
}

#[test]
fn locked_links_keyboard_ownership_and_final_chevron() {
    for link in [Link::Home, Link::Community, Link::Resources] {
        assert!(link.url(true).is_none());
        assert!(link.url(false).unwrap().starts_with("https://"));
    }
    let mut intro = Intro::default();
    for slide in [
        Slide::Home,
        Slide::Levels,
        Slide::Difficulty,
        Slide::Scores,
        Slide::Community,
    ] {
        assert_eq!(intro.slide(), slide);
        assert_eq!(
            intro.navigate(Navigation::Next, true, false),
            Transition::Stay
        );
        assert_eq!(
            intro.navigate(Navigation::Right, false, true),
            Transition::Stay
        );
        if slide != Slide::Community {
            assert_eq!(
                intro.navigate(Navigation::Right, false, false),
                Transition::Move {
                    focus_heading: true
                }
            );
        }
    }
    assert_eq!(
        intro.navigate(Navigation::Next, false, false),
        Transition::Continue
    );
}
