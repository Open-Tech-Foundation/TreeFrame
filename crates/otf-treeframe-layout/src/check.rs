//! The checks layout makes that the tree, its computed styles and the fonts
//! decide, before anything is measured: so [`check`] can report them all,
//! and [`layout`](crate::layout) stops at the same first one.
//!
//! Building the box tree checks the structure (table parts, `align-top` and
//! `align-bottom` on inline boxes, mask images, SVG paint and paths). Then [`walk`] goes over the
//! boxes for what needs the whole inline formatting context or table:
//! `vertical-align` shifts `inline.rs` cannot place, the collapsed borders
//! of each table, masks on inline boxes, and whether text has a font to be set in.

use std::collections::HashMap;

use otf_treeframe_nodes::{Error, Node, NodePath, Segment, Tree};
use otf_treeframe_style::{
    ComputedStyle, Length, LengthAuto, LineHeight, Styles, VerticalAlign, WhiteSpace,
};

use crate::block::{Ctx, border, len};
use crate::boxtree::{BoxKind, BoxNode, Builder, InlineItem, Marker};
use crate::fonts::FontCache;
use crate::inline::font_px;
use crate::inline::keeps_spaces;
use crate::{Fonts, LayoutOptions};

/// Every problem [`layout`](crate::layout) would stop at before measuring
/// anything, in the order it meets them: the box tree's, in document
/// order, then the paragraphs' and tables'. An image or a field that
/// `options` refuses is reported and skipped.
///
/// Empty means layout gets to measuring.
pub fn check(
    tree: &Tree,
    styles: &Styles,
    fonts: &Fonts,
    options: &LayoutOptions<'_>,
) -> Vec<Error> {
    let mut builder = Builder::new(styles, options, None);
    builder.problems = Some(Vec::new());
    let root = builder.root(tree);
    let mut problems = builder.problems.take().unwrap_or_default();
    let root = match root {
        Ok(root) => root,
        Err(e) => {
            problems.push(e);
            return problems;
        }
    };
    let Some(root) = root else {
        return problems;
    };
    let langs = std::mem::take(&mut builder.langs);
    let anchors = std::mem::take(&mut builder.anchors);
    let styles = builder.styles;
    let ctx = Ctx::new(&styles, &langs, &anchors, FontCache::new(fonts, None));
    let paths = node_paths(tree);
    let _ = walk(&root, &ctx, &paths, &mut |e| {
        problems.push(e);
        Ok(())
    });
    problems
}

/// Each element's path, by its index in document order (text nodes have
/// none), as the box tree numbers them.
pub fn node_paths(tree: &Tree) -> Vec<NodePath> {
    struct Frame<'t> {
        children: &'t [Node],
        next: usize,
        counts: HashMap<&'t str, usize>,
        path: NodePath,
    }
    let mut out = Vec::new();
    let root = tree.root();
    let mut path = NodePath::new();
    path.push(Segment::root(root.name()).with_id(root.id()));
    let mut stack: Vec<Frame<'_>> = Vec::new();
    fn visit<'t>(node: &'t Node, path: NodePath, out: &mut Vec<NodePath>) -> Option<Frame<'t>> {
        match node {
            Node::Text(_) => None,
            Node::Element(e) => {
                out.push(path.clone());
                Some(Frame {
                    children: &e.children,
                    next: 0,
                    counts: HashMap::new(),
                    path,
                })
            }
            Node::Image(_) | Node::Vector(_) => {
                out.push(path);
                None
            }
        }
    }
    if let Some(frame) = visit(root, path, &mut out) {
        stack.push(frame);
    }
    while let Some(frame) = stack.last_mut() {
        let Some(child) = frame.children.get(frame.next) else {
            stack.pop();
            continue;
        };
        frame.next += 1;
        let count = frame.counts.entry(child.name()).or_insert(0);
        *count += 1;
        let mut path = frame.path.clone();
        path.push(Segment::child(child.name(), *count).with_id(child.id()));
        if let Some(frame) = visit(child, path, &mut out) {
            stack.push(frame);
        }
    }
    out
}

/// A baseline shift as `inline.rs` adds them up, as far as styles decide
/// it: `Unknown` is one that needs font metrics, and is never zero.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shift {
    Px(f32),
    Unknown,
    Middle,
}

fn shift_error(message: &'static str, gap: &str) -> Error {
    Error::unsupported(message).with_hint(otf_treeframe_style::gaps::layout_hint(gap))
}

