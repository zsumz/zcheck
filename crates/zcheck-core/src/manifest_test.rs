//! Tests for strict manifest decoding.

use super::Manifest;

const VALID: &str = r#"
schema = 1
default = "check"

[execution]
jobs = 2
default_timeout = "20m"
repository_state = "preserve"

[tasks.test]
description = "Run tests."
run = ["cargo", "test"]

[tasks.check]
needs = ["test"]
"#;

sprock::spec! {
    "decodes a complete manifest";
    when:
        let manifest = Manifest::parse(VALID);
    then:
        manifest.as_ref().map(Manifest::schema) == Ok(1);
        manifest.as_ref().map(|value| value.execution().jobs()) == Ok(2);
        manifest
            .as_ref()
            .ok()
            .and_then(Manifest::default_task)
            .map(ToString::to_string) == Some("check".to_owned());
}

sprock::spec! {
    "rejects unknown fields at every schema level";
    given:
        let source = VALID.replace(original, replacement);
    when:
        let error = Manifest::parse(&source).map_err(|value| value.to_string());
    then:
        error.is_err_and(|message| message.contains("unknown field"));
    where:
        original | replacement;
        root: "schema = 1" | "schema = 1\nschemma = 1";
        execution: "jobs = 2" | "jobs = 2\njob = 4";
        task: "run = [\"cargo\", \"test\"]" | "rnu = [\"cargo\"]";
}

sprock::spec! {
    "rejects unknown schema versions";
    given:
        let source = VALID.replace("schema = 1", "schema = 2");
    when:
        let error = Manifest::parse(&source).map_err(|value| value.to_string());
    then:
        error == Err("unsupported manifest schema 2; this zcheck supports schema 1".to_owned());
}
