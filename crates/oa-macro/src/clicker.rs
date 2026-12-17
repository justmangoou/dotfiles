//! The one running macro, mouse or keys: start, stop, and what it has done so far.

use std::sync::Arc;
use std::{
	sync::{
		LazyLock, Mutex as StdMutex,
		atomic::{AtomicU64, Ordering},
	},
	time::{Duration, Instant},
};

use enigo::{Button, Direction, Enigo, Mouse, Settings};
use openaction::InstanceId;
use tokio::{
	sync::{Mutex, watch},
	time::{MissedTickBehavior, interval, sleep},
};

use crate::{ClickType, Clicks, Job, KeyMacro, KeyMode, keyboard};

/// The input connection, made on first use. `None` while the display server refuses it.
static ENIGO: LazyLock<Mutex<Option<Enigo>>> = LazyLock::new(Mutex::default);

/// The instance whose last run could not send input; its key shows it.
static FAILED: LazyLock<StdMutex<Option<InstanceId>>> = LazyLock::new(StdMutex::default);

pub fn failed(id: &str) -> bool {
	FAILED.lock().unwrap().as_deref() == Some(id)
}

/// Send one button event, connecting if needed. False if input cannot be sent.
async fn send(button: Button, direction: Direction) -> bool {
	let mut guard = ENIGO.lock().await;
	if guard.is_none() {
		let settings = Settings {
			linux_delay: 0,
			..Default::default()
		};
		*guard = Enigo::new(&settings).ok();
	}
	let sent = guard
		.as_mut()
		.is_some_and(|enigo| enigo.button(button, direction).is_ok());
	if !sent {
		// Drop the connection so the next press makes a fresh one.
		*guard = None;
	}
	sent
}

struct Run {
	id: InstanceId,
	generation: u64,
	stop: watch::Sender<bool>,
	count: Arc<AtomicU64>,
	since: Instant,
}

static RUN: LazyLock<StdMutex<Option<Run>>> = LazyLock::new(|| StdMutex::new(None));
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// (clicks so far, seconds running) if this instance is the one clicking.
pub fn progress(id: &str) -> Option<(u64, f64)> {
	let run = RUN.lock().unwrap();
	let run = run.as_ref().filter(|r| r.id == id)?;
	Some((
		run.count.load(Ordering::Relaxed),
		run.since.elapsed().as_secs_f64(),
	))
}

/// True while `generation` is still the run in charge.
pub fn is_current(generation: u64) -> bool {
	RUN.lock()
		.unwrap()
		.as_ref()
		.is_some_and(|r| r.generation == generation)
}

/// Stop whatever is running. Returns its instance, if any.
pub fn stop() -> Option<InstanceId> {
	let run = RUN.lock().unwrap().take()?;
	let _ = run.stop.send(true);
	Some(run.id)
}

/// Start `job` for `id`; returns the run's generation.
pub fn start(id: InstanceId, job: &Job) -> u64 {
	*FAILED.lock().unwrap() = None;
	let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
	let (stop, signal) = watch::channel(false);
	let count = Arc::new(AtomicU64::new(0));
	let loop_count = count.clone();
	*RUN.lock().unwrap() = Some(Run {
		id,
		generation,
		stop,
		count,
		since: Instant::now(),
	});
	match job.clone() {
		Job::Mouse(clicks) => tokio::spawn(click_loop(generation, clicks, loop_count, signal)),
		Job::Keys(keys) => tokio::spawn(key_loop(generation, keys, loop_count, signal)),
	};
	generation
}

/// How long repeated keys stay down: long enough for a game reading once a frame.
fn press_length(interval_ms: u64) -> Duration {
	Duration::from_millis((interval_ms / 2).clamp(1, 30))
}

/// Held by the key macro that owns the keyboard, so that one being stopped releases
/// its keys before the next presses any of the same ones.
static KEYS_IN_USE: Mutex<()> = Mutex::const_new(());

async fn key_loop(
	generation: u64,
	settings: KeyMacro,
	count: Arc<AtomicU64>,
	mut stop: watch::Receiver<bool>,
) {
	let _turn = KEYS_IN_USE.lock().await;
	let keys: Vec<_> = keyboard::parse(&settings.keys)
		.unwrap_or_default()
		.into_iter()
		.map(|(_, code)| code)
		.collect();

	if matches!(settings.mode, KeyMode::Hold) {
		if !keyboard::send(&keys, true).await {
			abandon(generation);
			return;
		}
		let _ = stop.changed().await;
		keyboard::send(&keys, false).await;
		return;
	}

	let mut tick = interval(Duration::from_millis(settings.interval.max(2)));
	tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
	loop {
		tokio::select! {
			biased;
			_ = stop.changed() => break,
			_ = tick.tick() => {}
		}
		if !keyboard::send(&keys, true).await {
			abandon(generation);
			break;
		}
		sleep(press_length(settings.interval)).await;
		// Always released, even if stopped while down.
		keyboard::send(&keys, false).await;
		count.fetch_add(1, Ordering::Relaxed);
	}
}

/// One click, or two for a double click. Returns how many were sent.
async fn click(button: Button, kind: &ClickType) -> u64 {
	if !send(button, Direction::Click).await {
		return 0;
	}
	if !matches!(kind, ClickType::Double) {
		return 1;
	}
	sleep(Duration::from_millis(50)).await;
	1 + u64::from(send(button, Direction::Click).await)
}

/// Give up on the current run if it is still `generation`; the key then shows the error.
fn abandon(generation: u64) {
	let mut run = RUN.lock().unwrap();
	if run.as_ref().is_some_and(|r| r.generation == generation) {
		*FAILED.lock().unwrap() = run.take().map(|r| r.id);
	}
}

async fn click_loop(
	generation: u64,
	settings: Clicks,
	count: Arc<AtomicU64>,
	mut stop: watch::Receiver<bool>,
) {
	if matches!(settings.click_type, ClickType::Hold) {
		if !send(settings.button, Direction::Press).await {
			abandon(generation);
			return;
		}
		let _ = stop.changed().await;
		send(settings.button, Direction::Release).await;
		return;
	}
	let mut tick = interval(Duration::from_millis(settings.interval.max(1)));
	tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
	loop {
		tokio::select! {
			biased;
			_ = stop.changed() => break,
			_ = tick.tick() => {}
		}
		let clicks = click(settings.button, &settings.click_type).await;
		if clicks == 0 {
			abandon(generation);
			break;
		}
		count.fetch_add(clicks, Ordering::Relaxed);
	}
}
