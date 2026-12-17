//! Owns the `gpu-screen-recorder` processes and talks to the replay recorder over its IPC socket.
//!
//! Verified against gsr 6.2.2: `save-replay` (any number of seconds),
//! `toggle-replay-recording` (needs `-ro`), and that
//! `toggle-pause` is refused while recording inside a replay.

mod config;
mod files;
mod selftest;

pub use config::{Config, buffer_secs, config, save_dir};
use config::{fps, recordings_dir};
pub use files::{SavedFile, open_file, recent_files};
pub use selftest::selftest;

use config::reload_config;

use std::{
	path::{Path, PathBuf},
	process::Stdio,
	sync::{
		LazyLock, Mutex as StdMutex,
		atomic::{AtomicU32, Ordering},
	},
	time::{Duration, Instant, SystemTime},
};

use serde_json::{Value, json};
use tokio::{
	io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
	net::UnixStream,
	process::Command,
	time::{sleep, timeout},
};
const IPC_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Core {
	replay_pid: Option<u32>,
	replay_started: Option<Instant>,
	/// Bumped on every replay start, so a mark made against an old buffer is dropped.
	generation: u64,
	replay_buffer: u32,
	monitor: String,
	rec_started: Option<Instant>,
	rec_since: Option<SystemTime>,
	/// The file the recording is writing to, once it has shown up.
	rec_file: Option<PathBuf>,
	/// A replay start is in progress.
	starting: bool,
	/// Why the replay is not running, when it should be: shown on the key.
	failure: Option<String>,
	/// The replay was stopped on purpose, so its exit is not a failure.
	stop_requested: bool,
}

static CORE: LazyLock<StdMutex<Core>> = LazyLock::new(|| StdMutex::new(Core::default()));
static REQUEST_ID: AtomicU32 = AtomicU32::new(0);

fn socket_path() -> PathBuf {
	if let Some(path) = std::env::var_os("OACLIP_SOCKET") {
		return path.into();
	}
	std::env::var_os("XDG_RUNTIME_DIR")
		.map(PathBuf::from)
		.unwrap_or_else(|| "/tmp".into())
		.join("oaclip.sock")
}

// ------------------------------------------------------------- read state

pub struct ReplaySnap {
	pub seconds: u32,
	pub age: f64,
	pub fill: f64,
	pub generation: u64,
	pub monitor: String,
	pub fps: u32,
}

pub fn replay() -> Option<ReplaySnap> {
	let core = CORE.lock().unwrap();
	core.replay_pid?;
	let started = core.replay_started?;
	let age = started.elapsed().as_secs_f64();
	let seconds = core.replay_buffer;
	Some(ReplaySnap {
		seconds,
		age,
		fill: if seconds > 0 {
			(age / seconds as f64).min(1.0)
		} else {
			1.0
		},
		generation: core.generation,
		monitor: core.monitor.clone(),
		fps: fps(),
	})
}

/// Resident memory of the running replay recorder.
pub fn rss_bytes() -> u64 {
	let pid = CORE.lock().unwrap().replay_pid;
	pid.map_or(0, |pid| rss_kb(pid) * 1024)
}

pub struct RecordSnap {
	pub elapsed: f64,
	pub bytes: u64,
}

pub fn recording() -> Option<RecordSnap> {
	let (elapsed, since, known) = {
		let core = CORE.lock().unwrap();
		(
			core.rec_started?.elapsed().as_secs_f64(),
			core.rec_since?,
			core.rec_file.clone(),
		)
	};
	// The recorder does not say which file it opened; the newest one since the toggle is it.
	let path = known.or_else(|| {
		let found = recent_files(&recordings_dir(), 1)
			.into_iter()
			.find(|f| f.mtime >= since - Duration::from_secs(2))?
			.path;
		CORE.lock().unwrap().rec_file = Some(found.clone());
		Some(found)
	});
	let bytes = path
		.and_then(|p| std::fs::metadata(p).ok())
		.map_or(0, |meta| meta.len());
	Some(RecordSnap { elapsed, bytes })
}

/// A short reason the replay is down, if it failed to start or died on its own.
pub fn failure() -> Option<String> {
	CORE.lock().unwrap().failure.clone()
}

fn short_reason(error: &str) -> &'static str {
	if error.contains("no capture target") {
		"no display"
	} else if error.contains("failed to start") {
		"not installed"
	} else if error.contains("exited") {
		"recorder quit"
	} else {
		"start failed"
	}
}

pub fn is_active() -> bool {
	let core = CORE.lock().unwrap();
	core.replay_pid.is_some()
}

