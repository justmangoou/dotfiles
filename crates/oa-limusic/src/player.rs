//! Limusic over MPRIS: what it is playing, commands to it, and repainting what shows it.

use std::{
	collections::HashMap,
	sync::{LazyLock, Mutex},
	time::{Duration, Instant},
};

use deckui::{Glyph, data_uri};
use futures_util::StreamExt;
use openaction::{Action, Instance, OpenActionResult, get_instance, visible_instances};
use serde_json::{Map, Value};
use tokio::sync::{Notify, OnceCell};
use zbus::{
	Connection,
	fdo::{DBusProxy, PropertiesProxy},
	names::InterfaceName,
	zvariant::OwnedValue,
};

use crate::{
	actions::{NextAction, NowPlayingAction, PreviousAction},
	art,
	face::{self, Dial, Link},
};

const BUS_NAME: &str = "org.mpris.MediaPlayer2.limusic";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_INTERFACE: InterfaceName<'static> =
	InterfaceName::from_static_str_unchecked("org.mpris.MediaPlayer2.Player");

/// The position is not signalled, so it is read this often while playing.
const POLL_PLAYING: Duration = Duration::from_millis(500);
/// Everything else is signalled; this only covers a missed signal.
const POLL_IDLE: Duration = Duration::from_secs(10);
/// A title longer than the strip advances one column this often.
const SCROLL: Duration = Duration::from_millis(250);
/// The most often a dial is redrawn. OpenDeck draws every frame through its web view,
/// so a spun knob would otherwise queue frames faster than they reach the deck.
const MIN_FRAME: Duration = Duration::from_millis(100);
/// How long a volume set here outranks a reading that may predate it.
const VOLUME_HOLD: Duration = Duration::from_millis(500);
const VOLUME_DEBOUNCE: Duration = Duration::from_millis(100);
/// How long the volume stays up after the dial was last used.
const VOLUME_SHOWN: Duration = Duration::from_secs(1);
/// Where unmuting goes when the level before the mute is not known.
const UNMUTE_LEVEL: u32 = 50;

/// Limusic moves its reported position only every 2 to 3 s; this is how far the time is
/// counted on from the last move before it is taken to have stalled.
const COUNT_ON: Duration = Duration::from_secs(4);
/// A report this far behind the count is a seek back, not just an old report.
const SEEK_BACK: f64 = 1.0;

/// The song's position, counted here so that it moves every second.
#[derive(Clone, Copy, Debug)]
struct Clock {
	/// What the player last reported, in microseconds.
	reported: i64,
	/// The position in seconds at `since`; counting goes on from there while `running`.
	base: f64,
	since: Instant,
	/// When the report last moved.
	moved: Instant,
	running: bool,
}

impl Default for Clock {
	fn default() -> Self {
		let now = Instant::now();
		Self {
			reported: 0,
			base: 0.0,
			since: now,
			moved: now,
			running: false,
		}
	}
}

impl Clock {
	/// Seconds into the song at `now`.
	fn position(&self, now: Instant) -> f64 {
		if !self.running {
			return self.base;
		}
		let until = now.min(self.moved + COUNT_ON);
		self.base + until.saturating_duration_since(self.since).as_secs_f64()
	}

	/// Take in a reading. A report is never ahead of the song, only behind it, so one
	/// ahead of the count is believed, and one a little behind is not.
	fn read(&mut self, reported: i64, playing: bool, new_song: bool, now: Instant) {
		let counted = self.position(now);
		let moved = reported != self.reported;
		let seconds = reported as f64 / 1e6;
		self.base = if new_song {
			// An unmoved report still belongs to the song before.
			if moved { seconds } else { 0.0 }
		} else if moved && (seconds > counted || counted - seconds > SEEK_BACK) {
			seconds
		} else {
			counted
		};
		self.since = now;
		if moved || new_song || (playing && !self.running) {
			self.moved = now;
		}
		self.reported = reported;
		self.running = playing;
	}
}

/// MPRIS has no mute, so muting is level 0 with the old level kept to go back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Volume {
	/// What the player is set to, 0 to 100.
	level: u32,
	/// The level before a mute from the dial.
	held: Option<u32>,
}

