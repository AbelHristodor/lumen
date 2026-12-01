//! The binary must start on a machine with nothing installed. This test
//! binary links the same native libraries as `lumen`, so it checks its own
//! dynamic dependencies the way a user's machine would resolve them.

// Pull the crate into this binary. Without a reference rustc leaves an
// unused `--extern` crate and its native libraries out of the link.
extern crate sda_app;

/// Stdout of `tool args exe`.
#[cfg(not(windows))]
fn inspect(tool: &str, args: &[&str]) -> String {
    let exe = std::env::current_exe().unwrap();
    let out = std::process::Command::new(tool).args(args).arg(&exe).output().unwrap();
    assert!(out.status.success(), "{tool} failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[cfg(target_os = "macos")]
#[test]
fn links_only_system_libraries() {
    // The first line is the path of the binary itself, then one library per
    // line: a tab, the path, then the version in parentheses.
    let foreign: Vec<_> = inspect("otool", &["-L"])
        .lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().next())
        .filter(|l| !l.starts_with("/usr/lib/") && !l.starts_with("/System/Library/"))
        .map(str::to_owned)
        .collect();
    assert!(foreign.is_empty(), "libraries outside the OS: {foreign:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn links_only_system_libraries() {
    // glibc plus the two the AppImage excludelist assumes on every desktop
    // distro. libbz2 and liblzma are not: Fedora names libbz2.so.1 where
    // Debian names libbz2.so.1.0, so a binary linked on Ubuntu fails there.
    const ALLOWED: &[&str] = &[
        "libc.so.6",
        "libm.so.6",
        "libdl.so.2",
        "librt.so.1",
        "libpthread.so.0",
        "libgcc_s.so.1",
        "ld-linux-x86-64.so.2",
        "ld-linux-aarch64.so.1",
        "libxcb.so.1",
        "libasound.so.2",
    ];
    // Direct dependencies only. `ldd` would also list what those load.
    // A NEEDED line reads: `0x0001 (NEEDED)  Shared library: [libc.so.6]`.
    let foreign: Vec<_> = inspect("readelf", &["-d"])
        .lines()
        .filter(|l| l.contains("(NEEDED)"))
        .filter_map(|l| l.trim_end().split('[').nth(1)?.strip_suffix(']'))
        .filter(|l| !ALLOWED.contains(l))
        .map(str::to_owned)
        .collect();
    assert!(foreign.is_empty(), "libraries not on every distro: {foreign:?}");
}

#[cfg(windows)]
#[test]
fn links_only_system_libraries() {
    // An import table names its DLL in plain ASCII, so a dynamic VC++
    // runtime cannot hide. A clean Windows install has no VCRUNTIME140.dll.
    // shortcut: a byte search also fails on the name in a string literal,
    // parse the PE import table if a dependency ever carries one.
    let bytes = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    // Built at run time, and kept out of the message, so this test's own
    // text does not put the name in the binary.
    let needle = "VCRUNTIME-140.dll".replace('-', "");
    let needle = needle.as_bytes();
    assert!(
        !bytes.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle)),
        "the binary imports the Visual C++ runtime DLL"
    );
}
