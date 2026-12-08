---
title: "Native plugin: radial"
status: current
version: 0.10.1
last_updated: 2026-12-07
last_verified: 2026-12-07
source_refs: ["plugins/radial/", "plugins/kde/src/dbus.rs", "bins/detentd/src/bus.rs", "bins/detentd/src/bus/", "crates/engine/src/engine.rs", "crates/engine/src/engine/", "crates/config/src/native.rs", "config/detent.example.toml"]
owner: "@rfluid"
tags: [plugins, native, radial, gpui]
---

# Native plugin: `radial` (`detent-radial`)

Press the thumb button (Haptic Sense Panel) and a ring of actions appears at the cursor,
modelled on the Logitech **Actions Ring** (Logi Options+): same layout, interaction and
haptics, with Detent's own glyphs and fully user-defined contents. Built with **GPUI**
(upstream, with Wayland layer-shell; ADR 0005 rev. 2). Linux only for now: on macOS and
Windows the binary builds without GPUI and exits with a "not yet supported" message (ADR 0010).

## Reference: what the Actions Ring does (researched 2026-11-23/24)

From Logitech's support article ("Actions Ring", support.logi.com 17844647906967), the MX
Master 4 getting-started and haptics guides (hub.sync.logitech.com), the product page, reviews
and frames of Logitech's own intro video (`action-ring-intro-loop-video-no-logo.mp4`).
Quotes are Logitech's:

| Aspect | Actions Ring | Detent |
|---|---|---|
| Slots | 8 round "bubbles", evenly spaced on a full circle around the cursor, no backdrop | same (1–8 items) |
| Bubble | pale lavender disc, dark single-colour glyph | same in light; a dark palette for dark desktops; `theme = "system"` (default) follows Plasma; colours configurable |
| Centre | small grey disc with × | same; inside a folder it shows ← (back) |
| Highlight | bubble fills violet, glyph turns white | same (accent `#814efa`) |
| Labels | none on the ring in use (names only in the editor) | owner's choice: a tooltip after 500 ms of hover (`labels = "hover"`, `tooltip_ms`); `never` = Logitech's look |
| Icons | every bubble has an icon | same: an item without `icon` gets one chosen from its action (`defaults.rs`) |
| Open | bubbles grow outward from the centre | same (~160 ms ease-out, `animation_ms`); every other transition goes back into the centre (see "Motion") |
| Position | "The ring opens at your cursor." | same: centred on the cursor (position from KWin), on the cursor's output |
| Cursor | moves freely; "move your cursor over one of the round elements" | same: real pointer, bubble under it is highlighted |
| Select | both, no setting: "Push and release … Hover over a bubble → Click it" or "Push … without releasing → Hover over a bubble → Release it on the bubble" | same, both always |
| Close | "Press Esc to close the Actions Ring." | Esc; also the centre ×, right click, click outside, pressing the panel again |
| Keyboard | Tab / Shift+Tab rotate the highlight, Enter or Space select | same |
| Haptics | "when navigating between the action bubbles" and "when you click on an action bubble" | waveform 4 on each bubble entered, 1 on select |
| Folders | a bubble opens up to 9 more actions; "Esc will also return you to the main Actions Ring from within a folder" | `items = [...]`; Esc, the centre ← or right click go back. Detent's own addition: `layout = "fan"` opens them as a fan outside the ring instead (see "Fan folders") |
| Per-app rings | the ring follows the active app | `menus.<m>.apps.<app>` (needs the `app` context from `detent-kde`) |
| Sizes | Small / Medium (default) / Large | `size = "small" \| "medium" \| "large"` or `radius` |
| Adjustable items | hover + wheel or drag shows a slider pill to the right | `adjust = "kde.volume"`: a 270° dial around the bubble; hovered, the value shows in the bubble and a pill names the output; wheel ±2%, thumbwheel ±1%; the pill switches the output; see [radial-adjust.md](radial-adjust.md) |

Detent doesn't ship or copy Logitech artwork; glyphs come from the user's icon theme
(Breeze `-symbolic` icons on KDE) or the user's own files.

