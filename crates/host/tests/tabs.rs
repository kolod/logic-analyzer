//! Tabs for several captures (feature 026, `specs/026-capture-tabs`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::time::{Duration, Instant};

use common::{TempDir, finished_shell, place_single};
use la_host::tabs::TabKind;
use la_host::{Activity, Command, ConfigEdit, Guarded, Outcome, Shell, ShellConfig, Unsaved};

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

fn capture_id(shell: &Shell) -> u32 {
    shell.state().tabs[0].id
}

/// Runs a capture of `length` samples in the Capture tab and waits for its end.
fn capture_again(shell: &mut Shell, length: u64, seed: u64) {
    done(shell, Command::EditConfig(ConfigEdit::Length(length)));
    done(shell, Command::EditConfig(ConfigEdit::Seed(Some(seed))));
    let outcome = shell.apply(Command::StartCapture);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    wait_idle(shell);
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

// ---- Phase 2: the strip ----

#[test]
fn a_new_shell_has_one_tab_the_capture_tab_shown() {
    let dir = TempDir::new("tabs-new");
    let shell = Shell::new(ShellConfig::for_tests(dir.path()));
    let state = shell.state();
    assert_eq!(state.tabs.len(), 1);
    assert_eq!(state.tabs[0].kind, TabKind::Capture);
    assert_eq!(state.tabs[0].label, "Capture");
    assert!(!state.tabs[0].unsaved);
    assert_eq!(state.shown_tab, state.tabs[0].id);
    assert!(!state.tabs_locked);
    assert!(!state.closing_done);
}

#[test]
fn a_capture_goes_into_the_capture_tab_and_marks_it_unsaved() {
    let dir = TempDir::new("tabs-capture");
    let shell = finished_shell(&dir, 0b11, 10_000, 1);
    let state = shell.state();
    assert_eq!(state.tabs.len(), 1);
    assert!(state.tabs[0].unsaved);
    assert!(state.capture.is_some());
    assert_eq!(state.tabs[0].label, "Capture");
    assert!(
        state.tabs[0].tooltip.contains("MHz"),
        "{}",
        state.tabs[0].tooltip
    );
}

#[test]
fn tabs_are_locked_while_a_capture_runs() {
    let dir = TempDir::new("tabs-locked");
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
    done(&mut shell, Command::StopCapture);
    wait_idle(&mut shell);
    assert!(!shell.state().tabs_locked);
}

// ---- User story 1: keep a capture, show tabs ----

#[test]
fn keep_moves_the_capture_into_a_new_tab_and_leaves_the_capture_tab_empty_and_shown() {
    let dir = TempDir::new("tabs-keep");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "SDA".into(),
        },
    );
    place_single(&mut shell, 5_000);
    let window = shell.state().window;
    let length = shell.state().capture.as_ref().unwrap().snapshot.length();
    done(&mut shell, Command::KeepCapture);
    let state = shell.state();
    assert_eq!(state.tabs.len(), 2);
    assert_eq!(state.tabs[1].kind, TabKind::Kept);
    assert!(state.tabs[1].unsaved);
    assert_eq!(state.shown_tab, capture_id(&shell));
    assert!(state.capture.is_none());
    assert_eq!(state.unsaved, Unsaved::Clean);
    assert!(state.markers.list.is_empty());
    assert!(state.session_path.is_none());
    // The names stay for the next capture.
    assert_eq!(state.presentation.channels[1].name, "SDA");
    let kept = state.tabs[1].id;
    done(&mut shell, Command::ShowTab(kept));
    let state = shell.state();
    assert_eq!(state.shown_tab, kept);
    assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), length);
    assert_eq!(state.markers.list.len(), 1);
    assert_eq!(state.window, window);
    assert_eq!(state.unsaved, Unsaved::Dirty);
    assert_eq!(state.presentation.channels[1].name, "SDA");
}

#[test]
fn keep_is_ignored_when_the_capture_tab_is_empty_or_another_tab_is_shown() {
    let dir = TempDir::new("tabs-keep-empty");
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    ignored(&mut shell, Command::KeepCapture);
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    done(&mut shell, Command::ShowTab(kept));
    ignored(&mut shell, Command::KeepCapture);
}

#[test]
fn the_newest_kept_tab_is_right_after_the_capture_tab_and_next_previous_wrap() {
    let dir = TempDir::new("tabs-order");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(&mut shell, Command::KeepCapture);
    let first = shell.state().tabs[1].id;
    capture_again(&mut shell, 20_000, 2);
    done(&mut shell, Command::KeepCapture);
    let ids: Vec<u32> = shell.state().tabs.iter().map(|t| t.id).collect();
    let second = ids[1];
    assert_eq!(ids, vec![capture_id(&shell), second, first]);
    done(&mut shell, Command::NextTab);
    assert_eq!(shell.state().shown_tab, second);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        20_000
    );
    done(&mut shell, Command::NextTab);
    assert_eq!(shell.state().shown_tab, first);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    done(&mut shell, Command::NextTab);
    assert_eq!(shell.state().shown_tab, capture_id(&shell));
    done(&mut shell, Command::PreviousTab);
    assert_eq!(shell.state().shown_tab, first);
}

#[test]
fn show_tab_is_ignored_for_an_unknown_tab_and_while_a_capture_runs() {
    let dir = TempDir::new("tabs-show-locked");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    ignored(&mut shell, Command::ShowTab(99));
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    done(&mut shell, Command::EditConfig(ConfigEdit::Realtime(true)));
    done(
        &mut shell,
        Command::EditConfig(ConfigEdit::Length(100_000_000)),
    );
    done(&mut shell, Command::StartCapture);
    ignored(&mut shell, Command::ShowTab(kept));
    ignored(&mut shell, Command::NextTab);
    done(&mut shell, Command::StopCapture);
    wait_idle(&mut shell);
    done(&mut shell, Command::ShowTab(kept));
}

#[test]
fn start_capture_from_another_tab_shows_the_capture_tab_first() {
    let dir = TempDir::new("tabs-start-elsewhere");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    done(&mut shell, Command::ShowTab(kept));
    capture_again(&mut shell, 20_000, 3);
    assert_eq!(shell.state().shown_tab, capture_id(&shell));
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        20_000
    );
    // The kept tab still has its own capture.
    done(&mut shell, Command::ShowTab(kept));
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    // The Capture tab is unsaved now: a capture from the kept tab shows it and asks.
    let outcome = shell.apply(Command::StartCapture);
    assert_eq!(outcome, Outcome::NeedsDecision(Guarded::StartCapture));
    assert_eq!(shell.state().shown_tab, capture_id(&shell));
}

