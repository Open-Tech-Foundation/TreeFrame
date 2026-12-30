//! CSS values: the types computed styles hold, and the parsers for the CSS
//! text that theme variables, arbitrary values (`w-[120px]`) and `style`
//! objects are written in.
//!
//! Parsers return a plain message on failure; callers add which class or
//! property it was.

use crate::math::{Calc, Value, is_math, math};
use otf_2d_engine_draw::{Ink, parse_color};

/// px per CSS unit. `rem` is fixed at 16 px (docs/SPEC.md §4).
const PX_PER_REM: f32 = 16.0;
const PX_PER_IN: f32 = 96.0;

/// A length. Computed styles hold only `Px`, `Percent` and, for those
/// together, `Calc`; the rest are resolved when styles are computed.
#[derive(Clone, Debug, PartialEq)]
pub enum Length {
    /// CSS px (1/96 in).
    Px(f32),
    /// A multiple of the font size (of the parent, for `font-size`).
    Em(f32),
    /// A percentage of what the property refers to, resolved by layout.
    Percent(f32),
    /// A percentage of the page or image width.
    Vw(f32),
    /// A percentage of the page or image height.
    Vh(f32),
    /// What `calc()`, `min()`, `max()` or `clamp()` makes of several units.
    Calc(Calc),
}

impl Length {
    /// Zero px.
    pub const ZERO: Length = Length::Px(0.0);

    /// The length in px, with percentages of `base`. `em`, `vw` and `vh`
    /// are px once styles are computed; before that they are 0 here.
    #[must_use]
    pub fn at(&self, base: f32) -> f32 {
        match self {
            Self::Px(v) => *v,
            Self::Percent(p) => p / 100.0 * base,
            Self::Calc(c) => c.at(base),
            Self::Em(_) | Self::Vw(_) | Self::Vh(_) => 0.0,
        }
    }

    /// Whether a percentage is part of it, `0%` on its own included.
    #[must_use]
    pub fn has_percent(&self) -> bool {
        match self {
            Self::Percent(_) => true,
            Self::Calc(c) => c.has_percent(),
            _ => false,
        }
    }

    #[cfg(feature = "tailwind")]
    /// `k` times as much.
    pub(crate) fn times(self, k: f32) -> Self {
        match self {
            Self::Px(v) => Self::Px(v * k),
            Self::Em(v) => Self::Em(v * k),
            Self::Percent(v) => Self::Percent(v * k),
            Self::Vw(v) => Self::Vw(v * k),
            Self::Vh(v) => Self::Vh(v * k),
            Self::Calc(c) => c.times(f64::from(k)),
        }
    }

    /// 0 where it is less.
    fn floored(self) -> Self {
        match self {
            Self::Calc(c) => c.floored(),
            other if other.is_negative() => Self::ZERO,
            other => other,
        }
    }

    fn is_negative(&self) -> bool {
        match self {
            Self::Px(v) | Self::Em(v) | Self::Percent(v) | Self::Vw(v) | Self::Vh(v) => *v < 0.0,
            // Known only in layout; [`non_negative`] sets a floor.
            Self::Calc(_) => false,
        }
    }
}

/// `width`, `height`, their minimums and maximums, and `flex-basis`.
#[derive(Clone, Debug, PartialEq)]
pub enum Size {
    /// `auto`.
    Auto,
    /// `none`, for maximums.
    None,
    /// `min-content`.
    MinContent,
    /// `max-content`.
    MaxContent,
    /// `fit-content`.
    FitContent,
    /// A length.
    Length(Length),
}

/// A length or `auto`: margins and insets.
#[derive(Clone, Debug, PartialEq)]
pub enum LengthAuto {
    /// `auto`.
    Auto,
    /// A length.
    Length(Length),
}

/// A corner radius.
#[derive(Clone, Debug, PartialEq)]
pub enum Radius {
    /// A length.
    Length(Length),
    /// As round as the box allows (`rounded-full`).
    Full,
}

/// `line-height`.
#[derive(Clone, Debug, PartialEq)]
pub enum LineHeight {
    /// `normal`.
    Normal,
    /// A multiple of the font size; inherited as the number.
    Number(f32),
    /// A length.
    Length(Length),
}

/// A colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Color {
    /// A colour from `otf-2d-engine-draw`'s parser, alpha included.
    Ink(Ink),
    /// `currentcolor`, times an alpha (from `text-current/50`).
    CurrentColor(f32),
    /// `inherit`: the parent's value of the same property.
    Inherit,
}

impl Color {
    /// Fully transparent.
    pub fn transparent() -> Self {
        Self::Ink(Ink::Rgb(otf_2d_engine_draw::Color::from_rgba_f32(
            0.0, 0.0, 0.0, 0.0,
        )))
    }

    /// Opaque black.
    pub fn black() -> Self {
        Self::Ink(Ink::Rgb(otf_2d_engine_draw::Color::from_rgba_f32(
            0.0, 0.0, 0.0, 1.0,
        )))
    }

    /// Opaque white.
    pub fn white() -> Self {
        Self::Ink(Ink::Rgb(otf_2d_engine_draw::Color::from_rgba_f32(
            1.0, 1.0, 1.0, 1.0,
        )))
    }

    /// Whether it paints nothing: an RGB colour with no alpha.
    pub fn is_transparent(&self) -> bool {
        matches!(self, Self::Ink(Ink::Rgb(color)) if color.a <= 0.0)
    }

    /// The colour with its alpha multiplied by `factor` (`0..=1`), as
    /// `color-mix(in oklab, C P%, transparent)` gives.
    pub fn with_alpha(self, factor: f32) -> Result<Self, String> {
        match self {
            Self::Ink(Ink::Rgb(color)) => {
                Ok(Self::Ink(Ink::Rgb(color.with_alpha_multiplied(factor))))
            }
            Self::CurrentColor(alpha) => Ok(Self::CurrentColor(alpha * factor)),
            Self::Ink(_) => Err("an opacity on a print colour".into()),
            Self::Inherit => Err("an opacity on \"inherit\"".into()),
        }
    }

    /// The colour with its alpha replaced, as `oklab(from C l a b / A)`
    /// gives. `currentcolor` is taken as opaque.
    pub(crate) fn at_alpha(self, alpha: f32) -> Result<Self, String> {
        match self {
            Self::Ink(Ink::Rgb(c)) if c.a > 0.0 => {
                Ok(Self::Ink(Ink::Rgb(c.with_alpha_multiplied(alpha / c.a))))
            }
            Self::Ink(Ink::Rgb(_)) => Self::black().with_alpha(alpha),
            Self::CurrentColor(_) => Ok(Self::CurrentColor(alpha)),
            other => other.with_alpha(alpha),
        }
    }
}

/// One shadow of a `box-shadow` list (CSS Backgrounds 3 §6.1).
#[derive(Clone, Debug, PartialEq)]
pub struct BoxShadow {
    /// How far right it is moved.
    pub x: Length,
    /// How far down it is moved.
    pub y: Length,
    /// The blur radius: twice the Gaussian's standard deviation.
    pub blur: Length,
    /// How far its shape grows on every side.
    pub spread: Length,
    /// Its colour; `currentcolor` when none is given.
    pub color: Color,
    /// Whether it falls inside the box.
    pub inset: bool,
}

/// `display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Display {
    /// `block`.
    Block,
    /// `inline`.
    Inline,
    /// `inline-block`.
    InlineBlock,
    /// `flex`.
    Flex,
    /// `grid`.
    Grid,
    /// `none`.
    None,
    /// `list-item`, an `li`'s default: a block with a marker
    /// (`list-style-type`) beside it.
    ListItem,
    /// A `table`'s default.
    Table,
    /// A `thead`'s default.
    TableHeaderGroup,
    /// A `tbody`'s default.
    TableRowGroup,
    /// A `tfoot`'s default.
    TableFooterGroup,
    /// A `tr`'s default.
    TableRow,
    /// A `th`'s or `td`'s default.
    TableCell,
    /// A `caption`'s default.
    TableCaption,
}

/// `position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// `static`.
    Static,
    /// `relative`.
    Relative,
    /// `absolute`.
    Absolute,
    /// `fixed`: repeated on every page, placed on the whole sheet.
    Fixed,
}

/// `overflow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    /// `visible`.
    Visible,
    /// `hidden`.
    Hidden,
}

/// `border-*-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderStyle {
    /// `none`.
    None,
    /// `solid`.
    Solid,
    /// `dashed`.
    Dashed,
    /// `dotted`.
    Dotted,
    /// `double`: two lines, each a third of the width.
    Double,
}

/// `flex-direction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexDirection {
    /// `row`.
    Row,
    /// `row-reverse`.
    RowReverse,
    /// `column`.
    Column,
    /// `column-reverse`.
    ColumnReverse,
}

/// `flex-wrap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlexWrap {
    /// `nowrap`.
    Nowrap,
    /// `wrap`.
    Wrap,
    /// `wrap-reverse`.
    WrapReverse,
}

/// `justify-content` and `align-content`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentAlign {
    /// `normal`.
    Normal,
    /// `flex-start`.
    Start,
    /// `flex-end`.
    End,
    /// `center`.
    Center,
    /// `space-between`.
    SpaceBetween,
    /// `space-around`.
    SpaceAround,
    /// `space-evenly`.
    SpaceEvenly,
    /// `stretch`.
    Stretch,
}

/// `align-items`, and `align-self` other than `auto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAlign {
    /// `normal`, which behaves as `stretch`.
    Normal,
    /// `flex-start`.
    Start,
    /// `flex-end`.
    End,
    /// `center`.
    Center,
    /// `baseline`.
    Baseline,
    /// `stretch`.
    Stretch,
}

/// `align-self`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfAlign {
    /// `auto`: the parent's `align-items`.
    Auto,
    /// Any other value.
    Item(ItemAlign),
}

/// One edge of a grid track's size.
#[derive(Clone, Debug, PartialEq)]
pub enum Breadth {
    /// A length.
    Length(Length),
    /// A share of the free space (`fr`).
    Fr(f32),
    /// `auto`.
    Auto,
    /// `min-content`.
    MinContent,
    /// `max-content`.
    MaxContent,
}

/// A grid track: its minimum and maximum size. `200px` is both, `1fr` is
/// `auto` to `1fr`, `minmax(0, 1fr)` is `0` to `1fr`.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// The minimum.
    pub min: Breadth,
    /// The maximum.
    pub max: Breadth,
}

/// `grid-template-columns` and `grid-template-rows`.
#[derive(Clone, Debug, PartialEq)]
pub enum Tracks {
    /// `none`: implicit tracks only.
    None,
    /// Explicit tracks, `repeat()` expanded.
    List(Vec<Track>),
}

/// `grid-column` and `grid-row`, as far as TreeFrame places items: in order,
/// spanning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridSpan {
    /// `auto`: one track.
    Auto,
    /// `span N / span N`.
    Span(u32),
    /// `1 / -1`: every explicit track.
    Full,
}

/// `font-weight`. Computed styles hold only `Weight`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    /// 1 to 1000.
    Weight(u16),
    /// `bolder` than the parent.
    Bolder,
    /// `lighter` than the parent.
    Lighter,
}

/// `font-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontStyle {
    /// `normal`.
    Normal,
    /// `italic`.
    Italic,
}

/// `text-align`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    /// `start`: the paragraph's start edge, left in left-to-right text.
    Start,
    /// `end`: its end edge.
    End,
    /// `left`.
    Left,
    /// `center`.
    Center,
    /// `right`.
    Right,
    /// `justify`.
    Justify,
}

/// CSS `direction`, which HTML's `dir` sets: the base direction of the
/// paragraphs inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// `ltr`.
    Ltr,
    /// `rtl`.
    Rtl,
}

pub(crate) const DIRECTION: &[(&str, Direction)] =
    &[("ltr", Direction::Ltr), ("rtl", Direction::Rtl)];

/// `text-decoration-line`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decoration {
    /// `underline`.
    pub underline: bool,
    /// `line-through`.
    pub line_through: bool,
}

/// `text-decoration-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorationStyle {
    /// `solid`.
    Solid,
    /// `double`: two lines.
    Double,
    /// `dotted`.
    Dotted,
    /// `dashed`.
    Dashed,
    /// `wavy`.
    Wavy,
}

/// `text-decoration-thickness`.
#[derive(Clone, Debug, PartialEq)]
pub enum DecorationThickness {
    /// `auto`: the font's.
    Auto,
    /// `from-font`: the font's.
    FromFont,
    /// A length (px once computed) or a percentage of 1em.
    Length(Length),
}

pub(crate) const DECORATION_STYLE: &[(&str, DecorationStyle)] = &[
    ("solid", DecorationStyle::Solid),
    ("double", DecorationStyle::Double),
    ("dotted", DecorationStyle::Dotted),
    ("dashed", DecorationStyle::Dashed),
    ("wavy", DecorationStyle::Wavy),
];

