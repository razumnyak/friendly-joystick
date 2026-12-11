use crate::protocol::{Command, Event, Request, Snapshot, read_frame, write_message};
use crate::{
    instrument::{self, Layout, Navigator},
    locale::tr,
};
use eframe::egui::{self, Color32, RichText, Vec2};
use joy_core::device_engine::LinkState;
use joy_core::{
    Calibration, Config, Control, ImportReport, LegacyConfig, Mode, Player, RawMapping,
    RawSelection, State,
};
use std::{
    io::{BufReader, BufWriter},
    path::PathBuf,
    process::{Child, Command as ProcessCommand, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) const P1: Color32 = Color32::from_rgb(84, 168, 255);
pub(crate) const P2: Color32 = Color32::from_rgb(181, 160, 255);
const GOOD: Color32 = Color32::from_rgb(96, 214, 158);
const WARN: Color32 = Color32::from_rgb(255, 184, 104);
const BASE: Color32 = Color32::from_rgb(17, 19, 24);
const SURFACE: Color32 = Color32::from_rgb(36, 41, 50);

pub fn config_dir() -> Result<PathBuf, String> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("PortableJoy"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".into());
    #[cfg(target_os = "macos")]
    return std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|p| p.join("Library/Application Support/PortableJoy"))
        .ok_or_else(|| "HOME is unavailable".into());
}
fn config_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("config.json"))
}
fn load_config() -> Result<Config, String> {
    let path = config_path()?;
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(Config::default());
    }
    joy_core::config_tools::read(&path)
        .and_then(|bytes| joy_core::config_tools::parse_modern(&bytes))
}
fn save_config(config: &Config) -> Result<(), String> {
    config.validate()?;
    save_json(&config_path()?, config, |bytes| {
        joy_core::config_tools::parse_modern(bytes).map(|_| ())
    })
}

#[derive(Default)]
struct Inbox {
    latest: Option<(Instant, Snapshot)>,
    fatal: Option<String>,
    pipe_error: Option<String>,
    ended: bool,
}
struct Worker {
    child: Child,
    tx: Option<mpsc::SyncSender<Request>>,
    inbox: Arc<Mutex<Inbox>>,
    _bridge_dir: tempfile::TempDir,
    stopped: bool,
    visible: Arc<AtomicBool>,
    telemetry_visible: bool,
    reader_done: mpsc::Receiver<()>,
}
impl Worker {
    fn spawn(ctx: &egui::Context) -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let bridge_dir = tempfile::Builder::new()
            .prefix("portable-joy-")
            .tempdir()
            .map_err(|e| e.to_string())?;
        let mut child = ProcessCommand::new(exe)
            .arg("--worker")
            .env("PJ_BRIDGE_DIR", bridge_dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot start input engine: {e}"))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Worker pipes missing".into());
        };
        let (tx, rx) = mpsc::sync_channel::<Request>(16);
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let writer_inbox = Arc::clone(&inbox);
        let writer_ctx = ctx.clone();
        thread::spawn(move || {
            let mut stdin = BufWriter::new(stdin);
            while let Ok(req) = rx.recv() {
                if let Err(e) = write_message(&mut stdin, &req) {
                    if let Ok(mut i) = writer_inbox.lock() {
                        i.pipe_error = Some(format!("Worker command pipe: {e}"));
                    }
                    writer_ctx.request_repaint();
                    break;
                }
            }
        });
        let reader_inbox = Arc::clone(&inbox);
        let reader_ctx = ctx.clone();
        let visible = Arc::new(AtomicBool::new(true));
        let reader_visible = Arc::clone(&visible);
        let (reader_finished, reader_done) = mpsc::channel();
        thread::spawn(move || {
            let mut config: Option<Arc<Config>> = None;
            let mut reader = BufReader::new(stdout);
            loop {
                let event = match read_frame(&mut reader) {
                    Ok(Some(frame)) => {
                        serde_json::from_slice::<Event>(&frame).map_err(|e| e.to_string())
                    }
                    Ok(None) => break,
                    Err(e) => Err(e.to_string()),
                };
                if let Ok(mut i) = reader_inbox.lock() {
                    match event {
                        Ok(Event::Configuration(c)) => config = Some(c),
                        Ok(Event::Snapshot(mut s)) => {
                            let Some(c) = &config else {
                                i.pipe_error =
                                    Some("Worker snapshot arrived before configuration".into());
                                break;
                            };
                            s.config = Arc::clone(c);
                            i.latest = Some((Instant::now(), s));
                        }
                        Ok(Event::Fatal(e)) => {
                            i.fatal = Some(e);
                            break;
                        }
                        Err(e) => {
                            i.pipe_error = Some(format!("Invalid worker message: {e}"));
                            break;
                        }
                    }
                }
                if reader_visible.load(Ordering::Relaxed) {
                    reader_ctx.request_repaint();
                }
            }
            if let Ok(mut i) = reader_inbox.lock() {
                i.ended = true;
            }
            let _ = reader_finished.send(());
            reader_ctx.request_repaint();
        });
        Ok(Self {
            child,
            tx: Some(tx),
            inbox,
            _bridge_dir: bridge_dir,
            stopped: false,
            visible,
            telemetry_visible: true,
            reader_done,
        })
    }
    fn set_visible(&mut self, visible: bool) {
        self.visible.store(visible, Ordering::Relaxed);
        if self.telemetry_visible != visible
            && self
                .send(Request {
                    id: 0,
                    command: Command::Telemetry { visible },
                })
                .is_ok()
        {
            self.telemetry_visible = visible;
        }
    }
    fn send(&self, request: Request) -> Result<(), String> {
        self.tx
            .as_ref()
            .ok_or("Worker stopped")?
            .try_send(request)
            .map_err(|e| format!("Command not sent: {e}"))
    }
}
impl Worker {
    fn shutdown(&mut self) -> Result<(), String> {
        if self.stopped {
            return Ok(());
        }
        if let Some(tx) = self.tx.take() {
            let _ = tx.try_send(Request {
                id: 0,
                command: Command::Shutdown,
            });
            drop(tx);
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    self.stopped = true;
                    if let Some(error) = shutdown_error(&self.reader_done, &self.inbox, deadline)? {
                        return Err(error);
                    }
                    return if status.success() {
                        Ok(())
                    } else {
                        Err(format!(
                            "Worker exited: {status}. Verify virtual devices were removed."
                        ))
                    };
                }
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        self.stopped = self.child.wait().is_ok();
        let message =
            "Worker forced to stop. Verify virtual devices were removed before enabling again.";
        let cause = self
            .inbox
            .lock()
            .ok()
            .and_then(|mut inbox| inbox.fatal.take());
        Err(cause.map_or_else(|| message.to_owned(), |error| format!("{error}\n{message}")))
    }
}
fn shutdown_error(
    reader_done: &mpsc::Receiver<()>,
    inbox: &Mutex<Inbox>,
    deadline: Instant,
) -> Result<Option<String>, String> {
    let _ = reader_done.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    let mut inbox = inbox.lock().map_err(|_| "Worker inbox unavailable")?;
    Ok(inbox.fatal.take().or_else(|| inbox.pipe_error.take()))
}

#[cfg(test)]
mod shutdown_tests {
    use super::*;

