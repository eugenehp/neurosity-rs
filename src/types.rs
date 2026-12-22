//! Types for the Neurosity API.

use serde::{Deserialize, Serialize};

/// Crown sampling rate (Hz).
pub const CROWN_SAMPLING_RATE: u32 = 256;

/// Notion sampling rate (Hz).
pub const NOTION_SAMPLING_RATE: u32 = 250;

/// Number of EEG channels on Crown.
pub const CROWN_CHANNELS: usize = 8;

/// Number of EEG channels on Notion.
pub const NOTION_CHANNELS: usize = 8;

/// Crown channel names (10-20 system).
pub const CROWN_CHANNEL_NAMES: [&str; 8] = ["CP3", "C3", "F5", "PO3", "PO4", "F6", "C4", "CP4"];

/// Notion channel names (10-20 system).
pub const NOTION_CHANNEL_NAMES: [&str; 8] = ["CP5", "F5", "C3", "CP3", "CP6", "F6", "C4", "CP4"];

/// Firebase configuration for Neurosity Cloud — the production web
/// configuration the official SDK ships (`src/api/firebase/config.ts`).
pub const FIREBASE_API_KEY: &str = "AIzaSyB0TkZ83Fj0CIzn8AAmE-Osc92s3ER8hy8";
pub const FIREBASE_AUTH_DOMAIN: &str = "neurosity-device.firebaseapp.com";
pub const FIREBASE_DATABASE_URL: &str = "https://neurosity-device.firebaseio.com";

/// Device information.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub device_id: String,
    #[serde(default)]
    pub device_nickname: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub model_name: String,
    #[serde(default)]
    pub model_version: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub operating_system: String,
    #[serde(default)]
    pub channels: u32,
    #[serde(default)]
    pub sampling_rate: u32,
    /// The device's own channel order.
    #[serde(default)]
    pub channel_names: Vec<String>,
    #[serde(default)]
    pub os_version: String,
    #[serde(default)]
    pub api_version: String,
    #[serde(default)]
    pub emulator: bool,
}

/// Device status.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatus {
    /// `online`, `offline`, `updating`, `booting` or `shuttingOff`.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub charging: bool,
    #[serde(default)]
    pub battery: f64,
    /// The device sends `sleepMode`.
    #[serde(default, rename = "sleepMode", alias = "sleepmode")]
    pub sleepmode: bool,
    /// `updating` or `charging` while in sleep mode.
    #[serde(default)]
    pub sleep_mode_reason: Option<String>,
    /// Milliseconds since the epoch.
    #[serde(default)]
    pub last_heartbeat: u64,
    #[serde(default)]
    pub ssid: String,
}

/// Raw brainwave data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrainwaveData {
    #[serde(default)]
    pub data: Vec<Vec<f64>>,
    #[serde(default)]
    pub info: BrainwaveInfo,
}

/// Brainwave stream info.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrainwaveInfo {
    #[serde(default)]
    pub channel_names: Vec<String>,
    #[serde(default)]
    pub sampling_rate: u32,
    #[serde(default)]
    pub start_time: u64,
}

/// Power by band data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PowerByBand {
    #[serde(default)]
    pub gamma: Vec<f64>,
    #[serde(default)]
    pub beta: Vec<f64>,
    #[serde(default)]
    pub alpha: Vec<f64>,
    #[serde(default)]
    pub theta: Vec<f64>,
    #[serde(default)]
    pub delta: Vec<f64>,
    #[serde(default)]
    pub info: BrainwaveInfo,
}

/// One channel's signal quality.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelQuality {
    #[serde(default)]
    pub standard_deviation: f64,
    /// `great`, `good`, `bad` or `noContact`.
    #[serde(default)]
    pub status: String,
}

/// Signal quality per channel name.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalQuality {
    #[serde(flatten)]
    pub channels: std::collections::HashMap<String, ChannelQuality>,
}

/// Calm score.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CalmScore {
    #[serde(default)]
    pub probability: f64,
    #[serde(default)]
    pub label: String,
    /// Milliseconds since the epoch.
    #[serde(default)]
    pub timestamp: u64,
}

/// Focus score.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FocusScore {
    #[serde(default)]
    pub probability: f64,
    #[serde(default)]
    pub label: String,
    /// Milliseconds since the epoch.
    #[serde(default)]
    pub timestamp: u64,
}

/// Accelerometer data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccelerometerData {
    /// Milliseconds since the epoch.
    #[serde(default)]
    pub timestamp: u64,
    #[serde(default)]
    pub acceleration: f64,
    #[serde(default)]
    pub inclination: f64,
    #[serde(default)]
    pub orientation: f64,
    #[serde(default)]
    pub pitch: f64,
    #[serde(default)]
    pub roll: f64,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub z: f64,
}

/// Authentication credentials.
#[derive(Debug, Clone)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

#[cfg(test)]
mod payload_tests {
    use super::*;

    #[test]
    fn sdk_shaped_payloads_parse() {
        let st: DeviceStatus = serde_json::from_value(serde_json::json!({
            "state": "online", "charging": false, "battery": 80, "sleepMode": true,
            "sleepModeReason": null, "lastHeartbeat": 1, "ssid": "x"
        })).unwrap();
        assert!(st.sleepmode);
        let q: SignalQuality = serde_json::from_value(serde_json::json!({
            "CP3": { "standardDeviation": 3.5, "status": "good" }
        })).unwrap();
        assert_eq!(q.channels["CP3"].status, "good");
        let raw: BrainwaveData = serde_json::from_value(serde_json::json!({
            "data": [[1.0, 2.0], [3.0, 4.0]],
            "info": { "samplingRate": 256, "startTime": 1700000000000u64, "channelNames": ["CP3", "C3"] }
        })).unwrap();
        assert_eq!((raw.info.sampling_rate, raw.data[1][1]), (256, 4.0));
    }
}
