//! The new bundled faces resolve the way themes expect. A bold request
//! finds the heavy file of the family and Romanian letters never fall back
//! to another family.

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, fontdb};

/// Each new family with the weight of its heavy file.
const NEW: [(&str, u16); 5] = [
    ("Playfair Display", 700),
    ("Literata", 600),
    ("Jost*", 600),
    ("Nunito Sans", 600),
    ("Cinzel", 700),
];

/// A font system that holds only the bundled faces, so a fallback can only
/// land on another bundled family.
fn bundled_only() -> FontSystem {
    let mut db = fontdb::Database::new();
    for (_, bytes) in sda_render::fonts() {
        db.load_font_data(bytes.to_vec());
    }
    FontSystem::new_with_locale_and_db("en-US".into(), db)
}

/// Family, weight and glyph id of every glyph `text` shapes to.
fn glyphs(
    fs: &mut FontSystem,
    family: &str,
    weight: Weight,
    text: &str,
) -> Vec<(String, u16, u16)> {
    let mut buf = Buffer::new(fs, Metrics::new(40.0, 48.0));
    buf.set_size(fs, Some(4000.0), Some(200.0));
    let attrs = Attrs::new().family(Family::Name(family)).weight(weight);
    buf.set_text(fs, text, &attrs, Shaping::Advanced, None);
    buf.shape_until_scroll(fs, false);
    let ids: Vec<(fontdb::ID, u16)> = buf
        .layout_runs()
        .flat_map(|run| run.glyphs.iter().map(|g| (g.font_id, g.glyph_id)))
        .collect();
    ids.into_iter()
        .map(|(id, glyph)| {
            let face = fs.db_mut().face(id).expect("face of a shaped glyph");
            (face.families[0].0.clone(), face.weight.0, glyph)
        })
        .collect()
}

#[test]
fn a_bold_request_finds_the_heavy_face() {
    let mut fs = bundled_only();
    for (family, heavy) in NEW {
        let bold = glyphs(&mut fs, family, Weight::BOLD, "Slava");
        assert!(!bold.is_empty(), "{family}");
        assert!(
            bold.iter().all(|(f, w, _)| f == family && *w == heavy),
            "{family} bold: {bold:?}"
        );
        let regular = glyphs(&mut fs, family, Weight::NORMAL, "Slava");
        assert!(
            regular.iter().all(|(f, w, _)| f == family && *w == 400),
            "{family} regular: {regular:?}"
        );
    }
}

#[test]
fn romanian_letters_come_from_the_family() {
    let mut fs = bundled_only();
    for (family, _) in NEW {
        let got = glyphs(&mut fs, family, Weight::NORMAL, "ȘșȚțĂăÂâÎî");
        assert!(!got.is_empty(), "{family}");
        assert!(
            got.iter().all(|(f, _, glyph)| f == family && *glyph != 0),
            "{family}: {got:?}"
        );
    }
}
