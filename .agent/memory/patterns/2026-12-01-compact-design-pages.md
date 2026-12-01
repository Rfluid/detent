---
title: Keep Nexus design pages small: draw the boards with a script from the real geometry
date: 2026-12-01
source_task: radial fan folders design (Nexus page pag_90BLOAlfcFUW)
tags: [design, nexus, pages, radial]
---

A page's whole source goes through the `createPage` / `writePageVersion` call, so it must
stay small (that page is ~28 KB). What worked for the radial fan-folder boards:

- Static `<section data-artboard …>` boards (ids, status, variants stay visible to the
  canvas), each with an empty `<svg data-scene='{…}'>`, plus one inline `<script>` that draws
  every scene from the ring's real constants (ring 84, bubble 0.57×, fan bubble 0.78×,
  `FAN_GAP` 18, the fan step formula) and the Breeze glyph paths, each defined once.
  Inlining the SVG per board and base64 screenshots made 530 KB: too big to send.
- Breeze `-symbolic` icons: copy each `<path d>` separately; joining paths that start with a
  relative `m` breaks them, and some (audio-volume-high) rely on a transform, so redraw those.
- One SVG filter id per board (`sh1`, `sh2`, …): a shared `id` resolves to the first board's
  filter and fails when that board is hidden.
- Check renders through a temporary `python3 -m http.server` run as a tracked terminal
  command (a backgrounded `&` server dies with its shell) and the Nexus browser, with a copy
  of the page zoomed out (`<body style="zoom:.5">`) and rows hidden to see each board.
- `checkPage` may answer 503 `page_check_not_configured` on a Gateway: report it, don't
  claim the check.
- Ring boards use the ring's shipped palette (`menu/theme.rs`) as CSS variables with a
  comment saying why, not Nexus tokens; the page chrome uses `--nx-*` tokens.
