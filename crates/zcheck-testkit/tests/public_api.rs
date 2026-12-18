//! External-consumer proof for the published zcheck-core analysis surface.

use zcheck_core::{
    DurationSpec, ExecutionPolicy, Manifest, Plan, PlannedTask, PlannedTaskKind, Platform,
    PlatformApplicability, RepositoryStatePolicy, Task, TaskName,
};

const MANIFEST: &str = r#"
schema = 1
default = "check"

[execution]
jobs = 3
default_timeout = "10m"
repository_state = "clean"

[tasks.architecture]
description = "Review architecture policy."
run = ["zrail", "check"]
cwd = "."
env = { ZRAIL_MODE = "reviewed" }
tools = ["zrail"]
timeout = "2m"
platforms = ["linux", "macos"]
resources = ["review-lock"]
inputs = ["zrail.toml", "zrail.lock", "scripts/guardrails"]

[tasks.guardrails]
description = "Run repository guardrails."
run = ["scripts/guardrails"]

[tasks.check]
description = "Qualify the repository."
needs = ["architecture", "guardrails"]
inputs = ["docs/qualification.md"]
"#;

sprock::spec! {
    "static consumers can inspect every review relevant field";
    when:
        let manifest = Manifest::parse(MANIFEST);
    then:
        manifest.as_ref().map(Manifest::schema) == Ok(Manifest::SCHEMA);
        manifest.as_ref().ok().and_then(Manifest::default_task).map(TaskName::as_str) == Some("check");
        manifest.as_ref().map(Manifest::tasks).map(std::collections::BTreeMap::len) == Ok(3);
        let execution = manifest.as_ref().map(Manifest::execution);
        execution.map(ExecutionPolicy::jobs) == Ok(3);
        execution.ok().and_then(ExecutionPolicy::default_timeout).map(DurationSpec::as_str) == Some("10m");
        execution.map(ExecutionPolicy::repository_state) == Ok(RepositoryStatePolicy::Clean);
        let architecture = "architecture".parse::<TaskName>();
        let task = manifest
            .as_ref()
            .ok()
            .zip(architecture.as_ref().ok())
            .and_then(|(manifest, name)| manifest.task(name));
        task.map(Task::description) == Some("Review architecture policy.");
        task.and_then(Task::run) == Some(&["zrail".to_owned(), "check".to_owned()][..]);
        task.map(Task::needs) == Some(&[][..]);
        task.and_then(Task::cwd) == Some(".");
        task.map(|value| value.env().keys().map(String::as_str).collect::<Vec<_>>()) == Some(vec!["ZRAIL_MODE"]);
        task.and_then(|value| value.env().get("ZRAIL_MODE")).map(String::as_str) == Some("reviewed");
        task.map(Task::tools) == Some(&["zrail".to_owned()][..]);
        task.and_then(|value| value.timeout()).map(DurationSpec::as_str) == Some("2m");
        task.map(Task::platforms) == Some(&[Platform::Linux, Platform::Macos][..]);
        task.map(Task::resources) == Some(&["review-lock".to_owned()][..]);
        task.map(Task::inputs) == Some(&[
            "zrail.toml".to_owned(),
            "zrail.lock".to_owned(),
            "scripts/guardrails".to_owned(),
        ][..]);
        let local_programs = manifest.as_ref().map(|value| {
            value
                .tasks()
                .values()
                .filter_map(Task::run)
                .filter_map(|command| command.first())
                .filter(|program| program.starts_with("scripts/"))
                .map(String::as_str)
                .collect::<Vec<_>>()
        });
        local_programs == Ok(vec!["scripts/guardrails"]);
        let check = "check".parse::<TaskName>();
        manifest.as_ref().ok().zip(check.as_ref().ok())
            .and_then(|(value, name)| value.task(name))
            .map(Task::needs)
            .map(|needs| needs.iter().map(TaskName::as_str).collect::<Vec<_>>())
            == Some(vec!["architecture", "guardrails"]);
}

sprock::spec! {
    "static consumers can resolve every supported platform without execution";
    given:
        let manifest = Manifest::parse(MANIFEST);
        let check = "check".parse::<TaskName>();
    when:
        let plan = manifest.as_ref()
            .map_err(ToString::to_string)
            .and_then(|manifest| {
                let check = check.as_ref().map_err(ToString::to_string)?;
                manifest.plan(std::slice::from_ref(check), platform).map_err(|error| error.to_string())
            });
    then:
        manifest.is_ok();
        check.is_ok();
        plan.as_ref().map(Plan::schema) == Ok(Plan::SCHEMA);
        plan.as_ref().map(Plan::platform) == Ok(platform);
        plan.as_ref().map(Plan::jobs) == Ok(3);
        let selection = plan.as_ref().map(Plan::selection);
        selection.ok() == check.as_ref().ok().map(std::slice::from_ref);
        plan.as_ref().map(Plan::tasks).map(<[PlannedTask]>::len) == Ok(3);
        let architecture = plan.as_ref().ok().and_then(|value| value.tasks().first());
        architecture.map(PlannedTask::name).map(TaskName::as_str) == Some("architecture");
        architecture.map(PlannedTask::description) == Some("Review architecture policy.");
        architecture.map(PlannedTask::kind) == Some(PlannedTaskKind::Executable);
        architecture.map(PlannedTask::command) == Some(Some(&["zrail".to_owned(), "check".to_owned()][..]));
        architecture.map(PlannedTask::needs) == Some(&[][..]);
        architecture.map(PlannedTask::cwd) == Some(".");
        architecture.map(PlannedTask::environment) == Some(&["ZRAIL_MODE".to_owned()][..]);
        architecture.map(PlannedTask::tools) == Some(&["zrail".to_owned()][..]);
        architecture.map(PlannedTask::resources) == Some(&["review-lock".to_owned()][..]);
        architecture.map(PlannedTask::inputs) == Some(&[
            "zrail.toml".to_owned(),
            "zrail.lock".to_owned(),
            "scripts/guardrails".to_owned(),
        ][..]);
        architecture.map(PlannedTask::applicability) == Some(applicability);
        architecture.and_then(PlannedTask::timeout).map(DurationSpec::as_str) == Some("2m");
        let aggregate = plan.as_ref().ok().and_then(|value| value.tasks().last());
        aggregate.map(PlannedTask::name).map(TaskName::as_str) == Some("check");
        aggregate.map(PlannedTask::kind) == Some(PlannedTaskKind::Aggregate);
        aggregate.and_then(PlannedTask::command) == None;
        aggregate.map(PlannedTask::needs)
            .map(|needs| needs.iter().map(TaskName::as_str).collect::<Vec<_>>())
            == Some(vec!["architecture", "guardrails"]);
        aggregate.map(PlannedTask::inputs) == Some(&["docs/qualification.md".to_owned()][..]);
    where:
        platform | applicability;
        linux: Platform::Linux | PlatformApplicability::Applicable;
        macos: Platform::Macos | PlatformApplicability::Applicable;
        windows: Platform::Windows | PlatformApplicability::Skipped;
}
