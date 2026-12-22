# Changelog

## [0.0.2] - 2026-12-22

### Added
- `boards`: Notion 1, Notion 2 and Crown read locally from their OSC
  broadcast (no cloud account) — one row per sample in a fixed channel layout
  behind a `Board` trait, with `file://`, `streaming_board://` and
  `plotjuggler_udp://` streamers.
- `rlsl-013` feature: `lsl://` streamer to a Lab Streaming Layer outlet
  (GPL-3.0 when enabled); `neurosity::rlsl` re-export.

- `NeurosityClient::stream_metric` / `stream_brainwaves_raw`: every update
  from Firebase's REST event stream (every raw EEG epoch), reconnecting with
  a fresh token as needed.
- `Metric`, `NeurosityClient::subscribe_metric`, `refresh`, `close`.
- `cli` feature (default) for the `neurosity` binary and its logger.

### Fixed
- Metrics were read from paths the device never writes (`brainwaves/raw`,
  `focus`, …). They are now subscribed to as the official SDK does
  (`devices/{id}/subscriptions/{sid}`) and read from
  `metrics/{metric}[/{label}]`; the subscriptions are removed again on
  `close` or when the last client clone is dropped.
- The Firebase API key was not the official SDK's production key.
- Sessions died after an hour: the ID token is now refreshed before it
  expires and once more on a 401.
- The token travelled in URLs and could end up in logged errors; errors
  are now redacted.
- No request had a timeout; all now have connect and read timeouts.
- Payload types now match the device: `DeviceStatus.sleepmode` reads
  `sleepMode` (plus `sleep_mode_reason`, `last_heartbeat`, `ssid`);
  `SignalQuality` holds `ChannelQuality { standard_deviation, status }` per
  channel; `PowerByBand` has `info`; focus / calm carry `label` and
  `timestamp`; the accelerometer has `pitch`, `roll`, …; `DeviceInfo` has
  `channel_names`, `os_version`, `api_version`, `emulator`.

### Changed
- `env_logger` is no longer a library dependency (only with `cli`).

## [0.0.1] - 2026-04-06

### Added
- `NeurosityClient` REST API wrapper (`client.rs`) — Firebase email/password
  authentication via `identitytoolkit.googleapis.com`, full RTDB read coverage:
  `get_info()`, `get_status()`, `brainwaves_raw()`, `brainwaves_power_by_band()`,
  `signal_quality()`, `calm()`, `focus()`, `accelerometer()`, `add_marker()`
- Polling-based subscription (`stream.rs`) — `NeurosityEvent`, `StreamKind`,
  `SubscribeOptions`, `Subscription` handle, `NeurosityClient::subscribe()`
  background thread; mirrors the official JS SDK event model and the
  [neuromore/studio](https://github.com/neuromore/studio) device-plugin interface
- DSP module (`dsp.rs`) — `BandPowers::from_power_by_band()` (average across
  channels), `BandPowers::normalised()`, `Ema` exponential moving average smoother,
  `alpha_asymmetry()` frontal alpha asymmetry index
- SHA-256 verification (`verify.rs`) — pure-Rust SHA-256,
  `verify_config()` (Firebase URL/key format), `verify_token()` (JWT format)
- OS-level network sandboxing (`sandbox.rs`) — seccomp (Linux),
  `sandbox_init` (macOS), `netsh` firewall rule (Windows)
- API types (`types.rs`) — `DeviceInfo`, `DeviceStatus`, `BrainwaveData`,
  `BrainwaveInfo`, `PowerByBand`, `SignalQuality`, `CalmScore`, `FocusScore`,
  `AccelerometerData`, `Credentials`; all with `#[derive(Default)]` where needed
- CLI binary (`main.rs`) — login, print device info, focus and calm scores
- ratatui TUI (`bin/tui.rs`) — Focus/Calm gauges, EEG band power bars,
  device info header, 2 Hz polling, q to quit
- Examples: `scan.rs`, `stream.rs`, `read_eeg.rs`
- 32 unit tests — type constants, serde round-trips for all API types,
  DSP correctness, SHA-256 NIST vectors, Firebase config and JWT validation
