# TreeFrame, Takumi and Satori, feature by feature

<!-- Written by `tsr compare` from results.json. Do not edit. -->

177 features, each a small tree drawn by every library and held to Chrome's picture of the same tree. Drawn 2026-12-30 with TreeFrame 0.1.0, Takumi 2.25.1, Satori 0.67.2 (its SVG drawn by resvg-js 2.6.2) and Google Chrome 159.0.8154.112.

To reproduce it, run `tsr compare`: it needs Node and Chrome or Chromium. The pictures are then in `target/compare/index.html`, side by side. [cases.mjs](cases.mjs) has the trees.

| | What it means |
| --- | --- |
| ✅ matches | At most 0.3% of the pixels are not as in Chrome |
| ⚠️ differs | Drawn, but not as in Chrome; the number is the percentage of pixels that are not |
| ❌ ignored | The picture is the same with and without the feature, and no error was given; the library may have printed a warning |
| ⛔ error | Refused with an error |

A difference is not always a mistake: a library may have chosen another default. The cases are a selection of common CSS, HTML and SVG, not all of it, and each tries a feature in one way only.

## Totals

| | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| ✅ matches | 108 | 170 | 152 |
| ⚠️ differs | 5 | 3 | 14 |
| ❌ ignored | 0 | 4 | 10 |
| ⛔ error | 64 | 0 | 1 |

Matches, by group:

| | Features | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| Layout | 53 | 33 | 50 | 50 |
| Tables and lists | 14 | 12 | 14 | 5 |
| Text | 42 | 33 | 40 | 32 |
| Colour and backgrounds | 16 | 6 | 16 | 16 |
| Borders and effects | 28 | 15 | 27 | 27 |
| Transforms | 8 | 3 | 7 | 7 |
| Images and SVG | 12 | 5 | 12 | 11 |
| Ways to write styles | 4 | 1 | 4 | 4 |

56 of TreeFrame's 64 errors say what to write instead.

## Files

What each library writes by itself, by the first bytes of the file.

| Format | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| PNG | ✅ yes | ✅ yes | ❌ no |
| JPEG | ✅ yes | ✅ yes | ❌ no |
| WebP | ✅ yes | ✅ yes | ❌ no |
| AVIF | ✅ yes | ❌ no | ❌ no |
| ICO | ❌ no | ✅ yes | ❌ no |
| SVG | ✅ yes | ✅ yes | ✅ yes |
| Animated PNG | ❌ no | ✅ yes | ❌ no |
| Animated GIF | ❌ no | ✅ yes | ❌ no |
| Animated WebP | ❌ no | ✅ yes | ❌ no |

## Mistakes

Whether a mistake in a tree is an error, or a picture comes out all the same.

| Mistake | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| A property that does not exist (`backgroundColour`) | ✅ error | ❌ a picture | ❌ a picture |
| A value that does not exist (`display: flexx`) | ✅ error | ❌ a picture | ✅ error |
| A length with an unknown unit (`width: 80pxx`) | ✅ error | ❌ a picture | ❌ a picture |
| A colour that is not one (`#12345g`) | ✅ error | ❌ a picture | ❌ a picture |
| An image that was never given | ✅ error | ❌ a picture | ✅ error |
| An element that does not exist (`<dvi>`) | ✅ error | ❌ a picture | ❌ a picture |

