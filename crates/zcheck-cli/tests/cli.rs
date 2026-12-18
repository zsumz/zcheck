//! End-to-end inspection-command contracts for the published binary.

use std::path::{Path, PathBuf};
use std::process::Command;

use zcheck_testkit::RepositoryFixture;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_zcheck")
}

sprock::spec! {
    "validates the canonical repository manifest";
    when:
        let output = Command::new(binary())
            .current_dir(workspace())
            .arg("validate")
            .output()
            .ok();
    then:
        output.as_ref().is_some_and(|value| value.status.success());
        output.as_ref().is_some_and(|value| {
            String::from_utf8_lossy(&value.stdout).contains("zcheck.toml: valid")
        });
}

sprock::spec! {
    "emits a versioned json plan for the default task";
    when:
        let output = Command::new(binary())
            .current_dir(workspace())
            .args(["plan", "--format", "json"])
            .output()
            .ok();
    then:
        output.as_ref().is_some_and(|value| value.status.success());
        let report = output
            .as_ref()
            .and_then(|value| serde_json::from_slice::<serde_json::Value>(&value.stdout).ok());
        report.as_ref().and_then(|value| value["schema"].as_u64()) == Some(1);
        report
            .as_ref()
            .and_then(|value| value["selection"][0].as_str())
            == Some("check");
}

sprock::spec! {
    "human plans quote every argument boundary";
    given:
        let fixture = RepositoryFixture::new(
            r#"schema = 1
default = "check"
[execution]
repository_state = "ignore"
[tasks.check]
run = ["tool", "hello world", "--value=a b", "quote\"inside"]
"#,
        );
    when:
        let output = fixture.command(binary()).arg("plan").output().ok();
    then:
        output.as_ref().is_some_and(|value| value.status.success());
        output.as_ref().is_some_and(|value| {
            String::from_utf8_lossy(&value.stdout)
                .contains(r#""tool" "hello world" "--value=a b" "quote\"inside""#)
        });
}
