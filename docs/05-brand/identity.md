# MoonLn Visual Identity

| Field | Value |
| --- | --- |
| Status | Proposal (v0.1) — reviewed with the same process as the architecture ADRs |
| Scope | Logo system, palette, typography, usage rules |
| Assets | [`assets/brand/`](../../assets/brand/), gallery at [`assets/brand/gallery.md`](../../assets/brand/gallery.md) |
| Related | [Roadmap](../04-roadmap/development-roadmap.md), [architecture spec §1](../01-architecture/architecture-specification.md) |

This is a **refactor of an existing mark, not a rebrand.** The folded ribbon, the
violet, the M/N monogram and the name are unchanged. What changed is the
construction, the colour system, the wordmark and the variants — the things that
made the supplied artwork fail in production.

## 1. How this was reviewed

The supplied logo is a single raster image: a violet folded ribbon above the
word "MoonLn". It was assessed against the criteria a logo has to meet in
practice — legibility at every size, reproduction in one colour, behaviour on
dark and light backgrounds, and internal consistency of geometry and colour.

Colour values below are approximations read from the raster; the values in §4.1
are the canonical ones going forward.

## 2. Inconsistency register

| ID | Finding | Why it matters | Resolution |
| --- | --- | --- | --- |
| F1 | The word "Moon" is rendered near-white on a white background and is effectively invisible; only "Ln" reads. | The lockup reads as a product called "Ln". Measured contrast is ~1:1. | Wordmark is a single ink colour (`#160A26`, 19.0:1 on white). |
| F2 | The wordmark is split into two colours — "Moon" white, "Ln" violet — with no stated rule. | It reads as a selection highlight or an export mistake, and invites the question "which half is the name?". | One colour for the whole wordmark. Emphasis is carried by the mark, not by splitting the name. |
| F3 | The fold shading uses a desaturated navy/indigo that belongs to a different hue family than the violet body. | A second hue cannot be extended into UI, syntax highlighting, or the frameworks' identities; it exists only inside one asset. | Both tones are violet: `#7B2CF5` (light) and `#4A16A8` (fold). One hue, two values. |
| F4 | Three different end treatments: a horizontal flat cut at the lower left, a sharp point at the upper right, and a rounded turn at the valley. | Nothing tells the eye which is the rule; the silhouette looks accidental. | Two rules only: **ends are chisel-cut** perpendicular to the stroke, **folds are turned** with a small softened corner. |
| F5 | The two fold wedges differ in size and edge hardness — one large and straight-edged, one small. | The shading reads as a rendering artifact rather than as the back face of a ribbon. | One fold panel, one crease rule, clipped exactly to the outline. |
| F6 | The mark is roughly 3:1, very wide. | It collapses in square app icons, avatars, and 16 px favicons — the places a runtime logo is most often seen. | Re-proportioned to ~1.34:1 so it holds in a square box. |
| F7 | The wordmark's strokes are much heavier than the mark's ribbon band. | The two elements compete; the text looks pasted on rather than drawn from the same system. | Band and stem weights are set from one ratio (band ≈ 19% of mark height, stem = 15% of cap height). |
| F8 | The wordmark's left edge does not align with the mark's left edge, and there is no shared optical axis. | The lockup has no anchor; it looks assembled rather than composed. | Fixed lockup geometry: optical centring on the cap-height axis, fixed gap of 0.54 × mark width. |
| F9 | Letter spacing inside "Ln" is tighter than the gap between mark and wordmark. | Inconsistent rhythm; "Ln" reads as one unit and "Moon" as another. | Even optical spacing (19 units at 100 cap height) across all pairs. |
| F10 | Raster only. No vector master, no monochrome version, no dark-background version, no clear-space or minimum-size rule. | Every future use would be a fresh redraw, and each redraw drifts. | SVG masters for all variants, with written rules (§4.2–§4.3). |
| F11 | The image carries no accessible name. | Screen readers announce a file name, or nothing. | Every asset has `role="img"` and a `<title>`; alt text is required at the usage site. |

Two things in the original are *not* inconsistencies, and were kept: the fold
shading always falls on the inside of a turn (that is correct ribbon
behaviour), and the mark genuinely reads as both M and N. The second is a
feature — the name is Moon**Ln**.

## 3. What the system is

A single folded ribbon, drawn as a constant-width band on a strict grid, with a
monoline wordmark built from the same geometry: constant weight, mitred corners,
chisel ends.

```
mark          a band of width w turning twice: up, down, up
fold          the panel between the two turns, one value darker
terminators   perpendicular chisel cuts at both open ends
corners       mitred, with a slight softening at the two outer tips
wordmark      monoline, cap height 100, stem 15, x-height 68
```

Construction rules, in numbers, for anyone who has to redraw it:

