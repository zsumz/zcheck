//! Golden compatibility tests for the published schema-1 contracts.

use crate::{Manifest, Plan, Platform, Receipt, RunStatus, TaskName, TaskStatus};

const MANIFEST_CONTRACT: &str = include_str!("../contracts/schema-1/manifest.toml");
const PLAN_CONTRACT: &str = include_str!("../contracts/schema-1/plan-linux.json");
const RECEIPT_CONTRACT: &str = include_str!("../contracts/schema-1/receipt.json");

sprock::spec! {
    "manifest and linux plan match the schema one golden contract";
    when:
        let manifest = Manifest::parse(MANIFEST_CONTRACT).map_err(|error| error.to_string());
    then:
        manifest.as_ref().map(Manifest::schema) == Ok(Manifest::SCHEMA);
    when:
        let plan = manifest.and_then(|manifest| {
            let check = "check"
                .parse::<TaskName>()
                .map_err(|error| error.to_string())?;
            manifest
                .plan(&[check], Platform::Linux)
                .map_err(|error| error.to_string())
        });
    then:
        plan.as_ref().map(Plan::schema) == Ok(Plan::SCHEMA);
    when:
        let actual = plan.and_then(|plan| {
            plan.to_json_pretty().map_err(|error| error.to_string())
        });
    then:
        actual.as_deref() == Ok(PLAN_CONTRACT.trim_end());
}

sprock::spec! {
    "receipt round trips the schema one golden contract";
    when:
        let parsed = Receipt::parse_json(RECEIPT_CONTRACT).map_err(|error| error.to_string());
    then:
        parsed.as_ref().map(|value| value.schema) == Ok(Receipt::SCHEMA);
        parsed.as_ref().map(|value| value.status) == Ok(RunStatus::Cancelled);
        parsed.as_ref().map(|value| {
            value
                .tasks
                .iter()
                .map(|task| task.status)
                .collect::<Vec<_>>()
        }) == Ok(vec![
            TaskStatus::Passed,
            TaskStatus::Failed,
            TaskStatus::Blocked,
            TaskStatus::Skipped,
            TaskStatus::Cancelled,
        ]);
    when:
        let actual = parsed.and_then(|value| value.to_json_pretty().map_err(|error| error.to_string()));
    then:
        actual.as_deref() == Ok(RECEIPT_CONTRACT.trim_end());
}

sprock::spec! {
    "receipt parser rejects unknown versions and fields";
    given:
        let unsupported = RECEIPT_CONTRACT.replacen("\"schema\": 1", "\"schema\": 2", 1);
        let unknown = RECEIPT_CONTRACT.replacen(
            "\"schema\": 1,",
            "\"schema\": 1,\n  \"unexpected\": true,",
            1,
        );
    expect:
        Receipt::parse_json(&unsupported).map_err(|error| error.to_string())
            == Err("unsupported receipt schema 2; this zcheck supports schema 1".to_owned());
        Receipt::parse_json(&unknown)
            .map_err(|error| error.to_string())
            .is_err_and(|error| error.contains("unknown field"));
}