/// The shift of a box styled `own` inside a scope shifted `parent`, styled
/// `parent_style`; `atom` for inline-blocks and images. The same rules as
/// `inline.rs`'s `shift`, which stays as a guard.
fn shift(
    parent: Shift,
    parent_style: &ComputedStyle,
    own: &ComputedStyle,
    atom: bool,
) -> Result<Shift, Error> {
    let parent_size = font_px(parent_style);
    let by = match &own.vertical_align {
        VerticalAlign::Baseline | VerticalAlign::Top | VerticalAlign::Bottom => return Ok(parent),
        VerticalAlign::Middle => {
            return match parent {
                Shift::Px(0.0) => Ok(Shift::Middle),
                _ => Err(shift_error(
                    "align-middle inside a shifted inline box",
                    "nested align-middle",
                )),
            };
        }
        VerticalAlign::Sub => Shift::Px(-(parent_size / 5.0 + 1.0)),
        VerticalAlign::Super => Shift::Px(parent_size / 3.0 + 1.0),
        VerticalAlign::Length(shift) if shift.has_percent() => {
            let size = font_px(own);
            match &own.line_height {
                LineHeight::Number(n) => Shift::Px(shift.at(n * size)),
                LineHeight::Length(l) => Shift::Px(shift.at(len(l, 0.0))),
                // The font's content area: never zero.
                LineHeight::Normal if *shift == Length::Percent(0.0) => Shift::Px(0.0),
                LineHeight::Normal => Shift::Unknown,
            }
        }
        VerticalAlign::Length(l) => Shift::Px(len(l, 0.0)),
        VerticalAlign::TextTop | VerticalAlign::TextBottom => {
            if !atom {
                return Err(shift_error(
                    "align-text-top and align-text-bottom on inline text (images and inline \
                     blocks can take them)",
                    "align-text-top",
                ));
            }
            Shift::Unknown
        }
    };
    match (parent, by) {
        (Shift::Middle, _) => Err(shift_error(
            "vertical-align inside an align-middle inline box",
            "nested align-middle",
        )),
        (Shift::Px(a), Shift::Px(b)) => Ok(Shift::Px(a + b)),
        _ => Ok(Shift::Unknown),
    }
}

/// Whether text in `style` gives a paragraph content, as `inline.rs` sees
/// it after collapsing white space.
fn is_content(text: &str, style: &ComputedStyle) -> bool {
    if keeps_spaces(style.white_space) {
        return !text.is_empty();
    }
    let keeps_breaks = !matches!(style.white_space, WhiteSpace::Normal | WhiteSpace::Nowrap);
    text.chars()
        .any(|c| !c.is_whitespace() || (keeps_breaks && matches!(c, '\n' | '\t')))
}

/// Whether an inline box has room at its sides, which makes a line even with
/// nothing in it.
fn has_edges(style: &ComputedStyle) -> bool {
    let margin = |m| match m {
        LengthAuto::Length(l) => l != Length::ZERO,
        LengthAuto::Auto => false,
    };
    margin(style.margin_left.clone())
        || margin(style.margin_right.clone())
        || style.padding_left != Length::ZERO
        || style.padding_right != Length::ZERO
        || border(style).horizontal() > 0.0
}

