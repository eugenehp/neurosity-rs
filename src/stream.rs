//! Subscriptions to the Neurosity Cloud.
//!
//! [`NeurosityClient::stream_metric`] (and [`NeurosityClient::stream_brainwaves_raw`])
//! use Firebase's REST event stream: every update the device publishes
//! arrives, reconnecting with a fresh token as needed — use it for raw EEG.
//!
//! [`NeurosityClient::subscribe`] polls the selected endpoints at an
//! interval instead, which suits slow-changing values (focus, calm, status),
//! mirroring the event model of the official JS SDK.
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

use std::io::BufRead;

use crate::client::{Metric, NeurosityClient};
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
    /// Event streams block in a read until the next event or keep-alive
    /// (up to 30 s); their thread is left to notice the stop on its own.
    detach:  bool,
}

impl Subscription {
    /// Stop: polling subscriptions join their thread; event streams return
    /// at once, the thread ending at its next event.
    pub fn stop(mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            if !self.detach { let _ = h.join(); }
        }
    }

    /// Whether the background thread is still running.
    pub fn is_running(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_finished())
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

        Ok(Subscription { running, handle: Some(handle), detach: false })
    }

    /// Streams every update of `metric` (the whole value, as JSON) to
    /// `callback`, from Firebase's REST event stream. Registers the metric's
    /// subscription, reconnects after errors (backing off up to 30 s) and
    /// when the token is revoked or expires, and runs until the returned
    /// handle is stopped or dropped.
    pub fn stream_metric<F>(&self, metric: Metric, callback: F) -> Result<Subscription, NeurosityError>
    where
        F: FnMut(serde_json::Value) + Send + 'static,
    {
        if !self.is_authenticated() {
            return Err(NeurosityError::NotAuthenticated);
        }
        self.subscribe_metric(metric)?;
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        let client = self.clone();
        let path = metric.path();
        let handle = std::thread::Builder::new()
            .name("neurosity-stream".into())
            .spawn(move || stream_loop(client, path, flag, callback))
            .map_err(|e| NeurosityError::ApiError(e.to_string()))?;
        Ok(Subscription { running, handle: Some(handle), detach: true })
    }

    /// [`stream_metric`](Self::stream_metric) for raw EEG: every epoch
    /// (`data[channel][sample]`, with its start time and rate in `info`).
    pub fn stream_brainwaves_raw<F>(&self, mut callback: F) -> Result<Subscription, NeurosityError>
    where
        F: FnMut(BrainwaveData) + Send + 'static,
    {
        self.stream_metric(Metric::BrainwavesRaw, move |v| match serde_json::from_value(v) {
            Ok(epoch) => callback(epoch),
            Err(e) => log::warn!("unexpected raw EEG payload: {e}"),
        })
    }
}

// ── Event stream ──────────────────────────────────────────────────────────────

/// One event of Firebase's REST event stream.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SseEvent {
    /// `put` / `patch` of `data` at `path` (relative to the stream).
    Update { patch: bool, path: String, data: serde_json::Value },
    KeepAlive,
    /// The server cancelled the stream (permissions changed).
    Cancel,
    /// The token expired or was revoked: reconnect with a fresh one.
    AuthRevoked,
}

/// Parses one event from its `event:` and `data:` lines.
pub(crate) fn parse_sse(event: &str, data: &str) -> Option<SseEvent> {
    match event {
        "put" | "patch" => {
            let v: serde_json::Value = serde_json::from_str(data).ok()?;
            Some(SseEvent::Update {
                patch: event == "patch",
                path: v.get("path")?.as_str()?.to_string(),
                data: v.get("data").cloned().unwrap_or(serde_json::Value::Null),
            })
        }
        "keep-alive" => Some(SseEvent::KeepAlive),
        "cancel" => Some(SseEvent::Cancel),
        "auth_revoked" => Some(SseEvent::AuthRevoked),
        _ => None,
    }
}

