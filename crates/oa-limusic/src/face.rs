//! Everything the plugin draws: the two skip keys and the dial's strip.

use deckui::{Glyph, Label, STRIP_H, STRIP_W, Tile, Tone, fit_size, tile, top_bar};

/// How many narrow characters fit on the title line and on the artist line.
const TITLE_COLUMNS: usize = 18;
const ARTIST_COLUMNS: usize = 13;
/// Steps a long name rests at its start before scrolling through once: 8 s.
const REST_STEPS: usize = 32;

/// Whether Limusic is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
	#[default]
	Off,
	Up,
}

pub fn skip_key(glyph: Glyph, link: Link) -> String {
	let (tag, caption) = match glyph {
		Glyph::Previous => ("PREV", "previous"),
		_ => ("NEXT", "next track"),
	};
	let base = Tile {
		glyph,
		..Default::default()
	};
	tile(&match link {
		Link::Up => Tile {
			tone: Tone::Ready,
			tag,
			caption,
			..base
		},
		Link::Off => Tile {
			slashed: true,
			tag: "OFF",
			caption: "not running",
			..base
		},
	})
}

#[derive(Default)]
pub struct Dial {
	pub link: Link,
	/// Seconds into the track, and its length (0 if unknown).
	pub position: f64,
	pub length: f64,
	pub volume: u32,
	pub muted: bool,
	/// The dial was just turned or pressed: show the volume instead of the time.
	pub adjusting: bool,
}

/// CJK and other full-width characters take two columns.
fn columns(c: char) -> usize {
	if c >= '\u{2E80}' { 2 } else { 1 }
}

fn width(text: &str) -> usize {
	text.chars().map(columns).sum()
}

/// Whether either line is too long to show at once.
pub fn scrolls(title: &str, artist: &str) -> bool {
	width(title) > TITLE_COLUMNS || width(artist) > ARTIST_COLUMNS
}

/// The part of `text` visible at `step`: all of it if it fits. Else it rests, cut off
/// with an ellipsis, then scrolls through once, and over again.
fn marquee(text: &str, step: usize, room: usize) -> String {
	if width(text) <= room {
		return text.to_owned();
	}

	let looped: Vec<char> = text.chars().chain("    ".chars()).collect();
	let phase = step % (REST_STEPS + looped.len());
	let resting = phase < REST_STEPS;
	let (skip, room) = if resting {
		(0, room - 1)
	} else {
		(phase - REST_STEPS, room)
	};
	let mut used = 0;
	let mut window: String = looped
		.iter()
		.cycle()
		.skip(skip)
		.take_while(|c| {
			used += columns(**c);
			used <= room
		})
		.collect();
	if resting {
		window.push('…');
	}
	window
}

/// The song's name and artist. They are text items of their own, so that scrolling
/// them does not send the whole drawing again.
pub fn lines(d: &Dial, title: &str, artist: &str, step: usize) -> (String, String) {
	if d.link == Link::Off {
		return ("Limusic".to_owned(), String::new());
	}
	let title = if title.is_empty() {
		"No track".to_owned()
	} else {
		marquee(title, step, TITLE_COLUMNS)
	};
	// The volume takes the artist's place while it is up.
	let artist = if d.adjusting {
		String::new()
	} else {
		marquee(artist, step, ARTIST_COLUMNS)
	};
	(title, artist)
}

/// `m:ss`, or `h:mm:ss` past an hour.
fn time(seconds: f64) -> String {
	let s = seconds.max(0.0) as u64;
	if s >= 3600 {
		format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
	} else {
		format!("{}:{:02}", s / 60, s % 60)
	}
}

/// The dial's strip, without the two lines of text and the album art that sit over it.
/// The bar along the top is how far through the song it is.
pub fn dial(d: &Dial) -> String {
	let up = d.link == Link::Up;
	// Always black: the cover carries the play state, so the colour does not have to.
	let ink = "#ffffff";
	let text = |x, y, size, bold, right, text: &str| {
		Label {
			x,
			y,
			size,
			bold,
			fill: ink,
			opacity: 0.95,
			right,
			text,
		}
		.svg()
	};
	let mut body = format!(r##"<rect width="{STRIP_W}" height="{STRIP_H}" fill="#000000"/>"##);
	if !up {
		body += &text(8.0, 68.0, 34.0, true, false, "OFF");
		body += &text(8.0, 91.0, 16.0, false, false, "open Limusic");
	} else {
		// Whole pixels, so a new position is only sent when the bar moves.
		let progress = if d.length > 0.0 {
			(d.position / d.length * STRIP_W).floor() / STRIP_W
		} else {
			0.0
		};
		body += &top_bar(progress, STRIP_W, ink);
		if d.adjusting {
			let volume = d.volume.min(100);
			if d.muted {
				body += &text(72.0, 72.0, 32.0, true, false, "MUTE");
			} else {
				body += &text(72.0, 72.0, 34.0, true, false, &volume.to_string());
				body += &text(192.0, 72.0, 16.0, true, true, "VOL");
			}
			let filled = f64::from(volume) * 1.2;
			let fill_opacity = if d.muted { 0.35 } else { 1.0 };
			body += &format!(
				r#"<rect x="72" y="80" width="120" height="12" fill="{ink}" fill-opacity="0.22"/><rect x="72" y="80" width="{filled:.1}" height="12" fill="{ink}" fill-opacity="{fill_opacity}"/>"#
			);
		} else {
			if d.muted {
				body += &text(72.0, 74.0, 16.0, true, false, "MUTE");
			}
			let elapsed = if d.length > 0.0 {
				format!("{} / {}", time(d.position), time(d.length))
			} else {
				String::new()
			};
			if !elapsed.is_empty() {
				let size = fit_size(&elapsed, 120.0, 21.0);
				body += &text(72.0, 92.0, size, true, false, &elapsed);
			}
		}
	}
	format!(
		r#"<svg xmlns="http://www.w3.org/2000/svg" width="{STRIP_W}" height="{STRIP_H}" viewBox="0 0 {STRIP_W} {STRIP_H}">{body}</svg>"#
	)
}

const EMPTY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"/>"#;

/// A dimmed cover with a play triangle: the track is paused.
const PAUSED: &str = concat!(
	r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">"##,
	r##"<rect width="64" height="64" fill="#000000" fill-opacity="0.45"/>"##,
	r##"<path d="M23 17v30l25-15z" fill="#ffffff"/></svg>"##
);

/// What goes over the album art.
pub fn overlay(link: Link, playing: bool) -> &'static str {
	if link == Link::Up && !playing {
		PAUSED
	} else {
		EMPTY
	}
}

