//! Painting: a laid-out page into a 2D-Engine scene.
//!
//! The order is [`walk`](crate::walk)'s; this draws what it comes by. A
//! stacking context is an isolated group, so a blend inside stops at it; it
//! gets a layer of its own when something in it blends. An inline element
//! with an effect is a group in the same way.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use otf_2d_engine_color::{BlendMode, BlendSpace, Color as EngineColor};
use otf_2d_engine_draw::{Ink, parse_path};
use otf_2d_engine_geom::{
    Affine, CornerRadii, Path, PathBuilder, PathEl, Point, Rect as GeomRect, RectRadii, Vec2,
};
use otf_2d_engine_scene::{
    BoxShadow, Cap, ColorStop, ContentTag, Dash, DropShadow, EncodeError, Extend, FillRule,
    FontIdentity, FontRef, Glyph, GlyphOptions, ImageRef, Join, LayerOptions, MaskKind, Paint,
    PaintColor, Sampling, Scene, SceneBuilder, SceneUnit, SourceText, StrokeStyle, TextRun, Tiling,
};
use otf_fonts::{FaceId, PositionedRun};
use otf_treeframe_layout::{Content, Face, Fragment, InlineBox, Rect, Sides, TableBorder, Text};
use otf_treeframe_nodes::{
    CancelToken, Error, LineCap, LineJoin, Paint as TreePaint, Shape, ShapeKind, Vector,
};
use otf_treeframe_style::{
    BlendMode as CssBlend, BorderCollapse, BorderStyle, BoxDecorationBreak, Color, ComputedStyle,
    ConicGradient, DecorationStyle, DecorationThickness, Display, GradientCenter,
    GradientDirection, GradientStop, Interpolation, LayerBox, LayerImage, LayerRepeat, LayerSize,
    Length, LengthAuto, LinearGradient, MaskComposite, MaskMode, PositionAxis, RadialExtent,
    RadialGradient, RadialShape, RadialSize, Repeat, svg_paint,
};

use crate::access::{AccessId, AccessTree};
use crate::walk::{
    Looks, Place, RoundRect, Visitor, Walk, inset_radii, piece_shape, px, rounded, sliced,
};

fn encode(e: EncodeError) -> Error {
    Error::invalid(format!("painting: {e}"))
}

/// Refuses a glyph that is only a picture in its font: 2D-Engine draws none, and
/// nothing would be there.
fn bitmaps(
    face: &Face,
    glyphs: &[otf_fonts::PositionedGlyph],
    size: f32,
    text: &str,
) -> Result<(), Error> {
    let bad = |e| Error::invalid(format!("reading a font: {e}"));
    if face.font.bitmap_sizes().map_err(bad)?.is_empty() {
        return Ok(());
    }
    for glyph in glyphs {
        let bitmap = face.font.bitmap(glyph.id, size.max(1.0)).map_err(bad)?;
        if bitmap.is_some() {
            let rest = text.get(glyph.cluster as usize..).unwrap_or_default();
            let what: String = rest.chars().take(1).collect();
            return Err(
                Error::unsupported(format!("\"{what}\" is a bitmap in its font"))
                    .with_subject(what)
                    .with_hint(Some(
                        "Give an emoji font with vector glyphs (COLR), such as Google Fonts' Noto Color Emoji.",
                    )),
            );
        }
    }
    Ok(())
}

/// Whether a background is seen behind its box's border.
fn shows_through(style: &ComputedStyle, border: &Sides) -> bool {
    let sides = [
        (border.top, &style.border_top_color, style.border_top_style),
        (
            border.right,
            &style.border_right_color,
            style.border_right_style,
        ),
        (
            border.bottom,
            &style.border_bottom_color,
            style.border_bottom_style,
        ),
        (
            border.left,
            &style.border_left_color,
            style.border_left_style,
        ),
    ];
    sides.iter().any(|(width, color, line)| {
        *width > 0.0
            && (*line != BorderStyle::Solid || ink(color, &style.color).is_none_or(|c| c.a < 1.0))
    })
}

fn line(path: &mut PathBuilder, from: (f32, f32), to: (f32, f32)) {
    path.move_to(Point::new(f64::from(from.0), f64::from(from.1)));
    path.line_to(Point::new(f64::from(to.0), f64::from(to.1)));
}

/// The stroke of a dashed or dotted border along a line `length` long. CSS
/// leaves the spacing open and asks for corners that are symmetrical
/// (Backgrounds 3 §3.2): a whole number of dots or dashes, one at each end of
/// a line that is not `closed`, with about a width between them.
fn dashes(style: BorderStyle, width: f32, length: f32, closed: bool) -> StrokeStyle {
    let mut stroke = StrokeStyle::new(width);
    // Thin dashes are longer, or they look like dots.
    let (dash, gap) = match (style, width >= 3.0) {
        (BorderStyle::Dotted, _) => (0.0, width * 2.0),
        (_, true) => (width * 2.0, width),
        (_, false) => (width * 3.0, width * 2.0),
    };
    if style == BorderStyle::Dotted {
        stroke.start_cap = Cap::Round;
        stroke.end_cap = Cap::Round;
    }
    let spare = if closed { 0.0 } else { dash };
    let gaps = ((length - spare) / (dash + gap)).round();
    if gaps >= 1.0 {
        // For dots a hair less, or rounding can leave out the one at the end.
        let hair = if dash > 0.0 { 0.0 } else { 0.002 };
        let gap = (length - spare - hair) / gaps - dash;
        if gap > 0.0 {
            stroke.dash = Some(Dash::new(&[dash, gap], 0.0));
        }
    }
    stroke
}

/// The font and image handles of one or more scenes.
///
/// Pages painted with one registry share its handles, so a face or an image
/// has the same handle on every page of a document. Share it only between
/// scenes laid out from the same tree with the same
/// [`Fonts`](otf_treeframe_layout::Fonts): images are told apart by their
/// number in the tree, faces by their number in the fonts.
#[derive(Debug, Default)]
pub struct Registry {
    fonts: Vec<Face>,
    font_refs: HashMap<FaceId, u32>,
    images: Vec<usize>,
    image_refs: HashMap<usize, u32>,
}

impl Registry {
    /// No handles yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The faces drawn so far: the scenes' `FontRef::new(i)` is `fonts()[i]`.
    pub fn fonts(&self) -> &[Face] {
        &self.fonts
    }

    /// The images drawn so far, each by its key in [`ImageSizes::sizes`]:
    /// the scenes' `ImageRef::new(i)` is `images()[i]`.
    pub fn images(&self) -> &[usize] {
        &self.images
    }
}

struct Painter<'p, 's> {
    looks: Looks<'p>,
    sizes: &'p ImageSizes,
    sb: SceneBuilder<'s>,
    reg: &'p mut Registry,
    /// The font handles this scene has recorded.
    declared: std::collections::HashSet<u32>,
    /// What content is tagged with, if it is.
    tags: Option<Tags<'p>>,
    /// How many boxes that repeat another page's are around.
    repeated: usize,
    /// The list item whose marker is being painted.
    marker: Option<usize>,
    /// The markers around this one, and whether they have a tag to close.
    markers: Vec<(Option<usize>, bool)>,
    /// The contexts being painted: what closes them.
    contexts: Vec<Context>,
    /// How many layers each group being painted has open.
    groups: Vec<usize>,
    /// Only text is drawn, in black: what a background is cut to.
    stencil: Option<Stencil>,
    cancel: &'p CancelToken,
}

/// Which text a stencil is made of.
#[derive(Clone, Default)]
struct Stencil {
    /// These spans of its paragraph, on this line; all of it without.
    of: Option<(std::ops::Range<usize>, usize)>,
}

/// The text inside a box, for `background-clip: text`.
#[derive(Clone, Copy)]
enum Inside<'a> {
    /// A box's in-flow descendants.
    Block(&'a Place<'a>),
    /// An inline box's, on the line of one of its pieces; the paragraph's
    /// lines start at the point.
    Inline(&'a Text, &'a InlineBox, usize, (f32, f32)),
}

/// Where a background lies.
struct Ground<'a> {
    /// The border box.
    bounds: Rect,
    r: [f32; 4],
    border: Sides,
    padding: Sides,
    /// What the border box shows.
    area: &'a Path,
    inside: Inside<'a>,
}

impl Ground<'_> {
    /// One of the box's boxes and its corners.
    fn part(&self, part: LayerBox) -> (Rect, [f32; 4]) {
        let Rect {
            x,
            y,
            width: w,
            height: h,
        } = self.bounds;
        MaskArea {
            x,
            y,
            w,
            h,
            r: self.r,
            border: self.border,
            padding: self.padding,
        }
        .part(part)
    }
}

/// One image of a layer and how it repeats.
struct Tiles {
    /// The image's number; a gradient has none.
    node: Option<usize>,
    /// The first image.
    rect: Rect,
    /// The space after each one.
    gap: (f32, f32),
    /// Whether there are more across and down.
    more: (bool, bool),
}

/// The layers of a stacking context being painted.
struct Context {
    /// Its soft masks, each open as a layer.
    masks: Vec<Vec<usize>>,
    /// How many layers its filters opened.
    filters: usize,
    /// It has a layer besides those of its masks.
    layered: bool,
}

/// Names the scene's tags, for [`paint_tagged`]: what a caller's format calls
/// each part of a page, such as PDF's structure elements.
pub trait Tagger {
    /// The tag content is marked with that belongs to `id`: a
    /// [`Role::Text`](otf_treeframe_nodes::Role::Text), a
    /// [`Role::Marker`](otf_treeframe_nodes::Role::Marker) or an image.
    /// `None` marks it with none. Text that follows on with an equal tag
    /// shares it.
    fn tag(&self, id: AccessId) -> Option<ContentTag<'_>>;

    /// Called before anything is drawn, on the page [`Tags::new`] says: opens
    /// and closes every tag, empty, in reading order, so the order does not
    /// hang on what is painted first. By default it does nothing.
    ///
    /// # Errors
    ///
    /// What the scene cannot hold.
    fn outline(&self, scene: &mut SceneBuilder<'_>) -> Result<(), EncodeError> {
        let _ = scene;
        Ok(())
    }
}

/// How a page's content is tagged, for [`paint_tagged`].
#[derive(Clone, Copy)]
pub struct Tags<'a> {
    access: &'a AccessTree,
    tagger: &'a dyn Tagger,
    outline: bool,
}

impl std::fmt::Debug for Tags<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tags")
            .field("access", self.access)
            .field("outline", &self.outline)
            .finish_non_exhaustive()
    }
}

impl<'a> Tags<'a> {
    /// Tags what belongs to the nodes of `access` as `tagger` says. With
    /// `outline` the scene starts with [`Tagger::outline`]: do so on a
    /// document's first page.
    pub const fn new(access: &'a AccessTree, tagger: &'a dyn Tagger, outline: bool) -> Self {
        Self {
            access,
            tagger,
            outline,
        }
    }
}

/// Content whose node painting asks for.
#[derive(Clone, Copy)]
enum Part {
    /// A text node, by number.
    Text(Option<usize>),
    /// An `img` or `svg`, by node.
    Figure(usize),
    /// The marker being painted.
    Marker,
}

/// The images a page draws, as far as painting needs them: their sizes.
/// Decoding them, and giving them to a renderer in the order of
/// [`Registry::images`], is the caller's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageSizes {
    /// Each image's size in pixels. An `img` has its element's index in
    /// document order as its key, the one
    /// [`Content::Image`](otf_treeframe_layout::Content::Image) names; an
    /// image only a style names has any other number.
    pub sizes: HashMap<usize, (f32, f32)>,
    /// The number in [`sizes`](Self::sizes) of each image a
    /// `background-image` or `mask-image` names, by the key in its `url()`.
    /// One that is missing is an error where it is painted.
    pub named: HashMap<String, usize>,
}

/// Paints a laid-out page into a new scene, in CSS px with the page's top
/// left at the origin.
///
/// `styles` and `root` are a [`Page`](otf_treeframe_layout::Page)'s, or a
/// layout's styles and one of the pieces [`fragment`](otf_treeframe_layout::fragment) cuts it into. The
/// scene's font and image handles are `registry`'s, which gains what the
/// page is the first to draw. The page has no background: what shows behind
/// it is the renderer's to say.
///
/// # Errors
///
/// `ERR_TREEFRAME_INVALID` for SVG path data or colours that do not parse and
/// a background or mask whose image is not in `images`; `ERR_TREEFRAME_CANCELLED` once
/// `cancel` is cancelled, which is checked between boxes.
pub fn paint(
    styles: &[ComputedStyle],
    root: &Fragment,
    images: &ImageSizes,
    registry: &mut Registry,
    cancel: &CancelToken,
) -> Result<Scene, Error> {
    paint_page(styles, root, images, registry, cancel, None)
}

/// [`paint`], with the content tagged for a structured document such as a
/// tagged PDF: text and images with the tags `tags` gives, the rest as artifacts,
/// and glyphs with the text they were shaped from. It draws the same.
///
/// # Errors
///
/// As [`paint`].
pub fn paint_tagged(
    styles: &[ComputedStyle],
    root: &Fragment,
    images: &ImageSizes,
    registry: &mut Registry,
    cancel: &CancelToken,
    tags: Tags<'_>,
) -> Result<Scene, Error> {
    paint_page(styles, root, images, registry, cancel, Some(tags))
}

