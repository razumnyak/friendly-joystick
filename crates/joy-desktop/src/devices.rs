//! SDL is owned by the calling process's main thread. Instance IDs are never persisted.
use crate::{input, protocol::Device};
use joy_core::State;
use sdl3::{
    EventPump, GamepadSubsystem, Sdl,
    gamepad::{Button, Gamepad},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

struct Entry {
    device: Device,
    pad: Gamepad,
    base_key: String,
    raw: RefCell<crate::protocol::RawSample>,
}
pub struct Inventory {
    entries: HashMap<u32, Entry>,
    gamepads: GamepadSubsystem,
    events: EventPump,
    _sdl: Sdl,
    session: String,
    frozen: Option<HashSet<String>>,
    initial: HashSet<u32>,
    rejected: HashSet<u32>,
    deferred: HashMap<u32, std::time::Instant>,
    vibrating: RefCell<HashSet<u32>>,
    tainted: HashSet<String>,
}
impl Inventory {
    pub fn new(gui: bool) -> Result<Self, String> {
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        #[cfg(windows)]
        sdl3::hint::set(
            "SDL_WINDOWS_ENABLE_MESSAGELOOP",
            if gui { "0" } else { "1" },
        );
        #[cfg(target_os = "macos")]
        let _ = gui;
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let gamepads = sdl.gamepad().map_err(|e| e.to_string())?;
        let events = sdl.event_pump().map_err(|e| e.to_string())?;
        let session = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        Ok(Self {
            session,
            entries: HashMap::new(),
            gamepads,
            events,
            _sdl: sdl,
            frozen: None,
            initial: HashSet::new(),
            rejected: HashSet::new(),
            deferred: HashMap::new(),
            vibrating: RefCell::new(HashSet::new()),
            tainted: HashSet::new(),
        })
    }
    pub fn pump(&mut self) {
        for _ in self.events.poll_iter() {}
    }
    pub fn scan(&mut self) -> Result<Vec<Device>, String> {
        self.pump();
        let ids = match self.gamepads.gamepads() {
            Ok(ids) => ids,
            Err(e) => {
                self.stop_rumble();
                self.entries.clear();
                return Err(e.to_string());
            }
        };
        let present: HashSet<u32> = ids.iter().map(|id| id.0).collect();
        self.initial.retain(|id| present.contains(id));
        self.rejected.retain(|id| present.contains(id));
        self.deferred.retain(|id, _| present.contains(id));
        self.entries
            .retain(|id, e| present.contains(id) && e.pad.connected());
        self.vibrating
            .get_mut()
            .retain(|id| self.entries.contains_key(id));
        for id in ids {
            if self.entries.contains_key(&id.0)
                || self.rejected.contains(&id.0)
                || self
                    .deferred
                    .get(&id.0)
                    .is_some_and(|until| *until > std::time::Instant::now())
            {
                continue;
            }
            self.deferred.remove(&id.0);
            let instance = id.0;
            let Ok(pad) = self.gamepads.open(id) else {
                continue;
            };
            let path = pad.path().unwrap_or_default().to_lowercase();
            let name = pad.name().unwrap_or_else(|| "Gamepad".into());
            let lower_name = name.to_lowercase();
            if path.contains("virtual")
                || path.contains("vigem")
                || path.contains("hidmaestro")
                || path.contains("hm_000")
                || lower_name.contains("hidmaestro")
                || lower_name.starts_with("portable joy virtual")
            {
                self.rejected.insert(instance);
                continue;
            }
            #[cfg(windows)]
            let origin = crate::windows_identity::origin(&path);
            #[cfg(windows)]
            if origin == crate::windows_identity::Origin::Virtual {
                self.rejected.insert(instance);
                continue;
            }
            let vid = pad.vendor_id().unwrap_or(0);
            let pid = pad.product_id().unwrap_or(0);
            let serial = pad.serial_number().filter(|s| valid_serial(s));
            #[cfg(target_os = "macos")]
            let origin = crate::macos_identity::origin(vid, pid, serial.as_deref());
            #[cfg(target_os = "macos")]
            if origin == crate::macos_identity::Origin::Virtual {
                self.rejected.insert(instance);
                continue;
            }
            // A serial or actual HID device path can restore a reconnect. An opaque slot/name cannot.
            if serial
                .as_deref()
                .is_some_and(|v| v.to_ascii_uppercase().starts_with("PJ-VIRTUAL-"))
            {
                self.rejected.insert(instance);
                continue;
            }
            let (base_key, strong) = if let Some(serial) = serial {
                (format!("serial:{vid:04x}:{pid:04x}:{serial}"), true)
            } else if path.starts_with("\\\\?\\hid#") || path.starts_with("\\\\?\\usb#") {
                (format!("path:{path}"), true)
            } else {
                (format!("model:{vid:04x}:{pid:04x}:{name}"), false)
            };
            #[cfg(windows)]
            let provenance = match origin {
                crate::windows_identity::Origin::Physical => "Physical",
                crate::windows_identity::Origin::Virtual => "Virtual",
                _ => "Unverified",
            };
            #[cfg(target_os = "macos")]
            let provenance = if origin == crate::macos_identity::Origin::Physical {
                "Physical"
            } else {
                "Unverified"
            };
            if let Some(allowed) = &self.frozen
                && !self.initial.contains(&instance)
                && !(strong && allowed.iter().any(|k| equivalent(k, &base_key)))
            {
                #[cfg(windows)]
                if origin != crate::windows_identity::Origin::Physical {
                    self.deferred.insert(
                        instance,
                        std::time::Instant::now() + std::time::Duration::from_secs(2),
                    );
                    continue;
                }
                #[cfg(target_os = "macos")]
                if origin != crate::macos_identity::Origin::Physical {
                    self.deferred.insert(
                        instance,
                        std::time::Instant::now() + std::time::Duration::from_secs(2),
                    );
                    continue;
                }
            }
            let (transport, battery, rumble) = input::capabilities(&pad);
            let strong = strong && !self.tainted.iter().any(|k| equivalent(k, &base_key));
            let key = if strong {
                base_key.clone()
            } else {
                format!("session:{}:{instance}", self.session)
            };
            #[cfg(windows)]
            let pnp_id = crate::windows_identity::instance_id(&path);
            #[cfg(not(windows))]
            let pnp_id = None;
            #[cfg(windows)]
            let container_id = if provenance == "Physical" {
                pnp_id
                    .as_deref()
                    .and_then(crate::windows_identity::container_id)
            } else {
                None
            };
            #[cfg(not(windows))]
            let container_id = None;
            let device = Device {
                id: instance,
                name,
                key,
                strong,
                guide: pad.has_button(Button::Guide),
                vid,
                pid,
                transport,
                battery,
                origin: provenance.into(),
                rumble,
                pnp_id,
                container_id,
            };
            self.entries.insert(
                instance,
                Entry {
                    device,
                    pad,
                    base_key,
                    raw: RefCell::new(Default::default()),
                },
            );
        }
        // A collision invalidates the stable key for all involved live instances.
        // Demotion is sticky until those instances disconnect; never auto-promote one survivor.
        let conflicts: Vec<u32> = self
            .entries
            .iter()
            .filter(|(_, a)| {
                self.entries
                    .values()
                    .filter(|b| equivalent(&a.base_key, &b.base_key))
                    .count()
                    > 1
            })
            .map(|(id, _)| *id)
            .collect();
        for id in conflicts {
            if let Some(e) = self.entries.get_mut(&id) {
                self.tainted.insert(e.base_key.clone());
                e.device.strong = false;
                e.device.key = format!("session:{}:{id}", self.session);
            }
        }
        for e in self.entries.values_mut() {
            let (transport, battery, rumble) = input::capabilities(&e.pad);
            e.device.transport = transport;
            e.device.battery = battery;
            e.device.rumble = rumble;
        }
        let mut list: Vec<Device> = self.entries.values().map(|e| e.device.clone()).collect();
        list.sort_by_key(|d| d.id);
        Ok(list)
    }
    /// Unknown or opaque devices are not auto-enrolled while outputs exist. Weak IDs cannot reconnect.
    pub fn freeze(&mut self) {
        self.initial = self.entries.keys().copied().collect();
        self.frozen = Some(
            self.entries
                .values()
                .filter(|e| e.device.strong)
                .map(|e| e.device.key.clone())
                .collect(),
        );
    }
    pub fn thaw(&mut self) {
        self.frozen = None;
        self.initial.clear();
        self.rejected.clear();
        self.deferred.clear();
    }
    pub fn quarantined(&self) -> usize {
        self.rejected.len() + self.deferred.len()
    }
    pub fn identity_tainted(&self, key: Option<&str>) -> bool {
        key.is_some_and(|key| self.tainted.iter().any(|k| equivalent(k, key)))
    }
    pub fn identity(&self, key: Option<&str>) -> (usize, Option<(u32, bool)>) {
        let Some(key) = key else { return (0, None) };
        let mut matches = self
            .entries
            .values()
            .filter(|e| equivalent(&e.device.key, key) && e.pad.connected());
        let first = matches.next();
        let count = usize::from(first.is_some()) + matches.count();
        (
            count,
            first.map(|e| {
                (
                    e.device.id,
                    e.device.strong && e.device.key.starts_with("serial:"),
                )
            }),
        )
    }
    pub fn rumble(
        &self,
        key: Option<&str>,
        value: joy_core::device_engine::Rumble,
        duration: u32,
    ) -> Result<(), String> {
        let e = self.selected(key).ok_or("Controller unavailable")?;
        if !e.device.rumble {
            return Err("Controller reports no rumble capability".into());
        }
        if value.silent() && !self.vibrating.borrow().contains(&e.device.id) {
            return Ok(());
        }
        input::rumble(&e.pad, value, duration)?;
        if value.silent() {
            self.vibrating.borrow_mut().remove(&e.device.id);
        } else {
            self.vibrating.borrow_mut().insert(e.device.id);
        }
        Ok(())
    }
    pub fn stop_rumble(&self) {
        for id in self.vibrating.borrow_mut().drain() {
            if let Some(e) = self.entries.get(&id) {
                let _ = input::rumble(&e.pad, Default::default(), 0);
            }
        }
    }
    fn selected(&self, key: Option<&str>) -> Option<&Entry> {
        let key = key?;
        let mut found = self
            .entries
            .values()
            .filter(|e| equivalent(&e.device.key, key) && e.pad.connected());
        let first = found.next()?;
        if found.next().is_some() {
            return None;
        }
        Some(first)
    }
    pub fn standard(&self, key: Option<&str>) -> Option<State> {
        self.selected(key).and_then(|e| input::read(&e.pad))
    }
    pub fn raw_sample(&self, key: Option<&str>) -> Option<crate::protocol::RawSample> {
        self.selected(key)
            .and_then(|e| input::read_raw(&e.pad).ok())
    }
    pub fn read(
        &self,
        key: Option<&str>,
        config: &joy_core::Config,
        secondary: bool,
    ) -> Result<Option<State>, String> {
        let Some(entry) = self.selected(key) else {
            return Ok(None);
        };
        let selection = if secondary {
            &config.raw_secondary
        } else {
            &config.raw_primary
        };
        if let Some(sel) = selection.as_ref().filter(|s| {
            s.platform == std::env::consts::OS && equivalent(&s.device_key, &entry.device.key)
        }) {
            if !sel.matches(&entry.device.key, std::env::consts::OS)
                || !sel.matches_transport(&entry.device.transport)
            {
                return Err("Raw mapping transport or identity changed; reassign or use SDL3 standard mapping".into());
            }
            let map = config
                .raw_maps
                .iter()
                .find(|m| m.name == sel.map)
                .ok_or("Raw mapping missing")?;
            let mut sample = entry.raw.borrow_mut();
            input::read_raw_into(&entry.pad, &mut sample)?;
            if !sel.matches_layout(sample.axes.len(), sample.buttons.len(), sample.hat_count) {
                return Err("Raw layout changed; reassign or use SDL3 standard mapping".into());
            }
            return map
                .decode(&sample.axes, &sample.buttons, sample.hat)
                .map(Some);
        }
        Ok(input::read(&entry.pad))
    }
}
pub fn unique(devices: &[Device], key: Option<&str>) -> bool {
    match key {
        None => true,
        Some(key) => devices.iter().filter(|d| equivalent(&d.key, key)).count() == 1,
    }
}
/// Reject two roles that refer to the same key or the same proven physical Windows container.
pub fn same_physical(devices: &[Device], a: Option<&str>, b: Option<&str>) -> bool {
    if same_selection(a, b) {
        return true;
    }
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    let lookup = |key: &str| devices.iter().find(|d| equivalent(&d.key, key));
    match (lookup(a), lookup(b)) {
        (Some(a), Some(b)) => {
            a.id == b.id || matches!((&a.container_id,&b.container_id),(Some(x),Some(y)) if x==y)
        }
        _ => false,
    }
}
/// Only verified physical interfaces with an exact PnP ID are eligible for session hiding.
#[cfg(windows)]
pub fn isolation_targets(
    devices: &[Device],
    primary: Option<&str>,
    secondary: Option<&str>,
) -> Result<Vec<String>, String> {
    if (primary.is_none() && secondary.is_none()) || same_physical(devices, primary, secondary) {
        return Err("Select distinct physical controllers".into());
    }
    let mut ids = Vec::new();
    for key in [primary, secondary].into_iter().flatten() {
        if !unique(devices, Some(key)) {
            return Err("Selected controller is unavailable or ambiguous".into());
        }
        let d = devices
            .iter()
            .find(|d| equivalent(&d.key, key))
            .ok_or("Controller unavailable")?;
        if d.origin != "Physical" {
            return Err("Controller origin is not verified".into());
        }
        let id = d
            .pnp_id
            .clone()
            .filter(|id| id.to_ascii_uppercase().starts_with("HID\\"))
            .ok_or("No verified HID interface ID")?;
        if !ids.contains(&id) {
            ids.push(id);
        }
        // Include other verified gamepad interfaces that SDL exposes for this container.
        // Never infer that non-gamepad PnP siblings are safe to hide.
        if let Some(container) = &d.container_id {
            for peer in devices.iter().filter(|peer| {
                peer.origin == "Physical" && peer.container_id.as_ref() == Some(container)
            }) {
                if let Some(id) = peer
                    .pnp_id
                    .as_ref()
                    .filter(|id| id.to_ascii_uppercase().starts_with("HID\\"))
                {
                    if !ids.iter().any(|existing| existing.eq_ignore_ascii_case(id)) {
                        ids.push(id.clone());
                    }
                }
            }
        }
    }
    ids.sort_by_key(|id| id.to_ascii_uppercase());
    Ok(ids)
}
pub fn same_selection(a: Option<&str>, b: Option<&str>) -> bool {
    matches!((a,b),(Some(a),Some(b)) if equivalent(a,b))
}
pub fn session_key(key: &str) -> bool {
    key.starts_with("session:") || key.starts_with("model:")
}
/// Cross-transport matching is deliberately restricted to an exact MAC-like serial
/// from a known vendor. Never infer identity from model, battery or list position.
pub fn equivalent(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (mac_serial(a), mac_serial(b)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}
fn valid_serial(serial: &str) -> bool {
    let clean: String = serial
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':' && *c != '-')
        .collect();
    !clean.is_empty()
        && !clean.bytes().all(|b| b == b'0')
        && !clean.bytes().all(|b| b == b'f' || b == b'F')
}
fn mac_serial(key: &str) -> Option<(&str, [u8; 12])> {
    let mut p = key.splitn(4, ':');
    if p.next()? != "serial" {
        return None;
    }
    let vid = p.next()?;
    if !matches!(vid, "054c" | "045e") {
        return None;
    }
    let _pid = p.next()?;
    let s = p.next()?;
    let mut mac = [0u8; 12];
    let mut n = 0;
    for b in s.bytes().filter(|b| *b != b':' && *b != b'-') {
        if n == mac.len() || !b.is_ascii_hexdigit() {
            return None;
        }
        mac[n] = b.to_ascii_lowercase();
        n += 1;
    }
    if n != 12 || mac.iter().all(|b| *b == b'0') || mac.iter().all(|b| *b == b'f') {
        return None;
    }
    Some((vid, mac))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device(id: u32, key: &str) -> Device {
        Device {
            id,
            name: "Pad".into(),
            key: key.into(),
            strong: true,
            guide: true,
            vid: 0,
            pid: 0,
            transport: String::new(),
            battery: None,
            origin: String::new(),
            rumble: false,
            pnp_id: None,
            container_id: None,
        }
    }
    #[test]
    fn unique_selection() {
        let list = vec![device(1, "a"), device(2, "b"), device(3, "b")];
        assert!(unique(&list, Some("a")));
        assert!(!unique(&list, Some("b")));
        assert!(!unique(&list, Some("missing")));
        assert!(unique(&list, None));
    }
}

impl Drop for Inventory {
    fn drop(&mut self) {
        self.stop_rumble();
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;
    #[test]
    fn mac_alias_only_for_known_vendor() {
        assert!(equivalent(
            "serial:054c:0ce6:12:34:56:78:9A:BC",
            "serial:054c:0df2:123456789abc"
        ));
        assert!(!equivalent(
            "serial:054c:0ce6:123456789abc",
            "serial:045e:02fd:123456789abc"
        ));
        assert!(!equivalent(
            "serial:054c:0ce6:00:00:00:00:00:00",
            "serial:054c:0df2:000000000000"
        ));
        assert!(!equivalent(
            "serial:054c:0ce6:ABC123",
            "serial:054c:0df2:ABC123"
        ));
        assert!(!equivalent("session:one:1", "session:two:1"));
        assert!(!valid_serial("00:00:00:00:00:00"));
    }
}

#[cfg(test)]
mod physical_tests {
    use super::*;
    fn d(id: u32, key: &str, container: Option<&str>) -> Device {
        Device {
            id,
            name: "Pad".into(),
            key: key.into(),
            strong: true,
            guide: true,
            vid: 0,
            pid: 0,
            transport: "Wired".into(),
            battery: None,
            origin: "Physical".into(),
            rumble: false,
            pnp_id: Some(format!("HID\\VID_054C&PID_0CE6\\{id}")),
            container_id: container.map(str::to_string),
        }
    }
    #[test]
    fn shared_container_blocks_dual_role() {
        let list = vec![
            d(1, "a", Some("one")),
            d(2, "b", Some("one")),
            d(3, "c", Some("two")),
        ];
        assert!(same_physical(&list, Some("a"), Some("b")));
        assert!(!same_physical(&list, Some("a"), Some("c")));
        assert!(!same_physical(&list, Some("a"), None));
    }
    #[test]
    fn missing_container_is_not_a_match() {
        let list = vec![d(1, "a", None), d(2, "b", None)];
        assert!(!same_physical(&list, Some("a"), Some("b")));
    }
    #[cfg(windows)]
    #[test]
    fn coverage_includes_verified_gamepad_peers() {
        let mut list = vec![
            d(1, "a", Some("one")),
            d(2, "b", Some("one")),
            d(3, "c", Some("one")),
            d(4, "d", Some("two")),
        ];
        list[2].origin = "Unverified".into();
        let ids = isolation_targets(&list, Some("a"), None).unwrap();
        assert_eq!(
            ids,
            vec![
                list[0].pnp_id.clone().unwrap(),
                list[1].pnp_id.clone().unwrap()
            ]
        );
    }
    #[cfg(windows)]
    #[test]
    fn only_proven_hid_targets() {
        let mut list = vec![d(1, "a", Some("one")), d(2, "b", Some("two"))];
        assert_eq!(
            isolation_targets(&list, Some("a"), Some("b"))
                .unwrap()
                .len(),
            2
        );
        list[1].origin = "Unverified".into();
        assert!(isolation_targets(&list, Some("a"), Some("b")).is_err());
    }
}
