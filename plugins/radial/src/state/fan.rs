//! The fan: small bubbles on an arc outside the ring, centred on the ring item they grow
//! out of. Two sources share it: the adjustable item's targets (output devices, opened from
//! the gauge's pill or Tab while pinned; choosing one switches to it) and a fan folder's
//! items (`layout = "fan"`; choosing one runs it and closes the ring). While a fan is open
//! the ring itself is inactive. Spec: docs/plugins/radial-adjust.md ("Switching the
//! output"), docs/plugins/radial.md ("Fan folders").

use serde_json::json;

use super::gauge::invoke;
use super::{
    Choice, Effect, FAN_SPRING_MS, FanBubble, FanLabel, FanView, Input, Key, LEVEL_REPLY,
    LEVEL_TIMEOUT_MS, Level, LevelState, MAX_TARGETS, Radial, Target, Timer,
};
use crate::menu::{FanSize, Item, ItemAction, Labels};

/// Where the fan's bubbles come from.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum FanKind {
    /// The adjustable item's targets (`Gauge::targets`).
    Output,
    /// A fan folder's items.
    Folder { items: Vec<Item> },
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct FanState {
    /// The ring item it grows out of.
    pub(super) item: usize,
    pub(super) kind: FanKind,
    pub(super) hl: Option<usize>,
    pub(super) full: bool,
    /// A hover fan folder (`open_on = "hover"`): resting on another ring bubble folds it.
    pub(super) hover: bool,
    /// Under a hover fan: the other ring bubble the pointer rests on (its leave timer runs).
    pub(super) leave_to: Option<usize>,
    /// The ring bubble under the pointer since the fan opened (`None`: it hasn't moved).
    /// The ring doesn't follow the pointer under the fan; folding hands this back to it.
    pub(super) pointer: Option<Option<usize>>,
}

/// The ring item is a fan folder that opens on hover.
fn hover_fan(item: Option<&Item>) -> bool {
    item.is_some_and(|i| matches!(i.action, ItemAction::Fan { hover: true, .. }))
}

/// What the fan made of an input.
pub(super) enum Fan {
    /// Handled; the ring stays as it is.
    Done,
    /// Handled by choosing with the held trigger: the hold is over.
    DoneEndHold,
    /// Folded (nothing chosen). `end_hold`: the held trigger's hold is over. `pointer`: the
    /// ring bubble now under the pointer, if it moved while the fan was open (the ring
    /// highlights it, so the folder's highlight and tooltip don't linger).
    Folded {
        end_hold: bool,
        pointer: Option<Option<usize>>,
    },
    /// A fan folder's item was chosen: run it and close the ring.
    Run(Item),
    /// Close the ring (the trigger again with nothing highlighted in a fan folder).
    Close,
    /// Not the fan's: the ring handles it as usual.
    Pass(Input),
}

/// The fan's pill text for a target: its full name and level.
fn target_pill(t: &Choice) -> String {
    match (t.muted, t.percent) {
        (true, _) => format!("{} · muted", t.description),
        (false, Some(p)) => format!("{} · {p}", t.description),
        (false, None) => t.description.clone(),
    }
}

impl Radial {
    pub(super) fn fan_open(&self) -> bool {
        self.fan.is_some()
    }

    /// The open fan is the output fan.
    pub(super) fn output_fan_open(&self) -> bool {
        self.fan.as_ref().is_some_and(|f| f.kind == FanKind::Output)
    }

    /// Two or more targets: the pill is a switch.
    pub(super) fn can_fan(&self) -> bool {
        self.gauge
            .as_ref()
            .is_some_and(|g| g.view.targets.len() >= 2)
    }

    fn targets(&self) -> &[Choice] {
        self.gauge
            .as_ref()
            .map_or(&[], |g| g.view.targets.as_slice())
    }

    fn fan_len(&self) -> usize {
        match self.fan.as_ref().map(|f| &f.kind) {
            Some(FanKind::Output) => self.targets().len(),
            Some(FanKind::Folder { items, .. }) => items.len(),
            None => 0,
        }
    }

