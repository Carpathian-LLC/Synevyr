use serde_json::{Value, json};

use super::ClockTool;

fn ran(tool: ClockTool, arguments: &Value) -> Value {
    serde_json::from_str(&tool.run(arguments).unwrap()).unwrap()
}

fn refused(tool: ClockTool, arguments: &Value) -> String {
    tool.run(arguments).unwrap_err()
}

#[test]
fn time_convert_shows_the_same_moment_in_the_zone_asked_for() {
    let shown =
        ran(ClockTool::TimeConvert, &json!({ "time": "2026-12-09T14:30Z", "to": "Europe/Kyiv" }));
    assert_eq!(shown["time"], "2026-12-09T16:30:00+02:00[Europe/Kyiv]");
    assert_eq!(shown["weekday"], "Wednesday");
    assert_eq!(shown["utc"], "2026-12-09T14:30:00Z");
}

#[test]
fn time_convert_reads_a_time_without_a_zone_in_the_zone_given() {
    let shown = ran(
        ClockTool::TimeConvert,
        &json!({ "time": "2026-12-09T09:00", "zone": "America/Chicago", "to": "UTC" }),
    );
    assert_eq!(shown["utc"], "2026-12-09T15:00:00Z");
}

#[test]
fn time_add_keeps_the_clock_time_across_a_daylight_saving_change() {
    let added = ran(
        ClockTool::TimeAdd,
        &json!({ "time": "2026-03-07T12:00", "zone": "America/Chicago", "add": "1 day" }),
    );
    assert_eq!(added["time"], "2026-03-08T12:00:00-05:00[America/Chicago]");
}

#[test]
fn time_between_gives_the_length_and_its_totals() {
    let between = ran(
        ClockTool::TimeBetween,
        &json!({ "start": "2026-01-01", "end": "2026-01-02T12:00", "largest": "hours" }),
    );
    assert_eq!(between["total_hours"], 36.0);
    assert_eq!(between["total_days"], 1.5);
    assert_eq!(between["iso"], "PT36H");
}

#[test]
fn units_convert_converts_lengths_and_temperatures() {
    let miles = ran(ClockTool::UnitsConvert, &json!({ "value": 1, "from": "mi", "to": "km" }));
    assert_eq!(miles["value"], 1.609_344);
    let boiling = ran(ClockTool::UnitsConvert, &json!({ "value": 212, "from": "°F", "to": "c" }));
    assert_eq!(boiling["value"], 100.0);
}

#[test]
fn units_convert_refuses_units_of_different_kinds() {
    let why = refused(ClockTool::UnitsConvert, &json!({ "value": 1, "from": "kg", "to": "km" }));
    assert!(why.contains("can't become the other"), "{why}");
}

#[test]
fn clock_tools_refuse_an_unknown_zone_or_unit_by_name() {
    let zone = refused(ClockTool::TimeConvert, &json!({ "time": "2026-12-09", "to": "Mars/Base" }));
    assert!(zone.contains("No time zone is called Mars/Base"), "{zone}");
    let unit = refused(
        ClockTool::TimeBetween,
        &json!({ "start": "2026-01-01", "end": "2026-01-02", "largest": "fortnights" }),
    );
    assert!(unit.contains("No unit is called fortnights"), "{unit}");
}

#[test]
fn clock_tools_refuse_a_field_past_its_limit() {
    let long = "1".repeat(super::MAX_FIELD_CHARS + 1);
    let why = refused(ClockTool::TimeConvert, &json!({ "time": long, "to": "UTC" }));
    assert!(why.contains("past the"), "{why}");
}
