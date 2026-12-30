//! The order boxes paint in and where each one is, for whatever needs to go
//! through a page the way it is painted: [`paint`](crate::paint) draws on
//! the way, [`element_at`](crate::element_at) looks for a point.
//!
//! The order is CSS's (CSS 2 Appendix E). A stacking context (the page, a
//! positioned box or flex item with a `z-index`, a box with opacity below 1
//! or a transform) comes with its background and borders, then the stacking
//! contexts inside it with negative `z-index`, then its in-flow content,
//! then its positioned boxes and the contexts with `z-index` 0 or `auto` in
//! document order, then those with positive `z-index`, lowest first.
//! Positioned boxes come with their stacking context, not their parent,
//! under the clips of the boxes around them.
//!
//! `mix-blend-mode`, `isolation`, `filter` and `mask-image` make stacking
//! contexts too. An inline element with an effect is a group of its
//! paragraph's text and comes as a context without a `z-index` does.

use otf_2d_engine_geom::{Affine, Path, PathBuilder, Point, Rect as GeomRect, RectRadii, Vec2};
use otf_treeframe_layout::{Content, Fragment, InlineBox, InlinePiece, Sides, TableBorder, Text};
use otf_treeframe_nodes::Error;
use otf_treeframe_style::{
    BlendMode, ComputedStyle, Display, Isolation, Length, Overflow, Position, Radius, ZIndex,
};

/// What goes along with [`Walk::page`]: told of everything on the page, the
/// bottom first.
pub(crate) trait Visitor {
    /// Before a box and all it holds, less what is in another stacking
    /// context.
    fn enter(&mut self, frag: &Fragment) -> Result<(), Error>;
    /// After it.
    fn leave(&mut self, frag: &Fragment);
    /// Before a box that its stacking context paints out of its turn, from
    /// inside a box that repeats one of another page (a table's header).
    fn enter_repeated(&mut self);
    /// After it.
    fn leave_repeated(&mut self);
    /// Whether to go into a context or group of this style.
    fn wants(&self, style: &ComputedStyle) -> bool;
    /// Before a stacking context's own box. It mixes with what is around it
    /// as its style says if `blended`; something in it `blends` with it.
    fn open_context(&mut self, at: &Place<'_>, blended: bool, blends: bool) -> Result<(), Error>;
    /// After all it holds.
    fn close_context(&mut self, at: &Place<'_>) -> Result<(), Error>;
    /// Before the inline element of a paragraph's group, with its style.
    fn open_group(&mut self, style: usize, space: Affine, blended: bool) -> Result<(), Error>;
    /// After it.
    fn close_group(&mut self) -> Result<(), Error>;
    /// What follows shows inside `clip` only, and as a whole mixes with what
    /// is around it by `blend`.
    fn push_clip(&mut self, clip: &RoundRect, space: Affine, blend: BlendMode)
    -> Result<(), Error>;
    /// The end of the last clip.
    fn pop_clip(&mut self) -> Result<(), Error>;
    /// A box's background and borders.
    fn own_box(&mut self, at: &Place<'_>) -> Result<(), Error>;
    /// The image or drawing a box holds.
    fn replaced(&mut self, at: &Place<'_>) -> Result<(), Error>;
    /// Before the marker of the list item `item`.
    fn open_marker(&mut self, item: &Fragment, marker: &Fragment) -> Result<(), Error>;
    /// After it.
    fn close_marker(&mut self) -> Result<(), Error>;
    /// A table's collapsed borders.
    fn table_borders(
        &mut self,
        borders: &[TableBorder],
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error>;
    /// An inline box of a paragraph whose lines start at (`x`, `y`).
    fn inline_box(
        &mut self,
        b: &InlineBox,
        text: &Text,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error>;
    /// The text of a paragraph that is in `group`, and in no group in it.
    fn lines(
        &mut self,
        text: &Text,
        group: Option<usize>,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error>;
}

/// A rectangle with rounded corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoundRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The radii: top left, top right, bottom right, bottom left.
    pub r: [f32; 4],
}

impl RoundRect {
    pub fn path(&self) -> Path {
        rounded(self.x, self.y, self.w, self.h, self.r)
    }

    /// Whether `p` is in it. Its left and top edges are, its right and
    /// bottom ones are the next box's, so of two boxes side by side one
    /// holds the point between them.
    pub fn contains(&self, p: Point) -> bool {
        let [x, y, w, h] = [self.x, self.y, self.w, self.h].map(f64::from);
        let (dx, dy) = (p.x - x, p.y - y);
        if !(dx >= 0.0 && dy >= 0.0 && dx < w && dy < h) {
            return false;
        }
        // Each corner with the point's distances from its two sides.
        let [tl, tr, br, bl] = self.r.map(f64::from);
        [
            (tl, dx, dy),
            (tr, w - dx, dy),
            (br, w - dx, h - dy),
            (bl, dx, h - dy),
        ]
        .iter()
        .all(|(r, a, b)| a >= r || b >= r || (r - a).hypot(r - b) <= *r)
    }
}

/// A box where it is on the page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place<'f> {
    pub frag: &'f Fragment,
    /// Its top left, a table's captions included.
    pub x: f32,
    pub y: f32,
    /// Its border box, a table's captions left out.
    pub shape: RoundRect,
    /// It has a border box: not a piece of a table with only captions.
    pub own: bool,
    /// Its border widths, none where a page break cut it.
    pub border: Sides,
    /// From the space the numbers are in to the page.
    pub space: Affine,
}

/// The styles of a page, by index.
#[derive(Clone, Copy)]
pub(crate) struct Looks<'p>(pub &'p [ComputedStyle]);

impl<'p> Looks<'p> {
    pub fn get(&self, index: usize) -> &'p ComputedStyle {
        static INITIAL: std::sync::OnceLock<ComputedStyle> = std::sync::OnceLock::new();
        self.0
            .get(index)
            .unwrap_or_else(|| INITIAL.get_or_init(ComputedStyle::initial))
    }
}

/// A box that comes with its stacking context rather than its parent.
struct Layer<'f> {
    frag: &'f Fragment,
    /// Its parent's border box.
    px: f32,
    py: f32,
    /// The clips of the boxes between it and its context.
    clips: Vec<RoundRect>,
    /// A box between it and its context repeats one of another page.
    repeated: bool,
    z: i32,
    /// It is a stacking context itself.
    context: bool,
    /// It is this group of `frag`'s text rather than `frag`.
    group: Option<usize>,
    /// How it mixes with its context.
    blend: BlendMode,
}

/// The one way through a page.
#[derive(Clone, Copy)]
pub(crate) struct Walk<'p> {
    pub looks: Looks<'p>,
}

impl Walk<'_> {
    /// Goes through a page.
    pub fn page<V: Visitor>(&self, root: &Fragment, v: &mut V) -> Result<(), Error> {
        self.context(v, root, Affine::IDENTITY, 0.0, 0.0, true)
    }

