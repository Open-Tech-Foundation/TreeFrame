# TreeFrame, Takumi and Satori, feature by feature

<!-- Written by `tsr compare` from results.json and ../usage/counts.json. Do not edit. -->

200 features, each a small tree drawn by every library; 119 make the scores. A picture is right when at most 0.3% of its pixels are not as in the picture the CSS specifications ask for. Chrome draws that picture; where Chrome breaks a rule, the specification wins.

The features are those that at least 1% of 300 public templates use (100 social cards, 100 invoices, reports, certificates, 100 templates in agent skills), counted by a script, and those of the batches in docs/PLAN.md begun so far, however rare. Whether a template has nothing drawn wrong goes by these features one at a time, not by drawing the template. How its styles are written does not count.

Drawn 2026-12-30 with TreeFrame 0.1.0, Takumi 2.25.1, Satori 0.67.2 (its SVG drawn by resvg-js 2.6.2) and Google Chrome 159.0.8154.112. Templates counted 2026-12-30.

To reproduce it, run `tsr compare`: it needs Node and Chrome or Chromium. The pictures are then in `target/compare/index.html`, side by side. [cases.mjs](cases.mjs) has the trees. `tsr usage` counts the templates again: [sources.json](../usage/sources.json) lists them, one from each repository, and [detectors.mjs](../usage/detectors.mjs) says how each feature is found in one.

| | What it means |
| --- | --- |
| ✅ right | As the specifications say |
| ⚠️ differs | Drawn, but otherwise; the number is the percentage of pixels that are not right |
| ❌ ignored | The picture is the same with and without the feature, and no error was given; the library may have printed a warning |
| ❌ refused | An error, and no picture |

A library may have chosen another default, which counts as a difference here. Each case tries a feature in one way only.

## Scores

|  | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| **Features drawn right** | **95 of 119** | **118 of 119** | **105 of 119** |
| The same, by how many templates use each | 93% | 100% | 94% |
| Templates with nothing it draws wrong or refuses | 48% | 95% | 63% |
| Drawn wrong or left out, with no error | ❌ 2 | ❌ 1 | ❌ 14 |
| Refused with an error | 22 | 0 | 0 |
| Mistakes in a tree it reports | ✅ 6 of 6 | ❌ 0 of 6 | ❌ 2 of 6 |
| File formats it writes | 5 of 9 | 8 of 9 | 1 of 9 |

Right, by group (✅ all, ⚠️ half or more, ❌ fewer):

|  | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: |
| Layout | ⚠️ 27 of 35 | ✅ 35 of 35 | ✅ 35 of 35 |
| Tables and lists | ✅ 10 of 10 | ✅ 10 of 10 | ❌ 2 of 10 |
| Text | ⚠️ 22 of 28 | ⚠️ 27 of 28 | ⚠️ 22 of 28 |
| Colour and backgrounds | ⚠️ 16 of 17 | ✅ 17 of 17 | ✅ 17 of 17 |
| Borders and effects | ⚠️ 16 of 19 | ✅ 19 of 19 | ✅ 19 of 19 |
| Transforms | ❌ 0 of 2 | ✅ 2 of 2 | ✅ 2 of 2 |
| Images and SVG | ⚠️ 4 of 8 | ✅ 8 of 8 | ✅ 8 of 8 |

48 of TreeFrame's 55 refusals, common or rare, say what to write instead.

## Where TreeFrame is ahead

Features it draws right and another library does not.

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| table | 26% | ✅ right | ✅ right | ⚠️ differs (19.49%) |
| cells are centred by default | 25% | ✅ right | ✅ right | ⚠️ differs (57.47%) |
| border-collapse | 23% | ✅ right | ✅ right | ❌ ignored |
| vertical-align in cells | 12% | ✅ right | ✅ right | ❌ ignored |
| colspan and rowspan | 9% | ✅ right | ✅ right | ❌ ignored |
| colour emoji (COLR font) | 4% | ✅ right | ❌ ignored | ❌ ignored |
| border-spacing | 4% | ✅ right | ✅ right | ❌ ignored |
| text-shadow | 2% | ✅ right | ✅ right | ⚠️ differs (0.39%) |
| text-shadow, blurred | 2% | ✅ right | ✅ right | ⚠️ differs (0.32%) |
| table-layout: fixed | 2% | ✅ right | ✅ right | ❌ ignored |
| height on a cell | 2% | ✅ right | ✅ right | ❌ ignored |
| sub / sup | 1% | ✅ right | ✅ right | ⚠️ differs (0.37%) |