/// Goes over the boxes in document order, giving each problem to
/// `report`; stops when `report` returns an error. Text that needs a font
/// when there is none is reported once, for the whole document.
pub(crate) fn walk(
    root: &BoxNode,
    ctx: &Ctx<'_, '_>,
    paths: &[NodePath],
    report: &mut dyn FnMut(Error) -> Result<(), Error>,
) -> Result<(), Error> {
    let no_fonts = ctx.fonts.is_empty();
    let mut needs_fonts = false;
    let at = |e: Error, node: Option<usize>| match node.and_then(|n| paths.get(n)) {
        Some(path) if e.path().is_none() => e.at(path),
        _ => e,
    };
    let mut stack: Vec<&BoxNode> = vec![root];
    while let Some(b) = stack.pop() {
        let mut children: Vec<&BoxNode> = Vec::new();
        if let Some(Marker::Text(marker)) = b.marker.as_deref() {
            children.push(marker);
        }
        match &b.kind {
            BoxKind::Flow(boxes)
            | BoxKind::Flex(boxes)
            | BoxKind::Grid(boxes)
            | BoxKind::TableGroup(boxes) => children.extend(boxes),
            BoxKind::Table(boxes) => {
                if let Err(e) = ctx.check_table(b) {
                    report(at(e, b.node))?;
                }
                children.extend(boxes);
            }
            BoxKind::TableRow(cells) => children.extend(cells.iter().map(|(c, _)| c)),
            BoxKind::Image { .. } => {}
            BoxKind::Inline(items) => {
                // The paragraph's scopes: (style, shift), innermost last.
                let mut open: Vec<(usize, Shift, Option<usize>)> = Vec::new();
                let mut content = false;
                for item in items {
                    let (scope_style, scope_shift) = open
                        .last()
                        .map_or((b.style, Shift::Px(0.0)), |(s, sh, _)| (*s, *sh));
                    let parent_style = ctx.style(scope_style);
                    match item {
                        InlineItem::Text { text, style, .. } => {
                            content |= is_content(text, ctx.style(*style));
                        }
                        InlineItem::Break { .. } => content = true,
                        InlineItem::Open { style, node, .. } => {
                            let own = ctx.style(*style);
                            content |= has_edges(own);
                            if !own.mask_image.is_empty() {
                                let e = Error::unsupported("a mask on an inline element")
                                    .with_subject("mask-image")
                                    .with_hint(otf_treeframe_style::gaps::layout_hint(
                                        "mask-* on inline text",
                                    ));
                                report(at(e, Some(*node)))?;
                            }
                            let next = match shift(scope_shift, parent_style, own, false) {
                                Ok(next) => next,
                                Err(e) => {
                                    report(at(e, Some(*node)))?;
                                    Shift::Px(0.0)
                                }
                            };
                            open.push((*style, next, Some(*node)));
                        }
                        InlineItem::Close => {
                            open.pop();
                        }
                        InlineItem::Atomic(atom) => {
                            content = true;
                            if let Err(e) =
                                shift(scope_shift, parent_style, ctx.style(atom.style), true)
                            {
                                report(at(e, atom.node))?;
                            }
                            children.push(atom);
                        }
                        InlineItem::OutOfFlow(other) => {
                            content = true;
                            if open
                                .iter()
                                .any(|(s, _, _)| crate::inline::grouped(ctx.style(*s)))
                            {
                                let e = Error::unsupported(
                                    "an absolute or fixed box in an inline element with \
                                     opacity, blending, isolation or a filter",
                                )
                                .with_hint(
                                    otf_treeframe_style::gaps::layout_hint(
                                        "absolute box in a grouped inline element",
                                    ),
                                );
                                report(at(e, other.node))?;
                            }
                            children.push(other);
                        }
                    }
                }
                needs_fonts |= content;
            }
        }
        // Document order: the first child is taken next.
        stack.extend(children.into_iter().rev());
    }
    if no_fonts && needs_fonts {
        report(Error::invalid(
            "no fonts: text needs at least one font in the render options (or the \
             bundled-fonts feature)",
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(align: VerticalAlign) -> ComputedStyle {
        let mut s = ComputedStyle::initial();
        s.vertical_align = align;
        s
    }

    #[test]
    fn shifts_follow_inline_rules() {
        let base = style(VerticalAlign::Baseline);
        let zero = Shift::Px(0.0);
        assert_eq!(
            shift(zero, &base, &style(VerticalAlign::Middle), false),
            Ok(Shift::Middle)
        );
        // `middle` inside a raised box, anything inside `middle`.
        let raised = shift(zero, &base, &style(VerticalAlign::Super), false).unwrap();
        assert!(matches!(raised, Shift::Px(px) if px > 0.0));
        assert!(shift(raised, &base, &style(VerticalAlign::Middle), false).is_err());
        assert!(shift(Shift::Middle, &base, &style(VerticalAlign::Sub), false).is_err());
        assert_eq!(
            shift(Shift::Middle, &base, &style(VerticalAlign::Baseline), false),
            Ok(Shift::Middle)
        );
        // Lengths that cancel out leave the baseline where it was.
        let up = shift(
            zero,
            &base,
            &style(VerticalAlign::Length(Length::Px(2.0))),
            false,
        )
        .unwrap();
        let back = shift(
            up,
            &base,
            &style(VerticalAlign::Length(Length::Px(-2.0))),
            false,
        )
        .unwrap();
        assert_eq!(
            shift(back, &base, &style(VerticalAlign::Middle), false),
            Ok(Shift::Middle)
        );
        // `text-top`: atoms only; its shift needs the font.
        assert!(shift(zero, &base, &style(VerticalAlign::TextTop), false).is_err());
        assert_eq!(
            shift(zero, &base, &style(VerticalAlign::TextTop), true),
            Ok(Shift::Unknown)
        );
        assert!(shift(Shift::Unknown, &base, &style(VerticalAlign::Middle), true).is_err());
    }

    #[test]
    fn content_is_what_survives_collapsing() {
        let normal = ComputedStyle::initial();
        let mut pre = ComputedStyle::initial();
        pre.white_space = WhiteSpace::Pre;
        assert!(!is_content(" \n\t ", &normal));
        assert!(is_content(" a ", &normal));
        assert!(is_content("\n", &pre));
        // Chrome gives a `pre` of nothing but spaces a line.
        assert!(is_content("   ", &pre));
        assert!(!is_content("", &pre));
    }

    #[test]
    fn paths_count_elements_in_document_order() {
        let tree = Tree::from_json(
            br##"{"type": "div", "children": [{"type": "#text", "text": "a"}, {"type": "p", "id": "x",
                "children": [{"type": "span"}]}, {"type": "p"}, {"type": "img", "src": "k"}]}"##,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let paths: Vec<String> = node_paths(&tree).iter().map(ToString::to_string).collect();
        assert_eq!(
            paths,
            [
                "div",
                "div > p#x",
                "div > p#x > span[1]",
                "div > p[2]",
                "div > img[1]"
            ]
        );
    }
}
