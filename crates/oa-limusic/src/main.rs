use openaction::{OpenActionResult, register_action};

mod actions;
mod art;
mod face;
mod player;

use actions::*;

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

	{
		use simplelog::*;
		if let Err(error) = TermLogger::init(
			LevelFilter::Info,
			Config::default(),
			TerminalMode::Stdout,
			ColorChoice::Never,
		) {
			eprintln!("Logger initialization failed: {}", error);
		}
	}

	register_action(NextAction).await;
	register_action(PreviousAction).await;
	register_action(NowPlayingAction).await;

	tokio::spawn(player::watch());
	tokio::spawn(player::painter());
	tokio::spawn(player::volume_sender());
	tokio::spawn(player::ticker());

	openaction::run(std::env::args().collect()).await
}

#[cfg(debug_assertions)]
fn dump_render(dir: &str) -> std::io::Result<()> {
	std::fs::create_dir_all(dir)?;
	for (name, svg) in face::dump_all() {
		std::fs::write(format!("{dir}/{name}.svg"), svg)?;
	}
	Ok(())
}
