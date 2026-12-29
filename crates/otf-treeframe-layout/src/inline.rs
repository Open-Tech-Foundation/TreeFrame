//! Inline layout: one paragraph of text, inline boxes and atomic inlines,
//! set by Fonts' rich-text layout.

use std::rc::Rc;

use crate::case::Stretch;
use otf_fonts::{
    Align, Atom, BaselineShift, DecorationBreak, Direction, InlineBox as FontBox, InlineEdge,
    LayoutOptions, LineHeight as FontLineHeight, OverflowWrap as FontOverflowWrap, Span, SpanStyle,
    WhiteSpace as FontWhiteSpace, WordBreak as FontWordBreak, layout_spans,
};
use otf_treeframe_nodes::{Error, Limit};
use otf_treeframe_style::{
    BoxDecorationBreak, ComputedStyle, Direction as CssDirection, Length, LineClamp, LineHeight,
    Overflow, OverflowWrap, TextAlign, TextOverflow, TextTransform, VerticalAlign, WhiteSpace,
    WordBreak,
};

use crate::block::{Ctx, Sizing, border, len, padding};
use crate::boxtree::{BoxKind, InlineItem};
use crate::fonts::Stack;
use crate::fragment::{
    Content, Field, Fragment, InlineBox, InlineGroup, InlinePiece, Rect, SpanDecoration, Text,
    TextSpan,
};

const OBJECT: char = '\u{FFFC}';

/// The controls CSS gives an isolated inline box (CSS Writing Modes 4
/// §2.4.2): one before its text, by its direction, and one after.
const LRI: char = '\u{2066}';
const RLI: char = '\u{2067}';
const PDI: char = '\u{2069}';

/// A bidi control this module put in a paragraph's text: it draws nothing.
pub(crate) fn is_isolate_control(c: char) -> bool {
    matches!(c, LRI | RLI | PDI)
}

/// A character this module put in a paragraph's text, a bidi control or what
/// stands for an object.
pub(crate) fn draws_nothing(c: char) -> bool {
    c == OBJECT || is_isolate_control(c)
}

/// A laid-out paragraph.
pub(crate) struct Para {
    pub height: f32,
    pub width: f32,
    pub text: Option<Box<Text>>,
    pub children: Vec<Fragment>,
    pub first_baseline: Option<f32>,
    pub last_baseline: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
enum SpanKind {
    Text,
    /// A bidi control this module put there for an element's `dir`.
    Control,
    /// An atomic inline: index into the paragraph's laid-out atoms.
    Atomic(usize),
    /// Where an absolutely positioned box sits among the text.
    Static(usize),
}

/// How far a span's baseline sits above the line's (CSS `vertical-align`,
/// added up through the inline boxes around it).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shift {
    Px(f32),
    /// `middle`, in an otherwise unshifted box.
    Middle,
}

impl Shift {
    const NONE: Self = Self::Px(0.0);

    fn raised(self, by: f32) -> Result<Self, Error> {
        match self {
            Self::Px(px) => Ok(Self::Px(px + by)),
            Self::Middle => Err(Error::unsupported(
                "vertical-align inside an align-middle inline box",
            )
            .with_hint(otf_treeframe_style::gaps::layout_hint(
                "nested align-middle",
            ))),
        }
    }

    fn to_fonts(self) -> BaselineShift {
        match self {
            Self::Px(0.0) => BaselineShift::Baseline,
            Self::Px(px) => BaselineShift::Length(px),
            Self::Middle => BaselineShift::Middle,
        }
    }
}

struct SpanSpec {
    range: std::ops::Range<usize>,
    style: usize,
    kind: SpanKind,
    width: f32,
    ascent: f32,
    descent: f32,
    shift: Shift,
    /// The relative offset of the inline boxes around it, for painting.
    offset: (f32, f32),
    /// The group it paints in.
    group: Option<usize>,
    decorations: Vec<SpanDecoration>,
    /// The text node it starts in.
    text: Option<usize>,
}

/// Whether an inline element paints as one: what makes a box a stacking
/// context and an inline element can have.
pub(crate) fn grouped(style: &ComputedStyle) -> bool {
    style.opacity < 1.0
        || style.mix_blend_mode != otf_treeframe_style::BlendMode::Normal
        || style.isolation != otf_treeframe_style::Isolation::Auto
        || !style.filter.is_empty()
}

/// An inline box (a non-atomic inline element) in the paragraph.
struct Elem {
    style: usize,
    node: usize,
    start: InlineEdge,
    end: InlineEdge,
    shift: Shift,
    offset: (f32, f32),
    group: Option<usize>,
    /// The inline box around it, in the paragraph's.
    parent: Option<usize>,
    spans: std::ops::Range<usize>,
    /// Its text is isolated: a control follows it.
    isolated: bool,
    /// Its text, in the paragraph's.
    range: std::ops::Range<usize>,
}

/// The innermost open inline box's context.
#[derive(Clone, Copy)]
struct Scope {
    style: usize,
    shift: Shift,
    offset: (f32, f32),
    group: Option<usize>,
}

