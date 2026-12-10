//! Counting a text's characters, words, sentences and paragraphs, and estimating how long it
//! takes to read and how easily it reads. Syllables are counted by vowel groups, an estimate
//! close enough for English that the Flesch score it feeds stays a rough guide.

use serde_json::{Value, json};

/// Words an adult reads silently in a minute, the average Brysbaert's 2019 review of 190
/// studies found for English nonfiction.
const WORDS_PER_MINUTE: f64 = 238.0;

/// The three constants of Flesch's 1948 reading ease formula: the base score, the weight of
/// words per sentence, and the weight of syllables per word.
const FLESCH_BASE: f64 = 206.835;
const FLESCH_SENTENCE_WEIGHT: f64 = 1.015;
const FLESCH_SYLLABLE_WEIGHT: f64 = 84.6;

/// The counts and estimates `text.stats` returns for `text`.
pub(super) fn stats(text: &str) -> Value {
    let words: Vec<&str> = text.split_whitespace().filter(|word| is_word(word)).collect();
    let sentences = sentences(text).max(usize::from(!words.is_empty()));
    let syllables: usize = words.iter().map(|word| syllables(word)).sum();
    let ease = (!words.is_empty()).then(|| {
        let per_sentence = float(words.len()) / float(sentences);
        let per_word = float(syllables) / float(words.len());
        let score = FLESCH_BASE - FLESCH_SENTENCE_WEIGHT * per_sentence;
        tenths(score - FLESCH_SYLLABLE_WEIGHT * per_word)
    });
    json!({
        "characters": text.chars().count(),
        "characters_without_spaces": text.chars().filter(|c| !c.is_whitespace()).count(),
        "words": words.len(),
        "sentences": sentences,
        "paragraphs": paragraphs(text),
        "lines": text.lines().count(),
        "reading_minutes": tenths(float(words.len()) / WORDS_PER_MINUTE),
        "reading_ease": ease
    })
}

/// Whether `piece`, a run of text between spaces, holds a letter or digit, so a lone dash or
/// bullet isn't counted as a word.
fn is_word(piece: &str) -> bool {
    piece.chars().any(char::is_alphanumeric)
}

/// How many sentences `text` holds: each run of `.`, `!` or `?` that ends the text or comes
/// before a space ends one, and words after the last such run make one more.
fn sentences(text: &str) -> usize {
    let mut count = 0_usize;
    let mut open = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '.' | '!' | '?') {
            let ends = chars.peek().is_none_or(|next| next.is_whitespace());
            if ends && open {
                count = count.saturating_add(1);
                open = false;
            }
        } else if c.is_alphanumeric() {
            open = true;
        }
    }
    count.saturating_add(usize::from(open))
}

/// How many paragraphs `text` holds: runs of lines with text, set apart by blank lines.
fn paragraphs(text: &str) -> usize {
    let mut count = 0_usize;
    let mut inside = false;
    for line in text.lines() {
        let blank = line.trim().is_empty();
        if !blank && !inside {
            count = count.saturating_add(1);
        }
        inside = !blank;
    }
    count
}

/// About how many syllables `word` has: its groups of vowels, less a silent final `e`, and at
/// least one.
fn syllables(word: &str) -> usize {
    let letters: Vec<char> = word.chars().filter(char::is_ascii_alphabetic).collect();
    let lower: Vec<char> = letters.iter().map(char::to_ascii_lowercase).collect();
    let vowel = |c: &char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
    let mut groups = 0_usize;
    let mut previous = false;
    for c in &lower {
        let now = vowel(c);
        if now && !previous {
            groups = groups.saturating_add(1);
        }
        previous = now;
    }
    let silent = lower.ends_with(&['e']) && !lower.ends_with(&['l', 'e']) && groups > 1;
    groups.saturating_sub(usize::from(silent)).max(1)
}

/// `count` as a float. A count past `u32::MAX` can't come from a text a tool reads, so it's
/// held there.
fn float(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::from(u32::MAX), f64::from)
}

/// `value` rounded to one decimal place.
fn tenths(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}
