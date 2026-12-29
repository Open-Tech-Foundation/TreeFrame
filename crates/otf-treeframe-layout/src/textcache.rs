//! Paragraphs as Fonts laid them out, and the fonts matched for them, kept
//! from one layout to the next.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use otf_fonts::{
    Atom, InlineBox, Layout, LayoutError, LayoutOptions, LineHeight, OverflowWrap, Span, SpanStyle,
    WhiteSpace, WordBreak, layout_spans,
};

use crate::fonts::{Kept, Stack};
use crate::inline::Shift;

/// Text kept from one layout to the next
/// ([`LayoutOptions::text_cache`](crate::LayoutOptions::text_cache)): the
/// fonts matched for it, and each paragraph laid out. The result is the same
/// with it as without.
///
/// It holds what the last layout used, no more, and starts again when the
/// fonts change. A clone starts empty. Two layouts at the same time may share
/// one; the text of one of them is kept.
#[derive(Default)]
pub struct TextCache(Mutex<Kept>);

impl TextCache {
    /// An empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// What is kept, leaving nothing: no lock is held during a layout.
    pub(crate) fn take(&self) -> Kept {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn put(&self, kept: Kept) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = kept;
    }
}

impl Clone for TextCache {
    fn clone(&self) -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TextCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextCache").finish_non_exhaustive()
    }
}

/// All that a paragraph's layout depends on but its text: Fonts is given
/// nothing else ([`Setting::lay_out`]), so equal ones lay out the same.
#[derive(PartialEq)]
pub(crate) struct Setting {
    pub base: TextStyle,
    pub spans: Vec<TextPart>,
    pub boxes: Vec<InlineBox>,
    pub options: LayoutOptions,
}

/// The style of some text.
#[derive(Clone)]
pub(crate) struct TextStyle {
    pub stack: Arc<Stack>,
    pub size: f32,
    pub line_height: LineHeight,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    /// What a span has of its own; the base goes by the options.
    pub own: Option<OwnStyle>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct OwnStyle {
    pub white_space: WhiteSpace,
    pub word_break: WordBreak,
    pub overflow_wrap: OverflowWrap,
    pub shift: Shift,
    pub language: Option<String>,
}

impl PartialEq for TextStyle {
    fn eq(&self, other: &Self) -> bool {
        // There is one stack for each set of faces (`FontCache`), and one
        // in use here is not dropped.
        Arc::ptr_eq(&self.stack, &other.stack)
            && self.size == other.size
            && self.line_height == other.line_height
            && self.letter_spacing == other.letter_spacing
            && self.word_spacing == other.word_spacing
            && self.own == other.own
    }
}

impl TextStyle {
    fn to_fonts(&self) -> SpanStyle<'_> {
        let mut style = SpanStyle::new(&self.stack.shapers, self.size)
            .line_height(self.line_height)
            .letter_spacing(self.letter_spacing)
            .word_spacing(self.word_spacing);
        if let Some(own) = &self.own {
            style = style
                .white_space(own.white_space)
                .word_break(own.word_break)
                .overflow_wrap(own.overflow_wrap)
                .baseline_shift(own.shift.to_fonts());
            style.language = own.language.as_deref();
        }
        style
    }
}

/// A stretch of the text.
#[derive(PartialEq)]
pub(crate) enum TextPart {
    Text {
        range: Range<usize>,
        style: TextStyle,
        /// It is a control that [`crate::inline`] put there.
        control: bool,
    },
    /// Something placed in the line as one character.
    Object {
        range: Range<usize>,
        width: f32,
        ascent: f32,
        descent: f32,
        shift: Shift,
    },
}

impl TextPart {
    fn to_fonts(&self) -> Span<'_> {
        match self {
            Self::Text {
                range,
                style,
                control,
            } => Span::text(range.clone(), style.to_fonts()).inserted_controls(*control),
            Self::Object {
                range,
                width,
                ascent,
                descent,
                shift,
            } => {
                let atom = Atom::new(*width, *ascent, *descent).baseline_shift(shift.to_fonts());
                Span::atom(range.clone(), atom)
            }
        }
    }
}

impl Setting {
    fn lay_out(&self, text: &str) -> Result<Layout, LayoutError> {
        let spans: Vec<Span<'_>> = (self.spans.iter().zip(0..))
            .map(|(part, i)| part.to_fonts().tag(i))
            .collect();
        let base = self.base.to_fonts();
        layout_spans(text, &base, &spans, &self.boxes, &self.options)
    }
}