/// An atomic inline, laid out.
struct AtomBox<'b> {
    frag: Option<Fragment>,
    margin_left: f32,
    margin_top: f32,
    offset: (f32, f32),
    group: Option<usize>,
    pending: Vec<crate::block::Pending<'b>>,
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// Lays out inline content `width` wide (`None`: never wrap). With
    /// `measure`, atomic inlines take their intrinsic widths and nothing is
    /// kept but the size.
    pub(crate) fn paragraph(
        &mut self,
        container: usize,
        items: &'b [InlineItem],
        width: Option<f32>,
        measure: bool,
    ) -> Result<Para, Error> {
        let cstyle = self.style(container);
        let mut text = String::new();
        let mut fields: Vec<Field> = Vec::new();
        let mut specs: Vec<SpanSpec> = Vec::new();
        let mut elems: Vec<Elem> = Vec::new();
        let mut groups: Vec<InlineGroup> = Vec::new();
        // Open inline boxes, as indices into `elems`.
        let mut open: Vec<usize> = Vec::new();
        // An inline box started or ended since the last span.
        let mut boundary = false;
        let mut atoms: Vec<AtomBox> = Vec::new();
        let mut last_space = true;
        let base_decorations = self.decorations.clone();
        let root = Scope {
            style: container,
            shift: Shift::NONE,
            offset: (0.0, 0.0),
            group: None,
        };
        let scope_of = |open: &[usize], elems: &[Elem]| -> Scope {
            open.last()
                .and_then(|&i| elems.get(i))
                .map_or(root, |e| Scope {
                    style: e.style,
                    shift: e.shift,
                    offset: e.offset,
                    group: e.group,
                })
        };
        let decorations_now = |open: &[usize], elems: &[Elem], styles: &[ComputedStyle]| {
            let mut d = base_decorations.clone();
            for e in open.iter().filter_map(|&i| elems.get(i)) {
                if let Some(s) = styles.get(e.style) {
                    if s.text_decoration_line.underline {
                        d.push(SpanDecoration {
                            underline: true,
                            style: e.style,
                        });
                    }
                    if s.text_decoration_line.line_through {
                        d.push(SpanDecoration {
                            underline: false,
                            style: e.style,
                        });
                    }
                }
            }
            d
        };
        let avail = width.unwrap_or(0.0);
        for item in items {
            match item {
                InlineItem::Text {
                    text: raw,
                    style,
                    field,
                    number,
                } => {
                    let s = self.style(*style);
                    let piece = collapse(raw, s.white_space, &mut last_space);
                    if piece.is_empty() {
                        continue;
                    }
                    let start = text.len();
                    text.push_str(&piece);
                    if let Some(field) = field {
                        fields.push(Field {
                            name: field.name.clone(),
                            number: field.number,
                            range: start..text.len(),
                        });
                    }
                    let decorations = decorations_now(&open, &elems, self.styles);
                    let scope = scope_of(&open, &elems);
                    match specs.last_mut() {
                        Some(last)
                            if last.kind == SpanKind::Text
                                && last.style == *style
                                && last.range.end == start
                                && last.decorations == decorations
                                && !boundary =>
                        {
                            last.range.end = text.len();
                        }
                        _ => specs.push(SpanSpec {
                            range: start..text.len(),
                            style: *style,
                            kind: SpanKind::Text,
                            width: 0.0,
                            ascent: 0.0,
                            descent: 0.0,
                            shift: scope.shift,
                            offset: scope.offset,
                            group: scope.group,
                            decorations,
                            text: *number,
                        }),
                    }
                    boundary = false;
                }
                InlineItem::Break { style } => {
                    let start = text.len();
                    text.push('\n');
                    last_space = true;
                    let scope = scope_of(&open, &elems);
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: *style,
                        kind: SpanKind::Text,
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                        shift: scope.shift,
                        offset: scope.offset,
                        group: scope.group,
                        decorations: Vec::new(),
                        text: None,
                    });
                }
                InlineItem::Open {
                    style,
                    node,
                    isolate,
                } => {
                    let parent = scope_of(&open, &elems);
                    let s = self.style(*style);
                    let edge = |margin, border: f32, padding: f32| {
                        InlineEdge::new(len(margin_px(margin), avail), border, padding)
                    };
                    let (bord, pad) = (border(s), padding(s, avail));
                    let left = edge(s.margin_left, bord.left, pad.left);
                    let right = edge(s.margin_right, bord.right, pad.right);
                    let (start, end) = match s.direction {
                        CssDirection::Ltr => (left, right),
                        CssDirection::Rtl => (right, left),
                    };
                    let shift = self.shift(parent, *style, None)?;
                    let (dx, dy) = crate::block::relative_offset(s, avail, None);
                    if let Some(direction) = isolate {
                        let control = match direction {
                            CssDirection::Ltr => LRI,
                            CssDirection::Rtl => RLI,
                        };
                        push_control(&mut text, &mut specs, control, parent);
                    }
                    let group = if grouped(s) {
                        groups.push(InlineGroup {
                            style: *style,
                            parent: parent.group,
                        });
                        Some(groups.len() - 1)
                    } else {
                        parent.group
                    };
                    elems.push(Elem {
                        group,
                        parent: open.last().copied(),
                        isolated: isolate.is_some(),
                        style: *style,
                        node: *node,
                        start,
                        end,
                        shift,
                        offset: (parent.offset.0 + dx, parent.offset.1 + dy),
                        spans: specs.len()..specs.len(),
                        range: text.len()..text.len(),
                    });
                    open.push(elems.len() - 1);
                    boundary = true;
                }
                InlineItem::Close => {
                    let Some(i) = open.pop() else { continue };
                    boundary = true;
                    if let Some(e) = elems.get_mut(i) {
                        e.spans.end = specs.len();
                        e.range.end = text.len();
                    }
                    if elems.get(i).is_some_and(|e| e.isolated) {
                        let scope = scope_of(&open, &elems);
                        push_control(&mut text, &mut specs, PDI, scope);
                    }
                }
                InlineItem::Atomic(b) => {
                    last_space = false;
                    let scope = scope_of(&open, &elems);
                    let (w, ascent, descent, shift, atom) = if measure {
                        let (min, max) = self.intrinsic(b)?;
                        let s = self.style(b.style);
                        let m = len(margin_px(s.margin_left), 0.0)
                            + len(margin_px(s.margin_right), 0.0);
                        let w = if width == Some(0.0) { min } else { max };
                        (
                            w + m,
                            0.0,
                            0.0,
                            Shift::NONE,
                            AtomBox {
                                frag: None,
                                margin_left: 0.0,
                                margin_top: 0.0,
                                offset: (0.0, 0.0),
                                group: None,
                                pending: Vec::new(),
                            },
                        )
                    } else {
                        let sizing = Sizing {
                            shrink: true,
                            bfc: true,
                            ..Sizing::default()
                        };
                        let mut laid = self.layout(b, avail, None, sizing)?;
                        let pending = std::mem::take(&mut laid.pending);
                        let h = laid.frag.rect.height;
                        let s = self.style(b.style);
                        let baseline = match (&b.kind, s.overflow) {
                            (BoxKind::Image { .. }, _) | (_, Overflow::Hidden) => None,
                            _ => laid.last_baseline,
                        };
                        let above = laid.margin.top + baseline.unwrap_or(h + laid.margin.bottom);
                        let total = laid.margin.top + h + laid.margin.bottom;
                        let w = laid.margin.left + laid.frag.rect.width + laid.margin.right;
                        let shift = self.shift(scope, b.style, Some((above, total)))?;
                        (
                            w,
                            above,
                            (total - above).max(0.0),
                            shift,
                            AtomBox {
                                margin_left: laid.margin.left,
                                margin_top: laid.margin.top,
                                offset: scope.offset,
                                group: scope.group,
                                frag: Some(laid.frag),
                                pending,
                            },
                        )
                    };
                    atoms.push(atom);
                    let start = text.len();
                    text.push(OBJECT);
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: b.style,
                        kind: SpanKind::Atomic(atoms.len() - 1),
                        width: w,
                        ascent,
                        descent,
                        shift,
                        offset: scope.offset,
                        group: scope.group,
                        decorations: Vec::new(),
                        text: None,
                    });
                }
                InlineItem::OutOfFlow(b) => {
                    if measure {
                        continue;
                    }
                    let id = self.defer(b);
                    let scope = scope_of(&open, &elems);
                    let start = text.len();
                    text.push(OBJECT);
                    specs.push(SpanSpec {
                        range: start..text.len(),
                        style: b.style,
                        kind: SpanKind::Static(id),
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                        shift: Shift::NONE,
                        offset: scope.offset,
                        group: scope.group,
                        decorations: Vec::new(),
                        text: None,
                    });
                }
            }
        }

        self.transform(&mut text, &mut specs, &mut elems, &mut fields);

        let has_content = !atoms.is_empty()
            || specs.iter().any(|s| matches!(s.kind, SpanKind::Static(_)))
            || text
                .chars()
                .any(|c| c != ' ' && !draws_nothing(c))
            // Kept spaces, and inline boxes with room at their sides, make a
            // line too (CSS 2 §9.4.2).
            || specs.iter().any(|s| {
                let kept = text.get(s.range.clone()).is_some_and(|t| t.starts_with(' '));
                kept && keeps_spaces(self.style(s.style).white_space)
            })
            || elems
                .iter()
                .any(|e| !e.start.is_empty() || !e.end.is_empty());
        if !has_content {
            return Ok(Para {
                height: 0.0,
                width: 0.0,
                text: None,
                children: Vec::new(),
                first_baseline: None,
                last_baseline: None,
            });
        }

        // Fonts: one stack per span style, the paragraph's for the base.
        let mut stacks: Vec<Option<Rc<Stack>>> = Vec::with_capacity(specs.len());
        for spec in &specs {
            stacks.push(match spec.kind {
                SpanKind::Text | SpanKind::Control => Some(
                    self.fonts
                        .stack(self.style(spec.style), &text)
                        .map_err(|e| self.err(e))?,
                ),
                _ => None,
            });
        }
        let base_stack = self.fonts.stack(cstyle, &text).map_err(|e| self.err(e))?;
        let base_size = font_px(cstyle);
        let base = SpanStyle::new(&base_stack.shapers, base_size)
            .line_height(line_height(cstyle.line_height))
            .letter_spacing(len(cstyle.letter_spacing, base_size))
            .word_spacing(len(cstyle.word_spacing, base_size));
        // Breaks inside words that `break-word` allows do not make content
        // narrower (CSS Text 3 §5.5).
        let breaks = |s: &ComputedStyle| match measure {
            true => FontOverflowWrap::Normal,
            false => overflow_wrap(s.overflow_wrap),
        };
        let mut spans = Vec::with_capacity(specs.len());
        for (i, (spec, stack)) in specs.iter().zip(&stacks).enumerate() {
            let tag = u32::try_from(i).unwrap_or(u32::MAX);
            let span = match stack {
                Some(stack) => {
                    let s = self.style(spec.style);
                    let size = font_px(s);
                    let mut style = SpanStyle::new(&stack.shapers, size)
                        .line_height(line_height(s.line_height))
                        .letter_spacing(len(s.letter_spacing, size))
                        .word_spacing(len(s.word_spacing, size))
                        .white_space(white_space(s.white_space))
                        .word_break(word_break(s.word_break))
                        .overflow_wrap(breaks(s))
                        .baseline_shift(spec.shift.to_fonts());
                    style.language = self.lang(spec.style);
                    Span::text(spec.range.clone(), style)
                }
                None => Span::atom(
                    spec.range.clone(),
                    Atom::new(spec.width, spec.ascent, spec.descent)
                        .baseline_shift(spec.shift.to_fonts()),
                ),
            }
            .tag(tag)
            .inserted_controls(spec.kind == SpanKind::Control);
            spans.push(span);
        }
        // The inline boxes that take room, draw, have an area to report or a
        // `white-space` of their own, and which of `elems` each is.
        let mut boxed = Vec::new();
        let mut boxes: Vec<FontBox> = Vec::new();
        for (i, e) in elems.iter().enumerate() {
            let s = self.style(e.style);
            let around = e
                .parent
                .and_then(|p| elems.get(p))
                .map_or(container, |p| p.style);
            let own_space = s.white_space != self.style(around).white_space;
            if !e.start.is_empty()
                || !e.end.is_empty()
                || own_space
                || self.boxed(e, &specs, avail)
                || self.anchors.contains(&e.node)
            {
                let decoration = match s.box_decoration_break {
                    BoxDecorationBreak::Slice => DecorationBreak::Slice,
                    BoxDecorationBreak::Clone => DecorationBreak::Clone,
                };
                let mut b = FontBox::new(e.range.clone())
                    .edges(e.start, e.end)
                    .direction(direction(s.direction))
                    .decoration_break(decoration);
                if own_space {
                    b = b.white_space(white_space(s.white_space));
                }
                if e.range.is_empty() {
                    // Its range does not say which boxes it is in.
                    let mut up = e.parent;
                    while let Some(p) = up {
                        if let Ok(at) = boxed.binary_search(&p) {
                            b = b.inside(at);
                            break;
                        }
                        up = elems.get(p).and_then(|p| p.parent);
                    }
                }
                boxed.push(i);
                boxes.push(b);
            }
        }
        let mut options = options(cstyle, self.lang(container), width, base_size);
        options.overflow_wrap = breaks(cstyle);
        options.max_work = self.max_text_work;
        let mut layout = layout_spans(&text, &base, &spans, &boxes, &options)
            .map_err(|e| self.err(refused(e)))?;
        drop(spans);
        self.round_normal_lines(&mut layout, &specs, &stacks, cstyle, &base_stack);
        if elems.iter().any(|e| e.isolated) {
            // The controls did their work; nothing is drawn for them.
            for run in layout.lines.iter_mut().flat_map(|l| &mut l.runs) {
                run.glyphs.retain(|g| {
                    let at = text.get(g.cluster as usize..).unwrap_or_default();
                    !at.chars().next().is_some_and(is_isolate_control)
                });
            }
        }

        let height = layout.height;
        let block_width = layout.width;
        let first_baseline = layout.lines.first().map(|l| l.baseline);
        let last_baseline = layout.lines.last().map(|l| l.baseline);
        let mut children = Vec::new();
        if !measure {
            // Place atomic inlines and find absolute boxes' static positions.
            let mut atoms: Vec<Option<AtomBox>> = atoms.into_iter().map(Some).collect();
            for line in &layout.lines {
                for placed in &line.atoms {
                    let Some(spec) = specs.get(placed.span) else {
                        continue;
                    };
                    match spec.kind {
                        SpanKind::Atomic(i) => {
                            if let Some(Some(atom)) = atoms.get_mut(i).map(Option::take)
                                && let Some(mut frag) = atom.frag
                            {
                                self.adopt(atom.pending);
                                let x = placed.x + atom.margin_left;
                                let y = placed.baseline - placed.ascent + atom.margin_top;
                                let (dx, dy) = crate::block::relative_offset(
                                    self.style(spec.style),
                                    avail,
                                    None,
                                );
                                frag.rect.x = x + dx + atom.offset.0;
                                frag.rect.y = y + dy + atom.offset.1;
                                frag.group = atom.group;
                                children.push(frag);
                            }
                        }
                        SpanKind::Static(id) => {
                            let mut placeholder = Fragment::new(
                                spec.style,
                                None,
                                Rect::new(placed.x, line.top, 0.0, 0.0),
                            );
                            placeholder.content = Content::Placeholder(id);
                            children.push(placeholder);
                        }
                        _ => {}
                    }
                }
            }
        }
        let text = if measure {
            None
        } else {
            let mut boxes = Vec::new();
            for (index, &i) in boxed.iter().enumerate() {
                let Some(e) = elems.get(i) else { continue };
                if !self.boxed(e, &specs, avail) && !self.anchors.contains(&e.node) {
                    continue;
                }
                let s = self.style(e.style);
                let stack = self.fonts.stack(s, "").map_err(|e| self.err(e))?;
                let (ascent, descent) = text_area(&stack, font_px(s), s);
                boxes.push(InlineBox {
                    style: e.style,
                    node: Some(e.node),
                    spans: e.spans.clone(),
                    ascent,
                    descent,
                    padding: padding(s, avail),
                    border: border(s),
                    offset: e.offset,
                    group: e.group,
                    rtl: cstyle.direction == CssDirection::Rtl,
                    pieces: pieces(index, e, &specs, &layout),
                });
            }
            let span_info = specs
                .iter()
                .zip(stacks)
                .map(|(spec, stack)| TextSpan {
                    style: spec.style,
                    size: font_px(self.style(spec.style)),
                    stack,
                    decorations: spec.decorations.clone(),
                    text: spec.text,
                    offset: spec.offset,
                    group: spec.group,
                })
                .collect();
            let layout_lines = layout.lines.len();
            Some(Box::new(Text {
                x: 0.0,
                y: 0.0,
                layout,
                text,
                base: TextSpan {
                    style: container,
                    stack: Some(base_stack),
                    size: base_size,
                    decorations: Vec::new(),
                    offset: (0.0, 0.0),
                    group: None,
                    text: None,
                },
                spans: span_info,
                boxes,
                groups,
                lines: 0..layout_lines,
                fields,
            }))
        };
        Ok(Para {
            height,
            width: block_width,
            text,
            children,
            first_baseline,
            last_baseline,
        })
    }

    /// Applies `text-transform` to a paragraph's text, and moves the ranges
    /// into it to match.
    fn transform(
        &self,
        text: &mut String,
        specs: &mut [SpanSpec],
        elems: &mut [Elem],
        fields: &mut [Field],
    ) {
        let transform = |s: &SpanSpec| match s.kind {
            SpanKind::Text => self.style(s.style).text_transform,
            _ => TextTransform::None,
        };
        if specs.iter().all(|s| transform(s) == TextTransform::None) {
            return;
        }
        let stretches: Vec<Stretch<'_>> = specs
            .iter()
            .map(|s| Stretch {
                range: s.range.clone(),
                transform: transform(s),
                lang: self.lang(s.style),
                transparent: matches!(s.kind, SpanKind::Static(_)),
            })
            .collect();
        let marks: Vec<usize> = fields
            .iter()
            .flat_map(|p| [p.range.start, p.range.end])
            .collect();
        let cased = crate::case::transform(text, &stretches, &marks);
        drop(stretches);
        for s in specs {
            s.range = cased.range(&s.range);
        }
        for e in elems {
            e.range = cased.range(&e.range);
        }
        for p in fields {
            p.range = cased.range(&p.range);
        }
        *text = cased.text;
    }

    /// Sets the lines holding `line-height: normal` text again, with each
    /// font's metrics in whole pixels ([`normal_metrics`]); Fonts keeps the
    /// fractions. Lines with a set line height only move with those above.
    ///
    /// The line box is CSS 2 §10.8.1's, as Fonts builds it: the strut, then
    /// each run's box and each atom's, at the shift Fonts gave it. Under
    /// `normal`, a fallback font brings a box of its own (Chromium's
    /// `InlineBoxState::AccumulateUsedFonts`).
    fn round_normal_lines(
        &self,
        layout: &mut otf_fonts::Layout,
        specs: &[SpanSpec],
        stacks: &[Option<Rc<Stack>>],
        base: &ComputedStyle,
        base_stack: &Stack,
    ) {
        let style_of = |span: Option<usize>| {
            span.and_then(|i| Some((self.style(specs.get(i)?.style), stacks.get(i)?.as_deref()?)))
                .unwrap_or((base, base_stack))
        };
        let mut moved = 0.0f32;
        for line in &mut layout.lines {
            let mut texts = vec![(base, base_stack, 0, 0.0)];
            for run in &line.runs {
                let (style, stack) = style_of(run.span);
                let raise = line.baseline - run.baseline;
                texts.push((style, stack, 0, raise));
                if run.font != 0 {
                    texts.push((style, stack, run.font, raise));
                }
            }
            if line.runs.is_empty() && line.atoms.is_empty() {
                // An empty line takes the style of the span it is in.
                let at = line.range.start;
                let span = specs
                    .iter()
                    .position(|s| s.range.contains(&at))
                    .or_else(|| specs.len().checked_sub(1));
                let (style, stack) = style_of(span);
                texts.push((style, stack, 0, 0.0));
            }
            let is_normal = |s: &ComputedStyle| s.line_height == LineHeight::Normal;
            let (by, height) = if texts.iter().any(|(s, ..)| is_normal(s)) {
                let (mut above, mut below) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
                for (style, stack, font, raise) in texts {
                    let size = font_px(style);
                    let (up, down) = if is_normal(style) {
                        normal_metrics(stack, font, size).line_box()
                    } else {
                        // Fallback fonts do not change a set line height.
                        let (a, d) = content_area(stack, size);
                        let height = normal_or(style, a + d);
                        let up = (height - (a + d)) / 2.0 + a;
                        (up, height - up)
                    };
                    above = above.max(up + raise);
                    below = below.max(down - raise);
                }
                for atom in &line.atoms {
                    let raise = line.baseline - atom.baseline;
                    above = above.max(atom.ascent + raise);
                    below = below.max(atom.descent - raise);
                }
                (line.top + moved + above - line.baseline, above + below)
            } else {
                (moved, line.height)
            };
            if by != 0.0 {
                line.baseline += by;
                for run in &mut line.runs {
                    run.baseline += by;
                    for glyph in &mut run.glyphs {
                        glyph.y += by;
                    }
                }
                for atom in &mut line.atoms {
                    atom.baseline += by;
                }
            }
            line.top += moved;
            moved += height - line.height;
            line.height = height;
        }
        layout.height += moved;
    }

    /// Whether an inline box is more than its text: it draws something of
    /// its own, or has padding or holds an atomic inline, whose surroundings
    /// are its to a pointer.
    fn boxed(&self, e: &Elem, specs: &[SpanSpec], avail: f32) -> bool {
        let pad = padding(self.style(e.style), avail);
        self.painted(e.style)
            || pad.horizontal() + pad.vertical() > 0.0
            || specs
                .get(e.spans.clone())
                .is_some_and(|held| held.iter().any(|s| matches!(s.kind, SpanKind::Atomic(_))))
    }

    /// Whether an inline box draws anything of its own.
    fn painted(&self, style: usize) -> bool {
        let s = self.style(style);
        let bord = border(s);
        !s.background_color.is_transparent()
            || !s.box_shadow.is_empty()
            || !matches!(
                s.background_image,
                otf_treeframe_style::BackgroundImage::None
            )
            || bord.horizontal() + bord.vertical() > 0.0
    }

    /// The baseline shift of element `own` inside `parent` (CSS 2
    /// §10.8.1): `sub` and `super` by Chromium's offsets from the parent's
    /// font size, lengths, and percentages of the element's own line
    /// height, all from the parent's baseline; `middle` for Fonts to
    /// place. An atomic inline passes its height above its baseline and
    /// its margin box's height, for `text-top` and `text-bottom`. `top`
    /// and `bottom` are refused when the box tree is built.
    fn shift(
        &mut self,
        parent: Scope,
        own: usize,
        atom: Option<(f32, f32)>,
    ) -> Result<Shift, Error> {
        let align = self.style(own).vertical_align;
        let parent_style = self.style(parent.style);
        let parent_size = font_px(parent_style);
        let by = match align {
            VerticalAlign::Baseline | VerticalAlign::Top | VerticalAlign::Bottom => {
                return Ok(parent.shift);
            }
            VerticalAlign::Middle => {
                return match parent.shift {
                    Shift::Px(0.0) => Ok(Shift::Middle),
                    _ => Err(
                        Error::unsupported("align-middle inside a shifted inline box").with_hint(
                            otf_treeframe_style::gaps::layout_hint("nested align-middle"),
                        ),
                    ),
                };
            }
            VerticalAlign::Sub => -(parent_size / 5.0 + 1.0),
            VerticalAlign::Super => parent_size / 3.0 + 1.0,
            VerticalAlign::Length(Length::Percent(p)) => {
                let s = self.style(own);
                let size = font_px(s);
                let line_height = match s.line_height {
                    LineHeight::Number(n) => n * size,
                    LineHeight::Length(l) => len(l, 0.0),
                    LineHeight::Normal => {
                        let stack = self.fonts.stack(s, "").map_err(|e| self.err(e))?;
                        normal_metrics(&stack, 0, size).line_spacing()
                    }
                };
                p / 100.0 * line_height
            }
            VerticalAlign::Length(l) => len(l, 0.0),
            VerticalAlign::TextTop | VerticalAlign::TextBottom => {
                let Some((above, total)) = atom else {
                    return Err(Error::unsupported(
                        "align-text-top and align-text-bottom on inline text \
                         (images and inline blocks can take them)",
                    )
                    .with_hint(otf_treeframe_style::gaps::layout_hint("align-text-top")));
                };
                let stack = self
                    .fonts
                    .stack(parent_style, "")
                    .map_err(|e| self.err(e))?;
                let (a, d) = content_area(&stack, parent_size);
                if align == VerticalAlign::TextTop {
                    a - above
                } else {
                    (total - above) - d
                }
            }
        };
        parent.shift.raised(by)
    }
}

