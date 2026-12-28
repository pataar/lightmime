# lightmime brand

The mark is a screen with its colours on the wall behind it: the ring repeats
the picture, a little softer, the way the lights mimic it. The wordmark is drawn
as monoline strokes (no font needed) in one plain colour.

## Files

| File | Use |
| --- | --- |
| `../icons/hicolor/scalable/apps/lightmime.svg` | App icon (256 px tile). Desktop file, window icon, avatar. |
| `../icons/hicolor/{16x16,24x24}/apps/lightmime.svg` | The app icon redrawn on a 16 and 24 px grid, so it stays sharp at 16, 24, 32 and 48 px (32 and 48 link to them). |
| `../icons/hicolor/symbolic/apps/lightmime-symbolic.svg` | Monochrome 16 px icon for the tray and symbolic contexts. |
| `lightmime-logo.svg` | Icon + wordmark, for light backgrounds. |
| `lightmime-logo-dark.svg` | Icon + wordmark, for dark backgrounds. |
| `lightmime-wordmark.svg` | Wordmark alone, for light backgrounds. |
| `export.sh` | Renders the app icon (the small drawings at their sizes) to PNGs in a `hicolor` icon theme tree (needs `rsvg-convert`). |

## Colours of the mark

| Name | Hex | Role |
| --- | --- | --- |
| Fire | `#FF4A1C` | Left end |
| Amber | `#FFA94D` | Warm side of the middle |
| Sky | `#7CC6FF` | Cool side of the middle |
| Ice | `#1F63FF` | Right end |

They run left to right, with stops at 0, 44, 56 and 100 %. Keep the step in the
middle short: a longer blend between orange and blue turns grey. The screen has
the colours at full strength; the ring has them at 60 %, the app icon's tile at
72 % over Night.

## Colours of the app and the website

| Name | Hex | Role |
| --- | --- | --- |
| Ember | `#FF7A3D` | Spectrum start, warm accent |
| Orchid | `#F0479B` | Spectrum |
| Violet | `#7C5CFF` | Spectrum, primary accent in UI |
| Glacier | `#22C7E8` | Spectrum end, cool accent |
| Night | `#0C0D18` | Backgrounds, screen bezel |
| Dusk | `#1C1D33` | Raised surfaces |
| Ink | `#14152A` | Text on light backgrounds |
| Paper | `#F4F2FF` | Text on dark backgrounds |

The spectrum always runs Ember → Orchid → Violet → Glacier, left to right
(stops at 0, 35, 68, 100 %).

## Rules

- Write the name in lowercase: lightmime, also at the start of a sentence.
- Keep clear space around the logo of at least the height of the wordmark's x-height.
- Don't recolour the mark, don't make the ring as bright as the screen, and don't put the logo on busy imagery.
- Use the symbolic icon where the desktop wants one colour, like the tray.
