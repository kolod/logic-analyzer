//! The language of the formulas (`specs/030-logic-expressions/contracts/language.md`): valid texts, and every
//! issue with its place.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::decoders::logic::compile::{Program, Tri, compile};
use la_decoders::decoders::logic::parser::outputs;

use Tri::{One, Unknown, Zero};

const ALL: [Tri; 3] = [Zero, One, Unknown];

fn program(text: &str) -> Program {
    compile(text, &|_| None).unwrap_or_else(|issues| panic!("{text}: {issues:?}"))
}

/// The outputs of `text` with the levels `(input, line, level)`; every other line is not known, and a level of
/// a line the text does not read is left out.
fn eval(text: &str, levels: &[(&str, u8, Tri)]) -> Vec<Tri> {
    let program = program(text);
    let mut slots = vec![Unknown; program.slots()];
    for (name, line, level) in levels {
        if let Some(input) = program
            .inputs
            .iter()
            .find(|i| i.name == *name && *line < i.width)
        {
            slots[usize::from(input.first + line)] = *level;
        }
    }
    let mut values = Vec::new();
    let mut stack = Vec::new();
    for index in 0..program.outputs.len() {
        let value = program.evaluate(index, &slots, &values, &mut stack);
        values.push(value);
    }
    values
}

fn one(text: &str, levels: &[(&str, u8, Tri)]) -> Tri {
    eval(text, levels)[0]
}

/// A value of `width` bits on the lines of `name`, line 0 the lowest bit.
fn bus(name: &'static str, width: u8, value: u32) -> Vec<(&'static str, u8, Tri)> {
    (0..width)
        .map(|line| (name, line, Tri::of((value >> line) & 1 == 1)))
        .collect()
}

#[test]
fn the_operators_follow_the_three_valued_tables() {
    let and = |a, b| match (a, b) {
        (Zero, _) | (_, Zero) => Zero,
        (One, One) => One,
        _ => Unknown,
    };
    let or = |a, b| match (a, b) {
        (One, _) | (_, One) => One,
        (Zero, Zero) => Zero,
        _ => Unknown,
    };
    let xor = |a, b| match (a, b) {
        (Unknown, _) | (_, Unknown) => Unknown,
        (a, b) => Tri::of(a != b),
    };
    let not = |a: Tri| match a {
        Zero => One,
        One => Zero,
        Unknown => Unknown,
    };
    for a in ALL {
        assert_eq!(one("y <= not a;", &[("a", 0, a)]), not(a));
        for b in ALL {
            let levels = [("a", 0, a), ("b", 0, b)];
            assert_eq!(one("y <= a and b;", &levels), and(a, b), "{a:?} and {b:?}");
            assert_eq!(one("y <= a or b;", &levels), or(a, b), "{a:?} or {b:?}");
            assert_eq!(one("y <= a xor b;", &levels), xor(a, b), "{a:?} xor {b:?}");
            assert_eq!(one("y <= a nand b;", &levels), not(and(a, b)));
            assert_eq!(one("y <= a nor b;", &levels), not(or(a, b)));
            assert_eq!(one("y <= a xnor b;", &levels), not(xor(a, b)));
            assert_eq!(one("y <= a = b;", &levels), not(xor(a, b)), "{a:?} = {b:?}");
            assert_eq!(one("y <= a /= b;", &levels), xor(a, b));
        }
    }
    // A chain of one operator.
    let levels = [("a", 0, One), ("b", 0, One), ("c", 0, Zero)];
    assert_eq!(one("y <= a and b and c;", &levels), Zero);
    assert_eq!(one("y <= a or b or c;", &levels), One);
    assert_eq!(one("y <= a xor b xor c;", &levels), Zero);
}

#[test]
fn not_binds_tighter_than_the_operators_and_parentheses_group() {
    let levels = [("a", 0, One), ("b", 0, Zero)];
    assert_eq!(one("y <= not a and b;", &levels), Zero);
    assert_eq!(one("y <= not (a and b);", &levels), One);
    assert_eq!(one("y <= not not a;", &levels), One);
    assert_eq!(one("y <= (a or b) and not b;", &levels), One);
}

