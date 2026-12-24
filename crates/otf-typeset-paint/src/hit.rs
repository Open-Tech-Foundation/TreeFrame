//! The element at a point, for pointers: it goes through the page the way
//! painting does, and the last element there is the one on top.

use otf_2d_engine_geom::{Affine, Point};
use otf_typeset_layout::{Fragment, InlineBox, TableBorder, Text};
use otf_typeset_style::{BlendMode, ComputedStyle, Display};
use otf_typeset_tree::{Error, NodePath};

use crate::walk::{Looks, Place, RoundRect, Visitor, Walk, piece_shape};

/// What [`element_at`] finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hit<'t> {
    /// The element's index in document order, as in
    /// [`Fragment::node`](otf_typeset_layout::Fragment::node).
    pub node: usize,
    /// Its path in the tree.
    pub path: &'t NodePath,
}

/// The topmost element of a laid-out page at (`x`, `y`), in CSS px from the
/// page's top left; `None` where there is only the page, or outside it.
///
/// `styles` and `root` are as for [`paint`](crate::paint), and `paths` is
/// [`node_paths`](otf_typeset_layout::node_paths) of the tree, which one
/// call gives for any number of points.
///
/// The answer is the one `document.elementFromPoint` gives in browsers:
///
/// - What is on top is what paints last: `z-index`, stacking contexts and
///   positioned boxes count.
/// - An element is its border box, with its rounded corners and transforms,
///   less what the `overflow` of the boxes around it cuts off. It need not
///   draw anything there, and shadows are not part of it.
/// - Text belongs to the element it is written in, also where it reaches
///   out of that element's box. A list marker belongs to its item.
/// - An element with `opacity: 0` is still there, and a mask or a
///   see-through image takes nothing away.
/// - The shapes in an `svg` belong to the `svg`.
///
/// One thing differs: the outer borders of a table with collapsed ones are
/// the table's, where browsers give their inner half to the cells.
///
/// A box's left and top edges are in it and its right and bottom ones are
/// not, so a point between two boxes is in one of them.
///
/// ```
/// use otf_typeset_layout::{Fonts, LayoutOptions, layout, node_paths};
/// use otf_typeset_paint::element_at;
/// use otf_typeset_style::{Base, Media, Theme, compute};
/// use otf_typeset_tree::Tree;
///
/// let tree = Tree::from_json(br#"{"type": "nav", "style": {"display": "flex", "padding": 10},
///     "children": [{"type": "div", "id": "back", "style": {"width": 20, "height": 20}}]}"#)?;
/// let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(200.0, 100.0))?;
/// let page = layout(&tree, &styles, &Fonts::new(), &LayoutOptions::new(200.0, 100.0))?;
///
/// let paths = node_paths(&tree);
/// let at = |x, y| element_at(&page.styles, &page.root, &paths, x, y).map(|hit| hit.path.to_string());
/// assert_eq!(at(15.0, 15.0).as_deref(), Some("nav > div#back"));
/// assert_eq!(at(5.0, 15.0).as_deref(), Some("nav"));
/// assert_eq!(at(5.0, 50.0), None, "below the nav");
/// # Ok::<(), otf_typeset_tree::Error>(())
/// ```
pub fn element_at<'t>(
    styles: &[ComputedStyle],
    root: &Fragment,
    paths: &'t [NodePath],
    x: f32,
    y: f32,
) -> Option<Hit<'t>> {
    let looks = Looks(styles);
    let mut finder = Finder {
        looks,
        point: Point::new(f64::from(x), f64::from(y)),
        elements: paths.len(),
        around: Vec::new(),
        clips: 0,
        cut: None,
        found: None,
    };
    // Nothing the finder does fails.
    Walk { looks }.page(root, &mut finder).ok()?;
    let page = RoundRect {
        x: root.rect.x,
        y: root.rect.y,
        w: root.rect.width,
        h: root.rect.height,
        r: [0.0; 4],
    };
    let node = finder.found.filter(|_| page.contains(finder.point))?;
    paths.get(node).map(|path| Hit { node, path })
}

struct Finder<'p> {
    looks: Looks<'p>,
    point: Point,
    /// How many elements the tree has: the styles after theirs are of boxes
    /// layout made.
    elements: usize,
    /// The boxes on the way here.
    around: Vec<Around>,
    /// How many clips are around, and at which of them the point was cut off.
    clips: usize,
    cut: Option<usize>,
    /// The last element at the point.
    found: Option<usize>,
}

/// A box being gone through.
struct Around {
    /// The element it is, or is in.
    node: Option<usize>,
    /// The point is in it or in something it holds.
    found: bool,
    /// The point is in a box inside it.
    inside: bool,
}

impl Finder<'_> {
    /// Into a box of the element `node`, or of the one it is in.
    fn go_in(&mut self, node: Option<usize>) {
        self.around.push(Around {
            node: node.or(self.owner()),
            found: false,
            inside: false,
        });
    }

    /// Out of it.
    fn go_out(&mut self) {
        if self.around.pop().is_some_and(|a| a.found || a.inside)
            && let Some(around) = self.around.last_mut()
        {
            around.inside = true;
        }
    }

    /// `node` is at the point, over whatever was found before.
    fn find(&mut self, node: Option<usize>) {
        self.found = node;
        if let Some(around) = self.around.last_mut() {
            around.found = true;
        }
    }

    /// Where the point is in `space`; `None` if it is cut off, or `space`
    /// is flattened to nothing.
    fn point_in(&self, space: Affine) -> Option<Point> {
        if self.cut.is_some() {
            return None;
        }
        Some(space.inverse()?.transform_point(self.point))
    }

    /// The element of the box being gone through.
    fn owner(&self) -> Option<usize> {
        self.around.last().and_then(|a| a.node)
    }
}

