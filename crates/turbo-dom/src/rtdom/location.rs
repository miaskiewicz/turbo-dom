//! Pure-Rust port of the Location + History surface from
//! `src/runtime/stubs.mjs` (`makeLocation` / `makeHistory`).
//!
//! Standalone: no Tree dependency, no wasm/napi, no external crates. The JS
//! relies on the host `URL`; here we hand-parse the href (no `url` crate in
//! deps). Field semantics mirror the WHATWG `URL` fields the JS exposes:
//!   * `href`     — the parsed/normalized href
//!   * `protocol` — scheme + ":" (e.g. "https:")
//!   * `host`     — hostname[:port]
//!   * `hostname` — host without port
//!   * `port`     — port digits ("" if none)
//!   * `pathname` — path (defaults "/")
//!   * `search`   — query incl. leading "?" ("" if none)
//!   * `hash`     — fragment incl. leading "#" ("" if none)
//!   * `origin`   — protocol + "//" + host

/// Parsed location surface (mirrors `makeLocation`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Location {
    pub href: String,
    pub protocol: String,
    pub host: String,
    pub hostname: String,
    pub port: String,
    pub pathname: String,
    pub search: String,
    pub hash: String,
    pub origin: String,
}

impl Location {
    /// Hand-parse an href into its component fields.
    ///
    /// Grammar handled: `scheme:` then optional `//authority`, then
    /// `path`, then optional `?query`, then optional `#fragment`.
    #[must_use]
    pub fn parse(href: &str) -> Location {
        // Split off the fragment first (everything after the first '#').
        let (before_hash, hash) = match href.find('#') {
            Some(i) => (&href[..i], href[i..].to_string()),
            None => (href, String::new()),
        };

        // Split off the query (everything after the first '?').
        let (before_query, search) = match before_hash.find('?') {
            Some(i) => (&before_hash[..i], before_hash[i..].to_string()),
            None => (before_hash, String::new()),
        };

        // Scheme: leading run up to the first ':'. WHATWG lowercases the (ASCII) scheme, so
        // `HTTP://h/`.protocol is "http:" and the default-port drop recognizes it.
        let (protocol, after_scheme) = match before_query.find(':') {
            Some(i) => {
                let scheme = before_query[..=i].to_ascii_lowercase(); // include the ':'
                (scheme, &before_query[i + 1..])
            }
            None => (String::new(), before_query),
        };

        // Optional `//authority`.
        let (authority, pathname) = if let Some(rest) = after_scheme.strip_prefix("//") {
            // Authority runs until the next '/' (or end-of-string).
            match rest.find('/') {
                Some(i) => (&rest[..i], &rest[i..]),
                None => (rest, ""),
            }
        } else {
            // No authority: everything left is the path.
            ("", after_scheme)
        };

        // Split authority into hostname + port per WHATWG (userinfo stripped, IPv6 literal
        // and invalid port handled). NOT `rfind(':')`, which mangles IPv6 / userinfo.
        let (hostname, port) = split_host_port(authority);
        // Normalize the port like Chrome: strip leading zeros and drop the scheme's default
        // (http/ws 80, https/wss 443, ftp 21) — so `http://h:80/`.port is "" and `:08080` is "8080".
        let port = normalize_port(&protocol, &port);

        // host = hostname[:port]
        let host = if port.is_empty() {
            hostname.clone()
        } else {
            format!("{hostname}:{port}")
        };

        // pathname defaults to "/".
        let pathname = if pathname.is_empty() {
            "/".to_string()
        } else {
            pathname.to_string()
        };

        // origin = protocol + "//" + host (mirrors URL.origin for hierarchical URLs).
        let origin = format!("{protocol}//{host}");

        Location {
            href: href.to_string(),
            protocol,
            host,
            hostname,
            port,
            pathname,
            search,
            hash,
            origin,
        }
    }
}

/// A valid WHATWG port: a non-empty run of ASCII digits. (An empty port — `host:` — is
/// valid but maps to no port; a non-digit port makes the URL invalid.)
fn is_valid_port(p: &str) -> bool {
    !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())
}

/// The default port of a WHATWG special scheme (`protocol` includes its trailing `:`), which the
/// URL serializer omits from `port` / `host` / `origin`.
fn default_port(protocol: &str) -> Option<&'static str> {
    match protocol {
        "http:" | "ws:" => Some("80"),
        "https:" | "wss:" => Some("443"),
        "ftp:" => Some("21"),
        _ => None,
    }
}