/// `text-decoration-thickness`: `auto`, `from-font` or a length.
pub(crate) fn decoration_thickness(text: &str) -> Result<DecorationThickness, String> {
    match text.trim() {
        "auto" => Ok(DecorationThickness::Auto),
        "from-font" => Ok(DecorationThickness::FromFont),
        other => non_negative(other).map(DecorationThickness::Length),
    }
}

/// `text-transform`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTransform {
    /// `none`.
    None,
    /// `uppercase`.
    Uppercase,
    /// `lowercase`.
    Lowercase,
    /// `capitalize`.
    Capitalize,
}

/// `vertical-align`: where an inline box sits on its line.
#[derive(Clone, Debug, PartialEq)]
pub enum VerticalAlign {
    /// `baseline`: its baseline on the parent's.
    Baseline,
    /// `top`: its top on the line box's.
    Top,
    /// `middle`: its middle half the parent's x-height above the parent's
    /// baseline.
    Middle,
    /// `bottom`: its bottom on the line box's.
    Bottom,
    /// `text-top`: its top on the top of the parent's font.
    TextTop,
    /// `text-bottom`: its bottom on the bottom of the parent's font.
    TextBottom,
    /// `sub`: lowered as for a subscript.
    Sub,
    /// `super`: raised as for a superscript.
    Super,
    /// A length (raised by it; px once computed) or a percentage of the
    /// box's own line height.
    Length(Length),
}

/// `text-overflow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextOverflow {
    /// `clip`.
    Clip,
    /// `ellipsis`.
    Ellipsis,
}

/// `white-space`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhiteSpace {
    /// `normal`.
    Normal,
    /// `nowrap`.
    Nowrap,
    /// `pre`.
    Pre,
    /// `pre-line`.
    PreLine,
    /// `pre-wrap`.
    PreWrap,
    /// `break-spaces`.
    BreakSpaces,
}

/// `overflow-wrap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowWrap {
    /// `normal`.
    Normal,
    /// `break-word`.
    BreakWord,
}

/// `z-index`: a box's place in its stacking context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZIndex {
    /// `auto`: no stacking context of its own.
    Auto,
    /// A whole number: a stacking context, painted in that order.
    Index(i32),
}

/// `z-index`: `auto` or a whole number.
pub(crate) fn z_index(text: &str) -> Result<ZIndex, String> {
    let text = text.trim();
    if text == "auto" {
        return Ok(ZIndex::Auto);
    }
    text.parse::<i32>()
        .map(ZIndex::Index)
        .map_err(|_| format!("\"{text}\" is not a z-index"))
}

/// `word-break`: where lines may break between letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordBreak {
    /// `normal`: at the usual break opportunities.
    Normal,
    /// `break-all`: between any two letters, as well.
    BreakAll,
    /// `keep-all`: never inside words, even in CJK text.
    KeepAll,
}

/// Line clamping (`line-clamp-*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineClamp {
    /// No clamp.
    None,
    /// At most this many lines, the last ending in an ellipsis.
    Lines(u32),
}

/// Where a linear gradient points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradientDirection {
    /// An angle in degrees, clockwise from "to top".
    Angle(f32),
    /// `to` a side or corner: `x` is -1 (left), 0 or 1 (right), `y` is -1
    /// (top), 0 or 1 (bottom).
    To {
        /// Horizontal.
        x: i8,
        /// Vertical.
        y: i8,
    },
}

/// The colour space a gradient blends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    /// sRGB.
    Srgb,
    /// Oklab, as Tailwind asks for.
    Oklab,
    /// Oklch, the shorter way round the hues.
    Oklch,
}

/// A gradient stop.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientStop {
    /// The colour.
    pub color: Color,
    /// Where it sits along the gradient, if given.
    pub position: Option<Length>,
}

/// A `linear-gradient()`.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    /// Its direction.
    pub direction: GradientDirection,
    /// The space it blends in.
    pub interpolation: Interpolation,
    /// Its stops, at least two.
    pub stops: Vec<GradientStop>,
    /// `repeating-linear-gradient()`.
    pub repeating: bool,
}

/// A `radial-gradient()`'s ending shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialShape {
    /// `circle`.
    Circle,
    /// `ellipse`.
    Ellipse,
}

/// How far a radial gradient's ending shape reaches (CSS Images 3 §3.2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialExtent {
    /// `closest-side`.
    ClosestSide,
    /// `closest-corner`.
    ClosestCorner,
    /// `farthest-side`.
    FarthestSide,
    /// `farthest-corner`, the default.
    FarthestCorner,
}

/// A radial gradient's size.
#[derive(Clone, Debug, PartialEq)]
pub enum RadialSize {
    /// An extent keyword.
    Extent(RadialExtent),
    /// A circle's radius (a length, never a percentage).
    Radius(Length),
    /// An ellipse's horizontal and vertical radii; percentages are of the
    /// gradient box's width and height.
    Radii(Length, Length),
}

/// One axis of a `<position>`: an offset from the start (left or top) or
/// from the end (right or bottom) of the box.
#[derive(Clone, Debug, PartialEq)]
pub struct PositionAxis {
    /// The offset; a percentage is of the box's size on this axis.
    pub offset: Length,
    /// Whether it is measured from the end.
    pub from_end: bool,
}

impl PositionAxis {
    /// `offset` from the start.
    pub const fn start(offset: Length) -> Self {
        Self {
            offset,
            from_end: false,
        }
    }

    /// The middle: 50% from the start.
    pub const CENTER: Self = Self::start(Length::Percent(50.0));
}

/// A `<position>`, as `at` gives a radial gradient's centre.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientCenter {
    /// Horizontal.
    pub x: PositionAxis,
    /// Vertical.
    pub y: PositionAxis,
}

impl GradientCenter {
    /// `center`.
    pub const CENTER: Self = Self {
        x: PositionAxis::CENTER,
        y: PositionAxis::CENTER,
    };
}

/// A `radial-gradient()`.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    /// Circle or ellipse.
    pub shape: RadialShape,
    /// How big.
    pub size: RadialSize,
    /// Its centre, in the gradient box.
    pub center: GradientCenter,
    /// The space it blends in.
    pub interpolation: Interpolation,
    /// Its stops, at least two.
    pub stops: Vec<GradientStop>,
    /// `repeating-radial-gradient()`.
    pub repeating: bool,
}

/// What comes before a `radial-gradient()`'s stops: what Tailwind keeps in
/// `--tw-gradient-position` for `bg-radial`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RadialPrelude {
    pub(crate) shape: RadialShape,
    pub(crate) size: RadialSize,
    pub(crate) center: GradientCenter,
    /// `in <space>`, if written.
    pub(crate) interpolation: Option<Interpolation>,
}

/// A `conic-gradient()` (CSS Images 4 §3.3).
#[derive(Clone, Debug, PartialEq)]
pub struct ConicGradient {
    /// Where it starts, in degrees clockwise from straight up.
    pub from: f32,
    /// Its centre, in the gradient box.
    pub center: GradientCenter,
    /// The space it blends in.
    pub interpolation: Interpolation,
    /// Its stops, at least two; a position is a percentage of a turn.
    pub stops: Vec<GradientStop>,
    /// `repeating-conic-gradient()`.
    pub repeating: bool,
}

/// One shadow of a `text-shadow` list (CSS Text Decoration 4 §4).
#[derive(Clone, Debug, PartialEq)]
pub struct TextShadow {
    /// How far right it is moved.
    pub x: Length,
    /// How far down it is moved.
    pub y: Length,
    /// The blur radius: twice the blur's standard deviation.
    pub blur: Length,
    /// Its colour.
    pub color: Color,
}

/// A `drop-shadow()` of a `filter` list (Filter Effects 1 §6.1).
#[derive(Clone, Debug, PartialEq)]
pub struct DropShadow {
    /// How far right it is moved.
    pub x: Length,
    /// How far down it is moved.
    pub y: Length,
    /// The blur's standard deviation, as `drop-shadow()` takes it: a
    /// `text-shadow` or `box-shadow` blur looks half as strong.
    pub deviation: Length,
    /// Its colour.
    pub color: Color,
}

/// One layer of a `background-image` or a `mask-image` list.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum LayerImage {
    /// `none` among other layers (`background-image` only).
    None,
    /// A linear gradient.
    Linear(LinearGradient),
    /// A radial gradient.
    Radial(RadialGradient),
    /// A conic gradient.
    Conic(ConicGradient),
    /// `url(…)`: an image, by its key in the render resources.
    Url(String),
}

impl LayerImage {
    /// The gradient's stops.
    pub(crate) fn stops(&self) -> &[GradientStop] {
        match self {
            Self::Linear(g) => &g.stops,
            Self::Radial(g) => &g.stops,
            Self::Conic(g) => &g.stops,
            Self::Url(_) | Self::None => &[],
        }
    }

    /// Whether it lets everything through where it lies: Tailwind's
    /// placeholder is `linear-gradient(#fff, #fff)`.
    pub fn is_opaque(&self) -> bool {
        !self.stops().is_empty()
            && self
                .stops()
                .iter()
                .all(|s| matches!(&s.color, Color::Ink(Ink::Rgb(c)) if c.a >= 1.0))
    }
}

/// `mask-composite`: how a mask layer meets those under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskComposite {
    /// `add`: what any layer shows.
    Add,
    /// `intersect`: only what every layer shows.
    Intersect,
}

/// `mask-mode`: what of a mask layer lets the box through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskMode {
    /// `match-source`: the alpha, for every image TreeFrame takes.
    MatchSource,
    /// `alpha`.
    Alpha,
    /// `luminance`: how light it is, times its alpha.
    Luminance,
}

/// `background-size` and `mask-size`.
#[derive(Clone, Debug, PartialEq)]
pub enum LayerSize {
    /// `cover`.
    Cover,
    /// `contain`.
    Contain,
    /// A width and height; `auto` keeps the image's proportions, or fills
    /// the area for a gradient.
    Lengths(LengthAuto, LengthAuto),
}

impl LayerSize {
    /// `auto`.
    pub const AUTO: Self = Self::Lengths(LengthAuto::Auto, LengthAuto::Auto);
}

/// How a layer's image repeats along one axis (CSS Backgrounds 3 §2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    /// `repeat`.
    Repeat,
    /// `no-repeat`.
    NoRepeat,
    /// `space`: as many whole images as fit, spread out.
    Space,
    /// `round`: resized until a whole number fits.
    Round,
}

/// `background-repeat` and `mask-repeat`, on each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerRepeat {
    /// Across.
    pub x: Repeat,
    /// Down.
    pub y: Repeat,
}

impl LayerRepeat {
    /// `repeat`.
    pub const BOTH: Self = Self {
        x: Repeat::Repeat,
        y: Repeat::Repeat,
    };
}

/// The box of the element that `background-origin`, `background-clip`,
/// `mask-origin` and `mask-clip` name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerBox {
    /// `border-box`.
    Border,
    /// `padding-box`.
    Padding,
    /// `content-box`.
    Content,
    /// `no-clip` (`mask-clip` only).
    NoClip,
    /// `text`: the text inside (`background-clip` only).
    Text,
}

/// `isolation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Isolation {
    /// `auto`.
    Auto,
    /// `isolate`: blending inside stops at the element.
    Isolate,
}

/// `scale`, as factors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// Horizontal.
    pub x: f32,
    /// Vertical.
    pub y: f32,
}

/// `box-sizing`: what `width` and `height` (and their minimums and maximums)
/// measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxSizing {
    /// `content-box`: the content alone; padding and borders add to it.
    ContentBox,
    /// `border-box`: the whole box, padding and borders included.
    BorderBox,
}

pub(crate) const BOX_SIZING: &[(&str, BoxSizing)] = &[
    ("content-box", BoxSizing::ContentBox),
    ("border-box", BoxSizing::BorderBox),
];

/// `list-style-type`: the marker beside a `list-item` box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListStyleType {
    /// `none`: no marker.
    None,
    /// `disc`: a filled circle.
    Disc,
    /// `circle`: a hollow circle.
    Circle,
    /// `square`: a filled square.
    Square,
    /// `decimal`: 1, 2, 3.
    Decimal,
    /// `lower-alpha`: a, b, c, …, z, aa.
    LowerAlpha,
    /// `upper-alpha`: A, B, C.
    UpperAlpha,
    /// `lower-roman`: i, ii, iii.
    LowerRoman,
    /// `upper-roman`: I, II, III.
    UpperRoman,
}

pub(crate) const LIST_STYLE_TYPE: &[(&str, ListStyleType)] = &[
    ("none", ListStyleType::None),
    ("disc", ListStyleType::Disc),
    ("circle", ListStyleType::Circle),
    ("square", ListStyleType::Square),
    ("decimal", ListStyleType::Decimal),
    ("lower-alpha", ListStyleType::LowerAlpha),
    ("lower-latin", ListStyleType::LowerAlpha),
    ("upper-alpha", ListStyleType::UpperAlpha),
    ("upper-latin", ListStyleType::UpperAlpha),
    ("lower-roman", ListStyleType::LowerRoman),
    ("upper-roman", ListStyleType::UpperRoman),
];