    /// Whether a box makes a stacking context, and its `z-index` there
    /// (`z-index` applies to positioned boxes and flex items).
    fn stacking(&self, frag: &Fragment, in_flex: bool) -> (bool, i32) {
        let style = self.looks.get(frag.style);
        let z = match style.z_index {
            ZIndex::Index(z) if frag.positioned || in_flex => Some(z),
            _ => None,
        };
        let context = z.is_some()
            || style.opacity < 1.0
            || transformed(style)
            || style.mix_blend_mode != BlendMode::Normal
            || style.isolation == Isolation::Isolate
            || !style.filter.is_empty()
            || !style.mask_image.is_empty();
        (context, z.unwrap_or(0))
    }

    /// A box at (`x`, `y`).
    fn place<'f>(&self, frag: &'f Fragment, x: f32, y: f32, space: Affine) -> Place<'f> {
        let (above, below) = frag.captions;
        let h = frag.rect.height - above - below;
        // `None` for a piece of a table that has only captions.
        let own = h > 0.0 || (above == 0.0 && below == 0.0);
        let (top, h) = if own { (y + above, h) } else { (y, 0.0) };
        let w = frag.rect.width;
        let (r, border) = sliced(frag, self.looks.get(frag.style), w, h);
        Place {
            frag,
            x,
            y,
            shape: RoundRect { x, y: top, w, h, r },
            own,
            border,
            space,
        }
    }

    /// A box's content clip (`overflow-hidden`): its padding box.
    fn clip_of(&self, at: &Place<'_>) -> Option<RoundRect> {
        // A table's captions are outside its clip, which only its cells
        // could reach.
        if self.looks.get(at.frag.style).overflow == Overflow::Visible
            || at.frag.captions != (0.0, 0.0)
        {
            return None;
        }
        let (s, b) = (at.shape, at.border);
        Some(RoundRect {
            x: s.x + b.left,
            y: s.y + b.top,
            w: (s.w - b.left - b.right).max(0.0),
            h: (s.h - b.top - b.bottom).max(0.0),
            r: inset_radii(s.r, &b),
        })
    }

    /// A stacking context whose parent's border box is at (`px`, `py`) in
    /// the space `outer` maps to the page.
    fn context<V: Visitor>(
        &self,
        v: &mut V,
        frag: &Fragment,
        outer: Affine,
        px: f32,
        py: f32,
        blended: bool,
    ) -> Result<(), Error> {
        v.enter(frag)?;
        let style = self.looks.get(frag.style);
        if v.wants(style) {
            let (x, y) = (px + frag.rect.x, py + frag.rect.y);
            let space = turned(style, x, y, frag.rect.width, frag.rect.height, outer);
            self.context_at(v, &self.place(frag, x, y, space), blended)?;
        }
        v.leave(frag);
        Ok(())
    }

    fn context_at<V: Visitor>(
        &self,
        v: &mut V,
        at: &Place<'_>,
        blended: bool,
    ) -> Result<(), Error> {
        let mut layers = Vec::new();
        self.collect(at.frag, at.x, at.y, &mut Vec::new(), false, &mut layers);
        // Stable: equal z-index keeps document order.
        layers.sort_by_key(|l| l.z);
        let blends = layers.iter().any(|l| l.blend != BlendMode::Normal);
        v.open_context(at, blended, blends)?;
        if at.own {
            v.own_box(at)?;
        }
        let mut clip = self.clip_of(at);
        // SVG isolates a clipped group, so when something inside blends
        // each part takes the clip itself.
        let own_clip = if blends { clip.take() } else { None };
        if let Some(clip) = own_clip {
            for layer in &mut layers {
                layer.clips.insert(0, clip);
            }
        }
        if let Some(clip) = &clip {
            v.push_clip(clip, at.space, BlendMode::Normal)?;
        }
        for layer in layers.iter().filter(|l| l.z < 0) {
            self.layer(v, layer, at.space)?;
        }
        if let Some(clip) = &own_clip {
            v.push_clip(clip, at.space, BlendMode::Normal)?;
        }
        self.content(v, at)?;
        if own_clip.is_some() {
            v.pop_clip()?;
        }
        for layer in layers.iter().filter(|l| l.z >= 0) {
            self.layer(v, layer, at.space)?;
        }
        if clip.is_some() {
            v.pop_clip()?;
        }
        v.close_context(at)
    }

    /// Finds the boxes inside `frag` that come with its stacking context:
    /// positioned boxes and nested contexts, not looking inside the latter.
    fn collect<'f>(
        &self,
        frag: &'f Fragment,
        x: f32,
        y: f32,
        clips: &mut Vec<RoundRect>,
        repeated: bool,
        out: &mut Vec<Layer<'f>>,
    ) {
        if let Content::Text(text) = &frag.content {
            for (i, group) in text.groups.iter().enumerate() {
                if group.parent.is_none() {
                    out.push(Layer {
                        frag,
                        px: x,
                        py: y,
                        clips: clips.clone(),
                        repeated,
                        z: 0,
                        context: true,
                        group: Some(i),
                        blend: self.looks.get(group.style).mix_blend_mode,
                    });
                }
            }
        }
        let in_flex = self.looks.get(frag.style).display == Display::Flex;
        for child in &frag.children {
            if child.group.is_some() {
                continue;
            }
            let (context, z) = self.stacking(child, in_flex);
            if context || child.positioned {
                out.push(Layer {
                    frag: child,
                    px: x,
                    py: y,
                    clips: clips.clone(),
                    repeated,
                    z,
                    context,
                    group: None,
                    blend: self.looks.get(child.style).mix_blend_mode,
                });
                if context {
                    continue;
                }
            }
            let (cx, cy) = (x + child.rect.x, y + child.rect.y);
            let clip = self.clip_of(&self.place(child, cx, cy, Affine::IDENTITY));
            clips.extend(clip);
            self.collect(child, cx, cy, clips, repeated || child.repeated, out);
            if clip.is_some() {
                clips.pop();
            }
        }
    }

    /// A box that its stacking context collected, under the clips of the
    /// boxes between them.
    fn layer<V: Visitor>(&self, v: &mut V, layer: &Layer<'_>, space: Affine) -> Result<(), Error> {
        // A blend mixes with what is outside the clips: the outermost takes
        // it, around the rest.
        let mut blend = layer.blend;
        if layer.repeated {
            v.enter_repeated();
        }
        for clip in &layer.clips {
            v.push_clip(
                clip,
                space,
                std::mem::replace(&mut blend, BlendMode::Normal),
            )?;
        }
        let blended = layer.clips.is_empty();
        if let Some(group) = layer.group {
            if let Content::Text(text) = &layer.frag.content {
                self.group(
                    v, layer.frag, text, group, layer.px, layer.py, space, blended,
                )?;
            }
        } else if layer.context {
            self.context(v, layer.frag, space, layer.px, layer.py, blended)?;
        } else {
            self.plain(v, layer.frag, space, layer.px, layer.py)?;
        }
        for _ in &layer.clips {
            v.pop_clip()?;
        }
        if layer.repeated {
            v.leave_repeated();
        }
        Ok(())
    }

    /// A box that is no stacking context: its background, borders and
    /// content, leaving its positioned descendants to its context.
    fn plain<V: Visitor>(
        &self,
        v: &mut V,
        frag: &Fragment,
        space: Affine,
        px: f32,
        py: f32,
    ) -> Result<(), Error> {
        v.enter(frag)?;
        let at = self.place(frag, px + frag.rect.x, py + frag.rect.y, space);
        if at.own {
            v.own_box(&at)?;
        }
        let clip = self.clip_of(&at);
        if let Some(clip) = &clip {
            v.push_clip(clip, space, BlendMode::Normal)?;
        }
        self.content(v, &at)?;
        if clip.is_some() {
            v.pop_clip()?;
        }
        v.leave(frag);
        Ok(())
    }

    /// The text inside a box, of its in-flow descendants too: what
    /// `background-clip: text` cuts to (CSS Backgrounds 4 §3.1). Nothing fades
    /// or blends in it, so the order does not matter.
    pub fn text<V: Visitor>(&self, v: &mut V, at: &Place<'_>) -> Result<(), Error> {
        let (frag, x, y, space) = (at.frag, at.x, at.y, at.space);
        let clip = self.clip_of(at);
        if let Some(clip) = &clip {
            v.push_clip(clip, space, BlendMode::Normal)?;
        }
        if let Some(marker) = &frag.marker {
            self.text(
                v,
                &self.place(marker, x + marker.rect.x, y + marker.rect.y, space),
            )?;
        }
        if let Content::Text(text) = &frag.content {
            for group in std::iter::once(None).chain((0..text.groups.len()).map(Some)) {
                v.lines(text, group, x + text.x, y + text.y, space)?;
            }
        }
        for child in &frag.children {
            let style = self.looks.get(child.style);
            if matches!(style.position, Position::Absolute | Position::Fixed) {
                continue;
            }
            let (x, y) = (x + child.rect.x, y + child.rect.y);
            let space = turned(style, x, y, child.rect.width, child.rect.height, space);
            self.text(v, &self.place(child, x, y, space))?;
        }
        if clip.is_some() {
            v.pop_clip()?;
        }
        Ok(())
    }

    /// A box's in-flow content: its image, its in-flow children, its text.
    /// A paragraph's children are atomic inlines (inline blocks, images,
    /// drawings): over the inline boxes they are in, each as a whole (CSS 2.2
    /// Appendix E, 7.2.4).
    fn content<V: Visitor>(&self, v: &mut V, at: &Place<'_>) -> Result<(), Error> {
        let (frag, x, y, space) = (at.frag, at.x, at.y, at.space);
        if matches!(frag.content, Content::Vector { .. } | Content::Image { .. }) {
            v.replaced(at)?;
        }
        if let Some(marker) = &frag.marker {
            v.open_marker(frag, marker)?;
            self.plain(v, marker, space, x, y)?;
            v.close_marker()?;
        }
        if let Content::Text(text) = &frag.content {
            Self::boxes(v, text, None, x, y, space)?;
        }
        let in_flex = self.looks.get(frag.style).display == Display::Flex;
        for child in &frag.children {
            let (context, _) = self.stacking(child, in_flex);
            if !context && !child.positioned && child.group.is_none() {
                self.plain(v, child, space, x, y)?;
            }
        }
        if let Content::TableBorders(borders) = &frag.content {
            v.table_borders(borders, x, y, space)?;
        }
        if let Content::Text(text) = &frag.content {
            v.lines(text, None, x + text.x, y + text.y, space)?;
        }
        Ok(())
    }

    /// An inline element with an effect: its boxes on every line, its atomic
    /// inlines, its text, then the groups inside it.
    #[allow(clippy::too_many_arguments)]
    fn group<V: Visitor>(
        &self,
        v: &mut V,
        frag: &Fragment,
        text: &Text,
        group: usize,
        x: f32,
        y: f32,
        space: Affine,
        blended: bool,
    ) -> Result<(), Error> {
        let Some(own) = text.groups.get(group) else {
            return Ok(());
        };
        if !v.wants(self.looks.get(own.style)) {
            return Ok(());
        }
        v.open_group(own.style, space, blended)?;
        Self::boxes(v, text, Some(group), x, y, space)?;
        for child in frag.children.iter().filter(|c| c.group == Some(group)) {
            self.context(v, child, space, x, y, true)?;
        }
        v.lines(text, Some(group), x + text.x, y + text.y, space)?;
        for (i, inner) in text.groups.iter().enumerate() {
            if inner.parent == Some(group) {
                self.group(v, frag, text, i, x, y, space, true)?;
            }
        }
        v.close_group()
    }

    /// The inline boxes of a paragraph in `group` and in no group inside it.
    fn boxes<V: Visitor>(
        v: &mut V,
        text: &Text,
        group: Option<usize>,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error> {
        let (x, y) = (x + text.x, y + text.y);
        for b in text.boxes.iter().filter(|b| b.group == group) {
            v.inline_box(b, text, x, y, space)?;
        }
        Ok(())
    }
}

