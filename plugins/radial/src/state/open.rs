//! The open ring: hover, keys, clicks and the trigger while it is shown; selecting an item,
//! entering and leaving folders, opening fan folders, closing.

use super::fan::Fan;
use super::{Effect, Input, Key, Radial, Ring, State, Target, Timer};
use crate::menu::{Item, ItemAction};

/// What the fan or the adjustable item made of an input (see `Radial::adjustable`).
enum Pre {
    /// Handled; the ring stays as it is.
    Keep,
    /// The fan folded, or a fan choice ended the held trigger's hold (see `Fan::Folded`).
    Folded {
        end_hold: bool,
        pointer: Option<Option<usize>>,
    },
    /// Select this item (the pill of a gauge with nothing to switch to).
    Select(usize),
    /// A fan folder's item was chosen: run it, close the ring.
    Run(Item),
    /// Close the ring.
    Close,
    /// Not the fan's or the adjustable item's: the ring handles it.
    Go(Input),
}

impl Radial {
    #[allow(clippy::too_many_arguments)] // the fields of State::Open, destructured
    pub(super) fn open(
        &mut self,
        stack: Vec<Vec<Item>>,
        hl: Option<usize>,
        holding: bool,
        leased: bool,
        control: Option<String>,
        input: Input,
        fx: &mut Vec<Effect>,
    ) -> State {
        let n = stack.last().map_or(0, Vec::len);
        let keep = |stack, hl, holding, leased, control| State::Open {
            stack,
            hl,
            holding,
            leased,
            control,
        };
        let is_trigger = |c: &str| control.as_deref() == Some(c);
        let on_trigger = matches!(&input, Input::Button { control: c, .. } if is_trigger(c));
        let ring = stack.last().map_or(&[][..], Vec::as_slice);
        let input = match self.adjustable(input, hl, (holding, on_trigger), ring, fx) {
            Pre::Keep => return keep(stack, hl, holding, leased, control),
            Pre::Folded { end_hold, pointer } => {
                let (hold, lease) = (holding && !end_hold, leased && !end_hold);
                if leased && !lease {
                    fx.push(Effect::ReleaseLease);
                }
                let hl = self.after_fold(hl, pointer, hold, &stack, fx);
                return keep(stack, hl, hold, lease, control);
            }
            Pre::Select(i) => return self.select(i, stack, leased, control, fx),
            Pre::Run(item) => return self.run(&item.action, leased, fx),
            Pre::Close => return self.close(leased, fx),
            Pre::Go(i) => i,
        };
        // The trigger again, or `radial.open` again: select what is highlighted, else
        // close. On an adjustable item it closes (it has nothing to run).
        let runnable = hl.filter(|i| !self.is_gauge(*i));
        match input {
            // A pinned gauge keeps the highlight: the wheel goes to it wherever the
            // cursor is.
            Input::Hover(_) if self.pinned() => keep(stack, hl, holding, leased, control),
            Input::Hover(h) => {
                let h = h.filter(|i| *i < n);
                if h != hl {
                    self.move_highlight(hl, h, (holding, true), &stack, fx);
                }
                keep(stack, h, holding, leased, control)
            }
            Input::Key(Key::Tab) | Input::Key(Key::BackTab) if n > 0 => {
                let next = match (input, hl) {
                    (Input::Key(Key::Tab), None) => 0,
                    (Input::Key(Key::Tab), Some(i)) => (i + 1) % n,
                    (_, None) => n - 1,
                    (_, Some(i)) => (i + n - 1) % n,
                };
                if let Some(g) = &mut self.gauge {
                    g.view.pinned = false;
                }
                self.move_highlight(hl, Some(next), (holding, false), &stack, fx);
                keep(stack, Some(next), holding, leased, control)
            }
            Input::Key(Key::Select) => match hl {
                Some(i) => self.select(i, stack, leased, control, fx),
                None => keep(stack, hl, holding, leased, control),
            },
            Input::Key(Key::Escape)
            | Input::Click { left: false, .. }
            | Input::Click {
                target: Target::Center,
                ..
            } => self.back(stack, leased, control, fx),
            Input::Click {
                target: Target::Item(i),
                ..
            } if i < n => self.select(i, stack, leased, control, fx),
            Input::Click { .. } => self.close(leased, fx),
            // Hold style: releasing the trigger on a bubble selects it; anywhere else the
            // ring stays open for a click (that is also the press-and-release style).
            Input::Button {
                control: c,
                press: false,
            } if holding && is_trigger(&c) => match hl {
                Some(i) => self.select(i, stack, leased, control, fx),
                None => {
                    if leased {
                        fx.push(Effect::ReleaseLease);
                    }
                    keep(stack, hl, false, false, control)
                }
            },
            // Trigger pressed again while open (through the lease, or the binding firing
            // `radial.open` again): select what is highlighted, else close.
            Input::Button {
                control: c,
                press: true,
            } if is_trigger(&c) => match runnable {
                Some(i) => self.select(i, stack, leased, control, fx),
                None => self.close(leased, fx),
            },
            Input::Open { .. } => match runnable {
                Some(i) => self.select(i, stack, leased, control, fx),
                None => self.close(leased, fx),
            },
            Input::Revoked { close: true } => {
                self.gauge = None;
                self.fan = None;
                fx.push(Effect::Hide);
                State::Closed
            }
            Input::Revoked { close: false } | Input::LeaseDenied => {
                keep(stack, hl, false, false, control)
            }
            _ => keep(stack, hl, holding, leased, control),
        }
    }

