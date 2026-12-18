//! Exact-release setup action selection, verification, and extraction contracts.

use std::{fs, path::PathBuf, process::Command};

use serde_json::{Map, Value};

fn action_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/actions/setup-zcheck")
}

fn observe(scenario: &str, arguments: &[&str]) -> Value {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let observed = Command::new(python)
        .arg("-B")
        .arg(action_directory().join("installation_fixture.py"))
        .arg(scenario)
        .args(arguments)
        .output()
        .map_err(|error| error.to_string())
        .and_then(|output| {
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
            serde_json::from_slice(&output.stdout)
                .map_err(|error| format!("{error}: {}", String::from_utf8_lossy(&output.stdout)))
        });
    assert!(observed.is_ok(), "{scenario} fixture failed: {observed:?}");
    observed.unwrap_or_default()
}

sprock::spec! {
    "runner python commands are explicit";
    given:
        let contracts = [
            "using: composite",
            "if: runner.os != 'Windows'",
            "if: runner.os == 'Windows'",
            "run: python3 \"${{ github.action_path }}/install.py\"",
            "run: python \"${{ github.action_path }}/install.py\"",
        ];
    when:
        let source = fs::read_to_string(action_directory().join("action.yml")).unwrap_or_default();
    then:
        let unexpected = contracts.into_iter()
            .filter(|contract| source.matches(contract).count() != 1)
            .collect::<Vec<_>>();
        unexpected == Vec::<&str>::new();
        source.matches("ZCHECK_SETUP_VERSION: ${{ inputs.version }}").count() == 2;
        source.matches("ZCHECK_SETUP_SHA256: ${{ inputs.sha256 }}").count() == 2;
        source.matches("required: true").count() == 2;
        !source.contains("default:");
}

sprock::spec! {
    "supported runner matrix is explicit";
    when:
        let selected = observe("release", &["0.0.1", os, arch]);
    then:
        selected["target"] == target;
        selected["extension"] == extension;
        selected["binary"] == binary;
        selected["url"].as_str().is_some_and(|url| url.contains("/v0.0.1/"));
        selected["archive"].as_str().is_some_and(|archive| archive.starts_with("zcheck-0.0.1-"));
    where:
        os | arch || target | extension | binary;
        linux_x64: "Linux" | "X64" || "x86_64-unknown-linux-gnu" | "tar.gz" | "zcheck";
        linux_arm64: "Linux" | "ARM64" || "aarch64-unknown-linux-gnu" | "tar.gz" | "zcheck";
        macos_x64: "macOS" | "X64" || "x86_64-apple-darwin" | "tar.gz" | "zcheck";
        macos_arm64: "macOS" | "ARM64" || "aarch64-apple-darwin" | "tar.gz" | "zcheck";
        windows_x64: "Windows" | "X64" || "x86_64-pc-windows-msvc" | "zip" | "zcheck.exe";
}

sprock::spec! {
    "unsupported or ambiguous inputs fail closed";
    given:
        let args = arguments.iter().map(String::as_str).collect::<Vec<_>>();
    when:
        let error = observe(scenario, &args);
    then:
        error.is_string();
    where:
        scenario | arguments: Vec<String>;
        missing_version: "release_error" | vec![String::new(), "Linux".into(), "X64".into()];
        prefixed_version: "release_error" | vec!["v0.0.1".into(), "Linux".into(), "X64".into()];
        latest_version: "release_error" | vec!["latest".into(), "Linux".into(), "X64".into()];
        metadata_version: "release_error" | vec!["0.0.1+local".into(), "Linux".into(), "X64".into()];
        traversal_version: "release_error" | vec!["../0.0.1".into(), "Linux".into(), "X64".into()];
        unsupported_linux_arch: "release_error" | vec!["0.0.1".into(), "Linux".into(), "RISCV64".into()];
        unsupported_windows_arch: "release_error" | vec!["0.0.1".into(), "Windows".into(), "ARM64".into()];
        unsupported_os: "release_error" | vec!["0.0.1".into(), "FreeBSD".into(), "X64".into()];
        missing_digest: "digest_error" | vec![String::new()];
        short_digest: "digest_error" | vec!["0".repeat(63)];
        non_hex_digest: "digest_error" | vec!["g".repeat(64)];
        long_digest: "digest_error" | vec!["0".repeat(65)];
}

sprock::spec! {
    "tar and zip extract only the exact binary";
    when:
        let extracted = observe("extract_binary", &[os]);
    then:
        extracted["extension"] == extension;
        extracted["binary"] == binary;
        extracted["payload"] == format!("binary-{os}");
    where:
        os || extension | binary;
        tar: "Linux" || "tar.gz" | "zcheck";
        zip: "Windows" || "zip" | "zcheck.exe";
}

sprock::spec! {
    "checksum mismatch and duplicate binary fail closed";
    when:
        let errors = observe("invalid_archives", &[]);
    then:
        errors["mismatch"].as_str().is_some_and(|error| error.contains("checksum mismatch"));
        errors["duplicate"].as_str().is_some_and(|error| error.contains("one regular"));
}

sprock::spec! {
    "expanded binary size is bounded";
    when:
        let error = observe("expanded_binary_error", &[]);
    then:
        error.as_str().is_some_and(|error| error.contains("binary exceeds"));
}

sprock::spec! {
    "installed identity must match exactly";
    given:
        let expected = serde_json::from_str::<Value>(
            r#"[{"args": [[{"path": "zcheck"}, "--version"]],
                 "kwargs": {"capture_output": true, "check": false, "text": true, "timeout": 10}}]"#,
        );
    when:
        let observed = observe("verify_identity", &[]);
    then:
        expected.as_ref().ok() == Some(&observed["calls"]);
        observed["mismatch"].as_str().is_some_and(|error| error.contains("identity mismatch"));
}

sprock::spec! {
    "action main installs verifies and exports only the binary directory";
    when:
        let observed = observe("main_installation", &[]);
    then:
        observed["status"] == 0;
        observed["release_url"].is_string();
        observed["downloaded_urls"].as_array().map(Vec::as_slice)
            == Some(std::slice::from_ref(&observed["release_url"]));
        let calls = &observed["verify_calls"];
        calls.as_array().map(Vec::len) == Some(1);
        let call = &calls[0];
        call.as_object().map(Map::len) == Some(2);
        let arguments = &call["args"];
        arguments.as_array().map(Vec::len) == Some(2);
        arguments[0].as_object().map(Map::len) == Some(1);
        observed["binary"].is_string();
        arguments[0]["path"] == observed["binary"];
        arguments[1] == "0.0.1";
        call["kwargs"].as_object().map(Map::len) == Some(0);
        observed["directory"].is_string();
        let directory = observed["directory"].as_str().unwrap_or_default();
        observed["github_path"] == format!("{directory}\n");
}