    fn fan_view(&self, f: &FanState) -> FanView {
        let (bubbles, label) = match &f.kind {
            FanKind::Output => {
                let ts = self.targets();
                let bubbles = ts
                    .iter()
                    .map(|t| FanBubble {
                        item: Item {
                            label: t.name.clone(),
                            icon: t.icon.clone(),
                            action: ItemAction::Exec(String::new()),
                            color: None,
                            accent: None,
                            favicon: None,
                        },
                        pill: target_pill(t),
                        current: t.current,
                    })
                    .collect();
                let title = ts.iter().find(|t| t.current).map_or_else(
                    || "Choose an output".to_string(),
                    |t| format!("{} · current", t.description),
                );
                (bubbles, FanLabel::Pill { title })
            }
            // Each item names itself, like a ring bubble; the folder's name goes away.
            FanKind::Folder { items } => (
                items
                    .iter()
                    .map(|i| FanBubble {
                        item: i.clone(),
                        pill: i.label.clone(),
                        current: false,
                    })
                    .collect(),
                if self.settings.labels == Labels::Never {
                    FanLabel::None
                } else {
                    FanLabel::Tooltip
                },
            ),
        };
        FanView {
            item: f.item,
            bubbles,
            hl: f.hl,
            full: f.full,
            label,
        }
    }

    pub(super) fn emit_fan(&self, fx: &mut Vec<Effect>) {
        fx.push(Effect::Fan(self.fan.as_ref().map(|f| self.fan_view(f))));
    }

    pub(super) fn on_targets(
        &mut self,
        source: &str,
        seq: u64,
        targets: Result<Vec<Choice>, String>,
        fx: &mut Vec<Effect>,
    ) {
        let Some(g) = &mut self.gauge else { return };
        if g.adjust.source != source || seq != g.targets_seq {
            return;
        }
        g.view.targets = match targets {
            Ok(mut t) => {
                t.truncate(MAX_TARGETS);
                t
            }
            Err(e) => {
                eprintln!("detent-radial: {source}.targets: {e}");
                Vec::new()
            }
        };
        let few = g.view.targets.len() < 2;
        self.emit_gauge(fx);
        if self.output_fan_open() {
            if few {
                self.fan = None;
            }
            self.emit_fan(fx);
        }
    }

    /// Show the output fan (two or more targets). `false` = nothing to show.
    pub(super) fn open_fan(&mut self, fx: &mut Vec<Effect>) -> bool {
        if !self.can_fan() {
            return false;
        }
        let Some(g) = &mut self.gauge else {
            return false;
        };
        g.view.open = true;
        let item = g.view.item;
        // Cancel a pending leave: the dial stays open under the fan.
        self.gauge_timer += 1;
        self.fan = Some(FanState {
            item,
            kind: FanKind::Output,
            hl: None,
            full: false,
            hover: false,
            leave_to: None,
            pointer: None,
        });
        if self.settings.haptic_ticks {
            fx.push(Effect::Haptic(self.settings.tick_waveform));
        }
        self.emit_gauge(fx);
        self.emit_fan(fx);
        true
    }

    /// Open fan folder `item` of the ring. The volume dial closes and unpins (its pill
    /// would sit under the fan). The caller plays the selection haptic.
    pub(super) fn open_folder_fan(
        &mut self,
        item: usize,
        items: Vec<Item>,
        (size, hover): (FanSize, bool),
        fx: &mut Vec<Effect>,
    ) {
        if let Some(g) = &mut self.gauge
            && (g.view.open || g.view.pinned)
        {
            g.view.open = false;
            g.view.pinned = false;
            self.emit_gauge(fx);
        }
        self.gauge_timer += 1;
        self.spring_timer += 1;
        self.fan = Some(FanState {
            item,
            kind: FanKind::Folder { items },
            hl: None,
            full: size == FanSize::Full,
            hover,
            leave_to: None,
            pointer: None,
        });
        self.emit_fan(fx);
    }

    /// The highlight moved (`by_pointer`: hover, not Tab): (re)start the spring timer when
    /// it rests on a fan folder while the trigger is held, or on a hover fan folder.
    pub(super) fn spring(
        &mut self,
        h: Option<usize>,
        ring: &[Item],
        (holding, by_pointer): (bool, bool),
        fx: &mut Vec<Effect>,
    ) {
        self.spring_timer += 1;
        let item = h.and_then(|i| ring.get(i));
        let held = holding && item.is_some_and(|i| matches!(i.action, ItemAction::Fan { .. }));
        let hovered = by_pointer && hover_fan(item);
        let ms = match (held, hovered) {
            (true, true) => FAN_SPRING_MS.min(self.settings.fan_hover_ms),
            (true, false) => FAN_SPRING_MS,
            (false, true) => self.settings.fan_hover_ms,
            (false, false) => return,
        };
        fx.push(Effect::After {
            ms,
            input: Box::new(Input::Due(Timer::FanSpring, self.spring_timer)),
        });
    }

