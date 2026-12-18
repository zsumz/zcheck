//! Black-box contracts for GitHub reporting and failure artifact retention.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use zcheck_testkit::RepositoryFixture;

#[path = "github_reporter/fixture.rs"]
mod fixture;

const ROLE: &str = "ZCHECK_GITHUB_REPORTER_ROLE";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_zcheck")
}

fn fixture_binary() -> PathBuf {
    let executable = env::current_exe();
    assert!(executable.is_ok(), "test executable must be available");
    executable.unwrap_or_default()
}

fn quoted(path: impl AsRef<Path>) -> String {
    format!("{:?}", path.as_ref().display().to_string())
}

fn failing_command() -> String {
    format!(
        "run = [{}, \"--exact\", {:?}, \"--nocapture\"]\nenv = {{ {ROLE} = \"fail\", RUST_BACKTRACE = \"0\" }}\n",
        quoted(fixture_binary()),
        fixture::TEST_NAME
    )
}

sprock::spec! {
    "github groups are serial and failure keeps its exit and artifacts";
    given:
        let fixture = RepositoryFixture::new(&format!(
            "schema = 1\ndefault = \"check\"\n[execution]\nrepository_state = \"preserve\"\n[tasks.fail]\n{}[tasks.check]\nneeds = [\"fail\"]\n",
            failing_command()
        ));
        assert!(fixture.initialize_git());
    when:
        let output = fixture
            .command(binary())
            .args([
                "run",
                "--format",
                "github",
                "--logs-dir",
                "artifacts/logs",
                "--receipt",
                "artifacts/receipt.json",
            ])
            .output();
        assert_eq!(
            output.as_ref().ok().and_then(|value| value.status.code()),
            Some(1),
            "{}",
            output.as_ref().map_or_else(
                |_| String::new(),
                |value| String::from_utf8_lossy(&value.stderr).into_owned()
            )
        );
    then:
        output.as_ref().is_ok_and(|value| value.stderr.is_empty());
        let stdout = output.as_ref().map_or_else(
            |_| String::new(),
            |value| String::from_utf8_lossy(&value.stdout).into_owned(),
        );
        serial_groups(&stdout) == Ok(());
        stdout.contains("::error title=zcheck failed%3A fail::");
        stdout.lines().any(|line| {
            line.starts_with("| ") && line.contains("::error title=injected::payload%")
        });
        !stdout
            .lines()
            .any(|line| line.starts_with("::error title=injected"));
        let receipt_path = fixture.repository().join("artifacts/receipt.json");
        let receipt = fs::read_to_string(&receipt_path)
            .ok()
            .and_then(|value| serde_json::from_str::<serde_json::Value>(&value).ok());
        receipt.as_ref().and_then(|value| value["status"].as_str()) == Some("failed");
        receipt
            .as_ref()
            .and_then(|value| value["repository"]["preserved"].as_bool())
            == Some(true);
        fixture.repository().join("artifacts/logs").is_dir();
}

sprock::spec! {
    "github annotations have a stable run wide limit";
    given:
        let mut manifest = String::from(
            "schema = 1\ndefault = \"check\"\n[execution]\nrepository_state = \"ignore\"\n",
        );
        let mut needs = Vec::new();
        for index in 0..12 {
            let name = format!("fail-{index}");
            manifest.push_str("[tasks.");
            manifest.push_str(&name);
            manifest.push_str("]\nrun = [\"missing-zcheck-tool-");
            manifest.push_str(&index.to_string());
            manifest.push_str("\"]\n");
            needs.push(format!("\"{name}\""));
        }
        manifest.push_str("[tasks.check]\nneeds = [");
        manifest.push_str(&needs.join(", "));
        manifest.push_str("]\n");
        let fixture = RepositoryFixture::new(&manifest);
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "github"])
            .output();
    then:
        output.as_ref().ok().and_then(|value| value.status.code()) == Some(1);
        let stdout = output.as_ref().map_or_else(
            |_| String::new(),
            |value| String::from_utf8_lossy(&value.stdout).into_owned(),
        );
        let annotations = stdout
            .lines()
            .filter(|line| line.starts_with("::error"))
            .collect::<Vec<_>>();
        annotations.len() == 10;
        annotations
            .last()
            .is_some_and(|line| line.contains("zcheck additional failures"));
}

fn serial_groups(output: &str) -> Result<(), &'static str> {
    let mut open = false;
    let mut groups = 0;
    for line in output.lines() {
        if line.starts_with("::group::") {
            if open {
                return Err("GitHub groups must never nest or overlap");
            }
            open = true;
            groups += 1;
        } else if line == "::endgroup::" {
            if !open {
                return Err("every GitHub group close must have an open group");
            }
            open = false;
        }
    }
    if open {
        return Err("the final GitHub group must close");
    }
    if groups != 3 {
        return Err("two task groups and one summary are expected");
    }
    Ok(())
}