impl Visitor for Finder<'_> {
    fn enter(&mut self, frag: &Fragment) -> Result<(), Error> {
        self.go_in(frag.node);
        Ok(())
    }

    fn leave(&mut self, _: &Fragment) {
        self.go_out();
    }

    fn enter_repeated(&mut self) {}

    fn leave_repeated(&mut self) {}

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
        self.go_in(None);
        Ok(())
    }

    fn close_group(&mut self) -> Result<(), Error> {
        self.go_out();
        Ok(())
    }

    fn push_clip(&mut self, clip: &RoundRect, space: Affine, _: BlendMode) -> Result<(), Error> {
        self.clips += 1;
        if self.cut.is_none() && !self.point_in(space).is_some_and(|p| clip.contains(p)) {
            self.cut = Some(self.clips);
        }
        Ok(())
    }

    fn pop_clip(&mut self) -> Result<(), Error> {
        if self.cut == Some(self.clips) {
            self.cut = None;
        }
        self.clips -= 1;
        Ok(())
    }

    fn own_box(&mut self, at: &Place<'_>) -> Result<(), Error> {
        let Some(p) = self.point_in(at.space) else {
            return Ok(());
        };
        // Where layout says: a table's row is where its cells are (a cell
        // from a row above that spans into it is not its), a cell goes on
        // to the middle of its collapsed borders, and a bullet has room
        // around it on its line.
        let row = matches!(
            self.looks.get(at.frag.style).display,
            Display::TableRow
                | Display::TableRowGroup
                | Display::TableHeaderGroup
                | Display::TableFooterGroup
        );
        let inside = if row || !at.frag.areas.is_empty() {
            at.frag.areas.iter().any(|a| {
                let area = RoundRect {
                    x: at.x + a.x,
                    y: at.y + a.y,
                    w: a.width,
                    h: a.height,
                    r: [0.0; 4],
                };
                area.contains(p)
            })
        } else {
            at.shape.contains(p)
        };
        if inside {
            self.find(self.owner());
        }
        Ok(())
    }

    fn replaced(&mut self, _: &Place<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn open_marker(&mut self, _: &Fragment, _: &Fragment) -> Result<(), Error> {
        Ok(())
    }

    fn close_marker(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn table_borders(&mut self, _: &[TableBorder], _: f32, _: f32, _: Affine) -> Result<(), Error> {
        Ok(())
    }

    fn inline_box(
        &mut self,
        _: &InlineBox,
        _: &Text,
        _: f32,
        _: f32,
        _: Affine,
    ) -> Result<(), Error> {
        // With the line each piece is on.
        Ok(())
    }

    /// Line by line, as browsers do: a line is over the one before it, and
    /// is the paragraph's wherever nothing on it is. So the padding of a link
    /// that reaches under the next line ends there.
    fn lines(
        &mut self,
        text: &Text,
        group: Option<usize>,
        x: f32,
        y: f32,
        space: Affine,
    ) -> Result<(), Error> {
        let Some(p) = self.point_in(space) else {
            return Ok(());
        };
        // The atomic inlines came first, and are over the lines and inline
        // boxes they are in.
        let atom = self.around.last().is_some_and(|a| a.inside);
        let blank = group.is_none() && !atom;
        for index in text.lines.clone() {
            let Some(line) = text.layout.lines.get(index) else {
                break;
            };
            let area = RoundRect {
                x: x + line.x,
                y: y + line.top,
                w: line.width,
                h: line.height,
                r: [0.0; 4],
            };
            if blank && area.contains(p) {
                self.find(self.owner());
            }
            for b in text.boxes.iter().filter(|b| b.group == group) {
                let style = self.looks.get(b.style);
                let hit = b.pieces.iter().any(|piece| {
                    let mut shape = piece_shape(style, b, piece);
                    shape.x += x;
                    shape.y += y;
                    piece.line == index && shape.contains(p)
                });
                if hit && !atom {
                    self.find(b.node.or(self.owner()));
                }
            }
            for run in &line.runs {
                let span = match run.span {
                    Some(i) => text.spans.get(i),
                    None => Some(&text.base),
                };
                let Some(span) = span.filter(|s| s.group == group && s.stack.is_some()) else {
                    continue;
                };
                let Some(from) = run.glyphs.first().map(|g| g.x) else {
                    continue;
                };
                let to = run.glyphs.last().map_or(from, |g| g.x + g.advance);
                let (above, below) = span.content_area(self.looks.get(span.style));
                let area = RoundRect {
                    x: x + span.offset.0 + from,
                    y: y + span.offset.1 + run.baseline - above,
                    w: to - from,
                    h: above + below,
                    r: [0.0; 4],
                };
                if area.contains(p) {
                    // A style after the elements' is of a box layout made.
                    let own = Some(span.style).filter(|s| *s < self.elements);
                    self.find(own.or(self.owner()));
                }
            }
        }
        Ok(())
    }
}
