//! The language of the formulas (`specs/030-logic-expressions/contracts/language.md`): valid texts, and every
//! issue with its place.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::decoders::logic::compile::{Program, Tri, check, compile, compile_kept};
use la_decoders::decoders::logic::parser::outputs;
use la_decoders::descriptor::TextIssue;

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

#[test]
fn an_input_with_fewer_lines_than_used_is_an_issue_applied_and_grows_kept() {
    let one = |n: &str| (n == "b").then_some(1);
    let refused = compile("y <= b(3) and b;", &one).unwrap_err();
    assert_eq!(
        refused.iter().map(|i| i.key).collect::<Vec<_>>(),
        ["logic-error-index"]
    );
    // Kept: the lines without a channel are to be chosen.
    let kept = compile_kept("y <= b(3);", &one).unwrap();
    assert_eq!(kept.inputs[0].width, 4);
    // More lines than used stay as the channels give them; a type issue stays one.
    let four = |n: &str| (n == "b").then_some(4);
    assert_eq!(
        compile_kept("y <= b(1);", &four).unwrap().inputs[0].width,
        4
    );
    assert!(
        compile_kept("y <= b;", &four).is_err(),
        "a vector is not a bit"
    );
}

/// `a` has 4 lines (it has channels); every other name takes its width from the formulas.
fn issues(text: &str) -> Vec<TextIssue> {
    check(text, &|name| (name == "a").then_some(4))
}

