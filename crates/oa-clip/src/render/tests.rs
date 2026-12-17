use super::*;

#[test]
fn every_dump_state_is_well_formed_svg() {
	for (name, svg) in dump_all() {
		assert!(
			svg.starts_with("<svg ") && svg.ends_with("</svg>"),
			"{name}"
		);
	}
}

#[test]
fn default_key_images_match_the_renderer() {
	let states = dump_all();
	for (asset, state) in [
		(
			include_str!("../../assets/keys/replay.svg"),
			"default_replay",
		),
		(include_str!("../../assets/keys/save.svg"), "default_save"),
		(
			include_str!("../../assets/keys/section.svg"),
			"default_section",
		),
		(
			include_str!("../../assets/keys/record.svg"),
			"default_record",
		),
	] {
		let drawn = &states.iter().find(|(name, _)| *name == state).unwrap().1;
		assert_eq!(
			asset, drawn,
			"{state}: copy it from --dump-render into assets/keys"
		);
	}
}