impl ListStyleType {
    /// The text of the `n`th item's marker, its suffix included (`"3. "`);
    /// `None` for the drawn ones and `none`. Outside its range a system
    /// falls back to decimal, as CSS Counter Styles 3 has it.
    pub fn text(self, n: u32) -> Option<String> {
        let alpha = |first: u8| {
            let mut digits = Vec::new();
            let mut n = n;
            while n > 0 {
                n -= 1;
                digits.push(char::from(first + (n % 26) as u8));
                n /= 26;
            }
            digits.iter().rev().collect::<String>()
        };
        let roman = || {
            const PARTS: [(u32, &str); 13] = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut left = if n < 4000 { n } else { 0 };
            let mut out = String::new();
            for (value, digits) in PARTS {
                while left >= value {
                    left -= value;
                    out.push_str(digits);
                }
            }
            out
        };
        let number = match self {
            Self::None | Self::Disc | Self::Circle | Self::Square => return None,
            Self::Decimal => String::new(),
            Self::LowerAlpha => alpha(b'a'),
            Self::UpperAlpha => alpha(b'A'),
            Self::LowerRoman => roman(),
            Self::UpperRoman => roman().to_uppercase(),
        };
        Some(if number.is_empty() {
            format!("{n}. ")
        } else {
            format!("{number}. ")
        })
    }
}

/// `list-style-position`: only `outside`, beside the box; `inside` is
/// `ERR_TREEFRAME_UNSUPPORTED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListStylePosition {
    /// `outside`.
    Outside,
}

/// `border-collapse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderCollapse {
    /// `separate`: each cell has its own borders, `border-spacing` apart.
    Separate,
    /// `collapse`: neighbouring borders merge into one, the widest winning.
    Collapse,
}

/// `caption-side`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionSide {
    /// `top`: above its table.
    Top,
    /// `bottom`: below it.
    Bottom,
}

/// `table-layout`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableLayout {
    /// `auto`: columns as wide as their content asks.
    Auto,
    /// `fixed`: columns from the first row's widths alone.
    Fixed,
}

/// `border-spacing`: between cells, and between them and the table's
/// edges, in the separate model.
#[derive(Clone, Debug, PartialEq)]
pub struct BorderSpacing {
    /// Horizontal.
    pub x: Length,
    /// Vertical.
    pub y: Length,
}

pub(crate) const BORDER_COLLAPSE: &[(&str, BorderCollapse)] = &[
    ("separate", BorderCollapse::Separate),
    ("collapse", BorderCollapse::Collapse),
];
pub(crate) const CAPTION_SIDE: &[(&str, CaptionSide)] =
    &[("top", CaptionSide::Top), ("bottom", CaptionSide::Bottom)];
pub(crate) const TABLE_LAYOUT: &[(&str, TableLayout)] =
    &[("auto", TableLayout::Auto), ("fixed", TableLayout::Fixed)];

pub(crate) fn border_spacing(text: &str) -> Result<BorderSpacing, String> {
    let one = |t: &str| non_negative(t);
    match words(text).as_slice() {
        [both] => {
            let v = one(both)?;
            Ok(BorderSpacing { x: v.clone(), y: v })
        }
        [x, y] => Ok(BorderSpacing {
            x: one(x)?,
            y: one(y)?,
        }),
        _ => Err(format!("\"{}\" is not a border spacing", text.trim())),
    }
}

/// `translate`.
#[derive(Clone, Debug, PartialEq)]
pub struct Translate {
    /// Horizontal; a percentage is of the box's own width.
    pub x: Length,
    /// Vertical; a percentage is of the box's own height.
    pub y: Length,
}

/// `mix-blend-mode` and `background-blend-mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// `object-fit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFit {
    /// `fill`.
    Fill,
    /// `contain`.
    Contain,
    /// `cover`.
    Cover,
}

/// `break-before` and `break-after`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BreakBetween {
    Auto,
    Avoid,
    AvoidPage,
    Page,
    Left,
    Right,
    /// The next page is a right page in a left-to-right document, a left
    /// page in a right-to-left one (`style` objects only: Tailwind has no
    /// class for it).
    Recto,
    /// The opposite of [`Recto`](Self::Recto).
    Verso,
    Column,
    All,
}

/// `box-decoration-break`: how a box broken across pages or lines draws its
/// pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxDecorationBreak {
    /// Each piece is a slice of the whole box: no border, padding or
    /// rounded corners where it is cut.
    Slice,
    /// Each piece is a whole box, with its own border, padding, rounded
    /// corners and background, which take room at every cut.
    Clone,
}

/// `break-inside`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BreakInside {
    Auto,
    Avoid,
    AvoidPage,
    AvoidColumn,
}

// ---- Parsing ----------------------------------------------------------------

/// Splits on whitespace outside parentheses and quotes.
pub(crate) fn words(text: &str) -> Vec<&str> {
    split_top(text, |c| c.is_ascii_whitespace())
}

/// Splits on commas outside parentheses and quotes, trimming each part.
pub(crate) fn commas(text: &str) -> Vec<&str> {
    split_top(text, |c| c == ',')
        .into_iter()
        .map(str::trim)
        .collect()
}

fn split_top(text: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '(' => depth += 1,
            None if c == ')' => depth -= 1,
            None if depth == 0 && at(c) => {
                if let Some(part) = text.get(start..i)
                    && !part.trim().is_empty()
                {
                    parts.push(part);
                }
                start = i + c.len_utf8();
            }
            None => {}
        }
    }
    if let Some(part) = text.get(start..)
        && !part.trim().is_empty()
    {
        parts.push(part);
    }
    parts
}

/// `name(args)` as `(name, args)`, the name lowercased.
pub(crate) fn function(text: &str) -> Option<(String, &str)> {
    let text = text.trim();
    let open = text.find('(')?;
    let name = text.get(..open)?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let args = text.get(open + 1..)?.strip_suffix(')')?;
    Some((name.to_ascii_lowercase(), args))
}

/// A CSS number: sign, digits, point, exponent; finite.
pub(crate) fn number(text: &str) -> Option<f32> {
    if let Some(value) = math(text) {
        return match value {
            Ok(Value::Number(n)) => Some(n),
            _ => None,
        };
    }
    literal(text)
}

fn literal(text: &str) -> Option<f32> {
    let text = text.trim();
    let valid = !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'))
        && text.bytes().any(|b| b.is_ascii_digit());
    if !valid {
        return None;
    }
    text.parse::<f32>().ok().filter(|n| n.is_finite())
}

/// Splits `12.5px` into `(12.5, "px")`.
pub(crate) fn dimension(text: &str) -> Option<(f32, &str)> {
    let text = text.trim();
    let split = text
        .char_indices()
        .find(|&(i, c)| {
            c.is_ascii_alphabetic() && !(matches!(c, 'e' | 'E') && exponent_at(text, i)) || c == '%'
        })
        .map_or(text.len(), |(i, _)| i);
    let digits = text.get(..split)?;
    if digits.ends_with(char::is_whitespace) {
        return None;
    }
    let value = literal(digits)?;
    Some((value, text.get(split..)?))
}