## Layout

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| display: block, margins collapse | ✅ matches | ✅ matches | ✅ matches |
| display: inline-block | ✅ matches | ✅ matches | ✅ matches |
| display: none | ✅ matches | ✅ matches | ✅ matches |
| display: contents | ⛔ error | ✅ matches | ✅ matches |
| display: flow-root | ⛔ error | ✅ matches | ✅ matches |
| visibility: hidden | ⛔ error | ✅ matches | ✅ matches |
| flex-direction: column | ✅ matches | ✅ matches | ✅ matches |
| flex-direction: row-reverse | ✅ matches | ✅ matches | ✅ matches |
| flex-wrap: wrap | ✅ matches | ✅ matches | ✅ matches |
| flex-wrap: wrap-reverse | ✅ matches | ✅ matches | ✅ matches |
| flex grow / shrink / basis | ✅ matches | ✅ matches | ✅ matches |
| justify-content: space-between | ✅ matches | ✅ matches | ✅ matches |
| justify-content: space-evenly | ✅ matches | ✅ matches | ✅ matches |
| align-items: center | ✅ matches | ✅ matches | ✅ matches |
| align-items: baseline | ✅ matches | ✅ matches | ✅ matches |
| align-self | ✅ matches | ✅ matches | ✅ matches |
| align-content | ✅ matches | ✅ matches | ✅ matches |
| gap | ✅ matches | ✅ matches | ✅ matches |
| order | ⛔ error | ✅ matches | ✅ matches |
| grid: fr and px tracks | ✅ matches | ✅ matches | ✅ matches |
| grid: repeat(3, 1fr) | ✅ matches | ✅ matches | ✅ matches |
| grid: repeat(auto-fit, minmax()) | ⛔ error | ✅ matches | ✅ matches |
| grid: minmax() | ✅ matches | ✅ matches | ✅ matches |
| grid: spans | ✅ matches | ✅ matches | ✅ matches |
| grid: named areas | ⛔ error | ✅ matches | ✅ matches |
| grid: auto rows / columns | ⛔ error | ✅ matches | ✅ matches |
| grid: auto-flow column | ⛔ error | ✅ matches | ✅ matches |
| grid: auto-flow dense | ⛔ error | ✅ matches | ✅ matches |
| grid: subgrid | ⛔ error | ✅ matches | ⛔ error |
| justify-items / justify-self | ⛔ error | ✅ matches | ✅ matches |
| position: relative | ✅ matches | ✅ matches | ✅ matches |
| position: absolute | ✅ matches | ✅ matches | ✅ matches |
| position: fixed | ✅ matches | ✅ matches | ✅ matches |
| z-index | ✅ matches | ✅ matches | ✅ matches |
| inset | ✅ matches | ✅ matches | ✅ matches |
| min / max width and height | ✅ matches | ✅ matches | ✅ matches |
| percent sizes | ✅ matches | ✅ matches | ✅ matches |
| aspect-ratio | ⛔ error | ✅ matches | ✅ matches |
| width: fit-content | ✅ matches | ✅ matches | ✅ matches |
| width: min-content | ✅ matches | ✅ matches | ✅ matches |
| default box-sizing | ✅ matches | ⚠️ differs (14.46%) | ✅ matches |
| box-sizing: border-box | ✅ matches | ✅ matches | ✅ matches |
| box-sizing: content-box | ✅ matches | ✅ matches | ✅ matches |
| calc() | ⛔ error | ✅ matches | ✅ matches |
| min() / max() / clamp() | ⛔ error | ✅ matches | ✅ matches |
| var() | ⛔ error | ✅ matches | ✅ matches |
| em and rem units | ✅ matches | ✅ matches | ✅ matches |
| vw and vh units | ✅ matches | ✅ matches | ✅ matches |
| float | ⛔ error | ✅ matches | ✅ matches |
| columns | ⛔ error | ❌ ignored | ❌ ignored |
| writing-mode: vertical-rl | ⛔ error | ❌ ignored | ⚠️ differs (0.84%) |
| margin-inline / padding-block | ⛔ error | ✅ matches | ✅ matches |
| inset-inline | ⛔ error | ✅ matches | ✅ matches |

## Tables and lists

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| table | ✅ matches | ✅ matches | ⚠️ differs (19.49%) |
| border-collapse | ✅ matches | ✅ matches | ❌ ignored |
| border-spacing | ✅ matches | ✅ matches | ❌ ignored |
| colspan and rowspan | ✅ matches | ✅ matches | ❌ ignored |
| caption | ✅ matches | ✅ matches | ⚠️ differs (15.78%) |
| table-layout: fixed | ✅ matches | ✅ matches | ❌ ignored |
| cells are centred by default | ✅ matches | ✅ matches | ⚠️ differs (57.47%) |
| height on a cell | ⚠️ differs (1.89%) | ✅ matches | ❌ ignored |
| vertical-align in cells | ✅ matches | ✅ matches | ❌ ignored |
| ul: disc markers | ✅ matches | ✅ matches | ✅ matches |
| ol: numbers | ✅ matches | ✅ matches | ✅ matches |
| list-style-type: lower-roman | ✅ matches | ✅ matches | ✅ matches |
| list-style-type: square | ✅ matches | ✅ matches | ✅ matches |
| list-style-position: inside | ⛔ error | ✅ matches | ✅ matches |

