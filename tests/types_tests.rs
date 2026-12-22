//! Type constant, serde, and Default tests (no hardware or network required).
use neurosity::types::*;

// ── Sampling rates and channel counts ────────────────────────────────────────

#[test] fn test_crown_sampling_rate()  { assert_eq!(CROWN_SAMPLING_RATE, 256); }
#[test] fn test_notion_sampling_rate() { assert_eq!(NOTION_SAMPLING_RATE, 250); }
#[test] fn test_crown_channels()       { assert_eq!(CROWN_CHANNELS, 8); }
#[test] fn test_notion_channels()      { assert_eq!(NOTION_CHANNELS, 8); }

// ── Channel names ─────────────────────────────────────────────────────────────

#[test] fn test_crown_channel_names() {
    assert_eq!(CROWN_CHANNEL_NAMES, ["CP3", "C3", "F5", "PO3", "PO4", "F6", "C4", "CP4"]);
}

#[test] fn test_notion_channel_names() {
    assert_eq!(NOTION_CHANNEL_NAMES, ["CP5", "F5", "C3", "CP3", "CP6", "F6", "C4", "CP4"]);
}

#[test] fn test_crown_channel_names_len()  { assert_eq!(CROWN_CHANNEL_NAMES.len(),  8); }
#[test] fn test_notion_channel_names_len() { assert_eq!(NOTION_CHANNEL_NAMES.len(), 8); }

// ── Firebase configuration ───────────────────────────────────────────────────

#[test] fn test_firebase_api_key_nonempty() { assert!(!FIREBASE_API_KEY.is_empty()); }
#[test] fn test_firebase_url_scheme()       { assert!(FIREBASE_DATABASE_URL.starts_with("https://")); }
#[test] fn test_firebase_url_domain()       { assert!(FIREBASE_DATABASE_URL.ends_with(".firebaseio.com")); }
#[test] fn test_firebase_auth_domain()      { assert!(FIREBASE_AUTH_DOMAIN.ends_with(".firebaseapp.com")); }

// ── DeviceInfo ────────────────────────────────────────────────────────────────

#[test] fn test_device_info_deserialize() {
    let json = r#"{
        "deviceId":"abc123","deviceNickname":"My Crown",
        "model":"crown","modelName":"Crown","modelVersion":"1.0",
        "manufacturer":"Neurosity","operatingSystem":"linux",
        "channels":8,"samplingRate":256
    }"#;
    let info: DeviceInfo = serde_json::from_str(json).unwrap();
    assert_eq!(info.device_id,       "abc123");
    assert_eq!(info.device_nickname, "My Crown");
    assert_eq!(info.model,           "crown");
    assert_eq!(info.model_name,      "Crown");
    assert_eq!(info.channels,        8);
    assert_eq!(info.sampling_rate,   256);
}

#[test] fn test_device_info_default() {
    let d = DeviceInfo::default();
    assert!(d.device_id.is_empty());
    assert_eq!(d.channels, 0);
    assert_eq!(d.sampling_rate, 0);
}

#[test] fn test_device_info_partial_deserialize() {
    // fields with #[serde(default)] should still work when absent
    let json = r#"{"deviceId":"x"}"#;
    let info: DeviceInfo = serde_json::from_str(json).unwrap();
    assert_eq!(info.device_id, "x");
    assert_eq!(info.channels, 0);
}

// ── DeviceStatus ──────────────────────────────────────────────────────────────

#[test] fn test_device_status_deserialize() {
    let json = r#"{"state":"online","charging":false,"battery":85.0,"sleepmode":false}"#;
    let s: DeviceStatus = serde_json::from_str(json).unwrap();
    assert_eq!(s.state,   "online");
    assert_eq!(s.battery, 85.0);
    assert!(!s.charging);
    assert!(!s.sleepmode);
}

#[test] fn test_device_status_default() {
    let s = DeviceStatus::default();
    assert!(s.state.is_empty());
    assert_eq!(s.battery, 0.0);
}

