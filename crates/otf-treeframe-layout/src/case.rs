//! `text-transform` (CSS Text 3 §2.1), over a whole paragraph: ICU's case
//! mappings, each stretch of text in its own language, with a word that
//! crosses elements read as one word. (Chrome maps each element's text by
//! itself: a final sigma, or Dutch `ij`, cut by a `<span>` comes out wrong
//! there.)

use std::borrow::Cow;
use std::ops::Range;

use icu_casemap::CaseMapper;
use icu_casemap::options::{LeadingAdjustment, TitlecaseOptions, TrailingCase};
use icu_locale_core::{LanguageIdentifier, langid};
use otf_treeframe_style::TextTransform;

/// A stretch of text with one transform and language.
pub(crate) struct Stretch<'a> {
    pub range: Range<usize>,
    pub transform: TextTransform,
    pub lang: Option<&'a str>,
    /// It is there for layout only (an empty element's edges): the text on
    /// either side reads on as if it were not.
    pub transparent: bool,
}

/// Text after its transforms, and where the old offsets went.
pub(crate) struct Cased {
    pub text: String,
    /// The start of each cut in the old text and in the new, in order.
    cuts: Vec<(usize, usize)>,
}

impl Cased {
    /// Where an old offset, which must be one of the cuts, is now.
    pub(crate) fn at(&self, old: usize) -> usize {
        match self.cuts.binary_search_by_key(&old, |c| c.0) {
            Ok(i) => self.cuts.get(i).map_or(self.text.len(), |c| c.1),
            Err(_) => self.text.len(),
        }
    }

    pub(crate) fn range(&self, old: &Range<usize>) -> Range<usize> {
        self.at(old.start)..self.at(old.end)
    }
}

/// How far around a stretch a word is read, in characters: beyond any word
/// that is one, and a bound on the work for text with no spaces.
const REACH: usize = 64;

/// Stands for a stretch its mapping leaves empty (an accent alone in a
/// `<span>`, which Greek capitals drop): layout needs some text there.
/// WORD JOINER draws nothing and allows no line break.
const NOTHING: char = '\u{2060}';

/// The languages with case rules of their own that look past one character.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rules {
    Plain,
    /// Accents belong to the letter before them: `lt`, `tr`, `az`.
    Accents,
    Greek,
}

/// Applies each stretch's transform. `stretches` tile `text`; `marks` are
/// other offsets inside them to follow.
pub(crate) fn transform(text: &str, stretches: &[Stretch<'_>], marks: &[usize]) -> Cased {
    // The text as it reads, without what is there for layout only.
    let mut plain = String::with_capacity(text.len());
    let mut starts = Vec::with_capacity(stretches.len());
    for s in stretches {
        starts.push(plain.len());
        if !s.transparent {
            plain.push_str(text.get(s.range.clone()).unwrap_or_default());
        }
    }
    let titles = titles(&plain, stretches, &starts);

    let mut marks = marks.to_vec();
    marks.sort_unstable();
    let mut marks = marks.into_iter().peekable();
    let mut out = String::with_capacity(text.len() + 8);
    let mut cuts = Vec::with_capacity(stretches.len() + 1);
    let mut titles = titles.into_iter().peekable();
    for (i, (s, &start)) in stretches.iter().zip(&starts).enumerate() {
        let same = |other: Option<&Stretch<'_>>| {
            other.is_some_and(|o| o.transform == s.transform && o.lang == s.lang)
        };
        let joined = Joined {
            before: same(i.checked_sub(1).and_then(|i| stretches.get(i))),
            after: same(stretches.get(i + 1)),
        };
        // Cut at the marks inside it, all with the same rules.
        let mut from = s.range.start;
        while from < s.range.end {
            while marks.next_if(|m| *m <= from).is_some() {}
            let to = marks
                .peek()
                .copied()
                .filter(|m| *m < s.range.end && text.is_char_boundary(*m))
                .unwrap_or(s.range.end);
            cuts.push((from, out.len()));
            let old = text.get(from..to).unwrap_or_default();
            let at = start + (from - s.range.start);
            let piece = at..at + old.len();
            let joined = Joined {
                before: from > s.range.start || joined.before,
                after: to < s.range.end || joined.after,
            };
            let new = match s.transform {
                _ if s.transparent => Cow::Borrowed(old),
                TextTransform::None => Cow::Borrowed(old),
                TextTransform::Uppercase => map(&plain, piece, true, s.lang, joined),
                TextTransform::Lowercase => map(&plain, piece, false, s.lang, joined),
                TextTransform::Capitalize => {
                    let mut new = String::with_capacity(old.len() + 1);
                    let mut done = piece.start;
                    while titles.next_if(|t| t.range.start < piece.start).is_some() {}
                    while let Some(t) = titles.next_if(|t| t.range.start < piece.end) {
                        new.push_str(plain.get(done..t.range.start).unwrap_or_default());
                        new.push_str(&t.text);
                        done = t.range.end.min(piece.end);
                    }
                    new.push_str(plain.get(done..piece.end).unwrap_or_default());
                    Cow::Owned(new)
                }
            };
            if new.is_empty() && !old.is_empty() {
                out.push(NOTHING);
            } else {
                out.push_str(&new);
            }
            from = to;
        }
    }
    cuts.push((text.len(), out.len()));
    Cased { text: out, cuts }
}