/// The border box of an inline box's piece, from the paragraph's origin.
pub(crate) fn piece_shape(style: &ComputedStyle, b: &InlineBox, piece: &InlinePiece) -> RoundRect {
    let top = piece.baseline - b.ascent - b.padding.top - b.border.top;
    let bottom = piece.baseline + b.descent + b.padding.bottom + b.border.bottom;
    let (w, h) = (piece.width, bottom - top);
    let [tl, tr, br, bl] = radii(style, w, h);
    RoundRect {
        x: b.offset.0 + piece.x,
        y: b.offset.1 + top,
        w,
        h,
        r: [
            if piece.left { tl } else { 0.0 },
            if piece.right { tr } else { 0.0 },
            if piece.right { br } else { 0.0 },
            if piece.left { bl } else { 0.0 },
        ],
    }
}

/// Whether a box has a transform (and so is a stacking context).
pub(crate) fn transformed(style: &ComputedStyle) -> bool {
    px(style.translate.x, 1.0) != 0.0
        || px(style.translate.y, 1.0) != 0.0
        || style.rotate != 0.0
        || style.scale.x != 1.0
        || style.scale.y != 1.0
}

/// The space inside a box with a style's transforms, about its centre
/// (`origin-center`).
fn turned(style: &ComputedStyle, x: f32, y: f32, w: f32, h: f32, outer: Affine) -> Affine {
    if !transformed(style) {
        return outer;
    }
    let tx = px(style.translate.x, w);
    let ty = px(style.translate.y, h);
    let c = Vec2::new(f64::from(x + w / 2.0), f64::from(y + h / 2.0));
    Affine::translate(-c)
        .then(Affine::scale_non_uniform(
            f64::from(style.scale.x),
            f64::from(style.scale.y),
        ))
        .then(Affine::rotate(f64::from(style.rotate).to_radians()))
        .then(Affine::translate(
            c + Vec2::new(f64::from(tx), f64::from(ty)),
        ))
        .then(outer)
}

