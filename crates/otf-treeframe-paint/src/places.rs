//! Where the nodes of an accessibility tree are and what their text reads,
//! from the walk that paints.

use otf_2d_engine_geom::{Affine, Rect as GeomRect};
use otf_treeframe_layout::{Fragment, InlineBox, Rect, TableBorder, Text};
use otf_treeframe_nodes::{Error, Role};
use otf_treeframe_style::{BlendMode, ComputedStyle, Display};

use crate::access::{AccessId, AccessTree};
use crate::walk::{Looks, Place, RoundRect, Visitor, Walk, piece_shape};

/// Where an [`AccessTree`]'s nodes are in one frame, or in one piece of a
/// layout cut into several, and the text they show there.
///
/// ```
/// use otf_treeframe_layout::{Fonts, LayoutOptions, layout};
/// use otf_treeframe_nodes::Tree;
/// use otf_treeframe_paint::{AccessTree, Places};
/// use otf_treeframe_style::{Base, Media, Theme, compute};
///
/// let tree = Tree::from_json(br#"{"type": "div", "role": "button", "aria-label": "Close",
///     "style": {"width": 20, "height": 10}}"#)?;
/// let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(200.0, 100.0))?;
/// let page = layout(&tree, &styles, &Fonts::new(), &LayoutOptions::new(200.0, 100.0))?;
///
/// let access = AccessTree::new(&tree, &page.styles);
/// let places = Places::new(&access, &page.styles, &page.root);
/// let bounds = access.of(0).and_then(|id| places.bounds(id));
/// assert_eq!(bounds.map(|b| (b.width, b.height)), Some((20.0, 10.0)));
/// # Ok::<(), otf_treeframe_nodes::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    bounds: Vec<Option<Rect>>,
    texts: Vec<Option<String>>,
}

impl Places {
    /// Finds them. `styles` and `root` are as for [`paint`](crate::paint),
    /// laid out from the tree `access` is of.
    pub fn new(access: &AccessTree, styles: &[ComputedStyle], root: &Fragment) -> Self {
        let count = access.nodes().count();
        let mut finder = Finder {
            access,
            looks: Looks(styles),
            repeated: 0,
            marker: None,
            markers: Vec::new(),
            out: Self {
                bounds: vec![None; count],
                texts: vec![None; count],
            },
        };
        finder.add(Some(access.root()), root.rect, Affine::IDENTITY);
        // Nothing the finder does fails.
        let _ = Walk {
            looks: Looks(styles),
        }
        .page(root, &mut finder);
        let mut out = finder.out;
        // What has no box of its own is where what it holds is; children
        // come after their parents.
        for (id, node) in access.nodes().rev() {
            if !(node.inline || node.role == Role::Run) {
                continue;
            }
            for child in &node.children {
                if let Some(rect) = out.bounds(*child)
                    && let Some(own) = out.bounds.get_mut(id.index())
                {
                    *own = Some(own.map_or(rect, |own| union(own, rect)));
                }
            }
        }
        out
    }

    /// The smallest rectangle around a node, in CSS px from the page's top
    /// left, its transforms applied: an element's border box, the lines a
    /// text or link is on. `None` where it is not on this page; a box that
    /// repeats one of another page is not. What `overflow` cuts off counts.
    pub fn bounds(&self, id: AccessId) -> Option<Rect> {
        self.bounds.get(id.index()).copied().flatten()
    }

    /// The text of a [`Role::Text`] or [`Role::Marker`] on this page, as laid
    /// out: white space collapsed, `text-transform` applied and fields filled
    /// in. Text an ellipsis replaced is not in it.
    pub fn text(&self, id: AccessId) -> Option<&str> {
        self.texts.get(id.index())?.as_deref()
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let right = (a.x + a.width).max(b.x + b.width);
    let bottom = (a.y + a.height).max(b.y + b.height);
    Rect::new(x, y, right - x, bottom - y)
}

struct Finder<'a> {
    access: &'a AccessTree,
    looks: Looks<'a>,
    /// How many boxes that repeat another page's are around.
    repeated: usize,
    /// The list item whose marker this is.
    marker: Option<usize>,
    markers: Vec<Option<usize>>,
    out: Places,
}

