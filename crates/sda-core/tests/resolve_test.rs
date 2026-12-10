use sda_core::model::*;
use sda_core::resolve::*;
use sda_core::theme::*;

fn slide(color: Option<Rgba>, size: Option<f32>, align: Option<HAlign>) -> SlideContent {
    SlideContent::Styled(Slide {
        background: Some(Rgba::new(10, 10, 10, 255)),
        notes: None,
        label: None,
        boxes: vec![TextBox {
            frame: Some(Frame {
                x: 0.1,
                y: 0.1,
                w: 0.8,
                h: 0.3,
            }),
            paragraphs: vec![Paragraph {
                align,
                line_spacing: None,
                runs: vec![Run {
                    text: "Hi".into(),
                    color,
                    size_pt: size,
                    ..Default::default()
                }],
            }],
        }],
    })
}

#[test]
fn inherit_takes_pptx_values() {
    let r = resolve(
        &Theme::default(),
        &slide(
            Some(Rgba::new(1, 2, 3, 255)),
            Some(40.0),
            Some(HAlign::Left),
        ),
        None,
    )
    .unwrap();
    let run = &r.boxes[0].lines[0].runs[0];
    assert_eq!(run.color, Rgba::new(1, 2, 3, 255));
    assert_eq!(run.size, TextSize::Pt(40.0));
    assert_eq!(r.boxes[0].lines[0].align, HAlign::Left);
    assert_eq!(
        r.boxes[0].frame,
        Frame {
            x: 0.1,
            y: 0.1,
            w: 0.8,
            h: 0.3
        }
    );
}

#[test]
fn inherit_falls_back_when_pptx_is_silent() {
    let r = resolve(&Theme::default(), &slide(None, None, None), None).unwrap();
    let run = &r.boxes[0].lines[0].runs[0];
    assert_eq!(run.color, FALLBACK_COLOR);
    assert_eq!(run.size, TextSize::Auto);
    assert_eq!(r.boxes[0].lines[0].align, HAlign::Center);
}

#[test]
fn set_overrides_pptx() {
    let mut t = Theme::default();
    t.text.color = Prop::Set(Rgba::new(9, 9, 9, 255));
    t.text.h_align = Prop::Set(HAlign::Right);
    t.text.margin = Prop::Set(0.2);
    let r = resolve(
        &t,
        &slide(Some(Rgba::new(1, 2, 3, 255)), None, Some(HAlign::Left)),
        None,
    )
    .unwrap();
    assert_eq!(r.boxes[0].lines[0].runs[0].color, Rgba::new(9, 9, 9, 255));
    assert_eq!(r.boxes[0].lines[0].align, HAlign::Right);
    assert_eq!(
        r.boxes[0].frame,
        Frame {
            x: 0.2,
            y: 0.2,
            w: 0.6,
            h: 0.6
        }
    ); // Set margin replaces pptx frame
}

#[test]
fn bitmap_resolves_to_none_and_footer_passes_through() {
    assert!(
        resolve(
            &Theme::default(),
            &SlideContent::Bitmap("/a.png".into()),
            None
        )
        .is_none()
    );
    let r = resolve(
        &Theme::default(),
        &slide(None, None, None),
        Some("150 · Title"),
    )
    .unwrap();
    assert_eq!(r.footer.as_deref(), Some("150 · Title"));
}

#[test]
fn background_prefers_solid_theme_then_slide_then_black() {
    let styled = slide(None, None, None);
    assert_eq!(
        resolve(&Theme::default(), &styled, None)
            .unwrap()
            .background,
        Rgba::new(0, 0, 0, 255)
    );
    let t = Theme {
        background: Background::Image("/x.png".into()),
        ..Theme::default()
    };
    assert_eq!(
        resolve(&t, &styled, None).unwrap().background,
        Rgba::new(10, 10, 10, 255)
    );
    let bare = SlideContent::Styled(Slide {
        background: None,
        boxes: vec![],
        notes: None,
        label: None,
    });
    assert_eq!(
        resolve(&t, &bare, None).unwrap().background,
        Rgba::new(0, 0, 0, 255)
    );
}

#[test]
fn box_without_frame_gets_margin_frame() {
    let c = SlideContent::Styled(Slide {
        background: None,
        notes: None,
        label: None,
        boxes: vec![TextBox {
            frame: None,
            paragraphs: vec![],
        }],
    });
    let r = resolve(&Theme::default(), &c, None).unwrap();
    let f = r.boxes[0].frame;
    assert!((f.x - FALLBACK_MARGIN).abs() < 1e-6);
    assert!((f.w - (1.0 - 2.0 * FALLBACK_MARGIN)).abs() < 1e-6);
}

