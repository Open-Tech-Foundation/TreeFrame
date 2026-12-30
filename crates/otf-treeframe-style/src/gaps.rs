//! The classes, variants and `style` properties TreeFrame refuses, each with
//! a hint. Class and property errors carry the hint of the first gap that
//! covers them; `docs/SUPPORTED.md` lists them all.

use otf_treeframe_nodes::gaps::{Gap, GapKind};

const fn class(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Class,
        patterns,
        hint,
    }
}

const fn variant(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Variant,
        patterns,
        hint,
    }
}

const fn layout(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Layout,
        patterns,
        hint,
    }
}

const fn property(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Property,
        patterns,
        hint,
    }
}

/// Values of a property, each as `property: value`.
const fn value(patterns: &'static [&'static str], hint: &'static str) -> Gap {
    Gap {
        kind: GapKind::Value,
        patterns,
        hint,
    }
}

const FLOATS: &str = "Floats are not supported: lay things side by side with `flex` \
                      (`flex justify-between`, or `ml-auto` on the item to push it right).";
const SHADOW_INHERIT: &str = "Name the colour on this element, such as `shadow-sky-500/50` or \
                              `ring-sky-500`.";
const FILTERS: &str = "The only filter is `drop-shadow-*`: use the colour you want directly.";
const STATIC: &str = "Pages are static: remove it.";
const NO_EFFECT: &str = "It has no effect on a page: remove it.";
const PLACEMENT: &str = "Grid items fill the cells in source order: put the children in the order \
                         they should appear, with `col-span-*` and `row-span-*` to span.";
const OUTLINES: &str = "Use a ring, which takes no room either: `ring-2 ring-sky-500`, or a \
                        `boxShadow` of `0 0 0 2px` in the style object.";
const LISTS: &str = "Markers hang outside the item: use `list-disc`, `list-decimal` or `list-none` \
                     with `pl-*` on the list, or the `listStyleType` style property for letters \
                     and roman numerals.";
const LIST_STYLES: &str = "Markers hang outside the item (`outside`, with `paddingLeft` on the list \
                           for room) and are text or drawn shapes: use `listStyleType`.";
const TRANSFORMS_3D: &str = "Transforms are 2D: `rotate-*`, `scale-*` and `translate-*`.";
const BLENDING: &str = "Not one of CSS's sixteen shared blend modes: use `screen` or `lighten`.";
const MASKS: &str = "Masks combine with `mask-intersect` or `mask-add`, repeat whole \
                     (`mask-repeat`, `mask-no-repeat`) and are linear, radial or images.";
const MASK_INHERIT: &str = "Only the mask's opacity counts: use `black`, `transparent` or an \
                            opacity such as `black/50`.";
const BACKGROUND_IMAGES: &str = "Background images are not supported: put an `img` behind the \
                                 content (`absolute inset-0 h-full w-full object-cover`).";

