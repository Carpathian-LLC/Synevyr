//! Characters that hide or reorder text on screen, so what a person reads differs from what a
//! model or a program reads. The daemon refuses them in text a model writes for a person to
//! judge, and the CLI shows each one as its escape. Both ends ask [`hidden`], so they agree.
//!
//! A name a program matches by its characters, such as an integration's tool name, holds none
//! of the wider set [`is_format_or_ignorable`] reports either: the zero-width characters prose
//! needs still let two names that look alike differ.

use std::ops::RangeInclusive;

#[cfg(test)]
mod tests;

/// Each run of Unicode category Cf, format characters, as UnicodeData.txt lists them in Unicode
/// 16.0.0 and 17.0.0.
const FORMAT: [RangeInclusive<char>; 21] = [
    '\u{ad}'..='\u{ad}',
    '\u{600}'..='\u{605}',
    '\u{61c}'..='\u{61c}',
    '\u{6dd}'..='\u{6dd}',
    '\u{70f}'..='\u{70f}',
    '\u{890}'..='\u{891}',
    '\u{8e2}'..='\u{8e2}',
    '\u{180e}'..='\u{180e}',
    '\u{200b}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2060}'..='\u{2064}',
    '\u{2066}'..='\u{206f}',
    '\u{feff}'..='\u{feff}',
    '\u{fff9}'..='\u{fffb}',
    '\u{110bd}'..='\u{110bd}',
    '\u{110cd}'..='\u{110cd}',
    '\u{13430}'..='\u{1343f}',
    '\u{1bca0}'..='\u{1bca3}',
    '\u{1d173}'..='\u{1d17a}',
    '\u{e0001}'..='\u{e0001}',
    '\u{e0020}'..='\u{e007f}',
];

/// Each run of Unicode's `Default_Ignorable_Code_Point` property, as `DerivedCoreProperties.txt`
/// lists it in Unicode 17.0.0, unchanged from 16.0.0, with lines that touch joined into one
/// run. It holds characters Cf lacks, such as the variation selectors, the Hangul fillers and
/// the combining grapheme joiner, and code points Unicode keeps ignorable before assigning them.
const DEFAULT_IGNORABLE: [RangeInclusive<char>; 17] = [
    '\u{ad}'..='\u{ad}',
    '\u{34f}'..='\u{34f}',
    '\u{61c}'..='\u{61c}',
    '\u{115f}'..='\u{1160}',
    '\u{17b4}'..='\u{17b5}',
    '\u{180b}'..='\u{180f}',
    '\u{200b}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2060}'..='\u{206f}',
    '\u{3164}'..='\u{3164}',
    '\u{fe00}'..='\u{fe0f}',
    '\u{feff}'..='\u{feff}',
    '\u{ffa0}'..='\u{ffa0}',
    '\u{fff0}'..='\u{fff8}',
    '\u{1bca0}'..='\u{1bca3}',
    '\u{1d173}'..='\u{1d17a}',
    '\u{e0000}'..='\u{e0fff}',
];

/// How a character can hide text on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hidden {
    /// A control character, such as a terminal escape, a line break or a tab.
    Control,
    /// A bidi embedding, override or isolate, U+202A to U+202E or U+2066 to U+2069, which
    /// shows the text after it in another order than it's read.
    Direction,
    /// A tag character, U+E0000 to U+E007F, which draws as nothing while a model reads it as a
    /// letter.
    Tag,
}

/// How `c` can hide text on screen, or `None` when it draws as itself. The joiners U+200C and
/// U+200D and the direction marks U+200E and U+200F draw as themselves: emoji sequences, Arabic,
/// Hebrew and the scripts that join letters need them, and none of them moves or hides another
/// character. So do the zero-width space U+200B and the word joiner U+2060, which mark where a
/// line may or may not break in Thai, Khmer and other scripts written without spaces.
#[must_use]
pub fn hidden(c: char) -> Option<Hidden> {
    match c {
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => Some(Hidden::Direction),
        '\u{e0000}'..='\u{e007f}' => Some(Hidden::Tag),
        _ if c.is_control() => Some(Hidden::Control),
        _ => None,
    }
}

/// Whether `c` is a format character, Unicode category Cf, or default ignorable, Unicode's
/// `Default_Ignorable_Code_Point`. That takes in the zero-width space, the joiners, the word
/// joiner, the byte order mark, the soft hyphen, the bidi marks, the tag characters, the
/// variation selectors, the Hangul fillers and the combining grapheme joiner. Each draws as
/// nothing, as blank space, or as a change to the letter before it, so `read\u{200b}_file`
/// looks like `read_file` on screen while a program sees another name. Prose keeps them, as
/// [`hidden`] does; a name matched character by character is refused with one.
#[must_use]
pub fn is_format_or_ignorable(c: char) -> bool {
    FORMAT.iter().chain(&DEFAULT_IGNORABLE).any(|run| run.contains(&c))
}