/// Adds a bidi control to the text, in a span of its own in `scope`.
/// The error for text Fonts does not lay out.
fn refused(error: otf_fonts::LayoutError) -> Error {
    match error {
        otf_fonts::LayoutError::TooMuchWork { max } => {
            let max = usize::try_from(max).unwrap_or(usize::MAX);
            Error::limit_exceeded(Limit::TextWork, max).with_hint(
                otf_treeframe_style::gaps::layout_hint("a paragraph too large"),
            )
        }
        other => Error::invalid(format!("text layout: {other}")),
    }
}

fn push_control(text: &mut String, specs: &mut Vec<SpanSpec>, control: char, scope: Scope) {
    let start = text.len();
    text.push(control);
    specs.push(SpanSpec {
        range: start..text.len(),
        style: scope.style,
        kind: SpanKind::Control,
        width: 0.0,
        ascent: 0.0,
        descent: 0.0,
        shift: scope.shift,
        offset: scope.offset,
        group: scope.group,
        decorations: Vec::new(),
        text: None,
    });
}

/// The pieces of the inline box Fonts numbers `index`: its border box on
/// each line that shows some of it, one for each stretch bidi reordering
/// leaves it in.
fn pieces(
    index: usize,
    elem: &Elem,
    specs: &[SpanSpec],
    layout: &otf_fonts::Layout,
) -> Vec<InlinePiece> {
    let mut out = Vec::new();
    for (li, line) in layout.lines.iter().enumerate() {
        let mut fragments = line.boxes.iter().filter(|b| b.index == index).peekable();
        if fragments.peek().is_none() {
            continue;
        }
        // The box's own text says where its baseline is, else the first
        // text inside it, else its shift.
        let mut baseline = None;
        for run in &line.runs {
            let Some(span) = run.span.filter(|s| elem.spans.contains(s)) else {
                continue;
            };
            if specs.get(span).is_some_and(|s| s.style == elem.style) || baseline.is_none() {
                baseline = Some(run.baseline);
            }
        }
        let baseline = baseline.unwrap_or(match elem.shift {
            Shift::Px(px) => line.baseline - px,
            Shift::Middle => line.baseline,
        });
        for fragment in fragments {
            let extent = fragment.border_box();
            out.push(InlinePiece {
                line: li,
                x: extent.start,
                width: (extent.end - extent.start).max(0.0),
                baseline,
                left: fragment.left.is_some(),
                right: fragment.right.is_some(),
            });
        }
    }
    out
}