fn paint_page(
    styles: &[ComputedStyle],
    root: &Fragment,
    sizes: &ImageSizes,
    reg: &mut Registry,
    cancel: &CancelToken,
    tags: Option<Tags<'_>>,
) -> Result<Scene, Error> {
    let mut scene = Scene::with_unit(SceneUnit::Pixel);
    let looks = Looks(styles);
    {
        let mut painter = Painter {
            looks,
            sizes,
            sb: SceneBuilder::new(&mut scene),
            reg,
            declared: std::collections::HashSet::new(),
            tags,
            repeated: 0,
            marker: None,
            markers: Vec::new(),
            contexts: Vec::new(),
            groups: Vec::new(),
            stencil: None,
            cancel,
        };
        // CSS composites in gamma-encoded sRGB (2D-Engine D-100).
        painter
            .sb
            .set_blend_space(BlendSpace::Srgb)
            .map_err(encode)?;
        if let Some(tags) = tags.filter(|t| t.outline) {
            tags.tagger.outline(&mut painter.sb).map_err(encode)?;
        }
        Walk { looks }.page(root, &mut painter)?;
        painter.sb.finish().map_err(encode)?;
    }
    Ok(scene)
}

/// The paint an SVG shape draws with.
#[derive(Clone)]
struct SvgPaint {
    fill: Color,
    stroke: Color,
    width: f32,
    cap: LineCap,
    join: LineJoin,
}

impl SvgPaint {
    /// This paint under a shape's or group's own attributes.
    fn with(&self, own: &TreePaint) -> Result<Self, Error> {
        let color = |name: &str, text: &Option<String>, inherited: &Color| match text {
            Some(text) => svg_paint(text)
                .map_err(|why| Error::invalid(format!("svg {name} \"{text}\": {why}"))),
            None => Ok(inherited.clone()),
        };
        Ok(Self {
            fill: color("fill", &own.fill, &self.fill)?,
            stroke: color("stroke", &own.stroke, &self.stroke)?,
            width: own.stroke_width.map_or(self.width, |w| w as f32),
            cap: own.stroke_linecap.unwrap_or(self.cap),
            join: own.stroke_linejoin.unwrap_or(self.join),
        })
    }
}

/// A shape's outline in user units, and whether it takes a fill: all but
/// `line` do, an open `path` or `polyline` as if closed (SVG 2 §13.2).
fn shape_path(kind: &ShapeKind) -> Result<(Path, bool), Error> {
    let mut b = PathBuilder::new();
    let closed = match kind {
        ShapeKind::Path { d } => {
            let path = parse_path(d)
                .map_err(|e| Error::invalid(format!("svg path \"{}\": {e}", short(d))))?;
            return Ok((path, true));
        }
        ShapeKind::Rect {
            x,
            y,
            width,
            height,
            rx,
            ry,
        } => {
            // SVG 2 §10.2: a missing radius takes the other's value, and
            // each is at most half the side.
            let rx = rx.or(*ry).unwrap_or(0.0).min(width / 2.0);
            let ry = ry.or(Some(rx)).unwrap_or(0.0).min(height / 2.0);
            if *width <= 0.0 || *height <= 0.0 {
                return Ok((b.build(), true));
            }
            if rx > 0.0 && ry > 0.0 {
                let d = format!(
                    "M{} {y}H{}A{rx} {ry} 0 0 1 {} {}V{}A{rx} {ry} 0 0 1 {} {}H{}A{rx} {ry} 0 0 1 {x} {}V{}A{rx} {ry} 0 0 1 {} {y}Z",
                    x + rx,
                    x + width - rx,
                    x + width,
                    y + ry,
                    y + height - ry,
                    x + width - rx,
                    y + height,
                    x + rx,
                    y + height - ry,
                    y + ry,
                    x + rx,
                );
                let path = parse_path(&d).map_err(|e| Error::invalid(format!("svg rect: {e}")))?;
                return Ok((path, true));
            }
            b.rect(GeomRect::new(*x, *y, x + width, y + height));
            true
        }
        ShapeKind::Circle { cx, cy, r } => {
            if *r > 0.0 {
                b.circle(Point::new(*cx, *cy), *r);
            }
            true
        }
        ShapeKind::Ellipse { cx, cy, rx, ry } => {
            if *rx > 0.0 && *ry > 0.0 {
                b.ellipse(Point::new(*cx, *cy), Vec2::new(*rx, *ry));
            }
            true
        }
        ShapeKind::Line { x1, y1, x2, y2 } => {
            b.move_to(Point::new(*x1, *y1));
            b.line_to(Point::new(*x2, *y2));
            false
        }
        ShapeKind::Polyline { points } | ShapeKind::Polygon { points } => {
            for (i, [px, py]) in points.iter().enumerate() {
                if i == 0 {
                    b.move_to(Point::new(*px, *py));
                } else {
                    b.line_to(Point::new(*px, *py));
                }
            }
            if matches!(kind, ShapeKind::Polygon { .. }) && !points.is_empty() {
                b.close();
            }
            true
        }
        ShapeKind::Group { .. } => true,
        other => {
            return Err(Error::unsupported(format!("svg <{}>", other.name())));
        }
    };
    Ok((b.build(), closed))
}

/// The start of `text`, for error messages.
fn short(text: &str) -> String {
    match text.char_indices().nth(40) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}

/// A text decoration's line: from `x0` to `x1`, its top edge at `top`.
#[derive(Clone, Copy)]
struct DecorationLine {
    x0: f32,
    x1: f32,
    top: f32,
    thickness: f32,
    style: DecorationStyle,
}

fn blend_mode(mode: CssBlend) -> BlendMode {
    match mode {
        CssBlend::Normal => BlendMode::SrcOver,
        CssBlend::Multiply => BlendMode::Multiply,
        CssBlend::Screen => BlendMode::Screen,
        CssBlend::Overlay => BlendMode::Overlay,
        CssBlend::Darken => BlendMode::Darken,
        CssBlend::Lighten => BlendMode::Lighten,
        CssBlend::ColorDodge => BlendMode::ColorDodge,
        CssBlend::ColorBurn => BlendMode::ColorBurn,
        CssBlend::HardLight => BlendMode::HardLight,
        CssBlend::SoftLight => BlendMode::SoftLight,
        CssBlend::Difference => BlendMode::Difference,
        CssBlend::Exclusion => BlendMode::Exclusion,
        CssBlend::Hue => BlendMode::Hue,
        CssBlend::Saturation => BlendMode::Saturation,
        CssBlend::Color => BlendMode::Color,
        CssBlend::Luminosity => BlendMode::Luminosity,
    }
}

/// The box a mask lies on, for its geometry.
struct MaskArea {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: [f32; 4],
    border: Sides,
    padding: Sides,
}

impl MaskArea {
    fn of(at: &Place<'_>) -> Self {
        Self {
            x: at.x,
            y: at.y,
            w: at.frag.rect.width,
            h: at.frag.rect.height,
            r: at.shape.r,
            border: at.border,
            padding: at.frag.padding,
        }
    }

    /// One of the element's boxes and its corners.
    fn part(&self, part: LayerBox) -> (Rect, [f32; 4]) {
        let d = match part {
            // A background's text is a stencil of its own.
            LayerBox::Border | LayerBox::Text => Sides::default(),
            LayerBox::Padding => self.border,
            LayerBox::Content => add(&self.border, &self.padding),
            LayerBox::NoClip => {
                return (
                    Rect::new(
                        self.x - FAR,
                        self.y - FAR,
                        self.w + 2.0 * FAR,
                        self.h + 2.0 * FAR,
                    ),
                    [0.0; 4],
                );
            }
        };
        (
            Rect::new(
                self.x + d.left,
                self.y + d.top,
                (self.w - d.left - d.right).max(0.0),
                (self.h - d.top - d.bottom).max(0.0),
            ),
            inset_radii(self.r, &d),
        )
    }
}

/// Past anything a page shows of an element, for `mask-clip: no-clip`.
const FAR: f32 = 16_384.0;

/// A colour as the engine paints it; `currentcolor` takes `current`.
fn ink(color: &Color, current: &Color) -> Option<EngineColor> {
    match color {
        Color::Ink(Ink::Rgb(c)) => Some(*c),
        Color::CurrentColor(alpha) => match current {
            Color::Ink(Ink::Rgb(c)) => Some(c.with_alpha_multiplied(*alpha)),
            _ => None,
        },
        _ => None,
    }
}

fn solid(color: EngineColor) -> Paint {
    Paint::Solid(PaintColor::from(color))
}

