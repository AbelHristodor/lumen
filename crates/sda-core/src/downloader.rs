//! YouTube downloader: resolves the yt-dlp binary, spawns it, and reports
//! parsed progress events through a callback. Pure logic lives here so it can
//! be unit-tested without a GUI or network access.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

/// One selectable video quality from a probe.
#[derive(Debug, Clone, PartialEq)]
pub struct Quality {
    /// Display label like `1080p`.
    pub label: String,
    pub height: u32,
    /// The yt-dlp format id to pass with `-f`.
    pub format_id: String,
    /// Exact or approximate size when yt-dlp reports one.
    pub size_bytes: Option<u64>,
}

/// Metadata for a video before downloading it.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub title: String,
    pub thumbnail: Option<String>,
    pub duration_secs: Option<u64>,
    /// Video qualities, one per height, tallest first.
    pub qualities: Vec<Quality>,
}

/// A finished download kept in the history list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub title: String,
    pub path: PathBuf,
    /// Unix seconds when the download finished.
    pub at: i64,
}

/// Parse the JSON printed by `yt-dlp -J` into a `Probe`.
/// Keeps formats that carry video and a numeric height. At equal height the
/// format with the largest reported size wins.
pub fn parse_probe(json: &str) -> anyhow::Result<Probe> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    let obj = v
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("probe output is not a JSON object"))?;
    let title = obj
        .get("title")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_string();
    let thumbnail = obj
        .get("thumbnail")
        .and_then(|t| t.as_str())
        .map(str::to_string);
    let duration_secs = obj
        .get("duration")
        .and_then(|d| d.as_f64())
        .map(|d| d.max(0.0) as u64);

    let mut by_height: BTreeMap<u32, Quality> = BTreeMap::new();
    let formats = obj.get("formats").and_then(|f| f.as_array());
    for f in formats.into_iter().flatten() {
        let has_video = f.get("vcodec").and_then(|c| c.as_str()) != Some("none");
        let Some(height) = f.get("height").and_then(|h| h.as_u64()) else {
            continue;
        };
        let Some(format_id) = f.get("format_id").and_then(|i| i.as_str()) else {
            continue;
        };
        if !has_video || height == 0 {
            continue;
        }
        let height = height as u32;
        let size_bytes = f
            .get("filesize")
            .and_then(|s| s.as_u64())
            .or_else(|| f.get("filesize_approx").and_then(|s| s.as_u64()));
        let candidate = Quality {
            label: format!("{height}p"),
            height,
            format_id: format_id.to_string(),
            size_bytes,
        };
        let replace = by_height
            .get(&height)
            .is_none_or(|cur| size_bytes.unwrap_or(0) > cur.size_bytes.unwrap_or(0));
        if replace {
            by_height.insert(height, candidate);
        }
    }
    let qualities = by_height.into_values().rev().collect();
    Ok(Probe {
        title,
        thumbnail,
        duration_secs,
        qualities,
    })
}

/// Ask yt-dlp for the metadata of `url` without downloading it. Blocks on the
/// child process, so call it on a worker thread.
pub fn probe(url: &str) -> anyhow::Result<Probe> {
    let ytdlp = ensure_ytdlp()?;
    let mut cmd = Command::new(ytdlp);
    hide_console(&mut cmd);
    let out = cmd
        .args(["-J", "--no-warnings", "--no-playlist"])
        .args(["--extractor-args", "youtube:player_client=default"])
        .arg(url)
        .stdin(Stdio::null())
        .output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = stderr
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .map(str::to_string)
            .unwrap_or_else(|| format!("yt-dlp exited with {}", out.status));
        anyhow::bail!(msg);
    }
    parse_probe(&String::from_utf8_lossy(&out.stdout))
}

/// A single progress update parsed from yt-dlp's output.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DownloadProgress {
    pub percent: f32,
    pub speed: String,
    pub eta: String,
    /// Video title, carried on every progress line (the template includes it).
    pub title: String,
}

/// Events streamed from the download worker to the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    /// Locating or auto-downloading yt-dlp/ffmpeg.
    Resolving,
    /// The resolved video title, sent once known.
    Title(String),
    /// Incremental download progress.
    Progress(DownloadProgress),
    /// Finished successfully. The saved file, or the folder when yt-dlp did
    /// not report the file path.
    Done { path: PathBuf },
    /// Failed with a human-readable reason.
    Failed { message: String },
}

