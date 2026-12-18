//! Cross-repository design-fixture validation.

use std::fs;
use std::path::{Path, PathBuf};

use zcheck_core::{Manifest, Platform, TaskName};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/manifests")
        .join(name)
        .join("zcheck.toml")
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

sprock::spec! {
    "all design repositories have valid complete check plans";
    given:
        let path = fixture(repository);
        let source = fs::read_to_string(&path);
        assert!(source.is_ok(), "cannot read {}", path.display());
        let manifest = source
            .as_deref()
            .map_err(ToString::to_string)
            .and_then(|text| Manifest::parse(text).map_err(|error| error.to_string()));
        let check = "check".parse::<TaskName>();
    when:
        let plan = manifest.as_ref().map_err(Clone::clone).and_then(|value| {
            value
                .plan(&[check.map_err(|error| error.to_string())?], platform)
                .map_err(|error| error.to_string())
        });
    then:
        manifest.is_ok();
        plan.is_ok();
    where:
        repository | platform;
        kafkars_linux: "kafkars" | Platform::Linux;
        kafkars_macos: "kafkars" | Platform::Macos;
        kafkars_windows: "kafkars" | Platform::Windows;
        zrail_linux: "zrail" | Platform::Linux;
        zrail_macos: "zrail" | Platform::Macos;
        zrail_windows: "zrail" | Platform::Windows;
        zhold_linux: "zhold" | Platform::Linux;
        zhold_macos: "zhold" | Platform::Macos;
        zhold_windows: "zhold" | Platform::Windows;
        rafter_linux: "rafter" | Platform::Linux;
        rafter_macos: "rafter" | Platform::Macos;
        rafter_windows: "rafter" | Platform::Windows;
        zolt_linux: "zolt" | Platform::Linux;
        zolt_macos: "zolt" | Platform::Macos;
        zolt_windows: "zolt" | Platform::Windows;
}

sprock::spec! {
    "fixtures use argument vectors instead of shell strings";
    given:
        let path = fixture(repository);
        let source = fs::read_to_string(&path);
    when:
        let manifest = source
            .as_deref()
            .map_err(ToString::to_string)
            .and_then(|text| Manifest::parse(text).map_err(|error| error.to_string()));
    then:
        manifest.is_ok();
        let empty_commands = manifest.as_ref().map(|manifest| {
            manifest.tasks().iter()
                .filter_map(|(name, task)| task.run().is_some_and(<[String]>::is_empty).then_some(name))
                .collect::<Vec<_>>()
        });
        empty_commands == Ok(vec![]);
    where:
        repository;
        kafkars: "kafkars";
        zrail: "zrail";
        zhold: "zhold";
        rafter: "rafter";
        zolt: "zolt";
}

sprock::spec! {
    "kafkars complete check includes package qualification";
    given:
        let source = fs::read_to_string(fixture("kafkars"));
        let manifest = source
            .as_deref()
            .map_err(ToString::to_string)
            .and_then(|text| Manifest::parse(text).map_err(|error| error.to_string()));
        let check = "check".parse::<TaskName>();
    when:
        let plan = manifest.as_ref().map_err(Clone::clone).and_then(|value| {
            value
                .plan(
                    &[check.map_err(|error| error.to_string())?],
                    Platform::Linux,
                )
                .map_err(|error| error.to_string())
        });
    then:
        plan.as_ref().is_ok_and(|plan| {
            plan.tasks()
                .iter()
                .any(|task| task.name().as_str() == "package")
        });
}

sprock::spec! {
    "package gate tests self contained publishable sources";
    given:
        let root = workspace();
    when:
        let manifest = fs::read_to_string(root.join("crates/zcheck-cli/Cargo.toml"));
        let gate = fs::read_to_string(root.join("scripts/package-check"));
    then:
        manifest.as_ref().is_ok_and(|source| source.contains("exclude = [\"tests/**\"]"));
        gate.as_ref().is_ok_and(|source| {
            source.contains("contains workspace-only integration tests")
                && source.matches("cargo test --manifest-path").count() == 2
                && source.contains("contracts/schema-1/manifest.toml")
                && source.contains("contracts/schema-1/plan-linux.json")
                && source.contains("contracts/schema-1/receipt.json")
        });
}
