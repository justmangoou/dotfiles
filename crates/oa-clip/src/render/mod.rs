//! What each clip key and strip says in each state. The look itself is `deckui`'s.
//!
//! The English strings began as a port of `gsrdeck/render.py` from NyleGarcia's
//! gpu-screen-recorder-opendeck (MIT). See `README.md` for the credit and licence.

mod keys;
mod strips;

#[cfg(any(test, debug_assertions))]
mod dump;
#[cfg(test)]
mod tests;

pub use deckui::{
	data_uri,
	fmt::{clock, duration, size},
};
pub use keys::{
	RecordKey, ReplayKey, SaveKey, SectionKey, record_key, replay_key, save_key, section_key,
};
pub use strips::{Browse, ReplayStrip, record_strip, replay_strip, save_strip, section_strip};

#[cfg(any(test, debug_assertions))]
pub use dump::dump_all;
