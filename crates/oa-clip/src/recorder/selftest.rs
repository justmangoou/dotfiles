//! `oaclip --selftest`: drive the same functions the keys call.

use super::*;

/// `oaclip --selftest`: drive the same functions the keys call, against whatever
/// `OACLIP_CONFIG` / `OACLIP_SOCKET` point at, and print what happened.
pub async fn selftest() -> bool {
	let mut ok = true;
	let mut check = |name: &str, passed: bool, detail: String| {
		println!("{} {name}: {detail}", if passed { "PASS" } else { "FAIL" });
		ok &= passed;
	};

	let started = start_replay().await;
	check("start replay", started.is_ok(), format!("{started:?}"));
	if started.is_err() {
		return false;
	}
	sleep(Duration::from_secs(4)).await;

	match replay() {
		Some(s) => check(
			"replay snapshot",
			s.seconds > 0 && super::rss_bytes() > 0 && s.age >= 3.0,
			format!(
				"monitor={} buffer={}s age={:.1}s fill={:.2} rss={}kB",
				s.monitor,
				s.seconds,
				s.age,
				s.fill,
				super::rss_bytes() / 1024
			),
		),
		None => check("replay snapshot", false, "no replay".into()),
	}

	let saved = save(3, None).await;
	let exists = saved.as_ref().is_ok_and(|p| Path::new(p).exists());
	check("save 3s", exists, format!("{saved:?}"));

	let rec = toggle_recording().await;
	check("record start", rec == Ok(true), format!("{rec:?}"));
	sleep(Duration::from_secs(2)).await;
	let snap = recording();
	check(
		"record snapshot",
		snap.as_ref().is_some_and(|r| r.bytes > 0),
		snap.map_or("none".into(), |r| {
			format!("elapsed={:.1}s bytes={}", r.elapsed, r.bytes)
		}),
	);
	let rec = toggle_recording().await;
	check(
		"record stop",
		rec == Ok(false) && recording().is_none(),
		format!("{rec:?}"),
	);

	let files = recent_files(&config().save_dir(), 5);
	check(
		"recent saves",
		!files.is_empty(),
		format!("{} file(s)", files.len()),
	);

	stop_replay();
	for _ in 0..50 {
		if replay().is_none() {
			break;
		}
		sleep(Duration::from_millis(100)).await;
	}
	check("stop replay", replay().is_none(), "recorder exited".into());
	ok
}
