//! Host API: everything a user interface needs from the core.
//!
//! The shell state, the commands that change it, the frame plan that reduces a capture to a few
//! segments per channel, the settings file and the localized notices live here, free of any UI
//! toolkit, so the whole behaviour of the application can be tested without a window. A user
//! interface sends [`Command`]s and reads the state; it never calls the storage, device or session
//! crates directly. The contract is `docs/host-api.md` (design source:
//! `specs/006-ui-shell-signal-view/contracts/host-api.md`).
//!
//! **Never log signal data or user text.** Log command names, codes, counts and file names.

#![deny(missing_docs)]

pub mod axis;
pub mod buses;
pub mod buss_section;
pub mod capture;
pub mod channels;
mod closing;
mod command;
pub mod config;
mod decoder_sessions;
pub mod decoders;
pub mod devices;
pub mod error;
pub mod free_inputs;
mod graveyard;
pub mod layout_section;
mod marker_ops;
pub mod markers;
pub mod notices;
mod persist;
pub mod plan;
pub mod presentation;
pub mod recognise;
mod residency;
pub mod sample_marks;
pub mod sanitize;
pub mod sessions;
pub mod settings;
mod shell;
pub mod shortcuts;
mod snap;
mod state;
pub mod status;
pub mod tabs;
pub mod view_section;
pub mod vlan_section;
pub mod window;

pub use command::{
    AnnotationTarget, BusFrom, Changes, Command, ConfigEdit, CropPlan, CropSide, Decision,
    EdgeTarget, FillBy, Guarded, NEEDS_PATH, Outcome, PanStep, SelectLaneHow, Tick, ZoomAnchor,
    ZoomDirection, ZoomFactor,
};
pub use devices::SignalProfile;
pub use sessions::RecentFile;
pub use shell::{Shell, ShellConfig};
pub use state::{
    Activity, EdgeDirection, LaneSelection, OperationKind, OperationView, PickState, SidePanel,
    State, Unsaved, Versions,
};

/// Version of the host API contract (`docs/host-api.md`). A change to commands, state fields,
/// events or their meaning changes this value together with the document.
pub const HOST_API_VERSION: &str = "5.2";