## Where TreeFrame falls short

Features another library draws right and it does not.

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| var() | 33% | ❌ refused | ✅ right | ✅ right |
| transform: rotate() scale() | 14% | ❌ refused | ✅ right | ✅ right |
| grid: repeat(auto-fit, minmax()) | 11% | ❌ refused | ✅ right | ✅ right |
| min() / max() / clamp() | 9% | ❌ refused | ✅ right | ✅ right |
| aspect-ratio | 8% | ❌ refused | ✅ right | ✅ right |
| svg: text | 8% | ❌ refused | ✅ right | ✅ right |
| svg: strokes and dashes | 7% | ❌ refused | ✅ right | ✅ right |
| justify-items / justify-self | 6% | ❌ refused | ✅ right | ✅ right |
| font-variant-numeric | 5% | ❌ refused | ✅ right | ✅ right |
| calc() | 5% | ❌ refused | ✅ right | ✅ right |
| text-decoration: underline | 4% | ⚠️ differs (0.96%) | ✅ right | ⚠️ differs (0.44%) |
| text-wrap: balance | 3% | ❌ refused | ✅ right | ✅ right |
| color-mix() | 3% | ❌ refused | ✅ right | ✅ right |
| filter: grayscale(), brightness() | 3% | ❌ refused | ✅ right | ✅ right |
| float | 2% | ❌ refused | ✅ right | ✅ right |
| text-underline-offset | 2% | ❌ refused | ✅ right | ✅ right |
| margin-inline / padding-block | 2% | ❌ refused | ✅ right | ✅ right |
| text-indent | 2% | ❌ refused | ✅ right | ✅ right |
| transform-origin | 2% | ❌ refused | ✅ right | ✅ right |
| svg: linearGradient | 2% | ❌ refused | ✅ right | ✅ right |
| backdrop-filter | 2% | ❌ refused | ✅ right | ✅ right |
| svg: transform on g | 2% | ❌ refused | ✅ right | ✅ right |
| decoration colour, style, thickness | 1% | ⚠️ differs (1.32%) | ✅ right | ⚠️ differs (2.03%) |
| clip-path: polygon() | 1% | ❌ refused | ✅ right | ✅ right |

## How styles are written

| Styles written as | Templates that do | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| a stylesheet with class selectors | 62% | – | ✅ | ✅ |
| ::before with content | 23% | – | ✅ | ✅ |
| @media (min-width) | 22% | – | ✅ | ✅ |
| Tailwind classes | 7% | ✅ | ✅ | ✅ |

This is a choice, not a score. TreeFrame takes `style` objects and Tailwind classes: Tailwind's breakpoints do what `@media` does with a width, and an element of its own what `::before` does.

## Where Chrome is not as the specification says

Not in the scores.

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

## Features that templates use