/// What stands in for the album art when there is no connection.
pub fn no_art() -> &'static str {
	EMPTY
}

/// Write every state to `dir`, to look at without a Stream Deck.
#[cfg(any(test, debug_assertions))]
pub fn dump_all() -> Vec<(&'static str, String)> {
	// The drawing with its two lines of text on it, as the device shows it.
	let strip = |d: Dial, title: &str, artist: &str| {
		let (title, artist) = lines(&d, title, artist, 0);
		let line = |x, y, size, bold, text: &str| {
			Label {
				x,
				y,
				size,
				bold,
				fill: "#ffffff",
				opacity: 1.0,
				right: false,
				text,
			}
			.svg()
		};
		let text = line(8.0, 29.0, 18.0, true, &title) + &line(72.0, 57.0, 16.0, false, &artist);
		dial(&d).replace("</svg>", &(text + "</svg>"))
	};
	let playing = || Dial {
		link: Link::Up,
		position: 147.0,
		length: 241.0,
		volume: 60,
		..Default::default()
	};
	vec![
		("default_next", skip_key(Glyph::Next, Link::Up)),
		("default_previous", skip_key(Glyph::Previous, Link::Up)),
		("key_next_off", skip_key(Glyph::Next, Link::Off)),
		("strip_music_playing", strip(playing(), "Show", "Ado")),
		(
			"strip_music_volume",
			strip(
				Dial {
					adjusting: true,
					..playing()
				},
				"Show",
				"Ado",
			),
		),
		(
			"strip_music_muted",
			strip(
				Dial {
					muted: true,
					..playing()
				},
				"Show",
				"Ado",
			),
		),
		(
			"strip_music_off",
			strip(
				Dial {
					link: Link::Off,
					..playing()
				},
				"",
				"",
			),
		),
	]
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn short_titles_stay_and_long_ones_scroll() {
		assert_eq!(marquee("Ado - Show", 7, 18), "Ado - Show");
		let long = "Some Artist - A Very Long Song Title";
		// At rest, cut off; then one pass; then rest again.
		assert_eq!(marquee(long, 0, 18), "Some Artist - A V…");
		assert_eq!(marquee(long, REST_STEPS - 1, 18), marquee(long, 0, 18));
		assert_eq!(marquee(long, REST_STEPS + 5, 18), "Artist - A Very Lo");
		let cycle = REST_STEPS + long.chars().count() + 4;
		assert_eq!(marquee(long, cycle, 18), marquee(long, 0, 18));
		// Full-width characters take two columns each.
		assert_eq!(marquee(&"あ".repeat(30), REST_STEPS, 18).chars().count(), 9);
	}

	#[test]
	fn times_read_like_a_player() {
		assert_eq!(time(0.0), "0:00");
		assert_eq!(time(147.9), "2:27");
		assert_eq!(time(3725.0), "1:02:05");
	}

	#[test]
	fn the_volume_shows_only_while_the_dial_is_in_use() {
		let mut d = Dial {
			link: Link::Up,
			position: 61.0,
			length: 120.0,
			volume: 40,
			..Default::default()
		};
		assert!(dial(&d).contains("1:01 / 2:00") && !dial(&d).contains("VOL"));
		assert_eq!(lines(&d, "Show", "Ado", 0).1, "Ado");
		d.adjusting = true;
		assert!(dial(&d).contains("VOL") && !dial(&d).contains("1:01"));
		assert_eq!(lines(&d, "Show", "Ado", 0).1, "");
	}

	#[test]
	fn default_key_images_match_the_renderer() {
		let states = dump_all();
		for (asset, state) in [
			(include_str!("../assets/keys/next.svg"), "default_next"),
			(
				include_str!("../assets/keys/previous.svg"),
				"default_previous",
			),
		] {
			let drawn = &states.iter().find(|(name, _)| *name == state).unwrap().1;
			assert_eq!(
				asset, drawn,
				"{state}: copy it from --dump-render into assets/keys"
			);
		}
	}
}