#[test]
fn slices_compare_with_bit_strings_of_every_form() {
    for value in [0u32, 0x5a, 0xa5, 0xff, 0x0e] {
        let levels = bus("a", 8, value);
        let hex = format!("y <= a(7 downto 0) = x\"{value:02X}\";");
        assert_eq!(one(&hex, &levels), One, "{hex}");
        let lower = format!("y <= a(7 downto 0) = x\"{value:02x}\";");
        assert_eq!(one(&lower, &levels), One, "{lower}");
        let binary = format!("y <= a(7 downto 0) = \"{value:08b}\";");
        assert_eq!(one(&binary, &levels), One, "{binary}");
        let b = format!(
            "y <= a(7 downto 0) = B\"{:04b}_{:04b}\";",
            value >> 4,
            value & 15
        );
        assert_eq!(one(&b, &levels), One, "{b}");
        let other = format!("y <= a(7 downto 0) /= x\"{:02x}\";", value ^ 1);
        assert_eq!(one(&other, &levels), One, "{other}");
        // The constant on the left, and a part of the lines.
        let high = format!("y <= \"{:04b}\" = a(7 downto 4);", value >> 4);
        assert_eq!(one(&high, &levels), One, "{high}");
    }
    // The chip select of quickstart 1: A15..A12 = 1110.
    let text = "cs_lcd <= '1' when a(15 downto 12) = \"1110\" else '0';";
    assert_eq!(one(text, &bus("a", 16, 0xe123)), One);
    assert_eq!(one(text, &bus("a", 16, 0xf123)), Zero);
    // A known bit that differs gives 0 even with a line not known; all known and equal gives 1.
    let mut levels = bus("a", 4, 0b1010);
    levels[0].2 = Unknown;
    assert_eq!(one("y <= a(3 downto 0) = \"0110\";", &levels), Zero);
    assert_eq!(one("y <= a(3 downto 0) = \"1010\";", &levels), Unknown);
    assert_eq!(one("y <= a(3 downto 1) = \"101\";", &levels), One);
    // Two slices of the same width.
    let mut two = bus("a", 4, 0b0110);
    two.extend(bus("b", 4, 0b0110));
    assert_eq!(one("y <= a(3 downto 0) = b(3 downto 0);", &two), One);
    assert_eq!(one("y <= a(3 downto 1) = b(2 downto 0);", &two), Zero);
    // A slice of one line is a vector of width 1: it compares with a bit string of 1 bit.
    assert_eq!(
        one("y <= a(2 downto 2) = \"1\";", &bus("a", 4, 0b0100)),
        One
    );
}

#[test]
fn bits_compare_with_0_and_1_and_index_a_line() {
    let levels = [("e", 0, One), ("a", 3, Zero)];
    assert_eq!(one("y <= e = '1';", &levels), One);
    assert_eq!(one("y <= e = '0';", &levels), Zero);
    assert_eq!(one("y <= a(3) /= '1';", &levels), One);
    assert_eq!(one("y <= '1';", &[]), One);
    assert_eq!(one("y <= '0' or '1';", &[]), One);
}

#[test]
fn when_else_chains_to_the_right_and_keeps_a_known_value_under_an_unknown_condition() {
    let text = "y <= a when c1 else b when c2 else d;";
    let with = |c1, c2| {
        [
            ("a", 0, One),
            ("b", 0, Zero),
            ("d", 0, One),
            ("c1", 0, c1),
            ("c2", 0, c2),
        ]
    };
    assert_eq!(one(text, &with(One, Zero)), One);
    assert_eq!(one(text, &with(Zero, One)), Zero);
    assert_eq!(one(text, &with(Zero, Zero)), One);
    assert_eq!(one(text, &with(Unknown, One)), Unknown, "a = 1, b = 0");
    // With an unknown condition, equal known branches give their value.
    let same = "y <= a when c else b;";
    assert_eq!(
        one(same, &[("a", 0, One), ("b", 0, One), ("c", 0, Unknown)]),
        One
    );
    assert_eq!(
        one(
            same,
            &[("a", 0, Unknown), ("b", 0, Unknown), ("c", 0, Unknown)]
        ),
        Unknown
    );
}

#[test]
fn comments_spaces_and_case_are_ignored() {
    let text = "-- the chip select\r\n\tY <= A AND b; -- and a comment\nz <= NOT y;\n";
    let program = program(text);
    assert_eq!(program.inputs.len(), 2, "A and a are one input");
    assert_eq!(program.inputs[0].name, "a");
    let values = eval(text, &[("a", 0, One), ("b", 0, One)]);
    assert_eq!(values, vec![One, Zero]);
    assert_eq!(
        one("Y <= a When b Else '0';", &[("a", 0, One), ("b", 0, One)]),
        One
    );
}

#[test]
fn the_outputs_come_in_the_order_of_the_text_and_read_the_outputs_above() {
    let text = "CS_LCD <= a and b;\nWE <= cs_lcd and w;\nOE <= not WE;";
    assert_eq!(outputs(text), vec!["CS_LCD", "WE", "OE"]);
    let program = program(text);
    let names: Vec<&str> = program.outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, vec!["CS_LCD", "WE", "OE"]);
    assert_eq!(
        eval(text, &[("a", 0, One), ("b", 0, One), ("w", 0, One)]),
        vec![One, One, Zero]
    );
    // OE reads a, b and w through the outputs above it.
    assert_eq!(program.outputs[2].depends, vec![0, 1, 2]);
    assert!(outputs("").is_empty());
    assert!(program_of_nothing().outputs.is_empty());
}

fn program_of_nothing() -> Program {
    program("-- nothing yet\n")
}

#[test]
fn the_inputs_have_the_widths_the_formulas_use_or_their_channels() {
    let text = "y <= a(15 downto 12) = \"1110\" and e and not b(2);";
    let p = program(text);
    let widths: Vec<(&str, u8)> = p
        .inputs
        .iter()
        .map(|i| (i.name.as_str(), i.width))
        .collect();
    assert_eq!(widths, vec![("a", 16), ("e", 1), ("b", 3)]);
    assert_eq!(p.slots(), 20);
    // An input with channels has their width; a bare name of a wider input is a vector.
    let with = compile("y <= a = x\"F\";", &|n| (n == "a").then_some(4)).unwrap();
    assert_eq!(with.inputs[0].width, 4);
}