### Layout

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| percent sizes | 77% | ✅ right | ✅ right | ✅ right |
| min / max width and height | 60% | ✅ right | ✅ right | ✅ right |
| align-items: center | 58% | ✅ right | ✅ right | ✅ right |
| gap | 58% | ✅ right | ✅ right | ✅ right |
| display: block, margins collapse | 56% | ✅ right | ✅ right | ✅ right |
| flex-direction: column | 50% | ✅ right | ✅ right | ✅ right |
| em and rem units | 50% | ✅ right | ✅ right | ✅ right |
| justify-content: space-between | 39% | ✅ right | ✅ right | ✅ right |
| box-sizing: border-box | 38% | ✅ right | ✅ right | ✅ right |
| flex grow / shrink / basis | 34% | ✅ right | ✅ right | ✅ right |
| position: absolute | 34% | ✅ right | ✅ right | ✅ right |
| position: relative | 33% | ✅ right | ✅ right | ✅ right |
| var() | 33% | ❌ refused | ✅ right | ✅ right |
| display: inline-block | 23% | ✅ right | ✅ right | ✅ right |
| flex-wrap: wrap | 18% | ✅ right | ✅ right | ✅ right |
| grid: fr and px tracks | 18% | ✅ right | ✅ right | ✅ right |
| vw and vh units | 13% | ✅ right | ✅ right | ✅ right |
| grid: repeat(3, 1fr) | 12% | ✅ right | ✅ right | ✅ right |
| grid: repeat(auto-fit, minmax()) | 11% | ❌ refused | ✅ right | ✅ right |
| display: none | 10% | ✅ right | ✅ right | ✅ right |
| z-index | 10% | ✅ right | ✅ right | ✅ right |
| inset | 10% | ✅ right | ✅ right | ✅ right |
| min() / max() / clamp() | 9% | ❌ refused | ✅ right | ✅ right |
| aspect-ratio | 8% | ❌ refused | ✅ right | ✅ right |
| grid: minmax() | 7% | ✅ right | ✅ right | ✅ right |
| align-items: baseline | 6% | ✅ right | ✅ right | ✅ right |
| justify-items / justify-self | 6% | ❌ refused | ✅ right | ✅ right |
| grid: spans | 6% | ✅ right | ✅ right | ✅ right |
| calc() | 5% | ❌ refused | ✅ right | ✅ right |
| align-self | 4% | ✅ right | ✅ right | ✅ right |
| position: fixed | 3% | ✅ right | ✅ right | ✅ right |
| float | 2% | ❌ refused | ✅ right | ✅ right |
| margin-inline / padding-block | 2% | ❌ refused | ✅ right | ✅ right |
| align-content | 2% | ✅ right | ✅ right | ✅ right |
| width: fit-content | 1% | ✅ right | ✅ right | ✅ right |

### Tables and lists

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| table | 26% | ✅ right | ✅ right | ⚠️ differs (19.49%) |
| cells are centred by default | 25% | ✅ right | ✅ right | ⚠️ differs (57.47%) |
| border-collapse | 23% | ✅ right | ✅ right | ❌ ignored |
| vertical-align in cells | 12% | ✅ right | ✅ right | ❌ ignored |
| colspan and rowspan | 9% | ✅ right | ✅ right | ❌ ignored |
| ul: disc markers | 8% | ✅ right | ✅ right | ✅ right |
| border-spacing | 4% | ✅ right | ✅ right | ❌ ignored |
| ol: numbers | 3% | ✅ right | ✅ right | ✅ right |
| table-layout: fixed | 2% | ✅ right | ✅ right | ❌ ignored |
| height on a cell | 2% | ✅ right | ✅ right | ❌ ignored |

### Text

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| font-weight: 700 | 76% | ✅ right | ✅ right | ✅ right |
| line-height | 71% | ✅ right | ✅ right | ✅ right |
| letter-spacing | 58% | ✅ right | ✅ right | ✅ right |
| styled inline span | 56% | ✅ right | ✅ right | ✅ right |
| wrapping paragraph | 42% | ✅ right | ✅ right | ✅ right |
| text-align: center | 40% | ✅ right | ✅ right | ✅ right |
| text-transform: uppercase | 33% | ✅ right | ✅ right | ✅ right |
| text-align: right | 20% | ✅ right | ✅ right | ✅ right |
| white-space: nowrap | 20% | ✅ right | ✅ right | ✅ right |
| overflow-wrap: anywhere | 10% | ✅ right | ✅ right | ✅ right |
| text-overflow: ellipsis | 8% | ✅ right | ✅ right | ✅ right |
| font-variant-numeric | 5% | ❌ refused | ✅ right | ✅ right |
| vertical-align: middle, inline box | 5% | ✅ right | ✅ right | ✅ right |
| white-space: pre-wrap | 5% | ✅ right | ✅ right | ✅ right |
| text-decoration: underline | 4% | ⚠️ differs (0.96%) | ✅ right | ⚠️ differs (0.44%) |
| colour emoji (COLR font) | 4% | ✅ right | ❌ ignored | ❌ ignored |
| text-wrap: balance | 3% | ❌ refused | ✅ right | ✅ right |
| word-break: break-all | 3% | ✅ right | ✅ right | ✅ right |
| background-clip: text | 3% | ✅ right | ✅ right | ✅ right |
| text-align: justify | 2% | ✅ right | ✅ right | ✅ right |
| text-underline-offset | 2% | ❌ refused | ✅ right | ✅ right |
| text-shadow | 2% | ✅ right | ✅ right | ⚠️ differs (0.39%) |
| text-shadow, blurred | 2% | ✅ right | ✅ right | ⚠️ differs (0.32%) |
| text-indent | 2% | ❌ refused | ✅ right | ✅ right |
| direction: rtl, layout | 2% | ✅ right | ✅ right | ✅ right |
| word-spacing | 1% | ✅ right | ✅ right | ✅ right |
| decoration colour, style, thickness | 1% | ⚠️ differs (1.32%) | ✅ right | ⚠️ differs (2.03%) |
| sub / sup | 1% | ✅ right | ✅ right | ⚠️ differs (0.37%) |

