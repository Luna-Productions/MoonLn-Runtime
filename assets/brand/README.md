# Brand assets

Approved SVG masters for the MoonLn logo. Rules, palette and misuse guidance
live in [docs/05-brand/identity.md](../../docs/05-brand/identity.md).

| File | Description |
| --- | --- |
| `moonln-logo.svg` | Primary lockup, light backgrounds |
| `moonln-logo-dark.svg` | Primary lockup, dark backgrounds |
| `moonln-logo-mono.svg` | One-colour lockup, inherits `currentColor` |
| `moonln-mark.svg` | Mark alone, full colour |
| `moonln-mark-mono.svg` | Mark alone, one colour, inherits `currentColor` |
| `moonln-wordmark.svg` | Wordmark alone, inherits `currentColor` |
| `favicon.svg` | 32×32 mark |
| `gallery.md` | Every variant rendered, for visual review |

Notes for implementers:

* Every file is self-contained SVG: no fonts, no external references, no raster
  data. Scaling is lossless at any size.
* `favicon.svg` is drawn at 32×32 and is the only file intended below 24 px.
* Alt text is required at the usage site (`alt="MoonLn"`), even though each SVG
  carries a `<title>`.

Review them in [gallery.md](gallery.md), or open any `.svg` directly in a
browser — no server is needed, because the files are self-contained.