    /// The spring timer is due: open the fan folder still highlighted (held, or a hover
    /// fan folder).
    pub(super) fn sprung(
        &mut self,
        id: u64,
        hl: Option<usize>,
        (holding, ring): (bool, &[Item]),
        fx: &mut Vec<Effect>,
    ) {
        if id != self.spring_timer || self.fan.is_some() {
            return;
        }
        let Some((i, item)) = hl.and_then(|i| ring.get(i).map(|it| (i, it))) else {
            return;
        };
        if let ItemAction::Fan { items, size, hover } = &item.action
            && (holding || *hover)
        {
            if self.settings.haptic_ticks {
                fx.push(Effect::Haptic(self.settings.select_waveform));
            }
            self.open_folder_fan(i, items.clone(), (*size, *hover), fx);
        }
    }

    /// Under a hover fan, the ring bubble under the pointer changed: resting on another
    /// one starts the leave timer; back on the fan's own button (or off the ring) cancels it.
    fn fan_ring_hover(&mut self, h: Option<usize>, fx: &mut Vec<Effect>) {
        let Some(f) = &mut self.fan else { return };
        if !f.hover {
            return;
        }
        self.spring_timer += 1;
        f.leave_to = h.filter(|i| *i != f.item);
        if f.leave_to.is_some() {
            fx.push(Effect::After {
                ms: self.settings.fan_hover_ms,
                input: Box::new(Input::Due(Timer::FanLeave, self.spring_timer)),
            });
        }
    }

    /// The leave timer is due: fold the hover fan and hand back the ring bubble the pointer
    /// rests on (the ring then highlights it, which may spring another hover fan). A fan
    /// bubble highlighted (wheel, Tab) keeps the fan open.
    pub(super) fn fan_left(&mut self, id: u64, fx: &mut Vec<Effect>) -> Option<usize> {
        let f = self.fan.as_ref()?;
        if id != self.spring_timer || !f.hover || f.hl.is_some() {
            return None;
        }
        let to = f.leave_to?;
        self.fan = None;
        self.emit_fan(fx);
        Some(to)
    }

    /// Fold the fan (Esc, right click, the centre, a ring bubble, Enter with nothing
    /// highlighted). If the trigger is still held, the hold ends too: releasing it later
    /// over the folder's button must not select it again (that reopened the fan).
    fn fold(&mut self, holding: bool, fx: &mut Vec<Effect>) -> Fan {
        let pointer = self.fan.take().and_then(|f| f.pointer);
        self.emit_fan(fx);
        Fan::Folded {
            end_hold: holding,
            pointer,
        }
    }

    fn fan_highlight(&mut self, h: Option<usize>, fx: &mut Vec<Effect>) {
        let n = self.fan_len();
        let Some(f) = &mut self.fan else { return };
        let h = h.filter(|j| *j < n);
        if h == f.hl {
            return;
        }
        f.hl = h;
        if h.is_some() && self.settings.haptic_ticks {
            fx.push(Effect::Haptic(self.settings.tick_waveform));
        }
        self.emit_fan(fx);
    }

    /// Wheel (clamped at the ends) or Tab (wraps): move the highlight. The first step
    /// starts at the current target (output fan), or at the first / last item.
    fn fan_step(&mut self, delta: i32, wrap: bool, fx: &mut Vec<Effect>) {
        let n = self.fan_len() as i32;
        let Some(f) = &self.fan else { return };
        if n == 0 || delta == 0 {
            return;
        }
        let next = match f.hl {
            Some(j) if wrap => (j as i32 + delta).rem_euclid(n),
            Some(j) => (j as i32 + delta).clamp(0, n - 1),
            None if f.kind == FanKind::Output => {
                self.targets().iter().position(|t| t.current).unwrap_or(0) as i32
            }
            None if delta > 0 => 0,
            None => n - 1,
        };
        self.fan_highlight(Some(next as usize), fx);
    }

    /// Choose bubble `j`: switch to that target and fold the fan, or hand back the fan
    /// folder's item to run.
    fn choose(&mut self, j: usize, fx: &mut Vec<Effect>) -> Fan {
        if self.settings.haptic_ticks {
            fx.push(Effect::Haptic(self.settings.select_waveform));
        }
        match self.fan.take().map(|f| f.kind) {
            Some(FanKind::Folder { items, .. }) => match items.into_iter().nth(j) {
                Some(item) => Fan::Run(item),
                None => Fan::Done,
            },
            Some(FanKind::Output) => {
                self.switch_target(j, fx);
                Fan::Done
            }
            None => Fan::Done,
        }
    }