impl<'p> Painter<'p, '_> {
    fn style(&self, index: usize) -> &'p ComputedStyle {
        self.looks.get(index)
    }

    /// The tag of what `part` belongs to; `None` where it is no content: in
    /// a copy of a box another page has, or with no tags.
    fn element(&self, part: Part) -> Option<ContentTag<'p>> {
        let Tags { access, tagger, .. } = self.tags.filter(|_| self.repeated == 0)?;
        let id = match (part, self.marker) {
            (_, Some(item)) => access.marker(item),
            (Part::Text(number), None) => access.of_text(number?),
            (Part::Figure(node), None) => access.of(node),
            (Part::Marker, None) => None,
        };
        tagger.tag(id?)
    }

    /// Tags what follows. Gives whether there is a tag to
    /// [`close`](Self::close).
    fn open(&mut self, tag: Option<ContentTag<'_>>) -> Result<bool, Error> {
        let Some(tag) = tag else {
            return Ok(false);
        };
        self.sb.push_tag(&tag).map_err(encode)?;
        Ok(true)
    }

    /// Tags what follows as decoration.
    fn open_artifact(&mut self) -> Result<bool, Error> {
        if self.tags.is_some() {
            self.sb
                .push_tag(&ContentTag::role("Artifact"))
                .map_err(encode)?;
        }
        Ok(self.tags.is_some())
    }

    fn close(&mut self, opened: bool) -> Result<(), Error> {
        if opened {
            self.sb.pop_tag().map_err(encode)?;
        }
        Ok(())
    }

    /// Opens a layer for each `drop-shadow()`: a later one in the list is
    /// cast by the earlier ones too, so it is outside them. Gives how many.
    fn push_filters(&mut self, style: &ComputedStyle, place: Affine) -> Result<usize, Error> {
        let mut pushed = 0;
        for shadow in style.filter.iter().rev() {
            let Some(color) = ink(&shadow.color, &style.color).filter(|c| c.a > 0.0) else {
                continue;
            };
            let [dx, dy, sigma] = [shadow.x.clone(), shadow.y.clone(), shadow.deviation.clone()]
                .map(|v| f64::from(px(&v, 0.0)));
            let shadow = DropShadow {
                offset: Vec2::new(dx, dy),
                sigma: sigma.max(0.0),
                color: PaintColor::from(color),
            };
            self.sb
                .push_layer_with_shadows(&LayerOptions::default(), &[shadow], place, None)
                .map_err(encode)?;
            pushed += 1;
        }
        Ok(pushed)
    }

    /// The soft masks a style needs, each with the mask layers it draws:
    /// under `intersect` one apiece, less those that hide nothing.
    fn masks(&self, style: &ComputedStyle, area: &MaskArea) -> Vec<Vec<usize>> {
        let count = style.mask_image.len();
        if count == 0 {
            return Vec::new();
        }
        if style.mask_composite == MaskComposite::Add {
            return vec![(0..count).collect()];
        }
        // A layer as large as its box hides nothing when opaque, if that
        // box is all the mask lets show or the image repeats over it.
        let fills = matches!(
            style.mask_size,
            LayerSize::Cover
                | LayerSize::Contain
                | LayerSize::Lengths(LengthAuto::Auto, LengthAuto::Auto)
        );
        let (origin, _) = area.part(style.mask_origin);
        let (clip, _) = area.part(style.mask_clip);
        let covers = style.mask_mode != MaskMode::Luminance
            && (style.mask_repeat == LayerRepeat::BOTH || (fills && origin == clip));
        let mut out: Vec<Vec<usize>> = style
            .mask_image
            .iter()
            .enumerate()
            .filter(|(_, m)| !(covers && m.is_opaque()))
            .map(|(i, _)| vec![i])
            .collect();
        if out.is_empty() {
            // The mask still ends at its clip.
            out.push(vec![0]);
        }
        out
    }

    /// Draws one soft mask, closing the content it masks.
    fn mask(
        &mut self,
        layers: &[usize],
        style: &ComputedStyle,
        area: &MaskArea,
        outer: Affine,
    ) -> Result<(), Error> {
        let luminance = style.mask_mode == MaskMode::Luminance;
        let single = layers.len() == 1;
        let kind = if luminance && single {
            MaskKind::Luminosity
        } else {
            MaskKind::Alpha
        };
        self.sb.push_mask(kind).map_err(encode)?;
        // The last layer of the list is at the bottom.
        for i in layers.iter().rev() {
            let Some(image) = style.mask_image.get(*i) else {
                continue;
            };
            if luminance && !single {
                // Each layer's own light, as alpha: black over its shape.
                let (clip, r) = area.part(style.mask_clip);
                let shape = rounded(clip.x, clip.y, clip.width, clip.height, r);
                self.sb
                    .push_layer(BlendMode::SrcOver, 1.0, Affine::IDENTITY, None)
                    .map_err(encode)?;
                self.sb
                    .fill(FillRule::NonZero, outer, &solid(EngineColor::BLACK), &shape)
                    .map_err(encode)?;
                self.sb.push_mask(MaskKind::Luminosity).map_err(encode)?;
                self.mask_layer(image, style, area, outer)?;
                self.sb.pop_layer().map_err(encode)?;
                self.sb.pop_layer().map_err(encode)?;
            } else {
                self.mask_layer(image, style, area, outer)?;
            }
        }
        self.sb.pop_layer().map_err(encode)
    }

    /// Draws one mask layer: its image, sized, placed and repeated within
    /// the mask's clip (CSS Masking 1 §7, as CSS Backgrounds 3 §3).
    fn mask_layer(
        &mut self,
        image: &LayerImage,
        style: &ComputedStyle,
        area: &MaskArea,
        outer: Affine,
    ) -> Result<(), Error> {
        let (origin, _) = area.part(style.mask_origin);
        let (clip, r) = area.part(style.mask_clip);
        let tiles = self.tiles(
            image,
            style.mask_size.clone(),
            style.mask_position.clone(),
            style.mask_repeat,
            origin,
        )?;
        let Some(tiles) = tiles.filter(|_| clip.width > 0.0 && clip.height > 0.0) else {
            return Ok(());
        };
        let shape = rounded(clip.x, clip.y, clip.width, clip.height, r);
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&shape))
            .map_err(encode)?;
        // Only the alpha counts, and stops have no `currentcolor` left.
        self.draw_tiles(image, &Color::black(), &tiles, clip, outer)?;
        self.sb.pop_layer().map_err(encode)
    }

    /// Sizes and places a layer's image in the box `origin` (CSS
    /// Backgrounds 3 §3.4–§3.9). `None` when it has no size.
    fn tiles(
        &self,
        image: &LayerImage,
        size: LayerSize,
        position: GradientCenter,
        repeat: LayerRepeat,
        origin: Rect,
    ) -> Result<Option<Tiles>, Error> {
        let node = match image {
            LayerImage::Url(key) => match self.sizes.named.get(key) {
                Some(node) => Some(*node),
                None => return Err(Error::invalid(format!("image \"{key}\": not decoded"))),
            },
            _ => None,
        };
        // An image has a size and proportions, a gradient neither.
        let natural = node.map(|n| self.intrinsic(n));
        let (ow, oh) = (origin.width, origin.height);
        let (mut tw, mut th) = match (&size, natural) {
            (LayerSize::Cover | LayerSize::Contain, None) => (ow, oh),
            (size @ (LayerSize::Cover | LayerSize::Contain), Some((nw, nh))) => {
                let (sx, sy) = (ow / nw.max(1.0), oh / nh.max(1.0));
                let s = if *size == LayerSize::Cover {
                    sx.max(sy)
                } else {
                    sx.min(sy)
                };
                (nw * s, nh * s)
            }
            (LayerSize::Lengths(w, h), natural) => {
                let side = |v: &LengthAuto, base: f32| match v {
                    LengthAuto::Auto => None,
                    LengthAuto::Length(l) => Some(px(l, base)),
                };
                match (side(w, ow), side(h, oh), natural) {
                    (Some(w), Some(h), _) => (w, h),
                    (None, None, None) => (ow, oh),
                    (None, None, Some(size)) => size,
                    (Some(w), None, None) => (w, oh),
                    (None, Some(h), None) => (ow, h),
                    (Some(w), None, Some((nw, nh))) => (w, w * nh / nw.max(1.0)),
                    (None, Some(h), Some((nw, nh))) => (h * nw / nh.max(1.0), h),
                }
            }
        };
        if !(tw > 0.0 && th > 0.0) {
            return Ok(None);
        }
        // `round` resizes to fit a whole number; the other side follows if
        // its size is `auto`.
        let fit = |side: f32, room: f32| {
            let count = (room / side).round().max(1.0);
            if room > 0.0 { room / count } else { side }
        };
        let auto = |vertical: bool| match &size {
            LayerSize::Lengths(w, h) => {
                natural.is_some() && (if vertical { h } else { w }) == &LengthAuto::Auto
            }
            _ => false,
        };
        let (rx, ry) = (repeat.x == Repeat::Round, repeat.y == Repeat::Round);
        if rx {
            let fitted = fit(tw, ow);
            if !ry && auto(true) {
                th *= fitted / tw;
            }
            tw = fitted;
        }
        if ry {
            let fitted = fit(th, oh);
            if !rx && auto(false) {
                tw *= fitted / th;
            }
            th = fitted;
        }
        // Where the first one is, the space after it and whether more follow.
        let axis = |a: PositionAxis, room: f32, size: f32, repeat: Repeat| {
            let count = (room / size + 0.001).floor();
            if repeat == Repeat::Space && count >= 2.0 {
                return (0.0, (room - count * size) / (count - 1.0), true);
            }
            let left = room - size;
            let offset = px(&a.offset, left);
            let offset = if a.from_end { left - offset } else { offset };
            let more = matches!(repeat, Repeat::Repeat | Repeat::Round);
            (offset, 0.0, more)
        };
        let (x, gap_x, across) = axis(position.x, ow, tw, repeat.x);
        let (y, gap_y, down) = axis(position.y, oh, th, repeat.y);
        Ok(Some(Tiles {
            node,
            rect: Rect::new(origin.x + x, origin.y + y, tw, th),
            gap: (gap_x.max(0.0), gap_y.max(0.0)),
            more: (across, down),
        }))
    }

    /// Draws a layer's images as far as `clip` reaches.
    fn draw_tiles(
        &mut self,
        image: &LayerImage,
        current: &Color,
        tiles: &Tiles,
        clip: Rect,
        outer: Affine,
    ) -> Result<(), Error> {
        let tile = tiles.rect;
        let (tw, th) = (tile.width, tile.height);
        // Where the tiles lie: all of the clip along an axis that repeats.
        let spans = |repeat: bool, at: f32, size: f32, from: f32, room: f32| {
            let whole = at <= from + 0.01 && at + size >= from + room - 0.01;
            if repeat && !whole {
                (from, room, true)
            } else {
                (at, size, false)
            }
        };
        let (x, w, across) = spans(tiles.more.0, tile.x, tw, clip.x, clip.width);
        let (y, h, down) = spans(tiles.more.1, tile.y, th, clip.y, clip.height);
        if !across && !down {
            return self.layer_tile(image, tiles.node, current, tile, outer);
        }
        let (left, top) = (f64::from(tile.x), f64::from(tile.y));
        let rect = GeomRect::new(
            left,
            top,
            left + f64::from(tw.max(MIN_TILE)),
            top + f64::from(th.max(MIN_TILE)),
        );
        let mut tiling = Tiling::new(rect);
        tiling.x_step += f64::from(tiles.gap.0);
        tiling.y_step += f64::from(tiles.gap.1);
        self.sb.push_pattern(&tiling).map_err(encode)?;
        self.layer_tile(image, tiles.node, current, tile, Affine::IDENTITY)?;
        let pattern = self.sb.pop_pattern().map_err(encode)?;
        let paint = Paint::Pattern {
            pattern,
            transform: self.sb.intern_transform(Affine::IDENTITY).map_err(encode)?,
            color: None,
        };
        let over = rounded(x, y, w, h, [0.0; 4]);
        self.sb
            .fill(FillRule::NonZero, outer, &paint, &over)
            .map_err(encode)
    }

    /// One image of a layer.
    fn layer_tile(
        &mut self,
        image: &LayerImage,
        node: Option<usize>,
        current: &Color,
        tile: Rect,
        outer: Affine,
    ) -> Result<(), Error> {
        let Rect {
            x,
            y,
            width: w,
            height: h,
        } = tile;
        if let Some(node) = node {
            return self.image(
                node,
                Rect::new(0.0, 0.0, w, h),
                Rect::new(0.0, 0.0, w, h),
                x,
                y,
                [0.0; 4],
                outer,
            );
        }
        match self.layer_paint(image, current, x, y, w, h)? {
            Some(drawn) => self.fill_shaped(drawn, &rounded(x, y, w, h, [0.0; 4]), outer),
            None => Ok(()),
        }
    }

    /// A gradient over the box at (`x`, `y`), `w` × `h`, as
    /// [`Self::fill_shaped`] takes it.
    fn layer_paint(
        &mut self,
        image: &LayerImage,
        current: &Color,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Result<Option<(Paint, Affine)>, Error> {
        Ok(match image {
            LayerImage::Linear(g) => self
                .gradient(g, current, x, y, w, h)?
                .map(|paint| (paint, Affine::IDENTITY)),
            LayerImage::Radial(g) => self.radial(g, current, x, y, w, h)?,
            LayerImage::Conic(g) => self
                .conic(g, current, x, y, w, h)?
                .map(|paint| (paint, Affine::IDENTITY)),
            _ => None,
        })
    }

    /// Fills `area` with a gradient and the transform [`Self::radial`] gives
    /// with it.
    fn fill_shaped(
        &mut self,
        (paint, shape): (Paint, Affine),
        area: &Path,
        outer: Affine,
    ) -> Result<(), Error> {
        // An ellipse is a circle under `shape`; the area goes in with the
        // inverse, so it lands where it was.
        let area = match shape.inverse() {
            Some(inverse) if shape != Affine::IDENTITY => area.transformed(inverse),
            _ => area.clone(),
        };
        self.sb
            .fill(FillRule::NonZero, shape.then(outer), &paint, &area)
            .map_err(encode)
    }

    #[allow(clippy::too_many_arguments)]
    fn background(
        &mut self,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        at: &Place<'_>,
        outer: Affine,
    ) -> Result<(), Error> {
        let frag = at.frag;
        let cut = [false, frag.cut_before, false, frag.cut_after];
        self.shadows(style, false, x, y, w, h, r, cut, outer)?;
        if (w <= 0.0 || h <= 0.0) && frag.areas.is_empty() {
            return Ok(());
        }
        // A table's row or row group shows behind its cells only, without
        // corners, as in Chrome; its image is placed on the whole of it, a
        // cell that spans more rows included.
        let part = matches!(
            style.display,
            Display::TableRow
                | Display::TableRowGroup
                | Display::TableHeaderGroup
                | Display::TableFooterGroup
        );
        let (area, place_h) = if part {
            let mut b = PathBuilder::new();
            let mut low = h;
            for a in &frag.areas {
                let mut cell = Rect::new(x + a.x, y + a.y, a.width, a.height);
                if style.border_collapse == BorderCollapse::Collapse {
                    cell = snapped(cell);
                }
                let cell = rounded(cell.x, cell.y, cell.width, cell.height, [0.0; 4]);
                append(&cell, &mut b);
                low = low.max(a.y + a.height);
            }
            (b.build(), low)
        } else if collapsing(style) && r == [0.0; 4] {
            let cell = snapped(Rect::new(x, y, w, h));
            (rounded(cell.x, cell.y, cell.width, cell.height, r), h)
        } else {
            (rounded(x, y, w, h, r), h)
        };
        // Positioned on the padding box, painted over the border box.
        let b = &frag.border;
        let ground = Ground {
            bounds: Rect::new(x, y, w, place_h),
            r,
            border: *b,
            padding: frag.padding,
            area: &area,
            inside: Inside::Block(at),
        };
        self.background_fill(style, &ground, outer)?;
        let (_, b) = sliced(frag, style, w, h);
        self.inset_shadows(style, x, y, w, h, r, &b, outer)
    }

    /// The box's inset shadows, inside its padding box: over its
    /// background, under its borders. A piece of a cut box has its own all
    /// round, as in Chrome.
    #[allow(clippy::too_many_arguments)]
    fn inset_shadows(
        &mut self,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        b: &Sides,
        outer: Affine,
    ) -> Result<(), Error> {
        self.shadows(
            style,
            true,
            x + b.left,
            y + b.top,
            (w - b.left - b.right).max(0.0),
            (h - b.top - b.bottom).max(0.0),
            inset_radii(r, b),
            [false; 4],
            outer,
        )
    }

    /// The box's outer or its inset shadows (CSS Backgrounds 3 §6.1), the
    /// first of the list on top, around the box (`x`, `y`, `w`, `h`) with
    /// corners `r`. An outer shadow stops at an edge a line or page break
    /// cut (`cut`: left, top, right, bottom), as if the whole box's shadow
    /// were sliced with it.
    #[allow(clippy::too_many_arguments)]
    fn shadows(
        &mut self,
        style: &ComputedStyle,
        inset: bool,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        cut: [bool; 4],
        outer: Affine,
    ) -> Result<(), Error> {
        let opaque = matches!(ink(&style.background_color, &style.color), Some(c) if c.a >= 1.0);
        for s in style.box_shadow.iter().rev().filter(|s| s.inset == inset) {
            let Some(color) = ink(&s.color, &style.color).filter(|c| c.a > 0.0) else {
                continue;
            };
            let [dx, dy, blur, spread] =
                [s.x.clone(), s.y.clone(), s.blur.clone(), s.spread.clone()]
                    .map(|v| f64::from(px(&v, 0.0)));
            if dx == 0.0 && dy == 0.0 && blur == 0.0 && spread == 0.0 {
                continue;
            }
            // Further than the shadow shows from the box.
            let reach = 2.0 * blur + spread.abs() + dx.abs().max(dy.abs()) + 2.0;
            let [x0, y0] = [x, y].map(f64::from);
            let (x1, y1) = (f64::from(x + w), f64::from(y + h));
            let grow = |cut: bool| if cut { reach } else { 0.0 };
            let [left, top, right, bottom] = cut;
            let rect = GeomRect::new(
                x0 - grow(left),
                y0 - grow(top),
                x1 + grow(right),
                y1 + grow(bottom),
            );
            let [tl, tr, br, bl] = r.map(f64::from);
            let shadow = BoxShadow {
                rect,
                radii: RectRadii::new(tl, tr, br, bl).into(),
                offset: Vec2::new(dx, dy),
                blur,
                spread,
                inset,
            };
            let sliced = cut.contains(&true);
            if sliced {
                let far = |cut: bool| if cut { 0.0 } else { 2.0 * reach };
                let mut b = PathBuilder::new();
                b.rect(GeomRect::new(
                    x0 - far(left),
                    y0 - far(top),
                    x1 + far(right),
                    y1 + far(bottom),
                ));
                self.sb
                    .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&b.build()))
                    .map_err(encode)?;
            }
            if blur > 0.0 {
                self.sb
                    .box_shadow(&shadow, outer, PaintColor::from(color))
                    .map_err(encode)?;
            } else {
                self.hard_shadow(&shadow, reach, opaque, color, outer)?;
            }
            if sliced {
                self.sb.pop_layer().map_err(encode)?;
            }
        }
        Ok(())
    }

    /// A shadow with no blur, such as a ring, as a filled path: sharp at
    /// any scale in PDF and SVG, where a blurred one is an image or a
    /// filter. `opaque` is whether the box paints over its own area, which
    /// then hides the seam between the two.
    fn hard_shadow(
        &mut self,
        shadow: &BoxShadow,
        reach: f64,
        opaque: bool,
        color: EngineColor,
        outer: Affine,
    ) -> Result<(), Error> {
        // Corners are circular here, so either radius of one will do.
        let path = |(rect, r): (GeomRect, CornerRadii)| {
            let mut b = PathBuilder::new();
            b.rounded_rect(
                rect,
                RectRadii::new(
                    r.top_left.x,
                    r.top_right.x,
                    r.bottom_right.x,
                    r.bottom_left.x,
                ),
            );
            b.build()
        };
        let around = |rect: GeomRect| {
            let mut b = PathBuilder::new();
            b.rect(GeomRect::new(
                rect.x0 - reach,
                rect.y0 - reach,
                rect.x1 + reach,
                rect.y1 + reach,
            ));
            b.build()
        };
        let (rect, radii) = shadow.box_shape();
        let shape = shadow.shadow_shape();
        let centered = shadow.offset == Vec2::new(0.0, 0.0);
        let paint = solid(color);
        let fill = |this: &mut Self, area: &Path| {
            this.sb
                .fill(FillRule::NonZero, outer, &paint, area)
                .map_err(encode)
        };
        if shadow.inset {
            // The box less the hole its shadow falls around.
            let Some(hole) = shape else {
                return fill(self, &path((rect, radii)));
            };
            if centered {
                if shadow.spread < 0.0 {
                    return Ok(());
                }
                return fill(self, &ring(&[path((rect, radii)), path(hole)]));
            }
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&path((rect, radii))))
                .map_err(encode)?;
            fill(self, &ring(&[around(rect), path(hole)]))?;
            return self.sb.pop_layer().map_err(encode);
        }
        let Some(shape) = shape else { return Ok(()) };
        // The part under the box is not drawn, or, under an opaque one,
        // only its outermost pixel.
        let tuck = if opaque && rect.width() > 2.0 && rect.height() > 2.0 {
            1.0
        } else {
            0.0
        };
        let less = |r: f64| (r - tuck).max(0.0);
        let hidden = path((
            GeomRect::new(
                rect.x0 + tuck,
                rect.y0 + tuck,
                rect.x1 - tuck,
                rect.y1 - tuck,
            ),
            radii.map(|r| Vec2::new(less(r.x), less(r.y))),
        ));
        if centered {
            if shadow.spread < 0.0 {
                return Ok(());
            }
            return fill(self, &ring(&[path(shape), hidden]));
        }
        let visible = ring(&[around(rect), hidden]);
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&visible))
            .map_err(encode)?;
        fill(self, &path(shape))?;
        self.sb.pop_layer().map_err(encode)
    }

    /// Fills `ground` with `style`'s background: the colour, then its
    /// images, the last of the list first. A `background-blend-mode` mixes
    /// each image with what of the background is under it.
    fn background_fill(
        &mut self,
        style: &ComputedStyle,
        ground: &Ground<'_>,
        outer: Affine,
    ) -> Result<(), Error> {
        let color = ink(&style.background_color, &style.color).filter(|c| c.a > 0.0);
        let images = &style.background_image;
        let count = images.iter().filter(|i| **i != LayerImage::None).count();
        if color.is_none() && count == 0 {
            return Ok(());
        }
        // Lists repeat until every image has a value; the colour goes with
        // the last image.
        let clip = |i: usize| nth(&style.background_clip, i, LayerBox::Border);
        let last = images.len().saturating_sub(1);
        // Text is cut out once if everything is cut to it.
        let all = (0..=last).all(|i| clip(i) == LayerBox::Text);
        if all {
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, Affine::IDENTITY, None)
                .map_err(encode)?;
        }
        let blend = blend_mode(style.background_blend_mode);
        let mixes = blend != BlendMode::SrcOver && count + usize::from(color.is_some()) > 1;
        if mixes {
            let isolated = LayerOptions {
                isolated: true,
                ..LayerOptions::default()
            };
            self.sb
                .push_layer_with(&isolated, Affine::IDENTITY, None)
                .map_err(encode)?;
        }
        if let Some(color) = color {
            let part = clip(last);
            let cut = self.open_text(part, all)?;
            let inner;
            let area = match part {
                LayerBox::Padding | LayerBox::Content => {
                    let (b, r) = ground.part(part);
                    inner = rounded(b.x, b.y, b.width, b.height, r);
                    &inner
                }
                _ => ground.area,
            };
            self.sb
                .fill(FillRule::NonZero, outer, &solid(color), area)
                .map_err(encode)?;
            self.close_text(cut, ground, outer)?;
        }
        for (i, image) in images.iter().enumerate().rev() {
            if *image == LayerImage::None {
                continue;
            }
            if mixes {
                self.sb
                    .push_layer(blend, 1.0, Affine::IDENTITY, None)
                    .map_err(encode)?;
            }
            let cut = self.open_text(clip(i), all)?;
            self.background_image(style, i, image, clip(i), ground, outer)?;
            self.close_text(cut, ground, outer)?;
            if mixes {
                self.sb.pop_layer().map_err(encode)?;
            }
        }
        if mixes {
            self.sb.pop_layer().map_err(encode)?;
        }
        self.close_text(all, ground, outer)
    }

    /// Before what a layer of a background draws: whether the text inside
    /// cuts it, unless it cuts the whole background already.
    fn open_text(&mut self, clip: LayerBox, whole: bool) -> Result<bool, Error> {
        let cut = clip == LayerBox::Text && !whole;
        if cut {
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, Affine::IDENTITY, None)
                .map_err(encode)?;
        }
        Ok(cut)
    }

    /// After it: masks it with the text inside.
    fn close_text(&mut self, cut: bool, ground: &Ground<'_>, outer: Affine) -> Result<(), Error> {
        if !cut {
            return Ok(());
        }
        self.sb.push_mask(MaskKind::Alpha).map_err(encode)?;
        let tags = self.tags.take();
        let around = self.stencil.take();
        let drawn = match ground.inside {
            Inside::Block(at) => {
                self.stencil = Some(Stencil::default());
                Walk { looks: self.looks }.text(self, at)
            }
            Inside::Inline(text, b, line, (x, y)) => {
                self.stencil = Some(Stencil {
                    of: Some((b.spans.clone(), line)),
                });
                std::iter::once(None)
                    .chain((0..text.groups.len()).map(Some))
                    .try_for_each(|group| self.runs(text, group, x, y, outer))
            }
        };
        self.stencil = around;
        self.tags = tags;
        drawn?;
        self.sb.pop_layer().map_err(encode)?;
        self.sb.pop_layer().map_err(encode)
    }

    /// Draws `style`'s background image number `i` over `ground`.
    fn background_image(
        &mut self,
        style: &ComputedStyle,
        i: usize,
        image: &LayerImage,
        clip: LayerBox,
        ground: &Ground<'_>,
        outer: Affine,
    ) -> Result<(), Error> {
        let (origin, _) = ground.part(nth(&style.background_origin, i, LayerBox::Padding));
        let repeat = nth(&style.background_repeat, i, LayerRepeat::BOTH);
        let start = PositionAxis::start(Length::ZERO);
        let position = nth(
            &style.background_position,
            i,
            GradientCenter {
                x: start.clone(),
                y: start,
            },
        );
        let size = nth(&style.background_size, i, LayerSize::AUTO);
        let Some(tiles) = self.tiles(image, size, position, repeat, origin)? else {
            // Only an axis of no size draws nothing.
            return Ok(());
        };
        let (part, r) = ground.part(clip);
        let inner = matches!(clip, LayerBox::Padding | LayerBox::Content)
            .then(|| rounded(part.x, part.y, part.width, part.height, r));
        let area = inner.as_ref().unwrap_or(ground.area);
        let Rect {
            x,
            y,
            width: w,
            height: h,
        } = origin;
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        let t = tiles.rect;
        let whole = tiles.node.is_none()
            && near(t.x, x)
            && near(t.y, y)
            && near(t.width, w)
            && near(t.height, h);
        // Under a border it starts again on each side, as `repeat` says (CSS
        // Backgrounds 3 §2.4): drawn so where the border lets it be seen.
        let seen = clip == LayerBox::Border && shows_through(style, &ground.border)
            || origin != ground.part(LayerBox::Padding).0;
        if whole && !(w >= 1.0 && h >= 1.0 && seen) {
            return match self.layer_paint(image, &style.color, x, y, w, h)? {
                Some(drawn) => self.fill_shaped(drawn, area, outer),
                None => Ok(()),
            };
        }
        // A thin box in a wide border shows many: the pattern below draws them.
        let few = part.width / w * (part.height / h) <= 64.0;
        if whole && few && tiles.more == (true, true) {
            let across = |before: f32, after: f32, size: f32| {
                -((before / size).ceil().max(0.0) as i32)..=(after / size).ceil().max(0.0) as i32
            };
            let right = part.x + part.width - x - w;
            let bottom = part.y + part.height - y - h;
            for row in across(y - part.y, bottom, h) {
                for column in across(x - part.x, right, w) {
                    let (x, y) = (x + column as f32 * w, y + row as f32 * h);
                    let tile = rounded(x, y, w, h, [0.0; 4]);
                    self.sb
                        .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&tile))
                        .map_err(encode)?;
                    if let Some(drawn) = self.layer_paint(image, &style.color, x, y, w, h)? {
                        self.fill_shaped(drawn, area, outer)?;
                    }
                    self.sb.pop_layer().map_err(encode)?;
                }
            }
            return Ok(());
        }
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(area))
            .map_err(encode)?;
        self.draw_tiles(image, &style.color, &tiles, part, outer)?;
        self.sb.pop_layer().map_err(encode)
    }

    /// A `radial-gradient()` over the box at (`x`, `y`), `w` × `h` (CSS
    /// Images 3 §3.2): its paint, and the transform that stretches its
    /// circle into an ellipse.
    #[allow(clippy::too_many_arguments)]
    fn radial(
        &mut self,
        g: &RadialGradient,
        current: &Color,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Result<Option<(Paint, Affine)>, Error> {
        let (cx, cy) = centered(g.center.clone(), w, h);
        // Distances to the sides, and the corners as offsets from the centre.
        let (left, right, top, bottom) = (cx.abs(), (w - cx).abs(), cy.abs(), (h - cy).abs());
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        let hypot = |(a, b): (f32, f32)| (a * a + b * b).sqrt();
        let pick = |farthest: bool| {
            let mut best = corners[0];
            for c in corners {
                let better = if farthest {
                    hypot(c) > hypot(best)
                } else {
                    hypot(c) < hypot(best)
                };
                if better {
                    best = c;
                }
            }
            best
        };
        let sides = |farthest: bool| {
            if farthest {
                (left.max(right), top.max(bottom))
            } else {
                (left.min(right), top.min(bottom))
            }
        };
        let (rx, ry) = match (g.shape, g.size.clone()) {
            (_, RadialSize::Radius(r)) => {
                let r = px(&r, w);
                (r, r)
            }
            (_, RadialSize::Radii(a, b)) => (px(&a, w), px(&b, h)),
            (RadialShape::Circle, RadialSize::Extent(e)) => {
                let r = match e {
                    RadialExtent::ClosestSide => left.min(right).min(top).min(bottom),
                    RadialExtent::FarthestSide => left.max(right).max(top).max(bottom),
                    RadialExtent::ClosestCorner => hypot(pick(false)),
                    RadialExtent::FarthestCorner => hypot(pick(true)),
                };
                (r, r)
            }
            (RadialShape::Ellipse, RadialSize::Extent(e)) => match e {
                RadialExtent::ClosestSide => sides(false),
                RadialExtent::FarthestSide => sides(true),
                // Through the corner, with the aspect ratio of the
                // matching side size.
                RadialExtent::ClosestCorner | RadialExtent::FarthestCorner => {
                    let farthest = e == RadialExtent::FarthestCorner;
                    let (sx, sy) = sides(farthest);
                    let (dx, dy) = pick(farthest);
                    if sx <= 0.0 || sy <= 0.0 {
                        (0.0, 0.0)
                    } else {
                        let k = sx / sy;
                        let ry = ((dx / k).powi(2) + dy * dy).sqrt();
                        (k * ry, ry)
                    }
                }
            },
        };
        if g.stops.is_empty() {
            return Ok(None);
        }
        // A shape with no size paints as its last colour (CSS Images 3
        // §3.2.3), as a zero-height ellipse does and as near as matters for
        // the others.
        if rx <= 0.01 || ry <= 0.01 || !rx.is_finite() || !ry.is_finite() {
            let last = g.stops.last().map(|s| &s.color);
            let color = last
                .and_then(|c| ink(c, current))
                .unwrap_or(EngineColor::TRANSPARENT);
            return Ok(Some((solid(color), Affine::IDENTITY)));
        }
        // The gradient ray runs right from the centre; stops past 100% go
        // further out, so the circle grows to reach the last one.
        let (stops, reach) = if g.repeating {
            let ranged = self.ranged(&g.stops, g.interpolation, current, rx, true)?;
            let Some(ranged) = ranged else {
                return Ok(last_color(&g.stops, current).map(|c| (c, Affine::IDENTITY)));
            };
            // The circle holds one turn from the centre, so the stops go
            // round until the first is where it was.
            let period = ranged.to - ranged.from;
            let stops = shifted(&ranged.stops, (ranged.from / period).rem_euclid(1.0));
            (self.intern(&stops)?, period)
        } else {
            match self.stops(&g.stops, g.interpolation, current, rx, true)? {
                Some(stops) => stops,
                None => return Ok(None),
            }
        };
        let center = Point::new(f64::from(x + cx), f64::from(y + cy));
        let paint = Paint::RadialGradient {
            center,
            radius: f64::from(rx * reach),
            focal: None,
            stops,
            extend: extend(g.repeating),
        };
        let shape = if (ry - rx).abs() <= f32::EPSILON * rx {
            Affine::IDENTITY
        } else {
            let c = Vec2::new(center.x, center.y);
            Affine::translate(-c)
                .then(Affine::scale_non_uniform(1.0, f64::from(ry / rx)))
                .then(Affine::translate(c))
        };
        Ok(Some((paint, shape)))
    }

    /// A gradient's stops along a ray `length` px long (CSS Images 3
    /// §3.5.3). With `stretch`, stops past the ray's end stretch it: the
    /// second value is how far (at least 1), and positions are fractions of
    /// that reach; without, they are clamped to the end.
    fn stops(
        &mut self,
        list: &[GradientStop],
        interpolation: Interpolation,
        current: &Color,
        length: f32,
        stretch: bool,
    ) -> Result<Option<(otf_2d_engine_scene::StopsRef, f32)>, Error> {
        let n = list.len();
        if n == 0 {
            return Ok(None);
        }
        let pos = positions(list, length);
        let reach = if stretch {
            pos.last().copied().unwrap_or(1.0).max(1.0)
        } else {
            1.0
        };
        let colors: Vec<EngineColor> = list
            .iter()
            .map(|s| ink(&s.color, current).unwrap_or(EngineColor::TRANSPARENT))
            .collect();
        let stops: Vec<ColorStop> = blended(&pos, &colors, interpolation, reach)
            .into_iter()
            .map(|(at, color)| ColorStop::new(at.clamp(0.0, 1.0), color))
            .collect();
        let stops = self.sb.intern_stops(&stops).map_err(encode)?;
        Ok(Some((stops, reach)))
    }

    /// A gradient's stops over the stretch of its ray they take, as
    /// fractions of the ray: where the stretch starts and ends. `None` when
    /// they lie on one point.
    fn ranged(
        &mut self,
        list: &[GradientStop],
        interpolation: Interpolation,
        current: &Color,
        length: f32,
        repeating: bool,
    ) -> Result<Option<Ranged>, Error> {
        let pos = positions(list, length);
        let (Some(first), Some(last)) = (pos.first().copied(), pos.last().copied()) else {
            return Ok(None);
        };
        // Past the ends the last colours go on, so a wider stretch is the
        // same gradient unless it repeats.
        let (from, to) = if repeating {
            (first, last)
        } else {
            (first.min(0.0), last.max(1.0))
        };
        if to - from <= 1e-5 {
            return Ok(None);
        }
        let colors: Vec<EngineColor> = list
            .iter()
            .map(|s| ink(&s.color, current).unwrap_or(EngineColor::TRANSPARENT))
            .collect();
        let stops = blended(&pos, &colors, interpolation, 1.0)
            .into_iter()
            .map(|(at, color)| (((at - from) / (to - from)).clamp(0.0, 1.0), color))
            .collect();
        Ok(Some(Ranged { stops, from, to }))
    }

    /// Records stops as the scene takes them.
    fn intern(
        &mut self,
        stops: &[(f32, EngineColor)],
    ) -> Result<otf_2d_engine_scene::StopsRef, Error> {
        let stops: Vec<ColorStop> = stops
            .iter()
            .map(|(at, color)| ColorStop::new(*at, *color))
            .collect();
        self.sb.intern_stops(&stops).map_err(encode)
    }

    /// A `conic-gradient()` over the box at (`x`, `y`), `w` × `h` (CSS
    /// Images 4 §3.3).
    fn conic(
        &mut self,
        g: &ConicGradient,
        current: &Color,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Result<Option<Paint>, Error> {
        // Positions are percentages, so any length will do for the ray.
        let ranged = self.ranged(&g.stops, g.interpolation, current, 1.0, g.repeating)?;
        let Some(ranged) = ranged else {
            return Ok(last_color(&g.stops, current));
        };
        let (cx, cy) = centered(g.center.clone(), w, h);
        Ok(Some(Paint::ConicGradient {
            center: Point::new(f64::from(x + cx), f64::from(y + cy)),
            start_angle: f64::from(g.from).to_radians(),
            turns: (f64::from(ranged.from), f64::from(ranged.to)),
            stops: self.intern(&ranged.stops)?,
            extend: extend(g.repeating),
        }))
    }

    /// A `linear-gradient()` over the box at (`x`, `y`), `w` × `h` (CSS
    /// Images 3 §3.1).
    fn gradient(
        &mut self,
        g: &LinearGradient,
        current: &Color,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Result<Option<Paint>, Error> {
        let angle = match g.direction {
            GradientDirection::Angle(deg) => deg,
            GradientDirection::To { x: dx, y: dy } => match (dx, dy) {
                (0, -1) => 0.0,
                (1, 0) => 90.0,
                (0, 1) => 180.0,
                (-1, 0) => 270.0,
                // Corners: the angle at which the 50 % line passes through
                // the two neighbouring corners (CSS Images 3 §3.1.1).
                (sx, sy) => {
                    let a = h.atan2(w).to_degrees();
                    match (sx > 0, sy > 0) {
                        (true, false) => a,
                        (true, true) => 180.0 - a,
                        (false, true) => 180.0 + a,
                        (false, false) => 360.0 - a,
                    }
                }
            },
        };
        let rad = angle.to_radians();
        let (s, c) = rad.sin_cos();
        let length = (w * s).abs() + (h * c).abs();
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let start = Point::new(
            f64::from(cx - s * length / 2.0),
            f64::from(cy + c * length / 2.0),
        );
        let end = Point::new(
            f64::from(cx + s * length / 2.0),
            f64::from(cy - c * length / 2.0),
        );

        // Stop positions (CSS Images 3 §3.5.3). Those past the line's ends
        // move the ends out, and a repeating gradient's are its first and
        // last stop.
        let pos = positions(&g.stops, length);
        if g.repeating || pos.iter().any(|p| !(0.0..=1.0).contains(p)) {
            let ranged = self.ranged(&g.stops, g.interpolation, current, length, g.repeating)?;
            let Some(ranged) = ranged else {
                return Ok(last_color(&g.stops, current));
            };
            let along = |t: f32| {
                let t = f64::from(t);
                Point::new(
                    start.x + (end.x - start.x) * t,
                    start.y + (end.y - start.y) * t,
                )
            };
            return Ok(Some(Paint::LinearGradient {
                start: along(ranged.from),
                end: along(ranged.to),
                stops: self.intern(&ranged.stops)?,
                extend: extend(g.repeating),
            }));
        }
        let Some((stops, _)) = self.stops(&g.stops, g.interpolation, current, length, false)?
        else {
            return Ok(None);
        };
        Ok(Some(Paint::LinearGradient {
            start,
            end,
            stops,
            extend: Extend::Pad,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn borders(
        &mut self,
        style: &ComputedStyle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        b: &Sides,
        outer: Affine,
    ) -> Result<(), Error> {
        if b.top + b.right + b.bottom + b.left <= 0.0 || w <= 0.0 || h <= 0.0 {
            return Ok(());
        }
        let sides = [
            (b.top, &style.border_top_color, style.border_top_style),
            (b.right, &style.border_right_color, style.border_right_style),
            (
                b.bottom,
                &style.border_bottom_color,
                style.border_bottom_style,
            ),
            (b.left, &style.border_left_color, style.border_left_style),
        ];
        let colors: Vec<Option<EngineColor>> =
            sides.iter().map(|(_, c, _)| ink(c, &style.color)).collect();
        let first = colors.first().copied().flatten();
        let same_color = colors.iter().all(|c| *c == first);
        let first_style = style.border_top_style;
        let same_style = sides
            .iter()
            .all(|(width, _, s)| *width <= 0.0 || *s == first_style);
        let uniform = (b.top - b.right).abs() < 0.01
            && (b.top - b.bottom).abs() < 0.01
            && (b.top - b.left).abs() < 0.01;

        // Dashed and dotted borders of one width and colour: a stroke along
        // the middle of the border.
        if uniform
            && same_color
            && same_style
            && matches!(first_style, BorderStyle::Dashed | BorderStyle::Dotted)
        {
            let Some(color) = first else { return Ok(()) };
            let width = b.top;
            if r == [0.0; 4] {
                return self.straight_dashes(first_style, color, width, [x, y, w, h], outer);
            }
            let half = width / 2.0;
            let path = rounded(
                x + half,
                y + half,
                (w - width).max(0.0),
                (h - width).max(0.0),
                r.map(|v| (v - half).max(0.0)),
            );
            // As long as the line is, with its corners' quarter circles.
            let corners: f32 = r.iter().map(|v| (v - half).max(0.0)).sum();
            let length = 2.0 * (w + h - 2.0 * width) - corners * (2.0 - FRAC_PI_2);
            let stroke = dashes(first_style, width, length, true);
            return self
                .sb
                .stroke(&stroke, outer, &solid(color), &path)
                .map_err(encode);
        }

        // Solid (and mixed) borders: the ring between the border box and
        // the padding box, the inner edge wound the other way. A `double`
        // side 3 px or wider (thinner ones draw solid, as in Chrome) is
        // its outer and inner thirds: two rings, which meet in the middle
        // of every other side.
        let inset = |d: &Sides| {
            rounded(
                x + d.left,
                y + d.top,
                (w - d.left - d.right).max(0.0),
                (h - d.top - d.bottom).max(0.0),
                inset_radii(r, d),
            )
        };
        let double = |width: f32, style: BorderStyle| style == BorderStyle::Double && width >= 3.0;
        let part = |width: f32, s: BorderStyle, fraction: f32| {
            width * if double(width, s) { fraction } else { 0.5 }
        };
        let split = |fraction: f32| Sides {
            top: part(b.top, style.border_top_style, fraction),
            right: part(b.right, style.border_right_style, fraction),
            bottom: part(b.bottom, style.border_bottom_style, fraction),
            left: part(b.left, style.border_left_style, fraction),
        };
        let any_double = sides.iter().any(|(width, _, s)| double(*width, *s));
        // The ring's contours from the outside in: one band, or two for a
        // double border (where a side is single its middle contours
        // coincide and the band is whole).
        let contours = if any_double {
            vec![
                rounded(x, y, w, h, r),
                inset(&split(1.0 / 3.0)),
                inset(&split(2.0 / 3.0)),
                inset(b),
            ]
        } else {
            vec![rounded(x, y, w, h, r), inset(b)]
        };
        let ring = ring(&contours);
        let broken = |i: usize| {
            let side = sides.get(i);
            side.is_some_and(|(width, _, s)| {
                *width > 0.0 && matches!(s, BorderStyle::Dashed | BorderStyle::Dotted)
            })
        };
        let any_broken = (0..4).any(broken);
        if same_color && !any_broken {
            let Some(color) = first else { return Ok(()) };
            return self
                .sb
                .fill(FillRule::NonZero, outer, &solid(color), &ring)
                .map_err(encode);
        }
        // Each side's colour in its trapezoid, cut by the ring.
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&ring))
            .map_err(encode)?;
        let (x0, y0, x1, y1) = (x, y, x + w, y + h);
        let (ix0, iy0, ix1, iy1) = (x + b.left, y + b.top, x + w - b.right, y + h - b.bottom);
        let quads = [
            [(x0, y0), (x1, y0), (ix1, iy0), (ix0, iy0)],
            [(x1, y0), (x1, y1), (ix1, iy1), (ix1, iy0)],
            [(x1, y1), (x0, y1), (ix0, iy1), (ix1, iy1)],
            [(x0, y1), (x0, y0), (ix0, iy0), (ix0, iy1)],
        ];
        for (i, ((quad, color), (width, _, _))) in quads.iter().zip(&colors).zip(&sides).enumerate()
        {
            let Some(color) = color else { continue };
            if *width <= 0.0 || color.a <= 0.0 {
                continue;
            }
            let mut p = PathBuilder::new();
            for (k, (qx, qy)) in quad.iter().enumerate() {
                let pt = Point::new(f64::from(*qx), f64::from(*qy));
                if k == 0 {
                    p.move_to(pt);
                } else {
                    p.line_to(pt);
                }
            }
            p.close();
            if broken(i) {
                let style = sides.get(i).map_or(BorderStyle::Solid, |s| s.2);
                self.sb
                    .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&p.build()))
                    .map_err(encode)?;
                self.broken_side(i, style, *color, *width, [x, y, w, h], r, outer)?;
                self.sb.pop_layer().map_err(encode)?;
                continue;
            }
            self.sb
                .fill(
                    FillRule::NonZero,
                    Affine::IDENTITY.then(outer),
                    &solid(*color),
                    &p.build(),
                )
                .map_err(encode)?;
        }
        self.sb.pop_layer().map_err(encode)
    }

    /// A dashed or dotted border of one width and colour round a box with
    /// square corners: each corner is a dot, or the end of two dashes. What
    /// the upright sides share with the level ones is drawn once.
    fn straight_dashes(
        &mut self,
        style: BorderStyle,
        color: EngineColor,
        width: f32,
        [x, y, w, h]: [f32; 4],
        outer: Affine,
    ) -> Result<(), Error> {
        let half = width / 2.0;
        let dotted = style == BorderStyle::Dotted;
        let end = if dotted { half } else { 0.0 };
        let mut level = PathBuilder::new();
        line(&mut level, (x + end, y + half), (x + w - end, y + half));
        line(
            &mut level,
            (x + end, y + h - half),
            (x + w - end, y + h - half),
        );
        let stroke = dashes(style, width, w - 2.0 * end, false);
        self.sb
            .stroke(&stroke, outer, &solid(color), &level.build())
            .map_err(encode)?;
        let mut stroke = dashes(style, width, h - 2.0 * end, false);
        // Past the corner: a dot and the space after it, or a dash's start.
        let past = if dotted {
            stroke.dash.as_ref().map_or(h, |d| d.pattern.iter().sum())
        } else {
            if let Some(dash) = &stroke.dash {
                stroke.dash = Some(Dash::new(&dash.pattern, width));
            }
            width
        };
        let (top, bottom) = (y + end + past, y + h - end - past);
        // With dots, one alone in the middle is a line of no length.
        if top > bottom + 0.01 || (!dotted && top >= bottom) {
            return Ok(());
        }
        let mut upright = PathBuilder::new();
        for x in [x + half, x + w - half] {
            line(&mut upright, (x, top), (x, bottom.max(top)));
        }
        self.sb
            .stroke(&stroke, outer, &solid(color), &upright.build())
            .map_err(encode)
    }

    /// One dashed or dotted side (`i`: top, right, bottom, left) of a border
    /// whose sides are not all alike, in the clip of its part of the border.
    #[allow(clippy::too_many_arguments)]
    fn broken_side(
        &mut self,
        i: usize,
        style: BorderStyle,
        color: EngineColor,
        width: f32,
        [x, y, w, h]: [f32; 4],
        r: [f32; 4],
        outer: Affine,
    ) -> Result<(), Error> {
        let half = width / 2.0;
        let level = i.is_multiple_of(2);
        let length = if level { w } else { h };
        let end = if style == BorderStyle::Dotted {
            half
        } else {
            0.0
        };
        let (path, length, closed) = if r == [0.0; 4] {
            let mut p = PathBuilder::new();
            let (x1, y1) = (x + w, y + h);
            match i {
                0 => line(&mut p, (x + end, y + half), (x1 - end, y + half)),
                1 => line(&mut p, (x1 - half, y + end), (x1 - half, y1 - end)),
                2 => line(&mut p, (x + end, y1 - half), (x1 - end, y1 - half)),
                _ => line(&mut p, (x + half, y + end), (x + half, y1 - end)),
            }
            (p.build(), length - 2.0 * end, false)
        } else {
            let inner = r.map(|v| (v - half).max(0.0));
            let path = rounded(
                x + half,
                y + half,
                (w - width).max(0.0),
                (h - width).max(0.0),
                inner,
            );
            let corners: f32 = inner.iter().sum();
            let round = 2.0 * (w + h - 2.0 * width) - corners * (2.0 - FRAC_PI_2);
            (path, round, true)
        };
        self.sb
            .stroke(
                &dashes(style, width, length, closed),
                outer,
                &solid(color),
                &path,
            )
            .map_err(encode)
    }

    /// An inline `svg`: its `viewBox` scaled into the content box, centred
    /// (`xMidYMid meet`), clipped to it (`svg { overflow: hidden }`), each
    /// shape filled and then stroked (SVG 2 §13.1) with the paint it has or
    /// inherits: from the shape, its groups, then the `svg`'s CSS.
    fn vector(
        &mut self,
        vector: &Vector,
        clip: Rect,
        x: f32,
        y: f32,
        style: &ComputedStyle,
        outer: Affine,
    ) -> Result<(), Error> {
        if clip.width <= 0.0 || clip.height <= 0.0 {
            return Ok(());
        }
        let (cx, cy) = (f64::from(x + clip.x), f64::from(y + clip.y));
        let (cw, ch) = (f64::from(clip.width), f64::from(clip.height));
        let user = match vector.view_box {
            Some(vb) => {
                let s = (cw / vb.width).min(ch / vb.height);
                Affine::translate(Vec2::new(-vb.x, -vb.y))
                    .then(Affine::scale(s))
                    .then(Affine::translate(Vec2::new(
                        cx + (cw - vb.width * s) / 2.0,
                        cy + (ch - vb.height * s) / 2.0,
                    )))
            }
            None => Affine::translate(Vec2::new(cx, cy)),
        }
        .then(outer);
        let area = rounded(x + clip.x, y + clip.y, clip.width, clip.height, [0.0; 4]);
        self.sb
            .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&area))
            .map_err(encode)?;
        let base = SvgPaint {
            fill: style.fill.clone(),
            stroke: style.stroke.clone(),
            width: px(&style.stroke_width, 1.0),
            cap: vector.paint.stroke_linecap.unwrap_or(LineCap::Butt),
            join: vector.paint.stroke_linejoin.unwrap_or(LineJoin::Miter),
        };
        let mut stack: Vec<(&Shape, SvgPaint)> = vector
            .children
            .iter()
            .rev()
            .map(|s| (s, base.clone()))
            .collect();
        while let Some((shape, inherited)) = stack.pop() {
            let paint = inherited.with(&shape.paint)?;
            if let ShapeKind::Group { children } = &shape.kind {
                stack.extend(children.iter().rev().map(|s| (s, paint.clone())));
                continue;
            }
            let (path, fillable) = shape_path(&shape.kind)?;
            if fillable
                && let Some(color) = ink(&paint.fill, &style.color)
                && color.a > 0.0
            {
                self.sb
                    .fill(FillRule::NonZero, user, &solid(color), &path)
                    .map_err(encode)?;
            }
            if let Some(color) = ink(&paint.stroke, &style.color)
                && color.a > 0.0
                && paint.width > 0.0
            {
                let mut stroke = StrokeStyle::new(paint.width);
                let cap = match paint.cap {
                    LineCap::Butt => Cap::Butt,
                    LineCap::Round => Cap::Round,
                    LineCap::Square => Cap::Square,
                };
                stroke.start_cap = cap;
                stroke.end_cap = cap;
                stroke.join = match paint.join {
                    LineJoin::Miter => Join::Miter { limit: 4.0 },
                    LineJoin::Round => Join::Round,
                    LineJoin::Bevel => Join::Bevel,
                };
                self.sb
                    .stroke(&stroke, user, &solid(color), &path)
                    .map_err(encode)?;
            }
        }
        self.sb.pop_layer().map_err(encode)
    }

    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        node: usize,
        dest: Rect,
        clip: Rect,
        x: f32,
        y: f32,
        r: [f32; 4],
        outer: Affine,
    ) -> Result<(), Error> {
        if dest.width <= 0.0 || dest.height <= 0.0 || clip.width <= 0.0 || clip.height <= 0.0 {
            return Ok(());
        }
        // Decoded elsewhere, by the same number.
        let index = match self.reg.image_refs.get(&node) {
            Some(i) => *i,
            None => {
                let i = u32::try_from(self.reg.images.len())
                    .map_err(|_| Error::invalid("too many images"))?;
                self.reg.images.push(node);
                self.reg.image_refs.insert(node, i);
                i
            }
        };
        // The image's pixels map onto `dest`; the scene draws an image
        // pixel-for-unit, so the transform scales its intrinsic size.
        let (iw, ih) = self.intrinsic(node);
        let place = Affine::scale_non_uniform(
            f64::from(dest.width / iw.max(f32::EPSILON)),
            f64::from(dest.height / ih.max(f32::EPSILON)),
        )
        .then(Affine::translate(Vec2::new(
            f64::from(x + dest.x),
            f64::from(y + dest.y),
        )))
        .then(outer);
        let overflows = dest.x < clip.x - 0.01
            || dest.y < clip.y - 0.01
            || dest.x + dest.width > clip.x + clip.width + 0.01
            || dest.y + dest.height > clip.y + clip.height + 0.01;
        let round = r.iter().any(|v| *v > 0.0);
        if overflows || round {
            let path = rounded(x + clip.x, y + clip.y, clip.width, clip.height, r);
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, outer, Some(&path))
                .map_err(encode)?;
        }
        self.sb
            .draw_image(ImageRef::new(index), place, Sampling::Bilinear, 1.0)
            .map_err(encode)?;
        if overflows || round {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    /// An image's size in pixels.
    fn intrinsic(&self, node: usize) -> (f32, f32) {
        self.sizes.sizes.get(&node).copied().unwrap_or((1.0, 1.0))
    }

    fn font(&mut self, face: &Face) -> Result<FontRef, Error> {
        let i = match self.reg.font_refs.get(&face.id) {
            Some(i) => *i,
            None => {
                let i = u32::try_from(self.reg.fonts.len())
                    .map_err(|_| Error::invalid("too many fonts"))?;
                self.reg.fonts.push(face.clone());
                self.reg.font_refs.insert(face.id, i);
                i
            }
        };
        // Each scene records which face each handle stands for; renderers
        // refuse a font that does not match it.
        if self.declared.insert(i) {
            let identity = FontIdentity::new(face.font.fingerprint(), face.font.index());
            self.sb
                .add_font(FontRef::new(i), identity)
                .map_err(encode)?;
        }
        Ok(FontRef::new(i))
    }

    /// The text of a paragraph in `group`, whose lines start at (`ox`, `oy`).
    fn runs(
        &mut self,
        text: &Text,
        group: Option<usize>,
        ox: f32,
        oy: f32,
        outer: Affine,
    ) -> Result<(), Error> {
        // Only the lines on this page.
        let lines = text
            .layout
            .lines
            .get(text.lines.clone())
            .unwrap_or_default();
        // The element of the last run, still open.
        let mut element = None;
        let mut tagged = false;
        for (number, line) in (text.lines.start..).zip(lines) {
            let mut runs: Vec<&PositionedRun> = line.runs.iter().collect();
            if self.tags.is_some() {
                // Read as written, not from left to right.
                runs.sort_by_key(|r| (r.ellipsis, r.range.start));
            }
            for run in runs {
                if let Some(Stencil {
                    of: Some((spans, on)),
                }) = &self.stencil
                    && !(*on == number && run.span.is_some_and(|i| spans.contains(&i)))
                {
                    continue;
                }
                let span = match run.span {
                    Some(i) => text.spans.get(i),
                    None => Some(&text.base),
                };
                let Some(span) = span.filter(|s| s.group == group) else {
                    continue;
                };
                // Relative offsets of the inline boxes around it.
                let place = Affine::translate(Vec2::new(
                    f64::from(ox + span.offset.0),
                    f64::from(oy + span.offset.1),
                ))
                .then(outer);
                let Some(stack) = &span.stack else { continue };
                let Some(face) = stack.faces.get(run.font) else {
                    continue;
                };
                let style = self.style(span.style).clone();
                let color = match &self.stencil {
                    Some(_) => Some(EngineColor::BLACK),
                    None => ink(&style.text_fill_color, &style.color),
                };
                let Some(color) = color else {
                    continue;
                };
                if run.glyphs.is_empty() {
                    continue;
                }
                bitmaps(face, &run.glyphs, span.size, &text.text)?;
                let font = self.font(face)?;
                let glyphs: Vec<Glyph> = run
                    .glyphs
                    .iter()
                    .map(|g| Glyph {
                        id: g.id.0,
                        x: g.x,
                        y: g.y,
                    })
                    .collect();
                let coords = variation_coords(face);
                let variations = if coords.is_empty() {
                    GlyphOptions::default().variations
                } else {
                    self.sb.intern_variations(&coords).map_err(encode)?
                };
                let options = GlyphOptions {
                    synthetic_bold: if face.synthetic_bold { 0.02 } else { 0.0 },
                    synthetic_skew: if face.synthetic_italic { 0.2 } else { 0.0 },
                    variations,
                    ..GlyphOptions::default()
                };
                // An ellipsis goes with the text it follows.
                let own = match run.span {
                    Some(_) => self.element(Part::Text(span.text)),
                    None => element,
                };
                if own != element {
                    self.close(tagged)?;
                    tagged = self.open(own)?;
                    element = own;
                }
                let clusters: Vec<u32> = if run.ellipsis || !self.tags.is_some() {
                    Vec::new()
                } else {
                    let start = u32::try_from(run.range.start).unwrap_or(0);
                    let clusters = run.glyphs.iter();
                    clusters.map(|g| g.cluster.saturating_sub(start)).collect()
                };
                let source = self.tags.is_some().then(|| SourceText {
                    text: if run.ellipsis {
                        "\u{2026}"
                    } else {
                        text.text.get(run.range.clone()).unwrap_or_default()
                    },
                    clusters: &clusters,
                });
                // The glyphs are in their places; the spacing says why.
                let letter_spacing = Some(px(&style.letter_spacing, span.size));
                let (black, filled) = (solid(EngineColor::BLACK), solid(color));
                let draws = |paint| TextRun {
                    transform: place,
                    options,
                    text: source,
                    letter_spacing,
                    ..TextRun::new(font, span.size, paint, &glyphs)
                };
                let shadows = match &self.stencil {
                    Some(_) => Vec::new(),
                    None => text_shadows(&style),
                };
                // The layer casts its shadows at its content's opacity;
                // CSS casts text's as if it were opaque. Text that is not
                // casts from an opaque copy off the page.
                let copied = !shadows.is_empty() && color.a < 1.0;
                if copied {
                    let away = Vec2::new(-f64::from(FAR), 0.0);
                    let moved: Vec<DropShadow> = shadows
                        .iter()
                        .map(|s| DropShadow {
                            offset: s.offset - away,
                            ..*s
                        })
                        .collect();
                    let artifact = self.open_artifact()?;
                    self.sb
                        .push_layer_with_shadows(&LayerOptions::default(), &moved, place, None)
                        .map_err(encode)?;
                    self.sb
                        .draw_text_run(&TextRun {
                            transform: Affine::translate(away).then(place),
                            ..draws(&black)
                        })
                        .map_err(encode)?;
                    self.sb.pop_layer().map_err(encode)?;
                    self.close(artifact)?;
                }
                let casts = !shadows.is_empty() && !copied;
                if casts {
                    self.sb
                        .push_layer_with_shadows(&LayerOptions::default(), &shadows, place, None)
                        .map_err(encode)?;
                }
                if color.a > 0.0 {
                    self.sb.draw_text_run(&draws(&filled)).map_err(encode)?;
                }
                // Decorations: the span's and its boxes', each in its own
                // box's colour.
                let decorations = if run.span.is_some() {
                    span.decorations.as_slice()
                } else {
                    &[]
                };
                let start = run.glyphs.first().map_or(0.0, |g| g.x);
                let end = run.glyphs.last().map_or(0.0, |g| g.x + g.advance);
                let baseline = run.baseline;
                for d in decorations {
                    // The decorating box's colour, style and thickness.
                    let owner = self.style(d.style).clone();
                    let dcolor = match &self.stencil {
                        Some(_) => Some(EngineColor::BLACK),
                        None => ink(&owner.text_decoration_color, &owner.color),
                    };
                    let Some(dcolor) = dcolor else {
                        continue;
                    };
                    let metric = if d.underline {
                        run.underline
                    } else {
                        run.strikeout
                    };
                    let (offset, font_thickness) = match metric {
                        Some(m) => (m.offset, m.thickness.max(1.0)),
                        None if d.underline => (-0.1 * span.size, (span.size / 16.0).max(1.0)),
                        None => (0.3 * span.size, (span.size / 16.0).max(1.0)),
                    };
                    let thickness = match owner.text_decoration_thickness {
                        DecorationThickness::Auto | DecorationThickness::FromFont => font_thickness,
                        DecorationThickness::Length(l) => px(&l, px(&owner.font_size, 16.0)),
                    };
                    if thickness <= 0.0 || dcolor.a <= 0.0 {
                        continue;
                    }
                    let line = DecorationLine {
                        x0: start,
                        x1: end,
                        top: baseline - offset,
                        thickness,
                        style: owner.text_decoration_style,
                    };
                    let artifact = self.open_artifact()?;
                    self.decoration(&line, dcolor, place)?;
                    self.close(artifact)?;
                }
                if casts {
                    self.sb.pop_layer().map_err(encode)?;
                }
            }
        }
        self.close(tagged)
    }

    /// One text decoration line in its style: a filled bar (two for
    /// `double`, the second a thickness below), dots, dashes or a wave.
    fn decoration(
        &mut self,
        line: &DecorationLine,
        color: EngineColor,
        place: Affine,
    ) -> Result<(), Error> {
        let DecorationLine {
            x0,
            x1,
            top,
            thickness: t,
            style,
        } = *line;
        let width = (x1 - x0).max(0.0);
        let mid = f64::from(top + t / 2.0);
        let bar = |top: f32| rounded(x0, top, width, t, [0.0; 4]);
        let along = |dash: Option<Dash>, round: bool| {
            let mut stroke = StrokeStyle::new(t);
            if round {
                stroke.start_cap = Cap::Round;
                stroke.end_cap = Cap::Round;
            }
            stroke.dash = dash;
            stroke
        };
        let straight = || {
            let mut p = PathBuilder::new();
            p.move_to(Point::new(f64::from(x0), mid));
            p.line_to(Point::new(f64::from(x1), mid));
            p.build()
        };
        match style {
            DecorationStyle::Solid => self
                .sb
                .fill(FillRule::NonZero, place, &solid(color), &bar(top))
                .map_err(encode),
            DecorationStyle::Double => {
                for top in [top, top + 2.0 * t] {
                    self.sb
                        .fill(FillRule::NonZero, place, &solid(color), &bar(top))
                        .map_err(encode)?;
                }
                Ok(())
            }
            DecorationStyle::Dotted => self
                .sb
                .stroke(
                    &along(Some(Dash::new(&[0.0, t * 2.0], 0.0)), true),
                    place,
                    &solid(color),
                    &straight(),
                )
                .map_err(encode),
            DecorationStyle::Dashed => self
                .sb
                .stroke(
                    &along(Some(Dash::new(&[t * 3.0, t * 3.0], 0.0)), false),
                    place,
                    &solid(color),
                    &straight(),
                )
                .map_err(encode),
            DecorationStyle::Wavy => {
                // Half-waves about 3 thicknesses long, a whole number of them
                // so the wave ends with the text, swinging 1.5 thicknesses
                // either side of the line.
                let span = f64::from(width);
                let count = (span / f64::from((3.0 * t).max(1.0))).ceil().max(1.0);
                let half = span / count;
                let amp = f64::from(1.5 * t);
                let mut p = PathBuilder::new();
                let mut x = f64::from(x0);
                p.move_to(Point::new(x, mid));
                let mut up = true;
                for _ in 0..count as usize {
                    let next = x + half;
                    let peak = if up { mid - amp * 2.0 } else { mid + amp * 2.0 };
                    p.quad_to(Point::new(x + half / 2.0, peak), Point::new(next, mid));
                    x = next;
                    up = !up;
                }
                self.sb
                    .stroke(&along(None, false), place, &solid(color), &p.build())
                    .map_err(encode)
            }
        }
    }

    /// An inline box's background and border on each piece of it. Sliced
    /// (`box-decoration-break: slice`), a piece has the left border and
    /// corners only where it holds the box's left edge, the right where it
    /// holds the right one, and its part of a background image laid over
    /// all the pieces end to end; cloned, each piece is a box of its own.
    fn pieces(
        &mut self,
        b: &InlineBox,
        ox: f32,
        oy: f32,
        text: &Text,
        outer: Affine,
    ) -> Result<(), Error> {
        let lines = &text.lines;
        let style = self.style(b.style);
        let sliced = style.box_decoration_break == BoxDecorationBreak::Slice;
        let whole: f32 = b.pieces.iter().map(|p| p.width).sum();
        let rtl = b.rtl;
        let mut before = 0.0;
        for piece in &b.pieces {
            // Where the image's box starts, seen from this piece.
            let (image_x, image_w) = match (sliced, rtl) {
                (false, _) => (0.0, piece.width),
                (true, false) => (-before, whole),
                (true, true) => (before + piece.width - whole, whole),
            };
            before += piece.width;
            if !lines.contains(&piece.line) {
                continue;
            }
            let RoundRect { x, y, w, h, r } = piece_shape(style, b, piece);
            let (x, y) = (ox + x, oy + y);
            let cut = [!piece.left, false, !piece.right, false];
            self.shadows(style, false, x, y, w, h, r, cut, outer)?;
            let area = rounded(x, y, w, h, r);
            let ground = Ground {
                bounds: Rect::new(x + image_x, y, image_w, h),
                r: [0.0; 4],
                border: Sides::default(),
                padding: Sides::default(),
                area: &area,
                inside: Inside::Inline(text, b, piece.line, (ox, oy)),
            };
            self.background_fill(style, &ground, outer)?;
            let sides = Sides {
                left: if piece.left { b.border.left } else { 0.0 },
                right: if piece.right { b.border.right } else { 0.0 },
                ..b.border
            };
            self.inset_shadows(style, x, y, w, h, r, &sides, outer)?;
            self.borders(style, x, y, w, h, r, &sides, outer)?;
        }
        Ok(())
    }
}

