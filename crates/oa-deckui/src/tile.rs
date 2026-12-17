//! The one key layout every action shares.

use super::*;

pub const SIZE: f64 = 144.0;

/// Rough advance width of a readout in em, so a big number fills its room.
pub fn width_em(text: &str) -> f64 {
	text.chars()
		.map(|c| match c {
			'0'..='9' => 0.556,
			':' | '.' => 0.278,
			'm' | 'M' => 0.889,
			's' | 'h' | 'k' => 0.556,
			'-' | '/' => 0.333,
			_ => 0.62,
		})
		.sum()
}

/// The largest size at which `text` fits `room` pixels, capped at `max`.
pub fn fit_size(text: &str, room: f64, max: f64) -> f64 {
	(room / width_em(text).max(0.1)).min(max).floor()
}

/// One key: a flat colour that says what state it is in, one big reading,
/// and a little context.
#[derive(Default)]
pub struct Tile<'a> {
	pub glyph: Glyph,
	pub slashed: bool,
	pub tone: Tone,
	/// The state, five characters at most: OFF, ON, REC, READY, MARK, WAIT, DONE, ERROR.
	pub tag: &'a str,
	/// The reading. A `\n` makes two smaller lines; empty draws the glyph large instead.
	pub hero: &'a str,
	pub caption: &'a str,
	/// Two detail lines under the reading, in place of the caption.
	pub details: &'a [String],
	pub bar: Option<f64>,
	/// The reading is a placeholder, not a value: draw it faint.
	pub faint: bool,
}

pub fn tile(t: &Tile) -> String {
	let ink = t.tone.ink();
	let text = |x, y, size, bold, opacity, right, text: &str| {
		Label {
			x,
			y,
			size,
			bold,
			fill: ink,
			opacity,
			right,
			text,
		}
		.svg()
	};
	let mut body = format!(
		r#"<defs><clipPath id="k"><rect width="{SIZE}" height="{SIZE}" rx="14"/></clipPath></defs><g clip-path="url(#k)"><rect width="{SIZE}" height="{SIZE}" fill="{}"/>"#,
		t.tone.background()
	);
	if !t.tag.is_empty() {
		body += &text(131.0, 34.0, 21.0, true, 0.95, true, t.tag);
	}

	let opacity = if t.faint { 0.5 } else { 1.0 };
	if t.hero.is_empty() {
		body += &glyph(t.glyph, ink, 32.4, 34.0, 3.3, t.slashed);
	} else {
		body += &glyph(t.glyph, ink, 14.0, 13.0, 1.25, t.slashed);
		if t.hero.contains('\n') {
			for (row, line) in t.hero.lines().take(2).enumerate() {
				let y = 72.0 + row as f64 * 29.0;
				body += &text(
					14.0,
					y,
					fit_size(line, 118.0, 28.0),
					true,
					opacity,
					false,
					line,
				);
			}
		} else {
			let (max, baseline) = if !t.details.is_empty() {
				(44.0, 76.0)
			} else if t.faint {
				(44.0, 102.0)
			} else if t.caption.is_empty() {
				(64.0, 116.0)
			} else {
				(58.0, 102.0)
			};
			let size = fit_size(t.hero, 116.0, max);
			body += &text(14.0, baseline, size, true, opacity, false, t.hero);
		}
	}

	if !t.details.is_empty() {
		for (row, line) in t.details.iter().take(2).enumerate() {
			let y = 103.0 + row as f64 * 23.0;
			body += &text(14.0, y, 18.0, false, 0.9, false, &fmt::fit(line, 14));
		}
	} else if !t.caption.is_empty() {
		let caption = fmt::fit(t.caption, 14);
		body += &text(14.0, 126.0, 18.0, false, 0.9, false, &caption);
	}

	if let Some(value) = t.bar {
		body += &top_bar(value, SIZE, ink);
	}
	format!(
		r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">{body}</g></svg>"#
	)
}
