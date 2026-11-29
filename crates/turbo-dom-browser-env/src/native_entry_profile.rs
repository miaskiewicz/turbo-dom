//! Opt-in host-only counts of browser environment entry points.
//!
//! This diagnostic feature changes timing and is for counting, not benchmarking.
//! Start before launching workers and finish after joining them. It does not
//! expose an API to page JavaScript.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

type Counts = HashMap<String, u64>;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static SESSION: OnceLock<Mutex<Option<Counts>>> = OnceLock::new();

fn session() -> &'static Mutex<Option<Counts>> {
    SESSION.get_or_init(|| Mutex::new(None))
}

/// Begin a process-wide counting session. Returns false if one is already active.
/// Join consumer worker threads before calling [`finish`].
pub fn start() -> bool {
    let mut session = session().lock().unwrap_or_else(|error| error.into_inner());
    if session.is_some() {
        return false;
    }
    *session = Some(HashMap::new());
    ACTIVE.store(true, Ordering::Release);
    true
}

/// Stop and drain the current session, sorted by count then name.
/// Returns `None` when no session is active.
pub fn finish() -> Option<Vec<(String, u64)>> {
    let mut session = session().lock().unwrap_or_else(|error| error.into_inner());
    ACTIVE.store(false, Ordering::Release);
    let mut entries: Vec<_> = session.take()?.into_iter().collect();
    entries.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Some(entries)
}

pub(crate) fn record(name: impl FnOnce() -> String) {
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let mut session = session().lock().unwrap_or_else(|error| error.into_inner());
    if let Some(entries) = session.as_mut() {
        let count = entries.entry(name()).or_default();
        *count = count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_aggregates_workers_and_drains_once() {
        assert!(start());
        assert!(!start());
        let workers: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(|| {
                    for _ in 0..100 {
                        record(|| "worker".to_owned());
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        let rows = finish().unwrap();
        assert_eq!(
            rows.iter().find(|(name, _)| name == "worker").unwrap().1,
            400
        );
        assert_eq!(finish(), None);
        record(|| panic!("inactive session evaluated its label"));
        assert!(start());
        record(|| "second session".to_owned());
        let rows = finish().unwrap();
        assert_eq!(
            rows.iter()
                .find(|(name, _)| name == "second session")
                .unwrap()
                .1,
            1
        );
    }
}
