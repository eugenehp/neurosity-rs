//! Neurosity Cloud API client.
//!
//! Authenticates via Firebase Auth and reads data from the Firebase Realtime
//! Database the way the official SDK does: metrics flow only while a
//! subscription for them is registered under the device
//! (`devices/{id}/subscriptions/{sid}`), and arrive under
//! `devices/{id}/metrics/{metric}[/{label}]`. The client registers those
//! subscriptions on first use and removes them when the last clone of it is
//! dropped (or on [`NeurosityClient::close`]).
//!
//! The ID token is refreshed before it expires (Firebase tokens live one
//! hour), and once more if the database answers 401. Every request has
//! connect and read timeouts, and tokens are stripped from error messages.
//!
//! ```rust,ignore
//! use neurosity::prelude::*;
//!
//! let mut client = NeurosityClient::new("your-device-id");
//! client.login(&Credentials {
//!     email:    "you@example.com".into(),
//!     password: "secret".into(),
//! })?;
//!
//! let info = client.get_info()?;
//! println!("{} ({} Hz)", info.device_nickname, info.sampling_rate);
//!
//! let focus = client.focus()?;
//! println!("Focus: {:.1}%", focus.probability * 100.0);
//! ```

// ureq 2's `Error` is large; the closures here only pass it straight on.
#![allow(clippy::result_large_err)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;

use crate::error::NeurosityError;
use crate::types::*;

/// Connect timeout for every request.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Read timeout for ordinary requests.
pub const READ_TIMEOUT: Duration = Duration::from_secs(20);
/// Read timeout for event streams: Firebase sends a keep-alive every 30 s.
pub const STREAM_READ_TIMEOUT: Duration = Duration::from_secs(75);
/// Refresh the token this long before it expires.
const REFRESH_MARGIN: Duration = Duration::from_secs(120);

// ── Metrics ───────────────────────────────────────────────────────────────────

/// A cloud metric, as the official SDK subscribes to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Metric {
    /// Filtered raw EEG epochs (`brainwaves/raw`).
    BrainwavesRaw,
    /// Unfiltered raw EEG epochs (`brainwaves/rawUnfiltered`).
    BrainwavesRawUnfiltered,
    /// Band powers (`brainwaves/powerByBand`).
    PowerByBand,
    /// Power spectral density (`brainwaves/psd`).
    Psd,
    /// Focus score (`awareness/focus`).
    Focus,
    /// Calm score (`awareness/calm`).
    Calm,
    /// Per-channel signal quality (`signalQuality`).
    SignalQuality,
    /// Accelerometer (`accelerometer`).
    Accelerometer,
}

impl Metric {
    /// `(metric, labels, atomic)` as the SDK registers it.
    pub fn spec(self) -> (&'static str, &'static [&'static str], bool) {
        match self {
            Metric::BrainwavesRaw => ("brainwaves", &["raw"], false),
            Metric::BrainwavesRawUnfiltered => ("brainwaves", &["rawUnfiltered"], false),
            Metric::PowerByBand => ("brainwaves", &["powerByBand"], false),
            Metric::Psd => ("brainwaves", &["psd"], false),
            Metric::Focus => ("awareness", &["focus"], false),
            Metric::Calm => ("awareness", &["calm"], false),
            Metric::SignalQuality => (
                "signalQuality",
                &["CP6", "F6", "C4", "CP4", "CP3", "F5", "C3", "CP5"],
                true,
            ),
            Metric::Accelerometer => (
                "accelerometer",
                &["timestamp", "acceleration", "inclination", "orientation", "pitch", "roll", "x", "y", "z"],
                true,
            ),
        }
    }

    /// Where the device publishes it, under `devices/{id}/`.
    pub fn path(self) -> String {
        let (metric, labels, atomic) = self.spec();
        if atomic {
            format!("metrics/{metric}")
        } else {
            format!("metrics/{metric}/{}", labels[0])
        }
    }
}

// ── Client ────────────────────────────────────────────────────────────────────

#[derive(Clone)]
struct Session {
    id_token: String,
    refresh_token: String,
    user_id: String,
    expires_at: Instant,
}

struct Inner {
    device_id: String,
    agent: ureq::Agent,
    stream_agent: ureq::Agent,
    client_id: String,
    session: Mutex<Option<Session>>,
    /// The registered metric subscriptions, by metric → subscription id.
    subscriptions: Mutex<BTreeMap<Metric, String>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// Neurosity Cloud API client. Clones share the session and subscriptions.
#[derive(Clone)]
pub struct NeurosityClient {
    inner: Arc<Inner>,
}

impl NeurosityClient {
    // ── Static methods ───────────────────────────────────────────────────

