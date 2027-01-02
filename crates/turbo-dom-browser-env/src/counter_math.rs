//! Bounded number/angle math for integer counter descriptors.
use super::{
    counter_calc_extreme, counter_css_number, counter_numeric_literal, CounterCalcBudget,
    COUNTER_CALC_DEPTH,
};
use cssparser::{ParseError, Parser, Token};

#[derive(Clone)]
struct Value {
    number: f64,
    angle: i16,
    length: i16,
    time: i16,
    frequency: i16,
    resolution: i16,
    unit: &'static str,
    expression: Option<String>,
    unresolved: bool,
    function: bool,
    bare_function: bool,
    known: bool,
    unit_value: Option<f64>,
}
type Parsed<'i> = Result<Value, ParseError<'i, ()>>;

impl Value {
    fn scalar(number: f64) -> Self {
        Self {
            number,
            angle: 0,
            length: 0,
            time: 0,
            frequency: 0,
            resolution: 0,
            unit: "",
            expression: None,
            unresolved: false,
            function: false,
            bare_function: false,
            known: true,
            unit_value: None,
        }
    }
    fn with_number(&self, number: f64) -> Self {
        Self {
            number,
            ..self.clone()
        }
    }
    fn number<'i>(&self, input: &Parser<'i, '_>) -> Result<f64, ParseError<'i, ()>> {
        if self.scalar_type() {
            Ok(self.number)
        } else {
            Err(input.new_custom_error(()))
        }
    }
    fn same<'i>(&self, rhs: &Self, input: &Parser<'i, '_>) -> Result<(), ParseError<'i, ()>> {
        if self.angle == rhs.angle
            && self.length == rhs.length
            && self.time == rhs.time
            && self.frequency == rhs.frequency
            && self.resolution == rhs.resolution
        {
            Ok(())
        } else {
            Err(input.new_custom_error(()))
        }
    }
    fn scalar_type(&self) -> bool {
        self.angle == 0
            && self.length == 0
            && self.time == 0
            && self.frequency == 0
            && self.resolution == 0
    }
    fn atom(&self) -> String {
        self.expression.clone().unwrap_or_else(|| {
            format!(
                "{}{}",
                counter_css_number(self.unit_value.unwrap_or(self.number)),
                self.unit
            )
        })
    }
    fn operand(&self) -> String {
        match &self.expression {
            Some(value) if !self.function => format!("({value})"),
            Some(value) => value.clone(),
            None => self.atom(),
        }
    }
}

pub(super) fn parse<'i>(
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Result<f64, ParseError<'i, ()>> {
    let result = value(input, depth, budget)?;
    let number = result.number(input)?;
    budget.unresolved = !result.known;
    budget.serialization = result.expression.map(|text| {
        if result.bare_function {
            text
        } else {
            format!("calc({text})")
        }
    });
    Ok(number)
}

#[cfg(test)]
pub(super) fn parse_sum<'i>(
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Result<f64, ParseError<'i, ()>> {
    sum(input, depth, budget)?.number(input)
}

fn literal(raw: f64, rounded: f32, budget: &mut CounterCalcBudget) -> f64 {
    if raw.abs() > f64::from(f32::MAX) {
        budget.exceptional = true;
        return f64::from(f32::MAX).copysign(raw);
    }
    if rounded == 0.0 && raw != 0.0 {
        budget.exceptional = true;
    }
    raw
}

fn constant(name: &str, budget: &mut CounterCalcBudget) -> Option<f64> {
    let number = match name.to_ascii_lowercase().as_str() {
        "pi" => std::f64::consts::PI,
        "e" => std::f64::consts::E,
        "infinity" => f64::INFINITY,
        "-infinity" => f64::NEG_INFINITY,
        "nan" => f64::NAN,
        _ => return None,
    };
    if !number.is_finite() {
        budget.exceptional = true;
    }
    Some(number)
}

fn angle_scale(unit: &str) -> Option<f64> {
    match unit.to_ascii_lowercase().as_str() {
        "deg" => Some(1.0),
        "grad" => Some(0.9),
        "turn" => Some(360.0),
        "rad" => Some(180.0 / std::f64::consts::PI),
        _ => None,
    }
}