/// A margin as a length; `auto` is 0 on inline boxes.
fn margin_px(margin: otf_treeframe_style::LengthAuto) -> otf_treeframe_style::Length {
    match margin {
        otf_treeframe_style::LengthAuto::Length(l) => l,
        otf_treeframe_style::LengthAuto::Auto => otf_treeframe_style::Length::ZERO,
    }
}

pub(crate) fn font_px(style: &ComputedStyle) -> f32 {
    match style.font_size {
        otf_treeframe_style::Length::Px(px) if px > 0.0 && px.is_finite() => px,
        _ => 16.0,
    }
}

fn line_height(value: LineHeight) -> FontLineHeight {
    match value {
        LineHeight::Normal => FontLineHeight::Normal,
        LineHeight::Number(n) => FontLineHeight::Relative(n.max(0.0)),
        LineHeight::Length(l) => FontLineHeight::Fixed(len(l, 0.0).max(0.0)),
    }
}

/// A style's line height in px, `normal` being `normal` px.
pub(crate) fn normal_or(style: &ComputedStyle, normal: f32) -> f32 {
    match style.line_height {
        LineHeight::Normal => normal,
        LineHeight::Number(n) => n.max(0.0) * font_px(style),
        LineHeight::Length(l) => len(l, 0.0).max(0.0),
    }
}

