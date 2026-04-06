# neurosity

Rust client and terminal UI for **Neurosity Crown** and **Notion** EEG headsets
via the [Neurosity Cloud API](https://neurosity.co) (Firebase Realtime Database).

## Installation

```shell
cargo add neurosity
```

## Supported devices

| Device | Channels | Hz | Electrodes | Connection |
|---|---|---|---|---|
| **Crown** | 8 EEG | 256 | CP3, C3, F5, PO3, PO4, F6, C4, CP4 | Cloud (Firebase RTDB) |
| **Notion 1** | 8 EEG | 250 | CP5, F5, C3, CP3, CP6, F6, C4, CP4 | Cloud (Firebase RTDB) |
| **Notion 2** | 8 EEG | 250 | CP5, F5, C3, CP3, CP6, F6, C4, CP4 | Cloud (Firebase RTDB) |

## Quick start

```rust
use neurosity::prelude::*;

let mut client = NeurosityClient::new("your-device-id");
client.login(&Credentials {
    email:    "you@example.com".into(),
    password: "secret".into(),
})?;

let info = client.get_info()?;
println!("{} ({} Hz)", info.device_nickname, info.sampling_rate);
println!("Focus: {:.1}%", client.focus()?.probability * 100.0);
```

## API methods

| Method | Returns | Description |
|---|---|---|
| `login()` | `()` | Firebase email/password authentication |
| `get_info()` | `DeviceInfo` | Model, channels, sampling rate, nickname |
| `get_status()` | `DeviceStatus` | State (online/offline), battery, sleep mode |
| `brainwaves_raw()` | `BrainwaveData` | Raw multi-channel EEG frames |
| `brainwaves_power_by_band()` | `PowerByBand` | δ/θ/α/β/γ power per channel |
| `signal_quality()` | `SignalQuality` | Per-channel contact quality |
| `calm()` | `CalmScore` | Calm probability (0–1) |
| `focus()` | `FocusScore` | Focus probability (0–1) |
| `accelerometer()` | `AccelerometerData` | X/Y/Z acceleration |
| `add_marker()` | `()` | Write a labelled event marker |
| `subscribe()` | `Subscription` | Background polling subscription |

## Subscription (streaming)

Because the Neurosity REST API does not expose WebSocket or SSE directly, the
`stream` module mirrors the JS SDK event model using a background polling thread:

```rust
use neurosity::prelude::*;
use neurosity::stream::{SubscribeOptions, StreamKind};
use std::time::Duration;

let opts = SubscribeOptions {
    interval: Duration::from_millis(250),
    streams:  vec![StreamKind::Focus, StreamKind::Calm],
};

let sub = client.subscribe(opts, |event| {
    match event {
        NeurosityEvent::Focus(f) => println!("Focus: {:.1}%", f.probability * 100.0),
        NeurosityEvent::Calm(c)  => println!("Calm:  {:.1}%", c.probability * 100.0),
        _ => {}
    }
})?;

std::thread::sleep(Duration::from_secs(30));
sub.stop();
```

## DSP

The `dsp` module processes cloud API responses, inspired by the
[neuromore/studio](https://github.com/neuromore/studio) signal-processing pipeline:

| Function | Description |
|---|---|
| `BandPowers::from_power_by_band()` | Average per-channel band powers across all EEG channels |
| `BandPowers::normalised()` | Normalise δ/θ/α/β/γ to sum = 1.0 |
| `Ema::update()` | Exponential moving average smoother for focus/calm scores |
| `alpha_asymmetry()` | Frontal alpha asymmetry index (approach/withdrawal motivation) |

## Project layout

```
neurosity-rs/
├── Cargo.toml
├── README.md
├── CHANGELOG.md
├── LICENSE
└── src/
    ├── lib.rs        # Crate root and prelude
    ├── main.rs       # CLI binary
    ├── bin/tui.rs    # ratatui TUI — Focus/Calm gauges + band power bars
    ├── types.rs      # API types: DeviceInfo, BrainwaveData, FocusScore, …
    ├── client.rs     # NeurosityClient — Firebase Auth + REST API
    ├── stream.rs     # Polling-based subscription (NeurosityEvent, Subscription)
    ├── dsp.rs        # Band power extraction, EMA smoother, alpha asymmetry
    ├── verify.rs     # Pure-Rust SHA-256 + Firebase config / JWT validation
    ├── sandbox.rs    # OS-level network sandboxing
    └── error.rs      # Error types
├── examples/
│   ├── scan.rs       # Connect and print device info
│   ├── stream.rs     # Subscribe to focus/calm for 30 s
│   └── read_eeg.rs   # Poll band powers for 10 s
└── tests/
    └── types_tests.rs  # Type constants, serde round-trips — no hardware needed
```

## Dependencies

| Crate | Purpose |
|---|---|
| [ureq](https://crates.io/crates/ureq) | Blocking HTTPS client for Firebase REST API |
| [serde](https://crates.io/crates/serde) | Serialise/deserialise JSON API responses |
| [serde_json](https://crates.io/crates/serde_json) | JSON parsing |
| [thiserror](https://crates.io/crates/thiserror) | Error type derivation |
| [libc](https://crates.io/crates/libc) | seccomp syscalls for network sandboxing (Linux) |
| [log](https://crates.io/crates/log) | Logging facade |
| [env_logger](https://crates.io/crates/env_logger) | Log output |
| [ratatui](https://ratatui.rs) | Terminal UI (optional, `tui` feature) |
| [crossterm](https://github.com/crossterm-rs/crossterm) | Terminal backend (optional, `tui` feature) |

## Running tests

```shell
cargo test
```

32 unit tests covering type constants, serde round-trips, DSP correctness,
SHA-256 / JWT / Firebase config validation — all without hardware or network.

## License

[MIT](./LICENSE)
