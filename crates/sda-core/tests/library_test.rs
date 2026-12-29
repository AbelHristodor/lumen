use sda_core::library::Config;

#[test]
fn config_video_fields_default_and_round_trip() {
    let c = Config::default();
    assert_eq!(c.video_dir, None);
    assert_eq!(c.video_volume, 1.0);
    let toml = toml::to_string(&Config {
        video_dir: Some("/clips".into()),
        video_volume: 0.4,
        ..Config::default()
    })
    .unwrap();
    let back: Config = toml::from_str(&toml).unwrap();
    assert_eq!(back.video_dir.as_deref(), Some("/clips"));
    assert_eq!(back.video_volume, 0.4);
    // An old config without the keys still loads.
    let old: Config = toml::from_str("hymns_url = \"x\"\nlibraries = []\n").unwrap();
    assert_eq!(old.video_volume, 1.0);
}

#[test]
fn config_media_dir_survives_a_save_and_an_old_file_loads_without_it() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.toml");
    Config {
        media_dir: Some("/church/sabbath".into()),
        ..Config::default()
    }
    .save(&path)
    .unwrap();
    let back = Config::load(&path).unwrap();
    assert_eq!(back.media_dir.as_deref(), Some("/church/sabbath"));
    std::fs::write(&path, "libraries = []\n").unwrap();
    assert_eq!(Config::load(&path).unwrap().media_dir, None);
}

#[test]
fn a_config_with_no_tour_seen_loads_as_not_seen_and_keeps_a_saved_true() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.toml");
    std::fs::write(&path, "libraries = []\n").unwrap();
    let mut cfg = Config::load(&path).unwrap();
    assert!(!cfg.tour_seen);
    cfg.tour_seen = true;
    cfg.save(&path).unwrap();
    assert!(Config::load(&path).unwrap().tour_seen);
}

#[test]
fn an_old_config_gets_the_accompaniments_address_and_a_saved_one_stays() {
    use sda_core::library::{self, DEFAULT_ACCOMPANIMENTS_URL};
    let old: Config = toml::from_str("libraries = []\n").unwrap();
    assert_eq!(old.accompaniments_url, DEFAULT_ACCOMPANIMENTS_URL);
    let back = Config::from_toml("accompaniments_url = \"http://x\"\nlibraries = []\n").unwrap();
    assert_eq!(back.accompaniments_url, "http://x");
    // A hymnal sync cleans the hymnals folder, so the files live apart.
    if let (Some(a), Some(h)) = (library::accompaniments_dir(), library::hymnals_dir()) {
        assert!(!a.starts_with(&h));
    }
}