impl Visitor for Painter<'_, '_> {
    fn enter(&mut self, frag: &Fragment) -> Result<(), Error> {
        self.cancel.check()?;
        self.repeated += usize::from(frag.repeated);
        Ok(())
    }

    fn leave(&mut self, frag: &Fragment) {
        self.repeated -= usize::from(frag.repeated);
    }

    fn enter_repeated(&mut self) {
        self.repeated += 1;
    }

    fn leave_repeated(&mut self) {
        self.repeated -= 1;
    }

    fn wants(&self, style: &ComputedStyle) -> bool {
        style.opacity > 0.0
    }

    fn open_context(&mut self, at: &Place<'_>, blended: bool, blends: bool) -> Result<(), Error> {
        let style = self.style(at.frag.style);
        let blend = if blended {
            blend_mode(style.mix_blend_mode)
        } else {
            BlendMode::SrcOver
        };
        let masks = self.masks(style, &MaskArea::of(at));
        let layered = style.opacity < 1.0 || blend != BlendMode::SrcOver || blends;
        if layered || !masks.is_empty() {
            let options = LayerOptions {
                blend,
                alpha: style.opacity,
                isolated: blends,
                ..LayerOptions::default()
            };
            self.sb
                .push_layer_with(&options, Affine::IDENTITY, None)
                .map_err(encode)?;
        }
        for _ in masks.iter().skip(1) {
            self.sb
                .push_layer(BlendMode::SrcOver, 1.0, Affine::IDENTITY, None)
                .map_err(encode)?;
        }
        let filters = self.push_filters(style, at.space)?;
        self.contexts.push(Context {
            masks,
            filters,
            layered,
        });
        Ok(())
    }