/// The advance of a space in a stack's first font at `size`.
pub(crate) fn space(stack: &Stack, size: f32) -> f32 {
    stack
        .faces
        .first()
        .and_then(|f| {
            let font = f.font.instance(size, &f.variations).ok()?;
            font.advance(f.font.glyph_id(' ')?)
        })
        .unwrap_or(0.25 * size)
}

/// A font's vertical metrics in whole CSS px, for `line-height: normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NormalMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
}

impl NormalMetrics {
    /// The metrics rounded each on its own, as Chromium does:
    /// `FontMetrics::AscentDescentWithHacks` rounds the ascent and descent
    /// (blink/renderer/platform/fonts/font_metrics.cc), and
    /// `SimpleFontData::PlatformInit` sets the line spacing to
    /// `lroundf(ascent) + lroundf(descent) + lroundf(line_gap)`
    /// (simple_font_data.cc); read at commit 18c9d6d8 of 2026-12-22.
    ///
    /// Left out: on Linux and Android, with subpixel positioning, Chromium
    /// moves 1 px from the ascent to a descent that was rounded down. The
    /// line stays as tall, and other platforms do not do it.
    pub fn new(ascent: f32, descent: f32, line_gap: f32) -> Self {
        Self {
            ascent: ascent.round(),
            descent: descent.round(),
            line_gap: line_gap.round(),
        }
    }