/// Normalize a digit-run port like Chrome: strip leading zeros, then drop it entirely when it
/// equals the scheme's default. `digits` is already `""` or an all-ASCII-digit run (from
/// [`split_host_port`]). An out-of-range value (> 65535) can't reach a live `Location` — a real
/// browser rejects it at parse time — so it is left as its canonical digits.
fn normalize_port(protocol: &str, digits: &str) -> String {
    if digits.is_empty() {
        return String::new();
    }
    let trimmed = digits.trim_start_matches('0');
    let normalized = if trimmed.is_empty() { "0" } else { trimmed };
    if default_port(protocol) == Some(normalized) {
        String::new()
    } else {
        normalized.to_string()
    }
}

/// Split an `authority` (`[userinfo@]host[:port]`) into `(hostname, port)` per WHATWG:
///   * userinfo is everything up to and including the LAST `@` — it is dropped;
///   * an IPv6 literal host (`[...]`) is taken whole, so a `:` inside it is not a port;
///   * otherwise the host runs to the first `:`, and the rest is the port;
///   * a port that is not a non-empty digit run (e.g. `abc`, or an empty `host:`) is
///     dropped (WHATWG rejects a non-numeric port outright; this infallible parser keeps
///     the host and reports no port).
fn split_host_port(authority: &str) -> (String, String) {
    let host_port = match authority.rfind('@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    // IPv6 literal: the host is `[...]`; only a `:` right after the `]` is the port.
    if host_port.starts_with('[') {
        if let Some(close) = host_port.find(']') {
            let host = &host_port[..=close];
            let port = host_port[close + 1..]
                .strip_prefix(':')
                .filter(|p| is_valid_port(p))
                .unwrap_or("");
            return (host.to_string(), port.to_string());
        }
        return (host_port.to_string(), String::new());
    }
    match host_port.find(':') {
        Some(i) => {
            let port = &host_port[i + 1..];
            let port = if is_valid_port(port) { port } else { "" };
            (host_port[..i].to_string(), port.to_string())
        }
        None => (host_port.to_string(), String::new()),
    }
}

/// One entry on the history stack.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    state: String,
    url: String,
}

/// Browser-like history stack (mirrors `makeHistory`).
#[derive(Debug, Clone)]
pub struct History {
    stack: Vec<Entry>,
    idx: usize,
    location: Location,
}

impl History {
    /// Seed the stack with the initial location (state = "").
    #[must_use]
    pub fn new(initial: Location) -> History {
        let url = initial.href.clone();
        History {
            stack: vec![Entry {
                state: String::new(),
                url,
            }],
            idx: 0,
            location: initial,
        }
    }

    /// Push a new entry, truncating any forward entries (browser semantics).
    pub fn push_state(&mut self, state: String, url: Option<&str>) {
        let url = url.map_or_else(|| self.current_url(), str::to_string);
        self.stack.truncate(self.idx + 1);
        self.stack.push(Entry { state, url });
        self.idx += 1;
    }

    /// Replace the current entry in place (url defaults to the current url).
    pub fn replace_state(&mut self, state: String, url: Option<&str>) {
        let url = url.map_or_else(|| self.stack[self.idx].url.clone(), str::to_string);
        self.stack[self.idx] = Entry { state, url };
    }

    /// Move back one entry (clamped at 0).
    pub fn back(&mut self) {
        if self.idx > 0 {
            self.idx -= 1;
        }
    }

    /// Move forward one entry (clamped at the top).
    pub fn forward(&mut self) {
        if self.idx < self.stack.len() - 1 {
            self.idx += 1;
        }
    }

    /// Move by `delta` entries, clamped to `[0, len-1]`.
    pub fn go(&mut self, delta: i32) {
        let target = self.idx as i64 + i64::from(delta);
        let max = self.stack.len() as i64 - 1;
        let clamped = target.max(0).min(max);
        self.idx = clamped as usize;
    }

    /// Number of entries on the stack.
    #[must_use]
    pub fn length(&self) -> usize {
        self.stack.len()
    }

    /// The location this history was seeded with.
    #[must_use]
    pub fn current(&self) -> &Location {
        &self.location
    }

