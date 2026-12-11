use joy_core::{
    Config, Mode, State,
    device_engine::{LinkState, Rumble},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Write},
    sync::{Arc, OnceLock},
};

fn default_config() -> Arc<Config> {
    static DEFAULT: OnceLock<Arc<Config>> = OnceLock::new();
    Arc::clone(DEFAULT.get_or_init(|| Arc::new(Config::default())))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: u32,
    pub name: String,
    pub key: String,
    pub strong: bool,
    pub guide: bool,
    #[serde(default)]
    pub vid: u16,
    #[serde(default)]
    pub pid: u16,
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub battery: Option<u8>,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub rumble: bool,
    #[serde(default)]
    pub pnp_id: Option<String>,
    #[serde(default)]
    pub container_id: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RawSample {
    pub axes: Vec<i16>,
    pub buttons: Vec<bool>,
    pub hat: u8,
    pub hat_count: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub devices: Vec<Device>,
    pub selected: Option<String>,
    pub secondary: Option<String>,
    pub active: bool,
    pub poll_hz: u32,
    pub route_us: u32,
    pub muted: [bool; 2],
    pub suspended: bool,
    pub waiting_release: bool,
    pub mode: Mode,
    pub physical: Option<State>,
    pub secondary_state: Option<State>,
    pub outputs: [State; 2],
    #[serde(default)]
    pub standard: [Option<State>; 2],
    #[serde(default)]
    pub raw: [Option<RawSample>; 2],
    #[serde(default)]
    pub input_errors: [Option<String>; 2],
    #[serde(default)]
    pub links: [LinkState; 2],
    #[serde(default)]
    pub quarantined: usize,
    #[serde(default)]
    pub feedback: [Rumble; 2],
    #[serde(default)]
    pub feedback_errors: [Option<String>; 2],
    #[serde(default)]
    pub feedback_supported: bool,
    #[serde(default)]
    pub isolation_ids: Vec<String>,
    #[serde(default)]
    pub isolation_warning: Option<String>,
    #[serde(default)]
    pub desktop_armed: bool,
    #[serde(default)]
    pub desktop_waiting: bool,
    #[serde(default)]
    pub desktop_error: Option<String>,
    #[serde(default)]
    pub extra_outputs: [State; 2],
    #[serde(skip, default = "default_config")]
    pub config: Arc<Config>,
    #[serde(default)]
    pub performance: joy_core::performance::Metrics,
    pub error: Option<String>,
    pub applied_request: u64,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            devices: vec![],
            selected: None,
            secondary: None,
            active: false,
            poll_hz: 0,
            route_us: 0,
            muted: [false; 2],
            suspended: false,
            waiting_release: false,
            mode: Mode::Split,
            physical: None,
            secondary_state: None,
            outputs: [State::default(); 2],
            standard: [None, None],
            raw: [None, None],
            input_errors: [None, None],
            links: [LinkState::Unselected; 2],
            quarantined: 0,
            feedback: [Rumble::default(); 2],
            feedback_errors: [None, None],
            feedback_supported: false,
            isolation_ids: vec![],
            isolation_warning: None,
            desktop_armed: false,
            desktop_waiting: false,
            desktop_error: None,
            extra_outputs: [State::default(); 2],
            config: default_config(),
            performance: Default::default(),
            error: None,
            applied_request: 0,
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub enum Command {
    Prepare {
        config: Config,
        mode: Mode,
        primary: Option<String>,
        secondary: Option<String>,
    },
    Start {
        config: Config,
        mode: Mode,
        primary: Option<String>,
        secondary: Option<String>,
    },
    Select {
        primary: Option<String>,
        secondary: Option<String>,
    },
    Mode(Mode),
    Apply(Config),
    Suspend(bool),
    Isolation(bool),
    DesktopInput(bool),
    Telemetry {
        visible: bool,
    },
    Shutdown,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: Command,
}
#[derive(Debug, Serialize, Deserialize)]
pub enum Event {
    Configuration(Arc<Config>),
    Snapshot(Snapshot),
    Fatal(String),
}

/// Send a configuration before its first snapshot. A dropped snapshot cannot drop its configuration.
pub fn write_snapshot(
    writer: &mut impl Write,
    snapshot: Snapshot,
    last: &mut Option<Arc<Config>>,
) -> io::Result<()> {
    if !last
        .as_ref()
        .is_some_and(|old| Arc::ptr_eq(old, &snapshot.config))
    {
        write_message(
            &mut *writer,
            &Event::Configuration(Arc::clone(&snapshot.config)),
        )?;
        *last = Some(Arc::clone(&snapshot.config));
    }
    write_message(writer, &Event::Snapshot(snapshot))
}

// Bound both pipe readers. Configurations on disk are limited to 16 MiB.
// Allow extra space for JSON envelopes and device snapshots.
const MAX_FRAME: usize = 32 * 1024 * 1024;

pub fn read_frame(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    read_frame_with_limit(reader, MAX_FRAME)
}

fn read_frame_with_limit(reader: &mut impl BufRead, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut frame = Vec::new();
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            return if frame.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Incomplete IPC frame",
                ))
            };
        }
        let newline = buffer.iter().position(|byte| *byte == b'\n');
        let count = newline.unwrap_or(buffer.len());
        if count > limit.saturating_sub(frame.len()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "IPC frame exceeds limit",
            ));
        }
        frame.extend_from_slice(&buffer[..count]);
        reader.consume(count + if newline.is_some() { 1 } else { 0 });
        if newline.is_some() {
            return Ok(Some(frame));
        }
    }
}