    /// The height of a line of this font alone.
    pub fn line_spacing(self) -> f32 {
        self.ascent + self.descent + self.line_gap
    }

    /// How far its line box reaches above and below the baseline: the line
    /// gap goes half above, in whole pixels, and the rest below
    /// (Chromium's `CalculateLeadingSpace`,
    /// blink/renderer/core/layout/inline/line_utils.cc).
    pub fn line_box(self) -> (f32, f32) {
        let above = self.ascent + (self.line_gap / 2.0).floor();
        (above, self.line_spacing() - above)
    }
}

/// The [`NormalMetrics`] of a stack's `font`-th font at `size`.
pub(crate) fn normal_metrics(stack: &Stack, font: usize, size: f32) -> NormalMetrics {
    stack
        .faces
        .get(font)
        .and_then(|f| f.font.metrics(size).ok())
        .map_or_else(
            || NormalMetrics::new(0.8 * size, 0.2 * size, 0.0),
            |m| NormalMetrics::new(m.ascent, -m.descent, m.line_gap),
        )
}

impl TextSpan {
    /// How far its content area reaches above and below its baseline: its
    /// first font's ascent and descent, whatever fonts its glyphs came from,
    /// as browsers have it. `style` is its [`style`](Self::style).
    pub fn content_area(&self, style: &ComputedStyle) -> (f32, f32) {
        match &self.stack {
            Some(stack) => text_area(stack, self.size, style),
            None => (0.0, 0.0),
        }
    }
}

