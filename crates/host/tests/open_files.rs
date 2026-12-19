//! Opening files handed in from outside: the command line and the file association
//! (feature 025, `specs/025-open-files-association`, host API 3.1).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{TempDir, finished_shell};
use la_host::notices::{NoticeContent, Severity};
use la_host::{Activity, Command, ConfigEdit, Outcome, Shell, ShellConfig};

fn done(shell: &mut Shell, command: Command) {
    match shell.apply(command) {
        Outcome::Done(_) => {}
        other => panic!("{other:?}"),
    }
}

fn ignored(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Ignored(_)), "{outcome:?}");
}

fn wait_idle(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while shell.state().activity != Activity::Idle {
        shell.poll(Instant::now());
        assert!(Instant::now() < deadline, "the capture did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
    shell.poll(Instant::now());
}

fn capture_again(shell: &mut Shell, length: u64, seed: u64) {
    done(shell, Command::EditConfig(ConfigEdit::Length(length)));
    done(shell, Command::EditConfig(ConfigEdit::Seed(Some(seed))));
    done(shell, Command::StartCapture);
    wait_idle(shell);
}

fn save_as(shell: &mut Shell, dir: &TempDir, name: &str) -> PathBuf {
    let path = dir.path().join(name);
    done(shell, Command::SaveSessionAs(path.clone()));
    common::wait_operation(shell);
    assert_eq!(shell.state().session_path.as_deref(), Some(path.as_path()));
    path
}

/// Three session files of 10,000, 20,000 and 30,000 samples, written by another shell.
fn three_files(dir: &TempDir) -> (PathBuf, PathBuf, PathBuf) {
    let mut writer = finished_shell(dir, 0b11, 10_000, 1);
    let a = save_as(&mut writer, dir, "a.lasession");
    capture_again(&mut writer, 20_000, 2);
    let b = save_as(&mut writer, dir, "b.lasession");
    capture_again(&mut writer, 30_000, 3);
    let c = save_as(&mut writer, dir, "c.lasession");
    (a, b, c)
}

/// Polls until the open queue is empty and no load runs.
fn drain(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        shell.poll(Instant::now());
        if shell.state().queued_files == 0 && !shell.operation_running() {
            break;
        }
        assert!(Instant::now() < deadline, "the queue was not drained");
        std::thread::sleep(Duration::from_millis(2));
    }
    shell.poll(Instant::now());
}

fn labels(shell: &Shell) -> Vec<String> {
    shell.state().tabs.iter().map(|t| t.label.clone()).collect()
}

fn shown_label(shell: &Shell) -> String {
    let state = shell.state();
    state
        .tabs
        .iter()
        .find(|t| t.id == state.shown_tab)
        .unwrap()
        .label
        .clone()
}

fn error_codes(shell: &Shell) -> Vec<String> {
    shell
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Error { code, .. } => Some(code.clone()),
            NoticeContent::Info { .. } => None,
        })
        .collect()
}

fn paths(list: &[&Path]) -> Vec<PathBuf> {
    list.iter().map(|p| p.to_path_buf()).collect()
}

#[test]
fn files_open_each_in_a_tab_at_the_end_in_order_and_the_last_is_shown() {
    let dir = TempDir::new("open-files-order");
    let (a, b, c) = three_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut shell, Command::OpenFiles(paths(&[&a, &b, &c])));
    drain(&mut shell);
    assert_eq!(
        labels(&shell),
        ["Capture", "a.lasession", "b.lasession", "c.lasession"]
    );
    assert_eq!(shown_label(&shell), "c.lasession");
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        30_000
    );
    assert!(shell.state().pending_decision.is_none());
}

#[test]
fn opening_from_outside_leaves_an_unsaved_capture_alone_and_asks_nothing() {
    let dir = TempDir::new("open-files-unsaved");
    let (a, _b, _c) = three_files(&dir);
    let mut shell = finished_shell(&dir, 0b11, 5_000, 9);
    done(&mut shell, Command::OpenFiles(paths(&[&a])));
    drain(&mut shell);
    let state = shell.state();
    assert!(state.pending_decision.is_none());
    assert_eq!(state.tabs.len(), 2);
    assert!(state.tabs[0].unsaved, "the Capture tab keeps its capture");
    assert_eq!(shown_label(&shell), "a.lasession");
}

#[test]
fn a_file_already_open_shows_its_tab_and_adds_none() {
    let dir = TempDir::new("open-files-again");
    let (a, b, _c) = three_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut shell, Command::OpenFiles(paths(&[&a, &b])));
    drain(&mut shell);
    assert_eq!(shown_label(&shell), "b.lasession");
    done(&mut shell, Command::OpenFiles(paths(&[&a])));
    drain(&mut shell);
    assert_eq!(labels(&shell).len(), 3);
    assert_eq!(shown_label(&shell), "a.lasession");
}