    /// What goes before the ring: the fan folder's spring timer, the fan's inputs while it
    /// is open, the adjustable item's value and the provider's replies, Tab on the pinned
    /// gauge and the pill (both open the output fan; with nothing to switch to, the pill
    /// acts like its bubble). `(holding, on_trigger)`: the trigger is down / the input is
    /// the trigger's button.
    fn adjustable(
        &mut self,
        input: Input,
        hl: Option<usize>,
        (holding, on_trigger): (bool, bool),
        ring: &[Item],
        fx: &mut Vec<Effect>,
    ) -> Pre {
        if let Input::Due(Timer::FanSpring, id) = input {
            self.sprung(id, hl, (holding, ring), fx);
            return Pre::Keep;
        }
        // A hover fan folded by resting on another ring bubble: the ring highlights it.
        if let Input::Due(Timer::FanLeave, id) = input {
            return match self.fan_left(id, fx) {
                Some(i) => Pre::Go(Input::Hover(Some(i))),
                None => Pre::Keep,
            };
        }
        let input = if self.fan_open() {
            match self.fan_input(input, holding, on_trigger, fx) {
                Fan::Done => return Pre::Keep,
                // The hold is over; the highlight stays.
                Fan::DoneEndHold => {
                    return Pre::Folded {
                        end_hold: true,
                        pointer: None,
                    };
                }
                Fan::Folded { end_hold, pointer } => return Pre::Folded { end_hold, pointer },
                Fan::Run(item) => return Pre::Run(item),
                Fan::Close => return Pre::Close,
                Fan::Pass(i) => i,
            }
        } else {
            input
        };
        let input = match self.value_input(input, hl, fx) {
            Ok(()) => return Pre::Keep,
            Err(i) => i,
        };
        match input {
            Input::Key(Key::Tab) if self.pinned() && self.open_fan(fx) => Pre::Keep,
            Input::Click {
                left: true,
                target: Target::Pill,
            } => {
                if self.open_fan(fx) {
                    return Pre::Keep;
                }
                match self.gauge.as_ref().map(|g| g.view.item) {
                    Some(i) => Pre::Select(i),
                    None => Pre::Keep,
                }
            }
            other => Pre::Go(other),
        }
    }

    /// The adjustable item's value and the provider's replies: handled here without
    /// changing the ring. `Err` = not one of these.
    fn value_input(
        &mut self,
        input: Input,
        hl: Option<usize>,
        fx: &mut Vec<Effect>,
    ) -> Result<(), Input> {
        match input {
            Input::Scroll { coarse, fine } => self.scroll(coarse, fine, hl, fx),
            Input::Middle(target) => self.mute(target, fx),
            Input::Level { source, seq, level } => self.on_level(&source, seq, level, fx),
            Input::Targets {
                source,
                seq,
                targets,
            } => self.on_targets(&source, seq, targets, fx),
            Input::Due(t, id) => self.on_due(t, id, hl, fx),
            other => return Err(other),
        }
        Ok(())
    }

    /// The fan folded. The ring didn't follow the pointer under it: catch up, so the
    /// folder's highlight (and its tooltip) go when the pointer has left it. Returns the
    /// ring's highlight.
    fn after_fold(
        &mut self,
        hl: Option<usize>,
        pointer: Option<Option<usize>>,
        holding: bool,
        stack: &[Vec<Item>],
        fx: &mut Vec<Effect>,
    ) -> Option<usize> {
        match pointer {
            Some(h) if !self.pinned() => {
                let n = stack.last().map_or(0, Vec::len);
                let h = h.filter(|i| *i < n);
                self.move_highlight(hl, h, (holding, true), stack, fx);
                h
            }
            _ => hl,
        }
    }

