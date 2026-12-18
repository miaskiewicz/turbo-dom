//! Every `test_support` constant is the exact bytes of the file it names, and
//! every JSON constant parses (lone UTF-16 surrogates in Chrome controls aside).
#![cfg(feature = "test-support")]

use turbo_dom_browser_env::test_support::{self, FILES};

#[test]
fn test_support_constants_are_the_shipped_files() {
    assert_eq!(FILES.len(), 113);
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (name, bytes) in FILES {
        assert_eq!(*bytes, std::fs::read(src.join(name)).unwrap(), "{name}");
        if name.ends_with(".json") {
            check_json(name, bytes);
        }
    }
    assert!(test_support::ANIMATIONS_FRAMES_CASES_JSON.starts_with(b"["));
    assert!(test_support::KEY_ORDER_PROBE_JS.contains("Object"));
    // FILES is sorted and unique, so a lookup by name is unambiguous.
    assert!(FILES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    // The frame-read source is exported for embedders' agreement tests.
    let _: fn(&mut v8::PinScope<'_, '_>, &v8::PropertyCallbackArguments<'_>) -> bool =
        test_support::frame_read_should_throw;
}

/// The custom element reaction controls ship in the crate (no file outside it is read):
/// the DOM adoption / reactions control the npm runtime shares and the fragment-parser /
/// qualified-name one (miaskiewicz/turbo-dom P5b-X6).
#[test]
fn dom_reaction_controls_are_exported() {
    for name in [
        "dom_adoption_reactions_cases.json",
        "dom_adoption_reactions_chrome156.json",
        "dom_adoption_reactions_probe.js",
        "dom_reactions_names_cases.json",
        "dom_reactions_names_chrome156.json",
        "dom_reactions_names_probe.js",
    ] {
        assert!(
            FILES.iter().any(|(file, _)| *file == name),
            "{name} is not in test_support::FILES"
        );
    }
}

/// The crate's tests are self-contained: include macros resolve inside the package.
#[test]
fn tests_read_no_file_outside_the_crate() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for directory in ["src", "tests"] {
        rust_sources(&root.join(directory), &mut files).unwrap();
    }
    let mut outside = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        for file in
            literal_includes(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        {
            match include_is_inside(root, &path, &file) {
                Ok(true) => {}
                Ok(false) => outside.push(format!("{}: {file}", path.display())),
                Err(error) => panic!("{}: {file}: {error}", path.display()),
            }
        }
    }
    assert!(outside.is_empty(), "{outside:#?}");
}

fn rust_sources(
    directory: &std::path::Path,
    files: &mut Vec<std::path::PathBuf>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            rust_sources(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn literal_includes(source: &str) -> Result<Vec<String>, String> {
    let tokens = source
        .parse::<proc_macro2::TokenStream>()
        .map_err(|error| error.to_string())?;
    let mut includes = Vec::new();
    collect_includes(tokens, &mut includes)?;
    Ok(includes)
}

fn collect_includes(
    tokens: proc_macro2::TokenStream,
    includes: &mut Vec<String>,
) -> Result<(), String> {
    use proc_macro2::TokenTree;
    let tokens: Vec<_> = tokens.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        if let TokenTree::Ident(name) = token {
            let name = name.to_string();
            let name = name.strip_prefix("r#").unwrap_or(&name);
            if matches!(name, "include_str" | "include_bytes") {
                if let (Some(TokenTree::Punct(bang)), Some(TokenTree::Group(arguments))) =
                    (tokens.get(index + 1), tokens.get(index + 2))
                {
                    if bang.as_char() == '!' {
                        includes.push(include_literal(arguments.stream())?);
                    }
                }
            }
        }
        if let TokenTree::Group(group) = token {
            collect_includes(group.stream(), includes)?;
        }
    }
    Ok(())
}

fn include_literal(tokens: proc_macro2::TokenStream) -> Result<String, String> {
    use syn::parse::Parser;
    let values = syn::punctuated::Punctuated::<syn::LitStr, syn::Token![,]>::parse_terminated
        .parse2(tokens)
        .map_err(|error| format!("include path must be one string literal: {error}"))?;
    if values.len() != 1 {
        return Err("include path must be one string literal".into());
    }
    Ok(values.first().unwrap().value())
}

fn include_is_inside(
    root: &std::path::Path,
    source: &std::path::Path,
    file: impl AsRef<std::path::Path>,
) -> std::io::Result<bool> {
    let root = std::fs::canonicalize(root)?;
    let target = std::fs::canonicalize(source.parent().unwrap().join(file))?;
    Ok(target.starts_with(root))
}

#[test]
fn include_scanner_ignores_comments_and_string_contents() {
    let source = r##"
        const FAKE: &str = "include_str!(\"../../outside.txt\")";
        const RAW: &str = r#"include_bytes!("../../outside.bin")"#;
        // include_str!("../../comment.txt")
        /* outer /* nested include_bytes!("../../comment.bin") */ end */
        const REAL: &str = include_str! ("inside\u{2e}txt",);
        macro_rules! data { () => { std::include_bytes! {r#"inside.bin"#} }; }
        const RAW_IDENT: &str = r#include_str!["other.txt"];
    "##;
    assert_eq!(
        literal_includes(source).unwrap(),
        ["inside.txt", "inside.bin", "other.txt"]
    );
    for unsupported in [
        r#"include_str!(concat!("..", "/outside.txt"))"#,
        r#"include_bytes!()"#,
        r#"include_str!("one", "two")"#,
    ] {
        assert!(literal_includes(unsupported).is_err(), "{unsupported}");
    }
}

struct IncludeFixture(std::path::PathBuf);
impl IncludeFixture {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "turbo-dom-include-guard-{}-{time}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&base).unwrap();
        std::fs::create_dir_all(base.join("crate/src")).unwrap();
        std::fs::create_dir(base.join("crate-sibling")).unwrap();
        for file in [
            "crate/src/lib.rs",
            "crate/src/inside.txt",
            "crate-sibling/outside.txt",
            "outside.txt",
        ] {
            std::fs::write(base.join(file), "fixture").unwrap();
        }
        Self(base)
    }
    fn root(&self) -> std::path::PathBuf {
        self.0.join("crate")
    }
    fn source(&self) -> std::path::PathBuf {
        self.root().join("src/lib.rs")
    }
}
impl Drop for IncludeFixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn include_guard_canonicalizes_both_paths_and_rejects_real_escapes() {
    let fixture = IncludeFixture::new();
    let root = fixture.root();
    let source = fixture.source();
    assert!(include_is_inside(&root, &source, "./inside.txt").unwrap());
    assert!(include_is_inside(
        &std::fs::canonicalize(&root).unwrap(),
        &source,
        "inside.txt"
    )
    .unwrap());
    assert!(!include_is_inside(&root, &source, "../../outside.txt").unwrap());
    let includes =
        literal_includes(r#"const DATA: &str = include_str!("../../outside.txt");"#).unwrap();
    assert_eq!(includes, ["../../outside.txt"]);
    assert!(!include_is_inside(&root, &source, &includes[0]).unwrap());
    assert!(!include_is_inside(&root, &source, "../../crate-sibling/outside.txt").unwrap());
    assert!(!include_is_inside(&root, &source, fixture.0.join("outside.txt")).unwrap());
    assert!(include_is_inside(&root, &source, "missing.txt").is_err());
}

#[cfg(windows)]
#[test]
fn include_guard_accepts_canonical_windows_verbatim_roots() {
    let fixture = IncludeFixture::new();
    let canonical = std::fs::canonicalize(fixture.root()).unwrap();
    assert!(canonical.as_os_str().to_string_lossy().starts_with(r"\\?\"));
    assert!(include_is_inside(&canonical, &fixture.source(), "inside.txt").unwrap());
    assert!(!include_is_inside(&canonical, &fixture.source(), "../../outside.txt").unwrap());
}

#[cfg(unix)]
#[test]
fn include_guard_rejects_an_inside_symlink_to_an_outside_file() {
    let fixture = IncludeFixture::new();
    std::os::unix::fs::symlink(
        fixture.0.join("outside.txt"),
        fixture.root().join("src/link.txt"),
    )
    .unwrap();
    assert!(!include_is_inside(&fixture.root(), &fixture.source(), "link.txt").unwrap());
}

/// The probe/control pairs turbo-surf's `tests/custom_elements.rs` contract runs:
/// each control was recorded by Chrome 155 for exactly that probe's bytes.
#[test]
fn custom_element_lifecycle_pairs_are_exported() {
    use sha2::{Digest, Sha256};
    let pairs = [
        (
            test_support::CUSTOM_ELEMENTS_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_CHROME155_JSON,
        ),
        (
            test_support::CUSTOM_ELEMENTS_EXTENDED_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_EXTENDED_CHROME155_JSON,
        ),
        (
            test_support::CUSTOM_ELEMENTS_REACTIONS_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_REACTIONS_CHROME155_JSON,
        ),
        (
            test_support::CUSTOM_ELEMENTS_IDL_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_IDL_CHROME155_JSON,
        ),
        (
            test_support::CUSTOM_ELEMENTS_MOVES_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_MOVES_CHROME155_JSON,
        ),
        (
            test_support::CUSTOM_ELEMENTS_CALLBACKS_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_CALLBACKS_CHROME155_JSON,
        ),
        (
            test_support::CUSTOM_ELEMENTS_RETIRED_PROBE_JS,
            test_support::CUSTOM_ELEMENTS_RETIRED_CHROME155_JSON,
        ),
        (
            test_support::DOM_PARSER_OBSERVER_LIFECYCLE_PROBE_JS,
            test_support::DOM_PARSER_OBSERVER_LIFECYCLE_CHROME155_JSON,
        ),
        (
            test_support::CSS_ADOPTION_LIFECYCLE_PROBE_JS,
            test_support::CSS_ADOPTION_LIFECYCLE_CHROME155_JSON,
        ),
    ];
    for (probe, control) in pairs {
        assert!(string_field(control, "browser").starts_with("Chrome/155."));
        assert_eq!(
            string_field(control, "probeSha256"),
            format!("{:x}", Sha256::digest(probe.as_bytes()))
        );
    }
}

/// Every JSON file parses, except that Chrome controls may record lone UTF-16
/// surrogates (`"\ud800"`), which `serde_json` rejects (`JSON.parse` in V8, where
/// consumers compare them, accepts them); such a file must fail for that reason only.
fn check_json(name: &str, bytes: &[u8]) {
    let Err(error) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return;
    };
    let text = std::str::from_utf8(bytes).expect(name).to_ascii_lowercase();
    let lone = (0xd800..0xe000_u32).any(|unit| text.contains(&format!("\\u{unit:x}")));
    assert!(
        lone && error.to_string().contains("escape"),
        "{name}: {error}"
    );
}

/// The string value of the first `"key": "value"` member of a control file.
fn string_field<'a>(json: &'a str, key: &str) -> &'a str {
    let start = json.find(&format!("\"{key}\": \"")).expect(key) + key.len() + 5;
    let len = json[start..].find('"').unwrap();
    &json[start..start + len]
}
