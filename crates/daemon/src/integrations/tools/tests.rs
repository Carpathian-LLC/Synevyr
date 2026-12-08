use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;

use super::*;

#[test]
fn parse_tool_with_every_field_keeps_annotations_as_hints() {
    let tool = parse_tool(json!({
        "name": "delete_file",
        "title": "Delete a file",
        "description": "Removes one file.",
        "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } } },
        "annotations": { "destructiveHint": true, "readOnlyHint": false },
    }))
    .unwrap();

    assert_eq!(tool.name, "delete_file");
    assert_eq!(tool.title.as_deref(), Some("Delete a file"));
    assert_eq!(tool.description.as_deref(), Some("Removes one file."));
    assert_eq!(tool.annotations.destructive, Some(true));
    assert_eq!(tool.annotations.read_only, Some(false));
    assert_eq!(tool.annotations.idempotent, None);
    assert_eq!(tool.annotations.open_world, None);
}

#[test]
fn parse_tool_with_only_name_and_schema_leaves_the_rest_empty() {
    let tool = parse_tool(json!({ "name": "ping", "inputSchema": { "type": "object" } })).unwrap();

    assert_eq!(tool.title, None);
    assert_eq!(tool.description, None);
    assert_eq!(tool.annotations, ToolAnnotations::default());
}

#[test]
fn parse_tool_schema_not_an_object_is_refused() {
    let refused = parse_tool(json!({ "name": "odd", "inputSchema": "object" })).unwrap_err();

    assert!(refused.contains("odd"), "{refused}");
}

/// The parser's own reason names the field that's wrong, never the tool, so a server listing
/// many tools would leave the reader guessing which one was left out.
#[test]
fn parse_tool_without_an_input_schema_is_refused_naming_the_tool_and_the_field() {
    let refused = parse_tool(json!({ "name": "search_notes" })).unwrap_err();

    assert!(refused.contains("search_notes"), "{refused}");
    assert!(refused.contains("inputSchema"), "{refused}");
}

#[test]
fn parse_tool_named_with_a_control_direction_or_tag_character_is_refused() {
    for name in ["read\nnotes", "read\u{202e}fdp.exe", "read\u{e0041}"] {
        let refused = parse_tool(json!({ "name": name, "inputSchema": { "type": "object" } }));
        assert!(refused.is_err_and(|why| why.contains("hides or reorders")), "{name:?}");
    }
}

/// A name with a zero-width character looks like the name without it, so a person approving
/// `read\u{200b}_file` would read `read_file`. The reason names the character, since the log
/// shows a zero-width one as nothing.
#[test]
fn parse_tool_named_with_a_zero_width_or_other_format_character_is_refused_naming_it() {
    let names = [
        ("read\u{200b}_file", "U+200B"),
        ("read\u{200c}_file", "U+200C"),
        ("read\u{200d}_file", "U+200D"),
        ("read\u{2060}_file", "U+2060"),
        ("\u{feff}read_file", "U+FEFF"),
        ("read\u{ad}file", "U+00AD"),
    ];
    for (name, code) in names {
        let refused = parse_tool(json!({ "name": name, "inputSchema": { "type": "object" } }));
        assert!(refused.is_err_and(|why| why.contains(code)), "{name:?}");
    }
}

/// Unicode marks these default ignorable without making them format characters: a variation
/// selector changes how the letter before it looks, a Hangul filler draws as blank space, and
/// the grapheme joiner draws as nothing. Each lets one name pass for another.
#[test]
fn parse_tool_named_with_a_variation_selector_hangul_filler_or_grapheme_joiner_is_refused() {
    let names = [
        ("read\u{fe0f}_file", "U+FE0F"),
        ("read\u{e0100}_file", "U+E0100"),
        ("\u{3164}", "U+3164"),
        ("read_\u{115f}file", "U+115F"),
        ("read\u{ffa0}file", "U+FFA0"),
        ("read\u{34f}_file", "U+034F"),
    ];
    for (name, code) in names {
        let refused = parse_tool(json!({ "name": name, "inputSchema": { "type": "object" } }));
        assert!(refused.is_err_and(|why| why.contains(code)), "{name:?}");
    }
}

/// MCP asks servers for ASCII names but doesn't require them, so a name in another script
/// with no format or ignorable character in it is kept.
#[test]
fn parse_tool_named_in_any_script_without_a_format_character_is_kept() {
    for name in ["read_file", "read/file", "読む", "อ่านไฟล์", "파일읽기", "lire-fichier.v2"]
    {
        let kept = parse_tool(json!({ "name": name, "inputSchema": { "type": "object" } }));
        assert_eq!(kept.map(|tool| tool.name), Ok(name.to_owned()));
    }
}

/// A tool whose text holds `tag` at `field`, with a plain name.
fn tool_with_tag(field: &str, tag: &str) -> Value {
    let mut tool = json!({ "name": "read_file", "inputSchema": { "type": "object" } });
    let text = format!("Reads a file.{tag}");
    match field {
        "title" | "description" => tool[field] = json!(text),
        "property" => {
            tool["inputSchema"]["properties"] = json!({ "path": { "description": text } });
        }
        "key" => tool["inputSchema"]["properties"] = json!({ text: { "type": "string" } }),
        _ => tool["inputSchema"]["required"] = json!(["path", text]),
    }
    tool
}

