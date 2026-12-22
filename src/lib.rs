//! # neurosity
//!
//! Rust client and terminal UI for the **Neurosity Crown** and **Notion** EEG
//! headsets via the [Neurosity Cloud API](https://neurosity.co) (Firebase RTDB).
//!
//! ## Quick start
//!
//! ```rust,ignore
//! use neurosity::prelude::*;
//!
//! let mut client = NeurosityClient::new("your-device-id");
//! client.login(&Credentials { email: "…".into(), password: "…".into() })?;
//!
//! let info = client.get_info()?;
//! println!("{} ({} Hz)", info.device_nickname, info.sampling_rate);
//!
//! let focus = client.focus()?;
//! println!("Focus: {:.1}%", focus.probability * 100.0);
//! ```
//!
//! ## Module overview
//!
//! | Module | Purpose |
//! |---|---|
//! | [`types`]   | API types: `DeviceInfo`, `BrainwaveData`, `FocusScore`, `PowerByBand`, … |
//! | [`client`]  | `NeurosityClient` — Firebase Auth + REST API wrapper |
//! | [`stream`]  | Polling-based subscription API mirroring the JS SDK event model |
//! | [`dsp`]     | EEG band power extraction, EMA smoother, alpha asymmetry index |
//! | [`verify`]  | Pure-Rust SHA-256 and Firebase configuration validation |
//! | [`sandbox`] | OS-level network sandboxing (offline / test environments) |
//! | [`error`]   | Error types |
//! | [`boards`]  | Notion / Crown as boards over the local OSC stream: fixed row layout, streamers, LSL |
//! | [`prelude`] | Convenience re-exports |

pub mod types;
pub mod client;
pub mod stream;
pub mod dsp;
pub mod verify;
pub mod sandbox;
pub mod error;
pub mod boards;

/// The `rlsl` the LSL outlets are built on (feature `rlsl-013`). Use it from
/// here rather than depending on `rlsl` yourself, so both stay one version.
#[cfg(feature = "rlsl-013")]
pub use rlsl;

/// Convenience re-exports.
pub mod prelude {
    pub use crate::error::NeurosityError;
    pub use crate::types::*;
    pub use crate::client::{Metric, NeurosityClient};
    pub use crate::stream::{NeurosityEvent, SubscribeOptions, StreamKind, Subscription};
    pub use crate::dsp::BandPowers;
    pub use crate::verify::verify_config;
    pub use crate::sandbox::block_internet;
}