/// Parse one yt-dlp output line into a `DownloadProgress`, if it is a progress
/// line emitted by our template (`PROGRESS|<pct>%|<speed>|<eta>|<title>`).
/// Returns `None` for any other line. The title field is last and may itself
/// contain `|`, so it is taken as the remainder after the first four splits.
pub fn parse_progress_line(line: &str) -> Option<DownloadProgress> {
    let rest = line.trim().strip_prefix("PROGRESS|")?;
    // Split into at most 4 pieces: pct, speed, eta, then the title remainder.
    let mut parts = rest.splitn(4, '|');
    let pct_raw = parts.next()?.trim().trim_end_matches('%').trim();
    let speed = parts.next()?.trim().to_string();
    let eta = parts.next()?.trim().to_string();
    // Title is optional (older template had no title field).
    let title = parts.next().unwrap_or("").trim().to_string();
    let percent = pct_raw.parse::<f32>().ok()?; // "N/A" => None
    Some(DownloadProgress {
        percent,
        speed,
        eta,
        title,
    })
}

/// Platform-correct executable file name (adds `.exe` on Windows).
pub fn binary_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

/// Return the path to `stem` inside `dir` if it exists there, else `None`.
pub fn resolve_in_dir(dir: &Path, stem: &str) -> Option<PathBuf> {
    let candidate = dir.join(binary_name(stem));
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

use crate::library::tools_dir;

/// Locate `stem` (e.g. "yt-dlp"): prefer the app tools dir, then `PATH`.
/// Returns `None` if not found anywhere.
pub fn find_existing(stem: &str) -> Option<PathBuf> {
    if let Some(dir) = tools_dir() {
        if let Some(p) = resolve_in_dir(&dir, stem) {
            return Some(p);
        }
    }
    which_in_path(stem)
}

/// Minimal `PATH` lookup (avoids pulling in a crate for one function).
fn which_in_path(stem: &str) -> Option<PathBuf> {
    let name = binary_name(stem);
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|p| p.join(&name))
        .find(|p| p.is_file())
}

/// Download `url` to `dest` using `agent`, removing a partial file on failure.
fn download_to(agent: &ureq::Agent, url: &str, dest: &Path) -> anyhow::Result<()> {
    let result = (|| -> anyhow::Result<()> {
        let resp = agent.get(url).call()?;
        let mut reader = resp.into_body().into_reader();
        let mut file = std::fs::File::create(dest)?;
        std::io::copy(&mut reader, &mut file)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

/// Mark `path` executable on Unix (no-op elsewhere).
fn make_executable(path: &Path) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms)?;
    }
    // On macOS a binary downloaded by the app inherits a quarantine attribute;
    // when the GUI app later spawns it, Gatekeeper can block execution. Strip
    // the quarantine flag so our own auto-downloaded tools run cleanly. Best
    // effort — ignore failures (e.g. attribute absent).
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/xattr")
            .arg("-d")
            .arg("com.apple.quarantine")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = path; // silence unused warning on non-unix
    Ok(())
}

const HOST_OS: &str = std::env::consts::OS;
const HOST_ARCH: &str = std::env::consts::ARCH;

/// GitHub release asset name for yt-dlp. Every pick is a standalone
/// executable. The bare `yt-dlp` asset is a Python zipapp and would need a
/// system Python, so it is never used.
pub fn ytdlp_asset_name(os: &str, arch: &str) -> anyhow::Result<&'static str> {
    Ok(match (os, arch) {
        ("windows", "x86_64") => "yt-dlp.exe",
        ("windows", "x86") => "yt-dlp_x86.exe",
        ("macos", _) => "yt-dlp_macos",
        ("linux", "x86_64") => "yt-dlp_linux",
        ("linux", "aarch64") => "yt-dlp_linux_aarch64",
        ("linux", "arm") => "yt-dlp_linux_armv7l",
        _ => anyhow::bail!("no yt-dlp build for {os} {arch}"),
    })
}

/// How a downloaded ffmpeg artifact is unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfmpegPackaging {
    /// The artifact is the executable itself.
    Raw,
    /// A zip holding `ffmpeg` at the root or under `bin/`.
    Zip,
    /// A tar.xz holding `*/bin/ffmpeg`.
    TarXz,
}

