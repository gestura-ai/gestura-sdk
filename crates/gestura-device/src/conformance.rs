//! The shared ring test cases, for any test that wants to run them. The
//! format is described in `conformance/README.md`.

/// One scenario and what a device must answer.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub name: &'static str,
    pub scenario: &'static str,
    pub expected: &'static str,
}

macro_rules! case {
    ($path:literal) => {
        Case {
            name: $path,
            scenario: include_str!(concat!("../../../conformance/", $path, ".scenario")),
            expected: include_str!(concat!("../../../conformance/", $path, ".expected")),
        }
    };
}

/// Every ring and simulator passes these. They cover the messages, not which
/// touch or movement is a gesture.
pub const RING_V0_3: [Case; 4] = [
    case!("ring-v0.3/haptic"),
    case!("ring-v0.3/long-command"),
    case!("ring-v0.3/other-command"),
    case!("ring-v0.3/settings"),
];