fn verses_content() -> SlideContent {
    SlideContent::Verses {
        reference: "John 3:16".into(),
        verses: vec![(16, "For God".into())],
        stacked: false,
    }
}

#[test]
fn verses_make_a_verse_box_and_a_reference_box() {
    let r = resolve(&Theme::default(), &verses_content(), None).unwrap();
    assert_eq!(r.boxes.len(), 2);
    assert!(r.boxes[0].wrap);
    let runs = &r.boxes[0].lines[0].runs;
    assert_eq!(runs[0].text, "16");
    assert!(runs[0].superscript);
    assert_eq!(runs[1].text, "\u{a0}For God");
    assert!(!runs[1].superscript);
    assert_eq!(r.boxes[1].lines[0].runs[0].text, "John 3:16");
    assert!(!r.boxes[1].wrap);
    assert_eq!(r.boxes[1].v_align, VAlign::Bottom);
}

#[test]
fn reference_band_does_not_overlap_the_verses() {
    for side in [VAlign::Top, VAlign::Bottom] {
        let mut t = Theme::default();
        t.reference.v_align = side;
        let r = resolve(&t, &verses_content(), None).unwrap();
        let v = r.boxes[0].frame;
        let rf = r.boxes[1].frame;
        assert!(
            (rf.h - REF_BAND * REF_TEXT).abs() < 1e-5,
            "{side:?} reference line height"
        );
        let v_bottom = v.y + v.h;
        let rf_bottom = rf.y + rf.h;
        assert!(
            v_bottom <= rf.y + 1e-5 || rf_bottom <= v.y + 1e-5,
            "{side:?} frames overlap: verses {v:?} reference {rf:?}"
        );
    }
}

#[test]
fn reference_middle_keeps_the_whole_frame() {
    let mut t = Theme::default();
    t.reference.v_align = VAlign::Middle;
    let r = resolve(&t, &verses_content(), None).unwrap();
    assert_eq!(r.boxes[0].frame, r.boxes[1].frame);
}

#[test]
fn reference_inherits_from_verse_text_at_sixty_percent() {
    let mut t = Theme::default();
    t.text.size = Prop::Set(TextSize::Pt(50.0));
    t.text.color = Prop::Set(Rgba::new(1, 2, 3, 255));
    t.text.font = Prop::Set(Font::Bundled(BundledFont::Lora));
    t.verses.show_numbers = false;
    let r = resolve(&t, &verses_content(), None).unwrap();
    let verse = &r.boxes[0].lines[0].runs[0];
    let reference = &r.boxes[1].lines[0].runs[0];
    assert_eq!(verse.text, "For God");
    assert_eq!(verse.size, TextSize::Pt(50.0));
    assert!(matches!(reference.size, TextSize::Pt(p) if (p - 30.0).abs() < 1e-4));
    assert_eq!(reference.color, Rgba::new(1, 2, 3, 255));
    assert_eq!(reference.font, Font::Bundled(BundledFont::Lora));
}

#[test]
fn reference_set_values_win_over_verse_text() {
    let mut t = Theme::default();
    t.text.color = Prop::Set(Rgba::new(1, 2, 3, 255));
    t.reference.color = Prop::Set(Rgba::new(9, 9, 9, 255));
    t.reference.h_align = Prop::Set(HAlign::Right);
    let r = resolve(&t, &verses_content(), None).unwrap();
    let line = &r.boxes[1].lines[0];
    assert_eq!(line.runs[0].color, Rgba::new(9, 9, 9, 255));
    assert_eq!(line.align, HAlign::Right);
}

#[test]
fn verses_without_reference_have_one_box() {
    let mut t = Theme::default();
    t.verses.show_reference = false;
    let c = SlideContent::Verses {
        reference: "John 3:16".into(),
        verses: vec![(16, "a".into()), (17, "b".into())],
        stacked: false,
    };
    let r = resolve(&t, &c, None).unwrap();
    assert_eq!(r.boxes.len(), 1);
    // One flowing paragraph: number, text, space plus number, text.
    let texts: Vec<&str> = r.boxes[0].lines[0]
        .runs
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(texts, ["16", "\u{a0}a", " 17", "\u{a0}b"]);
    let full = Frame {
        x: VERSE_MARGIN_X,
        y: 0.06,
        w: 1.0 - 2.0 * VERSE_MARGIN_X,
        h: 0.88,
    };
    assert_eq!(r.boxes[0].frame, full);
}