fn rss_kb(pid: u32) -> u64 {
	std::fs::read_to_string(format!("/proc/{pid}/status"))
		.ok()
		.and_then(|s| {
			s.lines()
				.find(|l| l.starts_with("VmRSS:"))
				.and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
		})
		.unwrap_or(0)
}

// --------------------------------------------------------------- control

/// The monitor with the most pixels, from `--list-capture-options` lines like `DP-3|2560x1440`.
async fn largest_monitor() -> Option<String> {
	let out = Command::new("gpu-screen-recorder")
		.arg("--list-capture-options")
		.output()
		.await
		.ok()?;
	String::from_utf8_lossy(&out.stdout)
		.lines()
		.filter_map(|line| {
			let (name, size) = line.split_once('|')?;
			let (w, h) = size.split_once('x')?;
			Some((
				name.to_owned(),
				w.parse::<u64>().ok()? * h.parse::<u64>().ok()?,
			))
		})
		.max_by_key(|(_, area)| *area)
		.map(|(name, _)| name)
}

async fn resolve_monitor(cfg: &Config) -> Result<String, String> {
	if !cfg.monitor.is_empty() {
		return Ok(cfg.monitor.clone());
	}
	largest_monitor()
		.await
		.ok_or_else(|| "no capture target found (is gpu-screen-recorder installed?)".to_owned())
}

/// True while a replay start is in progress.
pub fn starting() -> bool {
	CORE.lock().unwrap().starting
}

pub async fn start_replay() -> Result<(), String> {
	// Autostart and a key press must not both spawn a recorder.
	if std::mem::replace(&mut CORE.lock().unwrap().starting, true) {
		return Ok(());
	}
	let result = launch_replay().await;
	let mut core = CORE.lock().unwrap();
	core.starting = false;
	core.failure = match &result {
		Ok(()) => None,
		Err(error) => Some(short_reason(error).to_owned()),
	};
	result
}

async fn launch_replay() -> Result<(), String> {
	if CORE.lock().unwrap().replay_pid.is_some() {
		return Ok(());
	}
	let cfg = reload_config();
	let monitor = resolve_monitor(&cfg).await?;
	let (save_dir, rec_dir) = (cfg.save_dir(), cfg.recordings_dir());
	for dir in [&save_dir, &rec_dir] {
		tokio::fs::create_dir_all(dir)
			.await
			.map_err(|e| e.to_string())?;
	}

	let sock = socket_path();
	let _ = tokio::fs::remove_file(&sock).await;

	let mut cmd = Command::new("gpu-screen-recorder");
	cmd.args(["-w", &monitor])
		.args(["-f", &cfg.fps.to_string()])
		.args(["-c", &cfg.container])
		.args(["-r", &cfg.buffer_secs.to_string()])
		.args(["-o", &save_dir.to_string_lossy()])
		.args(["-ro", &rec_dir.to_string_lossy()])
		.args(["-ipc", &sock.to_string_lossy()]);
	if !cfg.codec.is_empty() {
		cmd.args(["-k", &cfg.codec]);
	}
	if cfg.bitrate_kbps > 0 {
		// In constant bitrate mode `-q` is the bitrate.
		cmd.args(["-bm", "cbr", "-q", &cfg.bitrate_kbps.to_string()]);
	} else if !cfg.quality.is_empty() {
		cmd.args(["-q", &cfg.quality]);
	}
	for source in &cfg.audio {
		cmd.args(["-a", source]);
	}
	if !cfg.storage.is_empty() {
		cmd.args(["-replay-storage", &cfg.storage]);
	}
	let child = spawn(cmd)?;
	{
		let mut core = CORE.lock().unwrap();
		core.replay_pid = child.id();
		core.replay_started = Some(Instant::now());
		core.replay_buffer = cfg.buffer_secs;
		core.monitor = monitor;
		core.generation += 1;
		core.stop_requested = false;
		core.rec_started = None;
		core.rec_since = None;
		core.rec_file = None;
	}
	watch(child);

	// Wait for the recorder to open its socket so an immediate save does not race it.
	for _ in 0..50 {
		if CORE.lock().unwrap().replay_pid.is_none() {
			return Err("gpu-screen-recorder exited right after starting".into());
		}
		if sock.exists() {
			break;
		}
		sleep(Duration::from_millis(100)).await;
	}
	Ok(())
}

/// Stop the recorder and give it a moment to finish its files, for plugin exit.
pub async fn shutdown() {
	stop_replay();
	for _ in 0..30 {
		if !is_active() {
			break;
		}
		sleep(Duration::from_millis(100)).await;
	}
}