/// Applies a `put` or `patch` at `path` to the locally held value.
pub(crate) fn apply_update(value: &mut serde_json::Value, patch: bool, path: &str, data: serde_json::Value) {
    let mut target = value;
    for key in path.split('/').filter(|k| !k.is_empty()) {
        if !target.is_object() {
            *target = serde_json::Value::Object(Default::default());
        }
        target = target.as_object_mut().expect("object").entry(key.to_string()).or_insert(serde_json::Value::Null);
    }
    match (patch, data) {
        (true, serde_json::Value::Object(fields)) => {
            if !target.is_object() {
                *target = serde_json::Value::Object(Default::default());
            }
            let obj = target.as_object_mut().expect("object");
            for (k, v) in fields {
                if v.is_null() { obj.remove(&k); } else { obj.insert(k, v); }
            }
        }
        (_, data) => *target = data,
    }
}

fn stream_loop<F>(client: NeurosityClient, path: String, running: Arc<AtomicBool>, mut callback: F)
where
    F: FnMut(serde_json::Value),
{
    let mut backoff = Duration::from_secs(1);
    let mut value = serde_json::Value::Null;
    while running.load(Ordering::SeqCst) {
        let (request, token) = match client.stream_request(&path) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("neurosity stream: {e}");
                std::thread::sleep(backoff);
                backoff = (backoff * 2).min(Duration::from_secs(30));
                continue;
            }
        };
        let reader = match request.call() {
            Ok(resp) => std::io::BufReader::new(resp.into_reader()),
            Err(e) => {
                let e = crate::client::http_err(e, &token);
                log::warn!("neurosity stream: {e}");
                if matches!(e, NeurosityError::AuthFailed(_)) {
                    let _ = client.refresh();
                }
                std::thread::sleep(backoff);
                backoff = (backoff * 2).min(Duration::from_secs(30));
                continue;
            }
        };
        backoff = Duration::from_secs(1);
        let mut event = String::new();
        for line in reader.lines() {
            if !running.load(Ordering::SeqCst) {
                return;
            }
            let Ok(line) = line else { break };
            if let Some(e) = line.strip_prefix("event:") {
                event = e.trim().to_string();
                continue;
            }
            let Some(data) = line.strip_prefix("data:") else { continue };
            match parse_sse(&event, data.trim()) {
                Some(SseEvent::Update { patch, path, data }) => {
                    apply_update(&mut value, patch, &path, data);
                    if !value.is_null() {
                        let v = value.clone();
                        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(v))).is_err() {
                            log::error!("the neurosity stream callback panicked; the panic was contained");
                        }
                    }
                }
                Some(SseEvent::AuthRevoked) => {
                    let _ = client.refresh();
                    break;
                }
                Some(SseEvent::Cancel) => {
                    log::warn!("neurosity stream cancelled by the server");
                    break;
                }
                Some(SseEvent::KeepAlive) | None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn events_parse_and_apply() {
        let e = parse_sse("put", r#"{"path":"/","data":{"data":[[1.0]],"info":{"samplingRate":256}}}"#).unwrap();
        let mut v = serde_json::Value::Null;
        let SseEvent::Update { patch, path, data } = e else { panic!() };
        apply_update(&mut v, patch, &path, data);
        assert_eq!(v["info"]["samplingRate"], 256);
        apply_update(&mut v, true, "/info", json!({ "startTime": 5 }));
        assert_eq!((v["info"]["samplingRate"].as_u64(), v["info"]["startTime"].as_u64()), (Some(256), Some(5)));
        apply_update(&mut v, false, "/data", json!([[2.0]]));
        assert_eq!(v["data"][0][0], 2.0);
        assert_eq!(parse_sse("keep-alive", "null"), Some(SseEvent::KeepAlive));
        assert_eq!(parse_sse("auth_revoked", "\"credential is no longer valid\""), Some(SseEvent::AuthRevoked));
    }
}
