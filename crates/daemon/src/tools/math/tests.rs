use proptest::prelude::*;

use super::{MAX_DEPTH, MAX_LENGTH, MathError, calculate, written};

#[test]
fn calculate_follows_precedence_and_associativity() {
    for (expression, value) in [
        ("2+3*4", "14"),
        ("(2+3)*4", "20"),
        ("-2^2", "-4"),
        ("2^3^2", "512"),
        ("2^-1", "0.5"),
        ("10 % 4", "2"),
        ("7 - 2 - 1", "4"),
        ("24 / 4 / 2", "3"),
        ("--3", "3"),
    ] {
        assert_eq!(calculate(expression).as_deref(), Ok(value), "{expression}");
    }
}

#[test]
fn calculate_knows_its_functions_and_constants_in_any_case() {
    for (expression, value) in [
        ("sqrt(16) + abs(-3)", "7"),
        ("round(2.5) + floor(2.7) + ceil(2.1)", "8"),
        ("ln(1) + log10(10) + exp(0)", "2"),
        ("sin(0) + cos(0) + tan(0)", "1"),
        ("PI", "3.141592653589793"),
    ] {
        assert_eq!(calculate(expression).as_deref(), Ok(value), "{expression}");
    }
}

#[test]
fn calculate_writes_numbers_the_way_a_calculator_shows_them() {
    for (expression, value) in [
        ("0.1 + 0.2", "0.30000000000000004"),
        ("1e3", "1000"),
        ("1.5E-7", "1.5e-7"),
        ("2^60", "1.152921504606847e18"),
        ("-0", "0"),
        ("0 * -5", "0"),
        (".5", "0.5"),
    ] {
        assert_eq!(calculate(expression).as_deref(), Ok(value), "{expression}");
    }
}

#[test]
fn calculate_refuses_what_has_no_value_saying_why() {
    let unexpected = |found: &str, at| MathError::Unexpected { found: found.into(), at };
    for (expression, error) in [
        ("", MathError::Empty),
        ("   ", MathError::Empty),
        ("1/0", MathError::DivisionByZero),
        ("5 % 0", MathError::DivisionByZero),
        ("sqrt(-1)", MathError::NotFinite),
        ("10^400", MathError::NotFinite),
        ("1e999", MathError::NotFinite),
        ("2 +", MathError::EndedEarly),
        ("(2", MathError::EndedEarly),
        ("2)", unexpected(")", 2)),
        ("2 $ 3", unexpected("$", 3)),
        ("1.2.3", unexpected("1.2.3", 1)),
        ("2e", unexpected("e", 2)),
        ("sqrt(2 3)", unexpected("3", 8)),
        ("foo(2)", MathError::UnknownName("foo".into())),
        ("tau", MathError::UnknownName("tau".into())),
    ] {
        assert_eq!(calculate(expression), Err(error), "{expression}");
    }
}

#[test]
fn calculate_names_a_function_without_its_argument_or_a_constant_called_as_one() {
    for (expression, error) in [
        ("sqrt 4", MathError::NoArgument("sqrt".into())),
        ("2 * ABS", MathError::NoArgument("abs".into())),
        ("pi(2)", MathError::NotAFunction("pi".into())),
    ] {
        assert_eq!(calculate(expression), Err(error), "{expression}");
    }
}

#[test]
fn calculate_refuses_nesting_past_the_limit_and_takes_it_at_the_limit() {
    let nested = |depth: usize| format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(calculate(&nested(MAX_DEPTH - 1)).as_deref(), Ok("1"));
    assert_eq!(calculate(&nested(MAX_DEPTH)), Err(MathError::TooDeep));
    assert_eq!(calculate(&"-".repeat(MAX_DEPTH + 1)), Err(MathError::TooDeep));
}

#[test]
fn calculate_refuses_an_expression_longer_than_the_limit() {
    let long = format!("1{}", "+1".repeat(MAX_LENGTH / 2));
    assert_eq!(calculate(&long), Err(MathError::TooLong));
}

/// An expression tree, to print and to evaluate directly.
#[derive(Debug, Clone)]
enum Tree {
    Number(u16),
    Negative(Box<Tree>),
    Apply(char, Box<Tree>, Box<Tree>),
}

impl Tree {
    /// Fully parenthesized, so the printed form names exactly this tree.
    fn printed(&self) -> String {
        match self {
            Self::Number(number) => number.to_string(),
            Self::Negative(inner) => format!("(-{})", inner.printed()),
            Self::Apply(symbol, left, right) => {
                format!("({} {symbol} {})", left.printed(), right.printed())
            }
        }
    }

    /// The value, or `None` where the calculator must refuse.
    fn value(&self) -> Option<f64> {
        let value = match self {
            Self::Number(number) => f64::from(*number),
            Self::Negative(inner) => -inner.value()?,
            Self::Apply(symbol, left, right) => {
                let (left, right) = (left.value()?, right.value()?);
                match symbol {
                    '+' => left + right,
                    '-' => left - right,
                    '*' => left * right,
                    _ if right == 0.0 => return None,
                    _ => left / right,
                }
            }
        };
        value.is_finite().then_some(value)
    }
}

fn tree() -> impl Strategy<Value = Tree> {
    let leaf = any::<u16>().prop_map(Tree::Number);
    leaf.prop_recursive(6, 48, 2, |inner| {
        prop_oneof![
            inner.clone().prop_map(|tree| Tree::Negative(Box::new(tree))),
            (prop::sample::select(vec!['+', '-', '*', '/']), inner.clone(), inner).prop_map(
                |(symbol, left, right)| Tree::Apply(symbol, Box::new(left), Box::new(right))
            ),
        ]
    })
}

proptest! {
    #[test]
    fn calculate_never_panics_on_any_text(text in "\\PC{0,200}") {
        let _ = calculate(&text);
    }

    #[test]
    fn calculate_of_a_printed_tree_is_its_direct_value(tree in tree()) {
        let expected = tree.value().map(written);
        prop_assert_eq!(calculate(&tree.printed()).ok(), expected, "{}", tree.printed());
    }

    #[test]
    fn calculate_sums_whole_numbers_exactly(
        numbers in prop::collection::vec(-1_000_000_i32..1_000_000, 1..40)
    ) {
        let expression =
            numbers.iter().map(|n| format!("({n})")).collect::<Vec<_>>().join(" + ");
        let sum: i64 = numbers.iter().map(|n| i64::from(*n)).sum();
        prop_assert_eq!(calculate(&expression), Ok(sum.to_string()));
    }
}