#[test]
fn verses_without_numbers_join_with_spaces() {
    let mut t = Theme::default();
    t.verses.show_numbers = false;
    let c = SlideContent::Verses {
        reference: "John 3:16".into(),
        verses: vec![(16, "a".into()), (17, "b".into())],
        stacked: false,
    };
    let r = resolve(&t, &c, None).unwrap();
    let texts: Vec<&str> = r.boxes[0].lines[0]
        .runs
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(texts, ["a", " b"]);
}

#[test]
fn set_margin_wins_over_the_verse_inset() {
    let mut t = Theme::default();
    t.text.margin = Prop::Set(0.04);
    t.verses.show_reference = false;
    let r = resolve(&t, &verses_content(), None).unwrap();
    assert!((r.boxes[0].frame.x - 0.04).abs() < 1e-6);
    assert!((r.boxes[0].frame.w - 0.92).abs() < 1e-6);
}

#[test]
fn frame_cut_splits_a_band_off_one_side() {
    let f = Frame {
        x: 0.1,
        y: 0.1,
        w: 0.8,
        h: 0.8,
    };
    let (strip, rest) = f.cut(VAlign::Top, 0.2);
    assert_eq!(
        strip,
        Frame {
            x: 0.1,
            y: 0.1,
            w: 0.8,
            h: 0.2
        }
    );
    assert!((rest.y - 0.3).abs() < 1e-6 && (rest.h - 0.6).abs() < 1e-6);
    let (strip, rest) = f.cut(VAlign::Bottom, 0.2);
    assert!((strip.y - 0.7).abs() < 1e-6 && (strip.h - 0.2).abs() < 1e-6);
    assert_eq!(
        rest,
        Frame {
            x: 0.1,
            y: 0.1,
            w: 0.8,
            h: 0.6
        }
    );
    let (strip, rest) = f.cut(VAlign::Middle, 0.2);
    assert_eq!(strip, f);
    assert_eq!(rest, f);
}

#[test]
fn verse_box_pt_is_the_verse_frame_on_a_720_slide() {
    let t = Theme::default();
    let (w, h) = verse_box_pt(&t);
    assert!((w - (1.0 - 2.0 * VERSE_MARGIN_X) * 720.0).abs() < 1e-3);
    assert!((h - (0.88 - REF_BAND) * 405.0).abs() < 1e-3);
}

#[test]
fn reference_margin_moves_the_band_sideways_only() {
    let mut t = Theme::default();
    t.text.margin = Prop::Set(0.06);
    t.reference.margin = Prop::Set(0.10);
    for side in [VAlign::Top, VAlign::Bottom] {
        t.reference.v_align = side;
        let r = resolve(&t, &verses_content(), None).unwrap();
        let v = r.boxes[0].frame;
        let rf = r.boxes[1].frame;
        assert!(
            (rf.x - 0.10).abs() < 1e-5 && (rf.w - 0.80).abs() < 1e-5,
            "{side:?} horizontal inset"
        );
        assert!(
            v.y + v.h <= rf.y + 1e-5 || rf.y + rf.h <= v.y + 1e-5,
            "{side:?} frames overlap: verses {v:?} reference {rf:?}"
        );
    }
}

fn padded_slide(align: Option<HAlign>, boxes: usize) -> SlideContent {
    let text_box = || TextBox {
        frame: Some(Frame {
            x: 0.13,
            y: 0.14,
            w: 0.87,
            h: 0.46,
        }),
        paragraphs: vec![
            Paragraph {
                align,
                line_spacing: None,
                runs: vec![],
            },
            Paragraph {
                align,
                line_spacing: None,
                runs: vec![
                    Run {
                        text: "     ".into(),
                        ..Default::default()
                    },
                    Run {
                        text: "Plecaţi-vă, \t".into(),
                        ..Default::default()
                    },
                ],
            },
            Paragraph {
                align,
                line_spacing: None,
                runs: vec![Run {
                    text: "Popoare;\t".into(),
                    ..Default::default()
                }],
            },
            Paragraph {
                align,
                line_spacing: None,
                runs: vec![Run {
                    text: " ".into(),
                    ..Default::default()
                }],
            },
        ],
    };
    SlideContent::Styled(Slide {
        background: None,
        notes: None,
        label: None,
        boxes: (0..boxes).map(|_| text_box()).collect(),
    })
}

