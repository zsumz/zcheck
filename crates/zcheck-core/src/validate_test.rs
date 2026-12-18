//! Tests for fail-closed semantic and graph validation.

use crate::Manifest;

fn manifest(tasks: &str) -> String {
    format!("schema = 1\ndefault = \"check\"\n{tasks}")
}

sprock::spec! {
    "reports a complete cycle";
    given:
        let source = manifest(
            r#"
[tasks.check]
needs = ["package"]

[tasks.package]
needs = ["check"]
"#,
        );
    when:
        let error = Manifest::parse(&source).map_err(|value| value.to_string());
    then:
        error == Err("invalid task graph:\ncheck -> package -> check".to_owned());
}

sprock::spec! {
    "rejects unknown dependencies and empty tasks";
    given:
        let unknown = manifest("[tasks.check]\nneeds = [\"missing\"]\n");
        let empty = manifest("[tasks.check]\ndescription = \"Nothing.\"\n");
    expect:
        Manifest::parse(&unknown)
            .map_err(|value| value.to_string())
            .is_err_and(|message| message.contains("unknown task `missing`"));
        Manifest::parse(&empty)
            .map_err(|value| value.to_string())
            .is_err_and(|message| message.contains("must define run, needs, or both"));
}

sprock::spec! {
    "rejects paths that may escape on any supported platform";
    given:
        let source = manifest(&format!("[tasks.check]\n{fields}\n"));
    expect:
        Manifest::parse(&source)
            .map_err(|value| value.to_string())
            .is_err_and(|message| message.contains("repository root"));
    where:
        fields;
        cwd: "run = [\"cargo\"]\ncwd = \"../outside\"";
        inputs: "run = [\"cargo\"]\ninputs = [\"..\\\\outside\"]";
        executable: "run = [\"../outside\"]";
}

sprock::spec! {
    "rejects duplicate graph and scheduling metadata";
    given:
        let source = manifest(
            r#"
[tasks.leaf]
run = ["cargo", "test"]

[tasks.check]
needs = ["leaf", "leaf"]
"#,
        );
    expect:
        Manifest::parse(&source)
            .map_err(|value| value.to_string())
            .is_err_and(|message| message.contains("duplicate dependency `leaf`"));
}

sprock::spec! {
    "rejects process only fields on aggregate tasks";
    given:
        let source = manifest(&format!(
            "[tasks.leaf]\nrun = [\"cargo\"]\n[tasks.check]\nneeds = [\"leaf\"]\n{field}\n"
        ));
    expect:
        Manifest::parse(&source)
            .map_err(|value| value.to_string())
            .is_err_and(|message| message.contains("process field"));
    where:
        field;
        cwd: "cwd = \".\"";
        environment: "env = { MARKER = \"present\" }";
        tools: "tools = [\"cargo\"]";
        timeout: "timeout = \"1s\"";
        resources: "resources = [\"cargo-target\"]";
}

sprock::spec! {
    "rejects unrepresentable process values and escaping tool paths";
    given:
        let source = manifest(&format!("[tasks.check]\n{field}\n"));
    expect:
        Manifest::parse(&source).is_err();
    where:
        field;
        nul_in_argument: "run = [\"cargo\", \"a\\u0000b\"]";
        nul_in_environment: "run = [\"cargo\"]\nenv = { MARKER = \"a\\u0000b\" }";
        escaping_tool: "run = [\"cargo\"]\ntools = [\"..\\\\outside\"]";
}

sprock::spec! {
    "accepts platform specific absolute executable paths";
    given:
        let source = manifest(&format!("[tasks.check]\nrun = [{executable:?}]\n"));
    expect:
        Manifest::parse(&source).is_ok();
    where:
        executable;
        unix: r"/usr/bin/tool";
        windows: r"C:\Tools\tool.exe";
}
