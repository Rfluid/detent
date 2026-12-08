---
title: "Native plugin: radial, adjustable items"
status: current
version: 0.1.2
last_updated: 2026-12-07
last_verified: 2026-12-07
source_refs: ["plugins/radial/src/state/gauge.rs", "plugins/radial/src/state/fan.rs", "plugins/radial/src/view/dial.rs", "plugins/radial/src/view/fan.rs", "plugins/radial/src/replies.rs", "plugins/kde/src/dbus.rs"]
owner: "@rfluid"
tags: [plugins, native, radial, adjust]
---

# Radial: adjustable items (`adjust`)

Split out of [radial.md](radial.md) (2026-12-01) to keep it under the doc size cap. The ring, its items and fan folders are described there; the fan drawn here is the same one fan folders use (radial.md, "Fan folders").

```toml
{ label = "Volume", adjust = "kde.volume", step = 2, fine_step = 1 }
```

| Key | Default | Meaning |
|---|---|---|
| `adjust` | | the provider, `plugin.name` (`kde.volume`) |
| `step` | `2` | percent per main-wheel notch (1–25) |
| `fine_step` | `1` | percent per thumbwheel step (1–25) |
| `max` | `100` | upper limit (up to 150, like Plasma's "raise maximum volume") |
| `invert_fine` | `false` | flip the thumbwheel direction |

What the user sees and does:

The look is design P-A, "the bubble is the dial" (Nexus pages `pag_CYTi6XEBnNvp` and
`pag_zuxlNpXnwxa4`, chosen 2026-11-24): one scale, no card.

- When the ring opens, the plugin asks the provider for the value and its targets. A
  **dial** hugs the bubble: a 270° arc open at the bottom like a knob, 0 at 7:30 and the
  maximum at 4:30. At rest it is grey; it takes the accent while the bubble is highlighted,
  pinned or its fan is open. Muted: faint, and the bubble shows the muted speaker glyph.
- **Hover the bubble for 120 ms** (`dial_ms`; or scroll on it, or click it): the dial opens. The
  bubble shows the **value as a number** instead of its glyph, **ticks** appear every 10 of
  the maximum (where the mouse gives a haptic tick; above 100 a bright mark sits at 100), and
  a **pill** outside the ring (above a bubble at 12 o'clock, beside one at 3 or 9) names
  what is adjusted: the output's short name, `Muted · ` first when muted, a pin glyph when
  pinned, a chevron when there are outputs to switch to. Hovering the pill counts as
  hovering the bubble. The other bubbles stay as they are.
- **Wheel** (vertical axis) changes by `step` per notch, up = louder; the **thumbwheel**
  (horizontal axis) by `fine_step`; **↑ / ↓** keys like the wheel. High-resolution wheels
  report fractions of a notch; they add up to whole notches (one step per notch, not faster).
- **Haptics:** a tick (waveform 4) each time the value reaches or crosses a 10% mark, a firm
  pulse (waveform 1) on reaching 0% or the maximum; nothing when pushing past it.
- **Middle click** on the bubble or pill mutes / unmutes; scrolling up while muted unmutes
  (as in Plasma's applet).
- **Selecting** it (click, Enter, hold-release) runs nothing and doesn't close the ring: it
  **pins** the dial. Pinned, the highlight stays on it and the wheel adjusts wherever the
  cursor is; select it again to unpin. Tab unpins too, unless there are outputs to switch
  to: then Tab opens the fan.
- Leaving an unpinned bubble closes the dial 300 ms later (coming back in time keeps it).
- Pressing the thumb panel again with the volume highlighted closes the ring (there is
  nothing to run). Esc, right click, the centre and a click outside close as usual.
- No answer within 1 s, or an error: the dial shows only its track and the pill says
  "Volume unavailable · <reason>"; the wheel does nothing, everything else works.

## Switching the output

With two or more outputs the pill has a chevron. **Click it** (or Tab while pinned) and the
**fan** opens: one small bubble per output (theme icon: speakers, headphones, display,
sound card), on an arc just outside the ring, centred on the volume bubble and growing out
of it (160 ms). The current output has an accent ring; the centre turns into ← and the
ring's other glyphs go faint (the ring doesn't react while the fan is open). The fan's own
pill uses the raw device names (the provider's `description`, e.g. "Core Ultra 200H/200V
Series Processors HD Audio Speaker", up to 640 px wide): `<raw name> · current`, or the
hovered output's raw name and level. The dial's pill keeps the short name (owner's choice,
2026-11-24: on hover, the raw name tells outputs apart better than an alias).

| Input while the fan is open | Effect |
|---|---|
| hover a fan bubble / wheel / Tab, Shift+Tab | highlight it (haptic tick); the wheel stops at the ends, Tab wraps; the first step starts at the current output |
| click it, Enter, release the held trigger on it, press the trigger again | switch to it (select haptic): the fan folds, the dial shows the new output's level at once and its reply corrects it; the ring stays open |
| the current output | just folds the fan |
| Esc, right click, the mouse's Back button, the centre ←, the volume's own bubble, the pill | fold the fan, nothing changes |
| click another ring bubble | fold the fan and select that bubble (a fan never blocks the ring; radial.md, "Fan folders") |
| click outside everything | close the ring |

Switching moves the audio that is already playing to the new output, including streams an
app or mixer had pinned to one output (docs/plugins/kde.md, "Outputs"). One output only: no
chevron, and the pill acts like its bubble (it pins). At most 8 outputs are shown.

The wheels reach the overlay as ordinary `wl_pointer.axis` events: Detent never diverts the
wheel or thumbwheel (`.agent/memory/facts/2026-11-23-kernel-coexistence.md`), so no lease
and no daemon change are needed.

**Provider contract** (any plugin can provide one): the radial plugin invokes
`<adjust>.get { reply: "radial.level", seq, max }`,
`<adjust>.set { percent, max, unmute, osd: false, reply, seq }` and
`<adjust>.mute { reply, seq, max }`; the provider invokes `radial.level` with
`{ source: "<adjust>", seq, percent, muted, max, label }` or `{ source, seq, error }`. Only the
reply to the latest request is taken, so answers to superseded requests can't make the gauge
jump back while scrolling. `detent-kde` provides `kde.volume` (docs/plugins/kde.md, "Volume").
The value shown changes as soon as you scroll; the reply then sets the real one.

Targets (optional; a provider without them simply never answers): the plugin invokes
`<adjust>.targets { reply: "radial.targets", seq }` when the ring opens; the provider
invokes `radial.targets` with `{ source, seq, targets: [{ id, name, description, icon,
percent, muted, current }] }` (`id` a string, `name` short, `description` the full name,
optional, `icon` a theme icon name) or `{ source, seq, error }`.
Choosing one invokes `<adjust>.target { id, max, reply: "radial.level", seq }`, answered
like `.get` for the new target. The reply's icons are resolved on the bus thread.
