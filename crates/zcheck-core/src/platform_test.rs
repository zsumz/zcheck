//! Tests for fail-closed host-platform selection.

use super::{Platform, from_target_flags};

sprock::spec! {
    "maps only the three supported host families";
    expect:
        from_target_flags(windows, macos, linux) == expected;
    where:
        windows | macos | linux || expected: Option<Platform>;
        windows: true | false | false || Some(Platform::Windows);
        macos: false | true | false || Some(Platform::Macos);
        linux: false | false | true || Some(Platform::Linux);
        unsupported: false | false | false || None;
}

sprock::spec! {
    "recognizes the current test host";
    expect:
        Platform::current().is_some();
}