/// Whether the `e` at `i` is an exponent (`1e3`), not a unit (`1em`).
fn exponent_at(text: &str, i: usize) -> bool {
    let next = text.get(i + 1..).and_then(|rest| rest.chars().next());
    let prev_digit = text
        .get(..i)
        .and_then(|before| before.chars().last())
        .is_some_and(|c| c.is_ascii_digit() || c == '.');
    prev_digit
        && match next {
            Some(c) if c.is_ascii_digit() => true,
            Some('+' | '-') => text
                .get(i + 2..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(|c| c.is_ascii_digit()),
            _ => false,
        }
}

/// A length or percentage. Unitless 0 is 0 px.
pub(crate) fn length(text: &str) -> Result<Length, String> {
    let fail = || format!("\"{}\" is not a length", text.trim());
    if let Some(value) = math(text) {
        return match value? {
            Value::Length(length) => Ok(length),
            _ => Err(fail()),
        };
    }
    let (value, unit) = dimension(text).ok_or_else(fail)?;
    Ok(match unit.to_ascii_lowercase().as_str() {
        "" if value == 0.0 => Length::Px(0.0),
        "px" => Length::Px(value),
        "rem" => Length::Px(value * PX_PER_REM),
        "em" => Length::Em(value),
        "%" => Length::Percent(value),
        "vw" | "dvw" | "svw" | "lvw" => Length::Vw(value),
        "vh" | "dvh" | "svh" | "lvh" => Length::Vh(value),
        "in" => Length::Px(value * PX_PER_IN),
        "cm" => Length::Px(value * PX_PER_IN / 2.54),
        "mm" => Length::Px(value * PX_PER_IN / 25.4),
        "q" => Length::Px(value * PX_PER_IN / 101.6),
        "pt" => Length::Px(value * PX_PER_IN / 72.0),
        "pc" => Length::Px(value * PX_PER_IN / 6.0),
        _ => return Err(fail()),
    })
}

/// A length that must not be negative.
pub(crate) fn non_negative(text: &str) -> Result<Length, String> {
    let value = length(text)?;
    // Out of range, a math function gives the nearest value in range (CSS
    // Values 4 §10.12).
    if is_math(text) {
        return Ok(value.floored());
    }
    if value.is_negative() {
        return Err(format!("\"{}\" must not be negative", text.trim()));
    }
    Ok(value)
}

#[cfg(feature = "tailwind")]
/// `value`, if it is not negative.
pub(crate) fn non_negative_length(value: Length) -> Result<Length, String> {
    if value.is_negative() {
        return Err("a length must not be negative".into());
    }
    Ok(match value {
        Length::Calc(c) => c.floored(),
        other => other,
    })
}

#[cfg(feature = "tailwind")]
/// A length, negated if `negative`.
pub(crate) fn signed(value: Length, negative: bool) -> Length {
    if negative { value.times(-1.0) } else { value }
}

/// An angle, in degrees.
pub(crate) fn angle(text: &str) -> Result<f32, String> {
    let fail = || format!("\"{}\" is not an angle", text.trim());
    if let Some(value) = math(text) {
        return match value? {
            Value::Angle(degrees) => Ok(degrees),
            _ => Err(fail()),
        };
    }
    let (value, unit) = dimension(text).ok_or_else(fail)?;
    Ok(match unit.to_ascii_lowercase().as_str() {
        "deg" => value,
        "" if value == 0.0 => 0.0,
        "turn" => value * 360.0,
        "rad" => value.to_degrees(),
        "grad" => value * 0.9,
        _ => return Err(fail()),
    })
}

/// A number or a percentage, as a fraction (`50%` is 0.5).
pub(crate) fn number_or_percent(text: &str) -> Result<f32, String> {
    let fail = || format!("\"{}\" is not a number or a percentage", text.trim());
    if let Some(value) = math(text) {
        return match value? {
            Value::Number(n) => Ok(n),
            Value::Length(Length::Percent(p)) => Ok(p / 100.0),
            _ => Err(fail()),
        };
    }
    let (value, unit) = dimension(text).ok_or_else(fail)?;
    match unit {
        "" => Ok(value),
        "%" => Ok(value / 100.0),
        _ => Err(fail()),
    }
}

pub(crate) fn size(text: &str) -> Result<Size, String> {
    Ok(match text.trim() {
        "auto" => Size::Auto,
        "none" => Size::None,
        "min-content" => Size::MinContent,
        "max-content" => Size::MaxContent,
        "fit-content" => Size::FitContent,
        other => Size::Length(non_negative(other)?),
    })
}

pub(crate) fn length_auto(text: &str) -> Result<LengthAuto, String> {
    Ok(match text.trim() {
        "auto" => LengthAuto::Auto,
        other => LengthAuto::Length(length(other)?),
    })
}

pub(crate) fn radius(text: &str) -> Result<Radius, String> {
    let text = text.trim();
    if text == "calc(infinity * 1px)" {
        return Ok(Radius::Full);
    }
    Ok(Radius::Length(non_negative(text)?))
}

pub(crate) fn line_height(text: &str) -> Result<LineHeight, String> {
    let text = text.trim();
    if text == "normal" {
        return Ok(LineHeight::Normal);
    }
    if let Some(value) = number(text) {
        if is_math(text) {
            return Ok(LineHeight::Number(value.max(0.0)));
        }
        if value < 0.0 {
            return Err(format!("\"{text}\" must not be negative"));
        }
        return Ok(LineHeight::Number(value));
    }
    Ok(LineHeight::Length(non_negative(text)?))
}

/// A colour: anything `otf-2d-engine-draw` parses, `currentcolor`,
/// `inherit`, or `color-mix(in oklab, <colour> <percentage>, transparent)`.
/// Reads SVG's `fill` or `stroke`: `none` (as transparent) or a CSS colour,
/// `currentColor` included.
///
/// # Errors
///
/// Why the text is neither.
pub fn svg_paint(text: &str) -> Result<Color, String> {
    if text.trim() == "none" {
        return Ok(Color::transparent());
    }
    color(text)
}

/// `stroke-width`: a length, or a bare number of px (user units).
pub(crate) fn stroke_width(text: &str) -> Result<Length, String> {
    match number(text.trim()) {
        Some(n) if n < 0.0 && !is_math(text) => Err(format!("\"{text}\" must not be negative")),
        Some(n) if n < 0.0 => Ok(Length::ZERO),
        Some(n) => Ok(Length::Px(n)),
        None => non_negative(text),
    }
}

pub(crate) fn color(text: &str) -> Result<Color, String> {
    let text = text.trim();
    match text.to_ascii_lowercase().as_str() {
        "currentcolor" => return Ok(Color::CurrentColor(1.0)),
        "inherit" => return Ok(Color::Inherit),
        _ => {}
    }
    if let Some((name, args)) = function(text)
        && name == "color-mix"
    {
        let parts = commas(args);
        let [space, mixed, other] = parts.as_slice() else {
            return Err(format!("\"{text}\" is not a colour TreeFrame mixes"));
        };
        if !space.eq_ignore_ascii_case("in oklab") || !other.eq_ignore_ascii_case("transparent") {
            return Err(format!("\"{text}\" is not a colour TreeFrame mixes"));
        }
        let mixed_words = words(mixed);
        let (base, share) = match mixed_words.split_last() {
            Some((last, rest)) if last.ends_with('%') && !rest.is_empty() => {
                (rest.join(" "), number_or_percent(last)?)
            }
            _ => return Err(format!("\"{text}\" is not a colour TreeFrame mixes")),
        };
        return color(&base)?.with_alpha(share.clamp(0.0, 1.0));
    }
    // The one relative colour Tailwind writes, for `shadow-md/50`.
    if let Some((name, args)) = function(text)
        && name == "oklab"
        && let Some(relative) = args.trim().strip_prefix("from ")
    {
        let Some((base, alpha)) = relative.rsplit_once(" l a b / ") else {
            return Err(format!("\"{text}\" is not a colour TreeFrame derives"));
        };
        return color(base)?.at_alpha(number_or_percent(alpha)?.clamp(0.0, 1.0));
    }
    parse_color(text)
        .map(Color::Ink)
        .map_err(|e| format!("\"{text}\" is not a colour ({e})"))
}

/// `box-shadow` as written: every shadow of the list, or none.
pub(crate) fn shadow_list(text: &str) -> Result<Vec<BoxShadow>, String> {
    if text.trim().eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    let list: Vec<BoxShadow> = commas(text)
        .into_iter()
        .map(shadow)
        .collect::<Result<_, _>>()?;
    if list.is_empty() {
        return Err("a shadow list is empty".into());
    }
    Ok(list)
}

/// `box-shadow`, without the shadows that paint nothing.
pub(crate) fn box_shadow(text: &str) -> Result<Vec<BoxShadow>, String> {
    shadow_list(text).map(visible_shadows)
}

/// Drops fully transparent shadows: Tailwind's placeholder is `0 0 #0000`.
pub(crate) fn visible_shadows(mut list: Vec<BoxShadow>) -> Vec<BoxShadow> {
    list.retain(|s| {
        !s.color.is_transparent() && !matches!(s.color, Color::CurrentColor(a) if a <= 0.0)
    });
    list
}

/// `<color>? && [<length>{2} <length [0,∞]>? <length>?] && inset?`.
fn shadow(text: &str) -> Result<BoxShadow, String> {
    let fail = |why: &str| format!("shadow \"{text}\": {why}");
    let mut lengths: Vec<Length> = Vec::new();
    let mut ended = false;
    let (mut ink, mut inset) = (None, false);
    for word in words(text) {
        if let Ok(value) = length(word) {
            if ended || lengths.len() == 4 {
                return Err(fail("it takes 2 to 4 lengths, side by side"));
            }
            if value.has_percent() {
                return Err(fail("a shadow takes lengths, not percentages"));
            }
            lengths.push(value);
            continue;
        }
        ended = !lengths.is_empty();
        if word.eq_ignore_ascii_case("inset") {
            if inset {
                return Err(fail("`inset` is there twice"));
            }
            inset = true;
        } else if ink.is_none() {
            ink = Some(match color(word).map_err(|why| fail(&why))? {
                c @ (Color::Ink(Ink::Rgb(_)) | Color::CurrentColor(_)) => c,
                _ => return Err(fail(&format!("it cannot be painted in \"{word}\""))),
            });
        } else {
            return Err(fail("it has two colours"));
        }
    }
    let (x, y, blur, spread) = match lengths.as_slice() {
        [x, y] => (x.clone(), y.clone(), Length::ZERO, Length::ZERO),
        [x, y, blur] => (x.clone(), y.clone(), blur.clone(), Length::ZERO),
        [x, y, blur, spread] => (x.clone(), y.clone(), blur.clone(), spread.clone()),
        _ => return Err(fail("it needs two lengths or more")),
    };
    if blur.is_negative() {
        return Err(fail("a blur must not be negative"));
    }
    Ok(BoxShadow {
        x,
        y,
        blur,
        spread,
        color: ink.unwrap_or(Color::CurrentColor(1.0)),
        inset,
    })
}

/// `text-shadow` as written: every shadow of the list, or none.
pub(crate) fn text_shadow_list(text: &str) -> Result<Vec<TextShadow>, String> {
    shadow_list(text)?
        .into_iter()
        .map(|s| match (s.inset, s.spread) {
            (false, Length::Px(0.0)) => Ok(TextShadow {
                x: s.x,
                y: s.y,
                blur: s.blur,
                color: s.color,
            }),
            _ => Err(format!(
                "text-shadow \"{}\": it has no spread and no `inset`",
                text.trim()
            )),
        })
        .collect()
}

/// `text-shadow`, without the shadows that paint nothing.
pub(crate) fn text_shadow(text: &str) -> Result<Vec<TextShadow>, String> {
    text_shadow_list(text).map(visible_text_shadows)
}

pub(crate) fn visible_text_shadows(mut list: Vec<TextShadow>) -> Vec<TextShadow> {
    list.retain(|s| visible(&s.color));
    list
}

fn visible(color: &Color) -> bool {
    !color.is_transparent() && !matches!(color, Color::CurrentColor(a) if *a <= 0.0)
}

/// The arguments of one `drop-shadow()`.
pub(crate) fn drop_shadow(args: &str) -> Result<DropShadow, String> {
    match text_shadow_list(args)?.as_slice() {
        [s] => Ok(DropShadow {
            x: s.x.clone(),
            y: s.y.clone(),
            deviation: s.blur.clone(),
            color: s.color.clone(),
        }),
        _ => Err(format!("drop-shadow({args}): it takes one shadow")),
    }
}

/// `filter`: `drop-shadow()`s, or `none`.
pub(crate) fn filter(text: &str) -> Result<Vec<DropShadow>, String> {
    let text = text.trim();
    // Tailwind's `drop-shadow-none` leaves the list empty.
    if text.is_empty() || text.eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    for word in words(text) {
        match function(word) {
            Some((name, args)) if name == "drop-shadow" => list.push(drop_shadow(args)?),
            _ => {
                return Err(format!(
                    "filter \"{word}\" (TreeFrame has only drop-shadow())"
                ));
            }
        }
    }
    Ok(visible_drop_shadows(list))
}

pub(crate) fn visible_drop_shadows(mut list: Vec<DropShadow>) -> Vec<DropShadow> {
    list.retain(|s| visible(&s.color));
    list
}

/// The most layers a background or a mask has: Tailwind's mask classes make
/// six.
const MAX_LAYERS: usize = 16;

/// `one` of each layer in the comma list of `property`.
fn layers<T>(
    property: &str,
    text: &str,
    one: impl Fn(&str) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let parts = commas(text);
    if parts.is_empty() || parts.len() > MAX_LAYERS {
        return Err(format!("{property} takes 1 to {MAX_LAYERS} layers"));
    }
    parts.into_iter().map(one).collect()
}

/// The key in a `url(…)`, its quotes left out.
fn url(property: &str, text: &str) -> Option<Result<String, String>> {
    let (name, key) = function(text)?;
    if name != "url" {
        return None;
    }
    let key = key.trim();
    let key = ['"', '\'']
        .iter()
        .find_map(|q| key.strip_prefix(*q)?.strip_suffix(*q))
        .unwrap_or(key);
    Some(if key.is_empty() {
        Err(format!("{property} url() names no image"))
    } else {
        Ok(key.to_owned())
    })
}

/// `background-image`: none is an empty list.
pub(crate) fn background_image(text: &str) -> Result<Vec<LayerImage>, String> {
    const NAME: &str = "background-image";
    if text.trim() == "none" {
        return Ok(Vec::new());
    }
    layers(NAME, text, |part| match part {
        "none" => Ok(LayerImage::None),
        _ => layer_image(NAME, part),
    })
}

/// `mask-image`.
pub(crate) fn mask_image(text: &str) -> Result<Vec<LayerImage>, String> {
    const NAME: &str = "mask-image";
    if text.trim().eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    layers(NAME, text, |part| match part {
        "none" => Err("mask-image: `none` stands alone, not in a list".to_owned()),
        _ => layer_image(NAME, part),
    })
}

/// `background-size`.
pub(crate) fn background_size(text: &str) -> Result<Vec<LayerSize>, String> {
    layers("background-size", text, |t| {
        layer_size("background-size", t)
    })
}

/// `mask-size`.
pub(crate) fn mask_size(text: &str) -> Result<LayerSize, String> {
    layer_size("mask-size", text)
}

fn layer_size(property: &str, text: &str) -> Result<LayerSize, String> {
    let one = |word: &str| -> Result<LengthAuto, String> {
        if word == "auto" {
            Ok(LengthAuto::Auto)
        } else {
            non_negative(word).map(LengthAuto::Length)
        }
    };
    match words(text).as_slice() {
        ["cover"] => Ok(LayerSize::Cover),
        ["contain"] => Ok(LayerSize::Contain),
        [w] => Ok(LayerSize::Lengths(one(w)?, LengthAuto::Auto)),
        [w, h] => Ok(LayerSize::Lengths(one(w)?, one(h)?)),
        _ => Err(format!("{property} \"{}\"", text.trim())),
    }
}

/// `background-position`.
pub(crate) fn background_position(text: &str) -> Result<Vec<GradientCenter>, String> {
    layers("background-position", text, |part| {
        // Only backgrounds take three values: one side has no offset.
        let all = words(part);
        let [a, b, c] = all.as_slice() else {
            return position(part);
        };
        let side = |w: &str| matches!(w, "left" | "right" | "top" | "bottom");
        let first = if side(b) || *b == "center" { 1 } else { 2 };
        let full = if first == 1 {
            // `center top 10px` keeps its keyword without an offset.
            [*a, if *a == "center" { "" } else { "0px" }, b, c]
        } else {
            [*a, b, c, if *c == "center" { "" } else { "0px" }]
        };
        three_values(full).ok_or_else(|| format!("\"{part}\" is not a position"))
    })
}

/// A position of two sides, each with its offset; `center` has none.
fn three_values([k1, o1, k2, o2]: [&str; 4]) -> Option<GradientCenter> {
    let edge = |keyword: &str, offset: &str, horizontal: bool| {
        let base = axis_value(keyword, horizontal)?;
        match (keyword, offset) {
            ("center", "") => Some(base),
            ("left" | "right" | "top" | "bottom", o) if !o.is_empty() => Some(PositionAxis {
                offset: length(o).ok()?,
                from_end: base.from_end,
            }),
            _ => None,
        }
    };
    let vertical = |k: &str| matches!(k, "top" | "bottom");
    let horizontal = |k: &str| matches!(k, "left" | "right");
    let ((kx, ox), (ky, oy)) = if vertical(k1) || horizontal(k2) {
        ((k2, o2), (k1, o1))
    } else {
        ((k1, o1), (k2, o2))
    };
    Some(GradientCenter {
        x: edge(kx, ox, true)?,
        y: edge(ky, oy, false)?,
    })
}

/// `background-repeat`.
pub(crate) fn background_repeat(text: &str) -> Result<Vec<LayerRepeat>, String> {
    layers("background-repeat", text, |t| {
        layer_repeat("background-repeat", t)
    })
}

/// `mask-repeat`.
pub(crate) fn mask_repeat(text: &str) -> Result<LayerRepeat, String> {
    layer_repeat("mask-repeat", text)
}

fn layer_repeat(property: &str, text: &str) -> Result<LayerRepeat, String> {
    let one = |word: &str| keyword(word, REPEAT, property);
    let (x, y) = match words(text).as_slice() {
        ["repeat-x"] => (Repeat::Repeat, Repeat::NoRepeat),
        ["repeat-y"] => (Repeat::NoRepeat, Repeat::Repeat),
        [both] => (one(both)?, one(both)?),
        [x, y] => (one(x)?, one(y)?),
        _ => return Err(format!("{property} \"{}\"", text.trim())),
    };
    Ok(LayerRepeat { x, y })
}

const REPEAT: &[(&str, Repeat)] = &[
    ("repeat", Repeat::Repeat),
    ("no-repeat", Repeat::NoRepeat),
    ("space", Repeat::Space),
    ("round", Repeat::Round),
];

/// `background-origin`.
pub(crate) fn background_origin(text: &str) -> Result<Vec<LayerBox>, String> {
    layers("background-origin", text, |t| {
        keyword(t, MASK_ORIGIN, "background-origin")
    })
}

/// `background-clip`.
pub(crate) fn background_clip(text: &str) -> Result<Vec<LayerBox>, String> {
    layers("background-clip", text, |t| match t {
        "text" => Ok(LayerBox::Text),
        _ => keyword(t, MASK_ORIGIN, "background-clip"),
    })
}

/// What the `background` shorthand sets (CSS Backgrounds 3 §2.10): every
/// property of it, those left out to their initial values.
#[derive(Debug)]
pub(crate) struct Background {
    pub(crate) color: Color,
    pub(crate) image: Vec<LayerImage>,
    pub(crate) position: Vec<GradientCenter>,
    pub(crate) size: Vec<LayerSize>,
    pub(crate) repeat: Vec<LayerRepeat>,
    pub(crate) origin: Vec<LayerBox>,
    pub(crate) clip: Vec<LayerBox>,
}

pub(crate) fn background(text: &str) -> Result<Background, String> {
    let mut out = Background {
        color: Color::transparent(),
        image: Vec::new(),
        position: Vec::new(),
        size: Vec::new(),
        repeat: Vec::new(),
        origin: Vec::new(),
        clip: Vec::new(),
    };
    let parts = commas(text);
    let last = parts.len().saturating_sub(1);
    if parts.is_empty() || parts.len() > MAX_LAYERS {
        return Err(format!("background takes 1 to {MAX_LAYERS} layers"));
    }
    for (i, part) in parts.iter().enumerate() {
        // `/` needs no spaces around it.
        let mut all = Vec::new();
        for word in words(part) {
            match word.split_once('/') {
                Some((a, b)) if !word.contains('(') => {
                    all.extend([a, "/", b].into_iter().filter(|w| !w.is_empty()));
                }
                _ => all.push(word),
            }
        }
        let (mut image, mut repeat, mut color) = (None, Vec::new(), None);
        let (mut at, mut size, mut boxes) = (Vec::new(), Vec::new(), Vec::new());
        let mut sizing = false;
        let is_repeat = |w: &str| layer_repeat("", w).is_ok();
        for word in all {
            let is_size =
                matches!(word, "cover" | "contain" | "auto") || non_negative(word).is_ok();
            if word == "/" && !at.is_empty() && !sizing {
                sizing = true;
            } else if sizing && is_size && size.len() < 2 {
                size.push(word);
            } else if image.is_none() && (word == "none" || word.contains("gradient(")) {
                image = Some(match word {
                    "none" => LayerImage::None,
                    _ => layer_image("background-image", word)?,
                });
            } else if image.is_none() && function(word).is_some_and(|(name, _)| name == "url") {
                image = Some(layer_image("background-image", word)?);
            } else if is_repeat(word) && repeat.len() < 2 {
                repeat.push(word);
            } else if word == "scroll" || word == "local" {
                // Nothing scrolls.
            } else if let Ok(part) = background_clip(word)
                && boxes.len() < 2
            {
                boxes.extend(part);
            } else if !sizing && (axis_value(word, true).or(axis_value(word, false))).is_some() {
                at.push(word);
            } else if color.is_none() && i == last {
                color = Some(self::color(word)?);
            } else {
                return Err(format!("background \"{}\"", part.trim()));
            }
        }
        if sizing && size.is_empty() {
            return Err(format!(
                "background \"{}\" has no size after /",
                part.trim()
            ));
        }
        if let Some(color) = color {
            out.color = color;
        }
        out.image.push(image.unwrap_or(LayerImage::None));
        let start = PositionAxis::start(Length::Percent(0.0));
        out.position.push(if at.is_empty() {
            GradientCenter {
                x: start.clone(),
                y: start,
            }
        } else {
            background_position(&at.join(" "))?
                .pop()
                .unwrap_or(GradientCenter::CENTER)
        });
        out.size.push(if size.is_empty() {
            LayerSize::AUTO
        } else {
            layer_size("background-size", &size.join(" "))?
        });
        out.repeat.push(if repeat.is_empty() {
            LayerRepeat::BOTH
        } else {
            layer_repeat("background-repeat", &repeat.join(" "))?
        });
        // One box is both, two are the origin and the clip; `text` only clips.
        let (origin, clip) = match boxes.as_slice() {
            [] => (LayerBox::Padding, LayerBox::Border),
            [LayerBox::Text] => (LayerBox::Padding, LayerBox::Text),
            [LayerBox::Text, one] => (*one, LayerBox::Text),
            [one] => (*one, *one),
            [one, two, ..] => (*one, *two),
        };
        out.origin.push(origin);
        out.clip.push(clip);
    }
    if out.image.iter().all(|i| *i == LayerImage::None) {
        out.image.clear();
    }
    Ok(out)
}

/// A font family list, names unquoted.
pub(crate) fn font_family(text: &str) -> Result<Vec<String>, String> {
    let mut families = Vec::new();
    for part in commas(text) {
        let name = if let Some(quoted) = part
            .strip_prefix('"')
            .and_then(|p| p.strip_suffix('"'))
            .or_else(|| part.strip_prefix('\'').and_then(|p| p.strip_suffix('\'')))
        {
            quoted.to_owned()
        } else {
            words(part).join(" ")
        };
        if name.is_empty() {
            return Err(format!("\"{text}\" has an empty font family"));
        }
        families.push(name);
    }
    if families.is_empty() {
        return Err("no font family".into());
    }
    Ok(families)
}

pub(crate) fn font_weight(text: &str) -> Result<FontWeight, String> {
    Ok(match text.trim() {
        "normal" => FontWeight::Weight(400),
        "bold" => FontWeight::Weight(700),
        "bolder" => FontWeight::Bolder,
        "lighter" => FontWeight::Lighter,
        other => match number(other) {
            Some(w) if (1.0..=1000.0).contains(&w) && w.fract() == 0.0 => {
                FontWeight::Weight(w as u16)
            }
            _ => return Err(format!("\"{other}\" is not a font weight from 1 to 1000")),
        },
    })
}

fn breadth(text: &str) -> Result<Breadth, String> {
    let text = text.trim();
    Ok(match text {
        "auto" => Breadth::Auto,
        "min-content" => Breadth::MinContent,
        "max-content" => Breadth::MaxContent,
        _ => match dimension(text) {
            Some((value, "fr")) if value >= 0.0 => Breadth::Fr(value),
            _ => Breadth::Length(non_negative(text)?),
        },
    })
}

fn track(text: &str) -> Result<Track, String> {
    if let Some((name, args)) = function(text)
        && !is_math(text)
    {
        if name != "minmax" {
            return Err(format!("\"{text}\" is not a grid track"));
        }
        let [min, max] = commas(args)[..] else {
            return Err(format!("\"{text}\" is not a grid track"));
        };
        return Ok(Track {
            min: breadth(min)?,
            max: breadth(max)?,
        });
    }
    let value = breadth(text)?;
    Ok(match value {
        Breadth::Fr(_) => Track {
            min: Breadth::Auto,
            max: value,
        },
        _ => Track {
            min: value.clone(),
            max: value,
        },
    })
}

/// The most tracks a template may expand to.
const MAX_TRACKS: usize = 1000;

pub(crate) fn tracks(text: &str) -> Result<Tracks, String> {
    let text = text.trim();
    if text == "none" {
        return Ok(Tracks::None);
    }
    let mut list = Vec::new();
    for word in words(text) {
        match function(word) {
            Some((name, args)) if name == "repeat" => {
                let parts = commas(args);
                let [count, inner] = parts.as_slice() else {
                    return Err(format!("\"{word}\" is not a repeat()"));
                };
                let count = match number(count) {
                    Some(n) if n >= 1.0 && n.fract() == 0.0 && (n as usize) <= MAX_TRACKS => {
                        n as usize
                    }
                    _ => {
                        return Err(format!(
                            "\"{count}\" is not a repeat count from 1 to {MAX_TRACKS}"
                        ));
                    }
                };
                let inner: Vec<Track> = words(inner)
                    .into_iter()
                    .map(track)
                    .collect::<Result<_, _>>()?;
                for _ in 0..count {
                    list.extend_from_slice(&inner);
                }
            }
            _ => list.push(track(word)?),
        }
        if list.len() > MAX_TRACKS {
            return Err(format!("more than {MAX_TRACKS} grid tracks"));
        }
    }
    if list.is_empty() {
        return Err("no grid tracks".into());
    }
    Ok(Tracks::List(list))
}

pub(crate) fn grid_span(text: &str) -> Result<GridSpan, String> {
    let text = text.trim();
    if text == "auto" {
        return Ok(GridSpan::Auto);
    }
    let parts: Vec<&str> = text.split('/').map(str::trim).collect();
    match parts.as_slice() {
        ["1", "-1"] => Ok(GridSpan::Full),
        [a, b] if a == b => span_of(a).map(GridSpan::Span),
        [a] => span_of(a).map(GridSpan::Span),
        _ => Err(format!(
            "grid-column \"{text}\" (TreeFrame places items in order: \"span N\" or \"1 / -1\")"
        )),
    }
}

fn span_of(text: &str) -> Result<u32, String> {
    let count = text
        .strip_prefix("span")
        .map(str::trim)
        .and_then(number)
        .filter(|n| *n >= 1.0 && n.fract() == 0.0 && *n <= MAX_TRACKS as f32);
    count
        .map(|n| n as u32)
        .ok_or_else(|| format!("\"{text}\" is not \"span N\" with N from 1 to {MAX_TRACKS}"))
}

fn gradient_direction(text: &str) -> Result<GradientDirection, String> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("to ") {
        let (mut x, mut y) = (0i8, 0i8);
        for word in words(rest) {
            match word {
                "left" if x == 0 => x = -1,
                "right" if x == 0 => x = 1,
                "top" if y == 0 => y = -1,
                "bottom" if y == 0 => y = 1,
                _ => return Err(format!("\"{text}\" is not a gradient direction")),
            }
        }
        if x == 0 && y == 0 {
            return Err(format!("\"{text}\" is not a gradient direction"));
        }
        return Ok(GradientDirection::To { x, y });
    }
    angle(text).map(GradientDirection::Angle)
}

