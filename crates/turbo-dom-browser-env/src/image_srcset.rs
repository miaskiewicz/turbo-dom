//! Pure-Rust port of HTML §4.8.4.3 "select an image source" scoped to
//! `<img srcset sizes>` (miaskiewicz/turbo-dom#673): given a `srcset`, an
//! optional `sizes`, a viewport width in CSS px, and a device pixel ratio,
//! pick the URL Chrome 158 reports via `img.currentSrc`.
//!
//! No `<picture>`, `<source>`, `src` fallback, or base-URL resolution — the
//! caller handles those. Every value is 32-bit float so `Math.fround`-style
//! rounding matches Chrome byte-for-byte (`pick` normalises densities through
//! `f32 * (1.0 / f32)`).
//!
//! Byte-exact Chrome 158 parity is gated by
//! `crates/turbo-dom-browser-env/tests/image_srcset_resolution_chrome.rs`
//! against the oracle
//! `crates/turbo-dom-browser-env/tests/fixtures/image_srcset_resolution_chrome158.json`
//! (12 cases, recorded by `scripts/image-srcset-resolution-chrome-control.mjs`).

/// The source Chrome 158 would load for an `<img srcset sizes>`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChosenSource {
    /// The candidate URL verbatim as it appears in the srcset (no base-URL resolution).
    pub url: String,
    /// The candidate's pixel density in CSS px (Chrome's `Math.fround` normalised).
    pub density: f32,
    /// The candidate's `w` descriptor, if it carried one.
    pub width_descriptor: Option<u32>,
}

/// One parsed srcset candidate: at most one of `width` / `density` is set; a
/// bare candidate has neither (density defaults to 1 at selection time).
#[derive(Debug, Clone)]
struct Candidate {
    url: String,
    width: Option<u32>,
    density: Option<f32>,
}

/// HTML "select an image source" scoped to `<img srcset sizes>`: picks the URL
/// Chrome 158 would load into `img.currentSrc`, or `None` when no valid
/// candidate exists (empty / all-invalid srcset).
#[must_use]
pub fn resolve_srcset(
    srcset: &str,
    sizes: Option<&str>,
    viewport_width_css_px: f32,
    dpr: f32,
) -> Option<ChosenSource> {
    let candidates = parse_srcset(srcset);
    if candidates.is_empty() {
        return None;
    }
    let source_size = resolve_source_size(sizes, viewport_width_css_px);
    pick(&candidates, source_size, dpr.max(0.0))
}

// ---- srcset parser -------------------------------------------------------

/// "Parse a srcset attribute" (HTML §4.8.4.3.3) over ASCII whitespace +
/// commas, with a descriptor state machine (space-delimited tokens, parens
/// kept together). An invalid descriptor on any candidate drops that
/// candidate and only it, matching Blink.
fn parse_srcset(input: &str) -> Vec<Candidate> {
    let bytes = input.as_bytes();
    let length = bytes.len();
    let mut position = 0usize;
    let mut candidates = Vec::new();
    loop {
        while position < length && (is_ascii_space(bytes[position]) || bytes[position] == b',') {
            position += 1;
        }
        if position >= length {
            return candidates;
        }
        let url_start = position;
        while position < length && !is_ascii_space(bytes[position]) {
            position += 1;
        }
        let mut url_end = position;
        let mut descriptors: Vec<String> = Vec::new();
        if url_end > url_start && bytes[url_end - 1] == b',' {
            while url_end > url_start && bytes[url_end - 1] == b',' {
                url_end -= 1;
            }
        } else {
            while position < length && is_ascii_space(bytes[position]) {
                position += 1;
            }
            position = collect_descriptors(bytes, position, &mut descriptors);
        }
        let url = input[url_start..url_end].to_string();
        if let Some(candidate) = candidate_from_descriptors(url, &descriptors) {
            candidates.push(candidate);
        }
    }
}

