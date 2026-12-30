//! Typed affine calc arithmetic. Numbers scale lengths; incompatible dimensions
//! and non-finite results invalidate the entire declaration.
use super::{
    length_pct_from_parts, parse_raw, raw_to_px, strip_ascii_case_suffix, LengthPct, RawLength,
};

// Chrome's behavior for extreme angles differs from ordinary f64 reduction.
// Keep unverified magnitudes out of the supported calculated-angle path.
// Dimensionless transform calculations use the same conservative bound.
const MAX_CALCULATED_ANGLE: f64 = 1_000_000_000.0;

#[derive(Clone, Copy)]
struct Value {
    pct: f32,
    px: f32,
    wide: f64,
    number: bool,
}

impl Value {
    fn scale(self, factor: f32, wide_factor: f64) -> Self {
        Self {
            pct: self.pct * factor,
            px: self.px * factor,
            wide: self.wide * wide_factor,
            ..self
        }
    }

    fn combine(self, rhs: Self, op: u8) -> Option<Self> {
        match op {
            b'+' | b'-' if self.number == rhs.number => {
                let sign = if op == b'+' { 1.0 } else { -1.0 };
                Some(Self {
                    pct: self.pct + sign * rhs.pct,
                    px: self.px + sign * rhs.px,
                    wide: self.wide + f64::from(sign) * rhs.wide,
                    ..self
                })
            }
            b'*' if rhs.number => Some(self.scale(rhs.px, rhs.wide)),
            b'*' if self.number => Some(rhs.scale(self.px, self.wide)),
            b'/' if rhs.number && rhs.px != 0.0 => Some(self.scale(1.0 / rhs.px, 1.0 / rhs.wide)),
            _ => None,
        }
    }
}

struct Parser<'a> {
    source: &'a str,
    offset: usize,
    font_size: f32,
    angle: bool,
}

impl Parser<'_> {
    fn whitespace(&mut self) {
        while self
            .source
            .as_bytes()
            .get(self.offset)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.offset += 1;
        }
    }

    fn expression(&mut self, min_precedence: u8, depth: u8) -> Option<Value> {
        let mut value = self.atom(depth)?;
        loop {
            let before_space = self.offset;
            self.whitespace();
            let Some(&op) = self.source.as_bytes().get(self.offset) else {
                break;
            };
            let precedence = operator_precedence(op);
            if precedence < min_precedence {
                self.offset = before_space;
                break;
            }
            if precedence == 1 {
                self.sum_spacing(before_space)?;
            }
            self.offset += 1;
            let rhs = self.expression(precedence + 1, depth)?;
            value = value.combine(rhs, op)?;
            self.validate_angle(value.wide)?;
        }
        Some(value)
    }

    fn sum_spacing(&self, before_space: usize) -> Option<()> {
        (self.offset > before_space
            && self
                .source
                .as_bytes()
                .get(self.offset + 1)
                .is_some_and(u8::is_ascii_whitespace))
        .then_some(())
    }

    fn atom(&mut self, depth: u8) -> Option<Value> {
        if depth >= 64 {
            return None;
        }
        self.whitespace();
        let tail = self.source.get(self.offset..)?;
        if tail
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("calc("))
        {
            self.offset += 4;
        }
        if self.source.as_bytes().get(self.offset) == Some(&b'(') {
            self.offset += 1;
            let value = self.expression(1, depth + 1)?;
            self.whitespace();
            if self.source.as_bytes().get(self.offset) != Some(&b')') {
                return None;
            }
            self.offset += 1;
            return Some(value);
        }
        self.numeric()
    }

    fn numeric(&mut self) -> Option<Value> {
        let start = self.number_start()?;
        let bytes = self.source.as_bytes();
        let number_end = self.offset;
        while bytes
            .get(self.offset)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'%')
        {
            self.offset += 1;
        }
        let token = &self.source[start..self.offset];
        if self.offset == number_end {
            return self.number_value(token);
        }
        if self.angle {
            return self.angle_value(token);
        }
        let (pct, px) = match parse_raw(token)? {
            RawLength::Pct(pct) => (pct, 0.0),
            raw => (0.0, raw_to_px(raw, self.font_size, 0.0)),
        };
        Some(Value {
            pct,
            px,
            wide: f64::from(px),
            number: false,
        })
    }

    fn number_start(&mut self) -> Option<usize> {
        let start = self.offset;
        let bytes = self.source.as_bytes();
        if matches!(bytes.get(self.offset), Some(b'+' | b'-')) {
            self.offset += 1;
        }
        while bytes
            .get(self.offset)
            .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
        {
            self.offset += 1;
        }
        if self.offset > start && bytes[self.offset - 1] == b'.' {
            return None;
        }
        self.exponent();
        Some(start)
    }

    fn validate_angle(&self, value: f64) -> Option<()> {
        if self.angle && (!value.is_finite() || value.abs() > MAX_CALCULATED_ANGLE) {
            return None;
        }
        Some(())
    }

    fn number_value(&self, token: &str) -> Option<Value> {
        let px: f32 = token.parse().ok()?;
        let wide = if self.angle {
            token.parse::<f64>().ok()?
        } else {
            f64::from(px)
        };
        self.validate_angle(wide)?;
        Some(Value {
            pct: 0.0,
            px,
            wide,
            number: true,
        })
    }

    fn angle_value(&self, token: &str) -> Option<Value> {
        let degrees = angle_token(token)?;
        self.validate_angle(degrees)?;
        Some(Value {
            pct: 0.0,
            px: degrees as f32,
            wide: degrees,
            number: false,
        })
    }

    fn exponent(&mut self) {
        let bytes = self.source.as_bytes();
        if !matches!(bytes.get(self.offset), Some(b'e' | b'E')) {
            return;
        }
        let mut end = self.offset + 1;
        if matches!(bytes.get(end), Some(b'+' | b'-')) {
            end += 1;
        }
        let start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if end > start {
            self.offset = end;
        }
    }
}

