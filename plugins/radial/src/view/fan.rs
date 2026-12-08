//! The fan (design: Nexus page `pag_90BLOAlfcFUW`): one bubble per choice on an arc just
//! outside the ring, centred on the ring item it grows out of. Drawn the same for both
//! sources (the adjustable item's outputs, a fan folder's items); the state machine says
//! what each bubble shows and how they are named: the output fan's one pill outward of the
//! arc's middle, or a fan folder's per-bubble tooltips (`FanLabel`).

use std::time::Instant;

use gpui::{Div, Window, div, prelude::*, px, rgba};

use super::MenuView;
use super::dial::{At, PILL_GAP, PILL_H, pill, pill_rect, pill_width};
use super::motion;
use super::paint::{content, ease_out_cubic, edged, on_circle, soft_shadow};
use super::render::label;
use crate::icon::Icon;
use crate::menu::Labels;
use crate::state::{FanLabel, FanView};

/// Ring bubbles → fan bubbles (clears the dial's ticks).
pub(super) const FAN_GAP: f32 = 18.;
/// Fan bubble → fan bubble.
const FAN_SPACING: f32 = 10.;
/// The fan's pill holds full device names: wider than the dial's pill.
const FAN_PILL_MAX_W: f32 = 640.;

/// Fan bubble diameter for a ring bubble of `bubble`: the ring's own (`full`) or 0.78×.
pub(super) fn fan_diameter(bubble: f32, full: bool) -> f32 {
    if full {
        bubble
    } else {
        (bubble * 0.78).round()
    }
}

/// Room a fan of bubbles `fd` needs outside the ring (bubbles and their pill), to keep the
/// ring that far from the screen's edges.
pub(super) fn fan_room(fd: f32) -> f32 {
    FAN_GAP + fd + PILL_GAP + PILL_H + 4.
}

/// Centres of `n` fan bubbles of diameter `fd`, on an arc around the ring centre `c` just
/// outside the ring, side by side and centred on direction `a` (the item's), clockwise.
pub(super) fn fan_centers(
    n: usize,
    a: f32,
    ring: f32,
    bubble: f32,
    fd: f32,
    c: (f32, f32),
) -> Vec<(f32, f32)> {
    let r = ring + bubble / 2. + FAN_GAP + fd / 2.;
    let step = 2. * ((fd + FAN_SPACING) / (2. * r)).min(1.).asin();
    (0..n)
        .map(|j| on_circle(c, r, a + (j as f32 - (n as f32 - 1.) / 2.) * step))
        .collect()
}

/// Does the rectangle `(x, y, w, h)` come within 4 px of a bubble of diameter `fd` at any
/// of `centers`?
fn touches((x, y, w, h): (f32, f32, f32, f32), centers: &[(f32, f32)], fd: f32) -> bool {
    centers.iter().any(|&(cx, cy)| {
        let (nx, ny) = (cx.clamp(x, x + w), cy.clamp(y, y + h));
        (cx - nx).powi(2) + (cy - ny).powi(2) < (fd / 2. + 4.).powi(2)
    })
}

/// The fan's pill: outward from the arc's middle `mid` in direction `dir` (like the dial's
/// pill), moved further out until it clears every fan bubble; when a screen edge pushes it
/// back onto them, above or below instead.
pub(super) fn fan_pill_rect(
    mid: (f32, f32),
    dir: (f32, f32),
    fd: f32,
    w: f32,
    vp: (f32, f32),
    centers: &[(f32, f32)],
) -> (f32, f32, f32, f32) {
    let first = pill_rect(mid, dir, fd, w, vp);
    if !touches(first, centers, fd) {
        return first;
    }
    let mut tries = vec![dir];
    if dir.0.abs() > 0.35 {
        tries.push((0., if dir.1 < 0. { -1. } else { 1. }));
    }
    for d in tries {
        let mut extra = 0.;
        while extra < 200. {
            let r = pill_rect(mid, d, fd + 2. * extra, w, vp);
            if !touches(r, centers, fd) {
                return r;
            }
            extra += 2.;
        }
    }
    first
}

/// How the fan is drawn this frame.
pub(super) enum FanMode {
    /// Growing out of its item, then settled (hit tests, pill).
    Live,
    /// Folding back into its item, `q` 1 → 0.
    Leaving(f32),
    /// The ring is closing (`q` = its eased progress 0 → 1): the fan folds into its item;
    /// a chosen bubble travels into the centre instead, solid until `gone`.
    Closing {
        q: f32,
        chosen: Option<usize>,
        gone: bool,
    },
}