pub fn write_message(mut writer: impl Write, value: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut writer, value).map_err(io::Error::other)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_roundtrip() {
        let req = Request {
            id: 17,
            command: Command::Select {
                primary: Some("serial:1".into()),
                secondary: None,
            },
        };
        let mut out = Vec::new();
        write_message(&mut out, &req).unwrap();
        let decoded: Request = serde_json::from_slice(&out).unwrap();
        assert_eq!(decoded.id, 17);
        assert!(
            matches!(decoded.command,Command::Select{primary:Some(k),secondary:None}if k=="serial:1")
        );
    }
    #[test]
    fn default_snapshot_is_inactive() {
        let s = Snapshot::default();
        assert!(!s.active);
        assert_eq!(s.outputs, [State::default(); 2]);
    }
}

#[cfg(test)]
mod telemetry_tests {
    use super::*;
    #[test]
    fn configuration_is_sent_only_before_a_new_revision() {
        let mut wire = Vec::new();
        let mut last = None;
        let mut snapshot = Snapshot::default();
        write_snapshot(&mut wire, snapshot.clone(), &mut last).unwrap();
        snapshot.applied_request = 2;
        write_snapshot(&mut wire, snapshot.clone(), &mut last).unwrap();
        Arc::make_mut(&mut snapshot.config).adaptive_polling = true;
        write_snapshot(&mut wire, snapshot, &mut last).unwrap();
        let frames: Vec<serde_json::Value> = wire
            .split(|b| *b == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap())
            .collect();
        assert_eq!(frames.len(), 5);
        assert!(frames[0].get("Configuration").is_some());
        assert!(frames[1]["Snapshot"].get("config").is_none());
        assert_eq!(frames[2]["Snapshot"]["applied_request"], 2);
        assert_eq!(frames[3]["Configuration"]["adaptive_polling"], true);
        assert!(frames[4]["Snapshot"].get("config").is_none());
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    use std::io::{BufReader, Cursor};
    #[test]
    fn reads_split_frames_and_clean_eof() {
        let mut reader = BufReader::with_capacity(2, Cursor::new(b"abcd\nxy\n"));
        assert_eq!(
            read_frame_with_limit(&mut reader, 4).unwrap(),
            Some(b"abcd".to_vec())
        );
        assert_eq!(
            read_frame_with_limit(&mut reader, 4).unwrap(),
            Some(b"xy".to_vec())
        );
        assert_eq!(read_frame_with_limit(&mut reader, 4).unwrap(), None);
    }
    #[test]
    fn rejects_oversized_or_truncated_frames() {
        for bytes in [b"abcde\n".as_slice(), b"abcde", b"abc"] {
            let mut reader = BufReader::with_capacity(2, Cursor::new(bytes));
            assert!(read_frame_with_limit(&mut reader, 4).is_err());
        }
    }
}
