# TreeFrame, Takumi and Satori, feature by feature

<!-- Written by `tsr compare` from results.json. Do not edit. -->

186 features, each a small tree drawn by every library. A picture is right when at most 0.3% of its pixels are not as in the picture the CSS specifications ask for. Chrome draws that picture; where Chrome breaks a rule, the specification wins.

Drawn 2026-12-30 with TreeFrame 0.1.0, Takumi 2.25.1, Satori 0.67.2 (its SVG drawn by resvg-js 2.6.2) and Google Chrome 159.0.8154.112.

To reproduce it, run `tsr compare`: it needs Node and Chrome or Chromium. The pictures are then in `target/compare/index.html`, side by side. [cases.mjs](cases.mjs) has the trees.

| | What it means |
| --- | --- |
| ✅ right | As the specifications say |
| ⚠️ differs | Drawn, but otherwise; the number is the percentage of pixels that are not right |
| ❌ ignored | The picture is the same with and without the feature, and no error was given; the library may have printed a warning |
| ❌ refused | An error, and no picture |

A library may have chosen another default, which counts as a difference here. The cases are a selection of common CSS, HTML and SVG, not all of it, and each tries a feature in one way only.

## Scores

|  | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| **Features drawn right** | **120 of 186** | **176 of 186** | **157 of 186** |
| Right, of those it accepts | 98% | 95% | 85% |
| Drawn wrong or left out, with no error | ❌ 2 | ❌ 10 | ❌ 28 |
| Refused with an error | 64 | 0 | 1 |
| Mistakes in a tree it reports | ✅ 6 of 6 | ❌ 0 of 6 | ❌ 2 of 6 |
| File formats it writes | 5 of 9 | 8 of 9 | 1 of 9 |

Right, by group (✅ all, ⚠️ half or more, ❌ fewer):

|  | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| Layout | ⚠️ 33 of 53 | ⚠️ 50 of 53 | ⚠️ 50 of 53 |
| Tables and lists | ⚠️ 14 of 15 | ✅ 15 of 15 | ❌ 5 of 15 |
| Text | ⚠️ 34 of 43 | ⚠️ 41 of 43 | ⚠️ 32 of 43 |
| Colour and backgrounds | ❌ 7 of 17 | ✅ 17 of 17 | ✅ 17 of 17 |
| Borders and effects | ⚠️ 20 of 31 | ⚠️ 30 of 31 | ⚠️ 30 of 31 |
| Transforms | ❌ 3 of 8 | ⚠️ 7 of 8 | ⚠️ 7 of 8 |
| Images and SVG | ❌ 5 of 12 | ✅ 12 of 12 | ⚠️ 11 of 12 |
| Rules Chrome breaks | ✅ 3 of 3 | ❌ 0 of 3 | ❌ 1 of 3 |
| Ways to write styles | ❌ 1 of 4 | ✅ 4 of 4 | ✅ 4 of 4 |

56 of TreeFrame's 64 refusals say what to write instead.

## Where TreeFrame is ahead

Features it draws right and another library does not.

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| default box-sizing | ✅ right | ⚠️ differs (14.46%) | ✅ right |
| table | ✅ right | ✅ right | ⚠️ differs (19.49%) |
| border-collapse | ✅ right | ✅ right | ❌ ignored |
| border-spacing | ✅ right | ✅ right | ❌ ignored |
| colspan and rowspan | ✅ right | ✅ right | ❌ ignored |
| caption | ✅ right | ✅ right | ⚠️ differs (15.78%) |
| table-layout: fixed | ✅ right | ✅ right | ❌ ignored |
| cells are centred by default | ✅ right | ✅ right | ⚠️ differs (57.47%) |
| height on a cell | ✅ right | ✅ right | ❌ ignored |
| vertical-align in cells | ✅ right | ✅ right | ❌ ignored |
| vertical-align: text-top on a cell | ✅ right | ✅ right | ❌ ignored |
| text-align-last | ✅ right | ✅ right | ❌ ignored |
| text-transform: a word across elements | ✅ right | ✅ right | ⚠️ differs (3.91%) |
| text-shadow | ✅ right | ✅ right | ⚠️ differs (0.39%) |
| text-shadow, blurred | ✅ right | ✅ right | ⚠️ differs (0.32%) |
| box-decoration-break: clone | ✅ right | ✅ right | ⚠️ differs (1.63%) |
| sub / sup | ✅ right | ✅ right | ⚠️ differs (0.37%) |
| Arabic shaping, right to left | ✅ right | ✅ right | ⚠️ differs (1.3%) |
| Thai line breaking | ✅ right | ⚠️ differs (3.11%) | ⚠️ differs (3.47%) |
| colour emoji (COLR font) | ✅ right | ❌ ignored | ❌ ignored |
| lowercase: a final sigma in an element of its own | ✅ right | ⚠️ differs (1.42%) | ⚠️ differs (1.42%) |
| capitalize: Dutch “ij” across elements | ✅ right | ⚠️ differs (0.65%) | ✅ right |
| collapsed borders: none on the right | ✅ right | ⚠️ differs (1.03%) | ❌ ignored |

