//! As-is slide rendering. Finds LibreOffice or PowerPoint on this machine
//! and turns a pptx file into one png per slide so the app can show the
//! original design instead of its own text layout.

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

/// The external program that converts pptx files.
#[derive(Debug, Clone, PartialEq)]
pub enum Converter {
    /// Path to the soffice binary.
    LibreOffice(PathBuf),
    /// Path to the PowerPoint app bundle or exe.
    PowerPoint(PathBuf),
    /// Path to the DeckCraft CLI binary.
    DeckCraft(PathBuf),
}

/// Find a converter using the PATH variable and well known install paths.
pub fn detect() -> Option<Converter> {
    let path_var = std::env::var("PATH").unwrap_or_default();
    let candidates: Vec<PathBuf> = if cfg!(target_os = "macos") {
        vec![
            "/Applications/DeckCraft.app/Contents/MacOS/deckcraft-cli".into(),
            "/Applications/LibreOffice.app/Contents/MacOS/soffice".into(),
            "/Applications/Microsoft PowerPoint.app".into(),
        ]
    } else if cfg!(windows) {
        vec![
            r"C:\Program Files\DeckCraft\deckcraft-cli.exe".into(),
            r"C:\Program Files (x86)\DeckCraft\deckcraft-cli.exe".into(),
            r"C:\Program Files\LibreOffice\program\soffice.exe".into(),
            r"C:\Program Files\Microsoft Office\root\Office16\POWERPNT.EXE".into(),
        ]
    } else {
        vec!["/usr/bin/deckcraft-cli".into(), "/usr/bin/soffice".into()]
    };
    detect_in(&path_var, &candidates)
}

/// Candidates that exist win, then each PATH entry joined with soffice.
pub fn detect_in(path_var: &str, candidates: &[PathBuf]) -> Option<Converter> {
    let deckcraft = if cfg!(windows) {
        "deckcraft-cli.exe"
    } else {
        "deckcraft-cli"
    };
    let soffice = if cfg!(windows) {
        "soffice.exe"
    } else {
        "soffice"
    };
    let from_candidates = candidates.iter().find(|p| p.exists()).map(|p| {
        let s = p.to_string_lossy().to_uppercase();
        if s.contains("DECKCRAFT") {
            Converter::DeckCraft(p.clone())
        } else if s.ends_with(".APP") || s.contains("POWERPNT") {
            Converter::PowerPoint(p.clone())
        } else {
            Converter::LibreOffice(p.clone())
        }
    });
    from_candidates.or_else(|| {
        std::env::split_paths(path_var)
            .map(|dir| dir.join(deckcraft))
            .find(|p| p.is_file())
            .map(Converter::DeckCraft)
            .or_else(|| {
                std::env::split_paths(path_var)
                    .map(|dir| dir.join(soffice))
                    .find(|p| p.is_file())
                    .map(Converter::LibreOffice)
            })
    })
}

/// Cache folder for one pptx at one output size. Any change to the file
/// path, its mtime, or the size gives a new folder.
pub fn cache_dir_for(root: &Path, pptx: &Path, mtime: i64, size: (u32, u32)) -> PathBuf {
    let mut h = Sha256::new();
    h.update(pptx.to_string_lossy().as_bytes());
    h.update(mtime.to_le_bytes());
    h.update(size.0.to_le_bytes());
    h.update(size.1.to_le_bytes());
    let hex: String = h.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    root.join(hex)
}

/// The png files in a finished cache folder, sorted by slide number.
/// None when the folder has no .done marker.
pub fn cached(dir: &Path) -> Option<Vec<PathBuf>> {
    if !dir.join(".done").is_file() {
        return None;
    }
    // A marker with no slides is a wiped or half written cache.
    Some(sorted_pngs(dir)).filter(|v| !v.is_empty())
}

fn sorted_pngs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<(u32, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .filter_map(|p| {
            let n = p.file_stem()?.to_str()?.parse().ok()?;
            Some((n, p))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, p)| p).collect()
}

