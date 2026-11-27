#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::Duration;

fn fake() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_ffmpeg.sh"
    ))
}

#[test]
fn thumb_reads_the_info_and_one_frame_fitted_inside_max() {
    let (info, frame) = sda_media::thumb(&fake(), Path::new("clip.mp4"), (80, 80)).unwrap();
    assert_eq!(info.duration, Duration::from_secs(2));
    assert_eq!(frame.dimensions(), (80, 44));
    assert_eq!(frame.get_pixel(0, 0).0, [1, 1, 1, 1], "the first frame");
}
