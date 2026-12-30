//! What a declaration does to an element, beyond setting a property: the
//! `--tw-*` values Tailwind's utilities talk through, and the declarations
//! that read them once every class has applied. The cascade applies these
//! in every build; only the `tailwind` feature's class parser makes them.

#![cfg_attr(not(feature = "tailwind"), allow(dead_code))]

use crate::properties::Declaration as D;
use crate::values::{self, *};

/// Which element a declaration lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The element with the class.
    Element,
    /// Its children except the last (`space-*`, `divide-*`).
    Children,
}

/// A side of the box, for border styles that read `--tw-border-style`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// A declaration whose value depends on the element's `--tw-*` values.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Deferred {
    /// `border-*-style: var(--tw-border-style)`.
    BorderStyle(Side),
    /// `line-height: var(--tw-leading, <fallback>)`.
    LineHeight(LineHeight),
    /// `background-image: linear-gradient(var(--tw-gradient-stops))`,
    /// `radial-gradient(…)` or `conic-gradient(…)`.
    Gradient(GradientKind),
    /// `translate: var(--tw-translate-x) var(--tw-translate-y)`.
    Translate,
    /// `border-spacing: var(--tw-border-spacing-x) var(--tw-border-spacing-y)`.
    BorderSpacing,
    /// `scale: var(--tw-scale-x) var(--tw-scale-y)`.
    Scale,
    /// `box-shadow: var(--tw-inset-shadow), var(--tw-inset-ring-shadow),
    /// var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow)`.
    BoxShadow,
    /// `text-shadow`, its colours `var(--tw-text-shadow-color, …)`.
    TextShadow,
    /// `filter: … var(--tw-drop-shadow, )`.
    Filter,
    /// `mask-image: var(--tw-mask-linear), var(--tw-mask-radial),
    /// var(--tw-mask-conic)`.
    MaskImage,
}

/// What a utility does to an element.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Effect {
    /// Sets a property.
    Set(D),
    /// Sets a property from the element's `--tw-*` values, at the end.
    Deferred(Deferred),
    /// A logical property (`padding-inline-start`, `border-start-end-radius`)
    /// as its left-to-right physical one: left and right swap when the
    /// element's `direction` is `rtl`. Wraps a `Set` or `Deferred`.
    Logical(Box<Effect>),
    /// `--tw-border-style`.
    BorderStyle(BorderStyle),
    /// `--tw-leading`.
    Leading(LineHeight),
    /// `--tw-gradient-position`, for a linear gradient: its direction and
    /// `in <space>`, if written.
    LinearPrelude(GradientDirection, Option<Interpolation>),
    /// `--tw-gradient-position`, for a conic gradient.
    ConicPrelude(ConicPrelude),
    /// `--tw-gradient-position` with colours of its own, before those of
    /// `from-*`, `via-*` and `to-*`.
    GradientStops(LayerImage),
    /// `--tw-gradient-position`, for a radial gradient.
    RadialPrelude(values::RadialPrelude),
    /// `--tw-gradient-from`, `-via`, `-to`, and whether the colour is
    /// sRGB-interpolating (it decides the default blending space).
    GradientColor(Stop, Color, bool),
    /// `--tw-gradient-from-position` and the like.
    GradientPosition(Stop, Length),
    /// `--tw-border-spacing-x`.
    BorderSpacingX(Length),
    /// `--tw-border-spacing-y`.
    BorderSpacingY(Length),
    /// `--tw-translate-x`.
    TranslateX(Length),
    /// `--tw-translate-y`.
    TranslateY(Length),
    /// `--tw-scale-x`.
    ScaleX(f32),
    /// `--tw-scale-y`.
    ScaleY(f32),
    /// `--tw-shadow` or `--tw-inset-shadow`, and its `-alpha` when the
    /// class has an opacity (`shadow-md/50`), already in the colours here.
    Shadow(ShadowKind, Vec<BoxShadow>, Option<f32>),
    /// `--tw-shadow-color` or `--tw-inset-shadow-color`; `None` unsets it
    /// (`shadow-initial`).
    ShadowColor(ShadowKind, Option<Color>),
    /// `--tw-ring-shadow`, by its width in px.
    Ring(f32),
    /// `--tw-ring-inset`.
    RingInset,
    /// `--tw-ring-offset-width` and `--tw-ring-offset-shadow`, in px.
    RingOffset(f32),
    /// `--tw-inset-ring-shadow`, by its width in px.
    InsetRing(f32),
    /// `--tw-ring-color` and the like.
    RingColor(RingKind, Color),
    /// `text-shadow`'s list, and `--tw-text-shadow-alpha`.
    TextShadow(Vec<TextShadow>, Option<f32>),
    /// `--tw-text-shadow-color`; `None` unsets it.
    TextShadowColor(Option<Color>),
    /// `--tw-drop-shadow-size`, `--tw-drop-shadow-alpha`, and whether
    /// `--tw-drop-shadow` is the theme's shadow, whose colours no
    /// `--tw-drop-shadow-color` reaches.
    DropShadow {
        list: Vec<DropShadow>,
        alpha: Option<f32>,
        themed: bool,
    },
    /// `--tw-drop-shadow` alone (`drop-shadow-none`).
    NoDropShadow,
    /// `--tw-drop-shadow-color`, and `--tw-drop-shadow` back to the sized
    /// shadow in it.
    DropShadowColor(Color),
    /// `--tw-mask-linear` as the four sides' gradients, with one side's
    /// stop set.
    MaskSide(Side, MaskStop),
    /// `--tw-mask-linear` as one gradient at `--tw-mask-linear-position`
    /// degrees.
    MaskAngle(f32),
    /// `--tw-mask-linear` as one gradient, with a stop set.
    MaskLinear(MaskStop),
    /// `--tw-mask-radial`, with a stop set.
    MaskRadial(MaskStop),
    /// `--tw-mask-radial-shape`.
    MaskRadialShape(RadialShape),
    /// `--tw-mask-radial-size`, and `--tw-mask-radial` when the class sets
    /// that too (`mask-radial-[…]`).
    MaskRadialSize(RadialSize, bool),
    /// `--tw-mask-radial-position`.
    MaskRadialPosition(GradientCenter),
}