/// Whether a colour, as written, is one CSS Color 4 §13.3 calls
/// sRGB-interpolating: one whose computed value is `rgb()` in the legacy
/// syntax (hex, named, `rgb()`, `hsl()`, `hwb()`), `transparent` or
/// `currentcolor`. A gradient of only these blends in sRGB by default.
pub(crate) fn srgb_interpolating(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    t.starts_with('#')
        || ["rgb(", "rgba(", "hsl(", "hsla(", "hwb("]
            .iter()
            .any(|f| t.starts_with(f))
        || (!t.is_empty() && t.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// The space a gradient with no `in` blends in (CSS Images 4 §3.5.2, CSS
/// Color 4 §13.3): Oklab, unless every colour is sRGB-interpolating.
pub(crate) fn default_interpolation(all_srgb: bool) -> Interpolation {
    if all_srgb {
        Interpolation::Srgb
    } else {
        Interpolation::Oklab
    }
}

fn interpolation_space(space: &str) -> Result<Interpolation, String> {
    match space.trim() {
        "oklab" => Ok(Interpolation::Oklab),
        "oklch" | "oklch shorter hue" => Ok(Interpolation::Oklch),
        "srgb" => Ok(Interpolation::Srgb),
        other => Err(format!("gradient colour space \"{other}\"")),
    }
}

/// A gradient's colour stops, and whether every colour is
/// sRGB-interpolating.
fn gradient_stops<'a>(
    parts: impl Iterator<Item = &'a str>,
    place: impl Fn(&str) -> Result<Length, String>,
) -> Result<(Vec<GradientStop>, bool), String> {
    let mut stops = Vec::new();
    let mut all_srgb = true;
    for part in parts {
        let mut stop_words = words(part);
        // One position, or two for a stretch of one colour.
        let mut positions = Vec::new();
        while let Some(last) = stop_words.last()
            && stop_words.len() > 1
            && positions.len() < 2
            && let Ok(position) = place(last)
        {
            positions.insert(0, position);
            stop_words.pop();
        }
        let text = stop_words.join(" ");
        all_srgb &= srgb_interpolating(&text);
        let color = color(&text)?;
        if positions.is_empty() {
            stops.push(GradientStop {
                color,
                position: None,
            });
        } else {
            stops.extend(positions.into_iter().map(|position| GradientStop {
                color: color.clone(),
                position: Some(position),
            }));
        }
    }
    if stops.len() < 2 {
        return Err("a gradient needs two colours or more".into());
    }
    Ok((stops, all_srgb))
}

/// One axis of a position, written as a keyword or a length.
fn axis_value(word: &str, horizontal: bool) -> Option<PositionAxis> {
    let (start, end) = if horizontal {
        ("left", "right")
    } else {
        ("top", "bottom")
    };
    match word {
        w if w == start => Some(PositionAxis::start(Length::Percent(0.0))),
        w if w == end => Some(PositionAxis {
            offset: Length::Percent(0.0),
            from_end: true,
        }),
        "center" => Some(PositionAxis::CENTER),
        w => length(w).ok().map(PositionAxis::start),
    }
}

/// A `<position>` (CSS Values 4 §9.1): one, two or four values.
pub(crate) fn position(text: &str) -> Result<GradientCenter, String> {
    let bad = || format!("\"{}\" is not a position", text.trim());
    let is_y = |w: &str| matches!(w, "top" | "bottom");
    let is_x = |w: &str| matches!(w, "left" | "right");
    match words(text).as_slice() {
        [one] => {
            if is_y(one) {
                Ok(GradientCenter {
                    x: PositionAxis::CENTER,
                    y: axis_value(one, false).ok_or_else(bad)?,
                })
            } else {
                Ok(GradientCenter {
                    x: axis_value(one, true).ok_or_else(bad)?,
                    y: PositionAxis::CENTER,
                })
            }
        }
        [a, b] => {
            // `top left` is `left top`; a length never comes first then.
            let (x, y) = if is_y(a) || is_x(b) { (b, a) } else { (a, b) };
            if is_y(x) || is_x(y) {
                return Err(bad());
            }
            Ok(GradientCenter {
                x: axis_value(x, true).ok_or_else(bad)?,
                y: axis_value(y, false).ok_or_else(bad)?,
            })
        }
        [k1, o1, k2, o2] => {
            let edge = |k: &str, o: &str, horizontal: bool| -> Option<PositionAxis> {
                let base = axis_value(k, horizontal)?;
                if k == "center" {
                    return None;
                }
                let offset = length(o).ok()?;
                Some(PositionAxis {
                    offset,
                    from_end: base.from_end,
                })
            };
            let (x, y) = if is_y(k1) {
                (edge(k2, o2, true), edge(k1, o1, false))
            } else {
                (edge(k1, o1, true), edge(k2, o2, false))
            };
            Ok(GradientCenter {
                x: x.ok_or_else(bad)?,
                y: y.ok_or_else(bad)?,
            })
        }
        _ => Err(bad()),
    }
}

/// What precedes a `radial-gradient()`'s stops (CSS Images 3 §3.2.1, with
/// CSS Images 4's `in <space>`): `[ <shape> || <size> ]? [ at <position> ]?`.
pub(crate) fn radial_prelude(text: &str) -> Result<RadialPrelude, String> {
    let bad = |why: &str| format!("radial gradient \"{}\": {why}", text.trim());
    let mut all = words(text);
    let mut interpolation = None;
    if let Some(i) = all.iter().position(|w| *w == "in") {
        let space = all
            .get(i + 1)
            .ok_or_else(|| bad("no colour space after in"))?;
        interpolation = Some(interpolation_space(space)?);
        all.drain(i..i + 2);
    }
    let (head, center) = match all.iter().position(|w| *w == "at") {
        Some(i) => {
            let rest = all.get(i + 1..).unwrap_or_default().join(" ");
            (all.get(..i).unwrap_or_default().to_vec(), position(&rest)?)
        }
        None => (all.clone(), GradientCenter::CENTER),
    };
    let mut shape = None;
    let mut extent = None;
    let mut lengths = Vec::new();
    for w in head {
        match w {
            "circle" | "ellipse" if shape.is_none() => {
                shape = Some(if w == "circle" {
                    RadialShape::Circle
                } else {
                    RadialShape::Ellipse
                });
            }
            "closest-side" | "closest-corner" | "farthest-side" | "farthest-corner"
                if extent.is_none() && lengths.is_empty() =>
            {
                extent = Some(match w {
                    "closest-side" => RadialExtent::ClosestSide,
                    "closest-corner" => RadialExtent::ClosestCorner,
                    "farthest-side" => RadialExtent::FarthestSide,
                    _ => RadialExtent::FarthestCorner,
                });
            }
            w if extent.is_none() => match non_negative(w) {
                Ok(l) => lengths.push(l),
                Err(_) => return Err(bad(&format!("\"{w}\" is not a shape or size"))),
            },
            w => return Err(bad(&format!("\"{w}\" is not a shape or size"))),
        }
    }
    let size = match (lengths.as_slice(), extent) {
        ([], Some(e)) => RadialSize::Extent(e),
        ([], None) => RadialSize::Extent(RadialExtent::FarthestCorner),
        ([r], None) => {
            if r.has_percent() {
                return Err(bad("a circle's radius cannot be a percentage"));
            }
            RadialSize::Radius(r.clone())
        }
        ([rx, ry], None) => RadialSize::Radii(rx.clone(), ry.clone()),
        _ => return Err(bad("too many sizes")),
    };
    let shape = match (shape, &size) {
        (None, RadialSize::Radius(_)) => RadialShape::Circle,
        (None, _) => RadialShape::Ellipse,
        (Some(RadialShape::Circle), RadialSize::Radii(..)) => {
            return Err(bad("a circle takes one radius"));
        }
        (Some(RadialShape::Ellipse), RadialSize::Radius(_)) => {
            return Err(bad("an ellipse takes two radii"));
        }
        (Some(s), _) => s,
    };
    Ok(RadialPrelude {
        shape,
        size,
        center,
        interpolation,
    })
}

/// One image of a `background-image` or `mask-image` list.
fn layer_image(property: &str, text: &str) -> Result<LayerImage, String> {
    let text = text.trim();
    if let Some(key) = url(property, text) {
        return key.map(LayerImage::Url);
    }
    let Some((name, args)) = function(text) else {
        return Err(format!("{property} \"{text}\""));
    };
    let (kind, repeating) = match name.strip_prefix("repeating-") {
        Some(kind) => (kind, true),
        None => (name.as_str(), false),
    };
    let parts = commas(args);
    let first = parts.first().copied().unwrap_or_default();
    // The first part is the prelude unless it is a colour stop.
    let is_stop = words(first)
        .first()
        .is_some_and(|w| color(w).is_ok() || w.contains('('))
        && !first.trim_start().starts_with("in ");
    let after = |skip: bool| {
        let rest = parts.get(usize::from(skip)..).unwrap_or_default();
        rest.iter().copied()
    };
    match kind {
        "radial-gradient" => {
            let prelude = radial_prelude(if is_stop { "" } else { first })?;
            let (stops, all_srgb) = gradient_stops(after(!is_stop), length)?;
            Ok(LayerImage::Radial(RadialGradient {
                shape: prelude.shape,
                size: prelude.size,
                center: prelude.center,
                interpolation: prelude
                    .interpolation
                    .unwrap_or_else(|| default_interpolation(all_srgb)),
                stops,
                repeating,
            }))
        }
        "conic-gradient" => {
            let prelude = conic_prelude(if is_stop { "" } else { first })?;
            let (stops, all_srgb) = gradient_stops(after(!is_stop), turn)?;
            Ok(LayerImage::Conic(ConicGradient {
                from: prelude.from,
                center: prelude.center,
                interpolation: prelude
                    .interpolation
                    .unwrap_or_else(|| default_interpolation(all_srgb)),
                stops,
                repeating,
            }))
        }
        "linear-gradient" => {
            let prelude = linear_prelude(first)?;
            let (direction, interpolation) = prelude.unwrap_or_default();
            let (stops, all_srgb) = gradient_stops(after(prelude.is_some()), length)?;
            Ok(LayerImage::Linear(LinearGradient {
                direction: direction.unwrap_or(GradientDirection::To { x: 0, y: 1 }),
                interpolation: interpolation.unwrap_or_else(|| default_interpolation(all_srgb)),
                stops,
                repeating,
            }))
        }
        _ => Err(format!(
            "{property} \"{name}()\" (TreeFrame draws url(), and linear, radial and conic gradients)"
        )),
    }
}

/// A position along a conic gradient: an angle or a percentage, as a
/// percentage of a turn.
fn turn(text: &str) -> Result<Length, String> {
    match length(text) {
        Ok(Length::Percent(p)) => Ok(Length::Percent(p)),
        Ok(Length::Calc(c)) if !c.has_other() => Ok(Length::Calc(c)),
        _ => angle(text).map(|deg| Length::Percent(deg / 3.6)),
    }
}

/// What precedes a `linear-gradient()`'s stops, if anything does: its
/// direction and `in <space>`, each optional.
pub(crate) type LinearPrelude = (Option<GradientDirection>, Option<Interpolation>);

pub(crate) fn linear_prelude(first: &str) -> Result<Option<LinearPrelude>, String> {
    let (head, space) = match first
        .find(" in ")
        .map(|i| (first.get(..i), first.get(i + 4..)))
    {
        Some((Some(head), Some(space))) => (head, Some(space)),
        _ => match first.strip_prefix("in ") {
            Some(space) => ("", Some(space)),
            None => (first, None),
        },
    };
    if !(head.starts_with("to ") || angle(head).is_ok() || space.is_some()) {
        return Ok(None);
    }
    let direction = if head.trim().is_empty() {
        None
    } else {
        Some(gradient_direction(head)?)
    };
    Ok(Some((
        direction,
        space.map(interpolation_space).transpose()?,
    )))
}

/// What precedes a `conic-gradient()`'s stops.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ConicPrelude {
    pub(crate) from: f32,
    pub(crate) center: GradientCenter,
    /// `in <space>`, if written.
    pub(crate) interpolation: Option<Interpolation>,
}