/// The content area of text of `style`: whole pixels where its lines are.
fn text_area(stack: &Stack, size: f32, style: &ComputedStyle) -> (f32, f32) {
    if style.line_height == LineHeight::Normal {
        let m = normal_metrics(stack, 0, size);
        (m.ascent, m.descent)
    } else {
        content_area(stack, size)
    }
}

/// The ascent and descent of a stack's first font at `size`: an inline box's
/// content area.
pub(crate) fn content_area(stack: &Stack, size: f32) -> (f32, f32) {
    stack
        .faces
        .first()
        .and_then(|f| f.font.metrics(size).ok())
        .map_or((0.8 * size, 0.2 * size), |m| (m.ascent, -m.descent))
}

fn align(value: TextAlign) -> Align {
    match value {
        TextAlign::Start => Align::Start,
        TextAlign::End => Align::End,
        TextAlign::Left => Align::Left,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
        TextAlign::Justify => Align::Justify,
    }
}

fn direction(value: CssDirection) -> Direction {
    match value {
        CssDirection::Ltr => Direction::LeftToRight,
        CssDirection::Rtl => Direction::RightToLeft,
    }
}

fn white_space(value: WhiteSpace) -> FontWhiteSpace {
    match value {
        WhiteSpace::Normal => FontWhiteSpace::Normal,
        WhiteSpace::Nowrap => FontWhiteSpace::NoWrap,
        WhiteSpace::Pre => FontWhiteSpace::Pre,
        WhiteSpace::PreLine => FontWhiteSpace::PreLine,
        WhiteSpace::PreWrap => FontWhiteSpace::PreWrap,
        WhiteSpace::BreakSpaces => FontWhiteSpace::BreakSpaces,
    }
}

