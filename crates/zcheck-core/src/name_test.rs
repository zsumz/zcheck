//! Tests for task-name identity rules.

use std::str::FromStr;

use super::TaskName;

sprock::spec! {
    "accepts the schema shape";
    expect:
        TaskName::from_str(source).is_ok();
    where:
        source;
        word: "check";
        hyphen: "rust-lint";
        underscore_and_digit: "test_2";
        single_letter: "a";
}

sprock::spec! {
    "rejects names that could weaken lookup";
    expect:
        TaskName::from_str(source).is_err();
    where:
        source;
        empty: "";
        uppercase: "Check";
        leading_digit: "2test";
        period: "rust.lint";
        space: "rust lint";
}
