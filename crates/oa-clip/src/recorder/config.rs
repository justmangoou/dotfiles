//! User settings from `~/.config/oaclip/config.json`.

use std::{
	path::PathBuf,
	sync::{LazyLock, Mutex as StdMutex},
};

use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
	/// Capture target as listed by `gpu-screen-recorder --list-capture-options`
	/// (e.g. `DP-3`). Empty = the largest monitor.
	pub monitor: String,
	pub fps: u32,
	/// Replay buffer length in seconds.
	pub buffer_secs: u32,
	/// Audio tracks; `|` mixes several sources into one track. The default mixes desktop audio
	/// and the default microphone into a single track so any player hears both.
	pub audio: Vec<String>,
	pub container: String,
	/// Optional `-k` codec (h264, hevc, av1...). Empty = recorder's choice.
	pub codec: String,
	/// `-q` quality: medium, high, very_high, ultra or a number. Empty = the recorder's own
	/// default (very high). `high` keeps the replay buffer noticeably smaller.
	pub quality: String,
	/// A fixed video bitrate in kbit/s, used in place of `quality`, so the buffer's size is
	/// known in advance: kbit/s x seconds / 8000 = MB. 0 = keep the quality steady and let
	/// the size follow what is on screen.
	pub bitrate_kbps: u32,
	/// Where the replay buffer is kept: `ram`, or `disk` to spare memory at the cost of
	/// writing to the drive all the time. Empty = the recorder's own default (RAM).
	pub storage: String,
	/// Replay saves go here.
	pub dir: String,
	/// Recordings made inside the replay go here.
	pub record_dir: String,
	/// Start the replay buffer as soon as the plugin loads.
	pub autostart: bool,
}

impl Default for Config {
	fn default() -> Self {
		Self {
			monitor: String::new(),
			fps: 60,
			buffer_secs: 60,
			audio: vec!["default_output|default_input".into()],
			container: "mp4".into(),
			codec: String::new(),
			quality: "high".into(),
			bitrate_kbps: 0,
			storage: String::new(),
			dir: String::new(),
			record_dir: String::new(),
			autostart: false,
		}
	}
}

pub(super) fn home() -> PathBuf {
	std::env::var_os("HOME")
		.map(PathBuf::from)
		.unwrap_or_default()
}

fn load_config_file() -> Config {
	// OACLIP_CONFIG lets the self-test use scratch folders instead of yours.
	let path = std::env::var_os("OACLIP_CONFIG")
		.map(PathBuf::from)
		.unwrap_or_else(|| home().join(".config/oaclip/config.json"));
	std::fs::read_to_string(path)
		.ok()
		.and_then(|raw| serde_json::from_str(&raw).ok())
		.unwrap_or_default()
}

static CONFIG: LazyLock<StdMutex<Config>> = LazyLock::new(|| StdMutex::new(load_config_file()));

pub fn config() -> Config {
	CONFIG.lock().unwrap().clone()
}

/// Cheap reads for code that runs every second, without cloning the whole config.
pub fn buffer_secs() -> u32 {
	CONFIG.lock().unwrap().buffer_secs
}

pub fn fps() -> u32 {
	CONFIG.lock().unwrap().fps
}

pub fn save_dir() -> PathBuf {
	CONFIG.lock().unwrap().save_dir()
}

pub fn recordings_dir() -> PathBuf {
	CONFIG.lock().unwrap().recordings_dir()
}

pub(super) fn reload_config() -> Config {
	let fresh = load_config_file();
	*CONFIG.lock().unwrap() = fresh.clone();
	fresh
}

impl Config {
	pub fn save_dir(&self) -> PathBuf {
		pick_dir(&self.dir, "Videos/Clips")
	}
	pub fn recordings_dir(&self) -> PathBuf {
		pick_dir(&self.record_dir, "Videos/Recordings")
	}
}

fn pick_dir(configured: &str, fallback: &str) -> PathBuf {
	if configured.is_empty() {
		home().join(fallback)
	} else {
		PathBuf::from(configured)
	}
}