    /// Create a new client for the given device ID.
    pub fn new(device_id: &str) -> Self {
        let agent = |read| {
            ureq::AgentBuilder::new()
                .timeout_connect(CONNECT_TIMEOUT)
                .timeout_read(read)
                .timeout_write(READ_TIMEOUT)
                .build()
        };
        NeurosityClient {
            inner: Arc::new(Inner {
                device_id: device_id.to_string(),
                agent: agent(READ_TIMEOUT),
                stream_agent: agent(STREAM_READ_TIMEOUT),
                client_id: push_id(),
                session: Mutex::new(None),
                subscriptions: Mutex::new(BTreeMap::new()),
            }),
        }
    }

    /// The device this client reads.
    pub fn device_id(&self) -> &str {
        &self.inner.device_id
    }

    // ── Instance methods ─────────────────────────────────────────────────

    /// Authenticate with email and password via Firebase Auth REST API.
    pub fn login(&mut self, credentials: &Credentials) -> Result<(), NeurosityError> {
        let url = format!(
            "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={FIREBASE_API_KEY}"
        );
        let body = serde_json::json!({
            "email":             credentials.email,
            "password":          credentials.password,
            "returnSecureToken": true,
        });
        let json: serde_json::Value = self
            .inner
            .agent
            .post(&url)
            .send_json(&body)
            .map_err(|e| NeurosityError::AuthFailed(redact_err(e, &[&credentials.password])))?
            .into_json()
            .map_err(|e| NeurosityError::Json(e.to_string()))?;
        let session = session_from(
            json["idToken"].as_str(),
            json["refreshToken"].as_str(),
            json["localId"].as_str(),
            &json["expiresIn"],
        )
        .ok_or_else(|| NeurosityError::AuthFailed("No token in response".into()))?;
        log::info!("Authenticated as user {}", session.user_id);
        *self.inner.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
        // Announce this client, as the SDK does on connect.
        let _ = self.put(&format!("clients/{}", self.inner.client_id), &serde_json::json!({ ".sv": "timestamp" }));
        Ok(())
    }

    /// Returns `true` if the client holds a Firebase ID token.
    pub fn is_authenticated(&self) -> bool {
        self.inner.session.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    /// Exchanges the refresh token for a new ID token now.
    pub fn refresh(&self) -> Result<(), NeurosityError> {
        let refresh_token = self
            .inner
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|s| s.refresh_token.clone())
            .ok_or(NeurosityError::NotAuthenticated)?;
        let url = format!("https://securetoken.googleapis.com/v1/token?key={FIREBASE_API_KEY}");
        let json: serde_json::Value = self
            .inner
            .agent
            .post(&url)
            .send_form(&[("grant_type", "refresh_token"), ("refresh_token", &refresh_token)])
            .map_err(|e| NeurosityError::AuthFailed(redact_err(e, &[&refresh_token])))?
            .into_json()
            .map_err(|e| NeurosityError::Json(e.to_string()))?;
        let session = session_from(
            json["id_token"].as_str(),
            json["refresh_token"].as_str(),
            json["user_id"].as_str(),
            &json["expires_in"],
        )
        .ok_or_else(|| NeurosityError::AuthFailed("No token in refresh response".into()))?;
        log::debug!("Neurosity token refreshed");
        *self.inner.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
        Ok(())
    }

    /// Get device info (model, channels, sampling rate, nickname).
    pub fn get_info(&self) -> Result<DeviceInfo, NeurosityError> {
        self.get_as("info")
    }

    /// Get device status (state, battery level, sleep mode).
    pub fn get_status(&self) -> Result<DeviceStatus, NeurosityError> {
        self.get_as("status")
    }

    /// The latest raw EEG epoch (subscribes to it on first use). For every
    /// sample, use [`NeurosityClient::stream_metric`] instead.
    pub fn brainwaves_raw(&self) -> Result<BrainwaveData, NeurosityError> {
        self.metric_as(Metric::BrainwavesRaw)
    }

    /// Read δ/θ/α/β/γ band powers (one value per EEG channel per band).
    pub fn brainwaves_power_by_band(&self) -> Result<PowerByBand, NeurosityError> {
        self.metric_as(Metric::PowerByBand)
    }

    /// Read per-channel signal quality.
    pub fn signal_quality(&self) -> Result<SignalQuality, NeurosityError> {
        self.metric_as(Metric::SignalQuality)
    }

