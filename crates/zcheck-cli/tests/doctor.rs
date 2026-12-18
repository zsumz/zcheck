//! End-to-end doctor contracts for optional repository capabilities.

use zcheck_testkit::RepositoryFixture;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_zcheck")
}

sprock::spec! {
    "ignore repository state does not require git";
    given:
        let fixture = RepositoryFixture::new(
            r#"schema = 1
default = "check"
[execution]
repository_state = "ignore"
[tasks.check]
run = ["zcheck-doctor-task", "--version"]
"#,
        );
        let tool = if cfg!(windows) {
            "zcheck-doctor-task.exe"
        } else {
            "zcheck-doctor-task"
        };
        assert!(fixture.copy_to_cache(binary(), tool).is_some());
    when:
        let output = fixture
            .command(binary())
            .env("PATH", fixture.cache())
            .args(["doctor", "--format", "json"])
            .output()
            .ok();
    then:
        output.as_ref().is_some_and(|value| value.status.success());
        let report = output
            .as_ref()
            .and_then(|value| serde_json::from_slice::<serde_json::Value>(&value.stdout).ok());
        report.as_ref().and_then(|value| value["status"].as_str()) == Some("passed");
        report.as_ref().is_some_and(|value| {
            value["checks"].as_array().is_some_and(|checks| {
                checks.iter().all(|check| check["name"] != "git")
                    && checks.iter().any(|check| {
                        check["name"] == "repository-state" && check["status"] == "passed"
                    })
                    && checks
                        .iter()
                        .any(|check| check["name"] == "default-task" && check["status"] == "passed")
            })
        });
}
