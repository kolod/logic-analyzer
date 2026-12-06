//! The Inno Setup script of the Windows installer (spec 022, research R9).
//!
//! These checks read the script as text, so they run on every operating system and need no Inno Setup. The
//! end-to-end proof (build, pack, install, start, uninstall) is `scripts/check-installer.ps1`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::path::{Path, PathBuf};

use la_i18n::Language;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn script() -> String {
    let path = root().join("installer/logic-analyzer.iss");
    // The script is UTF-8 with a byte order mark: the translated messages need it, and Inno Setup needs the mark
    // to read them as UTF-8.
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.strip_prefix('\u{feff}')
        .expect("the script starts with a UTF-8 byte order mark")
        .to_owned()
}

/// The lines of the script that are code: no comments, no blank lines, trimmed.
fn code_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(';') && !line.starts_with("//"))
        .map(str::to_owned)
        .collect()
}

/// The value of `key=value` in the script (the first one), without surrounding spaces.
fn setting(text: &str, key: &str) -> Option<String> {
    code_lines(text).iter().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == key).then(|| value.trim().to_owned())
    })
}

fn is_guid(value: &str) -> bool {
    let inner = value.trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = inner.split('-').collect();
    let lengths = [8, 4, 4, 4, 12];
    parts.len() == 5
        && parts
            .iter()
            .zip(lengths)
            .all(|(part, len)| part.len() == len && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The GUIDs written in the script, in order. Inno Setup writes a literal `{` as `{{`, so an id looks like
/// `{{0F6D2C1A-...}`: the 36 characters after the doubled brace are the GUID.
fn guids(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in code_lines(text) {
        let mut rest = line.as_str();
        while let Some(start) = rest.find("{{") {
            let after = &rest[start + 2..];
            let candidate: String = after.chars().take(36).collect();
            if is_guid(&candidate) {
                found.push(candidate);
            }
            rest = after;
        }
    }
    found
}

#[test]
fn the_script_stops_without_a_version_and_without_the_executable() {
    let text = script();
    let lines = code_lines(&text);
    for define in ["AppVersion", "SourceExe"] {
        let guard = lines
            .iter()
            .position(|l| l.starts_with("#ifndef") && l.contains(define))
            .unwrap_or_else(|| panic!("no `#ifndef {define}` guard"));
        assert!(
            lines[guard + 1].starts_with("#error"),
            "the guard of {define} must be followed by #error"
        );
    }
}

#[test]
fn the_script_has_no_version_number_of_its_own() {
    // The version comes only from /DAppVersion= (FR-005). A literal x.y.z in a code line would be a second copy.
    let text = script();
    for line in code_lines(&text) {
        let digits: Vec<char> = line.chars().collect();
        for window in digits.windows(5) {
            let looks_like_version = window[0].is_ascii_digit()
                && window[1] == '.'
                && window[2].is_ascii_digit()
                && window[3] == '.'
                && window[4].is_ascii_digit();
            assert!(!looks_like_version, "a literal version in: {line}");
        }
    }
    assert_eq!(
        setting(&text, "AppVersion").as_deref(),
        Some("{#AppVersion}"),
        "AppVersion must come from the define"
    );
}

#[test]
fn the_product_and_the_test_product_have_different_identities() {
    let text = script();
    let found = guids(&text);
    assert!(
        found.len() >= 2,
        "two AppId GUIDs are needed (the product and the test product), found {found:?}"
    );
    let mut unique = found.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        found.len(),
        "the AppId GUIDs must differ: {found:?}"
    );
    assert!(
        text.contains("#ifdef TestBuild"),
        "the test product is chosen with /DTestBuild"
    );
    let names: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("OutputBaseFilename") || l.starts_with("#define OutputName"))
        .collect();
    assert!(
        names.len() >= 2
            && names.iter().any(|l| l.contains("check"))
            && names.iter().any(|l| l.contains("setup")),
        "the installer file of the test product must be named differently: {names:?}"
    );
}

