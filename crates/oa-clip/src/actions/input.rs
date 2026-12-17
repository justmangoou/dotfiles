//! Presses, dial turns and touch taps.

use super::*;

pub(super) async fn notify(summary: &str, body: &str) {
	let _ = Command::new("notify-send")
		.args(["-a", "Clip", "-i", "video-x-generic", summary, body])
		.spawn();
}

/// Run slow work off the event loop and show its outcome on the key when it ends.
pub(super) fn run_job(
	instance: &Instance,
	work: impl Future<Output = Result<String, String>> + Send + 'static,
) {
	let id = instance.instance_id.clone();
	if with_ui(&id, |ui| std::mem::replace(&mut ui.pending, true)).unwrap_or(true) {
		return; // one job per key at a time
	}
	forget(&id);

	tokio::spawn(async move {
		let result = work.await;
		let Some(instance) = get_instance(id.clone()).await else {
			return;
		};
		with_ui(&id, |ui| ui.pending = false);
		forget(&id);
		match result {
			Ok(path) => {
				if !path.is_empty() {
					let name = path.rsplit('/').next().unwrap_or("file").to_owned();
					notify("Saved", &name).await;
					with_ui(&id, |ui| ui.flash = Some((path, Instant::now() + FLASH)));
				}
				instance.show_ok().await.ok();
			}
			Err(error) => {
				log::warn!("action failed: {error}");
				notify("Clip action failed", &error).await;
				instance.show_alert().await.ok();
			}
		}
		render_instance(&instance).await;
	});
}

pub(super) async fn press(instance: &Instance, kind: Kind) -> OpenActionResult<()> {
	let id = instance.instance_id.clone();
	let cfg = with_ui(&id, |ui| ui.cfg.clone()).unwrap_or_default();
	let replay_on = recorder::replay().is_some();

	match kind {
		Kind::Replay => {
			if replay_on {
				recorder::stop_replay();
			} else if !recorder::starting() {
				// Starting takes seconds; do it off the event loop so other keys stay live.
				let id = id.clone();
				tokio::spawn(async move {
					if let Err(error) = recorder::start_replay().await {
						log::error!("replay start failed: {error}");
						notify("Replay failed to start", &error).await;
						if let Some(instance) = get_instance(id).await {
							instance.show_alert().await.ok();
						}
					}
					refresh_all().await;
				});
				// Let it mark itself as starting, so this repaint shows it.
				tokio::task::yield_now().await;
			}
		}
		Kind::Save => {
			if !replay_on {
				return instance.show_alert().await;
			}
			let (seconds, restart) = (cfg.seconds(), cfg.restart);
			run_job(
				instance,
				async move { recorder::save(seconds, restart).await },
			);
		}
		Kind::Section => {
			let snap = recorder::replay();
			let Some(snap) = snap else {
				return instance.show_alert().await;
			};
			let started = with_ui(&id, |ui| {
				if ui.pending {
					return None;
				}
				match section_info(ui, Some(&snap)) {
					None => {
						ui.mark = Some((snap.generation, Instant::now()));
						Some(None)
					}
					Some(info) => {
						ui.mark = None;
						Some(Some(info.seconds))
					}
				}
			})
			.flatten();
			if let Some(Some(seconds)) = started {
				run_job(instance, async move { recorder::save(seconds, None).await });
			}
			forget(&id);
		}
		Kind::Record => {
			if !replay_on {
				return instance.show_alert().await;
			}
			run_job(instance, async {
				recorder::toggle_recording().await.map(|_| String::new())
			});
		}
	}
	render_instance(instance).await;
	Ok(())
}

pub(super) async fn rotate(instance: &Instance, kind: Kind, ticks: i16) -> OpenActionResult<()> {
	if ticks == 0 {
		return Ok(());
	}
	let id = instance.instance_id.clone();
	let snap = recorder::replay();

	match kind {
		Kind::Save => {
			let buffer = snap.as_ref().map_or(recorder::buffer_secs(), |s| s.seconds);
			let choices = dial_lengths(buffer);
			let cfg = with_ui(&id, |ui| ui.cfg.clone()).unwrap_or_default();
			// A length longer than this buffer reads as the whole of it.
			let index = choices
				.iter()
				.position(|c| *c == cfg.seconds())
				.unwrap_or(choices.len() - 1);
			let index = (index as i32 + ticks as i32).clamp(0, choices.len() as i32 - 1) as usize;
			let next = Cfg {
				seconds: Some(choices[index]),
				..cfg
			};
			with_ui(&id, |ui| ui.cfg = next.clone());
			instance.set_settings(&next).await.ok();
		}
		Kind::Section => {
			let Some(snap) = snap else { return Ok(()) };
			with_ui(&id, |ui| {
				if ui.pending {
					return;
				}
				// Left moves the mark further back; with no mark, drops one in the past.
				let now = Instant::now();
				let base = ui
					.mark
					.filter(|(g, _)| *g == snap.generation)
					.map_or(now, |(_, at)| at);
				let delta = Duration::from_secs(ticks.unsigned_abs() as u64 * SECTION_STEP as u64);
				let start = if ticks < 0 {
					base.checked_sub(delta).unwrap_or(base)
				} else {
					base + delta
				};
				let held = if snap.seconds > 0 {
					(snap.seconds as f64).min(snap.age)
				} else {
					snap.age
				};
				let earliest = now
					.checked_sub(Duration::from_secs_f64(held))
					.unwrap_or(now);
				let start = start.max(earliest);
				ui.mark = if start >= now {
					None
				} else {
					Some((snap.generation, start))
				};
			});
		}
		Kind::Replay => {
			let saves = saves();
			if saves.is_empty() {
				return Ok(());
			}
			with_ui(&id, |ui| {
				let (mut index, active) = match ui.browse {
					Some((i, until)) if Instant::now() < until => (i as i32, true),
					_ => (-1, false),
				};
				if !active && ticks < 0 {
					return;
				}
				index += ticks as i32;
				if index < 0 {
					ui.browse = None;
				} else {
					ui.browse = Some((
						index.min(saves.len() as i32 - 1) as usize,
						Instant::now() + BROWSE,
					));
				}
			});
		}
		// gpu-screen-recorder 6.2.2 refuses to pause inside a replay, so the Record dial only presses.
		_ => return Ok(()),
	}
	forget(&id);
	render_instance(instance).await;
	Ok(())
}

pub(super) async fn tap(instance: &Instance, kind: Kind) -> OpenActionResult<()> {
	let id = instance.instance_id.clone();
	match kind {
		Kind::Replay => {
			let ui = with_ui(&id, |ui| ui.clone());
			let browsing = ui.as_ref().and_then(browse_view);
			match browsing {
				None => {
					if saves().is_empty() {
						instance.show_alert().await?;
					} else {
						with_ui(&id, |ui| ui.browse = Some((0, Instant::now() + BROWSE)));
					}
				}
				Some((path, ..)) => {
					with_ui(&id, |ui| ui.browse = None);
					recorder::open_file(&PathBuf::from(path));
				}
			}
			forget(&id);
			render_instance(instance).await;
			Ok(())
		}
		Kind::Section if with_ui(&id, |ui| ui.mark.is_some()).unwrap_or(false) => {
			with_ui(&id, |ui| ui.mark = None);
			forget(&id);
			render_instance(instance).await;
			Ok(())
		}
		_ => press(instance, kind).await,
	}
}