impl Volume {
	fn muted(self) -> bool {
		self.level == 0
	}

	/// The level the strip shows: while muted, the one unmuting returns to.
	fn shown(self) -> u32 {
		if self.muted() {
			self.held.unwrap_or(0)
		} else {
			self.level
		}
	}

	fn toggle_mute(&mut self) {
		if self.muted() {
			self.level = self.held.take().unwrap_or(UNMUTE_LEVEL);
		} else {
			self.held = Some(self.level);
			self.level = 0;
		}
	}

	/// Turn by `delta`, from the old level if muted. False if nothing changes.
	fn turn(&mut self, delta: i32) -> bool {
		let level = (self.shown() as i32 + delta).clamp(0, 100) as u32;
		if level == self.level {
			return false;
		}
		*self = Volume { level, held: None };
		true
	}

	/// The player reports `level`.
	fn read(&mut self, level: u32) {
		if level > 0 {
			self.held = None;
		}
		self.level = level;
	}
}

/// What one reading of the player says.
#[derive(Debug, Default, PartialEq)]
struct Reading {
	playing: bool,
	/// 0.0 to 1.0.
	volume: f64,
	/// Both empty with no track.
	title: String,
	artist: String,
	art_url: Option<String>,
	/// Microseconds.
	position: i64,
	length: i64,
}

fn text(value: Option<&OwnedValue>) -> Option<String> {
	value.and_then(|v| v.downcast_ref::<&str>().ok().map(str::to_owned))
}

fn number(value: Option<&OwnedValue>) -> i64 {
	value
		.and_then(|v| {
			v.downcast_ref::<i64>()
				.ok()
				.or_else(|| v.downcast_ref::<u64>().ok().map(|n| n as i64))
		})
		.unwrap_or(0)
}

fn read_properties(all: &HashMap<String, OwnedValue>) -> Reading {
	let metadata: HashMap<String, OwnedValue> = all
		.get("Metadata")
		.and_then(|v| v.try_clone().ok())
		.and_then(|v| v.try_into().ok())
		.unwrap_or_default();
	let artists: Vec<String> = metadata
		.get("xesam:artist")
		.and_then(|v| v.try_clone().ok())
		.and_then(|v| v.try_into().ok())
		.unwrap_or_default();
	Reading {
		playing: text(all.get("PlaybackStatus")).as_deref() == Some("Playing"),
		volume: all
			.get("Volume")
			.and_then(|v| v.downcast_ref::<f64>().ok())
			.unwrap_or(0.0),
		title: text(metadata.get("xesam:title")).unwrap_or_default(),
		artist: artists.join(", "),
		art_url: text(metadata.get("mpris:artUrl")),
		position: number(all.get("Position")),
		length: number(metadata.get("mpris:length")),
	}
}

#[derive(Default)]
struct Player {
	link: Link,
	reading: Reading,
	volume: Volume,
	/// Set while the dial's volume is newer than what the player reports.
	volume_set: Option<Instant>,
	/// When the dial was last turned or pressed.
	adjusted: Option<Instant>,
	/// When this song appeared; long names scroll from here.
	song_since: Option<Instant>,
	clock: Clock,
}

static PLAYER: LazyLock<Mutex<Player>> = LazyLock::new(Mutex::default);
static BUS: OnceCell<Connection> = OnceCell::const_new();
static VOLUME_CHANGED: Notify = Notify::const_new();
static REDRAW: Notify = Notify::const_new();

/// What each dial last received, so only what changed is sent. Also held while painting,
/// so an older picture can never overtake a newer one.
static SENT: LazyLock<tokio::sync::Mutex<HashMap<String, Map<String, Value>>>> =
	LazyLock::new(Default::default);

async fn bus() -> zbus::Result<&'static Connection> {
	BUS.get_or_try_init(Connection::session).await
}

async fn properties(bus: &Connection) -> zbus::Result<PropertiesProxy<'_>> {
	PropertiesProxy::builder(bus)
		.destination(BUS_NAME)?
		.path(PATH)?
		.build()
		.await
}