/// The classes, variants and `style` properties TreeFrame refuses.
pub const GAPS: &[Gap] = &[
    // Classes.
    class(&["float-*", "clear-*"], FLOATS),
    class(
        &[
            "shadow-inherit",
            "inset-shadow-inherit",
            "ring-inherit",
            "inset-ring-inherit",
            "ring-offset-inherit",
            "text-shadow-inherit",
            "drop-shadow-inherit",
        ],
        SHADOW_INHERIT,
    ),
    class(
        &["mix-blend-plus-lighter", "mix-blend-plus-darker"],
        BLENDING,
    ),
    class(
        &[
            "mask-t-from-inherit",
            "mask-t-to-inherit",
            "mask-r-from-inherit",
            "mask-r-to-inherit",
            "mask-b-from-inherit",
            "mask-b-to-inherit",
            "mask-l-from-inherit",
            "mask-l-to-inherit",
            "mask-x-from-inherit",
            "mask-x-to-inherit",
            "mask-y-from-inherit",
            "mask-y-to-inherit",
            "mask-linear-from-inherit",
            "mask-linear-to-inherit",
            "mask-radial-from-inherit",
            "mask-radial-to-inherit",
        ],
        MASK_INHERIT,
    ),
    class(
        &[
            "mask-conic*",
            "-mask-conic*",
            "mask-subtract",
            "mask-exclude",
            "mask-repeat-round",
            "mask-repeat-space",
            "mask-type-*",
            "mask-clip-fill",
            "mask-clip-stroke",
            "mask-clip-view",
            "mask-origin-fill",
            "mask-origin-stroke",
            "mask-origin-view",
        ],
        MASKS,
    ),
    class(
        &[
            "blur",
            "blur-*",
            "backdrop-*",
            "filter",
            "filter-*",
            "brightness-*",
            "contrast-*",
            "grayscale",
            "grayscale-*",
            "hue-rotate-*",
            "-hue-rotate-*",
            "invert",
            "invert-*",
            "saturate-*",
            "sepia",
            "sepia-*",
        ],
        FILTERS,
    ),
    class(
        &["inline-flex", "inline-grid"],
        "Use `flex` or `grid` on a block, or wrap the content in an `inline-block`.",
    ),
    class(
        &["inline-table", "table-column", "table-column-group"],
        "Use `table` (or the `table` tag) with rows of cells, sized by the first row (`w-*`).",
    ),
    class(
        &["sticky"],
        "Pages do not scroll: use `relative`, or `fixed` to repeat a box on every page.",
    ),
    class(
        &[
            "overflow-auto",
            "overflow-scroll",
            "overflow-clip",
            "overflow-x-*",
            "overflow-y-*",
            "overscroll-*",
        ],
        "Nothing scrolls on a page: use `overflow-hidden` to clip, or `overflow-visible`.",
    ),
    class(
        &[
            "animate-*",
            "transition",
            "transition-*",
            "duration-*",
            "ease-*",
            "delay-*",
        ],
        STATIC,
    ),
    class(
        &[
            "cursor-*",
            "select-*",
            "pointer-events-*",
            "touch-*",
            "scroll-*",
            "snap-*",
            "resize",
            "resize-*",
            "appearance-*",
            "caret-*",
            "accent-*",
            "will-change-*",
            "field-sizing-*",
            "scheme-*",
            "forced-color-adjust-*",
        ],
        NO_EFFECT,
    ),
    class(
        &[
            "grid-flow-*",
            "col-start-*",
            "col-end-*",
            "row-start-*",
            "row-end-*",
            "col-auto",
            "row-auto",
            "col-[*",
            "row-[*",
            "auto-cols-*",
            "auto-rows-*",
            "justify-items-*",
            "justify-self-*",
            "place-*",
        ],
        PLACEMENT,
    ),
    class(
        &["order-*", "-order-*"],
        "Put the children in the order they should appear.",
    ),
    class(
        &["aspect-*"],
        "Give the box both a width and a height (`w-*` and `h-*`).",
    ),
    class(&["outline", "outline-*"], OUTLINES),
    class(
        &["bg-conic", "bg-conic-*", "-bg-conic-*"],
        "Use `bg-radial` or `bg-linear-to-*`.",
    ),
    class(
        &[
            "bg-linear-0*",
            "bg-linear-1*",
            "bg-linear-2*",
            "bg-linear-3*",
            "bg-linear-4*",
            "bg-linear-5*",
            "bg-linear-6*",
            "bg-linear-7*",
            "bg-linear-8*",
            "bg-linear-9*",
            "bg-linear-[*",
            "-bg-linear-*",
        ],
        "Use `bg-linear-to-*` with a side or corner, such as `bg-linear-to-br`.",
    ),
    class(
        &[
            "bg-[url(*",
            "bg-[image:*",
            "bg-cover",
            "bg-contain",
            "bg-auto",
            "bg-center",
            "bg-top*",
            "bg-bottom*",
            "bg-left*",
            "bg-right*",
            "bg-repeat*",
            "bg-no-repeat",
            "bg-fixed",
            "bg-local",
            "bg-scroll",
            "bg-origin-*",
            "bg-clip-*",
            "bg-size-*",
            "bg-position-*",
        ],
        BACKGROUND_IMAGES,
    ),
    class(
        &["container"],
        "Use `mx-auto max-w-*`, such as `mx-auto max-w-3xl`.",
    ),
    class(&["columns-*"], "Use `grid grid-cols-*`."),
    class(
        &["underline-offset-*", "-underline-offset-*"],
        "Not supported yet: the underline sits where the font puts it.",
    ),
    class(
        &["indent-*", "-indent-*"],
        "Indent with padding (`pl-*`) on the paragraph instead.",
    ),
    class(&["list-inside", "list-image-*", "list-[*"], LISTS),
    class(
        &[
            "skew-*",
            "-skew-*",
            "rotate-x-*",
            "rotate-y-*",
            "rotate-z-*",
            "-rotate-x-*",
            "-rotate-y-*",
            "-rotate-z-*",
            "perspective-*",
            "transform-3d",
            "transform-flat",
            "backface-*",
            "translate-z-*",
            "-translate-z-*",
            "scale-z-*",
            "scale-3d",
            "translate-3d",
        ],
        TRANSFORMS_3D,
    ),
    class(
        &["origin-*"],
        "Not supported yet: transforms turn and scale about the box's centre.",
    ),
    class(
        &[
            "transform",
            "transform-none",
            "transform-gpu",
            "transform-cpu",
        ],
        "Not needed: `rotate-*`, `scale-*` and `translate-*` apply on their own. Remove it.",
    ),
    class(
        &["*-dvh", "*-svh", "*-lvh", "*-dvw", "*-svw", "*-lvw"],
        "Use `h-screen` or `w-screen` (the page's height or width), or `h-full`.",
    ),
    class(&["*-lh"], "Use a length, such as `h-6`."),
    class(
        &["font-stretch-*"],
        "Not supported: add a condensed or expanded font and name it with `font-[…]`.",
    ),
    class(
        &["text-wrap", "text-nowrap", "text-balance", "text-pretty"],
        "Text wraps by default; `whitespace-nowrap` keeps it on one line.",
    ),
    class(
        &["wrap-break-word", "wrap-anywhere", "wrap-normal"],
        "Use `break-words`.",
    ),
    class(
        &["*-safe"],
        "Use the plain value, such as `justify-center`.",
    ),
    class(
        &[
            "*[*ch]", "*[*ex]", "*[*cqw]", "*[*cqh]", "*[*cap]", "*[*ic]", "*[*lh]",
        ],
        "Use px, rem, em, % or the theme's scale.",
    ),
    class(
        &["*[calc(*", "*[min(*", "*[max(*", "*[clamp(*", "*[var(*"],
        "Use a fixed value, or let `flex` or `grid` size it.",
    ),
    class(
        &[
            "object-fill",
            "object-none",
            "object-scale-down",
            "object-top*",
            "object-bottom*",
            "object-left*",
            "object-right*",
            "object-center",
        ],
        "Use `object-contain` or `object-cover`; images are centred.",
    ),
    class(
        &["sr-only", "not-sr-only"],
        "Text is drawn or it is not: leave it out of the tree, or use `hidden`.",
    ),
    class(
        &["content-none", "content-[*"],
        "Pseudo-elements are not drawn: add a real element to the tree.",
    ),
    class(
        &[
            "tabular-nums",
            "proportional-nums",
            "lining-nums",
            "oldstyle-nums",
            "slashed-zero",
            "ordinal",
            "diagonal-fractions",
            "stacked-fractions",
            "normal-nums",
        ],
        "Not supported yet: numbers use the font's default figures.",
    ),
    class(
        &[
            "space-x-reverse",
            "space-y-reverse",
            "divide-x-reverse",
            "divide-y-reverse",
        ],
        "Not supported: put the children in reverse order instead.",
    ),
    class(
        &["hyphens-*"],
        "Not supported yet: lines break between words, or anywhere with `break-words`.",
    ),
    class(&["truncate-*"], "Use `truncate` or `line-clamp-*`."),
    // Variants.
    variant(
        &[
            "hover",
            "focus",
            "focus-*",
            "active",
            "visited",
            "target",
            "disabled",
            "enabled",
            "checked",
            "indeterminate",
            "default",
            "required",
            "optional",
            "valid",
            "invalid",
            "user-*",
            "in-range",
            "out-of-range",
            "placeholder-shown",
            "autofill",
            "read-only",
            "open",
            "inert",
            "group-*",
            "peer-*",
            "has-*",
            "in-*",
            "not-*",
            "aria-*",
            "data-*",
            "motion-*",
            "pointer-*",
            "any-pointer-*",
            "forced-colors",
            "inverted-colors",
            "contrast-*",
            "noscript",
            "details-content",
        ],
        "Pages are not interactive: drop the variant, or keep the plain class if it should \
         always apply.",
    ),
    variant(
        &[
            "before",
            "after",
            "placeholder",
            "marker",
            "selection",
            "first-line",
            "first-letter",
            "file",
            "backdrop",
        ],
        "Pseudo-elements are not drawn: add a real element to the tree.",
    ),
    variant(
        &[
            "first",
            "last",
            "only",
            "odd",
            "even",
            "first-of-type",
            "last-of-type",
            "only-of-type",
            "empty",
            "nth-*",
            "nth-last-*",
            "nth-of-type-*",
            "nth-last-of-type-*",
        ],
        "Not supported yet: put the class on the specific children.",
    ),
    variant(
        &[
            "min-*",
            "max-*",
            "@*",
            "supports-*",
            "not-supports-*",
            "landscape",
            "portrait",
            "starting",
        ],
        "Use `sm:` to `2xl:` (minimum widths, compared with the page's width), `print:`, `rtl:` \
         or `ltr:`.",
    ),
    variant(
        &["[*", "*"],
        "Arbitrary and child variants are not supported: put the classes on the elements \
         themselves.",
    ),
    // `style` properties, by CSS name.
    property(&["float", "clear"], FLOATS),
    property(&["backdrop-filter", "-webkit-backdrop-filter"], FILTERS),
    property(
        &["mask", "mask-type", "mask-border*"],
        "Use `maskImage`, with `maskSize`, `maskPosition`, `maskRepeat` and the other longhands.",
    ),
    property(&["transition*", "animation*"], STATIC),
    property(
        &[
            "cursor",
            "user-select",
            "pointer-events",
            "touch-action",
            "resize",
            "scroll-*",
            "appearance",
            "caret-color",
            "accent-color",
            "will-change",
        ],
        NO_EFFECT,
    ),
    property(
        &[
            "grid-column-start",
            "grid-column-end",
            "grid-row-start",
            "grid-row-end",
            "grid-area",
            "grid-auto-flow",
            "grid-template-areas",
            "justify-items",
            "justify-self",
            "place-*",
        ],
        PLACEMENT,
    ),
    property(
        &["order"],
        "Put the children in the order they should appear.",
    ),
    property(&["aspect-ratio"], "Give the box both a width and a height."),
    property(&["outline*"], OUTLINES),
    property(
        &["columns", "column-*"],
        "Use `display: grid` with `gridTemplateColumns`.",
    ),
    property(&["list-style-position", "list-style-image"], LIST_STYLES),
    property(
        &["text-indent"],
        "Indent with `paddingLeft` on the paragraph instead.",
    ),
    property(
        &["text-underline-offset"],
        "Not supported yet: the underline sits where the font puts it.",
    ),
    property(
        &["perspective*", "transform-style", "backface-visibility"],
        TRANSFORMS_3D,
    ),
    property(
        &["transform-origin"],
        "Not supported yet: transforms turn and scale about the box's centre.",
    ),
    property(
        &["font-variant-numeric", "font-feature-settings"],
        "Not supported yet: numbers use the font's default figures.",
    ),
    property(
        &[
            "background-size",
            "background-position*",
            "background-repeat",
            "background-attachment",
            "background-origin",
            "background-clip",
        ],
        BACKGROUND_IMAGES,
    ),
    property(
        &["content"],
        "Pseudo-elements are not drawn: add a real element to the tree.",
    ),
    property(
        &["transform", "transform-box"],
        "Use `rotate`, `scale` and `translate`, each a property of its own; there is no skew or matrix.",
    ),
    property(
        &["clip-path", "clip", "shape-outside"],
        "Not supported: clip to a rounded box with `overflow: hidden` and `borderRadius`, or fade with `maskImage`.",
    ),
    property(
        &["writing-mode", "text-orientation"],
        "Text runs in horizontal lines: turn a box with `rotate: 90deg`.",
    ),
    property(
        &["object-position"],
        "Not supported yet: the image is centred in its box. Crop its bytes first.",
    ),
    property(
        &["border-image*"],
        "Not supported: give an outer box the gradient as its `backgroundImage` and a padding as wide as the border.",
    ),
    property(
        &["all"],
        "Set each property; base styles are the `base` option's.",
    ),
    property(
        &["zoom"],
        "Use `scale`, or the image's `scale` option for more pixels.",
    ),
    property(
        &["font"],
        "Set `fontFamily`, `fontSize`, `fontWeight`, `fontStyle` and `lineHeight`.",
    ),
    property(
        &[
            "font-variant",
            "font-variant-caps",
            "font-kerning",
            "font-stretch",
            "font-optical-sizing",
            "font-variation-settings",
            "font-synthesis*",
            "font-size-adjust",
        ],
        "Not supported yet: text uses the font as it is, chosen by `fontFamily`, `fontWeight` and `fontStyle`.",
    ),
    property(
        &[
            "text-rendering",
            "-webkit-font-smoothing",
            "-moz-osx-font-smoothing",
            "text-size-adjust",
            "-webkit-text-size-adjust",
            "image-rendering",
            "contain",
            "content-visibility",
            "container*",
            "view-transition-name",
            "interpolate-size",
            "overflow-anchor",
            "overscroll-behavior*",
            "scrollbar-*",
            "-webkit-tap-highlight-color",
            "user-drag",
            "-webkit-user-*",
            "forced-color-adjust",
            "print-color-adjust",
            "-webkit-print-color-adjust",
        ],
        NO_EFFECT,
    ),
    property(
        &["text-wrap", "text-wrap-*", "white-space-collapse"],
        "Use `whiteSpace`: `nowrap` keeps text on one line, `pre-wrap` keeps its spaces. Lines are not balanced.",
    ),
    property(
        &[
            "text-justify",
            "text-emphasis*",
            "line-break",
            "hanging-punctuation",
            "initial-letter",
            "tab-size",
        ],
        "Not supported yet: remove it.",
    ),
    property(
        &["text-decoration-skip-ink", "text-underline-position"],
        "Not supported yet: the underline sits where the font puts it.",
    ),
    property(
        &["quotes", "counter-*"],
        "Nothing is generated: write the quotes or the number as text, or number a list with `ol`.",
    ),
    property(
        &["unicode-bidi"],
        "Set `dir` on the element: on an inline one it isolates the text.",
    ),
    property(
        &["-webkit-line-clamp", "-webkit-box-orient", "max-lines"],
        "Use `lineClamp` alone.",
    ),
    property(
        &[
            "-webkit-text-stroke*",
            "-webkit-text-fill-color",
            "paint-order",
        ],
        "Text is filled in `color`, with no outline: `textShadow` can set it off.",
    ),
    property(
        &["overflow-x", "overflow-y"],
        "Use `overflow: hidden`, which clips both ways.",
    ),
    property(
        &["visibility"],
        "Use `opacity: 0` to keep the room, or `display: none` to give it up.",
    ),
    property(
        &["empty-cells"],
        "Not supported: an empty cell draws its borders and background.",
    ),
    property(
        &["grid", "grid-template"],
        "Set `gridTemplateColumns` and `gridTemplateRows`.",
    ),
    property(
        &["grid-auto-columns", "grid-auto-rows"],
        "Rows past the template are as tall as what they hold: list the tracks, or give the items a size.",
    ),
    property(
        &[
            "margin-inline*",
            "margin-block*",
            "padding-inline*",
            "padding-block*",
            "inset-inline*",
            "inset-block*",
            "border-inline*",
            "border-block*",
            "border-start-*",
            "border-end-*",
        ],
        "Use the physical sides, such as `marginLeft` or `borderTopLeftRadius`: they do not follow `dir`.",
    ),
    property(
        &[
            "inline-size",
            "block-size",
            "min-inline-size",
            "max-inline-size",
            "min-block-size",
            "max-block-size",
        ],
        "Use `width` and `height`, and their `min` and `max`.",
    ),
    property(
        &["page-break-*"],
        "Use `breakBefore: page`, `breakAfter: page` or `breakInside: avoid`.",
    ),
    property(
        &["page"],
        "Not supported: pages are the caller's, all of one size.",
    ),
    property(
        &["-webkit-box-decoration-break"],
        "Use `boxDecorationBreak`.",
    ),
    property(
        &["-webkit-mask*"],
        "Use `maskImage` and the other `mask` longhands, without the prefix.",
    ),
    property(&["-webkit-background-clip"], BACKGROUND_IMAGES),
    property(
        &[
            "offset*",
            "anchor-*",
            "position-anchor",
            "position-area",
            "position-try*",
            "position-visibility",
        ],
        "Place the box with `position: absolute` and `top`, `right`, `bottom` or `left`.",
    ),
    property(&["flex-flow"], "Set `flexDirection` and `flexWrap`."),
    property(
        &["color-scheme"],
        "Set the `color_scheme` option, and colours of your own for each scheme.",
    ),
    property(
        &[
            "fill-rule",
            "clip-rule",
            "stroke-dasharray",
            "stroke-dashoffset",
            "stroke-miterlimit",
        ],
        "Not supported yet: draw the shape so that it needs neither, with its own path for each part.",
    ),
    property(
        &["stroke-linecap", "stroke-linejoin"],
        "It is an attribute of the `svg` or shape, `strokeLinecap` or `strokeLinejoin`, not a style.",
    ),
    property(
        &[
            "object-view-box",
            "corner-shape",
            "margin-trim",
            "ruby-*",
            "math-*",
        ],
        "Not supported: remove it.",
    ),
    property(
        &["--*"],
        "There are no custom properties: write each value where it is used.",
    ),
    // Values of properties TreeFrame has, as `property: value`.
    value(
        &["display: contents"],
        "Put the children straight into the parent.",
    ),
    value(
        &["display: flow-root"],
        "Use `block`, with padding or `overflow: hidden` to keep the children's margins in.",
    ),
    value(
        &[
            "display: inline-flex",
            "display: inline-grid",
            "display: inline-table",
        ],
        "Use `inline-block`, with a `flex`, `grid` or `table` box inside it.",
    ),
    value(
        &["display: -webkit-box", "display: -webkit-inline-box"],
        "Use `block`; `lineClamp` works without it.",
    ),
    value(
        &[
            "display: ruby*",
            "display: run-in",
            "display: math",
            "display: * *",
        ],
        "Use `block`, `inline-block`, `flex`, `grid` or `table`.",
    ),
    value(
        &["position: sticky", "position: -webkit-sticky"],
        "Nothing scrolls: leave it out, or use `relative`. A `thead` repeats by itself where a table is cut.",
    ),
    value(
        &[
            "overflow: auto",
            "overflow: scroll",
            "overflow: clip",
            "overflow: * *",
        ],
        "Nothing scrolls: use `hidden` to clip, or `visible`.",
    ),
    value(
        &[
            "filter: *blur(*",
            "filter: *brightness(*",
            "filter: *contrast(*",
            "filter: *grayscale(*",
            "filter: *hue-rotate(*",
            "filter: *invert(*",
            "filter: *opacity(*",
            "filter: *saturate(*",
            "filter: *sepia(*",
            "filter: *url(*",
        ],
        "The only filter is `drop-shadow()`: use the colour you want directly, and `opacity` for the whole box.",
    ),
    value(
        &["object-fit: none", "object-fit: scale-down"],
        "Use `contain`, `cover` or `fill`, with a `width` and `height` as large as you want the image.",
    ),
    value(
        &["*: *var(*"],
        "There are no custom properties: write the value itself.",
    ),
    value(
        &[
            "*: *calc(*",
            "*: *clamp(*",
            "*: min(*",
            "*: * min(*",
            "*: max(*",
            "*: * max(*",
        ],
        "Use a fixed value, or let `flex` or `grid` size it; `minWidth` and `maxWidth` set bounds.",
    ),
    value(
        &[
            "*: repeat(auto-fit*",
            "*: repeat(auto-fill*",
            "*: * repeat(auto-fit*",
            "*: * repeat(auto-fill*",
        ],
        "Give the number of columns, `repeat(3, minmax(0, 1fr))`, or wrap with `flexWrap`.",
    ),
    value(
        &["grid-template-*: *subgrid*"],
        "Give the inner grid the same tracks as the outer one.",
    ),
    value(
        &["grid-template-*: *[*"],
        "Lines have no names: items fill the cells in order.",
    ),
    value(
        &[
            "grid-template-*: *fit-content(*",
            "grid-template-*: masonry",
        ],
        "Use lengths, `fr`, `auto`, `min-content`, `max-content` and `minmax()`.",
    ),
    value(
        &["grid-column: *", "grid-row: *"],
        "Items fill the cells in source order: put them in the order they should appear, and span with `span 2`; a column may also be `1 / -1`.",
    ),
    value(
        &[
            "background*: *conic-gradient(*",
            "mask-image: *conic-gradient(*",
        ],
        "Use `linear-gradient()` or `radial-gradient()`.",
    ),
    value(
        &["background*: *repeating-*", "mask-image: *repeating-*"],
        "Write the stops out in one `linear-gradient()` or `radial-gradient()`.",
    ),
    value(
        &["background*: *url(*", "background*: *image-set(*"],
        BACKGROUND_IMAGES,
    ),
    value(
        &["background*: *), *-gradient(*", "background*: *), url(*"],
        "A box has one background image: put another box behind it, absolutely placed, for each further one.",
    ),
    value(
        &[
            "border*style: groove",
            "border*style: ridge",
            "border*style: inset",
            "border*style: outset",
        ],
        "Use `solid`, `dashed`, `dotted` or `double`.",
    ),
    value(
        &["border*radius: */*", "border-*-radius: * *"],
        "A corner has one radius: give a single length or percentage.",
    ),
    value(
        &[
            "*: lab(*",
            "*: * lab(*",
            "*: lch(*",
            "*: * lch(*",
            "*: *hwb(*",
            "*: *color(*",
            "*: *color-mix(*",
            "*: *light-dark(*",
        ],
        "Write the colour as hex, `rgb()`, `hsl()`, `oklab()` or `oklch()`.",
    ),
    value(
        &["font-size: larger", "font-size: smaller"],
        "Use `1.2em` or `0.83em`.",
    ),
    value(
        &[
            "font-size: *small",
            "font-size: medium",
            "font-size: *large",
        ],
        "Use a length: `medium` is 16px.",
    ),
    value(&["font-style: oblique*"], "Use `italic`."),
    value(
        &["*: initial", "*: unset", "*: revert", "*: revert-layer"],
        "Leave the property out, or write the value.",
    ),
    value(
        &["text-align: match-parent"],
        "Leave it out: `textAlign` is inherited.",
    ),
    value(
        &["text-transform: full-*", "text-transform: math-auto"],
        "Use `uppercase`, `lowercase` or `capitalize`, or write the text as it should read.",
    ),
    value(
        &[
            "rotate: x *",
            "rotate: y *",
            "rotate: z *",
            "rotate: * * * *",
            "scale: * * *",
            "translate: * * *",
        ],
        "Transforms are 2D: `rotate` takes one angle, `scale` and `translate` one or two values.",
    ),
    value(
        &["mix-blend-mode: plus-*", "background-blend-mode: plus-*"],
        BLENDING,
    ),
    value(
        &["justify-content: left", "justify-content: right"],
        "Use `flex-start` or `flex-end`.",
    ),
    value(
        &["*: first baseline", "*: last baseline"],
        "Use `baseline`, which is the first.",
    ),
    value(
        &["*: safe *", "*: unsafe *"],
        "Use the plain value, such as `center`.",
    ),
    value(
        &["list-style*: *"],
        "Use `disc`, `circle`, `square`, `decimal`, `lower-alpha`, `upper-alpha`, `lower-roman`, `upper-roman` or `none`; or `none`, and write the marker as text.",
    ),
    value(
        &[
            "break-before: always",
            "break-after: always",
            "break-before: all",
            "break-after: all",
        ],
        "Use `page`.",
    ),
    value(
        &["*: *stretch", "*: *fit-content(*"],
        "Use `100%`, `min-content`, `max-content` or `fit-content`.",
    ),
    value(
        &[
            "*: 1ch",
            "*: 1ex",
            "*: 1cap",
            "*: 1ic",
            "*: 1lh",
            "*: 1rlh",
            "*: 1cqw",
            "*: 1cqh",
            "*: 1cqi",
            "*: 1cqb",
            "*: 1cqmin",
            "*: 1cqmax",
        ],
        "Use px, rem, em or %.",
    ),
    // Found only when rendering.
    layout(
        &["mask-* on inline text"],
        "Put the mask on a block or an `inline-block`.",
    ),
    layout(
        &["absolute box in a grouped inline element"],
        "Make the element an `inline-block`, or move the absolute box out of it.",
    ),
    layout(
        &["align-top", "align-bottom"],
        "Not supported yet on inline boxes: use `align-middle`, or `flex items-start` / \
         `items-end` on the parent.",
    ),
    layout(
        &["align-text-top", "align-text-bottom"],
        "On text, use `align-super`, `align-sub` or a length such as `align-[4px]`; on images \
         and inline blocks they work.",
    ),
    layout(
        &["nested align-middle"],
        "Put `align-middle` on the outermost inline box only.",
    ),
    layout(
        &["misplaced table content"],
        "Put cells in rows (`tr`/`table-row`) and rows in the table or a row group: TreeFrame \
         makes no anonymous table boxes, except a `tbody` for rows directly in a `table`.",
    ),
    layout(
        &["a paragraph too large"],
        "Split the text into several paragraphs, or nest fewer inline elements around it; or \
         raise the `max_text_work` option.",
    ),
    layout(
        &["a table too large"],
        "Split it into several tables, or give fewer `colSpan`s.",
    ),
    layout(
        &["dashed or dotted collapsed borders"],
        "Use `border-separate`, or solid or double borders, in a collapsing table.",
    ),
    property(
        &["hyphens"],
        "Not supported yet: lines break between words, or anywhere with `overflowWrap: \"anywhere\"`.",
    ),
];

