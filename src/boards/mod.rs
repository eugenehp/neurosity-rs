//! Neurosity Notion 1, Notion 2 and Crown as boards, read locally from the
//! headset's OSC broadcast (UDP, port 9000 unless `params.ip_port` says
//! otherwise) — no cloud account involved. One row per sample in a fixed
//! layout ([`descr`]): 8 EEG channels, the device time stamp, package number
//! and marker, behind the [`core::Board`] trait (`prepare_session`,
//! `start_stream`, `get_board_data` / `get_current_board_data`,
//! `insert_marker`, `stop_stream`, `release_session`), with streamers.
//! Turn on OSC output in the Neurosity app first.
//!
//! ```no_run
//! use neurosity::boards::prelude::*;
//!
//! # fn main() -> neurosity::boards::Result<()> {
//! let mut board = Neurosity::new(NeurosityBoard::Crown, InputParams::default());
//! board.prepare_session()?;
//! board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
//! std::thread::sleep(std::time::Duration::from_secs(1));
//! let data = board.get_board_data(None, Preset::Default)?;
//! board.release_session()?;
//! # Ok(())
//! # }
//! ```

pub mod board;
pub mod core;
pub mod descr;
#[cfg(feature = "lsl")]
mod lsl;
pub mod osc;

pub use self::core::{Error, Result};

/// The board types in one import.
pub mod prelude {
    pub use super::board::{Neurosity, NeurosityBoard};
    pub use super::core::{Board, InputParams, DEFAULT_BUFFER_SIZE};
    pub use super::descr::{BoardDescr, Preset};
}