fn language(lang: Option<&str>) -> LanguageIdentifier {
    let Some(lang) = lang else {
        return LanguageIdentifier::UNKNOWN;
    };
    // The mappings depend on the language alone; the rest of the tag may
    // hold extensions an identifier has no place for.
    let primary = lang.split('-').next().unwrap_or_default();
    LanguageIdentifier::try_from_str(primary).unwrap_or(LanguageIdentifier::UNKNOWN)
}

fn rules(id: &LanguageIdentifier) -> Rules {
    if *id == langid!("el") {
        Rules::Greek
    } else if [langid!("lt"), langid!("tr"), langid!("az")].contains(id) {
        Rules::Accents
    } else {
        Rules::Plain
    }
}

/// Whether the text next to a piece has the same transform and language.
#[derive(Clone, Copy)]
struct Joined {
    before: bool,
    after: bool,
}

/// `piece` of `plain` in upper or lower case, mapped as part of the words
/// it cuts.
fn map<'a>(
    plain: &'a str,
    piece: Range<usize>,
    upper: bool,
    lang: Option<&str>,
    joined: Joined,
) -> Cow<'a, str> {
    let id = language(lang);
    let rules = rules(&id);
    let mapper = CaseMapper::new();
    let run = |s: &'a str| {
        if upper {
            mapper.uppercase_to_string(s, &id)
        } else {
            mapper.lowercase_to_string(s, &id)
        }
    };
    let before = plain.get(..piece.start).unwrap_or_default();
    let after = plain.get(piece.end..).unwrap_or_default();
    let reach_before: usize = before
        .chars()
        .rev()
        .take(REACH)
        .take_while(|c| !c.is_whitespace())
        .map(char::len_utf8)
        .sum();
    let reach_after: usize = after
        .chars()
        .take(REACH)
        .take_while(|c| !c.is_whitespace())
        .map(char::len_utf8)
        .sum();
    let window = piece.start - reach_before..piece.end + reach_after;
    let whole = run(plain.get(window.clone()).unwrap_or_default());

    // How much of the mapped window comes from before a cut. Mappings that
    // look past a letter and its accents keep its length (final sigma), but
    // for one: Greek `ή` as a word keeps its accent, so a cut inside a word
    // is measured with a letter after it.
    let length_before = |cut: usize, joined: bool| -> usize {
        let mut cut = cut;
        if joined && rules != Rules::Plain {
            // The accents after the cut go with their letter.
            let rest = plain.get(cut..window.end).unwrap_or_default();
            cut += rest
                .chars()
                .take_while(|c| is_mark(*c))
                .map(char::len_utf8)
                .sum::<usize>();
        }
        if cut <= window.start {
            return 0;
        }
        if cut >= window.end {
            return whole.len();
        }
        let head = plain.get(window.start..cut).unwrap_or_default();
        let in_word = plain
            .get(cut..)
            .and_then(|s| s.chars().next())
            .is_some_and(char::is_alphabetic);
        if upper && rules == Rules::Greek && in_word {
            mapper
                .uppercase_to_string(&format!("{head}x"), &id)
                .len()
                .saturating_sub(1)
        } else {
            run(head).len()
        }
    };
    let from = length_before(piece.start, joined.before);
    let to = length_before(piece.end, joined.after);
    if from == 0 && to == whole.len() {
        return whole;
    }
    match whole.get(from..to) {
        Some(part) => Cow::Owned(part.to_owned()),
        // Not reached by the rules above; the piece by itself is close.
        None => run(plain.get(piece).unwrap_or_default()),
    }
}

