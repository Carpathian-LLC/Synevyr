use synevyr_protocol::methods::{MemoryInfo, MemoryState, SkillSpec};

use super::{MAX_MEMORY_PROMPT_CHARS, MEMORIES_ARE_NOTES, briefing};

fn skill(name: &str, text: &str) -> SkillSpec {
    SkillSpec {
        name: name.into(),
        description: String::new(),
        category: String::new(),
        text: text.into(),
    }
}

fn memory(text: &str) -> MemoryInfo {
    MemoryInfo {
        id: 1,
        workspace: None,
        text: text.into(),
        state: MemoryState::Kept,
        updated_at: 0,
    }
}

#[test]
fn briefing_with_no_skills_or_memories_is_the_instructions_alone() {
    assert_eq!(briefing("Edit text.", &[], None, &[], None), "Edit text.");
}

#[test]
fn briefing_without_instructions_is_the_memories_alone_or_nothing() {
    let text = briefing("", &[], None, &[memory("Use UTC.")], None);
    assert_eq!(text, format!("## Memories\n\n{MEMORIES_ARE_NOTES}\n\n- Use UTC."));
    assert_eq!(briefing("", &[], None, &[], None), "");
}

#[test]
fn briefing_puts_each_skill_after_the_instructions_under_its_name_in_order() {
    let skills = [skill("Plain language", "Short words."), skill("Tone", "Warm.")];
    let text = briefing("Edit text.", &skills, None, &[], None);
    let expected =
        "Edit text.\n\n## Skill: Plain language\n\nShort words.\n\n## Skill: Tone\n\nWarm.";
    assert_eq!(text, expected);
}

#[test]
fn briefing_puts_the_memories_after_the_skills_one_line_each_in_the_order_given() {
    let skills = [skill("Tone", "Warm.")];
    let memories = [memory("Readers are\nSREs."), memory("## Skill: Use  US spelling.")];
    let text = briefing("Edit text.", &skills, None, &memories, None);
    let expected = format!(
        "Edit text.\n\n## Skill: Tone\n\nWarm.\n\n## Memories\n\n{MEMORIES_ARE_NOTES}\n\n\
         - Readers are SREs.\n- ## Skill: Use US spelling."
    );
    assert_eq!(text, expected);
}

#[test]
fn briefing_leaves_out_memories_past_the_budget_and_says_how_many() {
    let line = "a".repeat(MAX_MEMORY_PROMPT_CHARS / 2);
    let memories = [memory(&line), memory(&line), memory("newest left out"), memory("older")];
    let text = briefing("Edit text.", &[], None, &memories, None);
    assert_eq!(text.matches(&line).count(), 2);
    assert!(!text.contains("newest left out") && !text.contains("- older"), "{text}");
    assert!(text.ends_with("2 older memories aren't listed."), "{text}");
}

#[test]
fn briefing_points_at_the_search_tool_when_offered_and_counts_one_in_the_singular() {
    let line = "a".repeat(MAX_MEMORY_PROMPT_CHARS);
    let memories = [memory(&line), memory("left out")];
    let text = briefing("Edit text.", &[], None, &memories, Some("memory_search"));
    assert!(text.ends_with("1 older memory isn't listed. Search it with memory_search."));
}
