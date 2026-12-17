use openaction::{OpenActionResult, register_action};

mod actions;
mod recorder;
mod render;

use actions::*;

/// Wait before the single autostart retry.
const AUTOSTART_RETRY: std::time::Duration = std::time::Duration::from_secs(20);

#[tokio::main]
async fn main() -> OpenActionResult<()> {
	let args: Vec<String> = std::env::args().collect();

	// Debug builds only: `oaclip --dump-render DIR` writes every key and strip
	// state as SVG, for looking at the design.
	#[cfg(debug_assertions)]
	if let Some(at) = args.iter().position(|a| a == "--dump-render") {
		let dir = std::path::Path::new(args.get(at + 1).map_or(".", String::as_str));
		std::fs::create_dir_all(dir).expect("create dump dir");
		for (name, svg) in render::dump_all() {
			std::fs::write(dir.join(format!("{name}.svg")), svg).expect("write svg");
		}
		return Ok(());
	}

	if args.iter().any(|a| a == "--selftest") {
		std::process::exit(if recorder::selftest().await { 0 } else { 1 });
	}

	if let Err(error) = simplelog::TermLogger::init(
		simplelog::LevelFilter::Info,
		simplelog::Config::default(),
		simplelog::TerminalMode::Stdout,
		simplelog::ColorChoice::Never,
	) {
		eprintln!("Logger initialization failed: {error}");
	}

	register_action(ReplayAction).await;
	register_action(SaveAction).await;
	register_action(SectionAction).await;
	register_action(RecordAction).await;

	actions::spawn_ticker();

	if recorder::config().autostart {
		tokio::spawn(async {
			if let Err(error) = recorder::start_replay().await {
				// Often the screen is off or not ready yet; give it one more try.
				log::warn!("autostart failed, retrying once in {AUTOSTART_RETRY:?}: {error}");
				tokio::time::sleep(AUTOSTART_RETRY).await;
				if let Err(error) = recorder::start_replay().await {
					log::error!("autostart failed again: {error}");
				}
			}
			actions::refresh_all().await;
		});
	}

	let result = openaction::run(args).await;
	recorder::shutdown().await;
	result
}
