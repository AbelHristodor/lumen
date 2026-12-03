//! Connected displays, for the projector picker.

use sda_core::library::ScreenRef;

#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    pub index: usize,
    /// The OS name of the screen. It stays the same when the screen moves.
    pub name: String,
    pub label: String,
    /// x, y, width, height in logical points.
    pub rect: (i32, i32, u32, u32),
    pub scale: f32,
    pub is_primary: bool,
}

impl std::fmt::Display for Display {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Every connected display in OS order. Empty when the query fails.
pub fn list() -> Vec<Display> {
    match display_info::DisplayInfo::all() {
        Ok(all) => all
            .into_iter()
            .enumerate()
            .map(|(i, d)| Display {
                index: i,
                name: base_name(if d.friendly_name.is_empty() {
                    &d.name
                } else {
                    &d.friendly_name
                })
                .to_string(),
                label: format!("Display {} · {}x{}", i + 1, d.width, d.height),
                rect: logical_rect((d.x, d.y, d.width, d.height), d.scale_factor),
                scale: d.scale_factor,
                is_primary: d.is_primary,
            })
            .collect(),
        Err(e) => {
            log::warn!("display query failed: {e}");
            Vec::new()
        }
    }
}

/// Drop the trailing number in parentheses that macOS adds to equal monitors.
/// The number is gone when only one is connected and it can swap.
fn base_name(name: &str) -> &str {
    let Some((head, tail)) = name.rsplit_once(" (") else {
        return name;
    };
    match tail.strip_suffix(')') {
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => name,
    }
}

/// display-info reports physical pixels on Windows and logical points on
/// the other platforms. Iced wants logical points everywhere.
fn logical_rect(rect: (i32, i32, u32, u32), scale: f32) -> (i32, i32, u32, u32) {
    if cfg!(windows) {
        to_logical(rect, scale)
    } else {
        rect
    }
}

/// Divide a physical pixel rect by `scale`. A scale at or below zero is
/// treated as one.
pub fn to_logical(rect: (i32, i32, u32, u32), scale: f32) -> (i32, i32, u32, u32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let (x, y, w, h) = rect;
    (
        (x as f32 / scale).round() as i32,
        (y as f32 / scale).round() as i32,
        (w as f32 / scale).round() as u32,
        (h as f32 / scale).round() as u32,
    )
}

/// The first display that is not the primary one, where the projector goes.
pub fn default_display(displays: &[Display]) -> Option<usize> {
    displays.iter().position(|d| !d.is_primary)
}

impl Display {
    pub fn screen_ref(&self) -> ScreenRef {
        ScreenRef {
            name: self.name.clone(),
            rect: self.rect,
        }
    }
}

/// Match each saved screen to a connected display. A display goes to one
/// ref at most. An exact name and rect match wins first. Then a ref takes
/// the first free display with its name and size, so a moved screen is
/// found. Each entry holds a `Display.index` or `None` when nothing fits.
pub fn resolve(refs: &[ScreenRef], displays: &[Display]) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; refs.len()];
    let mut taken = vec![false; displays.len()];
    for exact in [true, false] {
        for (r, slot) in refs.iter().zip(out.iter_mut()) {
            if slot.is_some() {
                continue;
            }
            let fits = |d: &Display| {
                d.name == r.name
                    && if exact {
                        d.rect == r.rect
                    } else {
                        (d.rect.2, d.rect.3) == (r.rect.2, r.rect.3)
                    }
            };
            if let Some(j) = (0..displays.len()).find(|&j| !taken[j] && fits(&displays[j])) {
                taken[j] = true;
                *slot = Some(displays[j].index);
            }
        }
    }
    out
}

/// Debug switch. `SDA_ALLOW_SINGLE_DISPLAY=1` lets the projector open
/// fullscreen on the only screen so it can be tried on a laptop.
pub fn single_display_allowed() -> bool {
    std::env::var_os("SDA_ALLOW_SINGLE_DISPLAY").is_some_and(|v| v == "1")
}

#[cfg(test)]
mod tests {
    use super::{Display, base_name, resolve, to_logical};
    use sda_core::library::ScreenRef;

    fn d(i: usize, name: &str, rect: (i32, i32, u32, u32)) -> Display {
        Display {
            index: i,
            name: name.into(),
            label: String::new(),
            rect,
            scale: 1.0,
            is_primary: i == 0,
        }
    }
    fn r(name: &str, rect: (i32, i32, u32, u32)) -> ScreenRef {
        ScreenRef {
            name: name.into(),
            rect,
        }
    }
    const A: (i32, i32, u32, u32) = (1440, 0, 1920, 1080);
    const B: (i32, i32, u32, u32) = (3360, 0, 1920, 1080);

    #[test]
    fn resolve_finds_a_screen_that_moved() {
        let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A)];
        let saved_on_the_left = [r("BenQ", (-1920, 0, 1920, 1080))];
        assert_eq!(resolve(&saved_on_the_left, &displays), vec![Some(1)]);
    }

    #[test]
    fn resolve_tells_two_equal_screens_apart_by_position() {
        let displays = [
            d(0, "Built in", (0, 0, 1440, 900)),
            d(1, "BenQ", A),
            d(2, "BenQ", B),
        ];
        assert_eq!(resolve(&[r("BenQ", B)], &displays), vec![Some(2)]);
        assert_eq!(
            resolve(&[r("BenQ", B), r("BenQ", A)], &displays),
            vec![Some(2), Some(1)]
        );
    }

    #[test]
    fn resolve_gives_one_display_to_one_ref_and_marks_the_missing() {
        let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A)];
        let refs = [r("BenQ", B), r("BenQ", A), r("Epson", (0, 0, 1280, 800))];
        assert_eq!(resolve(&refs, &displays), vec![None, Some(1), None]);
    }

    #[test]
    fn resolve_ignores_a_same_name_with_another_size() {
        let displays = [
            d(0, "Built in", (0, 0, 1440, 900)),
            d(1, "BenQ", (1440, 0, 1280, 720)),
        ];
        assert_eq!(resolve(&[r("BenQ", A)], &displays), vec![None]);
    }

    #[test]
    fn screen_ref_round_trips_through_resolve() {
        let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A)];
        assert_eq!(
            resolve(&[displays[1].screen_ref()], &displays),
            vec![Some(1)]
        );
    }

    #[test]
    fn to_logical_divides_by_scale() {
        assert_eq!(
            to_logical((3840, 0, 3840, 2160), 2.0),
            (1920, 0, 1920, 1080)
        );
        assert_eq!(
            to_logical((-2880, 100, 2880, 1800), 1.5),
            (-1920, 67, 1920, 1200)
        );
        assert_eq!(to_logical((10, 20, 30, 40), 1.0), (10, 20, 30, 40));
        assert_eq!(to_logical((10, 20, 30, 40), 0.0), (10, 20, 30, 40));
    }

    #[test]
    fn base_name_drops_only_a_trailing_number() {
        assert_eq!(base_name("DELL P2723DE (1)"), "DELL P2723DE");
        assert_eq!(base_name("DELL P2723DE (12)"), "DELL P2723DE");
        assert_eq!(
            base_name("Built-in Retina Display"),
            "Built-in Retina Display"
        );
        assert_eq!(base_name("Odd (x)"), "Odd (x)");
        assert_eq!(base_name("Screen (2) Pro"), "Screen (2) Pro");
        assert_eq!(base_name("(1)"), "(1)");
        assert_eq!(base_name(""), "");
    }
}
