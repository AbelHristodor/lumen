//! Pure helpers for files sent from a phone over the LAN.

use std::net::{IpAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::media;

pub const MAX_BYTES: u64 = 4 << 30;
pub const SESSION_BYTES: u64 = 20 << 30;
pub const SESSION_FILES: usize = 500;
pub const STALL: Duration = Duration::from_secs(30);
pub const CONNECTIONS: usize = 64;
pub const IDLE: Duration = Duration::from_secs(10);
pub const GRACE: Duration = Duration::from_secs(120);
/// Bytes of one request that no file takes, such as part heads.
pub const SLACK: u64 = 1 << 20;

const MAX_STEM: usize = 100;
const MAX_STEM_BYTES: usize = 200;

/// True for a private or link local IPv4 address. False for every other address.
pub fn is_lan(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(_) => false,
    }
}

/// The last path part of `raw`, made safe. None when media::kind_of does not know it.
/// It gets a leading `_` when the part before its first dot, with trailing spaces trimmed,
/// is a Windows device name in any case.
pub fn clean_name(raw: &str) -> Option<String> {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let name: String = last
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if "<>:\"|?*".contains(c) { '_' } else { c })
        .collect();
    let name = name.trim().trim_start_matches('.');
    let (stem, ext) = name.rsplit_once('.')?;
    // Bytes too, so a stem of wide letters stays under the 255 byte name limit.
    let mut bytes = 0;
    let stem: String = stem
        .chars()
        .take(MAX_STEM)
        .take_while(|c| {
            bytes += c.len_utf8();
            bytes <= MAX_STEM_BYTES
        })
        .collect();
    if stem.is_empty() || media::kind_of(Path::new(name)).is_none() {
        return None;
    }
    // Windows opens a device, not a file, when the part before the first dot is one of these.
    let upper = stem
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    let device = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && matches!(upper.as_bytes()[3], b'1'..=b'9'));
    let lead = if device { "_" } else { "" };
    Some(format!("{lead}{stem}.{ext}"))
}

/// `dir/name`, else `dir/stem 2.ext`, `dir/stem 3.ext` and so on. The first that does not exist.
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    // A dangling link counts as taken, so a write never follows it out of `dir`.
    let taken = |p: &Path| p.symlink_metadata().is_ok();
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (name, String::new()),
    };
    (2..)
        .map(|n| dir.join(format!("{stem} {n}{ext}")))
        .find(|p| !taken(p))
        .expect("some number is free")
}

/// Makes an empty file under the first free name for `name` and gives its path.
/// The create fails when the name exists, so two callers never get one path.
pub fn claim(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    loop {
        let path = free_path(dir, name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// The address this computer uses on the LAN.
// shortcut: needs a default route, list the interfaces if a hotspot with no Internet must work
pub fn lan_ip() -> Option<IpAddr> {
    // Connecting a UDP socket only picks the route. No packet is sent.
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    Some(sock.local_addr().ok()?.ip())
}
