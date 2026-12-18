//! Tests for bounded manifest duration syntax.

use super::DurationSpec;

sprock::spec! {
    "parses supported units without normalizing the source";
    when:
        let duration = "20m".parse::<DurationSpec>();
    then:
        duration.as_ref().map(DurationSpec::milliseconds) == Ok(1_200_000);
        duration.as_ref().map(DurationSpec::as_str) == Ok("20m");
}

sprock::spec! {
    "rejects zero missing units and overflow";
    expect:
        source.parse::<DurationSpec>().is_err();
    where:
        source;
        zero: "0s";
        missing_unit: "20";
        negative: "-1s";
        overflow: "18446744073709551615h";
}