#[test]
fn decoders_go_with_the_kept_capture_and_stay_set_up_in_the_capture_tab() {
    let dir = TempDir::new("tabs-decoders");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: la_decoders::decoders::clocked_bits::ID.to_owned(),
        },
    );
    let setup = shell.state().decoders.instances[0].setup.clone();
    done(&mut shell, Command::KeepCapture);
    assert_eq!(shell.state().decoders.instances.len(), 1);
    assert_eq!(shell.state().decoders.instances[0].setup, setup);
    let kept = shell.state().tabs[1].id;
    done(&mut shell, Command::ShowTab(kept));
    assert_eq!(shell.state().decoders.instances.len(), 1);
    assert_eq!(shell.state().decoders.instances[0].setup, setup);
}

// ---- User story 2: files in tabs ----

/// Saves the shown tab to `name` in `dir` and waits for the save.
fn save_as(shell: &mut Shell, dir: &TempDir, name: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    done(shell, Command::SaveSessionAs(path.clone()));
    common::wait_operation(shell);
    assert_eq!(shell.state().session_path.as_deref(), Some(path.as_path()));
    path
}

/// Two session files of different lengths, written by another shell.
fn two_files(dir: &TempDir) -> (std::path::PathBuf, std::path::PathBuf) {
    let mut writer = finished_shell(dir, 0b11, 10_000, 1);
    let a = save_as(&mut writer, dir, "a.lasession");
    capture_again(&mut writer, 20_000, 2);
    let b = save_as(&mut writer, dir, "b.lasession");
    (a, b)
}

fn open(shell: &mut Shell, path: &std::path::Path) {
    done(shell, Command::OpenSession(path.to_path_buf()));
    common::wait_operation(shell);
}

#[test]
fn open_adds_a_tab_at_the_end_shows_it_and_leaves_the_others_alone() {
    let dir = TempDir::new("tabs-open");
    let (a, b) = two_files(&dir);
    let mut shell = finished_shell(&dir, 0b11, 5_000, 9);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 0,
            name: "CLK".into(),
        },
    );
    // The Capture tab is unsaved: opening does not ask.
    open(&mut shell, &a);
    let state = shell.state();
    assert_eq!(state.tabs.len(), 2);
    assert_eq!(state.tabs[1].label, "a.lasession");
    assert_eq!(state.shown_tab, state.tabs[1].id);
    assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), 10_000);
    assert_eq!(state.unsaved, Unsaved::Clean);
    open(&mut shell, &b);
    let ids: Vec<u32> = shell.state().tabs.iter().map(|t| t.id).collect();
    assert_eq!(ids.len(), 3);
    assert_eq!(shell.state().tabs[2].label, "b.lasession");
    // The Capture tab kept its capture and its changes. It may have left memory (only the two tabs
    // shown last stay), so it can be read back first.
    done(&mut shell, Command::ShowTab(ids[0]));
    common::wait_operation(&mut shell);
    let state = shell.state();
    assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), 5_000);
    assert_eq!(state.unsaved, Unsaved::Dirty);
    assert_eq!(state.presentation.channels[0].name, "CLK");
}

#[test]
fn opening_a_file_that_is_open_shows_its_tab() {
    let dir = TempDir::new("tabs-open-twice");
    let (a, b) = two_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    open(&mut shell, &a);
    open(&mut shell, &b);
    let a_tab = shell.state().tabs[1].id;
    done(&mut shell, Command::OpenSession(a.clone()));
    assert!(!shell.operation_running());
    assert_eq!(shell.state().tabs.len(), 3);
    assert_eq!(shell.state().shown_tab, a_tab);
}

#[test]
fn save_writes_only_the_shown_tab() {
    let dir = TempDir::new("tabs-save");
    let (a, b) = two_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    open(&mut shell, &a);
    let a_tab = shell.state().shown_tab;
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "SDA".into(),
        },
    );
    open(&mut shell, &b);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "MISO".into(),
        },
    );
    let b_written = std::fs::metadata(&b).unwrap().modified().unwrap();
    done(&mut shell, Command::ShowTab(a_tab));
    done(&mut shell, Command::SaveSession);
    common::wait_operation(&mut shell);
    let tabs = &shell.state().tabs;
    assert!(!tabs.iter().find(|t| t.id == a_tab).unwrap().unsaved);
    assert!(
        tabs.iter()
            .find(|t| t.id != a_tab && t.label == "b.lasession")
            .unwrap()
            .unsaved
    );
    assert_eq!(
        std::fs::metadata(&b).unwrap().modified().unwrap(),
        b_written
    );
    let reopened = la_session::load_blocking(
        &a,
        &la_session::LoadLimits::default(),
        &la_session::Control::new(),
    )
    .unwrap();
    assert_eq!(reopened.snapshot().length(), 10_000);
}

#[test]
fn save_as_onto_a_file_open_in_another_tab_asks_first() {
    let dir = TempDir::new("tabs-overwrite");
    let (a, _b) = two_files(&dir);
    let mut shell = finished_shell(&dir, 0b11, 5_000, 9);
    open(&mut shell, &a);
    let a_tab = shell.state().shown_tab;
    let capture = capture_id(&shell);
    done(&mut shell, Command::ShowTab(capture));
    let outcome = shell.apply(Command::SaveSessionAs(a.clone()));
    assert_eq!(
        outcome,
        Outcome::NeedsDecision(Guarded::OverwriteOpenFile(a.clone()))
    );
    done(&mut shell, Command::Decide(la_host::Decision::Cancel));
    assert!(!shell.operation_running());
    let outcome = shell.apply(Command::SaveSessionAs(a.clone()));
    assert!(matches!(outcome, Outcome::NeedsDecision(_)));
    done(&mut shell, Command::Decide(la_host::Decision::Discard));
    common::wait_operation(&mut shell);
    // The Capture tab now has the file; the other tab keeps its data, without the file.
    assert_eq!(shell.state().session_path.as_deref(), Some(a.as_path()));
    let other = shell.state().tabs.iter().find(|t| t.id == a_tab).unwrap();
    assert!(other.unsaved);
    assert_ne!(other.label, "a.lasession");
    assert_eq!(shell.state().tabs[0].kind, TabKind::Capture);
}