## Text

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| wrapping paragraph | ✅ matches | ✅ matches | ✅ matches |
| font-weight: 700 | ✅ matches | ✅ matches | ✅ matches |
| letter-spacing | ✅ matches | ✅ matches | ✅ matches |
| word-spacing | ✅ matches | ✅ matches | ✅ matches |
| line-height | ✅ matches | ✅ matches | ✅ matches |
| text-align: center | ✅ matches | ✅ matches | ✅ matches |
| text-align: right | ✅ matches | ✅ matches | ✅ matches |
| text-align: justify | ✅ matches | ✅ matches | ✅ matches |
| text-align-last | ✅ matches | ✅ matches | ❌ ignored |
| text-indent | ⛔ error | ✅ matches | ✅ matches |
| text-transform: uppercase | ✅ matches | ✅ matches | ✅ matches |
| text-transform: capitalize | ✅ matches | ✅ matches | ✅ matches |
| text-decoration: underline | ⚠️ differs (0.96%) | ✅ matches | ⚠️ differs (0.44%) |
| decoration colour, style, thickness | ⚠️ differs (1.32%) | ✅ matches | ⚠️ differs (2.03%) |
| text-underline-offset | ⛔ error | ✅ matches | ✅ matches |
| text-shadow | ✅ matches | ✅ matches | ⚠️ differs (0.39%) |
| text-shadow, blurred | ✅ matches | ✅ matches | ⚠️ differs (0.32%) |
| text-overflow: ellipsis | ✅ matches | ✅ matches | ✅ matches |
| line-clamp | ✅ matches | ✅ matches | ✅ matches |
| white-space: nowrap | ✅ matches | ✅ matches | ✅ matches |
| white-space: pre-wrap | ✅ matches | ✅ matches | ✅ matches |
| white-space: pre-line | ✅ matches | ✅ matches | ✅ matches |
| word-break: break-all | ✅ matches | ✅ matches | ✅ matches |
| overflow-wrap: anywhere | ✅ matches | ✅ matches | ✅ matches |
| text-wrap: balance | ⛔ error | ✅ matches | ✅ matches |
| hyphens (soft hyphen) | ✅ matches | ✅ matches | ✅ matches |
| font-feature-settings | ⛔ error | ✅ matches | ✅ matches |
| font-variant-numeric | ⛔ error | ✅ matches | ✅ matches |
| -webkit-text-stroke | ⛔ error | ✅ matches | ✅ matches |
| background-clip: text | ⛔ error | ✅ matches | ✅ matches |
| styled inline span | ✅ matches | ✅ matches | ✅ matches |
| inline span with padding, background | ✅ matches | ✅ matches | ✅ matches |
| box-decoration-break: clone | ✅ matches | ✅ matches | ⚠️ differs (1.63%) |
| inline span: font-size and baseline | ✅ matches | ✅ matches | ✅ matches |
| sub / sup | ✅ matches | ✅ matches | ⚠️ differs (0.37%) |
| vertical-align: middle, inline box | ✅ matches | ✅ matches | ✅ matches |
| Arabic shaping, right to left | ✅ matches | ✅ matches | ⚠️ differs (1.3%) |
| Hebrew and Latin mixed | ✅ matches | ✅ matches | ✅ matches |
| Devanagari clusters | ✅ matches | ✅ matches | ✅ matches |
| Thai line breaking | ✅ matches | ⚠️ differs (3.11%) | ⚠️ differs (3.47%) |
| colour emoji (COLR font) | ✅ matches | ❌ ignored | ❌ ignored |
| direction: rtl, layout | ✅ matches | ✅ matches | ✅ matches |

## Colour and backgrounds

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| hex, rgb(), hsl() colours | ✅ matches | ✅ matches | ✅ matches |
| oklch() | ✅ matches | ✅ matches | ✅ matches |
| color-mix() | ⛔ error | ✅ matches | ✅ matches |
| currentColor | ✅ matches | ✅ matches | ✅ matches |
| linear-gradient | ✅ matches | ✅ matches | ✅ matches |
| linear-gradient in oklch | ⛔ error | ✅ matches | ✅ matches |
| radial-gradient | ✅ matches | ✅ matches | ✅ matches |
| conic-gradient | ⛔ error | ✅ matches | ✅ matches |
| repeating-linear-gradient | ⛔ error | ✅ matches | ✅ matches |
| repeating-radial-gradient | ⛔ error | ✅ matches | ✅ matches |
| several backgrounds | ⛔ error | ✅ matches | ✅ matches |
| background-image: url() | ⛔ error | ✅ matches | ✅ matches |
| background-size, position, repeat | ⛔ error | ✅ matches | ✅ matches |
| background-clip / origin | ⛔ error | ✅ matches | ✅ matches |
| background-blend-mode | ✅ matches | ✅ matches | ✅ matches |
| light-dark() | ⛔ error | ✅ matches | ✅ matches |

