//! Controller navigation uses local UI commands. No platform input calls.
use joy_core::{Control, State};

#[derive(Default)]
pub struct EdgeGate {
    identity: Option<String>,
    previous: u16,
    armed: bool,
}
impl EdgeGate {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn edges(&mut self, allowed: bool, identity: Option<&str>, state: Option<State>) -> u16 {
        let (Some(identity), Some(state)) = (identity, state) else {
            self.reset();
            return 0;
        };
        if !allowed {
            self.reset();
            return 0;
        }
        if self.identity.as_deref() != Some(identity) {
            self.reset();
            self.identity = Some(identity.to_owned());
        }
        if !self.armed {
            self.armed = state.buttons == 0;
            self.previous = state.buttons;
            return 0;
        }
        let edges = state.buttons & !self.previous;
        self.previous = state.buttons;
        // Do not interpret chords as UI commands. A new press must be independent.
        if state.buttons.count_ones() == 1 && edges.count_ones() == 1 {
            edges
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiCommand {
    Previous,
    Next,
    Up,
    Down,
    Left,
    Right,
    Activate,
    Cancel,
    Switch,
}
pub fn command(edges: u16) -> Option<UiCommand> {
    use UiCommand::*;
    if edges.count_ones() != 1 {
        return None;
    }
    Some(
        match Control::BUTTONS.into_iter().find(|c| c.mask() == edges)? {
            Control::LB | Control::Y => Previous,
            Control::RB | Control::X => Next,
            Control::Up => Up,
            Control::Down => Down,
            Control::Left => Left,
            Control::Right => Right,
            Control::A => Activate,
            Control::B => Cancel,
            Control::R3 => Switch,
            _ => return None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(buttons: u16) -> Option<State> {
        Some(State {
            buttons,
            ..State::default()
        })
    }
    #[test]
    fn requires_release_after_focus_loss_or_identity_change() {
        let mut gate = EdgeGate::default();
        let a = Control::A.mask();
        assert_eq!(gate.edges(true, Some("one"), state(a)), 0);
        assert_eq!(gate.edges(true, Some("one"), state(0)), 0);
        assert_eq!(gate.edges(true, Some("one"), state(a)), a);
        assert_eq!(gate.edges(true, Some("one"), state(a)), 0);
        assert_eq!(gate.edges(false, Some("one"), state(a)), 0);
        assert_eq!(gate.edges(true, Some("one"), state(a)), 0);
        gate.edges(true, Some("one"), state(0));
        assert_eq!(gate.edges(true, Some("two"), state(a)), 0);
        gate.edges(true, Some("two"), state(0));
        assert_eq!(gate.edges(true, Some("two"), state(a)), a);
    }
    #[test]
    fn disconnect_and_chords_do_not_activate_widgets() {
        let mut gate = EdgeGate::default();
        let a = Control::A.mask();
        let b = Control::B.mask();
        gate.edges(true, Some("one"), state(0));
        assert_eq!(gate.edges(true, Some("one"), state(a | b)), 0);
        assert_eq!(gate.edges(true, Some("one"), state(a)), 0);
        gate.edges(true, Some("one"), None);
        assert_eq!(gate.edges(true, Some("one"), state(a)), 0);
        assert_eq!(command(a | b), None);
        assert_eq!(command(a), Some(UiCommand::Activate));
        assert_eq!(command(Control::Guide.mask()), None);
        assert_eq!(command(Control::R3.mask()), Some(UiCommand::Switch));
    }
}