/// Render every slide of `pptx` into `out_dir/<n>.png` at `size` and write
/// a .done marker last. Returns the sorted png paths.
pub fn render(
    conv: &Converter,
    pptx: &Path,
    out_dir: &Path,
    size: (u32, u32),
) -> Result<Vec<PathBuf>> {
    if pptx
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("deckcraft"))
        && !matches!(conv, Converter::DeckCraft(_))
    {
        bail!("DeckCraft is required to render {}", pptx.display());
    }
    std::fs::create_dir_all(out_dir)?;
    // Drop the marker first so a crash mid cleanup never leaves a valid cache.
    std::fs::remove_file(out_dir.join(".done")).ok();
    for p in sorted_pngs(out_dir) {
        std::fs::remove_file(p)?;
    }
    match conv {
        Converter::LibreOffice(exe) => render_libreoffice(exe, pptx, out_dir, size)?,
        Converter::PowerPoint(_) => render_powerpoint(pptx, out_dir, size)?,
        Converter::DeckCraft(exe) => render_deckcraft(exe, pptx, out_dir, size)?,
    }
    let pngs = sorted_pngs(out_dir);
    if pngs.is_empty() {
        bail!("converter wrote no slides for {}", pptx.display());
    }
    std::fs::write(out_dir.join(".done"), "")?;
    Ok(pngs)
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

fn run(cmd: &mut Command) -> Result<()> {
    run_for(cmd, TIMEOUT)
}

/// How long a converter may run on one file.
pub const TIMEOUT: Duration = Duration::from_secs(120);

/// Run `cmd` and kill it after `limit`. A dialog of PowerPoint can keep
/// osascript waiting forever.
fn run_for(cmd: &mut Command, limit: Duration) -> Result<()> {
    hide_console(cmd);
    let mut child = cmd
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("spawn {:?}", cmd.get_program()))?;
    // A thread drains stderr so a chatty child never blocks on a full pipe.
    let mut pipe = child.stderr.take().context("no stderr pipe")?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf).ok();
        buf
    });
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill().ok();
            child.wait().ok();
            // The reader is left behind. A grandchild may still hold the pipe.
            bail!(
                "{:?} timed out after {} s",
                cmd.get_program(),
                limit.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !status.success() {
        let err = reader.join().unwrap_or_default();
        bail!(
            "{:?} failed: {}",
            cmd.get_program(),
            String::from_utf8_lossy(&err).trim()
        );
    }
    Ok(())
}

fn render_libreoffice(exe: &Path, pptx: &Path, out_dir: &Path, size: (u32, u32)) -> Result<()> {
    run(Command::new(exe)
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(out_dir)
        .arg(pptx))?;
    let stem = pptx.file_stem().context("pptx has no file name")?;
    let pdf_path = pdf_name(out_dir, stem);
    pdf_to_pngs(&pdf_path, out_dir, size)
}

fn render_deckcraft(exe: &Path, pptx: &Path, out_dir: &Path, size: (u32, u32)) -> Result<()> {
    run(Command::new(exe)
        .arg("render")
        .arg(pptx)
        .args(["--all", "--scale", "2"])
        .arg(out_dir))?;

    for p in sorted_deckcraft_pngs(out_dir) {
        let n = p
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("slide-"))
            .and_then(|s| s.parse::<u32>().ok())
            .context("DeckCraft wrote an unexpected PNG name")?;
        let mut img = image::open(&p).with_context(|| format!("open {}", p.display()))?;
        let height = ((img.height() as f64 * size.0 as f64 / img.width().max(1) as f64).round()
            as u32)
            .max(1);
        img = img.resize_exact(size.0, height, image::imageops::FilterType::Lanczos3);
        img.save(out_dir.join(format!("{n}.png")))
            .with_context(|| format!("save {n}.png"))?;
        std::fs::remove_file(p)?;
    }
    Ok(())
}

fn sorted_deckcraft_pngs(dir: &Path) -> Vec<PathBuf> {
    let mut v = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .filter(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("slide-"))
        })
        .collect::<Vec<_>>();
    v.sort();
    v
}

/// The pdf LibreOffice writes for `stem`. with_extension would cut the
/// stem at its last dot.
fn pdf_name(out_dir: &Path, stem: &std::ffi::OsStr) -> PathBuf {
    let mut name = stem.to_os_string();
    name.push(".pdf");
    out_dir.join(name)
}

/// Rasterize each page of the PDF to out_dir/<n>.png with width size.0.
fn pdf_to_pngs(pdf_path: &Path, out_dir: &Path, size: (u32, u32)) -> Result<()> {
    let bytes = std::fs::read(pdf_path).with_context(|| pdf_path.display().to_string())?;
    // hayro exposes the document as hayro::hayro_syntax::Pdf and a free
    // hayro::render function that returns a vello Pixmap with its own png
    // encoder, so the image crate is not needed on this path.
    let pdf = hayro::hayro_syntax::Pdf::new(bytes).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let cache = hayro::RenderCache::new();
    let interp = hayro::hayro_interpret::InterpreterSettings::default();
    let settings = hayro::RenderSettings::default();
    for (i, page) in pdf.pages().iter().enumerate() {
        let (w, _) = page.render_dimensions();
        let scale = size.0 as f32 / w.max(1.0);
        let pix = hayro::render(
            page,
            &cache,
            &interp,
            &settings,
            &hayro::PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: hayro::vello_cpu::color::palette::css::WHITE,
            },
        );
        let png = pix.into_png().map_err(|e| anyhow::anyhow!("{e}"))?;
        std::fs::write(out_dir.join(format!("{}.png", i + 1)), png)?;
    }
    std::fs::remove_file(pdf_path).ok();
    Ok(())
}

