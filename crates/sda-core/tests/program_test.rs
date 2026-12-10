use sda_core::media::Kind;
use sda_core::program::{self, Look, Point, Program, Screen};
use sda_core::richtext::Block;
use serde_json::json;

#[test]
fn the_file_format_is_stable() {
    assert_eq!(
        serde_json::to_value(Point::file("a.mp3".into(), Kind::Audio)).unwrap(),
        json!({"type": "file", "path": "a.mp3", "kind": "audio", "screen": "black"})
    );
}

#[test]
fn a_program_survives_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let p = Program {
        id: "p1".into(),
        name: "Sabbath".into(),
        points: vec![
            Point::Hymn {
                path: "/h/001.txt".into(),
                number: Some("664b".into()),
                title: "Plecaţi-vă".into(),
                library: "Imnuri".into(),
            },
            Point::Bible {
                version: "ro_ntr".into(),
                book: 39,
                chapter: 10,
                verses: vec![1, 2, 5],
            },
            Point::File {
                path: "/m/song.mp3".into(),
                kind: Kind::Audio,
                screen: Screen::Keep,
            },
        ],
    };
    program::save(dir.path(), &p).unwrap();
    assert!(dir.path().join("p1.json").exists());
    let loaded = program::load_all(dir.path());
    assert_eq!(loaded, vec![p]);
    assert_eq!(loaded[0].id, "p1");
}

#[test]
fn a_broken_file_is_skipped_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    let odd = dir.path().join("odd.json");
    std::fs::write(&bad, "{ nope").unwrap();
    std::fs::write(&odd, r#"{"name": "Odd", "points": [{"type": "hologram"}]}"#).unwrap();
    assert!(program::load_all(dir.path()).is_empty());
    assert!(bad.exists());
    assert!(odd.exists());
}

fn named(id: &str, name: &str) -> Program {
    Program {
        id: id.into(),
        name: name.into(),
        points: Vec::new(),
    }
}

#[test]
fn programs_sort_by_name_without_case_or_accents() {
    let dir = tempfile::tempdir().unwrap();
    for (id, name) in [("p1", "zeta"), ("p2", "Ásia"), ("p3", "beta")] {
        program::save(dir.path(), &named(id, name)).unwrap();
    }
    let names: Vec<String> = program::load_all(dir.path())
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, ["Ásia", "beta", "zeta"]);

    let mut list = vec![named("b", "Same"), named("a", "same")];
    program::sort(&mut list);
    let ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
}

#[test]
fn delete_removes_only_that_program() {
    let dir = tempfile::tempdir().unwrap();
    program::save(dir.path(), &named("p1", "One")).unwrap();
    program::save(dir.path(), &named("p2", "Two")).unwrap();
    program::delete(dir.path(), "p1").unwrap();
    assert_eq!(program::load_all(dir.path()), vec![named("p2", "Two")]);
}

#[test]
fn fresh_id_never_repeats_a_taken_id() {
    let first = program::fresh_id(&[]);
    assert!(first.starts_with('p'));
    let mut taken = vec![named(&first, "One")];
    // Many calls in one millisecond, so a check that ignores `taken` repeats.
    for _ in 0..100 {
        let id = program::fresh_id(&taken);
        assert!(taken.iter().all(|p| p.id != id), "{id} repeated");
        taken.push(named(&id, "More"));
    }
}

#[test]
fn an_old_config_loads_with_no_open_program() {
    let cfg = sda_core::library::Config::from_toml("libraries = []\n").unwrap();
    assert_eq!(cfg.program, None);
    let mut cfg = cfg;
    cfg.program = Some("p1".into());
    let back = sda_core::library::Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
    assert_eq!(back.program.as_deref(), Some("p1"));
}

#[test]
fn a_text_point_survives_a_save_and_a_load() {
    let dir = tempfile::tempdir().unwrap();
    let mut body = Block {
        text: "Ora 10\nSala mare".into(),
        spans: vec![],
    };
    body.set_bold(0..6, true);
    let p = Point::Text {
        title: Block {
            text: "Anunț".into(),
            spans: vec![],
        },
        body,
        look: Look::Picture {
            path: "/p/a.jpg".into(),
        },
    };
    let prog = Program {
        id: "a".into(),
        name: "A".into(),
        points: vec![p.clone()],
    };
    program::save(dir.path(), &prog).unwrap();
    let back = program::load_all(dir.path());
    assert_eq!(back[0].points, [p]);
}

#[test]
fn a_text_point_in_a_file_reads_with_defaults_and_repaired_spans() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("a.json"),
        r#"{"name":"A","points":[
            {"type":"text","title":{"text":"T"},"extra":1},
            {"type":"text","body":{"text":"abc","spans":[{"start":1,"end":50,"bold":true}]}}
        ]}"#,
    )
    .unwrap();
    let back = program::load_all(dir.path());
    assert_eq!(back.len(), 1);
    match &back[0].points[0] {
        Point::Text { title, body, look } => {
            assert_eq!(title.text, "T");
            assert!(body.is_empty());
            assert_eq!(*look, Look::LiveTheme);
        }
        other => panic!("{other:?}"),
    }
    match &back[0].points[1] {
        Point::Text { body, .. } => {
            assert_eq!((body.spans[0].start, body.spans[0].end), (1, 3))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_block_with_no_text_field_loads_as_an_empty_block() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("a.json"),
        r#"{"name":"A","points":[{"type":"text","title":{"text":"T"},"body":{"spans":[]}}]}"#,
    )
    .unwrap();
    let back = program::load_all(dir.path());
    assert_eq!(back.len(), 1);
    match &back[0].points[0] {
        Point::Text { body, .. } => assert_eq!(*body, Block::default()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_title_of_a_text_point_falls_back_to_its_first_body_line() {
    assert_eq!(Point::text("Anunț").text_title(), Some("Anunț"));
    let p = Point::Text {
        title: Block::default(),
        body: Block {
            text: "Prima linie\nA doua".into(),
            spans: vec![],
        },
        look: Look::LiveTheme,
    };
    assert_eq!(p.text_title(), Some("Prima linie"));
    assert_eq!(Point::text("").text_title(), None);
    assert!(Point::text("x").path().is_none());
}