fn word_break(value: WordBreak) -> FontWordBreak {
    match value {
        WordBreak::Normal => FontWordBreak::Normal,
        WordBreak::BreakAll => FontWordBreak::BreakAll,
        WordBreak::KeepAll => FontWordBreak::KeepAll,
    }
}

fn overflow_wrap(value: OverflowWrap) -> FontOverflowWrap {
    match value {
        OverflowWrap::Normal => FontOverflowWrap::Normal,
        OverflowWrap::BreakWord => FontOverflowWrap::BreakWord,
    }
}

/// The paragraph's layout options from its block's style.
fn options(
    style: &ComputedStyle,
    lang: Option<&str>,
    width: Option<f32>,
    size: f32,
) -> LayoutOptions {
    let mut options = LayoutOptions::new(size);
    // The block's CSS `direction`, which `dir` sets (`dir="auto"` is
    // resolved by then). Never first-strong detection: a paragraph that
    // starts in Hebrew under `dir="ltr"` is still left to right, as in
    // browsers.
    options.shape.direction = Some(direction(style.direction));
    options.shape.language = lang.map(str::to_owned);
    options.width = width;
    options.align = align(style.text_align);
    options.align_last = style.text_align_last.map(align);
    options.line_height = line_height(style.line_height);
    options.white_space = white_space(style.white_space);
    options.overflow_wrap = overflow_wrap(style.overflow_wrap);
    options.word_break = word_break(style.word_break);
    options.ellipsis = None;
    if let LineClamp::Lines(n) = style.line_clamp {
        options.max_lines = Some(n as usize);
        options.ellipsis = Some("…".to_owned());
    }
    if matches!(style.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre)
        && style.text_overflow == TextOverflow::Ellipsis
        && style.overflow != Overflow::Visible
    {
        options.ellipsis = Some("…".to_owned());
    }
    options
}

/// Whether spaces are kept as they are.
pub(crate) fn keeps_spaces(white_space: WhiteSpace) -> bool {
    matches!(
        white_space,
        WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces
    )
}

/// White-space processing (CSS Text 3 §4), for one piece of text;
/// `last_space` carries across pieces.
fn collapse(raw: &str, white_space: WhiteSpace, last_space: &mut bool) -> String {
    let mut out = String::with_capacity(raw.len());
    let keep_spaces = keeps_spaces(white_space);
    let keep_newlines = keep_spaces || white_space == WhiteSpace::PreLine;
    for c in raw.chars() {
        let c = if c == '\r' { '\n' } else { c };
        if keep_spaces {
            // Only a space that collapses takes in the one after it, and a
            // line starts with none.
            *last_space = c == '\n';
            out.push(c);
        } else if c == '\n' && keep_newlines {
            // Spaces before a kept newline go.
            while out.ends_with(' ') {
                out.pop();
            }
            *last_space = true;
            out.push('\n');
        } else if matches!(c, ' ' | '\t' | '\n') {
            if !std::mem::replace(last_space, true) {
                out.push(' ');
            }
        } else {
            *last_space = false;
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pieces: &[(&str, WhiteSpace)]) -> String {
        let mut last = true;
        pieces
            .iter()
            .map(|(t, w)| collapse(t, *w, &mut last))
            .collect()
    }

    #[test]
    fn white_space_collapses_across_pieces() {
        let n = WhiteSpace::Normal;
        assert_eq!(run(&[("  a \n\t b ", n), ("  c", n)]), "a b c");
        assert_eq!(run(&[("a  \n b", WhiteSpace::PreLine)]), "a\nb");
        assert_eq!(run(&[(" a  b ", WhiteSpace::Pre)]), " a  b ");
        // A kept space does not take in the next one; a kept break does.
        assert_eq!(
            run(&[("a ", n), ("b", WhiteSpace::Pre), (" c", n)]),
            "a b c"
        );
        assert_eq!(run(&[("a ", WhiteSpace::Pre), (" c", n)]), "a  c");
        assert_eq!(run(&[("a\n", WhiteSpace::Pre), (" c", n)]), "a\nc");
    }
}