    #[test]
    fn shutdown_prefers_worker_error_after_reader_finishes() {
        let inbox = Mutex::new(Inbox {
            pipe_error: Some("command pipe closed".into()),
            ..Inbox::default()
        });
        let (finished, done) = mpsc::channel();
        thread::scope(|scope| {
            let inbox = &inbox;
            scope.spawn(move || {
                inbox.lock().unwrap().fatal = Some("close failed".into());
                finished.send(()).unwrap();
            });
            let error = shutdown_error(&done, inbox, Instant::now() + Duration::from_secs(3));
            assert_eq!(error.unwrap().as_deref(), Some("close failed"));
        });
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Preferences {
    primary: Option<String>,
    secondary: Option<String>,
    mode: Mode,
    overlay: bool,
    corner: u8,
    scale: u16,
    margin_x: u16,
    margin_y: u16,
    absolute: Option<[i32; 2]>,
    light: bool,
    russian: bool,
    overlay_opacity: u8,
    overlay_detailed: bool,
    controller_navigation: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            primary: None,
            secondary: None,
            mode: Mode::Split,
            overlay: false,
            corner: 1,
            scale: 100,
            margin_x: 16,
            margin_y: 16,
            absolute: None,
            light: false,
            russian: false,
            overlay_opacity: 92,
            overlay_detailed: false,
            controller_navigation: false,
        }
    }
}
impl Preferences {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        let p: Self =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        if p.overlay_opacity < 25
            || p.overlay_opacity > 100
            || p.corner > 3
            || p.margin_x > 500
            || p.margin_y > 500
            || !(50..=300).contains(&p.scale)
            || crate::devices::same_selection(p.primary.as_deref(), p.secondary.as_deref())
        {
            return Err("Invalid preferences".into());
        }
        Ok(p)
    }
    fn load() -> Result<Self, String> {
        let path = config_dir()?.join("preferences.json");
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        joy_core::config_tools::read(&path).and_then(|bytes| Self::parse(&bytes))
    }
    fn save(&self) -> Result<(), String> {
        save_json(&config_dir()?.join("preferences.json"), self, |bytes| {
            Self::parse(bytes).map(|_| ())
        })
    }
}
fn save_json(
    path: &std::path::Path,
    value: &impl serde::Serialize,
    validate: impl Fn(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    crate::settings_io::replace_with_backup(path, &bytes, validate)
}

pub(crate) fn check_preferences() -> Result<(), String> {
    Preferences::load().map(|_| ())
}

#[derive(Clone, Copy)]
enum Purpose {
    Prepare,
    Start,
    Select,
    Mode,
    Apply,
    Suspend,
    #[cfg(windows)]
    Isolation,
    DesktopInput,
}
struct Pending {
    id: u64,
    since: Instant,
    purpose: Purpose,
}
struct App {
    worker: Option<Worker>,
    inventory: Option<crate::devices::Inventory>,
    tray: Option<crate::tray::Tray>,
    overlay: Option<crate::overlay::Overlay>,
    status: Snapshot,
    pending: Option<Pending>,
    next_id: u64,
    prefs: Preferences,
    draft: Config,
    config_warning: Option<String>,
    prefs_warning: Option<String>,
    error: Option<String>,
    message: Option<String>,
    editing: bool,
    edit_mode: Mode,
    edit_secondary: bool,
    filter: Option<Control>,
    capture: Option<[bool; 21]>,
    last_snapshot: Option<Instant>,
    #[cfg(windows)]
    isolation_status: Option<String>,
    #[cfg(target_os = "macos")]
    mac_permission_status: Option<String>,
    #[cfg(target_os = "macos")]
    mac_probe: Option<mpsc::Receiver<Result<String, String>>>,
    #[cfg(target_os = "macos")]
    mac_visibility: Option<String>,
    next_scan: Instant,
    exiting: bool,
    hidden: bool,
    close_seen: bool,
    legacy_path: String,
    profile_path: String,
    visual_edit: bool,
    legacy_report: Option<ImportReport>,
    raw_map_name: String,
    preset_name: String,
    navigator: Navigator,
    nav_widgets: bool,
    nav_input_frame: Option<String>,
    preview_router: joy_core::advanced::Router,
    preview_config: Option<Config>,
    preview_outputs: [State; 2],
    universal_preview_source: Option<joy_core::universal::Source>,
    universal_preview_value: i32,
}
impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        inventory: Result<crate::devices::Inventory, String>,
    ) -> Self {
        let (draft, config_warning) = match load_config() {
            Ok(c) => (c, None),
            Err(e) => (
                Config::default(),
                Some(format!("{e}. Defaults loaded; original file not modified.")),
            ),
        };
        let (prefs, prefs_warning) = match Preferences::load() {
            Ok(p) => (p, None),
            Err(e) => (
                Preferences::default(),
                Some(format!(
                    "Preferences: {e}. Defaults loaded; original file not modified."
                )),
            ),
        };
        crate::locale::set(prefs.russian);
        apply_theme(&cc.egui_ctx, prefs.light);
        let (inventory, mut error) = match inventory {
            Ok(i) => (Some(i), None),
            Err(e) => (None, Some(e)),
        };
        let tray = match crate::tray::Tray::new(&cc.egui_ctx) {
            Ok(t) => Some(t),
            Err(e) => {
                error = Some(format!("Tray: {e}"));
                None
            }
        };
        let overlay = match crate::overlay::Overlay::new() {
            Ok(o) => Some(o),
            Err(e) => {
                error = Some(format!("Overlay: {e}"));
                None
            }
        };
        let status = Snapshot {
            config: Arc::new(draft.clone()),
            selected: prefs.primary.clone(),
            secondary: prefs.secondary.clone(),
            mode: prefs.mode,
            ..Default::default()
        };
        Self {
            worker: None,
            inventory,
            tray,
            overlay,
            status,
            pending: None,
            #[cfg(windows)]
            isolation_status: None,
            #[cfg(target_os = "macos")]
            mac_permission_status: None,
            #[cfg(target_os = "macos")]
            mac_probe: None,
            #[cfg(target_os = "macos")]
            mac_visibility: None,
            next_id: 1,
            prefs,
            draft,
            config_warning,
            prefs_warning,
            error,
            message: None,
            editing: false,
            edit_mode: Mode::Split,
            edit_secondary: false,
            filter: None,
            capture: None,
            last_snapshot: None,
            next_scan: Instant::now(),
            exiting: false,
            hidden: false,
            close_seen: false,
            legacy_path: String::new(),
            profile_path: String::new(),
            visual_edit: true,
            legacy_report: None,
            raw_map_name: String::new(),
            preset_name: String::new(),
            navigator: Navigator::default(),
            nav_widgets: false,
            nav_input_frame: None,
            preview_router: Default::default(),
            preview_config: None,
            preview_outputs: [State::default(); 2],
            universal_preview_source: None,
            universal_preview_value: 0,
        }
    }
    fn isolation_status_invalidate(&mut self) {
        #[cfg(windows)]
        {
            self.isolation_status = None;
        }
    }
    fn available(&self) -> bool {
        self.pending.is_none() && (self.worker.is_none() || self.online())
    }
    fn online(&self) -> bool {
        self.worker.is_some()
            && self
                .last_snapshot
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
    }
    fn can_enable(&self) -> bool {
        (self.status.selected.is_some()
            || self.status.secondary.is_some()
            || self.status.config.universal.has_desktop())
            && crate::devices::unique(&self.status.devices, self.status.selected.as_deref())
            && crate::devices::unique(&self.status.devices, self.status.secondary.as_deref())
            && !crate::devices::same_physical(
                &self.status.devices,
                self.status.selected.as_deref(),
                self.status.secondary.as_deref(),
            )
    }
    fn save_prefs(&mut self) {
        // Weak model identity is usable only for explicit selection in this session.
        let strong = |key: &Option<String>| {
            key.as_ref()
                .filter(|k| k.starts_with("serial:") || k.starts_with("path:"))
                .cloned()
        };
        self.prefs.primary = strong(&self.status.selected);
        self.prefs.secondary = strong(&self.status.secondary);
        self.prefs.mode = self.status.mode;
        match self.prefs.save() {
            Ok(()) => self.prefs_warning = None,
            Err(e) => self.prefs_warning = Some(format!("Cannot save preferences: {e}")),
        }
    }
    fn command(&mut self, command: Command, purpose: Purpose) {
        if self.pending.is_some() {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.message = None;
        match self
            .worker
            .as_ref()
            .ok_or("Worker unavailable".to_string())
            .and_then(|w| w.send(Request { id, command }))
        {
            Ok(()) => {
                self.pending = Some(Pending {
                    id,
                    since: Instant::now(),
                    purpose,
                });
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
    fn start(&mut self, ctx: &egui::Context) {
        if self.status.active || self.pending.is_some() || !self.can_enable() {
            return;
        }
        if self.worker.is_some() {
            if self.online() {
                self.command(
                    Command::Start {
                        config: self.status.config.as_ref().clone(),
                        mode: self.status.mode,
                        primary: self.status.selected.clone(),
                        secondary: self.status.secondary.clone(),
                    },
                    Purpose::Start,
                );
            }
            return;
        }
        let prepare = [
            self.status.selected.as_deref(),
            self.status.secondary.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(crate::devices::session_key);
        self.inventory = None;
        self.last_snapshot = None;
        match Worker::spawn(ctx) {
            Ok(w) => {
                self.worker = Some(w);
                let config = self.status.config.as_ref().clone();
                let mode = self.status.mode;
                let primary = self.status.selected.clone();
                let secondary = self.status.secondary.clone();
                if prepare {
                    self.open(ctx);
                    self.command(
                        Command::Prepare {
                            config,
                            mode,
                            primary,
                            secondary,
                        },
                        Purpose::Prepare,
                    );
                } else {
                    self.command(
                        Command::Start {
                            config,
                            mode,
                            primary,
                            secondary,
                        },
                        Purpose::Start,
                    );
                }
            }
            Err(e) => {
                self.error = Some(e);
                self.restore_inventory();
            }
        }
        if self.worker.is_some() && self.pending.is_none() {
            self.stop();
        }
    }
    fn restore_inventory(&mut self) {
        if self.inventory.is_none() {
            match crate::devices::Inventory::new(true) {
                Ok(i) => self.inventory = Some(i),
                Err(e) => {
                    let message = format!("SDL inventory: {e}");
                    self.error = Some(self.error.take().map_or_else(
                        || message.clone(),
                        |previous| format!("{previous}\n{message}"),
                    ));
                }
            }
        }
        self.next_scan = Instant::now();
    }
    fn stop(&mut self) {
        if let Some(mut worker) = self.worker.take()
            && let Err(e) = worker.shutdown()
        {
            self.error = Some(match self.error.take() {
                Some(previous) if previous == e => previous,
                Some(previous) => format!("{previous}\n{e}"),
                None => e,
            });
        }
        self.pending = None;
        self.last_snapshot = None;
        self.status.active = false;
        self.status.outputs = [State::default(); 2];
        self.status.extra_outputs = [State::default(); 2];
        self.status.desktop_armed = false;
        self.status.desktop_waiting = false;
        self.status.desktop_error = None;
        self.status.physical = None;
        self.status.secondary_state = None;
        self.status.raw = [None, None];
        self.status.standard = [None, None];
        self.status.input_errors = [None, None];
        self.status.links = [LinkState::Unselected; 2];
        self.status.quarantined = 0;
        self.status.feedback = [Default::default(); 2];
        self.status.feedback_errors = [None, None];
        self.status.feedback_supported = false;
        self.status.isolation_ids.clear();
        self.status.isolation_warning = None;
        self.isolation_status_invalidate();
        self.status.suspended = false;
        self.status.waiting_release = false;
        self.status.muted = [false; 2];
        self.status.poll_hz = 0;
        self.status.performance = Default::default();
        self.status.error = None;
        self.status.devices.clear();
        self.capture = None;
        if self
            .status
            .selected
            .as_deref()
            .is_some_and(crate::devices::session_key)
        {
            self.status.selected = None;
        }
        if self
            .status
            .secondary
            .as_deref()
            .is_some_and(crate::devices::session_key)
        {
            self.status.secondary = None;
        }
        #[cfg(target_os = "macos")]
        {
            self.mac_probe = None;
            self.mac_visibility = None;
        }
        self.restore_inventory();
    }
    fn persist_config(&mut self, c: Config) {
        match save_config(&c) {
            Ok(()) => {
                self.config_warning = None;
                self.message = Some("Bindings saved".into());
            }
            Err(e) => {
                self.config_warning = Some(e);
                self.message = Some("Bindings applied for this session only".into());
                return;
            }
        }
        if let Some(report) = self.legacy_report.take() {
            let o = report.overlay;
            self.prefs.overlay = o.enabled;
            self.prefs.scale = o.scale;
            self.prefs.absolute = o.position;
            self.prefs.corner = 1;
            self.prefs.margin_x = 20;
            self.prefs.margin_y = 20;
            self.save_prefs();
        }
    }
    fn receive(&mut self) {
        let (latest, fatal, ended) = if let Some(w) = &self.worker {
            match w.inbox.lock() {
                Ok(mut i) => (
                    i.latest.take(),
                    i.fatal.clone().or_else(|| i.pipe_error.clone()),
                    i.ended,
                ),
                Err(_) => (None, Some("Worker inbox unavailable".into()), true),
            }
        } else {
            (None, None, false)
        };
        if fatal.is_some() || ended {
            self.error = Some(fatal.unwrap_or_else(|| "Input engine stopped".into()));
            self.stop();
            return;
        }
        if let Some((received, s)) =
            latest.filter(|(received, _)| received.elapsed() < Duration::from_secs(2))
        {
            self.last_snapshot = Some(received);
            // Do not overwrite the selected settings with a pre-start snapshot.
            if !self.pending.as_ref().is_some_and(|p| {
                matches!(p.purpose, Purpose::Start | Purpose::Prepare) && s.applied_request != p.id
            }) {
                if self.pending.as_ref().is_some_and(|p| {
                    matches!(p.purpose, Purpose::Start | Purpose::Prepare)
                        && s.error.is_some()
                        && s.applied_request == p.id
                }) {
                    self.error = s.error;
                    self.stop();
                    return;
                }
                let old_mode = self.status.mode;
                let isolation_changed = self.status.isolation_ids != s.isolation_ids;
                self.status = s;
                if isolation_changed {
                    self.isolation_status_invalidate();
                }
                if let Some(p) = &self.pending
                    && self.status.applied_request == p.id
                {
                    let purpose = p.purpose;
                    self.pending = None;
                    if let Some(e) = &self.status.error {
                        self.error = Some(e.clone());
                        if matches!(purpose, Purpose::Suspend) {
                            self.editing = self.status.suspended;
                        }
                    } else {
                        match purpose {
                            Purpose::Apply => {
                                self.persist_config(self.status.config.as_ref().clone())
                            }
                            Purpose::Select | Purpose::Mode | Purpose::Start => self.save_prefs(),
                            Purpose::Prepare => {
                                self.message=Some("Select the controller(s) again in this input session, then Enable.".into());
                            }
                            Purpose::Suspend => {
                                self.editing = self.status.suspended;
                                self.capture = None;
                                self.navigator.reset();
                            }
                            #[cfg(windows)]
                            Purpose::Isolation => {
                                self.isolation_status_invalidate();
                            }
                            Purpose::DesktopInput => {}
                        }
                    }
                }
                if self.status.mode != old_mode {
                    self.save_prefs();
                }
            }
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.since.elapsed() > Duration::from_secs(12))
            || self.worker.is_some() && self.pending.is_none() && !self.online()
        {
            self.error = Some("Input engine stopped responding. Emulation disabled.".into());
            self.stop();
        }
    }
    fn scan(&mut self, visible: bool) {
        if self.worker.is_some() {
            return;
        }
        if Instant::now() >= self.next_scan {
            self.next_scan =
                Instant::now() + Duration::from_millis(if !visible { 500 } else { 200 });
            if let Some(i) = &mut self.inventory {
                match i.scan() {
                    Ok(devices) => self.status.devices = devices,
                    Err(e) => {
                        self.error = Some(e);
                        self.status.devices.clear();
                    }
                }
                self.status.quarantined = i.quarantined();
            }
        }
        if !visible {
            if let Some(i) = &mut self.inventory {
                i.pump();
            }
            return;
        }
        if let Some(i) = &mut self.inventory {
            i.pump();
            let a = i.read(self.status.selected.as_deref(), &self.status.config, false);
            let b = i.read(self.status.secondary.as_deref(), &self.status.config, true);
            self.status.input_errors = [a.as_ref().err().cloned(), b.as_ref().err().cloned()];
            self.status.physical = a.ok().flatten();
            self.status.secondary_state = b.ok().flatten();
            self.status.standard = [
                i.standard(self.status.selected.as_deref()),
                i.standard(self.status.secondary.as_deref()),
            ];
            self.status.raw = [
                i.raw_sample(self.status.selected.as_deref()),
                i.raw_sample(self.status.secondary.as_deref()),
            ];
        }
    }
    fn select(&mut self, primary: Option<String>, secondary: Option<String>) {
        if !self.available()
            || crate::devices::same_physical(
                &self.status.devices,
                primary.as_deref(),
                secondary.as_deref(),
            )
        {
            return;
        }
        if self.worker.is_some() {
            self.command(Command::Select { primary, secondary }, Purpose::Select);
        } else {
            self.status.selected = primary;
            self.status.secondary = secondary;
            self.save_prefs();
        }
    }
    fn mode(&mut self, mode: Mode) {
        if !self.available() {
            return;
        }
        if self.worker.is_some() {
            self.command(Command::Mode(mode), Purpose::Mode);
        } else {
            self.status.mode = mode;
            self.save_prefs();
        }
    }
    fn edit(&mut self, value: bool) {
        if value == self.editing || !self.available() {
            return;
        }
        if value {
            self.nav_widgets = false;
            self.edit_mode = self.status.mode;
            self.filter = None;
            self.navigator.reset();
            self.universal_preview_source = None;
            self.universal_preview_value = 0;
        }
        if self.worker.is_some() {
            self.command(Command::Suspend(value), Purpose::Suspend);
            return;
        }
        self.editing = value;
        self.capture = None;
        self.navigator.reset();
    }
    fn toggle_overlay(&mut self) {
        self.prefs.overlay = !self.prefs.overlay;
        self.save_prefs();
    }
    fn open(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
    fn quit(&mut self, ctx: &egui::Context) {
        self.exiting = true;
        self.worker.take();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    fn tray_actions(&mut self, ctx: &egui::Context) {
        use crate::tray::Action;
        let actions = self.tray.as_ref().map(|t| t.drain()).unwrap_or_default();
        for action in actions {
            match action {
                Action::Open => self.open(ctx),
                Action::Settings => {
                    self.open(ctx);
                    self.edit(true);
                }
                Action::Toggle => {
                    if self.status.active {
                        self.stop();
                    } else {
                        self.editing = false;
                        self.start(ctx);
                    }
                }
                Action::Cancel => self.stop(),
                Action::DesktopInputOff => {
                    self.command(Command::DesktopInput(false), Purpose::DesktopInput)
                }
                Action::Overlay => self.toggle_overlay(),
                Action::Quit => self.quit(ctx),
                Action::Mode(m) => self.mode(m),
                Action::Primary(p) => self.select(p, self.status.secondary.clone()),
                Action::Secondary(s) => self.select(self.status.selected.clone(), s),
            }
        }
    }
    fn capture_input(&mut self) {
        let Some(mut armed) = self.capture else {
            return;
        };
        let state = self.preview_input(self.edit_secondary);
        if let Some(s) = state {
            for (i, c) in Control::ALL.into_iter().enumerate() {
                let (neutral, active) = match c.kind() {
                    0 => (s.value(c).abs() < 8000, s.value(c).abs() > 18000),
                    1 => (s.value(c) < 30, s.value(c) > 160),
                    _ => (!s.pressed(c), s.pressed(c)),
                };
                if neutral {
                    armed[i] = true;
                }
                if armed[i] && active {
                    self.filter = Some(c);
                    self.capture = None;
                    self.navigator.reset();
                    return;
                }
            }
            self.capture = Some(armed);
        } else {
            self.capture = None;
        }
    }
    fn layout(&self, secondary: bool) -> Layout {
        let key = if secondary {
            self.status.secondary.as_deref()
        } else {
            self.status.selected.as_deref()
        };
        let vid = self
            .status
            .devices
            .iter()
            .find(|d| crate::devices::same_selection(key, Some(&d.key)))
            .map_or(0, |d| d.vid);
        Layout::from_vendor(vid)
    }
    fn appearance(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(tr("Appearance"))
            .id_salt("Appearance")
            .show(ui, |ui| {
                let old = (self.prefs.light, self.prefs.russian);
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Theme"));
                    ui.selectable_value(&mut self.prefs.light, false, tr("Dark"));
                    ui.selectable_value(&mut self.prefs.light, true, tr("Light"));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Language"));
                    ui.selectable_value(&mut self.prefs.russian, false, tr("English"));
                    ui.selectable_value(&mut self.prefs.russian, true, tr("Русский"));
                });
                if old != (self.prefs.light, self.prefs.russian) {
                    crate::locale::set(self.prefs.russian);
                    apply_theme(ui.ctx(), self.prefs.light);
                    self.save_prefs();
                }
            });
    }
    fn validate_draft(&self) -> Result<(), String> {
        if self.status.active
            && self.draft.universal.output_count != self.status.config.universal.output_count
        {
            return Err("Disable emulation before changing the number of outputs".into());
        }
        self.draft.validate().and_then(|()|{
            for (i,(key,selection)) in [(&self.status.selected,&self.draft.raw_primary),(&self.status.secondary,&self.draft.raw_secondary)].into_iter().enumerate(){
                if let (Some(key),Some(sel),Some(sample))=(key.as_deref(),selection.as_ref(),self.status.raw[i].as_ref())
                    && let Some(device)=self.status.devices.iter().find(|d|crate::devices::same_selection(Some(key),Some(&d.key))&&sel.platform==std::env::consts::OS&&crate::devices::equivalent(&sel.device_key,&d.key)){
                        if !sel.matches(&device.key,std::env::consts::OS)||!sel.matches_transport(&device.transport){return Err("Raw mapping identity or transport changed. Reassign or use SDL3 standard before Apply.".into());}
                        if !sel.matches_layout(sample.axes.len(),sample.buttons.len(),sample.hat_count){return Err("Raw layout changed. Reassign or use SDL3 standard before Apply.".into());}
                        let map=self.draft.raw_maps.iter().find(|m|m.name==sel.map).ok_or("Raw mapping missing")?;
                        map.decode(&sample.axes,&sample.buttons,sample.hat)?;
                    }
            }
            Ok(())
        })
    }
    fn apply_draft(&mut self) {
        if !self.available() {
            return;
        }
        if let Err(e) = self.validate_draft() {
            self.error = Some(e);
            return;
        }
        if self.worker.is_some() {
            self.command(Command::Apply(self.draft.clone()), Purpose::Apply);
        } else {
            self.status.config = Arc::new(self.draft.clone());
            self.persist_config(self.draft.clone());
        }
    }
    fn update_preview(&mut self) {
        if !self.editing || self.hidden {
            self.preview_router.reset();
            self.preview_config = None;
            self.preview_outputs = [State::default(); 2];
            return;
        }
        if self.preview_config.as_ref() != Some(&self.draft) {
            self.preview_router.reset();
            self.preview_config = Some(self.draft.clone());
        }
        let primary = self.preview_input(false);
        let secondary = self.preview_input(true);
        self.preview_outputs =
            self.preview_router
                .route(&self.draft, self.edit_mode, primary, secondary);
    }
    fn navigation_ready(&self) -> bool {
        self.editing
            && !self.hidden
            && !self.exiting
            && self.pending.is_none()
            && self.capture.is_none()
            && !self.status.desktop_armed
            && !self.status.desktop_waiting
            && (self.worker.is_none()
                || self
                    .last_snapshot
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(250)))
            && (!self.status.active || self.status.suspended)
    }
    fn navigation_identity(&self) -> Option<String> {
        self.status.standard[0]?;
        let selected = self.status.selected.as_deref()?;
        if !crate::devices::unique(&self.status.devices, Some(selected)) {
            return None;
        }
        if self.status.active && self.status.links[0] != LinkState::Ready {
            return None;
        }
        let device = self
            .status
            .devices
            .iter()
            .find(|d| crate::devices::same_selection(Some(selected), Some(&d.key)))?;
        Some(format!(
            "{}:{}:{}",
            self.worker.is_some(),
            device.id,
            device.key
        ))
    }
    fn navigate(&mut self, ctx: &egui::Context) {
        if !self.prefs.controller_navigation
            || !self.navigation_ready()
            || !ctx.input(|i| {
                i.focused
                    && !i.viewport().close_requested()
                    && !i.viewport().minimized.unwrap_or(false)
            })
        {
            self.navigator.reset();
            return;
        }
        if self.nav_widgets {
            return;
        }
        // Primary owns navigation even while the Secondary profile is selected.
        let identity = self.navigation_identity();
        let edges = self
            .navigator
            .edges(identity.as_deref(), self.status.standard[0]);
        if edges == 0 {
            return;
        }
        let hit = |c: Control| edges & c.mask() != 0;
        if hit(Control::R3) {
            self.nav_widgets = true;
            self.navigator.reset();
            ctx.request_repaint();
            return;
        }
        if hit(Control::Start) {
            if self.draft != *self.status.config || self.legacy_report.is_some() {
                self.apply_draft();
            }
            return;
        }
        if hit(Control::Back) {
            if self.draft == *self.status.config && self.legacy_report.is_none() {
                self.edit(false);
            } else {
                self.message =
                    Some("Apply or discard edits before leaving with the controller.".into());
            }
            return;
        }
        if hit(Control::B) {
            self.navigator.choice = false;
            self.filter = None;
            self.navigator.reset();
            return;
        }
        if hit(Control::LB) {
            self.edit_mode = Mode::ALL[(self.edit_mode.index() + 3) % 4];
            self.navigator.choice = false;
        }
        if hit(Control::RB) {
            self.edit_mode = self.edit_mode.next();
            self.navigator.choice = false;
        }
        if hit(Control::Y) {
            self.edit_secondary = !self.edit_secondary;
            self.filter = None;
            self.navigator.choice = false;
        }
        if hit(Control::X) {
            self.navigator.player = 1 - self.navigator.player;
            self.navigator.choice = false;
        }
        if self.edit_mode == Mode::P1 {
            self.navigator.player = 0;
        }
        if self.edit_mode == Mode::P2 {
            self.navigator.player = 1;
        }
        let mut i = Control::ALL
            .iter()
            .position(|c| Some(*c) == self.filter)
            .unwrap_or(0);
        if hit(Control::Up) {
            i = (i + 20) % 21;
            self.navigator.candidate = 0;
            self.navigator.choice = false;
        }
        if hit(Control::Down) {
            i = (i + 1) % 21;
            self.navigator.candidate = 0;
            self.navigator.choice = false;
        }
        self.filter = Some(Control::ALL[i]);
        if hit(Control::Left) || hit(Control::Right) {
            if !self.navigator.choice {
                self.navigator.candidate = self
                    .draft
                    .target_for(
                        self.edit_secondary,
                        self.edit_mode,
                        Control::ALL[i],
                        Player::ALL[self.navigator.player],
                    )
                    .and_then(|c| Control::ALL.iter().position(|v| *v == c))
                    .map_or(0, |i| i + 1);
            }
            self.navigator.candidate =
                (self.navigator.candidate + if hit(Control::Left) { 21 } else { 1 }) % 22;
            self.navigator.choice = true;
        }
        if hit(Control::A) && self.navigator.choice {
            let target = self
                .navigator
                .candidate
                .checked_sub(1)
                .and_then(|i| Control::ALL.get(i))
                .copied();
            self.draft.set_target_for(
                self.edit_secondary,
                self.edit_mode,
                Control::ALL[i],
                Player::ALL[self.navigator.player],
                target,
            );
            self.navigator.choice = false;
        }
        ctx.request_repaint();
    }
    fn navigation_ui(&mut self, ui: &mut egui::Ui) {
        if ui
            .checkbox(
                &mut self.prefs.controller_navigation,
                tr("Controller navigation"),
            )
            .changed()
        {
            self.navigator.reset();
            self.save_prefs();
        }
        if !self.prefs.controller_navigation {
            self.nav_widgets = false;
            return;
        }
        if !self.navigation_ready() {
            ui.label(tr(
                "Controller navigation is available only while output is paused.",
            ));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_value(&mut self.nav_widgets, false, tr("Binding navigation"))
                .changed()
            {
                self.navigator.reset();
            }
            if ui
                .selectable_value(&mut self.nav_widgets, true, tr("Settings navigation"))
                .changed()
            {
                self.navigator.reset();
            }
        });
        if self.nav_widgets {
            ui.label(tr("LB/RB or Y/X: previous/next focus · D-pad: adjust · A: activate · B: cancel · R3: bindings"));
            return;
        }
        ui.label(tr("D-pad: control / target · LB/RB: mode · X: player · Y: role · A: assign · B: cancel · Start: apply · Back: close"));
        ui.label(tr("R3: settings navigation"));
        let target = if self.navigator.choice {
            self.navigator
                .candidate
                .checked_sub(1)
                .and_then(|i| Control::ALL.get(i))
                .copied()
        } else {
            self.filter.and_then(|c| {
                self.draft.target_for(
                    self.edit_secondary,
                    self.edit_mode,
                    c,
                    Player::ALL[self.navigator.player],
                )
            })
        };
        let target = target.map(Control::name).unwrap_or(tr("Unbound"));
        ui.horizontal_wrapped(|ui| {
            ui.label(
                self.filter
                    .map(Control::name)
                    .unwrap_or(tr("Select control")),
            );
            ui.colored_label(
                tone(ui, if self.navigator.player == 0 { P1 } else { P2 }),
                format!("→ P{} {target}", self.navigator.player + 1),
            );
        });
    }
    fn overlay_editor(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(tr("Overlay"))
            .id_salt("Overlay")
            .show(ui, |ui| {
                let old = (
                    self.prefs.overlay,
                    self.prefs.corner,
                    self.prefs.scale,
                    self.prefs.margin_x,
                    self.prefs.margin_y,
                    self.prefs.overlay_opacity,
                    self.prefs.overlay_detailed,
                    self.prefs.absolute,
                );
                ui.checkbox(&mut self.prefs.overlay, tr("Overlay"));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.prefs.overlay_detailed, false, tr("Compact"));
                    ui.selectable_value(&mut self.prefs.overlay_detailed, true, tr("Detailed"));
                });
                let corners = ["Top left", "Top right", "Bottom left", "Bottom right"];
                egui::ComboBox::from_id_salt("overlay_corner")
                    .selected_text(tr(corners[self.prefs.corner as usize]))
                    .show_ui(ui, |ui| {
                        for (i, c) in corners.into_iter().enumerate() {
                            ui.selectable_value(&mut self.prefs.corner, i as u8, tr(c));
                        }
                    });
                ui.add(
                    egui::Slider::new(&mut self.prefs.scale, 50..=300)
                        .suffix("%")
                        .text(tr("Scale")),
                );
                ui.add(
                    egui::Slider::new(&mut self.prefs.overlay_opacity, 25..=100)
                        .suffix("%")
                        .text(tr("Opacity")),
                );
                ui.add(egui::Slider::new(&mut self.prefs.margin_x, 0..=500).text(tr("X offset")));
                ui.add(egui::Slider::new(&mut self.prefs.margin_y, 0..=500).text(tr("Y offset")));
                if (old.1, old.3, old.4)
                    != (self.prefs.corner, self.prefs.margin_x, self.prefs.margin_y)
                {
                    self.prefs.absolute = None;
                }
                if let Some([x, y]) = self.prefs.absolute {
                    ui.label(format!("{x}, {y}"));
                    if ui.button(tr("Use corner")).clicked() {
                        self.prefs.absolute = None;
                    }
                }
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 140.0),
                    egui::Sense::hover(),
                );
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 6.0, Color32::from_rgb(73, 81, 90));
                let w = (190.0 * self.prefs.scale as f32 / 100.0 * 0.28).min(rect.width());
                let h = (44.0 * self.prefs.scale as f32 / 100.0 * 0.28).min(rect.height());
                let mx = (self.prefs.margin_x as f32 * 0.28).min((rect.width() - w).max(0.0));
                let my = (self.prefs.margin_y as f32 * 0.28).min((rect.height() - h).max(0.0));
                let x = if self.prefs.corner.is_multiple_of(2) {
                    rect.left() + mx
                } else {
                    rect.right() - w - mx
                };
                let y = if self.prefs.corner < 2 {
                    rect.top() + my
                } else {
                    rect.bottom() - h - my
                };
                let overlay = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
                p.rect_filled(
                    overlay,
                    3.0,
                    Color32::from_rgba_unmultiplied(
                        17,
                        19,
                        24,
                        (255 * u16::from(self.prefs.overlay_opacity) / 100) as u8,
                    ),
                );
                p.text(
                    overlay.center(),
                    egui::Align2::CENTER_CENTER,
                    &if self.prefs.overlay_detailed {
                        format!("{} · {} Hz", self.status.mode.name(), self.status.poll_hz)
                    } else {
                        self.status.mode.name().to_owned()
                    },
                    egui::FontId::proportional((h * 0.42).max(5.0)),
                    Color32::WHITE,
                );
                if old
                    != (
                        self.prefs.overlay,
                        self.prefs.corner,
                        self.prefs.scale,
                        self.prefs.margin_x,
                        self.prefs.margin_y,
                        self.prefs.overlay_opacity,
                        self.prefs.overlay_detailed,
                        self.prefs.absolute,
                    )
                {
                    self.save_prefs();
                }
            });
    }
    fn main_view(&mut self, ui: &mut egui::Ui) {
        let available = self.available();
        let active = self.status.active && self.online();
        for secondary in [false, true] {
            let mut chosen = if secondary {
                self.status.secondary.clone()
            } else {
                self.status.selected.clone()
            };
            let original = chosen.clone();
            let other = if secondary {
                &self.status.selected
            } else {
                &self.status.secondary
            };
            ui.horizontal(|ui| {
                ui.label(tr(if secondary { "Secondary" } else { "Primary" }));
                let name = self
                    .status
                    .devices
                    .iter()
                    .find(|d| crate::devices::same_selection(chosen.as_deref(), Some(&d.key)))
                    .map(|d| format!("{} · #{}", d.name, d.id))
                    .unwrap_or_else(|| {
                        tr(if chosen.is_some() {
                            "Disconnected"
                        } else {
                            "None"
                        })
                        .into()
                    });
                ui.add_enabled_ui(available, |ui| {
                    egui::ComboBox::from_id_salt(("controller", secondary))
                        .width(350.0)
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen, None, tr("None"));
                            for d in &self.status.devices {
                                if !crate::devices::same_physical(
                                    &self.status.devices,
                                    other.as_deref(),
                                    Some(&d.key),
                                ) {
                                    ui.add_enabled_ui(
                                        crate::devices::unique(&self.status.devices, Some(&d.key)),
                                        |ui| {
                                            ui.selectable_value(
                                                &mut chosen,
                                                Some(d.key.clone()),
                                                format!("{} · #{}", d.name, d.id),
                                            );
                                        },
                                    );
                                }
                            }
                        });
                });
            });
            if chosen != original {
                if secondary {
                    self.select(self.status.selected.clone(), chosen);
                } else {
                    self.select(chosen, self.status.secondary.clone());
                }
            }
        }
        ui.horizontal(|ui| {
            let label = if self.status.active {
                "Disable"
            } else {
                "Enable"
            };
            if ui
                .add_enabled(
                    self.status.active || available && self.can_enable(),
                    egui::Button::new(tr(label)),
                )
                .clicked()
            {
                if self.status.active {
                    self.stop();
                } else {
                    self.start(ui.ctx());
                }
            }
            if self.worker.is_some()
                && !self.status.active
                && ui.button(tr("Cancel session")).clicked()
            {
                self.stop();
            }
            for mode in Mode::ALL {
                if ui
                    .add_enabled_ui(available, |ui| {
                        ui.selectable_label(self.status.mode == mode, mode.name())
                    })
                    .inner
                    .clicked()
                {
                    self.mode(mode);
                }
            }
            if ui
                .add_enabled(available, egui::Button::new(tr("Edit bindings")))
                .clicked()
            {
                self.edit(true);
            }
            let mut overlay = self.prefs.overlay;
            if ui.checkbox(&mut overlay, tr("Overlay")).changed() {
                self.toggle_overlay();
            }
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            monitor_model(
                &mut cols[0],
                "Primary",
                self.status.physical,
                Color32::from_rgb(130, 145, 165),
                "No input",
                self.layout(false),
                None,
                false,
            );
            monitor_model(
                &mut cols[1],
                "Secondary",
                self.status.secondary_state,
                Color32::from_rgb(130, 145, 165),
                "No input",
                self.layout(true),
                None,
                false,
            );
        });
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            monitor(
                &mut cols[0],
                "P1",
                active.then_some(self.status.outputs[0]),
                P1,
                "Inactive",
                false,
            );
            monitor(
                &mut cols[1],
                "P2",
                active.then_some(self.status.outputs[1]),
                P2,
                "Inactive",
                false,
            );
        });
        if self.status.config.universal.output_count > 2 {
            ui.columns(2, |cols| {
                for i in 0..usize::from(self.status.config.universal.output_count - 2) {
                    monitor(
                        &mut cols[i],
                        if i == 0 { "P3" } else { "P4" },
                        active.then_some(self.status.extra_outputs[i]),
                        if i == 0 {
                            Color32::from_rgb(62, 182, 146)
                        } else {
                            Color32::from_rgb(224, 163, 84)
                        },
                        "Inactive",
                        false,
                    );
                }
            });
        }
        if self.status.config.universal.has_desktop() {
            ui.horizontal_wrapped(|ui| {
                let armed = self.status.desktop_armed;
                let can_arm = active
                    && available
                    && !self.status.suspended
                    && !self.status.waiting_release
                    && !self
                        .status
                        .config
                        .universal
                        .sources(self.status.mode)
                        .is_empty();
                if ui
                    .add_enabled(
                        available && (armed || can_arm),
                        egui::Button::new(tr(if armed {
                            "Disarm keyboard / mouse"
                        } else {
                            "Arm keyboard / mouse"
                        })),
                    )
                    .clicked()
                {
                    self.command(Command::DesktopInput(!armed), Purpose::DesktopInput);
                }
                ui.label(tr(if self.status.desktop_waiting {
                    "Release mapped keys and mouse buttons"
                } else if armed {
                    "Keyboard / mouse armed · Esc to stop"
                } else {
                    "Keyboard / mouse off"
                }));
            });
            if let Some(e) = &self.status.desktop_error {
                ui.colored_label(tone(ui, WARN), tr(e));
            }
        }
        egui::CollapsingHeader::new(tr("Routing"))
            .id_salt("Routing")
            .show(ui, |ui| {
                let primary = (active
                    && !self.status.suspended
                    && !self.status.waiting_release
                    && self.status.links[0] == LinkState::Ready)
                    .then_some(self.status.physical)
                    .flatten();
                let secondary = (active
                    && !self.status.suspended
                    && !self.status.waiting_release
                    && self.status.links[1] == LinkState::Ready)
                    .then_some(self.status.secondary_state)
                    .flatten();
                instrument::routes(
                    ui,
                    &self.status.config,
                    self.status.mode,
                    false,
                    primary,
                    primary,
                    None,
                    self.status.outputs,
                );
                if self.status.secondary.is_some() {
                    ui.separator();
                    instrument::routes(
                        ui,
                        &self.status.config,
                        self.status.mode,
                        true,
                        secondary,
                        primary,
                        None,
                        self.status.outputs,
                    );
                }
            });
        self.appearance(ui);
        self.overlay_editor(ui);
        if self.status.active && self.status.selected.is_some() && self.status.physical.is_none() {
            ui.colored_label(tone(ui,WARN),tr("Primary disconnected. Its contribution is neutral; virtual devices remain connected."));
        }
        if active {
            let perf = &self.status.performance;
            ui.label(format!(
                "{} / {} Hz · {} {} µs",
                self.status.poll_hz,
                perf.target_hz,
                tr("Routing p95"),
                perf.route_p95_us
            ));
            egui::CollapsingHeader::new(tr("Performance"))
                .id_salt("Performance")
                .show(ui, |ui| {
                    ui.label(format!(
                        "{}: {} / {} µs",
                        tr("Loop p95 / p99"),
                        perf.loop_p95_us,
                        perf.loop_p99_us
                    ));
                    ui.label(format!(
                        "{}: {} µs · {}: {} µs",
                        tr("Interval p95"),
                        perf.interval_p95_us,
                        tr("Output p95"),
                        perf.output_p95_us
                    ));
                    ui.label(format!(
                        "{}: {} · {}: {}",
                        tr("Overruns"),
                        perf.overruns,
                        tr("Reports/s"),
                        perf.reports_per_second
                    ));
                });
            if self.status.muted[0] || self.status.muted[1] {
                ui.colored_label(
                    tone(ui, WARN),
                    format!(
                        "{}: {}{}",
                        tr("Muted"),
                        if self.status.muted[0] { "P1 " } else { "" },
                        if self.status.muted[1] { "P2" } else { "" }
                    ),
                );
            }
        }
        if self.status.waiting_release {
            ui.colored_label(
                tone(ui, WARN),
                tr("Release buttons, triggers and sticks to resume output."),
            );
        }
        if self.draft != *self.status.config {
            ui.colored_label(
                tone(ui, WARN),
                tr("Unsaved binding edits — open Settings to apply or discard."),
            );
        }
        if !self.status.active {
            #[cfg(windows)]
            ui.hyperlink_to(
                tr("HIDMaestro driver setup"),
                "https://hidmaestro.org/docs/reference/driver-install-and-signing/",
            );
            #[cfg(target_os="macos")] ui.colored_label(tone(ui,WARN),tr("Experimental generic HID output. macOS authorization and game compatibility may be required."));
        }
        if self.status.active {
            for i in 0..2 {
                let role = if i == 0 { "Primary" } else { "Secondary" };
                let state = self.status.links[i];
                let label = match state {
                    LinkState::Unselected => "Not selected",
                    LinkState::Missing => "Disconnected",
                    LinkState::Ambiguous => "Identity conflict",
                    LinkState::Reselect => "Confirm replacement",
                    LinkState::Release => "Release controls",
                    LinkState::Ready => "Ready",
                };
                ui.horizontal(|ui| {
                    ui.colored_label(
                        if state == LinkState::Ready {
                            GOOD
                        } else {
                            WARN
                        },
                        format!("{}: {}", tr(role), tr(label)),
                    );
                    if state == LinkState::Ready
                        && !self.status.suspended
                        && !self.status.waiting_release
                    {
                        let raw = if i == 0 {
                            self.status.physical
                        } else {
                            self.status.secondary_state
                        };
                        if let Some(raw) = raw {
                            let prepared = joy_core::advanced::prepared(
                                &self.status.config,
                                self.status.mode,
                                i == 1,
                                raw,
                            );
                            let layer = joy_core::advanced::active_layer(
                                self.status.config.advanced(i == 1, self.status.mode),
                                prepared,
                            );
                            ui.label(layer.map(|l| l.name.as_str()).unwrap_or(tr("Base")));
                        }
                    }
                    if state == LinkState::Reselect
                        && ui
                            .add_enabled(available, egui::Button::new(tr("Confirm controller")))
                            .clicked()
                    {
                        self.select(self.status.selected.clone(), self.status.secondary.clone());
                    }
                });
                if let Some(e) = &self.status.feedback_errors[i] {
                    ui.colored_label(
                        tone(ui, WARN),
                        format!("{} {}: {e}", tr(role), tr("Vibration")),
                    );
                }
            }
        }
        egui::CollapsingHeader::new(tr("Devices & isolation")).id_salt("Devices & isolation").show(ui,|ui|{
            for d in &self.status.devices {
                ui.horizontal_wrapped(|ui|{ui.label(&d.name);ui.monospace(format!("{:04X}:{:04X}",d.vid,d.pid));ui.label(tr(&d.transport));if let Some(b)=d.battery{ui.label(format!("{b}%"));}ui.label(tr(if d.key.starts_with("serial:"){"Serial ID"}else if d.strong{"Interface ID"}else{"Session only"}));ui.label(tr(&d.origin));if d.rumble{ui.label(tr("Vibration"));}if let Some(id)=&d.pnp_id&& ui.small_button(tr("Copy device ID")).clicked(){ui.ctx().copy_text(id.clone());}if let Some(id)=&d.container_id&& ui.small_button(tr("Copy container ID")).clicked(){ui.ctx().copy_text(id.clone());}});
            }
            if self.status.quarantined>0{ui.label(format!("{}: {}",tr("Excluded devices"),self.status.quarantined));}
            if self.worker.is_none(){
                for (secondary,key) in [(false,self.status.selected.clone()),(true,self.status.secondary.clone())]{
                    let can_test=key.as_deref().is_some_and(|k|self.status.devices.iter().any(|d|crate::devices::same_selection(Some(k),Some(&d.key))&&d.rumble));
                    let label=if secondary{tr("Test Secondary vibration")}else{tr("Test Primary vibration")};
                    if ui.add_enabled(can_test,egui::Button::new(label)).clicked()
                        && let Some(inventory)=&self.inventory{match inventory.rumble(key.as_deref(),joy_core::device_engine::Rumble{low:18000,high:9000},200){Ok(())=>self.message=Some("Physical vibration request accepted by SDL3".into()),Err(e)=>self.error=Some(e)}}
                }
            }

            #[cfg(windows)] {
                ui.label(tr("Input filtering does not hide physical controllers from other applications. Configure HidHide if the game receives duplicate input."));
                if self.isolation_status.is_none()||ui.button(tr("Refresh HidHide status")).clicked(){self.isolation_status=Some(crate::isolation_windows::status());}
                if let Some(status)=&self.isolation_status{ui.label(status);}
                if let Some(warning)=&self.status.isolation_warning{ui.colored_label(tone(ui,WARN),warning);}
                if ui.button(tr("Check persistent hiding for selected controllers")).clicked(){
                    let report=crate::devices::isolation_targets(&self.status.devices,self.status.selected.as_deref(),self.status.secondary.as_deref()).and_then(|ids|crate::isolation_windows::persistent_coverage(&ids));
                    let coverage=match report{Ok((covered,total))=>format!("Persistent list: {covered}/{total} selected HID interfaces. This does not prove other applications cannot read them."),Err(e)=>e};
                    self.isolation_status=Some(format!("{}\n{coverage}",crate::isolation_windows::status()));
                }
                let enabled=!self.status.isolation_ids.is_empty();
                if enabled{ui.label(format!("{}: {}",tr("Session hiding requested for interfaces"),self.status.isolation_ids.len()));}
                ui.label(tr("Session hiding affects access by other applications. It requires an active HidHide configuration and a compatible driver. It ends on selection change, disconnect or worker exit."));
                if ui.add_enabled(active&&available,egui::Button::new(tr(if enabled{"Release session hiding"}else{"Hide selected interfaces for this session"}))).clicked(){self.command(Command::Isolation(!enabled),Purpose::Isolation);}
                ui.label(tr("Other interfaces and applications already holding open handles may still receive input."));
                ui.hyperlink_to(tr("HidHide setup"),"https://docs.nefarius.at/projects/HidHide/Simple-Setup-Guide/");
                if let Ok(exe)=std::env::current_exe(){ui.horizontal_wrapped(|ui|{ui.label(tr("Allow this executable in HidHide:"));if ui.button(tr("Copy path")).clicked(){ui.ctx().copy_text(exe.to_string_lossy().into_owned());}});}
            }
            #[cfg(target_os="macos")] {
                ui.label(tr("System-wide hiding is not available. Physical controllers may also be visible to other applications."));
                if ui.button(tr("Check macOS permissions")).clicked(){self.mac_permission_status=Some(crate::macos_identity::permission_status());}
                if ui.button(tr("Request Input Monitoring")).clicked(){
                    let _=crate::macos_identity::request_input();
                    self.mac_permission_status=Some(crate::macos_identity::permission_status());
                }
                if let Some(status)=&self.mac_permission_status{ui.label(status);}
                if ui.add_enabled(active&&self.mac_probe.is_none(),egui::Button::new(tr("Check virtual device visibility"))).clicked(){
                    let (tx,rx)=mpsc::channel();self.mac_probe=Some(rx);self.mac_visibility=None;let ctx=ui.ctx().clone();
                    thread::spawn(move||{let result=(||->Result<String,String>{let exe=std::env::current_exe().map_err(|e|e.to_string())?;let mut child=ProcessCommand::new(exe).arg("--inspect-virtual").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e|e.to_string())?;
                        let deadline=Instant::now()+Duration::from_secs(5);loop{match child.try_wait(){Ok(Some(_))=>break,Ok(None) if Instant::now()<deadline=>thread::sleep(Duration::from_millis(50)),_=>{let _=child.kill();let _=child.wait();return Err("Visibility probe timed out".into());}}}
                        let out=child.wait_with_output().map_err(|e|e.to_string())?;if out.status.success(){Ok(String::from_utf8_lossy(&out.stdout).into_owned())}else{Err(String::from_utf8_lossy(&out.stderr).into_owned())}})();let _=tx.send(result);ctx.request_repaint();});
                }
                if self.mac_probe.is_some(){ui.spinner();}
                if active&& let Some(report)=&self.mac_visibility{ui.label(report);}

                ui.hyperlink_to(tr("Virtual HID entitlement"),"https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.hid.virtual.device");
                ui.label(tr("Generic HID output is not an Xbox controller. GameController may ignore virtual HID devices."));
            }
        });
        if self.status.devices.is_empty() {
            ui.label(tr(
                "Connect an Xbox or DualSense controller via USB or Bluetooth.",
            ));
            if self.worker.is_none() && ui.button(tr("Refresh devices")).clicked() {
                self.restore_inventory();
            }
        }
        if self.status.devices.iter().any(|d| !d.strong) {
            ui.colored_label(tone(ui,WARN),tr("Session-only controllers require selection in the worker before Enable; reconnect requires selecting the new instance."));
        }
        if self
            .status
            .devices
            .iter()
            .any(|d| !crate::devices::unique(&self.status.devices, Some(&d.key)))
        {
            ui.colored_label(
                tone(ui, WARN),
                tr("Conflicting stable identities require separate session selections."),
            );
        }
        if let Some(d) =
            self.status.devices.iter().find(|d| {
                crate::devices::same_selection(self.status.selected.as_deref(), Some(&d.key))
            })
            && !d.guide
            && self.status.config.cycle_button == Some(Control::Guide)
        {
            ui.colored_label(
                tone(ui, WARN),
                tr("Guide unavailable. Choose another cycle button in settings."),
            );
        }
    }
    fn preview_input(&self, secondary: bool) -> Option<State> {
        let (chosen, selection, live, applied) = if secondary {
            (
                &self.status.secondary,
                &self.draft.raw_secondary,
                self.status.secondary_state,
                &self.status.config.raw_secondary,
            )
        } else {
            (
                &self.status.selected,
                &self.draft.raw_primary,
                self.status.physical,
                &self.status.config.raw_primary,
            )
        };
        let device = self
            .status
            .devices
            .iter()
            .find(|d| crate::devices::same_selection(chosen.as_deref(), Some(&d.key)))?;
        let matches = |s: &RawSelection| {
            s.platform == std::env::consts::OS
                && crate::devices::equivalent(&s.device_key, &device.key)
        };
        if let Some(sel) = selection.as_ref().filter(|s| matches(s)) {
            if !sel.matches(&device.key, std::env::consts::OS)
                || !sel.matches_transport(&device.transport)
            {
                return None;
            }
            let sample = self.status.raw[secondary as usize].as_ref()?;
            let m = self.draft.raw_maps.iter().find(|m| m.name == sel.map)?;
            if !sel.matches_layout(sample.axes.len(), sample.buttons.len(), sample.hat_count) {
                return None;
            }
            return m.decode(&sample.axes, &sample.buttons, sample.hat).ok();
        }
        if applied.as_ref().is_some_and(matches) {
            self.status.standard[secondary as usize]
        } else {
            live
        }
    }
    fn raw_mapping_ui(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(tr("Physical mapping (legacy / SDL3)")).id_salt("Physical mapping (legacy / SDL3)").show(ui,|ui|{
            let secondary=self.edit_secondary;let chosen=if secondary{self.status.secondary.as_deref()}else{self.status.selected.as_deref()};
            let device=self.status.devices.iter().find(|d|crate::devices::same_selection(chosen,Some(&d.key)));
            let key=device.map(|d|d.key.clone());let transport=device.map(|d|d.transport.clone());
            let sample=self.status.raw[secondary as usize].as_ref();
            let selection=if secondary{&mut self.draft.raw_secondary}else{&mut self.draft.raw_primary};
            let name=selection.as_ref().filter(|s|key.as_deref().is_some_and(|k|s.matches(k,std::env::consts::OS))).map(|s|s.map.clone());
            let mut selected=name.clone();
            egui::ComboBox::from_id_salt(("raw-map",secondary)).selected_text(name.as_deref().unwrap_or(tr("SDL3 standard"))).show_ui(ui,|ui|{
                ui.selectable_value(&mut selected,None,tr("SDL3 standard"));
                for m in &self.draft.raw_maps{ui.add_enabled_ui(key.is_some()&&sample.is_some()&&transport.as_deref().is_some_and(|t|t!="Unknown"),|ui|{ui.selectable_value(&mut selected,Some(m.name.clone()),&m.name);});}
            });
            let assign=|map:String|->Option<RawSelection>{let device_key=key.clone()?;let raw=sample?;if transport.as_deref().is_none_or(|t|t=="Unknown"){return None;}Some(RawSelection{map,device_key,platform:std::env::consts::OS.into(),axis_count:raw.axes.len(),button_count:raw.buttons.len(),hat_count:raw.hat_count,transport:transport.clone()})};
            if selected!=name{*selection=selected.and_then(assign);}
            ui.horizontal_wrapped(|ui|{
                ui.text_edit_singleline(&mut self.raw_map_name);
                let map_name=self.raw_map_name.trim();
                let valid=!map_name.is_empty()&&!self.draft.raw_maps.iter().any(|m|m.name.eq_ignore_ascii_case(map_name));
                if ui.add_enabled(valid&&key.is_some()&&sample.is_some()&&transport.as_deref().is_some_and(|t|t!="Unknown"),egui::Button::new(tr("Create raw map"))).clicked(){
                    let map_name=map_name.to_owned();
                    self.draft.raw_maps.push(RawMapping{name:map_name.clone(),axes:[None;6],invert_y:[true;2],buttons:[None;15],trigger_buttons:[None;2],trigger_positive:[false;2]});
                    *selection=assign(map_name);self.raw_map_name.clear();
                }
            });
            if let Some(sel)=selection.as_ref().filter(|s|key.as_deref().is_some_and(|k|s.matches(k,std::env::consts::OS)))
                && let Some(raw)=sample&& (!sel.matches_layout(raw.axes.len(),raw.buttons.len(),raw.hat_count)||!transport.as_deref().is_some_and(|t|sel.matches_transport(t))){ui.colored_label(tone(ui,WARN),tr("Raw layout or transport changed. Reassign before enabling output."));let map=sel.map.clone();if ui.add_enabled(transport.as_deref().is_some_and(|t|t!="Unknown"),egui::Button::new(tr("Reassign to current layout"))).clicked()&& let Some(new)=assign(map){*selection=Some(new);}}
            if selection.as_ref().is_some_and(|s|!key.as_deref().is_some_and(|k|s.matches(k,std::env::consts::OS))){
                ui.label(tr("Stored raw map belongs to another identity or OS. Reassign for this controller or forget the assignment."));if ui.button(tr("Forget raw assignment")).clicked(){*selection=None;}
            }
            ui.label(tr("Raw indices may differ between SDL versions, USB/Bluetooth and operating systems. Verify with the live values before applying. Imported triggers use signed range by default."));
            if let Some(raw)=sample{
                ui.label(format!("{}: {} · {}: {} · {}: {} ({:02x})",tr("Axes"),raw.axes.len(),tr("Buttons"),raw.buttons.len(),tr("Hats"),raw.hat_count,raw.hat));
                ui.horizontal_wrapped(|ui|{for (i,value) in raw.axes.iter().enumerate(){ui.monospace(format!("a{i}: {value}"));}});
                ui.horizontal_wrapped(|ui|{ui.label(tr("Pressed:"));for (i,value) in raw.buttons.iter().enumerate(){if *value{ui.colored_label(tone(ui,GOOD),format!("b{i}"));}}});
            }else{ui.label(tr("Connect and select a controller to inspect its raw input."));}
            if let Some(sel)=selection.as_ref().filter(|s|key.as_deref().is_some_and(|k|s.matches(k,std::env::consts::OS)))
                && let Some(m)=self.draft.raw_maps.iter_mut().find(|m|m.name==sel.map){
                    ui.label(tr("Raw maps are shared when assigned to both roles. Changes stay in the draft until applied."));
                    egui::Grid::new(("raw-indices",secondary)).num_columns(2).show(ui,|ui|{
                        for(i,label)in ["LX","LY","RX","RY","LT","RT"].into_iter().enumerate(){ui.label(label);raw_index(ui,&mut m.axes[i]);ui.end_row();}
                        for(i,c)in Control::BUTTONS.into_iter().enumerate(){ui.label(c.name());raw_index(ui,&mut m.buttons[i]);ui.end_row();}
                        for(i,label)in ["LT digital","RT digital"].into_iter().enumerate(){ui.label(tr(label));raw_index(ui,&mut m.trigger_buttons[i]);ui.end_row();}
                    });
                    ui.horizontal(|ui|{ui.checkbox(&mut m.invert_y[0],tr("Invert LY"));ui.checkbox(&mut m.invert_y[1],tr("Invert RY"));});
                    ui.horizontal(|ui|{ui.checkbox(&mut m.trigger_positive[0],tr("LT positive range"));ui.checkbox(&mut m.trigger_positive[1],tr("RT positive range"));});
                    if let Some(raw)=sample{match m.decode(&raw.axes,&raw.buttons,raw.hat){Ok(s)=>{monitor(ui,"Raw map preview",Some(s),GOOD,"No input",false);},Err(e)=>{ui.colored_label(tone(ui,WARN),tr(&e));}}}
                }
        });
    }
    fn bindings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.available(), egui::Button::new(tr("Back")))
                .clicked()
            {
                if self.nav_input_frame.is_some()
                    && (self.draft != *self.status.config || self.legacy_report.is_some())
                {
                    self.message =
                        Some("Apply or discard edits before leaving with the controller.".into());
                } else {
                    self.edit(false);
                }
            }
            for m in Mode::ALL {
                if ui
                    .selectable_value(&mut self.edit_mode, m, m.name())
                    .changed()
                {
                    self.navigator.reset();
                }
            }
            if ui
                .selectable_value(&mut self.edit_secondary, false, tr("Primary"))
                .changed()
            {
                self.capture = None;
                self.filter = None;
                self.navigator.reset();
            }
            if ui
                .selectable_value(&mut self.edit_secondary, true, tr("Secondary"))
                .changed()
            {
                self.capture = None;
                self.filter = None;
                self.navigator.reset();
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Reset profile")).clicked() {
                *self.draft.profile_mut(self.edit_secondary, self.edit_mode) =
                    if self.edit_secondary {
                        Vec::new()
                    } else {
                        Config::default().profiles[self.edit_mode.index()].clone()
                    };
                self.draft
                    .clear_advanced(self.edit_secondary, self.edit_mode);
            }
            if ui.button(tr("Clear profile")).clicked() {
                self.draft
                    .profile_mut(self.edit_secondary, self.edit_mode)
                    .clear();
                self.draft
                    .clear_advanced(self.edit_secondary, self.edit_mode);
            }
            if self.edit_secondary
                && ui.button(tr("Copy Primary")).clicked()
                && let Err(e) = self
                    .draft
                    .copy_profile(false, self.edit_mode, true, self.edit_mode)
            {
                self.error = Some(e);
            }
            if ui
                .add_enabled(
                    self.capture.is_some() || self.preview_input(self.edit_secondary).is_some(),
                    egui::Button::new(tr(if self.capture.is_some() {
                        "Cancel capture"
                    } else {
                        "Find by input"
                    })),
                )
                .clicked()
            {
                self.capture = if self.capture.is_some() {
                    None
                } else {
                    self.preview_input(self.edit_secondary).map(|_| [false; 21])
                };
            }
            if self.filter.is_some() && ui.button(tr("Show all")).clicked() {
                self.filter = None;
            }
        });
        self.navigation_ui(ui);
        if self.capture.is_some() {
            ui.label(tr(
                "Press a button or move an axis on the selected controller.",
            ));
        }
        if self.status.active && self.status.suspended {
            ui.colored_label(tone(ui, WARN), tr("Virtual output paused while editing."));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Cycle mode"));
            button_choice(ui, "cycle", &mut self.draft.cycle_button);
            ui.label(tr("Mute P1 (Dual)"));
            mute_choice(
                ui,
                "mute1",
                &mut self.draft.mute_p1,
                &mut self.draft.mute_p1_extra,
            );
            ui.label(tr("Mute P2 (Dual)"));
            mute_choice(
                ui,
                "mute2",
                &mut self.draft.mute_p2,
                &mut self.draft.mute_p2_extra,
            );
        });
        ui.checkbox(&mut self.draft.consume_mute_buttons,tr("Consume Quick Mute buttons")).on_hover_text(tr("Off preserves legacy behavior: mute only the target output, forward the button to the other output if bound."));
        if !self.edit_secondary
            && let Some(c) = self.draft.cycle_button
            && self
                .draft
                .profile(false, self.edit_mode)
                .iter()
                .any(|b| b.source == c)
        {
            ui.colored_label(
                tone(ui, WARN),
                format!(
                    "{}: {}",
                    c.name(),
                    tr("Reserved by Cycle mode. Set Cycle to None or another button to route it.")
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.visual_edit, tr("Visual selector"));
            ui.menu_button(tr("Copy profile from…"), |ui| {
                for secondary in [false, true] {
                    for m in Mode::ALL {
                        if (secondary, m) != (self.edit_secondary, self.edit_mode)
                            && ui
                                .button(format!(
                                    "{} / {}",
                                    tr(if secondary { "Secondary" } else { "Primary" }),
                                    m.name()
                                ))
                                .clicked()
                        {
                            match self.draft.copy_profile(
                                secondary,
                                m,
                                self.edit_secondary,
                                self.edit_mode,
                            ) {
                                Ok(()) => self.message = Some("Profile copied to draft".into()),
                                Err(e) => self.error = Some(e),
                            }
                            ui.close();
                        }
                    }
                }
            });
        });
        if self.visual_edit {
            let live = self.preview_input(self.edit_secondary);
            if let Some(c) = monitor_model(
                ui,
                if self.edit_secondary {
                    "Secondary"
                } else {
                    "Primary"
                },
                live,
                Color32::from_rgb(100, 145, 205),
                "No input",
                self.layout(self.edit_secondary),
                self.filter,
                true,
            ) {
                self.filter = Some(c);
                self.navigator.candidate = 0;
                self.navigator.choice = false;
            }
            ui.horizontal_wrapped(|ui| {
                for c in Control::ALL {
                    if ui
                        .selectable_label(self.filter == Some(c), c.name())
                        .clicked()
                    {
                        self.filter = Some(c);
                        self.navigator.candidate = 0;
                        self.navigator.choice = false;
                    }
                }
            });
        }
        let mode = self.edit_mode;
        let secondary = self.edit_secondary;
        egui::ScrollArea::vertical()
            .id_salt("bindings_scroll")
            .max_height(340.0)
            .show(ui, |ui| {
                egui::Grid::new("binding_grid")
                    .num_columns(3)
                    .striped(true)
                    .spacing(Vec2::new(24.0, 7.0))
                    .show(ui, |ui| {
                        ui.label(tr("Input"));
                        ui.colored_label(tone(ui, P1), "P1");
                        ui.colored_label(tone(ui, P2), "P2");
                        ui.end_row();
                        let live = self.preview_input(secondary);
                        for source in Control::ALL {
                            if self.filter.is_some_and(|c| c != source) {
                                continue;
                            }
                            let active = live.is_some_and(|s| match source.kind() {
                                0 => s.value(source).abs() > 8000,
                                1 => s.value(source) > 30,
                                _ => s.pressed(source),
                            });
                            let reserved = !secondary
                                && (self.draft.cycle_button == Some(source)
                                    || (mode == Mode::Dual
                                        && self.draft.consume_mute_buttons
                                        && (self.draft.mute_buttons(0).any(|b| b == source)
                                            || self.draft.mute_buttons(1).any(|b| b == source))));
                            ui.label(RichText::new(source.name()).color(if active {
                                GOOD
                            } else {
                                ui.visuals().text_color()
                            }))
                            .on_hover_text(tr(if reserved {
                                "Reserved hotkey: not forwarded in this mode"
                            } else {
                                "Physical input"
                            }));
                            for player in Player::ALL {
                                let active = !(mode == Mode::P1 && player == Player::P2
                                    || mode == Mode::P2 && player == Player::P1);
                                let old = self.draft.target_for(secondary, mode, source, player);
                                let mut target = old;
                                ui.add_enabled_ui(active, |ui| {
                                    egui::ComboBox::from_id_salt((
                                        secondary,
                                        mode.index(),
                                        source,
                                        player.index(),
                                    ))
                                    .width(155.0)
                                    .selected_text(
                                        target.map(Control::name).unwrap_or(tr("Unbound")),
                                    )
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut target, None, tr("Unbound"));
                                        for c in Control::ALL {
                                            ui.selectable_value(&mut target, Some(c), c.name());
                                        }
                                    });
                                });
                                if old != target {
                                    self.draft
                                        .set_target_for(secondary, mode, source, player, target);
                                    self.navigator.choice = false;
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        let live = self.preview_input(secondary);
        crate::advanced_ui::binding_ui(ui, &mut self.draft, mode, secondary, self.filter, live);
        if let Some(result) =
            crate::advanced_ui::preset_ui(ui, &mut self.draft, &mut self.preset_name)
        {
            match result {
                Ok(msg) => {
                    self.message = Some(msg);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        egui::CollapsingHeader::new(tr("Calibration & polling"))
            .id_salt("Calibration & polling")
            .show(ui, |ui| {
                let calibration = if self.edit_secondary {
                    &mut self.draft.secondary_calibration
                } else {
                    &mut self.draft.primary_calibration
                };
                calibration_ui(ui, calibration);
                if ui.button(tr("Reset calibration")).clicked() {
                    *calibration = Calibration::default();
                }
                egui::ComboBox::from_id_salt("poll-rate")
                    .selected_text(format!("{} Hz", self.draft.poll_hz))
                    .show_ui(ui, |ui| {
                        for hz in [60, 125, 250, 500, 1000] {
                            ui.selectable_value(&mut self.draft.poll_hz, hz, format!("{hz} Hz"));
                        }
                    });
                ui.checkbox(
                    &mut self.draft.adaptive_polling,
                    tr("Adaptive polling (idle only)"),
                );
            });
        egui::CollapsingHeader::new(tr("Vibration")).id_salt("Vibration").show(ui,|ui|{
            #[cfg(windows)] {ui.checkbox(&mut self.draft.rumble_enabled,tr("Forward virtual Xbox vibration"));ui.add_enabled(self.draft.rumble_enabled,egui::Slider::new(&mut self.draft.rumble_strength,0..=100).suffix("%").text(tr("Strength")));ui.label(tr("Feedback follows current player bindings. Shared motors use the strongest request."));}
            #[cfg(target_os="macos")] {
                let modern=crate::output::backend_name()=="CoreHID";
                ui.add_enabled(modern,egui::Checkbox::new(&mut self.draft.rumble_enabled,tr("Forward CoreHID feedback (compatible clients only)")));
                ui.add_enabled(modern&&self.draft.rumble_enabled,egui::Slider::new(&mut self.draft.rumble_strength,0..=100).suffix("%").text(tr("Strength")));
                if modern {ui.label(tr("Requires the Portable Joy output report. Standard game rumble is not established."));}
            }
            #[cfg(target_os="macos")] ui.label(tr("Virtual HID vibration is not implemented on macOS yet."));
        });
        egui::CollapsingHeader::new(tr("Profile files"))
            .id_salt("Profile files")
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("JSON path"));
                    ui.text_edit_singleline(&mut self.profile_path);
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Import configuration")).clicked() {
                        let result = {
                            let path = self.profile_path.trim().trim_matches('"');
                            joy_core::config_tools::read(std::path::Path::new(path))
                                .and_then(|bytes| joy_core::config_tools::parse_modern(&bytes))
                        };
                        match result {
                            Ok(cfg) => {
                                self.draft = cfg;
                                self.legacy_report = None;
                                self.message =
                                    Some("Configuration loaded into draft; Apply to save".into());
                            }
                            Err(e) => self.error = Some(format!("Import: {e}")),
                        }
                    }
                    if ui.button(tr("Export draft")).clicked() {
                        let result = (|| -> Result<(), String> {
                            self.draft.validate()?;
                            let data = serde_json::to_vec_pretty(&self.draft)
                                .map_err(|e| e.to_string())?;
                            let path = self.profile_path.trim().trim_matches('"');
                            joy_core::config_tools::write_new(std::path::Path::new(path), &data)
                        })();
                        match result {
                            Ok(()) => self.message = Some("Configuration exported".into()),
                            Err(e) => self.error = Some(e),
                        }
                    }
                });
            });
        self.raw_mapping_ui(ui);
        self.update_preview();
        let preview_pads = [self.preview_input(false), self.preview_input(true)];
        crate::universal_ui::show(
            ui,
            &mut self.draft,
            mode,
            self.status.active,
            preview_pads,
            self.preview_outputs,
            &mut self.universal_preview_source,
            &mut self.universal_preview_value,
        );
        egui::CollapsingHeader::new(tr("Preview draft routing"))
            .id_salt("Preview draft routing")
            .show(ui, |ui| {
                self.update_preview();
                let primary = self.preview_input(false);
                let secondary = self.preview_input(true);
                let preview = self.preview_outputs;
                instrument::routes(
                    ui,
                    &self.draft,
                    self.edit_mode,
                    self.edit_secondary,
                    if self.edit_secondary {
                        secondary
                    } else {
                        primary
                    },
                    primary,
                    self.filter,
                    preview,
                );
                ui.columns(2, |cols| {
                    monitor(
                        &mut cols[0],
                        "P1 preview",
                        Some(preview[0]),
                        P1,
                        "No input",
                        false,
                    );
                    monitor(
                        &mut cols[1],
                        "P2 preview",
                        Some(preview[1]),
                        P2,
                        "No input",
                        false,
                    );
                });
            });
        let valid = self.validate_draft();
        if let Err(e) = &valid {
            ui.colored_label(tone(ui, WARN), tr(e));
        }
        let dirty = self.draft != *self.status.config || self.legacy_report.is_some();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.available() && valid.is_ok(),
                    egui::Button::new(tr("Apply & save")),
                )
                .clicked()
            {
                self.apply_draft();
            }
            if ui
                .add_enabled(dirty, egui::Button::new(tr("Discard edits")))
                .clicked()
            {
                self.draft = self.status.config.as_ref().clone();
                self.legacy_report = None;
                self.message = Some("Draft discarded".into());
            }
            if dirty {
                ui.label(tr("Unsaved changes"));
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Import legacy binds.json"));
            ui.text_edit_singleline(&mut self.legacy_path);
            if ui.button(tr("Import")).clicked() {
                let result = (|| -> Result<ImportReport, String> {
                    let path = self.legacy_path.trim().trim_matches('"');
                    let data = joy_core::config_tools::read(std::path::Path::new(path))?;
                    let text = std::str::from_utf8(&data).map_err(|e| e.to_string())?;
                    LegacyConfig::parse(text)?.apply(&mut self.draft)
                })();
                match result {
                    Ok(report) => {
                        self.edit_mode = Mode::Dual;
                        self.edit_secondary = false;
                        self.filter = None;
                        self.capture = None;
                        self.error = None;
                        self.message = None;
                        self.legacy_report = Some(report);
                    }
                    Err(e) => self.error = Some(format!("Import: {e}")),
                }
            }
        });
        if let Some(report) = &self.legacy_report {
            ui.label(format!(
                "{}: {}. {}: {}",
                tr("Legacy Dual profile loaded"),
                tr("Apply & save"),
                tr("Raw maps"),
                report.imported_maps
            ));
            ui.label(format!(
                "{}: {}, {}%, {}",
                tr("Pending overlay"),
                tr(if report.overlay.enabled {
                    "Enabled"
                } else {
                    "Disabled"
                }),
                report.overlay.scale,
                report
                    .overlay
                    .position
                    .map(|[x, y]| format!("{x}, {y}"))
                    .unwrap_or_else(|| tr("Auto (top right)").into())
            ));
            for warning in &report.warnings {
                ui.colored_label(tone(ui, WARN), warning);
            }
        }
        self.appearance(ui);
        self.overlay_editor(ui);
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.nav_input_frame = None;
        if !self.nav_widgets {
            return;
        }
        if !self.prefs.controller_navigation
            || !self.navigation_ready()
            || !raw.focused
            || raw.viewport().close_requested()
            || raw.viewport().minimized.unwrap_or(false)
        {
            self.navigator.reset();
            return;
        }
        // Do not combine controller actions with physical keyboard shortcuts or pointer clicks.
        if ctx.input(|input| input.modifiers.any())
            || raw.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::ModifiersChanged(_)
                        | egui::Event::Key { .. }
                        | egui::Event::Text(_)
                        | egui::Event::PointerButton { .. }
                )
            })
        {
            self.navigator.reset();
            return;
        }
        let identity = self.navigation_identity();
        let edges = self
            .navigator
            .edges(identity.as_deref(), self.status.standard[0]);
        use crate::navigation::UiCommand;
        let Some(command) = crate::navigation::command(edges) else {
            return;
        };
        let (key, modifiers) = match command {
            UiCommand::Previous => (
                egui::Key::Tab,
                egui::Modifiers {
                    shift: true,
                    ..Default::default()
                },
            ),
            UiCommand::Next => (egui::Key::Tab, egui::Modifiers::NONE),
            UiCommand::Up => (egui::Key::ArrowUp, egui::Modifiers::NONE),
            UiCommand::Down => (egui::Key::ArrowDown, egui::Modifiers::NONE),
            UiCommand::Left => (egui::Key::ArrowLeft, egui::Modifiers::NONE),
            UiCommand::Right => (egui::Key::ArrowRight, egui::Modifiers::NONE),
            UiCommand::Activate => (egui::Key::Enter, egui::Modifiers::NONE),
            UiCommand::Cancel => (egui::Key::Escape, egui::Modifiers::NONE),
            UiCommand::Switch => {
                self.nav_widgets = false;
                self.navigator.reset();
                return;
            }
        };
        // The raw input hook runs before egui handles focus and keyboard events.
        for pressed in [true, false] {
            raw.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
        self.nav_input_frame = identity;
    }
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.exiting {
            return;
        }
        self.receive();
        let visible = !self.hidden && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        self.scan(visible);
        if visible {
            self.capture_input();
            self.navigate(ctx);
            self.update_preview();
        } else {
            self.navigator.reset();
            if self.preview_config.take().is_some() {
                self.preview_router.reset();
                self.preview_outputs = [State::default(); 2];
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(rx) = &self.mac_probe {
            match rx.try_recv() {
                Ok(result) => {
                    self.mac_probe = None;
                    self.mac_visibility = Some(result.unwrap_or_else(|e| e));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.mac_probe = None;
                    self.mac_visibility = Some("Visibility probe stopped".into());
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let close = ctx.input(|i| i.viewport().close_requested());
        if close && !self.close_seen && self.tray.is_some() && !self.exiting && !self.hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
        }
        self.close_seen = close;
        self.tray_actions(ctx);
        if self.hidden && self.editing && self.available() {
            self.edit(false);
        }
        let tray_error = self.tray.as_mut().and_then(|t| {
            t.update(
                &self.status,
                self.prefs.overlay,
                self.pending.is_some(),
                self.worker.is_some(),
            )
            .err()
        });
        if let Some(e) = tray_error {
            self.error = Some(format!("Tray: {e}"));
            self.tray = None;
            if self.hidden {
                self.open(ctx);
            }
        }
        let text = if self.prefs.overlay && self.status.active && self.online() {
            let label = if self.status.suspended || self.status.waiting_release {
                tr("Paused")
            } else if self.status.physical.is_none()
                && self.status.secondary_state.is_none()
                && !self.status.desktop_armed
            {
                tr("Waiting for input")
            } else if self.status.muted == [true, true] {
                tr("P1 + P2 muted")
            } else if self.status.muted[0] {
                tr("Dual · P1 muted")
            } else if self.status.muted[1] {
                tr("Dual · P2 muted")
            } else {
                match self.status.mode {
                    Mode::P1 => "P1",
                    Mode::P2 => "P2",
                    Mode::Dual => "P1 + P2",
                    Mode::Split => "P1 | P2",
                }
            };
            Some(if self.prefs.overlay_detailed {
                format!("{} · {} Hz", label, self.status.poll_hz)
            } else {
                label.to_owned()
            })
        } else {
            None
        };
        if let Some(o) = &mut self.overlay {
            o.update(
                text.as_deref(),
                self.prefs.corner,
                self.prefs.scale,
                self.prefs.margin_x,
                self.prefs.margin_y,
                self.prefs.absolute,
                self.prefs.overlay_opacity,
            );
        }

        let visible = !self.hidden && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if let Some(w) = &mut self.worker {
            w.set_visible(visible);
        }
        ctx.request_repaint_after(Duration::from_millis(if !visible {
            100
        } else if self.editing {
            33
        } else {
            100
        }));
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.hidden || ui.ctx().input(|i| i.viewport().minimized.unwrap_or(false)) {
            return;
        }
        // A worker acknowledgement or tray action can change context after the raw input hook.
        if let Some(identity) = &self.nav_input_frame
            && (!self.navigation_ready()
                || !self.nav_widgets
                || !self.prefs.controller_navigation
                || !ui.ctx().input(|i| i.focused)
                || self.navigation_identity().as_ref() != Some(identity))
        {
            self.navigator.reset();
            ui.ctx().request_repaint();
            return;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Portable Joy");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Exit")).clicked() {
                        self.quit(ui.ctx());
                    }
                    let (label, color) = if self.pending.is_some() {
                        ("Applying…", WARN)
                    } else if self.status.active {
                        ("Enabled", GOOD)
                    } else if self.worker.is_some() {
                        ("Selecting devices", WARN)
                    } else {
                        ("Disabled", Color32::GRAY)
                    };
                    ui.colored_label(tone(ui, color), tr(label));
                });
            });
            ui.separator();
            ui.add_space(8.0);
            if let Some(e) = self.error.as_ref().or(self.status.error.as_ref()) {
                ui.colored_label(tone(ui, WARN), tr(e));
            }
            if let Some(e) = &self.config_warning {
                ui.colored_label(tone(ui, WARN), tr(e));
            }
            if let Some(e) = &self.prefs_warning {
                ui.colored_label(tone(ui, WARN), tr(e));
            }
            for (i, error) in self.status.input_errors.iter().enumerate() {
                if let Some(e) = error {
                    ui.colored_label(
                        tone(ui, WARN),
                        format!(
                            "{}: {}: {e}",
                            tr(if i == 0 { "Primary" } else { "Secondary" }),
                            tr("Input paused")
                        ),
                    );
                }
            }
            if let Some(msg) = &self.message {
                ui.colored_label(tone(ui, GOOD), tr(msg));
            }
            if self.pending.is_some() {
                ui.spinner();
            }
            if self.editing {
                egui::ScrollArea::vertical()
                    .id_salt("settings_page")
                    .show(ui, |ui| {
                        ui.add_enabled_ui(
                            self.pending.is_none()
                                && (!self.status.active || self.status.suspended),
                            |ui| self.bindings(ui),
                        );
                    });
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| self.main_view(ui));
            }
        });
    }
}
fn mute_choice(ui: &mut egui::Ui, id: &str, first: &mut Option<Control>, extra: &mut Vec<Control>) {
    let mut chosen: Vec<Control> = first.iter().copied().chain(extra.iter().copied()).collect();
    let label = if chosen.is_empty() {
        tr("None").to_string()
    } else {
        chosen
            .iter()
            .map(|c| c.name())
            .collect::<Vec<_>>()
            .join(" + ")
    };
    ui.push_id(id, |ui| {
        ui.menu_button(label, |ui| {
            for c in Control::BUTTONS {
                let mut checked = chosen.contains(&c);
                if ui.checkbox(&mut checked, c.name()).changed() {
                    chosen.retain(|x| *x != c);
                    if checked {
                        chosen.push(c);
                    }
                }
            }
        });
    });
    *first = chosen.first().copied();
    *extra = chosen.into_iter().skip(1).collect();
}
fn button_choice(ui: &mut egui::Ui, id: &str, value: &mut Option<Control>) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.map(Control::name).unwrap_or(tr("None")))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, tr("None"));
            for c in Control::BUTTONS {
                ui.selectable_value(value, Some(c), c.name());
            }
        });
}

