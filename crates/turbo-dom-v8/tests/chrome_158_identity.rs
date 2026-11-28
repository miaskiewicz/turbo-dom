//! The runtime archive must match the Chrome Stable V8 revision in pins-158.json.

#[test]
fn runtime_version_is_chrome_stable_158() {
  assert_eq!(v8::V8::get_version(), "15.8.62.31-rusty");
  assert_eq!(v8::VERSION_STRING, "15.8.62.31-rusty");
}
