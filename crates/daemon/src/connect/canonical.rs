//! Canonical JSON, RFC 8785 (JCS): object members sorted by their names' UTF-16 code units,
//! no whitespace, strings escaped as ECMAScript does, and numbers written as ECMAScript does.
//! Remote connect signs, seals and hashes these bytes, so the browser and the daemon must write
//! the same ones for the same value.

use serde_json::{Number, Value};

use super::ConnectError;

/// The largest magnitude an integral float is written without an exponent: below it, the
/// shortest decimal form ECMAScript and `serde_json` write agree.
const PLAIN_LIMIT: f64 = 1e16;
/// The smallest magnitude a fraction is written without an exponent, by the same reasoning.
const FRACTION_FLOOR: f64 = 1e-5;

/// `value` as canonical JSON bytes.
///
/// # Errors
///
/// Fails with [`ConnectError::Malformed`] for a number whose ECMAScript form uses an
/// exponent, which no call or result Synevyr sends holds.
pub fn canonical(value: &Value) -> Result<Vec<u8>, ConnectError> {
    let mut out = String::new();
    append(value, &mut out)?;
    Ok(out.into_bytes())
}

/// Appends `value`, canonical, to `out`.
fn append(value: &Value, out: &mut String) -> Result<(), ConnectError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&number_text(number)?),
        Value::String(text) => out.push_str(&quoted(text)),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                append(item, out)?;
            }
            out.push(']');
        }
        Value::Object(members) => {
            let mut names: Vec<&String> = members.keys().collect();
            names.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
            out.push('{');
            for (at, name) in names.into_iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                out.push_str(&quoted(name));
                out.push(':');
                if let Some(member) = members.get(name) {
                    append(member, out)?;
                }
            }
            out.push('}');
        }
    }
    Ok(())
}

/// `text` quoted. `serde_json` escapes exactly the characters JCS does, with lowercase hex.
fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// `number` as ECMAScript writes it.
fn number_text(number: &Number) -> Result<String, ConnectError> {
    if number.is_i64() || number.is_u64() {
        return Ok(number.to_string());
    }
    let float = number.as_f64().unwrap_or(f64::NAN);
    let magnitude = float.abs();
    if magnitude == 0.0 {
        return Ok("0".to_owned());
    }
    if float.fract() == 0.0 && magnitude < PLAIN_LIMIT {
        return Ok(format!("{float:.0}"));
    }
    if (FRACTION_FLOOR..PLAIN_LIMIT).contains(&magnitude) {
        return Ok(number.to_string());
    }
    Err(ConnectError::Malformed(format!("the number {number} has no canonical form here")))
}
