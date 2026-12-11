//! `units.convert`: a number from one unit to another of the same kind. Each unit is held as
//! how many of its kind's base unit it is, by the exact definitions NIST SP 811 gives, so a
//! conversion is one multiply and one divide. Temperature, whose scales don't share a zero, is
//! converted through kelvin.

use serde::Deserialize;
use serde_json::{Value, json};

use super::super::builtin::string;

/// The significant digits a converted number keeps: more than any measurement holds, while a
/// float's last-place noise, as in 0.30000000000000004, is dropped.
const SIGNIFICANT_DIGITS: usize = 12;

/// The size of a Fahrenheit degree in kelvin.
const FAHRENHEIT_DEGREE: f64 = 5.0 / 9.0;

/// A unit: the names it answers to, and how many of its kind's base unit one of it is. A name
/// with an `s` added answers too, so plurals that only add one aren't listed.
type Unit = (&'static [&'static str], f64);

/// Lengths, in meters.
const LENGTHS: [Unit; 9] = [
    (&["mm", "millimeter"], 0.001),
    (&["cm", "centimeter"], 0.01),
    (&["m", "meter"], 1.0),
    (&["km", "kilometer"], 1_000.0),
    (&["in", "inch", "inches"], 0.0254),
    (&["ft", "foot", "feet"], 0.3048),
    (&["yd", "yard"], 0.9144),
    (&["mi", "mile"], 1_609.344),
    (&["nmi", "nautical mile"], 1_852.0),
];

/// Masses, in kilograms.
const MASSES: [Unit; 7] = [
    (&["mg", "milligram"], 0.000_001),
    (&["g", "gram"], 0.001),
    (&["kg", "kilogram"], 1.0),
    (&["t", "tonne"], 1_000.0),
    (&["oz", "ounce"], 0.028_349_523_125),
    (&["lb", "pound"], 0.453_592_37),
    (&["st", "stone"], 6.350_293_18),
];

/// Volumes, in liters, the customary ones as the US measures them.
const VOLUMES: [Unit; 10] = [
    (&["ml", "milliliter"], 0.001),
    (&["l", "liter"], 1.0),
    (&["m3", "cubic meter"], 1_000.0),
    (&["tsp", "teaspoon"], 0.004_928_921_593_75),
    (&["tbsp", "tablespoon"], 0.014_786_764_781_25),
    (&["fl oz", "floz", "fluid ounce"], 0.029_573_529_562_5),
    (&["cup"], 0.236_588_236_5),
    (&["pt", "pint"], 0.473_176_473),
    (&["qt", "quart"], 0.946_352_946),
    (&["gal", "gallon"], 3.785_411_784),
];

/// Areas, in square meters.
const AREAS: [Unit; 6] = [
    (&["m2", "square meter"], 1.0),
    (&["km2", "square kilometer"], 1_000_000.0),
    (&["ha", "hectare"], 10_000.0),
    (&["acre"], 4_046.856_422_4),
    (&["ft2", "square foot", "square feet"], 0.092_903_04),
    (&["mi2", "square mile"], 2_589_988.110_336),
];

/// Speeds, in meters per second.
const SPEEDS: [Unit; 4] = [
    (&["m/s", "meters per second"], 1.0),
    (&["km/h", "kph", "kilometers per hour"], 1_000.0 / 3_600.0),
    (&["mph", "miles per hour"], 0.447_04),
    (&["kn", "knot"], 1_852.0 / 3_600.0),
];

/// Data sizes, in bytes, with SI and binary prefixes.
const DATA: [Unit; 9] = [
    (&["bit"], 0.125),
    (&["b", "byte"], 1.0),
    (&["kb", "kilobyte"], 1e3),
    (&["mb", "megabyte"], 1e6),
    (&["gb", "gigabyte"], 1e9),
    (&["tb", "terabyte"], 1e12),
    (&["kib", "kibibyte"], 1_024.0),
    (&["mib", "mebibyte"], 1_048_576.0),
    (&["gib", "gibibyte"], 1_073_741_824.0),
];