/// A box's corner radii and border widths as this piece of it draws them:
/// none at an edge a page break cut (`box-decoration-break: slice`).
pub(crate) fn sliced(frag: &Fragment, style: &ComputedStyle, w: f32, h: f32) -> ([f32; 4], Sides) {
    let mut r = radii(style, w, h);
    let mut b = frag.border;
    if frag.cut_before {
        r[0] = 0.0;
        r[1] = 0.0;
        b.top = 0.0;
    }
    if frag.cut_after {
        r[2] = 0.0;
        r[3] = 0.0;
        b.bottom = 0.0;
    }
    (r, b)
}

/// The corner radii of a box `w` × `h`, scaled down together where they
/// overlap (CSS Backgrounds 3 §5.5).
pub(crate) fn radii(style: &ComputedStyle, w: f32, h: f32) -> [f32; 4] {
    let r = |radius: Radius| match radius {
        Radius::Full => f32::INFINITY,
        Radius::Length(Length::Px(px)) => px.max(0.0),
        Radius::Length(Length::Percent(p)) => (p / 100.0 * w.min(h)).max(0.0),
        Radius::Length(_) => 0.0,
    };
    let mut c = [
        r(style.border_top_left_radius),
        r(style.border_top_right_radius),
        r(style.border_bottom_right_radius),
        r(style.border_bottom_left_radius),
    ];
    let half = w.min(h) / 2.0;
    for v in &mut c {
        if v.is_infinite() {
            *v = half;
        }
    }
    let [tl, tr, br, bl] = c;
    let mut f = 1.0f32;
    for (sum, side) in [(tl + tr, w), (bl + br, w), (tl + bl, h), (tr + br, h)] {
        if sum > side && sum > 0.0 {
            f = f.min(side / sum);
        }
    }
    c.map(|v| v * f)
}