    fn close_context(&mut self, at: &Place<'_>) -> Result<(), Error> {
        let Some(context) = self.contexts.pop() else {
            return Ok(());
        };
        for _ in 0..context.filters {
            self.sb.pop_layer().map_err(encode)?;
        }
        let area = MaskArea::of(at);
        for mask in context.masks.iter().rev() {
            self.mask(mask, self.style(at.frag.style), &area, at.space)?;
            self.sb.pop_layer().map_err(encode)?;
        }
        if context.layered && context.masks.is_empty() {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    fn open_group(&mut self, style: usize, space: Affine, blended: bool) -> Result<(), Error> {
        let style = self.style(style);
        let options = LayerOptions {
            blend: if blended {
                blend_mode(style.mix_blend_mode)
            } else {
                BlendMode::SrcOver
            },
            alpha: style.opacity,
            isolated: true,
            ..LayerOptions::default()
        };
        self.sb
            .push_layer_with(&options, Affine::IDENTITY, None)
            .map_err(encode)?;
        let filters = self.push_filters(style, space)?;
        self.groups.push(filters + 1);
        Ok(())
    }

    fn close_group(&mut self) -> Result<(), Error> {
        for _ in 0..self.groups.pop().unwrap_or(0) {
            self.sb.pop_layer().map_err(encode)?;
        }
        Ok(())
    }

    fn push_clip(&mut self, clip: &RoundRect, space: Affine, blend: CssBlend) -> Result<(), Error> {
        self.sb
            .push_layer(blend_mode(blend), 1.0, space, Some(&clip.path()))
            .map_err(encode)
    }

    fn pop_clip(&mut self) -> Result<(), Error> {
        self.sb.pop_layer().map_err(encode)
    }

    fn own_box(&mut self, at: &Place<'_>) -> Result<(), Error> {
        if self.stencil.is_some() {
            return Ok(());
        }
        let style = self.style(at.frag.style);
        let RoundRect { x, y, w, h, r } = at.shape;
        self.background(style, x, y, w, h, r, at, at.space)?;
        // The table draws the lines a collapsing cell has half of.
        if collapsing(style) {
            return Ok(());
        }
        self.borders(style, x, y, w, h, r, &at.border, at.space)
    }

    fn replaced(&mut self, at: &Place<'_>) -> Result<(), Error> {
        if self.stencil.is_some() {
            return Ok(());
        }
        let frag = at.frag;
        match &frag.content {
            Content::Vector { vector, clip } => {
                let tag = self.element(Part::Figure(frag.node.unwrap_or(usize::MAX)));
                let tagged = self.open(tag)?;
                let style = self.style(frag.style);
                self.vector(vector, *clip, at.x, at.y, style, at.space)?;
                self.close(tagged)
            }
            Content::Image { node, dest, clip } => {
                let tag = self.element(Part::Figure(*node));
                let tagged = self.open(tag)?;
                let r = inset_radii(at.shape.r, &add(&frag.border, &frag.padding));
                self.image(*node, *dest, *clip, at.x, at.y, r, at.space)?;
                self.close(tagged)
            }
            _ => Ok(()),
        }
    }

    fn open_marker(&mut self, item: &Fragment, marker: &Fragment) -> Result<(), Error> {
        let around = std::mem::replace(&mut self.marker, item.node);
        // A symbol is a box's background; numbers tag themselves.
        let symbol = !matches!(marker.content, Content::Text(_));
        let tag = self.element(Part::Marker).filter(|_| symbol);
        let tagged = self.open(tag)?;
        self.markers.push((around, tagged));
        Ok(())
    }

    fn close_marker(&mut self) -> Result<(), Error> {
        let (around, tagged) = self.markers.pop().unwrap_or_default();
        self.close(tagged)?;
        self.marker = around;
        Ok(())
    }

    /// A collapsing table's lines, over its cells: solid, or two lines a
    /// third as wide each for double (from 3 px, as in Chrome).
    fn table_borders(
        &mut self,
        borders: &[TableBorder],
        x: f32,
        y: f32,
        outer: Affine,
    ) -> Result<(), Error> {
        if self.stencil.is_some() {
            return Ok(());
        }
        for border in borders {
            let owner = self.style(border.owner);
            let Some(color) = ink(&border.color, &owner.color) else {
                continue;
            };
            if color.a <= 0.0 {
                continue;
            }
            let r = border.rect;
            let r = snapped(Rect::new(x + r.x, y + r.y, r.width, r.height));
            let (bx, by) = (r.x, r.y);
            let thick = if border.vertical { r.width } else { r.height };
            let mut parts = Vec::with_capacity(2);
            if border.style == BorderStyle::Double && thick >= 3.0 {
                let third = thick / 3.0;
                if border.vertical {
                    parts.push((bx, by, third, r.height));
                    parts.push((bx + thick - third, by, third, r.height));
                } else {
                    parts.push((bx, by, r.width, third));
                    parts.push((bx, by + thick - third, r.width, third));
                }
            } else {
                parts.push((bx, by, r.width, r.height));
            }
            for (px, py, pw, ph) in parts {
                let area = rounded(px, py, pw, ph, [0.0; 4]);
                self.sb
                    .fill(FillRule::NonZero, outer, &solid(color), &area)
                    .map_err(encode)?;
            }
        }
        Ok(())
    }

    fn inline_box(
        &mut self,
        b: &InlineBox,
        text: &Text,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error> {
        if self.stencil.is_some() {
            return Ok(());
        }
        self.pieces(b, x, y, text, space)
    }

    fn lines(
        &mut self,
        text: &Text,
        group: Option<usize>,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error> {
        self.runs(text, group, x, y, space)
    }
}

/// Whether a box is a cell between collapsed lines.
fn collapsing(style: &ComputedStyle) -> bool {
    style.display == Display::TableCell && style.border_collapse == BorderCollapse::Collapse
}

/// `r` with its edges on whole pixels, as Chrome draws collapsed lines and
/// the backgrounds that meet under them: columns are seldom whole pixels
/// wide, and a line between two would be blurred.
fn snapped(r: Rect) -> Rect {
    let round = |v: f32| (v + 0.5).floor();
    let (x, y) = (round(r.x), round(r.y));
    Rect::new(x, y, round(r.x + r.width) - x, round(r.y + r.height) - y)
}

/// The least a repeated mask tile is wide and high: smaller ones would only
/// average out.
const MIN_TILE: f32 = 0.25;

/// A style's `text-shadow` as the scene takes it, the first on top.
fn text_shadows(style: &ComputedStyle) -> Vec<DropShadow> {
    style
        .text_shadow
        .iter()
        .filter_map(|s| {
            let color = ink(&s.color, &style.color).filter(|c| c.a > 0.0)?;
            let [dx, dy, blur] =
                [s.x.clone(), s.y.clone(), s.blur.clone()].map(|v| f64::from(px(&v, 0.0)));
            Some(DropShadow {
                offset: Vec2::new(dx, dy),
                // A blur radius is two standard deviations.
                sigma: (blur / 2.0).max(0.0),
                color: PaintColor::from(color),
            })
        })
        .collect()
}

/// A ring's bands as one path, filled non-zero: contours from the outside
/// in, every other one traced backwards. It also clips the sides' colours,
/// and clips are always non-zero (2D-Engine D-73), so one path serves both.
fn ring(contours: &[Path]) -> Path {
    let mut b = PathBuilder::new();
    for (i, path) in contours.iter().enumerate() {
        if i % 2 == 0 {
            append(path, &mut b);
        } else {
            reverse_into(path, &mut b);
        }
    }
    b.build()
}

/// Appends `path`'s contours to `b` as they are.
fn append(path: &Path, b: &mut PathBuilder) {
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) => {
                b.move_to(p);
            }
            PathEl::LineTo(p) => {
                b.line_to(p);
            }
            PathEl::QuadTo(c, p) => {
                b.quad_to(c, p);
            }
            PathEl::CurveTo(c1, c2, p) => {
                b.curve_to(c1, c2, p);
            }
            PathEl::ClosePath => {
                b.close();
            }
        }
    }
}

/// Appends `path`'s contours to `b`, each traced backwards.
fn reverse_into(path: &Path, b: &mut PathBuilder) {
    // Segments of the current contour: (start, element).
    let mut contour: Vec<(Point, PathEl)> = Vec::new();
    let mut start = Point::new(0.0, 0.0);
    let mut current = start;
    let flush = |contour: &mut Vec<(Point, PathEl)>, b: &mut PathBuilder, current: Point| {
        if contour.is_empty() {
            return;
        }
        b.move_to(current);
        for (from, el) in contour.drain(..).rev() {
            match el {
                PathEl::LineTo(_) => {
                    b.line_to(from);
                }
                PathEl::QuadTo(c, _) => {
                    b.quad_to(c, from);
                }
                PathEl::CurveTo(c1, c2, _) => {
                    b.curve_to(c2, c1, from);
                }
                PathEl::MoveTo(_) | PathEl::ClosePath => {}
            }
        }
        b.close();
    };
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) => {
                flush(&mut contour, b, current);
                start = p;
                current = p;
            }
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => {
                contour.push((current, el));
                current = p;
            }
            PathEl::ClosePath => {
                if current != start {
                    contour.push((current, PathEl::LineTo(start)));
                }
                current = start;
                flush(&mut contour, b, current);
            }
        }
    }
    flush(&mut contour, b, current);
}

