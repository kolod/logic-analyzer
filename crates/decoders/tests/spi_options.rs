//! The descriptor and the settings of the SPI decoder (spec 019, FR-001 and FR-002).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::ChannelRef;
use la_decoders::decoders::spi::{DESCRIPTOR, ID, ITEM, settings};
use la_decoders::descriptor::{Input, OptionKind};
use la_decoders::error;
use la_decoders::registry::Registry;
use la_decoders::setup::{Setup, Value};

fn full() -> Setup {
    let mut setup = Setup::new(1, ID);
    setup.channels.insert("clk".into(), ChannelRef::Physical(2));
    setup
        .channels
        .insert("enable".into(), ChannelRef::Physical(3));
    setup
        .channels
        .insert("mosi".into(), ChannelRef::Physical(0));
    setup
        .channels
        .insert("miso".into(), ChannelRef::Physical(1));
    setup
}

fn refusal(setup: &Setup) -> (&'static str, String) {
    let e = setup.validate(&Registry::builtin(), &[], 8).unwrap_err();
    (e.code(), e.detail().to_owned())
}

#[test]
fn the_descriptor_is_valid_and_registered() {
    DESCRIPTOR.validate().unwrap();
    assert_eq!(DESCRIPTOR.id, "spi");
    assert_eq!(DESCRIPTOR.input, Input::Signals);
    assert_eq!(DESCRIPTOR.outputs, &[ITEM]);
    assert_eq!(DESCRIPTOR.lane_rows, 2);
    assert!(Registry::builtin().get(ID).is_some());
}

#[test]
fn the_signals_are_as_the_spec_says() {
    let required = |role: &str| DESCRIPTOR.signal(role).unwrap().required;
    assert!(required("clk"));
    assert!(!required("enable"));
    assert!(!required("mosi"));
    assert!(!required("miso"));
    assert_eq!(DESCRIPTOR.needs_one_of, &["mosi", "miso"]);
}

#[test]
fn the_defaults_are_msb_first_eight_bits_mode_zero_and_active_low() {
    let defaults = settings(&full()).unwrap();
    assert!(defaults.msb_first);
    assert_eq!(defaults.bits, 8);
    assert!(!defaults.cpol_high);
    assert!(!defaults.cpha_second);
    assert!(!defaults.enable_high);
    let bits = DESCRIPTOR.option("bits").unwrap();
    assert!(matches!(
        bits.kind,
        OptionKind::Integer {
            min: 1,
            max: 64,
            default: 8
        }
    ));
}

#[test]
fn a_setup_needs_the_clock_and_one_data_line_and_the_enable_line_is_optional() {
    assert!(full().validate(&Registry::builtin(), &[], 8).is_ok());
    for role in ["mosi", "miso"] {
        let mut one = full();
        one.channels.remove(role);
        assert!(one.validate(&Registry::builtin(), &[], 8).is_ok(), "{role}");
    }
    // The enable line may be left out: the whole capture is then one frame.
    let mut free = full();
    free.channels.remove("enable");
    assert!(free.validate(&Registry::builtin(), &[], 8).is_ok());
    let mut without = full();
    without.channels.remove("clk");
    let (code, detail) = refusal(&without);
    assert_eq!(code, error::INVALID_SETUP);
    assert!(detail.contains("channels.clk"), "{detail}");
    let mut none = full();
    none.channels.remove("mosi");
    none.channels.remove("miso");
    let (code, detail) = refusal(&none);
    assert_eq!(code, error::INVALID_SETUP);
    assert!(detail.contains("channels.mosi"), "{detail}");
    // While the setup is still being made, nothing is refused for what is missing.
    assert!(none.validate_partial(&Registry::builtin(), &[], 8).is_ok());
}

#[test]
fn one_channel_may_not_serve_two_signals_and_the_channel_must_exist() {
    let mut shared = full();
    shared
        .channels
        .insert("miso".into(), ChannelRef::Physical(0));
    assert_eq!(refusal(&shared).0, error::INVALID_SETUP);
    let mut absent = full();
    absent
        .channels
        .insert("clk".into(), ChannelRef::Physical(8));
    assert_eq!(refusal(&absent).0, error::INVALID_SETUP);
}

#[test]
fn bits_outside_one_to_sixty_four_are_refused_and_name_the_setting() {
    for bad in [0_i64, -1, 65, 1000] {
        let mut setup = full();
        setup.options.insert("bits".into(), Value::Integer(bad));
        let (code, detail) = refusal(&setup);
        assert_eq!(code, error::INVALID_SETUP, "{bad}");
        assert!(detail.contains("options.bits"), "{detail}");
    }
    for good in [1_i64, 8, 64] {
        let mut setup = full();
        setup.options.insert("bits".into(), Value::Integer(good));
        assert!(
            setup.validate(&Registry::builtin(), &[], 8).is_ok(),
            "{good}"
        );
        assert_eq!(settings(&setup).unwrap().bits, u8::try_from(good).unwrap());
    }
}

#[test]
fn a_choice_that_is_not_offered_is_refused() {
    for (id, value) in [
        ("order", "middle"),
        ("cpol", "2"),
        ("cpha", "x"),
        ("enable_active", "both"),
    ] {
        let mut setup = full();
        setup.options.insert(id.into(), Value::Choice(value.into()));
        let (code, detail) = refusal(&setup);
        assert_eq!(code, error::INVALID_SETUP, "{id}");
        assert!(detail.contains(&format!("options.{id}")), "{detail}");
    }
}

#[test]
fn every_option_is_read_from_the_setup() {
    let mut setup = full();
    for (id, value) in [
        ("order", "lsb"),
        ("cpol", "1"),
        ("cpha", "1"),
        ("enable_active", "high"),
    ] {
        setup.options.insert(id.into(), Value::Choice(value.into()));
    }
    setup.options.insert("bits".into(), Value::Integer(12));
    let read = settings(&setup).unwrap();
    assert!(!read.msb_first);
    assert!(read.cpol_high);
    assert!(read.cpha_second);
    assert!(read.enable_high);
    assert_eq!(read.bits, 12);
    // Mode 3 reads at the rising edge.
    assert!(read.sampling_rising());
}
