# Changelog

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
