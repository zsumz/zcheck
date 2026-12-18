//! Tests for the explicit command-line grammar.

use std::path::PathBuf;

use super::{Command, Format, RunFormat, parse};

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

sprock::spec! {
    "parses location plan selection and json format";
    when:
        let args = parse(strings(&[
            "--root", "repo", "plan", "lint", "test", "--format", "json",
        ]));
        let args = args.ok();
    then:
        args.as_ref().and_then(|value| value.location.root.as_ref())
            == Some(&PathBuf::from("repo"));
        matches!(
            args.as_ref().map(|value| &value.command),
            Some(Command::Plan { tasks, format: Format::Json })
                if tasks == &strings(&["lint", "test"])
        );
}

sprock::spec! {
    "parses run selection format and passthrough arguments";
    when:
        let args = parse(strings(&[
            "run",
            "test",
            "--format",
            "json",
            "--",
            "--nocapture",
        ]));
    then:
        matches!(
            args.ok().map(|value| value.command),
            Some(Command::Run {
                tasks,
                format: RunFormat::Json,
                passthrough,
                ..
            }) if tasks == strings(&["test"]) && passthrough == strings(&["--nocapture"])
        );
}

sprock::spec! {
    "bare invocation selects the default run";
    expect:
        matches!(
            parse(Vec::new()).ok().map(|value| value.command),
            Some(Command::Run {
                tasks,
                format: RunFormat::Human,
                passthrough,
                logs_dir: None,
                receipt: None,
                jobs: None,
                fail_fast: false,
            }) if tasks.is_empty() && passthrough.is_empty()
        );
}

sprock::spec! {
    "parses run scheduling options strictly";
    when:
        let args = parse(strings(&["run", "check", "--jobs", "4", "--fail-fast"]));
    then:
        matches!(
            args.ok().map(|value| value.command),
            Some(Command::Run {
                jobs: Some(4),
                fail_fast: true,
                ..
            })
        );
        [
            strings(&["run", "--jobs", "0"]),
            strings(&["run", "--jobs", "many"]),
            strings(&["run", "--jobs", "2", "--jobs", "3"]),
            strings(&["run", "--fail-fast", "--fail-fast"]),
        ]
        .into_iter()
        .all(|invalid| parse(invalid).is_err());
}

sprock::spec! {
    "github format is explicitly scoped to task runs";
    when:
        let args = parse(strings(&["run", "check", "--format", "github"]));
    then:
        matches!(
            args.ok().map(|value| value.command),
            Some(Command::Run {
                format: RunFormat::Github,
                ..
            })
        );
        parse(strings(&["plan", "check", "--format", "github"])).is_err();
        parse(strings(&["doctor", "--format", "github"])).is_err();
}

sprock::spec! {
    "parses explicit run artifact paths once";
    when:
        let args = parse(strings(&[
            "run",
            "check",
            "--logs-dir",
            "artifacts/logs",
            "--receipt",
            "artifacts/receipt.json",
        ]));
    then:
        matches!(
        args.ok().map(|value| value.command),
        Some(Command::Run { logs_dir: Some(logs), receipt: Some(receipt), .. })
            if logs.to_str() == Some("artifacts/logs")
                && receipt.to_str() == Some("artifacts/receipt.json")
        );
        parse(strings(&[
            "run",
            "--receipt",
            "one.json",
            "--receipt",
            "two.json",
        ]))
        .is_err();
}

sprock::spec! {
    "rejects ambiguous locations and unknown options";
    expect:
        parse(strings(&[
            "--root",
            ".",
            "--manifest",
            "zcheck.toml",
            "list",
        ]))
        .is_err();
        parse(strings(&["plan", "check", "--jobs", "4"])).is_err();
        parse(strings(&["--version", "extra"])).is_err();
}