impl Finder<'_> {
    fn add(&mut self, id: Option<AccessId>, rect: Rect, space: Affine) {
        if self.repeated > 0 {
            return;
        }
        let Some(bounds) = id.and_then(|id| self.out.bounds.get_mut(id.index())) else {
            return;
        };
        let rect = if space == Affine::IDENTITY {
            rect
        } else {
            let [x, y, w, h] = [rect.x, rect.y, rect.width, rect.height].map(f64::from);
            let r = space.transform_rect_bbox(GeomRect::new(x, y, x + w, y + h));
            let (x, y) = (r.x0 as f32, r.y0 as f32);
            Rect::new(x, y, r.x1 as f32 - x, r.y1 as f32 - y)
        };
        if [rect.x, rect.y, rect.width, rect.height]
            .iter()
            .all(|v| v.is_finite())
        {
            *bounds = Some(bounds.map_or(rect, |own| union(own, rect)));
        }
    }

    fn say(&mut self, id: Option<AccessId>, text: &str) {
        if self.repeated == 0
            && let Some(own) = id.and_then(|id| self.out.texts.get_mut(id.index()))
        {
            own.get_or_insert_default().push_str(text);
        }
    }
}

impl Visitor for Finder<'_> {
    fn enter(&mut self, frag: &Fragment) -> Result<(), Error> {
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

    fn wants(&self, _: &ComputedStyle) -> bool {
        true
    }

    fn open_context(&mut self, _: &Place<'_>, _: bool, _: bool) -> Result<(), Error> {
        Ok(())
    }

    fn close_context(&mut self, _: &Place<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn open_group(&mut self, _: usize, _: Affine, _: bool) -> Result<(), Error> {
        Ok(())
    }

    fn close_group(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn push_clip(&mut self, _: &RoundRect, _: Affine, _: BlendMode) -> Result<(), Error> {
        Ok(())
    }

    fn pop_clip(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn own_box(&mut self, at: &Place<'_>) -> Result<(), Error> {
        let id = match self.marker {
            Some(item) => self.access.marker(item),
            None => at.frag.node.and_then(|node| self.access.of(node)),
        };
        // A row is where its cells are; one from a row above that spans into
        // it is not its.
        let row = matches!(
            self.looks.get(at.frag.style).display,
            Display::TableRow
                | Display::TableRowGroup
                | Display::TableHeaderGroup
                | Display::TableFooterGroup
        );
        if row && !at.frag.areas.is_empty() {
            for a in &at.frag.areas {
                let rect = Rect::new(at.x + a.x, at.y + a.y, a.width, a.height);
                self.add(id, rect, at.space);
            }
        } else {
            // With a table's captions, as browsers have it.
            let size = at.frag.rect;
            self.add(id, Rect::new(at.x, at.y, size.width, size.height), at.space);
        }
        Ok(())
    }

    fn replaced(&mut self, _: &Place<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn open_marker(&mut self, item: &Fragment, _: &Fragment) -> Result<(), Error> {
        self.markers.push(self.marker);
        self.marker = item.node;
        Ok(())
    }

    fn close_marker(&mut self) -> Result<(), Error> {
        self.marker = self.markers.pop().flatten();
        Ok(())
    }

    fn table_borders(&mut self, _: &[TableBorder], _: f32, _: f32, _: Affine) -> Result<(), Error> {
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
        let id = b.node.and_then(|node| self.access.of(node));
        let style = self.looks.get(b.style);
        for piece in b.pieces.iter().filter(|p| text.lines.contains(&p.line)) {
            let s = piece_shape(style, b, piece);
            self.add(id, Rect::new(x + s.x, y + s.y, s.w, s.h), space);
        }
        Ok(())
    }

    fn lines(
        &mut self,
        text: &Text,
        group: Option<usize>,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error> {
        let lines = text
            .layout
            .lines
            .get(text.lines.clone())
            .unwrap_or_default();
        // As written, not from left to right.
        let mut runs: Vec<_> = lines
            .iter()
            .flat_map(|l| &l.runs)
            .filter(|r| !r.ellipsis)
            .collect();
        runs.sort_by_key(|r| r.range.start);
        for (i, run) in runs.iter().enumerate() {
            let Some(span) = run.span.and_then(|s| text.spans.get(s)) else {
                continue;
            };
            if span.group != group || span.stack.is_none() {
                continue;
            }
            let id = match self.marker {
                Some(item) => self.access.marker(item),
                None => span.text.and_then(|n| self.access.of_text(n)),
            };
            if let (Some(first), Some(last)) = (run.glyphs.first(), run.glyphs.last()) {
                let (above, below) = span.content_area(self.looks.get(span.style));
                let rect = Rect::new(
                    x + span.offset.0 + first.x,
                    y + span.offset.1 + run.baseline - above,
                    last.x + last.advance - first.x,
                    above + below,
                );
                self.add(id, rect, space);
            }
            // The spaces a line ends with are in no run.
            let next = runs.get(i + 1).map_or(text.text.len(), |r| r.range.start);
            let rest = text.text.get(run.range.end..next).unwrap_or_default();
            let spaces = rest.len() - rest.trim_start().len();
            let shown = run.range.start..run.range.end + spaces;
            self.say(id, text.text.get(shown).unwrap_or_default());
        }
        Ok(())
    }
}
