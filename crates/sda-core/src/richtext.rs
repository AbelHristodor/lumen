//! Text with spans of bold and color. Offsets count characters, not bytes.

use crate::theme::Rgba;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// First character of the span.
    pub start: usize,
    /// One past its last character.
    pub end: usize,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub color: Option<Rgba>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Block {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub spans: Vec<Span>,
}

type Style = (bool, Option<Rgba>);

impl Block {
    /// Replace the text and move the spans around the change.
    pub fn retext(&mut self, new: &str) {
        let old: Vec<char> = self.text.chars().collect();
        let neu: Vec<char> = new.chars().collect();
        let p = old.iter().zip(&neu).take_while(|(a, b)| a == b).count();
        let s = old[p..]
            .iter()
            .rev()
            .zip(neu[p..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        // The middle is old[p..oe] and becomes neu[p..ne].
        let (oe, ne) = (old.len() - s, neu.len() - s);
        // A bound at p stays when old text is removed there, so a pure insert
        // at p moves the start of a span and joins the end of one.
        let map = |x: usize, inside: usize| {
            if x < p || (x == p && oe > p) {
                x
            } else if x >= oe {
                x - oe + ne
            } else {
                inside
            }
        };
        for sp in &mut self.spans {
            sp.start = map(sp.start, ne);
            sp.end = map(sp.end, p);
        }
        self.text = new.to_string();
        self.normalize();
    }

    pub fn set_bold(&mut self, range: Range<usize>, on: bool) {
        self.restyle(range, |st| st.0 = on);
    }

    pub fn set_color(&mut self, range: Range<usize>, color: Option<Rgba>) {
        self.restyle(range, |st| st.1 = color);
    }

    /// Remove bold and color.
    pub fn clear(&mut self, range: Range<usize>) {
        self.restyle(range, |st| *st = (false, None));
    }

    /// True when every character of `range` is bold. False for an empty range.
    pub fn all_bold(&self, range: Range<usize>) -> bool {
        let styles = self.styles();
        let r = clamp(range, styles.len());
        !r.is_empty() && styles[r].iter().all(|st| st.0)
    }

    /// Sort, cut to the text, drop empty spans, merge neighbors.
    pub fn normalize(&mut self) {
        self.set_styles(&self.styles());
    }

    fn set_styles(&mut self, styles: &[Style]) {
        self.spans = groups(styles)
            .filter(|(_, st)| *st != (false, None))
            .map(|(r, (bold, color))| Span {
                start: r.start,
                end: r.end,
                bold,
                color,
            })
            .collect();
    }

    /// The text cut into pieces of one style, in order, covering all of it.
    pub fn runs(&self) -> Vec<(String, bool, Option<Rgba>)> {
        let chars: Vec<char> = self.text.chars().collect();
        groups(&self.styles())
            .map(|(r, (bold, color))| (chars[r].iter().collect(), bold, color))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// One style per character. Overlapping spans from a bad file add bold
    /// and the later color wins.
    fn styles(&self) -> Vec<Style> {
        let n = self.text.chars().count();
        let mut out = vec![(false, None); n];
        for sp in &self.spans {
            for st in &mut out[clamp(sp.start..sp.end, n)] {
                st.0 |= sp.bold;
                if sp.color.is_some() {
                    st.1 = sp.color;
                }
            }
        }
        out
    }

    fn restyle(&mut self, range: Range<usize>, f: impl Fn(&mut Style)) {
        let mut styles = self.styles();
        let r = clamp(range, styles.len());
        styles[r].iter_mut().for_each(f);
        self.set_styles(&styles);
    }
}

/// Cut a range to `0..n`. A reversed range becomes empty.
fn clamp(r: Range<usize>, n: usize) -> Range<usize> {
    let start = r.start.min(n);
    start..r.end.clamp(start, n)
}

/// Maximal runs of equal style.
fn groups(styles: &[Style]) -> impl Iterator<Item = (Range<usize>, Style)> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        let st = *styles.get(i)?;
        let start = i;
        while styles.get(i) == Some(&st) {
            i += 1;
        }
        Some((start..i, st))
    })
}
