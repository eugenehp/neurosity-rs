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

/// Firebase configuration for Neurosity Cloud.
pub const FIREBASE_API_KEY: &str = "AIzaSyB4GxhK3AwBkaEKQWMGPWb8gRAXyOYIAj8";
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
}

/// Device status.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceStatus {
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub charging: bool,
    #[serde(default)]
    pub battery: f64,
    #[serde(default)]
    pub sleepmode: bool,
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
#[derive(Debug, Clone, Serialize, Deserialize)]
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
}

/// Signal quality per channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalQuality {
    #[serde(flatten)]
    pub channels: std::collections::HashMap<String, f64>,
}

/// Calm score.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalmScore {
    #[serde(default)]
    pub probability: f64,
}

/// Focus score.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusScore {
    #[serde(default)]
    pub probability: f64,
}

/// Accelerometer data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccelerometerData {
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
