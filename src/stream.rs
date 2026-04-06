//! Polling-based subscription API for the Neurosity Cloud.
//!
//! The Neurosity REST API does not expose WebSocket or SSE directly.
//! This module mirrors the event-subscription model of the official JS SDK
//! and the device-plugin interface used in
//! [neuromore/studio](https://github.com/neuromore/studio) by running a
//! background polling thread that calls the selected API endpoints at a
//! configurable interval and forwards results to a callback.
//!
//! # Example
//!
//! ```rust,ignore
//! use neurosity::prelude::*;
//! use neurosity::stream::{SubscribeOptions, NeurosityEvent};
//!
//! let sub = client.subscribe(SubscribeOptions::default(), |event| {
//!     match event {
//!         NeurosityEvent::Focus(f) => println!("Focus: {:.1}%", f.probability * 100.0),
//!         NeurosityEvent::Calm(c)  => println!("Calm:  {:.1}%", c.probability * 100.0),
//!         NeurosityEvent::Error(e) => eprintln!("Error: {e}"),
//!         _ => {}
//!     }
//! })?;
//!
//! std::thread::sleep(std::time::Duration::from_secs(30));
//! sub.stop();
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::client::NeurosityClient;
use crate::error::NeurosityError;
use crate::types::*;

// ── Events ────────────────────────────────────────────────────────────────────

/// Events emitted by the subscription polling loop.
#[derive(Debug, Clone)]
pub enum NeurosityEvent {
    Focus(FocusScore),
    Calm(CalmScore),
    BrainwavesRaw(BrainwaveData),
    PowerByBand(PowerByBand),
    SignalQuality(SignalQuality),
    Status(DeviceStatus),
    Accelerometer(AccelerometerData),
    /// A non-fatal polling error (logged; subscription continues).
    Error(String),
}

// ── Stream kinds ──────────────────────────────────────────────────────────────

/// Selects which API endpoints to poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Focus,
    Calm,
    BrainwavesRaw,
    PowerByBand,
    SignalQuality,
    Status,
    Accelerometer,
}

// ── Options ───────────────────────────────────────────────────────────────────

/// Options for [`NeurosityClient::subscribe`].
#[derive(Debug, Clone)]
pub struct SubscribeOptions {
    /// How often to poll each stream. Default: 250 ms (4 Hz).
    pub interval: Duration,
    /// Which streams to subscribe to.
    pub streams:  Vec<StreamKind>,
}

impl Default for SubscribeOptions {
    fn default() -> Self {
        SubscribeOptions {
            interval: Duration::from_millis(250),
            streams:  vec![
                StreamKind::Focus,
                StreamKind::Calm,
                StreamKind::PowerByBand,
                StreamKind::Status,
            ],
        }
    }
}

// ── Subscription handle ───────────────────────────────────────────────────────

/// Handle to a running subscription. Drop or call [`Subscription::stop`] to cancel.
pub struct Subscription {
    running: Arc<AtomicBool>,
    handle:  Option<std::thread::JoinHandle<()>>,
}

impl Subscription {
    /// Stop polling and join the background thread.
    pub fn stop(mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.handle.take() { let _ = h.join(); }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

// ── NeurosityClient extension ─────────────────────────────────────────────────

impl NeurosityClient {
    /// Start a background polling subscription.
    ///
    /// Returns a [`Subscription`] handle; drop it or call `.stop()` to cancel.
    /// The callback is invoked on the polling thread for every event.
    pub fn subscribe<F>(
        &self,
        opts: SubscribeOptions,
        callback: F,
    ) -> Result<Subscription, NeurosityError>
    where
        F: Fn(NeurosityEvent) + Send + 'static,
    {
        if !self.is_authenticated() {
            return Err(NeurosityError::NotAuthenticated);
        }

        let running = Arc::new(AtomicBool::new(true));
        let flag    = running.clone();
        let client  = self.clone();

        let handle = std::thread::spawn(move || {
            while flag.load(Ordering::SeqCst) {
                for &kind in &opts.streams {
                    if !flag.load(Ordering::SeqCst) { break; }

                    let event = match kind {
                        StreamKind::Focus =>
                            client.focus()
                                .map(NeurosityEvent::Focus)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                        StreamKind::Calm =>
                            client.calm()
                                .map(NeurosityEvent::Calm)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                        StreamKind::BrainwavesRaw =>
                            client.brainwaves_raw()
                                .map(NeurosityEvent::BrainwavesRaw)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                        StreamKind::PowerByBand =>
                            client.brainwaves_power_by_band()
                                .map(NeurosityEvent::PowerByBand)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                        StreamKind::SignalQuality =>
                            client.signal_quality()
                                .map(NeurosityEvent::SignalQuality)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                        StreamKind::Status =>
                            client.get_status()
                                .map(NeurosityEvent::Status)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                        StreamKind::Accelerometer =>
                            client.accelerometer()
                                .map(NeurosityEvent::Accelerometer)
                                .unwrap_or_else(|e| NeurosityEvent::Error(e.to_string())),
                    };
                    callback(event);
                }
                std::thread::sleep(opts.interval);
            }
        });

        Ok(Subscription { running, handle: Some(handle) })
    }
}