/// Lengths of time, in seconds.
const DURATIONS: [Unit; 5] = [
    (&["ms", "millisecond"], 0.001),
    (&["s", "sec", "second"], 1.0),
    (&["min", "minute"], 60.0),
    (&["h", "hr", "hour"], 3_600.0),
    (&["d", "day"], 86_400.0),
];

/// Temperature scales: each degree's size in kelvin, with kelvin at the scale's zero added by
/// [`ZEROS`], since the scales don't share a zero.
const TEMPERATURES: [Unit; 3] = [
    (&["c", "°c", "celsius"], 1.0),
    (&["f", "°f", "fahrenheit"], FAHRENHEIT_DEGREE),
    (&["k", "kelvin"], 1.0),
];

/// Kelvin at the zero of each scale in [`TEMPERATURES`], in the same order: water freezes at
/// 273.15 K, and 0 °F is 459.67 Fahrenheit degrees above absolute zero.
const ZEROS: [f64; 3] = [273.15, 459.67 * FAHRENHEIT_DEGREE, 0.0];

/// Each kind of quantity, by the name an answer gives it, with its units.
const KINDS: [(&str, &[Unit]); 8] = [
    ("length", &LENGTHS),
    ("mass", &MASSES),
    ("volume", &VOLUMES),
    ("area", &AREAS),
    ("speed", &SPEEDS),
    ("data size", &DATA),
    ("length of time", &DURATIONS),
    ("temperature", &TEMPERATURES),
];

/// `units.convert`'s arguments.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asked {
    pub(super) value: f64,
    pub(super) from: String,
    pub(super) to: String,
}

/// `units.convert`'s properties, all required.
pub(super) fn schema() -> (Value, Value) {
    let properties = json!({
        "value": { "type": "number", "description": "The number to convert." },
        "from": string("Its unit, such as mi, kg, °F, cups or GiB."),
        "to": string("The unit to convert it to, of the same kind, such as km.")
    });
    (properties, json!(["value", "from", "to"]))
}

/// `value` in `from` converted to `to`.
pub(super) fn convert(value: f64, from: &str, to: &str) -> Result<Value, String> {
    if !value.is_finite() {
        return Err("The value needs to be a finite number.".into());
    }
    let (from_kind, from_unit) = found(from)?;
    let (to_kind, to_unit) = found(to)?;
    if from_kind != to_kind {
        return Err(format!(
            "{from} is a {from_kind} and {to} is a {to_kind}, so one can't become the other."
        ));
    }
    let converted = if from_kind == "temperature" {
        let kelvin = value * from_unit.1 + zero(from_unit);
        (kelvin - zero(to_unit)) / to_unit.1
    } else {
        value * from_unit.1 / to_unit.1
    };
    if !converted.is_finite() {
        return Err(format!("{value} {from} is too large to show in {to}."));
    }
    Ok(json!({ "value": tidy(converted), "from": from, "to": to }))
}

/// `value` kept to [`SIGNIFICANT_DIGITS`] significant digits.
pub(super) fn tidy(value: f64) -> f64 {
    let precision = SIGNIFICANT_DIGITS.saturating_sub(1);
    format!("{value:.precision$e}").parse().unwrap_or(value)
}

/// The kind and unit `name` names, without regard to case, and taking a plural that adds `s`.
fn found(name: &str) -> Result<(&'static str, Unit), String> {
    let lower = name.to_lowercase();
    let singular = lower.strip_suffix('s').unwrap_or(&lower);
    for (kind, units) in KINDS {
        for &unit in units {
            if unit.0.contains(&lower.as_str()) || unit.0.contains(&singular) {
                return Ok((kind, unit));
            }
        }
    }
    Err(format!("No unit is called {name}. Use a short name such as km, lb, gal, mph, GB or °C."))
}

/// Kelvin at the zero of the temperature scale `unit` is.
fn zero(unit: Unit) -> f64 {
    let at = TEMPERATURES.iter().position(|scale| scale.0 == unit.0);
    at.and_then(|at| ZEROS.get(at)).copied().unwrap_or(0.0)
}
