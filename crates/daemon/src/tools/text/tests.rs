use serde_json::{Value, json};

use super::diff::{CONTEXT_LINES, MAX_CHANGED_LINES};
use super::pattern::{MAX_MATCHES, MAX_PATTERN_CHARS};
use super::{MAX_INPUT_CHARS, TextTool};
use crate::tools::builtin::MAX_OUTPUT_CHARS;

fn ran(tool: TextTool, arguments: &Value) -> Value {
    serde_json::from_str(&tool.run(arguments).unwrap()).unwrap()
}

fn refused(tool: TextTool, arguments: &Value) -> String {
    tool.run(arguments).unwrap_err()
}

#[test]
fn encode_and_decode_carry_text_through_each_format_and_back() {
    let text = "Kyiv & Lviv/2026, Київ";
    for format in ["base64", "base64url", "url", "hex"] {
        let encoded = ran(TextTool::Encode, &json!({ "text": text, "format": format }));
        let encoded = encoded["text"].as_str().unwrap().to_owned();
        let decoded = ran(TextTool::Decode, &json!({ "text": encoded, "format": format }));
        assert_eq!(decoded["text"], text, "{format}: {encoded}");
    }
}

#[test]
fn encode_writes_each_format_as_its_standard_does() {
    let encoded =
        |format: &str| ran(TextTool::Encode, &json!({ "text": "a b?>", "format": format }));
    assert_eq!(encoded("base64")["text"], "YSBiPz4=");
    assert_eq!(encoded("base64url")["text"], "YSBiPz4");
    assert_eq!(encoded("url")["text"], "a%20b%3F%3E");
    assert_eq!(encoded("hex")["text"], "6120623f3e");
}

#[test]
fn decode_takes_base64_without_padding_or_with_line_breaks() {
    let decoded = ran(TextTool::Decode, &json!({ "text": "YSBi\nPz4", "format": "base64" }));
    assert_eq!(decoded["text"], "a b?>");
}

#[test]
fn decode_refuses_bad_input_and_bytes_that_are_not_text() {
    let decode = |text: &str, format: &str| {
        refused(TextTool::Decode, &json!({ "text": text, "format": format }))
    };
    assert!(decode("abc", "hex").contains("odd number"));
    assert_eq!(decode("+f", "hex"), "+f isn't a hex byte.");
    assert!(decode("100%", "url").contains("two hex digits"));
    assert!(decode("!!!", "base64").starts_with("The text isn't valid base64"));
    assert!(decode("ff", "hex").contains("aren't UTF-8 text"));
    assert!(decode("ab", "rot13").starts_with("No format is called rot13."));
}

#[test]
fn hash_is_sha256_unless_another_is_named() {
    let empty = ran(TextTool::Hash, &json!({ "text": "" }));
    let sha256 = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!((&empty["algorithm"], &empty["hash"]), (&json!("sha256"), &json!(sha256)));
    let sha512 = ran(TextTool::Hash, &json!({ "text": "abc", "algorithm": "SHA-512" }));
    assert_eq!(sha512["hash"].as_str().unwrap().len(), 128);
    let md5 = refused(TextTool::Hash, &json!({ "text": "abc", "algorithm": "md5" }));
    assert!(md5.starts_with("No hash is called md5."), "{md5}");
}

#[test]
fn diff_shows_removed_and_added_lines_with_context_and_folds_the_rest() {
    let before: Vec<String> = (1..=20).map(|n| format!("line {n}")).collect();
    let mut after = before.clone();
    after[10] = "line eleven".into();
    let compared =
        ran(TextTool::Diff, &json!({ "before": before.join("\n"), "after": after.join("\n") }));
    assert_eq!((&compared["removed"], &compared["added"]), (&json!(1), &json!(1)));
    let shown = compared["diff"].as_str().unwrap();
    assert!(shown.contains("- line 11\n+ line eleven\n"), "{shown}");
    assert!(shown.starts_with(&format!("@@ {} unchanged lines @@\n", 10 - CONTEXT_LINES)));
    assert!(shown.contains("  line 8\n") && !shown.contains("  line 7\n"), "{shown}");
}

#[test]
fn diff_of_equal_texts_has_no_changes() {
    let compared = ran(TextTool::Diff, &json!({ "before": "a\nb", "after": "a\nb" }));
    assert_eq!((&compared["removed"], &compared["added"]), (&json!(0), &json!(0)));
    assert_eq!(compared["diff"], "@@ 2 unchanged lines @@\n");
}