    /// The state of the current entry.
    #[must_use]
    pub fn state(&self) -> &str {
        &self.stack[self.idx].state
    }

    fn current_url(&self) -> String {
        self.stack[self.idx].url.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_digit_validator_rejects_empty_and_non_ascii_input() {
        assert!(!super::is_valid_port(""));
        assert!(!super::is_valid_port("１２"));
        assert!(!super::is_valid_port("8x"));
        assert!(super::is_valid_port("0080"));
    }

    #[test]
    fn parse_full_url() {
        let l = Location::parse("https://a.com:8080/p/q?x=1&y=2#sec");
        assert_eq!(l.href, "https://a.com:8080/p/q?x=1&y=2#sec");
        assert_eq!(l.protocol, "https:");
        assert_eq!(l.host, "a.com:8080");
        assert_eq!(l.hostname, "a.com");
        assert_eq!(l.port, "8080");
        assert_eq!(l.pathname, "/p/q");
        assert_eq!(l.search, "?x=1&y=2");
        assert_eq!(l.hash, "#sec");
        assert_eq!(l.origin, "https://a.com:8080");
    }

    #[test]
    fn parse_localhost_no_port() {
        let l = Location::parse("http://localhost/");
        assert_eq!(l.protocol, "http:");
        assert_eq!(l.host, "localhost");
        assert_eq!(l.hostname, "localhost");
        assert_eq!(l.port, "");
        assert_eq!(l.pathname, "/");
        assert_eq!(l.search, "");
        assert_eq!(l.hash, "");
        assert_eq!(l.origin, "http://localhost");
    }

    #[test]
    fn parse_authority_no_path() {
        // No trailing slash after authority -> pathname defaults to "/".
        let l = Location::parse("https://example.com");
        assert_eq!(l.hostname, "example.com");
        assert_eq!(l.port, "");
        assert_eq!(l.pathname, "/");
        assert_eq!(l.host, "example.com");
        assert_eq!(l.origin, "https://example.com");
    }

    #[test]
    fn parse_path_only_relative() {
        // No scheme, no authority: everything is the path.
        let l = Location::parse("/foo/bar?q=1#frag");
        assert_eq!(l.protocol, "");
        assert_eq!(l.host, "");
        assert_eq!(l.hostname, "");
        assert_eq!(l.port, "");
        assert_eq!(l.pathname, "/foo/bar");
        assert_eq!(l.search, "?q=1");
        assert_eq!(l.hash, "#frag");
        assert_eq!(l.origin, "//");
    }

    #[test]
    fn parse_ipv6_userinfo_and_bad_port() {
        // IPv6 literal: the whole `[...]` is the host; a ':' inside it is NOT a port
        // separator (WHATWG). (Chrome `new URL('http://[::1]/')`.)
        let l = Location::parse("http://[::1]/");
        assert_eq!(l.hostname, "[::1]");
        assert_eq!(l.port, "");
        assert_eq!(l.host, "[::1]");
        assert_eq!(l.origin, "http://[::1]");
        assert_eq!(l.pathname, "/");

        // IPv6 host WITH a port (the ':' after the closing ']').
        let l = Location::parse("http://[::1]:8080/p");
        assert_eq!(l.hostname, "[::1]");
        assert_eq!(l.port, "8080");
        assert_eq!(l.host, "[::1]:8080");
        assert_eq!(l.origin, "http://[::1]:8080");

        // Userinfo is stripped from the host (everything up to the last '@').
        let l = Location::parse("http://user:pass@host/x");
        assert_eq!(l.hostname, "host");
        assert_eq!(l.port, "");
        assert_eq!(l.host, "host");
        assert_eq!(l.origin, "http://host");
        assert_eq!(l.pathname, "/x");

        let l = Location::parse("http://user@host:9090/");
        assert_eq!(l.hostname, "host");
        assert_eq!(l.port, "9090");
        assert_eq!(l.host, "host:9090");

        // The LAST '@' delimits userinfo (Chrome `http://a@b@host:7/`).
        let l = Location::parse("http://a@b@host:7/");
        assert_eq!(l.hostname, "host");
        assert_eq!(l.port, "7");

        // A non-numeric port makes the URL invalid in WHATWG (Chrome throws). The
        // infallible parser keeps the host and drops the invalid port.
        let l = Location::parse("http://host:abc/");
        assert_eq!(l.hostname, "host");
        assert_eq!(l.port, "");
        assert_eq!(l.host, "host");
        assert_eq!(l.origin, "http://host");

        // Unterminated IPv6 bracket (no closing ']'): the whole run is the host, no port.
        let l = Location::parse("http://[::1");
        assert_eq!(l.hostname, "[::1");
        assert_eq!(l.port, "");
        assert_eq!(l.host, "[::1");

        // An IPv6 host with a non-numeric port after ']' drops the port.
        let l = Location::parse("http://[::1]:zz/");
        assert_eq!(l.hostname, "[::1]");
        assert_eq!(l.port, "");
    }

    #[test]
    fn port_normalized_like_chrome() {
        // Chrome 158 (new URL): the scheme's default port is dropped from port/host/origin, and a
        // non-default port's leading zeros are stripped. Every default-bearing special scheme.
        for (href, port, host) in [
            ("http://h:80/", "", "h"),
            ("https://h:443/", "", "h"),
            ("ws://h:80/", "", "h"),
            ("wss://h:443/", "", "h"),
            ("ftp://h:21/", "", "h"),
            ("http://h:080/", "", "h"), // leading zeros → 80 → default dropped
            ("http://h:08080/", "8080", "h:8080"),
            ("http://h:8080/", "8080", "h:8080"),
            ("http://h:443/", "443", "h:443"), // 443 is not http's default → kept
            ("http://h:0/", "0", "h:0"),
            ("http://h:00/", "0", "h:0"),
            ("http://h:65535/", "65535", "h:65535"),
        ] {
            let l = Location::parse(href);
            assert_eq!(l.port, port, "port of {href}");
            assert_eq!(l.host, host, "host of {href}");
        }
        // A non-special scheme has no default port, so an explicit port is kept verbatim (after
        // leading-zero stripping) — exercises default_port's None arm.
        let l = Location::parse("custom://h:080/");
        assert_eq!(l.port, "80");
        assert_eq!(l.host, "h:80");
        // Chrome lowercases the (ASCII) scheme, so an uppercase scheme's protocol is lowercased and
        // its default port is still recognized + dropped (Chrome `new URL('HTTP://h:80/')`).
        let l = Location::parse("HTTP://h:80/");
        assert_eq!(l.protocol, "http:");
        assert_eq!(l.port, "");
        assert_eq!(l.host, "h");
        assert_eq!(l.origin, "http://h");
    }

    #[test]
    fn parse_default_location() {
        // Default impl gives all-empty fields.
        let l = Location::default();
        assert_eq!(l.href, "");
        assert_eq!(l.pathname, "");
    }

    #[test]
    fn history_push_replace_back_forward_go() {
        let l = Location::parse("http://localhost/");
        let mut h = History::new(l.clone());
        assert_eq!(h.length(), 1);
        assert_eq!(h.state(), "");
        assert_eq!(h.current(), &l);

        // push two entries
        h.push_state("s1".to_string(), Some("/a"));
        h.push_state("s2".to_string(), None); // url defaults to current url ("/a")
        assert_eq!(h.length(), 3);
        assert_eq!(h.state(), "s2");

        // back twice (second back clamps progress, not below 0)
        h.back();
        assert_eq!(h.state(), "s1");
        h.back();
        assert_eq!(h.state(), "");
        h.back(); // clamp at 0
        assert_eq!(h.state(), "");

        // forward
        h.forward();
        assert_eq!(h.state(), "s1");

        // replace current entry (no url -> keeps current url)
        h.replace_state("s1b".to_string(), None);
        assert_eq!(h.state(), "s1b");
        h.replace_state("s1c".to_string(), Some("/changed"));
        assert_eq!(h.state(), "s1c");

        // push from idx=1 truncates the forward entry (was "s2"), then re-adds
        h.push_state("s3".to_string(), Some("/c"));
        assert_eq!(h.length(), 3);
        assert_eq!(h.state(), "s3");

        // forward at the top is a no-op (clamp)
        h.forward();
        assert_eq!(h.state(), "s3");

        // go: negative, positive, and over-shoot clamps
        h.go(-2);
        assert_eq!(h.state(), "");
        h.go(100); // clamp to top
        assert_eq!(h.state(), "s3");
        h.go(-100); // clamp to 0
        assert_eq!(h.state(), "");
        h.go(0); // no movement
        assert_eq!(h.state(), "");
    }
}
