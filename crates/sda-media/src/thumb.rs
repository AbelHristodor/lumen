//! One still frame of a video, for a list row.

use crate::decode::fit_size;
use crate::probe::{Info, probe};
use image::RgbaImage;
use std::path::Path;
use std::process::{Command, Stdio};

/// Probe `file` and grab one frame near its start, fitted inside `max`.
pub fn thumb(ffmpeg: &Path, file: &Path, max: (u32, u32)) -> anyhow::Result<(Info, RgbaImage)> {
    let info = probe(ffmpeg, file)?;
    let size = info
        .size
        .ok_or_else(|| anyhow::anyhow!("no video stream"))?;
    let (w, h) = fit_size(size, max);
    // A tenth in, at most 5 s, skips the black frames most clips open with.
    let at = (info.duration.as_secs_f64() / 10.0).min(5.0);
    let mut cmd = Command::new(ffmpeg);
    sda_render::hide_console(&mut cmd);
    let out = cmd
        .args(["-hide_banner", "-loglevel", "error", "-ss"])
        .arg(format!("{at:.3}"))
        .arg("-i")
        .arg(file)
        .args([
            "-an",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
        ])
        .arg(format!("{w}x{h}"))
        .arg("-")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    let bytes = (w * h * 4) as usize;
    anyhow::ensure!(
        out.stdout.len() >= bytes,
        "ffmpeg wrote no frame for {}",
        file.display()
    );
    let frame = RgbaImage::from_raw(w, h, out.stdout[..bytes].to_vec())
        .ok_or_else(|| anyhow::anyhow!("frame size mismatch"))?;
    Ok((info, frame))
}