## Interaction

```
 thumb.press ─► daemon ─ActionInvoked(open, {menu}, trigger "thumb.press")─► detent-radial
                  │◄─ LeaseRequest(Control("thumb"), 10 s) ──────────────────┤ (hold detection)
                  │◄─ Invoke(kde.cursor, {reply: "radial.cursor"}) ──────────┤
 detent-kde ◄─────┤   KWin script: workspace.cursorPos + screenAt            │
 detent-kde ─────►│── ActionInvoked(cursor, {x, y, output, w, h}) ──────────►│ open overlay there
 pointer ───────► KWin ── wl_pointer motion / buttons, keyboard ────────────►│ hover / click / keys
                  │◄─ Device(HapticPulse 4) ───────────────────────────────── │ bubble entered
 thumb release ─► │── Event::Button{thumb, release} ────────────────────────►│ on a bubble: select;
                  │◄─ LeaseRelease ────────────────────────────────────────── │ elsewhere: stay open
                  │◄─ Invoke(step…) ──────────────────────────────────────── │ hide overlay
```

What the user does (both styles work at once; there is no mode setting):

| Input | Effect |
|---|---|
| press + release the thumb panel | ring opens around the cursor and stays open |
| move the mouse | the cursor moves freely; the bubble under it is highlighted (haptic tick); gaps and the area outside highlight nothing |
| left click a bubble | select it (haptic); an action runs and the ring closes, a folder opens |
| hold the thumb panel, move, release on a bubble | select it; released anywhere else, the ring stays open for a click |
| press the thumb panel again | select the highlighted bubble, or close if none |
| Esc, right click, the mouse's Back button, click the centre (× / ←) | with a fan open: fold it; inside a folder: back to the main ring; at the top: close |
| click outside the ring | close |
| Tab / Shift+Tab | highlight the next bubble clockwise / anticlockwise |
| Enter / Space | select the highlighted bubble |
| on an adjustable bubble (volume) | hover 120 ms (`dial_ms`): the dial opens; wheel / thumbwheel / ↑ ↓: change it; middle click: mute; click (or hold-release): pin; click its pill: choose the output, see [radial-adjust.md](radial-adjust.md) |
| on a fan folder | select it (click, Enter, trigger again, release the held trigger on it): its fan opens; holding the trigger, rest on it 250 ms: the fan springs open and the hold continues into it; with `open_on = "hover"`, resting the pointer on it opens it too; see "Fan folders" |

Logitech's pages don't say what clicking outside, right clicking or pressing the panel again
do; Detent closes (outside) and treats right click like Esc, the usual popup behaviour. The
mouse's Back button (side button) works like Esc too, as it does in browsers and file
managers (unless a binding diverts it, the ring receives it like any other button).

Selecting a **folder** replaces the ring with the folder's items; the centre then shows ←. A
folder always continues click-to-select (the thumb lease is dropped when it opens).

The trigger is leased only while it is held, and only the trigger (`Control("thumb")`): the
pointer and the other buttons are never grabbed. The lease ends on release, so an open ring
holds no input and has no time limit. Lease expiry ends a hold but keeps the ring; the escape
chord closes it.

## Rendering

- **Window:** wlr-layer-shell surface, `Overlay` layer, anchored to all edges with the
  output's logical size from `kde.cursor` (0×0 without it; both = the whole output, but see
  "Failure behaviour" for fractional scales), exclusive zone −1, transparent, created per opening and removed on
  close. Folder changes update the same window. `KeyboardInteractivity::Exclusive`: KWin
  activates the overlay while it is open (so Esc/Tab/Enter reach it) and gives focus back to
  the previous window when it closes (verified in a nested KWin 6.8). `keys` steps wait 60 ms
  after closing so they land in that window. `detent-kde` ignores the overlay's activation,
  so profiles don't switch.
