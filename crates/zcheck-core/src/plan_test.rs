//! Tests for deterministic shared dependency and platform planning.

use crate::{Manifest, Platform, PlatformApplicability, TaskName};

fn names(plan: &crate::Plan) -> Vec<&str> {
    plan.tasks()
        .iter()
        .map(|task| task.name().as_str())
        .collect()
}

sprock::spec! {
    "resolves shared dependencies once in dependency order";
    given:
        let source = r#"
schema = 1

[tasks.provenance]
run = ["scripts/provenance"]

[tasks.lint]
needs = ["provenance"]
run = ["cargo", "clippy"]

[tasks.test]
needs = ["provenance"]
run = ["cargo", "test"]

[tasks.check]
needs = ["lint", "test"]
"#;
    when:
        let manifest = Manifest::parse(source);
        let selection = "check".parse::<TaskName>().ok();
        let plan = manifest
            .ok()
            .zip(selection)
            .and_then(|(value, name)| value.plan(&[name], Platform::Linux).ok());
    then:
        plan.as_ref().map(names) == Some(vec!["provenance", "lint", "test", "check"]);
        plan.as_ref()
            .and_then(|value| value.tasks().last())
            .is_some_and(|task| task.timeout().is_none());
}

sprock::spec! {
    "retains the skipped platform branch without its private dependencies";
    given:
        let source = r#"
schema = 1

[tasks.windows-setup]
run = ["pwsh", "-File", "scripts/setup.ps1"]

[tasks.windows]
needs = ["windows-setup"]
run = ["pwsh", "-File", "scripts/smoke.ps1"]
platforms = ["windows"]

[tasks.unix]
run = ["scripts/smoke"]
platforms = ["linux", "macos"]

[tasks.smoke]
needs = ["unix", "windows"]
"#;
    when:
        let manifest = Manifest::parse(source);
        let selection = "smoke".parse::<TaskName>().ok();
        let plan = manifest
            .ok()
            .zip(selection)
            .and_then(|(value, name)| value.plan(&[name], Platform::Macos).ok());
    then:
        plan.as_ref().map(names) == Some(vec!["unix", "windows", "smoke"]);
        plan.as_ref()
            .and_then(|value| value.tasks().get(1))
            .map(super::PlannedTask::applicability) == Some(PlatformApplicability::Skipped);
}

sprock::spec! {
    "serializes a versioned plan without environment values";
    given:
        let source = r#"
schema = 1

[tasks.check]
run = ["cargo", "test"]
env = { TOKEN = "secret" }
"#;
    when:
        let manifest = Manifest::parse(source);
        let selection = "check".parse::<TaskName>().ok();
        let plan = manifest
            .ok()
            .zip(selection)
            .and_then(|(value, name)| value.plan(&[name], Platform::Linux).ok());
        let json = plan
            .as_ref()
            .and_then(|value| serde_json::to_string(value).ok());
    then:
        json.as_ref().is_some_and(|value| value.contains("\"schema\":1"));
        json.as_ref().is_some_and(|value| value.contains("\"TOKEN\""));
        json.as_ref().is_some_and(|value| !value.contains("secret"));
}

sprock::spec! {
    "projects default and task timeout precedence only onto processes";
    given:
        let source = r#"
schema = 1
[execution]
default_timeout = "20m"

[tasks.defaulted]
run = ["cargo", "test"]

[tasks.overridden]
run = ["cargo", "doc"]
timeout = "30s"

[tasks.check]
needs = ["defaulted", "overridden"]
"#;
    when:
        let manifest = Manifest::parse(source);
        let selection = "check".parse::<TaskName>().ok();
        let plan = manifest
            .ok()
            .zip(selection)
            .and_then(|(value, name)| value.plan(&[name], Platform::Linux).ok());
        let timeouts = plan.as_ref().map(|value| {
            value
                .tasks()
                .iter()
                .map(|task| task.timeout().map(crate::DurationSpec::as_str))
                .collect::<Vec<_>>()
        });
    then:
        timeouts == Some(vec![Some("20m"), Some("30s"), None]);
}
