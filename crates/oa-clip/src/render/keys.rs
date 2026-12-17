//! One function per action key.

use deckui::{
	Glyph, Tile, Tone,
	fmt::{clock, duration, file_label, size},
	tile,
};

/// A key whose recorder is not there, which is a state, not an error.
fn unavailable_key(glyph: Glyph, hero: &str) -> String {
	tile(&Tile {
		glyph,
		slashed: true,
		tag: "OFF",
		hero,
		caption: "replay is off",
		faint: true,
		..Default::default()
	})
}

#[derive(Default, Clone, Copy)]
pub struct ReplayKey<'a> {
	pub on: bool,
	pub seconds: f64,
	pub fill: f64,
	/// The recorder is being started.
	pub starting: bool,
	/// Up to two lines of recorder detail for the "on" key.
	pub lines: &'a [String],
	/// A recording is running inside the replay.
	pub recording: bool,
	/// Why the replay is not running, when it failed or died: replaces the plain OFF key.
	pub error: Option<&'a str>,
}

pub fn replay_key(k: &ReplayKey) -> String {
	let length = if k.seconds > 0.0 {
		duration(k.seconds)
	} else {
		"--".to_owned()
	};
	let base = Tile {
		glyph: Glyph::Replay,
		hero: &length,
		..Default::default()
	};
	if k.starting {
		return tile(&Tile {
			tone: Tone::Busy,
			tag: "WAIT",
			caption: "starting",
			..base
		});
	}
	if let (false, Some(reason)) = (k.on, k.error) {
		return tile(&Tile {
			slashed: true,
			tone: Tone::Hot,
			tag: "ERROR",
			// The reason is the reading, over two lines.
			hero: &reason.replacen(' ', "\n", 1),
			caption: "press to retry",
			..base
		});
	}
	if !k.on {
		return tile(&Tile {
			slashed: true,
			tag: "OFF",
			caption: "press to start",
			..base
		});
	}
	// One number: how long the buffer is. The bar shows it filling.
	tile(&Tile {
		tone: if k.recording { Tone::Hot } else { Tone::On },
		tag: if k.recording { "REC" } else { "ON" },
		caption: "buffer",
		details: k.lines,
		bar: (k.fill < 0.999).then_some(k.fill),
		..base
	})
}

#[derive(Default, Clone, Copy)]
pub struct SaveKey<'a> {
	pub length_label: &'a str,
	pub ready: bool,
	pub flash: &'a str,
	pub pending: bool,
}

pub fn save_key(k: &SaveKey) -> String {
	let base = Tile {
		glyph: Glyph::Save,
		hero: k.length_label,
		..Default::default()
	};
	if k.pending {
		return tile(&Tile {
			tone: Tone::Busy,
			tag: "WAIT",
			caption: "writing clip",
			..base
		});
	}
	if !k.flash.is_empty() {
		let time = file_label(k.flash).last().cloned().unwrap_or_default();
		return tile(&Tile {
			tone: Tone::On,
			tag: "DONE",
			caption: &time,
			..base
		});
	}
	if !k.ready {
		return unavailable_key(Glyph::Save, k.length_label);
	}
	tile(&Tile {
		tone: Tone::Ready,
		tag: "READY",
		caption: "save replay",
		..base
	})
}

#[derive(Default, Clone, Copy)]
pub struct RecordKey {
	pub active: bool,
	pub elapsed: f64,
	pub byte_count: u64,
	pub unavailable: bool,
}

pub fn record_key(k: &RecordKey) -> String {
	if k.unavailable {
		return unavailable_key(Glyph::RecordRing, "--:--");
	}
	if !k.active {
		return tile(&Tile {
			glyph: Glyph::RecordRing,
			tag: "OFF",
			hero: "--:--",
			caption: "during replay",
			faint: true,
			..Default::default()
		});
	}
	let caption = if k.byte_count > 0 {
		size(k.byte_count)
	} else {
		"starting…".to_owned()
	};
	tile(&Tile {
		glyph: Glyph::Record,
		tone: Tone::Hot,
		tag: "REC",
		hero: &clock(k.elapsed),
		caption: &caption,
		..Default::default()
	})
}

#[derive(Default, Clone, Copy)]
pub struct SectionKey<'a> {
	pub marked: bool,
	pub elapsed: f64,
	pub length_label: &'a str,
	pub ready: bool,
	pub flash: &'a str,
	pub pending: bool,
	pub capped: bool,
}

pub fn section_key(k: &SectionKey) -> String {
	if k.pending || !k.flash.is_empty() {
		return save_key(&SaveKey {
			length_label: k.length_label,
			ready: true,
			flash: k.flash,
			pending: k.pending,
		});
	}
	if !k.ready {
		return unavailable_key(Glyph::Section, "--:--");
	}
	if !k.marked {
		return tile(&Tile {
			glyph: Glyph::Section,
			tone: Tone::Ready,
			tag: "READY",
			hero: "--:--",
			caption: "press to mark",
			faint: true,
			..Default::default()
		});
	}
	tile(&Tile {
		glyph: Glyph::Section,
		tone: Tone::Hot,
		tag: "MARK",
		hero: &clock(k.elapsed),
		caption: if k.capped {
			"buffer limit"
		} else {
			"press to save"
		},
		..Default::default()
	})
}
