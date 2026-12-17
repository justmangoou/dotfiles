//! The look every plugin shares: flat tiles whose background is the state, one big
//! left-aligned reading, and a short tag top-right.
//!
//! Keys are drawn on a 144x144 grid and touch-strip segments on 200x100, and returned
//! as SVG documents; [`data_uri`] wraps one for OpenDeck.
//!
//! The glyph paths for replay, save, section and record began as a port of
//! `gsrdeck/render.py` from NyleGarcia's gpu-screen-recorder-opendeck (MIT).

pub mod fmt;
mod glyph;
mod strip;
mod tile;

use base64::{Engine, engine::general_purpose::STANDARD};

pub use glyph::{Glyph, glyph};
pub use strip::{STRIP_H, STRIP_W, Strip, strip};
pub use tile::{SIZE, Tile, fit_size, tile, width_em};

pub const FONT: &str = "Liberation Sans, DejaVu Sans, Helvetica, Arial, sans-serif";
const TEXT: &str = "#ffffff";
const DARK_TEXT: &str = "#0b0b0b";

/// What a key is doing, shown as its background colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
	/// Grey: off or unavailable.
	#[default]
	Off,
	/// Blue: ready to be pressed.
	Ready,
	/// Green: running.
	On,
	/// Red: recording, marked or failed.
	Hot,
	/// Amber: working.
	Busy,
}

impl Tone {
	/// White text reads at 4.5:1 or better on all but `Busy`, which takes dark text.
	pub fn background(self) -> &'static str {
		match self {
			Tone::Off => "#26282d",
			Tone::Ready => "#2563d6",
			Tone::On => "#0f7d2e",
			Tone::Hot => "#a3161c",
			Tone::Busy => "#fbb315",
		}
	}

	pub fn ink(self) -> &'static str {
		match self {
			Tone::Busy => DARK_TEXT,
			_ => TEXT,
		}
	}

	/// Opacity of secondary text.
	pub fn soft(self) -> f64 {
		match self {
			Tone::Busy => 0.78,
			Tone::Off => 0.62,
			_ => 0.86,
		}
	}
}

pub fn escape(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

/// One line of SVG text.
pub struct Label<'a> {
	pub x: f64,
	pub y: f64,
	pub size: f64,
	pub bold: bool,
	pub fill: &'a str,
	pub opacity: f64,
	/// Anchor the text's right end at `x`, not its left.
	pub right: bool,
	pub text: &'a str,
}

impl Label<'_> {
	pub fn svg(&self) -> String {
		let Label {
			x,
			y,
			size,
			fill,
			opacity,
			..
		} = self;
		let weight = if self.bold { "bold" } else { "normal" };
		let anchor = if self.right { "end" } else { "start" };
		// Big bold readings sit a little tighter.
		let spacing = if self.bold && *size >= 28.0 {
			-1.0
		} else {
			0.0
		};
		format!(
			r#"<text x="{x}" y="{y}" fill="{fill}" fill-opacity="{opacity}" font-size="{size}" font-family="{FONT}" font-weight="{weight}" letter-spacing="{spacing}" text-anchor="{anchor}">{}</text>"#,
			escape(self.text)
		)
	}
}

/// The progress bar along the top edge of a key or strip.
pub fn top_bar(value: f64, width: f64, ink: &str) -> String {
	let filled = value.clamp(0.0, 1.0) * width;
	let mut bar =
		format!(r#"<rect y="0" width="{width}" height="6" fill="{ink}" fill-opacity="0.22"/>"#);
	if filled > 0.5 {
		bar += &format!(r#"<rect y="0" width="{filled:.1}" height="6" fill="{ink}"/>"#);
	}
	bar
}

/// OpenDeck accepts `image/svg+xml`; base64 avoids any quoting question.
pub fn data_uri(svg: &str) -> String {
	format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg))
}