fn add(a: &Sides, b: &Sides) -> Sides {
    Sides {
        top: a.top + b.top,
        right: a.right + b.right,
        bottom: a.bottom + b.bottom,
        left: a.left + b.left,
    }
}

/// A face's variation coordinates in `fvar` order, in user units.
fn variation_coords(face: &Face) -> Vec<f32> {
    let axes = face.font.info().axes;
    if axes.is_empty() {
        return Vec::new();
    }
    let settings = face.variations.settings();
    axes.iter()
        .map(|axis| {
            settings
                .iter()
                .find(|(tag, _)| *tag == axis.tag)
                .map_or(axis.default, |(_, v)| v.clamp(axis.min, axis.max))
        })
        .collect()
}

/// A gradient's stops over a stretch of its ray, from 0 to 1 along it.
struct Ranged {
    stops: Vec<(f32, EngineColor)>,
    from: f32,
    to: f32,
}

/// Value `i` of a list that repeats until every image has one.
fn nth<T: Clone>(list: &[T], i: usize, initial: T) -> T {
    let i = i.checked_rem(list.len()).unwrap_or(0);
    list.get(i).cloned().unwrap_or(initial)
}

fn extend(repeating: bool) -> Extend {
    if repeating {
        Extend::Repeat
    } else {
        Extend::Pad
    }
}