/// `[ from <angle> ]? [ at <position> ]?`, with `in <space>` around it.
pub(crate) fn conic_prelude(text: &str) -> Result<ConicPrelude, String> {
    let bad = || format!("conic gradient \"{}\"", text.trim());
    let mut out = ConicPrelude {
        from: 0.0,
        center: GradientCenter::CENTER,
        interpolation: None,
    };
    let all = words(text);
    let mut rest = all.as_slice();
    while let [word, tail @ ..] = rest {
        let end = tail
            .iter()
            .position(|w| matches!(*w, "from" | "at" | "in"))
            .unwrap_or(tail.len());
        let value = tail.get(..end).unwrap_or_default().join(" ");
        match *word {
            "from" => out.from = angle(&value)?,
            "at" => out.center = position(&value)?,
            "in" => out.interpolation = Some(interpolation_space(&value)?),
            _ => return Err(bad()),
        }
        rest = tail.get(end..).unwrap_or_default();
    }
    Ok(out)
}

pub(crate) fn translate(text: &str) -> Result<Translate, String> {
    match words(text).as_slice() {
        [x] => Ok(Translate {
            x: length(x)?,
            y: Length::ZERO,
        }),
        [x, y] => Ok(Translate {
            x: length(x)?,
            y: length(y)?,
        }),
        _ => Err(format!("\"{}\" is not a translation", text.trim())),
    }
}

pub(crate) fn scale(text: &str) -> Result<Scale, String> {
    match words(text).as_slice() {
        [both] => {
            let v = number_or_percent(both)?;
            Ok(Scale { x: v, y: v })
        }
        [x, y] => Ok(Scale {
            x: number_or_percent(x)?,
            y: number_or_percent(y)?,
        }),
        _ => Err(format!("\"{}\" is not a scale", text.trim())),
    }
}

/// Reads a keyword from a table of (CSS name, value).
pub(crate) fn keyword<T: Clone>(text: &str, table: &[(&str, T)], what: &str) -> Result<T, String> {
    let text = text.trim();
    table
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, value)| value.clone())
        .ok_or_else(|| format!("{what} \"{text}\""))
}

pub(crate) const DISPLAY: &[(&str, Display)] = &[
    ("block", Display::Block),
    ("inline", Display::Inline),
    ("inline-block", Display::InlineBlock),
    ("flex", Display::Flex),
    ("grid", Display::Grid),
    ("none", Display::None),
    // What the table tags use, so a `style` object or a class can make the
    // same boxes. `table-column(-group)` and `inline-table` stay unsupported, as their tags are.
    ("list-item", Display::ListItem),
    ("table", Display::Table),
    ("table-header-group", Display::TableHeaderGroup),
    ("table-row-group", Display::TableRowGroup),
    ("table-footer-group", Display::TableFooterGroup),
    ("table-row", Display::TableRow),
    ("table-cell", Display::TableCell),
    ("table-caption", Display::TableCaption),
];
pub(crate) const POSITION: &[(&str, Position)] = &[
    ("static", Position::Static),
    ("relative", Position::Relative),
    ("absolute", Position::Absolute),
    ("fixed", Position::Fixed),
];
pub(crate) const OVERFLOW: &[(&str, Overflow)] =
    &[("visible", Overflow::Visible), ("hidden", Overflow::Hidden)];