/// A paragraph laid out.
struct Entry {
    setting: Setting,
    layout: Arc<Layout>,
    used: bool,
}

/// The paragraphs laid out, by their text.
#[derive(Default)]
pub(crate) struct Paragraphs(HashMap<String, Vec<Entry>>);

impl Paragraphs {
    /// `text` laid out in `setting`: as before, or now.
    pub(crate) fn get(&mut self, text: &str, setting: Setting) -> Result<Arc<Layout>, LayoutError> {
        let found = (self.0.get_mut(text))
            .and_then(|entries| entries.iter_mut().find(|e| e.setting == setting));
        if let Some(entry) = found {
            entry.used = true;
            return Ok(entry.layout.clone());
        }
        let layout = Arc::new(setting.lay_out(text)?);
        self.0.entry(text.to_owned()).or_default().push(Entry {
            setting,
            layout: layout.clone(),
            used: true,
        });
        Ok(layout)
    }

    /// Drops what no one asked for since the last time.
    pub(crate) fn sweep(&mut self) {
        self.0.retain(|_, entries| {
            entries.retain_mut(|e| std::mem::take(&mut e.used));
            !entries.is_empty()
        });
    }
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod tests {
    #![allow(clippy::unwrap_used)]

    use otf_treeframe_style::ComputedStyle;

    use super::*;
    use crate::Fonts;
    use crate::fonts::FontCache;

    /// `text` in a layout of its own, `width` px wide.
    fn lay(fonts: &Fonts, cache: Option<&TextCache>, text: &str, width: f32) -> Arc<Layout> {
        let mut with = FontCache::new(fonts, cache);
        let base = TextStyle {
            stack: with.stack(&ComputedStyle::initial(), text).unwrap(),
            size: 16.0,
            line_height: LineHeight::Normal,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            own: None,
        };
        let mut options = LayoutOptions::new(16.0);
        options.width = Some(width);
        let setting = Setting {
            spans: vec![TextPart::Text {
                range: 0..text.len(),
                style: base.clone(),
                control: false,
            }],
            base,
            boxes: Vec::new(),
            options,
        };
        with.paragraph(text, setting).unwrap()
    }

    #[test]
    fn text_is_laid_out_again_only_when_something_changed() {
        let (mut fonts, cache) = (Fonts::new(), TextCache::new());
        let first = lay(&fonts, Some(&cache), "one two", 90.0);
        let again = lay(&fonts, Some(&cache), "one two", 90.0);
        assert!(Arc::ptr_eq(&first, &again));
        // The same fonts under another name are the same.
        let same = lay(&fonts.clone(), Some(&cache), "one two", 90.0);
        assert!(Arc::ptr_eq(&first, &same));
        // Another width, then the first again: only the last layout's is kept.
        let narrow = lay(&fonts, Some(&cache), "one two", 30.0);
        assert_eq!((first.lines.len(), narrow.lines.len()), (1, 2));
        let back = lay(&fonts, Some(&cache), "one two", 90.0);
        assert!(!Arc::ptr_eq(&first, &back));
        assert_eq!(first, back);
        // Other fonts, if only by how they are set up.
        fonts.set_generic("serif", &["none"]);
        let other = lay(&fonts, Some(&cache), "one two", 90.0);
        assert!(!Arc::ptr_eq(&back, &other));
        // A clone has none of it, and no cache keeps nothing.
        let cloned = lay(&fonts, Some(&cache.clone()), "one two", 90.0);
        assert!(!Arc::ptr_eq(&other, &cloned));
        assert_eq!(*lay(&fonts, None, "one two", 90.0), *other);
    }

    #[test]
    fn what_the_last_layout_did_not_use_is_dropped() {
        let (fonts, cache) = (Fonts::new(), TextCache::new());
        for i in 0..50 {
            lay(&fonts, Some(&cache), &format!("row {i}"), 90.0);
        }
        let kept = cache.take();
        assert_eq!(kept.sizes(), [1, 1, 1]);
        // The next layout uses nothing.
        cache.put(kept);
        drop(FontCache::new(&fonts, Some(&cache)));
        assert_eq!(cache.take().sizes(), [0, 0, 0]);
    }
}
