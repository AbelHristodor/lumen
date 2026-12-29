use sda_core::i18n::{Language, Strings};

#[test]
fn every_language_has_no_empty_strings() {
    for lang in Language::all() {
        let s = Strings::for_language(lang);
        for (i, field) in s.as_fields().iter().enumerate() {
            assert!(
                !field.trim().is_empty(),
                "language {:?} has an empty string at field index {}",
                lang,
                i
            );
        }
    }
}

#[test]
fn format_strings_keep_their_placeholders() {
    // Guard: placeholders must survive translation in all languages.
    for lang in Language::all() {
        let s = Strings::for_language(lang);
        assert!(s.update_staged_fmt.contains("{}"), "{:?} staged fmt", lang);
        assert!(s.update_ready_fmt.contains("{}"), "{:?} ready fmt", lang);
        assert_eq!(
            s.accompaniments_count_fmt.matches("{}").count(),
            2,
            "{lang:?}"
        );
        for f in [
            &s.accompaniments_remove_ask_fmt,
            &s.accompaniments_failed_fmt,
        ] {
            assert!(f.contains("{}"), "{lang:?} {f}");
        }
        assert!(
            s.accompaniment_progress_fmt.contains("{}"),
            "{:?} accompaniment progress fmt",
            lang
        );
        assert!(
            s.time_minutes_ago_fmt.contains("{}"),
            "{:?} minutes fmt",
            lang
        );
        assert!(s.time_hours_ago_fmt.contains("{}"), "{:?} hours fmt", lang);
        assert_eq!(
            s.slide_counter_fmt.matches("{}").count(),
            3,
            "{:?} slide counter needs 3 placeholders",
            lang
        );
    }
}

#[test]
fn italian_and_romanian_are_translated_not_copied() {
    let en = Strings::for_language(Language::En);
    for lang in [Language::It, Language::Ro] {
        let s = Strings::for_language(lang);
        assert_ne!(s.go_live, en.go_live, "{lang:?}");
        assert_ne!(s.projector_on, en.projector_on, "{lang:?}");
        assert_ne!(s.nothing_live, en.nothing_live, "{lang:?}");
        assert_ne!(s.theme_footer_label, en.theme_footer_label, "{lang:?}");
        assert_ne!(s.tab_bible, en.tab_bible, "{lang:?}");
        assert_ne!(
            s.bible_present_selected, en.bible_present_selected,
            "{lang:?}"
        );
        assert_ne!(s.projector_failed, en.projector_failed, "{lang:?}");
    }
}

#[test]
fn field_count_matches_struct() {
    assert_eq!(Strings::for_language(Language::En).as_fields().len(), 442);
}

#[test]
fn review_fixes_landed() {
    let it = Strings::for_language(Language::It);
    let ro = Strings::for_language(Language::Ro);
    assert_eq!(it.theme_easing, "Curva");
    assert_eq!(ro.theme_easing, "Curbă");
    assert_eq!(it.theme_bg_solid, "Tinta unita");
    for lang in Language::all() {
        let s = Strings::for_language(lang);
        assert!(!s.library_unavailable_suffix.contains('('), "{lang:?}");
        assert!(!s.library_unavailable_suffix.contains(')'), "{lang:?}");
        assert!(!s.font_licenses.is_empty());
        assert!(!s.transition_blur.is_empty());
    }
}

#[test]
fn romanian_uses_comma_below_not_cedilla() {
    for lang in Language::all() {
        let s = Strings::for_language(lang);
        for (i, field) in s.as_fields().iter().enumerate() {
            assert!(
                !field.contains(['\u{015F}', '\u{0163}', '\u{015E}', '\u{0162}']),
                "{lang:?} field {i} uses a cedilla: {field}"
            );
        }
    }
}

#[test]
fn the_up_to_date_chip_has_no_full_stop() {
    for lang in [Language::En, Language::It, Language::Ro] {
        assert!(!Strings::for_language(lang).update_up_to_date.ends_with('.'));
    }
}

#[test]
fn tour_bodies_fit_the_card() {
    for lang in Language::all() {
        let s = Strings::for_language(lang);
        for (i, t) in s.tour.texts().iter().enumerate() {
            let n = t.body.chars().count();
            assert!(n <= 300, "{lang:?} step {i} body has {n} characters");
        }
    }
}

#[test]
fn every_tour_step_is_translated() {
    let en = Strings::for_language(Language::En);
    for lang in [Language::It, Language::Ro] {
        let s = Strings::for_language(lang);
        for (i, (t, e)) in s.tour.texts().iter().zip(en.tour.texts()).enumerate() {
            assert_ne!(t.body, e.body, "{lang:?} step {i}");
        }
    }
}
