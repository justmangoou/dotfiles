//! A virtual keyboard made by the kernel (uinput). Its presses are real key events,
//! Shift and Ctrl included, so games see them, and they arrive once, not once per
//! display protocol.

use std::{sync::LazyLock, time::Duration};

use evdev::{AttributeSet, KeyCode, KeyEvent, uinput::VirtualDevice};
use tokio::sync::Mutex;

/// What a key may be called in the settings. Codes are positions on a US keyboard.
#[rustfmt::skip]
const NAMES: &[(&str, KeyCode)] = &[
	("a", KeyCode::KEY_A), ("b", KeyCode::KEY_B), ("c", KeyCode::KEY_C), ("d", KeyCode::KEY_D),
	("e", KeyCode::KEY_E), ("f", KeyCode::KEY_F), ("g", KeyCode::KEY_G), ("h", KeyCode::KEY_H),
	("i", KeyCode::KEY_I), ("j", KeyCode::KEY_J), ("k", KeyCode::KEY_K), ("l", KeyCode::KEY_L),
	("m", KeyCode::KEY_M), ("n", KeyCode::KEY_N), ("o", KeyCode::KEY_O), ("p", KeyCode::KEY_P),
	("q", KeyCode::KEY_Q), ("r", KeyCode::KEY_R), ("s", KeyCode::KEY_S), ("t", KeyCode::KEY_T),
	("u", KeyCode::KEY_U), ("v", KeyCode::KEY_V), ("w", KeyCode::KEY_W), ("x", KeyCode::KEY_X),
	("y", KeyCode::KEY_Y), ("z", KeyCode::KEY_Z),
	("0", KeyCode::KEY_0), ("1", KeyCode::KEY_1), ("2", KeyCode::KEY_2), ("3", KeyCode::KEY_3),
	("4", KeyCode::KEY_4), ("5", KeyCode::KEY_5), ("6", KeyCode::KEY_6), ("7", KeyCode::KEY_7),
	("8", KeyCode::KEY_8), ("9", KeyCode::KEY_9),
	("f1", KeyCode::KEY_F1), ("f2", KeyCode::KEY_F2), ("f3", KeyCode::KEY_F3),
	("f4", KeyCode::KEY_F4), ("f5", KeyCode::KEY_F5), ("f6", KeyCode::KEY_F6),
	("f7", KeyCode::KEY_F7), ("f8", KeyCode::KEY_F8), ("f9", KeyCode::KEY_F9),
	("f10", KeyCode::KEY_F10), ("f11", KeyCode::KEY_F11), ("f12", KeyCode::KEY_F12),
	("shift", KeyCode::KEY_LEFTSHIFT), ("ctrl", KeyCode::KEY_LEFTCTRL),
	("alt", KeyCode::KEY_LEFTALT), ("super", KeyCode::KEY_LEFTMETA),
	("rshift", KeyCode::KEY_RIGHTSHIFT), ("rctrl", KeyCode::KEY_RIGHTCTRL),
	("ralt", KeyCode::KEY_RIGHTALT),
	("space", KeyCode::KEY_SPACE), ("enter", KeyCode::KEY_ENTER), ("tab", KeyCode::KEY_TAB),
	("esc", KeyCode::KEY_ESC), ("backspace", KeyCode::KEY_BACKSPACE),
	("capslock", KeyCode::KEY_CAPSLOCK), ("delete", KeyCode::KEY_DELETE),
	("insert", KeyCode::KEY_INSERT), ("home", KeyCode::KEY_HOME), ("end", KeyCode::KEY_END),
	("pageup", KeyCode::KEY_PAGEUP), ("pagedown", KeyCode::KEY_PAGEDOWN),
	("up", KeyCode::KEY_UP), ("down", KeyCode::KEY_DOWN), ("left", KeyCode::KEY_LEFT),
	("right", KeyCode::KEY_RIGHT),
	("minus", KeyCode::KEY_MINUS), ("equal", KeyCode::KEY_EQUAL), ("comma", KeyCode::KEY_COMMA),
	("period", KeyCode::KEY_DOT), ("slash", KeyCode::KEY_SLASH),
	("backslash", KeyCode::KEY_BACKSLASH), ("semicolon", KeyCode::KEY_SEMICOLON),
	("quote", KeyCode::KEY_APOSTROPHE), ("backquote", KeyCode::KEY_GRAVE),
	("leftbracket", KeyCode::KEY_LEFTBRACE), ("rightbracket", KeyCode::KEY_RIGHTBRACE),
];