// ── FocusScore / CalmScore ────────────────────────────────────────────────────

#[test] fn test_focus_deserialize() {
    let f: FocusScore = serde_json::from_str(r#"{"probability":0.75}"#).unwrap();
    assert!((f.probability - 0.75).abs() < 1e-9);
}

#[test] fn test_calm_deserialize() {
    let c: CalmScore = serde_json::from_str(r#"{"probability":0.82}"#).unwrap();
    assert!((c.probability - 0.82).abs() < 1e-9);
}

#[test] fn test_focus_zero() {
    let f: FocusScore = serde_json::from_str(r#"{"probability":0.0}"#).unwrap();
    assert_eq!(f.probability, 0.0);
}

// ── PowerByBand ───────────────────────────────────────────────────────────────

#[test] fn test_power_by_band_deserialize() {
    let json = r#"{"delta":[1.0,2.0],"theta":[3.0,4.0],"alpha":[5.0,6.0],"beta":[7.0,8.0],"gamma":[9.0,10.0]}"#;
    let p: PowerByBand = serde_json::from_str(json).unwrap();
    assert_eq!(p.delta, vec![1.0, 2.0]);
    assert_eq!(p.theta, vec![3.0, 4.0]);
    assert_eq!(p.alpha, vec![5.0, 6.0]);
    assert_eq!(p.beta,  vec![7.0, 8.0]);
    assert_eq!(p.gamma, vec![9.0, 10.0]);
}

#[test] fn test_power_by_band_empty_default() {
    let json = r#"{}"#;
    let p: PowerByBand = serde_json::from_str(json).unwrap();
    assert!(p.delta.is_empty());
    assert!(p.gamma.is_empty());
}

// ── BrainwaveData / BrainwaveInfo ─────────────────────────────────────────────

#[test] fn test_brainwave_data_deserialize() {
    let json = r#"{"data":[[1.0,2.0],[3.0,4.0]],"info":{"channelNames":["CP3","C3"],"samplingRate":256,"startTime":1000}}"#;
    let b: BrainwaveData = serde_json::from_str(json).unwrap();
    assert_eq!(b.data.len(), 2);
    assert_eq!(b.data[0], vec![1.0, 2.0]);
    assert_eq!(b.info.sampling_rate, 256);
    assert_eq!(b.info.channel_names, vec!["CP3", "C3"]);
    assert_eq!(b.info.start_time, 1000);
}

#[test] fn test_brainwave_info_default() {
    let info = BrainwaveInfo::default();
    assert!(info.channel_names.is_empty());
    assert_eq!(info.sampling_rate, 0);
    assert_eq!(info.start_time, 0);
}

// ── SignalQuality ─────────────────────────────────────────────────────────────

#[test] fn test_signal_quality_deserialize() {
    let json = r#"{"CP3":{"standardDeviation":3.5,"status":"good"},"C3":{"standardDeviation":40.0,"status":"bad"}}"#;
    let sq: SignalQuality = serde_json::from_str(json).unwrap();
    assert!((sq.channels["CP3"].standard_deviation - 3.5).abs() < 1e-9);
    assert_eq!(sq.channels["C3"].status, "bad");
}

// ── AccelerometerData ─────────────────────────────────────────────────────────

#[test] fn test_accelerometer_deserialize() {
    let json = r#"{"x":0.1,"y":-0.5,"z":9.8}"#;
    let a: AccelerometerData = serde_json::from_str(json).unwrap();
    assert!((a.x -  0.1).abs() < 1e-9);
    assert!((a.y - -0.5).abs() < 1e-9);
    assert!((a.z -  9.8).abs() < 1e-9);
}

// ── Credentials ───────────────────────────────────────────────────────────────

#[test] fn test_credentials_fields() {
    let c = Credentials { email: "a@b.com".into(), password: "pass".into() };
    assert_eq!(c.email,    "a@b.com");
    assert_eq!(c.password, "pass");
}