pub(crate) const BORDER_STYLE: &[(&str, BorderStyle)] = &[
    ("none", BorderStyle::None),
    ("solid", BorderStyle::Solid),
    ("dashed", BorderStyle::Dashed),
    ("dotted", BorderStyle::Dotted),
    ("double", BorderStyle::Double),
];
pub(crate) const FLEX_DIRECTION: &[(&str, FlexDirection)] = &[
    ("row", FlexDirection::Row),
    ("row-reverse", FlexDirection::RowReverse),
    ("column", FlexDirection::Column),
    ("column-reverse", FlexDirection::ColumnReverse),
];
pub(crate) const FLEX_WRAP: &[(&str, FlexWrap)] = &[
    ("nowrap", FlexWrap::Nowrap),
    ("wrap", FlexWrap::Wrap),
    ("wrap-reverse", FlexWrap::WrapReverse),
];
pub(crate) const CONTENT_ALIGN: &[(&str, ContentAlign)] = &[
    ("normal", ContentAlign::Normal),
    ("flex-start", ContentAlign::Start),
    ("start", ContentAlign::Start),
    ("flex-end", ContentAlign::End),
    ("end", ContentAlign::End),
    ("center", ContentAlign::Center),
    ("space-between", ContentAlign::SpaceBetween),
    ("space-around", ContentAlign::SpaceAround),
    ("space-evenly", ContentAlign::SpaceEvenly),
    ("stretch", ContentAlign::Stretch),
];
pub(crate) const ITEM_ALIGN: &[(&str, ItemAlign)] = &[
    ("normal", ItemAlign::Normal),
    ("flex-start", ItemAlign::Start),
    ("start", ItemAlign::Start),
    ("flex-end", ItemAlign::End),
    ("end", ItemAlign::End),
    ("center", ItemAlign::Center),
    ("baseline", ItemAlign::Baseline),
    ("stretch", ItemAlign::Stretch),
];
pub(crate) const FONT_STYLE: &[(&str, FontStyle)] =
    &[("normal", FontStyle::Normal), ("italic", FontStyle::Italic)];
pub(crate) const TEXT_ALIGN: &[(&str, TextAlign)] = &[
    ("left", TextAlign::Left),
    ("start", TextAlign::Start),
    ("center", TextAlign::Center),
    ("right", TextAlign::Right),
    ("end", TextAlign::End),
    ("justify", TextAlign::Justify),
];
pub(crate) const VERTICAL_ALIGN: &[(&str, VerticalAlign)] = &[
    ("baseline", VerticalAlign::Baseline),
    ("top", VerticalAlign::Top),
    ("middle", VerticalAlign::Middle),
    ("bottom", VerticalAlign::Bottom),
    ("text-top", VerticalAlign::TextTop),
    ("text-bottom", VerticalAlign::TextBottom),
    ("sub", VerticalAlign::Sub),
    ("super", VerticalAlign::Super),
];

/// `vertical-align`: a keyword, a length or a percentage.
pub(crate) fn vertical_align(text: &str) -> Result<VerticalAlign, String> {
    match keyword(text, VERTICAL_ALIGN, "vertical-align") {
        Ok(keyword) => Ok(keyword),
        Err(_) => length(text)
            .map(VerticalAlign::Length)
            .map_err(|_| format!("\"{}\" is not a vertical-align", text.trim())),
    }
}

pub(crate) const TEXT_TRANSFORM: &[(&str, TextTransform)] = &[
    ("none", TextTransform::None),
    ("uppercase", TextTransform::Uppercase),
    ("lowercase", TextTransform::Lowercase),
    ("capitalize", TextTransform::Capitalize),
];
pub(crate) const TEXT_OVERFLOW: &[(&str, TextOverflow)] = &[
    ("clip", TextOverflow::Clip),
    ("ellipsis", TextOverflow::Ellipsis),
];
pub(crate) const WHITE_SPACE: &[(&str, WhiteSpace)] = &[
    ("normal", WhiteSpace::Normal),
    ("nowrap", WhiteSpace::Nowrap),
    ("pre", WhiteSpace::Pre),
    ("pre-line", WhiteSpace::PreLine),
    ("pre-wrap", WhiteSpace::PreWrap),
    ("break-spaces", WhiteSpace::BreakSpaces),
];
pub(crate) const WORD_BREAK: &[(&str, WordBreak)] = &[
    ("normal", WordBreak::Normal),
    ("break-all", WordBreak::BreakAll),
    ("keep-all", WordBreak::KeepAll),
];

pub(crate) const OVERFLOW_WRAP: &[(&str, OverflowWrap)] = &[
    ("normal", OverflowWrap::Normal),
    ("break-word", OverflowWrap::BreakWord),
    ("anywhere", OverflowWrap::BreakWord),
];
pub(crate) const ISOLATION: &[(&str, Isolation)] =
    &[("auto", Isolation::Auto), ("isolate", Isolation::Isolate)];

pub(crate) const MASK_COMPOSITE: &[(&str, MaskComposite)] = &[
    ("add", MaskComposite::Add),
    ("intersect", MaskComposite::Intersect),
];

pub(crate) const MASK_MODE: &[(&str, MaskMode)] = &[
    ("match-source", MaskMode::MatchSource),
    ("alpha", MaskMode::Alpha),
    ("luminance", MaskMode::Luminance),
];

pub(crate) const MASK_ORIGIN: &[(&str, LayerBox)] = &[
    ("border-box", LayerBox::Border),
    ("padding-box", LayerBox::Padding),
    ("content-box", LayerBox::Content),
];

pub(crate) const MASK_CLIP: &[(&str, LayerBox)] = &[
    ("border-box", LayerBox::Border),
    ("padding-box", LayerBox::Padding),
    ("content-box", LayerBox::Content),
    ("no-clip", LayerBox::NoClip),
];

