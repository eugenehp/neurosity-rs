//! The Neurosity Notion 1, Notion 2 and Crown driver.
//!
//! The headsets broadcast their raw EEG as OSC over UDP (the Neurosity app's
//! "OSC" output). The board listens on `params.ip_port` (9000 by default);
//! each message whose address ends in `raw` (and, when
//! `params.serial_number` is set, contains it) carries an array of 8
//! float32 samples, the time stamp as a string, the package number and a
//! marker string (numeric, in the first other channel). The three boards
//! differ only in rate (Crown 256 Hz) and electrode names.

use std::net::{Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::boards::core::{Board, Buffers, Error, InputParams, Result};
use crate::boards::descr::{self, BoardDescr, Preset};
use crate::boards::osc::{self, Arg, Message};

/// The OSC port when `params.ip_port` is 0.
pub const DEFAULT_PORT: u16 = 9000;

/// Which headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeurosityBoard {
    Notion1,
    Notion2,
    Crown,
}

impl NeurosityBoard {
    pub fn board_id(self) -> i32 {
        match self {
            Self::Notion1 => descr::NOTIONOSC1_ID,
            Self::Notion2 => descr::NOTIONOSC2_ID,
            Self::Crown => descr::CROWNOSC_ID,
        }
    }

    pub fn presets(self) -> &'static [(Preset, BoardDescr)] {
        match self {
            Self::Notion1 => descr::NOTIONOSC1,
            Self::Notion2 => descr::NOTIONOSC2,
            Self::Crown => descr::CROWNOSC,
        }
    }
}

/// `std::stod`: leading space, then the longest number prefix.
fn stod(s: &str) -> Option<f64> {
    let t = s.trim_start();
    (1..=t.len())
        .rev()
        .filter(|&e| t.is_char_boundary(e))
        .find_map(|e| t[..e].parse::<f64>().ok())
}

/// `handle_packet` for one message: fills `package` and returns whether it
/// is a complete sample to push.
pub fn handle_message(
    msg: &Message,
    serial_number: &str,
    d: &BoardDescr,
    package: &mut [f64],
) -> bool {
    if msg.address.len() <= 3 || !msg.address.ends_with("raw") {
        return false;
    }
    if !serial_number.is_empty() && !msg.address.contains(serial_number) {
        log::warn!("found package from different device. Check provided serial number");
        return false;
    }
    let mut args = msg.args.iter();
    let Some(Arg::Array(eeg)) = args.next() else {
        log::trace!("Exception in parsing OSC packet: expected an array");
        return false;
    };
    let mut counter = 0;
    for v in eeg {
        let (Arg::Float32(f), Some(&ch)) = (v, d.eeg_channels.get(counter)) else {
            log::trace!("Exception in parsing OSC packet: bad EEG value");
            return false;
        };
        package[ch] = f64::from(*f);
        counter += 1;
    }
    if counter != 8 {
        log::error!("wrong format for eeg data, must be 8 values, found {counter}");
    }
    let (Some(Arg::String(ts)), Some(Arg::Int32(num)), Some(Arg::String(marker))) =
        (args.next(), args.next(), args.next())
    else {
        log::trace!("Exception in parsing OSC packet: bad arguments");
        return false;
    };
    let Some(ts) = stod(ts) else {
        log::trace!("Exception in parsing OSC packet: bad timestamp");
        return false;
    };
    package[d.timestamp_channel] = ts;
    if let Some(p) = d.package_num_channel {
        package[p] = f64::from(*num);
    }
    if !marker.is_empty() {
        match (stod(marker), d.other_channels.first()) {
            (Some(m), Some(&c)) => package[c] = m,
            _ => log::error!("the marker must be a numeric value"),
        }
    }
    true
}

#[derive(Default)]
struct Started {
    ok: Mutex<bool>,
    cv: Condvar,
}

/// A Neurosity headset's OSC stream.
pub struct Neurosity {
    board: NeurosityBoard,
    params: InputParams,
    buffers: Buffers,
    socket: Option<UdpSocket>,
    keep_alive: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Neurosity {
    pub fn new(board: NeurosityBoard, params: InputParams) -> Self {
        Self {
            board,
            params,
            buffers: Buffers::new(board.presets()),
            socket: None,
            keep_alive: Arc::default(),
            thread: None,
        }
    }

    pub fn board(&self) -> NeurosityBoard {
        self.board
    }
}

impl Board for Neurosity {
    fn board_id(&self) -> i32 {
        self.board.board_id()
    }

    fn buffers(&self) -> &Buffers {
        &self.buffers
    }

    fn is_prepared(&self) -> bool {
        self.socket.is_some()
    }

