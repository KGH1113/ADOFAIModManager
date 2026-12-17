use KeyViewerStyle::*;
use amm_domain::{
    Platform::*,
    engine::parse,
    onboarding::{element, keys::*},
};
use serde_json::json;
fn editor(style: KeyViewerStyle) -> KeyEditor {
    KeyEditor::open(
        KeyBindings {
            style,
            layouts: KeyLayouts::default(),
        },
        None,
    )
}
#[test]
fn maps_physical_letters_independently_from_ime_text_and_distinguishes_the_number_pad() {
    for (code, n) in [
        ("KeyQ", 113),
        ("Digit1", 49),
        ("Numpad1", 257),
        ("NumpadEnter", 271),
        ("Enter", 13),
    ] {
        assert_eq!(to_unity_key(code, Macos), Some(n))
    }
    assert_eq!(key_label(257), "Num 1");
}
#[test]
fn distinguishes_left_right_modifiers_and_platform_meta_keys() {
    for (code, n) in [
        ("ShiftLeft", 304),
        ("ShiftRight", 303),
        ("MetaLeft", 310),
        ("F15", 296),
    ] {
        assert_eq!(to_unity_key(code, Macos), Some(n))
    }
    assert_eq!(to_unity_key("MetaLeft", Windows), Some(311));
    for code in ["F16", "Unidentified"] {
        assert_eq!(to_unity_key(code, Macos), None)
    }
}
#[test]
fn preserves_labels_for_default_keys_and_unknown_existing_native_bindings() {
    assert_eq!(
        KeyLayouts::default().key10.map(key_label),
        [
            "Tab",
            "1",
            "2",
            "E",
            "P",
            "=",
            "Backspace",
            "\\",
            "Space",
            ","
        ]
    );
    assert_eq!(key_label(4101), "Key 4101");
}
#[test]
fn maps_each_native_style_to_its_fingers_thumb_pairs_and_edges() {
    assert_eq!(
        [0, 1, 2, 3].map(|i| slot_guide(Key4, i).unwrap().finger.unwrap()),
        [2, 3, 3, 2]
    );
    assert_eq!(slot_guide(Key10, 9).unwrap().hand, Hand::Right);
    for s in [Key12, Key16] {
        for i in 8..s as usize {
            let g = slot_guide(s, i).unwrap();
            assert_eq!(g.hand, if i % 4 < 2 { Hand::Left } else { Hand::Right });
            assert_eq!(g.highlight, if i < 12 { 4 } else { 5 });
            assert_eq!(g.finger, (i < 12).then_some(4));
        }
    }
    assert!(slot_guide(Key12, 12).is_none());
}
#[test]
fn accepts_native_defaults_and_duplicate_bindings_while_requiring_every_slot() {
    for s in STYLES {
        let keys = &KeyLayouts::default()[s];
        assert!(
            complete(s, keys) && !complete(s, &keys[1..]) && complete(s, &vec![97; s as usize])
        );
    }
    assert!(complete(Key4, &[50, 50, 112, 61]) && !complete(Key4, &[50, 101, 112, 0]));
}
#[test]
fn copies_all_five_styles_without_sharing_editable_arrays() {
    let a = KeyLayouts::default();
    let mut b = a.clone();
    b[Key12][0] = 113;
    assert_eq!((a[Key12][0], b[Key16][0]), (9, 9));
}
#[test]
fn matches_the_native_key_order_and_wide_key_placement_in_key12() {
    assert_eq!(
        layout(Key12).keys[8..]
            .iter()
            .map(|k| (k.slot, k.x, k.y, k.width))
            .collect::<Vec<_>>(),
        [
            (9, 81, 54, 50),
            (8, 135, 54, 77),
            (10, 216, 54, 77),
            (11, 297, 54, 50)
        ]
    );
}
#[test]
fn places_all_key16_secondary_keys_in_one_row_below_their_paired_main_keys() {
    for (i, k) in layout(Key16).keys[8..].iter().enumerate() {
        assert_eq!(
            (k.slot, k.x, k.y, k.width),
            ([12, 13, 9, 8, 10, 11, 14, 15][i], 54 * i, 54, 50)
        );
    }
}
#[test]
fn places_key4_and_key8_in_a_single_row() {
    assert_eq!(layout(Key4).width, layout(Key8).width);
    for s in [Key4, Key8] {
        let l = layout(s);
        assert_eq!(l.height, 50);
        for k in l.keys {
            assert_eq!((k.y, k.width), (0, 50));
            assert_eq!(
                k.x,
                layout(Key8).keys[k.slot + if s == Key4 { 2 } else { 0 }].x
            );
        }
    }
}
#[test]
fn contains_each_key_i_slot_once_with_no_overlaps_or_statistics_boxes() {
    for s in STYLES {
        let l = layout(s);
        let mut slots = l.keys.iter().map(|k| k.slot).collect::<Vec<_>>();
        slots.sort();
        assert_eq!(slots, (0..s as usize).collect::<Vec<_>>());
        for k in &l.keys {
            assert!(k.x + k.width <= l.width && k.y + 50 <= l.height);
            for b in &l.keys {
                assert!(
                    k == b
                        || k.x + k.width <= b.x
                        || b.x + b.width <= k.x
                        || k.y + 50 <= b.y
                        || b.y + 50 <= k.y
                )
            }
        }
    }
}
#[test]
fn captures_physical_keys_with_umm_modifier_bits() {
    let s = UmmShortcut::capture(
        "KeyK",
        Modifiers {
            ctrl: true,
            alt: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.modifiers, 5);
    assert_eq!(s.labels(), ["Ctrl", "Alt", "K"]);
}
#[test]
fn supports_single_keys_without_adding_a_modifier() {
    let s = UmmShortcut::capture("F8", Modifiers::default()).unwrap();
    assert_eq!(s.modifiers, 0);
    assert_eq!(s.key_code, "F8");
    assert_eq!(
        UmmShortcut::capture("Digit3", Modifiers::default())
            .unwrap()
            .labels(),
        ["3"]
    );
}
#[test]
fn rejects_escape_modifier_only_and_unsupported_command_combinations() {
    for c in ["Escape", "ControlLeft", "F15", "Unidentified"] {
        assert!(UmmShortcut::capture(c, Modifiers::default()).is_none())
    }
    assert!(
        UmmShortcut::capture(
            "KeyK",
            Modifiers {
                meta: true,
                ..Default::default()
            }
        )
        .is_none()
    );
}
#[test]
fn starts_a_never_run_elementnote_on_10k_hands_and_no_foot_keys_and_leaves_others_alone() {
    let mut s = element::SavedKeys::default();
    let (hand, keys, foot) = s.seed().unwrap();
    assert_eq!((hand, foot), ("hand-10k", "foot-0k"));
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
            "SPACE",
            "21"
        ]
    );
    s.tab = Some("hand-16k".into());
    assert!(s.seed().is_none());
}
#[test]
fn names_keys_the_way_elementnote_does_and_labels_them_as_its_keys_show() {
    for (k, v) in [
        ("KeyE", "E"),
        ("Equal", "EQUALS"),
        ("AltRight", "21"),
        ("ControlRight", "25"),
    ] {
        assert_eq!(element::key_name(k), Some(v))
    }
    assert_eq!(element::key_name("Fn"), None);
    assert_eq!(
        ["21", "BACKSPACE", "UNKNOWN KEY", ""].map(element::key_label),
        ["RAlt", "Back", "UNKNOWN KEY", "—"]
    );
}
#[test]
fn starts_from_the_first_install_keys_and_keeps_saved_tabs_of_the_same_size() {
    let mut s = element::SavedKeys::default();
    assert_eq!(s.merged().style, Key10);
    assert_eq!(s.merged().layouts[&Key4], ["2", "E", "P", "EQUALS"]);
    s = serde_json::from_value(
        json!({"tab":"hand-4k","layouts":{"hand-4k":["D","F","J","K"],"hand-8k":["A"]}}),
    )
    .unwrap();
    let k = s.merged();
    assert_eq!(k.style, Key4);
    assert_eq!(k.layouts[&Key4], ["D", "F", "J", "K"]);
    assert_eq!(k.layouts[&Key8].len(), 8);
    s.tab = Some("foot-2k".into());
    assert_eq!(s.merged().style, Key10);
    assert!(!element::complete(
        Key4,
        &["D", "", "J", "K"].map(String::from)
    ));
}
#[test]
fn lays_keys_out_as_elementnote_draws_them_and_finds_the_finger_for_each() {
    let l = element::layout(Key10);
    let k = l.keys[8];
    assert_eq!(
        (l.width, l.height, k.x, k.y, k.width),
        (562, 136, 142, 71, 136)
    );
    let f = |s, i| element::guide(s, i).unwrap().label;
    assert_eq!(
        [8, 9, 10, 11, 12, 13, 14, 15].map(|i| f(Key16, i)),
        [
            "leftEdge",
            "leftEdge",
            "leftThumb",
            "leftThumb",
            "rightThumb",
            "rightThumb",
            "rightEdge",
            "rightEdge"
        ]
    );
    assert_eq!([9, 10].map(|i| f(Key12, i)), ["leftThumb", "rightThumb"]);
}
fn response(style: KeyViewerStyle) -> serde_json::Value {
    let mut layouts = json!({});
    for s in STYLES {
        layouts[(s as u8).to_string()] = json!(KeyLayouts::default()[s]);
    }
    json!({"ok":true,"detected":true,"keyBindings":{"style":style,"layouts":layouts}})
}
#[test]
fn round_trips_the_umm_shortcut_through_native_settings() {
    let s = parse(json!({"ok":true,"detected":true,"ummShortcut":{"keyCode":"K","modifiers":3}}))
        .unwrap()
        .umm_shortcut
        .unwrap();
    assert_eq!(
        s.save_request("/game"),
        json!({"gamePath":"/game","action":"saveummshortcut","shortcutKey":"K","shortcutModifiers":3})
    );
}
#[test]
fn round_trips_key_i_bindings_with_the_explicit_selected_style() {
    for s in STYLES {
        let b = parse(response(s)).unwrap().key_bindings.unwrap();
        assert_eq!(b.style, s);
        assert_eq!(b.layouts, KeyLayouts::default());
        assert_eq!(
            KeyEditor::open(b, None).save_request("/game").unwrap(),
            json!({"action":"savejrpkeys","gamePath":"/game","keyBindings":KeyLayouts::default()[s],"keyViewerStyle":s})
        );
    }
}
#[test]
fn rejects_unsupported_styles_and_incomplete_native_layout_responses() {
    for (ptr, value) in [
        ("/keyBindings/style", json!(14)),
        ("/keyBindings/layouts/8", json!(KeyLayouts::default().key12)),
        ("/keyBindings/layouts/4/0", json!(0x11000)),
        ("/keyBindings/layouts/10/1", json!(-1)),
    ] {
        let mut v = response(Key8);
        *v.pointer_mut(ptr).unwrap() = value;
        assert!(parse(v).is_err());
    }
}
#[test]
fn highlights_the_matching_finger_on_hover_without_changing_key_capture() {
    let mut e = editor(Key10);
    for (i, finger) in [0, 1, 2, 3, 3, 2, 1, 0, 4, 4].into_iter().enumerate() {
        e.hovered = Some(i);
        assert_eq!(e.highlight().unwrap().highlight, finger);
        assert_eq!(e.active(), None);
    }
    e.select(3);
    e.hovered = Some(9);
    assert_eq!(e.active().unwrap().finger, Some(3));
    assert_eq!(e.highlight().unwrap().hand, Hand::Right);
    e.hovered = None;
    assert_eq!(e.highlight(), None);
    assert!(e.active().is_some());
}
#[test]
fn lowers_the_selected_finger_while_waiting_and_saves_a_key_already_assigned_to_another_slot() {
    let mut e = editor(Key10);
    e.select(0);
    e.capture("KeyQ", true, Macos);
    assert_eq!(e.active().unwrap().finger, Some(0));
    e.capture("KeyE", false, Macos);
    assert_eq!(e.active(), None);
    let mut expected = KeyLayouts::default().key10;
    expected[0] = 101;
    assert_eq!(
        e.save_request("/game").unwrap()["keyBindings"],
        json!(expected)
    );
}
#[test]
fn switches_fingers_and_cancels_capture_on_escape_or_window_blur() {
    let mut e = editor(Key10);
    e.select(8);
    assert_eq!(e.active().unwrap().hand, Hand::Left);
    e.select(9);
    assert_eq!(e.active().unwrap().hand, Hand::Right);
    e.capture("Escape", false, Macos);
    assert!(e.active().is_none());
    e.select(4);
    e.cancel();
    assert!(e.active().is_none());
}
#[test]
fn loads_the_selected_key_i_style_and_saves_its_own_bindings() {
    for s in STYLES {
        let mut e = editor(s);
        assert_eq!(e.draft.style, s);
        assert_eq!(
            e.save_request("/game").unwrap()["keyBindings"],
            json!(KeyLayouts::default()[s])
        );
    }
}
#[test]
fn uses_the_same_thumb_motion_for_both_thumb_keys_in_key_i() {
    for s in [Key12, Key16] {
        let mut e = editor(s);
        for i in 8..12 {
            e.hovered = Some(i);
            e.select(i);
            assert_eq!(e.highlight().unwrap().highlight, 4);
            assert_eq!(e.active().unwrap().finger, Some(4));
            e.capture(&format!("F{}", i + 4), false, Macos);
            assert!(e.active().is_none());
        }
    }
}
#[test]
fn only_highlights_the_hand_edge_for_the_four_edge_keys_in_key_i() {
    let mut e = editor(Key16);
    for i in 12..16 {
        e.hovered = Some(i);
        e.select(i);
        assert_eq!(e.highlight().unwrap().highlight, 5);
        assert_eq!(e.active().unwrap().finger, None);
        e.cancel();
    }
}
#[test]
fn offers_key4_and_key8_and_removes_key20() {
    assert_eq!(STYLES.map(|s| s as u8), [4, 8, 10, 12, 16]);
    let mut e = editor(Key4);
    e.select(0);
    assert_eq!(e.active().unwrap().finger, Some(2));
    e.capture("KeyQ", false, Macos);
    assert_eq!(
        e.save_request("/game").unwrap()["keyBindings"],
        json!([113, 101, 112, 61])
    );
}
#[test]
fn keeps_each_styles_draft_and_cancels_capture_when_switching_styles() {
    let mut e = editor(Key12);
    e.select(0);
    e.capture("KeyQ", false, Macos);
    e.select(8);
    e.style(Key16);
    assert!(e.active().is_none());
    e.capture("KeyW", false, Macos);
    assert_eq!(e.draft.layouts[Key16][0], 9);
    e.style(Key12);
    assert_eq!(e.draft.layouts[Key12][0], 113);
    assert_eq!(e.draft.layouts[Key12][8], 32);
}
#[test]
fn keeps_the_editor_available_after_a_failed_save_and_retries_the_selected_style() {
    let mut e = editor(Key16);
    assert_eq!(e.save_request("/game").unwrap()["keyViewerStyle"], 16);
    e.save_failed = true;
    e.style(Key12);
    assert!(!e.save_failed);
    assert_eq!(e.save_request("/game").unwrap()["keyViewerStyle"], 12);
}

