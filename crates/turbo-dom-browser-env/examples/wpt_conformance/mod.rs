use turbo_dom_browser_env::browser_env::DomConformance;

pub fn selected() -> Result<DomConformance, Box<dyn std::error::Error>> {
    match std::env::var("TURBO_DOM_WPT_CONFORMANCE").as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("chrome-158") => Ok(DomConformance::Chrome158),
        Ok("spec") => Ok(DomConformance::Spec),
        _ => Err("dom conformance must be chrome-158 or spec".into()),
    }
}

pub fn attest(
    scope: &mut v8::PinScope,
    mode: DomConformance,
) -> Result<(), Box<dyn std::error::Error>> {
    let control = v8::String::new(scope, "(()=>{try{return document.createProcessingInstruction('\\ufffd','').target==='\\ufffd'}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}})()").unwrap();
    let accepted = v8::Script::compile(scope, control, None)
        .and_then(|code| code.run(scope))
        .ok_or("conformance control failed")?
        .boolean_value(scope);
    let spec = mode == DomConformance::Spec;
    if accepted != spec {
        return Err("runtime conformance control failed".into());
    }
    eprintln!("turbo-dom-wpt-conformance:{{\"engine\":\"browserEnv\",\"mode\":\"{}\",\"control\":\"pi-replacement-character\",\"accepted\":{}}}", if spec { "spec" } else { "chrome-158" }, accepted);
    Ok(())
}