impl MenuView {
    /// Draw `f` growing out of / folding into the ring item at `at`. Live: records the
    /// bubbles' centres for hit tests.
    pub(super) fn fan(
        &mut self,
        window: &mut Window,
        root: Div,
        f: &FanView,
        at: &At,
        (center, vp): ((f32, f32), (f32, f32)),
        mode: FanMode,
    ) -> Div {
        // Folding (or closing) always needs the next frame: its first frame has `q` = 1 (t
        // near 0, eased), and without one the fan stayed drawn until the next input.
        let folding = !matches!(mode, FanMode::Live);
        let (q, live, chosen) = match mode {
            FanMode::Live => {
                let opened = *self.fan_opened_at.get_or_insert_with(Instant::now);
                let ms = motion::fan_ms(self.animation_ms).max(1) as f32;
                let q = ease_out_cubic(opened.elapsed().as_secs_f32() * 1000. / ms);
                (q, true, None)
            }
            FanMode::Leaving(q) => (q, false, None),
            FanMode::Closing { q, chosen, gone } => (1. - q, false, chosen.map(|j| (j, q, gone))),
        };
        if q < 1.0 || chosen.is_some() || folding {
            window.request_animation_frame();
        }
        let (ring, bubble) = (self.layout.ring, self.layout.bubble);
        let fd = fan_diameter(bubble, f.full);
        let centers = fan_centers(f.bubbles.len(), at.a, ring, bubble, fd, center);
        let mut root = root;
        for (j, (b, &(x, y))) in f.bubbles.iter().zip(&centers).enumerate() {
            let (pos, dd, o) = match chosen {
                // Into the centre, like a selected ring bubble.
                Some((k, cq, gone)) if k == j => {
                    let p = motion::chosen(cq);
                    let pos = (
                        center.0 + (x - center.0) * p.r,
                        center.1 + (y - center.1) * p.r,
                    );
                    (pos, fd * p.d, if gone { 0. } else { 1. })
                }
                // Out of (or back into) the item's bubble.
                _ => (
                    (at.b.0 + (x - at.b.0) * q, at.b.1 + (y - at.b.1) * q),
                    fd * (0.6 + 0.4 * q),
                    q,
                ),
            };
            root = root.child(self.fan_bubble(b, f.hl == Some(j), pos, dd, o, f.full));
        }
        if !live {
            return root;
        }
        self.fan_centers = centers;
        self.fan_d = fd;
        if q < 1.0 {
            return root;
        }
        match &f.label {
            FanLabel::Pill { title } => {
                let text = match f.hl.and_then(|j| f.bubbles.get(j)) {
                    Some(b) => b.pill.clone(),
                    None => title.clone(),
                };
                let r = ring + bubble / 2. + FAN_GAP + fd / 2.;
                let mid = on_circle(center, r, at.a);
                // Raw device names run long ("Core Ultra … HDMI / DisplayPort 1 Output (Stereo)").
                let w = pill_width(window, &text, 0, FAN_PILL_MAX_W.min(vp.0 - 8.));
                let rect = fan_pill_rect(mid, at.dir, fd, w, vp, &self.fan_centers);
                root.child(pill(rect, text, false, false, false, &self.colors))
            }
            FanLabel::Tooltip => self.fan_tooltip(window, root, f, center, (fd, vp)),
            FanLabel::None => root,
        }
    }

    /// A fan folder's highlighted bubble names itself with the ring's own tooltip, on its
    /// outer side, once it has been highlighted for `tooltip_ms` (`labels = "hover"`) or
    /// at once (`"always"`).
    fn fan_tooltip(
        &self,
        window: &mut Window,
        root: Div,
        f: &FanView,
        center: (f32, f32),
        (fd, vp): (f32, (f32, f32)),
    ) -> Div {
        let Some((b, &(x, y))) =
            f.hl.and_then(|j| f.bubbles.get(j).zip(self.fan_centers.get(j)))
        else {
            return root;
        };
        let due = self.labels == Labels::Always
            || self.fan_hl_at.elapsed().as_millis() >= u128::from(self.tooltip_ms);
        if !due {
            window.request_animation_frame();
            return root;
        }
        let (dx, dy) = (x - center.0, y - center.1);
        let len = dx.hypot(dy).max(1.);
        root.child(label(
            &b.item,
            (x, y),
            (dx / len, dy / len),
            fd,
            vp,
            self.colors,
            true,
        ))
    }

    /// One fan bubble of diameter `dd` centred on `pos`, at opacity `o`.
    fn fan_bubble(
        &self,
        b: &crate::state::FanBubble,
        hl: bool,
        (x, y): (f32, f32),
        dd: f32,
        o: f32,
        full: bool,
    ) -> Div {
        let c = self.colors;
        let accent = b.item.accent.unwrap_or(c.accent);
        let fill = if hl {
            accent
        } else {
            b.item.color.unwrap_or(c.bubble)
        };
        let glyph = if hl { c.accent_icon } else { c.icon };
        // Small bubbles: glyphs a little larger than the ring's, so they stay legible.
        let size = if full { dd } else { dd * 0.9 };
        let mut e = edged(
            div()
                .absolute()
                .left(px(x - dd / 2.))
                .top(px(y - dd / 2.))
                .size(px(dd))
                .rounded_full()
                .bg(rgba(fill))
                .shadow(soft_shadow(&c, o))
                .opacity(o.clamp(0., 1.))
                .flex()
                .items_center()
                .justify_center()
                .child(content(&b.item, size, glyph)),
            &c,
        );
        if hl && matches!(b.item.icon, Icon::Photo(_)) {
            // A photo covers the fill: mark the highlight with an accent ring instead.
            e = e.border_3().border_color(rgba(accent));
        } else if b.current && !hl {
            e = e.border_2().border_color(rgba(c.accent));
        }
        e
    }
}
