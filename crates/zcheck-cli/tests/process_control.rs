//! Adversarial process-tree, timeout, interruption, and output-capture contracts.

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use command_group::{Signal, UnixChildExt};
use zcheck_testkit::RepositoryFixture;

#[path = "process_control/fixture.rs"]
mod fixture;

const ROLE: &str = "ZCHECK_PROCESS_FIXTURE_ROLE";
const HEARTBEAT: &str = "ZCHECK_PROCESS_FIXTURE_HEARTBEAT";
const LATER_MARKER: &str = "ZCHECK_PROCESS_FIXTURE_LATER";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_zcheck")
}

fn quoted(value: impl AsRef<Path>) -> String {
    format!("{:?}", value.as_ref().display().to_string())
}

fn fixture_binary() -> PathBuf {
    let executable = std::env::current_exe();
    assert!(
        executable.is_ok(),
        "process-control test executable must be available"
    );
    executable.unwrap_or_default()
}

fn manifest(role: &str, timeout: &str, heartbeat: &Path) -> String {
    let helper = quoted(fixture_binary());
    let heartbeat = quoted(heartbeat);
    let test_name = fixture::TEST_NAME;
    format!(
        r#"schema = 1
default = "task"
[execution]
repository_state = "ignore"
default_timeout = {timeout:?}
[tasks.task]
run = [{helper}, "--exact", {test_name:?}, "--nocapture"]
env = {{ {ROLE} = {role:?}, {HEARTBEAT} = {heartbeat} }}
"#
    )
}

fn parse(output: &std::process::Output) -> Option<serde_json::Value> {
    serde_json::from_slice(&output.stdout).ok()
}

fn task<'a>(receipt: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    receipt["tasks"]
        .as_array()?
        .iter()
        .find(|task| task["name"] == name)
}

fn wait_until(timeout: Duration, predicate: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if predicate() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    predicate()
}

sprock::spec! {
    "large stdout and stderr stream without deadlock or memory buffering";
    given:
        let placeholder = Path::new("unused");
        let manifest = manifest("large-output", "10s", placeholder);
        let fixture = RepositoryFixture::new(&manifest);
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "json"])
            .output();
    then:
        output.as_ref().is_ok_and(|value| value.status.success());
        let receipt = output.as_ref().ok().and_then(parse);
        let log = receipt
            .as_ref()
            .and_then(|value| task(value, "task"))
            .and_then(|value| value["log"].as_str())
            .map(PathBuf::from);
        log.as_ref()
            .and_then(|path| fs::metadata(path).ok())
            .is_some_and(|metadata| metadata.len() > 4 * 1024 * 1024);
}

#[cfg(unix)]
sprock::spec! {
    "timeout allows graceful process group exit before forcing";
    given:
        let manifest = manifest("graceful", "500ms", Path::new("unused"));
        let fixture = RepositoryFixture::new(&manifest);
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "json"])
            .output();
    then:
        output.as_ref().ok().and_then(|value| value.status.code()) == Some(1);
        let receipt = output.as_ref().ok().and_then(parse);
        let result = receipt.as_ref().and_then(|value| task(value, "task"));
        result.and_then(|value| value["termination"]["reason"].as_str()) == Some("timeout");
        result.and_then(|value| value["termination"]["forced"].as_bool()) == Some(false);
}

sprock::spec! {
    "timeout force kills the complete process tree";
    given:
        let fixture = RepositoryFixture::new(
            "schema = 1\n[execution]\nrepository_state = \"ignore\"\n[tasks.task]\nrun = [\"git\", \"--version\"]\n",
        );
        let heartbeat = fixture.cache().join("timeout-heartbeat");
        let manifest = manifest("orphan-parent", "1500ms", &heartbeat);
        assert!(fixture.write_repository_file("zcheck.toml", &manifest));
    when:
        let output = fixture
            .command(binary())
            .args(["run", "--format", "json"])
            .output();
    then:
        output.as_ref().ok().and_then(|value| value.status.code()) == Some(1);
        let receipt = output.as_ref().ok().and_then(parse);
        let result = receipt.as_ref().and_then(|value| task(value, "task"));
        result.and_then(|value| value["termination"]["reason"].as_str()) == Some("timeout");
        result.and_then(|value| value["termination"]["forced"].as_bool()) == Some(true);
        wait_until(Duration::from_secs(1), || heartbeat.is_file());
        let before = fs::read_to_string(&heartbeat).ok();
    when:
        thread::sleep(Duration::from_millis(150));
    then:
        before == fs::read_to_string(&heartbeat).ok();
}