    /// The highlight moves from `old` to `new` (hover, `by_pointer`, or Tab): tick, the
    /// gauge's hover timers, and the fan folder's spring timer (held trigger, or a hover
    /// fan folder under the pointer).
    fn move_highlight(
        &mut self,
        old: Option<usize>,
        new: Option<usize>,
        (holding, by_pointer): (bool, bool),
        stack: &[Vec<Item>],
        fx: &mut Vec<Effect>,
    ) {
        if new == old {
            return;
        }
        fx.push(Effect::Highlight(new));
        if new.is_some() && self.settings.haptic_ticks {
            fx.push(Effect::Haptic(self.settings.tick_waveform));
        }
        self.gauge_hover(new, fx);
        let ring = stack.last().map_or(&[][..], Vec::as_slice);
        self.spring(new, ring, (holding, by_pointer), fx);
    }

    fn select(
        &mut self,
        i: usize,
        mut stack: Vec<Vec<Item>>,
        leased: bool,
        control: Option<String>,
        fx: &mut Vec<Effect>,
    ) -> State {
        let Some(item) = stack.last().and_then(|r| r.get(i)).cloned() else {
            return self.close(leased, fx);
        };
        if self.settings.haptic_ticks {
            fx.push(Effect::Haptic(self.settings.select_waveform));
        }
        match item.action {
            // Selecting the adjustable item pins (or unpins) its gauge; the ring stays open
            // for the wheel, as click-to-select (the trigger may still be down).
            ItemAction::Adjust(_) => {
                if let Some(g) = &mut self.gauge {
                    g.view.pinned = !g.view.pinned;
                    g.view.open = true;
                }
                self.gauge_timer += 1;
                self.emit_gauge(fx);
                if leased {
                    fx.push(Effect::ReleaseLease);
                }
                State::Open {
                    stack,
                    hl: Some(i),
                    holding: false,
                    leased: false,
                    control,
                }
            }
            ItemAction::Folder(items) => {
                fx.push(Effect::Navigate(Ring {
                    items: items.clone(),
                    back: true,
                }));
                // A folder continues as click-to-select (the trigger may still be down).
                if leased {
                    fx.push(Effect::ReleaseLease);
                }
                self.start_gauge(&items, fx);
                stack.push(items);
                State::Open {
                    stack,
                    hl: None,
                    holding: false,
                    leased: false,
                    control,
                }
            }
            // A fan folder opens its fan; like a folder it continues as click-to-select
            // (springing it open while held keeps the hold, see `sprung`).
            ItemAction::Fan { items, size, hover } => {
                self.open_folder_fan(i, items, (size, hover), fx);
                if leased {
                    fx.push(Effect::ReleaseLease);
                }
                State::Open {
                    stack,
                    hl: Some(i),
                    holding: false,
                    leased: false,
                    control,
                }
            }
            action => self.run(&action, leased, fx),
        }
    }

    /// Run an item's action: the ring closes (the fan with it).
    fn run(&mut self, action: &ItemAction, leased: bool, fx: &mut Vec<Effect>) -> State {
        self.gauge = None;
        self.fan = None;
        fx.push(Effect::Hide);
        if leased {
            fx.push(Effect::ReleaseLease);
        }
        fx.push(Effect::Run(action.steps()));
        State::Closed
    }

    /// Esc / right click / centre: leave the folder, or close at the top level.
    fn back(
        &mut self,
        mut stack: Vec<Vec<Item>>,
        leased: bool,
        control: Option<String>,
        fx: &mut Vec<Effect>,
    ) -> State {
        if stack.len() <= 1 {
            return self.close(leased, fx);
        }
        stack.pop();
        let items = stack.last().cloned().unwrap_or_default();
        fx.push(Effect::Navigate(Ring {
            items: items.clone(),
            back: stack.len() > 1,
        }));
        self.start_gauge(&items, fx);
        State::Open {
            stack,
            hl: None,
            holding: false,
            leased,
            control,
        }
    }

    fn close(&mut self, leased: bool, fx: &mut Vec<Effect>) -> State {
        self.gauge = None;
        self.fan = None;
        fx.push(Effect::Hide);
        if leased {
            fx.push(Effect::ReleaseLease);
        }
        State::Closed
    }
}