async fn set_volume(properties: &PropertiesProxy<'_>, volume: f64) -> zbus::fdo::Result<()> {
	properties
		.set(PLAYER_INTERFACE, "Volume", volume.into())
		.await
}

/// Follow the player for as long as the plugin runs.
pub async fn watch() {
	if let Err(error) = follow().await {
		log::error!("Cannot watch the player: {error}");
	}
}

async fn follow() -> zbus::Result<()> {
	let bus = bus().await?;
	let properties = properties(bus).await?;
	let mut changed = properties.receive_properties_changed().await?;
	// Fires when Limusic starts or quits.
	let mut owner = DBusProxy::new(bus)
		.await?
		.receive_name_owner_changed_with_args(&[(0, BUS_NAME)])
		.await?;

	loop {
		let playing = match properties.get_all(PLAYER_INTERFACE).await {
			Ok(all) => apply(read_properties(&all)).await,
			Err(_) => {
				set_link(Link::Off).await;
				false
			}
		};
		tokio::select! {
			Some(_) = changed.next() => {}
			Some(_) = owner.next() => {}
			_ = tokio::time::sleep(if playing { POLL_PLAYING } else { POLL_IDLE }) => {}
		}
	}
}

/// Take in a reading. Returns whether something is playing.
async fn apply(reading: Reading) -> bool {
	let playing = reading.playing;
	art::want(reading.art_url.clone());
	{
		let mut player = PLAYER.lock().unwrap();
		if player
			.volume_set
			.is_none_or(|at| at.elapsed() > VOLUME_HOLD)
		{
			player
				.volume
				.read((reading.volume * 100.0).round().clamp(0.0, 100.0) as u32);
			player.volume_set = None;
		}
		let now = Instant::now();
		let new_song = player.song_since.is_none()
			|| player.reading.title != reading.title
			|| player.reading.artist != reading.artist;
		if new_song {
			player.song_since = Some(now);
		}
		player
			.clock
			.read(reading.position, reading.playing, new_song, now);
		player.reading = reading;
	}
	set_link(Link::Up).await;
	redraw();
	playing
}

async fn set_link(link: Link) {
	{
		let mut player = PLAYER.lock().unwrap();
		if player.link == link {
			return;
		}
		player.link = link;
	}
	refresh_keys().await;
	redraw();
}

#[derive(Clone, Copy, Debug)]
pub enum Command {
	PlayPause,
	Next,
	Previous,
}

async fn call(command: Command) -> zbus::Result<()> {
	let method = match command {
		Command::PlayPause => "PlayPause",
		Command::Next => "Next",
		Command::Previous => "Previous",
	};
	bus()
		.await?
		.call_method(Some(BUS_NAME), PATH, Some(PLAYER_INTERFACE), method, &())
		.await?;
	Ok(())
}

pub fn send_command(instance: &Instance, command: Command) {
	let id = instance.instance_id.clone();
	// The event loop must not wait for the player to answer.
	tokio::spawn(async move {
		if let Err(error) = call(command).await {
			log::error!("Failed to send {command:?}: {error}");
			if let Some(instance) = get_instance(id).await {
				instance.show_alert().await.ok();
			}
		}
	});
}

/// Use the dial: the volume shows for a moment, changes at once, and is sent once the
/// dial settles. False with no player.
fn use_dial(change: impl FnOnce(&mut Volume) -> bool) -> bool {
	{
		let mut player = PLAYER.lock().unwrap();
		if player.link != Link::Up {
			return false;
		}
		player.adjusted = Some(Instant::now());
		if change(&mut player.volume) {
			player.volume_set = Some(Instant::now());
			VOLUME_CHANGED.notify_one();
		}
	}
	// Put the song back once the dial has been left alone.
	tokio::spawn(async {
		tokio::time::sleep(VOLUME_SHOWN).await;
		redraw();
	});
	true
}

pub fn change_volume(delta: i32) -> bool {
	use_dial(|volume| volume.turn(delta))
}

pub fn toggle_mute() -> bool {
	use_dial(|volume| {
		volume.toggle_mute();
		true
	})
}