// ---- User story 3: closing tabs ----

#[test]
fn a_clean_tab_closes_at_once_and_its_left_neighbour_is_shown() {
    let dir = TempDir::new("tabs-close-clean");
    let (a, b) = two_files(&dir);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    open(&mut shell, &a);
    open(&mut shell, &b);
    let ids: Vec<u32> = shell.state().tabs.iter().map(|t| t.id).collect();
    // A tab that is not shown.
    done(&mut shell, Command::CloseTab(ids[1]));
    assert_eq!(shell.state().tabs.len(), 2);
    assert_eq!(shell.state().shown_tab, ids[2]);
    // The shown tab: its left neighbour, the Capture tab, is shown.
    done(&mut shell, Command::CloseTab(ids[2]));
    assert_eq!(shell.state().tabs.len(), 1);
    assert_eq!(shell.state().shown_tab, ids[0]);
    assert!(shell.state().capture.is_none());
    // The file can be opened again.
    open(&mut shell, &a);
    assert_eq!(shell.state().tabs.len(), 2);
}

#[test]
fn the_capture_tab_cannot_be_closed() {
    let dir = TempDir::new("tabs-close-capture");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    let capture = capture_id(&shell);
    ignored(&mut shell, Command::CloseTab(capture));
    ignored(&mut shell, Command::CloseTab(42));
}

#[test]
fn an_unsaved_tab_asks_and_each_answer_does_what_it_says() {
    let dir = TempDir::new("tabs-close-unsaved");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    // Asked from the Capture tab: the tab is shown first, then the question.
    let outcome = shell.apply(Command::CloseTab(kept));
    assert_eq!(outcome, Outcome::NeedsDecision(Guarded::CloseTab(kept)));
    assert_eq!(shell.state().shown_tab, kept);
    done(&mut shell, Command::Decide(la_host::Decision::Cancel));
    assert_eq!(shell.state().tabs.len(), 2);
    // Save without a file asks for a name; the save then closes the tab.
    let outcome = shell.apply(Command::CloseTab(kept));
    assert!(matches!(outcome, Outcome::NeedsDecision(_)));
    let outcome = shell.apply(Command::Decide(la_host::Decision::Save));
    assert_eq!(outcome, Outcome::Ignored(la_host::NEEDS_PATH));
    let path = dir.path().join("kept.lasession");
    done(&mut shell, Command::SaveSessionAs(path.clone()));
    common::wait_operation(&mut shell);
    assert!(path.exists());
    assert_eq!(shell.state().tabs.len(), 1);
    // Discard closes without saving.
    capture_again(&mut shell, 5_000, 4);
    done(&mut shell, Command::KeepCapture);
    let kept = shell.state().tabs[1].id;
    let outcome = shell.apply(Command::CloseTab(kept));
    assert!(matches!(outcome, Outcome::NeedsDecision(_)));
    done(&mut shell, Command::Decide(la_host::Decision::Discard));
    assert_eq!(shell.state().tabs.len(), 1);
    assert_eq!(shell.state().shown_tab, capture_id(&shell));
}

#[test]
fn new_capture_from_another_tab_clears_the_capture_tab_asking_when_it_is_unsaved() {
    let dir = TempDir::new("tabs-clear");
    let (a, _b) = two_files(&dir);
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    open(&mut shell, &a);
    let outcome = shell.apply(Command::NewCapture);
    assert_eq!(outcome, Outcome::NeedsDecision(Guarded::NewCapture));
    assert_eq!(shell.state().shown_tab, capture_id(&shell));
    done(&mut shell, Command::Decide(la_host::Decision::Discard));
    assert!(shell.state().capture.is_none());
    assert_eq!(shell.state().tabs.len(), 2);
}

// ---- User story 3: at most two captures in memory ----

