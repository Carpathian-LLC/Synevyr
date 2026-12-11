//! The clock tools: showing a time in another zone, adding a length of time to one, working
//! out how long it is between two, and converting a number between units. Each works only on
//! what it's given and the time zone database the daemon carries, so each is G0.

#[cfg(test)]
mod tests;
mod units;

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, Unit, ZonedDateTime};
use serde::Deserialize;
use serde_json::{Value, json};

use super::builtin::{Builtin, arguments_of, string};

/// The most characters a time, a zone, a length of time or a unit may hold: room for the
/// longest a person writes, such as `2026-12-09T14:30:00.123456789+02:00[America/Argentina/
/// ComodRivadavia]`.
const MAX_FIELD_CHARS: usize = 100;

/// The zone a time that names none is read in.
const DEFAULT_ZONE: &str = "UTC";

/// The units `time.between` gives its answer in, largest first.
const LARGEST_UNITS: [&str; 7] =
    ["years", "months", "weeks", "days", "hours", "minutes", "seconds"];

/// A clock tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockTool {
    /// `time.add`.
    TimeAdd,
    /// `time.between`.
    TimeBetween,
    /// `time.convert`.
    TimeConvert,
    /// `units.convert`.
    UnitsConvert,
}

impl ClockTool {
    /// Every clock tool, by name.
    pub(super) const ALL: [Self; 4] =
        [Self::TimeAdd, Self::TimeBetween, Self::TimeConvert, Self::UnitsConvert];

    /// The name clients and the protocol use.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::TimeAdd => "time.add",
            Self::TimeBetween => "time.between",
            Self::TimeConvert => "time.convert",
            Self::UnitsConvert => "units.convert",
        }
    }

    /// What it does, in the words a model reads.
    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::TimeAdd => {
                "Adds a length of time to a date or time, such as 3 weeks or -90 minutes, and \
                 returns the new time. Days and months follow the calendar in the time's zone."
            }
            Self::TimeBetween => {
                "Works out how long it is from one date or time to another, in years, months, \
                 days, hours and minutes, and in total days and hours."
            }
            Self::TimeConvert => {
                "Shows a date and time in another time zone, such as Asia/Tokyo, with its offset \
                 from UTC and its weekday."
            }
            Self::UnitsConvert => {
                "Converts a number from one unit to another of the same kind, such as miles to \
                 kilometers, pounds to kilograms or Fahrenheit to Celsius."
            }
        }
    }

    /// Its properties, and the ones it requires.
    pub(super) fn schema(self) -> (Value, Value) {
        match self {
            Self::TimeAdd => (
                json!({
                    "time": time_property(),
                    "zone": zone_property(),
                    "add": string("How long, such as 3 weeks, -90 minutes or P1DT2H.")
                }),
                json!(["time", "add"]),
            ),
            Self::TimeBetween => (
                json!({
                    "start": time_property(),
                    "end": time_property(),
                    "zone": zone_property(),
                    "largest": { "type": "string", "enum": LARGEST_UNITS,
                        "description": "The largest unit in the answer. years unless given." }
                }),
                json!(["start", "end"]),
            ),
            Self::TimeConvert => (
                json!({
                    "time": time_property(),
                    "zone": zone_property(),
                    "to": string("The time zone to show it in, such as Asia/Tokyo.")
                }),
                json!(["time", "to"]),
            ),
            Self::UnitsConvert => units::schema(),
        }
    }

    /// Runs a call with `arguments`.
    pub(super) fn run(self, arguments: &Value) -> Result<String, String> {
        let tool = Builtin::Clock(self);
        let answer = match self {
            Self::TimeAdd => {
                let Added { time, zone, add } = arguments_of(tool, arguments)?;
                let start = moment(&time, zone.as_deref())?;
                let span = length(&add)?;
                let end = start.checked_add(span).map_err(|e| format!("{e}."))?;
                shown(&end)
            }
            Self::TimeBetween => {
                let Between { start, end, zone, largest } = arguments_of(tool, arguments)?;
                let start = moment(&start, zone.as_deref())?;
                let end = moment(&end, zone.as_deref())?;
                between(&start, &end, largest.as_deref())?
            }
            Self::TimeConvert => {
                let Converted { time, zone, to } = arguments_of(tool, arguments)?;
                let zoned = moment(&time, zone.as_deref())?;
                shown(&zoned.with_time_zone(time_zone(&to)?))
            }
            Self::UnitsConvert => {
                let units::Asked { value, from, to } = arguments_of(tool, arguments)?;
                units::convert(value, field(&from)?, field(&to)?)?
            }
        };
        Ok(answer.to_string())
    }
}