fn render_powerpoint(pptx: &Path, out_dir: &Path, size: (u32, u32)) -> Result<()> {
    let pptx = strip_verbatim(&pptx.canonicalize()?);
    if cfg!(target_os = "macos") {
        // Checked on PowerPoint 16.x for Mac. The app is sandboxed, so a
        // save to any folder outside its container pops a Grant File Access
        // dialog and then does nothing. Inside the container no dialog shows.
        // There save as PNG also writes nothing, while save as PDF works.
        // So we save a PDF into the container tmp dir and rasterize it.
        let home = std::env::var("HOME").context("HOME not set")?;
        let scratch = PathBuf::from(home)
            .join("Library/Containers/com.microsoft.Powerpoint/Data/tmp/sda-asis");
        std::fs::create_dir_all(&scratch)?;
        let n = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let pdf_path = scratch.join(format!("{}-{n}.pdf", std::process::id()));
        let script = format!(
            r#"tell application "Microsoft PowerPoint"
    open POSIX file "{}"
    set p to active presentation
    save p in POSIX file "{}" as save as PDF
    close p saving no
end tell"#,
            esc(&pptx),
            esc(&pdf_path)
        );
        run(Command::new("osascript").arg("-e").arg(script))?;
        pdf_to_pngs(&pdf_path, out_dir, size)
    } else {
        // PowerPoint is single instance, so the COM object may be the user
        // session. Quit only when no presentation is left open. Export with
        // width only so PowerPoint keeps the slide aspect like the pdf path.
        let script = format!(
            r#"$pp = New-Object -ComObject PowerPoint.Application
$pres = $pp.Presentations.Open('{}', $true, $false, $false)
$i = 1
foreach ($s in $pres.Slides) {{ $s.Export((Join-Path '{}' "$i.png"), 'PNG', {}); $i++ }}
$pres.Close()
if ($pp.Presentations.Count -eq 0) {{ $pp.Quit() }}"#,
            ps_quote(&pptx),
            ps_quote(&strip_verbatim(out_dir)),
            size.0
        );
        run(Command::new("powershell").args(["-NoProfile", "-Command", &script]))
    }
}

/// Drop the `\\?\` prefix that canonicalize adds on Windows. COM and
/// PowerShell do not accept it.
fn strip_verbatim(path: &Path) -> PathBuf {
    match path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => path.to_path_buf(),
    }
}

fn ps_quote(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}

fn esc(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pdf_name_keeps_every_dot_of_the_stem() {
        let stem = Path::new("Slujba 08.12.2026.ppt").file_stem().unwrap();
        assert_eq!(
            pdf_name(Path::new("/out"), stem),
            PathBuf::from("/out/Slujba 08.12.2026.pdf")
        );
    }

    /// A converter script in a temp dir, like the fake in asis_test.rs.
    #[cfg(unix)]
    fn fake(dir: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let exe = dir.join("soffice");
        std::fs::write(&exe, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        exe
    }

    #[cfg(unix)]
    #[test]
    fn a_converter_that_hangs_is_stopped_at_the_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake(dir.path(), "exec sleep 5");
        let start = std::time::Instant::now();
        let r = run_for(&mut Command::new(exe), Duration::from_millis(300));
        assert!(r.is_err(), "a hung converter must fail");
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn a_converter_that_floods_stderr_fails_with_its_text() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake(
            dir.path(),
            "head -c 1000000 /dev/zero | tr '\\0' x >&2\necho done >&2\nexit 3",
        );
        let e = run_for(&mut Command::new(exe), Duration::from_secs(20))
            .unwrap_err()
            .to_string();
        assert!(e.ends_with("done"), "the stderr text is kept");
    }

    #[test]
    fn strip_verbatim_drops_prefix_only() {
        assert_eq!(
            strip_verbatim(Path::new(r"\\?\C:\h\1.pptx")),
            PathBuf::from(r"C:\h\1.pptx")
        );
        assert_eq!(
            strip_verbatim(Path::new("/h/1.pptx")),
            PathBuf::from("/h/1.pptx")
        );
    }
}
