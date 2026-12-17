use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};

use crate::player::{
	Command, change_volume, forget, redraw, send_command, set_layout, toggle_mute,
};

/// Our own drawing across the strip, with the song's name, artist and cover on it.
const LAYOUT: &str = "layouts/nowplaying.json";

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct NowPlayingSettings {
	pub step_size: u8,
}

impl Default for NowPlayingSettings {
	fn default() -> Self {
		Self { step_size: 5 }
	}
}

pub struct NowPlayingAction;

#[async_trait]
impl Action for NowPlayingAction {
	const UUID: &'static str = "com.github.justmangoou.oalimusic.nowplaying";
	type Settings = NowPlayingSettings;

	async fn will_appear(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
	) -> OpenActionResult<()> {
		// Dials saved with an older layout are switched over here.
		set_layout(instance, LAYOUT).await?;
		redraw();
		Ok(())
	}

	async fn will_disappear(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
	) -> OpenActionResult<()> {
		forget(&instance.instance_id).await;
		Ok(())
	}

	async fn dial_up(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
	) -> OpenActionResult<()> {
		if toggle_mute() {
			redraw();
		} else {
			instance.show_alert().await?;
		}
		Ok(())
	}

	async fn dial_rotate(
		&self,
		instance: &Instance,
		settings: &Self::Settings,
		ticks: i16,
		_pressed: bool,
	) -> OpenActionResult<()> {
		// Turning brings the volume bar up, even at either end.
		if change_volume(i32::from(ticks) * i32::from(settings.step_size)) {
			redraw();
		} else {
			instance.show_alert().await?;
		}
		Ok(())
	}

	async fn touch_tap(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
		_position: (u16, u16),
		_hold: bool,
	) -> OpenActionResult<()> {
		send_command(instance, Command::PlayPause);
		Ok(())
	}
}
