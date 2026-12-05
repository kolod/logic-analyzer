//! The release workflow (spec 024): its triggers, permissions, pinned actions, files and refusals.
//!
//! The workflow only runs on GitHub, so these checks read it as text and guard the shape that the contract
//! (`specs/024-release-publishing/contracts/release-workflow.md`) promises. The end-to-end proof is a trial run.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    let path = root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn workflow() -> String {
    read(".github/workflows/release.yml")
}

/// The text of one job: from `  <name>:` at two spaces of indentation to the next job.
fn job(text: &str, name: &str) -> String {
    let jobs = &text[text.find("\njobs:\n").expect("a jobs: section")..];
    let header = format!("\n  {name}:\n");
    let start = jobs
        .find(&header)
        .unwrap_or_else(|| panic!("no job {name}"));
    let rest = &jobs[start + header.len()..];
    let end = rest
        .lines()
        .scan(0usize, |offset, line| {
            let here = *offset;
            *offset += line.len() + 1;
            Some((here, line))
        })
        .find(|(_, line)| {
            line.len() > 2
                && line.starts_with("  ")
                && !line.starts_with("   ")
                && !line.trim_start().starts_with('#')
        })
        .map_or(rest.len(), |(offset, _)| offset);
    rest[..end].to_owned()
}

#[test]
fn the_triggers_are_a_version_tag_and_a_hand_start_with_two_inputs() {
    let text = workflow();
    assert!(text.contains("\non:\n"), "an on: section");
    assert!(
        text.contains("tags:") && text.contains("\"v*\""),
        "a v* tag trigger"
    );
    assert!(text.contains("workflow_dispatch:"), "a hand start");
    for input in ["publish:", "replace:"] {
        assert!(text.contains(input), "the input {input}");
    }
}

#[test]
fn the_workflow_reads_only_and_publish_alone_writes() {
    let text = workflow();
    let top = &text[..text.find("\njobs:\n").unwrap()];
    assert!(
        top.contains("permissions:\n  contents: read"),
        "read-only by default"
    );
    for name in ["verify", "windows", "debian", "checks"] {
        assert!(
            !job(&text, name).contains("contents: write"),
            "{name} must not write"
        );
    }
    let publish = job(&text, "publish");
    assert!(
        publish.contains("contents: write"),
        "publish writes releases"
    );
    assert_eq!(
        text.matches("contents: write").count(),
        1,
        "only one job writes"
    );
}

#[test]
fn every_third_party_action_is_pinned_by_a_full_commit() {
    for file in [".github/workflows/release.yml", ".github/workflows/ci.yml"] {
        for line in read(file).lines() {
            let Some((_, target)) = line.split_once("uses:") else {
                continue;
            };
            let target = target.trim();
            if target.starts_with("./") {
                continue;
            }
            let reference = target
                .split_whitespace()
                .next()
                .unwrap()
                .rsplit_once('@')
                .unwrap_or_else(|| panic!("{file}: `{target}` has no @"))
                .1;
            assert!(
                reference.len() == 40 && reference.chars().all(|c| c.is_ascii_hexdigit()),
                "{file}: `{target}` is not pinned by a full commit"
            );
        }
    }
}

#[test]
fn the_ci_gate_can_be_called_by_the_release() {
    let ci = read(".github/workflows/ci.yml");
    let on = &ci[ci.find("\non:\n").unwrap()..ci.find("\npermissions:").unwrap()];
    assert!(on.contains("workflow_call:"), "ci.yml can be called");
    let checks = job(&workflow(), "checks");
    assert!(checks.contains("uses: ./.github/workflows/ci.yml"));
}

#[test]
fn the_crate_version_is_a_literal_in_the_tag_form() {
    let text = read("crates/app/Cargo.toml");
    let package = &text[text.find("[package]").unwrap()..];
    let line = package
        .lines()
        .find(|l| l.starts_with("version"))
        .expect("a version line");
    let version = line
        .split_once('"')
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(v, _)| v)
        .expect("a literal version, not version.workspace");
    let (core, suffix) = version.split_once('-').unwrap_or((version, ""));
    let parts: Vec<&str> = core.split('.').collect();
    assert_eq!(parts.len(), 3, "X.Y.Z: {version}");
    assert!(
        parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    );
    assert!(
        suffix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.')
    );
}

#[test]
fn no_script_interpolates_the_ref_or_the_inputs() {
    // Values reach the scripts through env:, so a tag name cannot become shell code.
    let text = workflow();
    let mut in_run = false;
    let mut run_indent = 0;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        if in_run && !line.trim().is_empty() && indent <= run_indent {
            in_run = false;
        }
        if let Some(rest) = line.trim_start().strip_prefix("run:") {
            in_run = true;
            run_indent = indent;
            assert!(!rest.contains("${{"), "an expression in a run line: {line}");
            continue;
        }
        if in_run {
            assert!(
                !line.contains("${{"),
                "an expression inside a run block: {line}"
            );
        }
    }
}

#[test]
fn the_jobs_of_the_contract_exist_with_time_limits() {
    let text = workflow();
    for name in ["verify", "checks", "windows", "debian", "publish"] {
        let body = job(&text, name);
        if name != "checks" {
            assert!(body.contains("timeout-minutes:"), "{name} has a time limit");
        }
    }
    assert!(job(&text, "windows").contains("windows-latest"));
    assert!(job(&text, "debian").contains("scripts/check-package.sh --release"));
    assert!(job(&text, "windows").contains("scripts/check-installer.ps1 -Release"));
}

#[test]
fn the_trial_results_are_the_four_files_kept_fourteen_days() {
    let text = workflow();
    for name in ["windows-installer", "debian-package"] {
        assert!(text.contains(&format!("name: {name}\n")), "artifact {name}");
    }
    assert!(text.matches("retention-days: 14").count() >= 2);
    for pattern in [
        "logic-analyzer-setup-",
        ".exe.sha256",
        "logic-analyzer_",
        "_amd64.deb.sha256",
    ] {
        assert!(text.contains(pattern), "{pattern}");
    }
}

#[test]
fn publish_needs_every_check_and_verifies_the_checksums_first() {
    let publish = job(&workflow(), "publish");
    for need in ["verify", "checks", "windows", "debian"] {
        assert!(publish.contains(need), "publish needs {need}");
    }
    assert!(publish.contains("needs.verify.outputs.mode == 'release'"));
    let check = publish.find("sha256sum -c").expect("checksums verified");
    let create = publish.find("gh release create").expect("release created");
    assert!(check < create, "checksums before the release");
}

#[test]
fn a_broken_release_is_refused_and_a_half_made_one_removed() {
    let text = workflow();
    let verify = job(&text, "verify");
    assert!(
        verify.contains("merge-base --is-ancestor"),
        "the main check"
    );
    assert!(
        verify.contains("[0-9]+\\.[0-9]+\\.[0-9]+"),
        "the tag form check"
    );
    let publish = job(&text, "publish");
    assert!(
        publish.contains("gh release view"),
        "the existing release check"
    );
    assert!(publish.contains("gh release delete"), "the cleanup");
    assert!(publish.contains("--clobber"), "replace only on request");
}

#[test]
fn a_suffixed_version_is_a_pre_release_and_never_latest() {
    let publish = job(&workflow(), "publish");
    assert!(publish.contains("--prerelease"));
    assert!(publish.contains("--latest=false"));
}