    /// Read the calm score (probability 0–1).
    pub fn calm(&self) -> Result<CalmScore, NeurosityError> {
        self.metric_as(Metric::Calm)
    }

    /// Read the focus score (probability 0–1).
    pub fn focus(&self) -> Result<FocusScore, NeurosityError> {
        self.metric_as(Metric::Focus)
    }

    /// Read accelerometer data.
    pub fn accelerometer(&self) -> Result<AccelerometerData, NeurosityError> {
        self.metric_as(Metric::Accelerometer)
    }

    // ── Convenience methods ──────────────────────────────────────────────

    /// Write a labelled event marker to the device's RTDB node.
    pub fn add_marker(&self, label: &str) -> Result<(), NeurosityError> {
        let body = serde_json::json!({
            "label":     label,
            "timestamp": { ".sv": "timestamp" },
        });
        self.with_auth(|token| {
            let url = self.url("markers", token);
            self.inner.agent.post(&url).send_json(&body).map(drop)
        })
    }

    /// Registers the subscription that makes the device publish `metric`
    /// (once per client; later calls are no-ops).
    pub fn subscribe_metric(&self, metric: Metric) -> Result<(), NeurosityError> {
        if self.inner.subscriptions.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&metric) {
            return Ok(());
        }
        let (name, labels, atomic) = metric.spec();
        let id = push_id();
        let body = serde_json::json!({
            "id":         id,
            "clientId":   self.inner.client_id,
            "metric":     name,
            "labels":     labels,
            "atomic":     atomic,
            "serverType": "firebase",
        });
        self.put(&format!("subscriptions/{id}"), &body)?;
        self.inner.subscriptions.lock().unwrap_or_else(|e| e.into_inner()).insert(metric, id);
        Ok(())
    }

    /// Removes the subscriptions and the client entry from the database.
    /// Also done when the last clone is dropped.
    pub fn close(&self) {
        self.inner.cleanup();
    }

    // ── Internal ─────────────────────────────────────────────────────────

    fn url(&self, path: &str, token: &str) -> String {
        format!("{FIREBASE_DATABASE_URL}/devices/{}/{path}.json?auth={token}", self.inner.device_id)
    }

    /// A current ID token, refreshed when it is about to expire.
    pub(crate) fn token(&self) -> Result<String, NeurosityError> {
        let stale = {
            let s = self.inner.session.lock().unwrap_or_else(|e| e.into_inner());
            let s = s.as_ref().ok_or(NeurosityError::NotAuthenticated)?;
            s.expires_at.saturating_duration_since(Instant::now()) < REFRESH_MARGIN
        };
        if stale {
            self.refresh()?;
        }
        self.inner
            .session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|s| s.id_token.clone())
            .ok_or(NeurosityError::NotAuthenticated)
    }

    /// Runs `call` with a token; on 401 refreshes once and retries. Errors
    /// never carry the token.
    fn with_auth<T>(&self, call: impl Fn(&str) -> Result<T, ureq::Error>) -> Result<T, NeurosityError> {
        let token = self.token()?;
        match call(&token) {
            Err(ureq::Error::Status(401, _)) => {
                self.refresh()?;
                let token = self.token()?;
                call(&token).map_err(|e| http_err(e, &token))
            }
            r => r.map_err(|e| http_err(e, &token)),
        }
    }

    fn get_value(&self, path: &str) -> Result<serde_json::Value, NeurosityError> {
        self.with_auth(|token| self.inner.agent.get(&self.url(path, token)).call())?
            .into_json()
            .map_err(|e| NeurosityError::Json(e.to_string()))
    }

