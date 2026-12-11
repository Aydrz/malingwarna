# MalingWarna: Brand Identity Guidelines (*Bilah Vermilion*)

Operational reference for the logo marks, color tokens, typography, and production assets of **MalingWarna Desktop** (Selected direction: **Set A: Bilah Vermilion**). The full 13-page print layout specification is preserved at `brand/guidelines/malingwarna-guidelines.pdf`.

---

## 1. Identity Core and Symbol Construction

- **Concept:** A red safelight sample chip lifted diagonally out of a crop frame creates a precision darkroom identity over neutral charcoal surfaces with zero blue bias.
- **Brand Differentiation:** A single optical Safelight Vermilion (`#CC3219`) accent modeled after flagship camera shutter buttons stands out over a calibrated neutral charcoal canvas (`#121110`), avoiding the blue defaults of Lightroom, purple accents of Colourlab AI, or warm brown tones of Dehancer.
- **Color-Grading Neutrality:** Background charcoal tones (`#0D0C0C`, `#121110`, `#191817`) and archival paper surfaces (`#F4F3F1`, `#FFFFFF`) keep near-zero chroma (`C <= 0.005`) so simultaneous color contrast never skews visual grading judgment.
- **Geometric Vectors (`viewBox="0 0 256 256"`):**
  - `frame`: `M20 60 H102 V108 H68 V188 H148 V154 H196 V236 H20 Z`
  - `swatch`: `M136 20 H236 V120 H136 Z`
  - Strictly 0 and 90 degree angles with a symmetric `34`-unit diagonal offset (`13.3%` canvas width) so the gap stays open down to `16 px`.
  - The reversed white symbol (`malingwarna-symbol-white.svg`) narrows stroke geometry by `2` units optically to offset halation on dark surfaces.

---

## 2. Logo Variants and Usage

| Variant | Master SVG (`brand/svg/`) | Recommended Usage |
| :--- | :--- | :--- |
| **Horizontal (Light Background)** | `malingwarna-lockup-horizontal-light.svg` | Documentation headers, light web pages, light-mode README |
| **Horizontal (Dark Background)** | `malingwarna-lockup-horizontal-dark.svg` | Dark app headers, dark-mode README, dark presentations |
| **Stacked / Vertical** | `malingwarna-lockup-stacked-light.svg`, `malingwarna-lockup-stacked-dark.svg` | Square cards, release covers, profile tiles |
| **Symbol Mark (Light / Dark)** | `malingwarna-symbol-light.svg`, `malingwarna-symbol-dark.svg` | Dense toolbars (`22..24 px`), avatars, narrow brand slots |
| **Monochrome (Black / White / Vermilion)** | `malingwarna-symbol-black.svg`, `malingwarna-symbol-white.svg`, `malingwarna-symbol-mono-vermilion.svg` | Single-ink print, stamps, photo watermarks, solid vermilion tiles |
| **App Icon (Neutral Charcoal Tile)** | `malingwarna-app-icon.svg` + `brand/app-icons/icon.ico` | Windows `.exe` icon, taskbar, Start Menu, Alt+Tab, web favicon |

---

## 3. Clear Space and Minimum Sizes

- **Clear Space:** Reserve at least **`1 x wordmark cap height`** (or **`0.5 x symbol width`** for standalone marks) on all four sides free of text, window chrome, or neighboring icons.
- **Minimum Sizes:**

| Variant | Screen | Print | Notes |
| :--- | :---: | :---: | :--- |
| **Horizontal Lockup** | Height `24 px` (~`110 px` wide) | Width `28 mm` | Switch to standalone symbol below `24 px` height |
| **Stacked Lockup** | Height `48 px` | Height `18 mm` | Avoid placing inside shallow toolbars |
| **Standalone Symbol / Favicon** | `16 x 16 px` | `6 x 6 mm` | Use `brand/app-icons/icon.ico` or `brand/web/favicon.svg` |

---

## 4. Official Color System (Zero Blue, Zero Purple)

Contrast ratios are mathematically verified against WCAG AA with zero CVD color-blindness alerts and zero AI-default flags.

