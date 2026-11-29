use sda_core::theme::*;

#[test]
fn default_theme_inherits_text_and_has_black_fade() {
    let t = Theme::default();
    assert_eq!(t.name, "Default");
    assert!(matches!(t.text.font, Prop::Inherit));
    assert!(matches!(t.text.size, Prop::Inherit));
    assert!(matches!(t.text.color, Prop::Inherit));
    assert_eq!(t.background, Background::Solid(Rgba::new(0, 0, 0, 255)));
    assert_eq!(t.transition.kind, TransitionKind::Fade);
    assert_eq!(t.transition.duration_ms, 400);
    assert!(t.footer);
    assert_eq!(t.verses.min_size, 28.0);
}

#[test]
fn v2_flat_theme_json_loads_as_set_values() {
    let old = r##"{"name":"Old","font":"Lora","size":{"Pt":48.0},"bold":true,"text_color":{"r":1,"g":2,"b":3,"a":255},
        "bg_color":{"r":9,"g":9,"b":9,"a":255},"h_align":"Left","v_align":"Top","line_spacing":1.3,"margin":0.1,"footer":false}"##;
    let t = Theme::from_json(old).unwrap();
    assert_eq!(t.text.font, Prop::Set(Font::Bundled(BundledFont::Lora)));
    assert_eq!(t.text.size, Prop::Set(TextSize::Pt(48.0)));
    assert_eq!(t.text.color, Prop::Set(Rgba::new(1, 2, 3, 255)));
    assert_eq!(t.background, Background::Solid(Rgba::new(9, 9, 9, 255)));
    assert!(!t.footer);
}

#[test]
fn theme_json_round_trips_every_background() {
    let mut all = vec![
        Background::Solid(Rgba::new(1, 2, 3, 255)),
        Background::Gradient {
            stops: vec![
                (0.0, Rgba::new(0, 0, 0, 255)),
                (1.0, Rgba::new(9, 9, 9, 255)),
            ],
            angle: 45.0,
            drift: 0.2,
        },
        Background::Particles {
            base: Rgba::new(0, 0, 0, 255),
            color: Rgba::new(255, 255, 255, 255),
            count: 80,
            speed: 0.5,
        },
        Background::Image("/x.png".into()),
        Background::Video {
            path: "/x.mp4".into(),
        },
    ];
    for kind in SceneKind::all() {
        all.push(Background::Scene {
            kind,
            colors: [
                Rgba::new(1, 2, 3, 255),
                Rgba::new(4, 5, 6, 255),
                Rgba::new(7, 8, 9, 255),
                Rgba::new(10, 11, 12, 255),
            ],
            speed: 0.8,
            intensity: 0.6,
        });
    }
    for bg in all {
        let t = Theme {
            background: bg,
            ..Theme::default()
        };
        assert_eq!(Theme::from_json(&t.to_json().unwrap()).unwrap(), t);
    }
}

#[test]
fn prop_resolve_prefers_set_then_inherited_then_fallback() {
    assert_eq!(Prop::Set(3).resolve(Some(2), 1), 3);
    assert_eq!(Prop::Inherit.resolve(Some(2), 1), 2);
    assert_eq!(Prop::<i32>::Inherit.resolve(None, 1), 1);
}

#[test]
fn easing_endpoints() {
    for e in [Easing::Linear, Easing::EaseInOut, Easing::EaseOut] {
        assert!((e.apply(0.0)).abs() < 1e-6);
        assert!((e.apply(1.0) - 1.0).abs() < 1e-6);
    }
}

#[test]
fn cache_key_changes_with_background_and_text() {
    let a = Theme::default();
    let mut b = a.clone();
    b.text.opacity = 0.5;
    let mut c = a.clone();
    c.background = Background::Solid(Rgba::new(1, 1, 1, 255));
    assert_ne!(a.cache_key(), b.cache_key());
    assert_ne!(a.cache_key(), c.cache_key());
}