/// Send the dial's volume, at most every [`VOLUME_DEBOUNCE`].
pub async fn volume_sender() {
	loop {
		VOLUME_CHANGED.notified().await;
		tokio::time::sleep(VOLUME_DEBOUNCE).await;
		let level = PLAYER.lock().unwrap().volume.level;
		let sent = async {
			let properties = properties(bus().await?).await?;
			set_volume(&properties, f64::from(level) / 100.0).await?;
			Ok::<_, zbus::Error>(())
		};
		if let Err(error) = sent.await {
			log::error!("Failed to set the volume: {error}");
		}
	}
}

pub async fn paint_key(instance: &Instance, glyph: Glyph) {
	let link = PLAYER.lock().unwrap().link;
	let image = data_uri(&face::skip_key(glyph, link));
	instance.set_image(Some(image), None).await.ok();
}

async fn refresh_keys() {
	for instance in visible_instances(NextAction::UUID).await {
		paint_key(&instance, Glyph::Next).await;
	}
	for instance in visible_instances(PreviousAction::UUID).await {
		paint_key(&instance, Glyph::Previous).await;
	}
}

/// The feedback keys for the dial as things stand.
fn dial_feedback() -> Map<String, Value> {
	let player = PLAYER.lock().unwrap();
	let step = player.song_since.map_or(0, |at| {
		(at.elapsed().as_millis() / SCROLL.as_millis()) as usize
	});
	let reading = &player.reading;
	let dial = Dial {
		link: player.link,
		position: player
			.clock
			.position(Instant::now())
			.min(reading.length as f64 / 1e6),
		length: reading.length as f64 / 1e6,
		volume: player.volume.shown(),
		muted: player.volume.muted(),
		adjusting: player
			.adjusted
			.is_some_and(|at| at.elapsed() < VOLUME_SHOWN),
	};
	let canvas = face::dial(&dial);
	let (title, artist) = face::lines(&dial, &reading.title, &reading.artist, step);
	let art = if player.link == Link::Up {
		art::image_for(reading.art_url.as_deref())
	} else {
		face::no_art().into()
	};

	Map::from_iter([
		("canvas".to_owned(), data_uri(&canvas).into()),
		("track".to_owned(), title.into()),
		("artist".to_owned(), artist.into()),
		("art".to_owned(), Value::String(art.to_string())),
		(
			"overlay".to_owned(),
			face::overlay(player.link, reading.playing).into(),
		),
	])
}

/// Forget what a dial has been sent, so the next paint sends everything.
pub async fn forget(id: &str) {
	SENT.lock().await.remove(id);
}

async fn refresh_dials() {
	let instances = visible_instances(NowPlayingAction::UUID).await;
	if instances.is_empty() {
		return;
	}
	let mut sent = SENT.lock().await;
	let feedback = dial_feedback();
	for instance in instances {
		let last = sent.entry(instance.instance_id.clone()).or_default();
		let changed: Map<String, Value> = feedback
			.iter()
			.filter(|(key, value)| last.get(*key) != Some(value))
			.map(|(key, value)| (key.clone(), value.clone()))
			.collect();
		if !changed.is_empty() && instance.set_feedback(&changed).await.is_ok() {
			last.extend(changed);
		}
	}
}

/// Ask for the dials to be redrawn. Requests that arrive close together become one.
pub fn redraw() {
	REDRAW.notify_one();
}

/// Draws the dials when asked: at once after a quiet spell, else at the next frame,
/// always from the latest state.
pub async fn painter() {
	loop {
		REDRAW.notified().await;
		refresh_dials().await;
		tokio::time::sleep(MIN_FRAME).await;
	}
}

/// How long until the dial next changes by itself, if it does: a long name moving on a
/// column, or the time reaching its next second.
fn next_change() -> Option<Duration> {
	let player = PLAYER.lock().unwrap();
	if player.link != Link::Up {
		return None;
	}
	let scroll = player
		.song_since
		.filter(|_| face::scrolls(&player.reading.title, &player.reading.artist))
		.map(|since| {
			let into = since.elapsed().as_nanos() % SCROLL.as_nanos();
			SCROLL - Duration::from_nanos(into as u64)
		});
	let second = player.reading.playing.then(|| {
		let position = player.clock.position(Instant::now());
		Duration::from_secs_f64(1.0 - position.fract())
	});
	scroll.into_iter().chain(second).min()
}

