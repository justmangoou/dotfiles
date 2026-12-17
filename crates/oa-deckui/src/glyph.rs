//! Icons as stroked SVG paths on a 24x24 grid.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Glyph {
	#[default]
	Record,
	RecordRing,
	Replay,
	Save,
	Section,
	Cursor,
	Keys,
	Next,
	Previous,
}

const DOT: &str = "M12 6.6a5.4 5.4 0 1 1 0 10.8 5.4 5.4 0 0 1 0-10.8z";
const MARK: &str = "M12 9.6a2.4 2.4 0 1 1 0 4.8 2.4 2.4 0 0 1 0-4.8z";

impl Glyph {
	/// (filled paths, stroked paths)
	fn paths(self) -> (&'static [&'static str], &'static [&'static str]) {
		match self {
			Glyph::Record => (&[DOT], &[]),
			Glyph::RecordRing => (&[], &[DOT]),
			Glyph::Replay => (&[], &["M20 12a8 8 0 1 1-2.6-5.9", "M19.9 3.4v3.9h-3.9"]),
			Glyph::Save => (
				&[],
				&[
					"M12 3.6v10.4",
					"M7.4 9.6 12 14.2l4.6-4.6",
					"M4.4 16.6v2.6a1.4 1.4 0 0 0 1.4 1.4h12.4a1.4 1.4 0 0 0 1.4-1.4v-2.6",
				],
			),
			Glyph::Section => (&[MARK], &["M8 4.4H5.4v15.2H8M16 4.4h2.6v15.2H16"]),
			Glyph::Cursor => (
				&[],
				&["M8.5 8.5l12 5-5 2-2 5z", "M8 2v3.2M2 8h3.2M3.8 3.8l2.2 2.2"],
			),
			Glyph::Keys => (
				&[],
				&[
					"M3.5 6.5h17a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-17a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1z",
					"M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8",
				],
			),
			Glyph::Next => (&["M5 5.5v13l10-6.5z"], &["M5 5.5v13l10-6.5z", "M19 5.5v13"]),
			Glyph::Previous => (&["M19 5.5v13L9 12z"], &["M19 5.5v13L9 12z", "M5 5.5v13"]),
		}
	}
}

/// The glyph in `colour`, its 24x24 grid placed at (`x`, `y`) and scaled.
pub fn glyph(kind: Glyph, colour: &str, x: f64, y: f64, scale: f64, slashed: bool) -> String {
	let (fill, stroke) = kind.paths();
	let mut out = format!(
		r#"<g transform="translate({x},{y}) scale({scale})" fill="none" stroke="{colour}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#
	);
	for path in fill {
		out += &format!(r#"<path d="{path}" fill="{colour}" stroke="none"/>"#);
	}
	for path in stroke {
		out += &format!(r#"<path d="{path}"/>"#);
	}
	if slashed {
		out += r#"<path d="M3.6 3.6 20.4 20.4"/>"#;
	}
	out + "</g>"
}
