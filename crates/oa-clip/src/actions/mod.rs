//! The four actions. Behaviour (press, dial turn, touch tap) is ported from
//! NyleGarcia's gpu-screen-recorder-opendeck `plugin.py` (MIT); see `README.md`.

use std::{
	collections::HashMap,
	future::Future,
	path::PathBuf,
	sync::{LazyLock, Mutex},
	time::{Duration, Instant, SystemTime},
};

use openaction::{
	Action, Instance, OpenActionResult, async_trait, get_instance, visible_instances,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::process::Command;

use crate::{
	recorder::{self, SavedFile},
	render::{self, Browse, ReplayKey, ReplayStrip, SaveKey, SectionKey},
};

const FLASH: Duration = Duration::from_secs(4);
const BROWSE: Duration = Duration::from_secs(6);
const SAVES_TTL: Duration = Duration::from_secs(2);
/// What a Save dial steps through (0, the whole buffer, is always last).
const DIAL_LENGTHS: [u32; 16] = [
	5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 300, 600, 900, 1200, 1800, 3600,
];
/// Seconds one detent of the Save Section dial moves the mark.
const SECTION_STEP: u32 = 3;
const DEFAULT_SAVE_SECONDS: u32 = 30;
/// How long after a key appears its image is sent again.
const REPAINT_AFTER: Duration = Duration::from_millis(800);

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Cfg {
	/// Save Replay: seconds to save, 0 = the whole buffer.
	pub seconds: Option<u32>,
	/// Save Replay: clear the buffer after saving.
	pub restart: Option<bool>,
}

impl Cfg {
	fn seconds(&self) -> u32 {
		self.seconds.unwrap_or(DEFAULT_SAVE_SECONDS)
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
	Replay,
	Save,
	Section,
	Record,
}

const KINDS: [(Kind, &str); 4] = [
	(Kind::Replay, ReplayAction::UUID),
	(Kind::Save, SaveAction::UUID),
	(Kind::Section, SectionAction::UUID),
	(Kind::Record, RecordAction::UUID),
];

#[derive(Clone)]
struct Ui {
	kind: Kind,
	cfg: Cfg,
	encoder: bool,
	flash: Option<(String, Instant)>,
	pending: bool,
	/// (replay generation, when the mark was dropped)
	mark: Option<(u64, Instant)>,
	/// (index into recent saves, until)
	browse: Option<(usize, Instant)>,
}

static UI: LazyLock<Mutex<HashMap<String, Ui>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static DRAWN: LazyLock<Mutex<HashMap<(String, bool), String>>> =
	LazyLock::new(|| Mutex::new(HashMap::new()));
type SavesCache = (Option<Instant>, PathBuf, Vec<SavedFile>);
static SAVES: LazyLock<Mutex<SavesCache>> =
	LazyLock::new(|| Mutex::new((None, PathBuf::new(), Vec::new())));

fn with_ui<R>(id: &str, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
	UI.lock().unwrap().get_mut(id).map(f)
}

fn forget(id: &str) {
	let mut drawn = DRAWN.lock().unwrap();
	drawn.remove(&(id.to_owned(), false));
	drawn.remove(&(id.to_owned(), true));
}

// ------------------------------------------------------------- formatting

fn length_label(seconds: u32) -> String {
	if seconds == 0 {
		"ALL".to_owned()
	} else {
		render::duration(seconds as f64)
	}
}

fn ago(time: SystemTime) -> f64 {
	SystemTime::now()
		.duration_since(time)
		.map_or(0.0, |d| d.as_secs_f64())
}

fn saves() -> Vec<SavedFile> {
	let dir = recorder::save_dir();
	let mut cache = SAVES.lock().unwrap();
	if cache.1 != dir || cache.0.is_none_or(|at| at.elapsed() >= SAVES_TTL) {
		*cache = (
			Some(Instant::now()),
			dir.clone(),
			recorder::recent_files(&dir, 20),
		);
	}
	cache.2.clone()
}

fn dial_lengths(buffer: u32) -> Vec<u32> {
	let mut steps: Vec<u32> = DIAL_LENGTHS
		.iter()
		.copied()
		.filter(|s| buffer == 0 || *s < buffer)
		.collect();
	steps.push(0);
	steps
}

#[derive(Clone)]
struct SectionInfo {
	elapsed: f64,
	seconds: u32,
	label: String,
	/// Share of the buffer the section covers, and how much of the buffer exists yet.
	span: f64,
	available: f64,
	capped: bool,
}

/// How much of the buffer exists yet, 0 to 1 (a buffer still filling is only partly there).
fn available(snap: &recorder::ReplaySnap) -> f64 {
	if snap.seconds > 0 {
		(snap.age / snap.seconds as f64).min(1.0)
	} else {
		1.0
	}
}

/// What a press on a marked Section would save, or None when there is no (valid) mark.
fn section_info(ui: &mut Ui, snap: Option<&recorder::ReplaySnap>) -> Option<SectionInfo> {
	let (generation, at) = ui.mark?;
	let Some(snap) = snap.filter(|s| s.generation == generation) else {
		ui.mark = None;
		return None;
	};
	let elapsed = at.elapsed().as_secs_f64();
	let buffer = snap.seconds as f64;
	let held = if buffer > 0.0 {
		buffer.min(snap.age)
	} else {
		snap.age
	};
	let capped = elapsed >= held;
	let wanted = elapsed.min(held).ceil() as u32;
	// Rounded up: the point of a mark is the moment it was dropped, never cut it off.
	let seconds = if capped || (snap.seconds > 0 && wanted >= snap.seconds) {
		0
	} else {
		wanted.max(1)
	};
	Some(SectionInfo {
		elapsed,
		seconds,
		label: length_label(seconds),
		span: if buffer > 0.0 {
			(elapsed / buffer).min(1.0)
		} else {
			0.0
		},
		available: available(snap),
		capped,
	})
}

mod input;
mod view;

pub use view::{refresh_all, spawn_ticker};

use input::{press, rotate, tap};
use view::{browse_view, render_instance};

async fn appear(instance: &Instance, kind: Kind, cfg: &Cfg) {
	forget(&instance.instance_id);
	UI.lock().unwrap().insert(
		instance.instance_id.clone(),
		Ui {
			kind,
			cfg: cfg.clone(),
			encoder: instance.controller == "Encoder",
			flash: None,
			pending: false,
			mark: None,
			browse: None,
		},
	);
	// The image carries the text; clear any title OpenDeck would draw over it.
	instance.set_title(Some(String::new()), None).await.ok();
	render_instance(instance).await;
	repaint_later(instance.instance_id.clone());
}

/// OpenDeck's editor can miss an image sent the moment a key is added, and unchanged
/// images are never re-sent, so send it once more.
fn repaint_later(id: String) {
	tokio::spawn(async move {
		tokio::time::sleep(REPAINT_AFTER).await;
		if let Some(instance) = get_instance(id).await {
			forget(&instance.instance_id);
			render_instance(&instance).await;
		}
	});
}

async fn disappear(instance: &Instance) {
	forget(&instance.instance_id);
	UI.lock().unwrap().remove(&instance.instance_id);
}

async fn settings_changed(instance: &Instance, cfg: &Cfg) {
	with_ui(&instance.instance_id, |ui| ui.cfg = cfg.clone());
	forget(&instance.instance_id);
	render_instance(instance).await;
}

macro_rules! action {
	($name:ident, $uuid:literal, $kind:expr) => {
		pub struct $name;

		#[async_trait]
		impl Action for $name {
			const UUID: &'static str = $uuid;
			type Settings = Cfg;

			async fn will_appear(&self, instance: &Instance, cfg: &Cfg) -> OpenActionResult<()> {
				appear(instance, $kind, cfg).await;
				Ok(())
			}

			async fn will_disappear(&self, instance: &Instance, _: &Cfg) -> OpenActionResult<()> {
				disappear(instance).await;
				Ok(())
			}

			async fn did_receive_settings(
				&self,
				instance: &Instance,
				cfg: &Cfg,
			) -> OpenActionResult<()> {
				settings_changed(instance, cfg).await;
				Ok(())
			}

			async fn key_up(&self, instance: &Instance, _: &Cfg) -> OpenActionResult<()> {
				press(instance, $kind).await
			}

			async fn dial_up(&self, instance: &Instance, _: &Cfg) -> OpenActionResult<()> {
				press(instance, $kind).await
			}

			async fn dial_rotate(
				&self,
				instance: &Instance,
				_: &Cfg,
				ticks: i16,
				_pressed: bool,
			) -> OpenActionResult<()> {
				rotate(instance, $kind, ticks).await
			}

			async fn touch_tap(
				&self,
				instance: &Instance,
				_: &Cfg,
				_: (u16, u16),
				_: bool,
			) -> OpenActionResult<()> {
				tap(instance, $kind).await
			}
		}
	};
}

action!(ReplayAction, "justmangoou.oaclip.replay", Kind::Replay);
action!(SaveAction, "justmangoou.oaclip.save", Kind::Save);
action!(SectionAction, "justmangoou.oaclip.section", Kind::Section);
action!(RecordAction, "justmangoou.oaclip.record", Kind::Record);