/// Download URL and packaging of a static ffmpeg for `os` and `arch`.
/// Windows and Linux come from yt-dlp's FFmpeg-Builds. macOS comes from
/// eugeneware/ffmpeg-static, which ships one raw binary per architecture.
/// Neither source publishes checksums, so `verify_runs` is the only check.
pub fn ffmpeg_source(os: &str, arch: &str) -> anyhow::Result<(String, FfmpegPackaging)> {
    const BUILDS: &str = "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download";
    const STATIC: &str = "https://github.com/eugeneware/ffmpeg-static/releases/latest/download";
    use FfmpegPackaging::*;
    let (url, packaging) = match (os, arch) {
        ("windows", "x86_64") => (format!("{BUILDS}/ffmpeg-master-latest-win64-gpl.zip"), Zip),
        ("macos", "aarch64") => (format!("{STATIC}/ffmpeg-darwin-arm64"), Raw),
        ("macos", "x86_64") => (format!("{STATIC}/ffmpeg-darwin-x64"), Raw),
        ("linux", "x86_64") => (format!("{BUILDS}/ffmpeg-master-latest-linux64-gpl.tar.xz"), TarXz),
        ("linux", "aarch64") => (format!("{BUILDS}/ffmpeg-master-latest-linuxarm64-gpl.tar.xz"), TarXz),
        _ => anyhow::bail!("no ffmpeg build for {os} {arch}"),
    };
    Ok((url, packaging))
}

/// Run `bin flag` and fail unless it exits 0. Catches a wrong architecture,
/// a truncated download, or an HTML error page saved as a binary.
fn verify_runs(bin: &Path, flag: &str) -> anyhow::Result<()> {
    let mut cmd = Command::new(bin);
    hide_console(&mut cmd);
    let status = cmd
        .arg(flag)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| anyhow::anyhow!("{} does not start: {e}", bin.display()))?;
    if !status.success() {
        anyhow::bail!("{} exited with {status}", bin.display());
    }
    Ok(())
}

/// Move the verified `tmp` to `dest`, or remove `tmp` and fail.
fn install_tool(tmp: &Path, dest: &Path, flag: &str) -> anyhow::Result<()> {
    let result = make_executable(tmp).and_then(|_| verify_runs(tmp, flag));
    if let Err(e) = result {
        let _ = std::fs::remove_file(tmp);
        return Err(e);
    }
    std::fs::rename(tmp, dest)?;
    Ok(())
}

/// Ensure a yt-dlp binary exists, downloading the latest release into the
/// tools dir if necessary. Returns the path to the binary.
pub fn ensure_ytdlp() -> anyhow::Result<PathBuf> {
    if let Some(p) = find_existing("yt-dlp") {
        maybe_self_update(&p);
        return Ok(p);
    }
    let asset = ytdlp_asset_name(HOST_OS, HOST_ARCH)?;
    let dir = tools_dir().ok_or_else(|| anyhow::anyhow!("no data directory available"))?;
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(binary_name("yt-dlp"));
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .build()
        .into();
    let tmp = dir.join(format!("{}.part", binary_name("yt-dlp")));
    // GitHub releases/latest/download issues a 302 to the CDN; ureq follows
    // redirects by default (do not disable that).
    download_to(&agent, &url, &tmp)?;
    install_tool(&tmp, &dest, "--version")?;
    Ok(dest)
}

/// Extract the ffmpeg binary from a zip archive (Windows/macOS builds) into `dest`.
fn extract_ffmpeg_from_zip(archive: &Path, dest: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    let target = binary_name("ffmpeg");
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if !entry.is_file() {
            continue;
        }
        let name = entry.name()?.to_string();
        // Match the ffmpeg binary whether it's at the archive root (macOS) or
        // nested under bin/ (Windows builds).
        if name == target || name.ends_with(&format!("/{target}")) {
            let mut out = std::fs::File::create(dest)?;
            std::io::copy(&mut entry, &mut out)?;
            return Ok(());
        }
    }
    anyhow::bail!("ffmpeg binary not found in zip archive")
}

