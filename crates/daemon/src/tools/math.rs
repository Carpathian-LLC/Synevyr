//! `math.calculate`: arithmetic a model hands to the daemon rather than working out itself.
//!
//! The grammar, loosest binding first:
//!
//! ```text
//! expr  := term (("+" | "-") term)*
//! term  := unary (("*" | "/" | "%") unary)*
//! unary := ("+" | "-") unary | power
//! power := atom ("^" unary)?
//! atom  := number | name "(" expr ")" | name | "(" expr ")"
//! ```
//!
//! So `-2^2` is `-4` and `2^3^2` is `512`. Numbers are 64-bit floating point, which holds
//! every whole number up to 2^53 exactly.

#[cfg(test)]
mod tests;

/// The longest expression accepted, in characters.
pub const MAX_LENGTH: usize = 1_000;
/// How deeply signs, powers, parentheses and functions may nest.
pub const MAX_DEPTH: usize = 64;
/// From this size up, and below [`SMALL`], a result is written in scientific notation.
const LARGE: f64 = 1e15;
/// See [`LARGE`].
const SMALL: f64 = 1e-6;

/// Why an expression has no value. Each message is written for the model that sent it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MathError {
    /// Nothing to work out.
    #[error("The expression is empty.")]
    Empty,
    /// Longer than [`MAX_LENGTH`].
    #[error("The expression is longer than {MAX_LENGTH} characters.")]
    TooLong,
    /// Nests deeper than [`MAX_DEPTH`].
    #[error("The expression nests deeper than {MAX_DEPTH} levels.")]
    TooDeep,
    /// A character or token where it can't go.
    #[error("Unexpected `{found}` at character {at}.")]
    Unexpected {
        /// What was found.
        found: String,
        /// Where, counting from 1.
        at: usize,
    },
    /// The expression stopped where more was needed.
    #[error("The expression ends where a number or `(` should come.")]
    EndedEarly,
    /// A name that is neither a function nor a constant.
    #[error(
        "`{0}` isn't a known name. Functions: sqrt, abs, round, floor, ceil, ln, log10, exp, \
         sin, cos, tan. Constants: pi, e."
    )]
    UnknownName(String),
    /// A function written without its argument, such as `sqrt 4`.
    #[error("`{0}` is a function, so its argument goes in parentheses, such as `{0}(2)`.")]
    NoArgument(String),
    /// A constant written with an argument, such as `pi(2)`.
    #[error("`{0}` is a constant, so it takes no parentheses. To multiply, write `{0} * 2`.")]
    NotAFunction(String),
    /// A division or remainder by zero.
    #[error("Division by zero.")]
    DivisionByZero,
    /// A step gave infinity or no number at all, such as the square root of a negative.
    #[error("The result isn't a finite number.")]
    NotFinite,
}

/// The value of `expression`, written the way a calculator shows it.
///
/// # Errors
///
/// Fails when the expression doesn't parse, divides by zero, or leaves the finite numbers.
pub fn calculate(expression: &str) -> Result<String, MathError> {
    if expression.chars().count() > MAX_LENGTH {
        return Err(MathError::TooLong);
    }
    let tokens = tokens(expression)?;
    if tokens.is_empty() {
        return Err(MathError::Empty);
    }
    let mut parser = Parser { tokens: &tokens, next: 0, depth: 0 };
    let value = parser.expr()?;
    if let Some(extra) = parser.peek() {
        return Err(extra.unexpected());
    }
    Ok(written(value))
}

/// `value` as text: whole and everyday numbers in full, very large or very small ones in
/// scientific notation, and never `-0`.
fn written(value: f64) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    let size = value.abs();
    if size >= LARGE || (size < SMALL && size > 0.0) {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Number(f64),
    Name(String),
    Symbol(char),
}

#[derive(Debug, Clone, PartialEq)]
struct Token {
    kind: Kind,
    /// Where it starts, counting characters from 1.
    at: usize,
}

impl Token {
    fn unexpected(&self) -> MathError {
        let found = match &self.kind {
            Kind::Number(number) => number.to_string(),
            Kind::Name(name) => name.clone(),
            Kind::Symbol(symbol) => symbol.to_string(),
        };
        MathError::Unexpected { found, at: self.at }
    }
}

fn tokens(expression: &str) -> Result<Vec<Token>, MathError> {
    let chars: Vec<char> = expression.chars().collect();
    let mut tokens = Vec::new();
    let mut next = 0;
    while let Some(&c) = chars.get(next) {
        let at = next + 1;
        if c.is_whitespace() {
            next += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let end = number_end(&chars, next);
            let text: String = chars.get(next..end).unwrap_or_default().iter().collect();
            let number = text.parse().map_err(|_| MathError::Unexpected { found: text, at })?;
            tokens.push(Token { kind: Kind::Number(number), at });
            next = end;
        } else if c.is_ascii_alphabetic() {
            let end = run_end(&chars, next, |c| c.is_ascii_alphanumeric());
            let name: String = chars.get(next..end).unwrap_or_default().iter().collect();
            tokens.push(Token { kind: Kind::Name(name.to_ascii_lowercase()), at });
            next = end;
        } else if "+-*/%^()".contains(c) {
            tokens.push(Token { kind: Kind::Symbol(c), at });
            next += 1;
        } else {
            return Err(MathError::Unexpected { found: c.to_string(), at });
        }
    }
    Ok(tokens)
}