## Borders and effects

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| border: solid | ✅ matches | ✅ matches | ✅ matches |
| border: dashed | ⚠️ differs (1.59%) | ✅ matches | ✅ matches |
| border: dotted | ⚠️ differs (2.8%) | ✅ matches | ✅ matches |
| border: double | ✅ matches | ✅ matches | ✅ matches |
| border: inset / groove | ⛔ error | ✅ matches | ✅ matches |
| different colour per side | ✅ matches | ✅ matches | ✅ matches |
| border-radius | ✅ matches | ✅ matches | ✅ matches |
| elliptical corners | ⛔ error | ✅ matches | ✅ matches |
| border-radius with border | ✅ matches | ✅ matches | ✅ matches |
| border-image | ⛔ error | ⚠️ differs (10.94%) | ⚠️ differs (10.94%) |
| outline | ⛔ error | ✅ matches | ✅ matches |
| box-shadow | ✅ matches | ✅ matches | ✅ matches |
| box-shadow: spread, several | ✅ matches | ✅ matches | ✅ matches |
| box-shadow: inset | ✅ matches | ✅ matches | ✅ matches |
| opacity | ✅ matches | ✅ matches | ✅ matches |
| overflow: hidden | ✅ matches | ✅ matches | ✅ matches |
| overflow: hidden with round corners | ✅ matches | ✅ matches | ✅ matches |
| filter: blur() | ⛔ error | ✅ matches | ✅ matches |
| filter: drop-shadow() | ✅ matches | ✅ matches | ✅ matches |
| filter: grayscale(), brightness() | ⛔ error | ✅ matches | ✅ matches |
| backdrop-filter | ⛔ error | ✅ matches | ✅ matches |
| mix-blend-mode | ✅ matches | ✅ matches | ✅ matches |
| mask-image: gradient | ✅ matches | ✅ matches | ✅ matches |
| mask-image: url() | ✅ matches | ✅ matches | ✅ matches |
| mask-composite | ⛔ error | ✅ matches | ✅ matches |
| clip-path: circle() | ⛔ error | ✅ matches | ✅ matches |
| clip-path: polygon() | ⛔ error | ✅ matches | ✅ matches |
| clip-path: inset(round) | ⛔ error | ✅ matches | ✅ matches |

## Transforms

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| rotate | ✅ matches | ✅ matches | ✅ matches |
| scale | ✅ matches | ✅ matches | ✅ matches |
| translate | ✅ matches | ✅ matches | ✅ matches |
| transform: rotate() scale() | ⛔ error | ✅ matches | ✅ matches |
| transform: skewX() | ⛔ error | ✅ matches | ✅ matches |
| transform: matrix() | ⛔ error | ✅ matches | ✅ matches |
| transform-origin | ⛔ error | ✅ matches | ✅ matches |
| 3D: perspective, rotateY() | ⛔ error | ❌ ignored | ⚠️ differs (2.86%) |

## Images and SVG

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| img | ✅ matches | ✅ matches | ✅ matches |
| object-fit: cover | ✅ matches | ✅ matches | ✅ matches |
| object-fit: contain | ✅ matches | ✅ matches | ✅ matches |
| object-position | ⛔ error | ✅ matches | ✅ matches |
| object-fit: none | ⛔ error | ✅ matches | ❌ ignored |
| img with radius and border | ✅ matches | ✅ matches | ✅ matches |
| svg: path, rect, circle | ✅ matches | ✅ matches | ✅ matches |
| svg: strokes and dashes | ⛔ error | ✅ matches | ✅ matches |
| svg: transform on g | ⛔ error | ✅ matches | ✅ matches |
| svg: linearGradient | ⛔ error | ✅ matches | ✅ matches |
| svg: use | ⛔ error | ✅ matches | ✅ matches |
| svg: text | ⛔ error | ✅ matches | ✅ matches |

## Ways to write styles

| Feature | TreeFrame | Takumi | Satori |
| --- | --- | --- | --- |
| a stylesheet with class selectors | ⛔ error | ✅ matches | ✅ matches |
| ::before with content | ⛔ error | ✅ matches | ✅ matches |
| @media (min-width) | ⛔ error | ✅ matches | ✅ matches |
| Tailwind classes | ✅ matches | ✅ matches | ✅ matches |
