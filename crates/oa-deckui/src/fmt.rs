//! Text for the keys: times, sizes, counts and file names.

use std::path::Path;

/// Truncate to a width the key can show, with an ellipsis.
pub fn fit(text: &str, limit: usize) -> String {
	if text.chars().count() <= limit {
		return text.to_owned();
	}
	let head: String = text.chars().take(limit - 1).collect();
	format!("{}…", head.trim_end())
}

/// Break a name across lines rather than cutting it short.
pub fn wrap(text: &str, per_line: usize, max_lines: usize) -> Vec<String> {
	let words: Vec<&str> = text.split_whitespace().collect();
	let mut lines: Vec<String> = Vec::new();
	let mut current = String::new();
	for word in &words {
		let candidate = format!("{current} {word}").trim().to_owned();
		if candidate.chars().count() <= per_line || current.is_empty() {
			current = candidate;
		} else {
			lines.push(std::mem::take(&mut current));
			current = (*word).to_owned();
			if lines.len() == max_lines {
				break;
			}
		}
	}
	if !current.is_empty() && lines.len() < max_lines {
		lines.push(current);
	}
	if lines.is_empty() {
		return vec![String::new()];
	}
	let consumed = lines.join(" ").split_whitespace().count();
	if consumed < words.len()
		&& let Some(last) = lines.last_mut()
	{
		*last = fit(&format!("{last} {}", words[consumed]), per_line);
	}
	lines.iter().map(|line| fit(line, per_line)).collect()
}

/// `h:mm:ss` once an hour has passed, `mm:ss` before that.
pub fn clock(seconds: f64) -> String {
	let seconds = seconds.max(0.0) as u64;
	let (hours, rest) = (seconds / 3600, seconds % 3600);
	let (minutes, second) = (rest / 60, rest % 60);
	if hours > 0 {
		format!("{hours}:{minutes:02}:{second:02}")
	} else {
		format!("{minutes:02}:{second:02}")
	}
}

/// A replay length as someone would say it: 30s, 5m, 1h.
pub fn duration(seconds: f64) -> String {
	let seconds = seconds.max(0.0) as u64;
	if seconds < 60 {
		return format!("{seconds}s");
	}
	if seconds < 3600 {
		let (minutes, rest) = (seconds / 60, seconds % 60);
		return if rest == 0 {
			format!("{minutes}m")
		} else {
			format!("{minutes}m{rest:02}")
		};
	}
	let (hours, rest) = (seconds / 3600, seconds % 3600);
	let minutes = rest / 60;
	if minutes == 0 {
		format!("{hours}h")
	} else {
		format!("{hours}h{minutes:02}")
	}
}

/// A file size in the largest unit that keeps it under four digits.
pub fn size(byte_count: u64) -> String {
	let mut value = byte_count as f64;
	for unit in ["B", "KB", "MB", "GB"] {
		if value < 1024.0 || unit == "GB" {
			return if value >= 10.0 || unit == "B" {
				format!("{value:.0}{unit}")
			} else {
				format!("{value:.1}{unit}")
			};
		}
		value /= 1024.0;
	}
	format!("{value:.0}GB")
}

/// A saved file's name in the two lines a key has room for: the kind and the time.
pub fn file_label(path: &str) -> Vec<String> {
	let stem = Path::new(path)
		.file_stem()
		.map(|s| s.to_string_lossy().into_owned())
		.unwrap_or_default();
	let parts: Vec<&str> = stem.split('_').collect();
	if parts.len() >= 3 {
		vec![fit(parts[0], 14), parts[parts.len() - 1].replace('-', ":")]
	} else {
		wrap(&stem, 14, 2)
	}
}

/// `1.2k`, `34k`, `1.2M`: a count that fits a key.
pub fn count(n: u64) -> String {
	match n {
		0..1_000 => n.to_string(),
		1_000..10_000 => format!("{:.1}k", n as f64 / 1_000.0),
		10_000..1_000_000 => format!("{}k", n / 1_000),
		_ => format!("{:.1}M", n as f64 / 1_000_000.0),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn durations_read_like_speech() {
		assert_eq!(duration(0.0), "0s");
		assert_eq!(duration(59.0), "59s");
		assert_eq!(duration(60.0), "1m");
		assert_eq!(duration(125.0), "2m05");
		assert_eq!(duration(3600.0), "1h");
		assert_eq!(duration(3900.0), "1h05");
	}

	#[test]
	fn clocks_only_show_hours_when_needed() {
		assert_eq!(clock(83.0), "01:23");
		assert_eq!(clock(3725.0), "1:02:05");
		assert_eq!(clock(-4.0), "00:00");
	}

	#[test]
	fn sizes_pick_the_unit() {
		assert_eq!(size(512), "512B");
		assert_eq!(size(1536), "1.5KB");
		assert_eq!(size(24_883_652), "24MB");
	}

	#[test]
	fn counts_stay_short() {
		assert_eq!(count(999), "999");
		assert_eq!(count(1234), "1.2k");
		assert_eq!(count(34_000), "34k");
	}

	#[test]
	fn saved_files_split_into_kind_and_time() {
		let label = file_label("/x/Replay_2026-12-15_23-02-38.mp4");
		assert_eq!(label, vec!["Replay".to_owned(), "23:02:38".to_owned()]);
	}
}