/// The keys named in `text`, separated by spaces, `+` or commas, each once.
/// The error is the first word that names no key.
pub fn parse(text: &str) -> Result<Vec<(&'static str, KeyCode)>, String> {
	let mut keys = Vec::new();
	for word in text
		.split(|c: char| c.is_whitespace() || c == '+' || c == ',')
		.filter(|word| !word.is_empty())
	{
		let word = word.to_lowercase();
		let key = NAMES
			.iter()
			.find(|(name, _)| *name == word)
			.copied()
			.ok_or(word)?;
		if !keys.contains(&key) {
			keys.push(key);
		}
	}
	Ok(keys)
}

/// Made on first use.
static KEYBOARD: LazyLock<Mutex<Option<VirtualDevice>>> = LazyLock::new(Mutex::default);

fn create() -> std::io::Result<VirtualDevice> {
	let mut keys = AttributeSet::<KeyCode>::new();
	for (_, code) in NAMES {
		keys.insert(*code);
	}
	VirtualDevice::builder()?
		.name("oamacro keyboard")
		.with_keys(&keys)?
		.build()
}

/// Make the keyboard unless it exists. The compositor takes a moment to notice a new
/// one, and a press it misses is gone, so this runs before any key is pressed.
pub async fn prepare() {
	ready(&mut *KEYBOARD.lock().await).await;
}

async fn ready(keyboard: &mut Option<VirtualDevice>) {
	if keyboard.is_none() {
		*keyboard = create().ok();
		tokio::time::sleep(Duration::from_millis(300)).await;
	}
}

fn events(keys: &[KeyCode], down: bool) -> Vec<evdev::InputEvent> {
	keys.iter()
		.map(|key| *KeyEvent::new(*key, i32::from(down)))
		.collect()
}

/// Press or release all of `keys` at the same instant. False if the keyboard is
/// unavailable (no access to /dev/uinput).
pub async fn send(keys: &[KeyCode], down: bool) -> bool {
	let mut keyboard = KEYBOARD.lock().await;
	ready(&mut keyboard).await;
	let sent = keyboard
		.as_mut()
		.is_some_and(|device| device.emit(&events(keys, down)).is_ok());
	if !sent {
		*keyboard = None;
	}
	sent
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn key_names_are_read_in_any_style() {
		let names =
			|text| parse(text).map(|keys| keys.iter().map(|(name, _)| *name).collect::<Vec<_>>());
		assert_eq!(names("Q e, R"), Ok(vec!["q", "e", "r"]));
		assert_eq!(names("ctrl+shift+a"), Ok(vec!["ctrl", "shift", "a"]));
		assert_eq!(names("w w"), Ok(vec!["w"]));
		assert_eq!(names("  "), Ok(vec![]));
		assert_eq!(names("w banana"), Err("banana".to_owned()));
	}

	/// `cargo test -p oamacro -- --ignored`. Needs /dev/uinput and the `input` group.
	/// The test keeps the new keyboard to itself, so nothing reaches any window.
	#[test]
	#[ignore = "makes a real input device"]
	fn the_keyboard_presses_every_key_at_once() {
		let mut keyboard = create().unwrap();
		std::thread::sleep(Duration::from_millis(500));
		let node = keyboard
			.enumerate_dev_nodes_blocking()
			.unwrap()
			.next()
			.unwrap()
			.unwrap();
		let mut reader = evdev::Device::open(node).unwrap();
		// Exclusive: without this the presses would be typed into whatever has focus.
		reader.grab().unwrap();

		let keys: Vec<KeyCode> = parse("ctrl q e").unwrap().iter().map(|k| k.1).collect();
		let mut seen = Vec::new();
		for down in [true, false] {
			keyboard.emit(&events(&keys, down)).unwrap();
			std::thread::sleep(Duration::from_millis(50));
			// One read is one report: all the keys arrive together.
			seen.push(
				reader
					.fetch_events()
					.unwrap()
					.filter(|e| e.event_type() == evdev::EventType::KEY)
					.map(|e| (KeyCode::new(e.code()), e.value()))
					.collect::<Vec<_>>(),
			);
		}
		let expected = |value| keys.iter().map(|k| (*k, value)).collect::<Vec<_>>();
		assert_eq!(seen, [expected(1), expected(0)]);
	}
}