pub fn stop_replay() {
	let mut core = CORE.lock().unwrap();
	core.stop_requested = true;
	core.failure = None;
	signal_int(core.replay_pid);
}

fn spawn(mut cmd: Command) -> Result<tokio::process::Child, String> {
	cmd.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null());
	// If the plugin dies without stopping it, the recorder gets SIGINT (its clean stop)
	// instead of running on as an orphan. The signal follows the spawning thread, which
	// is a runtime worker that lives as long as the plugin.
	// SAFETY: prctl is async-signal-safe and touches no memory of the parent.
	unsafe {
		cmd.pre_exec(|| {
			libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT);
			Ok(())
		});
	}
	cmd.spawn()
		.map_err(|e| format!("failed to start gpu-screen-recorder: {e}"))
}

fn watch(mut child: tokio::process::Child) {
	tokio::spawn(async move {
		let status = child.wait().await;
		log::info!("gpu-screen-recorder exited: {status:?}");
		{
			let mut core = CORE.lock().unwrap();
			if !core.stop_requested {
				core.failure = Some("recorder quit".to_owned());
			}
			core.replay_pid = None;
			core.replay_started = None;
			core.rec_started = None;
			core.rec_since = None;
			core.rec_file = None;
		}
		crate::actions::refresh_all().await;
	});
}

fn signal_int(pid: Option<u32>) {
	if let Some(pid) = pid {
		// SIGINT is the recorder's clean shutdown (it finalises any open file).
		unsafe {
			libc::kill(pid as i32, libc::SIGINT);
		}
	}
}

async fn ipc(name: &str, data: Option<Value>) -> Result<Value, String> {
	let mut request = json!({ "id": REQUEST_ID.fetch_add(1, Ordering::Relaxed) + 1, "name": name });
	if let Some(data) = data {
		request["data"] = data;
	}

	let exchange = async {
		let mut stream = UnixStream::connect(socket_path())
			.await
			.map_err(|e| format!("cannot reach the recorder: {e}"))?;
		stream
			.write_all(format!("{request}\n").as_bytes())
			.await
			.map_err(|e| e.to_string())?;
		let mut line = String::new();
		BufReader::new(stream)
			.read_line(&mut line)
			.await
			.map_err(|e| e.to_string())?;
		serde_json::from_str::<Value>(&line).map_err(|e| format!("bad reply: {e}"))
	};

	let reply = timeout(IPC_TIMEOUT, exchange)
		.await
		.map_err(|_| "the recorder did not answer in time".to_owned())??;

	if reply.get("result").and_then(Value::as_str) == Some("ok") {
		Ok(reply.get("data").cloned().unwrap_or(Value::Null))
	} else {
		Err(reply
			.get("data")
			.and_then(Value::as_str)
			.unwrap_or("the recorder refused")
			.to_owned())
	}
}

/// Save the last `seconds` of the buffer (0 = the whole buffer). Returns the saved file path.
pub async fn save(seconds: u32, restart: Option<bool>) -> Result<String, String> {
	if replay().is_none() {
		return Err("replay is not running".into());
	}
	let mut data = serde_json::Map::new();
	if seconds > 0 {
		data.insert("seconds".into(), json!(seconds));
	}
	if let Some(restart) = restart {
		data.insert("restart-replay".into(), json!(restart));
	}
	let reply = ipc(
		"save-replay",
		(!data.is_empty()).then_some(Value::Object(data)),
	)
	.await?;
	if restart == Some(true) {
		// The buffer is empty again: restart the fill bar and drop older marks.
		let mut core = CORE.lock().unwrap();
		core.replay_started = Some(Instant::now());
		core.generation += 1;
	}
	Ok(reply.as_str().unwrap_or_default().to_owned())
}

/// Start or stop a recording inside the running replay. Returns whether one is now running.
pub async fn toggle_recording() -> Result<bool, String> {
	if replay().is_none() {
		return Err("replay is not running".into());
	}
	let was_recording = CORE.lock().unwrap().rec_started.is_some();
	if !was_recording {
		tokio::fs::create_dir_all(config().recordings_dir())
			.await
			.map_err(|e| e.to_string())?;
	}
	ipc("toggle-replay-recording", None).await?;
	let mut core = CORE.lock().unwrap();
	if was_recording {
		core.rec_started = None;
		core.rec_since = None;
	} else {
		core.rec_started = Some(Instant::now());
		core.rec_since = Some(SystemTime::now());
		core.rec_file = None;
	}
	Ok(!was_recording)
}