#[cfg(unix)]
sprock::spec! {
    "ctrl c cancels the tree and every unscheduled task with exit 130";
    given:
        let helper = fixture_binary();
        let fixture = RepositoryFixture::new(
            "schema = 1\n[execution]\nrepository_state = \"ignore\"\n[tasks.task]\nrun = [\"git\", \"--version\"]\n",
        );
        let first_heartbeat = fixture.cache().join("interrupt-heartbeat-one");
        let second_heartbeat = fixture.cache().join("interrupt-heartbeat-two");
        let later = fixture.cache().join("later-marker");
        assert!(fixture.write_repository_file(
            "zcheck.toml",
            &interrupt_manifest(&helper, &first_heartbeat, &second_heartbeat, &later)
        ));
        let mut command = fixture.command(binary());
        command
            .args(["run", "--format", "json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
    when:
        let child = command.spawn();
    then:
        child.is_ok();
        wait_until(Duration::from_secs(5), || {
            first_heartbeat.is_file() && second_heartbeat.is_file()
        });
    when:
        let output = child.and_then(|child| {
            assert!(child.signal(Signal::SIGINT).is_ok());
            child.wait_with_output()
        });
    then:
        output.as_ref().ok().and_then(|value| value.status.code()) == Some(130);
        let receipt = output.as_ref().ok().and_then(parse);
        receipt
            .as_ref()
            .and_then(|value| value["receipt"].as_str())
            .is_some_and(|path| Path::new(path).is_file());
        ["running-one", "running-two", "later", "check"]
            .into_iter()
            .all(|name| {
                receipt
                    .as_ref()
                    .and_then(|value| task(value, name))
                    .and_then(|value| value["status"].as_str())
                    == Some("cancelled")
            });
        ["running-one", "running-two"].into_iter().all(|name| {
            receipt
                .as_ref()
                .and_then(|value| task(value, name))
                .and_then(|value| value["termination"]["reason"].as_str())
                == Some("interrupted")
        });
        !later.exists();
        let before = [
            fs::read_to_string(&first_heartbeat).ok(),
            fs::read_to_string(&second_heartbeat).ok(),
        ];
    when:
        thread::sleep(Duration::from_millis(150));
    then:
        before
            == [
                fs::read_to_string(&first_heartbeat).ok(),
                fs::read_to_string(&second_heartbeat).ok(),
            ];
}

#[cfg(unix)]
fn interrupt_manifest(
    helper: &Path,
    first_heartbeat: &Path,
    second_heartbeat: &Path,
    later: &Path,
) -> String {
    let helper = quoted(helper);
    let first_heartbeat = quoted(first_heartbeat);
    let second_heartbeat = quoted(second_heartbeat);
    let later = quoted(later);
    let test_name = fixture::TEST_NAME;
    format!(
        r#"schema = 1
default = "check"
[execution]
jobs = 2
repository_state = "ignore"
[tasks.running-one]
run = [{helper}, "--exact", {test_name:?}, "--nocapture"]
timeout = "20s"
env = {{ {ROLE} = "tree-parent", {HEARTBEAT} = {first_heartbeat} }}
[tasks.running-two]
run = [{helper}, "--exact", {test_name:?}, "--nocapture"]
timeout = "20s"
env = {{ {ROLE} = "tree-parent", {HEARTBEAT} = {second_heartbeat} }}
[tasks.later]
run = [{helper}, "--exact", {test_name:?}, "--nocapture"]
env = {{ {ROLE} = "later", {LATER_MARKER} = {later} }}
[tasks.check]
needs = ["running-one", "running-two", "later"]
"#
    )
}
