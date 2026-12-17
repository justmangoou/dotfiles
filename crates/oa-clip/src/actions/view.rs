//! Drawing: turn the current state into key and strip images.

use super::*;

pub(super) async fn paint(instance: &Instance, key: String, strip: Option<String>) {
	let id = instance.instance_id.clone();

	let key_uri = render::data_uri(&key);
	let key_changed = DRAWN
		.lock()
		.unwrap()
		.insert((id.clone(), false), key_uri.clone())
		.as_ref()
		!= Some(&key_uri);
	if key_changed {
		instance.set_image(Some(key_uri), None).await.ok();
	}

	if let Some(strip) = strip {
		let uri = render::data_uri(&strip);
		let changed = DRAWN
			.lock()
			.unwrap()
			.insert((id, true), uri.clone())
			.as_ref() != Some(&uri);
		if changed {
			instance.set_feedback(&json!({ "canvas": uri })).await.ok();
		}
	}
}

/// Render one instance. Returns true while something time-limited is still showing.
pub(super) async fn render_instance(instance: &Instance) -> bool {
	let id = instance.instance_id.clone();
	let replay = recorder::replay();

	// Expire time-limited state, then work from a copy so no lock is held across awaits.
	let (ui, section, transient) = {
		let mut map = UI.lock().unwrap();
		let Some(ui) = map.get_mut(&id) else {
			return false;
		};
		let now = Instant::now();
		if ui.flash.as_ref().is_some_and(|(_, until)| now >= *until) {
			ui.flash = None;
		}
		if ui.browse.as_ref().is_some_and(|(_, until)| now >= *until) {
			ui.browse = None;
		}
		let section = section_info(ui, replay.as_ref());
		let transient =
			ui.flash.is_some() || ui.browse.is_some() || ui.pending || ui.mark.is_some();
		(ui.clone(), section, transient)
	};

	let flash = ui
		.flash
		.as_ref()
		.map(|(p, _)| p.clone())
		.unwrap_or_default();
	let encoder = ui.encoder;

	let (key, strip) = match ui.kind {
		Kind::Replay => {
			let starting = recorder::starting();
			let on = replay.is_some() && !starting;
			let recording = recorder::recording();
			let lines = replay
				.as_ref()
				.map(|s| replay_lines(s, recording.as_ref()))
				.unwrap_or_default();
			let failure = recorder::failure();
			let rk = || match &replay {
				Some(s) => ReplayKey {
					on,
					seconds: s.seconds as f64,
					fill: s.fill,
					starting,
					lines: &lines,
					recording: recording.is_some(),
					error: None,
				},
				None => ReplayKey {
					on,
					seconds: recorder::buffer_secs() as f64,
					starting,
					error: failure.as_deref(),
					..Default::default()
				},
			};
			let last_save = saves().first().map(|f| ago(f.mtime));
			let browsing = browse_view(&ui);
			let strip = encoder.then(|| {
				let ram = render::size(recorder::rss_bytes());
				let browse = browsing.as_ref().map(|b| Browse {
					path: &b.0,
					age: b.1,
					byte_count: b.2,
					index: b.3,
					count: b.4,
				});
				render::replay_strip(&ReplayStrip {
					key: rk(),
					ram: &ram,
					last_save: if on { last_save } else { None },
					browse,
				})
			});
			(render::replay_key(&rk()), strip)
		}
		Kind::Save => {
			let seconds = ui.cfg.seconds();
			let label = length_label(seconds);
			let k = SaveKey {
				length_label: &label,
				ready: replay.is_some(),
				flash: &flash,
				pending: ui.pending,
			};
			let fraction = match &replay {
				Some(s) if seconds > 0 && s.seconds > 0 => {
					(seconds as f64 / s.seconds as f64).min(1.0)
				}
				_ => 1.0,
			};
			(
				render::save_key(&k),
				encoder.then(|| render::save_strip(&k, fraction)),
			)
		}
		Kind::Section => {
			let section = section.as_ref();
			let k = SectionKey {
				marked: section.is_some(),
				elapsed: section.map_or(0.0, |s| s.elapsed),
				length_label: section.map_or("", |s| s.label.as_str()),
				ready: replay.is_some(),
				flash: &flash,
				pending: ui.pending,
				capped: section.is_some_and(|s| s.capped),
			};
			let span = section.map_or(0.0, |s| s.span);
			let available = section
				.map(|s| s.available)
				.or_else(|| replay.as_ref().map(available))
				.unwrap_or(0.0);
			(
				render::section_key(&k),
				encoder.then(|| render::section_strip(&k, span, available)),
			)
		}
		Kind::Record => {
			let rec = recorder::recording();
			let k = render::RecordKey {
				active: rec.is_some(),
				elapsed: rec.as_ref().map_or(0.0, |r| r.elapsed),
				byte_count: rec.as_ref().map_or(0, |r| r.bytes),
				unavailable: replay.is_none() && rec.is_none(),
			};
			(
				render::record_key(&k),
				encoder.then(|| render::record_strip(&k)),
			)
		}
	};

	paint(instance, key, strip).await;
	transient
}

/// (path, age, bytes, index, count) of the save a dial is turned to.
pub(super) fn browse_view(ui: &Ui) -> Option<(String, f64, u64, usize, usize)> {
	let (index, _) = ui.browse?;
	let saves = saves();
	if saves.is_empty() {
		return None;
	}
	let index = index.min(saves.len() - 1);
	let file = &saves[index];
	Some((
		file.path.to_string_lossy().into_owned(),
		ago(file.mtime),
		file.bytes,
		index,
		saves.len(),
	))
}

/// The two small lines under the number on the Replay key while the buffer is on.
fn replay_lines(s: &recorder::ReplaySnap, recording: Option<&recorder::RecordSnap>) -> Vec<String> {
	let first = match recording {
		Some(r) => format!("recording {}", render::clock(r.elapsed)),
		None => format!("{} · {} fps", s.monitor, s.fps),
	};
	vec![
		first,
		format!("{} RAM", render::size(recorder::rss_bytes())),
	]
}

/// Repaint every instance. Returns true while anything time-limited is showing.
pub async fn refresh_all() -> bool {
	let mut transient = false;
	for (_, uuid) in KINDS {
		for instance in visible_instances(uuid).await {
			transient |= render_instance(&instance).await;
		}
	}
	transient
}

/// Once a second while anything is running or showing a flash, so clocks tick and flashes expire.
pub fn spawn_ticker() {
	tokio::spawn(async {
		let mut transient = false;
		let mut tick = tokio::time::interval(Duration::from_secs(1));
		tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
		loop {
			tick.tick().await;
			if transient || recorder::is_active() {
				transient = refresh_all().await;
			}
		}
	});
}
