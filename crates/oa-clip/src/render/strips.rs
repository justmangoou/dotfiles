//! Touch-strip segments for the dial actions.

use deckui::{
	Glyph, Strip, Tone,
	fmt::{clock, duration, file_label, size},
	strip,
};

use super::keys::*;

fn saved_time(path: &str) -> String {
	match file_label(path).last() {
		Some(last) if !last.is_empty() => last.clone(),
		_ => "saved".to_owned(),
	}
}

/// (path, age seconds, size bytes, index, count) of the save a dial is turned to.
pub struct Browse<'a> {
	pub path: &'a str,
	pub age: f64,
	pub byte_count: u64,
	pub index: usize,
	pub count: usize,
}

pub struct ReplayStrip<'a> {
	pub key: ReplayKey<'a>,
	/// Recorder memory, e.g. "1.3GB".
	pub ram: &'a str,
	pub last_save: Option<f64>,
	pub browse: Option<Browse<'a>>,
}

pub fn replay_strip(s: &ReplayStrip) -> String {
	let k = &s.key;
	if let Some(b) = &s.browse {
		let mut label = file_label(b.path);
		label.push(String::new());
		let aside = if b.byte_count > 0 {
			size(b.byte_count)
		} else {
			String::new()
		};
		return strip(&Strip {
			glyph: Glyph::Save,
			tone: Tone::Ready,
			title: if label[0].is_empty() {
				"Save"
			} else {
				&label[0]
			},
			tag: &format!("{}/{}", b.index + 1, b.count),
			hero: &label[1],
			aside: &aside,
			footer: &format!("{} ago · tap to open", duration(b.age)),
			..Default::default()
		});
	}
	let length = if k.seconds > 0.0 {
		duration(k.seconds)
	} else {
		String::new()
	};
	let base = Strip {
		glyph: Glyph::Replay,
		title: "Replay",
		hero: &length,
		..Default::default()
	};
	if k.starting {
		return strip(&Strip {
			tone: Tone::Busy,
			tag: "WAIT",
			footer: "starting",
			..base
		});
	}
	if let (false, Some(reason)) = (k.on, k.error) {
		return strip(&Strip {
			tone: Tone::Hot,
			tag: "ERROR",
			hero: reason,
			footer: "press to retry",
			slashed: true,
			..base
		});
	}
	if !k.on {
		return strip(&Strip {
			tag: "OFF",
			aside: if k.seconds > 0.0 { "buffer" } else { "" },
			footer: "press to start",
			slashed: true,
			..base
		});
	}
	let since = match s.last_save {
		Some(ago) => format!("saved {} ago", duration(ago)),
		None => "no saves yet".to_owned(),
	};
	strip(&Strip {
		tone: if k.recording { Tone::Hot } else { Tone::On },
		tag: if k.recording { "REC" } else { "ON" },
		aside: &format!("{} RAM", s.ram),
		bar: (k.fill < 0.999).then_some(k.fill),
		footer: &since,
		..base
	})
}

pub fn save_strip(k: &SaveKey, fraction: f64) -> String {
	let base = Strip {
		glyph: Glyph::Save,
		title: "Save",
		hero: k.length_label,
		..Default::default()
	};
	if k.pending {
		return strip(&Strip {
			tone: Tone::Busy,
			tag: "WAIT",
			footer: "writing clip",
			..base
		});
	}
	if !k.flash.is_empty() {
		return strip(&Strip {
			tone: Tone::On,
			tag: "DONE",
			hero: &saved_time(k.flash),
			footer: "saved",
			..base
		});
	}
	if !k.ready {
		return strip(&Strip {
			tag: "OFF",
			slashed: true,
			footer: "replay is off",
			..base
		});
	}
	strip(&Strip {
		tone: Tone::Ready,
		tag: "READY",
		bar: Some(fraction),
		footer: "turn · press to save",
		..base
	})
}

pub fn section_strip(k: &SectionKey, span: f64, available: f64) -> String {
	if k.pending || !k.flash.is_empty() {
		return save_strip(
			&SaveKey {
				length_label: k.length_label,
				ready: true,
				flash: k.flash,
				pending: k.pending,
			},
			1.0,
		);
	}
	let base = Strip {
		glyph: Glyph::Section,
		title: "Section",
		hero: "--:--",
		..Default::default()
	};
	if !k.ready {
		return strip(&Strip {
			tag: "OFF",
			slashed: true,
			footer: "replay is off",
			..base
		});
	}
	// The timeline fills from the right (now) as the dial reaches back.
	if !k.marked {
		return strip(&Strip {
			tone: Tone::Ready,
			tag: "READY",
			timeline: Some((0.0, available)),
			..base
		});
	}
	strip(&Strip {
		tone: Tone::Hot,
		tag: "MARK",
		hero: &clock(k.elapsed),
		aside: if k.capped { "limit" } else { "" },
		timeline: Some((span, available)),
		..base
	})
}

pub fn record_strip(k: &RecordKey) -> String {
	let base = Strip {
		glyph: Glyph::RecordRing,
		title: "Record",
		hero: "--:--",
		..Default::default()
	};
	if k.unavailable {
		return strip(&Strip {
			tag: "OFF",
			footer: "replay is off",
			slashed: true,
			..base
		});
	}
	if !k.active {
		return strip(&Strip {
			tag: "OFF",
			footer: "press to start",
			..base
		});
	}
	let written = if k.byte_count > 0 {
		size(k.byte_count)
	} else {
		"starting…".to_owned()
	};
	strip(&Strip {
		glyph: Glyph::Record,
		tone: Tone::Hot,
		tag: "REC",
		hero: &clock(k.elapsed),
		aside: &written,
		footer: "press to stop",
		..base
	})
}