#[test]
fn background_animation_and_labels() {
    assert!(!Background::Solid(Rgba::new(0, 0, 0, 255)).is_animated());
    assert!(!Background::Gradient {
        stops: vec![],
        angle: 0.0,
        drift: 0.0
    }
    .is_animated());
    assert!(Background::Gradient {
        stops: vec![],
        angle: 0.0,
        drift: 0.1
    }
    .is_animated());
    assert!(Background::Particles {
        base: Rgba::new(0, 0, 0, 255),
        color: Rgba::new(0, 0, 0, 255),
        count: 1,
        speed: 1.0
    }
    .is_animated());
    assert!(!Background::Image("/x.png".into()).is_animated());
    assert!(Background::Video {
        path: "/x.mp4".into()
    }
    .is_animated());
    assert_eq!(Background::Image("/x.png".into()).kind_label(), "Image");
}

#[test]
fn font_families_and_labels() {
    assert_eq!(BundledFont::all().len(), 9);
    assert_eq!(BundledFont::NotoSerif.label(), "Noto Serif");
    assert_eq!(
        Font::Bundled(BundledFont::RobotoSlab).family(),
        "Roboto Slab"
    );
    assert_eq!(BundledFont::PlayfairDisplay.family(), "Playfair Display");
    assert_eq!(BundledFont::Literata.family(), "Literata");
    assert_eq!(BundledFont::Jost.family(), "Jost*");
    assert_eq!(BundledFont::Jost.label(), "Jost");
    assert_eq!(BundledFont::NunitoSans.family(), "Nunito Sans");
    assert_eq!(BundledFont::Cinzel.family(), "Cinzel");
    assert_eq!(Font::System("Georgia".into()).family(), "Georgia");
}

#[test]
fn rgba_hex_round_trips() {
    let c = Rgba::new(11, 31, 58, 255);
    assert_eq!(c.to_hex(), "#0B1F3A");
    assert_eq!(Rgba::from_hex("#0B1F3A"), Some(Rgba::new(11, 31, 58, 255)));
    assert_eq!(
        Rgba::from_hex("ffffff"),
        Some(Rgba::new(255, 255, 255, 255))
    );
    assert_eq!(Rgba::from_hex("#FF"), None);
    assert_eq!(Rgba::from_hex("#GGGGGG"), None);
}

#[test]
fn reference_style_defaults_to_bottom_and_inherit() {
    let t = Theme::default();
    assert_eq!(t.reference.v_align, VAlign::Bottom);
    assert_eq!(t.reference.font, Prop::Inherit);
    assert_eq!(t.reference.size, Prop::Inherit);
    assert_eq!(t.verses.min_size, 28.0);
}

#[test]
fn v3_theme_without_reference_and_with_per_slide_loads() {
    let old = r##"{"name":"Three","text":{},"verses":{"per_slide":2,"show_reference":false,"reference_at":"Top"}}"##;
    let t = Theme::from_json(old).unwrap();
    assert_eq!(t.name, "Three");
    assert!(!t.verses.show_reference);
    assert_eq!(t.verses.min_size, 28.0);
    assert_eq!(
        t.reference,
        TextStyle {
            bold: Prop::Set(false),
            v_align: VAlign::Bottom,
            opacity: 0.75,
            ..TextStyle::default()
        }
    );
}

#[test]
fn cache_key_changes_with_reference_and_min_size() {
    let a = Theme::default();
    let mut b = a.clone();
    b.reference.color = Prop::Set(Rgba::new(1, 2, 3, 255));
    assert_ne!(a.cache_key(), b.cache_key());
    let mut c = a.clone();
    c.verses.min_size = 40.0;
    assert_ne!(a.cache_key(), c.cache_key());
}

