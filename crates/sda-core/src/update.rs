//! Self update from GitHub Releases. Compares the running version
//! (`CARGO_PKG_VERSION`) against the latest release tag. Each platform
//! downloads its tar.gz and checks its signature against `UPDATE_KEY`. On
//! Linux and Windows it replaces the executable in place. On macOS it swaps
//! the whole Lumen.app. The running process keeps old code until `restart`.
//! An AppImage, a deb or rpm, a folder we cannot write, an app run from the
//! dmg, a dev build on macOS, or a major bump only report that a new
//! version is available.

use anyhow::Result;
use std::path::Path;

const REPO_OWNER: &str = "AbelHristodor";
const REPO_NAME: &str = "lumen";
const BIN_NAME: &str = "lumen";
/// Public key of the release signing key. The archives are signed with
/// `zipsign`.
const UPDATE_KEY: [u8; 32] = *include_bytes!("../update.pub");

/// Web page of the newest release, for the update chip.
pub const RELEASES_URL: &str = "https://github.com/AbelHristodor/lumen/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    UpToDate,
    Updated {
        version: String,
    },
    /// Newer release exists but this install cannot replace itself.
    Available {
        version: String,
    },
    /// The check could not be performed for a transient reason (offline,
    /// GitHub API rate limit / 403, timeout). Not a real error — try later.
    CheckUnavailable,
}

/// Classify an update-check error message as transient (network/rate-limit)
/// vs. a genuine failure. Transient ones are expected and should be reported
/// calmly ("try later"), not as alarming failures. Matched on the message
/// text because `self_update` erases the underlying error type.
pub fn is_transient_failure(msg: &str) -> bool {
    let m = msg.to_lowercase();
    // GitHub rate limit (403) / too-many-requests (429), and its prose form.
    m.contains("403")
        || m.contains("429")
        || m.contains("rate limit")
        // Common offline/network phrasings from ureq/std.
        || m.contains("dns")
        || m.contains("timed out")
        || m.contains("timeout")
        || m.contains("unreachable")
        || m.contains("connection")
}

/// Release asset markers for an in place update on this platform:
/// a substring every asset for it has, plus one that picks the signed
/// tar.gz over the installers and the portable zip. `None` where we only
/// notify.
pub fn portable_asset(
    os: &str,
    arch: &str,
    appimage: bool,
) -> Option<(&'static str, &'static str)> {
    match (os, arch) {
        _ if appimage => None,
        ("macos", _) => Some(("macos-universal", ".tar.gz")),
        ("linux", "x86_64") => Some(("linux-x86_64", ".tar.gz")),
        ("linux", "aarch64") => Some(("linux-aarch64", ".tar.gz")),
        ("windows", "x86_64") => Some(("windows-x64", ".tar.gz")),
        _ => None,
    }
}

/// What `stage` checks and installs. Tests point it at a stub server and a
/// temp folder.
#[doc(hidden)]
pub struct Plan<'a> {
    pub current: &'a str,
    pub asset: Option<(&'a str, &'a str)>,
    /// Swap a whole Lumen.app.
    pub bundle: bool,
    pub keys: Vec<[u8; 32]>,
    /// Tests only.
    pub api_base: Option<&'a str>,
    /// Tests only. The exe path, or the bundle path when `bundle`.
    pub install: Option<&'a Path>,
}

/// Check releases and, if a newer version exists, stage it or report it.
#[doc(hidden)]
pub fn stage(plan: &Plan) -> Result<UpdateOutcome> {
    let mut builder = self_update::backends::github::Update::configure();
    builder
        .repo_owner(REPO_OWNER)
        .repo_name(REPO_NAME)
        .bin_name(BIN_NAME)
        .current_version(plan.current)
        .no_confirm(true)
        .show_download_progress(false)
        .show_output(false)
        .verifying_keys(plan.keys.clone())
        .check_install_path_writable(true);
    if let Some((target, marker)) = plan.asset {
        builder.target(target).asset_identifier(marker);
    }
    if let Some(url) = plan.api_base {
        builder.api_base_url(url);
    }
    let latest = builder.build()?.get_latest_release()?;
    let Some(latest) = latest.latest().map(|r| r.version().to_string()) else {
        return Ok(UpdateOutcome::UpToDate);
    };
    if !self_update::version::bump_is_greater(plan.current, &latest)? {
        return Ok(UpdateOutcome::UpToDate);
    }
    // `update` would install a major bump, so those fall through to Available.
    if plan.asset.is_some() && self_update::version::bump_is_compatible(plan.current, &latest)? {
        if plan.bundle {
            builder.bundle_path_in_archive("Lumen.app");
            if let Some(path) = plan.install {
                builder.bundle_install_path(path);
            }
        } else if let Some(path) = plan.install {
            builder.bin_install_path(path);
        }
        // The build step finds a translocated app, so it counts as part of the update.
        match builder.build().and_then(|u| u.update()) {
            Ok(status) if status.is_updated() => {
                return Ok(UpdateOutcome::Updated {
                    version: status.version().to_string(),
                });
            }
            Ok(_) => {}
            // A deb or rpm in /usr/bin, a read only folder, or an app run from the dmg.
            Err(
                self_update::errors::Error::InstallPathNotWritable { .. }
                | self_update::errors::Error::AppTranslocated { .. },
            ) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(UpdateOutcome::Available { version: latest })
}

/// Check releases and, if a newer version exists, stage it or report it.
/// Errors are returned. Callers on boot should log and ignore them.
pub fn check_and_stage_update() -> Result<UpdateOutcome> {
    let mut asset = portable_asset(
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::var_os("APPIMAGE").is_some(),
    );
    let in_app = std::env::current_exe().is_ok_and(|exe| {
        exe.ancestors()
            .any(|p| p.extension().is_some_and(|e| e == "app"))
    });
    let bundle = cfg!(target_os = "macos") && in_app;
    // A dev build on macOS is no app bundle, so it only reports.
    if cfg!(target_os = "macos") && !bundle {
        asset = None;
    }
    let result = stage(&Plan {
        current: env!("CARGO_PKG_VERSION"),
        asset,
        bundle,
        keys: vec![UPDATE_KEY],
        api_base: None,
        install: None,
    });
    match result {
        Ok(outcome) => Ok(outcome),
        // Transient (offline / rate-limit / 403) → soft outcome, not an error.
        Err(e) if is_transient_failure(&e.to_string()) => Ok(UpdateOutcome::CheckUnavailable),
        Err(e) => Err(e),
    }
}

/// Start the staged version in place of this process. Returns only when
/// the restart could not start.
pub fn restart() -> anyhow::Error {
    let Err(e) = self_update::restart::restart();
    e.into()
}