/// Polls until no tab is being written to its temporary file and nothing else runs.
fn settle_tabs(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        shell.poll(Instant::now());
        if !shell.unloading() && !shell.operation_running() {
            shell.poll(Instant::now());
            if !shell.unloading() {
                return;
            }
        }
        assert!(Instant::now() < deadline, "the tabs did not settle");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn resident(shell: &Shell) -> usize {
    shell.state().tabs.iter().filter(|t| t.resident).count()
}

fn temp_files_in(dir: &TempDir) -> Vec<String> {
    let tabs = dir.path().join("tabs");
    let mut names: Vec<String> = std::fs::read_dir(&tabs)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("tab-") && n.ends_with(".lasession"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn clean_file_tabs_leave_memory_without_writing_and_come_back_on_show() {
    let dir = TempDir::new("tabs-resident-files");
    let (a, b) = two_files(&dir);
    let c = dir.path().join("c.lasession");
    let d = dir.path().join("d.lasession");
    std::fs::copy(&a, &c).unwrap();
    std::fs::copy(&b, &d).unwrap();
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    for path in [&a, &b, &c, &d] {
        open(&mut shell, path);
        settle_tabs(&mut shell);
        assert!(resident(&shell) <= 2, "{:?}", shell.state().tabs);
    }
    assert!(temp_files_in(&dir).is_empty());
    let a_tab = shell.state().tabs[1].id;
    assert!(!shell.state().tabs[1].resident);
    assert_eq!(shell.state().tabs[1].label, "a.lasession");
    done(&mut shell, Command::ShowTab(a_tab));
    common::wait_operation(&mut shell);
    settle_tabs(&mut shell);
    assert_eq!(shell.state().shown_tab, a_tab);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    assert_eq!(shell.state().session_path.as_deref(), Some(a.as_path()));
    assert_eq!(shell.state().unsaved, Unsaved::Clean);
    assert!(resident(&shell) <= 2);
}

/// Four file tabs (a, b, c, d) with a and b out of memory; returns the shell, the id of a and
/// the frame a showed when it was hidden. With `big`, a holds a long capture (slow to read).
fn four_tabs_with_a_hidden(dir: &TempDir, big: bool) -> (Shell, u32, la_host::plan::FramePlan) {
    let (mut a, b) = two_files(dir);
    if big {
        let mut writer = finished_shell(dir, 0xffff, 1_500_000, 10);
        a = save_as(&mut writer, dir, "big.lasession");
    }
    let c = dir.path().join("c.lasession");
    let d = dir.path().join("d.lasession");
    std::fs::copy(&a, &c).unwrap();
    std::fs::copy(&b, &d).unwrap();
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    open(&mut shell, &a);
    settle_tabs(&mut shell);
    done(&mut shell, Command::ZoomStep(la_host::ZoomDirection::In));
    let a_frame = shell.frame_plan(shell.state().view_size);
    let a_tab = shell.state().shown_tab;
    for path in [&b, &c, &d] {
        open(&mut shell, path);
        settle_tabs(&mut shell);
    }
    let a_view = shell.state().tabs.iter().find(|t| t.id == a_tab).unwrap();
    assert!(!a_view.resident);
    (shell, a_tab, a_frame)
}

#[test]
fn a_tab_out_of_memory_shows_its_last_frame_at_once_while_its_capture_is_read() {
    let dir = TempDir::new("tabs-resident-frame");
    let (mut shell, a_tab, a_frame) = four_tabs_with_a_hidden(&dir, false);
    done(&mut shell, Command::ShowTab(a_tab));
    // Shown at once, before its capture is back: the frame drawn is the one it showed last.
    let state = shell.state();
    assert_eq!(state.shown_tab, a_tab);
    assert!(state.capture.is_none());
    let shown = state.tabs.iter().find(|t| t.id == a_tab).unwrap();
    assert!(!shown.resident);
    assert_eq!(shown.label, "a.lasession");
    assert_eq!(shell.frame_plan(state.view_size), a_frame);
    common::wait_operation(&mut shell);
    settle_tabs(&mut shell);
    // Read back, the same view is drawn from the data.
    let state = shell.state();
    assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), 10_000);
    assert!(state.tabs.iter().find(|t| t.id == a_tab).unwrap().resident);
    let rebuilt = shell.frame_plan(state.view_size);
    assert_eq!(rebuilt.window, a_frame.window);
    assert_eq!(rebuilt.channels, a_frame.channels);
}

#[test]
fn a_cancelled_read_back_shows_the_tab_shown_before_and_keeps_the_frame() {
    let dir = TempDir::new("tabs-resident-cancel");
    let (mut shell, a_tab, a_frame) = four_tabs_with_a_hidden(&dir, true);
    let before = shell.state().shown_tab;
    // A slow disk, so that the read is still under way when it is cancelled.
    shell.set_session_fs(std::sync::Arc::new(common::SlowFs));
    done(&mut shell, Command::ShowTab(a_tab));
    assert_eq!(shell.state().shown_tab, a_tab);
    done(&mut shell, Command::CancelOperation);
    common::wait_operation(&mut shell);
    let state = shell.state();
    assert_eq!(state.shown_tab, before);
    assert!(state.capture.is_some());
    assert!(!state.tabs.iter().find(|t| t.id == a_tab).unwrap().resident);
    // Shown again, it still has its frame.
    shell.set_session_fs(std::sync::Arc::new(la_session::harness::RealFileSystem));
    done(&mut shell, Command::ShowTab(a_tab));
    assert_eq!(shell.frame_plan(shell.state().view_size), a_frame);
    common::wait_operation(&mut shell);
    assert!(shell.state().capture.is_some());
}

#[test]
fn unsaved_tabs_are_written_to_temporary_files_and_come_back_as_they_were() {
    let dir = TempDir::new("tabs-resident-unsaved");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "SDA".into(),
        },
    );
    place_single(&mut shell, 4_000);
    done(&mut shell, Command::KeepCapture);
    let first = shell.state().tabs[1].id;
    for (length, seed) in [(20_000, 2), (30_000, 3)] {
        capture_again(&mut shell, length, seed);
        done(&mut shell, Command::KeepCapture);
        settle_tabs(&mut shell);
    }
    assert!(resident(&shell) <= 2, "{:?}", shell.state().tabs);
    let first_view = shell
        .state()
        .tabs
        .iter()
        .find(|t| t.id == first)
        .unwrap()
        .clone();
    assert!(!first_view.resident);
    assert!(first_view.unsaved);
    // The two oldest kept captures are out of memory, each in its temporary file.
    let temps = temp_files_in(&dir);
    assert_eq!(temps.len(), 2, "{temps:?}");
    assert!(temps.contains(&format!("tab-{first}.lasession")));
    done(&mut shell, Command::ShowTab(first));
    common::wait_operation(&mut shell);
    let state = shell.state();
    assert_eq!(state.shown_tab, first);
    assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), 10_000);
    assert_eq!(state.presentation.channels[1].name, "SDA");
    assert_eq!(state.markers.list.len(), 1);
    assert_eq!(state.unsaved, Unsaved::Dirty);
    assert!(state.session_path.is_none());
    assert!(state.tabs.iter().find(|t| t.id == first).unwrap().unsaved);
    // Saved to a file of its own, the temporary copy goes.
    let path = dir.path().join("first.lasession");
    done(&mut shell, Command::SaveSessionAs(path));
    common::wait_operation(&mut shell);
    settle_tabs(&mut shell);
    assert!(!temp_files_in(&dir).contains(&format!("tab-{first}.lasession")));
}

/// The real file system, except that nothing can be written in the folder of the tabs.
struct NoTabsFs;

impl la_session::harness::FileSystem for NoTabsFs {
    fn create_exclusive(
        &self,
        path: &std::path::Path,
    ) -> std::io::Result<Box<dyn la_session::harness::WriteSink>> {
        if path.components().any(|c| c.as_os_str() == "tabs") {
            return Err(std::io::Error::other("the disk is full"));
        }
        la_session::harness::RealFileSystem.create_exclusive(path)
    }
    fn open_read(
        &self,
        path: &std::path::Path,
    ) -> std::io::Result<(Box<dyn std::io::Read + Send>, u64)> {
        la_session::harness::RealFileSystem.open_read(path)
    }
    fn rename(&self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        la_session::harness::RealFileSystem.rename(from, to)
    }
    fn remove_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        la_session::harness::RealFileSystem.remove_file(path)
    }
    fn sync_dir(&self, dir: &std::path::Path) -> std::io::Result<()> {
        la_session::harness::RealFileSystem.sync_dir(dir)
    }
    fn list_dir(
        &self,
        dir: &std::path::Path,
    ) -> std::io::Result<Vec<la_session::harness::DirEntryInfo>> {
        la_session::harness::RealFileSystem.list_dir(dir)
    }
    fn kind(
        &self,
        path: &std::path::Path,
    ) -> std::io::Result<Option<la_session::harness::PathKind>> {
        la_session::harness::RealFileSystem.kind(path)
    }
}