#[test]
fn a_file_that_cannot_be_opened_gives_its_notice_and_the_rest_still_open() {
    let dir = TempDir::new("open-files-missing");
    let (_a, b, _c) = three_files(&dir);
    let missing = dir.path().join("missing.lasession");
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut shell, Command::OpenFiles(paths(&[&missing, &b])));
    drain(&mut shell);
    assert!(
        error_codes(&shell)
            .iter()
            .any(|c| c == la_session::error::IO_READ),
        "{:?}",
        error_codes(&shell)
    );
    assert_eq!(labels(&shell), ["Capture", "b.lasession"]);
    assert_eq!(shown_label(&shell), "b.lasession");
}

#[test]
fn files_wait_while_a_capture_runs_and_open_after_it_ends() {
    let dir = TempDir::new("open-files-wait");
    let (a, b, _c) = three_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    for edit in [
        ConfigEdit::Realtime(true),
        ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1)),
        ConfigEdit::SampleRate(1_000_000),
        ConfigEdit::Length(100_000_000),
        ConfigEdit::AcceptBudgetRisk(true),
    ] {
        shell.apply(Command::EditConfig(edit));
    }
    done(&mut shell, Command::StartCapture);
    assert!(shell.state().tabs_locked);
    done(&mut shell, Command::OpenFiles(paths(&[&a, &b])));
    for _ in 0..20 {
        shell.poll(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(shell.state().queued_files, 2);
    assert_eq!(labels(&shell).len(), 1, "nothing opens during the capture");
    done(&mut shell, Command::StopCapture);
    wait_idle(&mut shell);
    drain(&mut shell);
    assert_eq!(labels(&shell), ["Capture", "a.lasession", "b.lasession"]);
    assert_eq!(shown_label(&shell), "b.lasession");
    assert_eq!(shell.state().queued_files, 0);
}

#[test]
fn relative_paths_are_dropped_and_an_empty_list_is_ignored() {
    let dir = TempDir::new("open-files-relative");
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    ignored(&mut shell, Command::OpenFiles(Vec::new()));
    ignored(
        &mut shell,
        Command::OpenFiles(vec![PathBuf::from("relative.lasession")]),
    );
    assert_eq!(shell.state().queued_files, 0);
    assert_eq!(labels(&shell).len(), 1);
}

#[test]
fn a_relative_path_among_absolute_ones_is_dropped_alone() {
    let dir = TempDir::new("open-files-mixed");
    let (a, _b, _c) = three_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    done(
        &mut shell,
        Command::OpenFiles(vec![PathBuf::from("relative.lasession"), a.clone()]),
    );
    drain(&mut shell);
    assert_eq!(labels(&shell), ["Capture", "a.lasession"]);
}

#[test]
fn unknown_arguments_give_one_warning_naming_them() {
    let dir = TempDir::new("open-files-unknown");
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    ignored(&mut shell, Command::ReportUnknownArguments(Vec::new()));
    assert!(shell.state().notices.is_empty());
    done(
        &mut shell,
        Command::ReportUnknownArguments(vec!["-x".into(), "--verbose".into()]),
    );
    let notices: Vec<_> = shell.state().notices.iter().collect();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].severity, Severity::Warning);
    match &notices[0].content {
        NoticeContent::Info { key, text } => {
            assert_eq!(*key, "notice-unknown-option");
            let text = text.as_deref().unwrap();
            assert!(text.contains("-x") && text.contains("--verbose"), "{text}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn many_unknown_arguments_are_cut_to_ten() {
    let dir = TempDir::new("open-files-unknown-many");
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    let arguments: Vec<String> = (0..25).map(|i| format!("-o{i}")).collect();
    done(&mut shell, Command::ReportUnknownArguments(arguments));
    let notice = shell.state().notices.iter().next().unwrap();
    let NoticeContent::Info { text, .. } = &notice.content else {
        panic!("{notice:?}");
    };
    let text = text.as_deref().unwrap();
    assert!(text.contains("-o9"), "{text}");
    assert!(!text.contains("-o10"), "{text}");
    assert!(text.ends_with('…'), "{text}");
}

#[test]
fn quitting_empties_the_queue_and_later_files_are_ignored() {
    let dir = TempDir::new("open-files-quit");
    let (a, b, _c) = three_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    for edit in [
        ConfigEdit::Realtime(true),
        ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1)),
        ConfigEdit::SampleRate(1_000_000),
        ConfigEdit::Length(100_000_000),
        ConfigEdit::AcceptBudgetRisk(true),
    ] {
        shell.apply(Command::EditConfig(edit));
    }
    done(&mut shell, Command::StartCapture);
    done(&mut shell, Command::OpenFiles(paths(&[&a, &b])));
    assert_eq!(shell.state().queued_files, 2);
    done(&mut shell, Command::Quit);
    assert_eq!(shell.state().queued_files, 0);
    ignored(&mut shell, Command::OpenFiles(paths(&[&a])));
    let deadline = Instant::now() + Duration::from_secs(60);
    while !shell.state().closing_done {
        shell.poll(Instant::now());
        assert!(Instant::now() < deadline, "closing did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(labels(&shell).len(), 1, "nothing opened while closing");
}