#[test]
fn hymn_padding_is_trimmed_and_edge_blank_lines_dropped() {
    let r = resolve(&Theme::default(), &padded_slide(None, 1), None).unwrap();
    let texts: Vec<Vec<&str>> = r.boxes[0]
        .lines
        .iter()
        .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect())
        .collect();
    assert_eq!(texts, [vec!["Plecaţi-vă,"], vec!["Popoare;"]]);
}

#[test]
fn lone_centered_hymn_box_is_centered_on_the_slide() {
    let r = resolve(&Theme::default(), &padded_slide(None, 1), None).unwrap();
    let f = r.boxes[0].frame;
    assert!(
        (f.x - 0.065).abs() < 1e-5 && (f.w - 0.87).abs() < 1e-5,
        "{f:?}"
    );
    assert!(
        (f.y - 0.27).abs() < 1e-5 && (f.h - 0.46).abs() < 1e-5,
        "{f:?}"
    );
}

#[test]
fn left_aligned_or_multi_box_frames_keep_their_place() {
    for c in [padded_slide(Some(HAlign::Left), 1), padded_slide(None, 2)] {
        let r = resolve(&Theme::default(), &c, None).unwrap();
        let f = r.boxes[0].frame;
        assert!(
            (f.x - 0.13).abs() < 1e-5 && (f.y - 0.14).abs() < 1e-5,
            "{f:?}"
        );
    }
}

#[test]
fn a_video_slide_resolves_to_nothing_like_a_bitmap() {
    let c = SlideContent::Video(std::path::PathBuf::from("/clips/intro.mp4"));
    assert!(resolve(&Theme::default(), &c, None).is_none());
}

fn stacked_content() -> SlideContent {
    SlideContent::Verses {
        reference: "John 3:16-17".into(),
        verses: vec![(16, "a\nb".into()), (17, "c".into())],
        stacked: true,
    }
}

fn line_texts(b: &ResolvedBox) -> Vec<Vec<&str>> {
    b.lines
        .iter()
        .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect())
        .collect()
}

#[test]
fn stacked_verses_start_their_own_lines() {
    let r = resolve(&Theme::default(), &stacked_content(), None).unwrap();
    let b = &r.boxes[0];
    assert_eq!(
        line_texts(b),
        [vec!["16", "\u{a0}a"], vec!["b"], vec!["17", "\u{a0}c"]]
    );
    assert!(b.lines[0].runs[0].superscript && b.lines[2].runs[0].superscript);
    assert!(!b.lines[0].runs[1].superscript && !b.lines[1].runs[0].superscript);
    assert!(b.wrap);
    assert_eq!(b.max_pt, Some(VERSE_MAX_PT));
    let flowing = resolve(&Theme::default(), &verses_content(), None).unwrap();
    for l in &b.lines {
        assert_eq!(l.align, flowing.boxes[0].lines[0].align);
        assert_eq!(l.spacing, flowing.boxes[0].lines[0].spacing);
    }
    assert_eq!(r.boxes[1].lines[0].runs[0].text, "John 3:16-17");
}

#[test]
fn a_separator_symbol_leads_its_own_line() {
    let content = SlideContent::Verses {
        reference: "John 3:16".into(),
        verses: vec![(16, "a\n~ b".into())],
        stacked: true,
    };
    let r = resolve(&Theme::default(), &content, None).unwrap();
    assert_eq!(
        line_texts(&r.boxes[0]),
        [vec!["16", "\u{a0}a"], vec!["~ b"]]
    );
}

#[test]
fn stacked_verses_without_numbers() {
    let mut t = Theme::default();
    t.verses.show_numbers = false;
    let r = resolve(&t, &stacked_content(), None).unwrap();
    assert_eq!(line_texts(&r.boxes[0]), [vec!["a"], vec!["b"], vec!["c"]]);
}

#[test]
fn only_a_box_without_a_frame_gets_the_song_ceiling() {
    let bare = SlideContent::Styled(Slide {
        boxes: vec![TextBox {
            frame: None,
            paragraphs: vec![],
        }],
        ..Slide::default()
    });
    let r = resolve(&Theme::default(), &bare, None).unwrap();
    assert_eq!(r.boxes[0].max_pt, Some(SONG_MAX_PT));

    let framed = slide(None, None, None);
    let r = resolve(&Theme::default(), &framed, None).unwrap();
    assert_eq!(r.boxes[0].max_pt, None);
}

