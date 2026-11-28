//! Host-only default timezone selection for a V8 isolate.
//!
//! A browser context that needs its own zone must own a separate isolate. V8's
//! Date cache and implicit Intl defaults are isolate-wide, not per Context.
use std::ffi::CString;

/// Failure to select an isolate-local IANA timezone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeZoneError {
    /// The identifier contains a NUL byte and cannot cross the native ABI.
    ContainsNul,
    /// V8/ICU did not recognize the identifier as a system timezone.
    InvalidIdentifier,
}

impl std::fmt::Display for TimeZoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ContainsNul => f.write_str("timezone identifier contains NUL"),
            Self::InvalidIdentifier => f.write_str("invalid IANA timezone identifier"),
        }
    }
}

impl std::error::Error for TimeZoneError {}

/// Set this isolate's default timezone, or clear it with `None`.
///
/// This changes native Date, implicit Intl and Temporal defaults together,
/// without mutating the process's `TZ` or ICU default. An explicit Intl
/// `timeZone` option is unaffected. Call while the isolate is not in use on
/// another thread. Distinct zones in simultaneous contexts require distinct
/// isolates, as in separate page workers.
pub fn set_isolate_timezone(
    isolate: &mut v8::Isolate,
    timezone_id: Option<&str>,
) -> Result<(), TimeZoneError> {
    let timezone_id = timezone_id
        .map(CString::new)
        .transpose()
        .map_err(|_| TimeZoneError::ContainsNul)?;
    if isolate.set_time_zone_override(timezone_id.as_deref()) {
        Ok(())
    } else {
        Err(TimeZoneError::InvalidIdentifier)
    }
}
