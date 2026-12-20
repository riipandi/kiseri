# Kiseri brand assets

Source files for the Kiseri mark. The docsite serves copies of the SVGs from `docsite/docs/public/`; keep the two in step when you change one.

## The mark

A "K" drawn as a query tree: a vertical stem and two arms that branch from a junction, with a node at every end and at the junction. The stem is the root path, the arms are the branches a query splits into. It uses one stroke width (3 units on a 32 by 32 grid) and five round nodes, so it stays readable at 16 px.

| File | Use |
| --- | --- |
| `logo.svg` | Mark alone, for light backgrounds |
| `logo-dark.svg` | Mark alone, for dark backgrounds |
| `logo-wordmark.svg` | Mark and "kiseri", for light backgrounds |
| `logo-wordmark-dark.svg` | Mark and "kiseri", for dark backgrounds |
| `logo-wordmark-any.svg` | Mark and "kiseri" in Teal 600, readable on light and dark backgrounds; for places that cannot switch by theme, such as the repository README (GitHub picks a `<picture>` source by the system theme, not the GitHub theme) |
| `favicon.svg` | Mark on a dark rounded tile, for browser tabs |
| `icon.svg` | Mark on a dark square tile, the source of the app icons (`apple-touch-icon.png`, `icon-192.png`, `icon-512.png`) |

The wordmark text is outlined from Geom (SemiBold), so it renders without the font. `favicon.ico` (16, 32, and 48 px) and the PNG icons are rendered from `favicon.svg` and `icon.svg`.

## Colors

| Name | Value | Use |
| --- | --- | --- |
| Teal 400 | `#2dd4bf` | Mark and links on dark backgrounds |
| Teal 500 | `#14b8a6` | The brand color; accents and the mark. Not for text on white (2.5:1) |
| Teal 600 | `#0d9488` | Mark on light backgrounds (3.7:1 on white) |
| Teal 700 | `#0f766e` | Text and links on light backgrounds (5.5:1 on white); the button and active-row fill in light mode, with white text (`--k-accent`, `--k-on-accent`) |
| Teal 800 | `#115e59` | Hover and press fill of buttons and the active row in light mode (`--k-accent-hover`, 7.5:1 with white text) |
| Ink | `#0b0f14` | Dark background, wordmark on light backgrounds |
| Paper | `#f1f5f9` | Wordmark on dark backgrounds |
| Sun | `#ffd84d` | Highlight marker, current nav link, and code-block title strip in light mode (`--k-sun`, `--k-hl`) |

### Docsite dark mode

The docsite's dark theme softens the palette: no pure black or white, a muted frame lighter than the background, and a dark tinted shadow. The same tokens carry the values.

| Token | Value | Use |
| --- | --- | --- |
| `--k-accent` | `#1f7a70` | Button and active-row fill (4.7:1 with `--k-on-accent`) |
| `--k-accent-hover` | `#19695f` | Hover and press fill (5.8:1) |
| `--k-on-accent` | `#f2f5f8` | Text on every accent fill |
| `--k-sun`, `--k-hl` | `#cdae52`, `#6b5a26` | Current nav link and title strips, and the headline marker (text `#f2f5f8`) |
| `--k-line`, `--k-line-soft` | `#5a6678`, `#303946` | Frames and rules |
| `--k-shadow` | `#0a1719` | Hard offset shadow |
| `--k-focus` | `#e3c46a` | Focus ring (ink `#11151c` in light mode) |

## Clear space and size

- Keep free space around the mark equal to the width of one node (about 7 units, a fifth of the mark's height) on every side.
- Smallest sizes: 16 px for the mark alone, 80 px wide for the wordmark.

## Do

- Use the light file on light backgrounds and the dark file on dark backgrounds.
- Scale the mark in proportion.
- Use the tile versions where a square or rounded icon is expected.

## Do not

- Recolor the mark outside the palette above, add gradients, shadows, or outlines.
- Stretch, rotate, or crop it.
- Change the stroke width or the node sizes, or redraw the wordmark in another typeface.
- Place the teal 500 mark on white, or any mark on a background with less than 3:1 contrast.