/// A colour or a position of a mask gradient's two stops.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MaskStop {
    /// The colour of `from`, or else of `to`, and whether it is
    /// sRGB-interpolating.
    Color(bool, Color, bool),
    /// The position of `from`, or else of `to`.
    Position(bool, Length),
}

/// The two shadows Tailwind keeps apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShadowKind {
    /// `shadow-*`.
    Outer,
    /// `inset-shadow-*`.
    Inset,
}

/// A ring colour's variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RingKind {
    /// `ring-*`.
    Ring,
    /// `ring-offset-*`.
    Offset,
    /// `inset-ring-*`.
    Inset,
}

/// Which gradient function `background-image` calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GradientKind {
    Linear,
    Radial,
    Conic,
}

/// A gradient stop Tailwind names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    From,
    Via,
    To,
}

/// A physical declaration with left and right swapped: a logical property's
/// value for right-to-left elements.
pub(crate) fn mirror(declaration: D) -> D {
    use D::*;
    match declaration {
        PaddingLeft(v) => PaddingRight(v),
        PaddingRight(v) => PaddingLeft(v),
        MarginLeft(v) => MarginRight(v),
        MarginRight(v) => MarginLeft(v),
        BorderLeftWidth(v) => BorderRightWidth(v),
        BorderRightWidth(v) => BorderLeftWidth(v),
        BorderLeftStyle(v) => BorderRightStyle(v),
        BorderRightStyle(v) => BorderLeftStyle(v),
        BorderLeftColor(v) => BorderRightColor(v),
        BorderRightColor(v) => BorderLeftColor(v),
        BorderTopLeftRadius(v) => BorderTopRightRadius(v),
        BorderTopRightRadius(v) => BorderTopLeftRadius(v),
        BorderBottomLeftRadius(v) => BorderBottomRightRadius(v),
        BorderBottomRightRadius(v) => BorderBottomLeftRadius(v),
        other => other,
    }
}

pub(crate) fn border_width(side: Side, value: Length) -> D {
    match side {
        Side::Top => D::BorderTopWidth(value),
        Side::Right => D::BorderRightWidth(value),
        Side::Bottom => D::BorderBottomWidth(value),
        Side::Left => D::BorderLeftWidth(value),
    }
}

pub(crate) fn border_style(side: Side, value: BorderStyle) -> D {
    match side {
        Side::Top => D::BorderTopStyle(value),
        Side::Right => D::BorderRightStyle(value),
        Side::Bottom => D::BorderBottomStyle(value),
        Side::Left => D::BorderLeftStyle(value),
    }
}