## Where TreeFrame falls short

Features another library draws right and it does not.

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| display: contents | ❌ refused | ✅ right | ✅ right |
| display: flow-root | ❌ refused | ✅ right | ✅ right |
| visibility: hidden | ❌ refused | ✅ right | ✅ right |
| order | ❌ refused | ✅ right | ✅ right |
| grid: repeat(auto-fit, minmax()) | ❌ refused | ✅ right | ✅ right |
| grid: named areas | ❌ refused | ✅ right | ✅ right |
| grid: auto rows / columns | ❌ refused | ✅ right | ✅ right |
| grid: auto-flow column | ❌ refused | ✅ right | ✅ right |
| grid: auto-flow dense | ❌ refused | ✅ right | ✅ right |
| grid: subgrid | ❌ refused | ✅ right | ❌ refused |
| justify-items / justify-self | ❌ refused | ✅ right | ✅ right |
| aspect-ratio | ❌ refused | ✅ right | ✅ right |
| calc() | ❌ refused | ✅ right | ✅ right |
| min() / max() / clamp() | ❌ refused | ✅ right | ✅ right |
| var() | ❌ refused | ✅ right | ✅ right |
| float | ❌ refused | ✅ right | ✅ right |
| margin-inline / padding-block | ❌ refused | ✅ right | ✅ right |
| inset-inline | ❌ refused | ✅ right | ✅ right |
| list-style-position: inside | ❌ refused | ✅ right | ✅ right |
| text-indent | ❌ refused | ✅ right | ✅ right |
| text-decoration: underline | ⚠️ differs (0.96%) | ✅ right | ⚠️ differs (0.44%) |
| decoration colour, style, thickness | ⚠️ differs (1.32%) | ✅ right | ⚠️ differs (2.03%) |
| text-underline-offset | ❌ refused | ✅ right | ✅ right |
| text-wrap: balance | ❌ refused | ✅ right | ✅ right |
| font-feature-settings | ❌ refused | ✅ right | ✅ right |
| font-variant-numeric | ❌ refused | ✅ right | ✅ right |
| -webkit-text-stroke | ❌ refused | ✅ right | ✅ right |
| background-clip: text | ❌ refused | ✅ right | ✅ right |
| color-mix() | ❌ refused | ✅ right | ✅ right |
| linear-gradient in oklch | ❌ refused | ✅ right | ✅ right |
| conic-gradient | ❌ refused | ✅ right | ✅ right |
| repeating-linear-gradient | ❌ refused | ✅ right | ✅ right |
| repeating-radial-gradient | ❌ refused | ✅ right | ✅ right |
| several backgrounds | ❌ refused | ✅ right | ✅ right |
| background-image: url() | ❌ refused | ✅ right | ✅ right |
| background-size, position, repeat | ❌ refused | ✅ right | ✅ right |
| background-clip / origin | ❌ refused | ✅ right | ✅ right |
| light-dark() | ❌ refused | ✅ right | ✅ right |
| border: inset / groove | ❌ refused | ✅ right | ✅ right |
| elliptical corners | ❌ refused | ✅ right | ✅ right |
| outline | ❌ refused | ✅ right | ✅ right |
| filter: blur() | ❌ refused | ✅ right | ✅ right |
| filter: grayscale(), brightness() | ❌ refused | ✅ right | ✅ right |
| backdrop-filter | ❌ refused | ✅ right | ✅ right |
| mask-composite | ❌ refused | ✅ right | ✅ right |
| clip-path: circle() | ❌ refused | ✅ right | ✅ right |
| clip-path: polygon() | ❌ refused | ✅ right | ✅ right |
| clip-path: inset(round) | ❌ refused | ✅ right | ✅ right |
| transform: rotate() scale() | ❌ refused | ✅ right | ✅ right |
| transform: skewX() | ❌ refused | ✅ right | ✅ right |
| transform: matrix() | ❌ refused | ✅ right | ✅ right |
| transform-origin | ❌ refused | ✅ right | ✅ right |
| object-position | ❌ refused | ✅ right | ✅ right |
| object-fit: none | ❌ refused | ✅ right | ❌ ignored |
| svg: strokes and dashes | ❌ refused | ✅ right | ✅ right |
| svg: transform on g | ❌ refused | ✅ right | ✅ right |
| svg: linearGradient | ❌ refused | ✅ right | ✅ right |
| svg: use | ❌ refused | ✅ right | ✅ right |
| svg: text | ❌ refused | ✅ right | ✅ right |
| a stylesheet with class selectors | ❌ refused | ✅ right | ✅ right |
| ::before with content | ❌ refused | ✅ right | ✅ right |
| @media (min-width) | ❌ refused | ✅ right | ✅ right |

