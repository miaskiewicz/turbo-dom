//! Streaming encoding state shared by native and npm bindings.
use encoding_rs::{CoderResult, Decoder, DecoderResult, Encoding, REPLACEMENT};

/// Input or output cannot fit an allocation.
#[derive(Debug, PartialEq, Eq)]
pub struct CapacityError;

/// One decoder stream. Callers own BOM handling and profile resets.
pub struct TextCodec {
    decoder: Decoder,
    pending: Vec<u8>,
    finished: bool,
}

impl TextCodec {
    /// Resolve a WHATWG label, rejecting the replacement encoding.
    #[must_use]
    pub fn new(label: &str) -> Option<Self> {
        let encoding = Encoding::for_label(label.as_bytes())?;
        (encoding != REPLACEMENT).then(|| Self {
            decoder: encoding.new_decoder_without_bom_handling(),
            pending: Vec::new(),
            finished: false,
        })
    }

    /// Decode a chunk. `None` means malformed fatal input.
    /// A rejected streaming chunk retains Chrome's pending state. A strict
    /// caller drops this instance after that error instead.
    pub fn decode(
        &mut self,
        input: &[u8],
        last: bool,
        fatal: bool,
    ) -> Result<Option<String>, CapacityError> {
        if self.finished {
            self.decoder = self.decoder.encoding().new_decoder_without_bom_handling();
            self.pending.clear();
            self.finished = false;
        }
        let mut bytes = std::mem::take(&mut self.pending);
        bytes.try_reserve(input.len()).map_err(|_| CapacityError)?;
        bytes.extend_from_slice(input);
        let capacity = self.output_capacity(bytes.len())?;
        let mut output = String::new();
        output
            .try_reserve_exact(capacity)
            .map_err(|_| CapacityError)?;
        let encoding = self.decoder.encoding();
        let whole_chunk = matches!(
            encoding.name(),
            "UTF-8" | "UTF-16LE" | "UTF-16BE" | "ISO-2022-JP"
        );
        let valid = if fatal && !whole_chunk {
            self.decode_fatal(bytes, &mut output, last)
        } else {
            // Chrome consumes a whole rejected Unicode/ISO-2022-JP chunk.
            // An incomplete final sequence still belongs to the next call.
            let (result, _, malformed) = self.decoder.decode_to_string(&bytes, &mut output, last);
            matches!(result, CoderResult::InputEmpty) && !(fatal && malformed)
        };
        self.finished = last;
        Ok(valid.then_some(output))
    }
    fn output_capacity(&self, length: usize) -> Result<usize, CapacityError> {
        self.decoder
            .max_utf8_buffer_length(length)
            .ok_or(CapacityError)
    }

