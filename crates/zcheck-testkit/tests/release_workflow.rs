//! Release workflow structure is explicit, complete, and protected.

use std::{fs, path::PathBuf};

sprock::spec! {
    "release requires protected tagged source before repository execution";
    given:
        let workflow = release_workflow();
        let ancestry = workflow.find("git merge-base --is-ancestor");
        let local_action = workflow.find("uses: ./.github/actions/setup-rust");
    expect:
        workflow.contains("tags: [\"v*\"]");
        !workflow.contains("pull_request:");
        !workflow.contains("workflow_dispatch:");
        workflow.matches("environment: release").count() == 2;
        ancestry.zip(local_action).is_some_and(|(left, right)| left < right);
        workflow.contains("test \"$version\" = \"$manifest_version\"");
        workflow.contains("Run complete qualification gate offline");
        workflow.contains("cargo run --locked --offline -p zcheck -- run check");
        workflow.contains("Upload tag qualification evidence");
        !workflow.contains("--accept-grants");
        !workflow.contains("--allow-grants");
}

sprock::spec! {
    "release covers the exact native target and archive set";
    given:
        let workflow = release_workflow();
        let targets = [
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
            "aarch64-unknown-linux-musl",
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc",
        ];
    expect:
        let missing = targets.into_iter().filter(|target| !workflow.contains(target)).collect::<Vec<_>>();
        missing == Vec::<&str>::new();
        workflow.contains("runner: macos-15-intel");
        workflow.contains("runner: macos-15");
        workflow.contains("runner: windows-2025");
        workflow.contains("runner: ubuntu-24.04-arm");
        workflow.contains("binary=\"$binary.exe\"");
        workflow.contains(".tar.gz");
        workflow.contains(".zip");
        workflow.contains("test \"$(\"$binary\" --version)\"");
        workflow.contains("package-release.py");
}

sprock::spec! {
    "publishing waits for all builds and clean linux runtime checks";
    given:
        let workflow = release_workflow();
        let publish = section(&workflow, "  publish:", "__end_of_workflow__");
    expect:
        workflow.contains("needs: [qualify, build]");
        publish.contains("needs: [qualify, build, linux-runtime]");
        workflow.contains("ubuntu:24.04");
        workflow.contains("alpine:3.22");
        workflow.contains("Run a qualification graph without a Rust toolchain");
        workflow.contains("docker run --rm");
        publish.contains("sha256sum --check SHA256SUMS");
        publish.contains("actions/attest@");
        publish.contains("release-notes.py");
        publish.contains("gh release create \"$GITHUB_REF_NAME\"");
        publish.contains("--verify-tag --draft");
        publish.contains("gh release edit \"$GITHUB_REF_NAME\" --draft=false");
        workflow.matches("contents: write").count() == 1;
}

sprock::spec! {
    "every external release action uses an immutable full sha";
    given:
        let workflow = release_workflow();
    when:
        let unpinned = workflow.lines().filter(|line| {
            line.trim().strip_prefix("uses: ").is_some_and(|reference| {
                reference.split_whitespace().next().is_none_or(|reference| {
                    !reference.starts_with("./") && reference.split_once('@').is_none_or(|(_, revision)| {
                        revision.len() != 40 || !revision.bytes().all(|byte| byte.is_ascii_hexdigit())
                    })
                })
            })
        }).collect::<Vec<_>>();
    then:
        unpinned == Vec::<&str>::new();
}

sprock::spec! {
    "readme prefers verified prebuilt binaries to the cargo fallback";
    given:
        let readme = fs::read_to_string(repository_root().join("README.md")).unwrap_or_default();
        let binary = readme.find("Download a verified binary");
        let fallback = readme.find("### Cargo fallback");
    expect:
        binary.zip(fallback).is_some_and(|(left, right)| left < right);
        readme.contains("releases/download/v${ZCHECK_VERSION}");
        readme.contains("sha256sum --check");
        readme.contains("gh attestation verify");
}

fn release_workflow() -> String {
    fs::read_to_string(repository_root().join(".github/workflows/release.yml")).unwrap_or_default()
}

fn section<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let start = source.find(start).unwrap_or(source.len());
    let tail = &source[start..];
    let end = tail.find(end).unwrap_or(tail.len());
    &tail[..end]
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .map_or_else(PathBuf::new, std::path::Path::to_path_buf)
}