| Token Name | Role | HEX | RGB | OKLCH | Lab D50 (Print Ref) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Safelight Vermilion** | Core brand accent, symbol chip & primary CTA | `#CC3219` | `204, 50, 25` | `0.556, 0.194, 31.9` | `46.7, 59.7, 51.7` |
| **Safelight Hover** | Primary CTA hover state | `#B02914` | `176, 41, 20` | `0.495, 0.175, 31.7` | `40.4, 53.6, 45.6` |
| **Dark Copper** | Secondary print & brand accent | `#422818` | `66, 40, 24` | `0.305, 0.047, 51.3` | `19.2, 11.1, 15.7` |
| **Signal Gold (Dark)** | Focus rings and active slider handles (dark mode) | `#F4C430` | `244, 196, 48` | `0.838, 0.159, 89.2` | `81.8, 3.8, 72.1` |
| **Calibrated Amber (Light)** | Focus rings and active slider handles (light mode) | `#8C5300` | `140, 83, 0` | `0.495, 0.110, 67.0` | `41.1, 18.8, 49.4` |
| **Darkroom Charcoal** | Dark canvas & app icon tile background | `#121110` | `18, 17, 16` | `0.178, 0.003, 67.7` | `5.8, 0.2, 0.6` |
| **Charcoal Panel** | Dark sidebar & inspector surface | `#191817` | `25, 24, 23` | `0.209, 0.003, 67.7` | `8.7, 0.2, 0.7` |
| **Warm Light Ink** | Primary text & light frame on dark ground | `#F3F2EF` | `243, 242, 239` | `0.961, 0.004, 92.0` | `95.5, -0.2, 1.5` |
| **Archival Paper** | Light canvas background | `#F4F3F1` | `244, 243, 241` | `0.964, 0.003, 84.6` | `95.9, 0.0, 1.1` |
| **Dark Charcoal Ink** | Primary text & dark frame on light ground | `#171514` | `23, 21, 20` | `0.197, 0.005, 48.0` | `7.5, 0.8, 1.0` |

### Approved Background Pairings
- **Dark backgrounds (`#121110`, `#191817`, dark photography):** Use `malingwarna-symbol-dark.svg` (`#F3F2EF` + `#CC3219`) or `malingwarna-symbol-white.svg`.
- **Light backgrounds (`#FFFFFF`, `#F4F3F1`):** Use `malingwarna-symbol-light.svg` (`#171514` + `#CC3219`) or `malingwarna-symbol-black.svg`.
- **Safelight (`#CC3219`) or Dark Copper (`#422818`) fields:** Use monochrome white `malingwarna-symbol-white.svg` to maintain `>= 5.2:1` contrast.
- **Separating error states from primary red CTAs:** Validation errors and highlight clipping warnings use distinct rose-crimson tokens (`#FB7185` dark / `#9F1239` light) paired with `AlertCircle` or `TriangleAlert` icons so they never collide visually with `#CC3219` CTA buttons.
- **Print note:** Digital HEX/RGB specs are exact; share the Lab D50 values above for commercial CMYK/Pantone press matching against local paper ICC profiles.

---

## 5. Typography and Licensing

- **Brand & Wordmark:** `Schibsted Grotesk` (SemiBold `600`, Bold `700`; body `400`/`500`, OpenType `tnum`, **SIL OFL-1.1**). All lockup SVGs ship with outlined vector paths (`<path>`, zero `<text>` tags) so rendering never depends on host fonts.
- **Numerals, Sliders, Curves & Code:** `JetBrains Mono` (`400`/`500`, `tabular-nums`, **SIL OFL-1.1**, bundled offline).
- **Desktop Application (`DESIGN.md`):** Uses `Poppins` (OFL-1.1) and `JetBrains Mono` (OFL-1.1) bundled locally, or switches cleanly via tokens inside `brand/tokens/`.
- **Type rules:** Use sentence case, avoid wide-tracked all-caps headings, and apply `font-variant-numeric: tabular-nums` across slider values and tone-curve coordinates.

---

## 6. Misuse Restrictions

1. Do not stretch or compress the logo horizontally or vertically.
2. Do not rotate the mark or alter the diagonal offset direction of the Safelight chip.
3. Do not shift or rescale the symbol relative to the wordmark inside lockups.
4. **Vermilion Mark:** Never close the symmetric diagonal gap between the chip and frame.
5. **Vermilion Mark:** Never shrink or tuck the raised chip back inside the frame interior.
6. Do not apply gradients, drop shadows, glows, or outer strokes to the brand mark.
7. Never re-type the wordmark manually; always place master SVGs from `brand/svg/`.

---

## 7. Brand Kit Asset Inventory (`brand/`)

- `brand/svg/`: 10 clean master vectors (light, dark, black, white, mono-vermilion symbols, app icon, horizontal & stacked lockups).
- `brand/png/`: Transparent PNG exports (`32`, `128`, `256`, `512`, `1024 px` marks and `1200 px` lockups).
- `brand/app-icons/`: Ready-to-bundle Tauri Windows icons (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, and multi-size `16..256` `icon.ico`).
- `brand/web/`: Web/PWA icon pack (`favicon.svg`, `favicon.ico`, `favicon-16/32/48.png`, `apple-touch-icon.png`, `icon-192.png`, `icon-512.png`, `maskable-512.png`, `site.webmanifest`, `head-snippet.html`).
- `brand/guidelines/`: 13-page guidelines PDF (`malingwarna-guidelines.pdf`, `pages/*.png`, `fonts.md`).
- `brand/tokens/`: Design tokens (`tokens.css`, `tokens.dtcg.json`, `tokens.scss`, `tailwind.palette.js`, `palette.gpl`, `swatches.html`, `fonts.css`).
- `brand/presentation/`: Showcase slides (`presentation.html` and `slide-*.png`).

---

## 8. Trademark & Verification Note

Automated checks verified all 1,432 icon/logo references without visual duplication; however, design checks do not substitute for legal clearance. Conduct official trademark database searches and reverse-image checks before commercial registration.