fn raw_index(ui: &mut egui::Ui, index: &mut Option<u16>) {
    let mut value = index.map(i32::from).unwrap_or(-1);
    if ui
        .add(egui::DragValue::new(&mut value).range(-1..=1023))
        .on_hover_text(tr("-1 = disabled"))
        .changed()
    {
        *index = u16::try_from(value).ok();
    }
}
fn calibration_ui(ui: &mut egui::Ui, c: &mut Calibration) {
    for i in 0..2 {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(if i == 0 { "Left stick" } else { "Right stick" }));
                ui.add(
                    egui::Slider::new(&mut c.stick_deadzone[i], 0..=50)
                        .suffix("%")
                        .text(tr("Dead zone")),
                );
                ui.add(
                    egui::Slider::new(&mut c.stick_gain[i], 25..=200)
                        .suffix("%")
                        .text(tr("Gain")),
                );
                ui.checkbox(&mut c.invert[i * 2], tr("Invert X"));
                ui.checkbox(&mut c.invert[i * 2 + 1], tr("Invert Y"));
                ui.add(
                    egui::Slider::new(&mut c.stick_curve[i], 50..=300)
                        .suffix("%")
                        .text(tr("Curve exponent")),
                );
                ui.checkbox(&mut c.radial_limit[i], tr("Circular limit"));
            });
            ui.horizontal(|ui| {
                ui.label(if i == 0 { "LT" } else { "RT" });
                ui.add(
                    egui::Slider::new(&mut c.trigger_deadzone[i], 0..=50)
                        .suffix("%")
                        .text(tr("Dead zone")),
                );
                ui.add(
                    egui::Slider::new(&mut c.trigger_curve[i], 50..=300)
                        .suffix("%")
                        .text(tr("Curve exponent")),
                );
            });
        });
    }
}