#[test]
fn diff_holds_the_changed_part_to_its_limit() {
    let lines = |count: usize, word: &str| vec![word; count].join("\n");
    let (before, after) = (lines(MAX_CHANGED_LINES, "a"), lines(MAX_CHANGED_LINES, "b"));
    let at_limit = json!({ "before": before, "after": after });
    assert_eq!(ran(TextTool::Diff, &at_limit)["removed"], MAX_CHANGED_LINES);
    let over = MAX_CHANGED_LINES + 1;
    let past = json!({ "before": lines(over, "a"), "after": "b" });
    let why = refused(TextTool::Diff, &past);
    assert!(why.contains(&format!("runs to {over} lines")), "{why}");
}

#[test]
fn regex_find_returns_each_match_with_its_start_and_groups() {
    let found = ran(
        TextTool::RegexFind,
        &json!({ "pattern": r"(?<word>\w+)-(\d+)", "text": "Київ ab-12 and cd-3" }),
    );
    assert_eq!(found["count"], 2);
    let first = &found["matches"][0];
    assert_eq!((&first["start"], &first["text"]), (&json!(5), &json!("ab-12")));
    assert_eq!(first["groups"], json!(["ab", "12"]));
    assert_eq!(first["named"], json!({ "word": "ab" }));
    assert_eq!(found["more"], false);
}

#[test]
fn regex_find_stops_at_its_match_limit_and_says_there_were_more() {
    let text = "x".repeat(MAX_MATCHES + 5);
    let found = ran(TextTool::RegexFind, &json!({ "pattern": "x", "text": text }));
    assert_eq!((&found["count"], &found["more"]), (&json!(MAX_MATCHES), &json!(true)));
}

#[test]
fn regex_replace_puts_groups_in_and_counts_the_matches() {
    let replaced = ran(
        TextTool::RegexReplace,
        &json!({ "pattern": r"(\w+)@(\w+)", "text": "a@b c@d", "replacement": "$2 at $1" }),
    );
    assert_eq!((&replaced["text"], &replaced["replaced"]), (&json!("b at a d at c"), &json!(2)));
}

#[test]
fn regex_tools_refuse_a_bad_pattern_or_one_past_the_limit() {
    let bad = refused(TextTool::RegexFind, &json!({ "pattern": "(", "text": "a" }));
    assert!(bad.starts_with("The pattern can't be used"), "{bad}");
    let long = "a".repeat(MAX_PATTERN_CHARS + 1);
    let why = refused(TextTool::RegexFind, &json!({ "pattern": long, "text": "a" }));
    assert!(why.contains(&format!("past the {MAX_PATTERN_CHARS}")), "{why}");
    let huge = refused(TextTool::RegexFind, &json!({ "pattern": r"\w{1000}{1000}", "text": "a" }));
    assert!(huge.starts_with("The pattern can't be used"), "{huge}");
}

#[test]
fn stats_counts_words_sentences_and_paragraphs_and_scores_reading_ease() {
    let text = "The cat sat. The dog ran!\n\nIt was fun - really fun";
    let counted = ran(TextTool::Stats, &json!({ "text": text }));
    let counts = [&counted["words"], &counted["sentences"], &counted["paragraphs"]];
    assert_eq!(counts, [&json!(11), &json!(3), &json!(2)]);
    let ease = counted["reading_ease"].as_f64().unwrap();
    assert!(ease > 90.0, "short words in short sentences read easily: {ease}");
    let empty = ran(TextTool::Stats, &json!({ "text": "  " }));
    assert_eq!((&empty["words"], &empty["reading_ease"]), (&json!(0), &Value::Null));
}

#[test]
fn text_tools_refuse_input_past_the_limit_and_unknown_fields() {
    let long = "a".repeat(MAX_INPUT_CHARS + 1);
    let why = refused(TextTool::Stats, &json!({ "text": long }));
    assert!(why.contains(&format!("past the {MAX_INPUT_CHARS}")), "{why}");
    let at_limit = "a".repeat(MAX_INPUT_CHARS);
    assert_eq!(ran(TextTool::Stats, &json!({ "text": at_limit }))["words"], 1);
    let extra = refused(TextTool::Stats, &json!({ "text": "a", "lang": "en" }));
    assert!(extra.starts_with("The arguments don't fit text_stats's schema"), "{extra}");
}

#[test]
fn text_tools_refuse_a_result_past_what_a_tool_returns() {
    let text = "é".repeat(MAX_OUTPUT_CHARS / 2);
    let why = refused(TextTool::Encode, &json!({ "text": text, "format": "hex" }));
    assert!(why.contains(&format!("past the {MAX_OUTPUT_CHARS} a tool returns")), "{why}");
}
