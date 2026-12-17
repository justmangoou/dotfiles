//! The clips and recordings on disk.

use std::{
	path::{Path, PathBuf},
	process::Stdio,
	time::SystemTime,
};

const VIDEO_EXTENSIONS: [&str; 5] = ["mp4", "mkv", "webm", "mov", "flv"];

#[derive(Clone)]
pub struct SavedFile {
	pub path: PathBuf,
	pub mtime: SystemTime,
	pub bytes: u64,
}

/// Videos in `dir`, newest first.
pub fn recent_files(dir: &Path, limit: usize) -> Vec<SavedFile> {
	let Ok(entries) = std::fs::read_dir(dir) else {
		return Vec::new();
	};
	let mut files: Vec<SavedFile> = entries
		.flatten()
		.filter(|e| {
			e.path()
				.extension()
				.and_then(|x| x.to_str())
				.is_some_and(|x| VIDEO_EXTENSIONS.contains(&x.to_lowercase().as_str()))
		})
		.filter_map(|e| {
			let meta = e.metadata().ok()?;
			Some(SavedFile {
				path: e.path(),
				mtime: meta.modified().ok()?,
				bytes: meta.len(),
			})
		})
		.collect();
	files.sort_by_key(|f| std::cmp::Reverse(f.mtime));
	files.truncate(limit);
	files
}

pub fn open_file(path: &Path) {
	// tokio reaps the child, so no zombie is left behind.
	let _ = tokio::process::Command::new("xdg-open")
		.arg(path)
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.spawn();
}
