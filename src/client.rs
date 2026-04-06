//! Neurosity Cloud API client.
//!
//! Authenticates via Firebase Auth and reads data from Firebase RTDB.
//! Matches the official Python/JS SDK API surface.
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

use crate::error::NeurosityError;
use crate::types::*;

/// Neurosity Cloud API client.
#[derive(Clone)]
pub struct NeurosityClient {
    device_id: String,
    id_token:  Option<String>,
    user_id:   Option<String>,
}

impl NeurosityClient {
    // ── Static methods ───────────────────────────────────────────────────

    /// Create a new client for the given device ID.
    pub fn new(device_id: &str) -> Self {
        NeurosityClient {
            device_id: device_id.to_string(),
            id_token:  None,
            user_id:   None,
        }
    }

    // ── Instance methods ─────────────────────────────────────────────────

    /// Authenticate with email and password via Firebase Auth REST API.
    pub fn login(&mut self, credentials: &Credentials) -> Result<(), NeurosityError> {
        let url = format!(
            "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={}",
            FIREBASE_API_KEY
        );
        let body = serde_json::json!({
            "email":             credentials.email,
            "password":          credentials.password,
            "returnSecureToken": true,
        });
        let resp = ureq::post(&url)
            .send_json(&body)
            .map_err(|e| NeurosityError::AuthFailed(e.to_string()))?;
        let json: serde_json::Value = resp
            .into_json()
            .map_err(|e| NeurosityError::Json(e.to_string()))?;
        self.id_token = json["idToken"].as_str().map(String::from);
        self.user_id  = json["localId"].as_str().map(String::from);
        if self.id_token.is_none() {
            return Err(NeurosityError::AuthFailed("No token in response".into()));
        }
        log::info!("Authenticated as user {}", self.user_id.as_deref().unwrap_or("?"));
        Ok(())
    }

    /// Returns `true` if the client holds a valid Firebase ID token.
    pub fn is_authenticated(&self) -> bool {
        self.id_token.is_some()
    }

    /// Get device info (model, channels, sampling rate, nickname).
    pub fn get_info(&self) -> Result<DeviceInfo, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/info", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Get device status (state, battery level, sleep mode).
    pub fn get_status(&self) -> Result<DeviceStatus, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/status", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Read a snapshot of raw multi-channel brainwave data.
    pub fn brainwaves_raw(&self) -> Result<BrainwaveData, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/brainwaves/raw", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Read δ/θ/α/β/γ band powers (one value per EEG channel per band).
    pub fn brainwaves_power_by_band(&self) -> Result<PowerByBand, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/brainwaves/powerByBand", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Read per-channel signal quality (contact quality, 0–1).
    pub fn signal_quality(&self) -> Result<SignalQuality, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/signalQuality", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Read the calm score (probability 0–1).
    pub fn calm(&self) -> Result<CalmScore, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/calm", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Read the focus score (probability 0–1).
    pub fn focus(&self) -> Result<FocusScore, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/focus", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    /// Read accelerometer data (X/Y/Z).
    pub fn accelerometer(&self) -> Result<AccelerometerData, NeurosityError> {
        let data = self.db_get(&format!("devices/{}/accelerometer", self.device_id))?;
        serde_json::from_value(data).map_err(|e| NeurosityError::Json(e.to_string()))
    }

    // ── Convenience methods ──────────────────────────────────────────────

    /// Write a labelled event marker to the device's RTDB node.
    pub fn add_marker(&self, label: &str) -> Result<(), NeurosityError> {
        let token = self.token()?;
        let url   = format!(
            "{}/devices/{}/markers.json?auth={}",
            FIREBASE_DATABASE_URL, self.device_id, token
        );
        let body = serde_json::json!({
            "label":     label,
            "timestamp": { ".sv": "timestamp" },
        });
        ureq::post(&url)
            .send_json(&body)
            .map_err(|e| NeurosityError::ApiError(e.to_string()))?;
        Ok(())
    }

    // ── Internal ─────────────────────────────────────────────────────────

    fn token(&self) -> Result<&str, NeurosityError> {
        self.id_token.as_deref().ok_or(NeurosityError::NotAuthenticated)
    }

    fn db_get(&self, path: &str) -> Result<serde_json::Value, NeurosityError> {
        let token = self.token()?;
        let url   = format!("{}/{}.json?auth={}", FIREBASE_DATABASE_URL, path, token);
        let resp  = ureq::get(&url)
            .call()
            .map_err(|e| NeurosityError::Http(e.to_string()))?;
        resp.into_json().map_err(|e| NeurosityError::Json(e.to_string()))
    }
}
