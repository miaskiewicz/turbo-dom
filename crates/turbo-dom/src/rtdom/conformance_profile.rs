//! Recorded Chrome DOM profiles; no runtime network lookup or mutable registry.
use super::tree::DomConformance;
use std::fmt;

pub const LATEST_SUPPORTED_CHROME_VERSION: u16 = 158;
pub const SUPPORTED_CHROME_VERSIONS: &[u16] = &[158];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[doc(hidden)]
#[non_exhaustive]
#[repr(u8)]
pub enum DomDecision {
    PiReplacementCharacter,
    PiEmojiTarget,
    PiUpperPlaneTarget,
    PiFeminineTarget,
    PiFeminineContinuation,
    PiMasculineStart,
    PiMasculineContinuation,
    PiLegacyConnector,
    PiLegacyModifier,
    PiLegacyHebrewMark,
    PiLegacyDevanagariMark,
    PiLegacyEnclosingMark,
    PiLegacyLetterNumber,
    PiLegacyCompatibility,
    HtmlCollectionIdPriority,
    HtmlCollectionInheritedNameWrite,
    StandaloneEventTargetOrder,
    EventTargetDispatchLifecycle,
    PiToggleReturn,
    PiAttributeRange,
    PiAttributeTrailingMarkup,
    PiAttributeValues,
    PiAttributeReparseOrder,
    LegacyDomError,
    AttributeNodePrefix,
    AttributeNullNamespacePriority,
    ForeignAttributeSelectorCase,
    CreateDocumentQualifiedName,
    XmlDocumentCloneBase,
    DomSelectorSensitiveFlag,
    LegacyDocumentXmlProperties,
    EventListenerNoncallableOperation,
    DocumentReplaceAllValidity,
    ScreenOrientationUnlockActivity,
    CanvasPlaceholderSize,
    CanvasTrackResize,
    TouchContactBatch,
    TextDecoderFatalReset,
    TextDecoderSharedInput,
    DesignModeEditableFalse,
    WindowNamedFrameOrder,
    RangeValueSerialization,
}
impl DomDecision {
    pub const ALL: &'static [Self] = &[
        Self::PiReplacementCharacter,
        Self::PiEmojiTarget,
        Self::PiUpperPlaneTarget,
        Self::PiFeminineTarget,
        Self::PiFeminineContinuation,
        Self::PiMasculineStart,
        Self::PiMasculineContinuation,
        Self::PiLegacyConnector,
        Self::PiLegacyModifier,
        Self::PiLegacyHebrewMark,
        Self::PiLegacyDevanagariMark,
        Self::PiLegacyEnclosingMark,
        Self::PiLegacyLetterNumber,
        Self::PiLegacyCompatibility,
        Self::HtmlCollectionIdPriority,
        Self::HtmlCollectionInheritedNameWrite,
        Self::StandaloneEventTargetOrder,
        Self::EventTargetDispatchLifecycle,
        Self::PiToggleReturn,
        Self::PiAttributeRange,
        Self::PiAttributeTrailingMarkup,
        Self::PiAttributeValues,
        Self::PiAttributeReparseOrder,
        Self::LegacyDomError,
        Self::AttributeNodePrefix,
        Self::AttributeNullNamespacePriority,
        Self::ForeignAttributeSelectorCase,
        Self::CreateDocumentQualifiedName,
        Self::XmlDocumentCloneBase,
        Self::DomSelectorSensitiveFlag,
        Self::LegacyDocumentXmlProperties,
        Self::EventListenerNoncallableOperation,
        Self::DocumentReplaceAllValidity,
        Self::ScreenOrientationUnlockActivity,
        Self::CanvasPlaceholderSize,
        Self::CanvasTrackResize,
        Self::TouchContactBatch,
        Self::TextDecoderFatalReset,
        Self::TextDecoderSharedInput,
        Self::DesignModeEditableFalse,
        Self::WindowNamedFrameOrder,
        Self::RangeValueSerialization,
    ];
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::PiReplacementCharacter => "pi-replacement-character",
            Self::PiEmojiTarget => "pi-emoji-target",
            Self::PiUpperPlaneTarget => "pi-upper-plane-target",
            Self::PiFeminineTarget => "pi-feminine-target",
            Self::PiFeminineContinuation => "pi-feminine-continuation",
            Self::PiMasculineStart => "pi-masculine-start",
            Self::PiMasculineContinuation => "pi-masculine-continuation",
            Self::PiLegacyConnector => "pi-legacy-connector",
            Self::PiLegacyModifier => "pi-legacy-modifier",
            Self::PiLegacyHebrewMark => "pi-legacy-hebrew-mark",
            Self::PiLegacyDevanagariMark => "pi-legacy-devanagari-mark",
            Self::PiLegacyEnclosingMark => "pi-legacy-enclosing-mark",
            Self::PiLegacyLetterNumber => "pi-legacy-letter-number",
            Self::PiLegacyCompatibility => "pi-legacy-compatibility",
            Self::HtmlCollectionIdPriority => "htmlcollection-id-priority",
            Self::HtmlCollectionInheritedNameWrite => "htmlcollection-inherited-name-write",
            Self::StandaloneEventTargetOrder => "standalone-eventtarget-order",
            Self::EventTargetDispatchLifecycle => "eventtarget-dispatch-lifecycle",
            Self::PiToggleReturn => "pi-toggle-return",
            Self::PiAttributeRange => "pi-attribute-range",
            Self::PiAttributeTrailingMarkup => "pi-attribute-trailing-markup",
            Self::PiAttributeValues => "pi-attribute-values",
            Self::PiAttributeReparseOrder => "pi-attribute-reparse-order",
            Self::LegacyDomError => "legacy-domerror",
            Self::AttributeNodePrefix => "attribute-node-prefix",
            Self::AttributeNullNamespacePriority => "attribute-null-namespace-priority",
            Self::ForeignAttributeSelectorCase => "foreign-attribute-selector-case",
            Self::CreateDocumentQualifiedName => "create-document-qualified-name",
            Self::XmlDocumentCloneBase => "xml-document-clone-base",
            Self::DomSelectorSensitiveFlag => "dom-selector-sensitive-flag",
            Self::LegacyDocumentXmlProperties => "legacy-document-xml-properties",
            Self::EventListenerNoncallableOperation => "event-listener-noncallable-operation",
            Self::DocumentReplaceAllValidity => "document-replace-all-validity",
            Self::ScreenOrientationUnlockActivity => "screen-orientation-unlock-activity",
            Self::CanvasPlaceholderSize => "canvas-placeholder-size",
            Self::CanvasTrackResize => "canvas-track-resize",
            Self::TouchContactBatch => "touch-contact-batch",
            Self::TextDecoderFatalReset => "text-decoder-fatal-reset",
            Self::TextDecoderSharedInput => "text-decoder-shared-input",
            Self::DesignModeEditableFalse => "designmode-editable-false",
            Self::WindowNamedFrameOrder => "window-named-frame-order",
            Self::RangeValueSerialization => "range-value-serialization",
        }
    }
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "pi-replacement-character" => Some(Self::PiReplacementCharacter),
            "pi-emoji-target" => Some(Self::PiEmojiTarget),
            "pi-upper-plane-target" => Some(Self::PiUpperPlaneTarget),
            "pi-feminine-target" => Some(Self::PiFeminineTarget),
            "pi-feminine-continuation" => Some(Self::PiFeminineContinuation),
            "pi-masculine-start" => Some(Self::PiMasculineStart),
            "pi-masculine-continuation" => Some(Self::PiMasculineContinuation),
            "pi-legacy-connector" => Some(Self::PiLegacyConnector),
            "pi-legacy-modifier" => Some(Self::PiLegacyModifier),
            "pi-legacy-hebrew-mark" => Some(Self::PiLegacyHebrewMark),
            "pi-legacy-devanagari-mark" => Some(Self::PiLegacyDevanagariMark),
            "pi-legacy-enclosing-mark" => Some(Self::PiLegacyEnclosingMark),
            "pi-legacy-letter-number" => Some(Self::PiLegacyLetterNumber),
            "pi-legacy-compatibility" => Some(Self::PiLegacyCompatibility),
            "htmlcollection-id-priority" => Some(Self::HtmlCollectionIdPriority),
            "htmlcollection-inherited-name-write" => Some(Self::HtmlCollectionInheritedNameWrite),
            "standalone-eventtarget-order" => Some(Self::StandaloneEventTargetOrder),
            "eventtarget-dispatch-lifecycle" => Some(Self::EventTargetDispatchLifecycle),
            "pi-toggle-return" => Some(Self::PiToggleReturn),
            "pi-attribute-range" => Some(Self::PiAttributeRange),
            "pi-attribute-trailing-markup" => Some(Self::PiAttributeTrailingMarkup),
            "pi-attribute-values" => Some(Self::PiAttributeValues),
            "pi-attribute-reparse-order" => Some(Self::PiAttributeReparseOrder),
            "legacy-domerror" => Some(Self::LegacyDomError),
            "attribute-node-prefix" => Some(Self::AttributeNodePrefix),
            "attribute-null-namespace-priority" => Some(Self::AttributeNullNamespacePriority),
            "foreign-attribute-selector-case" => Some(Self::ForeignAttributeSelectorCase),
            "create-document-qualified-name" => Some(Self::CreateDocumentQualifiedName),
            "xml-document-clone-base" => Some(Self::XmlDocumentCloneBase),
            "dom-selector-sensitive-flag" => Some(Self::DomSelectorSensitiveFlag),
            "legacy-document-xml-properties" => Some(Self::LegacyDocumentXmlProperties),
            "event-listener-noncallable-operation" => Some(Self::EventListenerNoncallableOperation),
            "document-replace-all-validity" => Some(Self::DocumentReplaceAllValidity),
            "screen-orientation-unlock-activity" => Some(Self::ScreenOrientationUnlockActivity),
            "canvas-placeholder-size" => Some(Self::CanvasPlaceholderSize),
            "canvas-track-resize" => Some(Self::CanvasTrackResize),
            "touch-contact-batch" => Some(Self::TouchContactBatch),
            "text-decoder-fatal-reset" => Some(Self::TextDecoderFatalReset),
            "text-decoder-shared-input" => Some(Self::TextDecoderSharedInput),
            "designmode-editable-false" => Some(Self::DesignModeEditableFalse),
            "window-named-frame-order" => Some(Self::WindowNamedFrameOrder),
            "range-value-serialization" => Some(Self::RangeValueSerialization),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChromeProfileError {
    Unsupported(u16),
    InvalidSelection,
    InvalidMode,
}
impl fmt::Display for ChromeProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(version) => write!(
                f,
                "unsupported Chrome DOM profile {version}; supported versions: 158"
            ),
            Self::InvalidMode => f.write_str("dom conformance must be chrome, chrome-158 or spec"),
            Self::InvalidSelection => {
                f.write_str("Chrome DOM profile must be latest or a supported major version (158)")
            }
        }
    }
}
impl std::error::Error for ChromeProfileError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChromeProfile {
    major: u16,
    standard: u64,
}
struct Definition {
    profile: ChromeProfile,
    id: &'static str,
    recorded_version: &'static str,
    base: Option<ChromeProfile>,
    overrides: &'static [(DomDecision, bool)],
}
// Future recorded profiles name this baseline and only proven changed decisions.
const DEFINITIONS: &[Definition] = &[Definition {
    profile: ChromeProfile {
        major: 158,
        standard: 0,
    },
    id: "chrome-158",
    recorded_version: "158.0.8127.88",
    base: None,
    overrides: &[],
}];
fn overlay(mut base: u64, overrides: &[(DomDecision, bool)]) -> u64 {
    for (decision, standard) in overrides {
        let mask = 1u64 << (*decision as u8);
        if *standard {
            base |= mask;
        } else {
            base &= !mask;
        }
    }
    base
}
impl ChromeProfile {
    #[must_use]
    pub fn latest() -> Self {
        Self::for_version(LATEST_SUPPORTED_CHROME_VERSION).expect("latest is a recorded profile")
    }
    pub fn for_version(major: u16) -> Result<Self, ChromeProfileError> {
        DEFINITIONS
            .iter()
            .find(|row| row.profile.major == major)
            .map(|row| Self {
                major: row.profile.major,
                standard: overlay(
                    row.base.map_or(row.profile.standard, |base| base.standard),
                    row.overrides,
                ),
            })
            .ok_or(ChromeProfileError::Unsupported(major))
    }
    #[must_use]
    pub const fn version(self) -> u16 {
        self.major
    }
    fn definition(self) -> &'static Definition {
        // Only this module constructs profiles, through the recorded registry.
        DEFINITIONS
            .iter()
            .find(|row| row.profile.major == self.major)
            .expect("validated Chrome profile")
    }
    #[must_use]
    pub fn id(self) -> &'static str {
        self.definition().id
    }
    #[must_use]
    pub fn recorded_version(self) -> &'static str {
        self.definition().recorded_version
    }
    pub fn baseline_version(self) -> u16 {
        self.definition()
            .base
            .map_or(self.major, Self::baseline_version)
    }
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn uses_standard(self, decision: DomDecision) -> bool {
        self.standard & (1u64 << (decision as u8)) != 0
    }
}
impl Default for ChromeProfile {
    fn default() -> Self {
        Self::latest()
    }
}
impl std::str::FromStr for ChromeProfile {
    type Err = ChromeProfileError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "latest" {
            return Ok(Self::latest());
        }
        let major = value
            .parse::<u16>()
            .map_err(|_| ChromeProfileError::InvalidSelection)?;
        if major.to_string() != value || major == 0 {
            return Err(ChromeProfileError::InvalidSelection);
        }
        Self::for_version(major)
    }
}
impl DomConformance {
    #[must_use]
    pub fn chrome(profile: ChromeProfile) -> Self {
        // The public enum shape is stable in this patch release.
        match profile.major {
            158 => Self::Chrome158,
            _ => unreachable!("validated supported profile has an existing mode"),
        }
    }
    #[must_use]
    pub fn chrome_latest() -> Self {
        Self::chrome(ChromeProfile::latest())
    }
    pub fn chrome_version(major: u16) -> Result<Self, ChromeProfileError> {
        ChromeProfile::for_version(major).map(Self::chrome)
    }
    #[must_use]
    pub fn chrome_profile(self) -> Option<ChromeProfile> {
        match self {
            Self::Spec => None,
            Self::Chrome158 => Some(ChromeProfile {
                major: 158,
                standard: 0,
            }),
        }
    }
    #[must_use]
    pub fn canonical(self) -> Self {
        self.chrome_profile().map_or(Self::Spec, Self::chrome)
    }
    pub fn id(self) -> &'static str {
        self.chrome_profile().map_or("spec", ChromeProfile::id)
    }
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn uses_standard(self, decision: DomDecision) -> bool {
        match self {
            Self::Spec => true,
            Self::Chrome158 => ChromeProfile {
                major: 158,
                standard: 0,
            }
            .uses_standard(decision),
        }
    }
}
impl Default for DomConformance {
    fn default() -> Self {
        Self::chrome_latest()
    }
}
impl std::str::FromStr for DomConformance {
    type Err = ChromeProfileError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "spec" {
            return Ok(Self::Spec);
        }
        if value == "chrome" {
            return Ok(Self::chrome_latest());
        }
        value
            .strip_prefix("chrome-")
            .filter(|value| *value != "latest")
            .ok_or(ChromeProfileError::InvalidMode)?
            .parse::<ChromeProfile>()
            .map(Self::chrome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorded_profiles_and_legacy_defaults_are_explicit() {
        assert_eq!(SUPPORTED_CHROME_VERSIONS, &[158]);
        let latest = ChromeProfile::latest();
        assert_eq!(latest, ChromeProfile::for_version(158).unwrap());
        assert_eq!(latest.version(), 158);
        assert_eq!(latest.baseline_version(), 158);
        assert_eq!(latest.recorded_version(), "158.0.8127.88");
        assert_eq!(DomConformance::default(), DomConformance::Chrome158);
        assert_eq!(DomConformance::chrome(latest), DomConformance::Chrome158);
        let exhaustive = match DomConformance::default() {
            DomConformance::Chrome158 => 158,
            DomConformance::Spec => 0,
        };
        assert_eq!(exhaustive, 158);
        assert_eq!(
            "chrome".parse::<DomConformance>().unwrap().id(),
            "chrome-158"
        );
        assert_eq!(
            "chrome-158".parse::<DomConformance>().unwrap(),
            DomConformance::Chrome158
        );
        assert_eq!(
            "spec".parse::<DomConformance>().unwrap(),
            DomConformance::Spec
        );
        assert!(ChromeProfile::for_version(159)
            .unwrap_err()
            .to_string()
            .contains("159"));
        for invalid in ["159", "0158", "158.0", " 158", "0", "-1", ""] {
            assert!(invalid.parse::<ChromeProfile>().is_err());
        }
        for decision in DomDecision::ALL {
            assert_eq!(DomDecision::from_key(decision.key()), Some(*decision));
            assert!(!latest.uses_standard(*decision));
            assert!(DomConformance::Spec.uses_standard(*decision));
        }
        assert!(DomDecision::from_key("unknown").is_none());
        assert!("chrome-latest"
            .parse::<DomConformance>()
            .unwrap_err()
            .to_string()
            .contains("dom conformance"));
    }
    #[test]
    fn an_override_keeps_all_other_baseline_decisions() {
        let key = DomDecision::PiReplacementCharacter;
        let changed = overlay(0, &[(key, true)]);
        let reverted = overlay(u64::MAX, &[(key, false)]);
        let mut seen = 0;
        for decision in DomDecision::ALL {
            let mask = 1u64 << (*decision as u8);
            assert_eq!(seen & mask, 0);
            seen |= mask;
            assert_eq!(changed & mask != 0, *decision == key);
            assert_eq!(reverted & mask != 0, *decision != key);
        }
        assert_eq!(overlay(0, &[]), 0);
        assert_eq!(overlay(u64::MAX, &[]), u64::MAX);
    }
    #[test]
    fn profile_selection_defaults_and_errors_are_stable() {
        assert_eq!(ChromeProfile::default(), "latest".parse().unwrap());
        assert_eq!(
            DomConformance::chrome_version(158),
            Ok(DomConformance::Chrome158)
        );
        assert_eq!(
            DomConformance::chrome_version(159),
            Err(ChromeProfileError::Unsupported(159))
        );
        assert_eq!(
            ChromeProfileError::InvalidSelection.to_string(),
            "Chrome DOM profile must be latest or a supported major version (158)"
        );
    }
}
