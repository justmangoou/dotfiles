use std::collections::HashMap;

use deckui::Glyph;
use openaction::{Action, Instance, OpenActionResult, async_trait};

use crate::player::{Command, paint_key, send_command};

pub struct PreviousAction;

#[async_trait]
impl Action for PreviousAction {
	const UUID: &'static str = "com.github.justmangoou.oalimusic.previous";
	type Settings = HashMap<String, String>;

	async fn will_appear(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
	) -> OpenActionResult<()> {
		// The image carries the text; clear any title OpenDeck would draw over it.
		instance.set_title(Some(String::new()), None).await?;
		paint_key(instance, Glyph::Previous).await;
		Ok(())
	}

	async fn key_up(
		&self,
		instance: &Instance,
		_settings: &Self::Settings,
	) -> OpenActionResult<()> {
		send_command(instance, Command::Previous);
		Ok(())
	}
}