fn error_codes(shell: &Shell) -> Vec<String> {
    shell
        .state()
        .notices
        .iter()
        .map(|n| match &n.content {
            la_host::notices::NoticeContent::Error { code, .. } => code.clone(),
            la_host::notices::NoticeContent::Info { key, .. } => (*key).to_owned(),
        })
        .collect()
}

#[test]
fn a_tab_that_cannot_be_written_stays_in_memory_and_is_reported_once() {
    let dir = TempDir::new("tabs-resident-fail");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    shell.set_session_fs(std::sync::Arc::new(NoTabsFs));
    for (length, seed) in [(20_000, 2), (30_000, 3), (40_000, 4)] {
        done(&mut shell, Command::KeepCapture);
        capture_again(&mut shell, length, seed);
        settle_tabs(&mut shell);
    }
    let first = shell.state().tabs[3].id;
    assert!(shell.state().tabs[3].resident);
    let reported = error_codes(&shell)
        .iter()
        .filter(|c| c.as_str() == "host.tab_unload_failed")
        .count();
    assert_eq!(reported, 1, "{:?}", error_codes(&shell));
    // Shown again, the data are all there.
    done(&mut shell, Command::ShowTab(first));
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    settle_tabs(&mut shell);
    let reported = error_codes(&shell)
        .iter()
        .filter(|c| c.as_str() == "host.tab_unload_failed")
        .count();
    assert_eq!(reported, 1);
}

// ---- User story 3: closing the program, restoring at start ----

fn persistent(dir: &TempDir) -> ShellConfig {
    let mut config = ShellConfig::for_tests(dir.path());
    config.persist_tabs = true;
    config
}

/// Closes and waits until the shell says it may exit.
fn close(shell: &mut Shell) {
    let outcome = shell.apply(Command::RequestClose);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !shell.state().closing_done {
        shell.poll(Instant::now());
        assert!(
            shell.state().pending_decision.is_none(),
            "{:?}",
            shell.state().pending_decision
        );
        assert!(Instant::now() < deadline, "closing did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A shell on `dir` with: the Capture tab unsaved (5,000 samples), a kept unsaved capture
/// (10,000, channel 1 named "SDA"), file `a` (clean) shown.
fn three_tabs(dir: &TempDir, a: &std::path::Path) -> Shell {
    let mut shell = Shell::new(persistent(dir));
    for edit in [
        ConfigEdit::Realtime(false),
        ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b11)),
        ConfigEdit::SampleRate(1_000_000),
        ConfigEdit::AcceptBudgetRisk(true),
    ] {
        shell.apply(Command::EditConfig(edit));
    }
    capture_again(&mut shell, 10_000, 1);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "SDA".into(),
        },
    );
    done(&mut shell, Command::KeepCapture);
    capture_again(&mut shell, 5_000, 2);
    open(&mut shell, a);
    settle_tabs(&mut shell);
    shell
}