// ── Moved from the app crate's key editor ──

mod editor {
    use super::KeyViewerStyle::{self, *};
    use amm_domain::{
        Platform,
        onboarding::{
            Step,
            editor::{Editor, physical_key},
            element,
            keys::{self as binding, KeyBindings, KeyEditor},
        },
    };
    const JRP: Step = Step::KeyBindings;
    fn editor() -> Editor {
        Editor {
            jrp: Some(KeyEditor::open(
                KeyBindings {
                    style: Key10,
                    layouts: Default::default(),
                },
                None,
            )),
            note: Some(KeyEditor::open(
                element::SavedKeys::default().merged(),
                None,
            )),
            ..Default::default()
        }
    }

    #[test]
    fn highlight_is_independent_of_capture_and_blur_cancels_both() {
        let mut e = editor();
        e.jrp.as_mut().unwrap().hovered = Some(6);
        e.select(JRP, 0);
        let view = e.board(false).unwrap();
        assert_eq!(view.hover, binding::slot_guide(Key10, 6));
        assert_eq!(view.active, binding::slot_guide(Key10, 0));
        e.select(JRP, 3);
        e.bind(JRP, "F19", Platform::Macos);
        assert_eq!(e.selected, Some(3));
        assert_eq!(
            e.board(false).unwrap().message,
            Some(("onboarding.keys.unsupported", None))
        );
        e.bind(JRP, "Escape", Platform::Macos);
        assert!(e.selected.is_none());
        e.select(JRP, 2);
        e.blur();
        let view = e.board(false).unwrap();
        assert!(view.hover.is_none() && view.active.is_none() && e.selected.is_none());
    }