### Colour and backgrounds

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| hex, rgb(), hsl() colours | 77% | ✅ right | ✅ right | ✅ right |
| linear-gradient | 20% | ✅ right | ✅ right | ✅ right |
| radial-gradient | 12% | ✅ right | ✅ right | ✅ right |
| several backgrounds | 9% | ✅ right | ✅ right | ✅ right |
| background-size, position, repeat | 9% | ✅ right | ✅ right | ✅ right |
| background-image: url() | 3% | ✅ right | ✅ right | ✅ right |
| currentColor | 3% | ✅ right | ✅ right | ✅ right |
| color-mix() | 3% | ❌ refused | ✅ right | ✅ right |
| repeating-linear-gradient | 2% | ✅ right | ✅ right | ✅ right |
| conic-gradient | 0% | ✅ right | ✅ right | ✅ right |
| linear-gradient in oklch | 0% | ✅ right | ✅ right | ✅ right |
| repeating-radial-gradient | 0% | ✅ right | ✅ right | ✅ right |
| background-clip / origin | 0% | ✅ right | ✅ right | ✅ right |
| background-size: cover | 0% | ✅ right | ✅ right | ✅ right |
| background-repeat: space, round | 0% | ✅ right | ✅ right | ✅ right |
| repeating-conic-gradient | 0% | ✅ right | ✅ right | ✅ right |
| -webkit-text-fill-color | 0% | ✅ right | ✅ right | ✅ right |

### Borders and effects

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| border: solid | 68% | ✅ right | ✅ right | ✅ right |
| border-radius | 61% | ✅ right | ✅ right | ✅ right |
| different colour per side | 46% | ✅ right | ✅ right | ✅ right |
| border-radius with border | 43% | ✅ right | ✅ right | ✅ right |
| overflow: hidden | 38% | ✅ right | ✅ right | ✅ right |
| overflow: hidden with round corners | 30% | ✅ right | ✅ right | ✅ right |
| box-shadow | 20% | ✅ right | ✅ right | ✅ right |
| opacity | 16% | ✅ right | ✅ right | ✅ right |
| border: dashed | 8% | ✅ right | ✅ right | ✅ right |
| border: dashed, one side | 5% | ✅ right | ✅ right | ✅ right |
| box-shadow: inset | 5% | ✅ right | ✅ right | ✅ right |
| box-shadow: spread, several | 4% | ✅ right | ✅ right | ✅ right |
| border: dashed, 1px | 4% | ✅ right | ✅ right | ✅ right |
| filter: grayscale(), brightness() | 3% | ❌ refused | ✅ right | ✅ right |
| backdrop-filter | 2% | ❌ refused | ✅ right | ✅ right |
| border: double | 1% | ✅ right | ✅ right | ✅ right |
| mask-image: gradient | 1% | ✅ right | ✅ right | ✅ right |
| filter: drop-shadow() | 1% | ✅ right | ✅ right | ✅ right |
| clip-path: polygon() | 1% | ❌ refused | ✅ right | ✅ right |