fn dimension(unit: &str, number: f64, initial_font_size: Option<f64>) -> Option<Value> {
    if let Some(scale) = angle_scale(unit) {
        return Some(Value {
            number: number * scale,
            angle: 1,
            unit: "deg",
            ..Value::scalar(0.0)
        });
    }
    let lower = unit.to_ascii_lowercase();
    let relative = [
        "em", "rem", "ex", "rex", "ch", "rch", "cap", "rcap", "ic", "ric", "lh", "rlh", "vw", "vh",
        "vi", "vb", "vmin", "vmax", "svw", "svh", "svi", "svb", "svmin", "svmax", "lvw", "lvh",
        "lvi", "lvb", "lvmin", "lvmax", "dvw", "dvh", "dvi", "dvb", "dvmin", "dvmax", "cqw", "cqh",
        "cqi", "cqb", "cqmin", "cqmax",
    ];
    if let Some(unit) = relative.iter().copied().find(|name| *name == lower) {
        let basis = if unit == "em" || unit == "rem" {
            initial_font_size
        } else {
            None
        };
        return Some(Value {
            number: basis.map_or(f64::NAN, |basis| number * basis),
            known: basis.is_some(),
            unit_value: Some(number),
            length: 1,
            unit,
            unresolved: true,
            ..Value::scalar(0.0)
        });
    }
    let mut value = Value::scalar(number);
    match lower.as_str() {
        "s" | "ms" => {
            value.time = 1;
            value.unit = "s";
            if lower == "ms" {
                value.number *= 0.001;
            }
            return Some(value);
        }
        "hz" | "khz" => {
            value.frequency = 1;
            value.unit = "hz";
            if lower == "khz" {
                value.number *= 1000.0;
            }
            return Some(value);
        }
        "dppx" | "x" | "dpi" | "dpcm" => {
            value.resolution = 1;
            value.unit = "dppx";
            value.number *= match lower.as_str() {
                "dpi" => 1.0 / 96.0,
                "dpcm" => 2.54 / 96.0,
                _ => 1.0,
            };
            return Some(value);
        }
        _ => {}
    }
    let scale = match lower.as_str() {
        "px" => 1.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        _ => return None,
    };
    Some(Value {
        number: number * scale,
        length: 1,
        unit: "px",
        ..Value::scalar(0.0)
    })
}

fn value<'i>(
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    if depth > COUNTER_CALC_DEPTH || budget.remaining == 0 {
        return Err(input.new_custom_error(()));
    }
    budget.remaining -= 1;
    input.skip_whitespace();
    let start = input.position();
    match input.next()?.clone() {
        Token::Number { value, .. } => {
            let raw = counter_numeric_literal(input.slice_from(start)).unwrap_or(f64::from(value));
            Ok(Value::scalar(literal(raw, value, budget)))
        }
        Token::Dimension { value, unit, .. } => {
            let raw = counter_numeric_literal(input.slice_from(start)).unwrap_or(f64::from(value));
            budget.exceptional = true;
            dimension(&unit, literal(raw, value, budget), budget.initial_font_size)
                .ok_or_else(|| input.new_custom_error(()))
        }
        Token::Ident(name) => constant(&name, budget)
            .map(Value::scalar)
            .ok_or_else(|| input.new_custom_error(())),
        Token::ParenthesisBlock => input.parse_nested_block(|nested| {
            let result = sum(nested, depth + 1, budget)?;
            nested.expect_exhausted()?;
            Ok(result)
        }),
        Token::Function(name) => input.parse_nested_block(|nested| {
            let result = function(&name.to_ascii_lowercase(), nested, depth + 1, budget)?;
            nested.expect_exhausted()?;
            Ok(result)
        }),
        _ => Err(input.new_custom_error(())),
    }
}

fn product<'i>(
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    let mut result = value(input, depth, budget)?;
    loop {
        let operator = input.try_parse(|p| match p.next()?.clone() {
            Token::Delim(op @ ('*' | '/')) => Ok(op),
            _ => Err(p.new_custom_error::<_, ()>(())),
        });
        let Ok(operator) = operator else {
            break;
        };
        let rhs = value(input, depth, budget)?;
        let simple = result.expression.is_none() && rhs.expression.is_none();
        let folds = simple && (rhs.scalar_type() || operator == '*' && result.scalar_type());
        let expression =
            (!folds).then(|| format!("{} {operator} {}", result.operand(), rhs.operand()));
        let unit = if result.scalar_type() && operator == '*' {
            rhs.unit
        } else {
            result.unit
        };
        let unit_value = if folds {
            if result.scalar_type() && operator == '*' {
                rhs.unit_value.map(|value| value * result.number)
            } else {
                result.unit_value.map(|value| {
                    if operator == '*' {
                        value * rhs.number
                    } else {
                        value / rhs.number
                    }
                })
            }
        } else {
            None
        };
        if operator == '*' {
            result.number *= rhs.number;
            result.angle += rhs.angle;
            result.length += rhs.length;
            result.time += rhs.time;
            result.frequency += rhs.frequency;
            result.resolution += rhs.resolution;
        } else {
            if rhs.number == 0.0 {
                budget.exceptional = true;
            }
            result.number /= rhs.number;
            result.angle -= rhs.angle;
            result.length -= rhs.length;
            result.time -= rhs.time;
            result.frequency -= rhs.frequency;
            result.resolution -= rhs.resolution;
        }
        // Each dimension exponent is bounded by the 1,024 input tokens, below i16.
        result.unit_value = unit_value;
        result.expression = expression;
        result.unresolved |= rhs.unresolved;
        result.known &= rhs.known;
        result.function = false;
        result.bare_function = false;
        result.unit = if folds { unit } else { "" };
        if !result.number.is_finite() {
            budget.exceptional = true;
        }
    }
    Ok(result)
}