use sda_core::richtext::Block;

fn text_slide(title: &str, body: Block) -> SlideContent {
    SlideContent::Text {
        title: Block {
            text: title.into(),
            spans: vec![],
        },
        body,
    }
}

fn lines(r: &ResolvedSlide) -> &[ResolvedLine] {
    &r.boxes[0].lines
}

fn title_scale(l: &ResolvedLine) -> f32 {
    l.scale
}

#[test]
fn a_bold_span_is_bold_and_its_neighbors_follow_the_theme() {
    let mut theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    theme.text.bold = Prop::Set(false);
    let mut body = Block {
        text: "unu doi trei".into(),
        spans: vec![],
    };
    body.set_bold(4..7, true);
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let runs = &lines(&r)[0].runs;
    let got: Vec<(&str, bool)> = runs.iter().map(|x| (x.text.as_str(), x.bold)).collect();
    assert_eq!(got, [("unu ", false), ("doi", true), (" trei", false)]);
}

#[test]
fn a_colored_span_keeps_its_color_and_plain_text_has_the_theme_color() {
    let red = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    let white = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    let mut theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    theme.text.color = Prop::Set(white);
    let mut body = Block {
        text: "unu doi".into(),
        spans: vec![],
    };
    body.set_color(4..7, Some(red));
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let runs = &lines(&r)[0].runs;
    assert_eq!((runs[0].color, runs[1].color), (white, red));
}

#[test]
fn the_title_is_the_first_line_bold_and_larger_than_the_body() {
    let theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    let body = Block {
        text: "prima\na doua".into(),
        spans: vec![],
    };
    let r = resolve(&theme, &text_slide("Anunț", body), None).unwrap();
    let l = lines(&r);
    assert_eq!(l.len(), 3);
    assert_eq!(l[0].runs[0].text, "Anunț");
    assert!(l[0].runs[0].bold);
    assert!(title_scale(&l[0]) > title_scale(&l[1]));
}

#[test]
fn a_text_slide_wraps_and_has_the_verse_cap() {
    let theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    let body = Block {
        text: "o propoziție lungă ".repeat(20),
        spans: vec![],
    };
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    assert!(r.boxes[0].wrap);
    assert_eq!(r.boxes[0].max_pt, Some(VERSE_MAX_PT));
}

#[test]
fn an_empty_title_or_an_empty_body_gives_the_other_alone() {
    let theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    let r = resolve(&theme, &text_slide("Doar titlu", Block::default()), None).unwrap();
    assert_eq!(lines(&r).len(), 1);
    let r = resolve(
        &theme,
        &text_slide(
            "",
            Block {
                text: "doar text".into(),
                spans: vec![],
            },
        ),
        None,
    )
    .unwrap();
    assert_eq!(lines(&r).len(), 1);
    assert!(!lines(&r)[0].runs[0].bold || matches!(theme.text.bold, Prop::Set(true)));
}

#[test]
fn a_span_across_a_line_break_styles_both_lines() {
    let theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    let mut body = Block {
        text: "ab\ncd".into(),
        spans: vec![],
    };
    body.set_bold(1..4, true);
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let l = lines(&r);
    assert!(l[0].runs.last().unwrap().bold && l[1].runs[0].bold);
    assert_eq!(l[0].runs.last().unwrap().text, "b");
    assert_eq!(l[1].runs[0].text, "c");
}

#[test]
fn a_span_on_a_romanian_word_covers_that_word() {
    let theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    let mut body = Block {
        text: "Să ținem ziua Domnului’s".into(),
        spans: vec![],
    };
    body.set_bold(3..8, true);
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let bold: Vec<&str> = lines(&r)[0]
        .runs
        .iter()
        .filter(|x| x.bold)
        .map(|x| x.text.as_str())
        .collect();
    assert_eq!(bold, ["ținem"]);
}

#[test]
fn a_text_slide_is_centered_under_a_theme_set_to_left() {
    let mut theme = bundled::all(std::path::Path::new("/photos")).remove(0);
    theme.text.h_align = Prop::Set(HAlign::Left);
    let body = Block {
        text: "unu\ndoi".into(),
        spans: vec![],
    };
    let r = resolve(&theme, &text_slide("Anunț", body), None).unwrap();
    assert_eq!(lines(&r).len(), 3);
    for l in lines(&r) {
        assert_eq!(l.align, HAlign::Center);
    }
}
