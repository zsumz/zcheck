//! Compatibility tests for the published process exit-code table.

use super::{CONFIGURATION, INTERNAL, INTERRUPTED, PASSED, QUALIFICATION_FAILED};

sprock::spec! {
    "stable exit codes have the documented values";
    expect:
        PASSED == 0;
        QUALIFICATION_FAILED == 1;
        CONFIGURATION == 2;
        INTERNAL == 3;
        INTERRUPTED == 130;
}