pub(super) fn whitespace<'i>(
    input: &mut Parser<'i, '_>,
    budget: &mut CounterCalcBudget,
) -> Result<(), ParseError<'i, ()>> {
    loop {
        if budget.remaining == 0 {
            return Err(input.new_custom_error(()));
        }
        budget.remaining -= 1;
        match input.next_including_whitespace_and_comments()? {
            Token::WhiteSpace(_) => return Ok(()),
            Token::Comment(_) => {}
            _ => return Err(input.new_custom_error(())),
        }
    }
}

fn sum<'i>(input: &mut Parser<'i, '_>, depth: usize, budget: &mut CounterCalcBudget) -> Parsed<'i> {
    let mut result = product(input, depth, budget)?;
    loop {
        let op = input.try_parse(|p| {
            whitespace(p, budget)?;
            let op = match p.next()?.clone() {
                Token::Delim(op @ ('+' | '-')) => op,
                _ => return Err(p.new_custom_error::<_, ()>(())),
            };
            whitespace(p, budget)?;
            Ok(op)
        });
        let Ok(op) = op else {
            break;
        };
        let rhs = product(input, depth, budget)?;
        result.same(&rhs, input)?;
        let expression =
            (result.expression.is_some() || rhs.expression.is_some() || result.unit != rhs.unit)
                .then(|| format!("{} {op} {}", result.operand(), rhs.operand()));
        let unit_value = if expression.is_none() {
            result
                .unit_value
                .zip(rhs.unit_value)
                .map(|(a, b)| if op == '+' { a + b } else { a - b })
        } else {
            None
        };
        result.number = if op == '+' {
            result.number + rhs.number
        } else {
            result.number - rhs.number
        };
        result.unit_value = unit_value;
        result.expression = expression;
        result.unresolved |= rhs.unresolved;
        result.known &= rhs.known;
        result.function = false;
        result.bare_function = false;
    }
    Ok(result)
}

fn sign(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() {
        value
    } else {
        value.signum()
    }
}

fn finish(name: &str, args: &[&Value], mut result: Value) -> Value {
    result.unresolved = args.iter().any(|arg| arg.unresolved);
    result.known = args.iter().all(|arg| arg.known);
    if args
        .iter()
        .any(|arg| arg.expression.is_some() || arg.unresolved)
    {
        let text = args
            .iter()
            .map(|arg| arg.atom())
            .collect::<Vec<_>>()
            .join(", ");
        result.expression = Some(format!("{name}({text})"));
        result.function = true;
        result.bare_function = matches!(
            name,
            "min" | "max" | "clamp" | "round" | "mod" | "rem" | "abs" | "sign"
        );
    }
    result
}

fn extremum<'i>(
    name: &str,
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    let mut result = sum(input, depth, budget)?;
    if name == "clamp" {
        input.expect_comma()?;
        let middle = sum(input, depth, budget)?;
        input.expect_comma()?;
        let upper = sum(input, depth, budget)?;
        result.same(&middle, input)?;
        result.same(&upper, input)?;
        let output = result.with_number(counter_calc_extreme(
            result.number,
            counter_calc_extreme(middle.number, upper.number, true),
            false,
        ));
        return Ok(finish(name, &[&result, &middle, &upper], output));
    }
    let mut args = vec![result.atom()];
    let mut complex = result.expression.is_some() || result.unresolved;
    while input.try_parse(Parser::expect_comma).is_ok() {
        let next = sum(input, depth, budget)?;
        result.same(&next, input)?;
        args.push(next.atom());
        complex |= next.expression.is_some() || next.unresolved;
        result.unresolved |= next.unresolved;
        result.known &= next.known;
        result.number = counter_calc_extreme(result.number, next.number, name == "min");
    }
    if complex {
        result.expression = Some(format!("{name}({})", args.join(", ")));
        result.function = true;
        result.bare_function = true;
    }
    Ok(result)
}