/// Extract the ffmpeg binary from a tar.xz archive (Linux builds) into `dest`.
fn extract_ffmpeg_from_tar_xz(archive: &Path, dest: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(archive)?;
    let xz = xz2::read::XzDecoder::new(file);
    let mut tar = tar::Archive::new(xz);
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let is_ffmpeg = path.file_name().and_then(|n| n.to_str()) == Some("ffmpeg")
            && path.to_string_lossy().contains("/bin/");
        if is_ffmpeg {
            let mut out = std::fs::File::create(dest)?;
            std::io::copy(&mut entry, &mut out)?;
            return Ok(());
        }
    }
    anyhow::bail!("ffmpeg binary not found in tar.xz archive")
}

/// Ensure an ffmpeg binary exists, downloading a static build for the current
/// platform into the tools dir if necessary. Returns the path to the binary.
pub fn ensure_ffmpeg() -> anyhow::Result<PathBuf> {
    if let Some(p) = find_existing("ffmpeg") {
        return Ok(p);
    }
    let (url, packaging) = ffmpeg_source(HOST_OS, HOST_ARCH)?;
    let dir = tools_dir().ok_or_else(|| anyhow::anyhow!("no data directory available"))?;
    fetch_ffmpeg(&dir, &url, packaging)
}

/// Download ffmpeg from `url` into `dir` and return its path.
fn fetch_ffmpeg(dir: &Path, url: &str, packaging: FfmpegPackaging) -> anyhow::Result<PathBuf> {
    // One download at a time. A second writer would break the part file.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // A caller that waited finds the file the first one installed.
    if let Some(p) = resolve_in_dir(dir, "ffmpeg") {
        return Ok(p);
    }
    log::info!("downloading ffmpeg from {url}");
    std::fs::create_dir_all(dir)?;
    let dest = dir.join(binary_name("ffmpeg"));
    // ffmpeg archives are tens of MB; allow a generous timeout.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(300)))
        .build()
        .into();
    let tmp = dir.join(format!("{}.part", binary_name("ffmpeg")));
    if packaging == FfmpegPackaging::Raw {
        download_to(&agent, url, &tmp)?;
    } else {
        let archive = dir.join("ffmpeg-archive.part");
        download_to(&agent, url, &archive)?;
        let extracted = match packaging {
            FfmpegPackaging::TarXz => extract_ffmpeg_from_tar_xz(&archive, &tmp),
            _ => extract_ffmpeg_from_zip(&archive, &tmp),
        };
        let _ = std::fs::remove_file(&archive);
        if extracted.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        extracted?;
    }
    install_tool(&tmp, &dest, "-version")?;
    Ok(dest)
}

/// Path to the timestamp file recording the last yt-dlp self-update attempt.
fn ytdlp_update_stamp() -> Option<PathBuf> {
    tools_dir().map(|d| d.join(".yt-dlp-last-update"))
}

/// Minimum age of the update stamp before `yt-dlp -U` runs again.
pub const SELF_UPDATE_AFTER_SECS: u64 = 7 * 24 * 3600;

const SELF_UPDATE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// True when no stamp exists or the stamp is older than seven days.
pub fn should_self_update(stamp_age_secs: Option<u64>) -> bool {
    stamp_age_secs.is_none_or(|age| age > SELF_UPDATE_AFTER_SECS)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn stamp_age_secs(stamp: &Path) -> Option<u64> {
    let last = std::fs::read_to_string(stamp)
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(now_secs().saturating_sub(last))
}

/// Number of downloads currently running. The self update holds this lock
/// while it runs, so a new download waits for it and the update never
/// replaces the binary under a running download.
static ACTIVE_DOWNLOADS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);

struct DownloadSlot;

impl DownloadSlot {
    fn acquire() -> Self {
        *ACTIVE_DOWNLOADS.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        DownloadSlot
    }
}

impl Drop for DownloadSlot {
    fn drop(&mut self) {
        let mut n = ACTIVE_DOWNLOADS.lock().unwrap_or_else(|e| e.into_inner());
        *n = n.saturating_sub(1);
    }
}