#[test]
fn the_installer_is_per_user_and_closes_a_running_program() {
    let text = script();
    assert_eq!(
        setting(&text, "PrivilegesRequired").as_deref(),
        Some("lowest")
    );
    assert_eq!(setting(&text, "CloseApplications").as_deref(), Some("yes"));
    assert_eq!(setting(&text, "RestartApplications").as_deref(), Some("no"));
    assert_eq!(
        setting(&text, "ShowLanguageDialog").as_deref(),
        Some("auto")
    );
}

#[test]
fn the_installer_speaks_the_six_languages_of_the_application() {
    let text = script();
    let section = text
        .split("[Languages]")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .expect("a [Languages] section");
    let names: Vec<String> = code_lines(section)
        .iter()
        .filter_map(|line| line.split("MessagesFile:").nth(1))
        .map(|value| {
            value
                .trim()
                .trim_start_matches('"')
                .split(['"', ';'])
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    let wanted = |language: Language| match language {
        Language::En => "compiler:Default.isl",
        Language::De => "compiler:Languages\\German.isl",
        Language::Fr => "compiler:Languages\\French.isl",
        Language::Es => "compiler:Languages\\Spanish.isl",
        Language::Ja => "compiler:Languages\\Japanese.isl",
        Language::Uk => "compiler:Languages\\Ukrainian.isl",
    };
    let expected: Vec<&str> = Language::ALL.iter().map(|l| wanted(*l)).collect();
    let mut have: Vec<&str> = names.iter().map(String::as_str).collect();
    have.sort_unstable();
    let mut want = expected.clone();
    want.sort_unstable();
    assert_eq!(
        have, want,
        "the [Languages] section must list exactly the application's languages"
    );
}

#[test]
fn the_files_the_script_names_exist() {
    let text = script();
    for file in ["crates/app/assets/icon/app.ico", "LICENSE"] {
        assert!(root().join(file).is_file(), "{file} must exist");
    }
    assert!(
        text.contains("app.ico"),
        "the installer uses the application icon"
    );
    assert!(text.contains("LICENSE"), "the installer shows the licence");
    assert!(
        text.contains("{#SourceExe}"),
        "the executable comes from /DSourceExe="
    );
}

#[test]
fn the_script_is_plain_text_with_a_final_newline() {
    let text = script();
    assert!(!text.contains('\t'), "no tab characters");
    assert!(text.ends_with('\n'), "a final newline");
}

#[test]
fn a_newer_installation_stops_a_silent_older_installer() {
    // The downgrade rule (research R6): InitializeSetup reads DisplayVersion of the same AppId and, when it is
    // higher, asks (interactive) or stops with exit code 9 (silent).
    let text = script();
    let start = text
        .find("function InitializeSetup")
        .expect("an InitializeSetup function");
    let body = &text[start..];
    let end = body.find("\nend;").expect("the function ends");
    let body = &body[..end];
    assert!(
        text.contains("'DisplayVersion'"),
        "the installed version is read from the uninstall key"
    );
    assert!(
        body.contains("InstalledVersion()"),
        "InitializeSetup asks for the installed version"
    );
    assert!(
        text.contains("_is1"),
        "it looks at the uninstall key of the same AppId"
    );
    assert!(
        body.contains("WizardSilent"),
        "it tells silent from interactive"
    );
    assert!(
        body.contains("ExitProcess(9)"),
        "it stops with the documented exit code 9"
    );
    assert!(
        text.contains("function CompareVersionStrings"),
        "versions are compared number by number"
    );
}

#[test]
fn the_release_executable_opens_no_console_window() {
    // Started from a shortcut (the installer's), a program of the console subsystem opens a console of its own. The
    // release build is a program of the windows subsystem; a debug build keeps the console for the developer.
    let main = std::fs::read_to_string(root().join("crates/app/src/main.rs")).unwrap();
    assert!(
        main.contains(r#"#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]"#),
        "main.rs must start with the windows_subsystem attribute"
    );
}

// ---- Feature 025: the `.lasession` association (contracts/file-association.md) ----

/// The code lines of the `[Registry]` section.
fn registry_lines(text: &str) -> Vec<String> {
    let lines = code_lines(text);
    let start = lines
        .iter()
        .position(|l| l == "[Registry]")
        .expect("the script has a [Registry] section");
    lines[start + 1..]
        .iter()
        .take_while(|l| !l.starts_with('['))
        .cloned()
        .collect()
}

#[test]
fn the_installer_tells_windows_that_associations_changed_and_installs_the_file_icon() {
    let text = script();
    assert_eq!(
        setting(&text, "ChangesAssociations").as_deref(),
        Some("yes")
    );
    assert!(
        code_lines(&text).iter().any(|l| l.starts_with("Source:")
            && l.contains(r"assets\icon\session.ico")
            && l.contains(r#"DestDir: "{app}""#)),
        "session.ico is installed into the program folder"
    );
    assert!(root().join("crates/app/assets/icon/session.ico").is_file());
}

#[test]
fn the_product_and_the_test_product_register_different_file_types() {
    let text = script();
    let lines = code_lines(&text);
    let defines: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("#define ProgId"))
        .collect();
    assert_eq!(defines.len(), 2, "{defines:?}");
    assert!(
        defines
            .iter()
            .any(|l| l.contains(r#""LogicAnalyzerCheck.Session""#))
    );
    assert!(
        defines
            .iter()
            .any(|l| l.contains(r#""LogicAnalyzer.Session""#))
    );
    let check = lines
        .iter()
        .position(|l| l.contains(r#""LogicAnalyzerCheck.Session""#))
        .unwrap();
    assert!(
        lines[..check]
            .iter()
            .rev()
            .find(|l| l.starts_with('#'))
            .is_some_and(|l| l == "#ifdef TestBuild"),
        "the check's ProgID is defined under #ifdef TestBuild"
    );
}

#[test]
fn the_registry_entries_register_the_session_type_for_the_user() {
    let text = script();
    let registry = registry_lines(&text);
    let entry = |subkey: &str, value_name: &str| -> String {
        registry
            .iter()
            .find(|l| {
                l.contains(&format!(r#"Subkey: "Software\Classes\{subkey}";"#))
                    && l.contains(&format!(r#"ValueName: "{value_name}";"#))
            })
            .unwrap_or_else(|| panic!("no entry for {subkey} / {value_name:?} in {registry:#?}"))
            .clone()
    };
    for line in &registry {
        if !line.starts_with('#') {
            assert!(line.starts_with("Root: HKA;"), "{line}");
        }
    }
    let progid = entry("{#ProgId}", "");
    assert!(
        progid.contains(r#"ValueData: "{#FileTypeName}""#),
        "{progid}"
    );
    assert!(progid.contains("uninsdeletekey"), "{progid}");
    let icon = entry(r"{#ProgId}\DefaultIcon", "");
    assert!(icon.contains(r#"ValueData: "{app}\session.ico""#), "{icon}");
    let command = entry(r"{#ProgId}\shell\open\command", "");
    assert!(
        command.contains(r#"ValueData: """{app}\logic-analyzer.exe"" ""%1""""#),
        "{command}"
    );
    let open_with = entry(r".lasession\OpenWithProgids", "{#ProgId}");
    assert!(open_with.contains(r#"ValueData: """#), "{open_with}");
    assert!(open_with.contains("uninsdeletevalue"), "{open_with}");
    let default = entry(".lasession", "");
    assert!(default.contains(r#"ValueData: "{#ProgId}""#), "{default}");
    assert!(default.contains("uninsdeletevalue"), "{default}");
    // The test product never takes the default of `.lasession` from the developer's installation.
    let at = registry.iter().position(|l| *l == default).unwrap();
    assert_eq!(
        registry[..at]
            .iter()
            .rev()
            .find(|l| l.starts_with('#'))
            .map(String::as_str),
        Some("#ifndef TestBuild"),
        "the default of .lasession is written only by the product"
    );
    assert_eq!(
        registry[at + 1..]
            .iter()
            .find(|l| l.starts_with('#'))
            .map(String::as_str),
        Some("#endif")
    );
}