    /// Switch the adjustable item to target `j` (nothing to do for the current one).
    fn switch_target(&mut self, j: usize, fx: &mut Vec<Effect>) {
        let Some(mut g) = self.gauge.take() else {
            return;
        };
        if let Some(t) = g.view.targets.get(j).cloned()
            && !t.current
        {
            for (k, c) in g.view.targets.iter_mut().enumerate() {
                c.current = k == j;
            }
            // Show the new output's level right away; the reply sets the real one.
            let old = match &g.view.level {
                LevelState::Ready(l) => l.percent,
                _ => 0,
            };
            g.view.level = LevelState::Ready(Level {
                percent: t.percent.unwrap_or(old).min(g.adjust.max),
                max: g.adjust.max,
                muted: t.muted,
                label: t.name.clone(),
            });
            self.level_seq += 1;
            g.seq = self.level_seq;
            fx.push(invoke(
                format!("{}.target", g.adjust.source),
                json!({ "id": t.id, "max": g.adjust.max, "reply": LEVEL_REPLY, "seq": g.seq }),
            ));
            fx.push(Effect::After {
                ms: LEVEL_TIMEOUT_MS,
                input: Box::new(Input::Due(Timer::LevelTimeout, g.seq)),
            });
        }
        self.gauge = Some(g);
        self.emit_gauge(fx);
        self.emit_fan(fx);
    }

    /// The trigger pressed again (or `radial.open`) while the fan is open: choose what is
    /// highlighted; with nothing highlighted a fan folder closes the ring, the output fan
    /// leaves it to the ring (which closes: the volume has nothing to run).
    fn fan_trigger(&mut self, input: Input, hl: Option<usize>, fx: &mut Vec<Effect>) -> Fan {
        match hl {
            Some(j) => self.choose(j, fx),
            None if !self.output_fan_open() => Fan::Close,
            None => Fan::Pass(input),
        }
    }

    /// An input while the fan is open. `holding`: the trigger is still down;
    /// `on_trigger`: the input is the trigger control's button.
    pub(super) fn fan_input(
        &mut self,
        input: Input,
        holding: bool,
        on_trigger: bool,
        fx: &mut Vec<Effect>,
    ) -> Fan {
        let hl = self.fan.as_ref().and_then(|f| f.hl);
        match input {
            // The ring under the fan doesn't react (a hover fan folds after resting on
            // another bubble).
            Input::Hover(h) => {
                if let Some(f) = &mut self.fan {
                    f.pointer = Some(h);
                }
                self.fan_ring_hover(h, fx);
            }
            Input::Middle(_) => {}
            Input::HoverChoice(h) => self.fan_highlight(h, fx),
            Input::Scroll { coarse, fine } => self.fan_step(-(coarse + fine).signum(), false, fx),
            Input::Key(Key::Tab) => self.fan_step(1, true, fx),
            Input::Key(Key::BackTab) => self.fan_step(-1, true, fx),
            Input::Key(Key::Select) => match hl {
                Some(j) => return self.choose(j, fx),
                None => return self.fold(holding, fx),
            },
            Input::Click {
                left: true,
                target: Target::Choice(j),
            } => return self.choose(j, fx),
            // A click outside everything closes the ring, as usual.
            Input::Click {
                left: true,
                target: Target::Outside,
            } => return Fan::Pass(input),
            // A fan never blocks the ring: a click on another ring bubble folds it and
            // selects that bubble (owner's choice, 2026-12-07).
            Input::Click {
                left: true,
                target: Target::Item(i),
            } if self.fan.as_ref().is_some_and(|f| f.item != i) => {
                self.fan = None;
                self.emit_fan(fx);
                return Fan::Pass(input);
            }
            // Esc, right click, the centre, the fan's own button, the pill.
            Input::Key(Key::Escape) | Input::Click { .. } => return self.fold(holding, fx),
            // Releasing the held trigger on a fan bubble chooses it; anywhere else the fan
            // stays open for a click.
            Input::Button { press: false, .. } if holding && on_trigger => {
                return match hl.map(|j| self.choose(j, fx)) {
                    Some(Fan::Run(item)) => Fan::Run(item),
                    _ => Fan::DoneEndHold,
                };
            }
            Input::Button { press: true, .. } if on_trigger => {
                return self.fan_trigger(input, hl, fx);
            }
            Input::Open { .. } => return self.fan_trigger(input, hl, fx),
            other => return Fan::Pass(other),
        }
        Fan::Done
    }
}