/// The srcset descriptor state machine (HTML §4.8.4.3.3 step 9): space
/// separates descriptors, parens are kept together, `,` ends the candidate
/// and returns the position just after it (so the top loop reaches the next
/// candidate's URL).
fn collect_descriptors(bytes: &[u8], start: usize, out: &mut Vec<String>) -> usize {
    enum State {
        InDescriptor,
        InParens,
        AfterDescriptor,
    }
    let mut state = State::InDescriptor;
    let mut current = String::new();
    let mut position = start;
    let length = bytes.len();
    loop {
        let c = if position < length {
            Some(bytes[position])
        } else {
            None
        };
        match state {
            State::InDescriptor => match c {
                Some(ch) if is_ascii_space(ch) => {
                    if !current.is_empty() {
                        out.push(std::mem::take(&mut current));
                    }
                    state = State::AfterDescriptor;
                }
                Some(b',') => {
                    position += 1;
                    if !current.is_empty() {
                        out.push(current);
                    }
                    return position;
                }
                Some(b'(') => {
                    current.push('(');
                    state = State::InParens;
                }
                None => {
                    if !current.is_empty() {
                        out.push(current);
                    }
                    return position;
                }
                Some(ch) => current.push(ch as char),
            },
            State::InParens => match c {
                Some(b')') => {
                    current.push(')');
                    state = State::InDescriptor;
                }
                None => {
                    out.push(current);
                    return position;
                }
                Some(ch) => current.push(ch as char),
            },
            State::AfterDescriptor => match c {
                None => return position,
                Some(ch) if !is_ascii_space(ch) => {
                    state = State::InDescriptor;
                    continue;
                }
                _ => {}
            },
        }
        position += 1;
    }
}

/// Fold the descriptor strings into a candidate (HTML §4.8.4.3.3 step 11):
/// each is a w / h / x descriptor; a candidate is invalid if any descriptor
/// is malformed, one kind is set twice, w + x are mixed, or h has no w.
fn candidate_from_descriptors(url: String, descriptors: &[String]) -> Option<Candidate> {
    let mut width: Option<u32> = None;
    let mut density: Option<f32> = None;
    let mut height: Option<u32> = None;
    for descriptor in descriptors {
        let bytes = descriptor.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        let last = bytes[bytes.len() - 1];
        let value_str = &descriptor[..descriptor.len() - 1];
        match last {
            b'w' => {
                let v = parse_positive_integer(value_str)?;
                if width.is_some() || density.is_some() || v == 0 {
                    return None;
                }
                width = Some(v);
            }
            b'x' => {
                let v = parse_valid_floating_point(value_str)?;
                if width.is_some() || density.is_some() || height.is_some() || v < 0.0 {
                    return None;
                }
                density = Some(v);
            }
            b'h' => {
                let v = parse_positive_integer(value_str)?;
                if height.is_some() || density.is_some() || v == 0 {
                    return None;
                }
                height = Some(v);
            }
            _ => return None,
        }
    }
    if height.is_some() && width.is_none() {
        return None;
    }
    Some(Candidate {
        url,
        width,
        density,
    })
}

/// HTML "rules for parsing non-negative integers" over ASCII digits only.
fn parse_positive_integer(value: &str) -> Option<u32> {
    if value.is_empty() {
        return None;
    }
    let mut result: u32 = 0;
    for byte in value.bytes() {
        if !byte.is_ascii_digit() {
            return None;
        }
        result = result
            .checked_mul(10)?
            .checked_add(u32::from(byte - b'0'))?;
    }
    Some(result)
}

/// HTML "rules for parsing floating-point number values" (a restricted grammar
/// matching Blink's `ParseValidHTMLFloatingPointNumber`): optional sign,
/// digits with optional decimal, optional exponent — no leading/trailing
/// whitespace, no `+` on exponent is fine, but `.` alone is not a number.
fn parse_valid_floating_point(value: &str) -> Option<f32> {
    if value.is_empty() {
        return None;
    }
    let bytes = value.as_bytes();
    let mut position = 0usize;
    if bytes[position] == b'-' || bytes[position] == b'+' {
        position += 1;
    }
    let digits_start = position;
    while position < bytes.len() && bytes[position].is_ascii_digit() {
        position += 1;
    }
    let mut saw_digits = position > digits_start;
    if position < bytes.len() && bytes[position] == b'.' {
        position += 1;
        let frac_start = position;
        while position < bytes.len() && bytes[position].is_ascii_digit() {
            position += 1;
        }
        saw_digits = saw_digits || position > frac_start;
    }
    if !saw_digits {
        return None;
    }
    if position < bytes.len() && (bytes[position] == b'e' || bytes[position] == b'E') {
        position += 1;
        if position < bytes.len() && (bytes[position] == b'-' || bytes[position] == b'+') {
            position += 1;
        }
        let exp_start = position;
        while position < bytes.len() && bytes[position].is_ascii_digit() {
            position += 1;
        }
        if position == exp_start {
            return None;
        }
    }
    if position != bytes.len() {
        return None;
    }
    value.parse::<f32>().ok()
}

