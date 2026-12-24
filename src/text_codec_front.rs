//! Private streaming state for npm's canonical `TextDecoder`.
fn codec(label: &[u8]) -> Option<turbo_dom_core::text_codec::TextCodec> {
    turbo_dom_core::text_codec::TextCodec::new(std::str::from_utf8(label).ok()?)
}
#[cfg(all(feature = "napi-bind", not(test)))]
mod native {
    use napi::{bindgen_prelude::Uint8Array, Error, Result};
    use napi_derive::napi;
    use turbo_dom_core::text_codec::TextCodec;

    #[napi]
    pub struct TextDecoderState {
        codec: TextCodec,
    }

    #[napi]
    impl TextDecoderState {
        #[napi(constructor)]
        pub fn new(label: Uint8Array) -> Result<Self> {
            super::codec(label.as_ref())
                .map(|codec| Self { codec })
                .ok_or_else(|| Error::from_reason("Invalid decoder label"))
        }

        #[napi]
        pub fn decode(
            &mut self,
            bytes: Uint8Array,
            last: bool,
            fatal: bool,
        ) -> Result<Option<String>> {
            self.codec
                .decode(bytes.as_ref(), last, fatal)
                .map_err(|_| Error::from_reason("TextDecoder input is too large"))
        }
    }
}

#[cfg(feature = "wasm-bind")]
mod wasm {
    use turbo_dom_core::text_codec::TextCodec;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct TextDecoderState {
        codec: TextCodec,
    }

    #[wasm_bindgen]
    impl TextDecoderState {
        #[wasm_bindgen(constructor)]
        pub fn new(label: &[u8]) -> Result<Self, JsValue> {
            super::codec(label)
                .map(|codec| Self { codec })
                .ok_or_else(|| JsValue::from_str("Invalid decoder label"))
        }

        #[wasm_bindgen]
        pub fn decode(
            &mut self,
            bytes: &[u8],
            last: bool,
            fatal: bool,
        ) -> Result<JsValue, JsValue> {
            self.codec
                .decode(bytes, last, fatal)
                .map(|value| value.map_or(JsValue::NULL, |text| JsValue::from_str(&text)))
                .map_err(|_| JsValue::from_str("TextDecoder input is too large"))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn byte_label_validation() {
        assert!(super::codec(b"utf-8").is_some());
        assert!(super::codec(b"replacement").is_none());
        assert!(super::codec(&[255]).is_none());
    }
}
