//! The Debian package: its templates and its scripts (spec 023, tasks T003 and T015).
//!
//! These checks read the files as text (and ask `bash` and `sh` for a syntax check where they exist), so they run on
//! every operating system and need no Debian. The end-to-end proof (build, package, lint, install, start, remove) is
//! `scripts/check-package.sh`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    let path = root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The value of the first `Field:` line of a control-style file.
fn field(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key == name).then(|| value.trim().to_owned())
    })
}

#[test]
fn the_control_template_has_the_fields_the_contract_names() {
    let text = read("packaging/debian/control.in");
    assert_eq!(field(&text, "Package").as_deref(), Some("logic-analyzer"));
    assert_eq!(field(&text, "Architecture").as_deref(), Some("amd64"));
    assert_eq!(field(&text, "Section").as_deref(), Some("electronics"));
    assert_eq!(field(&text, "Priority").as_deref(), Some("optional"));
    assert_eq!(field(&text, "Version").as_deref(), Some("@VERSION@"));
    assert_eq!(field(&text, "Depends").as_deref(), Some("@DEPENDS@"));
    assert_eq!(
        field(&text, "Installed-Size").as_deref(),
        Some("@INSTALLED_SIZE@")
    );
    assert!(field(&text, "Homepage").is_some_and(|h| h.starts_with("https://")));
    assert!(field(&text, "Recommends").is_some_and(|r| r.contains("xdg-desktop-portal")));
    let maintainer = field(&text, "Maintainer").expect("a Maintainer line");
    assert!(
        maintainer.contains("noreply"),
        "the maintainer is a role address, not a personal one: {maintainer}"
    );
    assert!(
        field(&text, "Description").is_some_and(|d| !d.is_empty()),
        "a one-line description"
    );
    assert!(text.ends_with('\n'), "a final newline");
}

#[test]
fn the_copyright_file_is_machine_readable_and_names_what_the_program_includes() {
    let text = read("packaging/debian/copyright");
    assert!(
        text.starts_with(
            "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
        ),
        "DEP-5 header"
    );
    for licence in ["GPL-3", "GPL-2+", "OFL-1.1", "MIT"] {
        assert!(text.contains(licence), "the licence {licence} is named");
    }
    assert!(
        text.contains("/usr/share/common-licenses/GPL-3"),
        "the full GPL text is referenced"
    );
    assert!(
        text.contains("third-party-notices"),
        "the notices file is referenced"
    );
}

#[test]
fn every_lintian_override_has_a_reason() {
    let text = read("packaging/debian/lintian-overrides");
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        assert!(i > 0, "an override cannot be the first line");
        let mut before = i;
        while before > 0 && lines[before - 1].trim().is_empty() {
            before -= 1;
        }
        assert!(
            before > 0 && lines[before - 1].starts_with('#'),
            "the override `{line}` must be preceded by a comment that says why"
        );
    }
}

fn assert_script(relative: &str, shebang: &str, strict: &str) {
    let text = read(relative);
    assert!(
        text.starts_with(shebang),
        "{relative} starts with {shebang}"
    );
    assert!(text.contains(strict), "{relative} contains `{strict}`");
    assert!(!text.contains('\r'), "{relative} has LF line endings only");
    assert!(text.ends_with('\n'), "{relative} ends with a newline");
}

#[test]
fn the_package_scripts_are_strict_bash_with_unix_line_endings() {
    assert_script(
        "scripts/build-deb.sh",
        "#!/usr/bin/env bash\n",
        "set -euo pipefail",
    );
    assert_script(
        "scripts/check-package.sh",
        "#!/usr/bin/env bash\n",
        "set -euo pipefail",
    );
}

#[test]
fn the_files_the_package_is_made_from_exist() {
    for file in [
        "packaging/linux/logic-analyzer.desktop",
        "packaging/linux/60-logic-analyzer-weact.rules",
        "packaging/linux/60-logic-analyzer-logic16.rules",
        "crates/app/assets/icon/app.svg",
        "LICENSE",
        "README.md",
        "docs/third-party-notices.md",
        "crates/driver-weact/firmware/SOURCE.md",
        "crates/driver-logic16/firmware/SOURCE.md",
        "deny.toml",
    ] {
        assert!(root().join(file).is_file(), "{file} must exist");
    }
    for size in [16, 32, 48, 64, 128, 256] {
        let icon = format!("crates/app/assets/icon/app-{size}.png");
        assert!(root().join(&icon).is_file(), "{icon} must exist");
    }
}

#[test]
fn the_desktop_entry_matches_the_name_the_package_installs() {
    let text = read("packaging/linux/logic-analyzer.desktop");
    assert_eq!(field_eq(&text, "Type").as_deref(), Some("Application"));
    assert_eq!(
        field_eq(&text, "Exec").as_deref(),
        Some("logic-analyzer %F"),
        "several files at once, each in a tab of its own (spec 025)"
    );
    assert_eq!(
        field_eq(&text, "MimeType").as_deref(),
        Some("application/x-logic-analyzer-session;")
    );
    assert_eq!(field_eq(&text, "Icon").as_deref(), Some("logic-analyzer"));
    assert!(field_eq(&text, "Categories").is_some_and(|c| c.ends_with(';')));
}