    fn get_as<T: DeserializeOwned>(&self, path: &str) -> Result<T, NeurosityError> {
        let v = self.get_value(path)?;
        if v.is_null() {
            return Err(NeurosityError::ApiError(format!("no data at {path} (is the device online?)")));
        }
        serde_json::from_value(v).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    fn metric_as<T: DeserializeOwned>(&self, metric: Metric) -> Result<T, NeurosityError> {
        self.subscribe_metric(metric)?;
        self.get_as(&metric.path())
    }

    fn put(&self, path: &str, body: &serde_json::Value) -> Result<(), NeurosityError> {
        self.with_auth(|token| self.inner.agent.put(&self.url(path, token)).send_json(body).map(drop))
    }

    /// A streaming request for `path`, and the token it carries, for
    /// [`crate::stream`].
    pub(crate) fn stream_request(&self, path: &str) -> Result<(ureq::Request, String), NeurosityError> {
        let token = self.token()?;
        let req = self
            .inner
            .stream_agent
            .get(&self.url(path, &token))
            .set("Accept", "text/event-stream");
        Ok((req, token))
    }
}

impl Inner {
    fn cleanup(&self) {
        let token = match self.session.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(s) => s.id_token.clone(),
            None => return,
        };
        let subs: Vec<String> =
            std::mem::take(&mut *self.subscriptions.lock().unwrap_or_else(|e| e.into_inner())).into_values().collect();
        let delete = |path: String| {
            let url = format!("{FIREBASE_DATABASE_URL}/devices/{}/{path}.json?auth={token}", self.device_id);
            let _ = self.agent.delete(&url).call();
        };
        for id in subs {
            delete(format!("subscriptions/{id}"));
        }
        delete(format!("clients/{}", self.client_id));
    }
}

fn session_from(
    id_token: Option<&str>,
    refresh_token: Option<&str>,
    user_id: Option<&str>,
    expires_in: &serde_json::Value,
) -> Option<Session> {
    let secs = expires_in
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| expires_in.as_u64())
        .unwrap_or(3600);
    Some(Session {
        id_token: id_token?.to_string(),
        refresh_token: refresh_token?.to_string(),
        user_id: user_id.unwrap_or("?").to_string(),
        expires_at: Instant::now() + Duration::from_secs(secs),
    })
}

/// `text` with every secret replaced by `<redacted>`.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    secrets
        .iter()
        .filter(|s| s.len() >= 8)
        .fold(text.to_string(), |t, s| t.replace(s, "<redacted>"))
}

fn redact_err(e: ureq::Error, secrets: &[&str]) -> String {
    let msg = match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            format!("status {code}: {}", body.chars().take(300).collect::<String>())
        }
        ureq::Error::Transport(t) => t.to_string(),
    };
    redact(&msg, secrets)
}

pub(crate) fn http_err(e: ureq::Error, token: &str) -> NeurosityError {
    match e {
        ureq::Error::Status(401, _) => NeurosityError::AuthFailed("token rejected (401)".into()),
        e => NeurosityError::Http(redact_err(e, &[token])),
    }
}

/// A Firebase-style push id: time-ordered, 20 characters.
pub(crate) fn push_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    const CHARS: &[u8] = b"-0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz";
    let mut now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let mut id = [0u8; 20];
    for i in (0..8).rev() {
        id[i] = CHARS[(now % 64) as usize];
        now /= 64;
    }
    let mut r = 0u64;
    for (i, c) in id.iter_mut().enumerate().skip(8) {
        if i == 8 || i == 15 {
            let mut h = RandomState::new().build_hasher();
            h.write_u64(r);
            r = h.finish();
        }
        *c = CHARS[(r % 64) as usize];
        r /= 64;
    }
    String::from_utf8_lossy(&id).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_paths_match_the_sdk() {
        assert_eq!(Metric::BrainwavesRaw.path(), "metrics/brainwaves/raw");
        assert_eq!(Metric::PowerByBand.path(), "metrics/brainwaves/powerByBand");
        assert_eq!(Metric::Focus.path(), "metrics/awareness/focus");
        assert_eq!(Metric::Calm.path(), "metrics/awareness/calm");
        assert_eq!(Metric::SignalQuality.path(), "metrics/signalQuality");
        assert_eq!(Metric::Accelerometer.path(), "metrics/accelerometer");
    }

    #[test]
    fn secrets_are_redacted() {
        let t = "eyJhbGciOiJSUzI1NiIsImtpZCI6IjEifQ";
        let s = redact(&format!("https://x.firebaseio.com/a.json?auth={t}: status 500"), &[t]);
        assert!(!s.contains(t) && s.contains("auth=<redacted>"));
        assert_eq!(redact("short", &["abc"]), "short");
    }

    #[test]
    fn push_ids_are_unique_and_firebase_shaped() {
        let a = push_id();
        let b = push_id();
        assert_eq!(a.len(), 20);
        assert_ne!(a, b);
    }

    #[test]
    fn sessions_parse_string_expiry() {
        let s = session_from(Some("i"), Some("r"), Some("u"), &serde_json::json!("3600")).unwrap();
        assert!(s.expires_at > Instant::now() + Duration::from_secs(3500));
        assert!(session_from(None, Some("r"), None, &serde_json::Value::Null).is_none());
    }
}