- **Position — always around the cursor:** on open the plugin asks `kde.cursor` (a KWin
  script reads `workspace.cursorPos` and the output under it) and waits up to 200 ms. The
  overlay opens on that output (GPUI display matched by output name) centred on that point.
  Without a reply (no `detent-kde`, not KWin) it opens without a position and takes the
  compositor's pointer `enter` / first motion instead. Until a position is known **nothing is
  drawn**, so the ring never appears anywhere else. Near an edge the ring is shifted just
  enough to stay fully visible.
- **Hit test** (`geometry::hit`): a bubble is hovered when the cursor is within its radius
  (+3 px); the centre disc likewise; everything else is "outside". Drawing and hit testing use
  the same `bubble_center`, so the highlighted bubble is the one under the cursor.
- **Geometry:** `radius` = cursor → bubble centre. Bubble = 0.57 × radius, centre disc =
  0.34 × radius (the Actions Ring's proportions). small/medium/large = 68/84/104 px.
- **Theme:** `theme = "system"` (default) picks the light or dark palette from the desktop's
  preference, read when the ring opens. GPUI gets it from the XDG desktop portal
  (`org.freedesktop.appearance color-scheme`, kept current by its change signal), which Plasma
  sets from the colour scheme (Breeze Dark → `1` = prefer dark, checked 2026-11-24). Light =
  the Actions Ring look; dark = deep violet-grey bubbles (`#2b2833`), light glyphs, a lighter
  violet highlight (`#8f5cff`) for contrast, a faint light hairline (`edge`) so bubbles don't
  sink into dark wallpapers, deeper shadows. `colors = { … }` overrides apply to both.
- **Icons** (`icon.rs`): a theme name is looked up in the current icon theme (KDE's
  `kdeglobals [Icons] Theme`, its `Inherits`, `hicolor`, `pixmaps`); `<name>-symbolic` is
  preferred and drawn as a single-colour glyph (dark at rest, white when highlighted).
  Non-symbolic theme icons and PNG/JPEG files are drawn in colour; `image` photos fill the
  bubble, cropped to a circle (a highlighted photo gets an accent ring). Lookups run on the bus
  thread while parsing settings, never on the UI thread.
- **Latency (measured):** GPU init (~0.7 s) is paid once at plugin start with a 1×1 warm-up
  surface; each opening then costs ~130–150 ms (GPUI creates a GPU surface per window), plus
  the `kde.cursor` round trip. Phase 6: a persistent surface would bring this to one frame.

### Preview

`detent-radial --preview [CONFIG] [--menu NAME] [--app APP] [--at X,Y[,OUTPUT[,W,H]]] [--folder N]
[--highlight N [--pin] [--fan [--fan-highlight J]]] [--seconds S] [--backdrop "#rrggbb"]
[--theme system|light|dark] [--warm-up]`
runs the real ring (same state machine, window and input handling) from a config file
(default `~/.config/detent/config.toml`) without the daemon: no lease, no haptics, and a
selection prints what it would run. `--at` stands in for the `kde.cursor` reply (needed in a
nested `kwin_wayland --virtual`, which has no pointer); `W,H` is the output's logical size. Adjustable items get a stand-in
provider with three outputs (Speaker 42%, Headphones 25%, HDMI 1 80%); `--pin` pins the
highlighted item's dial and `--fan` then opens its output fan. Without `--pin`, `--fan`
selects the highlighted item, which on a fan folder opens its fan (`--highlight 2 --fan`);
`--fan-highlight J` then highlights fan bubble J (either fan). `--warm-up` starts like the
plugin (1×1 warm-up surface first, the ring 2.5 s later) to reproduce problems on its window
path; with `WAYLAND_DEBUG=1` it traces the protocol.

## Settings (`[plugins.radial]`)

| Key | Default | Meaning |
|---|---|---|
| `size` | `"medium"` | `small`, `medium`, `large` |
| `radius` | (from `size`) | cursor → bubble centre in logical px (40–300); overrides `size` |
| `theme` | `"system"` | `system` (follow the desktop's light/dark), `light` (Actions Ring look) or `dark` |
| `colors` | | override colours in both palettes: `bubble, icon, accent, accent_icon, center, center_icon, label_bg, label_text, track` (gauge track), `edge` (hairline; `#00000000` = none), `shadow` as `#rgb`, `#rrggbb`, `#rrggbbaa` |
| `labels` | `"hover"` | `hover`: tooltip next to the highlighted bubble once it has been highlighted (hover or Tab) for `tooltip_ms`; `never`; `always` (all names, no delay) |
| `tooltip_ms` | `500` | hover (or Tab) time before a tooltip shows, for ring bubbles and fan folder items (0–5000) |
| `dial_ms` | `120` | hover time before an adjustable item's dial opens with its pill (0–5000; a click or scroll opens it at once) |
| `fan_hover_ms` | `250` | hover time before a fan folder with `open_on = "hover"` opens, and on another ring bubble before its fan folds (0–5000) |
| `animation_ms` | `160` | opening; closing and leaving a ring are shorter (¾ and ⅝ of it) (0 = all off) |
| `favicons` | `true` | web items without an icon of their own show their site's favicon (see "Favicons") |
| `haptic_ticks` | `true` | haptic pulse on item change (waveform 4 *subtle-collision*) and selection (1 *damp-state-change*), as Options+ does |
| `menus.<name>.items` | | 1–8 items, clockwise from 12 o'clock |
| `menus.<name>.apps.<app>.items` | | ring used instead when the focused app matches `<app>` (exact, or the last part of a reverse-DNS id: `konsole` ↔ `org.kde.konsole`) |

### Items

```toml
{ label = "Copy", icon = "edit-copy", keys = "Ctrl+C", color = "#c43e1c" }
```

Appearance (optional, one of). **Without one, the item gets a default icon** chosen from its
action (`defaults.rs`): keys combos (`Ctrl+C` → `edit-copy`, `Ctrl+V` → `edit-paste`,
`Ctrl+Z` → `edit-undo`, `PlayPause` → `media-playback-start`, `Alt+Left` → `go-previous`, …,
other combos → `input-keyboard`), `kde.*` actions (`kde.overview` → `view-grid`,
`kde.desktop.next` → `go-next`, volume, windows, tiles, …), `exec` / `app` → the program's own
icon from its desktop file (else `system-run`), `open` → the site's favicon (URL, see
"Favicons"; `globe` until it's fetched) / `folder` / `document-open`, macros → their first step's icon, folders → `folder`. A named icon that
can't be found falls back to the default too; the label's initials appear only if the icon
theme has neither.

| Key | Meaning |
|---|---|
| `icon` | icon-theme name (`edit-copy`) or file path (`~/icons/x.svg`, `.png`); SVG files are tinted like glyphs unless `tint = false` |
| `image` | photo/picture file filling the bubble (cropped to a circle) |
| `text` | short plain text (`"M"`, `"42"`); emoji/pictographs don't render in GPUI on Linux yet (verified 2026-11-23), use `icon` or `image` |
| `color` / `accent` | this bubble's fill at rest / when highlighted |
| `favicon = false` | web item: keep `globe` instead of the site's favicon |
| `tint = true` (web item) | draw an SVG favicon as a single-colour glyph in the theme's icon colour, for one-colour logos lost on the bubble (GitHub's dark octocat on the dark theme); PNG/ICO favicons stay in colour |

#### Favicons

An `open = "https://…"` (or `"www.…"`) item with none of `icon` / `image` / `text` shows its
site's favicon in colour (`favicon.rs`); `favicons = false` next to `menus` turns this off for
every item. Detent asks the site itself, never a lookup service, so no third party learns the
menu's sites. The settings show `globe` at once; a background thread fetches the page (10 s
timeout, 512 KiB), takes its `<link rel="icon" | "apple-touch-icon">` best first (SVG, then
the smallest ≥ 64 px, then smaller ones), then `/favicon.ico` (redirected to another host,
usually a sign-in page, the original site's `/favicon.ico` is tried first; pages behind a
login can still end up with the provider's icon, e.g. Google's "G": set `icon` for those),
keeps the first answer that is
really an image (PNG, ICO, SVG, WebP, JPEG, GIF; ≤ 1 MiB) and parses the settings again so the
ring shows it from the next opening. Cache: `$XDG_CACHE_HOME/detent/favicons/<host>-<hash>.<ext>`
(one per URL), fetched again after 30 days (the old one stays meanwhile); a site with no icon
is remembered for 7 days (`.none`). Unreachable sites (the plugin starts at login, often before
the network) are retried after 30 s, 1, 2, 5 and 10 min, then on the next config change or
restart. Delete the cache directory to fetch everything again. A favicon refreshed in place
shows after the plugin restarts (GPUI caches images by path). `--preview` uses the cache only.