/// The hint for a refused class, as written: its first unsupported
/// variant's, or its utility's.
#[cfg(feature = "tailwind")]
pub(crate) fn class_hint(raw: &str, variants: &[&str], utility: &str) -> Option<&'static str> {
    use otf_treeframe_nodes::gaps::hint;
    if raw.starts_with('!') || raw.ends_with('!') {
        return Some(IMPORTANT);
    }
    for v in variants {
        if !crate::utilities::VARIANTS.contains(v) {
            return hint(GAPS, GapKind::Variant, v);
        }
    }
    hint(GAPS, GapKind::Class, utility)
}

/// The hint for a class in a build without the `tailwind` feature.
#[cfg(not(feature = "tailwind"))]
pub(crate) const NO_TAILWIND: &str = "Use the `style` object, or build with the `tailwind` \
                                      feature for Tailwind's classes.";

/// The hint for an `!important` class.
#[cfg(feature = "tailwind")]
pub(crate) const IMPORTANT: &str =
    "Remove the `!`: TreeFrame applies classes in Tailwind's order, with nothing to override.";

/// The hint for something layout or drawing refuses, by its gap name.
pub fn layout_hint(name: &str) -> Option<&'static str> {
    otf_treeframe_nodes::gaps::hint(GAPS, GapKind::Layout, name)
}

/// The hint for a refused `style` property, by its CSS name.
pub(crate) fn property_hint(name: &str) -> Option<&'static str> {
    otf_treeframe_nodes::gaps::hint(GAPS, GapKind::Property, name)
}

/// The hint for a refused value of the `style` property `name`.
pub(crate) fn value_hint(name: &str, value: &str) -> Option<&'static str> {
    use otf_treeframe_nodes::gaps::hint;
    let value = value.trim().to_ascii_lowercase();
    hint(GAPS, GapKind::Value, &format!("{name}: {value}")).or_else(|| {
        // A number with a unit is looked up as one of that unit: `1ch`.
        value.split_ascii_whitespace().take(16).find_map(|word| {
            let number = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            let unit = word.strip_prefix(number)?;
            number.parse::<f32>().ok()?;
            hint(GAPS, GapKind::Value, &format!("{name}: 1{unit}"))
        })
    })
}