fn wait_with_timeout(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> Option<std::process::ExitStatus> {
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// Synchronous `yt-dlp -U` for the copy we manage in the tools dir, at most
/// once per seven days, with a 60 second timeout, and never while a download
/// is running. A failed update logs and leaves the existing binary in place.
fn maybe_self_update(ytdlp: &Path) {
    let managed = tools_dir().map(|d| ytdlp.starts_with(&d)).unwrap_or(false);
    if !managed {
        return;
    }
    let Some(stamp) = ytdlp_update_stamp() else {
        return;
    };
    // Hold the lock before reading the stamp so two downloads started
    // together cannot both see an old stamp and both run the update.
    let active = ACTIVE_DOWNLOADS.lock().unwrap_or_else(|e| e.into_inner());
    if !should_self_update(stamp_age_secs(&stamp)) {
        return;
    }
    if *active > 0 {
        log::info!("yt-dlp self update skipped, a download is running");
        return;
    }
    let _ = std::fs::write(&stamp, now_secs().to_string());
    let mut cmd = Command::new(ytdlp);
    hide_console(&mut cmd);
    let spawned = cmd
        .arg("-U")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match spawned {
        Ok(mut child) => match wait_with_timeout(&mut child, SELF_UPDATE_TIMEOUT) {
            Some(s) if s.success() => log::info!("yt-dlp self update finished"),
            Some(s) => log::warn!("yt-dlp self update exited with {s}"),
            None => log::warn!("yt-dlp self update timed out and was killed"),
        },
        Err(e) => log::warn!("yt-dlp self update could not start: {e}"),
    }
    drop(active);
}

/// yt-dlp progress template that produces lines our parser understands. The
/// title rides on every progress line via `%(info.title)s`. `--print` puts
/// yt-dlp in quiet mode, so `--progress` is passed as well to keep these
/// lines flowing.
const PROGRESS_TEMPLATE: &str =
    "download:PROGRESS|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(info.title)s";

/// Print template that reports the final file path once yt-dlp moved it.
const FILEPATH_TEMPLATE: &str = "after_move:FILEPATH|%(filepath)s";

/// Parse the line printed by [`FILEPATH_TEMPLATE`] into the saved file path.
/// Returns `None` for any other line or an empty path.
pub fn parse_filepath_line(line: &str) -> Option<PathBuf> {
    let rest = line.trim().strip_prefix("FILEPATH|")?.trim();
    // yt-dlp prints `NA` when the template field has no value.
    (!rest.is_empty() && rest != "NA").then(|| PathBuf::from(rest))
}

/// Download a single video from `url` into `dir`, reporting `DownloadEvent`s
/// to `emit`. `format_id` picks one quality from a `Probe`. Blocks until the
/// child process exits, so call it on a worker thread. Failures are both
/// emitted as `DownloadEvent::Failed` and returned as `Err`.
pub fn start_download(
    url: &str,
    format_id: Option<&str>,
    dir: &Path,
    mut emit: impl FnMut(DownloadEvent),
) -> anyhow::Result<()> {
    match run_download(url, format_id, dir, &mut emit) {
        Ok(()) => Ok(()),
        Err(message) => {
            emit(DownloadEvent::Failed {
                message: message.clone(),
            });
            Err(anyhow::anyhow!(message))
        }
    }
}

fn run_download(
    url: &str,
    format_id: Option<&str>,
    dir: &Path,
    emit: &mut impl FnMut(DownloadEvent),
) -> Result<(), String> {
    emit(DownloadEvent::Resolving);
    let ytdlp = ensure_ytdlp().map_err(|e| format!("Could not set up downloader: {e}"))?;
    let _slot = DownloadSlot::acquire();

    // Ensure a destination we can actually write to before doing any work.
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot use download folder: {e}"))?;

    // Auto-download ffmpeg so we can merge best video+audio. If it can't be
    // obtained, fall back to the best pre-merged single-file format.
    let ffmpeg = ensure_ffmpeg();
    let have_ffmpeg = ffmpeg.is_ok();
    // Cap at 1080p: 4K streams are huge and far more likely to need a PO token
    // (and 403). Prefer merged best <=1080p, then any pre-merged fallback.
    let format = match format_id {
        Some(id) => format!("{id}+bestaudio/best"),
        None if have_ffmpeg => "bv*[height<=1080]+ba/b[height<=1080]/bv*+ba/b".to_string(),
        None => "b[height<=1080]/b".to_string(),
    };

    let output_template = dir.join("%(title)s.%(ext)s");
    let mut cmd = Command::new(&ytdlp);
    hide_console(&mut cmd);
    cmd.arg("--no-playlist")
        .arg("--newline")
        // YouTube now needs a JS runtime for the default web player's signature.
        // Without one (we don't bundle Deno), yt-dlp falls back to the
        // "android vr" client whose media URLs frequently return HTTP 403.
        // Forcing the `default` client set selects formats that download
        // reliably without a PO token. See yt-dlp wiki: PO-Token-Guide / EJS.
        .args(["--extractor-args", "youtube:player_client=default"])
        // Be resilient to transient throttling/errors mid-download.
        .args(["--retries", "10"])
        .args(["--fragment-retries", "10"])
        .args(["-f", &format])
        .args(["--progress-template", PROGRESS_TEMPLATE])
        .arg("--progress")
        .args(["--print", FILEPATH_TEMPLATE])
        .arg("-o")
        .arg(&output_template)
        .arg(url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Ok(ref ffmpeg_path) = ffmpeg {
        cmd.args(["--ffmpeg-location", &ffmpeg_path.to_string_lossy()]);
        cmd.args(["--merge-output-format", "mp4"]);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

    // Drain stderr concurrently on its own thread to avoid a pipe-buffer
    // deadlock if yt-dlp fills stderr while we're blocked reading stdout.
    let stderr_handle = child.stderr.take().map(|e| {
        std::thread::spawn(move || {
            BufReader::new(e)
                .lines()
                .map_while(Result::ok)
                .collect::<Vec<_>>()
                .join("\n")
        })
    });

    let mut saved_path = None;
    if let Some(out) = child.stdout.take() {
        let mut sent_title = false;
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(p) = parse_progress_line(&line) {
                // The title rides on every progress line; emit it once, the
                // first time we see a non-empty one.
                if !sent_title && !p.title.is_empty() {
                    emit(DownloadEvent::Title(p.title.clone()));
                    sent_title = true;
                }
                emit(DownloadEvent::Progress(p));
            } else if let Some(path) = parse_filepath_line(&line) {
                saved_path = Some(path);
            }
        }
    }

    let status = child.wait();
    let stderr_tail = stderr_handle
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();

    match status {
        Ok(s) if s.success() => {
            emit(DownloadEvent::Done {
                path: saved_path.unwrap_or_else(|| dir.to_path_buf()),
            });
            Ok(())
        }
        Ok(s) => Err(stderr_tail
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .map(|l| l.to_string())
            .unwrap_or_else(|| format!("yt-dlp exited with {s}"))),
        Err(e) => Err(format!("yt-dlp did not run: {e}")),
    }
}

/// Keep a spawned child from flashing a console window on Windows.
pub(crate) fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parses_a_progress_line() {
        let p = parse_progress_line("PROGRESS|42.0%|3.20MiB/s|00:18|My Song").unwrap();
        assert_eq!(p.percent, 42.0);
        assert_eq!(p.speed, "3.20MiB/s");
        assert_eq!(p.eta, "00:18");
        assert_eq!(p.title, "My Song");
    }

    #[test]
    fn parses_line_without_title_field() {
        // Older template (no title) must still parse; title defaults to empty.
        let p = parse_progress_line("PROGRESS|42.0%|3.20MiB/s|00:18").unwrap();
        assert_eq!(p.percent, 42.0);
        assert_eq!(p.title, "");
    }

    #[test]
    fn title_with_pipe_is_preserved() {
        // The title is the remainder after 4 splits, so internal `|` survives.
        let p = parse_progress_line("PROGRESS|10.0%|1MiB/s|00:30|A | B | C").unwrap();
        assert_eq!(p.title, "A | B | C");
    }

    #[test]
    fn handles_whitespace_and_percent_sign() {
        let p = parse_progress_line("PROGRESS| 7.5%| 1.00KiB/s | 01:02 | Tune ").unwrap();
        assert_eq!(p.percent, 7.5);
        assert_eq!(p.speed, "1.00KiB/s");
        assert_eq!(p.eta, "01:02");
        assert_eq!(p.title, "Tune");
    }

    #[test]
    fn ignores_non_progress_lines() {
        assert!(parse_progress_line("[youtube] Extracting URL").is_none());
        assert!(parse_progress_line("").is_none());
    }

    #[test]
    fn ignores_unknown_percent() {
        // yt-dlp emits "Unknown" / "N/A" for some fields early on.
        let p = parse_progress_line("PROGRESS|N/A%|Unknown|Unknown");
        assert!(p.is_none());
    }

    #[test]
    fn resolves_binary_in_data_dir_first() {
        let dir = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        };
        let bin = dir.path().join(name);
        fs::write(&bin, b"#!/bin/sh\n").unwrap();
        let found = resolve_in_dir(dir.path(), "yt-dlp");
        assert_eq!(found, Some(bin));
    }

    #[test]
    fn returns_none_when_absent_from_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(resolve_in_dir(dir.path(), "yt-dlp"), None);
    }

    /// The boot fetch and a video import can ask for ffmpeg together.
    #[cfg(unix)]
    #[test]
    fn two_callers_download_ffmpeg_once() {
        use std::io::{Read, Write};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/ffmpeg", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let seen = hits.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                seen.fetch_add(1, Ordering::SeqCst);
                let _ = stream.read(&mut [0; 2048]);
                // Slow enough that the second caller starts meanwhile.
                std::thread::sleep(std::time::Duration::from_millis(300));
                let body = "#!/bin/sh\nexit 0\n";
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(format!("{head}{body}").as_bytes());
            }
        });

        let dir = tempfile::tempdir().unwrap();
        let calls: Vec<_> = (0..2)
            .map(|_| {
                let (dir, url) = (dir.path().to_path_buf(), url.clone());
                std::thread::spawn(move || fetch_ffmpeg(&dir, &url, FfmpegPackaging::Raw))
            })
            .collect();
        for call in calls {
            assert_eq!(call.join().unwrap().unwrap(), dir.path().join("ffmpeg"));
        }
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn ffmpeg_source_matches_arch() {
        let (url, pack) = ffmpeg_source("linux", "aarch64").unwrap();
        assert!(url.contains("linuxarm64") && url.ends_with(".tar.xz"));
        assert_eq!(pack, FfmpegPackaging::TarXz);
        let (url, pack) = ffmpeg_source("macos", "aarch64").unwrap();
        assert!(url.ends_with("ffmpeg-darwin-arm64"));
        assert_eq!(pack, FfmpegPackaging::Raw);
        let (url, _) = ffmpeg_source("macos", "x86_64").unwrap();
        assert!(url.ends_with("ffmpeg-darwin-x64"));
        let (url, pack) = ffmpeg_source("windows", "x86_64").unwrap();
        assert!(url.contains("win64") && url.ends_with(".zip"));
        assert_eq!(pack, FfmpegPackaging::Zip);
        assert!(ffmpeg_source("freebsd", "x86_64").is_err());
        assert!(ffmpeg_source(HOST_OS, HOST_ARCH).is_ok());
    }

    #[test]
    fn ytdlp_asset_is_standalone_per_arch() {
        assert_eq!(ytdlp_asset_name("linux", "x86_64").unwrap(), "yt-dlp_linux");
        assert_eq!(ytdlp_asset_name("linux", "aarch64").unwrap(), "yt-dlp_linux_aarch64");
        assert_eq!(ytdlp_asset_name("macos", "aarch64").unwrap(), "yt-dlp_macos");
        assert_eq!(ytdlp_asset_name("windows", "x86_64").unwrap(), "yt-dlp.exe");
        assert!(ytdlp_asset_name("linux", "riscv64").is_err());
        assert!(ytdlp_asset_name(HOST_OS, HOST_ARCH).is_ok());
    }

    #[test]
    fn install_tool_rejects_a_binary_that_does_not_run() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().join("tool.part");
        let dest = dir.path().join("tool");
        fs::write(&tmp, b"<html>not a binary</html>").unwrap();
        assert!(install_tool(&tmp, &dest, "--version").is_err());
        assert!(!tmp.exists() && !dest.exists());
    }

    #[test]
    fn binary_name_has_exe_on_windows() {
        let name = binary_name("yt-dlp");
        if cfg!(windows) {
            assert_eq!(name, "yt-dlp.exe");
        } else {
            assert_eq!(name, "yt-dlp");
        }
    }
}
