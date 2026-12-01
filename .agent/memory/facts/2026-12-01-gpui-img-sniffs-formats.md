---
title: GPUI img decodes by sniffing (ICO included)
date: 2026-12-01
source_task: radial favicons
tags: [gpui, images, radial]
---

`gpui-pre` 0.3.14 `img(path)` reads the file and picks the decoder from its bytes
(`image::guess_format`, `elements/img.rs`), falling back to the SVG renderer; the extension is
ignored. Its `image` dependency enables `ico`, `png`, `jpeg`, `webp`, `gif`, `bmp`, … so
favicons (ICO, PNG, SVG, WebP) can be shown as fetched, without converting. Images are cached
by path for the life of the process: rewriting a file in place shows the old image until
restart.