## Where Chrome is not as the specification says

| Feature | Chrome | TreeFrame | Takumi | Satori | The rule |
| --- | ---: | ---: | ---: | ---: | ---: |
| lowercase: a final sigma in an element of its own | ⚠️ differs (1.4%) | ✅ right | ⚠️ differs (1.42%) | ⚠️ differs (1.42%) | “inline box boundaries … must be ignored” when text is transformed ([CSS Text 3 §1.5](https://www.w3.org/TR/css-text-3/#text-encoding)) |
| capitalize: Dutch “ij” across elements | ⚠️ differs (0.67%) | ✅ right | ⚠️ differs (0.65%) | ✅ right | “inline box boundaries … must be ignored” when text is transformed ([CSS Text 3 §1.5](https://www.w3.org/TR/css-text-3/#text-encoding)) |
| collapsed borders: none on the right | ⚠️ differs (1.02%) | ✅ right | ⚠️ differs (1.03%) | ❌ ignored | a border is chosen among those that “meet at that edge”; none meets this one ([CSS 2.2 §17.6.2.1](https://www.w3.org/TR/CSS22/tables.html#border-conflict-resolution)) |

## Files

What each library writes by itself, by the first bytes of the file.

| Format | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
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
| --- | ---: | ---: | ---: |
| A property that does not exist (`backgroundColour`) | ✅ an error | ❌ a picture | ❌ a picture |
| A value that does not exist (`display: flexx`) | ✅ an error | ❌ a picture | ✅ an error |
| A length with an unknown unit (`width: 80pxx`) | ✅ an error | ❌ a picture | ❌ a picture |
| A colour that is not one (`#12345g`) | ✅ an error | ❌ a picture | ❌ a picture |
| An image that was never given | ✅ an error | ❌ a picture | ✅ an error |
| An element that does not exist (`<dvi>`) | ✅ an error | ❌ a picture | ❌ a picture |

# Every feature

## Layout

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| display: block, margins collapse | ✅ right | ✅ right | ✅ right |
| display: inline-block | ✅ right | ✅ right | ✅ right |
| display: none | ✅ right | ✅ right | ✅ right |
| display: contents | ❌ refused | ✅ right | ✅ right |
| display: flow-root | ❌ refused | ✅ right | ✅ right |
| visibility: hidden | ❌ refused | ✅ right | ✅ right |
| flex-direction: column | ✅ right | ✅ right | ✅ right |
| flex-direction: row-reverse | ✅ right | ✅ right | ✅ right |
| flex-wrap: wrap | ✅ right | ✅ right | ✅ right |
| flex-wrap: wrap-reverse | ✅ right | ✅ right | ✅ right |
| flex grow / shrink / basis | ✅ right | ✅ right | ✅ right |
| justify-content: space-between | ✅ right | ✅ right | ✅ right |
| justify-content: space-evenly | ✅ right | ✅ right | ✅ right |
| align-items: center | ✅ right | ✅ right | ✅ right |
| align-items: baseline | ✅ right | ✅ right | ✅ right |
| align-self | ✅ right | ✅ right | ✅ right |
| align-content | ✅ right | ✅ right | ✅ right |
| gap | ✅ right | ✅ right | ✅ right |
| order | ❌ refused | ✅ right | ✅ right |
| grid: fr and px tracks | ✅ right | ✅ right | ✅ right |
| grid: repeat(3, 1fr) | ✅ right | ✅ right | ✅ right |
| grid: repeat(auto-fit, minmax()) | ❌ refused | ✅ right | ✅ right |
| grid: minmax() | ✅ right | ✅ right | ✅ right |
| grid: spans | ✅ right | ✅ right | ✅ right |
| grid: named areas | ❌ refused | ✅ right | ✅ right |
| grid: auto rows / columns | ❌ refused | ✅ right | ✅ right |
| grid: auto-flow column | ❌ refused | ✅ right | ✅ right |
| grid: auto-flow dense | ❌ refused | ✅ right | ✅ right |
| grid: subgrid | ❌ refused | ✅ right | ❌ refused |
| justify-items / justify-self | ❌ refused | ✅ right | ✅ right |
| position: relative | ✅ right | ✅ right | ✅ right |
| position: absolute | ✅ right | ✅ right | ✅ right |
| position: fixed | ✅ right | ✅ right | ✅ right |
| z-index | ✅ right | ✅ right | ✅ right |
| inset | ✅ right | ✅ right | ✅ right |
| min / max width and height | ✅ right | ✅ right | ✅ right |
| percent sizes | ✅ right | ✅ right | ✅ right |
| aspect-ratio | ❌ refused | ✅ right | ✅ right |
| width: fit-content | ✅ right | ✅ right | ✅ right |
| width: min-content | ✅ right | ✅ right | ✅ right |
| default box-sizing | ✅ right | ⚠️ differs (14.46%) | ✅ right |
| box-sizing: border-box | ✅ right | ✅ right | ✅ right |
| box-sizing: content-box | ✅ right | ✅ right | ✅ right |
| calc() | ❌ refused | ✅ right | ✅ right |
| min() / max() / clamp() | ❌ refused | ✅ right | ✅ right |
| var() | ❌ refused | ✅ right | ✅ right |
| em and rem units | ✅ right | ✅ right | ✅ right |
| vw and vh units | ✅ right | ✅ right | ✅ right |
| float | ❌ refused | ✅ right | ✅ right |
| columns | ❌ refused | ❌ ignored | ❌ ignored |
| writing-mode: vertical-rl | ❌ refused | ❌ ignored | ⚠️ differs (0.84%) |
| margin-inline / padding-block | ❌ refused | ✅ right | ✅ right |
| inset-inline | ❌ refused | ✅ right | ✅ right |

## Tables and lists

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| table | ✅ right | ✅ right | ⚠️ differs (19.49%) |
| border-collapse | ✅ right | ✅ right | ❌ ignored |
| border-spacing | ✅ right | ✅ right | ❌ ignored |
| colspan and rowspan | ✅ right | ✅ right | ❌ ignored |
| caption | ✅ right | ✅ right | ⚠️ differs (15.78%) |
| table-layout: fixed | ✅ right | ✅ right | ❌ ignored |
| cells are centred by default | ✅ right | ✅ right | ⚠️ differs (57.47%) |
| height on a cell | ✅ right | ✅ right | ❌ ignored |
| vertical-align in cells | ✅ right | ✅ right | ❌ ignored |
| vertical-align: text-top on a cell | ✅ right | ✅ right | ❌ ignored |
| ul: disc markers | ✅ right | ✅ right | ✅ right |
| ol: numbers | ✅ right | ✅ right | ✅ right |
| list-style-type: lower-roman | ✅ right | ✅ right | ✅ right |
| list-style-type: square | ✅ right | ✅ right | ✅ right |
| list-style-position: inside | ❌ refused | ✅ right | ✅ right |

## Text

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| wrapping paragraph | ✅ right | ✅ right | ✅ right |
| font-weight: 700 | ✅ right | ✅ right | ✅ right |
| letter-spacing | ✅ right | ✅ right | ✅ right |
| word-spacing | ✅ right | ✅ right | ✅ right |
| line-height | ✅ right | ✅ right | ✅ right |
| text-align: center | ✅ right | ✅ right | ✅ right |
| text-align: right | ✅ right | ✅ right | ✅ right |
| text-align: justify | ✅ right | ✅ right | ✅ right |
| text-align-last | ✅ right | ✅ right | ❌ ignored |
| text-indent | ❌ refused | ✅ right | ✅ right |
| text-transform: uppercase | ✅ right | ✅ right | ✅ right |
| text-transform: capitalize | ✅ right | ✅ right | ✅ right |
| text-transform: a word across elements | ✅ right | ✅ right | ⚠️ differs (3.91%) |
| text-decoration: underline | ⚠️ differs (0.96%) | ✅ right | ⚠️ differs (0.44%) |
| decoration colour, style, thickness | ⚠️ differs (1.32%) | ✅ right | ⚠️ differs (2.03%) |
| text-underline-offset | ❌ refused | ✅ right | ✅ right |
| text-shadow | ✅ right | ✅ right | ⚠️ differs (0.39%) |
| text-shadow, blurred | ✅ right | ✅ right | ⚠️ differs (0.32%) |
| text-overflow: ellipsis | ✅ right | ✅ right | ✅ right |
| line-clamp | ✅ right | ✅ right | ✅ right |
| white-space: nowrap | ✅ right | ✅ right | ✅ right |
| white-space: pre-wrap | ✅ right | ✅ right | ✅ right |
| white-space: pre-line | ✅ right | ✅ right | ✅ right |
| word-break: break-all | ✅ right | ✅ right | ✅ right |
| overflow-wrap: anywhere | ✅ right | ✅ right | ✅ right |
| text-wrap: balance | ❌ refused | ✅ right | ✅ right |
| hyphens (soft hyphen) | ✅ right | ✅ right | ✅ right |
| font-feature-settings | ❌ refused | ✅ right | ✅ right |
| font-variant-numeric | ❌ refused | ✅ right | ✅ right |
| -webkit-text-stroke | ❌ refused | ✅ right | ✅ right |
| background-clip: text | ❌ refused | ✅ right | ✅ right |
| styled inline span | ✅ right | ✅ right | ✅ right |
| inline span with padding, background | ✅ right | ✅ right | ✅ right |
| box-decoration-break: clone | ✅ right | ✅ right | ⚠️ differs (1.63%) |
| inline span: font-size and baseline | ✅ right | ✅ right | ✅ right |
| sub / sup | ✅ right | ✅ right | ⚠️ differs (0.37%) |
| vertical-align: middle, inline box | ✅ right | ✅ right | ✅ right |
| Arabic shaping, right to left | ✅ right | ✅ right | ⚠️ differs (1.3%) |
| Hebrew and Latin mixed | ✅ right | ✅ right | ✅ right |
| Devanagari clusters | ✅ right | ✅ right | ✅ right |
| Thai line breaking | ✅ right | ⚠️ differs (3.11%) | ⚠️ differs (3.47%) |
| colour emoji (COLR font) | ✅ right | ❌ ignored | ❌ ignored |
| direction: rtl, layout | ✅ right | ✅ right | ✅ right |

## Colour and backgrounds

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| hex, rgb(), hsl() colours | ✅ right | ✅ right | ✅ right |
| oklch() | ✅ right | ✅ right | ✅ right |
| color-mix() | ❌ refused | ✅ right | ✅ right |
| currentColor | ✅ right | ✅ right | ✅ right |
| linear-gradient | ✅ right | ✅ right | ✅ right |
| linear-gradient in oklch | ❌ refused | ✅ right | ✅ right |
| radial-gradient | ✅ right | ✅ right | ✅ right |
| conic-gradient | ❌ refused | ✅ right | ✅ right |
| repeating-linear-gradient | ❌ refused | ✅ right | ✅ right |
| repeating-radial-gradient | ❌ refused | ✅ right | ✅ right |
| several backgrounds | ❌ refused | ✅ right | ✅ right |
| background-image: url() | ❌ refused | ✅ right | ✅ right |
| background-size, position, repeat | ❌ refused | ✅ right | ✅ right |
| background-clip / origin | ❌ refused | ✅ right | ✅ right |
| gradient under a see-through border | ✅ right | ✅ right | ✅ right |
| background-blend-mode | ✅ right | ✅ right | ✅ right |
| light-dark() | ❌ refused | ✅ right | ✅ right |

## Borders and effects

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| border: solid | ✅ right | ✅ right | ✅ right |
| border: dashed | ✅ right | ✅ right | ✅ right |
| border: dotted | ✅ right | ✅ right | ✅ right |
| border: dashed, one side | ✅ right | ✅ right | ✅ right |
| border: dashed and dotted sides | ✅ right | ✅ right | ✅ right |
| border: dashed, 1px | ✅ right | ✅ right | ✅ right |
| border: double | ✅ right | ✅ right | ✅ right |
| border: inset / groove | ❌ refused | ✅ right | ✅ right |
| different colour per side | ✅ right | ✅ right | ✅ right |
| border-radius | ✅ right | ✅ right | ✅ right |
| elliptical corners | ❌ refused | ✅ right | ✅ right |
| border-radius with border | ✅ right | ✅ right | ✅ right |
| border-image | ❌ refused | ⚠️ differs (10.94%) | ⚠️ differs (10.94%) |
| outline | ❌ refused | ✅ right | ✅ right |
| box-shadow | ✅ right | ✅ right | ✅ right |
| box-shadow: spread, several | ✅ right | ✅ right | ✅ right |
| box-shadow: inset | ✅ right | ✅ right | ✅ right |
| opacity | ✅ right | ✅ right | ✅ right |
| overflow: hidden | ✅ right | ✅ right | ✅ right |
| overflow: hidden with round corners | ✅ right | ✅ right | ✅ right |
| filter: blur() | ❌ refused | ✅ right | ✅ right |
| filter: drop-shadow() | ✅ right | ✅ right | ✅ right |
| filter: grayscale(), brightness() | ❌ refused | ✅ right | ✅ right |
| backdrop-filter | ❌ refused | ✅ right | ✅ right |
| mix-blend-mode | ✅ right | ✅ right | ✅ right |
| mask-image: gradient | ✅ right | ✅ right | ✅ right |
| mask-image: url() | ✅ right | ✅ right | ✅ right |
| mask-composite | ❌ refused | ✅ right | ✅ right |
| clip-path: circle() | ❌ refused | ✅ right | ✅ right |
| clip-path: polygon() | ❌ refused | ✅ right | ✅ right |
| clip-path: inset(round) | ❌ refused | ✅ right | ✅ right |

## Transforms

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| rotate | ✅ right | ✅ right | ✅ right |
| scale | ✅ right | ✅ right | ✅ right |
| translate | ✅ right | ✅ right | ✅ right |
| transform: rotate() scale() | ❌ refused | ✅ right | ✅ right |
| transform: skewX() | ❌ refused | ✅ right | ✅ right |
| transform: matrix() | ❌ refused | ✅ right | ✅ right |
| transform-origin | ❌ refused | ✅ right | ✅ right |
| 3D: perspective, rotateY() | ❌ refused | ❌ ignored | ⚠️ differs (2.86%) |

## Images and SVG

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| img | ✅ right | ✅ right | ✅ right |
| object-fit: cover | ✅ right | ✅ right | ✅ right |
| object-fit: contain | ✅ right | ✅ right | ✅ right |
| object-position | ❌ refused | ✅ right | ✅ right |
| object-fit: none | ❌ refused | ✅ right | ❌ ignored |
| img with radius and border | ✅ right | ✅ right | ✅ right |
| svg: path, rect, circle | ✅ right | ✅ right | ✅ right |
| svg: strokes and dashes | ❌ refused | ✅ right | ✅ right |
| svg: transform on g | ❌ refused | ✅ right | ✅ right |
| svg: linearGradient | ❌ refused | ✅ right | ✅ right |
| svg: use | ❌ refused | ✅ right | ✅ right |
| svg: text | ❌ refused | ✅ right | ✅ right |

## Rules Chrome breaks

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| lowercase: a final sigma in an element of its own | ✅ right | ⚠️ differs (1.42%) | ⚠️ differs (1.42%) |
| capitalize: Dutch “ij” across elements | ✅ right | ⚠️ differs (0.65%) | ✅ right |
| collapsed borders: none on the right | ✅ right | ⚠️ differs (1.03%) | ❌ ignored |

## Ways to write styles

| Feature | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| a stylesheet with class selectors | ❌ refused | ✅ right | ✅ right |
| ::before with content | ❌ refused | ✅ right | ✅ right |
| @media (min-width) | ❌ refused | ✅ right | ✅ right |
| Tailwind classes | ✅ right | ✅ right | ✅ right |
