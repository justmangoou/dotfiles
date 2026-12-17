use std::{
	collections::HashMap,
	sync::{LazyLock, Mutex},
	time::Duration,
};

use deckui::{Glyph, Tile, Tone, data_uri, fmt, tile};
use enigo::Button;
use openaction::{
	Action, ActionUuid, Instance, OpenActionResult, async_trait, get_instance, register_action,
};
use serde::{Deserialize, Serialize};

mod clicker;
mod keyboard;

#[tokio::main]
async fn main() -> OpenActionResult<()> {
	#[cfg(debug_assertions)]
	if let [_, flag, dir] = &std::env::args().collect::<Vec<_>>()[..]
		&& flag == "--dump-render"
	{
		if let Err(error) = dump_render(dir) {
			eprintln!("{error}");
		}
		return Ok(());
	}

	register_action(AutoMouseClickAction).await;
	register_action(KeySpamAction).await;

	// Let go of a held button if OpenDeck stops the plugin mid-hold.
	tokio::spawn(async {
		if let Ok(mut term) =
			tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
		{
			term.recv().await;
			clicker::stop();
			tokio::time::sleep(Duration::from_millis(100)).await;
			std::process::exit(0);
		}
	});

	let result = openaction::run(std::env::args().collect()).await;
	// Same when the socket just closes.
	clicker::stop();
	tokio::time::sleep(Duration::from_millis(100)).await;
	result
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub enum ClickType {
	#[default]
	Single,
	Double,
	Hold,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Clicks {
	pub click_type: ClickType,
	pub button: Button,
	pub interval: u64,
}

impl Default for Clicks {
	fn default() -> Self {
		Self {
			click_type: ClickType::default(),
			button: Button::default(),
			interval: 100,
		}
	}
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub enum KeyMode {
	/// Press and release over and over.
	#[default]
	Repeat,
	/// Keep the keys down.
	Hold,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct KeyMacro {
	/// Names of the keys pressed together, such as `q e r` or `ctrl+c`.
	pub keys: String,
	pub mode: KeyMode,
	pub interval: u64,
}

impl Default for KeyMacro {
	fn default() -> Self {
		Self {
			keys: String::new(),
			mode: KeyMode::default(),
			interval: 100,
		}
	}
}

/// What a key is set to run.
#[derive(Clone)]
pub enum Job {
	Mouse(Clicks),
	Keys(KeyMacro),
}

// ---------------------------------------------------------------- drawing

/// How fast it clicks: `100/s`, `2.5/s`, or `3s` for a slow one.
fn rate_label(interval_ms: u64) -> String {
	let per_second = 1000.0 / interval_ms.max(1) as f64;
	if per_second >= 10.0 {
		format!("{per_second:.0}/s")
	} else if per_second >= 1.0 {
		format!("{per_second:.1}/s")
	} else {
		format!("{}s", interval_ms as f64 / 1000.0)
	}
}

/// The key: `run` is (clicks, seconds) while this key is the one clicking.
fn face(run: Option<(u64, f64)>, failed: bool, settings: &Clicks) -> String {
	let button = format!("{:?}", settings.button).to_lowercase();
	let kind = format!("{:?}", settings.click_type).to_lowercase();
	let hold = matches!(settings.click_type, ClickType::Hold);
	let (tone, tag, hero, caption) = match run {
		Some((_, seconds)) if hold => (
			Tone::On,
			"HOLD",
			fmt::clock(seconds),
			format!("holding {button}"),
		),
		Some((clicks, _)) => (
			Tone::On,
			"ON",
			fmt::count(clicks),
			format!("clicks · {}", rate_label(settings.interval)),
		),
		None if failed => (
			Tone::Hot,
			"ERROR",
			"no\ninput".to_owned(),
			"press to retry".to_owned(),
		),
		None if hold => (Tone::Off, "OFF", "hold".to_owned(), button),
		None => (
			Tone::Off,
			"OFF",
			rate_label(settings.interval),
			format!("{button} {kind}"),
		),
	};
	tile(&Tile {
		glyph: Glyph::Cursor,
		tone,
		tag,
		hero: &hero,
		caption: &caption,
		..Default::default()
	})
}

/// The keyboard macro's key, like [`face`].
fn keys_face(run: Option<(u64, f64)>, failed: bool, settings: &KeyMacro) -> String {
	let draw = |tone, tag, hero: &str, caption: &str| {
		tile(&Tile {
			glyph: Glyph::Keys,
			tone,
			tag,
			hero,
			caption,
			..Default::default()
		})
	};
	let keys = match keyboard::parse(&settings.keys) {
		Ok(keys) => keys,
		Err(word) => return draw(Tone::Hot, "ERROR", "bad\nkey", &word),
	};
	if keys.is_empty() {
		return draw(Tone::Off, "OFF", "keys", "none set yet");
	}
	let names: Vec<&str> = keys.iter().map(|(name, _)| *name).collect();
	let mut label = names.join(" ").to_uppercase();
	if label.chars().count() > 9 {
		label = format!("{} keys", names.len());
	}
	let hold = matches!(settings.mode, KeyMode::Hold);

	match run {
		Some((_, seconds)) if hold => draw(Tone::On, "HOLD", &fmt::clock(seconds), &label),
		Some((presses, _)) => draw(
			Tone::On,
			"ON",
			&fmt::count(presses),
			&format!("{label} · {}", rate_label(settings.interval)),
		),
		None if failed => draw(Tone::Hot, "ERROR", "no\ninput", "press to retry"),
		None => {
			let how = if hold {
				"hold".to_owned()
			} else {
				rate_label(settings.interval)
			};
			draw(Tone::Off, "OFF", &label, &how)
		}
	}
}

fn view_image(id: &str, job: &Job) -> String {
	let (run, failed) = (clicker::progress(id), clicker::failed(id));
	data_uri(&match job {
		Job::Mouse(clicks) => face(run, failed, clicks),
		Job::Keys(keys) => keys_face(run, failed, keys),
	})
}

/// Write the key in each state to `dir`, to look at without a Stream Deck.
#[cfg(debug_assertions)]
fn dump_render(dir: &str) -> std::io::Result<()> {
	let single = Clicks::default();
	let hold = Clicks {
		click_type: ClickType::Hold,
		..Clicks::default()
	};
	let spam = KeyMacro {
		keys: "q e r".to_owned(),
		..KeyMacro::default()
	};
	let held = KeyMacro {
		keys: "shift w".to_owned(),
		mode: KeyMode::Hold,
		..KeyMacro::default()
	};
	std::fs::create_dir_all(dir)?;
	for (name, svg) in [
		("default_keys", keys_face(None, false, &KeyMacro::default())),
		("key_keys_off", keys_face(None, false, &spam)),
		("key_keys_on", keys_face(Some((245, 3.0)), false, &spam)),
		("key_keys_hold_off", keys_face(None, false, &held)),
		("key_keys_holding", keys_face(Some((0, 12.0)), false, &held)),
		("default_mouse", face(None, false, &single)),
		("key_mouse_on", face(Some((1234, 12.0)), false, &single)),
		("key_mouse_error", face(None, true, &single)),
		("key_mouse_hold_off", face(None, false, &hold)),
		("key_mouse_holding", face(Some((0, 83.0)), false, &hold)),
	] {
		std::fs::write(format!("{dir}/{name}.svg"), svg)?;
	}
	Ok(())
}

static LAST: LazyLock<Mutex<HashMap<String, String>>> =
	LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each visible key's current settings, so any key can be redrawn on its own.
static SETTINGS: LazyLock<Mutex<HashMap<String, Job>>> =
	LazyLock::new(|| Mutex::new(HashMap::new()));

fn remember(id: &str, job: Job) {
	SETTINGS.lock().unwrap().insert(id.to_owned(), job);
}

/// Draw the key, skipping the send when nothing changed.
async fn paint(instance: &Instance) {
	let Some(job) = SETTINGS.lock().unwrap().get(&instance.instance_id).cloned() else {
		return;
	};
	let uri = view_image(&instance.instance_id, &job);
	let changed =
		LAST.lock()
			.unwrap()
			.insert(instance.instance_id.clone(), uri.clone())
			.as_ref() != Some(&uri);
	if changed {
		instance.set_image(Some(uri), None).await.ok();
		// The image carries the text; clear any title OpenDeck would draw over it.
		instance.set_title(Some(String::new()), None).await.ok();
	}
}

/// Redraw a key that is clicking once a second until it stops.
fn spawn_ticker(id: String, generation: u64) {
	tokio::spawn(async move {
		let mut tick = tokio::time::interval(Duration::from_secs(1));
		loop {
			tick.tick().await;
			let Some(instance) = get_instance(id.clone()).await else {
				return;
			};
			paint(&instance).await;
			if !clicker::is_current(generation) {
				return;
			}
		}
	});
}

// ----------------------------------------------------------------- actions

async fn show(instance: &Instance, job: Job) -> OpenActionResult<()> {
	if matches!(job, Job::Keys(_)) {
		tokio::spawn(keyboard::prepare());
	}
	LAST.lock().unwrap().remove(&instance.instance_id);
	remember(&instance.instance_id, job);
	paint(instance).await;
	Ok(())
}

async fn hide(instance: &Instance) -> OpenActionResult<()> {
	// A key nobody can see must not keep going (a profile switch, say).
	if clicker::progress(&instance.instance_id).is_some() {
		clicker::stop();
	}
	LAST.lock().unwrap().remove(&instance.instance_id);
	SETTINGS.lock().unwrap().remove(&instance.instance_id);
	Ok(())
}

async fn changed(instance: &Instance, job: Job) -> OpenActionResult<()> {
	remember(&instance.instance_id, job);
	paint(instance).await;
	Ok(())
}

/// Pressing the running key stops it; pressing another starts that one instead.
async fn toggle(instance: &Instance, job: Job) -> OpenActionResult<()> {
	let id = instance.instance_id.clone();
	remember(&id, job.clone());
	let stopped = clicker::stop();
	// With no keys set, or a name that is no key, there is nothing to start.
	let runnable = match &job {
		Job::Mouse(_) => true,
		Job::Keys(keys) => keyboard::parse(&keys.keys).is_ok_and(|keys| !keys.is_empty()),
	};
	if stopped.as_deref() != Some(id.as_str()) {
		if runnable {
			let generation = clicker::start(id.clone(), &job);
			spawn_ticker(id.clone(), generation);
		} else {
			instance.show_alert().await?;
		}
	}
	if let Some(previous) = stopped.filter(|p| *p != id)
		&& let Some(other) = get_instance(previous).await
	{
		paint(&other).await;
	}
	paint(instance).await;
	Ok(())
}

macro_rules! macro_action {
	($action:ident, $uuid:literal, $settings:ty, $job:path) => {
		pub struct $action;

		#[async_trait]
		impl Action for $action {
			const UUID: ActionUuid = $uuid;
			type Settings = $settings;

			async fn will_appear(&self, i: &Instance, s: &$settings) -> OpenActionResult<()> {
				show(i, $job(s.clone())).await
			}

			async fn will_disappear(&self, i: &Instance, _: &$settings) -> OpenActionResult<()> {
				hide(i).await
			}

			async fn did_receive_settings(
				&self,
				i: &Instance,
				s: &$settings,
			) -> OpenActionResult<()> {
				changed(i, $job(s.clone())).await
			}

			async fn key_up(&self, i: &Instance, s: &$settings) -> OpenActionResult<()> {
				toggle(i, $job(s.clone())).await
			}
		}
	};
}

macro_action!(
	AutoMouseClickAction,
	"com.github.justmangoou.oamacro.mouse",
	Clicks,
	Job::Mouse
);
macro_action!(
	KeySpamAction,
	"com.github.justmangoou.oamacro.keys",
	KeyMacro,
	Job::Keys
);

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn default_key_image_matches_the_renderer() {
		assert_eq!(
			include_str!("../assets/keys/mouse.svg"),
			face(None, false, &Clicks::default()),
			"copy default_mouse.svg from --dump-render into assets/keys"
		);
	}

	#[test]
	fn default_keys_image_matches_the_renderer() {
		assert_eq!(
			include_str!("../assets/keys/keys.svg"),
			keys_face(None, false, &KeyMacro::default()),
			"copy default_keys.svg from --dump-render into assets/keys"
		);
	}

	#[test]
	fn the_background_says_the_state() {
		let clicks = Clicks::default();
		for (run, failed, tone) in [
			(None, false, Tone::Off),
			(Some((5, 1.0)), false, Tone::On),
			(None, true, Tone::Hot),
		] {
			assert!(face(run, failed, &clicks).contains(tone.background()));
		}
	}
}
