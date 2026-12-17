//! Every key and strip state, for looking at the design (`--dump-render DIR`).

use super::{keys::*, strips::*};

/// Every key and strip state, as `(file name, svg)`.
pub fn dump_all() -> Vec<(&'static str, String)> {
	let rep = |on, seconds, fill| ReplayKey {
		on,
		seconds,
		fill,
		..Default::default()
	};
	let save = |label: &'static str, ready, flash: &'static str, pending| SaveKey {
		length_label: label,
		ready,
		flash,
		pending,
	};
	let rec = |active, elapsed, bytes| RecordKey {
		active,
		elapsed,
		byte_count: bytes,
		..Default::default()
	};
	let sec = |marked, elapsed, capped| SectionKey {
		marked,
		elapsed,
		length_label: "1m12",
		ready: true,
		capped,
		..Default::default()
	};
	let flash = "/home/u/Videos/Clips/Replay_2026-12-15_23-02-38.mp4";
	let browse = Browse {
		path: flash,
		age: 125.0,
		byte_count: 17_223_948,
		index: 2,
		count: 9,
	};

	vec![
		("key_replay_off", replay_key(&rep(false, 60.0, 0.0))),
		("key_replay_filling", replay_key(&rep(true, 60.0, 0.4))),
		("key_replay_full", replay_key(&rep(true, 60.0, 1.0))),
		("key_save_ready", save_key(&save("30s", true, "", false))),
		("key_save_pending", save_key(&save("30s", true, "", true))),
		("key_save_flash", save_key(&save("30s", true, flash, false))),
		(
			"key_save_unavailable",
			save_key(&save("30s", false, "", false)),
		),
		("key_record_off", record_key(&rec(false, 0.0, 0))),
		(
			"key_record_active",
			record_key(&rec(true, 83.0, 24_883_652)),
		),
		(
			"key_replay_details",
			replay_key(&ReplayKey {
				lines: &["DP-3 · 60 fps".into(), "524MB RAM".into()],
				..rep(true, 60.0, 1.0)
			}),
		),
		(
			"key_replay_starting",
			replay_key(&ReplayKey {
				starting: true,
				..rep(false, 600.0, 0.0)
			}),
		),
		(
			"key_replay_recording",
			replay_key(&ReplayKey {
				recording: true,
				lines: &["rec 01:23".into(), "1.3GB RAM".into()],
				..rep(true, 600.0, 1.0)
			}),
		),
		("default_replay", replay_key(&rep(false, 0.0, 0.0))),
		("default_save", save_key(&save("30s", false, "", false))),
		("default_section", section_key(&sec(false, 0.0, false))),
		("default_record", record_key(&rec(false, 0.0, 0))),
		(
			"key_replay_error",
			replay_key(&ReplayKey {
				error: Some("no display"),
				..rep(false, 600.0, 0.0)
			}),
		),
		(
			"strip_replay_error",
			replay_strip(&ReplayStrip {
				key: ReplayKey {
					error: Some("no display"),
					..rep(false, 600.0, 0.0)
				},
				ram: "1.3GB",
				last_save: None,
				browse: None,
			}),
		),
		("key_section_unmarked", section_key(&sec(false, 0.0, false))),
		("key_section_marked", section_key(&sec(true, 72.0, false))),
		("key_section_capped", section_key(&sec(true, 72.0, true))),
		(
			"strip_replay_on",
			replay_strip(&ReplayStrip {
				key: rep(true, 60.0, 0.4),
				ram: "1.3GB",
				last_save: Some(125.0),
				browse: None,
			}),
		),
		(
			"strip_replay_off",
			replay_strip(&ReplayStrip {
				key: rep(false, 60.0, 0.0),
				ram: "1.3GB",
				last_save: None,
				browse: None,
			}),
		),
		(
			"strip_replay_browse",
			replay_strip(&ReplayStrip {
				key: rep(true, 60.0, 1.0),
				ram: "1.3GB",
				last_save: None,
				browse: Some(browse),
			}),
		),
		(
			"strip_save_ready",
			save_strip(&save("30s", true, "", false), 0.5),
		),
		(
			"strip_save_pending",
			save_strip(&save("30s", true, "", true), 1.0),
		),
		(
			"strip_save_flash",
			save_strip(&save("30s", true, flash, false), 1.0),
		),
		(
			"strip_section_unmarked",
			section_strip(&sec(false, 0.0, false), 0.0, 0.7),
		),
		(
			"strip_section_marked",
			section_strip(&sec(true, 21.0, false), 0.12, 0.7),
		),
		(
			"strip_section_capped",
			section_strip(&sec(true, 420.0, true), 0.7, 0.7),
		),
		(
			"strip_record_active",
			record_strip(&rec(true, 83.0, 24_883_652)),
		),
		("strip_record_off", record_strip(&rec(false, 0.0, 0))),
	]
}