Action (exactly one):

| Key | Runs |
|---|---|
| `action = "kde.overview"` (+ any params) | any action in the shared namespace (other plugins too) |
| `action = "device.host", to = 2` (or `"next"`, `"prev"`) | Easy-Switch the mouse to that computer (built-in; cap `device.control`, granted by default) |
| `exec = "spectacle -r"` | shell command (built-in `exec`) |
| `keys = "Ctrl+C"` | key combo (built-in `keys`) |
| `app = "org.kde.konsole"` | launch a desktop app (`gtk-launch`); `label`/`icon` default to the desktop file's `Name`/`Icon` |
| `open = "https://…"` / `"~/Documents"` | URL, file or folder with the default handler (`xdg-open`) |
| `steps = [{ keys = "Ctrl+A" }, { delay_ms = 30 }, { keys = "Ctrl+C" }]` | macro: steps in order (any non-folder action, plus `delay_ms` ≤ 10 s) |
| `items = [...]` | folder of 1–9 items (folders don't nest) |
| `items = [...]`, `layout = "fan"` (+ `fan_size`) | fan folder of 1–8 items, see "Fan folders" |
| `adjust = "kde.volume"` (+ `step`, `fine_step`, `max`, `invert_fine`) | an adjustable value, see [radial-adjust.md](radial-adjust.md) (one per ring) |

## Fan folders

```toml
{ label = "Media", icon = "folder-music", layout = "fan", fan_size = "full", items = [ ... ] }
```

Design: Nexus page `pag_90BLOAlfcFUW` (version 2, approved 2026-12-01 with the two sizes).
Selecting a fan folder opens its items as a **fan**: bubbles on an arc just outside the
ring, centred on the folder's button and growing out of it. The ring stays; its other
glyphs go faint, the button keeps the accent, the centre shows ←. It is the volume's output
fan ([radial-adjust.md](radial-adjust.md), "Switching the output") with a folder's items:
the same state, geometry, motion, haptics and keys (`state/fan.rs`, `view/fan.rs`).

| Key | Default | Meaning |
|---|---|---|
| `layout` | `"ring"` | `ring`: the folder replaces the ring; `fan`: it opens as a fan |
| `fan_size` | `"small"` | `small`: 0.78 × a ring bubble (the output fan's); `full`: the ring's own size |
| `open_on` | `"select"` | `select`: the fan opens when the folder is selected (click, Enter, trigger, hold); `hover`: also when the pointer rests on it for `fan_hover_ms`, see "Hover fans" |

Fan items are ordinary items (`keys`, `exec`, `app`, `open`, `action`, `steps`; `icon`,
`image`, `text`, `color`, `accent`, default icons, favicons). Errors: more than 8 items
("use layout = "ring" for up to 9"), an `adjust` item, a folder inside, `layout` /
`fan_size` on an item that isn't a folder, `fan_size` / `open_on` on a ring folder, unknown values.

Decisions (2026-12-01):

- **At most 8 items**, the output fan's limit. Small: radius 144.5 px at medium size, 18.7°
  per bubble, 131° for 8; full: 150 px, 22.3°, 156°: under half the ring either way.
- **Collisions:** the fan sits 18 px outside the ring (clears the volume dial's ticks), so it
  never touches a ring bubble. Opening it unpins and closes the volume dial, so the dial's
  pill is never under it; only one fan is open at a time.
- **A fan never blocks the ring** (owner's choice, 2026-12-07, for every fan: fan folders
  and the output fan): a click on another ring bubble folds the fan and selects that
  bubble as if no fan were open (it runs, opens its own fan or folder, or pins the volume).
  Before, it only folded the fan and the bubble needed a second click.
- **Screen edges:** a ring holding a fan keeps room for the largest one (bubbles and pill:
  97 px small, 108 px full at medium size) and shifts just enough near an edge, as for the
  volume. The fan always grows straight out of its button (owner's choice over turning the
  arc away from the edge).
- **Labels:** each fan item names itself: the highlighted bubble gets the ring's own
  tooltip on its outer side, after `tooltip_ms` (`labels = "hover"`) or at once
  (`"always"`); `"never"` shows none. The folder's name isn't shown while its fan is open,
  and neither are the ring's labels. (The output fan keeps its one pill at the arc's middle,
  for the full device names; that pill moves out until it clears every bubble.) Changed
  2026-12-01 after trying it: one shared pill made every item's name appear in the same
  place.
- **Haptics:** 1 when the fan opens (a selection), 4 on each fan highlight, 1 on selecting.

| Input while a fan folder is open | Effect |
|---|---|
| hover a fan bubble / wheel / Tab, Shift+Tab | highlight it (tick); the wheel stops at the ends, Tab wraps; the first Tab takes the first item, Shift+Tab the last |
| click it, Enter / Space, release the held trigger on it, press the trigger again | run it and close the ring, like a ring item |
| Esc, right click, the mouse's Back button, the centre ←, the folder's own button | fold the fan; nothing runs; a hold still going ends (releasing it later over the button doesn't reopen the fan) |
| click another ring bubble | fold the fan and select that bubble (it runs, opens, or pins) |
| the trigger again with nothing highlighted, a click outside everything | close the ring |
| hover the ring, middle click | nothing (the ring doesn't react under a fan) |

**Hold:** released on the fan folder, the fan opens and the hold ends (pick by click, like a
ring folder). Resting on it for 250 ms while the trigger is still held springs the fan open
instead and the hold continues: release on a fan bubble to run it; released elsewhere the
fan stays open for a click (owner's choice, 2026-12-01).

### Hover fans (`open_on = "hover"`)

Added 2026-12-07 at the owner's request, for the Media and Clipboard fans. A hover fan
folder also opens without a click or a held trigger:

| Input | Effect |
|---|---|
| the pointer rests on the folder's button for `fan_hover_ms` (default 250 ms) | its fan opens (haptic 1, like a selection); the delay keeps a pointer just passing over from opening it |
| the pointer rests on another ring bubble for `fan_hover_ms` while the fan is open | the fan folds and that bubble is highlighted (so resting on the next hover fan folder opens that one) |
| the pointer crosses another ring bubble on its way to the fan, or comes back to the button | nothing: leaving it within `fan_hover_ms` cancels the fold |
| a fan bubble is highlighted (wheel, Tab) | the fan stays open |
| Tab onto the folder | nothing until Enter (keyboard highlights don't open it) |

Everything else is as for any fan folder: a click opens it at once, its button or Esc
folds it, a held trigger springs it after 250 ms (or `fan_hover_ms` if shorter).

## Capabilities

`lease.buttons` (for the trigger control only), `device.haptics`, `actions.invoke` (items,
and `kde.cursor`), `input.emit` (for `keys`), `events.subscribe` (the `app` context for
per-app rings; without it the top-level rings are used everywhere). No `lease.pointer`: the
cursor is never grabbed.

## Leases (daemon side)

- Control lease (`thumb`), while the trigger is held: the diverted control's press/release →
  `Event::Button{thumb}` instead of its binding. Released when the thumb is released (or a
  selection / folder / close happens first).
- One lease at a time; `max_ms` ≤ `daemon.max_lease_ms` (10 s).

## Failure behaviour

- Plugin crash or disconnect → the daemon revokes the lease → the thumb's binding returns.
  (Nothing else is held.)
- Lease expiry while still holding → the hold ends, the ring stays open for a click. The
  **escape chord** (left + right held 2 s), reload or disconnect → the ring closes.
- No `detent-kde` / not KWin → no cursor reply; after 200 ms the overlay opens and appears at
  the pointer once the compositor reports it (it draws nothing before that).
- No layer-shell (`LayerShellNotSupportedError`) → logged; the lease is released immediately.
- Any other failure to open the overlay → logged, the lease released, and the plugin exits
  (status 1) so the daemon restarts it (2 s backoff). The usual cause is KWin having
  dropped the plugin's Wayland connection for a protocol error (`error in client
  communication (pid N)` in `plasma-kwin_wayland.service`): GPUI keeps running without it,
  and every later window fails with `Adapter … is not compatible with the display surface`
  (Mesa can't query surface formats on a dead connection). `detentctl logs --plugin
  radial` shows both sides.
- **Fractional-scale outputs (fixed 2026-11-25):** opened at 0×0, the overlay on an output
  at e.g. 160% made GPUI apply the scale event that comes before the first `configure` with
  `wp_viewport.set_destination(0, 0)`. That is a protocol error ("invalid destination
  size"), so KWin disconnected the plugin and the ring stopped working on every monitor.
  The overlay now opens at the output's logical size from `kde.cursor` (`width`,
  `height`). Without them (no `detent-kde`) it still opens at 0×0, which is fine on
  integer-scale outputs only.
- Bad settings → logged, the previous settings stay. Missing icon/image files → logged, the
  bubble falls back to the label's initials.

## Motion

Design: Nexus page `pag_OkXg1xaVPSlQ` (option B, "collapse into the centre", approved
2026-11-25); code: `plugins/radial/src/view/motion.rs`. Everything comes out of the centre
and goes back into it. Arriving eases out, leaving eases in and is shorter.

| Transition | What moves | Time (default) |
|---|---|---|
| Open | bubbles grow out of the centre | 160 ms ease-out |
| Close (Esc, right click, outside, ×, trigger again) | bubbles slide in and shrink into the centre; the centre closes last | 120 ms, overlay gone at 160 ms |
| Select | the chosen bubble travels into the centre, which flashes the accent and closes | 120 + 40 ms |
| Folder / back | the old ring collapses (100 ms), the centre dips and swaps × ↔ ←, the new ring grows (160 ms) | 260 ms |
| Fan opens (outputs or a fan folder) | the bubbles grow out of their ring item (from 0.6× size, fading in); labels follow | 160 ms ease-out (`animation_ms`) |
| Fan folded (Esc, ←, its button, …) | the bubbles go back into their ring item | 100 ms ease-in |
| Fan item selected | the chosen fan bubble travels into the centre, which flashes and closes; the rest of the fan folds into its item as the ring collapses | 120 + 40 ms |
| Close with a fan open | the fan folds into its item while the ring collapses | 120 ms |

While closing, the overlay takes no pointer input (empty input region; clicks reach the
window below) and ignores keys. A layer surface can't give up keyboard focus while mapped
(GPUI fixes `KeyboardInteractivity` at creation), so an item whose steps include `keys`
closes at once, as before: its shortcut must reach the app, not the overlay. Opening the
ring again while one is closing replaces it immediately.

## Not done

- Adjustable items: the thumbwheel's direction (which way is "louder") is not yet checked on
  the device (`invert_fine` flips it); dragging the dial isn't supported; the level and the
  output list aren't updated live when they change elsewhere while the ring is open (both
  are read on each opening). The design's smaller animations (tick flash on a detent, the
  dial sweeping to a new output's level, crossfading glyph ↔ number) aren't done; more than
  8 outputs aren't reachable (the design's "More" bubble isn't done).
- Motion: the dial's arc retracting into its bubble when the dial closes (in the motion
  design) isn't done; the dial only shrinks with the ring on close.
- Fan folders: not yet tried on the owner's mouse (the spring-open hold, its 250 ms and the
  haptics are covered by tests and the preview only); a fan folder can't sit inside a ring
  folder (folders don't nest); fans can't nest.
- A theme change while the ring is open applies from the next opening.
- The per-app ring only knows the focused app after the first focus change since the plugin
  started (context is published on change, not replayed).