#[test]
fn closing_asks_nothing_and_the_next_start_restores_every_tab() {
    let dir = TempDir::new("tabs-restore");
    let (a, _b) = two_files(&dir);
    let mut shell = three_tabs(&dir, &a);
    let before: Vec<(u32, bool, String)> = shell
        .state()
        .tabs
        .iter()
        .map(|t| (t.id, t.unsaved, t.label.clone()))
        .collect();
    let shown = shell.state().shown_tab;
    close(&mut shell);
    drop(shell);
    // Temporary files only for the unsaved tabs.
    assert_eq!(temp_files_in(&dir).len(), 2, "{:?}", temp_files_in(&dir));
    let text = std::fs::read_to_string(dir.path().join("tabs").join("tabs.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["tabs"].as_array().unwrap().len(), 3);
    assert_eq!(json["tabs"][0]["kind"], "capture");

    let mut shell = Shell::new(persistent(&dir));
    common::wait_operation(&mut shell);
    let after: Vec<(u32, bool, String)> = shell
        .state()
        .tabs
        .iter()
        .map(|t| (t.id, t.unsaved, t.label.clone()))
        .collect();
    assert_eq!(after, before);
    assert_eq!(shell.state().shown_tab, shown);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    assert_eq!(shell.state().session_path.as_deref(), Some(a.as_path()));
    // The kept tab comes back unsaved, with its names.
    let kept = after[1].0;
    done(&mut shell, Command::ShowTab(kept));
    common::wait_operation(&mut shell);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    assert_eq!(shell.state().presentation.channels[1].name, "SDA");
    assert_eq!(shell.state().unsaved, Unsaved::Dirty);
    // And the Capture tab.
    done(&mut shell, Command::ShowTab(after[0].0));
    common::wait_operation(&mut shell);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        5_000
    );
    assert_eq!(shell.state().unsaved, Unsaved::Dirty);
}

#[test]
fn closing_stops_a_running_capture_and_keeps_it() {
    let dir = TempDir::new("tabs-close-running");
    let mut shell = Shell::new(persistent(&dir));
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
    std::thread::sleep(Duration::from_millis(50));
    shell.poll(Instant::now());
    close(&mut shell);
    drop(shell);
    assert_eq!(temp_files_in(&dir).len(), 1);
    let mut shell = Shell::new(persistent(&dir));
    common::wait_operation(&mut shell);
    assert!(shell.state().capture.is_some());
    assert_eq!(shell.state().unsaved, Unsaved::Dirty);
}

#[test]
fn a_clean_window_closes_at_once() {
    let dir = TempDir::new("tabs-close-clean");
    let mut shell = Shell::new(persistent(&dir));
    match shell.apply(Command::Quit) {
        Outcome::Done(changes) => assert!(changes.contains(la_host::Changes::QUIT)),
        other => panic!("{other:?}"),
    }
    assert!(shell.state().closing_done);
}

#[test]
fn a_tab_that_cannot_be_kept_on_close_raises_a_question() {
    let dir = TempDir::new("tabs-close-fail");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    shell.set_session_fs(std::sync::Arc::new(NoTabsFs));
    let capture = capture_id(&shell);
    done(&mut shell, Command::RequestClose);
    let deadline = Instant::now() + Duration::from_secs(60);
    while shell.state().pending_decision.is_none() {
        shell.poll(Instant::now());
        assert!(!shell.state().closing_done);
        assert!(Instant::now() < deadline, "closing did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        shell.state().pending_decision,
        Some(Guarded::CloseFailed {
            tabs: vec![capture]
        })
    );
    // Cancel: back to work, the capture is there.
    done(&mut shell, Command::Decide(la_host::Decision::Cancel));
    assert!(shell.state().capture.is_some());
    assert!(!shell.state().closing_done);
    // Again, and close anyway.
    done(&mut shell, Command::Quit);
    while shell.state().pending_decision.is_none() {
        shell.poll(Instant::now());
        assert!(Instant::now() < deadline, "closing did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
    match shell.apply(Command::Decide(la_host::Decision::Discard)) {
        Outcome::Done(changes) => assert!(changes.contains(la_host::Changes::QUIT)),
        other => panic!("{other:?}"),
    }
    assert!(shell.state().closing_done);
}

#[test]
fn a_damaged_list_of_tabs_starts_with_an_empty_capture_tab_and_a_warning() {
    let dir = TempDir::new("tabs-damaged");
    std::fs::create_dir_all(dir.path().join("tabs")).unwrap();
    std::fs::write(dir.path().join("tabs").join("tabs.json"), "{ not json").unwrap();
    let shell = Shell::new(persistent(&dir));
    assert_eq!(shell.state().tabs.len(), 1);
    assert!(shell.state().capture.is_none());
    assert!(error_codes(&shell).contains(&"host.tabs_file_damaged".to_owned()));
    std::fs::write(
        dir.path().join("tabs").join("tabs.json"),
        r#"{"version": 9, "shown": 0, "next_id": 1, "tabs": []}"#,
    )
    .unwrap();
    let shell = Shell::new(persistent(&dir));
    assert!(error_codes(&shell).contains(&"host.tabs_file_damaged".to_owned()));
}

#[test]
fn a_missing_temporary_file_restores_that_tab_empty_and_the_others_whole() {
    let dir = TempDir::new("tabs-missing-temp");
    let (a, _b) = two_files(&dir);
    let mut shell = three_tabs(&dir, &a);
    let kept = shell.state().tabs[1].id;
    close(&mut shell);
    drop(shell);
    std::fs::remove_file(
        dir.path()
            .join("tabs")
            .join(format!("tab-{kept}.lasession")),
    )
    .unwrap();
    let mut shell = Shell::new(persistent(&dir));
    common::wait_operation(&mut shell);
    assert_eq!(shell.state().tabs.len(), 3);
    assert!(error_codes(&shell).contains(&"notice-tab-restore-failed".to_owned()));
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    done(&mut shell, Command::ShowTab(kept));
    assert!(shell.state().capture.is_none());
}

#[test]
fn files_of_the_folder_that_no_tab_names_are_deleted_at_start() {
    let dir = TempDir::new("tabs-orphans");
    std::fs::create_dir_all(dir.path().join("tabs")).unwrap();
    std::fs::write(dir.path().join("tabs").join("tab-77.lasession"), b"x").unwrap();
    std::fs::write(dir.path().join("tabs").join("notes.txt"), b"x").unwrap();
    let _shell = Shell::new(persistent(&dir));
    assert!(temp_files_in(&dir).is_empty());
    assert!(dir.path().join("tabs").join("notes.txt").exists());
}

// ---- User story 4: copying between tabs ----

use la_host::tabs::CopyWhat;

/// Two tabs: a kept one with names, a colour, a hidden channel, a height and a decoder (the
/// source), and the Capture tab with a fresh capture of four channels (the target, shown).
fn source_and_target(dir: &TempDir) -> (Shell, u32, u32) {
    let mut shell = finished_shell(dir, 0b11, 10_000, 1);
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 0,
            name: "SCL".into(),
        },
    );
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "SDA".into(),
        },
    );
    done(
        &mut shell,
        Command::SetChannelColour {
            channel: 1,
            colour: la_host::presentation::Colour::Rgb(1, 2, 3),
        },
    );
    done(
        &mut shell,
        Command::SetChannelHeight {
            channel: 0,
            height: 60,
        },
    );
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: la_decoders::decoders::clocked_bits::ID.to_owned(),
        },
    );
    done(&mut shell, Command::KeepCapture);
    let source = shell.state().tabs[1].id;
    // A fresh capture of four channels, with the default names and no decoder.
    done(&mut shell, Command::ResetPresentation);
    let ids: Vec<u32> = shell
        .state()
        .decoders
        .instances
        .iter()
        .map(|i| i.id)
        .collect();
    for id in ids {
        let _ = shell.apply(Command::RemoveDecoder(id));
        if shell.state().pending_decision.is_some() {
            done(&mut shell, Command::Decide(la_host::Decision::Discard));
        }
    }
    done(
        &mut shell,
        Command::EditConfig(ConfigEdit::Channels(la_devices::ChannelSet::from_u32(
            0b1111,
        ))),
    );
    capture_again(&mut shell, 20_000, 2);
    place_single(&mut shell, 7_000);
    let target = capture_id(&shell);
    (shell, source, target)
}

