//! Native per-isolate Date/Intl defaults against the Chrome 158 timezone control.
use std::ffi::CString;
use std::sync::{Arc, Barrier, Once};

fn initialize_v8() {
  static PLATFORM: Once = Once::new();
  PLATFORM.call_once(|| {
    v8::V8::initialize_platform(
      v8::new_default_platform(0, false).make_shared(),
    );
    v8::V8::initialize();
  });
}

fn snapshot(isolate: &mut v8::Isolate) -> String {
  v8::scope!(let scope, isolate);
  let context = v8::Context::new(scope, v8::ContextOptions::default());
  let scope = &mut v8::ContextScope::new(scope, context);
  let code = r#"
    (() => {
      const winter = new Date('2026-01-01T00:00:00Z');
      const summer = new Date('2026-07-01T00:00:00Z');
      const utc = d => new Intl.DateTimeFormat('en-US', {
        hour: 'numeric', timeZone: 'UTC'
      }).format(d);
      const local = d => {
        const changed = new Date(d);
        changed.setHours(0);
        return [
          d.getHours(), d.getTimezoneOffset(), d.toString(),
          new Date(Date.parse(d.toISOString().slice(0, 19))).toISOString(),
          changed.toISOString(),
          new Intl.DateTimeFormat('en-US', {
            hour: 'numeric', timeZoneName: 'short'
          }).format(d),
          utc(d)
        ];
      };
      return [
        new Intl.DateTimeFormat().resolvedOptions().timeZone,
        ...local(winter), ...local(summer)
      ].join('|');
    })()
  "#;
  let source = v8::String::new(scope, code).unwrap();
  let result = v8::Script::compile(scope, source, None)
    .unwrap()
    .run(scope)
    .unwrap();
  result.to_rust_string_lossy(scope)
}

fn zone_snapshot(zone: &str, barrier: Arc<Barrier>) -> String {
  let mut isolate = v8::Isolate::new(Default::default());
  let zone = CString::new(zone).unwrap();
  let accepted = isolate.set_time_zone_override(Some(zone.as_c_str()));
  barrier.wait();
  assert!(accepted);
  snapshot(&mut isolate)
}

const AUCKLAND: &str = concat!(
  "Pacific/Auckland|13|-780|Thu Jan 01 2026 13:00:00 GMT+1300 (New Zealand Daylight Time)|2025-12-31T11:00:00.000Z|",
  "2025-12-31T11:00:00.000Z|1 PM GMT+13|12 AM|",
  "12|-720|Wed Jul 01 2026 12:00:00 GMT+1200 (New Zealand Standard Time)|2026-06-30T12:00:00.000Z|",
  "2026-06-30T12:00:00.000Z|12 PM GMT+12|12 AM"
);
const LOS_ANGELES: &str = concat!(
  "America/Los_Angeles|16|480|Wed Dec 31 2025 16:00:00 GMT-0800 (Pacific Standard Time)|2026-01-01T08:00:00.000Z|",
  "2025-12-31T08:00:00.000Z|4 PM PST|12 AM|",
  "17|420|Tue Jun 30 2026 17:00:00 GMT-0700 (Pacific Daylight Time)|2026-07-01T07:00:00.000Z|",
  "2026-06-30T07:00:00.000Z|5 PM PDT|12 AM"
);

#[test]
fn simultaneous_isolates_have_distinct_date_and_intl_defaults() {
  initialize_v8();
  let mut host = v8::Isolate::new(Default::default());
  let host_before = snapshot(&mut host);
  let barrier = Arc::new(Barrier::new(2));
  let auckland_barrier = Arc::clone(&barrier);
  let auckland = std::thread::spawn(move || {
    zone_snapshot("Pacific/Auckland", auckland_barrier)
  });
  let los_angeles =
    std::thread::spawn(move || zone_snapshot("America/Los_Angeles", barrier));
  assert_eq!(auckland.join().unwrap(), AUCKLAND);
  assert_eq!(los_angeles.join().unwrap(), LOS_ANGELES);
  assert_eq!(snapshot(&mut host), host_before);
}

#[test]
fn invalid_zone_does_not_replace_active_override_and_clear_restores_host() {
  initialize_v8();
  let mut isolate = v8::Isolate::new(Default::default());
  let host = snapshot(&mut isolate);
  let auckland = CString::new("Pacific/Auckland").unwrap();
  let invalid = CString::new("Invalid/DefinitelyNotAZone").unwrap();
  assert!(isolate.set_time_zone_override(Some(auckland.as_c_str())));
  assert!(!isolate.set_time_zone_override(Some(invalid.as_c_str())));
  assert_eq!(snapshot(&mut isolate), AUCKLAND);
  assert!(isolate.set_time_zone_override(None));
  assert_eq!(snapshot(&mut isolate), host);
}