fn angle_token(token: &str) -> Option<f64> {
    for (unit, factor) in [
        ("deg", 1.0),
        ("grad", 0.9),
        ("turn", 360.0),
        ("rad", 180.0 / std::f64::consts::PI),
    ] {
        if let Some(number) = strip_ascii_case_suffix(token, unit) {
            return number.parse::<f64>().ok().map(|value| value * factor);
        }
    }
    None
}

pub(super) fn parse(source: &str, font_size: f32) -> Option<LengthPct> {
    let value = parse_value(source, font_size, false, false)?;
    Some(length_pct_from_parts(value.pct, value.px))
}

pub(super) fn angle(source: &str) -> Option<f64> {
    let value = parse_value(source, 0.0, true, false)?.wide;
    value.is_finite().then_some(value)
}

pub(super) fn number(source: &str) -> Option<f64> {
    // Wide arithmetic applies the same bounds; the final value must be unitless.
    // An angle unit may be parsed as an intermediate but cannot form a number.
    parse_value(source, 0.0, true, true).map(|value| value.wide)
}

fn parse_value(source: &str, font_size: f32, angle: bool, number: bool) -> Option<Value> {
    // Rust accepts more whitespace than CSS.
    if source
        .chars()
        .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))
    {
        return None;
    }
    let source = source.trim();
    if !source.get(..5)?.eq_ignore_ascii_case("calc(") {
        return None;
    }
    let mut parser = Parser {
        source,
        offset: 0,
        font_size,
        angle,
    };
    let value = parser.atom(0)?;
    parser.whitespace();
    if parser.offset != source.len() || value.number != number {
        return None;
    }
    if !value.pct.is_finite() || !value.px.is_finite() {
        return None;
    }
    Some(value)
}

fn operator_precedence(op: u8) -> u8 {
    match op {
        b'+' | b'-' => 1,
        b'*' | b'/' => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_numeric_helpers_preserve_wide_precision_and_angle_limits() {
        assert_eq!(number("calc(1000000000 - 1)"), Some(999_999_999.0));
        assert_eq!(angle("calc(1000000000deg)"), Some(1_000_000_000.0));
        assert_eq!(angle("calc(1000000001deg)"), None);
        assert_eq!(angle("calc(1000000000deg + 1deg)"), None);
        assert_eq!(number("calc(1e309)"), None);
        assert_eq!(
            parse("calc(1000000001px)", 16.0),
            Some(LengthPct::Px(1_000_000_000.0))
        );
    }

    #[test]
    fn mui_arithmetic_and_precedence() {
        let value = parse("calc(100% * 4 / 12 - (12 - 4) * (32px / 12))", 16.0).unwrap();
        assert!((value.resolve(1152.0).unwrap() - 362.6667).abs() < 0.001);
        assert_eq!(
            parse("calc(2 * (3px + calc(4px / 2)))", 16.0),
            Some(LengthPct::Px(10.0))
        );
        assert_eq!(parse("calc(1e+2px / 2)", 16.0), Some(LengthPct::Px(50.0)));
        assert_eq!(parse("CaLc(2em * -2)", 10.0), Some(LengthPct::Px(-40.0)));
    }

    #[test]
    fn calc_uses_css_whitespace() {
        assert_eq!(number("calc(1\x0c + 1)"), Some(2.0));
        assert_eq!(number("calc(1\x0b + 1)"), None);
        assert_eq!(angle("calc(1deg\x0b + 1deg)"), None);
        assert_eq!(number("calc(1. + 1)"), None);
        assert_eq!(number("calc(1.e2)"), None);
        assert_eq!(number("calc(.5 + 1)"), Some(1.5));
    }

    #[test]
    fn invalid_arithmetic_is_not_partially_accepted() {
        for source in [
            "calc(10px +)",
            "calc(10px 2px)",
            "calc(10px+ 2px)",
            "calc(10px +2px)",
            "calc(10px * 2px)",
            "calc(10px / 0)",
            "calc(1 / 2px)",
            "calc(1px + 2)",
            "calc(1e39px)",
            "calc(2 * 3)",
            "calc((1px)",
            "calc()",
            "calc(1px) extra",
            "calc(1px) * 2",
            "calc(1px) + 2px",
            "calc(1px) / 2",
        ] {
            assert!(parse(source, 16.0).is_none(), "{source}");
        }
        assert!(parse(
            &format!("calc({}1px{})", "(".repeat(65), ")".repeat(65)),
            16.0
        )
        .is_none());
    }
}
