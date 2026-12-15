use turbo_dom_browser_env::browser_env::{ChromeProfile, DomConformance, DomDecision};

pub fn selected() -> Result<DomConformance, Box<dyn std::error::Error>> {
    let mode = match std::env::var("TURBO_DOM_WPT_CONFORMANCE") {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => "chrome".into(),
        Err(error) => return Err(error.into()),
    };
    match std::env::var("TURBO_DOM_WPT_CHROME_VERSION") {
        Ok(version) => {
            if mode != "chrome" {
                return Err("Chrome version requires dom conformance chrome or omission".into());
            }
            Ok(DomConformance::chrome(
                version
                    .parse::<ChromeProfile>()
                    .map_err(|error| error.to_string())?,
            ))
        }
        Err(std::env::VarError::NotPresent) => Ok(mode
            .parse::<DomConformance>()
            .map_err(|error| error.to_string())?),
        Err(error) => Err(error.into()),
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
    let expected = mode.uses_standard(DomDecision::PiReplacementCharacter);
    if accepted != expected {
        return Err("runtime conformance control failed".into());
    }
    eprintln!("turbo-dom-wpt-conformance:{{\"engine\":\"browserEnv\",\"mode\":\"{}\",\"control\":\"pi-replacement-character\",\"accepted\":{}}}", mode.id(), accepted);
    Ok(())
}
