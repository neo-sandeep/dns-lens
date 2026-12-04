# 06 — Design Inspirations and Reference Analysis

## Status

**References reviewed and tokens approved on 2026-11-28** (decisions Q3, Q4 in `project-management/DECISIONS.md`). The reference images and per-image analysis are not part of this repository, because the images are third-party material.

## Approved design tokens (canonical)

Direction: "Instrument & Archive". The dark theme takes the character of the dashboard references (near-black, monochrome data, a single red-orange accent, numbered uppercase labels, status = dot + word). The light theme takes the typography posters (warm paper, Swiss hairline grid, spec-sheet fields). Hairlines replace cards; data is the only decoration.

### Type (SIL OFL, bundled locally — never loaded from a CDN)
| Role | Family | Fallback |
|---|---|---|
| Display (titles, metrics) | Saira (variable wght/wdth) | "Segoe UI Variable Display", system-ui, sans-serif |
| Text (UI, help) | Inter (variable) | "Segoe UI Variable Text", system-ui, sans-serif |
| Data (domains, labels, IDs, times) | JetBrains Mono | "Cascadia Mono", Consolas, monospace |

Scale (size/line-height, weight): label 11/16 mono 500 uppercase +0.08em · caption 12/16 · table 13/20 (domains mono) · body 14/22 · subhead 16/24 600 · h2 20/26 display 600 · h1 28/32 display 700 wdth 85 · metric 40/44 display 600 tabular · hero 72/72 display 600 (at most one per page).

### Color
| Token | Dark | Light |
|---|---|---|
| bg | #0E0E0E | #F2F0EB |
| surface | #161616 | #FAF9F6 |
| surface-2 | #1E1E1E | #E9E6DF |
| rule | #2E2E2E | #D3CFC6 |
| text | #EDEDED | #161616 |
| text-2 | #A3A3A3 | #4A4A4A |
| text-3 | #858585 | #6B6B6B |
| accent (text/focus/selection) | #FF5A1F | #B23A0E |
| accent-fill (non-text only) | #FF5A1F | #D9481C |
| ok | #3DD68C | #18794E |
| warn | #F5B544 | #8A5A00 |
| error | #FF6369 | #C4262E |

All text tokens measure ≥ 4.5:1 on bg and surface (WCAG 2.x formula, 2026-11-28). The accent never signals status alone. Status = glyph + uppercase word + semantic color (`● RUNNING`, `◐ DEGRADED`, `■ STOPPED`, `▲ SETUP REQUIRED`, `✕ ERROR`). `ok` is used only for collector-confirmed states.

### Space, shape, motion
Spacing 4 · 8 · 12 · 16 · 24 · 32 · 48 · 64. 12-column grid, 24 px gutter, 32 px page padding (24 px below 1100 px). Radii: 0 for regions/tables, 4 px for controls, 999 for pills. 1 px rules. Focus ring: 2 px accent with a 2 px offset. One shadow token, for dialogs and popovers only. Motion: 120 ms ease-out, disabled under reduced-motion; no pulsing "live" animation.

### Charts
Hand-built SVG, monochrome; the accent marks only the selected/hovered datum; ruler-tick axes; every chart states range and bucket and has a table/text equivalent. Allowed: activity bars, hour × weekday dot matrix, direct-labelled horizontal bars. Not allowed: gauges, rings, maps, globes.

### Correct vs incorrect usage
- Correct: `● RUNNING · last event 4 s ago` in ok color with the word. Incorrect: a green dot alone, or `LIVE` before the first confirmed event.
- Correct: domains in mono, in their logged case. Incorrect: domains in the display face or uppercased.
- Correct: one hero numeral on Overview. Incorrect: a wall of equal metric cards.

## Reference inventory

Reference images are kept outside this repository. Store any new ones locally, for example under:
- `design-inspirations/dashboard/`
- `design-inspirations/typography/`
- `design-inspirations/other/`

Keep original filenames where possible. Do not overwrite originals.

## Analysis template

For each reference, document:

### Reference identity
- File:
- Source/product (if known):
- What the user wants to take from it:

### Observed design properties
- Overall layout:
- Navigation:
- Content hierarchy:
- Typography:
- Font weights and sizes:
- Spacing:
- Color:
- Surface treatment:
- Borders and radii:
- Tables:
- Charts:
- Icons:
- Interaction patterns:
- Density:

### Adopt
List principles suitable for DNS Lens.

### Adapt
List patterns that need modification for a DNS-monitoring desktop app.

### Avoid
List details that should not be copied or would harm usability.

## Consolidated design direction

After all references are reviewed, produce:
- one coherent visual direction;
- typography recommendation and fallback stack;
- color tokens for light and dark themes;
- spacing and sizing scale;
- component styling rules;
- chart rules;
- navigation and layout rules;
- examples of correct and incorrect usage.

## Reference conflict resolution

If dashboard and typography references conflict:
- prioritize legibility and consistency;
- explain the conflict;
- offer a reasoned recommendation;
- ask the user where the choice materially changes the product identity.

## Copyright and originality

Use references as inspiration for design principles. Do not reproduce proprietary screens pixel-for-pixel, copy logos, or reuse protected brand assets. Create an original DNS Lens interface.