    /// Binds the broadcast listener.
    fn prepare_session(&mut self) -> Result<()> {
        if self.is_prepared() {
            return Ok(());
        }
        let port = if self.params.ip_port != 0 {
            self.params.ip_port as u16
        } else {
            DEFAULT_PORT
        };
        let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))
            .map_err(|e| Error::General(format!("bind {port}: {e}")))?;
        let _ = s.set_broadcast(true);
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
        self.socket = Some(s);
        Ok(())
    }

    /// Starts listening and waits up to 5 s for the first packet.
    fn start_stream(&mut self, buffer_size: usize, streamer_params: &str) -> Result<()> {
        let socket = self
            .socket
            .as_ref()
            .ok_or(Error::BoardNotCreated)?
            .try_clone()
            .map_err(|e| Error::General(e.to_string()))?;
        if self.thread.is_some() {
            return Err(Error::StreamAlreadyRunning);
        }
        self.buffers.prepare(buffer_size, streamer_params)?;
        self.keep_alive.store(true, Ordering::SeqCst);
        let started = Arc::new(Started::default());
        let (st, keep_alive, buffers) = (
            Arc::clone(&started),
            Arc::clone(&self.keep_alive),
            self.buffers.clone(),
        );
        let d = self.buffers.descr(Preset::Default).expect("default preset");
        let serial = self.params.serial_number.clone();
        self.thread = Some(std::thread::spawn(move || {
            let mut b = vec![0u8; 8192];
            let mut package = vec![0.0; d.num_rows];
            let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
            while keep_alive.load(Ordering::SeqCst) {
                let Ok(n) = socket.recv(&mut b) else { continue };
                {
                    let mut ok = st.ok.lock().expect("started");
                    if !*ok {
                        log::info!("received first package with {n} bytes streaming is started");
                        *ok = true;
                        st.cv.notify_all();
                    }
                }
                if let Ok(msgs) = osc::parse(&b[..n]) {
                    for m in msgs {
                        if handle_message(&m, &serial, d, &mut package) {
                            buffers.push_package(&mut package, Preset::Default);
                        }
                    }
                }
            }
        }));
        let g = started.ok.lock().expect("started");
        let (g, _) = started
            .cv
            .wait_timeout_while(g, Duration::from_secs(5), |ok| !*ok)
            .expect("started");
        if !*g {
            drop(g);
            let _ = self.stop_stream();
            return Err(Error::BoardNotReady("no OSC data within 5 s".into()));
        }
        Ok(())
    }

    fn stop_stream(&mut self) -> Result<()> {
        let t = self.thread.take().ok_or(Error::StreamThreadNotRunning)?;
        self.keep_alive.store(false, Ordering::SeqCst);
        let _ = t.join();
        Ok(())
    }

    fn release_session(&mut self) -> Result<()> {
        if self.is_prepared() {
            if self.thread.is_some() {
                let _ = self.stop_stream();
            }
            self.buffers.free();
            self.socket = None;
        }
        Ok(())
    }

    fn config_board(&mut self, _config: &str) -> Result<String> {
        Err(Error::Unsupported(
            "Neurosity boards take no configuration".into(),
        ))
    }
}

impl Drop for Neurosity {
    fn drop(&mut self) {
        let _ = self.release_session();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(addr: &str, n: usize, marker: &str) -> Message {
        let bytes = osc::encode(
            addr,
            &[
                Arg::Array((0..n).map(|i| Arg::Float32(i as f32 + 0.5)).collect()),
                Arg::String("1700000000.25".into()),
                Arg::Int32(42),
                Arg::String(marker.into()),
            ],
        );
        osc::parse(&bytes).unwrap().remove(0)
    }

    #[test]
    fn raw_messages_fill_rows() {
        let d = &descr::CROWNOSC[0].1;
        let mut p = vec![0.0; d.num_rows];
        assert!(handle_message(
            &raw("/neurosity/notion/abc123/raw", 8, "7"),
            "",
            d,
            &mut p
        ));
        assert_eq!(p[d.eeg_channels[0]], 0.5);
        assert_eq!(p[d.eeg_channels[7]], 7.5);
        assert_eq!(p[d.timestamp_channel], 1_700_000_000.25);
        assert_eq!(p[d.package_num_channel.unwrap()], 42.0);
        assert_eq!(p[d.other_channels[0]], 7.0);
        assert!(!handle_message(
            &raw("/neurosity/notion/abc123/raw", 8, ""),
            "zzz",
            d,
            &mut p
        ));
        assert!(!handle_message(
            &raw("/neurosity/notion/abc123/accel", 8, ""),
            "",
            d,
            &mut p
        ));
        assert!(!handle_message(&raw("/x/raw", 9, ""), "", d, &mut p));
    }

    #[test]
    fn listens_for_osc_over_udp() {
        let port = 40_000 + (std::process::id() % 2000) as i32;
        let mut b = Neurosity::new(
            NeurosityBoard::Notion2,
            InputParams {
                ip_port: port,
                ..Default::default()
            },
        );
        b.prepare_session().unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        let msg = osc::encode(
            "/neurosity/notion/dev/raw",
            &[
                Arg::Array(vec![Arg::Float32(1.0); 8]),
                Arg::String("5".into()),
                Arg::Int32(1),
                Arg::String(String::new()),
            ],
        );
        let sender = std::thread::spawn(move || {
            for _ in 0..20 {
                let _ = tx.send_to(&msg, ("127.0.0.1", port as u16));
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        b.start_stream(100, "").unwrap();
        sender.join().unwrap();
        b.stop_stream().unwrap();
        assert!(b.get_board_data_count(Preset::Default).unwrap() > 5);
    }
}