pub(crate) fn rounded(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> Path {
    let rect = GeomRect::new(
        f64::from(x),
        f64::from(y),
        f64::from(x + w),
        f64::from(y + h),
    );
    let mut b = PathBuilder::new();
    if r.iter().all(|v| *v <= 0.0) {
        b.rect(rect);
    } else {
        let [tl, tr, br, bl] = r.map(f64::from);
        b.rounded_rect(rect, RectRadii::new(tl, tr, br, bl));
    }
    b.build()
}

/// The radii of a box inset by `d` on each side.
pub(crate) fn inset_radii(r: [f32; 4], d: &Sides) -> [f32; 4] {
    let [tl, tr, br, bl] = r;
    [
        (tl - d.top.max(d.left)).max(0.0),
        (tr - d.top.max(d.right)).max(0.0),
        (br - d.bottom.max(d.right)).max(0.0),
        (bl - d.bottom.max(d.left)).max(0.0),
    ]
}

/// A length in px; a percentage is of `base`.
pub(crate) fn px(length: Length, base: f32) -> f32 {
    match length {
        Length::Px(v) => v,
        Length::Percent(p) => p / 100.0 * base,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_holds_its_left_and_top_edges() {
        let shape = |r| RoundRect {
            x: 1.0,
            y: 2.0,
            w: 10.0,
            h: 10.0,
            r,
        };
        let square = shape([0.0; 4]);
        assert!(square.contains(Point::new(1.0, 2.0)));
        assert!(!square.contains(Point::new(11.0, 2.0)));
        assert!(!square.contains(Point::new(1.0, 12.0)));
        // One round corner cuts its own corner only.
        let round = shape([5.0, 0.0, 0.0, 0.0]);
        assert!(!round.contains(Point::new(1.0, 2.0)));
        assert!(round.contains(Point::new(1.0, 7.0)));
        assert!(round.contains(Point::new(10.9, 2.0)));
        // Nothing is in a box of no size.
        let flat = RoundRect { w: 0.0, ..square };
        assert!(!flat.contains(Point::new(1.0, 2.0)));
    }

    #[test]
    fn radii_scale_down_together() {
        let mut style = ComputedStyle::initial();
        style.border_top_left_radius = Radius::Full;
        style.border_top_right_radius = Radius::Full;
        style.border_bottom_left_radius = Radius::Length(Length::Px(100.0));
        let r = radii(&style, 40.0, 20.0);
        assert!(r.iter().all(|v| v.is_finite()));
        assert!(
            r[0] + r[3] <= 20.0 + 1e-4 && r[0] + r[1] <= 40.0 + 1e-4,
            "{r:?}"
        );
    }
}