/// A gradient's centre in its box.
fn centered(center: GradientCenter, w: f32, h: f32) -> (f32, f32) {
    let axis = |a: PositionAxis, size: f32| {
        let offset = px(&a.offset, size);
        if a.from_end { size - offset } else { offset }
    };
    (axis(center.x, w), axis(center.y, h))
}

/// What a repeating gradient with no length paints.
fn last_color(stops: &[GradientStop], current: &Color) -> Option<Paint> {
    ink(&stops.last()?.color, current).map(solid)
}

/// Where a gradient's stops are, as fractions of a ray `length` px long
/// (CSS Images 3 §3.5.3): none before the one it follows, and those without
/// a position spread evenly.
fn positions(list: &[GradientStop], length: f32) -> Vec<f32> {
    let n = list.len();
    let mut pos: Vec<Option<f32>> = list
        .iter()
        .map(|s| {
            s.position
                .as_ref()
                .map(|p| px(p, length) / length.max(f32::EPSILON))
        })
        .collect();
    if let Some(first) = pos.first_mut()
        && first.is_none()
    {
        *first = Some(0.0);
    }
    if let Some(last) = pos.last_mut()
        && last.is_none()
    {
        *last = Some(1.0);
    }
    let mut max = f32::NEG_INFINITY;
    for p in pos.iter_mut().flatten() {
        max = max.max(*p);
        *p = max;
    }
    let mut i = 0;
    while i < n {
        if pos.get(i).copied().flatten().is_none() {
            let start_i = i - 1;
            let mut end_i = i;
            while pos.get(end_i).copied().flatten().is_none() {
                end_i += 1;
            }
            let a = pos.get(start_i).copied().flatten().unwrap_or(0.0);
            let b = pos.get(end_i).copied().flatten().unwrap_or(1.0);
            let steps = (end_i - start_i) as f32;
            for k in i..end_i {
                if let Some(p) = pos.get_mut(k) {
                    *p = Some(a + (b - a) * (k - start_i) as f32 / steps);
                }
            }
            i = end_i;
        }
        i += 1;
    }
    pos.into_iter().map(|p| p.unwrap_or(0.0)).collect()
}