fn function<'i>(
    name: &str,
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    match name {
        "calc" => return sum(input, depth, budget),
        "min" | "max" | "clamp" => return extremum(name, input, depth, budget),
        "abs" => {
            let v = sum(input, depth, budget)?;
            return Ok(finish(name, &[&v], v.with_number(v.number.abs())));
        }
        "sign" => {
            let v = sum(input, depth, budget)?;
            return Ok(finish(name, &[&v], Value::scalar(sign(v.number))));
        }
        _ => {}
    }
    // These functions need full precision, including on shallow inputs.
    budget.exceptional = true;
    match name {
        "round" => round_arguments(input, depth, budget),
        "hypot" => hypot(input, depth, budget),
        "atan2" | "pow" | "mod" | "rem" | "log" => binary(name, input, depth, budget),
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sqrt" | "exp" => {
            unary(name, input, depth, budget)
        }
        _ => Err(input.new_custom_error(())),
    }
}

fn sin_degrees(value: f64) -> f64 {
    let reduced = value % 360.0;
    let reduced = if reduced > 180.0 {
        reduced - 360.0
    } else if reduced < -180.0 {
        reduced + 360.0
    } else {
        reduced
    };
    let absolute = reduced.abs();
    if absolute == 90.0 {
        return 1.0f64.copysign(reduced);
    }
    let small = if absolute > 90.0 {
        180.0 - absolute
    } else {
        absolute
    };
    if small == 0.0 {
        return 0.0;
    }
    small.to_radians().sin().copysign(reduced)
}

fn trig(name: &str, value: f64) -> f64 {
    let reduced = value % 360.0;
    let distance = reduced.abs();
    let distance = if distance > 180.0 {
        360.0 - distance
    } else {
        distance
    };
    let cosine = sin_degrees(90.0 - distance);
    match name {
        "sin" => sin_degrees(value),
        "cos" => cosine,
        _ => {
            if reduced % 180.0 == 0.0 {
                0.0
            } else if reduced == 90.0 || reduced == -270.0 {
                f64::INFINITY
            } else if reduced == -90.0 || reduced == 270.0 {
                f64::NEG_INFINITY
            } else {
                value.to_radians().tan()
            }
        }
    }
}

fn unary<'i>(
    name: &str,
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    let value = sum(input, depth, budget)?;
    if matches!(name, "sin" | "cos" | "tan") {
        if value.length != 0
            || value.time != 0
            || value.frequency != 0
            || value.resolution != 0
            || value.angle != 0 && value.angle != 1
        {
            return Err(input.new_custom_error(()));
        }
        let degrees = if value.angle == 0 {
            value.number.to_degrees()
        } else {
            value.number
        };
        return Ok(finish(name, &[&value], Value::scalar(trig(name, degrees))));
    }
    let number = value.number(input)?;
    let (number, angle) = match name {
        "asin" => (number.asin().to_degrees(), 1),
        "acos" => (number.acos().to_degrees(), 1),
        "atan" => (number.atan().to_degrees(), 1),
        "sqrt" => (number.sqrt(), 0),
        _ => (number.exp(), 0),
    };
    Ok(finish(
        name,
        &[&value],
        Value {
            number,
            angle,
            unit: if angle == 1 { "deg" } else { "" },
            ..Value::scalar(0.0)
        },
    ))
}

fn hypot<'i>(
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    let mut result = sum(input, depth, budget)?;
    let mut args = vec![result.atom()];
    let mut complex = result.expression.is_some() || result.unresolved;
    result.number = result.number.abs();
    while input.try_parse(Parser::expect_comma).is_ok() {
        let next = sum(input, depth, budget)?;
        result.same(&next, input)?;
        args.push(next.atom());
        complex |= next.expression.is_some() || next.unresolved;
        result.unresolved |= next.unresolved;
        result.known &= next.known;
        result.number = if result.number.is_nan() || next.number.is_nan() {
            f64::NAN
        } else {
            result.number.hypot(next.number)
        };
    }
    if complex {
        result.expression = Some(format!("hypot({})", args.join(", ")));
        result.function = true;
        result.bare_function = true;
    }
    Ok(result)
}

