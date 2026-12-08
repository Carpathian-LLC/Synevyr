use super::{Hidden, hidden, is_format_or_ignorable};

#[test]
fn hidden_control_characters_are_control_line_breaks_and_tabs_included() {
    for c in ['\u{0}', '\u{1b}', '\u{7f}', '\u{9b}', '\r', '\n', '\t', '\u{85}'] {
        assert_eq!(hidden(c), Some(Hidden::Control), "{c:?}");
    }
}

#[test]
fn hidden_bidi_embeddings_overrides_and_isolates_are_direction() {
    let directions = ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}');
    for c in directions {
        assert_eq!(hidden(c), Some(Hidden::Direction), "{c:?}");
    }
}

#[test]
fn hidden_tag_characters_from_first_to_cancel_are_tag() {
    for c in ['\u{e0000}', '\u{e0001}', '\u{e0041}', '\u{e007f}'] {
        assert_eq!(hidden(c), Some(Hidden::Tag), "{c:?}");
    }
}

/// Emoji sequences and joined scripts need the joiners, and Arabic and Hebrew need the
/// direction marks. None of them moves or hides another character.
#[test]
fn hidden_joiners_direction_marks_and_letters_draw_as_themselves() {
    let joiners_and_marks = "\u{200c}\u{200d}\u{200e}\u{200f}\u{200b}\u{2060}";
    let around_the_ranges = "\u{2065}\u{2029}\u{206a}\u{202f}\u{e0080}\u{dffff}";
    for c in [joiners_and_marks, around_the_ranges, "a שب"].concat().chars() {
        assert_eq!(hidden(c), None, "{c:?}");
    }
}

/// The first and last character of each run of Unicode category Cf, format characters, as
/// UnicodeData.txt lists them in Unicode 16.0.0 and 17.0.0.
const FORMAT_RUNS: [(char, char); 21] = [
    ('\u{ad}', '\u{ad}'),
    ('\u{600}', '\u{605}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{6dd}', '\u{6dd}'),
    ('\u{70f}', '\u{70f}'),
    ('\u{890}', '\u{891}'),
    ('\u{8e2}', '\u{8e2}'),
    ('\u{180e}', '\u{180e}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{fff9}', '\u{fffb}'),
    ('\u{110bd}', '\u{110bd}'),
    ('\u{110cd}', '\u{110cd}'),
    ('\u{13430}', '\u{1343f}'),
    ('\u{1bca0}', '\u{1bca3}'),
    ('\u{1d173}', '\u{1d17a}'),
    ('\u{e0001}', '\u{e0001}'),
    ('\u{e0020}', '\u{e007f}'),
];

/// The first and last character of each run of Unicode's `Default_Ignorable_Code_Point`
/// property, as `DerivedCoreProperties-17.0.0.txt` lists it, with lines that touch joined into
/// one run.
const DEFAULT_IGNORABLE_RUNS: [(char, char); 17] = [
    ('\u{ad}', '\u{ad}'),
    ('\u{34f}', '\u{34f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{115f}', '\u{1160}'),
    ('\u{17b4}', '\u{17b5}'),
    ('\u{180b}', '\u{180f}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{fe00}', '\u{fe0f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{ffa0}', '\u{ffa0}'),
    ('\u{fff0}', '\u{fff8}'),
    ('\u{1bca0}', '\u{1bca3}'),
    ('\u{1d173}', '\u{1d17a}'),
    ('\u{e0000}', '\u{e0fff}'),
];

/// Every run of either list.
fn runs() -> impl Iterator<Item = (char, char)> {
    FORMAT_RUNS.into_iter().chain(DEFAULT_IGNORABLE_RUNS)
}

#[test]
fn is_format_or_ignorable_zero_width_characters_and_the_byte_order_mark_are_flagged() {
    for c in ['\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}', '\u{ad}'] {
        assert!(is_format_or_ignorable(c), "{c:?}");
    }
}

/// Each draws as nothing or as blank space, or changes how the letter before it looks, so a
/// name holding one can look like another name or like nothing.
#[test]
fn is_format_or_ignorable_variation_selectors_fillers_and_the_grapheme_joiner_are_flagged() {
    let selectors = ['\u{fe00}', '\u{fe0f}', '\u{e0100}', '\u{e01ef}', '\u{180b}', '\u{180f}'];
    let fillers = ['\u{115f}', '\u{1160}', '\u{3164}', '\u{ffa0}'];
    let others = ['\u{34f}', '\u{17b4}', '\u{17b5}', '\u{2065}', '\u{fff0}', '\u{e0000}'];
    for c in [&selectors[..], &fillers, &others].concat() {
        assert!(is_format_or_ignorable(c), "{c:?}");
    }
}

#[test]
fn is_format_or_ignorable_every_character_of_every_run_is_flagged() {
    for (first, last) in runs() {
        for c in first..=last {
            assert!(is_format_or_ignorable(c), "{c:?}");
        }
    }
}

#[test]
fn is_format_or_ignorable_the_characters_either_side_of_each_run_are_not() {
    let next_to = |c: char, step: i32| char::from_u32(u32::from(c).checked_add_signed(step)?);
    for (first, last) in runs() {
        for c in [next_to(first, -1), next_to(last, 1)].into_iter().flatten() {
            let inside = runs().any(|(low, high)| (low..=high).contains(&c));
            assert_eq!(is_format_or_ignorable(c), inside, "{c:?}");
        }
    }
}

/// Letters in any script, Hangul syllables and jamo included, emoji and control characters
/// aren't flagged, and neither is U+E1000, just past the block Unicode keeps ignorable.
#[test]
fn is_format_or_ignorable_letters_emoji_and_control_characters_are_not() {
    for c in "aé กשب파일읽기\u{1100}\u{1161}\u{1f600}\n\u{7f}\u{e1000}".chars() {
        assert!(!is_format_or_ignorable(c), "{c:?}");
    }
}
