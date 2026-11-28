use std::sync::Once;
use turbo_dom_browser_env::timezone::{set_isolate_timezone, TimeZoneError};

fn init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
        v8::V8::initialize();
    });
}

fn read(isolate: &mut v8::Isolate) -> String {
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, v8::ContextOptions::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let source = v8::String::new(
        scope,
        "new Intl.DateTimeFormat().resolvedOptions().timeZone + '|' + \
         new Date('2026-01-01T00:00:00Z').getHours()",
    )
    .unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope)
}

#[test]
fn host_seam_validates_and_clears_isolate_zone() {
    init();
    let mut isolate = v8::Isolate::new(Default::default());
    let host = read(&mut isolate);
    set_isolate_timezone(&mut isolate, Some("Pacific/Auckland")).unwrap();
    assert_eq!(read(&mut isolate), "Pacific/Auckland|13");
    assert_eq!(
        set_isolate_timezone(&mut isolate, Some("Invalid/DefinitelyNotAZone")),
        Err(TimeZoneError::InvalidIdentifier)
    );
    assert_eq!(
        TimeZoneError::InvalidIdentifier.to_string(),
        "invalid IANA timezone identifier"
    );
    assert_eq!(read(&mut isolate), "Pacific/Auckland|13");
    assert_eq!(
        set_isolate_timezone(&mut isolate, Some("Pacific/\0Auckland")),
        Err(TimeZoneError::ContainsNul)
    );
    assert_eq!(
        TimeZoneError::ContainsNul.to_string(),
        "timezone identifier contains NUL"
    );
    assert_eq!(read(&mut isolate), "Pacific/Auckland|13");
    set_isolate_timezone(&mut isolate, None).unwrap();
    assert_eq!(read(&mut isolate), host);
}
