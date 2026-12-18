//! Adversarial contracts for exact checkout-state evidence and receipts.

use std::fs;

use zcheck_testkit::RepositoryFixture;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_zcheck")
}

fn quoted(value: &str) -> String {
    format!("{value:?}")
}

fn report(output: &std::process::Output) -> Option<serde_json::Value> {
    serde_json::from_slice(&output.stdout).ok()
}

fn tracked_fixture(policy: &str, command: &str) -> RepositoryFixture {
    let fixture = RepositoryFixture::new(&format!(
        r#"schema = 1
default = "check"
[execution]
repository_state = "{policy}"
[tasks.check]
run = {command}
tools = ["git"]
env = {{ RECEIPT_SECRET = "must-not-appear" }}
"#
    ));
    assert!(fixture.write_repository_file("tracked.txt", "clean\n"));
    assert!(fixture.write_repository_file(
        "mutation.patch",
        "diff --git a/tracked.txt b/tracked.txt\n--- a/tracked.txt\n+++ b/tracked.txt\n@@ -1 +1 @@\n-one dirty\n+two dirty\n",
    ));
    assert!(fixture.initialize_git());
    fixture
}

sprock::spec! {
    "preserve detects content changes hidden by the same status code";
    given:
        let fixture = tracked_fixture("preserve", r#"["git", "apply", "mutation.patch"]"#);
        assert!(fixture.write_repository_file("tracked.txt", "one dirty\n"));
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "json"])
            .output();
    then:
        output.as_ref().ok().and_then(|value| value.status.code()) == Some(1);
        let receipt = output.as_ref().ok().and_then(report);
        receipt.as_ref().and_then(|value| value["status"].as_str()) == Some("failed");
        receipt
            .as_ref()
            .and_then(|value| value["repository"]["preserved"].as_bool())
            == Some(false);
        receipt.as_ref().is_some_and(|value| {
            value["tasks"].as_array().is_some_and(|tasks| {
                tasks.iter().any(|task| {
                    task["name"] == "repository-state"
                        && task["reason"]
                            .as_str()
                            .is_some_and(|reason| reason.contains("tracked.txt"))
                })
            })
        });
        output
            .as_ref()
            .is_ok_and(|value| !String::from_utf8_lossy(&value.stdout).contains("must-not-appear"));
}

sprock::spec! {
    "preserve accepts an exactly unchanged dirty checkout";
    given:
        let command = format!("[{}, \"--version\"]", quoted(binary()));
        let fixture = tracked_fixture("preserve", &command);
        assert!(fixture.write_repository_file("tracked.txt", "one dirty\n"));
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "json"])
            .output();
    then:
        output.as_ref().is_ok_and(|value| value.status.success());
        let receipt = output.as_ref().ok().and_then(report);
        receipt
            .as_ref()
            .and_then(|value| value["repository"]["preserved"].as_bool())
            == Some(true);
        receipt
            .as_ref()
            .and_then(|value| value["runner"]["version"].as_str())
            == Some(env!("CARGO_PKG_VERSION"));
}

sprock::spec! {
    "clean rejects initial dirt without starting tasks";
    given:
        let fixture = tracked_fixture("clean", r#"["git", "apply", "mutation.patch"]"#);
        assert!(fixture.write_repository_file("tracked.txt", "one dirty\n"));
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "json"])
            .output();
    then:
        output.as_ref().ok().and_then(|value| value.status.code()) == Some(1);
        fs::read_to_string(fixture.repository().join("tracked.txt"))
            .ok()
            .as_deref()
            == Some("one dirty\n");
        let receipt = output.as_ref().ok().and_then(report);
        receipt
            .as_ref()
            .and_then(|value| value["tasks"].as_array())
            .map(Vec::len)
            == Some(1);
}

sprock::spec! {
    "explicit artifacts are persisted without failing preservation";
    given:
        let command = format!("[{}, \"--version\"]", quoted(binary()));
        let fixture = tracked_fixture("preserve", &command);
    when:
        let output = fixture
            .command(binary())
            .args([
                "run",
                "--format",
                "json",
                "--logs-dir",
                "artifacts/logs",
                "--receipt",
                "artifacts/receipt.json",
            ])
            .output();
    then:
        output.as_ref().is_ok_and(|value| value.status.success());
        let receipt_path = fixture.repository().join("artifacts/receipt.json");
        let persisted = fs::read(&receipt_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        persisted
            .as_ref()
            .and_then(|value| value["repository"]["preserved"].as_bool())
            == Some(true);
        fixture.repository().join("artifacts/logs").is_dir();
}
