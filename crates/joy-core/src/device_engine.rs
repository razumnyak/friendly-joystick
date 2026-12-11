//! Connection and feedback policy shared by both desktop platforms.
use crate::{Config, Mode, State, released};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkState {
    #[default]
    Unselected,
    Missing,
    Ambiguous,
    Reselect,
    Release,
    Ready,
}

/// A model-only identity may be used for an explicitly selected live instance,
/// but it cannot be silently rebound to a replacement instance.
#[derive(Default)]
pub struct Link {
    instance: Option<u32>,
    weak_lost: bool,
    release: bool,
    strong: bool,
}
impl Link {
    pub fn select(&mut self) {
        *self = Self::default();
        self.release = true;
    }
    pub fn observe(
        &mut self,
        selected: bool,
        matches: usize,
        candidate: Option<(u32, bool)>,
        input: Option<State>,
    ) -> LinkState {
        if !selected {
            self.select();
            return LinkState::Unselected;
        }
        if matches != 1 || candidate.is_none() {
            if self.instance.is_some() && !self.strong {
                self.weak_lost = true;
            }
            self.release = true;
            return if matches > 1 {
                LinkState::Ambiguous
            } else {
                LinkState::Missing
            };
        }
        let (id, strong) = candidate.unwrap();
        if !strong && self.instance.is_some_and(|old| old != id) {
            self.weak_lost = true;
        }
        if self.weak_lost {
            return LinkState::Reselect;
        }
        if self.instance != Some(id) {
            self.instance = Some(id);
            self.release = true;
        }
        self.strong = strong;
        if input.is_none() {
            self.release = true;
            return LinkState::Missing;
        }
        if self.release {
            if !input.is_some_and(released) {
                return LinkState::Release;
            }
            self.release = false;
        }
        LinkState::Ready
    }
    pub fn require_release(&mut self) {
        self.release = true;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rumble {
    pub low: u16,
    pub high: u16,
}
impl Rumble {
    pub fn max(self, other: Self) -> Self {
        Self {
            low: self.low.max(other.low),
            high: self.high.max(other.high),
        }
    }
    pub fn scaled(self, percent: u8) -> Self {
        Self {
            low: (u32::from(self.low) * u32::from(percent) / 100) as u16,
            high: (u32::from(self.high) * u32::from(percent) / 100) as u16,
        }
    }
    pub fn silent(self) -> bool {
        self == Self::default()
    }
}
/// Only send feedback to an available source with a binding to the originating player.
/// For shared input use max per motor, not sum. Muted outputs contribute nothing.
pub fn feedback_for(
    config: &Config,
    mode: Mode,
    secondary: bool,
    ready: bool,
    muted: [bool; 2],
    motors: [Rumble; 2],
) -> Rumble {
    feedback_for_input(
        config,
        mode,
        secondary,
        ready.then_some(State::default()),
        muted,
        motors,
    )
}
pub fn feedback_for_input(
    config: &Config,
    mode: Mode,
    secondary: bool,
    input: Option<State>,
    muted: [bool; 2],
    motors: [Rumble; 2],
) -> Rumble {
    feedback_for_all(
        config,
        mode,
        secondary,
        input,
        muted,
        [motors[0], motors[1], Rumble::default(), Rumble::default()],
    )
}

pub fn feedback_for_all(
    config: &Config,
    mode: Mode,
    secondary: bool,
    input: Option<State>,
    muted: [bool; 2],
    motors: [Rumble; 4],
) -> Rumble {
    let Some(raw) = input else {
        return Rumble::default();
    };
    if !config.rumble_enabled {
        return Rumble::default();
    }
    let state = crate::advanced::prepared(config, mode, secondary, raw);
    let (bindings, _, _) = crate::advanced::effective(config, mode, secondary, state);
    let mut result = Rumble::default();
    for b in bindings {
        let i = b.player.index();
        if !muted[i] {
            result = result.max(motors[i]);
        }
    }
    for route in &config.universal.routes[mode.index()] {
        let role = match route.source {
            crate::universal::Source::Primary(_) => false,
            crate::universal::Source::Secondary(_) => true,
            _ => continue,
        };
        if role == secondary
            && route.slot > 2
            && route.slot <= config.universal.output_count
            && route.slot <= 4
        {
            result = result.max(motors[usize::from(route.slot - 1)]);
        }
    }
    result.scaled(config.rumble_strength)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Control;
    #[test]
    fn weak_replacement_requires_selection() {
        let mut l = Link::default();
        let n = Some(State::default());
        assert_eq!(l.observe(true, 1, Some((1, false)), n), LinkState::Ready);
        assert_eq!(l.observe(true, 0, None, None), LinkState::Missing);
        assert_eq!(l.observe(true, 1, Some((2, false)), n), LinkState::Reselect);
        l.select();
        assert_eq!(l.observe(true, 1, Some((2, false)), n), LinkState::Ready);
    }
    #[test]
    fn weak_recycled_id_requires_reselection() {
        let mut l = Link::default();
        let n = Some(State::default());
        assert_eq!(l.observe(true, 1, Some((7, false)), n), LinkState::Ready);
        assert_eq!(l.observe(true, 0, None, None), LinkState::Missing);
        assert_eq!(l.observe(true, 1, Some((7, false)), n), LinkState::Reselect);
        l.select();
        assert_eq!(l.observe(true, 1, Some((7, false)), n), LinkState::Ready);
    }
    #[test]
    fn strong_reconnect_waits_for_release() {
        let mut l = Link::default();
        let n = Some(State::default());
        let mut held = State::default();
        held.set_button(Control::A, true);
        assert_eq!(l.observe(true, 1, Some((1, true)), n), LinkState::Ready);
        assert_eq!(
            l.observe(true, 1, Some((2, true)), Some(held)),
            LinkState::Release
        );
        assert_eq!(l.observe(true, 1, Some((2, true)), n), LinkState::Ready);
    }
    #[test]
    fn feedback_respects_routes() {
        let c = Config {
            rumble_enabled: true,
            rumble_strength: 50,
            ..Config::default()
        };
        let m = [
            Rumble {
                low: 10000,
                high: 500,
            },
            Rumble {
                low: 500,
                high: 20000,
            },
        ];
        assert_eq!(
            feedback_for(&c, Mode::Dual, false, true, [false, false], m),
            Rumble {
                low: 5000,
                high: 10000
            }
        );
        assert!(feedback_for(&c, Mode::Dual, true, true, [false, false], m).silent());
        assert_eq!(
            feedback_for(&c, Mode::Dual, false, true, [true, false], m),
            Rumble {
                low: 250,
                high: 10000
            }
        );
    }
}