/// A time property.
fn time_property() -> Value {
    string(
        "A date or time, such as 2026-12-09, 2026-12-09T14:30, 2026-12-09T14:30Z or \
         2026-12-09T14:30[Europe/Kyiv].",
    )
}

/// The zone a time is read in.
fn zone_property() -> Value {
    string("The time zone a time that names none is in, such as Europe/Kyiv. UTC unless given.")
}

/// `text` trimmed, or why it's too long to be a time, zone or unit.
fn field(text: &str) -> Result<&str, String> {
    let text = text.trim();
    let length = text.chars().count();
    if length > MAX_FIELD_CHARS {
        return Err(format!(
            "A time, zone or unit is {length} characters, past the {MAX_FIELD_CHARS} one may hold."
        ));
    }
    Ok(text)
}

/// The time zone `name` names.
fn time_zone(name: &str) -> Result<TimeZone, String> {
    let name = field(name)?;
    TimeZone::get(name).map_err(|_| {
        format!("No time zone is called {name}. Use a name such as Europe/Kyiv or America/Chicago.")
    })
}

/// The time `time` names, read in `zone` when it names no zone or offset itself.
fn moment(time: &str, zone: Option<&str>) -> Result<ZonedDateTime, String> {
    let time = field(time)?;
    if let Ok(zoned) = time.parse::<ZonedDateTime>() {
        return Ok(zoned);
    }
    let zone = time_zone(zone.unwrap_or(DEFAULT_ZONE))?;
    let out_of_range = |e: jiff::Error| format!("{time} is out of range: {e}.");
    if let Ok(stamp) = time.parse::<Timestamp>() {
        return Ok(stamp.to_zoned_datetime(zone));
    }
    if let Ok(civil) = time.parse::<DateTime>() {
        return civil.to_zoned_datetime(zone).map_err(out_of_range);
    }
    if let Ok(date) = time.parse::<Date>() {
        return date.to_zoned_datetime(zone).map_err(out_of_range);
    }
    Err(format!(
        "{time} isn't a date or time I can read. Write it as 2026-12-09, 2026-12-09T14:30 or \
         2026-12-09T14:30Z."
    ))
}

/// The length of time `text` names, in words or as ISO 8601.
fn length(text: &str) -> Result<Span, String> {
    let text = field(text)?;
    text.parse().map_err(|_| {
        format!(
            "{text} isn't a length of time I can read. Write it as 3 weeks, -90 minutes or P1DT2H."
        )
    })
}

/// `zoned` as the clock tools return a time.
fn shown(zoned: &ZonedDateTime) -> Value {
    json!({
        "time": zoned.to_string(),
        "zone": zoned.time_zone().iana_name(),
        "offset": zoned.offset().to_string(),
        "weekday": zoned.strftime("%A").to_string(),
        "utc": zoned.timestamp().to_string()
    })
}

/// How long it is from `start` to `end`, in units no larger than `largest`.
fn between(
    start: &ZonedDateTime,
    end: &ZonedDateTime,
    largest: Option<&str>,
) -> Result<Value, String> {
    let largest = match largest.map_or("years", str::trim) {
        "years" => Unit::Year,
        "months" => Unit::Month,
        "weeks" => Unit::Week,
        "days" => Unit::Day,
        "hours" => Unit::Hour,
        "minutes" => Unit::Minute,
        "seconds" => Unit::Second,
        other => {
            let known = LARGEST_UNITS.join(", ");
            return Err(format!("No unit is called {other}. Use one of {known}."));
        }
    };
    let failed = |e: jiff::Error| format!("{e}.");
    let span = start.until((largest, end)).map_err(failed)?;
    let days = span.total((Unit::Day, start)).map_err(failed)?;
    let hours = span.total((Unit::Hour, start)).map_err(failed)?;
    Ok(json!({
        "span": format!("{span:#}"),
        "iso": span.to_string(),
        "total_days": units::tidy(days),
        "total_hours": units::tidy(hours)
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Added {
    time: String,
    zone: Option<String>,
    add: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Between {
    start: String,
    end: String,
    zone: Option<String>,
    largest: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Converted {
    time: String,
    zone: Option<String>,
    to: String,
}