/// Stops at `pos` ÷ `reach`, with steps between them where the engine does
/// not blend in the space asked for: blended here, they make the gradient
/// follow it.
fn blended(
    pos: &[f32],
    colors: &[EngineColor],
    interpolation: Interpolation,
    reach: f32,
) -> Vec<(f32, EngineColor)> {
    const STEPS: u32 = 16;
    let mix = match interpolation {
        Interpolation::Srgb => None,
        Interpolation::Oklab => Some(oklab_mix as fn(_, _, _) -> _),
        Interpolation::Oklch => Some(oklch_mix as fn(_, _, _) -> _),
    };
    let mut out = Vec::new();
    for (k, (p, color)) in pos.iter().zip(colors).enumerate() {
        let p = p / reach;
        out.push((p, *color));
        if let Some(mix) = mix
            && let (Some(q), Some(next)) = (pos.get(k + 1), colors.get(k + 1))
            && q / reach > p
        {
            let q = q / reach;
            for step in 1..STEPS {
                let t = step as f32 / STEPS as f32;
                out.push((p + (q - p) * t, mix(*color, *next, t)));
            }
        }
    }
    out
}

/// One turn of a repeating gradient's stops, `by` of a turn later.
fn shifted(stops: &[(f32, EngineColor)], by: f32) -> Vec<(f32, EngineColor)> {
    if by <= 1e-5 || by >= 1.0 - 1e-5 {
        return stops.to_vec();
    }
    // The colour where the turn is cut.
    let cut = 1.0 - by;
    let mut seam = stops.last().map_or(EngineColor::TRANSPARENT, |s| s.1);
    for pair in stops.windows(2) {
        if let [(p, a), (q, b)] = pair
            && *p <= cut
            && cut < *q
        {
            seam = srgb_mix(*a, *b, (cut - p) / (q - p));
        }
    }
    let mut out = vec![(0.0, seam)];
    out.extend(
        stops
            .iter()
            .filter(|s| s.0 > cut)
            .map(|(p, c)| (p - cut, *c)),
    );
    out.extend(
        stops
            .iter()
            .filter(|s| s.0 <= cut)
            .map(|(p, c)| (p + by, *c)),
    );
    out.push((1.0, seam));
    out
}

/// Linear sRGB to Oklab (Björn Ottosson's matrices).
fn to_oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_oklab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// The colour `t` of the way from `a` to `b`, blended in premultiplied
/// Oklab as CSS Color 4 §12 blends.
fn oklab_mix(a: EngineColor, b: EngineColor, t: f32) -> EngineColor {
    let [ar, ag, ab, aa] = a.to_straight();
    let [br, bg, bb, ba] = b.to_straight();
    let la = to_oklab([ar, ag, ab]);
    let lb = to_oklab([br, bg, bb]);
    let alpha = aa + (ba - aa) * t;
    if alpha <= 0.0 {
        return EngineColor::TRANSPARENT;
    }
    let mix = |x: f32, y: f32| (x * aa + (y * ba - x * aa) * t) / alpha;
    let lab = [mix(la[0], lb[0]), mix(la[1], lb[1]), mix(la[2], lb[2])];
    let [r, g, b] = from_oklab(lab);
    EngineColor::from_rgba_f32(r.max(0.0), g.max(0.0), b.max(0.0), alpha)
}

/// The colour `t` of the way from `a` to `b` in premultiplied Oklch, the
/// shorter way round the hues (CSS Color 4 §12.4). A grey has no hue and
/// takes the other colour's.
fn oklch_mix(a: EngineColor, b: EngineColor, t: f32) -> EngineColor {
    let polar = |c: EngineColor| {
        let [r, g, b, alpha] = c.to_straight();
        let [l, x, y] = to_oklab([r, g, b]);
        (l, x.hypot(y), y.atan2(x), alpha)
    };
    let ((la, ca, mut ha, aa), (lb, cb, mut hb, ab)) = (polar(a), polar(b));
    const GREY: f32 = 1e-3;
    let none = |chroma: f32, alpha: f32| chroma < GREY || alpha <= 0.0;
    if none(ca, aa) {
        ha = hb;
    } else if none(cb, ab) {
        hb = ha;
    }
    let mut turn = hb - ha;
    if turn > std::f32::consts::PI {
        turn -= std::f32::consts::TAU;
    } else if turn < -std::f32::consts::PI {
        turn += std::f32::consts::TAU;
    }
    let alpha = aa + (ab - aa) * t;
    if alpha <= 0.0 {
        return EngineColor::TRANSPARENT;
    }
    let mix = |x: f32, y: f32| (x * aa + (y * ab - x * aa) * t) / alpha;
    let (l, c, h) = (mix(la, lb), mix(ca, cb), ha + turn * t);
    let [r, g, b] = from_oklab([l, c * h.cos(), c * h.sin()]);
    EngineColor::from_rgba_f32(r.max(0.0), g.max(0.0), b.max(0.0), alpha)
}

/// The colour `t` of the way from `a` to `b`, blended as the engine blends
/// stops: gamma-encoded and premultiplied.
fn srgb_mix(a: EngineColor, b: EngineColor, t: f32) -> EngineColor {
    let encode = |v: f32| {
        if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let decode = |v: f32| {
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let ([ar, ag, ab, aa], [br, bg, bb, ba]) = (a.to_straight(), b.to_straight());
    let alpha = aa + (ba - aa) * t;
    if alpha <= 0.0 {
        return EngineColor::TRANSPARENT;
    }
    let mix = |x: f32, y: f32| {
        let (x, y) = (encode(x) * aa, encode(y) * ba);
        decode((x + (y - x) * t) / alpha)
    };
    EngineColor::from_rgba_f32(mix(ar, br), mix(ag, bg), mix(ab, bb), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_round_trips_and_mixes() {
        let c = [0.2, 0.5, 0.9];
        let back = from_oklab(to_oklab(c));
        for (x, y) in c.iter().zip(back) {
            assert!((x - y).abs() < 1e-4, "{c:?} → {back:?}");
        }
        let red = EngineColor::from_rgba_f32(1.0, 0.0, 0.0, 1.0);
        let clear = EngineColor::TRANSPARENT;
        // Towards transparent, the hue stays: premultiplied blending.
        let half = oklab_mix(red, clear, 0.5).to_straight();
        assert!((half[3] - 0.5).abs() < 1e-5);
        assert!(half[0] > 0.99 && half[1] < 0.01, "{half:?}");
    }
}