pub(crate) fn tone(ui: &egui::Ui, color: Color32) -> Color32 {
    if ui.visuals().dark_mode {
        return color;
    }
    if color == P1 {
        Color32::from_rgb(20, 86, 166)
    } else if color == P2 {
        Color32::from_rgb(103, 62, 166)
    } else if color == GOOD {
        Color32::from_rgb(0, 105, 62)
    } else if color == WARN {
        Color32::from_rgb(143, 74, 0)
    } else {
        color
    }
}
fn apply_theme(ctx: &egui::Context, light: bool) {
    let mut v = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    if !light {
        v.panel_fill = BASE;
        v.window_fill = SURFACE;
        v.selection.bg_fill = Color32::from_rgb(56, 81, 111);
    } else {
        v.selection.bg_fill = Color32::from_rgb(188, 211, 239);
    }
    ctx.set_visuals(v);
}
fn monitor(
    ui: &mut egui::Ui,
    label: &str,
    state: Option<State>,
    accent: Color32,
    missing: &str,
    selectable: bool,
) -> Option<Control> {
    monitor_model(
        ui,
        label,
        state,
        accent,
        missing,
        Layout::Xbox,
        None,
        selectable,
    )
}
fn monitor_model(
    ui: &mut egui::Ui,
    label: &str,
    state: Option<State>,
    accent: Color32,
    missing: &str,
    layout: Layout,
    selected: Option<Control>,
    selectable: bool,
) -> Option<Control> {
    ui.push_id(label, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(label)).strong());
            ui.label(if state.is_some() {
                if label.ends_with("preview") {
                    tr("Draft")
                } else {
                    tr("Live")
                }
            } else {
                tr(missing)
            });
        });
        let picked = instrument::controller(ui, layout, state, accent, selected, selectable);
        if let Some(s) = state {
            ui.monospace(format!(
                "L {:>6} {:>6}   R {:>6} {:>6}",
                s.axes[0], s.axes[1], s.axes[2], s.axes[3]
            ));
            ui.monospace(format!("LT {:>3}   RT {:>3}", s.triggers[0], s.triggers[1]));
            let pressed = Control::BUTTONS
                .into_iter()
                .filter(|c| s.pressed(*c))
                .map(Control::name)
                .collect::<Vec<_>>()
                .join(", ");
            if !pressed.is_empty() {
                ui.label(pressed);
            }
        }
        picked
    })
    .inner
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860.0, 760.0])
            .with_min_inner_size([700.0, 560.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    // SDL device discovery runs a nested macOS run loop during initialization.
    // Initialize it before winit creates a window and queues window events.
    #[cfg(target_os = "macos")]
    let inventory = crate::devices::Inventory::new(true);
    eframe::run_native(
        "Portable Joy",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            let inventory = crate::devices::Inventory::new(true);
            Ok(Box::new(App::new(cc, inventory)))
        }),
    )
}