#[test]
fn copying_channel_settings_matches_channels_by_input_and_leaves_the_rest() {
    let dir = TempDir::new("tabs-copy-channels");
    let (mut shell, source, target) = source_and_target(&dir);
    done(
        &mut shell,
        Command::SaveSessionAs(dir.path().join("t.lasession")),
    );
    common::wait_operation(&mut shell);
    let window = shell.state().window;
    done(
        &mut shell,
        Command::CopyToTab {
            from: source,
            to: target,
            what: CopyWhat::ChannelSettings,
        },
    );
    let state = shell.state();
    assert_eq!(state.shown_tab, target);
    let channel = |i: u8| {
        state
            .presentation
            .channels
            .iter()
            .find(|c| c.index == i)
            .unwrap()
    };
    assert_eq!(channel(0).name, "SCL");
    assert_eq!(channel(0).height, 60);
    assert_eq!(channel(1).name, "SDA");
    assert_eq!(
        channel(1).colour,
        la_host::presentation::Colour::Rgb(1, 2, 3)
    );
    // Channels the source does not have stay as they were.
    assert_eq!(channel(2).name, "");
    assert!(channel(3).visible);
    // Markers, view and samples stay; the tab is now unsaved; no decoder came along.
    assert_eq!(state.markers.list.len(), 1);
    assert_eq!(state.window, window);
    assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), 20_000);
    assert_eq!(state.unsaved, Unsaved::Dirty);
    assert!(state.decoders.instances.is_empty());
}

#[test]
fn copying_decoders_replaces_those_of_the_target() {
    let dir = TempDir::new("tabs-copy-decoders");
    let (mut shell, source, target) = source_and_target(&dir);
    for _ in 0..2 {
        done(
            &mut shell,
            Command::AddDecoder {
                decoder: la_decoders::decoders::clocked_bits::ID.to_owned(),
            },
        );
    }
    done(&mut shell, Command::ShowTab(source));
    let setups: Vec<_> = shell
        .state()
        .decoders
        .instances
        .iter()
        .map(|i| i.setup.clone())
        .collect();
    done(
        &mut shell,
        Command::CopyToTab {
            from: source,
            to: target,
            what: CopyWhat::Decoders,
        },
    );
    let state = shell.state();
    assert_eq!(state.shown_tab, target);
    // The copies are the same setups under the target's next ids and ordinals (research R16).
    let without_numbers = |setup: &la_decoders::setup::Setup| {
        let mut setup = setup.clone();
        setup.instance = 0;
        setup.ordinal = 0;
        setup
    };
    let copied: Vec<_> = state
        .decoders
        .instances
        .iter()
        .map(|i| without_numbers(&i.setup))
        .collect();
    assert_eq!(
        copied,
        setups.iter().map(without_numbers).collect::<Vec<_>>()
    );
    // The names were not copied.
    assert_ne!(state.presentation.channels[0].name, "SCL");
    assert_eq!(state.unsaved, Unsaved::Dirty);
}

#[test]
fn copying_all_settings_does_both_and_copy_onto_itself_is_ignored() {
    let dir = TempDir::new("tabs-copy-all");
    let (mut shell, source, target) = source_and_target(&dir);
    done(
        &mut shell,
        Command::CopyToTab {
            from: source,
            to: target,
            what: CopyWhat::All,
        },
    );
    assert_eq!(shell.state().decoders.instances.len(), 1);
    assert_eq!(shell.state().presentation.channels[1].name, "SDA");
    ignored(
        &mut shell,
        Command::CopyToTab {
            from: target,
            to: target,
            what: CopyWhat::All,
        },
    );
    ignored(
        &mut shell,
        Command::CopyToTab {
            from: 77,
            to: target,
            what: CopyWhat::All,
        },
    );
}

#[test]
fn a_target_out_of_memory_is_read_first_then_changed() {
    let dir = TempDir::new("tabs-copy-unloaded");
    let (a, b) = two_files(&dir);
    let c = dir.path().join("c.lasession");
    std::fs::copy(&b, &c).unwrap();
    let (mut shell, source, _target) = source_and_target(&dir);
    open(&mut shell, &a);
    let a_tab = shell.state().shown_tab;
    open(&mut shell, &b);
    open(&mut shell, &c);
    done(&mut shell, Command::ShowTab(source));
    settle_tabs(&mut shell);
    assert!(
        !shell
            .state()
            .tabs
            .iter()
            .find(|t| t.id == a_tab)
            .unwrap()
            .resident
    );
    done(
        &mut shell,
        Command::CopyToTab {
            from: source,
            to: a_tab,
            what: CopyWhat::ChannelSettings,
        },
    );
    common::wait_operation(&mut shell);
    assert_eq!(shell.state().shown_tab, a_tab);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    assert_eq!(shell.state().presentation.channels[1].name, "SDA");
    assert_eq!(shell.state().unsaved, Unsaved::Dirty);
}

// ---- User story 5: labels ----

#[test]
fn labels_name_the_capture_tab_the_file_or_an_untitled_number_in_the_chosen_language() {
    let dir = TempDir::new("tabs-labels");
    let mut shell = finished_shell(&dir, 0b11, 10_000, 1);
    done(&mut shell, Command::KeepCapture);
    capture_again(&mut shell, 20_000, 2);
    let path = save_as(&mut shell, &dir, "named.lasession");
    let english = shell.state().tabs.clone();
    // The Capture tab is called so; its tooltip is the file it was saved to.
    assert_eq!(english[0].label, "Capture");
    assert_eq!(english[0].tooltip, path.display().to_string());
    // A kept tab without a file is "Untitled 1"; its tooltip has the sample rate and the length.
    assert_eq!(english[1].label, "Untitled 1");
    assert!(english[1].tooltip.contains("MHz"), "{}", english[1].tooltip);
    // A tab with a file shows the file name, whatever the language.
    done(&mut shell, Command::KeepCapture);
    let file_tab = shell
        .state()
        .tabs
        .iter()
        .find(|t| t.kind == TabKind::Kept && t.label == "named.lasession")
        .cloned()
        .expect("the kept tab is named after its file");
    assert_eq!(file_tab.tooltip, path.display().to_string());
    // The next tab without a file is "Untitled 2", and the first keeps its number although the
    // new one is now left of it.
    capture_again(&mut shell, 10_000, 3);
    done(&mut shell, Command::KeepCapture);
    let tabs = shell.state().tabs.clone();
    assert_eq!(tabs[1].label, "Untitled 2");
    assert!(
        tabs.iter()
            .any(|t| t.id == english[1].id && t.label == "Untitled 1")
    );
    // A closed number is given again to the next tab without a file.
    done(&mut shell, Command::ShowTab(english[1].id));
    let outcome = shell.apply(Command::CloseTab(english[1].id));
    assert!(matches!(outcome, Outcome::NeedsDecision(_)), "{outcome:?}");
    done(&mut shell, Command::Decide(la_host::Decision::Discard));
    let capture = capture_id(&shell);
    done(&mut shell, Command::ShowTab(capture));
    capture_again(&mut shell, 10_000, 4);
    done(&mut shell, Command::KeepCapture);
    assert_eq!(shell.state().tabs[1].label, "Untitled 1");

    done(&mut shell, Command::SetLanguage(la_i18n::Language::Uk));
    let ukrainian = shell.state().tabs.clone();
    assert_eq!(ukrainian[0].label, "Захоплення");
    assert_eq!(ukrainian[1].label, "Без імені 1");
    assert!(
        ukrainian[1].tooltip.contains("МГц"),
        "{}",
        ukrainian[1].tooltip
    );
    assert!(
        ukrainian
            .iter()
            .any(|t| t.id == file_tab.id && t.label == "named.lasession")
    );
}

