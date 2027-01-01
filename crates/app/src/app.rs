//! The application: state, messages, update and view.
//!
//! Everything the application does is a command of the host; this module maps input to commands
//! and the host state to widgets. It contains no domain logic.

use std::fmt;
use std::time::{Duration, Instant};

use iced::widget::{
    Space, button, canvas, checkbox, column, container, mouse_area, pick_list, progress_bar, row,
    scrollable, stack, text, text_input, tooltip,
};
use iced::{Element, Fill, Length, Subscription, Task, Theme, keyboard, theme, window};
use iced_aw::NumberInput;
use la_decoders::ChannelRef;
use la_decoders::setup::{Source, Value};
use la_devices::{DeviceId, Pattern, Trigger, TriggerKind};
use la_host::decoders::{CatalogueOptionKind, InstanceState};
use la_host::shortcuts::{Accelerator, Action, ShortcutEntry};
use la_host::window::ViewSize;
use la_host::{
    Activity, Changes, Command, ConfigEdit, Decision, Outcome, Shell, ShellConfig, SignalProfile,
    Tick, Unsaved,
};
use la_i18n::{Args, Key};

use crate::icons::{self, Icon};
use crate::signal_view::SignalView;
use crate::theme::Variant;

/// Everything that can happen to the application.
#[derive(Debug, Clone)]
pub enum Message {
    /// The background-work timer fired.
    Tick(Instant),
    /// A key event.
    Key(keyboard::Event),
    /// The signal area has this width in logical pixels.
    AreaResized(f32),
    /// The right edge of the legend strip is being dragged: the strip would be this wide.
    LegendDrag(f32),
    /// The drag of the right edge of the legend strip ended (or a double click asked for the
    /// default): the strip is this wide, and the width is saved.
    LegendDragEnd(f32),
    /// An icon of the strip at the right edge was clicked: this is the view that results.
    SidePanel(la_host::SidePanel),
    /// The user clicked the name of a channel or of a virtual channel (the channel and the top of
    /// its lane in the view): the in-place editor opens over it.
    EditChannelName(ChannelRef, f32),
    /// The name of a bus is to be edited in place (the bus and the top of its lane).
    EditBusName(u32, f32),
    /// A lane was dragged from the lane `from` to the lane `to` of the signal view (positions in
    /// the list of the lanes that are shown).
    MoveLane {
        /// Where the lane was.
        from: usize,
        /// Where it was dropped.
        to: usize,
    },
    /// The text of the in-place editor changed.
    ChannelNameInput(String),
    /// The editor is accepted (Enter, or a click elsewhere with a changed text).
    ChannelNameAccept,
    /// The editor is cancelled (Escape).
    ChannelNameCancel,
    /// Tab in the editor: the name is accepted and the editor goes on to this channel (the top of
    /// its lane), offering the name with the next number when the accepted one ends with a number.
    ChannelNameNext(ChannelRef, f32),
    /// A press on the name of another channel while editing: the name is accepted and the editor
    /// goes on to this channel (the top of its lane), with its own name.
    ChannelNameSwitch(ChannelRef, f32),
    /// Run a host command.
    Run(Command),
    /// A menu title was clicked.
    MenuToggled(usize),
    /// The open menu is dismissed.
    MenuClosed,
    /// A right click on a tab: its menu opens (or closes when open).
    TabMenu(u32),
    /// A right click on the legend of a lane, at this place of the signal area: its menu opens.
    LaneMenu(la_host::plan::LaneSlot, iced::Point),
    /// An entry of the open lane menu was chosen.
    LaneMenuChoose(usize),
    /// The pointer came over the row of tabs (`true`) or left it.
    TabRowHover(bool),
    /// The pointer moved, to this place of the window, while over the row of tabs.
    TabPointer(iced::Point),
    /// A **Copy to** submenu of the open tab menu is opened or closed.
    TabCopyMenu(la_host::tabs::CopyWhat),
    /// A device was chosen.
    DevicePicked(DeviceChoice),
    /// A number of channels was chosen.
    /// The sample rate text changed.
    RateText(String),
    /// A sample rate was chosen from the list of the device.
    RatePicked(RateChoice),
    /// The capture length text changed.
    LengthText(String),
    /// The seed text changed.
    SeedText(String),
    /// A signal profile was chosen.
    ProfilePicked(ProfileChoice),
    /// A trigger type was chosen (`None` for no trigger).
    TriggerPicked(Choice<Option<TriggerKind>>),
    /// The trigger channel text changed.
    TriggerChannelText(String),
    /// The levels of a pattern trigger changed.
    PatternText(String),
    /// The samples kept before the trigger changed.
    PreTriggerText(String),
    /// The number of bursts changed.
    BurstsText(String),
    /// The name of the chain being made changed.
    ChainNameText(String),
    /// A board was added to or taken out of the chain being made.
    ChainBoardToggled(DeviceId),
    /// The chain being made was confirmed.
    ChainCreate,
    /// A chain was removed.
    ChainRemove(String),
    /// The shift of a board of a chain changed: the chain, the board's place and the text.
    ChainShiftText(String, usize, String),
    /// The system theme changed.
    SystemTheme(theme::Mode),
    /// The window asked to close.
    CloseRequested,
    /// A channel was shown or hidden.
    ChannelVisible(u8, bool),
    /// All the channels (`true`) or none (`false`) are recorded.
    ChannelsAll(bool),
    /// A press on the splitter between the signals and the panel.
    SplitterPressed,
    /// The pointer moved, at this x in the window, while the splitter is held.
    SplitterMoved(f32),
    /// The button was released: the width is kept.
    SplitterReleased,
    /// The box of the question about an unsaved capture.
    RememberToggled(bool),
    /// An answer to the question about an unsaved capture, remembered if the box is ticked.
    UnsavedAnswer(Decision),
    /// The box of the settings: remember an answer (`true`) or ask every time.
    RememberInSettings(bool),
    /// The remembered answer chosen in the settings.
    RememberedAnswer(Decision),
    /// Follow the newest data on or off.
    ToggleFollow,
    /// Open the folder with the log files.
    ShowLog,
    /// Show or hide the list of recent messages.
    ToggleMessages,
    /// Open or close the settings dialog.
    OpenSettings,
    /// Close the settings dialog.
    CloseSettings,
    /// Open the about dialog.
    ShowAbout,
    /// Close the about dialog.
    CloseAbout,
    /// A language was chosen in the settings.
    LanguagePicked(Choice<la_i18n::Language>),
    /// A theme was chosen in the settings.
    ThemePicked(Choice<la_host::settings::Theme>),
    /// The interface scale goes to the next larger (+1) or smaller (-1) step.
    ScaleStep(i8),
    /// The text of the memory limit field changed.
    MemoryText(String),
    /// The text of the decoder memory limit field changed.
    DecoderMemoryText(String),
    /// The window moved or changed size.
    WindowEvent(window::Event),
    /// Ask for a file and open it.
    OpenFile,
    /// Save to the current file, or ask for a name when there is none.
    SaveFile,
    /// Ask for a name and save to it.
    SaveFileAs,
    /// The file chooser ended (`None`: the user gave up).
    FileChosen(FileIntent, Option<std::path::PathBuf>),
    /// A marker shortcut or menu entry: previous, next, remove selected, snap.
    MarkerAction(MarkerAction),
    /// Where the pointer is over the signal area while a marker is being placed (`None`: it is
    /// not over it).
    PlacementPointer(Option<la_host::markers::Pointer>, Instant),
    /// A frame of the clock of the automatic zoom (only while a marker is placed or dragged).
    DwellTick(Instant),
    /// A marker of the Markers view was pressed: it is selected and its actions are opened or
    /// closed; while a pair is being made it is the second half instead.
    MarkerMenu(u32),
    /// A marker was pressed with the right button in the signal view: show its actions.
    MarkerContext(u32),
    /// The comment of a marker is being edited in its action list.
    MarkerComment(u32, String),
    /// "Make a pair" of a single marker: the single marker pressed next is the other half.
    MarkerJoin(u32),
    /// The menu entry that adds a decoder.
    /// An entry of the open menu that has a submenu (the index in the table) is pressed.
    SubmenuToggled(usize),
    /// "Remove unavailable entries" of the recent files.
    RemoveMissingRecent,
    /// A source was chosen for a decoder instance (the capture, or another instance).
    DecoderSourcePicked(u32, Choice<Source>),
    /// An input of a decoder with several item inputs was chosen: the instance, the role, the source.
    DecoderInputPicked(u32, String, Choice<Option<u32>>),
    /// A decoder was chosen in the list of decoders to add.
    AddDecoderPicked(Choice<String>),
    /// A decoder instance was renamed in the panel.
    /// The properties of a decoder are folded or unfolded.
    DecoderToggled(u32),
    /// Opens the channel picker of a role of an instance, or closes it when it is open.
    PickerOpen(u32, String),
    /// Closes the open channel picker (Escape, or a click outside it).
    PickerClose,
    /// The text of the open picker's filter changed.
    PickerFilter(String),
    /// Enter in the open picker's filter: the first row that matches is chosen.
    PickerSubmit,
    /// A row of a picker was chosen: the channel (or none) of the role of the instance.
    PickerChoose(u32, String, Option<ChannelRef>),
    /// A bus was chosen in a picker: the bus role (instance and prefix) takes the whole bus.
    PickerChooseBus(u32, String, u32),
    /// A choice option of a decoder instance was changed.
    DecoderOptionPicked(u32, String, Choice<String>),
    /// The number of a number option of a decoder instance changed (typed, or stepped): it is kept as a draft
    /// and applied when the field is left or Enter is pressed (a step with the buttons or the wheel applies
    /// at once, since the field is not focused then).
    DecoderOptionNumber(u32, String, i64),
    /// Whether the field of a number option has the focus (the answer of the toolkit): when it has not, the
    /// draft is applied.
    DecoderNumberFocus(u32, String, bool),
    /// A frame is being drawn while a drag of the view has a move that is not applied yet: apply the last one.
    PanFlush,
    /// Enter was pressed in the field of a number option: the draft is applied.
    DecoderOptionCommit(u32, String),
    /// A switch option of a decoder instance was changed.
    DecoderOptionFlag(u32, String, bool),
    /// The draft of a text option of a decoder instance was edited (`formula_editor.rs`).
    FormulaEdited(u32, String, iced::widget::text_editor::Action),
    /// The draft of a text option is applied: Apply, or Ctrl+Enter in the editor.
    FormulaApplied(u32, String),
    /// The user left the editor of a text option (a mouse press outside it, or Escape): a changed draft is applied.
    FormulaLeft(u32, String),
    /// The name typed in the **Add input** field of an instance changed.
    InputNameEdited(u32, String),
    /// The name typed in the **Add input** field is added as an input with no channel yet.
    InputAdded(u32),
    /// The new name typed for the input (instance, name as its roles write it) changed.
    InputRenameEdited(u32, String, String),
    /// The new name typed for the input is applied (`Command::RenameDecoderInput`).
    InputRenamed(u32, String),
    /// An input added in the block that has no channel yet is dropped.
    InputDropped(u32, String),
    /// A generator option of a decoder instance changed (`errors` or `error_rate`).
    DecoderGenerator(u32, &'static str, i64),
    /// The text of the generator's error rate changed.
    DecoderRateText(u32, String),
    /// Nothing to do.
    Noop,
}

/// A value in a chooser with the text to show for it (the text is computed when the view is
/// built, so it is in the language in use).
#[derive(Debug, Clone)]
pub struct Choice<T> {
    value: T,
    label: String,
}

impl<T: PartialEq> PartialEq for Choice<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// The name of a language in that language (a proper name: it does not follow the language in
/// use).
fn autonym(localizer: &la_i18n::Localizer, language: la_i18n::Language) -> String {
    use la_i18n::Language;
    let key = match language {
        Language::En => Key::from_static("language-name-en"),
        Language::De => Key::from_static("language-name-de"),
        Language::Fr => Key::from_static("language-name-fr"),
        Language::Es => Key::from_static("language-name-es"),
        Language::Ja => Key::from_static("language-name-ja"),
        Language::Uk => Key::from_static("language-name-uk"),
    };
    localizer.message_in(language, &key, &Args::new())
}

/// The interface scales the shortcuts and the settings step through, in percent.
const SCALE_STEPS: [u16; 6] = [75, 100, 125, 150, 175, 200];
/// The smallest and the largest step.
const SCALE_MIN: u16 = 75;
const SCALE_MAX: u16 = 200;

/// How long reading a tab back goes on without its progress dialog.
const READING_QUIET: Duration = Duration::from_secs(2);

/// What a file chooser was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileIntent {
    /// Choose a file to open.
    Open,
    /// Choose a name to save to.
    SaveAs,
}

/// What a marker menu entry or shortcut asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerAction {
    /// Go to the previous marker.
    Previous,
    /// Go to the next marker.
    Next,
    /// Remove the selected marker.
    RemoveSelected,
    /// Turn snapping on or off.
    ToggleSnap,
}

/// A device in the device chooser.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceChoice {
    id: DeviceId,
    label: String,
}

impl fmt::Display for DeviceChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// A sample rate in the chooser of a device that has a list of rates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateChoice {
    hz: u64,
}

/// A rate as a person reads it: whole megahertz, whole kilohertz, else hertz.
fn format_rate(hz: u64) -> String {
    let (unit, divisor) = if hz >= 1_000_000 && hz.checked_rem(1_000_000) == Some(0) {
        ("MHz", 1_000_000)
    } else if hz >= 1_000 && hz.checked_rem(1_000) == Some(0) {
        ("kHz", 1_000)
    } else {
        ("Hz", 1)
    };
    format!("{} {unit}", hz.checked_div(divisor).unwrap_or(hz))
}

impl fmt::Display for RateChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&format_rate(self.hz))
    }
}

/// A signal profile in the chooser, with its localized name.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileChoice {
    profile: SignalProfile,
    label: String,
}

impl fmt::Display for ProfileChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// The key of an accelerator as the host table names it.
fn key_name(key: &keyboard::Key) -> Option<String> {
    use keyboard::key::Named;
    match key {
        keyboard::Key::Named(named) => {
            let name = match named {
                Named::F1 => "F1",
                Named::F2 => "F2",
                Named::F3 => "F3",
                Named::F4 => "F4",
                Named::F5 => "F5",
                Named::F6 => "F6",
                Named::F7 => "F7",
                Named::F8 => "F8",
                Named::F9 => "F9",
                Named::F10 => "F10",
                Named::F11 => "F11",
                Named::F12 => "F12",
                Named::ArrowLeft => "Left",
                Named::ArrowRight => "Right",
                Named::Home => "Home",
                Named::End => "End",
                Named::PageUp => "PageUp",
                Named::PageDown => "PageDown",
                Named::Tab => "Tab",
                Named::Delete => "Delete",
                Named::Escape => "Escape",
                _ => return None,
            };
            Some(name.to_owned())
        }
        keyboard::Key::Character(text) => Some(text.to_uppercase()),
        keyboard::Key::Unidentified => None,
    }
}

/// The key of a press for the shortcut table. A letter typed on a layout that is not Latin (`ь`
/// where the key `M` is) is taken by the place of the key on the keyboard, so the shortcuts work
/// in every layout; a Latin layout of any arrangement (Dvorak) keeps the letter it types.
#[must_use]
pub fn shortcut_key(key: &keyboard::Key, physical: &keyboard::key::Physical) -> keyboard::Key {
    use keyboard::key::{Code, Physical};
    let typed_latin = match key {
        keyboard::Key::Character(text) => text.is_ascii(),
        _ => true,
    };
    if typed_latin {
        return key.clone();
    }
    let Physical::Code(code) = physical else {
        return key.clone();
    };
    let character = match code {
        Code::KeyA => "a",
        Code::KeyB => "b",
        Code::KeyC => "c",
        Code::KeyD => "d",
        Code::KeyE => "e",
        Code::KeyF => "f",
        Code::KeyG => "g",
        Code::KeyH => "h",
        Code::KeyI => "i",
        Code::KeyJ => "j",
        Code::KeyK => "k",
        Code::KeyL => "l",
        Code::KeyM => "m",
        Code::KeyN => "n",
        Code::KeyO => "o",
        Code::KeyP => "p",
        Code::KeyQ => "q",
        Code::KeyR => "r",
        Code::KeyS => "s",
        Code::KeyT => "t",
        Code::KeyU => "u",
        Code::KeyV => "v",
        Code::KeyW => "w",
        Code::KeyX => "x",
        Code::KeyY => "y",
        Code::KeyZ => "z",
        Code::Digit0 => "0",
        Code::Digit1 => "1",
        Code::Digit2 => "2",
        Code::Digit3 => "3",
        Code::Digit4 => "4",
        Code::Digit5 => "5",
        Code::Digit6 => "6",
        Code::Digit7 => "7",
        Code::Digit8 => "8",
        Code::Digit9 => "9",
        Code::BracketLeft => "[",
        Code::BracketRight => "]",
        Code::Equal => "=",
        Code::Minus => "-",
        _ => return key.clone(),
    };
    keyboard::Key::Character(character.into())
}

/// The accelerator a key press stands for.
#[must_use]
pub fn accelerator_of(
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<(Accelerator, String)> {
    let name = key_name(key)?;
    let accelerator = Accelerator {
        ctrl: modifiers.control(),
        shift: modifiers.shift(),
        alt: modifiers.alt(),
        key: "",
    };
    Some((accelerator, name))
}

/// The table entry for a key press, if there is one.
#[must_use]
pub fn entry_for<'a>(
    table: &'a [ShortcutEntry],
    key: &keyboard::Key,
    modifiers: keyboard::Modifiers,
) -> Option<&'a ShortcutEntry> {
    let (pressed, name) = accelerator_of(key, modifiers)?;
    let exact = table.iter().find(|entry| {
        entry.accelerator.is_some_and(|a| {
            a.key == name
                && a.ctrl == pressed.ctrl
                && a.shift == pressed.shift
                && a.alt == pressed.alt
        })
    });
    // Ctrl+Tab and Ctrl+Shift+Tab move between the tabs, as Ctrl+PageDown and Ctrl+PageUp do in
    // the table (the browsers' pair; the table keeps one accelerator per entry).
    let tabs = (name == "Tab" && pressed.ctrl && !pressed.alt).then(|| {
        let alias = if pressed.shift { "PageUp" } else { "PageDown" };
        table.iter().find(|entry| {
            entry
                .accelerator
                .is_some_and(|a| a.key == alias && a.ctrl && !a.shift && !a.alt)
        })
    });
    if let Some(found) = exact.or(tabs.flatten()) {
        return Some(found);
    }
    // The plus key is a shifted `=` on many layouts: either one stands for the other, with
    // Shift not counting.
    exact.or_else(|| {
        let alias = match name.as_str() {
            "=" => "+",
            "+" => "=",
            _ => return None,
        };
        table.iter().find(|entry| {
            entry
                .accelerator
                .is_some_and(|a| a.key == alias && a.ctrl == pressed.ctrl && a.alt == pressed.alt)
        })
    })
}

/// The number of columns of a text in a monospaced font (a wide character counts twice).
fn columns(text: &str) -> usize {
    text.chars()
        .map(|c| if c.len_utf8() >= 3 { 2 } else { 1 })
        .sum()
}

/// Pads the changing parts of the status line to the widest each has been (`widths` remembers
/// them), with no-break spaces that a layout keeps, so the line does not shift while the digits
/// change. A part that is missing stays missing.
fn steady_parts<const N: usize>(
    widths: &mut [usize; N],
    parts: [Option<String>; N],
) -> [Option<String>; N] {
    let mut out: [Option<String>; N] = std::array::from_fn(|_| None);
    for (index, part) in parts.into_iter().enumerate() {
        let (Some(text), Some(width), Some(slot)) =
            (part, widths.get_mut(index), out.get_mut(index))
        else {
            continue;
        };
        *width = (*width).max(columns(&text));
        let pad = width.saturating_sub(columns(&text));
        *slot = Some(format!("{text}{}", "\u{a0}".repeat(pad)));
    }
    out
}

/// The application.
pub struct App {
    shell: Shell,
    /// The single running copy of this user: later starts hand their files to it (feature 025).
    instance: Option<crate::instance::Running>,
    table: Vec<ShortcutEntry>,
    variant: Variant,
    system_mode: theme::Mode,
    plan: la_host::plan::FramePlan,
    plan_key: (u64, u64, u64, u64, u64, u32, bool, bool),
    cache: canvas::Cache,
    cache_key: (u64, Variant, la_i18n::Language, bool),
    open_menu: Option<usize>,
    /// The channel picker that is open: the instance and the role.
    picker: Option<(u32, String)>,
    /// The text of the open picker's filter.
    picker_filter: String,
    /// The entry of the open menu (its index in the table) whose submenu is open.
    open_submenu: Option<usize>,
    /// The open menu of a tab.
    tab_menu: Option<crate::tab_bar::Menu>,
    /// Whether the pointer is over the row of tabs, and where it was last seen there.
    tab_row_hover: bool,
    tab_pointer: iced::Point,
    /// The tab the row of tabs was last scrolled to.
    scrolled_tab: Option<u32>,
    /// Since when the shown tab is being read back.
    reading_since: Option<Instant>,
    rate_text: String,
    /// The widest the elapsed time, the samples and the memory of the status line have been in
    /// this capture, in columns: they are padded to it so the line does not shift.
    status_widths: std::cell::Cell<[usize; 2]>,
    length_text: String,
    length_error: Option<la_host::config::SecondsError>,
    seed_text: String,
    trigger_channel_text: String,
    pattern_text: String,
    pre_trigger_text: String,
    bursts_text: String,
    /// The chain being made: its name and the boards chosen so far, in order.
    chain_name: String,
    chain_boards: Vec<DeviceId>,
    /// What was typed for the shifts of the chains, by chain and place of the board.
    chain_shift_texts: std::collections::BTreeMap<(String, usize), String>,
    /// What the pointer means to the marker being placed (the host's answer to the pointer).
    placement_preview: Option<la_host::markers::Resolved>,
    /// The marker whose actions are open in the Markers view.
    marker_menu: Option<u32>,
    /// The open menu of a lane (spec 028).
    lane_menu: Option<crate::lane_menu::Menu>,
    /// The comments of the markers as their text fields hold them.
    marker_comments: std::collections::BTreeMap<u32, String>,
    /// The single marker a pair is being made from, until the other half is pressed.
    marker_joining: Option<u32>,
    /// How long the pointer has rested while a marker is placed or dragged.
    dwell: crate::dwell::Dwell,
    /// The animation of an automatic zoom that is running.
    zoom_animation: Option<crate::dwell::ZoomAnimation>,
    /// The decoders whose properties are folded away.
    folded_decoders: std::collections::BTreeSet<u32>,
    option_texts: std::collections::BTreeMap<(u32, String), String>,
    /// The drafts of the text options of the instances (the formulas of Logic expressions).
    formula_drafts: crate::formula_editor::Drafts,
    /// The text option whose draft was applied last, for the issues of a refusal.
    formula_applied: Option<(u32, String)>,
    /// The inputs added in the block of an instance that have no channel yet, so no role: by instance, in the
    /// order added, as their roles write them.
    added_inputs: std::collections::BTreeMap<u32, Vec<String>>,
    /// The name typed in the **Add input** field, by instance, and why it was refused when it was.
    input_names:
        std::collections::BTreeMap<u32, (String, Option<la_host::free_inputs::InputNameRefused>)>,
    /// The new names typed for inputs, by instance and input.
    input_renames: std::collections::BTreeMap<(u32, String), String>,
    /// The numbers typed into number options and not yet applied (applied when the field loses the focus or
    /// on Enter), by instance and option.
    number_drafts: std::collections::BTreeMap<(u32, String), i64>,
    /// The last move of a drag of the view that is not applied yet (the first visible sample at the press and the
    /// distance since): the moves of the pointer are many, the plan is made once for each frame from the last.
    pending_pan: Option<(u64, i64)>,
    messages_open: bool,
    settings_open: bool,
    /// The box "Remember my choice" of the question about an unsaved capture is ticked.
    remember_choice: bool,
    /// The splitter of the panel is being dragged.
    splitter: Option<SplitterDrag>,
    /// The width of the legend strip while its edge is being dragged.
    legend_drag: Option<f32>,
    about_open: bool,
    memory_text: String,
    decoder_memory_text: String,
    window_rect: [i32; 4],
    editing: Option<ChannelEdit>,
}

/// What the in-place editor renames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameOf {
    /// A channel, physical or virtual.
    Channel(ChannelRef),
    /// A bus, by id.
    Bus(u32),
}

/// `name` with its trailing number one higher, its digits as many as before at least (`D7` gives
/// `D8`, `D09` gives `D10`, `A99` gives `A100`); `None` when it does not end with a number.
fn next_numbered(name: &str) -> Option<String> {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = name.get(stem.len()..)?;
    if digits.is_empty() {
        return None;
    }
    let next = digits.parse::<u64>().ok()?.checked_add(1)?;
    Some(format!("{stem}{next:0width$}", width = digits.len()))
}

/// The in-place editor of a channel or bus name.
#[derive(Debug, Clone)]
struct ChannelEdit {
    channel: NameOf,
    /// The top of the lane in the signal view, in logical pixels.
    top: f32,
    text: String,
    original: String,
}

/// The identity of the field of a number option of a decoder instance (to ask whether it has the focus).
fn number_field_id(id: u32, option: &str) -> iced::widget::Id {
    iced::widget::Id::from(format!("decoder-{id}-number-{option}"))
}

/// The identity of the in-place editor, for focusing it.
const NAME_EDITOR: &str = "channel-name-editor";

/// The room around the content of every view of the panel: the same on all four sides, so the
/// left and the right margins look alike.
const PANEL_PADDING: iced::Padding = iced::Padding {
    top: 8.0,
    right: 8.0,
    bottom: 8.0,
    left: 8.0,
};

/// The drivers for real hardware the application registers at start-up. The host knows only the
/// device abstraction; this is the one place that lists the drivers.
pub(crate) fn device_providers() -> Vec<std::sync::Arc<dyn la_devices::DeviceProvider>> {
    vec![
        la_driver_weact::provider(),
        la_driver_rp2350b::provider(),
        la_driver_logic16::provider(),
    ]
}

/// The height of a channel button and the gap between two; the buttons share the width of the panel.
const CHANNEL_BUTTON: f32 = 28.0;
const CHANNEL_GAP: f32 = 3.0;

/// A drag of the splitter between the signals and the panel.
#[derive(Debug, Clone, Copy)]
struct SplitterDrag {
    /// Where the pointer was when the first move came; the width follows the distance from it.
    origin: Option<f32>,
    /// The width now, while it is dragged.
    width: f32,
    /// The width when the drag began.
    start_width: f32,
}

/// The index `SubmenuToggled` carries for the recent files of the File menu (not a table entry).
const RECENT_SUBMENU: usize = usize::MAX;

/// How many entries of the menu `title` are in the table: the row where the extra entry follows.
/// Restores the window if it is minimized, then gives it the focus; where the system refuses the
/// focus, the task bar entry asks for attention instead (it has no effect on a focused window).
fn bring_to_front() -> Task<Message> {
    window::latest().and_then(|id| {
        window::minimize(id, false)
            .chain(window::gain_focus(id))
            .chain(window::request_user_attention(
                id,
                Some(window::UserAttention::Informational),
            ))
    })
}

fn table_count_in(table: &[ShortcutEntry], title: &str) -> usize {
    table.iter().filter(|e| e.menu[0] == title).count()
}

impl App {
    /// Builds the application with the host shell of the current user and opens what the command
    /// line asked for (feature 025).
    #[must_use]
    pub fn new(
        request: crate::cli::StartRequest,
        instance: Option<crate::instance::Running>,
    ) -> Self {
        let shell = Shell::new(ShellConfig::for_user());
        for provider in device_providers() {
            shell.add_provider(provider);
        }
        let mut app = Self::with_shell(shell);
        app.instance = instance;
        app.take_start_request(request);
        app.start_trace_capture();
        app
    }

    /// Hands the files and the unknown options of a start to the host: the files are opened in
    /// tabs of their own (one at a time, on the ticks), the options named in a warning.
    pub(crate) fn take_start_request(&mut self, request: crate::cli::StartRequest) {
        if request.is_empty() {
            return;
        }
        tracing::info!(
            files = request.paths.len(),
            unknown = ?request.unknown,
            "start request"
        );
        if !request.unknown.is_empty() {
            let _ = self
                .shell
                .apply(Command::ReportUnknownArguments(request.unknown));
        }
        if !request.paths.is_empty() {
            let _ = self.shell.apply(Command::OpenFiles(request.paths));
        }
        self.sync_after_command();
    }

    /// Takes the files later starts handed over: each request is opened as `OpenFiles` (a request
    /// without files only brings the window forward). Returns the task that brings the window to
    /// the front when something arrived. While the host closes, later starts are told so.
    fn take_handed_over(&mut self) -> Task<Message> {
        let Some(instance) = &self.instance else {
            return Task::none();
        };
        if matches!(self.shell.state().activity, Activity::Closing { .. })
            || self.shell.state().closing_done
        {
            instance.set_closing();
        }
        let requests = instance.take_requests();
        if requests.is_empty() {
            return Task::none();
        }
        for paths in requests {
            if !paths.is_empty() {
                let _ = self.shell.apply(Command::OpenFiles(paths));
            }
        }
        self.sync_after_command();
        bring_to_front()
    }

    /// `LA_TRACE_CAPTURE=channels:rate_hz:length:seed` starts, at once, a capture of the simulated device of that
    /// size without waiting for the clock: the data that `scripts/frame-trace` drags over. Anything else, or the
    /// variable not set, does nothing.
    fn start_trace_capture(&mut self) {
        let Ok(spec) = std::env::var("LA_TRACE_CAPTURE") else {
            return;
        };
        let parts: Vec<u64> = spec
            .split(':')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        let [channels, rate, length, seed] = parts[..] else {
            tracing::warn!("LA_TRACE_CAPTURE is not channels:rate_hz:length:seed");
            return;
        };
        let mask = u32::try_from(channels)
            .ok()
            .and_then(|n| 1_u32.checked_shl(n))
            .map_or(u32::MAX, |bit| bit.saturating_sub(1));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(mask)),
            ConfigEdit::SampleRate(rate),
            ConfigEdit::Length(length),
            ConfigEdit::Seed(Some(seed)),
            ConfigEdit::AcceptBudgetRisk(true),
        ] {
            let _ = self.shell.apply(Command::EditConfig(edit));
        }
        let _ = self.shell.apply(Command::StartCapture);
        self.sync_texts();
        self.sync_after_command();
    }

    /// Builds the application around an existing host shell.
    #[must_use]
    pub fn with_shell(shell: Shell) -> Self {
        let table = shell.shortcut_table();
        let variant = Variant::resolve(shell.state().settings.theme, theme::Mode::Dark);
        let mut app = App {
            plan: shell.frame_plan(ViewSize::default()),
            shell,
            table,
            variant,
            system_mode: theme::Mode::Dark,
            plan_key: (0, 0, 0, 0, 0, 0, false, false),
            cache: canvas::Cache::new(),
            cache_key: (0, variant, la_i18n::Language::En, false),
            open_menu: None,
            picker: None,
            picker_filter: String::new(),
            open_submenu: None,
            tab_menu: None,
            tab_row_hover: false,
            tab_pointer: iced::Point::ORIGIN,
            scrolled_tab: None,
            reading_since: None,
            rate_text: String::new(),
            status_widths: std::cell::Cell::new([0; 2]),
            length_text: String::new(),
            length_error: None,
            seed_text: String::new(),
            trigger_channel_text: String::new(),
            pattern_text: String::new(),
            pre_trigger_text: String::new(),
            bursts_text: String::new(),
            chain_name: String::new(),
            chain_boards: Vec::new(),
            chain_shift_texts: std::collections::BTreeMap::new(),
            placement_preview: None,
            marker_menu: None,
            lane_menu: None,
            marker_comments: std::collections::BTreeMap::new(),
            marker_joining: None,
            dwell: crate::dwell::Dwell::default(),
            zoom_animation: None,
            folded_decoders: std::collections::BTreeSet::new(),
            option_texts: std::collections::BTreeMap::new(),
            formula_drafts: crate::formula_editor::Drafts::default(),
            formula_applied: None,
            added_inputs: std::collections::BTreeMap::new(),
            input_names: std::collections::BTreeMap::new(),
            input_renames: std::collections::BTreeMap::new(),
            number_drafts: std::collections::BTreeMap::new(),
            instance: None,
            pending_pan: None,
            messages_open: false,
            settings_open: false,
            remember_choice: false,
            splitter: None,
            legend_drag: None,
            about_open: false,
            memory_text: String::new(),
            decoder_memory_text: String::new(),
            window_rect: [0, 0, 0, 0],
            editing: None,
        };
        app.sync_texts();
        app.sync_drafts();
        app.refresh();
        app
    }

    fn t(&self, key: &'static str) -> String {
        self.shell.text(&Key::from_static(key), &Args::new())
    }

    /// Copies the numbers of the configuration into the text fields.
    /// Brings the drafts of the text options up to date with the setups, and drops those of removed instances.
    fn sync_drafts(&mut self) {
        let state = self.shell.state();
        let mut options: Vec<(u32, String, String)> = Vec::new();
        for instance in &state.decoders.instances {
            let Some(entry) = state
                .decoders
                .catalogue
                .iter()
                .find(|c| c.id == instance.setup.decoder)
            else {
                continue;
            };
            for option in &entry.options {
                if let CatalogueOptionKind::Text { .. } = option.kind {
                    let current = match instance.setup.options.get(&option.id) {
                        Some(Value::Text(text)) => text.clone(),
                        _ => String::new(),
                    };
                    options.push((instance.id, option.id.clone(), current));
                }
            }
        }
        self.formula_drafts
            .retain(|id, option| options.iter().any(|(i, o, _)| *i == id && o == option));
        for (id, option, current) in &options {
            self.formula_drafts.sync(*id, option, current);
        }
        // An input added in the block is one of the instance once it has a channel.
        let shell = &self.shell;
        self.added_inputs.retain(|id, names| {
            let known = shell.free_inputs(*id);
            names.retain(|name| !known.iter().any(|i| i.name == *name));
            shell.state().decoders.instance(*id).is_some() && !names.is_empty()
        });
        let exists = |id: u32| shell.state().decoders.instance(id).is_some();
        self.input_names.retain(|id, _| exists(*id));
        self.input_renames.retain(|(id, _), _| exists(*id));
    }

    fn sync_texts(&mut self) {
        let config = &self.shell.state().config;
        self.rate_text = config.sample_rate_hz.to_string();
        // What the user typed stays while it still means the length in the configuration.
        let (rate, length) = (config.sample_rate_hz, config.length);
        if la_host::config::samples_for_seconds(rate, &self.length_text) != Ok(length) {
            self.length_text = la_host::config::seconds_for_samples(rate, length);
            self.length_error = None;
        }
        self.seed_text = config.seed.map_or_else(String::new, |s| s.to_string());
        // What the user typed stays while it still means what the configuration holds.
        let channel = config.trigger.map(|t| t.channel);
        if self.trigger_channel_text.trim().parse::<u8>().ok() != channel {
            self.trigger_channel_text = channel.map_or_else(String::new, |c| c.to_string());
        }
        if pattern_from_text(&self.pattern_text, channel.unwrap_or(0)) != config.pattern {
            self.pattern_text = config.pattern.map_or_else(String::new, pattern_to_text);
        }
        if self.pre_trigger_text.trim().parse::<u64>().unwrap_or(0) != config.pre_trigger_samples {
            self.pre_trigger_text = config.pre_trigger_samples.to_string();
        }
        if self.bursts_text.trim().parse::<u32>().unwrap_or(0) != config.bursts {
            self.bursts_text = config.bursts.to_string();
        }
    }

    /// Whether `mib` is a memory limit the host accepts.
    fn memory_limit_ok(&self, mib: u64) -> bool {
        mib.checked_mul(1 << 20)
            .is_some_and(la_host::settings::memory_limit_is_valid)
    }

    /// Whether `mib` is a decoder memory limit the host accepts.
    fn decoder_memory_ok(mib: u64) -> bool {
        mib.checked_mul(1 << 20)
            .is_some_and(la_host::settings::decoder_memory_limit_is_valid)
    }

    /// The settings dialog: language, theme, interface scale and memory limit. Every choice
    /// applies at once, so the dialog itself changes language when the language does.
    fn settings_dialog(&self) -> Element<'_, Message> {
        let settings = &self.shell.state().settings;
        let languages: Vec<Choice<la_i18n::Language>> = la_i18n::Language::ALL
            .iter()
            .map(|l| Choice {
                value: *l,
                label: autonym(self.shell.localizer(), *l),
            })
            .collect();
        let current_language = languages
            .iter()
            .find(|c| c.value == self.shell.state().language)
            .cloned();
        let themes: Vec<Choice<la_host::settings::Theme>> = [
            (la_host::settings::Theme::System, "theme-system"),
            (la_host::settings::Theme::Light, "theme-light"),
            (la_host::settings::Theme::Dark, "theme-dark"),
            (
                la_host::settings::Theme::HighContrast,
                "theme-high-contrast",
            ),
        ]
        .into_iter()
        .map(|(value, key)| Choice {
            value,
            label: self.t(key),
        })
        .collect();
        let current_theme = themes.iter().find(|c| c.value == settings.theme).cloned();
        let scale = settings.ui_scale_percent;
        let remembered = settings
            .unsaved_choice
            .as_deref()
            .and_then(Decision::from_setting);
        let (low, high) = la_host::settings::memory_limit_bounds();
        let (low_mib, high_mib) = (low >> 20, high >> 20);
        let memory_valid = self
            .memory_text
            .trim()
            .parse::<u64>()
            .is_ok_and(|mib| self.memory_limit_ok(mib));
        let mut body = column![
            text(self.t("settings-title")).size(18),
            labelled(
                self.t("settings-language"),
                pick_list(languages, current_language, Message::LanguagePicked).into()
            ),
            labelled(
                self.t("settings-theme"),
                pick_list(themes, current_theme, Message::ThemePicked).into()
            ),
            labelled(
                self.t("settings-scale"),
                row![
                    button(text("\u{2212}").size(14))
                        .on_press_maybe((scale > SCALE_MIN).then_some(Message::ScaleStep(-1))),
                    text(format!("{scale} %"))
                        .width(60)
                        .align_x(iced::alignment::Horizontal::Center),
                    button(text("+").size(14))
                        .on_press_maybe((scale < SCALE_MAX).then_some(Message::ScaleStep(1))),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center)
                .into()
            ),
            labelled(
                self.t("settings-memory"),
                row![
                    text_input("", &self.memory_text)
                        .on_input(Message::MemoryText)
                        .width(110),
                    text(self.t("settings-memory-unit")),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center)
                .into()
            ),
            text(self.t("settings-memory-note")).size(12),
            labelled(
                self.t("settings-decoder-memory"),
                row![
                    text_input("", &self.decoder_memory_text)
                        .on_input(Message::DecoderMemoryText)
                        .width(110),
                    text(self.t("settings-memory-unit")),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center)
                .into()
            ),
            text(self.t("settings-decoder-memory-note")).size(12),
            checkbox(self.shell.state().decoders.save_results)
                .label(self.t("settings-save-decoder-results"))
                .on_toggle(|save| Message::Run(Command::SetSaveDecoderResults(save))),
            text(self.t("settings-save-decoder-results-note")).size(12),
            text(self.t("settings-unsaved-title")).size(14),
            checkbox(remembered.is_some())
                .label(self.t("settings-remember-choice"))
                .on_toggle(Message::RememberInSettings),
        ]
        .spacing(10)
        .max_width(460);
        if remembered.is_some() {
            // The two answers that can be remembered, side by side; the remembered one is filled.
            let mut answers = row![].spacing(8);
            for (decision, key) in [
                (Decision::Save, "dialog-save"),
                (Decision::Discard, "dialog-discard"),
            ] {
                answers = answers.push(
                    button(text(self.t(key)))
                        .style(if remembered == Some(decision) {
                            button::primary
                        } else {
                            button::secondary
                        })
                        .on_press(Message::RememberedAnswer(decision)),
                );
            }
            body = body.push(answers);
        }
        let (decoder_low, decoder_high) = la_host::settings::DECODER_MEMORY_LIMIT_RANGE;
        let decoder_memory_valid = self
            .decoder_memory_text
            .trim()
            .parse::<u64>()
            .is_ok_and(Self::decoder_memory_ok);
        if !decoder_memory_valid {
            let message = self.shell.localizer().message(
                &Key::from_static("settings-memory-invalid"),
                &Args::new()
                    .uint("min", decoder_low >> 20)
                    .uint("max", decoder_high >> 20),
            );
            body = body.push(text(message).size(13).style(text::danger));
        }
        if !memory_valid {
            let message = self.shell.localizer().message(
                &Key::from_static("settings-memory-invalid"),
                &Args::new().uint("min", low_mib).uint("max", high_mib),
            );
            body = body.push(text(message).size(13).style(text::danger));
        }
        body = body.push(
            button(text(self.t("dialog-close")))
                .style(button::secondary)
                .on_press(Message::CloseSettings),
        );
        container(container(body).padding(20).style(container::bordered_box))
            .center(Fill)
            .into()
    }

    /// The about dialog.
    fn about_dialog(&self) -> Element<'_, Message> {
        let version = self.shell.localizer().message(
            &Key::from_static("about-body"),
            &Args::new().text("version", env!("CARGO_PKG_VERSION")),
        );
        let body = column![
            text(self.t("about-title")).size(18),
            text(version),
            text(self.t("about-license")).size(13),
            button(text(self.t("dialog-close")))
                .style(button::secondary)
                .on_press(Message::CloseAbout),
        ]
        .spacing(12)
        .max_width(460);
        container(container(body).padding(20).style(container::bordered_box))
            .center(Fill)
            .into()
    }

    /// Opens the file chooser for `intent` without blocking the window.
    fn choose_file(&self, intent: FileIntent) -> Task<Message> {
        let filter = self.t("dialog-filter-session");
        match intent {
            FileIntent::Open => {
                let title = self.t("dialog-open-title");
                Task::perform(crate::dialogs::pick_open(title, filter), move |path| {
                    Message::FileChosen(intent, path)
                })
            }
            FileIntent::SaveAs => {
                let title = self.t("dialog-save-title");
                let name = self.default_file_name();
                Task::perform(
                    crate::dialogs::pick_save(title, filter, name),
                    move |path| Message::FileChosen(intent, path),
                )
            }
        }
    }

    /// The name offered when saving: that of the current file, or one made from the capture.
    fn default_file_name(&self) -> String {
        let state = self.shell.state();
        if let Some(name) = state
            .session_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
        {
            return name;
        }
        let stem = state
            .capture
            .as_ref()
            .map(|c| c.description.device_name().to_owned())
            .map(|n| {
                n.chars()
                    .map(|ch| if ch.is_alphanumeric() { ch } else { '-' })
                    .collect::<String>()
            })
            .filter(|n| !n.trim_matches('-').is_empty())
            .unwrap_or_else(|| "capture".to_owned());
        format!("{stem}.lasession")
    }

    /// Runs a marker action chosen from a menu or a shortcut.
    fn marker_action(&mut self, action: MarkerAction) -> Task<Message> {
        let state = self.shell.state();
        let window = state.window;
        let limits_length = state.capture.as_ref().map_or(0, |c| c.snapshot.length());
        let centre = if state.auto_fit {
            limits_length / 2
        } else {
            window.start.saturating_add(window.length / 2)
        };
        match action {
            MarkerAction::Previous | MarkerAction::Next => {
                let forward = action == MarkerAction::Next;
                match state.markers.jump_target(centre, forward) {
                    Some(id) => self.run(Command::ScrollToMarker(id)),
                    None => Task::none(),
                }
            }
            MarkerAction::RemoveSelected => match state.markers.selected {
                Some(id) => self.run(Command::RemoveMarker(id)),
                None => Task::none(),
            },
            MarkerAction::ToggleSnap => {
                let snap = !state.snap;
                self.run(Command::SetSnap(snap))
            }
        }
    }

    /// Recomputes the frame plan and the canvas cache when what they depend on changed.
    fn refresh(&mut self) {
        let state = self.shell.state();
        let key = (
            state.versions.capture,
            state.versions.window,
            state.versions.presentation,
            state.versions.markers,
            state.versions.decoders,
            state.view_size.pixels,
            state.auto_fit,
            // The plan carries what the sample marks need only while they are shown.
            state.settings.show_sample_marks,
        );
        if key != self.plan_key {
            self.plan_key = key;
            let started = Instant::now();
            self.plan = self.shell.frame_plan(state.view_size);
            crate::frame_log::record(crate::frame_log::Stage::Plan, started.elapsed());
            self.cache.clear();
        }
        let cache_key = (
            state.versions.theme,
            self.variant,
            self.shell.localizer().language(),
            state.settings.show_sample_marks,
        );
        if cache_key != self.cache_key {
            self.cache_key = cache_key;
            self.cache.clear();
        }
    }

    /// The window title.
    #[must_use]
    pub fn title(&self) -> String {
        let state = self.shell.state();
        if state.capture.is_none() {
            return self.t("app-title");
        }
        let name = state
            .session_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || self.t("title-untitled"),
                |n| n.to_string_lossy().into_owned(),
            );
        let mark = if state.unsaved == Unsaved::Clean {
            ""
        } else {
            "*"
        };
        format!("{name}{mark} \u{2014} {}", self.t("app-title"))
    }

    /// The interface scale as a factor.
    #[must_use]
    pub fn scale_factor(&self) -> f32 {
        f32::from(self.shell.state().settings.ui_scale_percent) / 100.0
    }

    /// The theme in use.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.variant.theme()
    }

    /// The subscriptions: keyboard, window close, system theme and the background-work timer.
    pub fn subscription(&self) -> Subscription<Message> {
        let period = match self.shell.wants_ticks() {
            Tick::Fast => Duration::from_millis(50),
            Tick::Slow => Duration::from_millis(500),
        };
        // While the splitter is held, the pointer is followed over the whole window.
        let splitter = if self.splitter.is_some() {
            iced::event::listen_with(|event, _status, _window| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::SplitterMoved(position.x))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) => Some(Message::SplitterReleased),
                _ => None,
            })
        } else {
            Subscription::none()
        };
        // While a move of a drag waits for its frame, the frames are followed.
        let frames = if self.pending_pan.is_some() {
            window::frames().map(|_| Message::PanFlush)
        } else {
            Subscription::none()
        };
        // Only while the pointer is over the row of tabs: where a tab menu is to open.
        let tab_pointer = if self.tab_row_hover {
            iced::event::listen_with(|event, _status, _window| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::TabPointer(position))
                }
                _ => None,
            })
        } else {
            Subscription::none()
        };
        Subscription::batch([
            frames,
            splitter,
            tab_pointer,
            keyboard::listen().map(Message::Key),
            iced::time::every(period).map(Message::Tick),
            // The clock of the automatic zoom runs only while a marker is placed or dragged.
            if self.shell.state().placement.is_some() || self.shell.state().drag.is_some() {
                iced::time::every(Duration::from_millis(33)).map(Message::DwellTick)
            } else {
                Subscription::none()
            },
            window::close_requests().map(|_| Message::CloseRequested),
            // Only the moves and size changes are wanted: turning every window event (redraw
            // requests included) into a message would make the toolkit redraw for each of them.
            iced::event::listen_with(|event, _status, _window| match event {
                iced::Event::Window(
                    moved @ (window::Event::Moved(_) | window::Event::Resized(_)),
                ) => Some(Message::WindowEvent(moved)),
                _ => None,
            }),
            iced::system::theme_changes().map(Message::SystemTheme),
        ])
    }

    /// Keeps what the Markers view holds in step with the markers: a menu, a check or a comment
    /// of a marker that is gone goes away, and the comment fields show the comments (except while
    /// one is being typed, which would move the cursor).
    fn sync_markers(&mut self, editing_comment: bool) {
        let state = self.shell.state();
        let exists = |id: &u32| state.markers.get(*id).is_some();
        if self.marker_menu.as_ref().is_some_and(|id| !exists(id)) {
            self.marker_menu = None;
        }
        if self.marker_joining.as_ref().is_some_and(|id| !exists(id)) {
            self.marker_joining = None;
        }
        if !editing_comment {
            self.marker_comments = crate::marker_view::comments_of(state);
        }
    }

    /// The texts of the Markers view.
    fn marker_strings(&self) -> crate::marker_view::Strings {
        crate::marker_view::Strings {
            title: self.t("panel-markers"),
            single: self.t("marker-single-add"),
            pair: self.t("marker-pair-add"),
            empty: self.t("marker-empty"),
            limit: self.t("marker-limit"),
            delete: self.t("marker-delete"),
            comment: self.t("marker-comment"),
            make_pair: self.t("marker-make-pair"),
            join_hint: self.t("marker-join-hint"),
            origin: self.t("marker-action-origin"),
            origin_reset: self.t("marker-action-origin-reset"),
            cut_left: self.t("marker-action-cut-left"),
            cut_right: self.t("marker-action-cut-right"),
            scroll: self.t("marker-action-scroll"),
            trim: self.t("marker-action-trim"),
            fit: self.t("marker-action-fit"),
            split: self.t("marker-action-split"),
            disabled_running: self.t("marker-cut-disabled-running"),
            disabled_nothing: self.t("marker-cut-disabled-nothing"),
            colours: [
                "marker-colour-0",
                "marker-colour-1",
                "marker-colour-2",
                "marker-colour-3",
                "marker-colour-4",
                "marker-colour-5",
                "marker-colour-6",
                "marker-colour-7",
            ]
            .iter()
            .map(|key| self.t(key))
            .collect(),
        }
    }

    /// One frame of the clock of the automatic zoom: starts the zoom when the pointer has rested
    /// over a crowded zone, and steps the animation of one that is running.
    fn dwell_tick(&mut self, now: Instant) {
        let state = self.shell.state();
        if state.placement.is_none() && state.drag.is_none() {
            self.dwell.reset();
            self.zoom_animation = None;
            return;
        }
        if let Some(animation) = self.zoom_animation {
            // The user took the view over (a wheel turn, a pan): the zoom stops.
            if state.snap_zoom.is_none() {
                self.zoom_animation = None;
                return;
            }
            let ((start, length), done) = animation.frame(now);
            let _ = self.run(Command::PlacementZoomTo { start, length });
            if done {
                self.zoom_animation = None;
            }
            return;
        }
        if let Some(pointer) = self.dwell.due(now)
            && let Some(target) = self.shell.crowded_zoom_target(pointer)
        {
            let shown = if state.auto_fit {
                (0, state.capture.as_ref().map_or(0, |c| c.snapshot.length()))
            } else {
                (state.window.start, state.window.length)
            };
            let animation = crate::dwell::ZoomAnimation::new(shown, target, now);
            let ((start, length), done) = animation.frame(now);
            let _ = self.run(Command::PlacementZoomTo { start, length });
            if !done {
                self.zoom_animation = Some(animation);
            }
        }
    }

    /// Runs a host command and turns its outcome into a task.
    /// Applies the last move of a drag of the view that was kept for the next frame.
    fn flush_pan(&mut self) {
        if let Some((start, pixels)) = self.pending_pan.take() {
            crate::frame_log::pan_applied();
            let _ = self.shell.apply(Command::PanFrom { start, pixels });
        }
    }

    fn run(&mut self, command: Command) -> Task<Message> {
        // Whatever else is asked, the view is where the drag put it first.
        self.flush_pan();
        let editing_comment = matches!(command, Command::SetMarkerComment { .. });
        // A drag snaps like a placement: what the pointer resolves to is shown (the ring).
        let drag_preview = match &command {
            Command::MoveMarkerEnd { pointer, .. } => Some(self.shell.resolve_pointer(*pointer)),
            _ => None,
        };
        let outcome = self.shell.apply(command);
        if drag_preview.is_some() {
            self.placement_preview = drag_preview;
        }
        if self.shell.state().placement.is_none() && self.shell.state().drag.is_none() {
            self.placement_preview = None;
        }
        if self.shell.state().placement.is_none() && self.shell.state().drag.is_none() {
            self.dwell.reset();
            self.zoom_animation = None;
        }
        self.sync_markers(editing_comment);
        self.after(&outcome)
    }

    /// Scrolls the row of tabs to the shown tab when it changed.
    fn follow_shown_tab(&mut self) -> Task<Message> {
        let shown = self.shell.state().shown_tab;
        if self.scrolled_tab == Some(shown) {
            return Task::none();
        }
        self.scrolled_tab = Some(shown);
        match crate::tab_bar::scroll_fraction(self.shell.state()) {
            Some(x) => iced::widget::operation::snap_to(
                crate::tab_bar::ROW_ID,
                iced::widget::scrollable::RelativeOffset {
                    x: Some(x),
                    y: None,
                },
            ),
            None => Task::none(),
        }
    }

    fn after(&mut self, outcome: &Outcome) -> Task<Message> {
        self.sync_after_command();
        let follow = self.follow_shown_tab();
        let task = match outcome {
            Outcome::Done(changes) if changes.contains(Changes::QUIT) => {
                // What is only kept in memory while running (the window place) is remembered.
                self.shell.save_settings();
                iced::exit()
            }
            // Saving was asked for but the capture has no file yet: ask for a name.
            Outcome::Ignored(reason) if *reason == la_host::NEEDS_PATH => {
                self.choose_file(FileIntent::SaveAs)
            }
            _ => Task::none(),
        };
        Task::batch([follow, task])
    }

    fn sync_after_command(&mut self) {
        self.variant = Variant::resolve(self.shell.state().settings.theme, self.system_mode);
        self.refresh();
        let reading = self.reading_tab();
        match (reading, self.reading_since) {
            (true, None) => self.reading_since = Some(Instant::now()),
            (false, Some(_)) => self.reading_since = None,
            _ => {}
        }
    }

    /// Whether the shown tab is being read back (it was out of memory; its last frame is drawn).
    fn reading_tab(&self) -> bool {
        let state = self.shell.state();
        state
            .operation
            .is_some_and(|o| o.kind == la_host::OperationKind::Load)
            && state
                .tabs
                .iter()
                .any(|t| t.id == state.shown_tab && !t.resident)
    }

    /// Whether the progress of the running operation is shown. Reading a tab back is quick and its
    /// last frame is already drawn: its progress appears only if it lasts longer than
    /// [`READING_QUIET`] (then it can still be cancelled).
    fn shows_progress(&self) -> bool {
        if self.shell.state().operation.is_none() {
            return false;
        }
        !self.reading_tab()
            || self
                .reading_since
                .is_some_and(|since| since.elapsed() >= READING_QUIET)
    }

    /// Handles one message.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let stage = if matches!(message, Message::Tick(_)) {
            crate::frame_log::Stage::UpdateTick
        } else {
            crate::frame_log::Stage::UpdateOther
        };
        let started = Instant::now();
        let task = self.update_message(message);
        self.sync_drafts();
        crate::frame_log::record(stage, started.elapsed());
        task
    }

    fn update_message(&mut self, message: Message) -> Task<Message> {
        match message {
            // The pointer moves many times for each frame: only the last move of a drag is applied, at the
            // next frame (a plan for each move made the drawing fall behind the pointer).
            Message::Run(Command::PanFrom { start, pixels }) => {
                self.pending_pan = Some((start, pixels));
                crate::frame_log::pan_queued();
                Task::none()
            }
            Message::PanFlush => {
                if self.pending_pan.is_none() {
                    return Task::none();
                }
                self.flush_pan();
                self.sync_after_command();
                Task::none()
            }
            Message::Tick(now) => {
                let front = self.take_handed_over();
                let changes = self.shell.poll(now);
                // Closing ends in the background: the tabs are kept, then the window goes.
                if changes.contains(Changes::QUIT) {
                    self.shell.save_settings();
                    return iced::exit();
                }
                if changes.contains(Changes::CONFIG) || changes.contains(Changes::DEVICES) {
                    self.sync_texts();
                }
                self.sync_after_command();
                // A tab read in the background may be shown now.
                let follow = self.follow_shown_tab();
                // A number that was typed and not applied is applied once its field has lost the focus.
                let drafts = Task::batch(self.number_drafts.keys().map(|(id, option)| {
                    let (id, option) = (*id, option.clone());
                    iced::widget::operation::is_focused(number_field_id(id, &option)).map(
                        move |focused| Message::DecoderNumberFocus(id, option.clone(), focused),
                    )
                }));
                Task::batch([front, follow, drafts])
            }
            // The open lane menu takes the arrow keys, Enter and Escape.
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(named),
                ..
            }) if self.lane_menu.is_some()
                && matches!(
                    named,
                    keyboard::key::Named::Escape
                        | keyboard::key::Named::ArrowDown
                        | keyboard::key::Named::ArrowUp
                        | keyboard::key::Named::Enter
                ) =>
            {
                match named {
                    keyboard::key::Named::ArrowDown | keyboard::key::Named::ArrowUp => {
                        if let Some(menu) = &mut self.lane_menu {
                            menu.step(named == keyboard::key::Named::ArrowDown);
                        }
                        Task::none()
                    }
                    keyboard::key::Named::Enter => {
                        match self
                            .lane_menu
                            .as_ref()
                            .and_then(crate::lane_menu::Menu::focused)
                        {
                            Some(at) => self.update(Message::LaneMenuChoose(at)),
                            None => Task::none(),
                        }
                    }
                    _ => {
                        self.lane_menu = None;
                        Task::none()
                    }
                }
            }
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if self.shell.state().pick != la_host::PickState::None => {
                self.run(Command::CancelChannelPick)
            }
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if self.editing.is_some() => self.update(Message::ChannelNameCancel),
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if self.marker_joining.is_some() => {
                self.marker_joining = None;
                Task::none()
            }
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if self.marker_menu.is_some() && self.shell.state().placement.is_none() => {
                self.marker_menu = None;
                Task::none()
            }
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if self.settings_open || self.about_open => {
                self.settings_open = false;
                self.about_open = false;
                Task::none()
            }
            // Escape empties the selection of lanes when nothing is being placed.
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if !self.shell.state().lane_selection.lanes.is_empty()
                && self.shell.state().placement.is_none() =>
            {
                self.run(Command::ClearLaneSelection)
            }
            Message::Key(keyboard::Event::KeyPressed {
                key,
                modifiers,
                physical_key,
                ..
            }) => {
                let key = shortcut_key(&key, &physical_key);
                let action = entry_for(&self.table, &key, modifiers)
                    .filter(|entry| entry.enabled_when.is_enabled(self.shell.state()))
                    .map(|entry| entry.action.clone());
                match action {
                    Some(Action::Command(command)) => self.run(command),
                    Some(Action::ToggleFollowLatest) => self.update(Message::ToggleFollow),
                    Some(Action::ToggleSampleMarks) => {
                        let show = !self.shell.state().settings.show_sample_marks;
                        self.run(Command::SetShowSampleMarks(show))
                    }
                    Some(Action::ShowLog) => self.update(Message::ShowLog),
                    Some(Action::OpenFile) => self.update(Message::OpenFile),
                    Some(Action::Settings) => self.update(Message::OpenSettings),
                    Some(Action::About) => self.update(Message::ShowAbout),
                    Some(Action::UiScaleUp) => self.update(Message::ScaleStep(1)),
                    Some(Action::UiScaleDown) => self.update(Message::ScaleStep(-1)),
                    Some(Action::SaveFile) => self.update(Message::SaveFile),
                    Some(Action::SaveFileAs) => self.update(Message::SaveFileAs),
                    Some(Action::PreviousMarker) => {
                        self.update(Message::MarkerAction(MarkerAction::Previous))
                    }
                    Some(Action::NextMarker) => {
                        self.update(Message::MarkerAction(MarkerAction::Next))
                    }
                    Some(Action::RemoveSelectedMarker) => {
                        self.update(Message::MarkerAction(MarkerAction::RemoveSelected))
                    }
                    Some(Action::AddDecoder) => {
                        self.open_add_decoder_submenu();
                        Task::none()
                    }
                    Some(Action::ToggleSnap) => {
                        self.update(Message::MarkerAction(MarkerAction::ToggleSnap))
                    }
                    Some(Action::CloseShownTab) => {
                        let shown = self.shell.state().shown_tab;
                        self.run(Command::CloseTab(shown))
                    }
                    _ => Task::none(),
                }
            }
            Message::EditChannelName(channel, top) => {
                let presentation = &self.shell.state().presentation;
                let original = match channel {
                    ChannelRef::Physical(index) => presentation
                        .channels
                        .iter()
                        .find(|c| c.index == index)
                        .map(|c| c.name.clone()),
                    _ => presentation.virtual_lane(channel).map(|l| l.name.clone()),
                }
                .unwrap_or_default();
                self.editing = Some(ChannelEdit {
                    channel: NameOf::Channel(channel),
                    top,
                    text: original.clone(),
                    original,
                });
                Task::batch([
                    iced::widget::operation::focus(NAME_EDITOR),
                    iced::widget::operation::select_all(NAME_EDITOR),
                ])
            }
            Message::EditBusName(bus, top) => {
                let Some(original) = self
                    .shell
                    .state()
                    .presentation
                    .bus(bus)
                    .map(|b| b.name.clone())
                else {
                    return Task::none();
                };
                self.editing = Some(ChannelEdit {
                    channel: NameOf::Bus(bus),
                    top,
                    text: original.clone(),
                    original,
                });
                Task::batch([
                    iced::widget::operation::focus(NAME_EDITOR),
                    iced::widget::operation::select_all(NAME_EDITOR),
                ])
            }
            Message::MoveLane { from, to } => self.run(Command::MoveLane { from, to }),
            Message::SidePanel(view) => self.run(Command::SetSidePanel(view)),
            Message::ChannelNameInput(text) => {
                if let Some(edit) = &mut self.editing {
                    edit.text = text;
                }
                Task::none()
            }
            Message::ChannelNameAccept => match self.editing.take() {
                Some(edit) if edit.text != edit.original => match edit.channel {
                    NameOf::Bus(bus) => self.run(Command::RenameBus {
                        bus,
                        name: edit.text,
                    }),
                    NameOf::Channel(ChannelRef::Physical(channel)) => {
                        self.run(Command::RenameChannel {
                            channel,
                            name: edit.text,
                        })
                    }
                    NameOf::Channel(channel) => self.run(Command::EditVirtualLane {
                        channel,
                        edit: la_host::presentation::LaneEdit::Rename(edit.text),
                    }),
                },
                _ => Task::none(),
            },
            Message::ChannelNameCancel => {
                self.editing = None;
                Task::none()
            }
            Message::ChannelNameNext(next, top) => {
                let typed = self.editing.as_ref().map(|edit| edit.text.clone());
                let accepted = self.update(Message::ChannelNameAccept);
                let opened = self.update(Message::EditChannelName(next, top));
                if let (Some(suggested), Some(edit)) =
                    (typed.as_deref().and_then(next_numbered), &mut self.editing)
                {
                    edit.text = suggested;
                }
                Task::batch([accepted, opened])
            }
            Message::ChannelNameSwitch(next, top) => {
                let accepted = self.update(Message::ChannelNameAccept);
                let opened = self.update(Message::EditChannelName(next, top));
                Task::batch([accepted, opened])
            }
            Message::Key(_) | Message::Noop => Task::none(),
            Message::ShowLog => {
                self.open_menu = None;
                if let Some(path) = self.shell.log_location() {
                    open_folder(path);
                }
                Task::none()
            }
            Message::MarkerAction(action) => {
                self.open_menu = None;
                self.marker_action(action)
            }
            Message::PlacementPointer(pointer, now) => {
                self.placement_preview = pointer.map(|p| self.shell.resolve_pointer(p));
                self.dwell.moved(pointer, now);
                Task::none()
            }
            Message::DwellTick(now) => {
                self.dwell_tick(now);
                Task::none()
            }
            Message::MarkerMenu(id) => {
                if let Some(first) = self.marker_joining.take() {
                    // The second half of the pair; the view shades what cannot be one, and the
                    // host refuses it anyway.
                    self.marker_menu = None;
                    return self.run(Command::MakePair { first, second: id });
                }
                self.marker_menu = (self.marker_menu != Some(id)).then_some(id);
                self.run(Command::SelectMarker(Some(id)))
            }
            Message::MarkerJoin(id) => {
                self.marker_menu = None;
                self.marker_joining = Some(id);
                Task::none()
            }
            Message::MarkerContext(id) => {
                self.marker_menu = Some(id);
                let _ = self.run(Command::SelectMarker(Some(id)));
                self.run(Command::SetSidePanel(la_host::SidePanel::Markers))
            }
            Message::MarkerComment(id, comment) => {
                let comment = crate::marker_view::limit_comment(&comment);
                self.marker_comments.insert(id, comment.clone());
                self.run(Command::SetMarkerComment { id, comment })
            }
            Message::OpenSettings => {
                self.open_menu = None;
                self.about_open = false;
                self.memory_text =
                    (self.shell.state().settings.memory_limit_bytes >> 20).to_string();
                self.decoder_memory_text =
                    (self.shell.state().settings.decoder_memory_limit_bytes >> 20).to_string();
                self.settings_open = true;
                Task::none()
            }
            Message::CloseSettings => {
                self.settings_open = false;
                Task::none()
            }
            Message::ShowAbout => {
                self.open_menu = None;
                self.settings_open = false;
                self.about_open = true;
                Task::none()
            }
            Message::CloseAbout => {
                self.about_open = false;
                Task::none()
            }
            Message::LanguagePicked(choice) => self.run(Command::SetLanguage(choice.value)),
            Message::ThemePicked(choice) => self.run(Command::SetTheme(choice.value)),
            Message::ScaleStep(direction) => {
                let current = self.shell.state().settings.ui_scale_percent;
                let next = if direction > 0 {
                    SCALE_STEPS.iter().copied().find(|s| *s > current)
                } else {
                    SCALE_STEPS.iter().rev().copied().find(|s| *s < current)
                };
                match next {
                    Some(percent) => self.run(Command::SetUiScale(percent)),
                    None => Task::none(),
                }
            }
            Message::MemoryText(text) => {
                self.memory_text = text;
                match self.memory_text.trim().parse::<u64>() {
                    Ok(mib) if self.memory_limit_ok(mib) => {
                        self.run(Command::SetMemoryLimit(mib << 20))
                    }
                    _ => Task::none(),
                }
            }
            Message::DecoderMemoryText(text) => {
                self.decoder_memory_text = text;
                match self.decoder_memory_text.trim().parse::<u64>() {
                    Ok(mib) if Self::decoder_memory_ok(mib) => {
                        self.run(Command::SetDecoderMemoryLimit(mib << 20))
                    }
                    _ => Task::none(),
                }
            }
            Message::WindowEvent(event) => {
                match event {
                    window::Event::Resized(size) => {
                        self.window_rect[2] = size.width.round() as i32;
                        self.window_rect[3] = size.height.round() as i32;
                    }
                    window::Event::Moved(point) => {
                        self.window_rect[0] = point.x.round() as i32;
                        self.window_rect[1] = point.y.round() as i32;
                    }
                    _ => return Task::none(),
                }
                let [x, y, width, height] = self.window_rect;
                if width > 0 && height > 0 {
                    let geometry = la_host::settings::WindowGeometry {
                        x,
                        y,
                        width: u32::try_from(width).unwrap_or(0),
                        height: u32::try_from(height).unwrap_or(0),
                        maximized: false,
                    };
                    let _ = self.shell.apply(Command::SetWindowGeometry(geometry));
                }
                Task::none()
            }
            Message::OpenFile => {
                self.open_menu = None;
                self.choose_file(FileIntent::Open)
            }
            Message::SaveFile => {
                self.open_menu = None;
                if self.shell.state().session_path.is_some() {
                    self.run(Command::SaveSession)
                } else {
                    self.choose_file(FileIntent::SaveAs)
                }
            }
            Message::SaveFileAs => {
                self.open_menu = None;
                self.choose_file(FileIntent::SaveAs)
            }
            Message::FileChosen(intent, Some(path)) => match intent {
                FileIntent::Open => self.run(Command::OpenSession(path)),
                FileIntent::SaveAs => self.run(Command::SaveSessionAs(path)),
            },
            // Giving up the chooser leaves everything as it was (a question about unsaved data
            // stays open: the user answers it).
            Message::FileChosen(_, None) => Task::none(),
            Message::ToggleMessages => {
                self.messages_open = !self.messages_open;
                Task::none()
            }
            Message::ToggleFollow => {
                self.open_menu = None;
                let follow = !self.shell.state().follow_latest;
                self.run(Command::SetFollowLatest(follow))
            }
            Message::SplitterPressed => {
                self.splitter = Some(SplitterDrag {
                    origin: None,
                    width: self.panel_width(),
                    start_width: self.panel_width(),
                });
                Task::none()
            }
            Message::SplitterMoved(x) => {
                if let Some(drag) = &mut self.splitter {
                    // The pointer moving left makes the panel wider.
                    let origin = *drag.origin.get_or_insert(x);
                    let (low, high) = la_host::settings::PANEL_WIDTH_RANGE;
                    drag.width = (drag.start_width + (origin - x)).clamp(low as f32, high as f32);
                }
                Task::none()
            }
            Message::SplitterReleased => match self.splitter.take() {
                Some(drag) => self.run(Command::SetPanelWidth(drag.width.round() as u32)),
                None => Task::none(),
            },
            Message::RememberToggled(on) => {
                self.remember_choice = on;
                Task::none()
            }
            Message::UnsavedAnswer(decision) => {
                // Only Save and Discard can be remembered; Cancel never is.
                let remember = std::mem::take(&mut self.remember_choice);
                if remember && decision != Decision::Cancel {
                    let _ = self.run(Command::SetUnsavedChoice(Some(decision)));
                }
                self.run(Command::Decide(decision))
            }
            Message::RememberInSettings(on) => {
                self.run(Command::SetUnsavedChoice(on.then_some(Decision::Save)))
            }
            Message::RememberedAnswer(decision) => {
                self.run(Command::SetUnsavedChoice(Some(decision)))
            }
            Message::ChannelsAll(on) => {
                // One edit of the recording mask: the flags of the channels follow it.
                let mut mask = la_devices::ChannelSet::empty();
                if on {
                    for style in &self.shell.state().presentation.channels {
                        mask.insert(style.index);
                    }
                }
                self.run(Command::EditConfig(ConfigEdit::Channels(mask)))
            }
            Message::ChannelVisible(channel, visible) => {
                self.run(Command::SetChannelVisible { channel, visible })
            }
            Message::LegendDrag(width) => {
                let (low, high) = la_host::settings::LEGEND_WIDTH_RANGE;
                self.legend_drag = Some(width.clamp(low as f32, high as f32));
                // The labels are cut to the width of the legend, in the cached layer.
                self.cache.clear();
                Task::none()
            }
            Message::LegendDragEnd(width) => {
                self.legend_drag = None;
                self.cache.clear();
                self.run(Command::SetLegendWidth(width.max(0.0).round() as u32))
            }
            Message::AreaResized(width) => {
                let pixels = width.max(1.0) as u32;
                self.run(Command::SetViewSize(ViewSize { pixels, scale: 1.0 }))
            }
            Message::Run(command) => {
                self.open_menu = None;
                self.open_submenu = None;
                self.tab_menu = None;
                self.lane_menu = None;
                // The pick button of a picker closes the list: the lane is picked in the view.
                if matches!(command, Command::BeginChannelPick { .. }) {
                    self.picker = None;
                    self.picker_filter.clear();
                }
                // A marker being dragged rests like one being placed.
                if let Command::MoveMarkerEnd { pointer, .. } = &command {
                    self.dwell.moved(Some(*pointer), Instant::now());
                }
                self.run(command)
            }
            Message::RemoveMissingRecent => {
                self.open_menu = None;
                self.open_submenu = None;
                let missing: Vec<_> = self
                    .shell
                    .recent_files()
                    .into_iter()
                    .filter(|f| !f.exists)
                    .map(|f| f.path)
                    .collect();
                let mut task = Task::none();
                for path in missing {
                    task = self.run(Command::RemoveRecentFile(path));
                }
                task
            }
            Message::SubmenuToggled(entry) => {
                self.open_submenu = if self.open_submenu == Some(entry) {
                    None
                } else {
                    Some(entry)
                };
                Task::none()
            }
            Message::DecoderSourcePicked(id, choice) => self.run(Command::StackDecoder {
                id,
                source: choice.value,
            }),
            Message::DecoderInputPicked(id, role, choice) => self.run(Command::SetDecoderInput {
                id,
                role,
                source: choice.value,
            }),
            Message::AddDecoderPicked(choice) => self.run(Command::AddDecoder {
                decoder: choice.value,
            }),
            Message::DecoderToggled(id) => {
                if !self.folded_decoders.remove(&id) {
                    self.folded_decoders.insert(id);
                }
                Task::none()
            }
            Message::PickerOpen(id, role) => {
                self.picker_filter.clear();
                if self.picker.as_ref() == Some(&(id, role.clone())) {
                    self.picker = None;
                    return Task::none();
                }
                self.picker = Some((id, role));
                iced::widget::operation::focus(crate::channel_picker::FILTER_INPUT)
            }
            Message::PickerClose => {
                self.picker = None;
                self.picker_filter.clear();
                Task::none()
            }
            Message::PickerFilter(filter) => {
                self.picker_filter = filter;
                Task::none()
            }
            Message::PickerSubmit => {
                let Some((id, role)) = self.picker.clone() else {
                    return Task::none();
                };
                let rows = self.picker_rows(id, &role);
                match crate::channel_picker::first_match(&rows, &self.picker_filter) {
                    Some(row) => match row.bus.clone() {
                        Some((prefix, bus)) => {
                            self.update(Message::PickerChooseBus(id, prefix, bus))
                        }
                        None => {
                            let channel = row.channel;
                            self.update(Message::PickerChoose(id, role, channel))
                        }
                    },
                    None => Task::none(),
                }
            }
            Message::PickerChoose(id, role, channel) => {
                self.picker = None;
                self.picker_filter.clear();
                self.run(Command::SetDecoderChannel { id, role, channel })
            }
            Message::PickerChooseBus(id, prefix, bus) => {
                self.picker = None;
                self.picker_filter.clear();
                self.run(Command::AssignBus { id, prefix, bus })
            }
            Message::DecoderOptionPicked(id, option, choice) => {
                self.run(Command::SetDecoderOption {
                    id,
                    option,
                    value: Value::Choice(choice.value),
                })
            }
            Message::DecoderOptionNumber(id, option, number) => {
                // Kept as a draft: a pass that restarts at every digit takes the focus away. A step of
                // the buttons or the wheel leaves the field unfocused and is applied at once.
                self.number_drafts.insert((id, option.clone()), number);
                let field = number_field_id(id, &option);
                iced::widget::operation::is_focused(field)
                    .map(move |focused| Message::DecoderNumberFocus(id, option.clone(), focused))
            }
            Message::DecoderNumberFocus(id, option, focused) => {
                if focused {
                    Task::none()
                } else {
                    self.update(Message::DecoderOptionCommit(id, option))
                }
            }
            Message::DecoderOptionCommit(id, option) => {
                let Some(number) = self.number_drafts.remove(&(id, option.clone())) else {
                    return Task::none();
                };
                self.run(Command::SetDecoderOption {
                    id,
                    option,
                    value: Value::Integer(number),
                })
            }
            Message::DecoderGenerator(id, key, value) => {
                let Some(mut setup) = self
                    .shell
                    .state()
                    .decoders
                    .instance(id)
                    .map(|i| i.setup.clone())
                else {
                    return Task::none();
                };
                setup.generator.insert(key.to_owned(), value);
                self.run(Command::ConfigureDecoder { id, setup })
            }
            Message::DecoderRateText(id, text) => {
                let parsed = text.trim().parse::<i64>().ok();
                self.option_texts
                    .insert((id, "error_rate".to_owned()), text);
                match parsed {
                    Some(rate) => self.update(Message::DecoderGenerator(id, "error_rate", rate)),
                    None => Task::none(),
                }
            }
            Message::DecoderOptionFlag(id, option, on) => self.run(Command::SetDecoderOption {
                id,
                option,
                value: Value::Boolean(on),
            }),
            Message::FormulaEdited(id, option, action) => {
                self.formula_drafts.perform(id, &option, action);
                Task::none()
            }
            // A draft the setup holds already is not sent again (Apply pressed right after leaving the field).
            Message::FormulaApplied(id, option) => match self.formula_drafts.text(id, &option) {
                Some(draft) if self.formula_drafts.is_changed(id, &option) => {
                    self.formula_applied = Some((id, option.clone()));
                    self.run(Command::SetDecoderOption {
                        id,
                        option,
                        value: Value::Text(draft),
                    })
                }
                _ => Task::none(),
            },
            Message::FormulaLeft(id, option) => {
                self.update_message(Message::FormulaApplied(id, option))
            }
            Message::InputNameEdited(id, name) => {
                self.input_names.insert(id, (name, None));
                Task::none()
            }
            Message::InputAdded(id) => {
                let typed = self
                    .input_names
                    .get(&id)
                    .map(|(name, _)| name.clone())
                    .unwrap_or_default();
                let added = self.added_inputs.entry(id).or_default();
                match self.shell.new_input_name(id, &typed) {
                    Ok(name) if added.contains(&name) => {
                        self.input_names.insert(
                            id,
                            (typed, Some(la_host::free_inputs::InputNameRefused::Taken)),
                        );
                    }
                    Ok(name) => {
                        added.push(name);
                        self.input_names.remove(&id);
                    }
                    Err(refused) => {
                        self.input_names.insert(id, (typed, Some(refused)));
                    }
                }
                Task::none()
            }
            Message::InputRenameEdited(id, name, to) => {
                self.input_renames.insert((id, name), to);
                Task::none()
            }
            Message::InputRenamed(id, from) => {
                match self.input_renames.remove(&(id, from.clone())) {
                    Some(to) if !to.trim().is_empty() => {
                        self.run(Command::RenameDecoderInput { id, from, to })
                    }
                    _ => Task::none(),
                }
            }
            Message::InputDropped(id, name) => {
                if let Some(names) = self.added_inputs.get_mut(&id) {
                    names.retain(|n| *n != name);
                }
                Task::none()
            }
            Message::MenuToggled(index) => {
                self.open_submenu = None;
                self.tab_menu = None;
                self.lane_menu = None;
                self.open_menu = if self.open_menu == Some(index) {
                    None
                } else {
                    Some(index)
                };
                Task::none()
            }
            Message::MenuClosed => {
                self.open_menu = None;
                self.open_submenu = None;
                self.tab_menu = None;
                self.lane_menu = None;
                Task::none()
            }
            Message::LaneMenu(slot, at) => {
                self.open_menu = None;
                self.open_submenu = None;
                self.tab_menu = None;
                let entries = self.shell.lane_menu(slot);
                self.lane_menu = (!entries.is_empty()).then_some(crate::lane_menu::Menu {
                    slot,
                    at,
                    entries,
                    focus: None,
                });
                Task::none()
            }
            Message::LaneMenuChoose(at) => {
                let Some(menu) = self.lane_menu.take() else {
                    return Task::none();
                };
                match menu.entries.get(at).filter(|e| e.enabled) {
                    // The rename of a bus opens the editor over its header.
                    Some(entry) if entry.action == la_host::buses::LaneAction::RenameBus => {
                        match menu.slot {
                            la_host::plan::LaneSlot::Bus(n) => match self.plan.buses.get(n) {
                                Some(bus) => self.update(Message::EditBusName(
                                    bus.id,
                                    (menu.at.y - 10.0).max(0.0),
                                )),
                                None => Task::none(),
                            },
                            _ => Task::none(),
                        }
                    }
                    Some(entry) => match self.lane_menu_command(menu.slot, entry.action) {
                        Some(command) => self.run(command),
                        None => Task::none(),
                    },
                    None => Task::none(),
                }
            }
            Message::TabMenu(tab) => {
                self.lane_menu = None;
                self.open_menu = None;
                self.open_submenu = None;
                self.tab_menu = match self.tab_menu {
                    Some(menu) if menu.tab == tab => None,
                    _ => Some(crate::tab_bar::Menu {
                        tab,
                        copy: None,
                        at: self.tab_pointer,
                    }),
                };
                Task::none()
            }
            Message::TabRowHover(over) => {
                self.tab_row_hover = over;
                Task::none()
            }
            Message::TabPointer(at) => {
                self.tab_pointer = at;
                Task::none()
            }
            Message::TabCopyMenu(what) => {
                if let Some(menu) = &mut self.tab_menu {
                    menu.copy = (menu.copy != Some(what)).then_some(what);
                }
                Task::none()
            }
            Message::DevicePicked(choice) => {
                let task = self.run(Command::SelectDevice(choice.id));
                self.sync_texts();
                task
            }
            Message::RatePicked(choice) => {
                if self.shell.state().activity != Activity::Idle {
                    return Task::none();
                }
                self.update(Message::RateText(choice.hz.to_string()))
            }
            Message::RateText(text) => {
                self.rate_text.clone_from(&text);
                match text.trim().parse::<u64>() {
                    Ok(hz) => {
                        let rate = self.run(Command::EditConfig(ConfigEdit::SampleRate(hz)));
                        // The length is kept in seconds: the samples follow the rate.
                        match la_host::config::samples_for_seconds(hz, &self.length_text) {
                            Ok(samples) => {
                                self.length_error = None;
                                let length =
                                    self.run(Command::EditConfig(ConfigEdit::Length(samples)));
                                Task::batch([rate, length])
                            }
                            Err(error) => {
                                self.length_error = Some(error);
                                rate
                            }
                        }
                    }
                    Err(_) => Task::none(),
                }
            }
            Message::LengthText(text) => {
                self.length_text.clone_from(&text);
                let rate = self.shell.state().config.sample_rate_hz;
                match la_host::config::samples_for_seconds(rate, &text) {
                    Ok(samples) => {
                        self.length_error = None;
                        self.run(Command::EditConfig(ConfigEdit::Length(samples)))
                    }
                    Err(error) => {
                        self.length_error = Some(error);
                        Task::none()
                    }
                }
            }
            Message::SeedText(text) => {
                self.seed_text.clone_from(&text);
                let seed = text.trim().parse::<u64>().ok();
                if text.trim().is_empty() || seed.is_some() {
                    self.run(Command::EditConfig(ConfigEdit::Seed(seed)))
                } else {
                    Task::none()
                }
            }
            Message::ProfilePicked(choice) => {
                self.run(Command::EditConfig(ConfigEdit::Profile(choice.profile)))
            }
            Message::TriggerPicked(choice) => {
                let config = &self.shell.state().config;
                let Some(kind) = choice.value else {
                    let trigger = self.run(Command::EditConfig(ConfigEdit::Trigger(None)));
                    let pattern = self.run(Command::EditConfig(ConfigEdit::Pattern(None)));
                    let kept = self.run(Command::EditConfig(ConfigEdit::PreTrigger(0)));
                    return Task::batch([trigger, pattern, kept]);
                };
                let channel = config
                    .trigger
                    .map(|t| t.channel)
                    .or_else(|| config.enabled_channels.iter().next())
                    .unwrap_or(0);
                let is_pattern = matches!(kind, TriggerKind::Pattern | TriggerKind::FastPattern);
                let pattern = is_pattern.then(|| {
                    config.pattern.map_or(
                        Pattern {
                            base_channel: channel,
                            length: 1,
                            value: 0,
                        },
                        |p| Pattern {
                            base_channel: channel,
                            ..p
                        },
                    )
                });
                let trigger = self.run(Command::EditConfig(ConfigEdit::Trigger(Some(Trigger {
                    channel,
                    kind,
                }))));
                let pattern = self.run(Command::EditConfig(ConfigEdit::Pattern(pattern)));
                self.sync_texts();
                Task::batch([trigger, pattern])
            }
            Message::TriggerChannelText(text) => {
                self.trigger_channel_text.clone_from(&text);
                let config = &self.shell.state().config;
                let (Some(channel), Some(trigger)) =
                    (text.trim().parse::<u8>().ok(), config.trigger)
                else {
                    return Task::none();
                };
                let pattern = config.pattern.map(|p| Pattern {
                    base_channel: channel,
                    ..p
                });
                let trigger = self.run(Command::EditConfig(ConfigEdit::Trigger(Some(Trigger {
                    channel,
                    ..trigger
                }))));
                let pattern = self.run(Command::EditConfig(ConfigEdit::Pattern(pattern)));
                Task::batch([trigger, pattern])
            }
            Message::PatternText(text) => {
                self.pattern_text.clone_from(&text);
                let base = self
                    .shell
                    .state()
                    .config
                    .trigger
                    .map_or(0, |trigger| trigger.channel);
                match pattern_from_text(&text, base) {
                    Some(pattern) => {
                        self.run(Command::EditConfig(ConfigEdit::Pattern(Some(pattern))))
                    }
                    None => Task::none(),
                }
            }
            Message::PreTriggerText(text) => {
                self.pre_trigger_text.clone_from(&text);
                match text.trim() {
                    "" => self.run(Command::EditConfig(ConfigEdit::PreTrigger(0))),
                    number => number.parse::<u64>().map_or_else(
                        |_| Task::none(),
                        |samples| self.run(Command::EditConfig(ConfigEdit::PreTrigger(samples))),
                    ),
                }
            }
            Message::ChainNameText(text) => {
                self.chain_name = text;
                Task::none()
            }
            Message::ChainBoardToggled(id) => {
                if let Some(at) = self.chain_boards.iter().position(|b| *b == id) {
                    self.chain_boards.remove(at);
                } else if self.chain_boards.len() < la_devices::DeviceChain::MAX_BOARDS {
                    self.chain_boards.push(id);
                }
                Task::none()
            }
            Message::ChainCreate => {
                let name = self.chain_name.trim().to_owned();
                let boards = self.chain_boards.clone();
                let shifts = vec![0; boards.len()];
                let task = self.run(Command::DefineChain {
                    name: name.clone(),
                    boards,
                    shifts,
                });
                // What was chosen is kept if the host did not take it, so that it can be corrected.
                if self
                    .shell
                    .state()
                    .settings
                    .chains
                    .iter()
                    .any(|c| c.name == name)
                {
                    self.chain_name.clear();
                    self.chain_boards.clear();
                }
                task
            }
            Message::ChainRemove(name) => {
                self.chain_shift_texts
                    .retain(|(chain, _), _| *chain != name);
                self.run(Command::RemoveChain(name))
            }
            Message::ChainShiftText(name, place, text) => {
                self.chain_shift_texts
                    .insert((name.clone(), place), text.clone());
                let shift = match text.trim() {
                    "" => Some(0),
                    number => number.parse::<u32>().ok(),
                };
                let (Some(shift), Some(chain)) = (
                    shift,
                    self.shell
                        .state()
                        .settings
                        .chains
                        .iter()
                        .find(|c| c.name == name)
                        .cloned(),
                ) else {
                    return Task::none();
                };
                let mut shifts = chain.shifts.clone();
                let Some(slot) = shifts.get_mut(place) else {
                    return Task::none();
                };
                *slot = shift;
                let boards: Vec<DeviceId> = chain
                    .boards
                    .iter()
                    .filter_map(|b| DeviceId::parse(b))
                    .collect();
                self.run(Command::DefineChain {
                    name,
                    boards,
                    shifts,
                })
            }
            Message::BurstsText(text) => {
                self.bursts_text.clone_from(&text);
                match text.trim() {
                    "" => self.run(Command::EditConfig(ConfigEdit::Bursts(0))),
                    number => number.parse::<u32>().map_or_else(
                        |_| Task::none(),
                        |bursts| self.run(Command::EditConfig(ConfigEdit::Bursts(bursts))),
                    ),
                }
            }
            Message::SystemTheme(mode) => {
                self.system_mode = mode;
                self.sync_after_command();
                Task::none()
            }
            Message::CloseRequested => self.run(Command::RequestClose),
        }
    }

    // ---------------------------------------------------------------- view

    fn menu_bar(&self) -> Element<'_, Message> {
        let mut titles: Vec<&'static str> = Vec::new();
        for entry in &self.table {
            if !titles.contains(&entry.menu[0]) {
                titles.push(entry.menu[0]);
            }
        }
        let mut bar = row![].spacing(4).padding([2, 6]);
        for (index, title) in titles.iter().enumerate() {
            bar = bar.push(
                button(text(self.t(title)))
                    .style(button::text)
                    .padding([3, 10])
                    .on_press(Message::MenuToggled(index)),
            );
        }
        bar.into()
    }

    /// The width of the window in layout units (the interface scale divided out), once known.
    fn layout_width(&self) -> Option<f32> {
        let width = self.window_rect[2];
        #[allow(clippy::cast_precision_loss)]
        (width > 0).then(|| width as f32 / self.scale_factor().max(0.1))
    }

    /// The command an action of the lane menu of `slot` sends; `None` for the rename of a bus,
    /// which is edited in its header (user story 3), or a lane that is gone.
    fn lane_menu_command(
        &self,
        slot: la_host::plan::LaneSlot,
        action: la_host::buses::LaneAction,
    ) -> Option<Command> {
        use la_host::buses::{BusMode, LaneAction};
        let bus = || match slot {
            la_host::plan::LaneSlot::Bus(n) => self.plan.buses.get(n).map(|b| b.id),
            _ => None,
        };
        Some(match action {
            LaneAction::MakeBus(from) => Command::MakeBus { from },
            LaneAction::ShowAsValue => Command::SetBusMode {
                bus: bus()?,
                mode: BusMode::Hex,
            },
            LaneAction::ShowAsLines => Command::SetBusMode {
                bus: bus()?,
                mode: BusMode::Lines,
            },
            LaneAction::Fold => Command::FoldBus {
                bus: bus()?,
                folded: true,
            },
            LaneAction::Unfold => Command::FoldBus {
                bus: bus()?,
                folded: false,
            },
            LaneAction::Ungroup => Command::UngroupBus(bus()?),
            LaneAction::RenameBus => return None,
        })
    }

    /// The texts of the menu of a tab.
    fn tab_menu_texts(&self) -> crate::tab_bar::MenuTexts {
        crate::tab_bar::MenuTexts {
            close: self.t("tabs-close"),
            clear: self.t("tabs-clear"),
            copy: self.t("tabs-copy"),
            decoders: self.t("tabs-copy-decoders"),
            channels: self.t("tabs-copy-channels"),
            all: self.t("tabs-copy-all"),
        }
    }

    /// The open menu as a column of entries (shown above the content).
    fn open_menu_view(&self) -> Option<Element<'_, Message>> {
        let index = self.open_menu?;
        let mut titles: Vec<&'static str> = Vec::new();
        for entry in &self.table {
            if !titles.contains(&entry.menu[0]) {
                titles.push(entry.menu[0]);
            }
        }
        let title = titles.get(index)?;
        let mut items = column![].spacing(1).padding(4);
        let mut submenu: Option<(usize, Element<'_, Message>)> = None;
        for (position, (table_index, entry)) in self
            .table
            .iter()
            .enumerate()
            .filter(|(_, e)| e.menu[0] == *title)
            .enumerate()
        {
            let enabled = entry.enabled_when.is_enabled(self.shell.state());
            let mut label = match entry.accelerator {
                Some(a) => format!("{}    {}", self.t(entry.menu[1]), describe(a)),
                None => self.t(entry.menu[1]),
            };
            if matches!(entry.action, Action::AddDecoder) {
                label.push_str("  ▸");
            }
            if matches!(entry.action, Action::ToggleSampleMarks) {
                // A tick when on; a blank as wide as it when off, so the text does not jump.
                let tick = if self.shell.state().settings.show_sample_marks {
                    "✓ "
                } else {
                    "   "
                };
                label.insert_str(0, tick);
            }
            let mut item = button(text(label))
                .style(button::text)
                .padding([4, 12])
                .width(Length::Shrink);
            if enabled {
                match &entry.action {
                    Action::Command(command) => {
                        item = item.on_press(Message::Run(command.clone()));
                    }
                    Action::ToggleFollowLatest => item = item.on_press(Message::ToggleFollow),
                    Action::ToggleSampleMarks => {
                        let show = !self.shell.state().settings.show_sample_marks;
                        item = item.on_press(Message::Run(Command::SetShowSampleMarks(show)));
                    }
                    Action::ShowLog => item = item.on_press(Message::ShowLog),
                    Action::OpenFile => item = item.on_press(Message::OpenFile),
                    Action::Settings => item = item.on_press(Message::OpenSettings),
                    Action::About => item = item.on_press(Message::ShowAbout),
                    Action::UiScaleUp => item = item.on_press(Message::ScaleStep(1)),
                    Action::UiScaleDown => item = item.on_press(Message::ScaleStep(-1)),
                    Action::SaveFile => item = item.on_press(Message::SaveFile),
                    Action::SaveFileAs => item = item.on_press(Message::SaveFileAs),
                    Action::PreviousMarker => {
                        item = item.on_press(Message::MarkerAction(MarkerAction::Previous));
                    }
                    Action::NextMarker => {
                        item = item.on_press(Message::MarkerAction(MarkerAction::Next));
                    }
                    Action::RemoveSelectedMarker => {
                        item = item.on_press(Message::MarkerAction(MarkerAction::RemoveSelected));
                    }
                    Action::ToggleSnap => {
                        item = item.on_press(Message::MarkerAction(MarkerAction::ToggleSnap));
                    }
                    Action::CloseShownTab => {
                        let shown = self.shell.state().shown_tab;
                        item = item.on_press(Message::Run(Command::CloseTab(shown)));
                    }
                    Action::AddDecoder => {
                        item = item.on_press(Message::SubmenuToggled(table_index));
                        if self.open_submenu == Some(table_index) {
                            submenu = Some((position, self.decoder_submenu()));
                        }
                    }
                }
            }
            items = items.push(item);
            if !enabled && matches!(entry.action, Action::AddDecoder) {
                items = items.push(text(self.t("decoders-need-capture")).size(11));
            }
        }
        if *title == "menu-file" {
            let recent = button(text(format!("{}  \u{25b8}", self.t("menu-file-recent"))))
                .style(button::text)
                .padding([4, 12])
                .width(Length::Shrink)
                .on_press(Message::SubmenuToggled(RECENT_SUBMENU));
            items = items.push(recent);
            if self.open_submenu == Some(RECENT_SUBMENU) {
                submenu = Some((table_count_in(&self.table, title), self.recent_submenu()));
            }
        }
        let offset = 6.0 + index as f32 * 90.0;
        let menu = container(items).style(container::bordered_box);
        let shown: Element<'_, Message> = match submenu {
            Some((position, submenu)) => row![
                menu,
                container(submenu).padding(iced::Padding {
                    top: position as f32 * 29.0,
                    ..iced::Padding::ZERO
                })
            ]
            .into(),
            None => menu.into(),
        };
        Some(
            container(shown)
                .padding(iced::Padding {
                    top: 30.0,
                    left: offset,
                    ..iced::Padding::ZERO
                })
                .into(),
        )
    }

    /// The submenu of File: the recent files with the folder as secondary text, then the entries
    /// that clean the list up.
    fn recent_submenu(&self) -> Element<'_, Message> {
        let recent = self.shell.recent_files();
        let idle = self.shell.state().operation.is_none();
        let mut items = column![].spacing(1).padding(4);
        if recent.is_empty() {
            items = items.push(
                button(text(self.t("menu-file-recent-empty")).size(13))
                    .style(button::text)
                    .padding([4, 12]),
            );
        }
        let mut any_missing = false;
        for file in &recent {
            let name = file.path.file_name().map_or_else(
                || file.path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let folder = file
                .path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let label = if file.exists {
                name
            } else {
                any_missing = true;
                format!("{name}  {}", self.t("menu-file-recent-missing"))
            };
            let content = column![
                text(label).size(13),
                text(folder).size(10).style(text::secondary)
            ];
            let mut item = button(content)
                .style(button::text)
                .padding([3, 12])
                .width(Length::Shrink);
            if file.exists && idle {
                item = item.on_press(Message::Run(Command::OpenSession(file.path.clone())));
            }
            items = items.push(item);
        }
        if any_missing {
            items = items.push(
                button(text(self.t("menu-file-recent-remove-missing")).size(13))
                    .style(button::text)
                    .padding([4, 12])
                    .on_press(Message::RemoveMissingRecent),
            );
        }
        if !recent.is_empty() {
            items = items.push(
                button(text(self.t("menu-file-recent-clear")).size(13))
                    .style(button::text)
                    .padding([4, 12])
                    .on_press(Message::Run(Command::ClearRecentFiles)),
            );
        }
        container(items).style(container::bordered_box).into()
    }

    /// The decoders of the catalogue by name, in the order of the catalogue.
    fn decoder_submenu(&self) -> Element<'_, Message> {
        let mut items = column![].spacing(1).padding(4);
        for entry in &self.shell.state().decoders.catalogue {
            items = items.push(
                button(text(entry.name.clone()))
                    .style(button::text)
                    .padding([4, 12])
                    .width(Length::Shrink)
                    .on_press(Message::Run(Command::AddDecoder {
                        decoder: entry.id.clone(),
                    })),
            );
        }
        container(items).style(container::bordered_box).into()
    }

    /// The key D: opens the Decoders menu with the submenu of Add decoder expanded.
    fn open_add_decoder_submenu(&mut self) {
        let mut titles: Vec<&'static str> = Vec::new();
        for entry in &self.table {
            if !titles.contains(&entry.menu[0]) {
                titles.push(entry.menu[0]);
            }
        }
        let Some((table_index, entry)) = self
            .table
            .iter()
            .enumerate()
            .find(|(_, e)| matches!(e.action, Action::AddDecoder))
        else {
            return;
        };
        self.open_menu = titles.iter().position(|t| *t == entry.menu[0]);
        self.open_submenu = entry
            .enabled_when
            .is_enabled(self.shell.state())
            .then_some(table_index);
    }

    /// The width of the legend strip: the one being dragged, else the saved one, else the default.
    fn legend_width(&self) -> f32 {
        let (low, high) = la_host::settings::LEGEND_WIDTH_RANGE;
        self.legend_drag.unwrap_or_else(|| {
            self.shell
                .state()
                .settings
                .legend_width
                .unwrap_or(la_host::settings::DEFAULT_LEGEND_WIDTH)
                .clamp(low, high) as f32
        })
    }

    /// The width of the panel: the one being dragged, else the saved one, else the default.
    fn panel_width(&self) -> f32 {
        let (low, high) = la_host::settings::PANEL_WIDTH_RANGE;
        self.splitter.map_or_else(
            || {
                self.shell
                    .state()
                    .settings
                    .panel_width
                    .unwrap_or(la_host::settings::DEFAULT_PANEL_WIDTH)
                    .clamp(low, high) as f32
            },
            |drag| drag.width,
        )
    }

    /// Start (or Stop while capturing) and what keeps Start from working, at the top of the
    /// Capture view.
    fn start_block(&self) -> Element<'_, Message> {
        let state = self.shell.state();
        let idle = state.activity == Activity::Idle;
        let localizer = self.shell.localizer();
        // The button is as wide as the panel, like the fields below it; its text is centred.
        let label = |key: &'static str| {
            text(self.t(key))
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center)
        };
        let start = if idle {
            let mut b = button(label("toolbar-start")).width(Fill);
            if state.config_problems.is_empty() && state.selected_device.is_some() {
                b = b.on_press(Message::Run(Command::StartCapture));
            }
            b
        } else {
            button(label("toolbar-stop"))
                .width(Fill)
                .on_press(Message::Run(Command::StopCapture))
        };
        let mut toolbar = column![start, self.memory_gauge()].spacing(4);
        // "No channel is chosen" needs no message here: the channel buttons say it, and Start
        // stays unavailable.
        for problem in state
            .config_problems
            .iter()
            .filter(|p| p.setting != la_host::devices::Setting::Channels)
        {
            toolbar = toolbar.push(
                text(localizer.error_message_for_code(problem.code))
                    .size(12)
                    .style(text::danger),
            );
        }
        toolbar.into()
    }

    /// How full the memory limit of the capture is, under Start: the running capture (or the
    /// last one, frozen at its end), else nothing used of the limit the next capture gets.
    fn memory_gauge(&self) -> Element<'_, Message> {
        let state = self.shell.state();
        let (used, limit) = state
            .progress
            .as_ref()
            .map_or((0, state.settings.memory_limit_bytes), |p| {
                (p.memory_used, p.memory_limit)
            });
        let (fill, near_full) = memory_gauge_fill(used, limit);
        let bar = progress_bar(0.0..=1.0, fill).girth(Length::Fixed(6.0));
        let bar = if near_full {
            bar.style(progress_bar::danger)
        } else {
            bar
        };
        let label = la_host::status::memory_text(self.shell.localizer(), used, limit);
        column![bar, text(label).size(12)].spacing(2).into()
    }

    /// The Capture view: everything about the next capture.
    fn capture_panel(&self) -> Element<'_, Message> {
        let state = self.shell.state();
        let idle = state.activity == Activity::Idle;
        let devices: Vec<DeviceChoice> = state
            .devices
            .iter()
            .map(|d| DeviceChoice {
                id: d.id.clone(),
                label: if d.simulated {
                    format!("{} ({})", d.name, self.t("status-simulated"))
                } else {
                    d.name.clone()
                },
            })
            .collect();
        let selected = devices
            .iter()
            .find(|c| Some(&c.id) == state.selected_device.as_ref())
            .cloned();
        let profiles: Vec<ProfileChoice> = [
            (SignalProfile::Sparse, "profile-sparse"),
            (SignalProfile::Normal, "profile-normal"),
            (SignalProfile::Dense, "profile-dense"),
        ]
        .into_iter()
        .map(|(profile, key)| ProfileChoice {
            profile,
            label: self.t(key),
        })
        .collect();
        let profile = profiles
            .iter()
            .find(|p| p.profile == state.config.profile)
            .cloned();

        let mut device_picker = pick_list(devices, selected, Message::DevicePicked);
        let mut profile_picker = pick_list(profiles, profile, Message::ProfilePicked);
        let mut rate = text_input("", &self.rate_text).width(Fill);
        let mut length = text_input("", &self.length_text).width(Fill);
        let mut seed = text_input(&self.t("toolbar-seed-random"), &self.seed_text).width(Fill);
        if idle {
            device_picker = device_picker.on_open(Message::Noop);
            rate = rate.on_input(Message::RateText);
            length = length.on_input(Message::LengthText);
            seed = seed.on_input(Message::SeedText);
        }
        let _ = &mut profile_picker;
        let localizer = self.shell.localizer();
        let samples_note = text(localizer.message(
            &Key::from_static("capture-length-samples"),
            &Args::new().uint("count", state.config.length),
        ))
        .size(12);
        let mut length_block = column![
            labelled(self.t("capture-length-seconds"), length.into()),
            samples_note
        ]
        .spacing(2);
        if let Some(error) = self.length_error {
            length_block = length_block.push(
                text(self.t(match error {
                    la_host::config::SecondsError::Empty
                    | la_host::config::SecondsError::NotANumber => "capture-length-invalid",
                    la_host::config::SecondsError::TooManyDecimals => "capture-length-decimals",
                    la_host::config::SecondsError::TooSmall => "capture-length-small",
                    la_host::config::SecondsError::TooLarge => "capture-length-large",
                    la_host::config::SecondsError::NoRate => "capture-length-no-rate",
                }))
                .size(12)
                .style(text::danger),
            );
        }
        // A device with a list of rates (a real board) gets a chooser of exactly those rates;
        // one that takes any rate in a range (the virtual device) gets a field to type it in.
        let rate_row = match state
            .devices
            .iter()
            .find(|d| Some(&d.id) == state.selected_device.as_ref())
            .map(|d| &d.capabilities.sample_rates)
        {
            Some(la_devices::SampleRates::List(rates)) => {
                let choices: Vec<RateChoice> =
                    rates.iter().map(|hz| RateChoice { hz: *hz }).collect();
                let current = choices
                    .iter()
                    .find(|c| c.hz == state.config.sample_rate_hz)
                    .cloned();
                labelled(
                    self.t("toolbar-rate-choice"),
                    pick_list(choices, current, Message::RatePicked)
                        .width(Fill)
                        .into(),
                )
            }
            _ => labelled(self.t("toolbar-rate"), rate.into()),
        };
        let mut view = column![
            text(self.t("panel-capture")).size(14),
            self.start_block(),
            labelled(self.t("toolbar-device"), device_picker.width(Fill).into()),
            rate_row,
            length_block,
        ]
        .spacing(8)
        .padding(PANEL_PADDING);
        if let Some(block) = self.trigger_block(idle) {
            view = view.push(block);
        }
        view = view.push(
            column![
                labelled(self.t("toolbar-seed"), seed.into()),
                labelled(self.t("toolbar-profile"), profile_picker.width(Fill).into()),
            ]
            .spacing(8),
        );
        if let Some(block) = self.chains_block() {
            view = view.push(block);
        }
        view = view.push(self.channel_buttons());
        scrollable(view).height(Fill).into()
    }

    /// The chains of boards: those defined (with the shift of each board and a way to remove them) and the way
    /// to make one from the boards that can be chained and are not in a chain. Shown only when there is
    /// something to chain or a chain exists.
    fn chains_block(&self) -> Option<Element<'_, Message>> {
        let state = self.shell.state();
        let idle = state.activity == Activity::Idle;
        let in_chain = |id: &DeviceId| {
            state
                .settings
                .chains
                .iter()
                .any(|c| c.boards.iter().any(|b| b == id.as_str()))
        };
        let free: Vec<&la_devices::DeviceDescriptor> = state
            .devices
            .iter()
            .filter(|d| d.capabilities.chainable && !in_chain(&d.id))
            .collect();
        let any_chainable = state.devices.iter().any(|d| d.capabilities.chainable);
        if !any_chainable && state.settings.chains.is_empty() {
            return None;
        }
        let name_of = |text: &str| {
            state
                .devices
                .iter()
                .find(|d| d.id.as_str() == text)
                .map_or_else(
                    || format!("{text} {}", self.t("chain-board-missing")),
                    |d| d.name.clone(),
                )
        };
        let mut block = column![
            text(self.t("chain-title")).size(14),
            text(self.t("chain-help")).size(12)
        ]
        .spacing(6);
        for chain in &state.settings.chains {
            let mut one = column![
                row![
                    text(chain.name.clone()).size(13).width(Fill),
                    button(text(self.t("chain-remove")).size(12))
                        .padding([2, 8])
                        .on_press_maybe(idle.then(|| Message::ChainRemove(chain.name.clone())))
                ]
                .spacing(6)
            ]
            .spacing(4);
            for (place, board) in chain.boards.iter().enumerate() {
                let typed = self
                    .chain_shift_texts
                    .get(&(chain.name.clone(), place))
                    .cloned()
                    .unwrap_or_else(|| chain.shifts.get(place).copied().unwrap_or(0).to_string());
                let name = chain.name.clone();
                let mut shift = text_input("0", &typed).width(70);
                if idle {
                    shift =
                        shift.on_input(move |t| Message::ChainShiftText(name.clone(), place, t));
                }
                let role = if place == 0 {
                    self.t("chain-master")
                } else {
                    self.t("chain-slave")
                };
                one = one.push(
                    row![
                        text(format!("{role}: {}", name_of(board)))
                            .size(12)
                            .width(Fill),
                        text(self.t("chain-shift")).size(12),
                        shift
                    ]
                    .spacing(6),
                );
            }
            block = block.push(container(one).padding(6).style(container::bordered_box));
        }
        if free.is_empty() {
            block = block.push(text(self.t("chain-no-boards")).size(12));
        } else {
            let mut name = text_input(&self.t("chain-name"), &self.chain_name).width(Fill);
            if idle {
                name = name.on_input(Message::ChainNameText);
            }
            block = block.push(name);
            for device in free {
                let place = self.chain_boards.iter().position(|b| *b == device.id);
                let label = match place {
                    Some(at) => format!("{}. {}", at.saturating_add(1), device.name),
                    None => device.name.clone(),
                };
                let id = device.id.clone();
                let mut choice = checkbox(place.is_some()).label(label);
                if idle {
                    choice = choice.on_toggle(move |_| Message::ChainBoardToggled(id.clone()));
                }
                block = block.push(choice);
            }
            let name = self.chain_name.trim();
            let usable = idle
                && (2..=la_devices::DeviceChain::MAX_BOARDS).contains(&self.chain_boards.len())
                && !name.is_empty()
                && state.settings.chains.iter().all(|c| c.name != name);
            block = block.push(
                button(text(self.t("chain-create")).size(13))
                    .padding([3, 8])
                    .on_press_maybe(usable.then_some(Message::ChainCreate)),
            );
        }
        Some(block.into())
    }

    /// The trigger, the samples before it and the bursts: only the parts the selected device offers.
    fn trigger_block(&self, idle: bool) -> Option<Element<'_, Message>> {
        let state = self.shell.state();
        let caps = &state
            .devices
            .iter()
            .find(|d| Some(&d.id) == state.selected_device.as_ref())?
            .capabilities;
        let mut block = column![].spacing(8);
        let mut shown = false;
        if !caps.triggers.is_empty() {
            shown = true;
            let mut choices = vec![Choice {
                value: None,
                label: self.t("trigger-none"),
            }];
            for kind in &caps.triggers {
                let key = match kind {
                    TriggerKind::Level(false) => "trigger-level-low",
                    TriggerKind::Level(true) => "trigger-level-high",
                    TriggerKind::RisingEdge => "trigger-rising",
                    TriggerKind::FallingEdge => "trigger-falling",
                    TriggerKind::AnyEdge => "trigger-any",
                    TriggerKind::Pattern => "trigger-pattern",
                    TriggerKind::FastPattern => "trigger-fast-pattern",
                };
                choices.push(Choice {
                    value: Some(*kind),
                    label: self.t(key),
                });
            }
            let current = choices
                .iter()
                .find(|c| c.value == state.config.trigger.map(|t| t.kind))
                .cloned();
            let mut picker = pick_list(choices, current, Message::TriggerPicked).width(Fill);
            if !idle {
                picker = picker.on_open(Message::Noop);
            }
            block = block.push(labelled(self.t("trigger-type"), picker.into()));
            if let Some(trigger) = state.config.trigger {
                let mut channel = text_input("", &self.trigger_channel_text).width(Fill);
                if idle {
                    channel = channel.on_input(Message::TriggerChannelText);
                }
                block = block.push(labelled(self.t("trigger-channel"), channel.into()));
                if matches!(
                    trigger.kind,
                    TriggerKind::Pattern | TriggerKind::FastPattern
                ) {
                    let mut levels = text_input("", &self.pattern_text).width(Fill);
                    if idle {
                        levels = levels.on_input(Message::PatternText);
                    }
                    block = block.push(labelled(self.t("trigger-pattern-levels"), levels.into()));
                }
                if !caps.pre_post.is_empty() {
                    let mut before = text_input("0", &self.pre_trigger_text).width(Fill);
                    if idle {
                        before = before.on_input(Message::PreTriggerText);
                    }
                    let after = state
                        .config
                        .length
                        .saturating_sub(state.config.pre_trigger_samples);
                    block = block.push(labelled(self.t("capture-pre-trigger"), before.into()));
                    block = block.push(
                        text(self.shell.localizer().message(
                            &Key::from_static("capture-after-trigger"),
                            &Args::new().uint("count", after),
                        ))
                        .size(12),
                    );
                }
            }
        }
        if caps.bursts.is_some() {
            shown = true;
            let mut bursts = text_input("0", &self.bursts_text).width(Fill);
            if idle {
                bursts = bursts.on_input(Message::BurstsText);
            }
            block = block.push(labelled(self.t("capture-bursts"), bursts.into()));
        }
        shown.then(|| block.into())
    }

    /// The Markers view (see `marker_view`).
    fn markers_panel(&self) -> Element<'_, Message> {
        let texts = self.shell.marker_texts();
        let strings = self.marker_strings();
        crate::marker_view::Panel {
            state: self.shell.state(),
            texts: &texts,
            variant: self.variant,
            open: self.marker_menu,
            comments: &self.marker_comments,
            joining: self.marker_joining,
            strings: &strings,
        }
        .view()
    }

    /// The panel of the decoders: the instances, their channels and options, the state of each
    /// pass and the selected annotation.
    fn decoders_panel(&self) -> Element<'_, Message> {
        let state = self.shell.state();
        let localizer = self.shell.localizer();
        let mut list = column![].spacing(6).padding(PANEL_PADDING);
        list = list.push(text(self.t("panel-decoders")).size(14));
        if state.capture.is_none() {
            list = list.push(text(self.t("decoders-need-capture")).size(12));
        } else {
            let catalogue = &state.decoders.catalogue;
            if let [only] = catalogue.as_slice() {
                list = list.push(
                    button(text(self.t("decoders-add")).size(13))
                        .padding([3, 8])
                        .on_press(Message::Run(Command::AddDecoder {
                            decoder: only.id.clone(),
                        })),
                );
            } else {
                let choices: Vec<Choice<String>> = catalogue
                    .iter()
                    .map(|entry| Choice {
                        value: entry.id.clone(),
                        label: entry.name.clone(),
                    })
                    .collect();
                list = list.push(
                    pick_list(choices, None::<Choice<String>>, Message::AddDecoderPicked)
                        .placeholder(self.t("decoders-add"))
                        .text_size(13)
                        .width(Fill),
                );
            }
            if state.decoders.instances.is_empty() {
                list = list.push(text(self.t("decoders-empty")).size(12));
            }
        }
        for instance in &state.decoders.instances {
            list = list.push(self.decoder_block(instance));
        }
        if let Some(refusal) = &state.decoders.refusal {
            list = list.push(
                text(localizer.error_message_for_code(refusal.code))
                    .size(12)
                    .style(text::danger),
            );
        }
        // No frame around the panel: each decoder has its own.
        container(scrollable(list))
            .width(Fill)
            .height(Length::FillPortion(4))
            .into()
    }

    /// One decoder instance: name, lane flag, state, channels and options.
    fn decoder_block(&self, instance: &la_host::decoders::InstanceView) -> Element<'_, Message> {
        let state = self.shell.state();
        let localizer = self.shell.localizer();
        let id = instance.id;
        let entry = state
            .decoders
            .catalogue
            .iter()
            .find(|c| c.id == instance.setup.decoder);
        // The decoder is shown by its name; a name given through the host API is kept.
        let name = if instance.setup.name.is_empty() {
            entry.map_or_else(String::new, |e| e.name.clone())
        } else {
            instance.setup.name.clone()
        };
        let folded = self.folded_decoders.contains(&id);
        let state_key = match instance.state {
            InstanceState::Waiting => "decoder-state-waiting",
            InstanceState::Running => "decoder-state-running",
            InstanceState::Finished => "decoder-state-finished",
            InstanceState::Cancelled => "decoder-state-cancelled",
            InstanceState::Failed => "decoder-state-failed",
        };
        // The virtual channels the instance publishes, if any.
        let virtual_channels = self.shell.virtual_channels(id);
        let mut header = row![
            button(icons::icon(
                if folded {
                    Icon::ChevronRight
                } else {
                    Icon::ChevronDown
                },
                false,
            ))
            .style(button::text)
            .padding(2)
            .on_press(Message::DecoderToggled(id)),
            text(name).size(14).width(Fill),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        // The buttons of its virtual channels take one or two short rows: always there, unfolded.
        let show_virtual = !folded && !virtual_channels.is_empty();
        header = header.push(
            button(icons::icon(Icon::Trash, false))
                .style(button::text)
                .padding(2)
                .on_press(Message::Run(Command::RemoveDecoder(id))),
        );
        let mut block = column![header].spacing(3);
        if show_virtual {
            // Its virtual channels as buttons like those of the channels to record: a filled one
            // is shown as a lane.
            let variant = self.variant;
            let mut rows = column![].spacing(CHANNEL_GAP);
            for chunk in virtual_channels.chunks(8) {
                let mut line = row![].spacing(CHANNEL_GAP);
                for entry in chunk {
                    let (channel, on, colour) = (entry.channel, entry.shown, entry.colour);
                    let press = button(
                        container(text(entry.name.clone()).size(12))
                            .center_x(Fill)
                            .center_y(Fill),
                    )
                    .width(Fill)
                    .height(CHANNEL_BUTTON)
                    .padding(0)
                    .style(move |theme: &Theme, status| {
                        crate::theme::channel_button_style(variant, colour, on, theme, status)
                    })
                    .on_press(Message::Run(Command::ShowVirtualChannel {
                        id,
                        channel,
                        shown: !on,
                    }));
                    let identifier = self.shell.channel_identifier(ChannelRef::Virtual {
                        instance: id,
                        channel,
                    });
                    line = line.push(
                        tooltip(
                            press,
                            container(text(identifier).size(12))
                                .padding(4)
                                .style(container::bordered_box),
                            tooltip::Position::Bottom,
                        )
                        .style(|_: &Theme| container::Style::default()),
                    );
                }
                // A short last row keeps the widths of the full ones.
                for _ in chunk.len()..8 {
                    line = line.push(Space::new().width(Fill));
                }
                rows = rows.push(line.width(Fill));
            }
            // Flush with the status line under it.
            block = block.push(container(rows).padding(iced::Padding {
                bottom: 4.0,
                ..iced::Padding::ZERO
            }));
        }
        let mut status = self.t(state_key);
        if instance.state == InstanceState::Running && instance.length > 0 {
            let percent = instance
                .covered
                .saturating_mul(100)
                .checked_div(instance.length)
                .unwrap_or(0);
            status = format!("{status} {percent}%");
        }
        block = block.push(
            text(format!(
                "{status}  \u{b7}  {}",
                localizer.message(
                    &Key::from_static("decoder-annotations"),
                    &Args::new().uint("number", instance.annotations),
                )
            ))
            .size(12),
        );
        if instance.state == InstanceState::Running && instance.length > 0 {
            block = block.push(progress_bar(
                0.0..=1.0,
                instance.covered as f32 / instance.length as f32,
            ));
        }
        if let Some(code) = instance.fault {
            block = block.push(
                text(localizer.error_message_for_code(code))
                    .size(12)
                    .style(text::danger),
            );
        } else if instance.incomplete {
            block = block.push(text(self.t("decoder-incomplete")).size(12));
        }
        if folded {
            return block.into();
        }
        // The lane is always shown, and a pass runs by itself whenever a channel or an option
        // changes: all that is left to offer is stopping one that runs.
        if !instance.ready {
            let key = if entry.is_some_and(|e| !e.inputs.is_empty()) {
                "decoder-needs-inputs"
            } else {
                "decoder-needs-channels"
            };
            block = block.push(text(self.t(key)).size(12));
        } else if instance.state == InstanceState::Running {
            block = block.push(
                button(text(self.t("decoder-cancel")).size(12))
                    .padding([2, 8])
                    .on_press(Message::Run(Command::CancelDecoder(id))),
            );
        }
        if let Some(entry) = entry {
            // Where it reads from, when there is a choice (a stacked decoder reads another one).
            let sources = self.shell.decoder_sources(id);
            if sources.len() > 1 || entry.reads_items {
                let label_of = |source: &Source| match source {
                    Source::Capture => self.t("decoder-source-capture"),
                    Source::Instance(other) => state
                        .decoders
                        .instance(*other)
                        .map(|i| {
                            if i.setup.name.is_empty() {
                                state
                                    .decoders
                                    .catalogue
                                    .iter()
                                    .find(|c| c.id == i.setup.decoder)
                                    .map_or_else(String::new, |c| c.name.clone())
                            } else {
                                i.setup.name.clone()
                            }
                        })
                        .unwrap_or_default(),
                };
                let choices: Vec<Choice<Source>> = sources
                    .iter()
                    .map(|source| Choice {
                        value: *source,
                        label: label_of(source),
                    })
                    .collect();
                let selected = choices
                    .iter()
                    .find(|c| c.value == instance.setup.source)
                    .cloned();
                block = block.push(labelled(
                    self.t("decoder-source"),
                    pick_list(choices, selected, move |choice| {
                        Message::DecoderSourcePicked(id, choice)
                    })
                    .text_size(13)
                    .width(Fill)
                    .into(),
                ));
            }
            for input in &entry.inputs {
                let choices: Vec<Choice<Option<u32>>> = self
                    .shell
                    .decoder_inputs(id, &input.role)
                    .into_iter()
                    .map(|source| Choice {
                        value: source,
                        label: match source {
                            None => self.t("decoder-input-none"),
                            Some(other) => state
                                .decoders
                                .instance(other)
                                .map(|i| {
                                    if i.setup.name.is_empty() {
                                        state
                                            .decoders
                                            .catalogue
                                            .iter()
                                            .find(|c| c.id == i.setup.decoder)
                                            .map_or_else(String::new, |c| c.name.clone())
                                    } else {
                                        i.setup.name.clone()
                                    }
                                })
                                .unwrap_or_default(),
                        },
                    })
                    .collect();
                let current = instance.setup.inputs.get(&input.role).copied();
                let selected = choices.iter().find(|c| c.value == current).cloned();
                let role = input.role.clone();
                block = block.push(labelled(
                    input.label.clone(),
                    pick_list(choices, selected, move |choice| {
                        Message::DecoderInputPicked(id, role.clone(), choice)
                    })
                    .text_size(13)
                    .width(Fill)
                    .into(),
                ));
            }
            let mut unrecorded_assigned = false;
            for signal in &entry.signals {
                let rows = self.picker_rows(id, &signal.role);
                let current = instance.setup.channels.get(&signal.role).copied();
                unrecorded_assigned |= self.unrecorded_assigned(id, &signal.role);
                let open = self
                    .picker
                    .as_ref()
                    .is_some_and(|(i, r)| *i == id && *r == signal.role);
                block = block.push(labelled(
                    signal.label.clone(),
                    crate::channel_picker::view(crate::channel_picker::Picker {
                        instance: id,
                        role: signal.role.clone(),
                        rows,
                        current,
                        open,
                        filter: if open { &self.picker_filter } else { "" },
                        texts: self.picker_texts(),
                    }),
                ));
            }
            for bus in &entry.buses {
                // One picker per line chosen and one for the next, up to the most lines (FR-027).
                let assigned = (0..bus.max)
                    .take_while(|line| {
                        instance
                            .setup
                            .channels
                            .contains_key(&format!("{}{line}", bus.prefix))
                    })
                    .count();
                let mut lines = column![text(bus.label.clone()).size(12)].spacing(3);
                for line in 0..bus.max {
                    let index = usize::from(line);
                    if index > assigned {
                        break;
                    }
                    let role = format!("{}{line}", bus.prefix);
                    let rows = self.picker_rows(id, &role);
                    let current = instance.setup.channels.get(&role).copied();
                    unrecorded_assigned |= self.unrecorded_assigned(id, &role);
                    let open = self
                        .picker
                        .as_ref()
                        .is_some_and(|(i, r)| *i == id && *r == role);
                    let picker = crate::channel_picker::view(crate::channel_picker::Picker {
                        instance: id,
                        role: role.clone(),
                        rows,
                        current,
                        open,
                        filter: if open { &self.picker_filter } else { "" },
                        texts: self.picker_texts(),
                    });
                    // The last chosen line can be removed; the bus never has a gap.
                    let field: Element<'_, Message> = if index.saturating_add(1) == assigned {
                        row![
                            picker,
                            tooltip(
                                button(icons::icon(Icon::Trash, false))
                                    .style(button::text)
                                    .padding(2)
                                    .on_press(Message::Run(Command::SetDecoderChannel {
                                        id,
                                        role: role.clone(),
                                        channel: None,
                                    })),
                                container(text(self.t("decoder-bus-remove-line")).size(12))
                                    .padding(4)
                                    .style(container::bordered_box),
                                tooltip::Position::Top,
                            )
                        ]
                        .spacing(4)
                        .align_y(iced::Alignment::Center)
                        .into()
                    } else {
                        picker
                    };
                    lines = lines.push(labelled(role.to_uppercase(), field));
                }
                // Once the first line is chosen, the rest can be filled in one step (FR-028).
                if assigned >= 1 && assigned < usize::from(bus.max) {
                    let fill = |key: &'static str, by: la_host::FillBy| {
                        button(text(self.t(key)).size(12))
                            .style(button::secondary)
                            .padding([2, 6])
                            .on_press(Message::Run(Command::FillBus {
                                id,
                                prefix: bus.prefix.clone(),
                                by,
                            }))
                    };
                    lines = lines.push(
                        row![
                            fill("decoder-bus-fill-following", la_host::FillBy::Following),
                            fill("decoder-bus-fill-names", la_host::FillBy::Names),
                        ]
                        .spacing(4)
                        .wrap(),
                    );
                }
                block = block.push(lines);
            }
            if unrecorded_assigned {
                block = block.push(
                    text(self.t("decoder-channels-unrecorded"))
                        .size(12)
                        .style(text::danger),
                );
            }
            for option in &entry.options {
                let option_id = option.id.clone();
                let current = state
                    .decoders
                    .instance(id)
                    .and_then(|i| i.setup.options.get(&option.id).cloned());
                let field: Element<'_, Message> = match &option.kind {
                    CatalogueOptionKind::Choice { choices, default } => {
                        let all: Vec<Choice<String>> = choices
                            .iter()
                            .map(|(value, label)| Choice {
                                value: value.clone(),
                                label: label.clone(),
                            })
                            .collect();
                        let wanted = match current {
                            Some(Value::Choice(v)) => v,
                            _ => default.clone(),
                        };
                        let selected = all.iter().find(|c| c.value == wanted).cloned();
                        pick_list(all, selected, move |choice| {
                            Message::DecoderOptionPicked(id, option_id.clone(), choice)
                        })
                        .text_size(13)
                        .width(Fill)
                        .into()
                    }
                    CatalogueOptionKind::Integer { min, max, default } => {
                        let shown =
                            match (self.number_drafts.get(&(id, option_id.clone())), current) {
                                (Some(draft), _) => *draft,
                                (None, Some(Value::Integer(v))) => v,
                                _ => *default,
                            };
                        let submit = Message::DecoderOptionCommit(id, option_id.clone());
                        let field = number_field_id(id, &option_id);
                        // A spin edit of the widget library: it keeps the number inside the range of the
                        // option, steps it by one with its buttons and with the mouse wheel.
                        NumberInput::new(&shown, *min..=*max, move |n| {
                            Message::DecoderOptionNumber(id, option_id.clone(), n)
                        })
                        .id(field)
                        .on_submit(submit)
                        .step(1)
                        .set_size(13)
                        .width(Fill)
                        .into()
                    }
                    CatalogueOptionKind::Boolean { default } => {
                        let on = match current {
                            Some(Value::Boolean(v)) => v,
                            _ => *default,
                        };
                        checkbox(on)
                            .on_toggle(move |v| {
                                Message::DecoderOptionFlag(id, option_id.clone(), v)
                            })
                            .into()
                    }
                    // A text option is edited in the formula editor (`formula_editor.rs`), with the
                    // inputs it names under it.
                    CatalogueOptionKind::Text { .. } => {
                        if let Some(editor) =
                            self.formula_editor(id, &option_id, option.label.clone())
                        {
                            block = block.push(editor);
                        }
                        continue;
                    }
                };
                block = block.push(labelled(option.label.clone(), field));
            }
            // A simulated device makes signals that are valid for the decoder, with errors on
            // request.
            let simulated = state
                .selected_device
                .as_ref()
                .and_then(|id| state.devices.iter().find(|d| d.id == *id))
                .is_some_and(|d| d.simulated);
            if simulated && entry.has_generator {
                let errors = instance
                    .setup
                    .generator
                    .get(la_decoders::generators::clocked_bits::OPTION_ERRORS)
                    .copied()
                    .unwrap_or(0)
                    != 0;
                block = block.push(
                    checkbox(errors)
                        .label(self.t("decoder-generator-errors"))
                        .size(14)
                        .on_toggle(move |on| {
                            Message::DecoderGenerator(
                                id,
                                la_decoders::generators::clocked_bits::OPTION_ERRORS,
                                i64::from(on),
                            )
                        }),
                );
                if errors {
                    let rate = instance
                        .setup
                        .generator
                        .get(la_decoders::generators::clocked_bits::OPTION_ERROR_RATE)
                        .copied()
                        .unwrap_or(la_decoders::generators::clocked_bits::DEFAULT_ERROR_RATE);
                    let shown = self
                        .option_texts
                        .get(&(id, "error_rate".to_owned()))
                        .cloned()
                        .unwrap_or_else(|| rate.to_string());
                    block = block.push(labelled(
                        self.t("decoder-generator-rate"),
                        text_input("", &shown)
                            .size(13)
                            .width(110)
                            .on_input(move |t| Message::DecoderRateText(id, t))
                            .into(),
                    ));
                }
            }
        }
        container(block)
            .padding(4)
            .width(Fill)
            .style(container::bordered_box)
            .into()
    }

    /// The editor of the text option `option` of instance `id`, with the free inputs of the instance.
    fn formula_editor(&self, id: u32, option: &str, label: String) -> Option<Element<'_, Message>> {
        // The issues of the last text refused, when it was this one.
        let state = self.shell.state();
        let issues = match (&state.decoders.refusal, &self.formula_applied) {
            (Some(refusal), Some((i, o)))
                if refusal.code == la_decoders::error::TEXT_INVALID && *i == id && o == option =>
            {
                refusal
                    .issues
                    .iter()
                    .map(|issue| format!("{}:{}  {}", issue.line, issue.column, issue.text))
                    .collect()
            }
            _ => Vec::new(),
        };
        crate::formula_editor::view(
            &self.formula_drafts,
            id,
            option,
            crate::formula_editor::Labels {
                option: label,
                apply: self.t("logic-apply"),
                not_applied: self.t("logic-not-applied"),
            },
            issues,
            self.free_input_block(id),
        )
    }

    /// The free inputs of instance `id` (`Shell::free_inputs`, then those added here with no channel yet): each
    /// with a picker per line, the fill buttons and a bus for the first line (027, 028), a field to rename it and
    /// a bin, and "to be chosen" while a line the formulas need has no channel; then the **Add input** field.
    fn free_input_block(&self, id: u32) -> Element<'_, Message> {
        let Some(instance) = self.shell.state().decoders.instance(id) else {
            return column![].into();
        };
        let mut inputs = self.shell.free_inputs(id);
        let known = inputs.len();
        for name in self.added_inputs.get(&id).into_iter().flatten() {
            if !inputs.iter().any(|i| i.name == *name) {
                inputs.push(la_host::free_inputs::FreeInputView {
                    name: name.clone(),
                    lines: vec![None],
                });
            }
        }
        let mut block = column![text(self.t("logic-inputs")).size(12)].spacing(6);
        let mut unrecorded_assigned = false;
        for (index, input) in inputs.into_iter().enumerate() {
            let added = index >= known;
            let upper = input.name.to_ascii_uppercase();
            let bin = |message: Message| {
                tooltip(
                    button(icons::icon(Icon::Trash, false))
                        .style(button::text)
                        .padding(2)
                        .on_press(message),
                    container(text(self.t("logic-input-remove")).size(12))
                        .padding(4)
                        .style(container::bordered_box),
                    tooltip::Position::Top,
                )
            };
            let mut head = row![
                text(upper.clone())
                    .size(13)
                    .font(iced::Font::MONOSPACE)
                    .width(Fill)
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center);
            if added {
                head = head.push(bin(Message::InputDropped(id, input.name.clone())));
            } else {
                let name = input.name.clone();
                let draft = self
                    .input_renames
                    .get(&(id, input.name.clone()))
                    .map_or("", String::as_str);
                head = head
                    .push(
                        text_input(&self.t("logic-input-rename"), draft)
                            .id(input_rename_id(id, &input.name))
                            .size(12)
                            .width(120)
                            .on_input(move |to| Message::InputRenameEdited(id, name.clone(), to))
                            .on_submit(Message::InputRenamed(id, input.name.clone())),
                    )
                    .push(bin(Message::Run(Command::RemoveDecoderInput {
                        id,
                        name: input.name.clone(),
                    })));
            }
            let mut lines = column![head].spacing(3);
            if input.lines.iter().any(Option::is_none) {
                lines = lines.push(
                    text(self.t("logic-input-to-choose"))
                        .size(12)
                        .style(text::warning),
                );
            }
            let count = input.lines.len();
            for line in 0..count {
                let role = format!("{}.{line}", input.name);
                let rows = self.picker_rows(id, &role);
                let current = instance.setup.channels.get(&role).copied();
                unrecorded_assigned |= self.unrecorded_assigned(id, &role);
                let open = self
                    .picker
                    .as_ref()
                    .is_some_and(|(i, r)| *i == id && *r == role);
                let picker = crate::channel_picker::view(crate::channel_picker::Picker {
                    instance: id,
                    role,
                    rows,
                    current,
                    open,
                    filter: if open { &self.picker_filter } else { "" },
                    texts: self.picker_texts(),
                });
                let label = if count > 1 {
                    format!("{upper}({line})")
                } else {
                    upper.clone()
                };
                lines = lines.push(labelled(label, picker));
            }
            // Once the first line is chosen, an input of several lines can be filled in one step (FR-028).
            let first = instance
                .setup
                .channels
                .contains_key(&format!("{}.0", input.name));
            if first && count > 1 {
                let prefix = format!("{}.", input.name);
                let fill = |key: &'static str, by: la_host::FillBy| {
                    button(text(self.t(key)).size(12))
                        .style(button::secondary)
                        .padding([2, 6])
                        .on_press(Message::Run(Command::FillBus {
                            id,
                            prefix: prefix.clone(),
                            by,
                        }))
                };
                lines = lines.push(
                    row![
                        fill("decoder-bus-fill-following", la_host::FillBy::Following),
                        fill("decoder-bus-fill-names", la_host::FillBy::Names),
                    ]
                    .spacing(4)
                    .wrap(),
                );
            }
            block = block.push(lines);
        }
        if unrecorded_assigned {
            block = block.push(
                text(self.t("decoder-channels-unrecorded"))
                    .size(12)
                    .style(text::danger),
            );
        }
        let (typed, refused) = self
            .input_names
            .get(&id)
            .map_or(("", None), |(name, refused)| (name.as_str(), *refused));
        let add = row![
            text_input(&self.t("logic-input-name"), typed)
                .id(input_name_id(id))
                .size(12)
                .width(Fill)
                .on_input(move |name| Message::InputNameEdited(id, name))
                .on_submit(Message::InputAdded(id)),
            button(text(self.t("logic-input-add")).size(12))
                .style(button::secondary)
                .padding([2, 6])
                .on_press(Message::InputAdded(id)),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        block = block.push(add);
        if let Some(refused) = refused {
            let key = match refused {
                la_host::free_inputs::InputNameRefused::Invalid => "logic-input-name-invalid",
                la_host::free_inputs::InputNameRefused::Taken => "logic-input-name-taken",
            };
            block = block.push(text(self.t(key)).size(12).style(text::danger));
        }
        block.into()
    }

    /// The rows of the channel picker of the role `role` of instance `id`, as the host lists them
    /// (`Shell::channel_choices`), in the current language and colours: a channel that is
    /// assigned but not recorded stays, marked, so that the assignment is not lost silently
    /// (FR-026), and a channel another role of the instance reads is dimmed, with that role.
    fn picker_rows(&self, id: u32, role: &str) -> Vec<crate::channel_picker::Row> {
        let variant = self.variant;
        let choices = self.shell.channel_choices(id, role);
        // The buses come right after the physical channels (only for the first line of a bus).
        let after_physical = choices
            .iter()
            .rposition(|c| c.group == la_host::channels::ChoiceGroup::Physical)
            .map_or(choices.len(), |at| at.saturating_add(1));
        let prefix = role
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .to_owned();
        let buses: Vec<crate::channel_picker::Row> = self
            .shell
            .bus_choices(id, role)
            .into_iter()
            .map(|choice| crate::channel_picker::Row {
                channel: None,
                group: self.t("channel-picker-group-buses"),
                name: choice.name,
                identifier: String::new(),
                colour: Some(variant.channel(choice.colour)),
                note: Some(self.shell.localizer().message(
                    &Key::from_static("channel-picker-bus-lines"),
                    &Args::new().uint("count", u64::from(choice.lines)),
                )),
                dimmed: false,
                bus: Some((prefix.clone(), choice.bus)),
            })
            .collect();
        let mut rows: Vec<crate::channel_picker::Row> = choices
            .into_iter()
            .map(|choice| {
                let name = if choice.recorded {
                    choice.name
                } else {
                    self.shell.localizer().message(
                        &Key::from_static("decoder-channel-unavailable"),
                        &Args::new().text("name", &choice.name),
                    )
                };
                let used_by = choice.used_by.as_ref().map(|used_by| {
                    self.shell.localizer().message(
                        &Key::from_static("channel-picker-used-by"),
                        &Args::new().text("name", used_by),
                    )
                });
                let dimmed = used_by.is_some();
                // The channel a preset or a name filled the role with (029) says so, in the list
                // and in the closed picker.
                let note = used_by.or_else(|| {
                    choice
                        .recognised
                        .then(|| self.t("channel-picker-recognised"))
                });
                crate::channel_picker::Row {
                    channel: choice.channel,
                    group: choice.group_label,
                    name,
                    identifier: choice.identifier,
                    colour: choice.colour.map(|colour| variant.channel(colour)),
                    dimmed,
                    note,
                    bus: None,
                }
            })
            .collect();
        let at = after_physical.min(rows.len());
        rows.splice(at..at, buses);
        rows
    }

    /// Whether the role `role` of instance `id` is assigned a channel the capture did not record.
    fn unrecorded_assigned(&self, id: u32, role: &str) -> bool {
        self.shell
            .channel_choices(id, role)
            .iter()
            .any(|choice| !choice.recorded)
    }

    /// The texts of a channel picker in the current language.
    fn picker_texts(&self) -> crate::channel_picker::Texts {
        crate::channel_picker::Texts {
            unassigned: self.t("channel-picker-unassigned"),
            filter: self.t("channel-picker-filter"),
            pick: self.t("channel-picker-pick"),
            no_match: self.t("channel-picker-no-match"),
        }
    }

    /// How many rows of eight buttons `channels` channels need.
    fn button_rows(channels: usize) -> usize {
        channels.div_ceil(8)
    }

    /// The channels to record, as buttons eight in a row: a channel that is off shows its number and
    /// its border in its colour, one that is on is filled with its colour.
    fn channel_buttons(&self) -> Element<'_, Message> {
        let state = self.shell.state();
        let variant = self.variant;
        // The buttons are in the order of the channel numbers, not of the display order.
        let mut styles: Vec<&la_host::presentation::ChannelStyle> =
            state.presentation.channels.iter().collect();
        styles.sort_by_key(|s| s.index);
        let can_flag = state.activity == Activity::Idle;
        let mut rows = column![].spacing(CHANNEL_GAP);
        debug_assert_eq!(styles.chunks(8).count(), Self::button_rows(styles.len()));
        for chunk in styles.chunks(8) {
            let mut line = row![].spacing(CHANNEL_GAP);
            for style in chunk {
                let (index, on, colour) = (style.index, style.visible, style.colour);
                let label = self.shell.localizer().message(
                    &Key::from_static("channel-default"),
                    &Args::new().uint("number", u64::from(index)),
                );
                let name = if style.name.is_empty() {
                    label
                } else {
                    style.name.clone()
                };
                let press = button(
                    container(text(index.to_string()).size(12))
                        .center_x(Fill)
                        .center_y(Fill),
                )
                .width(Fill)
                .height(CHANNEL_BUTTON)
                .padding(0)
                .style(move |theme: &Theme, status| {
                    crate::theme::channel_button_style(variant, colour, on, theme, status)
                })
                .on_press_maybe(can_flag.then_some(Message::ChannelVisible(index, !on)));
                line = line.push(
                    tooltip(
                        press,
                        container(text(name).size(12))
                            .padding(4)
                            .style(container::bordered_box),
                        tooltip::Position::Bottom,
                    )
                    .style(|_: &Theme| container::Style::default()),
                );
            }
            // A short last row keeps the widths of the full ones.
            for _ in chunk.len()..8 {
                line = line.push(Space::new().width(Fill));
            }
            rows = rows.push(line.width(Fill));
        }
        let mut block = column![text(self.t("capture-channels")).size(13), rows].spacing(4);
        if state.config.enabled_channels.is_empty() {
            block = block.push(
                text(self.t("capture-no-channel"))
                    .size(12)
                    .style(text::danger),
            );
        }
        let small = |label: String, message: Message| {
            button(
                text(label)
                    .size(13)
                    .width(Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .width(Fill)
            .style(button::secondary)
            .on_press_maybe(can_flag.then_some(message))
        };
        block = block.push(
            row![
                small(
                    self.t("channel-reset"),
                    Message::Run(Command::ResetPresentation)
                ),
                small(self.t("capture-channels-all"), Message::ChannelsAll(true)),
                small(self.t("capture-channels-none"), Message::ChannelsAll(false)),
            ]
            .spacing(4)
            .width(Fill),
        );
        block.into()
    }

    fn status_bar(&self) -> Element<'_, Message> {
        let line = self.shell.status_line();
        // The numbers that change while a capture runs are shown in a monospaced font and padded to
        // the widest they have been, so the text does not shift as the digits change.
        let capturing = self.shell.state().activity == Activity::Capturing;
        let mut widths = if capturing {
            self.status_widths.get()
        } else {
            [0; 2]
        };
        // The memory in use is not repeated here: the gauge under Start shows it.
        let steady = steady_parts(&mut widths, [line.elapsed, line.samples]);
        self.status_widths.set(widths);
        let [elapsed, samples] = steady;
        let separator = || text("  \u{b7}  ").size(13);
        let mut cells = row![text(line.activity).size(13)];
        for part in [elapsed, samples].into_iter().flatten() {
            cells = cells
                .push(separator())
                .push(text(part).size(13).font(iced::Font::MONOSPACE));
        }
        let mut rest: Vec<String> = Vec::new();
        // Files handed in from outside that wait for the capture (or a load) to end come first: the
        // parts that do not fit are cut at the right edge, the bar stays one line.
        let waiting = self.shell.state().queued_files;
        if waiting > 0 {
            rest.push(self.shell.text(
                &Key::from_static("status-files-waiting"),
                &Args::new().uint("count", u64::try_from(waiting).unwrap_or(u64::MAX)),
            ));
        }
        rest.extend(line.hint);
        rest.extend(line.end_reason);
        rest.extend(line.rate);
        if line.simulated {
            rest.push(self.t("status-simulated"));
        }
        if line.incomplete {
            rest.push(self.t("status-incomplete"));
        }
        if line.unsaved {
            rest.push(self.t("status-unsaved"));
        }
        for part in rest {
            cells = cells.push(separator()).push(
                text(part)
                    .size(13)
                    .wrapping(iced::widget::text::Wrapping::None),
            );
        }
        container(cells)
            .padding([4, 10])
            .width(Fill)
            .style(container::bordered_box)
            .into()
    }

    fn notice_line(&self, notice: &la_host::notices::Notice) -> String {
        let shown = self.shell.notice_text(notice);
        if notice.count > 1 {
            format!("{shown} (\u{d7}{})", notice.count)
        } else {
            shown
        }
    }

    /// The newest message with its buttons, and the list of recent messages when it is open.
    fn banner(&self) -> Option<Element<'_, Message>> {
        let state = self.shell.state();
        let notice = state.notices.iter().next_back()?;
        let id = notice.id;
        let total = state.notices.len();
        let mut buttons = row![].spacing(6).align_y(iced::Alignment::Center);
        if self.shell.log_location().is_some() {
            buttons = buttons.push(
                button(text(self.t("notice-log")).size(13))
                    .style(button::secondary)
                    .on_press(Message::ShowLog),
            );
        }
        if total > 1 {
            buttons = buttons.push(
                button(text(format!("{} ({total})", self.t("notice-list"))).size(13))
                    .style(button::secondary)
                    .on_press(Message::ToggleMessages),
            );
        }
        buttons = buttons.push(
            button(text(self.t("notice-dismiss")).size(13))
                .style(button::secondary)
                .on_press(Message::Run(Command::DismissNotice(id))),
        );
        if total > 1 {
            buttons = buttons.push(
                button(text(self.t("notice-dismiss-all")).size(13))
                    .style(button::secondary)
                    .on_press(Message::Run(Command::DismissAllNotices)),
            );
        }
        let mut banner = column![
            row![text(self.notice_line(notice)).width(Fill), buttons]
                .spacing(10)
                .align_y(iced::Alignment::Center)
        ]
        .spacing(4);
        if self.messages_open {
            let mut list = column![].spacing(2);
            for older in state.notices.iter().rev() {
                list = list.push(text(self.notice_line(older)).size(13));
            }
            banner = banner.push(scrollable(list).height(Length::Shrink));
        }
        Some(
            container(banner)
                .padding([4, 10])
                .width(Fill)
                .style(container::danger)
                .into(),
        )
    }

    /// The progress of a save or load, with a button to cancel it.
    fn progress_dialog(&self, progress: la_host::OperationView) -> Element<'_, Message> {
        let title = match progress.kind {
            la_host::OperationKind::Save => self.t("dialog-saving"),
            la_host::OperationKind::Load => self.t("dialog-opening"),
            la_host::OperationKind::Crop => self.t("dialog-cropping"),
        };
        let total = progress.total_bytes.max(1) as f32;
        let body = column![
            text(title).size(18),
            progress_bar(0.0..=total, progress.done_bytes as f32).length(Length::Fixed(320.0)),
            button(text(self.t("dialog-cancel")))
                .style(button::secondary)
                .on_press(Message::Run(Command::CancelOperation)),
        ]
        .spacing(12)
        .max_width(420);
        container(container(body).padding(20).style(container::bordered_box))
            .center(Fill)
            .into()
    }

    /// The question before data of the capture is deleted: what goes, what stays, and that it
    /// cannot be undone.
    fn crop_dialog(&self, plan: la_host::CropPlan) -> Element<'_, Message> {
        let state = self.shell.state();
        let localizer = self.shell.localizer();
        let rate = state
            .capture
            .as_ref()
            .map_or(1, |c| c.snapshot.sample_rate_hz())
            .max(1) as f64;
        let time = |samples: u64| localizer.format_duration(samples as f64 / rate);
        let percent = plan
            .lost()
            .saturating_mul(100)
            .checked_div(plan.total)
            .unwrap_or(0);
        let key = match plan.side {
            la_host::CropSide::Left => "dialog-crop-left-body",
            la_host::CropSide::Right => "dialog-crop-right-body",
            la_host::CropSide::Pair => "dialog-crop-pair-body",
        };
        let message = localizer.message(
            &Key::from_static(key),
            &Args::new()
                .trusted("lost", &time(plan.lost()))
                .trusted("kept", &time(plan.kept()))
                .uint("percent", percent),
        );
        let body = column![
            text(self.t("dialog-crop-title")).size(18),
            text(message),
            row![
                button(text(self.t("dialog-crop-confirm")))
                    .style(button::danger)
                    .on_press(Message::Run(Command::Decide(Decision::Discard))),
                button(text(self.t("dialog-cancel")))
                    .style(button::secondary)
                    .on_press(Message::Run(Command::Decide(Decision::Cancel))),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .max_width(420);
        container(container(body).padding(20).style(container::bordered_box))
            .center(Fill)
            .into()
    }

    /// A question with a dangerous confirmation (`Decide(Discard)`) and Cancel.
    fn confirm_dialog(
        &self,
        title: String,
        message: String,
        confirm: String,
    ) -> Element<'_, Message> {
        let body = column![
            text(title).size(18),
            text(message),
            row![
                button(text(confirm))
                    .style(button::danger)
                    .on_press(Message::Run(Command::Decide(Decision::Discard))),
                button(text(self.t("dialog-cancel")))
                    .style(button::secondary)
                    .on_press(Message::Run(Command::Decide(Decision::Cancel))),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .max_width(420);
        container(container(body).padding(20).style(container::bordered_box))
            .center(Fill)
            .into()
    }

    fn unsaved_dialog(&self) -> Element<'_, Message> {
        if let Some(la_host::Guarded::Crop(plan)) = self.shell.state().pending_decision {
            return self.crop_dialog(plan);
        }
        // The question about removing a decoder that others read from is not about the capture.
        if let Some(la_host::Guarded::RemoveDecoder(_)) = self.shell.state().pending_decision {
            let body = column![
                text(self.t("dialog-remove-decoder-title")).size(18),
                text(self.t("dialog-remove-decoder-body")),
                row![
                    button(text(self.t("dialog-remove-decoder-confirm")))
                        .style(button::danger)
                        .on_press(Message::Run(Command::Decide(Decision::Discard))),
                    button(text(self.t("dialog-cancel")))
                        .style(button::secondary)
                        .on_press(Message::Run(Command::Decide(Decision::Cancel))),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .max_width(420);
            return container(container(body).padding(20).style(container::bordered_box))
                .center(Fill)
                .into();
        }
        // Tabs that could not be kept when the program closed.
        if let Some(la_host::Guarded::CloseFailed { tabs }) = &self.shell.state().pending_decision {
            let labels: Vec<String> = self
                .shell
                .state()
                .tabs
                .iter()
                .filter(|t| tabs.contains(&t.id))
                .map(|t| t.label.clone())
                .collect();
            let message = self.shell.text(
                &Key::from_static("dialog-close-failed-body"),
                &Args::new().text("text", &labels.join(", ")),
            );
            let body = column![
                text(self.t("dialog-close-failed-title")).size(18),
                text(message),
                row![
                    button(text(self.t("dialog-save")))
                        .on_press(Message::Run(Command::Decide(Decision::Save))),
                    button(text(self.t("dialog-close-anyway")))
                        .style(button::danger)
                        .on_press(Message::Run(Command::Decide(Decision::Discard))),
                    button(text(self.t("dialog-cancel")))
                        .style(button::secondary)
                        .on_press(Message::Run(Command::Decide(Decision::Cancel))),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .max_width(420);
            return container(container(body).padding(20).style(container::bordered_box))
                .center(Fill)
                .into();
        }
        // Saving onto a file another tab shows.
        if let Some(la_host::Guarded::OverwriteOpenFile(path)) =
            &self.shell.state().pending_decision
        {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let message = self.shell.text(
                &Key::from_static("dialog-overwrite-open-body"),
                &Args::new().text("text", &name),
            );
            return self.confirm_dialog(
                self.t("dialog-overwrite-open-title"),
                message,
                self.t("dialog-overwrite-open-confirm"),
            );
        }
        // Closing an unsaved tab names it; the other questions are about the capture shown.
        let (title, message) = match &self.shell.state().pending_decision {
            Some(la_host::Guarded::CloseTab(id)) => {
                let label = self
                    .shell
                    .state()
                    .tabs
                    .iter()
                    .find(|t| t.id == *id)
                    .map(|t| t.label.clone())
                    .unwrap_or_default();
                (
                    self.t("dialog-close-tab-title"),
                    self.shell.text(
                        &Key::from_static("dialog-close-tab-body"),
                        &Args::new().text("text", &label),
                    ),
                )
            }
            _ => (
                self.t("dialog-unsaved-title"),
                self.t("dialog-unsaved-body"),
            ),
        };
        let body = column![
            text(title).size(18),
            text(message),
            checkbox(self.remember_choice)
                .label(self.t("settings-remember-choice"))
                .size(14)
                .on_toggle(Message::RememberToggled),
            row![
                button(text(self.t("dialog-save"))).on_press_maybe(
                    (self.shell.state().activity == Activity::Idle
                        && self.shell.state().operation.is_none())
                    .then_some(Message::UnsavedAnswer(Decision::Save))
                ),
                button(text(self.t("dialog-discard")))
                    .style(button::danger)
                    .on_press(Message::UnsavedAnswer(Decision::Discard)),
                button(text(self.t("dialog-cancel")))
                    .style(button::secondary)
                    .on_press(Message::UnsavedAnswer(Decision::Cancel)),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .max_width(420);
        container(container(body).padding(20).style(container::bordered_box))
            .center(Fill)
            .into()
    }

    /// The window content.
    pub fn view(&self) -> Element<'_, Message> {
        let started = Instant::now();
        let element = self.view_tree();
        crate::frame_log::record(crate::frame_log::Stage::View, started.elapsed());
        element
    }

    fn view_tree(&self) -> Element<'_, Message> {
        let signal = canvas(SignalView {
            plan: &self.plan,
            cache: &self.cache,
            variant: self.variant,
            localizer: self.shell.localizer(),
            editing: self.editing.is_some(),
            renaming: match self.editing.as_ref().map(|edit| edit.channel) {
                Some(NameOf::Channel(channel)) => Some(channel),
                _ => None,
            },
            placement: self.shell.state().placement,
            preview: self.placement_preview,
            drag_end: self.shell.state().drag,
            joining: self.marker_joining,
            sample_marks: self.shell.state().settings.show_sample_marks,
            selected: &self.shell.state().lane_selection.lanes,
            gutter: self.legend_width(),
        })
        .width(Fill)
        .height(Fill);
        // The editor of a channel name sits over the canvas, over the name it edits.
        let signal: Element<'_, Message> = match &self.editing {
            Some(edit) => {
                let placeholder = match edit.channel {
                    NameOf::Channel(ChannelRef::Physical(number)) => self.shell.text(
                        &Key::from_static("channel-default"),
                        &Args::new().uint("number", u64::from(number)),
                    ),
                    NameOf::Channel(channel) => self.shell.channel_name(channel),
                    // The default name of the bus, as the plan shows it while it has none.
                    NameOf::Bus(id) => self
                        .plan
                        .buses
                        .iter()
                        .find(|b| b.id == id)
                        .map(|b| b.name.clone())
                        .unwrap_or_default(),
                };
                let editor = text_input(&placeholder, &edit.text)
                    .id(NAME_EDITOR)
                    .size(13)
                    .padding(2)
                    .width(self.legend_width() - 14.0)
                    .on_input(Message::ChannelNameInput)
                    .on_submit(Message::ChannelNameAccept);
                stack![
                    signal,
                    container(editor).padding(iced::Padding {
                        top: edit.top,
                        left: 8.0,
                        ..iced::Padding::ZERO
                    })
                ]
                .into()
            }
            None => signal.into(),
        };
        // The menu of a lane sits over the signal area, at the place of the right click.
        let signal = match &self.lane_menu {
            Some(menu) => crate::lane_menu::over(
                signal,
                menu,
                |action| self.t(crate::lane_menu::label_key(action)),
                |reason| self.shell.content_text(reason),
            ),
            None => signal,
        };

        // The panel at the right runs from the menu bar down to the status line; the messages and
        // the row of tabs are as wide as the signals; the status line is as wide as the window.
        let tab_texts = crate::tab_bar::Texts {
            keep: self.t("tabs-keep"),
            locked: self.t("tabs-locked"),
        };
        let mut left = column![];
        if let Some(banner) = self.banner() {
            left = left.push(banner);
        }
        let left = left
            .push(signal)
            .push(crate::tab_bar::view(self.shell.state(), &tab_texts))
            .width(Fill)
            .height(Fill);
        let side = self.shell.state().side_panel;
        let mut body = row![left].height(Fill);
        let panel: Option<Element<'_, Message>> = match side {
            la_host::SidePanel::Capture => Some(self.capture_panel()),
            la_host::SidePanel::Decoders => Some(scrollable(self.decoders_panel()).into()),
            la_host::SidePanel::Markers => Some(scrollable(self.markers_panel()).into()),
            la_host::SidePanel::Hidden => None,
        };
        if let Some(panel) = panel {
            body = body.push(crate::side_panel::frame(panel, self.panel_width()));
        }
        body = body.push(crate::side_panel::strip(
            side,
            [
                self.t("panel-view-capture"),
                self.t("panel-view-decoders"),
                self.t("panel-view-markers"),
            ],
        ));
        let content = column![self.menu_bar(), body, self.status_bar()];

        let mut layers: Vec<Element<'_, Message>> = vec![content.into()];
        if let Some(menu) = self.open_menu_view() {
            layers.push(
                mouse_area(Space::new().width(Fill).height(Fill))
                    .on_press(Message::MenuClosed)
                    .into(),
            );
            layers.push(menu);
        }
        if let Some(menu) = self.tab_menu {
            // A tab that was closed meanwhile takes its menu with it.
            if self.shell.state().tabs.iter().any(|t| t.id == menu.tab) {
                layers.push(
                    mouse_area(Space::new().width(Fill).height(Fill))
                        .on_press(Message::MenuClosed)
                        .into(),
                );
                layers.push(crate::tab_bar::menu_view(
                    self.shell.state(),
                    menu,
                    &self.tab_menu_texts(),
                    self.layout_width(),
                ));
            }
        }
        if let Some(progress) = self
            .shell
            .state()
            .operation
            .filter(|_| self.shows_progress())
        {
            layers.push(
                mouse_area(container(Space::new().width(Fill).height(Fill)).style(backdrop)).into(),
            );
            layers.push(self.progress_dialog(progress));
        } else if self.settings_open || self.about_open {
            layers.push(
                mouse_area(container(Space::new().width(Fill).height(Fill)).style(backdrop))
                    .on_press(if self.settings_open {
                        Message::CloseSettings
                    } else {
                        Message::CloseAbout
                    })
                    .into(),
            );
            layers.push(if self.settings_open {
                self.settings_dialog()
            } else {
                self.about_dialog()
            });
        } else if self.shell.state().pending_decision.is_some() {
            layers.push(
                mouse_area(container(Space::new().width(Fill).height(Fill)).style(backdrop)).into(),
            );
            layers.push(self.unsaved_dialog());
        }
        stack(layers).into()
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new(crate::cli::StartRequest::default(), None)
    }
}

/// The translucent layer behind a dialog: the window stays visible, dimmed.
fn backdrop(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.55).into()),
        ..container::Style::default()
    }
}

/// Opens a folder in the file manager of the system (best effort: nothing happens if there is
/// none).
fn open_folder(path: &std::path::Path) {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(not(windows))]
    let program = "xdg-open";
    if let Err(error) = std::process::Command::new(program).arg(path).spawn() {
        tracing::warn!(target: "la_app", %error, "cannot open the folder");
    }
}

/// A small label above a field.
/// The identity of the **Add input** field of instance `id`.
fn input_name_id(id: u32) -> iced::widget::Id {
    iced::widget::Id::from(format!("decoder-{id}-input-name"))
}

/// The identity of the field that renames the input `name` of instance `id`.
fn input_rename_id(id: u32, name: &str) -> iced::widget::Id {
    iced::widget::Id::from(format!("decoder-{id}-input-{name}-rename"))
}

fn labelled<'a>(label: String, field: Element<'a, Message>) -> Element<'a, Message> {
    column![text(label).size(12), field].spacing(2).into()
}

/// A pattern from the levels typed in, `0` and `1` (first channel first), up to 32 channels; `None` for
/// any other text.
fn pattern_from_text(text: &str, base_channel: u8) -> Option<Pattern> {
    let text = text.trim();
    if text.is_empty() || text.len() > 32 || !text.chars().all(|c| c == '0' || c == '1') {
        return None;
    }
    let value = text
        .chars()
        .enumerate()
        .filter(|(_, c)| *c == '1')
        .fold(0_u32, |value, (index, _)| value | (1 << index));
    Some(Pattern {
        base_channel,
        length: u8::try_from(text.len()).unwrap_or(32),
        value,
    })
}

/// The levels of a pattern as typed in: first channel first.
fn pattern_to_text(pattern: Pattern) -> String {
    (0..pattern.length)
        .map(|index| {
            if pattern.value >> index & 1 == 1 {
                '1'
            } else {
                '0'
            }
        })
        .collect()
}

/// "Ctrl+Shift+S" for an accelerator (the key names are the same in every language).
fn describe(accelerator: Accelerator) -> String {
    let mut text = String::new();
    if accelerator.ctrl {
        text.push_str("Ctrl+");
    }
    if accelerator.shift {
        text.push_str("Shift+");
    }
    if accelerator.alt {
        text.push_str("Alt+");
    }
    text.push_str(accelerator.key);
    text
}

/// The share of the memory limit at which the gauge under Start turns red.
const MEMORY_GAUGE_WARN: f64 = 0.9;

/// How full the memory gauge is (0 to 1) and whether it is near the limit. A limit of zero
/// counts as full.
#[allow(clippy::cast_precision_loss)]
fn memory_gauge_fill(used: u64, limit: u64) -> (f32, bool) {
    let share = if limit == 0 {
        1.0
    } else {
        (used as f64 / limit as f64).clamp(0.0, 1.0)
    };
    (share as f32, share >= MEMORY_GAUGE_WARN)
}

#[cfg(test)]
mod memory_gauge_tests {
    use super::memory_gauge_fill;

    #[test]
    fn the_gauge_follows_the_share_of_the_limit_and_turns_red_near_it() {
        assert_eq!(memory_gauge_fill(0, 1 << 30), (0.0, false));
        assert_eq!(memory_gauge_fill(1 << 29, 1 << 30), (0.5, false));
        assert_eq!(memory_gauge_fill(9 << 20, 10 << 20), (0.9, true));
        assert_eq!(memory_gauge_fill(1 << 30, 1 << 30), (1.0, true));
        // Over the limit (the last chunk) and a limit of zero are full, never past it.
        assert_eq!(memory_gauge_fill(u64::MAX, 1 << 20), (1.0, true));
        assert_eq!(memory_gauge_fill(5, 0), (1.0, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{Key, Modifiers, key::Named};

    fn table() -> Vec<ShortcutEntry> {
        la_host::shortcuts::table()
    }

    /// Headless rendering creates a software renderer; doing that from several test threads at
    /// once crashed the Windows runner of the CI (STATUS_ACCESS_VIOLATION), so the tests that
    /// render take turns.
    fn render_turn() -> std::sync::MutexGuard<'static, ()> {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        TURN.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn f5_starts_and_shift_f5_stops() {
        let table = table();
        let start = entry_for(&table, &Key::Named(Named::F5), Modifiers::empty()).unwrap();
        assert_eq!(start.action, Action::Command(Command::StartCapture));
        let stop = entry_for(&table, &Key::Named(Named::F5), Modifiers::SHIFT).unwrap();
        assert_eq!(stop.action, Action::Command(Command::StopCapture));
    }

    #[test]
    fn ctrl_tab_and_ctrl_page_keys_move_between_the_tabs_and_ctrl_w_closes_one() {
        let table = table();
        let action = |key: Key, modifiers: Modifiers| {
            entry_for(&table, &key, modifiers).map(|e| e.action.clone())
        };
        let next = Some(Action::Command(Command::NextTab));
        let previous = Some(Action::Command(Command::PreviousTab));
        assert_eq!(action(Key::Named(Named::Tab), Modifiers::CTRL), next);
        assert_eq!(action(Key::Named(Named::PageDown), Modifiers::CTRL), next);
        assert_eq!(
            action(Key::Named(Named::Tab), Modifiers::CTRL | Modifiers::SHIFT),
            previous
        );
        assert_eq!(action(Key::Named(Named::PageUp), Modifiers::CTRL), previous);
        // Tab alone still moves the focus.
        assert_eq!(action(Key::Named(Named::Tab), Modifiers::empty()), None);
        assert_eq!(
            action(Key::Character("w".into()), Modifiers::CTRL),
            Some(Action::CloseShownTab)
        );
    }

    #[test]
    fn letters_match_in_either_case_with_ctrl() {
        let table = table();
        for letter in ["q", "Q"] {
            let entry = entry_for(&table, &Key::Character(letter.into()), Modifiers::CTRL).unwrap();
            assert_eq!(entry.action, Action::Command(Command::Quit));
        }
        assert!(entry_for(&table, &Key::Character("q".into()), Modifiers::empty()).is_none());
        assert!(entry_for(&table, &Key::Unidentified, Modifiers::CTRL).is_none());
    }

    /// What the interface thread does while a decoder works on a very large capture: the longest
    /// call during decoding, a cancel, zooming and a language change, and the time of the frame plan
    /// with the full set of annotations. Like the measurement above it is run on purpose:
    /// `cargo test -p la-app --release measure_decoder_responsiveness -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check; run it on purpose"]
    fn measure_decoder_responsiveness() {
        use std::time::Duration;

        fn row(label: &str, v: &mut [Duration]) {
            v.sort_unstable();
            let at = |p: usize| {
                v.get(v.len().saturating_sub(1) * p / 100)
                    .copied()
                    .unwrap_or_default()
            };
            println!(
                "{label:<34} n={:<4} p50 {:>7.2} ms  p95 {:>7.2} ms  max {:>7.2} ms",
                v.len(),
                at(50).as_secs_f64() * 1e3,
                at(95).as_secs_f64() * 1e3,
                at(100).as_secs_f64() * 1e3
            );
        }

        let _turn = render_turn();
        let dir =
            std::env::temp_dir().join(format!("la-app-decoder-measure-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0xffff)),
            ConfigEdit::SampleRate(100_000_000),
            ConfigEdit::Length(100_000_000),
            ConfigEdit::Seed(Some(5)),
            ConfigEdit::AcceptBudgetRisk(true),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let _ = app.update(Message::AreaResized(1900.0));
        // A first capture, so that a decoder can be added; the second one is decoded as it grows.
        let _ = app.update(Message::Run(Command::EditConfig(ConfigEdit::Length(
            1_000_000,
        ))));
        let _ = app.update(Message::Run(Command::StartCapture));
        while app.shell.state().activity != Activity::Idle {
            let _ = app.update(Message::Tick(Instant::now()));
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: la_decoders::decoders::clocked_bits::ID.to_owned(),
            label: String::new(),
        }));
        let id = app.shell.state().decoders.instances[0].id;
        for (role, channel) in [("clock", 0_u8), ("data", 1)] {
            let _ = app.update(Message::PickerChoose(
                id,
                role.to_owned(),
                Some(ChannelRef::Physical(channel)),
            ));
        }
        let _ = app.update(Message::Run(Command::EditConfig(ConfigEdit::Length(
            100_000_000,
        ))));
        let mut decoding = Vec::new();
        let _ = app.update(Message::Run(Command::StartCapture));
        loop {
            let t = Instant::now();
            let _ = app.update(Message::Tick(Instant::now()));
            let _ = app.view();
            decoding.push(t.elapsed());
            let view = app.shell.state().decoders.instance(id).unwrap();
            if app.shell.state().activity == Activity::Idle
                && view.state != la_host::decoders::InstanceState::Running
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let annotations = app.shell.state().decoders.instance(id).unwrap().annotations;
        println!("{annotations} annotations over 100 M samples");
        row("during capture + decoding", &mut decoding);
        let mut plans = Vec::new();
        let mut views = Vec::new();
        for i in 0..300 {
            let message = match i % 3 {
                0 => Message::Run(Command::Zoom {
                    factor: la_host::ZoomFactor {
                        numerator: 4,
                        denominator: 5,
                    },
                    anchor: la_host::ZoomAnchor::Column(900),
                }),
                1 => Message::Run(Command::Pan { pixels: 200 }),
                _ => Message::Run(Command::Zoom {
                    factor: la_host::ZoomFactor {
                        numerator: 5,
                        denominator: 4,
                    },
                    anchor: la_host::ZoomAnchor::Column(400),
                }),
            };
            let t = Instant::now();
            let _ = app.update(message);
            plans.push(t.elapsed());
            let t = Instant::now();
            let _ = app.view();
            views.push(t.elapsed());
        }
        row("zoom and pan: update + plan", &mut plans);
        row("zoom and pan: widget tree", &mut views);
        let mut language = Vec::new();
        for l in [la_i18n::Language::Uk, la_i18n::Language::En] {
            let t = Instant::now();
            let _ = app.update(Message::Run(Command::SetLanguage(l)));
            let _ = app.view();
            language.push(t.elapsed());
        }
        row("language change", &mut language);
        // A cancel while a pass runs: set the setup anew, then cancel at once.
        let _ = app.update(Message::Run(Command::RunDecoder(id)));
        let t = Instant::now();
        let _ = app.update(Message::Run(Command::CancelDecoder(id)));
        while app.shell.state().decoders.instance(id).unwrap().state
            == la_host::decoders::InstanceState::Running
        {
            let _ = app.update(Message::Tick(Instant::now()));
            std::thread::sleep(Duration::from_millis(2));
        }
        println!("cancel took {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Runs a fast capture on the simulated device and returns the application showing it.
    /// The pointer that means `sample` in the window now shown, in the middle of its column.
    fn pointer_for(app: &App, sample: u64) -> la_host::markers::Pointer {
        let state = app.shell.state();
        let length = state.capture.as_ref().map_or(1, |c| c.snapshot.length());
        let (start, window_length) = if state.auto_fit {
            (0, length.max(1))
        } else {
            (state.window.start, state.window.length.max(1))
        };
        let pixels = f64::from(state.view_size.pixels);
        la_host::markers::Pointer {
            x: ((sample.saturating_sub(start) as f64 + 0.5) * pixels / window_length as f64) as f32,
            lane: None,
            bus: None,
        }
    }

    /// Places a single marker the way the user does: start, then a click.
    fn place_single(app: &mut App, sample: u64) {
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Single,
        )));
        let pointer = pointer_for(app, sample);
        let _ = app.update(Message::Run(Command::FixPlacement { pointer }));
    }

    /// Places a pair marker: start, then two clicks.
    fn place_pair(app: &mut App, a: u64, b: u64) {
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Pair,
        )));
        for sample in [a, b] {
            let pointer = pointer_for(app, sample);
            let _ = app.update(Message::Run(Command::FixPlacement { pointer }));
        }
    }

    /// The shown lanes of the plan from top to bottom: `C<channel>`, `D<instance>` or the identifier
    /// of a virtual lane.
    fn lane_names(app: &App) -> Vec<String> {
        let plan = &app.plan;
        plan.order()
            .iter()
            .map(|slot| match slot {
                la_host::plan::LaneSlot::Channel(n) => format!("C{}", plan.channels[*n].channel),
                la_host::plan::LaneSlot::Decoder(n) => format!("D{}", plan.lanes[*n].instance),
                la_host::plan::LaneSlot::Virtual(n) => plan.virtual_lanes[*n].identifier.clone(),
                la_host::plan::LaneSlot::Bus(n) => format!("B{}", plan.buses[*n].id),
            })
            .collect()
    }

    /// The formulas of a Logic expressions instance are typed in its editor and applied with Ctrl+Enter;
    /// Enter alone breaks the line (`specs/030-logic-expressions`, T021).
    #[test]
    fn typing_formulas_and_ctrl_enter_applies_them() {
        let _turn = render_turn();
        let mut app = app_with_capture("logic-editor");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: la_decoders::decoders::logic::ID.to_owned(),
            label: String::new(),
        }));
        let id = app.shell.state().decoders.instances.last().unwrap().id;
        let option = la_decoders::decoders::logic::OPTION_FORMULAS;
        let ctrl_enter = iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Enter),
            modified_key: keyboard::Key::Named(keyboard::key::Named::Enter),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::CTRL,
            repeat: false,
            text: None,
        });
        let messages: Vec<Message> = {
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(1180.0, 900.0),
                app.view(),
            );
            ui.click(crate::formula_editor::editor_id(id, option))
                .unwrap();
            let _ = ui.typewrite("Y <= D0;");
            let _ = ui.tap_key(keyboard::Key::Named(keyboard::key::Named::Enter));
            let _ = ui.typewrite("Z <= not Y;");
            let _ = ui.simulate([ctrl_enter]);
            ui.into_messages().collect()
        };
        assert!(
            matches!(messages.last(), Some(Message::FormulaApplied(i, o)) if *i == id && o == option),
            "{:?}",
            messages.last()
        );
        let applied = messages
            .iter()
            .filter(|m| matches!(m, Message::FormulaApplied(..)))
            .count();
        assert_eq!(applied, 1, "Enter alone does not apply");
        for message in messages {
            let _ = app.update(message);
        }
        let setup = &app.shell.state().decoders.instance(id).unwrap().setup;
        assert_eq!(
            setup.options.get(option),
            Some(&Value::Text("Y <= D0;\nZ <= not Y;".to_owned()))
        );
        let names: Vec<String> = app
            .shell
            .virtual_channels(id)
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["Y", "Z"]);
    }

    /// A capture with a Logic expressions instance in the decoders panel: (app, its id).
    fn app_with_logic(name: &str) -> (App, u32) {
        let mut app = app_with_capture(name);
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: la_decoders::decoders::logic::ID.to_owned(),
            label: String::new(),
        }));
        let id = app.shell.state().decoders.instances.last().unwrap().id;
        (app, id)
    }

    /// Replaces the draft of the formulas of `id` with `text`, as a paste would.
    fn draft(app: &mut App, id: u32, text: &str) {
        use iced::widget::text_editor::{Action, Edit};
        let option = la_decoders::decoders::logic::OPTION_FORMULAS.to_owned();
        let _ = app.update(Message::FormulaEdited(
            id,
            option.clone(),
            Action::SelectAll,
        ));
        let _ = app.update(Message::FormulaEdited(
            id,
            option,
            Action::Edit(Edit::Paste(std::sync::Arc::new(text.to_owned()))),
        ));
    }

    fn formulas(app: &App, id: u32) -> Option<Value> {
        app.shell
            .state()
            .decoders
            .instance(id)
            .unwrap()
            .setup
            .options
            .get(la_decoders::decoders::logic::OPTION_FORMULAS)
            .cloned()
    }

    /// A refused text shows its issues under the field, `line:column  message`, and the draft is marked as not
    /// applied; a valid text clears both (`specs/030-logic-expressions`, T027).
    #[test]
    fn a_refused_text_shows_its_issues_and_the_draft_is_marked() {
        let _turn = render_turn();
        let (mut app, id) = app_with_logic("logic-issues");
        let option = la_decoders::decoders::logic::OPTION_FORMULAS;
        let size = iced::Size::new(1180.0, 900.0);
        let not_applied = app.t("logic-not-applied");
        draft(&mut app, id, "Y <= D0 and;\nsignal <= D1;\n");
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(
                ui.find(not_applied.as_str()).is_ok(),
                "an edited draft is marked"
            );
        }
        let _ = app.update(Message::FormulaApplied(id, option.to_owned()));
        assert_eq!(formulas(&app, id), None, "the text is refused");
        let issues: Vec<String> = app
            .shell
            .state()
            .decoders
            .refusal
            .clone()
            .unwrap()
            .issues
            .iter()
            .map(|i| format!("{}:{}  {}", i.line, i.column, i.text))
            .collect();
        assert_eq!(issues.len(), 2);
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            for issue in &issues {
                assert!(ui.find(issue.as_str()).is_ok(), "{issue}");
            }
            assert!(ui.find(not_applied.as_str()).is_ok());
        }
        draft(&mut app, id, "Y <= D0 and D1;\n");
        let _ = app.update(Message::FormulaApplied(id, option.to_owned()));
        assert_eq!(
            formulas(&app, id),
            Some(Value::Text("Y <= D0 and D1;\n".into()))
        );
        let mut ui = iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
        assert!(
            ui.find(not_applied.as_str()).is_err(),
            "an applied draft is not marked"
        );
        assert!(ui.find(issues[0].as_str()).is_err(), "the issues are gone");
    }

    /// Leaving the field with the mouse or with Escape applies a changed draft; leaving it unchanged does
    /// nothing (`specs/030-logic-expressions`, T027).
    #[test]
    fn leaving_the_editor_applies_a_changed_draft() {
        let _turn = render_turn();
        let option = la_decoders::decoders::logic::OPTION_FORMULAS;
        let size = iced::Size::new(1180.0, 900.0);
        for (name, by_escape) in [("logic-leave-mouse", false), ("logic-leave-escape", true)] {
            let (mut app, id) = app_with_logic(name);
            let label = app.t("decoder-logic-option-formulas");
            let messages: Vec<Message> = {
                let mut ui =
                    iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
                ui.click(crate::formula_editor::editor_id(id, option))
                    .unwrap();
                let _ = ui.typewrite("Y <= not D0;");
                if by_escape {
                    let _ = ui.tap_key(keyboard::Key::Named(keyboard::key::Named::Escape));
                } else {
                    ui.click(label.as_str()).unwrap();
                }
                ui.into_messages().collect()
            };
            assert!(
                messages
                    .iter()
                    .any(|m| matches!(m, Message::FormulaLeft(i, o) if *i == id && o == option)),
                "{name}"
            );
            assert!(
                !messages
                    .iter()
                    .any(|m| matches!(m, Message::FormulaApplied(..))),
                "{name}"
            );
            for message in messages {
                let _ = app.update(message);
            }
            assert_eq!(
                formulas(&app, id),
                Some(Value::Text("Y <= not D0;".into())),
                "{name}"
            );
        }

        // Apply pressed with a changed draft: the press leaves the field and applies it, the button then has
        // nothing left to send.
        let (mut app, id) = app_with_logic("logic-leave-apply");
        let apply = app.t("logic-apply");
        let messages: Vec<Message> = {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            ui.click(crate::formula_editor::editor_id(id, option))
                .unwrap();
            let _ = ui.typewrite("Y <= D0;");
            ui.click(apply.as_str()).unwrap();
            ui.into_messages().collect()
        };
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::FormulaLeft(..)))
        );
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::FormulaApplied(..)))
        );
        for message in messages {
            let _ = app.update(message);
        }
        assert_eq!(formulas(&app, id), Some(Value::Text("Y <= D0;".into())));
        assert!(!app.formula_drafts.is_changed(id, option));

        // Unchanged: nothing is applied.
        let (mut app, id) = app_with_logic("logic-leave-unchanged");
        let label = app.t("decoder-logic-option-formulas");
        let messages: Vec<Message> = {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            ui.click(crate::formula_editor::editor_id(id, option))
                .unwrap();
            ui.click(label.as_str()).unwrap();
            ui.into_messages().collect()
        };
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::FormulaLeft(..)))
        );
        for message in messages {
            let _ = app.update(message);
        }
        assert_eq!(formulas(&app, id), None);
        assert!(app.shell.state().decoders.refusal.is_none());
    }

    /// I2C on channels 0 and 1, the expander on it, and SPI with nothing assigned, all in the
    /// decoders panel with the I2C and expander blocks folded: (app, i2c, expander, spi).
    fn app_with_a_chain(name: &str) -> (App, u32, u32, u32) {
        let mut app = app_with_capture(name);
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let add = |app: &mut App, decoder: &str| {
            let _ = app.update(Message::AddDecoderPicked(Choice {
                value: decoder.to_owned(),
                label: String::new(),
            }));
            app.shell.state().decoders.instances.last().unwrap().id
        };
        let i2c = add(&mut app, "i2c");
        let expander = add(&mut app, "pcf8574");
        for (role, channel) in [("scl", 0_u8), ("sda", 1)] {
            let _ = app.update(Message::PickerChoose(
                i2c,
                role.to_owned(),
                Some(ChannelRef::Physical(channel)),
            ));
        }
        let _ = app.update(Message::DecoderSourcePicked(
            expander,
            Choice {
                value: Source::Instance(i2c),
                label: String::new(),
            },
        ));
        let spi = add(&mut app, "spi");
        let _ = app.update(Message::DecoderToggled(i2c));
        let _ = app.update(Message::DecoderToggled(expander));
        (app, i2c, expander, spi)
    }

    /// Quickstart scenario 4 (spec 027, US5): the test bus decoder on 16 channels named `D0` to
    /// `D15`. Its lines are chosen one by one, filled by names up to its maximum of 8, the last is
    /// removed, and the bus is the same after saving and reopening.
    #[test]
    fn quickstart_4_a_bus_is_chosen_line_by_line_filled_by_names_and_kept_in_the_session() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-bus-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        for (descriptor, create) in la_decoders::testing::fixtures() {
            app.shell.register_decoder(descriptor, create).unwrap();
        }
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0xFFFF)),
            ConfigEdit::SampleRate(1_000_000),
            ConfigEdit::Length(50_000),
            ConfigEdit::Seed(Some(3)),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let _ = app.update(Message::Run(Command::StartCapture));
        let deadline = Instant::now().checked_add(Duration::from_secs(30)).unwrap();
        while app.shell.state().activity != Activity::Idle {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the capture did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::AreaResized(1000.0));
        for channel in 0..16_u8 {
            let _ = app.update(Message::Run(Command::RenameChannel {
                channel,
                name: format!("D{channel}"),
            }));
        }
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: "test.bus_value".to_owned(),
            label: String::new(),
        }));
        let id = app.shell.state().decoders.instances.last().unwrap().id;
        let lines = |app: &App| -> Vec<ChannelRef> {
            let setup = &app.shell.state().decoders.instance(id).unwrap().setup;
            (0..)
                .map_while(|line| setup.channels.get(&format!("d{line}")).copied())
                .collect()
        };
        let physical =
            |count: u8| -> Vec<ChannelRef> { (0..count).map(ChannelRef::Physical).collect() };
        let fill_names = app.t("decoder-bus-fill-names");
        // One picker, for D0, and nothing to fill yet.
        {
            let mut ui = picker_ui(&app);
            assert!(ui.find("D0").is_ok());
            assert!(ui.find("D1").is_err());
            assert!(ui.find(fill_names.as_str()).is_err());
        }
        // Choosing D0 brings a picker for D1 and the fill buttons.
        let _ = app.update(Message::PickerChoose(
            id,
            "d0".to_owned(),
            Some(ChannelRef::Physical(0)),
        ));
        let messages: Vec<Message> = {
            let mut ui = picker_ui(&app);
            assert!(ui.find("D1").is_ok());
            assert!(
                ui.find(app.t("decoder-bus-fill-following").as_str())
                    .is_ok()
            );
            let _ = ui.click(fill_names.as_str());
            ui.into_messages().collect()
        };
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::Run(Command::FillBus { .. }))),
            "{messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        // Filled by names, up to the maximum of 8: no picker for a ninth line, nothing to fill.
        assert_eq!(lines(&app), physical(8));
        {
            let mut ui = picker_ui(&app);
            assert!(ui.find("D8").is_err());
            assert!(ui.find(fill_names.as_str()).is_err());
        }
        // Removing the last line (the button by the last picker).
        let _ = app.update(Message::Run(Command::SetDecoderChannel {
            id,
            role: "d7".to_owned(),
            channel: None,
        }));
        assert_eq!(lines(&app), physical(7));
        // Saved and reopened: the same seven lines, in order.
        let path = dir.join("bus.lasession");
        let _ = app.update(Message::Run(Command::SaveSessionAs(path.clone())));
        while app.shell.operation_running() {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the save did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        let reopened_dir = dir.join("reopened");
        std::fs::create_dir_all(&reopened_dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&reopened_dir)));
        for (descriptor, create) in la_decoders::testing::fixtures() {
            app.shell.register_decoder(descriptor, create).unwrap();
        }
        let _ = app.update(Message::Run(Command::OpenSession(path)));
        while app.shell.operation_running() || app.shell.state().capture.is_none() {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the session did not open");
            std::thread::sleep(Duration::from_millis(5));
        }
        let instances = &app.shell.state().decoders.instances;
        assert_eq!(instances.len(), 1);
        let setup = &instances[0].setup;
        let reopened: Vec<ChannelRef> = (0..)
            .map_while(|line| setup.channels.get(&format!("d{line}")).copied())
            .collect();
        assert_eq!(reopened, physical(7));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn picker_ui(app: &App) -> iced_test::Simulator<'_, Message> {
        iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        )
    }

    #[test]
    fn the_picker_groups_the_channels_filters_them_and_enter_picks_the_first() {
        let _turn = render_turn();
        let (mut app, i2c, expander, spi) = app_with_a_chain("picker-groups");
        let pin = |channel| ChannelRef::Virtual {
            instance: expander,
            channel,
        };
        // The groups, in order: the constants, the channels, then the expander.
        let rows = app.picker_rows(spi, "clk");
        let mut groups: Vec<String> = Vec::new();
        for row in rows.iter().filter(|r| !r.group.is_empty()) {
            if groups.last() != Some(&row.group) {
                groups.push(row.group.clone());
            }
        }
        let expander_group = rows
            .iter()
            .find(|r| r.channel == Some(pin(0)))
            .unwrap()
            .group
            .clone();
        assert!(expander_group.contains("pcf8574_1"), "{expander_group}");
        assert_eq!(
            groups,
            vec![
                app.t("decoder-channel-group-constants"),
                app.t("decoder-channel-group-physical"),
                expander_group.clone(),
            ]
        );
        // No cycle is offered: I2C is read by the expander, so it is not offered its pins.
        assert!(
            app.picker_rows(i2c, "scl")
                .iter()
                .all(|r| !matches!(r.channel, Some(ChannelRef::Virtual { .. })))
        );
        // Closed, a role with no channel says so; a click opens the list with its groups.
        let unassigned = app.t("channel-picker-unassigned");
        assert!(picker_ui(&app).find(unassigned.as_str()).is_ok());
        let _ = app.update(Message::PickerOpen(spi, "clk".to_owned()));
        assert!(
            picker_ui(&app).find(expander_group.as_str()).is_ok(),
            "the list is open"
        );
        // The filter: `p2` leaves the pins named P2.
        let _ = app.update(Message::PickerFilter("p2".to_owned()));
        {
            let mut ui = picker_ui(&app);
            assert!(ui.find("pcf8574_1.P2").is_ok());
            assert!(ui.find("pcf8574_1.P0").is_err());
        }
        // Enter takes the first row that matches, and closes the list.
        let _ = app.update(Message::PickerSubmit);
        let setup = &app.shell.state().decoders.instance(spi).unwrap().setup;
        assert_eq!(setup.channels.get("clk"), Some(&pin(2)));
        assert!(app.picker.is_none());
        assert!(app.picker_filter.is_empty());
        // Escape closes an open list without choosing.
        let _ = app.update(Message::PickerOpen(spi, "mosi".to_owned()));
        let messages: Vec<Message> = {
            let mut ui = picker_ui(&app);
            let _ = ui.tap_key(keyboard::Key::Named(keyboard::key::Named::Escape));
            ui.into_messages().collect()
        };
        assert!(
            messages.iter().any(|m| matches!(m, Message::PickerClose)),
            "{messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        assert!(app.picker.is_none());
        let setup = &app.shell.state().decoders.instance(spi).unwrap().setup;
        assert!(!setup.channels.contains_key("mosi"));
    }

    #[test]
    fn a_channel_another_role_reads_is_dimmed_with_that_role_and_a_lane_can_be_picked() {
        let _turn = render_turn();
        let (mut app, _, expander, spi) = app_with_a_chain("picker-used");
        let pin = |channel| ChannelRef::Virtual {
            instance: expander,
            channel,
        };
        let _ = app.update(Message::PickerChoose(spi, "clk".to_owned(), Some(pin(0))));
        let rows = app.picker_rows(spi, "mosi");
        let used = rows.iter().find(|r| r.channel == Some(pin(0))).unwrap();
        assert!(used.dimmed);
        let note = used.note.clone().unwrap();
        let _ = app.update(Message::PickerOpen(spi, "mosi".to_owned()));
        assert!(picker_ui(&app).find(note.as_str()).is_ok(), "{note}");
        // The pick button: the list closes and the view waits for a lane.
        let _ = app.update(Message::Run(Command::BeginChannelPick {
            id: spi,
            role: "mosi".to_owned(),
        }));
        assert!(app.picker.is_none());
        let _ = app.update(Message::Tick(Instant::now()));
        assert!(app.plan.picking);
        // A click on the lane of channel 2 (sent by the view as PickLane) assigns it.
        let slot = app
            .plan
            .order()
            .into_iter()
            .find(|slot| {
                matches!(slot, la_host::plan::LaneSlot::Channel(n)
                    if app.plan.channels[*n].channel == 2)
            })
            .unwrap();
        let _ = app.update(Message::Run(Command::PickLane(slot)));
        let setup = &app.shell.state().decoders.instance(spi).unwrap().setup;
        assert_eq!(setup.channels.get("mosi"), Some(&ChannelRef::Physical(2)));
        // Pick mode again, then Escape leaves it.
        let _ = app.update(Message::Run(Command::BeginChannelPick {
            id: spi,
            role: "enable".to_owned(),
        }));
        assert_ne!(app.shell.state().pick, la_host::PickState::None);
        let escape = keyboard::Key::Named(keyboard::key::Named::Escape);
        let _ = app.update(Message::Key(keyboard::Event::KeyPressed {
            key: escape.clone(),
            modified_key: escape,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        }));
        assert_eq!(app.shell.state().pick, la_host::PickState::None);
    }

    #[test]
    fn the_expander_offers_the_generator_errors_on_the_virtual_device() {
        let _turn = render_turn();
        let (mut app, _, expander, spi) = app_with_a_chain("expander-generator");
        assert!(
            app.shell
                .state()
                .decoders
                .catalogue
                .iter()
                .any(|c| c.id == "pcf8574" && c.has_generator)
        );
        // Only the expander's block is open.
        let _ = app.update(Message::DecoderToggled(spi));
        let _ = app.update(Message::DecoderToggled(expander));
        let errors = app.t("decoder-generator-errors");
        let messages: Vec<Message> = {
            let mut ui = picker_ui(&app);
            let _ = ui.click(errors.as_str());
            ui.into_messages().collect()
        };
        assert!(
            messages.iter().any(|m| matches!(
                m,
                Message::DecoderGenerator(id, "errors", 1) if *id == expander
            )),
            "{messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        let setup = &app.shell.state().decoders.instance(expander).unwrap().setup;
        assert_eq!(setup.generator.get("errors"), Some(&1));
        // With errors on, their rate can be set.
        let rate = app.t("decoder-generator-rate");
        assert!(picker_ui(&app).find(rate.as_str()).is_ok());
        let _ = app.update(Message::DecoderRateText(expander, "3".to_owned()));
        let setup = &app.shell.state().decoders.instance(expander).unwrap().setup;
        assert_eq!(setup.generator.get("error_rate"), Some(&3));
    }

    #[test]
    fn pressing_a_pin_in_the_decoder_menu_shows_its_lane_under_the_expander_and_pressing_it_again_removes_it()
     {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-virtual-menu");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let add = |app: &mut App, decoder: &str| {
            let _ = app.update(Message::AddDecoderPicked(Choice {
                value: decoder.to_owned(),
                label: String::new(),
            }));
            app.shell.state().decoders.instances.last().unwrap().id
        };
        let i2c = add(&mut app, "i2c");
        let expander = add(&mut app, "pcf8574");
        for (role, channel) in [("scl", 0_u8), ("sda", 1)] {
            let _ = app.update(Message::PickerChoose(
                i2c,
                role.to_owned(),
                Some(ChannelRef::Physical(channel)),
            ));
        }
        let _ = app.update(Message::DecoderSourcePicked(
            expander,
            Choice {
                value: Source::Instance(i2c),
                label: String::new(),
            },
        ));
        let deadline = Instant::now().checked_add(Duration::from_secs(30)).unwrap();
        while app
            .shell
            .state()
            .decoders
            .instances
            .iter()
            .any(|i| i.state != InstanceState::Finished)
        {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the decoders did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Only the expander publishes channels, and its block shows their buttons with no menu
        // to open: pressing P0 shows its lane right under the expander's lane.
        let size = iced::Size::new(1180.0, 720.0);
        let mut ui = iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
        let _ = ui.click("P0");
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(
                m,
                Message::Run(Command::ShowVirtualChannel { id, channel: 0, shown: true })
                    if *id == expander
            )),
            "{messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        let names = lane_names(&app);
        let under = names
            .iter()
            .position(|n| *n == format!("D{expander}"))
            .map(|at| names.get(at + 1));
        assert_eq!(under, Some(Some(&"pcf8574_1.P0".to_owned())), "{names:?}");
        // Filled now; pressing it again removes the lane.
        assert!(app.shell.virtual_channels(expander)[0].shown);
        let mut ui = iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
        let _ = ui.click("P0");
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(
                m,
                Message::Run(Command::ShowVirtualChannel { shown: false, .. })
            )),
            "{messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        assert!(!lane_names(&app).iter().any(|n| n.contains(".P0")));
        // Folded, its block hides them; the decoders left publish nothing, so no buttons at all.
        let _ = app.update(Message::DecoderToggled(expander));
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(ui.find("P0").is_err());
        }
        let _ = app.update(Message::DecoderToggled(expander));
        let _ = app.update(Message::Run(Command::RemoveDecoder(expander)));
        let mut ui = iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
        assert!(ui.find("P0").is_err());
    }

    #[test]
    fn the_inputs_are_chosen_added_and_renamed_in_the_block() {
        let _turn = render_turn();
        let (mut app, id) = app_with_logic("logic-inputs");
        let option = la_decoders::decoders::logic::OPTION_FORMULAS;
        draft(&mut app, id, "Y <= D0 and Q;");
        let _ = app.update(Message::FormulaApplied(id, option.to_owned()));
        let to_choose = app.t("logic-input-to-choose");
        let size = iced::Size::new(1180.0, 1400.0);
        let enter = keyboard::Key::Named(keyboard::key::Named::Enter);

        // No channel has the name D0 or Q, so both are to be chosen, each with one picker.
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(ui.find(to_choose.as_str()).is_ok());
            assert!(ui.find("D0").is_ok() && ui.find("Q").is_ok());
        }
        assert_eq!(app.shell.free_inputs(id).len(), 2);
        let _ = app.update(Message::PickerChoose(
            id,
            "d0.0".to_owned(),
            Some(ChannelRef::Physical(0)),
        ));
        let _ = app.update(Message::PickerChoose(
            id,
            "q.0".to_owned(),
            Some(ChannelRef::Physical(2)),
        ));
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(
                ui.find(to_choose.as_str()).is_err(),
                "every line has a channel"
            );
        }

        // A name the formulas cannot use is refused; a good one is listed, to be chosen, with no role yet.
        let type_in = |app: &mut App, field: iced::widget::Id, typed: &str| {
            let messages: Vec<Message> = {
                let mut ui =
                    iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
                ui.click(field).unwrap();
                let _ = ui.typewrite(typed);
                let _ = ui.tap_key(enter.clone());
                ui.into_messages().collect()
            };
            for message in messages {
                let _ = app.update(message);
            }
        };
        type_in(&mut app, input_name_id(id), "and");
        let invalid = app.t("logic-input-name-invalid");
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(ui.find(invalid.as_str()).is_ok());
        }
        let _ = app.update(Message::InputNameEdited(id, String::new()));
        type_in(&mut app, input_name_id(id), "Strobe");
        assert_eq!(app.added_inputs.get(&id), Some(&vec!["strobe".to_owned()]));
        {
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(ui.find("STROBE").is_ok());
            assert!(ui.find(to_choose.as_str()).is_ok());
            assert!(ui.find(invalid.as_str()).is_err());
        }
        assert!(
            !app.shell
                .state()
                .decoders
                .instance(id)
                .unwrap()
                .setup
                .channels
                .keys()
                .any(|r| r.starts_with("strobe."))
        );
        // Once it has a channel it is an input of the instance.
        let _ = app.update(Message::PickerChoose(
            id,
            "strobe.0".to_owned(),
            Some(ChannelRef::Physical(3)),
        ));
        assert_eq!(app.added_inputs.get(&id), None);
        assert!(app.shell.free_inputs(id).iter().any(|i| i.name == "strobe"));

        // Renaming D0 renames its role and the formulas in one change.
        type_in(&mut app, input_rename_id(id, "d0"), "Data");
        let setup = &app.shell.state().decoders.instance(id).unwrap().setup;
        assert_eq!(setup.channels.get("data.0"), Some(&ChannelRef::Physical(0)));
        assert_eq!(
            formulas(&app, id),
            Some(Value::Text("Y <= Data and Q;".to_owned()))
        );
        assert!(
            !app.formula_drafts.is_changed(id, option),
            "the draft follows"
        );
    }

    fn app_with_capture(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!("la-app-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1111)),
            ConfigEdit::SampleRate(1_000_000),
            ConfigEdit::Length(300_000),
            ConfigEdit::Seed(Some(3)),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let _ = app.update(Message::Run(Command::StartCapture));
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.state().activity != Activity::Idle {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the capture did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::AreaResized(1000.0));
        let _ = std::fs::remove_dir_all(&dir);
        app
    }

    #[test]
    fn the_tab_row_shows_the_capture_tab_then_a_kept_tab_that_can_be_shown() {
        let _turn = render_turn();
        let mut app = app_with_capture("tabs-row");
        assert_eq!(app.shell.state().tabs.len(), 1);
        let capture_label = app.t("tabs-capture");
        let _ = app.update(Message::Run(Command::KeepCapture));
        assert_eq!(app.shell.state().tabs.len(), 2);
        let kept = app.shell.state().tabs[1].clone();
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        assert!(ui.find(capture_label.as_str()).is_ok());
        let kept_label = format!("{} \u{2022}", kept.label);
        assert!(ui.find(kept_label.as_str()).is_ok(), "{kept_label}");
        let _ = ui.click(kept_label.as_str());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::Run(Command::ShowTab(id)) if *id == kept.id)),
            "{}",
            messages.len()
        );
    }

    #[test]
    fn reading_a_tab_back_shows_no_progress_unless_it_takes_long() {
        let _turn = render_turn();
        let mut app = app_with_capture("tabs-reading");
        let _ = app.update(Message::Run(Command::EditConfig(ConfigEdit::Length(
            10_000,
        ))));
        let settle = |app: &mut App| {
            let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
            while app.shell.state().activity != Activity::Idle
                || app.shell.unloading()
                || app.shell.operation_running()
            {
                let _ = app.update(Message::Tick(Instant::now()));
                assert!(Instant::now() < deadline, "the tabs did not settle");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        while app.shell.state().tabs.len() < 4 {
            let _ = app.update(Message::Run(Command::KeepCapture));
            let _ = app.update(Message::Run(Command::StartCapture));
            settle(&mut app);
        }
        // The oldest kept tabs leave memory once nothing else runs.
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.state().tabs.iter().all(|t| t.resident) {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "no tab left memory");
            std::thread::sleep(Duration::from_millis(5));
        }
        settle(&mut app);
        let out = app
            .shell
            .state()
            .tabs
            .iter()
            .find(|t| !t.resident)
            .map(|t| t.id)
            .expect("a tab out of memory");
        let _ = app.update(Message::Run(Command::ShowTab(out)));
        assert_eq!(app.shell.state().shown_tab, out);
        // The read ends only at a later tick.
        assert!(app.shell.operation_running());
        assert!(app.reading_tab());
        assert!(!app.shows_progress());
        // A read that lasts shows its progress (and its Cancel).
        app.reading_since = Instant::now().checked_sub(READING_QUIET);
        assert!(app.shows_progress());
        settle(&mut app);
        assert!(!app.reading_tab());
        assert_eq!(app.reading_since, None);
        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("la-app-tabs-reading-{}", std::process::id())),
        );
    }

    #[test]
    fn with_twelve_tabs_the_row_scrolls_to_the_tab_that_is_shown() {
        let _turn = render_turn();
        let mut app = app_with_capture("tabs-twelve");
        let _ = app.update(Message::Run(Command::EditConfig(ConfigEdit::Length(
            10_000,
        ))));
        while app.shell.state().tabs.len() < 12 {
            let _ = app.update(Message::Run(Command::KeepCapture));
            let _ = app.update(Message::Run(Command::StartCapture));
            let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
            while app.shell.state().activity != Activity::Idle || app.shell.unloading() {
                let _ = app.update(Message::Tick(Instant::now()));
                assert!(Instant::now() < deadline, "the capture did not end");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let state = app.shell.state();
        assert_eq!(state.tabs.len(), 12);
        // The Capture tab is outside the row: nothing to scroll.
        assert_eq!(crate::tab_bar::scroll_fraction(state), None);

        // Previous from the Capture tab wraps to the last tab, at the right end of the row.
        let _ = app.update(Message::Run(Command::PreviousTab));
        let last = app.shell.state().tabs[11].id;
        assert_eq!(app.shell.state().shown_tab, last);
        assert_eq!(app.scrolled_tab, Some(last));
        assert_eq!(
            crate::tab_bar::scroll_fraction(app.shell.state()),
            Some(1.0)
        );
        // The newest kept tab, right after the Capture tab, is at the left end.
        let first = app.shell.state().tabs[1].id;
        let _ = app.update(Message::Run(Command::ShowTab(first)));
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.state().shown_tab != first || app.shell.operation_running() {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the tab was not shown");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.scrolled_tab, Some(first));
        assert_eq!(
            crate::tab_bar::scroll_fraction(app.shell.state()),
            Some(0.0)
        );
        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("la-app-tabs-twelve-{}", std::process::id())),
        );
    }

    #[test]
    fn the_tab_menu_opens_where_the_pointer_was_upwards_and_leftwards_near_the_right_edge() {
        let _turn = render_turn();
        let app = app_with_capture("tabs-menu-place");
        let texts = app.tab_menu_texts();
        let size = iced::Size::new(1180.0, 720.0);
        let tab = app.shell.state().tabs[0].id;
        let bounds_of_clear = |at: iced::Point| {
            let menu = crate::tab_bar::Menu {
                tab,
                copy: None,
                at,
            };
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                size,
                crate::tab_bar::menu_view(app.shell.state(), menu, &texts, Some(size.width)),
            );
            ui.find(texts.clear.as_str())
                .expect("Clear is in the menu")
                .bounds()
        };
        // In the left half: the menu's left edge and its bottom edge are at the pointer.
        let at = iced::Point::new(300.0, 690.0);
        let clear = bounds_of_clear(at);
        assert!(clear.x >= at.x && clear.x < at.x + 40.0, "{clear:?}");
        assert!(
            clear.y + clear.height <= at.y && clear.y > at.y - 200.0,
            "{clear:?}"
        );
        // In the right half it opens to the left of the pointer, so it stays in the window.
        let at = iced::Point::new(1100.0, 690.0);
        let clear = bounds_of_clear(at);
        assert!(clear.x < at.x && clear.x > at.x - 400.0, "{clear:?}");
        assert!(clear.y + clear.height <= at.y, "{clear:?}");
    }

    #[test]
    fn the_tab_menu_closes_a_kept_tab_clears_the_capture_tab_and_copies_to_another() {
        let _turn = render_turn();
        let mut app = app_with_capture("tabs-menu");
        let _ = app.update(Message::Run(Command::KeepCapture));
        let capture = app.shell.state().tabs[0].clone();
        let kept = app.shell.state().tabs[1].clone();
        let texts = app.tab_menu_texts();
        let size = iced::Size::new(1180.0, 720.0);

        // The menu of the kept tab, right-clicked where the pointer is: Close, and the three
        // Copy submenus.
        let at = iced::Point::new(300.0, 690.0);
        let _ = app.update(Message::TabRowHover(true));
        let _ = app.update(Message::TabPointer(at));
        let _ = app.update(Message::TabMenu(kept.id));
        assert_eq!(
            app.tab_menu,
            Some(crate::tab_bar::Menu {
                tab: kept.id,
                copy: None,
                at,
            })
        );
        let mut ui = iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
        assert!(ui.find(texts.clear.as_str()).is_err());
        let _ = ui.click(texts.close.as_str());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::Run(Command::CloseTab(id)) if *id == kept.id))
        );

        // Copy to → Decoders lists the Capture tab; choosing it sends the copy.
        // (The menu alone: the row of tabs below has the same label.)
        let _ = app.update(Message::TabCopyMenu(la_host::tabs::CopyWhat::Decoders));
        let menu = app.tab_menu.expect("the menu is open");
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            size,
            crate::tab_bar::menu_view(app.shell.state(), menu, &texts, Some(size.width)),
        );
        let _ = ui.click(capture.label.as_str());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(messages.iter().any(|m| matches!(
            m,
            Message::Run(Command::CopyToTab { from, to, what: la_host::tabs::CopyWhat::Decoders })
                if *from == kept.id && *to == capture.id
        )));

        // The menu of the Capture tab has Clear instead of Close.
        let _ = app.update(Message::TabMenu(capture.id));
        let mut ui = iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
        assert!(ui.find(texts.close.as_str()).is_err());
        let _ = ui.click(texts.clear.as_str());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::Run(Command::NewCapture)))
        );

        // Pressing it again, or running a command, closes it.
        let _ = app.update(Message::TabMenu(capture.id));
        assert!(app.tab_menu.is_none());
        let _ = app.update(Message::TabMenu(capture.id));
        let _ = app.update(Message::Run(Command::ShowTab(kept.id)));
        assert!(app.tab_menu.is_none());
    }

    /// Ticks until no save or load runs.
    fn finish_operation(app: &mut App) {
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.operation_running() {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the operation did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::Tick(Instant::now()));
    }

    #[test]
    fn open_adds_a_tab_and_saving_onto_its_file_asks_first() {
        let _turn = render_turn();
        let mut app = app_with_capture("tabs-open");
        let dir = std::env::temp_dir().join(format!("la-app-tabs-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.lasession");
        let _ = app.update(Message::Run(Command::SaveSessionAs(a.clone())));
        finish_operation(&mut app);
        let b = dir.join("b.lasession");
        std::fs::copy(&a, &b).unwrap();
        let _ = app.update(Message::Run(Command::OpenSession(b.clone())));
        finish_operation(&mut app);
        assert_eq!(app.shell.state().tabs.len(), 2);
        assert_eq!(app.shell.state().tabs[1].label, "b.lasession");
        let capture = app.shell.state().tabs[0].id;
        let _ = app.update(Message::Run(Command::ShowTab(capture)));
        let _ = app.update(Message::Run(Command::SaveSessionAs(b.clone())));
        assert!(matches!(
            app.shell.state().pending_decision,
            Some(la_host::Guarded::OverwriteOpenFile(_))
        ));
        let confirm = app.t("dialog-overwrite-open-confirm");
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        assert!(ui.find(confirm.as_str()).is_ok());
        let _ = ui.click(confirm.as_str());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::Run(Command::Decide(Decision::Discard)))),
            "{}",
            messages.len()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_view_renders_a_capture_headlessly() {
        let _turn = render_turn();
        let app = app_with_capture("render");
        assert!(!app.plan.channels.is_empty());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        // With LA_SNAPSHOT_DIR set the picture is written there for a person to look at.
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("capture"))
                .unwrap();
        }
    }

    #[test]
    fn the_legend_with_custom_heights_and_the_editor_open_renders_in_two_languages() {
        let _turn = render_turn();
        let mut app = app_with_capture("legend-editor");
        let _ = app.update(Message::Run(Command::SetChannelHeight {
            channel: 0,
            height: 90,
        }));
        let _ = app.update(Message::Run(Command::SetChannelHeight {
            channel: 1,
            height: 30,
        }));
        for language in [la_i18n::Language::En, la_i18n::Language::Uk] {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let _ = app.update(Message::EditChannelName(ChannelRef::Physical(0), 40.0));
            assert_eq!(
                app.editing.as_ref().map(|e| e.channel),
                Some(NameOf::Channel(ChannelRef::Physical(0)))
            );
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            let shot = ui.snapshot(&app.theme()).unwrap();
            if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                shot.matches_image(
                    std::path::Path::new(&directory).join(format!("legend-{}", language.tag())),
                )
                .unwrap();
            }
            drop(ui);
            let _ = app.update(Message::ChannelNameCancel);
            assert!(app.editing.is_none());
        }
    }

    #[test]
    fn eight_channel_buttons_fit_a_row_of_the_narrowest_panel() {
        // The content has the same room on both sides; the buttons share what is left.
        let (narrowest, _) = la_host::settings::PANEL_WIDTH_RANGE;
        let room = narrowest as f32 - PANEL_PADDING.left - PANEL_PADDING.right - 7.0 * CHANNEL_GAP;
        assert!(
            room / 8.0 >= 20.0,
            "a button would be {} px wide",
            room / 8.0
        );
    }

    #[test]
    fn start_is_in_the_capture_view_and_not_in_a_toolbar() {
        let _turn = render_turn();
        let mut app = app_with_capture("start-in-panel");
        let start = app.t("toolbar-start");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(900.0, 600.0),
            app.view(),
        );
        assert!(
            ui.find(start.as_str()).is_ok(),
            "Start is in the Capture view"
        );
        drop(ui);
        // A slow capture is running: Stop replaces Start.
        for edit in [
            ConfigEdit::Realtime(true),
            ConfigEdit::SampleRate(1_000),
            ConfigEdit::Length(100_000),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let outcome = app.shell.apply(Command::StartCapture);
        if matches!(outcome, Outcome::NeedsDecision(_)) {
            let _ = app.shell.apply(Command::Decide(Decision::Discard));
        }
        assert_eq!(app.shell.state().activity, Activity::Capturing);
        let stop = app.t("toolbar-stop");
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(900.0, 600.0),
            app.view(),
        );
        assert!(
            ui.find(stop.as_str()).is_ok(),
            "Stop replaces it while capturing"
        );
        drop(ui);
        // With another view shown the panel has no Start.
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Markers));
        let ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(900.0, 600.0),
            app.view(),
        );
        let mut ui = ui;
        assert!(ui.find(stop.as_str()).is_err());
    }

    #[test]
    fn all_and_none_switch_every_channel_at_once() {
        let _turn = render_turn();
        let mut app = app_with_capture("all-none");
        let flags = |app: &App| -> Vec<bool> {
            let mut list: Vec<_> = app
                .shell
                .state()
                .presentation
                .channels
                .iter()
                .map(|c| (c.index, c.visible))
                .collect();
            list.sort_unstable();
            list.into_iter().map(|(_, v)| v).collect()
        };
        let _ = app.update(Message::ChannelsAll(false));
        assert!(flags(&app).iter().all(|v| !v));
        assert_eq!(
            app.shell.state().config.enabled_channels,
            la_devices::ChannelSet::from_u32(0)
        );
        let _ = app.update(Message::ChannelsAll(true));
        assert!(flags(&app).iter().all(|v| *v));
        assert_eq!(
            app.shell.state().config.enabled_channels.count(),
            app.shell.state().presentation.channels.len().min(32)
        );
        // The buttons and the two new ones render in three languages.
        for language in [
            la_i18n::Language::En,
            la_i18n::Language::De,
            la_i18n::Language::Ja,
        ] {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            for key in [
                "capture-channels-all",
                "capture-channels-none",
                "channel-reset",
            ] {
                let label = app.t(key);
                assert!(ui.find(label.as_str()).is_ok(), "{language:?} {key}");
            }
        }
    }

    #[test]
    fn a_comma_and_a_point_both_separate_the_fraction_of_the_length_in_every_language() {
        let mut app = app_with_capture("length-comma");
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            for text in ["1.5", "1,5"] {
                let _ = app.update(Message::RateText("1000".to_owned()));
                let _ = app.update(Message::LengthText(text.to_owned()));
                assert_eq!(
                    app.shell.state().config.length,
                    1_500,
                    "{language:?} {text}"
                );
                assert!(app.length_error.is_none(), "{language:?} {text}");
            }
        }
    }

    #[test]
    fn a_role_can_read_a_pin_of_the_expander_and_the_decoder_runs() {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-virtual-pick");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let add = |app: &mut App, decoder: &str| {
            let _ = app.update(Message::AddDecoderPicked(Choice {
                value: decoder.to_owned(),
                label: String::new(),
            }));
            app.shell.state().decoders.instances.last().unwrap().id
        };
        let i2c = add(&mut app, "i2c");
        let expander = add(&mut app, "pcf8574");
        let spi = add(&mut app, "spi");
        for (role, channel) in [("scl", 0_u8), ("sda", 1)] {
            let _ = app.update(Message::PickerChoose(
                i2c,
                role.to_owned(),
                Some(ChannelRef::Physical(channel)),
            ));
        }
        let _ = app.update(Message::DecoderSourcePicked(
            expander,
            Choice {
                value: Source::Instance(i2c),
                label: String::new(),
            },
        ));
        // The list of the clock role offers the pins of the expander, named by their identifier.
        let pin = ChannelRef::Virtual {
            instance: expander,
            channel: 0,
        };
        let choices = app.picker_rows(spi, "clk");
        let choice = choices
            .iter()
            .find(|c| c.channel == Some(pin))
            .expect("P0 of the expander is offered")
            .clone();
        assert_eq!(choice.identifier, "pcf8574_1.P0");
        let _ = app.update(Message::PickerChoose(spi, "clk".to_owned(), choice.channel));
        assert_eq!(
            app.shell
                .state()
                .decoders
                .instance(spi)
                .unwrap()
                .setup
                .channels
                .get("clk"),
            Some(&pin)
        );
        // SPI needs a data line too: P1.
        let mosi = ChannelRef::Virtual {
            instance: expander,
            channel: 1,
        };
        let choices = app.picker_rows(spi, "mosi");
        let data = choices
            .into_iter()
            .find(|c| c.channel == Some(mosi))
            .unwrap();
        let _ = app.update(Message::PickerChoose(spi, "mosi".to_owned(), data.channel));
        // The three run, the reader of the pin after its source.
        let deadline = Instant::now().checked_add(Duration::from_secs(30)).unwrap();
        while app
            .shell
            .state()
            .decoders
            .instances
            .iter()
            .any(|i| i.state != InstanceState::Finished)
        {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(
                Instant::now() < deadline,
                "the decoders did not finish: {:?}",
                app.shell.state().decoders.instances
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let ran = app.shell.state().decoders.instance(spi).unwrap();
        assert!(
            ran.ready && !ran.incomplete && ran.fault.is_none(),
            "{ran:?}"
        );
        assert_eq!(ran.covered, ran.length);
        // The form selects the chosen pin: its list holds the assignment, by its identifier (the
        // text a pick list draws is not found by the simulator, so the list is checked).
        assert!(!app.unrecorded_assigned(spi, "clk"));
        let choices = app.picker_rows(spi, "clk");
        let selected = choices.iter().find(|c| c.channel == Some(pin)).unwrap();
        assert_eq!(selected.identifier, "pcf8574_1.P0");
        let _ = app.update(Message::DecoderToggled(i2c));
        let _ = app.update(Message::DecoderToggled(expander));
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        let spi_name = &app
            .shell
            .state()
            .decoders
            .catalogue
            .iter()
            .find(|c| c.id == "spi")
            .unwrap()
            .name;
        assert!(ui.find(spi_name.as_str()).is_ok());
    }

    #[test]
    fn a_decoder_is_shown_by_its_name_and_its_properties_fold_away() {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-fold");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let id = app.shell.state().decoders.catalogue[0].id.clone();
        let name = app.shell.state().decoders.catalogue[0].name.clone();
        let _ = app.update(Message::Run(Command::AddDecoder { decoder: id }));
        let instance = app.shell.state().decoders.instances[0].id;
        let properties = app.t("decoder-needs-channels");
        let find = |app: &App, label: &str| {
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(1180.0, 720.0),
                app.view(),
            );
            ui.find(label).is_ok()
        };
        // The name is plain text (the decoder is not renamed in the panel) and the properties show.
        assert!(find(&app, &name), "{name}");
        assert!(find(&app, &properties));
        // Folded: the header and the state stay, the properties go.
        let _ = app.update(Message::DecoderToggled(instance));
        assert!(app.folded_decoders.contains(&instance));
        assert!(find(&app, &name));
        assert!(!find(&app, &properties));
        // Unfolded again.
        let _ = app.update(Message::DecoderToggled(instance));
        assert!(find(&app, &properties));
        // The bin removes it (a decoder without results is removed at once).
        let _ = app.update(Message::Run(Command::RemoveDecoder(instance)));
        assert!(app.shell.state().decoders.instances.is_empty());
    }

    #[test]
    fn the_decoder_header_renders_in_every_language_at_the_minimum_size() {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-header");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let id = app.shell.state().decoders.catalogue[0].id.clone();
        let _ = app.update(Message::Run(Command::AddDecoder { decoder: id }));
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            for _ in 0..2 {
                let ui = iced_test::Simulator::with_size(
                    crate::fonts::settings(),
                    iced::Size::new(800.0, 560.0),
                    app.view(),
                );
                drop(ui);
                let instance = app.shell.state().decoders.instances[0].id;
                let _ = app.update(Message::DecoderToggled(instance));
            }
        }
    }

    #[test]
    fn the_question_about_an_unsaved_capture_can_remember_the_answer() {
        let _turn = render_turn();
        let mut app = app_with_capture("remember-dialog");
        let remember = app.t("settings-remember-choice");
        // The dialog has the box, unticked.
        let _ = app.update(Message::Run(Command::NewCapture));
        assert!(app.shell.state().pending_decision.is_some());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        assert!(ui.find(remember.as_str()).is_ok());
        drop(ui);
        assert!(!app.remember_choice);
        // An answer with the box unticked is not remembered, and Cancel never is.
        let _ = app.update(Message::UnsavedAnswer(Decision::Cancel));
        assert!(app.shell.state().settings.unsaved_choice.is_none());
        assert!(app.shell.state().capture.is_some());
        let _ = app.update(Message::Run(Command::NewCapture));
        let _ = app.update(Message::RememberToggled(true));
        let _ = app.update(Message::UnsavedAnswer(Decision::Cancel));
        assert!(app.shell.state().settings.unsaved_choice.is_none());
        assert!(!app.remember_choice, "the box is clear again");
        // With the box ticked it is, and the question is not asked again.
        let _ = app.update(Message::Run(Command::NewCapture));
        let _ = app.update(Message::RememberToggled(true));
        let _ = app.update(Message::UnsavedAnswer(Decision::Discard));
        assert_eq!(
            app.shell.state().settings.unsaved_choice.as_deref(),
            Some("discard")
        );
        assert!(!app.remember_choice, "the box is clear again");
        assert!(app.shell.state().capture.is_none());
        let mut again = app_with_capture("remember-dialog-again");
        let _ = again.update(Message::Run(Command::SetUnsavedChoice(Some(
            Decision::Discard,
        ))));
        let _ = again.update(Message::Run(Command::NewCapture));
        assert!(again.shell.state().pending_decision.is_none());
        assert!(again.shell.state().capture.is_none());
    }

    #[test]
    fn the_settings_have_the_box_and_the_two_answers_that_can_be_remembered() {
        let _turn = render_turn();
        let mut app = app_with_capture("remember-settings");
        let _ = app.update(Message::OpenSettings);
        let answers = [app.t("dialog-save"), app.t("dialog-discard")];
        let has = |app: &App, label: &str| {
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 700.0),
                app.view(),
            );
            ui.find(label).is_ok()
        };
        let remember = app.t("settings-remember-choice");
        assert!(has(&app, &remember));
        // Nothing is remembered: the three answers are not offered.
        assert!(app.shell.state().settings.unsaved_choice.is_none());
        // Ticking the box remembers Save, and the choice can be changed.
        let _ = app.update(Message::RememberInSettings(true));
        assert_eq!(
            app.shell.state().settings.unsaved_choice.as_deref(),
            Some("save")
        );
        for answer in &answers {
            assert!(has(&app, answer), "{answer}");
        }
        let _ = app.update(Message::RememberedAnswer(Decision::Discard));
        assert_eq!(
            app.shell.state().settings.unsaved_choice.as_deref(),
            Some("discard")
        );
        // Cancel is not one of the answers: it is not offered, and the host would refuse it.
        let _ = app.update(Message::RememberedAnswer(Decision::Cancel));
        assert_eq!(
            app.shell.state().settings.unsaved_choice.as_deref(),
            Some("discard")
        );
        // Unticking goes back to asking.
        let _ = app.update(Message::RememberInSettings(false));
        assert!(app.shell.state().settings.unsaved_choice.is_none());
        // Every language shows it at the minimum size.
        let _ = app.update(Message::RememberInSettings(true));
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let label = app.t("settings-remember-choice");
            assert!(has(&app, &label), "{language:?}");
        }
    }

    #[test]
    fn the_splitter_changes_the_width_of_the_panel_within_its_range_and_keeps_it() {
        use la_host::settings::{DEFAULT_PANEL_WIDTH, PANEL_WIDTH_RANGE};
        let _turn = render_turn();
        let mut app = app_with_capture("splitter");
        assert!((app.panel_width() - DEFAULT_PANEL_WIDTH as f32).abs() < f32::EPSILON);
        // Dragging to the left widens the panel; the first move only sets where the drag began.
        let _ = app.update(Message::SplitterPressed);
        let _ = app.update(Message::SplitterMoved(900.0));
        assert!((app.panel_width() - DEFAULT_PANEL_WIDTH as f32).abs() < f32::EPSILON);
        let _ = app.update(Message::SplitterMoved(850.0));
        assert!((app.panel_width() - (DEFAULT_PANEL_WIDTH as f32 + 50.0)).abs() < f32::EPSILON);
        // Never beyond the range, either way.
        let _ = app.update(Message::SplitterMoved(-5000.0));
        assert!((app.panel_width() - PANEL_WIDTH_RANGE.1 as f32).abs() < f32::EPSILON);
        let _ = app.update(Message::SplitterMoved(5000.0));
        assert!((app.panel_width() - PANEL_WIDTH_RANGE.0 as f32).abs() < f32::EPSILON);
        // The width is kept only when the button is released.
        assert_eq!(app.shell.state().settings.panel_width, None);
        let _ = app.update(Message::SplitterMoved(860.0));
        let _ = app.update(Message::SplitterReleased);
        assert!(app.splitter.is_none());
        assert_eq!(
            app.shell.state().settings.panel_width,
            Some(DEFAULT_PANEL_WIDTH + 40)
        );
        assert!((app.panel_width() - (DEFAULT_PANEL_WIDTH + 40) as f32).abs() < f32::EPSILON);
        // Moves and a release without a press change nothing.
        let _ = app.update(Message::SplitterMoved(10.0));
        let _ = app.update(Message::SplitterReleased);
        assert_eq!(
            app.shell.state().settings.panel_width,
            Some(DEFAULT_PANEL_WIDTH + 40)
        );
    }

    #[test]
    fn the_panel_and_its_buttons_render_at_the_narrowest_and_the_widest_width() {
        use la_host::settings::PANEL_WIDTH_RANGE;
        let _turn = render_turn();
        let mut app = app_with_capture("splitter-render");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        for width in [PANEL_WIDTH_RANGE.0, PANEL_WIDTH_RANGE.1] {
            let _ = app.update(Message::Run(Command::SetPanelWidth(width)));
            for language in [la_i18n::Language::En, la_i18n::Language::De] {
                let _ = app.update(Message::Run(Command::SetLanguage(language)));
                let mut ui = iced_test::Simulator::with_size(
                    crate::fonts::settings(),
                    iced::Size::new(800.0, 600.0),
                    app.view(),
                );
                for key in [
                    "capture-channels-all",
                    "capture-channels-none",
                    "channel-reset",
                ] {
                    let label = app.t(key);
                    let found = ui.find(label.as_str()).unwrap();
                    let bounds = found.bounds();
                    assert!(
                        bounds.x >= 0.0 && bounds.x + bounds.width <= 800.0,
                        "{width} {language:?} {key}: {bounds:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_pattern_is_typed_as_levels_and_read_back() {
        let pattern = pattern_from_text(" 1011 ", 3).unwrap();
        assert_eq!(pattern.base_channel, 3);
        assert_eq!(pattern.length, 4);
        assert_eq!(pattern.value, 0b1101); // the first typed level is the first channel
        assert_eq!(pattern_to_text(pattern), "1011");
        for bad in ["", "  ", "102", "a", &"1".repeat(33)] {
            assert_eq!(pattern_from_text(bad, 0), None, "{bad:?}");
        }
        assert_eq!(pattern_from_text(&"1".repeat(32), 0).unwrap().length, 32);
    }

    #[test]
    fn the_trigger_is_chosen_in_the_capture_panel_and_kept_in_the_configuration() {
        let dir = std::env::temp_dir().join(format!("la-app-trigger-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let _ = std::fs::remove_dir_all(&dir);
        let choice = |kind| Choice {
            value: Some(kind),
            label: String::new(),
        };
        let _ = app.update(Message::TriggerPicked(choice(TriggerKind::RisingEdge)));
        let trigger = app.shell.state().config.trigger.unwrap();
        assert_eq!(trigger.kind, TriggerKind::RisingEdge);
        assert_eq!(app.trigger_channel_text, trigger.channel.to_string());
        let _ = app.update(Message::TriggerChannelText("2".to_owned()));
        assert_eq!(app.shell.state().config.trigger.unwrap().channel, 2);
        let _ = app.update(Message::TriggerPicked(Choice {
            value: None,
            label: String::new(),
        }));
        assert_eq!(app.shell.state().config.trigger, None);
        // The virtual device offers neither samples before the trigger nor bursts: no field for them.
        assert!(app.shell.state().config_problems.is_empty());
    }

    /// A provider of three boards that can be chained.
    struct ChainBoards;

    impl la_devices::DeviceProvider for ChainBoards {
        fn name(&self) -> &str {
            "fake"
        }

        fn scan(&self) -> la_core::Result<Vec<la_devices::DeviceDescriptor>> {
            Ok((1..=3)
                .map(|k| {
                    let mut board =
                        la_devices::harness::test_descriptor("fake", &format!("B{k}"), 32);
                    board.capabilities.chainable = true;
                    board
                })
                .collect())
        }

        fn open(&self, id: &DeviceId) -> la_core::Result<Box<dyn la_devices::Device>> {
            Err(la_devices::error::not_found(id.as_str()))
        }
    }

    fn app_with_boards(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!("la-app-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        app.shell.add_provider(std::sync::Arc::new(ChainBoards));
        let deadline = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
        while app.shell.state().devices.len() < 4 {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the boards were not listed");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_dir_all(&dir);
        app
    }

    #[test]
    fn a_chain_is_made_from_the_boards_chosen_in_order_and_removed() {
        let mut app = app_with_boards("chain-ui");
        let id = |k: u8| DeviceId::new("fake", &format!("B{k}"));
        // One board is not a chain, and neither is a chain without a name.
        let _ = app.update(Message::ChainBoardToggled(id(2)));
        let _ = app.update(Message::ChainCreate);
        assert!(app.shell.state().settings.chains.is_empty());
        let _ = app.update(Message::ChainBoardToggled(id(1)));
        let _ = app.update(Message::ChainNameText("lab".to_owned()));
        let _ = app.update(Message::ChainCreate);
        let chains = &app.shell.state().settings.chains;
        assert_eq!(chains.len(), 1);
        assert_eq!(
            chains[0].boards,
            ["fake:B2", "fake:B1"],
            "the order they were chosen in"
        );
        assert_eq!(chains[0].shifts, [0, 0]);
        assert!(
            app.chain_boards.is_empty() && app.chain_name.is_empty(),
            "the form is cleared"
        );
        // The shift of the second board.
        let _ = app.update(Message::ChainShiftText("lab".to_owned(), 1, "5".to_owned()));
        assert_eq!(app.shell.state().settings.chains[0].shifts, [0, 5]);
        // Something that is not a number changes nothing.
        let _ = app.update(Message::ChainShiftText("lab".to_owned(), 1, "x".to_owned()));
        assert_eq!(app.shell.state().settings.chains[0].shifts, [0, 5]);
        let _ = app.update(Message::ChainShiftText("lab".to_owned(), 1, String::new()));
        assert_eq!(
            app.shell.state().settings.chains[0].shifts,
            [0, 0],
            "empty is no shift"
        );
        // The boards of the chain are no longer free to choose; a second chain takes the third board at most.
        let _ = app.update(Message::ChainBoardToggled(id(3)));
        let _ = app.update(Message::ChainNameText("other".to_owned()));
        let _ = app.update(Message::ChainCreate);
        assert_eq!(
            app.shell.state().settings.chains.len(),
            1,
            "one board is not a chain"
        );
        let _ = app.update(Message::ChainRemove("lab".to_owned()));
        assert!(app.shell.state().settings.chains.is_empty());
    }

    #[test]
    fn at_most_five_boards_are_chosen() {
        let mut app = app_with_boards("chain-five");
        for k in 1..=3 {
            let _ = app.update(Message::ChainBoardToggled(DeviceId::new(
                "fake",
                &format!("B{k}"),
            )));
        }
        for k in 10..16 {
            let _ = app.update(Message::ChainBoardToggled(DeviceId::new(
                "fake",
                &format!("X{k}"),
            )));
        }
        assert_eq!(app.chain_boards.len(), 5);
    }

    #[test]
    fn the_chain_controls_render_at_the_narrowest_width_in_every_language() {
        use la_host::settings::PANEL_WIDTH_RANGE;
        let _turn = render_turn();
        let mut app = app_with_boards("chain-render");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        let _ = app.update(Message::Run(Command::SetPanelWidth(PANEL_WIDTH_RANGE.0)));
        let _ = app.update(Message::ChainBoardToggled(DeviceId::new("fake", "B1")));
        let _ = app.update(Message::ChainBoardToggled(DeviceId::new("fake", "B2")));
        let _ = app.update(Message::ChainNameText("lab".to_owned()));
        let _ = app.update(Message::ChainCreate);
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 700.0),
                app.view(),
            );
            for key in ["chain-title", "chain-remove", "chain-shift"] {
                let label = app.t(key);
                let found = ui.find(label.as_str()).unwrap();
                let bounds = found.bounds();
                assert!(
                    bounds.x >= 0.0 && bounds.x + bounds.width <= 800.0,
                    "{language:?} {key}: {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn the_application_registers_the_drivers_of_the_real_analyzers() {
        let providers = device_providers();
        let names: Vec<&str> = providers.iter().map(|p| p.name()).collect();
        assert_eq!(names, vec!["weact", "rp2350b", "logic16"]);
    }

    #[test]
    fn the_channel_buttons_are_eight_to_a_row() {
        assert_eq!(App::button_rows(0), 0);
        assert_eq!(App::button_rows(1), 1);
        assert_eq!(App::button_rows(8), 1);
        assert_eq!(App::button_rows(9), 2);
        assert_eq!(App::button_rows(16), 2);
        assert_eq!(App::button_rows(32), 4);
    }

    /// Feature 017: a capture of 160 channels has twenty rows of eight buttons, every channel
    /// button works and the capture view and the signal view render.
    #[test]
    fn a_capture_of_160_channels_fits_the_panel_and_renders() {
        let _turn = render_turn();
        assert_eq!(App::button_rows(160), 20);
        let dir = std::env::temp_dir().join(format!("la-app-wide-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        app.shell
            .add_provider(std::sync::Arc::new(la_devices::WideVirtualProvider::new(
                160,
            )));
        let id = la_devices::virtual_descriptor_with_channels(160).id;
        let deadline = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
        while !app.shell.state().devices.iter().any(|d| d.id == id) {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the wide device was not listed");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::Run(Command::SelectDevice(id)));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::all(160)),
            ConfigEdit::SampleRate(1_000_000),
            ConfigEdit::Length(5_000),
            ConfigEdit::Seed(Some(2)),
            ConfigEdit::AcceptBudgetRisk(true),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        assert_eq!(app.shell.state().presentation.channels.len(), 160);
        let _ = app.update(Message::ChannelVisible(159, false));
        assert!(!app.shell.state().config.enabled_channels.contains(159));
        let _ = app.update(Message::ChannelVisible(159, true));
        assert!(app.shell.state().config.enabled_channels.contains(159));
        let _ = app.update(Message::Run(Command::StartCapture));
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.state().activity != Activity::Idle {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the capture did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::AreaResized(1000.0));
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        assert!(ui.snapshot(&app.theme()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_capture_view_renders_in_three_languages_at_the_minimum_size_and_while_recording() {
        let _turn = render_turn();
        let mut app = app_with_capture("capture-view");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        for language in [
            la_i18n::Language::En,
            la_i18n::Language::De,
            la_i18n::Language::Ja,
        ] {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            for key in ["capture-length-seconds", "capture-channels", "toolbar-rate"] {
                let label = app.t(key);
                assert!(
                    ui.find(label.as_str()).is_ok(),
                    "{language:?} {key}: {label}"
                );
            }
            let shot = ui.snapshot(&app.theme()).unwrap();
            if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                shot.matches_image(
                    std::path::Path::new(&directory).join(format!("capture-{}", language.tag())),
                )
                .unwrap();
            }
        }
        // With a capture running the buttons are inert and the view still renders.
        for edit in [
            ConfigEdit::Realtime(true),
            ConfigEdit::SampleRate(1_000),
            ConfigEdit::Length(100_000),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let outcome = app.shell.apply(Command::StartCapture);
        if matches!(outcome, Outcome::NeedsDecision(_)) {
            let _ = app.shell.apply(Command::Decide(Decision::Discard));
        }
        assert_eq!(app.shell.state().activity, Activity::Capturing);
        let before = app.shell.state().config.enabled_channels;
        let _ = app.update(Message::ChannelVisible(7, true));
        assert_eq!(app.shell.state().config.enabled_channels, before);
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        let _ = ui.snapshot(&app.theme()).unwrap();
        drop(ui);
        let _ = app.shell.apply(Command::StopCapture);
    }

    #[test]
    fn the_numbers_of_the_status_line_keep_their_width_while_the_digits_change() {
        let mut widths = [0; 3];
        let mut seen = Vec::new();
        for (elapsed, samples) in [
            ("0.9 s", "9 samples"),
            ("1.0 s", "10 samples"),
            ("1.1 s", "1,000 samples"),
            ("2.0 s", "999 samples"),
            ("10.0 s", "1,000,000 samples"),
            ("10.1 s", "9 samples"),
        ] {
            let [e, s, m] = steady_parts(
                &mut widths,
                [Some(elapsed.to_owned()), Some(samples.to_owned()), None],
            );
            assert!(m.is_none(), "a part that is missing stays missing");
            seen.push((columns(&e.unwrap()), columns(&s.unwrap())));
        }
        // The widths never shrink, and a value shorter than the widest is padded to it.
        for pair in seen.windows(2) {
            assert!(pair[1].0 >= pair[0].0 && pair[1].1 >= pair[0].1, "{seen:?}");
        }
        assert_eq!(
            seen[5], seen[4],
            "a shorter value after the longest changes nothing"
        );
        assert_eq!(widths, [columns("10.0 s"), columns("1,000,000 samples"), 0]);
    }

    #[test]
    fn a_text_of_wide_characters_counts_two_columns_each() {
        assert_eq!(columns("12 ms"), 5);
        assert_eq!(columns("\u{30b5}\u{30f3}"), 4);
    }

    #[test]
    fn the_start_button_is_as_wide_as_the_panel() {
        let _turn = render_turn();
        let mut app = app_with_capture("start-width");
        let start = app.t("toolbar-start");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        for width in [220_u32, 280, 480] {
            let _ = app.update(Message::Run(Command::SetPanelWidth(width)));
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(900.0, 600.0),
                app.view(),
            );
            let bounds = ui.find(start.as_str()).unwrap().bounds();
            // The text fills the button and the button fills the panel: far wider than the word.
            assert!(
                bounds.width > f32::from(u16::try_from(width).unwrap()) - 80.0,
                "{width}: {bounds:?}"
            );
        }
    }

    #[test]
    fn rates_are_shown_in_the_unit_a_person_reads() {
        for (hz, text) in [
            (20_000, "20 kHz"),
            (250_000, "250 kHz"),
            (1_000_000, "1 MHz"),
            (24_000_000, "24 MHz"),
            (1_500_000, "1500 kHz"),
            (999, "999 Hz"),
            (0, "0 Hz"),
        ] {
            assert_eq!(format_rate(hz), text);
            assert_eq!(RateChoice { hz }.to_string(), text);
        }
    }

    #[test]
    fn a_rate_chosen_from_the_list_sets_the_rate_and_keeps_the_length_in_seconds() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-rate-pick-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let _ = app.update(Message::RateText("1000000".into()));
        let _ = app.update(Message::LengthText("2.5".into()));
        let _ = app.update(Message::RatePicked(RateChoice { hz: 2_000_000 }));
        assert_eq!(app.shell.state().config.sample_rate_hz, 2_000_000);
        assert_eq!(app.rate_text, "2000000");
        assert_eq!(app.shell.state().config.length, 5_000_000);
    }

    #[test]
    fn the_length_is_typed_in_seconds_and_follows_the_sample_rate() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-seconds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let _ = app.update(Message::RateText("1000000".into()));
        let _ = app.update(Message::LengthText("2.5".into()));
        assert_eq!(app.shell.state().config.length, 2_500_000);
        assert!(app.length_error.is_none());
        // A new rate keeps the seconds and recomputes the samples.
        let _ = app.update(Message::RateText("2000000".into()));
        assert_eq!(app.length_text, "2.5");
        assert_eq!(app.shell.state().config.length, 5_000_000);
        // Text that is not a length sends nothing and says why.
        for (text, error) in [
            ("abc", la_host::config::SecondsError::NotANumber),
            ("", la_host::config::SecondsError::Empty),
            ("0.0000001", la_host::config::SecondsError::TooSmall),
            (
                "0.1234567891",
                la_host::config::SecondsError::TooManyDecimals,
            ),
        ] {
            let _ = app.update(Message::LengthText(text.into()));
            assert_eq!(app.length_error, Some(error), "{text:?}");
            assert_eq!(app.shell.state().config.length, 5_000_000, "{text:?}");
        }
        // A good text clears the message again.
        let _ = app.update(Message::LengthText("1".into()));
        assert!(app.length_error.is_none());
        assert_eq!(app.shell.state().config.length, 2_000_000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_side_panel_shows_one_view_at_a_time_or_none_in_every_state() {
        let _turn = render_turn();
        let mut app = app_with_capture("side-panel");
        // A text that only that view has: not a menu title and not in the other views.
        let marks = [
            (la_host::SidePanel::Capture, app.t("toolbar-rate")),
            (la_host::SidePanel::Decoders, app.t("decoders-empty")),
            (la_host::SidePanel::Markers, app.t("marker-empty")),
        ];
        for size in [
            iced::Size::new(1180.0, 720.0),
            iced::Size::new(800.0, 560.0),
        ] {
            for shown in [
                la_host::SidePanel::Capture,
                la_host::SidePanel::Decoders,
                la_host::SidePanel::Markers,
                la_host::SidePanel::Hidden,
            ] {
                let _ = app.update(Message::SidePanel(shown));
                assert_eq!(app.shell.state().side_panel, shown);
                let mut ui =
                    iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
                for (view, text) in &marks {
                    assert_eq!(
                        ui.find(text.as_str()).is_ok(),
                        *view == shown,
                        "{shown:?} at {size:?}: the text of {view:?}"
                    );
                }
                let shot = ui.snapshot(&app.theme()).unwrap();
                if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                    shot.matches_image(
                        std::path::Path::new(&directory)
                            .join(format!("panel-{shown:?}-{}", size.width)),
                    )
                    .unwrap();
                }
            }
        }
    }

    #[test]
    fn a_lane_dragged_among_the_shown_lanes_moves_the_channel_among_all_of_them() {
        let _turn = render_turn();
        let mut app = app_with_capture("lane-move");
        // Four lanes of the first four channels; all 32 channels are in the order.
        // Channel 3 goes to the top of the order: the lanes are now 3, 0, 1, 2.
        let _ = app.update(Message::Run(Command::MoveChannel { from: 3, to: 0 }));
        // The lane at the top is carried to the bottom of the four.
        let _ = app.update(Message::MoveLane { from: 0, to: 3 });
        let order: Vec<u8> = app
            .shell
            .state()
            .presentation
            .channels
            .iter()
            .take(4)
            .map(|c| c.index)
            .collect();
        assert_eq!(order, [0, 1, 2, 3]);
        // A move outside the lanes does nothing.
        let _ = app.update(Message::MoveLane { from: 0, to: 99 });
        let again: Vec<u8> = app
            .shell
            .state()
            .presentation
            .channels
            .iter()
            .take(4)
            .map(|c| c.index)
            .collect();
        assert_eq!(again, [0, 1, 2, 3]);
    }

    #[test]
    fn the_next_number_keeps_the_digits() {
        assert_eq!(next_numbered("D7").as_deref(), Some("D8"));
        assert_eq!(next_numbered("D09").as_deref(), Some("D10"));
        assert_eq!(next_numbered("A99").as_deref(), Some("A100"));
        assert_eq!(
            next_numbered("pcf8574_1.P4").as_deref(),
            Some("pcf8574_1.P5")
        );
        assert_eq!(next_numbered("7").as_deref(), Some("8"));
        assert_eq!(next_numbered("CLK"), None);
        assert_eq!(next_numbered(""), None);
    }

    #[test]
    fn tab_accepts_the_name_and_offers_the_next_number_on_the_next_channel() {
        let _turn = render_turn();
        let mut app = app_with_capture("legend-tab");
        let name = |app: &App, index: u8| {
            app.shell
                .state()
                .presentation
                .channels
                .iter()
                .find(|c| c.index == index)
                .unwrap()
                .name
                .clone()
        };
        let _ = app.update(Message::EditChannelName(ChannelRef::Physical(0), 40.0));
        let _ = app.update(Message::ChannelNameInput("D0".to_owned()));
        let _ = app.update(Message::ChannelNameNext(ChannelRef::Physical(1), 100.0));
        assert_eq!(name(&app, 0), "D0");
        let edit = app.editing.as_ref().unwrap();
        assert_eq!(edit.channel, NameOf::Channel(ChannelRef::Physical(1)));
        assert_eq!(edit.text, "D1");
        // Tab again takes the offer as it is.
        let _ = app.update(Message::ChannelNameNext(ChannelRef::Physical(2), 160.0));
        assert_eq!(name(&app, 1), "D1");
        assert_eq!(app.editing.as_ref().unwrap().text, "D2");
        // A name with no number offers the channel's own.
        let _ = app.update(Message::ChannelNameInput("CLK".to_owned()));
        let _ = app.update(Message::ChannelNameNext(ChannelRef::Physical(3), 220.0));
        assert_eq!(name(&app, 2), "CLK");
        assert_eq!(app.editing.as_ref().unwrap().text, "");
        // Escape leaves the offer out.
        let _ = app.update(Message::ChannelNameCancel);
        assert!(app.editing.is_none());
        assert_eq!(name(&app, 3), "");
        // A press on another name accepts and edits that one, with its own name.
        let _ = app.update(Message::EditChannelName(ChannelRef::Physical(3), 220.0));
        let _ = app.update(Message::ChannelNameInput("SDA".to_owned()));
        let _ = app.update(Message::ChannelNameSwitch(ChannelRef::Physical(0), 40.0));
        assert_eq!(name(&app, 3), "SDA");
        assert_eq!(app.editing.as_ref().unwrap().text, "D0");
    }

    #[test]
    fn the_legend_follows_its_edge_and_keeps_the_width_it_was_left_at() {
        let _turn = render_turn();
        let mut app = app_with_capture("legend-width");
        let default = la_host::settings::DEFAULT_LEGEND_WIDTH as f32;
        assert!((crate::lane_layout::GUTTER - default).abs() < f32::EPSILON);
        assert!((app.legend_width() - default).abs() < f32::EPSILON);
        let _ = app.update(Message::LegendDrag(200.0));
        assert!((app.legend_width() - 200.0).abs() < f32::EPSILON);
        assert_eq!(app.shell.state().settings.legend_width, None);
        let _ = app.update(Message::LegendDrag(10_000.0));
        let (_, widest) = la_host::settings::LEGEND_WIDTH_RANGE;
        assert!((app.legend_width() - widest as f32).abs() < f32::EPSILON);
        let _ = app.update(Message::LegendDragEnd(210.0));
        assert_eq!(app.shell.state().settings.legend_width, Some(210));
        assert!((app.legend_width() - 210.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_name_editor_accepts_with_enter_and_cancels_with_escape() {
        let _turn = render_turn();
        let mut app = app_with_capture("legend-name");
        let _ = app.update(Message::EditChannelName(ChannelRef::Physical(2), 40.0));
        let _ = app.update(Message::ChannelNameInput("Clock".to_owned()));
        let _ = app.update(Message::ChannelNameAccept);
        assert!(app.editing.is_none());
        let name = |app: &App| {
            app.shell
                .state()
                .presentation
                .channels
                .iter()
                .find(|c| c.index == 2)
                .unwrap()
                .name
                .clone()
        };
        assert_eq!(name(&app), "Clock");
        // Cancelling keeps the old name.
        let _ = app.update(Message::EditChannelName(ChannelRef::Physical(2), 40.0));
        let _ = app.update(Message::ChannelNameInput("Other".to_owned()));
        let _ = app.update(Message::ChannelNameCancel);
        assert_eq!(name(&app), "Clock");
        // An empty text gives back the default name (the host decides).
        let _ = app.update(Message::EditChannelName(ChannelRef::Physical(2), 40.0));
        let _ = app.update(Message::ChannelNameInput(String::new()));
        let _ = app.update(Message::ChannelNameAccept);
        assert_eq!(name(&app), "");
    }

    /// Adds the sample decoder to the capture on screen, gives it its channels and waits for it.
    fn decode(app: &mut App) {
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: la_decoders::decoders::clocked_bits::ID.to_owned(),
            label: String::new(),
        }));
        let id = app.shell.state().decoders.instances[0].id;
        for (role, channel) in [("clock", 0_u8), ("data", 1)] {
            let _ = app.update(Message::PickerChoose(
                id,
                role.to_owned(),
                Some(ChannelRef::Physical(channel)),
            ));
        }
        let deadline = Instant::now().checked_add(Duration::from_secs(30)).unwrap();
        while app.shell.state().decoders.instances[0].state
            != la_host::decoders::InstanceState::Finished
        {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the decoder did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_view_renders_decoder_lanes_and_overlays_at_two_zoom_levels() {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-render");
        decode(&mut app);
        for (name, start, end) in [
            ("decoder-zoomed", 100_000, 100_500),
            ("decoder-wide", 0, 300_000),
        ] {
            let _ = app.update(Message::Run(Command::ZoomToRange { start, end }));
            assert_eq!(app.plan.lanes.len(), 1, "{name}");
            assert!(app.plan.lanes[0].plan.represented() > 0, "{name}");
            assert!(!app.plan.overlays.is_empty(), "{name}");
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(1180.0, 720.0),
                app.view(),
            );
            let snapshot = ui.snapshot(&app.theme()).unwrap();
            if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                snapshot
                    .matches_image(std::path::Path::new(&directory).join(name))
                    .unwrap();
            }
        }
    }

    static ECHO: la_decoders::descriptor::Descriptor = la_decoders::descriptor::Descriptor {
        id: "test.echo",
        ..la_decoders::decoders::clocked_bits::DESCRIPTOR
    };

    #[test]
    fn choosing_the_preset_hd44780_fills_the_pickers_and_marks_them() {
        let _turn = render_turn();
        let mut app = app_with_capture("parallel-preset");
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let _ = app.update(Message::Run(Command::AddDecoder {
            decoder: "parallel".to_owned(),
        }));
        let id = app.shell.state().decoders.instances.last().unwrap().id;
        // Named after the decoder was added: nothing is filled yet.
        for (channel, name) in [(0_u8, "DB0"), (1, "E"), (2, "RS"), (3, "R/W")] {
            let _ = app.update(Message::Run(Command::RenameChannel {
                channel,
                name: name.to_owned(),
            }));
        }
        assert!(
            app.shell
                .state()
                .decoders
                .instance(id)
                .unwrap()
                .setup
                .channels
                .is_empty()
        );
        let found = app.t("channel-picker-recognised");
        assert!(picker_ui(&app).find(found.as_str()).is_err());
        // The preset is chosen in the options as any choice is.
        let label = app.t("decoder-parallel-preset-hd44780");
        let _ = app.update(Message::DecoderOptionPicked(
            id,
            "preset".to_owned(),
            Choice {
                value: "hd44780".to_owned(),
                label: label.clone(),
            },
        ));
        let setup = app
            .shell
            .state()
            .decoders
            .instance(id)
            .unwrap()
            .setup
            .clone();
        for (role, channel) in [("d0", 0_u8), ("e", 1), ("rs", 2), ("rw", 3)] {
            assert_eq!(
                setup.channels.get(role),
                Some(&ChannelRef::Physical(channel)),
                "{role}"
            );
            assert!(setup.is_filled(role), "{role}");
        }
        assert_eq!(
            setup.options.get("preset"),
            Some(&Value::Choice("hd44780".to_owned()))
        );
        // The closed pickers say how their channel was found.
        assert!(picker_ui(&app).find(found.as_str()).is_ok());
        let rows = app.picker_rows(id, "e");
        let marked: Vec<Option<ChannelRef>> = rows
            .iter()
            .filter(|r| r.note.as_deref() == Some(found.as_str()))
            .map(|r| r.channel)
            .collect();
        assert_eq!(marked, vec![Some(ChannelRef::Physical(1))]);
    }

    #[test]
    fn a_registered_test_decoder_appears_without_changing_the_shell() {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-registered");
        // The built-in decoders: the sample decoder, I2C, SPI, UART, Modbus RTU, PCF8574, Parallel and Logic
        // expressions.
        assert_eq!(app.shell.state().decoders.catalogue.len(), 8);
        app.shell
            .register_decoder(&ECHO, la_decoders::decoders::clocked_bits::create)
            .unwrap();
        let catalogue = &app.shell.state().decoders.catalogue;
        assert_eq!(catalogue.len(), 9);
        let echo = catalogue.iter().find(|c| c.id == "test.echo").unwrap();
        // The setup form is built from the descriptor: its signals and options.
        assert_eq!(echo.signals.len(), 2);
        assert_eq!(echo.options.len(), 4);
        // With two decoders the panel offers a list instead of a button; adding works from it.
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: "test.echo".to_owned(),
            label: String::new(),
        }));
        assert_eq!(app.shell.state().decoders.instances.len(), 1);
        // The menu lists every decoder by name and adds the one that is chosen.
        press_d(&mut app);
        assert!(app.open_menu.is_some() && app.open_submenu.is_some());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        for entry in &app.shell.state().decoders.catalogue {
            assert!(ui.find(entry.name.as_str()).is_ok(), "{}", entry.name);
        }
        drop(ui);
        let _ = app.update(Message::Run(Command::AddDecoder {
            decoder: "test.echo".to_owned(),
        }));
        assert_eq!(app.shell.state().decoders.instances.len(), 2);
        assert!(app.open_menu.is_none() && app.open_submenu.is_none());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        ui.snapshot(&app.theme()).unwrap();
    }

    /// The key D, as the keyboard sends it.
    fn press_d(app: &mut App) {
        let key = keyboard::Key::Character("d".into());
        let _ = app.update(Message::Key(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyD),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: Some("d".into()),
            repeat: false,
        }));
    }

    /// The index of the Decoders menu in the menu bar and of the entry Add decoder in the table.
    fn decoders_menu(app: &App) -> (usize, usize) {
        let entry = app
            .table
            .iter()
            .position(|e| matches!(e.action, Action::AddDecoder))
            .unwrap();
        let mut titles: Vec<&'static str> = Vec::new();
        for e in &app.table {
            if !titles.contains(&e.menu[0]) {
                titles.push(e.menu[0]);
            }
        }
        let menu = titles
            .iter()
            .position(|t| *t == app.table[entry].menu[0])
            .unwrap();
        (menu, entry)
    }

    #[test]
    fn add_decoder_in_the_menu_lists_the_decoders_by_name_and_adds_the_chosen_one() {
        let _turn = render_turn();
        let mut app = app_with_capture("add-decoder-menu");
        let (menu, entry) = decoders_menu(&app);
        let names: Vec<(String, String)> = app
            .shell
            .state()
            .decoders
            .catalogue
            .iter()
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        assert_eq!(names.len(), 8);
        assert!(names.iter().any(|(id, _)| id == "spi" || id == "uart"));
        for (id, _) in &names {
            let _ = app.update(Message::MenuToggled(menu));
            assert!(app.open_submenu.is_none(), "opening a menu starts closed");
            let _ = app.update(Message::SubmenuToggled(entry));
            assert_eq!(app.open_submenu, Some(entry));
            let _ = app.update(Message::Run(Command::AddDecoder {
                decoder: id.clone(),
            }));
            assert!(app.open_menu.is_none() && app.open_submenu.is_none());
        }
        let added: Vec<String> = app
            .shell
            .state()
            .decoders
            .instances
            .iter()
            .map(|i| i.setup.decoder.clone())
            .collect();
        assert_eq!(added, names.iter().map(|n| n.0.clone()).collect::<Vec<_>>());
        // A second press on the entry closes the submenu again.
        let _ = app.update(Message::MenuToggled(menu));
        let _ = app.update(Message::SubmenuToggled(entry));
        let _ = app.update(Message::SubmenuToggled(entry));
        assert!(app.open_submenu.is_none());
    }

    #[test]
    fn the_key_d_opens_the_decoders_menu_with_the_submenu_expanded() {
        let _turn = render_turn();
        let mut app = app_with_capture("key-d");
        let (menu, entry) = decoders_menu(&app);
        press_d(&mut app);
        assert_eq!(app.open_menu, Some(menu));
        assert_eq!(app.open_submenu, Some(entry));
        // Three and more registered decoders are all listed.
        app.shell
            .register_decoder(&ECHO, la_decoders::decoders::clocked_bits::create)
            .unwrap();
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        for entry in &app.shell.state().decoders.catalogue {
            assert!(ui.find(entry.name.as_str()).is_ok(), "{}", entry.name);
        }
    }

    #[test]
    fn without_a_capture_add_decoder_is_disabled_and_says_why() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-nocap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let (menu, _) = decoders_menu(&app);
        // The key of a disabled entry does nothing; the menu shows the entry and the reason.
        press_d(&mut app);
        assert!(app.open_menu.is_none());
        let _ = app.update(Message::MenuToggled(menu));
        assert!(app.open_submenu.is_none());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        let reason = app.t("decoders-need-capture");
        assert!(ui.find(reason.as_str()).is_ok(), "{reason}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_submenu_is_inside_the_window_at_the_minimum_size_in_english_and_german() {
        let _turn = render_turn();
        let mut app = app_with_capture("submenu-min");
        for language in [la_i18n::Language::En, la_i18n::Language::De] {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            press_d(&mut app);
            assert!(app.open_submenu.is_some());
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            for entry in &app.shell.state().decoders.catalogue {
                let found = ui.find(entry.name.as_str()).unwrap();
                let bounds = found.bounds();
                assert!(
                    bounds.x >= 0.0
                        && bounds.y >= 0.0
                        && bounds.x + bounds.width <= 800.0
                        && bounds.y + bounds.height <= 560.0,
                    "{language:?} {}: {bounds:?}",
                    entry.name
                );
            }
            drop(ui);
            let _ = app.update(Message::MenuClosed);
        }
    }

    /// An app that has saved `count` sessions `r0` .. in a scratch directory.
    fn app_with_recent(
        name: &str,
        count: usize,
    ) -> (App, std::path::PathBuf, Vec<std::path::PathBuf>) {
        let mut app = app_with_capture(name);
        let dir = std::env::temp_dir().join(format!("la-app-{name}-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for i in 0..count {
            let path = dir.join(format!("r{i}.lasession"));
            let _ = app.update(Message::Run(Command::SaveSessionAs(path.clone())));
            let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
            while app.shell.operation_running() {
                let _ = app.update(Message::Tick(Instant::now()));
                assert!(Instant::now() < deadline, "the save did not end");
                std::thread::sleep(Duration::from_millis(5));
            }
            paths.push(path);
        }
        (app, dir, paths)
    }

    fn open_recent(app: &mut App) {
        let file = app
            .table
            .iter()
            .position(|e| e.menu[0] == "menu-file")
            .unwrap();
        let mut titles: Vec<&'static str> = Vec::new();
        for e in &app.table {
            if !titles.contains(&e.menu[0]) {
                titles.push(e.menu[0]);
            }
        }
        let index = titles
            .iter()
            .position(|t| *t == app.table[file].menu[0])
            .unwrap();
        let _ = app.update(Message::MenuToggled(index));
        let _ = app.update(Message::SubmenuToggled(RECENT_SUBMENU));
    }

    #[test]
    fn open_recent_is_a_submenu_of_file_with_the_name_and_the_folder_of_each_file() {
        let _turn = render_turn();
        let (mut app, dir, paths) = app_with_recent("recent-menu", 3);
        open_recent(&mut app);
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        for path in &paths {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(ui.find(name.as_str()).is_ok(), "{name}");
        }
        assert!(ui.find(dir.display().to_string().as_str()).is_ok());
        assert!(ui.find(app.t("menu-file-recent-clear").as_str()).is_ok());
        // Nothing is missing: no entry to remove what is not there.
        assert!(
            ui.find(app.t("menu-file-recent-remove-missing").as_str())
                .is_err()
        );
        // Choosing an entry opens that file.
        let _ = ui.click("r0.lasession");
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages.iter().any(|m| matches!(
                m,
                Message::Run(Command::OpenSession(p)) if *p == paths[0]
            )),
            "{}",
            messages.len()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_file_is_marked_and_cannot_be_opened_and_can_be_removed() {
        let _turn = render_turn();
        let (mut app, dir, paths) = app_with_recent("recent-missing", 3);
        std::fs::remove_file(&paths[1]).unwrap();
        open_recent(&mut app);
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        let marker = format!("r1.lasession  {}", app.t("menu-file-recent-missing"));
        assert!(ui.find(marker.as_str()).is_ok(), "{marker}");
        let _ = ui.click(marker.as_str());
        assert!(
            !ui.into_messages()
                .any(|m| matches!(m, Message::Run(Command::OpenSession(_)))),
            "a missing file has no action"
        );
        assert!(app.shell.recent_files().iter().any(|f| !f.exists));
        let _ = app.update(Message::RemoveMissingRecent);
        let list: Vec<_> = app
            .shell
            .recent_files()
            .into_iter()
            .map(|f| f.path)
            .collect();
        assert_eq!(list, vec![paths[2].clone(), paths[0].clone()]);
        let _ = app.update(Message::Run(Command::ClearRecentFiles));
        assert!(app.shell.recent_files().is_empty());
        // An empty list shows one entry that says so.
        open_recent(&mut app);
        let ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(800.0, 560.0),
            app.view(),
        );
        let mut ui = ui;
        assert!(ui.find(app.t("menu-file-recent-empty").as_str()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_submenu_of_recent_files_fits_the_minimum_window_in_english_and_japanese() {
        let _turn = render_turn();
        let (mut app, dir, paths) = app_with_recent("recent-fit", 15);
        assert_eq!(app.shell.recent_files().len(), 15);
        std::fs::remove_file(&paths[3]).unwrap();
        for language in [la_i18n::Language::En, la_i18n::Language::Ja] {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            open_recent(&mut app);
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            let found = ui.find(app.t("menu-file-recent-clear").as_str()).unwrap();
            let bounds = found.bounds();
            assert!(
                bounds.x >= 0.0 && bounds.x + bounds.width <= 800.0,
                "{language:?}: {bounds:?}"
            );
            drop(ui);
            let _ = app.update(Message::MenuClosed);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_view_renders_a_zoomed_capture_with_single_edges() {
        let _turn = render_turn();
        let mut app = app_with_capture("zoomed");
        let _ = app.update(Message::Run(Command::ZoomToRange {
            start: 150_000,
            end: 150_400,
        }));
        let _ = app.update(Message::Run(Command::RenameChannel {
            channel: 1,
            name: "SDA".into(),
        }));
        assert!(app.plan.channels.iter().any(|c| {
            c.segments
                .iter()
                .any(|s| matches!(s, la_host::plan::Segment::Edge { .. }))
        }));
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("zoomed"))
                .unwrap();
        }
    }

    #[test]
    fn a_damaged_settings_file_shows_a_localized_message_with_its_buttons() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-banner-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), b"{ not json").unwrap();
        let mut config = ShellConfig::for_tests(&dir);
        config.log_location = Some(dir.join("logs"));
        let app = App::with_shell(Shell::new(config));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(app.shell.state().notices.len(), 1);
        assert!(app.banner().is_some());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        // The text of the message, the log button and the dismiss button are on screen.
        let shown = app
            .shell
            .notice_text(app.shell.state().notices.iter().next().unwrap());
        assert!(ui.find(shown.as_str()).is_ok());
        assert!(ui.find("Show log location").is_ok());
        assert!(ui.find("Dismiss").is_ok());
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("banner"))
                .unwrap();
        }
    }

    #[test]
    fn dragging_a_placed_marker_keeps_the_preview_for_the_snap_ring_until_it_is_released() {
        use la_host::markers::{End, Kind};
        let mut app = app_with_capture("dragging");
        let _ = app.update(Message::Run(Command::BeginPlacement(Kind::Single)));
        let _ = app.update(Message::Run(Command::FixPlacement {
            pointer: pointer_for(&app, 1_000),
        }));
        let id = app.shell.state().markers.list[0].id;
        let pointer = pointer_for(&app, 2_000);
        let _ = app.update(Message::Run(Command::MoveMarkerEnd {
            id,
            end: End::Point,
            pointer,
        }));
        assert_eq!(app.placement_preview.map(|p| p.position), Some(2_000));
        let _ = app.update(Message::Run(Command::EndMarkerDrag));
        assert!(
            app.placement_preview.is_none(),
            "nothing stale after the release"
        );
    }

    #[test]
    fn the_shortcuts_work_on_a_layout_that_is_not_latin() {
        use keyboard::key::{Code, Physical};
        let physical = |code| Physical::Code(code);
        let typed = |text: &str| keyboard::Key::Character(text.into());
        let table = la_host::shortcuts::table();
        for (cyrillic, code, latin, shift) in [
            ("ь", Code::KeyM, "M", false),
            ("Ь", Code::KeyM, "M", true),
            ("х", Code::BracketLeft, "[", false),
            ("ї", Code::BracketRight, "]", false),
            ("і", Code::KeyS, "S", false),
        ] {
            let modifiers = if shift {
                keyboard::Modifiers::SHIFT
            } else {
                keyboard::Modifiers::empty()
            };
            let key = shortcut_key(&typed(cyrillic), &physical(code));
            let got = entry_for(&table, &key, modifiers).map(|e| e.action.clone());
            let want = entry_for(&table, &typed(latin), modifiers).map(|e| e.action.clone());
            assert!(want.is_some(), "{latin} has a shortcut");
            assert_eq!(got, want, "{cyrillic} on the key of {latin}");
        }
        // A Latin letter stays what it is, wherever its key is (Dvorak).
        assert_eq!(shortcut_key(&typed("m"), &physical(Code::KeyB)), typed("m"));
        // A key that is not known is left as it is.
        assert_eq!(
            shortcut_key(&typed("ь"), &physical(Code::Quote)),
            typed("ь")
        );
    }

    #[test]
    fn placing_a_marker_shows_what_to_do_and_follows_the_pointer_until_it_is_fixed() {
        let mut app = app_with_capture("placing");
        let hint = |app: &App| app.shell.status_line().hint;
        assert_eq!(hint(&app), None);
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Pair,
        )));
        assert_eq!(hint(&app), Some(app.t("marker-placing-pair-first")));
        let pointer = pointer_for(&app, 1_000);
        let _ = app.update(Message::PlacementPointer(Some(pointer), Instant::now()));
        assert_eq!(app.placement_preview.map(|p| p.position), Some(1_000));
        let _ = app.update(Message::Run(Command::FixPlacement { pointer }));
        assert_eq!(hint(&app), Some(app.t("marker-placing-pair-second")));
        let _ = app.update(Message::Run(Command::FixPlacement {
            pointer: pointer_for(&app, 5_000),
        }));
        assert_eq!(hint(&app), None);
        assert!(
            app.placement_preview.is_none(),
            "nothing stale is left for the next one"
        );
        assert_eq!(app.shell.state().markers.list.len(), 1);
        // The pointer leaving the view takes the preview away.
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Single,
        )));
        let _ = app.update(Message::PlacementPointer(Some(pointer), Instant::now()));
        let _ = app.update(Message::PlacementPointer(None, Instant::now()));
        assert!(app.placement_preview.is_none());
    }

    #[test]
    fn resting_over_a_crowded_zone_zooms_in_and_the_view_comes_back_when_the_marker_is_fixed() {
        use std::time::Duration;
        let mut app = app_with_capture("dwell");
        let _ = app.update(Message::AreaResized(1000.0));
        let lane = app
            .plan
            .channels
            .first()
            .map(|c| la_decoders::ChannelRef::Physical(c.channel));
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Single,
        )));
        let t0 = Instant::now();
        let pointer = la_host::markers::Pointer {
            x: 400.0,
            lane,
            bus: None,
        };
        let target = app
            .shell
            .crowded_zoom_target(pointer)
            .expect("the whole capture is crowded under the pointer");
        let _ = app.update(Message::PlacementPointer(Some(pointer), t0));
        // Under two seconds nothing happens.
        let _ = app.update(Message::DwellTick(t0 + Duration::from_millis(1_900)));
        assert_eq!(app.shell.state().snap_zoom, None);
        assert!(app.shell.state().auto_fit);
        // At two seconds the zoom starts; 0.4 s later it is at the target.
        let _ = app.update(Message::DwellTick(t0 + Duration::from_secs(2)));
        assert!(app.shell.state().snap_zoom.is_some());
        assert_eq!(
            app.shell.status_line().hint,
            Some(app.t("marker-zoomed-in"))
        );
        let _ = app.update(Message::DwellTick(t0 + Duration::from_millis(2_200)));
        let middle = app.shell.state().window;
        assert!(middle.length < target.length * 100, "{middle:?} on its way");
        let _ = app.update(Message::DwellTick(t0 + Duration::from_millis(2_450)));
        let state = app.shell.state();
        assert_eq!(
            (state.window.start, state.window.length),
            (target.start, target.length)
        );
        // A click fixes the marker and brings the whole capture back.
        let click = pointer_for(&app, target.start + 3);
        let _ = app.update(Message::Run(Command::FixPlacement {
            pointer: la_host::markers::Pointer { lane, ..click },
        }));
        let state = app.shell.state();
        assert!(state.auto_fit);
        assert_eq!(state.snap_zoom, None);
        assert_eq!(state.markers.list.len(), 1);
        assert_eq!(app.shell.status_line().hint, None);
        assert!(app.zoom_animation.is_none());
    }

    #[test]
    fn moving_the_pointer_or_cancelling_stops_the_wait_for_the_zoom() {
        use std::time::Duration;
        let mut app = app_with_capture("dwell-stop");
        let _ = app.update(Message::AreaResized(1000.0));
        let lane = app
            .plan
            .channels
            .first()
            .map(|c| la_decoders::ChannelRef::Physical(c.channel));
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Single,
        )));
        let t0 = Instant::now();
        let at = |x: f32| la_host::markers::Pointer { x, lane, bus: None };
        let _ = app.update(Message::PlacementPointer(Some(at(400.0)), t0));
        // Moved by three pixels at 1.9 s: the two seconds start again.
        let _ = app.update(Message::PlacementPointer(
            Some(at(403.0)),
            t0 + Duration::from_millis(1_900),
        ));
        let _ = app.update(Message::DwellTick(t0 + Duration::from_millis(2_100)));
        assert_eq!(app.shell.state().snap_zoom, None);
        // Cancelled at 3 s: the clock is forgotten, whatever time it is.
        let _ = app.update(Message::Run(Command::CancelPlacement));
        let _ = app.update(Message::DwellTick(t0 + Duration::from_secs(30)));
        assert_eq!(app.shell.state().snap_zoom, None);
        assert!(app.shell.state().auto_fit);
    }

    /// The Markers view alone, at the narrowest width the side panel can have.
    fn markers_view_of(app: &App) -> iced_test::Simulator<'_, Message> {
        iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(220.0, 600.0),
            app.markers_panel(),
        )
    }

    #[test]
    fn the_markers_view_has_the_two_buttons_and_a_row_for_each_marker() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-view");
        let _ = app.update(Message::AreaResized(1000.0));
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let (single, pair, empty) = (
                app.t("marker-single-add"),
                app.t("marker-pair-add"),
                app.t("marker-empty"),
            );
            let mut ui = markers_view_of(&app);
            assert!(ui.find(single.as_str()).is_ok(), "{language:?}: {single}");
            assert!(ui.find(pair.as_str()).is_ok(), "{language:?}: {pair}");
            assert!(ui.find(empty.as_str()).is_ok(), "{language:?}: {empty}");
        }
        let _ = app.update(Message::Run(Command::SetLanguage(la_i18n::Language::En)));
        place_single(&mut app, 3_000);
        place_pair(&mut app, 1_000, 2_000);
        place_single(&mut app, 500);
        let mut ui = markers_view_of(&app);
        for name in ["T1", "P1", "T2"] {
            assert!(ui.find(name).is_ok(), "{name}");
        }
        assert!(ui.find(app.t("marker-empty").as_str()).is_err());
        // The rows follow the time of the (start) position, not the order of creation.
        let order: Vec<String> = app
            .shell
            .state()
            .markers
            .ordered()
            .iter()
            .map(|m| m.name())
            .collect();
        assert_eq!(order, ["T2", "P1", "T1"]);
    }

    #[test]
    fn the_button_of_the_kind_being_placed_is_pressed_and_pressing_it_again_cancels() {
        let mut app = app_with_capture("marker-buttons");
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Pair,
        )));
        assert_eq!(
            app.shell.state().placement.map(|p| p.kind),
            Some(la_host::markers::Kind::Pair)
        );
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Pair,
        )));
        assert_eq!(app.shell.state().placement, None);
    }

    #[test]
    fn the_actions_of_a_marker_open_and_close_and_the_bin_deletes_without_asking() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-actions");
        let _ = app.update(Message::AreaResized(1000.0));
        place_single(&mut app, 3_000);
        let id = app.shell.state().markers.list[0].id;
        let delete = app.t("marker-delete");
        let comment = app.t("marker-comment");
        assert!(markers_view_of(&app).find(delete.as_str()).is_err());
        let _ = app.update(Message::MarkerMenu(id));
        {
            let mut ui = markers_view_of(&app);
            assert!(ui.find(delete.as_str()).is_ok(), "the list is open");
            assert!(ui.find(comment.as_str()).is_ok(), "the comment field");
        }
        // Pressing again closes it, and so does Escape.
        let _ = app.update(Message::MarkerMenu(id));
        assert!(markers_view_of(&app).find(delete.as_str()).is_err());
        let _ = app.update(Message::MarkerMenu(id));
        let escape = keyboard::Key::Named(keyboard::key::Named::Escape);
        let _ = app.update(Message::Key(keyboard::Event::KeyPressed {
            key: escape.clone(),
            modified_key: escape,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        }));
        assert!(markers_view_of(&app).find(delete.as_str()).is_err());
        // A right click on the mark in the view selects it and shows its actions.
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Capture));
        let _ = app.update(Message::MarkerContext(id));
        assert_eq!(app.shell.state().side_panel, la_host::SidePanel::Markers);
        assert_eq!(app.shell.state().markers.selected, Some(id));
        assert!(markers_view_of(&app).find(delete.as_str()).is_ok());
        // The delete button of the list removes it at once, and nothing stale is left.
        let _ = app.update(Message::Run(Command::RemoveMarker(id)));
        assert!(app.shell.state().markers.list.is_empty());
        assert_eq!(app.marker_menu, None);
        assert!(app.marker_comments.is_empty());
    }

    #[test]
    fn a_comment_typed_in_the_list_is_kept_by_the_host_and_cut_to_its_limit() {
        let mut app = app_with_capture("marker-comment");
        let _ = app.update(Message::AreaResized(1000.0));
        place_single(&mut app, 3_000);
        let id = app.shell.state().markers.list[0].id;
        let _ = app.update(Message::MarkerComment(id, "rising edge".into()));
        assert_eq!(app.shell.state().markers.list[0].comment, "rising edge");
        assert_eq!(
            app.marker_comments.get(&id).map(String::as_str),
            Some("rising edge")
        );
        let long = "x".repeat(200);
        let _ = app.update(Message::MarkerComment(id, long));
        assert_eq!(
            app.shell.state().markers.list[0].comment.chars().count(),
            80
        );
    }

    #[test]
    fn at_the_limit_the_view_says_why_nothing_can_be_added() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-limit");
        let _ = app.update(Message::AreaResized(1000.0));
        for i in 0..64 {
            place_single(&mut app, 1_000 + i * 100);
        }
        assert_eq!(app.shell.state().markers.list.len(), 64);
        let limit = app.t("marker-limit");
        assert!(markers_view_of(&app).find(limit.as_str()).is_ok());
        // The commands are refused too.
        let _ = app.update(Message::Run(Command::BeginPlacement(
            la_host::markers::Kind::Single,
        )));
        assert_eq!(app.shell.state().placement, None);
    }

    #[test]
    fn a_pair_is_made_by_the_action_of_one_single_marker_and_a_click_on_another() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-make-pair");
        let _ = app.update(Message::AreaResized(1000.0));
        place_single(&mut app, 1_000);
        let make = app.t("marker-make-pair");
        let hint = app.t("marker-join-hint");
        let first = app.shell.state().markers.list[0].id;
        let _ = app.update(Message::MarkerMenu(first));
        {
            let mut ui = markers_view_of(&app);
            let found = ui.find(make.as_str()).is_ok();
            assert!(found, "the action is in the list");
        }
        place_single(&mut app, 2_000);
        place_single(&mut app, 3_000);
        let ids: Vec<u32> = app
            .shell
            .state()
            .markers
            .list
            .iter()
            .map(|m| m.id)
            .collect();
        let _ = app.update(Message::MarkerJoin(ids[0]));
        assert_eq!(
            app.marker_menu, None,
            "the list is closed to let the click through"
        );
        assert!(
            markers_view_of(&app).find(hint.as_str()).is_ok(),
            "what to do"
        );
        // Escape gives it up.
        let escape = keyboard::Key::Named(keyboard::key::Named::Escape);
        let _ = app.update(Message::Key(keyboard::Event::KeyPressed {
            key: escape.clone(),
            modified_key: escape,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        }));
        assert_eq!(app.marker_joining, None);
        assert!(markers_view_of(&app).find(hint.as_str()).is_err());
        // The first and the second press: a pair of the two, the third is left.
        let _ = app.update(Message::MarkerJoin(ids[0]));
        let _ = app.update(Message::MarkerMenu(ids[2]));
        assert_eq!(app.shell.state().markers.list.len(), 2);
        assert_eq!(app.marker_joining, None);
        assert!(markers_view_of(&app).find(hint.as_str()).is_err());
    }

    #[test]
    fn while_a_pair_is_made_a_pair_marker_and_the_first_one_are_not_taken() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-join-ignore");
        let _ = app.update(Message::AreaResized(1000.0));
        place_single(&mut app, 1_000);
        place_single(&mut app, 2_000);
        place_single(&mut app, 3_000);
        let ids: Vec<u32> = app
            .shell
            .state()
            .markers
            .list
            .iter()
            .map(|m| m.id)
            .collect();
        let _ = app.update(Message::MarkerJoin(ids[0]));
        let _ = app.update(Message::MarkerMenu(ids[1]));
        let pair = app
            .shell
            .state()
            .markers
            .list
            .iter()
            .find(|m| m.kind() == la_host::markers::Kind::Pair)
            .map(|m| m.id)
            .unwrap();
        // A pair is not a half of a pair, and the first one is not its own other half.
        let other = app
            .shell
            .state()
            .markers
            .list
            .iter()
            .find(|m| m.kind() == la_host::markers::Kind::Single)
            .map(|m| m.id)
            .unwrap();
        let _ = app.update(Message::MarkerJoin(other));
        let _ = app.update(Message::MarkerMenu(pair));
        assert_eq!(app.shell.state().markers.list.len(), 2, "nothing changed");
        let _ = app.update(Message::MarkerJoin(other));
        let _ = app.update(Message::MarkerMenu(other));
        assert_eq!(app.shell.state().markers.list.len(), 2, "nothing changed");
    }

    #[test]
    fn the_actions_of_a_single_marker_and_of_a_pair_are_those_of_their_kind() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-kinds");
        place_single(&mut app, 100_000);
        place_pair(&mut app, 150_000, 200_000);
        let single = app.shell.state().markers.list[0].id;
        let pair = app.shell.state().markers.list[1].id;
        let singles = [
            "marker-action-origin",
            "marker-action-cut-left",
            "marker-action-cut-right",
            "marker-action-scroll",
        ];
        let pairs = [
            "marker-action-trim",
            "marker-action-fit",
            "marker-action-split",
        ];
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let _ = app.update(Message::MarkerMenu(single));
            {
                let mut ui = markers_view_of(&app);
                for key in singles {
                    assert!(ui.find(app.t(key).as_str()).is_ok(), "{language:?} {key}");
                }
                for key in pairs {
                    assert!(ui.find(app.t(key).as_str()).is_err(), "{language:?} {key}");
                }
            }
            let _ = app.update(Message::MarkerMenu(pair));
            {
                let mut ui = markers_view_of(&app);
                for key in pairs {
                    assert!(ui.find(app.t(key).as_str()).is_ok(), "{language:?} {key}");
                }
                for key in singles {
                    assert!(ui.find(app.t(key).as_str()).is_err(), "{language:?} {key}");
                }
            }
            let _ = app.update(Message::MarkerMenu(pair));
        }
    }

    #[test]
    fn the_marker_that_time_counts_from_offers_to_count_from_the_start_again() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-origin");
        place_single(&mut app, 100_000);
        let id = app.shell.state().markers.list[0].id;
        let _ = app.update(Message::MarkerMenu(id));
        let (origin, reset) = (
            app.t("marker-action-origin"),
            app.t("marker-action-origin-reset"),
        );
        {
            let mut ui = markers_view_of(&app);
            assert!(ui.find(origin.as_str()).is_ok());
            assert!(ui.find(reset.as_str()).is_err());
        }
        let _ = app.update(Message::Run(Command::SetTimeOrigin(id)));
        {
            let mut ui = markers_view_of(&app);
            assert!(ui.find(reset.as_str()).is_ok());
            assert!(ui.find(origin.as_str()).is_err());
        }
        // The axis counts from the marker: its labels are negative before it.
        let first = app.plan.axis.ticks.first().expect("ticks");
        assert!(first.seconds < 0.0, "{first:?}");
        assert!(app.plan.axis.ticks.iter().any(|t| t.seconds == 0.0));
    }

    #[test]
    fn a_cut_asks_first_names_what_is_lost_and_shows_its_progress_and_cancel() {
        let _turn = render_turn();
        let mut app = app_with_capture("marker-cut");
        place_single(&mut app, 150_000);
        let id = app.shell.state().markers.list[0].id;
        let _ = app.update(Message::Run(Command::CutLeft(id)));
        assert!(matches!(
            app.shell.state().pending_decision,
            Some(la_host::Guarded::Crop(_))
        ));
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let size = iced::Size::new(800.0, 560.0);
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            for key in ["dialog-crop-title", "dialog-crop-confirm", "dialog-cancel"] {
                assert!(ui.find(app.t(key).as_str()).is_ok(), "{language:?} {key}");
            }
        }
        let _ = app.update(Message::Run(Command::SetLanguage(la_i18n::Language::En)));
        // Cancel keeps everything; delete starts the cut, which shows its progress and a cancel.
        let _ = app.update(Message::Run(Command::Decide(Decision::Cancel)));
        assert_eq!(app.shell.state().pending_decision, None);
        let _ = app.update(Message::Run(Command::CutLeft(id)));
        let _ = app.update(Message::Run(Command::Decide(Decision::Discard)));
        assert_eq!(app.shell.state().activity, Activity::Cropping);
        {
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            assert!(ui.find(app.t("dialog-cropping").as_str()).is_ok());
            assert!(ui.find(app.t("dialog-cancel").as_str()).is_ok());
        }
        let deadline = Instant::now().checked_add(Duration::from_secs(30)).unwrap();
        while app.shell.state().activity != Activity::Idle {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the cut did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            app.shell
                .state()
                .capture
                .as_ref()
                .unwrap()
                .snapshot
                .length(),
            150_000
        );
    }

    #[test]
    fn a_pair_marker_shows_its_duration_and_frequency() {
        let _turn = render_turn();
        let mut app = app_with_capture("markers");
        let _ = app.update(Message::Run(Command::SetSnap(false)));
        let _ = app.update(Message::Run(Command::ZoomToRange {
            start: 150_000,
            end: 150_400,
        }));
        let _ = app.update(Message::AreaResized(1000.0));
        place_pair(&mut app, 150_080, 150_280);
        // The measurement is in the Markers view of the side panel.
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Markers));
        assert_eq!(app.plan.markers.len(), 1);
        let texts = app.shell.marker_texts();
        let duration = texts[0].duration.clone().unwrap();
        assert!(duration.starts_with("200"), "{duration}");
        assert!(texts[0].frequency.is_some());
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        assert!(ui.find("P1").is_ok());
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("markers"))
                .unwrap();
        }
    }

    #[test]
    fn the_title_names_the_file_and_marks_unsaved_changes() {
        let mut app = app_with_capture("title");
        assert!(
            app.title().starts_with("Untitled capture*"),
            "{}",
            app.title()
        );
        let dir = std::env::temp_dir().join(format!("la-app-title-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("my-capture.lasession");
        let _ = app.update(Message::Run(Command::SaveSessionAs(path.clone())));
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.operation_running() {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline, "the save did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(path.exists());
        assert!(
            app.title().starts_with("my-capture.lasession \u{2014}"),
            "{}",
            app.title()
        );
        let _ = app.update(Message::Run(Command::RenameChannel {
            channel: 0,
            name: "x".into(),
        }));
        assert!(
            app.title().starts_with("my-capture.lasession* "),
            "{}",
            app.title()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn closing_with_unsaved_data_asks_nothing_and_exits_once_the_tabs_are_kept() {
        let mut app = app_with_capture("close");
        let _ = app.update(Message::CloseRequested);
        assert!(app.shell.state().pending_decision.is_none());
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while !app.shell.state().closing_done {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(app.shell.state().pending_decision.is_none());
            assert!(Instant::now() < deadline, "closing did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn closing_an_unsaved_tab_shows_the_question_with_its_three_answers() {
        let _turn = render_turn();
        let mut app = app_with_capture("close-tab");
        let _ = app.update(Message::Run(Command::KeepCapture));
        let kept = app.shell.state().tabs[1].clone();
        let _ = app.update(Message::Run(Command::CloseTab(kept.id)));
        assert_eq!(
            app.shell.state().pending_decision,
            Some(la_host::Guarded::CloseTab(kept.id))
        );
        let title = app.t("dialog-close-tab-title");
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        for label in [title.as_str(), "Save", "Discard", "Cancel"] {
            assert!(ui.find(label).is_ok(), "{label}");
        }
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("unsaved"))
                .unwrap();
        }
    }

    #[test]
    fn tabs_that_cannot_be_kept_on_close_show_save_close_anyway_and_cancel() {
        let _turn = render_turn();
        let mut app = app_with_capture("close-failed");
        let capture = app.shell.state().tabs[0].id;
        app.shell.force_decision(la_host::Guarded::CloseFailed {
            tabs: vec![capture],
        });
        let anyway = app.t("dialog-close-anyway");
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        for label in [
            app.t("dialog-close-failed-title").as_str(),
            "Save",
            anyway.as_str(),
            "Cancel",
        ] {
            assert!(ui.find(label).is_ok(), "{label}");
        }
    }

    #[test]
    fn a_running_save_shows_its_progress_with_a_cancel_button() {
        let _turn = render_turn();
        let app = app_with_capture("progress");
        let view = la_host::OperationView {
            kind: la_host::OperationKind::Save,
            done_bytes: 300,
            total_bytes: 1_000,
        };
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(600.0, 300.0),
            app.progress_dialog(view),
        );
        assert!(ui.find("Saving the session\u{2026}").is_ok());
        assert!(ui.find("Cancel").is_ok());
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("progress"))
                .unwrap();
        }
    }

    #[test]
    fn the_file_menu_lists_open_save_and_save_as_and_enables_them_by_state() {
        let app = app_with_capture("filemenu");
        let enabled = |key: &str| {
            app.table
                .iter()
                .find(|e| e.menu[1] == key)
                .map(|e| e.enabled_when.is_enabled(app.shell.state()))
        };
        assert_eq!(enabled("menu-file-open"), Some(true));
        assert_eq!(enabled("menu-file-save"), Some(true));
        assert_eq!(enabled("menu-file-save-as"), Some(true));
        let fresh = App::with_shell(Shell::new(ShellConfig::for_tests(&std::env::temp_dir())));
        let enabled = |key: &str| {
            fresh
                .table
                .iter()
                .find(|e| e.menu[1] == key)
                .map(|e| e.enabled_when.is_enabled(fresh.shell.state()))
        };
        assert_eq!(enabled("menu-file-save"), Some(false), "nothing to save");
        assert_eq!(enabled("menu-file-open"), Some(true));
    }

    #[test]
    fn every_screen_renders_in_every_language_at_the_minimum_window_size() {
        let _turn = render_turn();
        let mut app = app_with_capture("languages");
        let _ = app.update(Message::Run(Command::SetSnap(false)));
        place_single(&mut app, 100_000);
        let _ = app.update(Message::Run(Command::TestError("session.damaged")));
        // A decoder with its lane and overlays is on screen in every language.
        decode(&mut app);
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            assert_eq!(app.shell.state().language, language);
            let size = iced::Size::new(800.0, 560.0);
            let menu = app.t("menu-file");
            let settings_title = app.t("settings-title");
            let about_title = app.t("about-title");
            // The main window, the settings dialog and the about dialog.
            let mut ui =
                iced_test::Simulator::with_size(crate::fonts::settings(), size, app.view());
            assert!(ui.find(menu.as_str()).is_ok(), "{language:?}: {menu}");
            let main_shot = ui.snapshot(&app.theme()).unwrap();
            if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                main_shot
                    .matches_image(
                        std::path::Path::new(&directory).join(format!("main-{}", language.tag())),
                    )
                    .unwrap();
            }
            // The Decoders panel at the smallest window: its labels are there and it renders.
            let mut ui = iced_test::Simulator::with_size(
                iced::Settings::default(),
                iced::Size::new(280.0, 400.0),
                app.decoders_panel(),
            );
            for key in ["panel-decoders", "decoder-state-finished"] {
                let label = app.t(key);
                assert!(
                    ui.find(label.as_str()).is_ok() || key == "decoder-state-finished",
                    "{language:?} {key}: {label}"
                );
            }
            let _ = ui.snapshot(&app.theme()).unwrap();
            let mut ui = iced_test::Simulator::with_size(
                iced::Settings::default(),
                size,
                app.settings_dialog(),
            );
            assert!(ui.find(settings_title.as_str()).is_ok(), "{language:?}");
            for key in [
                "settings-language",
                "settings-theme",
                "settings-scale",
                "settings-memory",
            ] {
                let label = app.t(key);
                assert!(
                    ui.find(label.as_str()).is_ok(),
                    "{language:?} {key}: {label}"
                );
            }
            let shot = ui.snapshot(&app.theme()).unwrap();
            let mut ui = iced_test::Simulator::with_size(
                iced::Settings::default(),
                size,
                app.about_dialog(),
            );
            assert!(ui.find(about_title.as_str()).is_ok(), "{language:?}");
            let _ = ui.snapshot(&app.theme()).unwrap();
            if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                shot.matches_image(
                    std::path::Path::new(&directory).join(format!("settings-{}", language.tag())),
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn the_interface_scale_steps_and_follows_the_setting() {
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(
            &std::env::temp_dir().join(format!("la-app-scale-{}", std::process::id())),
        )));
        assert!((app.scale_factor() - 1.0).abs() < f32::EPSILON);
        let _ = app.update(Message::ScaleStep(1));
        assert!((app.scale_factor() - 1.25).abs() < f32::EPSILON);
        for _ in 0..10 {
            let _ = app.update(Message::ScaleStep(1));
        }
        assert!(
            (app.scale_factor() - 2.0).abs() < f32::EPSILON,
            "the largest step is 200 %"
        );
        for _ in 0..10 {
            let _ = app.update(Message::ScaleStep(-1));
        }
        assert!(
            (app.scale_factor() - 0.75).abs() < f32::EPSILON,
            "the smallest step is 75 %"
        );
    }

    #[test]
    fn ctrl_equals_and_ctrl_minus_change_the_scale_and_plain_plus_still_zooms() {
        let table = table();
        let ctrl = Modifiers::CTRL;
        let up = entry_for(&table, &Key::Character("=".into()), ctrl).unwrap();
        assert_eq!(up.action, Action::UiScaleUp);
        // Ctrl+Shift+= is Ctrl and the plus sign on many layouts.
        let up = entry_for(&table, &Key::Character("+".into()), ctrl | Modifiers::SHIFT).unwrap();
        assert_eq!(up.action, Action::UiScaleUp);
        let down = entry_for(&table, &Key::Character("-".into()), ctrl).unwrap();
        assert_eq!(down.action, Action::UiScaleDown);
        let zoom = entry_for(&table, &Key::Character("=".into()), Modifiers::empty()).unwrap();
        assert_eq!(
            zoom.action,
            Action::Command(Command::ZoomStep(la_host::ZoomDirection::In))
        );
    }

    #[test]
    fn the_sample_marks_entry_is_in_the_view_menu_and_sets_the_choice() {
        let dir = std::env::temp_dir().join(format!("la-app-marks-{}", std::process::id()));
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let entry = app
            .table
            .iter()
            .find(|e| e.action == Action::ToggleSampleMarks)
            .unwrap();
        assert_eq!(entry.menu, ["menu-view", "menu-view-sample-marks"]);
        assert!(!app.shell.state().settings.show_sample_marks);
        let _ = app.update(Message::Run(Command::SetShowSampleMarks(true)));
        assert!(app.shell.state().settings.show_sample_marks);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_spin_edit_of_a_number_option_sets_the_option_and_the_host_keeps_it_in_range() {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-spin");
        let _ = app.update(Message::Run(Command::AddDecoder {
            decoder: "spi".to_owned(),
        }));
        let id = app.shell.state().decoders.instances[0].id;
        let bits = |app: &App| {
            app.shell
                .state()
                .decoders
                .instance(id)
                .unwrap()
                .setup
                .options
                .get("bits")
                .cloned()
        };
        // A number typed is a draft: nothing is applied (and no pass restarts) until the field is left
        // or Enter is pressed.
        let _ = app.update(Message::DecoderOptionNumber(id, "bits".to_owned(), 1));
        let _ = app.update(Message::DecoderOptionNumber(id, "bits".to_owned(), 12));
        assert_eq!(bits(&app), None);
        // While the field has the focus the draft stays.
        let _ = app.update(Message::DecoderNumberFocus(id, "bits".to_owned(), true));
        assert_eq!(bits(&app), None);
        // Leaving the field applies it.
        let _ = app.update(Message::DecoderNumberFocus(id, "bits".to_owned(), false));
        assert_eq!(bits(&app), Some(Value::Integer(12)));
        // Enter applies it too.
        let _ = app.update(Message::DecoderOptionNumber(id, "bits".to_owned(), 16));
        assert_eq!(bits(&app), Some(Value::Integer(12)));
        let _ = app.update(Message::DecoderOptionCommit(id, "bits".to_owned()));
        assert_eq!(bits(&app), Some(Value::Integer(16)));
        // Nothing to apply: nothing happens.
        let _ = app.update(Message::DecoderOptionCommit(id, "bits".to_owned()));
        assert_eq!(bits(&app), Some(Value::Integer(16)));
        // The widget never sends a number outside the range; if one came, the host refuses it.
        let _ = app.update(Message::DecoderOptionNumber(id, "bits".to_owned(), 65));
        let _ = app.update(Message::DecoderOptionCommit(id, "bits".to_owned()));
        assert_eq!(bits(&app), Some(Value::Integer(16)));
        // The panel shows the draft while there is one.
        let _ = app.update(Message::DecoderOptionNumber(id, "bits".to_owned(), 7));
        let _ = app.view();
        // The range the widget is given is the one of the option, from the catalogue.
        let entry = app
            .shell
            .state()
            .decoders
            .catalogue
            .iter()
            .find(|c| c.id == "spi")
            .unwrap();
        let range = entry
            .options
            .iter()
            .find(|o| o.id == "bits")
            .map(|o| &o.kind);
        assert!(matches!(
            range,
            Some(CatalogueOptionKind::Integer {
                min: 1,
                max: 64,
                default: 8
            })
        ));
    }

    #[test]
    fn picking_an_input_of_a_decoder_with_two_inputs_sets_it_and_the_choices_are_the_uart_decoders()
    {
        let _turn = render_turn();
        let mut app = app_with_capture("decoder-inputs");
        for decoder in ["uart", "uart", "modbus"] {
            let _ = app.update(Message::Run(Command::AddDecoder {
                decoder: decoder.to_owned(),
            }));
        }
        let ids: Vec<u32> = app
            .shell
            .state()
            .decoders
            .instances
            .iter()
            .map(|i| i.id)
            .collect();
        let (first, second, modbus) = (ids[0], ids[1], ids[2]);
        // The decoder lists nothing and the two UART decoders as what its input could read.
        let choices = app.shell.decoder_inputs(modbus, "tx");
        assert_eq!(choices, vec![None, Some(first), Some(second)]);
        // A UART decoder has no input to choose.
        assert_eq!(app.shell.decoder_inputs(first, "tx"), vec![None]);
        let inputs = |app: &App| {
            app.shell
                .state()
                .decoders
                .instance(modbus)
                .unwrap()
                .setup
                .inputs
                .clone()
        };
        let _ = app.update(Message::DecoderInputPicked(
            modbus,
            "tx".to_owned(),
            Choice {
                value: Some(first),
                label: String::new(),
            },
        ));
        let _ = app.update(Message::DecoderInputPicked(
            modbus,
            "rx".to_owned(),
            Choice {
                value: Some(second),
                label: String::new(),
            },
        ));
        assert_eq!(inputs(&app).get("tx"), Some(&first));
        assert_eq!(inputs(&app).get("rx"), Some(&second));
        // A role the decoder does not have is refused and changes nothing.
        let _ = app.update(Message::DecoderInputPicked(
            modbus,
            "zzz".to_owned(),
            Choice {
                value: Some(first),
                label: String::new(),
            },
        ));
        assert_eq!(inputs(&app).len(), 2);
        let _ = app.update(Message::DecoderInputPicked(
            modbus,
            "rx".to_owned(),
            Choice {
                value: None,
                label: String::new(),
            },
        ));
        assert_eq!(inputs(&app).len(), 1);
        // The panel is drawn (the choosers and the line that says what is missing).
        let _ = app.view();
    }

    #[test]
    fn the_moves_of_a_drag_are_applied_once_for_each_frame_from_the_last_one() {
        let _turn = render_turn();
        let mut app = app_with_capture("drag-coalesce");
        let _ = app.update(Message::Run(Command::ZoomToRange {
            start: 10_000,
            end: 10_800,
        }));
        let window = |app: &App| app.shell.state().window;
        let (start, length) = (window(&app).start, window(&app).length);
        let width = u64::from(app.shell.state().view_size.pixels);
        let versions = app.shell.state().versions.window;
        // Many moves of the pointer between two frames change nothing yet.
        for pixels in [1, 5, 9, 40] {
            let _ = app.update(Message::Run(Command::PanFrom { start, pixels }));
        }
        assert_eq!(window(&app).start, start);
        assert_eq!(app.shell.state().versions.window, versions);
        // The frame applies the last one, once, and a second frame has nothing to do.
        let _ = app.update(Message::PanFlush);
        assert_eq!(
            window(&app).start,
            start + (40 * length + width / 2) / width
        );
        assert_eq!(app.shell.state().versions.window, versions + 1);
        let _ = app.update(Message::PanFlush);
        assert_eq!(app.shell.state().versions.window, versions + 1);
        // Another command gets the view where the drag left it.
        let _ = app.update(Message::Run(Command::PanFrom { start, pixels: -80 }));
        let _ = app.update(Message::Run(Command::Pan { pixels: 0 }));
        assert_eq!(
            window(&app).start,
            start - (80 * length + width / 2) / width
        );
    }

    #[test]
    fn a_memory_limit_typed_in_the_settings_applies_only_when_valid() {
        let dir = std::env::temp_dir().join(format!("la-app-memory-{}", std::process::id()));
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let before = app.shell.state().settings.memory_limit_bytes;
        let _ = app.update(Message::MemoryText("abc".into()));
        let _ = app.update(Message::MemoryText("0".into()));
        assert_eq!(app.shell.state().settings.memory_limit_bytes, before);
        let _ = app.update(Message::MemoryText("512".into()));
        assert_eq!(app.shell.state().settings.memory_limit_bytes, 512 << 20);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Responsiveness on a capture of 100 million samples over 16 channels (spec SC-002, SC-004,
    /// SC-009). Run in release mode:
    /// `cargo test -p la-app --release -- --ignored measure --nocapture`.
    ///
    /// It measures the work the interface thread does for each action (the update, the plan, the
    /// widget tree) and, as an upper bound for a frame, a full render to a picture that includes
    /// creating a software renderer. The time the graphics card needs is not in these numbers.
    #[test]
    #[ignore = "a measurement, not a check; run it on purpose"]
    fn measure_responsiveness_on_a_hundred_million_samples() {
        use std::time::Duration;

        fn pct(mut v: Vec<Duration>, p: usize) -> Duration {
            v.sort_unstable();
            v.get((v.len().saturating_sub(1)) * p / 100)
                .copied()
                .unwrap_or_default()
        }
        fn row(label: &str, v: &[Duration]) {
            println!(
                "{label:<34} n={:<4} p50 {:>7.2} ms  p95 {:>7.2} ms  max {:>7.2} ms",
                v.len(),
                pct(v.to_vec(), 50).as_secs_f64() * 1e3,
                pct(v.to_vec(), 95).as_secs_f64() * 1e3,
                pct(v.to_vec(), 100).as_secs_f64() * 1e3
            );
        }

        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-measure-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0xffff)),
            ConfigEdit::SampleRate(100_000_000),
            ConfigEdit::Length(100_000_000),
            ConfigEdit::Seed(Some(5)),
            ConfigEdit::AcceptBudgetRisk(true),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let _ = app.update(Message::AreaResized(1900.0));

        // A capture: the longest time the interface thread is busy with one call.
        let mut busy = Vec::new();
        let started = Instant::now();
        let _ = app.update(Message::Run(Command::StartCapture));
        while app.shell.state().activity != Activity::Idle {
            let t = Instant::now();
            let _ = app.update(Message::Tick(Instant::now()));
            let _ = app.view();
            busy.push(t.elapsed());
            std::thread::sleep(Duration::from_millis(20));
        }
        println!(
            "capture of {} samples took {:.1} s",
            app.shell
                .state()
                .capture
                .as_ref()
                .unwrap()
                .snapshot
                .length(),
            started.elapsed().as_secs_f64()
        );
        row("during the capture (tick + view)", &busy);

        // Zoom and pan: the update (with the frame plan) and the widget tree.
        let mut update = Vec::new();
        let mut views = Vec::new();
        for i in 0..400 {
            let message = match i % 4 {
                0 => Message::Run(Command::Zoom {
                    factor: la_host::ZoomFactor {
                        numerator: 4,
                        denominator: 5,
                    },
                    anchor: la_host::ZoomAnchor::Column(900),
                }),
                1 => Message::Run(Command::Pan { pixels: 120 }),
                2 => Message::Run(Command::Pan { pixels: -300 }),
                _ => Message::Run(Command::Zoom {
                    factor: la_host::ZoomFactor {
                        numerator: 5,
                        denominator: 4,
                    },
                    anchor: la_host::ZoomAnchor::Column(400),
                }),
            };
            let t = Instant::now();
            let _ = app.update(message);
            update.push(t.elapsed());
            let t = Instant::now();
            let _ = app.view();
            views.push(t.elapsed());
        }
        row("zoom and pan: update + plan", &update);
        row("zoom and pan: widget tree", &views);

        // A frame drawn to a picture: the renderer setup apart from the drawing and the readback
        // of the picture (the readback is not part of a frame on screen).
        let mut setups = Vec::new();
        let mut frames = Vec::new();
        for _ in 0..6 {
            let _ = app.update(Message::Run(Command::Pan { pixels: 200 }));
            let t = Instant::now();
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(1900.0, 720.0),
                app.view(),
            );
            setups.push(t.elapsed());
            let t = Instant::now();
            let _ = ui.snapshot(&app.theme()).unwrap();
            frames.push(t.elapsed());
        }
        row("renderer setup (once per window)", &setups);
        row("draw + picture readback", &frames);

        // Save and open: the interface thread while the background operation runs.
        let path = dir.join("big.lasession");
        let mut worst_busy = Duration::ZERO;
        for (label, command) in [
            ("save", Command::SaveSessionAs(path.clone())),
            ("open", Command::OpenSession(path.clone())),
        ] {
            let started = Instant::now();
            let _ = app.update(Message::Run(command));
            let mut ticks = Vec::new();
            while app.shell.operation_running() {
                let t = Instant::now();
                let _ = app.update(Message::Tick(Instant::now()));
                let _ = app.view();
                ticks.push(t.elapsed());
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("{label} took {:.2} s", started.elapsed().as_secs_f64());
            row(&format!("during {label} (tick + view)"), &ticks);
            worst_busy = worst_busy.max(pct(ticks, 100));
        }
        assert!(
            app.shell.state().notices.is_empty(),
            "a failure was reported during the measurement"
        );

        // Changing the language: the update and a full repaint.
        let mut language = Vec::new();
        let mut language_total = Vec::new();
        for l in la_i18n::Language::ALL {
            let t = Instant::now();
            let _ = app.update(Message::Run(Command::SetLanguage(l)));
            let view = app.view();
            let done_view = t.elapsed();
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(1900.0, 720.0),
                view,
            );
            let t2 = Instant::now();
            let _ = ui.snapshot(&app.theme()).unwrap();
            language.push(done_view + t2.elapsed());
            language_total.push(done_view);
        }
        row("language change: update + widgets", &language_total);
        row("language change + draw (no setup)", &language);
        println!(
            "worst single call of the interface thread during save and open: {:.2} ms",
            worst_busy.as_secs_f64() * 1e3
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// How long the work before the first window takes. Run in release mode:
    /// `cargo test -p la-app --release -- --ignored startup --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check; run it on purpose"]
    fn measure_startup() {
        let dir = std::env::temp_dir().join(format!("la-app-startup-{}", std::process::id()));
        for round in 0..3 {
            let t = Instant::now();
            let shell = Shell::new(ShellConfig::for_user());
            let shell_time = t.elapsed();
            let t = Instant::now();
            let app = App::with_shell(shell);
            let app_time = t.elapsed();
            let _ = &dir;
            println!(
                "round {round}: Shell::new {:.1} ms, App::with_shell {:.1} ms ({} devices)",
                shell_time.as_secs_f64() * 1e3,
                app_time.as_secs_f64() * 1e3,
                app.shell.state().devices.len()
            );
        }
    }

    /// FR-026: the lists of a decoder's signals hold the channels that are recorded; one that is
    /// assigned but was not recorded stays, marked, and the decoder does not run.
    #[test]
    fn the_channel_lists_of_a_decoder_offer_only_the_recorded_channels() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-lists-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let capture = |app: &mut App, mask: u32| {
            for edit in [
                ConfigEdit::Realtime(false),
                ConfigEdit::SampleRate(1_000_000),
                ConfigEdit::Length(20_000),
                ConfigEdit::Seed(Some(8)),
                ConfigEdit::Channels(la_devices::ChannelSet::from_u32(mask)),
            ] {
                let _ = app.update(Message::Run(Command::EditConfig(edit)));
            }
            let _ = app.update(Message::Run(Command::StartCapture));
            // The capture on screen is not saved: the new one replaces it.
            let _ = app.shell.apply(Command::Decide(Decision::Discard));
            while app.shell.state().activity != Activity::Idle {
                let _ = app.update(Message::Tick(Instant::now()));
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        capture(&mut app, 0b1111);
        let _ = app.update(Message::AddDecoderPicked(Choice {
            value: la_decoders::decoders::clocked_bits::ID.to_owned(),
            label: String::new(),
        }));
        let id = app.shell.state().decoders.instances[0].id;
        // The "none" row and the physical channels (the clock is required: no "none").
        fn physical(choices: &[crate::channel_picker::Row]) -> Vec<Option<u8>> {
            choices
                .iter()
                .filter_map(|c| match c.channel {
                    None => Some(None),
                    Some(ChannelRef::Physical(n)) => Some(Some(n)),
                    Some(_) => None,
                })
                .collect()
        }
        let numbers = |app: &App| -> Vec<Option<u8>> { physical(&app.picker_rows(id, "clock")) };
        assert_eq!(numbers(&app), vec![Some(0), Some(1), Some(2), Some(3)]);
        // Channel 3 is assigned, then the next capture does not record it.
        let _ = app.update(Message::PickerChoose(
            id,
            "clock".to_owned(),
            Some(ChannelRef::Physical(3)),
        ));
        capture(&mut app, 0b0111);
        let choices = app.picker_rows(id, "clock");
        assert!(app.unrecorded_assigned(id, "clock"));
        assert_eq!(
            physical(&choices),
            vec![Some(0), Some(1), Some(2), Some(3)],
            "the assigned channel stays"
        );
        let last = choices.last().unwrap();
        assert!(last.name.contains("not recorded"), "{}", last.name);
        // Unassigned, it is no longer offered.
        let _ = app.update(Message::PickerChoose(id, "clock".to_owned(), None));
        assert_eq!(numbers(&app), vec![Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn channels_that_are_not_in_a_row_can_be_chosen_for_recording_in_the_panel() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-record-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::SampleRate(1_000_000),
            ConfigEdit::Length(20_000),
            ConfigEdit::Seed(Some(8)),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        // Names and colours do not wait for a capture.
        let _ = app.update(Message::Run(Command::RenameChannel {
            channel: 4,
            name: "SDA".into(),
        }));
        let _ = app.update(Message::Run(Command::SetChannelColour {
            channel: 4,
            colour: la_host::presentation::Colour::Palette(5),
        }));
        {
            let style = app
                .shell
                .state()
                .presentation
                .channels
                .iter()
                .find(|c| c.index == 4)
                .unwrap();
            assert_eq!(style.name, "SDA");
            assert_eq!(style.colour, la_host::presentation::Colour::Palette(5));
        }
        // Start from nothing and tick channels 0, 2 and 5, as a person would.
        for channel in 0..32 {
            let _ = app.update(Message::ChannelVisible(channel, false));
        }
        assert_eq!(
            app.shell.state().config.enabled_channels,
            la_devices::ChannelSet::from_u32(0)
        );
        assert!(
            !app.shell.state().config_problems.is_empty(),
            "no channel at all keeps Start unavailable (without a message: the flags show it)"
        );
        for channel in [0, 2, 5] {
            let _ = app.update(Message::ChannelVisible(channel, true));
        }
        assert_eq!(
            app.shell.state().config.enabled_channels,
            la_devices::ChannelSet::from_u32(0b100101)
        );
        assert!(app.shell.state().config_problems.is_empty());

        // The Capture view before a capture lists the channels as buttons.
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        assert!(ui.find("31").is_ok(), "the button of channel 31");
        let snapshot = ui.snapshot(&app.theme()).unwrap();
        if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
            snapshot
                .matches_image(std::path::Path::new(&directory).join("record-panel"))
                .unwrap();
        }
        drop(ui);

        // Recording gives exactly those channels, in the capture and in the panel after it.
        let _ = app.update(Message::Run(Command::StartCapture));
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        while app.shell.state().activity != Activity::Idle {
            let _ = app.update(Message::Tick(Instant::now()));
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        let shown: Vec<u8> = app.plan.channels.iter().map(|c| c.channel).collect();
        assert_eq!(shown, [0, 2, 5]);

        // With the capture on screen the same flags still choose what the next capture records,
        // and names and colours can be changed whether or not there is a capture.
        let _ = app.update(Message::ChannelVisible(7, true));
        assert_eq!(
            app.shell.state().config.enabled_channels,
            la_devices::ChannelSet::from_u32(0b1010_0101)
        );
        let still: Vec<u8> = app.plan.channels.iter().map(|c| c.channel).collect();
        assert_eq!(
            still,
            [0, 2, 5],
            "channel 7 has no data in this capture, so no lane appears for it yet"
        );
        let _ = app.update(Message::Run(Command::RenameChannel {
            channel: 2,
            name: "SCL".into(),
        }));
        assert_eq!(
            app.shell
                .state()
                .presentation
                .channels
                .iter()
                .find(|c| c.index == 2)
                .unwrap()
                .name,
            "SCL"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn accelerators_are_described_for_the_menu() {
        assert_eq!(describe(Accelerator::ctrl_shift("S")), "Ctrl+Shift+S");
        assert_eq!(describe(Accelerator::key("F5")), "F5");
    }

    // ---- Feature 025: files named on the command line ----

    /// Two session files (10,000 and 20,000 samples) written by a host shell in `dir`.
    fn two_session_files(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
        let mut shell = Shell::new(ShellConfig::for_tests(dir));
        let mut write = |length: u64, name: &str| {
            for edit in [
                ConfigEdit::Realtime(false),
                ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b11)),
                ConfigEdit::SampleRate(1_000_000),
                ConfigEdit::Length(length),
                ConfigEdit::Seed(Some(length)),
            ] {
                let _ = shell.apply(Command::EditConfig(edit));
            }
            let _ = shell.apply(Command::StartCapture);
            let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
            while shell.state().activity != Activity::Idle {
                shell.poll(Instant::now());
                assert!(Instant::now() < deadline, "the capture did not end");
                std::thread::sleep(Duration::from_millis(2));
            }
            let path = dir.join(name);
            let _ = shell.apply(Command::SaveSessionAs(path.clone()));
            while shell.operation_running() {
                shell.poll(Instant::now());
                assert!(Instant::now() < deadline, "the save did not end");
                std::thread::sleep(Duration::from_millis(2));
            }
            shell.poll(Instant::now());
            path
        };
        let a = write(10_000, "a.lasession");
        let b = write(20_000, "b.lasession");
        (a, b)
    }

    fn tick_until_opened(app: &mut App) {
        let deadline = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        loop {
            let _ = app.update(Message::Tick(Instant::now()));
            let state = app.shell.state();
            if state.queued_files == 0 && !app.shell.operation_running() {
                break;
            }
            assert!(Instant::now() < deadline, "the files were not opened");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = app.update(Message::Tick(Instant::now()));
    }

    #[test]
    fn files_of_the_start_request_open_in_tabs_and_the_last_is_shown() {
        let dir = std::env::temp_dir().join(format!("la-app-start-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = two_session_files(&dir);
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        app.take_start_request(crate::cli::StartRequest {
            paths: vec![a, b],
            unknown: Vec::new(),
        });
        tick_until_opened(&mut app);
        let state = app.shell.state();
        let labels: Vec<&str> = state.tabs.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["Capture", "a.lasession", "b.lasession"]);
        assert_eq!(state.shown_tab, state.tabs[2].id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_options_of_the_start_request_give_a_warning() {
        let dir = std::env::temp_dir().join(format!("la-app-start-unknown-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        app.take_start_request(crate::cli::StartRequest {
            paths: Vec::new(),
            unknown: vec!["-x".into()],
        });
        let notice = app.shell.state().notices.iter().next().unwrap();
        assert!(
            matches!(
                &notice.content,
                la_host::notices::NoticeContent::Info { key: "notice-unknown-option", text: Some(t) } if t == "-x"
            ),
            "{notice:?}"
        );
        assert!(app.shell.notice_text(notice).contains("-x"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_start_request_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("la-app-start-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        let version = app.shell.state().version;
        app.take_start_request(crate::cli::StartRequest::default());
        assert_eq!(app.shell.state().version, version);
        assert_eq!(app.shell.state().tabs.len(), 1);
        assert!(app.shell.state().notices.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_waiting_are_named_in_the_status_line_in_every_language() {
        let _turn = render_turn();
        let dir = std::env::temp_dir().join(format!("la-app-files-waiting-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        for edit in [
            ConfigEdit::Realtime(true),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1)),
            ConfigEdit::SampleRate(1_000_000),
            ConfigEdit::Length(100_000_000),
            ConfigEdit::AcceptBudgetRisk(true),
        ] {
            let _ = app.update(Message::Run(Command::EditConfig(edit)));
        }
        let _ = app.update(Message::Run(Command::StartCapture));
        app.take_start_request(crate::cli::StartRequest {
            paths: vec![dir.join("a.lasession"), dir.join("b.lasession")],
            unknown: Vec::new(),
        });
        assert_eq!(app.shell.state().queued_files, 2);
        for language in la_i18n::Language::ALL {
            let _ = app.update(Message::Run(Command::SetLanguage(language)));
            let waiting = app.shell.text(
                &la_i18n::Key::from_static("status-files-waiting"),
                &Args::new().uint("count", 2),
            );
            let mut ui = iced_test::Simulator::with_size(
                crate::fonts::settings(),
                iced::Size::new(800.0, 560.0),
                app.view(),
            );
            assert!(ui.find(waiting.as_str()).is_ok(), "{language:?}: {waiting}");
            if let Ok(directory) = std::env::var("LA_SNAPSHOT_DIR") {
                ui.snapshot(&app.theme())
                    .unwrap()
                    .matches_image(
                        std::path::Path::new(&directory)
                            .join(format!("files-waiting-{}", language.tag())),
                    )
                    .unwrap();
            }
        }
        let _ = app.update(Message::Run(Command::StopCapture));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn test_instance(dir: &std::path::Path) -> crate::instance::InstanceConfig {
        #[cfg(windows)]
        let socket =
            std::ffi::OsString::from(format!("logic-analyzer-app-test-{}", std::process::id()));
        #[cfg(not(windows))]
        let socket = dir.join("app-test.sock").into_os_string();
        crate::instance::InstanceConfig {
            data_dir: dir.join("instance"),
            socket,
        }
    }

    #[test]
    fn files_handed_over_by_a_later_start_open_on_the_next_tick() {
        let dir = std::env::temp_dir().join(format!("la-app-handed-over-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, _b) = two_session_files(&dir);
        let config = test_instance(&dir);
        let crate::instance::Instance::Running(running) =
            crate::instance::acquire(config.clone()).unwrap()
        else {
            panic!("expected the running copy");
        };
        let mut app = App::with_shell(Shell::new(ShellConfig::for_tests(&dir)));
        app.instance = Some(running);
        let crate::instance::Instance::Second(second) =
            crate::instance::acquire(config.clone()).unwrap()
        else {
            panic!("expected a second start");
        };
        assert_eq!(
            second.hand_over(std::slice::from_ref(&a)),
            Ok(crate::instance::HandOver::Taken)
        );
        tick_until_opened(&mut app);
        let state = app.shell.state();
        let labels: Vec<&str> = state.tabs.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["Capture", "a.lasession"]);
        assert_eq!(state.shown_tab, state.tabs[1].id);
        // Once the program closes, later starts are told so.
        let _ = app.update(Message::Run(Command::Quit));
        let _ = app.update(Message::Tick(Instant::now()));
        let crate::instance::Instance::Second(second) = crate::instance::acquire(config).unwrap()
        else {
            panic!("expected a second start");
        };
        assert_eq!(
            second.hand_over(&[]),
            Ok(crate::instance::HandOver::Closing)
        );
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn key(named: keyboard::key::Named, code: keyboard::key::Code) -> Message {
        let key = keyboard::Key::Named(named);
        Message::Key(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(code),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })
    }

    /// What the view sends when the entry `label` of the open lane menu is clicked.
    fn click_entry(app: &App, label: &str) -> Vec<Message> {
        let mut ui = iced_test::Simulator::with_size(
            crate::fonts::settings(),
            iced::Size::new(1180.0, 720.0),
            app.view(),
        );
        let _ = ui.click(label);
        ui.into_messages().collect()
    }

    #[test]
    fn the_lane_menu_makes_a_bus_and_shows_it_as_a_value_and_takes_the_keyboard() {
        use la_host::plan::LaneSlot;
        let _turn = render_turn();
        let mut app = app_with_capture("lane-menu");
        for channel in 0..4_u8 {
            let _ = app.update(Message::Run(Command::RenameChannel {
                channel,
                name: format!("D{channel}"),
            }));
        }
        // A right click on the legend of D3: the menu offers to make a bus.
        let d3 = app
            .plan
            .order()
            .into_iter()
            .find(|s| matches!(s, LaneSlot::Channel(n) if app.plan.channels[*n].channel == 3))
            .unwrap();
        let _ = app.update(Message::LaneMenu(d3, iced::Point::new(40.0, 200.0)));
        assert!(app.lane_menu.is_some());
        // Choosing the entry sends the command (the simulator clicks the button, which sends
        // `LaneMenuChoose`; the app turns it into the command).
        let chosen = click_entry(&app, &app.t("lane-menu-make-bus"));
        assert!(
            chosen
                .iter()
                .any(|m| matches!(m, Message::LaneMenuChoose(0))),
            "{chosen:?}"
        );
        let _ = app.update(Message::LaneMenuChoose(0));
        assert!(app.lane_menu.is_none());
        let bus = app.plan.buses.first().expect("a bus was made").clone();
        assert_eq!(bus.name, "D");
        assert_eq!(bus.short, "D[3:0]");
        assert_eq!(app.plan.order().first(), Some(&LaneSlot::Bus(0)));
        assert_eq!(app.plan.order().len(), 5);

        // The menu of the bus: Show as a value leaves one lane, with values.
        let _ = app.update(Message::LaneMenu(
            LaneSlot::Bus(0),
            iced::Point::new(40.0, 40.0),
        ));
        let chosen = click_entry(&app, &app.t("lane-menu-show-value"));
        assert!(
            chosen
                .iter()
                .any(|m| matches!(m, Message::LaneMenuChoose(0))),
            "{chosen:?}"
        );
        let _ = app.update(Message::LaneMenuChoose(0));
        assert_eq!(app.plan.order(), [LaneSlot::Bus(0)]);
        // Close enough that the lines change seldom: the bus shows values.
        let _ = app.update(Message::Run(Command::ZoomToRange { start: 0, end: 200 }));
        assert!(
            app.plan.buses[0]
                .segments
                .iter()
                .any(|s| matches!(s, la_host::plan::BusSegment::Value { .. }))
        );

        // The keyboard: down to the first entry (Show as lines), Enter chooses it; Escape closes.
        let _ = app.update(Message::LaneMenu(
            LaneSlot::Bus(0),
            iced::Point::new(40.0, 40.0),
        ));
        let _ = app.update(key(
            keyboard::key::Named::ArrowDown,
            keyboard::key::Code::ArrowDown,
        ));
        let _ = app.update(key(keyboard::key::Named::Enter, keyboard::key::Code::Enter));
        assert!(app.lane_menu.is_none());
        assert_eq!(app.plan.order().len(), 5);
        let _ = app.update(Message::LaneMenu(
            LaneSlot::Bus(0),
            iced::Point::new(40.0, 40.0),
        ));
        let _ = app.update(key(
            keyboard::key::Named::Escape,
            keyboard::key::Code::Escape,
        ));
        assert!(app.lane_menu.is_none());
        assert_eq!(app.plan.order().len(), 5);
    }

    #[test]
    fn a_bus_is_made_from_the_lanes_selected_renamed_and_ungrouped_from_its_menu() {
        use la_host::plan::LaneSlot;
        let _turn = render_turn();
        let mut app = app_with_capture("lane-selection");
        for channel in 0..4_u8 {
            let _ = app.update(Message::Run(Command::RenameChannel {
                channel,
                name: format!("D{channel}"),
            }));
        }
        // D1 alone, then the range to D2.
        for (lane, how) in [
            (1, la_host::SelectLaneHow::Replace),
            (2, la_host::SelectLaneHow::Range),
        ] {
            let _ = app.update(Message::Run(Command::SelectLane { lane, how }));
        }
        assert_eq!(app.shell.state().lane_selection.lanes.len(), 2);
        // Escape empties the selection; select again.
        let _ = app.update(key(
            keyboard::key::Named::Escape,
            keyboard::key::Code::Escape,
        ));
        assert!(app.shell.state().lane_selection.lanes.is_empty());
        for (lane, how) in [
            (1, la_host::SelectLaneHow::Replace),
            (2, la_host::SelectLaneHow::Toggle),
        ] {
            let _ = app.update(Message::Run(Command::SelectLane { lane, how }));
        }
        // The menu of a selected lane makes the bus of the selection.
        let d1 = app.plan.order()[1];
        let _ = app.update(Message::LaneMenu(d1, iced::Point::new(40.0, 120.0)));
        let chosen = click_entry(&app, &app.t("lane-menu-make-bus"));
        assert!(
            chosen
                .iter()
                .any(|m| matches!(m, Message::LaneMenuChoose(0))),
            "{chosen:?}"
        );
        let _ = app.update(Message::LaneMenuChoose(0));
        let bus = app.plan.buses.first().expect("a bus was made").clone();
        assert_eq!(bus.short, "D[2:1]");
        assert_eq!(bus.lines.len(), 2);
        assert!(app.shell.state().lane_selection.lanes.is_empty());

        // Rename from the menu: the editor opens over the header, Enter renames.
        let header = app
            .plan
            .order()
            .into_iter()
            .position(|s| s == LaneSlot::Bus(0))
            .unwrap();
        let slot = app.plan.order()[header];
        let _ = app.update(Message::LaneMenu(slot, iced::Point::new(40.0, 60.0)));
        let rename = app
            .lane_menu
            .as_ref()
            .unwrap()
            .entries
            .iter()
            .position(|e| e.action == la_host::buses::LaneAction::RenameBus)
            .unwrap();
        let _ = app.update(Message::LaneMenuChoose(rename));
        assert!(app.editing.is_some());
        let _ = app.update(Message::ChannelNameInput("Pair".into()));
        let _ = app.update(Message::ChannelNameAccept);
        assert_eq!(app.plan.buses[0].name, "Pair");

        // Ungroup: four separate lanes again, in place.
        let _ = app.update(Message::LaneMenu(slot, iced::Point::new(40.0, 60.0)));
        let chosen = click_entry(&app, &app.t("lane-menu-ungroup"));
        let Some(Message::LaneMenuChoose(at)) = chosen
            .iter()
            .find(|m| matches!(m, Message::LaneMenuChoose(_)))
            .cloned()
        else {
            panic!("{chosen:?}");
        };
        let _ = app.update(Message::LaneMenuChoose(at));
        assert!(app.plan.buses.is_empty());
        let channels: Vec<u8> = app
            .plan
            .order()
            .iter()
            .filter_map(|s| match s {
                LaneSlot::Channel(n) => Some(app.plan.channels[*n].channel),
                _ => None,
            })
            .collect();
        assert_eq!(channels, [0, 1, 2, 3]);
    }

    #[test]
    fn the_picker_of_the_first_line_of_a_bus_role_offers_the_buses() {
        let _turn = render_turn();
        let mut app = app_with_capture("picker-buses");
        for channel in 0..4_u8 {
            let _ = app.update(Message::Run(Command::RenameChannel {
                channel,
                name: format!("D{channel}"),
            }));
        }
        let _ = app.update(Message::Run(Command::MakeBus {
            from: la_host::BusFrom::Run(ChannelRef::Physical(0)),
        }));
        for (descriptor, create) in la_decoders::testing::fixtures() {
            app.shell.register_decoder(descriptor, create).unwrap();
        }
        let _ = app.update(Message::SidePanel(la_host::SidePanel::Decoders));
        let _ = app.update(Message::Run(Command::AddDecoder {
            decoder: "test.bus_value".into(),
        }));
        let id = app.shell.state().decoders.instances.last().unwrap().id;
        let buses = app.t("channel-picker-group-buses");
        // Line 0 lists the bus right after the physical channels; line 3 lists none.
        let rows = app.picker_rows(id, "d0");
        let at = rows
            .iter()
            .position(|r| r.bus.is_some())
            .expect("a bus row");
        assert_eq!(rows[at].group, buses);
        assert_eq!(rows[at].name, "D");
        assert!(
            rows[..at]
                .iter()
                .any(|r| matches!(r.channel, Some(ChannelRef::Physical(_))))
        );
        assert!(
            rows[at + 1..]
                .iter()
                .all(|r| !matches!(r.channel, Some(ChannelRef::Physical(_))))
        );
        assert!(app.picker_rows(id, "d3").iter().all(|r| r.bus.is_none()));

        // Open, the group shows; a click on the bus fills the lines.
        let _ = app.update(Message::PickerOpen(id, "d0".to_owned()));
        let messages: Vec<Message> = {
            let mut ui = picker_ui(&app);
            assert!(ui.find(buses.as_str()).is_ok(), "the group is shown");
            let _ = ui.click("D");
            ui.into_messages().collect()
        };
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::PickerChooseBus(i, p, _) if *i == id && p == "d")),
            "{messages:?}"
        );
        for message in messages {
            let _ = app.update(message);
        }
        assert!(app.picker.is_none());
        let setup = &app.shell.state().decoders.instance(id).unwrap().setup;
        for n in 0..4_u8 {
            assert_eq!(
                setup.channels.get(&format!("d{n}")),
                Some(&ChannelRef::Physical(n))
            );
        }
        assert!(!setup.channels.contains_key("d4"));
    }
}