### Transforms

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| transform: rotate() scale() | 14% | ❌ refused | ✅ right | ✅ right |
| transform-origin | 2% | ❌ refused | ✅ right | ✅ right |

### Images and SVG

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| img | 27% | ✅ right | ✅ right | ✅ right |
| svg: path, rect, circle | 22% | ✅ right | ✅ right | ✅ right |
| svg: text | 8% | ❌ refused | ✅ right | ✅ right |
| svg: strokes and dashes | 7% | ❌ refused | ✅ right | ✅ right |
| object-fit: cover | 6% | ✅ right | ✅ right | ✅ right |
| object-fit: contain | 4% | ✅ right | ✅ right | ✅ right |
| svg: linearGradient | 2% | ❌ refused | ✅ right | ✅ right |
| svg: transform on g | 2% | ❌ refused | ✅ right | ✅ right |

## Rare features

Used by fewer than 1% of the templates, or not looked for in them, and in no batch begun so far. Not in the scores.

### Layout

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| display: contents | 1% | ❌ refused | ✅ right | ✅ right |
| display: flow-root | 0% | ❌ refused | ✅ right | ✅ right |
| visibility: hidden | 1% | ❌ refused | ✅ right | ✅ right |
| flex-direction: row-reverse | 0% | ✅ right | ✅ right | ✅ right |
| flex-wrap: wrap-reverse | 0% | ✅ right | ✅ right | ✅ right |
| justify-content: space-evenly | 1% | ✅ right | ✅ right | ✅ right |
| order | 0% | ❌ refused | ✅ right | ✅ right |
| grid: named areas | 1% | ❌ refused | ✅ right | ✅ right |
| grid: auto rows / columns | 0% | ❌ refused | ✅ right | ✅ right |
| grid: auto-flow column | 0% | ❌ refused | ✅ right | ✅ right |
| grid: auto-flow dense | 0% | ❌ refused | ✅ right | ✅ right |
| grid: subgrid | 0% | ❌ refused | ✅ right | ❌ refused |
| width: min-content | 0% | ✅ right | ✅ right | ✅ right |
| default box-sizing | 0% | ✅ right | ⚠️ differs (14.46%) | ✅ right |
| box-sizing: content-box | 1% | ✅ right | ✅ right | ✅ right |
| columns | 0% | ❌ refused | ❌ ignored | ❌ ignored |
| writing-mode: vertical-rl | 1% | ❌ refused | ❌ ignored | ⚠️ differs (0.84%) |
| inset-inline | 0% | ❌ refused | ✅ right | ✅ right |

### Tables and lists

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| caption | 1% | ✅ right | ✅ right | ⚠️ differs (15.78%) |
| vertical-align: text-top on a cell | 0% | ✅ right | ✅ right | ❌ ignored |
| list-style-type: lower-roman | 0% | ✅ right | ✅ right | ✅ right |
| list-style-type: square | 0% | ✅ right | ✅ right | ✅ right |
| list-style-position: inside | 0% | ❌ refused | ✅ right | ✅ right |

### Text

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| text-align-last | 0% | ✅ right | ✅ right | ❌ ignored |
| text-transform: capitalize | 0% | ✅ right | ✅ right | ✅ right |
| text-transform: a word across elements | 0% | ✅ right | ✅ right | ⚠️ differs (3.91%) |
| line-clamp | 0% | ✅ right | ✅ right | ✅ right |
| white-space: pre-line | 1% | ✅ right | ✅ right | ✅ right |
| hyphens (soft hyphen) | 0% | ✅ right | ✅ right | ✅ right |
| font-feature-settings | 0% | ❌ refused | ✅ right | ✅ right |
| -webkit-text-stroke | 1% | ❌ refused | ✅ right | ✅ right |
| inline span with padding, background | 0% | ✅ right | ✅ right | ✅ right |
| box-decoration-break: clone | 0% | ✅ right | ✅ right | ⚠️ differs (1.63%) |
| inline span: font-size and baseline | 0% | ✅ right | ✅ right | ✅ right |
| Arabic shaping, right to left | 0% | ✅ right | ✅ right | ⚠️ differs (1.3%) |
| Hebrew and Latin mixed | 0% | ✅ right | ✅ right | ✅ right |
| Devanagari clusters | 0% | ✅ right | ✅ right | ✅ right |
| Thai line breaking | 0% | ✅ right | ⚠️ differs (3.11%) | ⚠️ differs (3.47%) |