#[test]
fn scene_kinds_list_and_color_counts() {
    assert_eq!(SceneKind::all().len(), 7);
    assert_eq!(SceneKind::Rays as u32, 0);
    assert_eq!(SceneKind::Silk as u32, 2);
    assert_eq!(SceneKind::Stars as u32, 6);
    assert_eq!(SceneKind::Rays.color_count(), 2);
    assert_eq!(SceneKind::Water.color_count(), 2);
    assert_eq!(SceneKind::Bokeh.color_count(), 3);
    assert_eq!(SceneKind::Aurora.color_count(), 3);
    assert_eq!(SceneKind::Mist.color_count(), 3);
    assert_eq!(SceneKind::Stars.color_count(), 3);
    assert_eq!(SceneKind::Silk.color_count(), 4);
    for k in SceneKind::all() {
        let json = serde_json::to_string(&k).unwrap();
        assert_eq!(serde_json::from_str::<SceneKind>(&json).unwrap(), k);
    }
}

fn silk(speed: f32, intensity: f32) -> Background {
    Background::Scene {
        kind: SceneKind::Silk,
        colors: [Rgba::new(1, 2, 3, 255); 4],
        speed,
        intensity,
    }
}

#[test]
fn a_scene_is_animated_only_when_it_has_speed() {
    assert!(!silk(0.0, 0.5).is_animated());
    assert!(silk(0.1, 0.5).is_animated());
    assert_eq!(silk(1.0, 0.5).kind_label(), "Scene");
}

#[test]
fn cache_key_changes_with_every_scene_field() {
    let key = |background: Background| {
        Theme {
            background,
            ..Theme::default()
        }
        .cache_key()
    };
    let base = key(silk(1.0, 0.5));
    assert_ne!(base, key(silk(0.9, 0.5)));
    assert_ne!(base, key(silk(1.0, 0.4)));
    let mut other_kind = silk(1.0, 0.5);
    if let Background::Scene { kind, .. } = &mut other_kind {
        *kind = SceneKind::Rays;
    }
    assert_ne!(base, key(other_kind));
    let mut other_color = silk(1.0, 0.5);
    if let Background::Scene { colors, .. } = &mut other_color {
        colors[3] = Rgba::new(9, 9, 9, 255);
    }
    assert_ne!(base, key(other_color));
}

#[test]
fn a_font_label_is_the_name_people_see() {
    assert_eq!(Font::Bundled(BundledFont::Jost).label(), "Jost");
    assert_eq!(Font::Bundled(BundledFont::Jost).family(), "Jost*");
    assert_eq!(Font::Bundled(BundledFont::Lora).label(), "Lora");
    assert_eq!(Font::System("Georgia".into()).label(), "Georgia");
}

#[test]
fn hsv_round_trips_and_names_the_primaries() {
    assert_eq!(Rgba::new(255, 0, 0, 255).to_hsv(), (0.0, 1.0, 1.0));
    assert_eq!(Rgba::new(0, 255, 0, 255).to_hsv(), (120.0, 1.0, 1.0));
    assert_eq!(Rgba::new(0, 0, 255, 255).to_hsv(), (240.0, 1.0, 1.0));
    assert_eq!(Rgba::WHITE.to_hsv(), (0.0, 0.0, 1.0));
    assert_eq!(Rgba::BLACK.to_hsv(), (0.0, 0.0, 0.0));
    assert_eq!(Rgba::from_hsv(120.0, 1.0, 1.0), Rgba::new(0, 255, 0, 255));
    // A hue of a full turn is red again and out of range values are clamped.
    assert_eq!(Rgba::from_hsv(360.0, 1.0, 1.0), Rgba::new(255, 0, 0, 255));
    assert_eq!(Rgba::from_hsv(0.0, 2.0, -1.0), Rgba::BLACK);
    // Every color on a coarse grid survives the trip there and back.
    for r in (0..=255u8).step_by(17) {
        for g in (0..=255u8).step_by(17) {
            for b in (0..=255u8).step_by(17) {
                let c = Rgba::new(r, g, b, 255);
                let (h, s, v) = c.to_hsv();
                assert_eq!(Rgba::from_hsv(h, s, v), c, "{h} {s} {v}");
            }
        }
    }
}