    #[test]
    fn element_note_keeps_native_names_and_uses_its_own_finger_order() {
        let mut e = editor();
        e.choose(Step::ElementKeys, Key16);
        e.select(Step::ElementKeys, 8);
        assert_eq!(
            e.board(true).unwrap().active,
            binding::slot_guide(Key16, 12)
        );
        e.bind(
            Step::ElementKeys,
            &amm_domain::onboarding::editor::code("a"),
            Platform::Windows,
        );
        let (tab, names) = e.note.as_mut().unwrap().save_hand().unwrap();
        assert_eq!(tab, "hand-16k");
        assert_eq!(names[8], element::key_name("KeyA").unwrap());
        assert_eq!(e.jrp.unwrap().draft.layouts, Default::default());
    }

    #[test]
    fn appkit_positions_are_layout_independent() {
        for (vk, expected) in [
            (0, "KeyA"),
            (0x1e, "BracketRight"),
            (0x28, "KeyK"),
            (0x2a, "Backslash"),
            (0x4c, "NumpadEnter"),
            (0x5c, "Numpad9"),
        ] {
            assert_eq!(physical_key(vk).as_deref(), Some(expected));
        }
        assert_eq!(physical_key(0x35), None);
    }
    #[allow(dead_code)]
    fn _unused(_: KeyViewerStyle) {}
}