    fn decode_fatal(&mut self, mut bytes: Vec<u8>, output: &mut String, last: bool) -> bool {
        let (result, read) = self
            .decoder
            .decode_to_string_without_replacement(&bytes, output, last);
        if matches!(result, DecoderResult::Malformed(_, _)) && !last {
            // Consumed lookahead already belongs to decoder state.
            // Replaying it poisons ISO-2022-JP escape recovery.
            bytes.drain(..read);
            self.pending = bytes;
        }
        matches!(result, DecoderResult::InputEmpty)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    thread_local! { static FAIL_ALLOCATION: Cell<Option<usize>> = const { Cell::new(None) }; }

    // The existing test allocator calls this. Only this thread's next chosen
    // fallible allocation fails; no real memory exhaustion or global flag.
    pub(crate) fn fail_allocation() -> bool {
        FAIL_ALLOCATION.with(|slot| match slot.get() {
            Some(0) => {
                slot.set(None);
                true
            }
            Some(left) => {
                slot.set(Some(left - 1));
                false
            }
            None => false,
        })
    }

    #[test]
    fn allocation_errors_are_reported_and_next_calls_recover() {
        let mut decoder = TextCodec::new("utf-8").unwrap();
        assert_eq!(decoder.output_capacity(usize::MAX), Err(CapacityError));
        for allocation in [0, 1] {
            FAIL_ALLOCATION.with(|slot| slot.set(Some(allocation)));
            let result = decoder.decode(b"A", true, true);
            FAIL_ALLOCATION.with(|slot| slot.set(None));
            assert_eq!(result, Err(CapacityError));
            assert_eq!(
                decoder.decode(b"B", true, true).unwrap().as_deref(),
                Some("B")
            );
        }
    }

    #[test]
    fn repeated_final_calls_start_fresh_streams() {
        let mut decoder = TextCodec::new("shift_jis").unwrap();
        assert_eq!(
            decoder.decode(b"A", true, true).unwrap().as_deref(),
            Some("A")
        );
        assert_eq!(decoder.decode(&[130], true, true).unwrap(), None);
        assert_eq!(
            decoder.decode(b"B", true, true).unwrap().as_deref(),
            Some("B")
        );
    }

    #[test]
    fn long_ascii_stream_does_not_keep_input_history() {
        let mut decoder = TextCodec::new("shift_jis").unwrap();
        let chunk = vec![b'A'; 8192];
        for _ in 0..128 {
            assert_eq!(
                decoder.decode(&chunk, false, true).unwrap().unwrap().len(),
                chunk.len()
            );
            assert!(decoder.pending.is_empty());
        }
        assert_eq!(decoder.decode(&[130, 32], false, true).unwrap(), None);
        assert_eq!(decoder.pending.len(), 1);
        assert_eq!(
            decoder.decode(b"B", true, true).unwrap().as_deref(),
            Some(" B")
        );
        assert!(decoder.pending.is_empty());
    }

    #[test]
    fn labels_and_replacement() {
        assert!(TextCodec::new("bad-label").is_none());
        assert!(TextCodec::new("replacement").is_none());
        assert!(TextCodec::new("  UTF8\t").is_some());
    }

    #[test]
    fn split_escape_consumed_lookahead_is_not_replayed() {
        let mut decoder = TextCodec::new("iso-2022-jp").unwrap();
        for byte in [27, 40, 66, 27, 40] {
            assert_eq!(
                decoder.decode(&[byte], false, true).unwrap(),
                Some(String::new())
            );
        }
        assert_eq!(decoder.decode(&[66], false, true).unwrap(), None);
        assert_eq!(
            decoder.decode(b"A", false, true).unwrap().as_deref(),
            Some("A")
        );
        assert_eq!(
            decoder.decode(&[], true, true).unwrap().as_deref(),
            Some("")
        );
    }

    #[test]
    fn whole_iso2022_error_chunk_discards_remaining_ascii() {
        let mut decoder = TextCodec::new("iso-2022-jp").unwrap();
        assert_eq!(
            decoder
                .decode(&[27, 40, 66, 27, 40, 66, 65], false, true)
                .unwrap(),
            None
        );
        assert_eq!(
            decoder.decode(b"B", true, true).unwrap().as_deref(),
            Some("B")
        );
    }

    #[test]
    fn unread_bytes_survive_fatal_chunks() {
        for (label, lead) in [
            ("shift_jis", 0x82),
            ("big5", 0x81),
            ("gbk", 0x81),
            ("euc-jp", 0xa1),
        ] {
            let mut decoder = TextCodec::new(label).unwrap();
            assert_eq!(
                decoder.decode(&[lead, 0x20], false, true).unwrap(),
                None,
                "{label}"
            );
            assert_eq!(
                decoder.decode(b"A", true, true).unwrap().as_deref(),
                Some(" A"),
                "{label}"
            );
        }
    }

    #[test]
    fn utf8_rejected_chunk_discards_unread_text_but_keeps_trailing_sequence() {
        let mut decoder = TextCodec::new("utf-8").unwrap();
        assert_eq!(decoder.decode(&[0xff, 65], false, true).unwrap(), None);
        assert_eq!(
            decoder.decode(b"B", false, true).unwrap().as_deref(),
            Some("B")
        );
        assert_eq!(decoder.decode(&[0xff, 0xc2], false, true).unwrap(), None);
        assert_eq!(
            decoder.decode(&[0xa2], true, true).unwrap().as_deref(),
            Some("¢")
        );
    }

    #[test]
    fn utf16_rejected_chunk_keeps_trailing_high_surrogate() {
        let mut decoder = TextCodec::new("utf-16le").unwrap();
        assert_eq!(
            decoder.decode(&[0, 0xdc, 0, 0xd8], false, true).unwrap(),
            None
        );
        assert_eq!(
            decoder.decode(&[0, 0xdc], true, true).unwrap().as_deref(),
            Some("\u{10000}")
        );
    }

    #[test]
    fn nonfatal_replacement_and_fatal_flush() {
        let mut decoder = TextCodec::new("utf-8").unwrap();
        assert_eq!(
            decoder
                .decode(&[0xc2, 0x20], true, false)
                .unwrap()
                .as_deref(),
            Some("� ")
        );
        let mut decoder = TextCodec::new("utf-8").unwrap();
        assert_eq!(decoder.decode(&[0xc2], true, true).unwrap(), None);
    }
}
