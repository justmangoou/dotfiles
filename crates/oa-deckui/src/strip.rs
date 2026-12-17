//! A touch strip segment, drawn whole on a 200x100 canvas. No text under 16px.

use super::*;

pub const STRIP_W: f64 = 200.0;
pub const STRIP_H: f64 = 100.0;

#[derive(Default)]
pub struct Strip<'a> {
	pub glyph: Glyph,
	pub slashed: bool,
	pub tone: Tone,
	pub title: &'a str,
	pub tag: &'a str,
	pub hero: &'a str,
	pub aside: &'a str,
	pub footer: &'a str,
	pub bar: Option<f64>,
	/// The buffer, oldest on the left and now on the right: (how much is selected,
	/// how much of it exists), as fractions of the buffer. Takes the footer's place.
	pub timeline: Option<(f64, f64)>,
}

pub fn strip(s: &Strip) -> String {
	let ink = s.tone.ink();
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
		r#"<rect width="{STRIP_W}" height="{STRIP_H}" fill="{}"/>"#,
		s.tone.background()
	) + &glyph(s.glyph, ink, 12.0, 10.0, 1.0, s.slashed)
		+ &text(44.0, 28.0, 18.0, true, 0.95, false, &fmt::fit(s.title, 8));
	if !s.tag.is_empty() {
		body += &text(STRIP_W - 12.0, 29.0, 19.0, true, 0.95, true, s.tag);
	}
	if !s.hero.is_empty() {
		let room = if s.aside.is_empty() { 176.0 } else { 112.0 };
		let hero = fmt::fit(s.hero, 14);
		let size = fit_size(&hero, room, 40.0);
		body += &text(12.0, 69.0, size, true, 1.0, false, &hero);
	}
	if !s.aside.is_empty() {
		let aside = fmt::fit(s.aside, 9);
		body += &text(STRIP_W - 12.0, 67.0, 18.0, false, 0.9, true, &aside);
	}
	if let Some((selected, available)) = s.timeline {
		let (left, width, top) = (12.0, STRIP_W - 24.0, 80.0);
		let from_right = |fraction: f64| fraction.clamp(0.0, 1.0) * width;
		let block = |length: f64, opacity: f64| {
			format!(
				r#"<rect x="{:.1}" y="{top}" width="{length:.1}" height="9" fill="{ink}" fill-opacity="{opacity}"/>"#,
				left + width - length
			)
		};
		body += &block(width, 0.15);
		body += &block(from_right(available), 0.32);
		if selected > 0.0 {
			body += &block(from_right(selected).max(6.0), 1.0);
		}
	} else if !s.footer.is_empty() {
		let footer = fmt::fit(s.footer, 22);
		body += &text(12.0, 92.0, 16.0, false, s.tone.soft(), false, &footer);
	}
	if let Some(value) = s.bar {
		body += &top_bar(value, STRIP_W, ink);
	}
	format!(
		r#"<svg xmlns="http://www.w3.org/2000/svg" width="{STRIP_W}" height="{STRIP_H}" viewBox="0 0 {STRIP_W} {STRIP_H}">{body}</svg>"#
	)
}
