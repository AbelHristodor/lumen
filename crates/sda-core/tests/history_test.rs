use sda_core::history::*;

fn e(p: &str, t: i64) -> HistoryEntry {
    HistoryEntry {
        path: p.into(),
        number: None,
        title: p.into(),
        opened_at: t,
    }
}

#[test]
fn record_dedupes_by_path_newest_first_and_caps() {
    let mut l = Vec::new();
    for i in 0..60 {
        record(&mut l, e(&format!("/{i}"), i));
    }
    assert_eq!(l.len(), 50);
    assert_eq!(l[0].path.to_str(), Some("/59"));
    record(&mut l, e("/30", 100));
    assert_eq!(l[0].path.to_str(), Some("/30"));
    assert_eq!(
        l.iter().filter(|x| x.path.to_str() == Some("/30")).count(),
        1
    );
    assert_eq!(recent(&l, 3).len(), 3);
}

#[test]
fn relink_moves_rows_and_merges_those_that_land_on_one_path() {
    let mut l = Vec::new();
    record(&mut l, e("/old/150", 1));
    record(&mut l, e("/old/1", 2));
    record(&mut l, e("/new/150", 3));
    let moved = |x: &HistoryEntry| match x.path.to_str() {
        Some("/old/150") => Some("/new/150".into()),
        Some("/old/1") => Some("/new/1".into()),
        _ => None,
    };
    assert!(relink(&mut l, moved));
    let paths: Vec<_> = l.iter().map(|x| x.path.to_str().unwrap()).collect();
    assert_eq!(paths, ["/new/150", "/new/1"], "newer row wins, order kept");
    assert!(!relink(&mut l, moved), "nothing left to move");
    assert!(!relink(&mut l, |x| Some(x.path.clone())), "same path is no change");
}

#[test]
fn recent_clamps_to_list_length_and_entry_round_trips_json() {
    let mut l = Vec::new();
    record(&mut l, e("/a", 1));
    assert_eq!(recent(&l, 10).len(), 1);
    assert!(recent(&[], 3).is_empty());
    let entry = HistoryEntry {
        path: "/x".into(),
        number: Some("664b".into()),
        title: "T".into(),
        opened_at: 5,
    };
    let text = serde_json::to_string(&entry).unwrap();
    let back: HistoryEntry = serde_json::from_str(&text).unwrap();
    assert_eq!(back, entry);
}
