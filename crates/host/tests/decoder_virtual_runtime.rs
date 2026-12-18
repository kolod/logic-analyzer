//! The host runs passes that read virtual channels (spec 027, T028): an instance waits for the
//! instance whose channels it reads, reads what that one publishes, and starts again with it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::time::{Duration, Instant};

use common::{TempDir, finished_shell};
use la_decoders::ChannelRef;
use la_decoders::model::Annotation;
use la_decoders::run::ChunkLimits;
use la_decoders::testing::{self, BUS_VALUE, COPY};
use la_host::decoders::InstanceState;
use la_host::{Command, Outcome, Shell};

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

fn settle(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        shell.poll(Instant::now());
        let busy = shell.state().decoders.instances.iter().any(|i| {
            i.state == InstanceState::Running || (i.state == InstanceState::Waiting && i.ready)
        });
        if !busy {
            return;
        }
        assert!(Instant::now() < deadline, "a decoder did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn add(shell: &mut Shell, decoder: &str) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: decoder.into(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

/// Gives instance `id` the channel `channel` on role `role`.
fn assign(shell: &mut Shell, id: u32, role: &str, channel: ChannelRef) {
    let mut setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    setup.channels.insert(role.into(), channel);
    done(shell, Command::ConfigureDecoder { id, setup });
}

fn lane(shell: &Shell, id: u32) -> Vec<Annotation> {
    shell
        .decoder_results(id)
        .unwrap()
        .lane
        .window(0, u64::MAX)
        .iter()
        .map(|e| e.annotation.clone())
        .collect()
}

/// A capture with the fixtures; the reader of the virtual channel is added before its source.
fn shell(dir: &TempDir) -> (Shell, u32, u32, u32) {
    let mut shell = finished_shell(dir, 0b11, 60_000, 6);
    for (descriptor, create) in testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    shell.set_decoder_thread_cap(4);
    shell.set_decoder_chunk_limits(ChunkLimits {
        max_edges: 300,
        max_span: 4_000,
    });
    let reader = add(&mut shell, BUS_VALUE.id);
    let copy = add(&mut shell, COPY.id);
    let direct = add(&mut shell, BUS_VALUE.id);
    assign(&mut shell, copy, "in", ChannelRef::Physical(0));
    assign(
        &mut shell,
        reader,
        "d0",
        ChannelRef::Virtual {
            instance: copy,
            channel: 0,
        },
    );
    assign(&mut shell, direct, "d0", ChannelRef::Physical(0));
    (shell, reader, copy, direct)
}

#[test]
fn a_reader_of_a_virtual_channel_decodes_what_its_source_publishes() {
    let dir = TempDir::new("virtual-runtime");
    let (mut shell, reader, copy, direct) = shell(&dir);
    settle(&mut shell);
    for id in [reader, copy, direct] {
        let view = shell.state().decoders.instance(id).unwrap();
        assert_eq!(view.state, InstanceState::Finished, "{id}: {view:?}");
        assert!(!view.incomplete, "{id}");
    }
    let through_copy = lane(&shell, reader);
    assert!(!through_copy.is_empty());
    assert_eq!(
        through_copy,
        lane(&shell, direct),
        "a copy of channel 0 decodes as channel 0"
    );
}

#[test]
fn running_the_source_again_runs_its_reader_again() {
    let dir = TempDir::new("virtual-runtime-again");
    let (mut shell, reader, copy, direct) = shell(&dir);
    settle(&mut shell);
    done(&mut shell, Command::RunDecoder(copy));
    let view = shell.state().decoders.instance(reader).unwrap();
    assert_ne!(
        view.state,
        InstanceState::Finished,
        "the reader starts again"
    );
    settle(&mut shell);
    assert_eq!(
        shell.state().decoders.instance(reader).unwrap().state,
        InstanceState::Finished
    );
    assert_eq!(lane(&shell, reader), lane(&shell, direct));
}

#[test]
fn a_new_input_of_the_source_reaches_its_reader() {
    let dir = TempDir::new("virtual-runtime-input");
    let (mut shell, reader, copy, direct) = shell(&dir);
    settle(&mut shell);
    assign(&mut shell, copy, "in", ChannelRef::Physical(1));
    assign(&mut shell, direct, "d0", ChannelRef::Physical(1));
    settle(&mut shell);
    assert_eq!(
        shell.state().decoders.instance(reader).unwrap().state,
        InstanceState::Finished
    );
    assert_eq!(lane(&shell, reader), lane(&shell, direct));
}
