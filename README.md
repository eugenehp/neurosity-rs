# neurosity

Rust client and terminal UI for **Neurosity Crown** and **Notion** EEG headsets
via the [Neurosity Cloud API](https://neurosity.co) (Firebase Realtime Database).

It also reads the headsets **locally**, with no cloud account, from the OSC
stream the Neurosity app can broadcast: [`boards`](#board-api) — one row per
sample in a fixed channel layout, with file / UDP / LSL streamers.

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
| `brainwaves_raw()` | `BrainwaveData` | The latest raw EEG epoch |
| `brainwaves_power_by_band()` | `PowerByBand` | δ/θ/α/β/γ power per channel |
| `signal_quality()` | `SignalQuality` | Per-channel contact quality |
| `calm()` | `CalmScore` | Calm probability (0–1) |
| `focus()` | `FocusScore` | Focus probability (0–1) |
| `accelerometer()` | `AccelerometerData` | X/Y/Z acceleration |
| `add_marker()` | `()` | Write a labelled event marker |
| `subscribe()` | `Subscription` | Background polling subscription |
| `stream_metric()` / `stream_brainwaves_raw()` | `Subscription` | Every update, from Firebase's event stream |
| `refresh()` / `close()` | `()` | Renew the token now / remove this client's subscriptions |

Metrics flow only while subscribed: as the official SDK does, the client
registers a subscription under `devices/{id}/subscriptions` on first use of a
metric and removes it on `close()` or when the last clone is dropped. The ID
token is refreshed before it expires (and once more on a 401), every request
has connect and read timeouts, and tokens never appear in errors.

## Streaming

For raw EEG, stream it — every epoch arrives (`data[channel][sample]`, with
`info.start_time` and `info.sampling_rate`), reconnecting with a fresh token
as needed:

```rust
use neurosity::prelude::*;

let sub = client.stream_brainwaves_raw(|epoch| {
    let samples = epoch.data.first().map_or(0, Vec::len);
    println!("{} channels × {samples} samples from {}", epoch.data.len(), epoch.info.start_time);
})?;
// …
sub.stop();
```

For slow-changing values, `subscribe` polls the selected endpoints at an
interval, mirroring the JS SDK event model:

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

## Board API

`neurosity::boards` listens for the headset's OSC broadcast on UDP port 9000
(`params.ip_port` to change it), takes the `…/raw` messages (for
`params.serial_number`'s device, when given), and turns each into a row: 8 EEG
channels, the device time stamp, package number and a numeric marker.
`start_stream` waits up to 5 s for the first packet. Turn on OSC output in the
Neurosity app first.

| Board | Id |
|---|---|
| `NeurosityBoard::Notion1` | 13 |
| `NeurosityBoard::Notion2` | 14 |
| `NeurosityBoard::Crown` | 23 |

```rust,no_run
use neurosity::boards::prelude::*;

fn main() -> neurosity::boards::Result<()> {
    let mut board = Neurosity::new(NeurosityBoard::Crown, InputParams::default());
    board.prepare_session()?;
    board.start_stream(DEFAULT_BUFFER_SIZE, "")?;
    std::thread::sleep(std::time::Duration::from_secs(1));
    let data = board.get_board_data(None, Preset::Default)?;
    board.release_session()?;
    Ok(())
}
```

The `Board` trait: `prepare_session`, `start_stream`, `get_board_data` /
`get_current_board_data`, `insert_marker`, `stop_stream`, `release_session`.
Streamers: pass `file://<path>:w`, `streaming_board://<multicast ip>:<port>`
or `plotjuggler_udp://<ip>:<port>` to `start_stream`, or add and remove them
with `add_streamer` / `delete_streamer`. With the `rlsl-013` feature,
`lsl://<name>:<group>` streams a preset to a Lab Streaming Layer outlet
(through [`rlsl`](https://crates.io/crates/rlsl), re-exported as
`neurosity::rlsl`). `rlsl` is GPL-3.0, so a build with that feature is
GPL-3.0.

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
    ├── error.rs      # Error types
    └── boards/       # Local board API: core, descriptors, OSC, LSL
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
| [rlsl](https://crates.io/crates/rlsl) | LSL outlets (optional, `rlsl-013` feature; GPL-3.0) |

## Running tests

```shell
cargo test
```

32 unit tests covering type constants, serde round-trips, DSP correctness,
SHA-256 / JWT / Firebase config validation — all without hardware or network.

## License

[MIT](./LICENSE)