pub(crate) const BLEND_MODE: &[(&str, BlendMode)] = &[
    ("normal", BlendMode::Normal),
    ("multiply", BlendMode::Multiply),
    ("screen", BlendMode::Screen),
    ("overlay", BlendMode::Overlay),
    ("darken", BlendMode::Darken),
    ("lighten", BlendMode::Lighten),
    ("color-dodge", BlendMode::ColorDodge),
    ("color-burn", BlendMode::ColorBurn),
    ("hard-light", BlendMode::HardLight),
    ("soft-light", BlendMode::SoftLight),
    ("difference", BlendMode::Difference),
    ("exclusion", BlendMode::Exclusion),
    ("hue", BlendMode::Hue),
    ("saturation", BlendMode::Saturation),
    ("color", BlendMode::Color),
    ("luminosity", BlendMode::Luminosity),
];
pub(crate) const OBJECT_FIT: &[(&str, ObjectFit)] = &[
    ("fill", ObjectFit::Fill),
    ("contain", ObjectFit::Contain),
    ("cover", ObjectFit::Cover),
];
pub(crate) const BREAK_BETWEEN: &[(&str, BreakBetween)] = &[
    ("auto", BreakBetween::Auto),
    ("avoid", BreakBetween::Avoid),
    ("avoid-page", BreakBetween::AvoidPage),
    ("page", BreakBetween::Page),
    ("left", BreakBetween::Left),
    ("right", BreakBetween::Right),
    ("recto", BreakBetween::Recto),
    ("verso", BreakBetween::Verso),
    ("column", BreakBetween::Column),
    ("all", BreakBetween::All),
];
pub(crate) const BREAK_INSIDE: &[(&str, BreakInside)] = &[
    ("auto", BreakInside::Auto),
    ("avoid", BreakInside::Avoid),
    ("avoid-page", BreakInside::AvoidPage),
    ("avoid-column", BreakInside::AvoidColumn),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_shadows() {
        let list = filter("drop-shadow(1px 2px 3px red) drop-shadow(0 0 #0000)").unwrap();
        assert_eq!(list.len(), 1, "a transparent one is dropped");
        assert_eq!(list[0].deviation, Length::Px(3.0));
        assert!(filter("none").unwrap().is_empty());
        for bad in [
            "blur(2px)",
            "drop-shadow(1px 1px red) blur(2px)",
            "drop-shadow()",
            "drop-shadow(1px 1px 1px 1px red)",
            "drop-shadow(1px 1px red, 2px 2px red)",
            "drop-shadow(inset 1px 1px red)",
            "drop-shadow(1px 1px -1px red)",
        ] {
            assert!(filter(bad).is_err(), "{bad}");
        }
        assert_eq!(text_shadow("1px 1px red, 2px 2px 4px").unwrap().len(), 2);
        assert!(text_shadow("1px 1px 1px 1px red").is_err());
        assert!(text_shadow("inset 1px 1px red").is_err());
    }

    #[test]
    fn mask_values() {
        let list = mask_image("url('a b.png'), linear-gradient(#fff, #fff)").unwrap();
        assert_eq!(list[0], LayerImage::Url("a b.png".into()));
        assert!(!list[0].is_opaque() && list[1].is_opaque());
        assert!(!mask_image("linear-gradient(#fff, #fff8)").unwrap()[0].is_opaque());
        assert!(mask_image("none").unwrap().is_empty());
        for bad in ["", "url()", "none, url(a)", "a.png"] {
            assert!(mask_image(bad).is_err(), "{bad}");
        }
        assert!(mask_image(&vec!["url(a)"; MAX_LAYERS + 1].join(",")).is_err());
        let (a, px) = (LengthAuto::Auto, |v| LengthAuto::Length(Length::Px(v)));
        assert_eq!(mask_size("cover").unwrap(), LayerSize::Cover);
        assert_eq!(
            mask_size("4px").unwrap(),
            LayerSize::Lengths(px(4.0), a.clone())
        );
        assert_eq!(
            mask_size("auto 4px").unwrap(),
            LayerSize::Lengths(a.clone(), px(4.0))
        );
        assert!(mask_size("-4px").is_err() && mask_size("1px 1px 1px").is_err());
        let r = |x, y| LayerRepeat { x, y };
        assert_eq!(
            mask_repeat("repeat-x").unwrap(),
            r(Repeat::Repeat, Repeat::NoRepeat)
        );
        assert_eq!(
            mask_repeat("no-repeat repeat").unwrap(),
            r(Repeat::NoRepeat, Repeat::Repeat)
        );
        assert_eq!(
            mask_repeat("round space").unwrap(),
            r(Repeat::Round, Repeat::Space)
        );
        assert!(mask_repeat("round, space").is_err() && mask_repeat("repeat-z").is_err());
    }

    #[test]
    fn box_shadows() {
        let list = box_shadow("0 4px 6px -1px rgb(0 0 0 / 0.1), inset 1rem 2px red").unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(
            (
                list[0].x.clone(),
                list[0].y.clone(),
                list[0].blur.clone(),
                list[0].spread.clone()
            ),
            (
                Length::ZERO,
                Length::Px(4.0),
                Length::Px(6.0),
                Length::Px(-1.0)
            )
        );
        assert!(!list[0].inset && list[1].inset);
        assert_eq!(list[1].x, Length::Px(16.0));
        // Colour and `inset` go on either side of the lengths.
        assert_eq!(
            box_shadow("red 1px 2px 3px inset").unwrap(),
            box_shadow("inset 1px 2px 3px 0 red").unwrap()
        );
        assert_eq!(
            box_shadow("1px 2px").unwrap()[0].color,
            Color::CurrentColor(1.0)
        );
        assert_eq!(box_shadow("none").unwrap(), []);
        // Transparent ones paint nothing, and go.
        assert_eq!(box_shadow("0 0 #0000, 0 0 5px transparent").unwrap(), []);
        for bad in [
            "",
            "1px",
            "red",
            "1px 2px -3px",
            "1px 2px 3px 4px 5px",
            "1px red 2px",
            "1px 2px red blue",
            "inset 1px 2px inset",
            "10% 2px",
            "1px 2px inherit",
            "1px 2px none",
            "1px 2px 3px var(--x)",
        ] {
            assert!(box_shadow(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn relative_alpha() {
        assert_eq!(
            color("oklab(from rgb(0 0 0 / 0.1) l a b / 30%)").unwrap(),
            Color::black().with_alpha(0.3).unwrap()
        );
        assert_eq!(
            color("oklab(from currentcolor l a b / 0.5)").unwrap(),
            Color::CurrentColor(0.5)
        );
        assert!(color("oklab(from red l b a / 0.5)").is_err());
    }

    #[test]
    fn lengths_and_units() {
        assert_eq!(length("16px"), Ok(Length::Px(16.0)));
        assert_eq!(length("1.5rem"), Ok(Length::Px(24.0)));
        assert_eq!(length("-2em"), Ok(Length::Em(-2.0)));
        assert_eq!(length("50%"), Ok(Length::Percent(50.0)));
        assert_eq!(length("100dvh"), Ok(Length::Vh(100.0)));
        assert_eq!(length("1in"), Ok(Length::Px(96.0)));
        assert_eq!(length("72pt"), Ok(Length::Px(96.0)));
        assert_eq!(length("0"), Ok(Length::ZERO));
        assert_eq!(length("1e1px"), Ok(Length::Px(10.0)));
        for bad in ["12", "px", "1ch", "1 px", "", "calc(1)", "nanpx", "infpx"] {
            assert!(length(bad).is_err(), "{bad}");
        }
        assert_eq!(length("calc(1px)"), Ok(Length::Px(1.0)));
        // A math function out of range gives the nearest value in it.
        assert_eq!(non_negative("calc(1px - 3px)"), Ok(Length::ZERO));
        assert!(non_negative("-1px").is_err());
    }

    #[test]
    fn splitting() {
        assert_eq!(words(" a  b(c d) 'e f' "), ["a", "b(c d)", "'e f'"]);
        assert_eq!(commas("a, f(b, c) ,d"), ["a", "f(b, c)", "d"]);
        assert_eq!(
            function("Repeat(2, 1fr)"),
            Some(("repeat".into(), "2, 1fr"))
        );
        assert_eq!(function("2px"), None);
    }

    #[test]
    fn colours() {
        assert_eq!(color("currentColor"), Ok(Color::CurrentColor(1.0)));
        assert_eq!(color("inherit"), Ok(Color::Inherit));
        assert_eq!(color("#0000"), Ok(Color::transparent()));
        assert_eq!(color("black"), Ok(Color::black()));
        let red = color("oklch(63.7% 0.237 25.331)").unwrap();
        let mixed = color("color-mix(in oklab, oklch(63.7% 0.237 25.331) 20%, transparent)");
        assert_eq!(mixed, red.with_alpha(0.2));
        assert_eq!(
            color("color-mix(in oklab, currentcolor 50%, transparent)"),
            Ok(Color::CurrentColor(0.5))
        );
        for bad in [
            "nope",
            "",
            "color-mix(in srgb, red 5%, transparent)",
            "color-mix(in oklab, red, blue)",
        ] {
            assert!(color(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn tracks_and_spans() {
        let Tracks::List(list) = tracks("repeat(3, minmax(0, 1fr))").unwrap() else {
            panic!("none")
        };
        assert_eq!(list.len(), 3);
        assert_eq!(
            list[0],
            Track {
                min: Breadth::Length(Length::ZERO),
                max: Breadth::Fr(1.0)
            }
        );
        let Tracks::List(list) = tracks("200px 1fr auto").unwrap() else {
            panic!("none")
        };
        assert_eq!(list[1].min, Breadth::Auto);
        assert_eq!(tracks("none"), Ok(Tracks::None));
        assert!(tracks("repeat(0, 1fr)").is_err());
        assert!(tracks("repeat(2000, 1fr)").is_err());
        assert!(tracks("[a] 1fr").is_err());
        assert_eq!(grid_span("span 2 / span 2"), Ok(GridSpan::Span(2)));
        assert_eq!(grid_span("1 / -1"), Ok(GridSpan::Full));
        assert!(grid_span("2 / 4").is_err());
    }

    #[test]
    fn gradients() {
        let one = |text: &str| background_image(text).unwrap().remove(0);
        let LayerImage::Linear(g) = one("linear-gradient(to right in oklab, #000 0%, #fff 100%)")
        else {
            panic!("none")
        };
        assert_eq!(g.direction, GradientDirection::To { x: 1, y: 0 });
        assert_eq!(g.interpolation, Interpolation::Oklab);
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[1].position, Some(Length::Percent(100.0)));
        let LayerImage::Linear(g) = one("linear-gradient(45deg, red, blue)") else {
            panic!("none")
        };
        assert_eq!(g.direction, GradientDirection::Angle(45.0));
        assert!(background_image("linear-gradient(red)").is_err());
        assert!(background_image("cross-fade(url(a), url(b))").is_err());
        // Two positions make a stretch of one colour.
        let LayerImage::Linear(g) = one("repeating-linear-gradient(red 0 10px, blue 10px 20px)")
        else {
            panic!("none")
        };
        assert!(g.repeating);
        let at: Vec<_> = g.stops.iter().map(|s| s.position.clone()).collect();
        assert_eq!(at, [0.0, 10.0, 10.0, 20.0].map(|v| Some(Length::Px(v))));
    }

    #[test]
    fn conic_gradients() {
        let conic = |text: &str| match background_image(text).map(|mut l| l.pop()) {
            Ok(Some(LayerImage::Conic(g))) => g,
            other => panic!("{text}: {other:?}"),
        };
        let g = conic("conic-gradient(red, blue)");
        assert_eq!((g.from, g.center), (0.0, GradientCenter::CENTER));
        let g = conic("conic-gradient(from 45deg at 10px top in oklch, red 0deg 90deg, blue 50%)");
        assert_eq!(g.from, 45.0);
        assert_eq!(g.center.x, PositionAxis::start(Length::Px(10.0)));
        assert_eq!(g.interpolation, Interpolation::Oklch);
        let at: Vec<_> = g.stops.iter().map(|s| s.position.clone()).collect();
        assert_eq!(at, [0.0, 25.0, 50.0].map(|v| Some(Length::Percent(v))));
        assert!(conic("repeating-conic-gradient(red, blue 30deg)").repeating);
        for bad in [
            "conic-gradient(red)",
            "conic-gradient(from red, blue, red)",
            "conic-gradient(red 10px, blue)",
            "conic-gradient(45deg, red, blue)",
        ] {
            assert!(background_image(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn background_layers() {
        let list = background_image("url('a, b.png'), none, linear-gradient(red, blue)").unwrap();
        assert_eq!(list[0], LayerImage::Url("a, b.png".into()));
        assert_eq!(list[1], LayerImage::None);
        assert_eq!(list.len(), 3);
        assert!(background_image("none").unwrap().is_empty());
        assert!(background_image("url()").is_err() && background_image("a.png").is_err());
        assert_eq!(
            background_size("cover, 10px").unwrap(),
            [
                LayerSize::Cover,
                LayerSize::Lengths(LengthAuto::Length(Length::Px(10.0)), LengthAuto::Auto)
            ]
        );
        assert_eq!(
            background_clip("text, padding-box").unwrap(),
            [LayerBox::Text, LayerBox::Padding]
        );
        assert!(background_origin("text").is_err() && background_clip("no-clip").is_err());
        // Three values: one side goes without an offset.
        let end = |v| PositionAxis {
            offset: Length::Px(v),
            from_end: true,
        };
        for (text, x, y) in [
            ("right 10px bottom", end(10.0), end(0.0)),
            ("bottom 10px center", PositionAxis::CENTER, end(10.0)),
            ("center bottom 10px", PositionAxis::CENTER, end(10.0)),
        ] {
            let got = background_position(text).unwrap().remove(0);
            assert_eq!((got.x.from_end, got.y), (x.from_end, y), "{text}");
        }
        for bad in [
            "center 10px top",
            "left 10px right",
            "1px 2px 3px",
            "10px left top",
        ] {
            assert!(background_position(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn background_shorthand() {
        let b =
            background("url(a) center/cover no-repeat, linear-gradient(red, blue) text #123456")
                .unwrap();
        assert_eq!(b.image.len(), 2);
        assert_eq!(b.color, color("#123456").unwrap());
        assert_eq!(b.position[0], GradientCenter::CENTER);
        assert_eq!(b.size, [LayerSize::Cover, LayerSize::AUTO]);
        assert_eq!(b.repeat[0].x, Repeat::NoRepeat);
        assert_eq!(b.repeat[1], LayerRepeat::BOTH);
        assert_eq!(b.clip, [LayerBox::Border, LayerBox::Text]);
        let b = background("right 10px top 4px / 50% auto repeat-x url(a) content-box").unwrap();
        assert!(b.position[0].x.from_end);
        assert_eq!(
            (b.origin[0], b.clip[0]),
            (LayerBox::Content, LayerBox::Content)
        );
        assert_eq!(b.color, Color::transparent());
        assert!(background("none").unwrap().image.is_empty());
        for bad in [
            "",
            "red, url(a)",
            "url(a) url(b)",
            "red blue",
            "url(a) / cover",
            "url(a) center /",
            "url(a) fixed",
        ] {
            assert!(background(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn radial_gradients() {
        let radial = |text: &str| match background_image(text).map(|mut l| l.pop()) {
            Ok(Some(LayerImage::Radial(g))) => g,
            other => panic!("{text}: {other:?}"),
        };
        // Defaults: an ellipse to the farthest corner, centred.
        let g = radial("radial-gradient(red, blue)");
        assert_eq!(g.shape, RadialShape::Ellipse);
        assert_eq!(g.size, RadialSize::Extent(RadialExtent::FarthestCorner));
        assert_eq!(g.center, GradientCenter::CENTER);
        assert_eq!(g.stops.len(), 2);
        // One length is a circle; two are an ellipse.
        let g = radial("radial-gradient(40px, red, blue)");
        assert_eq!(
            (g.shape, g.size),
            (RadialShape::Circle, RadialSize::Radius(Length::Px(40.0)))
        );
        let g = radial("radial-gradient(60% 20px at left, red, blue)");
        assert_eq!(
            g.size,
            RadialSize::Radii(Length::Percent(60.0), Length::Px(20.0))
        );
        assert_eq!(g.center.x, PositionAxis::start(Length::Percent(0.0)));
        assert_eq!(g.center.y, PositionAxis::CENTER);
        let g = radial("radial-gradient(closest-corner circle at top left, red, blue)");
        assert_eq!(g.shape, RadialShape::Circle);
        assert_eq!(g.size, RadialSize::Extent(RadialExtent::ClosestCorner));
        assert_eq!(g.center.y, PositionAxis::start(Length::Percent(0.0)));
        // Edge offsets: `right 10px bottom 20%`.
        let g = radial("radial-gradient(circle at right 10px bottom 20%, red, blue)");
        assert_eq!(
            g.center,
            GradientCenter {
                x: PositionAxis {
                    offset: Length::Px(10.0),
                    from_end: true
                },
                y: PositionAxis {
                    offset: Length::Percent(20.0),
                    from_end: true
                },
            }
        );
        // `top right` is `right top`.
        let g = radial("radial-gradient(at top right, red, blue)");
        assert!(g.center.x.from_end && !g.center.y.from_end);
        // Blending: `in` wins; else sRGB only when every colour is sRGB-
        // interpolating (CSS Color 4 §13.3), else Oklab.
        assert_eq!(
            radial("radial-gradient(red, #00f)").interpolation,
            Interpolation::Srgb
        );
        assert_eq!(
            radial("radial-gradient(hsl(120 100% 25%), transparent)").interpolation,
            Interpolation::Srgb
        );
        assert_eq!(
            radial("radial-gradient(red, oklch(60% 0.2 250))").interpolation,
            Interpolation::Oklab
        );
        assert_eq!(
            radial("radial-gradient(in oklab, red, blue)").interpolation,
            Interpolation::Oklab
        );
        assert_eq!(
            radial("radial-gradient(circle in srgb at top, oklch(60% 0.2 250), red)").interpolation,
            Interpolation::Srgb
        );
        // The same rule for linear gradients with no `in`.
        let Some(LayerImage::Linear(l)) =
            background_image("linear-gradient(oklch(60% 0.2 250), red)")
                .unwrap()
                .pop()
        else {
            panic!()
        };
        assert_eq!(l.interpolation, Interpolation::Oklab);
        for bad in [
            "radial-gradient(red)",
            "radial-gradient(circle 10% , red, blue)",
            "radial-gradient(circle 10px 20px, red, blue)",
            "radial-gradient(ellipse 10px, red, blue)",
            "radial-gradient(-5px, red, blue)",
            "radial-gradient(square, red, blue)",
            "radial-gradient(closest-side farthest-side, red, blue)",
            "radial-gradient(at left 10px top, red, blue)",
            "radial-gradient(at top top, red, blue)",
            "radial-gradient(in hsl, red, blue)",
        ] {
            assert!(background_image(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn small_values() {
        assert_eq!(font_weight("650"), Ok(FontWeight::Weight(650)));
        assert!(font_weight("1001").is_err());
        assert_eq!(
            font_family("ui-sans-serif, 'Segoe UI', Noto  Sans").unwrap(),
            ["ui-sans-serif", "Segoe UI", "Noto Sans"]
        );
        assert_eq!(line_height("1.5"), Ok(LineHeight::Number(1.5)));
        assert_eq!(radius("calc(infinity * 1px)"), Ok(Radius::Full));
        assert_eq!(scale("150% 1"), Ok(Scale { x: 1.5, y: 1.0 }));
        assert_eq!(angle("0.5turn"), Ok(180.0));
        assert_eq!(keyword("flex", DISPLAY, "display"), Ok(Display::Flex));
        assert_eq!(
            keyword("table-cell", DISPLAY, "display"),
            Ok(Display::TableCell)
        );
        assert!(keyword("table-column", DISPLAY, "display").is_err());
        assert!(keyword("inline-table", DISPLAY, "display").is_err());
    }
}