| Parameter | Value |
| --- | --- |
| Band width | 48 units on a 252.5-unit-tall mark |
| Mark box | 338.5 × 252.5 (ratio 1.34:1) |
| Turns | 2 (apex, valley), ~60° each |
| Fold crease | 14% along the descending stroke, perpendicular to it |
| Corner softening | quadratic, 18 units back from each mitre tip |
| Wordmark stem | 15 units at 100 cap height |
| Wordmark x-height | 68 units |
| Lockup gap | 0.54 × mark width |
| Mark height in lockup | 1.67 × cap height |

## 4. Usage

### 4.1 Palette

| Token | Hex | Contrast | Use |
| --- | --- | --- | --- |
| Luna Violet | `#7B2CF5` | 5.96:1 on white | Mark body, primary accent |
| Fold | `#4A16A8` | 10.6:1 on white | The ribbon's back face only |
| Ink | `#160A26` | 19.0:1 on white | Wordmark, body text on light |
| Night | `#0E0718` | — | Dark backgrounds |
| Mist | `#F5F2FF` | 17.9:1 on Night | Wordmark and text on dark |
| Light Violet | `#9B6BFF` | 5.59:1 on Night | Mark body on dark backgrounds |

Violet is an accent, not a text colour for long-form content; use Ink for prose
and reserve the violet family for the mark, links, and emphasis.

### 4.2 Variants

| File | Use |
| --- | --- |
| `moonln-logo.svg` | Primary lockup on light backgrounds |
| `moonln-logo-dark.svg` | Primary lockup on Night or photographic dark backgrounds |
| `moonln-logo-mono.svg` | One-colour reproduction (engraving, embossing, single-colour print). Inherits `currentColor`. |
| `moonln-mark.svg` | Mark alone, full colour, where the name is already present |
| `moonln-mark-mono.svg` | Mark alone, one colour, inherits `currentColor` |
| `moonln-wordmark.svg` | Wordmark alone, inherits `currentColor` |
| `favicon.svg` | Single-colour mark, padded for 32×32: browser tabs, app icons |

The mono variants drop the fold deliberately. A one-colour reproduction cannot
show two values, so the silhouette has to carry the identity — which is exactly
the test the original failed at small sizes.

### 4.3 Clear space and minimum size

* Clear space: keep at least the width of the mark's band (0.14 × mark height)
  free on all four sides. Nothing — text, rules, image edges — enters that area.
* Minimum sizes: lockup 110 px wide (28 mm print); mark alone 24 px (6 mm).
  Below 24 px use `favicon.svg`, which drops the fold so a single silhouette
  survives the rasteriser.
* Do not place the lockup over a busy image without a solid or scrim backing.

### 4.4 Misuse

| Don't | Why |
| --- | --- |
| Recolour the mark outside the palette | Breaks the system the palette exists to protect. |
| Split the wordmark into two colours | That was finding F2; it makes the name unreadable as a name. |
| Re-typeset the wordmark in another font | The wordmark is drawn, not typeset; substituting a font breaks the weight relationship with the mark. |
| Rotate, skew, or add a shadow, bevel or gradient | The mark is flat by design; depth is expressed only by the fold. |
| Re-space or re-scale the lockup | Use the supplied SVG; the gap and alignment are part of the mark. |
| Put the full-colour mark on a mid-tone background | Contrast drops below 3:1; use the dark or mono variant instead. |

## 5. Accessibility

* Every SVG carries `role="img"` and a `<title>`.
* At usage sites, supply alt text: `alt="MoonLn"`. If the logo sits next to the
  product name in text, use `alt=""` and let the text carry the meaning.
* Do not encode meaning in colour alone: the fold is decorative, not semantic.
* The wordmark is drawn geometry, not live text, so it cannot be restyled or
  read as text by assistive technology — the alt text is the accessible name.

## 6. File inventory

```
assets/brand/
├── moonln-logo.svg          primary lockup
├── moonln-logo-dark.svg     lockup for dark backgrounds
├── moonln-logo-mono.svg     one-colour lockup (currentColor)
├── moonln-mark.svg          mark, full colour
├── moonln-mark-mono.svg     mark, one colour (currentColor)
├── moonln-wordmark.svg      wordmark only (currentColor)
├── favicon.svg              32×32 mark
└── gallery.md               every variant rendered, for visual review
```

All files are hand-authored SVG with no external references, no embedded fonts
and no raster data, so they render identically in browsers, on GitHub, in print
pipelines and in design tools.

## 7. Open questions

| Question | Impact | Owner |
| --- | --- | --- |
| Trademark registration and the naming policy for derivatives (`O-12`). | Whether "MoonLn" and "Luna Script" can be protected and how community derivatives must be named. | Luna Productions |
| Whether each framework (Moon Tool, Moon PlayGame, .NetMoon, MoonApp) gets a lockup variant that pairs its name with this mark. | Determines whether the system needs a second-level lockup grid. | Luna Productions |
| Whether a rounded-corner app-icon version (mask-friendly, with padding) is needed for store listings. | Adds one asset and one rule. | Luna Productions |

These are product decisions, not design gaps. Until they are answered, the
primary lockup above is the only approved signature.