fn binary<'i>(
    name: &str,
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    let left = sum(input, depth, budget)?;
    if name == "log" && input.is_exhausted() {
        return Ok(finish(
            name,
            &[&left],
            Value::scalar(left.number(input)?.ln()),
        ));
    }
    input.expect_comma()?;
    let right = sum(input, depth, budget)?;
    left.same(&right, input)?;
    let a = left.number;
    let b = right.number;
    let result = match name {
        "atan2" => Value {
            number: a.atan2(b).to_degrees(),
            angle: 1,
            unit: "deg",
            ..Value::scalar(0.0)
        },
        "mod" | "rem" => left.with_number(remainder(a, b, name == "mod")),
        _ => {
            left.number(input)?;
            let number = if a.is_nan() || b.is_nan() {
                f64::NAN
            } else if name == "log" {
                if b == 1.0 || b < 0.0 {
                    f64::NAN
                } else {
                    a.ln() / b.ln()
                }
            } else if a.abs() == 1.0 && b.is_infinite() {
                f64::NAN
            } else {
                a.powf(b)
            };
            Value::scalar(number)
        }
    };
    Ok(finish(name, &[&left, &right], result))
}

fn remainder(a: f64, b: f64, modulo: bool) -> f64 {
    if a.is_nan() || b.is_nan() || b == 0.0 || a.is_infinite() {
        return f64::NAN;
    }
    if b.is_infinite() {
        return if modulo && a.is_sign_negative() != b.is_sign_negative() {
            f64::NAN
        } else {
            a
        };
    }
    let remainder = a % b;
    if !modulo {
        return remainder;
    }
    if remainder == 0.0 {
        return 0.0f64.copysign(b);
    }
    if remainder.is_sign_negative() == b.is_sign_negative() {
        remainder
    } else {
        remainder + b
    }
}

#[derive(Clone, Copy)]
enum Rounding {
    Nearest,
    Up,
    Down,
    Zero,
}

fn round_arguments<'i>(
    input: &mut Parser<'i, '_>,
    depth: usize,
    budget: &mut CounterCalcBudget,
) -> Parsed<'i> {
    let strategy = input
        .try_parse(|p| {
            let name = p.expect_ident_cloned()?;
            let result = match name.to_ascii_lowercase().as_str() {
                "nearest" => Rounding::Nearest,
                "up" => Rounding::Up,
                "down" => Rounding::Down,
                "to-zero" => Rounding::Zero,
                _ => return Err(p.new_custom_error::<_, ()>(())),
            };
            p.expect_comma()?;
            Ok(result)
        })
        .unwrap_or(Rounding::Nearest);
    let value = sum(input, depth, budget)?;
    let explicit_step = !input.is_exhausted();
    let step = if !explicit_step {
        value.number(input)?;
        Value::scalar(1.0)
    } else {
        input.expect_comma()?;
        sum(input, depth, budget)?
    };
    value.same(&step, input)?;
    let mut result = finish(
        "round",
        &[&value, &step],
        value.with_number(round(value.number, step.number, strategy)),
    );
    if result.expression.is_some() {
        let prefix = match strategy {
            Rounding::Nearest => "",
            Rounding::Up => "up, ",
            Rounding::Down => "down, ",
            Rounding::Zero => "to-zero, ",
        };
        let default_step = step.scalar_type()
            && !step.unresolved
            && step.expression.is_none()
            && step.number == 1.0;
        let step = if explicit_step && !default_step {
            format!(", {}", step.atom())
        } else {
            String::new()
        };
        result.expression = Some(format!("round({prefix}{}{step})", value.atom()));
    }
    Ok(result)
}

fn round(a: f64, b: f64, strategy: Rounding) -> f64 {
    let step = b.abs();
    if a.is_nan() || step.is_nan() || step == 0.0 || a.is_infinite() && step.is_infinite() {
        return f64::NAN;
    }
    if a.is_infinite() {
        return a;
    }
    if step.is_infinite() {
        return match strategy {
            Rounding::Up if a > 0.0 => f64::INFINITY,
            Rounding::Down if a < 0.0 => f64::NEG_INFINITY,
            _ => 0.0f64.copysign(a),
        };
    }
    let quotient = a / step;
    if !quotient.is_finite() || quotient.fract() == 0.0 {
        return a;
    }
    let result = match strategy {
        Rounding::Up => quotient.ceil(),
        Rounding::Down => quotient.floor(),
        Rounding::Zero => quotient.trunc(),
        Rounding::Nearest => {
            if quotient - quotient.floor() < 0.5 {
                quotient.floor()
            } else {
                quotient.ceil()
            }
        }
    };
    result * step
}