/// Redraws on the beat of the scroll and of the song's seconds; idles otherwise.
pub async fn ticker() {
	loop {
		match next_change() {
			Some(wait) => {
				// Just past the change, never just short of it.
				tokio::time::sleep(wait + Duration::from_millis(5)).await;
				redraw();
			}
			None => tokio::time::sleep(Duration::from_secs(1)).await,
		}
	}
}

pub async fn set_layout(instance: &Instance, layout: &str) -> OpenActionResult<()> {
	instance.set_feedback_layout(layout.to_owned()).await?;
	forget(&instance.instance_id).await;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_time_counts_on_between_the_players_reports() {
		let start = Instant::now();
		let at = |seconds: f64| start + Duration::from_secs_f64(seconds);
		let mut clock = Clock::default();
		let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} is not {b}");

		clock.read(10_000_000, true, true, start);
		// The report stands still; the time does not.
		clock.read(10_000_000, true, false, at(2.5));
		close(clock.position(at(2.5)), 12.5);
		// A slightly old report does not pull it back.
		clock.read(12_600_000, true, false, at(3.0));
		close(clock.position(at(3.0)), 13.0);
		// With no news it stops counting rather than run away.
		close(clock.position(at(60.0)), 17.0);
		// A seek back is believed at once.
		clock.read(2_000_000, true, false, at(4.0));
		close(clock.position(at(4.0)), 2.0);
		// Paused, it holds where the count was.
		clock.read(2_000_000, false, false, at(5.5));
		close(clock.position(at(30.0)), 3.5);
		// The next song starts at nothing while the report is still the old one.
		clock.read(2_000_000, true, true, at(31.0));
		close(clock.position(at(31.0)), 0.0);
	}

	#[test]
	fn muting_goes_back_to_the_old_level() {
		let mut volume = Volume {
			level: 60,
			held: None,
		};
		volume.toggle_mute();
		assert!(volume.muted());
		assert_eq!(volume.shown(), 60);
		// The player confirming the mute must not lose the old level.
		volume.read(0);
		volume.toggle_mute();
		assert_eq!(volume.level, 60);
		// Turning while muted starts from the old level.
		volume.toggle_mute();
		assert!(volume.turn(5));
		assert_eq!(volume.level, 65);
		assert!(volume.turn(100));
		assert_eq!(volume.level, 100);
		assert!(!volume.turn(5));
	}

	#[test]
	fn a_volume_turned_to_zero_is_muted_and_can_come_back() {
		let mut volume = Volume {
			level: 5,
			held: None,
		};
		assert!(volume.turn(-5));
		assert!(volume.muted());
		assert!(!volume.turn(-5));
		volume.toggle_mute();
		assert_eq!(volume.level, UNMUTE_LEVEL);
	}

	/// `cargo test -p oalimusic -- --ignored --nocapture` with Limusic running.
	/// Set `PROBE_DIR` to also write the dial's drawing and album art there.
	#[tokio::test]
	#[ignore = "needs a running Limusic"]
	async fn reads_the_running_player() {
		let properties = properties(bus().await.unwrap()).await.unwrap();
		let all = properties.get_all(PLAYER_INTERFACE).await.unwrap();
		let reading = read_properties(&all);
		println!("{reading:?}");
		assert!(!reading.title.is_empty());
		assert!(reading.length > 0);
		// Writing back the level just read changes nothing, and shows writes are accepted.
		set_volume(&properties, reading.volume).await.unwrap();

		let art = art::download(reading.art_url.as_deref().unwrap())
			.await
			.unwrap();
		if let Ok(dir) = std::env::var("PROBE_DIR") {
			let canvas = face::dial(&Dial {
				link: Link::Up,
				position: reading.position as f64 / 1e6,
				length: reading.length as f64 / 1e6,
				..Default::default()
			});
			std::fs::write(format!("{dir}/canvas.svg"), canvas).unwrap();
			std::fs::write(format!("{dir}/art.txt"), art).unwrap();
		}
	}
}
