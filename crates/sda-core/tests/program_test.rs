use sda_core::media::Kind;
use sda_core::program::{self, Point, Program, Screen};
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