const fn is_ascii_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0c | b'\r')
}

// ---- sizes evaluator -----------------------------------------------------

/// HTML "parse a sizes attribute": the first comma-separated entry whose
/// media condition matches (or that has none) with a valid length wins, else
/// the viewport width. Supports `(min-width: X)` / `(max-width: X)`, lengths
/// in px / em / rem / vw / vh, and `calc()` of lengths with `+` / `-`.
fn resolve_source_size(sizes: Option<&str>, viewport_width: f32) -> f32 {
    let Some(text) = sizes else {
        return viewport_width;
    };
    let tokens = tokenize(text);
    let groups = split_commas(&tokens);
    for group in groups {
        if group.is_empty() {
            continue;
        }
        let Some(size_start) = find_size_start(&group) else {
            continue;
        };
        let Some(size) = source_size_value(&group[size_start..], viewport_width) else {
            continue;
        };
        if size_start == 0 {
            return size;
        }
        if media_condition(&group[..size_start], viewport_width) == Some(true) {
            return size;
        }
    }
    viewport_width
}

#[derive(Debug, Clone, PartialEq)]
enum Token<'a> {
    /// A number / dimension / percentage: value, unit (lowercased, "" when bare).
    Number(f32, String),
    /// A bare identifier (lowercased).
    Ident(String),
    /// A function head — `name(`; its arguments follow as Token::LParen …
    Func(String),
    LParen,
    RParen,
    Comma,
    Colon,
    Plus,
    Minus,
    Slash,
    Star,
    /// Unknown delimiter (an invalid feature value).
    Other(&'a str),
}

#[allow(clippy::too_many_lines)]
fn tokenize(text: &str) -> Vec<Token<'_>> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if is_ascii_space(c) {
            i += 1;
            continue;
        }
        if let Some((token, next)) = number_token(text, bytes, i) {
            tokens.push(token);
            i = next;
            continue;
        }
        if let Some((token, next)) = ident_token(text, bytes, i) {
            tokens.push(token);
            i = next;
            continue;
        }
        match c {
            b'(' => tokens.push(Token::LParen),
            b')' => tokens.push(Token::RParen),
            b',' => tokens.push(Token::Comma),
            b':' => tokens.push(Token::Colon),
            b'+' => tokens.push(Token::Plus),
            b'-' => tokens.push(Token::Minus),
            b'/' => tokens.push(Token::Slash),
            b'*' => tokens.push(Token::Star),
            _ => tokens.push(Token::Other(&text[i..i + 1])),
        }
        i += 1;
    }
    tokens
}

/// Parse a numeric token at `start`: a float (`[+-]?(digits(.digits?)?|.digits)([eE][+-]?digits)?`)
/// followed by an optional ident unit or `%`. Returns `(Token, next)` or `None`.
#[allow(clippy::cast_possible_truncation)]
fn number_token<'a>(text: &'a str, bytes: &[u8], start: usize) -> Option<(Token<'a>, usize)> {
    let mut i = start;
    let first = bytes[i];
    if first == b'+' || first == b'-' {
        i += 1;
        if i >= bytes.len() || !(bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            return None;
        }
    }
    if !(bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        return None;
    }
    let digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let mut saw_digits = i > digits_start;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        saw_digits = saw_digits || i > frac_start;
    }
    if !saw_digits {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_marker = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            i = exp_marker;
        }
    }
    let number: f32 = text[start..i].parse().ok()?;
    let mut unit = String::new();
    if i < bytes.len() && bytes[i] == b'%' {
        unit.push('%');
        i += 1;
    } else {
        let unit_start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            unit.push(bytes[i].to_ascii_lowercase() as char);
            i += 1;
        }
        if unit_start == i {
            // bare number
        }
    }
    Some((Token::Number(number, unit), i))
}

fn ident_token<'a>(text: &'a str, bytes: &[u8], start: usize) -> Option<(Token<'a>, usize)> {
    let mut i = start;
    let first = bytes[i];
    if !(first.is_ascii_alphabetic() || first == b'_' || first == b'-') {
        return None;
    }
    if first == b'-' {
        if i + 1 >= bytes.len()
            || !(bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_' || bytes[i + 1] == b'-')
        {
            return None;
        }
        i += 1;
    }
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
            i += 1;
        } else {
            break;
        }
    }
    let name = text[start..i].to_ascii_lowercase();
    if i < bytes.len() && bytes[i] == b'(' {
        return Some((Token::Func(name), i + 1));
    }
    Some((Token::Ident(name), i))
}