### Colour and backgrounds

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| oklch() | 1% | ✅ right | ✅ right | ✅ right |
| gradient under a see-through border | 0% | ✅ right | ✅ right | ✅ right |
| background-size: contain, repeated | 0% | ✅ right | ✅ right | ✅ right |
| a grid of lines | 0% | ✅ right | ✅ right | ✅ right |
| a pattern of dots | 0% | ✅ right | ✅ right | ❌ ignored |
| background shorthand with layers | 0% | ✅ right | ✅ right | ✅ right |
| conic-gradient as a pie | 0% | ✅ right | ✅ right | ✅ right |
| repeating-radial-gradient, from 10px | 0% | ✅ right | ✅ right | ⚠️ differs (9.76%) |
| gradient stops past the ends | 0% | ✅ right | ✅ right | ⚠️ differs (9.82%) |
| gradient text in a span | 0% | ✅ right | ✅ right | ⚠️ differs (1.6%) |
| gradient text of a faded child | 0% | ✅ right | ✅ right | ✅ right |
| gradient text of an absolute child | 0% | ✅ right | ✅ right | ⚠️ differs (3.66%) |
| background-blend-mode | 0% | ✅ right | ✅ right | ✅ right |
| light-dark() | 0% | ❌ refused | ✅ right | ✅ right |

### Borders and effects

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| border: dotted | 0% | ✅ right | ✅ right | ✅ right |
| border: dashed and dotted sides | 0% | ✅ right | ✅ right | ✅ right |
| border: inset / groove | 0% | ❌ refused | ✅ right | ✅ right |
| elliptical corners | 0% | ❌ refused | ✅ right | ✅ right |
| border-image | 0% | ❌ refused | ⚠️ differs (10.94%) | ⚠️ differs (10.94%) |
| outline | 0% | ❌ refused | ✅ right | ✅ right |
| filter: blur() | 1% | ❌ refused | ✅ right | ✅ right |
| mix-blend-mode | 0% | ✅ right | ✅ right | ✅ right |
| mask-image: url() | 0% | ✅ right | ✅ right | ✅ right |
| mask-composite | 0% | ❌ refused | ✅ right | ✅ right |
| clip-path: circle() | 0% | ❌ refused | ✅ right | ✅ right |
| clip-path: inset(round) | 0% | ❌ refused | ✅ right | ✅ right |

### Transforms

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| rotate | 0% | ✅ right | ✅ right | ✅ right |
| scale | 0% | ✅ right | ✅ right | ✅ right |
| translate | 0% | ✅ right | ✅ right | ✅ right |
| transform: skewX() | 0% | ❌ refused | ✅ right | ✅ right |
| transform: matrix() | 0% | ❌ refused | ✅ right | ✅ right |
| 3D: perspective, rotateY() | 0% | ❌ refused | ❌ ignored | ⚠️ differs (2.86%) |

### Images and SVG

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| object-position | 0% | ❌ refused | ✅ right | ✅ right |
| object-fit: none | 0% | ❌ refused | ✅ right | ❌ ignored |
| img with radius and border | 0% | ✅ right | ✅ right | ✅ right |
| svg: use | 0% | ❌ refused | ✅ right | ✅ right |

### Rules Chrome breaks

| Feature | Templates that use it | TreeFrame | Takumi | Satori |
| --- | ---: | ---: | ---: | ---: |
| lowercase: a final sigma in an element of its own | 0% | ✅ right | ⚠️ differs (1.42%) | ⚠️ differs (1.42%) |
| capitalize: Dutch “ij” across elements | 0% | ✅ right | ⚠️ differs (0.65%) | ✅ right |
| collapsed borders: none on the right | 0% | ✅ right | ⚠️ differs (1.03%) | ❌ ignored |