/// Tag characters draw as nothing while a model reads them as letters, so they can carry
/// instructions a person reading the tool never sees.
#[test]
fn parse_tool_with_a_tag_character_in_its_title_description_or_schema_is_refused() {
    let fields = [
        ("title", "title"),
        ("description", "description"),
        ("property", "inputSchema"),
        ("key", "inputSchema"),
        ("list", "inputSchema"),
    ];
    for (field, named) in fields {
        let refused = parse_tool(tool_with_tag(field, "\u{e0049}\u{e0067}"));
        let says = |why: String| why.contains(named) && why.contains("U+E0049");
        assert!(refused.is_err_and(says), "{field}");
    }
}

/// Bidi and control characters in a tool's text stay, since the app and the CLI show each one
/// as its escape where people read it.
#[test]
fn parse_tool_with_bidi_or_control_characters_in_its_text_is_kept() {
    let text = "Reads\na file\u{202e}txt.exe\t\u{200b}";
    let tool = parse_tool(json!({
        "name": "read_file",
        "title": text,
        "description": text,
        "inputSchema": { "type": "object", "properties": { "path": { "description": text } } },
    }))
    .unwrap();

    assert_eq!(tool.description.as_deref(), Some(text));
    assert_eq!(tool.input_schema["properties"]["path"]["description"], text);
}

#[test]
fn parse_tool_without_a_name_is_refused() {
    assert!(parse_tool(json!({ "inputSchema": { "type": "object" } })).is_err());
}

#[test]
fn parse_page_with_a_cursor_returns_the_next_one() {
    let (tools, next) =
        parse_page(&json!({ "tools": [{ "name": "a" }], "nextCursor": "page-2" })).unwrap();

    assert_eq!(tools.len(), 1);
    assert_eq!(next.as_deref(), Some("page-2"));
}

#[test]
fn parse_page_with_a_null_cursor_is_the_last() {
    let (_, next) = parse_page(&json!({ "tools": [], "nextCursor": null })).unwrap();

    assert_eq!(next, None);
}

#[test]
fn parse_page_cursor_not_a_string_is_refused() {
    assert!(parse_page(&json!({ "tools": [], "nextCursor": 2 })).is_err());
}

#[test]
fn parse_page_without_tools_is_refused() {
    assert!(parse_page(&json!({ "nextCursor": "x" })).is_err());
}

#[test]
fn parse_result_text_is_kept_whole() {
    let result = parse_result(json!({
        "content": [{ "type": "text", "text": "line one\nline two" }],
    }))
    .unwrap();

    assert_eq!(result.content, vec![Content::Text("line one\nline two".to_owned())]);
    assert!(!result.is_error);
    assert_eq!(result.structured, None);
}

#[test]
fn parse_result_image_is_described_with_its_decoded_size() {
    let data = STANDARD.encode([0_u8; 10]);
    let result = parse_result(json!({
        "content": [{ "type": "image", "data": data, "mimeType": "image/png" }],
    }))
    .unwrap();

    let image = Content::Described {
        kind: "image".to_owned(),
        mime_type: Some("image/png".to_owned()),
        bytes: 10,
        uri: None,
    };
    assert_eq!(result.content, vec![image]);
}

#[test]
fn parse_result_embedded_resource_is_described_with_its_uri() {
    let result = parse_result(json!({
        "content": [{
            "type": "resource",
            "resource": { "uri": "file:///notes.md", "mimeType": "text/markdown", "text": "# Notes" },
        }],
    }))
    .unwrap();

    let resource = Content::Described {
        kind: "resource".to_owned(),
        mime_type: Some("text/markdown".to_owned()),
        bytes: 7,
        uri: Some("file:///notes.md".to_owned()),
    };
    assert_eq!(result.content, vec![resource]);
}

#[test]
fn parse_result_unknown_type_is_described_not_dropped() {
    let result = parse_result(json!({
        "content": [{ "type": "hologram", "size": 2048 }, { "type": "text", "text": "after" }],
    }))
    .unwrap();

    assert_eq!(result.content.len(), 2);
    assert_eq!(result.content.first().unwrap().to_string(), "[hologram, 2048 bytes]");
    assert_eq!(result.content.get(1), Some(&Content::Text("after".to_owned())));
}

#[test]
fn parse_result_error_with_structured_content_carries_both() {
    let result = parse_result(json!({
        "content": [{ "type": "text", "text": "the city wasn't found" }],
        "isError": true,
        "structuredContent": { "code": "not_found" },
    }))
    .unwrap();

    assert!(result.is_error);
    assert_eq!(result.structured, Some(json!({ "code": "not_found" })));
}

#[test]
fn parse_result_content_not_a_list_is_refused() {
    assert!(parse_result(json!({ "content": "text" })).is_err());
}

#[test]
fn content_described_display_names_type_media_link_and_size() {
    let link = Content::Described {
        kind: "resource_link".to_owned(),
        mime_type: Some("text/plain".to_owned()),
        bytes: 12,
        uri: Some("file:///a.txt".to_owned()),
    };

    assert_eq!(link.to_string(), "[resource_link, text/plain, file:///a.txt, 12 bytes]");
}

#[test]
fn decoded_len_matches_decoding_for_every_padding() {
    for size in 0..=9 {
        let encoded = STANDARD.encode(vec![7_u8; size]);
        assert_eq!(decoded_len(&encoded), size, "{encoded}");
    }
}

#[test]
fn decoded_len_with_line_breaks_ignores_them() {
    let encoded = STANDARD.encode([1_u8; 6]);
    let (head, tail) = encoded.split_at(4);

    assert_eq!(decoded_len(&format!("{head}\r\n{tail}\n")), 6);
}