/// The value of the first `Key=value` line.
fn field_eq(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key == name).then(|| value.trim().to_owned())
    })
}

/// Runs `shell -n file` where `shell` exists (not on Windows); a missing shell skips the check quietly.
fn syntax_check(shell: &str, relative: &str) {
    // On Windows `bash` may be the launcher of WSL, which fails without a distribution; the Debian job checks it.
    if cfg!(windows) {
        return;
    }
    let result = Command::new(shell)
        .arg("-n")
        .arg(relative)
        .current_dir(root())
        .output();
    match result {
        Ok(output) => assert!(
            output.status.success(),
            "{shell} -n {relative}: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
        Err(_) => eprintln!("{shell} is not available: the syntax of {relative} was not checked"),
    }
}

#[test]
fn the_scripts_have_valid_shell_syntax_where_a_shell_exists() {
    syntax_check("bash", "scripts/build-deb.sh");
    syntax_check("bash", "scripts/check-package.sh");
}

#[test]
fn the_maintainer_scripts_reload_udev_safely_and_touch_no_user_file() {
    for script in ["packaging/debian/postinst", "packaging/debian/postrm"] {
        let text = read(script);
        assert!(text.starts_with("#!/bin/sh\n"), "{script} is POSIX sh");
        assert!(text.contains("\nset -e\n"), "{script} has set -e");
        assert!(!text.contains('\r'), "{script} has LF line endings only");
        assert!(
            text.contains("udevadm control --reload-rules"),
            "{script} reloads the rules"
        );
        assert!(
            text.contains("command -v udevadm") && text.contains("/run/udev"),
            "{script} guards the reload"
        );
        for line in text.lines().filter(|l| l.contains("udevadm")) {
            let continues = line.trim_end().ends_with('\\');
            assert!(
                continues || line.contains("|| true") || line.contains("command -v"),
                "{script}: `{line}` must not fail the installation"
            );
        }
        for forbidden in ["/home", "/root", "~"] {
            assert!(
                !text.contains(forbidden),
                "{script} must not touch {forbidden}"
            );
        }
        assert!(
            text.trim_end().ends_with("exit 0"),
            "{script} ends with exit 0"
        );
    }
    let postinst = read("packaging/debian/postinst");
    assert!(postinst.contains("idVendor=1d50") && postinst.contains("idProduct=608c"));
    syntax_check("sh", "packaging/debian/postinst");
    syntax_check("sh", "packaging/debian/postrm");
}
// ---- Feature 025: the session file type (contracts/file-association.md) ----

const SESSION_ICON: &str = "application-x-logic-analyzer-session";

#[test]
fn the_mime_type_names_the_session_icon() {
    let text = read("packaging/linux/logic-analyzer-session.xml");
    assert!(
        text.contains(r#"<mime-type type="application/x-logic-analyzer-session">"#),
        "{text}"
    );
    assert!(text.contains(r#"<glob pattern="*.lasession"/>"#), "{text}");
    assert!(
        text.contains(&format!(r#"<icon name="{SESSION_ICON}"/>"#)),
        "{text}"
    );
}

#[test]
fn the_package_installs_the_mime_type_and_its_icons() {
    let script = read("scripts/build-deb.sh");
    assert!(
        script
            .lines()
            .any(|l| l.trim_start().starts_with("put 0644")
                && l.contains("packaging/linux/logic-analyzer-session.xml")
                && l.contains("usr/share/mime/packages/logic-analyzer.xml")),
        "the MIME XML is installed"
    );
    assert!(
        script
            .lines()
            .any(|l| l.trim_start().starts_with("put 0644")
                && l.contains(r#""crates/app/assets/icon/session-$size.png""#)
                && l.contains(&format!(
                    r#""usr/share/icons/hicolor/${{size}}x${{size}}/mimetypes/{SESSION_ICON}.png""#
                ))),
        "the PNG mimetype icons are installed"
    );
    assert!(
        script
            .lines()
            .any(|l| l.trim_start().starts_with("put 0644")
                && l.contains("crates/app/assets/icon/session.svg")
                && l.contains(&format!(
                    "usr/share/icons/hicolor/scalable/mimetypes/{SESSION_ICON}.svg"
                ))),
        "the scalable mimetype icon is installed"
    );
    for size in [16, 32, 48, 64, 128, 256] {
        let icon = format!("crates/app/assets/icon/session-{size}.png");
        assert!(root().join(&icon).is_file(), "{icon} must exist");
    }
    assert!(root().join("crates/app/assets/icon/session.svg").is_file());
}