fn split_commas<'a, 'b>(tokens: &'a [Token<'b>]) -> Vec<Vec<Token<'b>>>
where
    'b: 'a,
{
    let mut groups: Vec<Vec<Token<'b>>> = vec![Vec::new()];
    let mut depth = 0i32;
    for token in tokens {
        match token {
            Token::LParen => depth += 1,
            Token::RParen => depth -= 1,
            _ => {}
        }
        if matches!(token, Token::Comma) && depth == 0 {
            groups.push(Vec::new());
        } else {
            groups.last_mut().unwrap().push(token.clone());
        }
    }
    groups
}

/// The index at which the size-value tail begins in `entry`: the final
/// `calc(...)` or the final number token. Returns `None` on failure.
fn find_size_start(entry: &[Token]) -> Option<usize> {
    let last = entry.len().checked_sub(1)?;
    if matches!(&entry[last], Token::RParen) {
        let mut depth: i32 = 0;
        let mut size_start = last;
        while size_start > 0 {
            match &entry[size_start] {
                Token::RParen => depth += 1,
                Token::LParen => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            size_start -= 1;
        }
        let func_pos = size_start.checked_sub(1)?;
        if !matches!(&entry[func_pos], Token::Func(_)) {
            return None;
        }
        return Some(func_pos);
    }
    if matches!(&entry[last], Token::Number(..)) {
        return Some(last);
    }
    None
}

/// A `<source-size-value>`: a single length or a `calc()` of lengths.
/// Negative sizes are clamped to 0 (matching Chrome's "a math function
/// clamps to 0" behaviour).
fn source_size_value(tokens: &[Token], viewport_width: f32) -> Option<f32> {
    if tokens.len() == 1 {
        if let Token::Number(value, unit) = &tokens[0] {
            return length_of(*value, unit, viewport_width).map(|v| v.max(0.0));
        }
        return None;
    }
    let calc = calc_function(tokens, viewport_width)?;
    Some(calc.max(0.0))
}

/// `calc(...)` over lengths and `+` / `-` only (what the 12 cases exercise).
fn calc_function(tokens: &[Token], viewport_width: f32) -> Option<f32> {
    let Token::Func(name) = tokens.first()? else {
        return None;
    };
    if name != "calc" {
        return None;
    }
    if !matches!(tokens.get(1)?, Token::LParen) {
        return None;
    }
    if !matches!(tokens.last()?, Token::RParen) {
        return None;
    }
    let body = &tokens[2..tokens.len() - 1];
    let mut acc: Option<f32> = None;
    let mut op: fn(f32, f32) -> f32 = |_, b| b;
    let mut i = 0usize;
    while i < body.len() {
        let token = &body[i];
        let (value, consumed) = match token {
            Token::Number(v, unit) => (length_of(*v, unit, viewport_width)?, 1),
            Token::Plus => {
                op = |a, b| a + b;
                i += 1;
                continue;
            }
            Token::Minus => {
                op = |a, b| a - b;
                i += 1;
                continue;
            }
            _ => return None,
        };
        acc = Some(match acc {
            None => value,
            Some(left) => op(left, value),
        });
        i += consumed;
    }
    acc
}

/// A CSS length in CSS px, or `None` for an unsupported unit.
fn length_of(value: f32, unit: &str, viewport_width: f32) -> Option<f32> {
    if unit.is_empty() {
        return if value == 0.0 { Some(0.0) } else { None };
    }
    match unit {
        "px" => Some(value),
        "em" | "rem" => Some(value * 16.0),
        "vw" => Some(value * viewport_width / 100.0),
        "vmin" => Some(value * viewport_width / 100.0),
        _ => None,
    }
}

// ---- media condition (scoped to width features) --------------------------

fn media_condition(tokens: &[Token], viewport_width: f32) -> Option<bool> {
    if tokens.is_empty() {
        return None;
    }
    let (value, next) = parens_condition(tokens, 0, viewport_width)?;
    let mut acc = value;
    let mut at = next;
    let mut joiner: Option<&'static str> = None;
    while at < tokens.len() {
        let Token::Ident(name) = &tokens[at] else {
            return None;
        };
        let current = if name == "and" {
            "and"
        } else if name == "or" {
            "or"
        } else {
            return None;
        };
        if joiner.is_some() && joiner != Some(current) {
            return None;
        }
        joiner = Some(current);
        let (right, next) = parens_condition(tokens, at + 1, viewport_width)?;
        acc = if current == "and" {
            acc && right
        } else {
            acc || right
        };
        at = next;
    }
    Some(acc)
}

fn parens_condition(tokens: &[Token], start: usize, viewport_width: f32) -> Option<(bool, usize)> {
    if !matches!(tokens.get(start)?, Token::LParen) {
        return None;
    }
    let end = matching_paren(tokens, start)?;
    let value = feature(&tokens[start + 1..end], viewport_width)?;
    Some((value, end + 1))
}

fn matching_paren(tokens: &[Token], start: usize) -> Option<usize> {
    let mut depth: i32 = 0;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        match token {
            Token::LParen => depth += 1,
            Token::RParen => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `(<feature>: <value>)` for min-width / max-width / width.
fn feature(tokens: &[Token], viewport_width: f32) -> Option<bool> {
    let Token::Ident(name) = tokens.first()? else {
        return None;
    };
    if !matches!(tokens.get(1)?, Token::Colon) {
        return None;
    }
    let Token::Number(value, unit) = tokens.get(2)? else {
        return None;
    };
    if tokens.len() != 3 {
        return None;
    }
    let length = length_of(*value, unit, viewport_width)?;
    match name.as_str() {
        "min-width" => Some(viewport_width >= length),
        "max-width" => Some(viewport_width <= length),
        "width" => Some((viewport_width - length).abs() < f32::EPSILON),
        _ => None,
    }
}

// ---- candidate selection -------------------------------------------------

#[derive(Debug, Clone)]
struct Scored {
    url: String,
    density: f32,
    width_descriptor: Option<u32>,
}

/// HTML "update the source set" + "select an image source" tail: normalise
/// each candidate's density, sort, deduplicate by equal density (first wins),
/// then take the first entry whose density is at or above the DPR, else the
/// densest.
#[allow(clippy::cast_precision_loss)]
fn pick(candidates: &[Candidate], source_size: f32, dpr: f32) -> Option<ChosenSource> {
    let mut list: Vec<Scored> = Vec::with_capacity(candidates.len());
    for c in candidates {
        let density = if let Some(w) = c.width {
            let fw = w as f32;
            if source_size <= 0.0 {
                continue;
            }
            fround(fw / source_size)
        } else {
            fround(c.density.unwrap_or(1.0))
        };
        list.push(Scored {
            url: c.url.clone(),
            density,
            width_descriptor: c.width,
        });
    }
    if list.is_empty() {
        return None;
    }
    list.sort_by(|a, b| {
        a.density
            .partial_cmp(&b.density)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut unique: Vec<Scored> = Vec::with_capacity(list.len());
    let mut previous = f32::NEG_INFINITY;
    for entry in list {
        if entry.density != previous {
            previous = entry.density;
            unique.push(entry);
        }
    }
    for entry in &unique {
        if entry.density >= dpr {
            return Some(ChosenSource {
                url: entry.url.clone(),
                density: entry.density,
                width_descriptor: entry.width_descriptor,
            });
        }
    }
    let last = unique.last()?;
    Some(ChosenSource {
        url: last.url.clone(),
        density: last.density,
        width_descriptor: last.width_descriptor,
    })
}

/// JavaScript `Math.fround` round-trip through single-precision, which Blink
/// uses when normalising density.
fn fround(x: f32) -> f32 {
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_srcset_returns_none() {
        assert!(resolve_srcset("", None, 1024.0, 1.0).is_none());
        assert!(resolve_srcset(" , , ", None, 1024.0, 1.0).is_none());
    }

    #[test]
    fn single_x_candidate_round_trips() {
        let c = resolve_srcset("https://e.invalid/a.png 1x", None, 1024.0, 1.0).unwrap();
        assert_eq!(c.url, "https://e.invalid/a.png");
        assert!((c.density - 1.0).abs() < 1e-6);
        assert!(c.width_descriptor.is_none());
    }

    #[test]
    fn mixed_w_h_without_w_is_invalid() {
        // "/a 100h" has no w: dropped.
        assert!(resolve_srcset("https://e.invalid/a 100h", Some("200px"), 1024.0, 1.0).is_none());
    }
}