/// Where the number starting at `start` ends: its digits and points, then an exponent such as
/// `e-3` when digits follow the `e`.
fn number_end(chars: &[char], start: usize) -> usize {
    let end = run_end(chars, start, |c| c.is_ascii_digit() || c == '.');
    if !matches!(chars.get(end), Some('e' | 'E')) {
        return end;
    }
    let digits = end + 1 + usize::from(matches!(chars.get(end + 1), Some('+' | '-')));
    let digits_end = run_end(chars, digits, |c| c.is_ascii_digit());
    if digits_end > digits { digits_end } else { end }
}

/// Where the run of characters matching `keep` from `start` ends.
fn run_end(chars: &[char], start: usize, keep: impl Fn(char) -> bool) -> usize {
    let rest = chars.get(start..).unwrap_or_default();
    start + rest.iter().take_while(|c| keep(**c)).count()
}

struct Parser<'a> {
    tokens: &'a [Token],
    next: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next)
    }

    /// Takes the next token when it is one of `symbols`.
    fn eat(&mut self, symbols: &[char]) -> Option<char> {
        match self.peek().map(|token| &token.kind) {
            Some(Kind::Symbol(symbol)) if symbols.contains(symbol) => {
                let symbol = *symbol;
                self.next += 1;
                Some(symbol)
            }
            Some(_) | None => None,
        }
    }

    fn expr(&mut self) -> Result<f64, MathError> {
        let mut value = self.term()?;
        while let Some(symbol) = self.eat(&['+', '-']) {
            let right = self.term()?;
            value = finite(if symbol == '+' { value + right } else { value - right })?;
        }
        Ok(value)
    }

    fn term(&mut self) -> Result<f64, MathError> {
        let mut value = self.unary()?;
        while let Some(symbol) = self.eat(&['*', '/', '%']) {
            let right = self.unary()?;
            if symbol != '*' && right == 0.0 {
                return Err(MathError::DivisionByZero);
            }
            value = finite(match symbol {
                '*' => value * right,
                '/' => value / right,
                _ => value % right,
            })?;
        }
        Ok(value)
    }

    fn unary(&mut self) -> Result<f64, MathError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(MathError::TooDeep);
        }
        let value = match self.eat(&['+', '-']) {
            Some('-') => self.unary().map(|value| -value),
            Some(_) => self.unary(),
            None => self.power(),
        };
        self.depth -= 1;
        value
    }

    fn power(&mut self) -> Result<f64, MathError> {
        let base = self.atom()?;
        if self.eat(&['^']).is_none() {
            return Ok(base);
        }
        let exponent = self.unary()?;
        finite(base.powf(exponent))
    }

    fn atom(&mut self) -> Result<f64, MathError> {
        let token = self.peek().ok_or(MathError::EndedEarly)?.clone();
        self.next += 1;
        match token.kind {
            Kind::Number(number) => finite(number),
            Kind::Symbol('(') => self.closed(),
            Kind::Name(name) if self.eat(&['(']).is_some() => {
                let argument = self.closed()?;
                let apply = function(&name).ok_or_else(|| misnamed(&name))?;
                finite(apply(argument))
            }
            Kind::Name(name) => constant(&name).ok_or_else(|| misnamed(&name)),
            Kind::Symbol(_) => Err(token.unexpected()),
        }
    }

    /// The expression after an opening parenthesis, through its closing one.
    fn closed(&mut self) -> Result<f64, MathError> {
        let value = self.expr()?;
        match self.eat(&[')']) {
            Some(_) => Ok(value),
            None => Err(self.peek().map_or(MathError::EndedEarly, Token::unexpected)),
        }
    }
}

/// The function `name` names, or `None` when it names none.
fn function(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "sqrt" => f64::sqrt,
        "abs" => f64::abs,
        "round" => f64::round,
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        "ln" => f64::ln,
        "log10" => f64::log10,
        "exp" => f64::exp,
        "sin" => f64::sin,
        "cos" => f64::cos,
        "tan" => f64::tan,
        _ => return None,
    })
}

/// The value of the constant `name`, or `None` when it names none.
fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        _ => None,
    }
}

/// Why `name` can't stand where it was written: a function needs its argument, a constant
/// takes none, and any other name isn't known.
fn misnamed(name: &str) -> MathError {
    let name = name.to_owned();
    if function(&name).is_some() {
        MathError::NoArgument(name)
    } else if constant(&name).is_some() {
        MathError::NotAFunction(name)
    } else {
        MathError::UnknownName(name)
    }
}

fn finite(value: f64) -> Result<f64, MathError> {
    if value.is_finite() { Ok(value) } else { Err(MathError::NotFinite) }
}