// ---- Feature 027: copying decoders that read virtual channels (research R16) ----

use la_decoders::ChannelRef;
use la_decoders::setup::Source;

fn add_decoder(shell: &mut Shell, decoder: &str) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: decoder.into(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

fn assign(shell: &mut Shell, id: u32, role: &str, channel: ChannelRef) {
    done(
        shell,
        Command::SetDecoderChannel {
            id,
            role: role.into(),
            channel: Some(channel),
        },
    );
}

fn by_decoder<'a>(shell: &'a Shell, decoder: &str) -> &'a la_host::decoders::InstanceView {
    shell
        .state()
        .decoders
        .instances
        .iter()
        .find(|i| i.setup.decoder == decoder)
        .unwrap()
}

/// A kept tab with I2C → expander → SPI reading P0 and P1, and the lane of P0 shown as `SCK`
/// (the source), and the Capture tab with a new capture and no decoder (the target, shown). The
/// Capture tab gave ordinal 1 of each decoder before, so its copies must get ordinal 2.
fn chain_source_and_target(dir: &TempDir) -> (Shell, u32, u32, [u32; 3]) {
    let mut shell = finished_shell(dir, 0b1111, 10_000, 3);
    for (descriptor, create) in la_decoders::testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    let i2c = add_decoder(&mut shell, "i2c");
    let expander = add_decoder(&mut shell, "pcf8574");
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: Source::Instance(i2c),
        },
    );
    let spi = add_decoder(&mut shell, "spi");
    assign(&mut shell, i2c, "scl", ChannelRef::Physical(0));
    assign(&mut shell, i2c, "sda", ChannelRef::Physical(1));
    let p = |channel| ChannelRef::Virtual {
        instance: expander,
        channel,
    };
    assign(&mut shell, spi, "clk", p(0));
    assign(&mut shell, spi, "mosi", p(1));
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 0,
            shown: true,
        },
    );
    done(
        &mut shell,
        Command::EditVirtualLane {
            channel: p(0),
            edit: la_host::presentation::LaneEdit::Rename("SCK".into()),
        },
    );
    done(&mut shell, Command::KeepCapture);
    let source = shell.state().tabs[1].id;
    let ids: Vec<u32> = shell
        .state()
        .decoders
        .instances
        .iter()
        .map(|i| i.id)
        .rev()
        .collect();
    for id in ids {
        let _ = shell.apply(Command::RemoveDecoder(id));
        if shell.state().pending_decision.is_some() {
            done(&mut shell, Command::Decide(la_host::Decision::Discard));
        }
    }
    assert!(shell.state().decoders.instances.is_empty());
    capture_again(&mut shell, 10_000, 3);
    let target = capture_id(&shell);
    (shell, source, target, [i2c, expander, spi])
}

fn check_copied_chain(shell: &Shell, originals: [u32; 3]) {
    let state = shell.state();
    assert_eq!(state.decoders.instances.len(), 3);
    let (i2c, expander, spi) = (
        by_decoder(shell, "i2c"),
        by_decoder(shell, "pcf8574"),
        by_decoder(shell, "spi"),
    );
    // New ids and the next ordinals of the target.
    for copy in [i2c, expander, spi] {
        assert!(!originals.contains(&copy.id), "{}", copy.id);
        assert_eq!(copy.setup.instance, copy.id);
        assert_eq!(copy.setup.ordinal, 2, "{}", copy.setup.decoder);
    }
    // The references point to the copies.
    assert_eq!(expander.setup.source, Source::Instance(i2c.id));
    let p = |channel| ChannelRef::Virtual {
        instance: expander.id,
        channel,
    };
    assert_eq!(spi.setup.channels.get("clk"), Some(&p(0)));
    assert_eq!(spi.setup.channels.get("mosi"), Some(&p(1)));
    assert_eq!(
        shell.channel_identifier(p(0)),
        "pcf8574_2.P0",
        "the identifier uses the new ordinal"
    );
    // The shown lane came along, with its name.
    let lanes = &state.presentation.virtual_lanes;
    assert_eq!(lanes.len(), 1);
    assert_eq!((lanes[0].channel, lanes[0].name.as_str()), (p(0), "SCK"));
}

#[test]
fn copying_decoders_rewrites_virtual_references_and_ordinals_and_copies_their_lanes() {
    let dir = TempDir::new("tabs-copy-chain");
    let (mut shell, source, target, originals) = chain_source_and_target(&dir);
    done(
        &mut shell,
        Command::CopyToTab {
            from: source,
            to: target,
            what: CopyWhat::Decoders,
        },
    );
    assert_eq!(shell.state().shown_tab, target);
    check_copied_chain(&shell, originals);
    // The source is not changed.
    done(&mut shell, Command::ShowTab(source));
    let spi = by_decoder(&shell, "spi");
    assert_eq!(
        spi.setup.channels.get("clk"),
        Some(&ChannelRef::Virtual {
            instance: originals[1],
            channel: 0
        })
    );
    assert_eq!(
        shell.channel_identifier(ChannelRef::Virtual {
            instance: originals[1],
            channel: 0
        }),
        "pcf8574_1.P0"
    );
}

#[test]
fn copying_all_settings_copies_the_chain_the_same_way() {
    let dir = TempDir::new("tabs-copy-chain-all");
    let (mut shell, source, target, originals) = chain_source_and_target(&dir);
    done(
        &mut shell,
        Command::CopyToTab {
            from: source,
            to: target,
            what: CopyWhat::All,
        },
    );
    check_copied_chain(&shell, originals);
}