/// What a letter at a word's start becomes.
struct Title {
    range: Range<usize>,
    text: String,
}

/// The letters `capitalize` changes, in order: the first of every word
/// (both of Dutch `ij`), where the word starts in a stretch with it.
fn titles(plain: &str, stretches: &[Stretch<'_>], starts: &[usize]) -> Vec<Title> {
    let mut out = Vec::new();
    if !stretches
        .iter()
        .any(|s| s.transform == TextTransform::Capitalize)
    {
        return out;
    }
    let options = {
        let mut o = TitlecaseOptions::default();
        o.leading_adjustment = Some(LeadingAdjustment::None);
        o.trailing_case = Some(TrailingCase::Unchanged);
        o
    };
    let mut in_word = false;
    let mut stretch = 0;
    for (i, c) in plain.char_indices() {
        while starts.get(stretch + 1).is_some_and(|s| *s <= i) {
            stretch += 1;
        }
        let starts_word = match word_part(c) {
            WordPart::Letter => !std::mem::replace(&mut in_word, true) && c.is_alphabetic(),
            WordPart::Extends => false,
            WordPart::Break => {
                in_word = false;
                false
            }
        };
        let Some(s) = stretches
            .get(stretch)
            .filter(|s| starts_word && s.transform == TextTransform::Capitalize)
        else {
            continue;
        };
        // Enough for a letter, its accents and a second one.
        let rest = plain.get(i..).unwrap_or_default();
        let len: usize = rest.chars().take(8).map(char::len_utf8).sum();
        let word = rest.get(..len).unwrap_or_default();
        let id = language(s.lang);
        let title =
            CaseMapper::new().titlecase_segment_with_only_case_data_to_string(word, &id, options);
        let same: usize = word
            .chars()
            .rev()
            .zip(title.chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum();
        let (old, new) = (
            word.get(..word.len() - same).unwrap_or_default(),
            title.get(..title.len() - same).unwrap_or_default(),
        );
        if old.chars().count() == new.chars().count() {
            // Letter by letter: Dutch `ij` may lie in two elements.
            let mut at = i;
            for (a, b) in old.chars().zip(new.chars()) {
                out.push(Title {
                    range: at..at + a.len_utf8(),
                    text: b.to_string(),
                });
                at += a.len_utf8();
            }
        } else if !old.is_empty() {
            out.push(Title {
                range: i..i + old.len(),
                text: new.to_owned(),
            });
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WordPart {
    Letter,
    /// Goes on with the word before it, if there is one.
    Extends,
    Break,
}

/// Where words start for `capitalize`, as Chrome has it: an apostrophe or
/// underscore does not end a word (`don't`, `foo_bar`), other punctuation
/// does (`big-world`, `example.com`), and scripts written without spaces
/// are not part of the words beside them.
fn word_part(c: char) -> WordPart {
    match c {
        '\'' | '\u{2019}' | '_' => WordPart::Extends,
        c if is_mark(c) => WordPart::Extends,
        // Thai, Lao, Myanmar, Khmer, kana and ideographs.
        '\u{0E00}'..='\u{0EFF}'
        | '\u{1000}'..='\u{109F}'
        | '\u{1780}'..='\u{17FF}'
        | '\u{3040}'..='\u{30FF}'
        | '\u{3400}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{3FFFF}' => WordPart::Break,
        c if c.is_alphanumeric() => WordPart::Letter,
        _ => WordPart::Break,
    }
}

/// Combining accents, and format characters that do not show.
fn is_mark(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}'
        | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}'
        | '\u{FE20}'..='\u{FE2F}'
        | '\u{00AD}'
        | '\u{200C}'..='\u{200F}'
        | '\u{2060}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextTransform::{Capitalize, Lowercase, None as Plain, Uppercase};

    /// The pieces after their transforms, `|` between them.
    fn cased(pieces: &[(&str, TextTransform, &str)]) -> String {
        let text: String = pieces.iter().map(|p| p.0).collect();
        let mut at = 0;
        let stretches: Vec<Stretch<'_>> = pieces
            .iter()
            .map(|(s, transform, lang)| {
                let range = at..at + s.len();
                at = range.end;
                Stretch {
                    range,
                    transform: *transform,
                    lang: Some(*lang).filter(|l| !l.is_empty()),
                    transparent: *s == "\u{FFFC}",
                }
            })
            .collect();
        let out = transform(&text, &stretches, &[]);
        let parts: Vec<&str> = stretches
            .iter()
            .map(|s| &out.text[out.range(&s.range)])
            .collect();
        assert_eq!(parts.concat(), out.text, "the pieces tile the text");
        parts.join("|")
    }

    fn one(s: &str, transform: TextTransform, lang: &str) -> String {
        cased(&[(s, transform, lang)])
    }

    #[test]
    fn turkish_and_azerbaijani_i() {
        for lang in ["tr", "az", "az-Latn-AZ", "TR", "tr-u-co-standard"] {
            assert_eq!(one("istanbul ılık", Uppercase, lang), "İSTANBUL ILIK");
            assert_eq!(one("ISPARTA İZMİR", Lowercase, lang), "ısparta izmir");
            assert_eq!(one("il ıs", Capitalize, lang), "İl Is");
            assert_eq!(one("I\u{307}", Lowercase, lang), "i");
        }
        assert_eq!(one("istanbul", Uppercase, "en"), "ISTANBUL");
        assert_eq!(one("istanbul", Uppercase, ""), "ISTANBUL");
        // A dot in another element still belongs to its letter.
        assert_eq!(
            cased(&[("I", Lowercase, "tr"), ("\u{307}zmir", Lowercase, "tr")]),
            "i|zmir"
        );
    }

    #[test]
    fn lithuanian_dots() {
        assert_eq!(one("i\u{307}\u{301} ė", Uppercase, "lt"), "I\u{301} Ė");
        assert_eq!(
            one("Ì Í Ĩ J\u{301} I", Lowercase, "lt"),
            "i\u{307}\u{300} i\u{307}\u{301} i\u{307}\u{303} j\u{307}\u{301} i"
        );
        assert_eq!(one("Ì", Lowercase, "en"), "ì");
        assert_eq!(
            cased(&[("J", Lowercase, "lt"), ("\u{301}s", Lowercase, "lt")]),
            "j\u{307}\u{301}|s"
        );
    }

    #[test]
    fn greek() {
        assert_eq!(
            one("μαΐου Άνθρωπος ή καΐκι όι", Uppercase, "el"),
            "ΜΑΪΟΥ ΑΝΘΡΩΠΟΣ Ή ΚΑΪΚΙ ΟΪ"
        );
        assert_eq!(one("άνθρωπος", Uppercase, "en"), "ΆΝΘΡΩΠΟΣ");
        // Final sigma, whatever the language says.
        for lang in ["el", "en", ""] {
            assert_eq!(one("ΟΔΟΣ ΣΑΣ Σ", Lowercase, lang), "οδος σας σ");
            // The word goes on, or ends, in another element.
            assert_eq!(
                cased(&[("ΟΔΟ", Lowercase, lang), ("Σ", Lowercase, lang)]),
                "οδο|ς"
            );
            assert_eq!(
                cased(&[("ΟΔΟΣ", Lowercase, lang), ("Α", Plain, lang)]),
                "οδοσ|Α"
            );
        }
        assert_eq!(
            cased(&[("ά", Uppercase, "el"), ("ι", Uppercase, "el")]),
            "Α|Ϊ"
        );
        // `ή` keeps its accent only as a word of its own.
        assert_eq!(
            cased(&[("η\u{301}", Uppercase, "el"), ("ταν", Uppercase, "el")]),
            "Η|ΤΑΝ"
        );
        // An accent alone in an element leaves nothing; its place is kept.
        assert_eq!(
            cased(&[("α", Uppercase, "el"), ("\u{301}", Uppercase, "el")]),
            "Α|\u{2060}"
        );
    }

    #[test]
    fn dutch_ij() {
        assert_eq!(one("ijsland ij ĳs", Capitalize, "nl"), "IJsland IJ Ĳs");
        assert_eq!(one("ijsland", Capitalize, "nl-BE"), "IJsland");
        assert_eq!(one("ijsland", Capitalize, "en"), "Ijsland");
        assert_eq!(
            cased(&[("i", Capitalize, "nl"), ("jsland", Capitalize, "nl")]),
            "I|Jsland"
        );
        // Only where the second element has the transform too.
        assert_eq!(
            cased(&[("i", Capitalize, "nl"), ("jsland", Plain, "nl")]),
            "I|jsland"
        );
    }

    #[test]
    fn letters_that_grow() {
        assert_eq!(one("straße ﬁn", Uppercase, "de"), "STRASSE FIN");
        assert_eq!(one("ßa ﬁn", Capitalize, "de"), "Ssa Fin");
        assert_eq!(
            cased(&[
                ("a ", Plain, ""),
                ("stra", Uppercase, "de"),
                ("ße", Uppercase, "de"),
                (" ß", Plain, "")
            ]),
            "a |STRA|SSE| ß"
        );
    }

    /// Measured in Chrome 143, but for words that cross elements.
    #[test]
    fn words() {
        assert_eq!(
            one(
                "hello big-world don't don’t example.com a:b 3rd x2y \"quoted (paren \
                 _under foo_bar a/b ǆabc l'été 1a a\u{AD}b 你好abc  été",
                Capitalize,
                "en"
            ),
            "Hello Big-World Don't Don’t Example.Com A:B 3rd X2y \"Quoted (Paren \
             _Under Foo_bar A/B ǅabc L'été 1a A\u{AD}b 你好Abc  Été"
        );
        let c = Capitalize;
        assert_eq!(
            cased(&[("he", c, ""), ("llo wo", c, ""), ("rld", c, "")]),
            "He|llo Wo|rld"
        );
        assert_eq!(cased(&[("don'", c, ""), ("t", c, "")]), "Don'|t");
        assert_eq!(cased(&[("he", Plain, ""), ("llo", c, "")]), "he|llo");
        // An empty element does not cut a word.
        assert_eq!(
            cased(&[("he", c, ""), ("\u{FFFC}", c, ""), ("llo", c, "")]),
            "He|\u{FFFC}|llo"
        );
    }

    #[test]
    fn neighbours_keep_their_own_transform_and_language() {
        assert_eq!(
            cased(&[
                ("i", Uppercase, "tr"),
                ("i", Uppercase, "en"),
                ("I", Lowercase, "tr"),
                ("I", Plain, "tr")
            ]),
            "İ|I|ı|I"
        );
        // An accent whose element has no transform is not lost.
        assert_eq!(
            cased(&[("ά", Uppercase, "el"), ("\u{301}", Plain, "el")]),
            "Α|\u{301}"
        );
    }

    #[test]
    fn marks_are_followed_inside_a_stretch() {
        let text = "ßß 12 ß";
        let all = Stretch {
            range: 0..text.len(),
            transform: Uppercase,
            lang: None,
            transparent: false,
        };
        let digits = 5..7;
        let out = transform(text, &[all], &[digits.start, digits.end]);
        assert_eq!(out.text, "SSSS 12 SS");
        assert_eq!(&out.text[out.range(&digits)], "12");
    }

    /// Every way to cut words into elements: the text is that of the whole.
    #[test]
    fn cuts_never_change_the_text() {
        for lang in ["", "el", "lt", "tr", "nl"] {
            for text in ["ΟΔΌΣ ΉΤΑΝ μαΐου ή", "Ì\u{301} iI\u{307} ij straße don't"]
            {
                for how in [Uppercase, Lowercase, Capitalize] {
                    let whole = one(text, how, lang);
                    for (cut, _) in text.char_indices().skip(1) {
                        let (a, b) = text.split_at(cut);
                        let cut = cased(&[(a, how, lang), (b, how, lang)]);
                        let cut = cut.replace(['|', NOTHING], "");
                        assert_eq!(cut, whole, "{lang} {how:?} {a}|{b}");
                    }
                }
            }
        }
    }
}