/// The arguments of an issue.
type Arguments = Vec<(&'static str, String)>;

/// An issue as the tests write it: key, line, column, length and arguments.
type Expected = (&'static str, u32, u32, u32, Arguments);

/// A text and its only issue.
type Case = (String, &'static str, u32, u32, u32, Arguments);

/// The only issue of `text`: its key, line, column and length, and its arguments.
fn only(text: &str) -> Expected {
    let found = issues(text);
    assert_eq!(found.len(), 1, "{text}: {found:?}");
    let issue = found.into_iter().next().unwrap();
    (
        issue.key,
        issue.line,
        issue.column,
        issue.length,
        issue.args,
    )
}

fn args(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    pairs.iter().map(|(k, v)| (*k, (*v).to_owned())).collect()
}

#[test]
fn every_issue_has_its_key_and_its_place() {
    let cases: Vec<Case> = vec![
        (
            "y <= a(0) and;".into(),
            "logic-error-syntax",
            1,
            14,
            1,
            args(&[("expected", "value"), ("at", "token"), ("found", ";")]),
        ),
        (
            "y <= a(0) and b or c;".into(),
            "logic-error-mixed",
            1,
            17,
            2,
            args(&[("first", "and"), ("second", "or")]),
        ),
        (
            "y <= b nand c nand d;".into(),
            "logic-error-chain",
            1,
            15,
            4,
            args(&[("operator", "nand")]),
        ),
        (
            "signal <= b;".into(),
            "logic-error-reserved",
            1,
            1,
            6,
            args(&[("name", "signal")]),
        ),
        (
            "y_ <= b;".into(),
            "logic-error-name",
            1,
            1,
            2,
            args(&[("name", "y_")]),
        ),
        (
            "y <= b = \"012\";".into(),
            "logic-error-bits",
            1,
            10,
            5,
            args(&[("text", "\"012\"")]),
        ),
        (
            "y <= a(0 to 3) = \"0000\";".into(),
            "logic-error-downto",
            1,
            10,
            2,
            vec![],
        ),
        (
            "y <= a(0 downto 3) = \"0000\";".into(),
            "logic-error-downto",
            1,
            6,
            13,
            vec![],
        ),
        (
            "y <= a(4);".into(),
            "logic-error-index",
            1,
            6,
            4,
            args(&[("name", "a"), ("index", "4"), ("width", "4")]),
        ),
        (
            "y <= a(3 downto 0) = \"000\";".into(),
            "logic-error-width",
            1,
            20,
            1,
            args(&[("left", "4"), ("right", "3")]),
        ),
        (
            "y <= a;".into(),
            "logic-error-not-bit",
            1,
            6,
            1,
            args(&[("name", "a")]),
        ),
        (
            "y <= b;\ny <= c;".into(),
            "logic-error-twice",
            2,
            1,
            1,
            args(&[("name", "y")]),
        ),
        (
            "y <= z;\nz <= b;".into(),
            "logic-error-order",
            1,
            6,
            1,
            args(&[("name", "z")]),
        ),
        (
            "y <= y;".into(),
            "logic-error-order",
            1,
            6,
            1,
            args(&[("name", "y")]),
        ),
        (
            "a <= b;".into(),
            "logic-error-input-output",
            1,
            1,
            1,
            args(&[("name", "a")]),
        ),
        (
            "y <= b(32);".into(),
            "logic-error-too-many",
            1,
            6,
            5,
            args(&[("limit", "32")]),
        ),
        (
            "y <= b(31) and c(31) and d(31) and e(0);".into(),
            "logic-error-too-many",
            1,
            36,
            4,
            args(&[("limit", "96")]),
        ),
        (
            (0..33).map(|i| format!("o{i} <= b;\n")).collect(),
            "logic-error-too-many",
            33,
            1,
            3,
            args(&[("limit", "32")]),
        ),
        (
            format!("y <= {}b{};", "(".repeat(65), ")".repeat(65)),
            "logic-error-too-deep",
            1,
            70,
            1,
            args(&[("limit", "64")]),
        ),
        (
            format!("y <= {}b;", "b when c else ".repeat(65)),
            "logic-error-too-deep",
            1,
            6 + 64 * 14 + 2,
            4,
            args(&[("limit", "64")]),
        ),
        (
            format!("y <= b;\n--{}", "x".repeat(16_000)),
            "logic-error-too-long",
            1,
            1,
            1,
            args(&[("limit", "16000")]),
        ),
    ];
    for (text, key, line, column, length, arguments) in cases {
        let short: String = text.chars().take(40).collect();
        assert_eq!(
            only(&text),
            (key, line, column, length, arguments),
            "{short}"
        );
    }
}

#[test]
fn every_form_of_a_wrong_bit_string_is_an_issue() {
    for text in [
        "\"\"",
        "x\"G\"",
        "x\"\"",
        "b\"2\"",
        "\"1_\"",
        "x\"1FFFFFFFF\"",
    ] {
        let formula = format!("y <= b = {text};");
        let (key, line, column, _, found) = only(&formula);
        assert_eq!(
            (key, line, column),
            ("logic-error-bits", 1, 10),
            "{formula}"
        );
        assert_eq!(found, args(&[("text", text)]), "the text as written");
    }
    let (.., found) = only("y <= b = B\"102\";");
    assert_eq!(found, args(&[("text", "B\"102\"")]), "the text as written");
    let full = format!("y <= b(31 downto 0) = \"{}\";", "1".repeat(32));
    assert!(issues(&full).is_empty(), "32 bits are allowed");
    let over = format!("y <= b(32 downto 0) = \"{}\";", "1".repeat(33));
    assert!(issues(&over).iter().any(|i| i.key == "logic-error-bits"));
}

#[test]
fn several_issues_are_found_in_one_pass_after_each_semicolon() {
    let text = "y <= a(0) and;\nz <= b nand c nand d;\nsignal <= e;\nw <= f;\nv <= a(9);\n";
    let found: Vec<(&str, u32)> = issues(text).iter().map(|i| (i.key, i.line)).collect();
    assert_eq!(
        found,
        [
            ("logic-error-syntax", 1),
            ("logic-error-chain", 2),
            ("logic-error-reserved", 3),
            ("logic-error-index", 5),
        ]
    );
}

#[test]
fn the_issues_of_names_and_types_come_together() {
    let text = "y <= b;\ny <= c;\nz <= a(3 downto 0) = \"000\";\nw <= a;\nv <= a(7);\n";
    let found: Vec<(&str, u32)> = issues(text).iter().map(|i| (i.key, i.line)).collect();
    assert_eq!(
        found,
        [
            ("logic-error-twice", 2),
            ("logic-error-width", 3),
            ("logic-error-not-bit", 4),
            ("logic-error-index", 5),
        ]
    );
}

#[test]
fn past_200_issues_the_rest_are_counted_in_one() {
    let text: String = (0..205).map(|_| "y <= ;\n").collect();
    let found = issues(&text);
    assert_eq!(found.len(), 201);
    assert!(found[..200].iter().all(|i| i.key == "logic-error-syntax"));
    assert_eq!(found[200].key, "logic-error-more");
    assert_eq!(found[200].args, args(&[("count", "5")]));
    let exactly: String = (0..200).map(|_| "y <= ;\n").collect();
    assert!(issues(&exactly).iter().all(|i| i.key != "logic-error-more"));
}

#[test]
fn an_empty_text_or_one_of_comments_is_valid() {
    for text in ["", "\n\n", "-- nothing yet\n", "   \t\n"] {
        assert!(issues(text).is_empty(), "{text:?}");
        assert!(outputs(text).is_empty());
    }
}

/// A small generator of pseudo-random numbers (xorshift), so that the test needs no crate and repeats.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn well_placed(text: &str, found: &[TextIssue]) {
    assert!(found.len() <= 201, "{text:?}");
    let lines = u32::try_from(text.split('\n').count()).unwrap();
    for issue in found {
        assert!(
            issue.line >= 1 && issue.line <= lines.max(1),
            "{text:?}: {issue:?}"
        );
        assert!(
            issue.column >= 1 && issue.length >= 1,
            "{text:?}: {issue:?}"
        );
    }
}

#[test]
fn random_texts_and_random_bytes_never_panic() {
    const WORDS: [&str; 40] = [
        "y",
        "z",
        "a",
        "b",
        "cs",
        "a(0)",
        "a(3 downto 0)",
        "b(31)",
        "<=",
        "=",
        "/=",
        "(",
        ")",
        ";",
        ";",
        "\n",
        "and",
        "or",
        "xor",
        "xnor",
        "nand",
        "nor",
        "not",
        "when",
        "else",
        "'0'",
        "'1'",
        "\"0101\"",
        "x\"F\"",
        "o\"7\"",
        "b\"1\"",
        "--",
        "downto",
        "to",
        "signal",
        "_",
        "@",
        "\"",
        "9",
        "\u{416}",
    ];
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for round in 0..10_000 {
        let text = if round % 2 == 0 {
            let count = random.below(60);
            (0..count)
                .map(|_| WORDS[random.below(WORDS.len())])
                .collect::<Vec<_>>()
                .join(if random.below(2) == 0 { " " } else { "" })
        } else {
            let bytes: Vec<u8> = (0..random.below(200))
                .map(|_| random.next() as u8)
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let found = issues(&text);
        well_placed(&text, &found);
        let _ = outputs(&text);
        let _ = compile(&text, &|_| None);
    }
}

#[test]
fn thirty_two_outputs_are_accepted_and_the_thirty_third_is_refused() {
    let text = |count: usize| -> String {
        (0..count)
            .map(|i| {
                if i == 0 {
                    "o0 <= b;\n".to_owned()
                } else {
                    format!("o{i} <= o{} xor b;\n", i - 1)
                }
            })
            .collect()
    };
    let program = program(&text(32));
    assert_eq!(program.outputs.len(), 32);
    assert_eq!(outputs(&text(32)).len(), 32);
    let found = issues(&text(33));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].key, found[0].line), ("logic-error-too-many", 33));
}

#[test]
fn an_output_read_through_a_chain_follows_its_inputs() {
    // o3 reads b only through o0, o1 and o2.
    let text = "o0 <= b;\no1 <= not o0;\no2 <= o1 and c;\no3 <= not o2;\n";
    for b in ALL {
        for c in ALL {
            let got = eval(text, &[("b", 0, b), ("c", 0, c)]);
            let o1 = !b;
            let o2 = o1.and(c);
            assert_eq!(got, [b, o1, o2, !o2], "b={b:?} c={c:?}");
        }
    }
    let program = program(text);
    let b_slot = program.inputs.iter().find(|i| i.name == "b").unwrap().first;
    assert!(
        program.outputs[3].depends.contains(&b_slot),
        "the dependants through outputs"
    );
}
