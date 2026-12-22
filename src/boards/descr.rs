//! Board descriptors — the row layout every sample follows.
//! Regenerate rather than edit by hand.

/// Presets: which stream of the board a row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Preset {
    Default,
    Auxiliary,
    Ancillary,
}

/// One preset's layout: which row of a sample holds what.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardDescr {
    pub name: &'static str,
    pub sampling_rate: u32,
    pub num_rows: usize,
    pub timestamp_channel: usize,
    pub marker_channel: usize,
    pub package_num_channel: Option<usize>,
    pub battery_channel: Option<usize>,
    pub eeg_channels: &'static [usize],
    pub emg_channels: &'static [usize],
    pub ecg_channels: &'static [usize],
    pub eog_channels: &'static [usize],
    pub eda_channels: &'static [usize],
    pub ppg_channels: &'static [usize],
    pub accel_channels: &'static [usize],
    pub rotation_channels: &'static [usize],
    pub gyro_channels: &'static [usize],
    pub magnetometer_channels: &'static [usize],
    pub temperature_channels: &'static [usize],
    pub resistance_channels: &'static [usize],
    pub analog_channels: &'static [usize],
    pub optical_channels: &'static [usize],
    pub other_channels: &'static [usize],
    /// Comma-separated electrode names, where known.
    pub eeg_names: Option<&'static str>,
}

/// Board id 13 (`NotionOSC1`).
pub const NOTIONOSC1_ID: i32 = 13;

/// `NotionOSC1`'s presets.
pub static NOTIONOSC1: &[(Preset, BoardDescr)] = &[(
    Preset::Default,
    BoardDescr {
        name: "NotionOSC1",
        sampling_rate: 250,
        num_rows: 12,
        timestamp_channel: 10,
        marker_channel: 11,
        package_num_channel: Some(0),
        battery_channel: None,
        eeg_channels: &[1, 2, 3, 4, 5, 6, 7, 8],
        emg_channels: &[],
        ecg_channels: &[],
        eog_channels: &[],
        eda_channels: &[],
        ppg_channels: &[],
        accel_channels: &[],
        rotation_channels: &[],
        gyro_channels: &[],
        magnetometer_channels: &[],
        temperature_channels: &[],
        resistance_channels: &[],
        analog_channels: &[],
        optical_channels: &[],
        other_channels: &[9],
        eeg_names: Some("CP6,F6,C4,CP4,CP3,F5,C3,CP5"),
    },
)];

/// Board id 14 (`NotionOSC2`).
pub const NOTIONOSC2_ID: i32 = 14;

/// `NotionOSC2`'s presets.
pub static NOTIONOSC2: &[(Preset, BoardDescr)] = &[(
    Preset::Default,
    BoardDescr {
        name: "NotionOSC2",
        sampling_rate: 250,
        num_rows: 12,
        timestamp_channel: 10,
        marker_channel: 11,
        package_num_channel: Some(0),
        battery_channel: None,
        eeg_channels: &[1, 2, 3, 4, 5, 6, 7, 8],
        emg_channels: &[],
        ecg_channels: &[],
        eog_channels: &[],
        eda_channels: &[],
        ppg_channels: &[],
        accel_channels: &[],
        rotation_channels: &[],
        gyro_channels: &[],
        magnetometer_channels: &[],
        temperature_channels: &[],
        resistance_channels: &[],
        analog_channels: &[],
        optical_channels: &[],
        other_channels: &[9],
        eeg_names: Some("CP5,F5,C3,CP3,CP6,F6,C4,CP4"),
    },
)];

/// Board id 23 (`CrownOSC`).
pub const CROWNOSC_ID: i32 = 23;

/// `CrownOSC`'s presets.
pub static CROWNOSC: &[(Preset, BoardDescr)] = &[(
    Preset::Default,
    BoardDescr {
        name: "CrownOSC",
        sampling_rate: 256,
        num_rows: 12,
        timestamp_channel: 10,
        marker_channel: 11,
        package_num_channel: Some(0),
        battery_channel: None,
        eeg_channels: &[1, 2, 3, 4, 5, 6, 7, 8],
        emg_channels: &[],
        ecg_channels: &[],
        eog_channels: &[],
        eda_channels: &[],
        ppg_channels: &[],
        accel_channels: &[],
        rotation_channels: &[],
        gyro_channels: &[],
        magnetometer_channels: &[],
        temperature_channels: &[],
        resistance_channels: &[],
        analog_channels: &[],
        optical_channels: &[],
        other_channels: &[9],
        eeg_names: Some("CP3,C3,F5,PO3,PO4,F6,C4,CP4"),
    },
)];
