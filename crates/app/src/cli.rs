//! The command line of `logic-analyzer` (feature 025, `contracts/command-line.md`).
//!
//! ```text
//! logic-analyzer [FILE ...] [-- FILE ...]
//! ```
//!
//! No argument parser: every argument that does not start with `-` is a session file, `--` ends
//! the options, and anything else that starts with `-` is an unknown option, reported but never
//! fatal.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What one start of the program was asked to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartRequest {
    /// The files to open, absolute, in the order given.
    pub paths: Vec<PathBuf>,
    /// The options that were not understood, as given (lossily converted to text).
    pub unknown: Vec<String>,
}

impl StartRequest {
    /// Whether the start asks for nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.unknown.is_empty()
    }
}

/// Reads the arguments that follow the program name; a relative file is taken from `cwd`.
#[must_use]
pub fn parse(args: impl IntoIterator<Item = OsString>, cwd: &Path) -> StartRequest {
    let mut request = StartRequest::default();
    let mut options_ended = false;
    for argument in args {
        if !options_ended {
            if argument == "--" {
                options_ended = true;
                continue;
            }
            if starts_with_dash(&argument) {
                request
                    .unknown
                    .push(argument.to_string_lossy().into_owned());
                continue;
            }
        }
        if argument.is_empty() {
            continue;
        }
        let path = PathBuf::from(argument);
        let absolute = if path.is_absolute() {
            path
        } else {
            cwd.join(path)
        };
        request.paths.push(absolute);
    }
    request
}

/// Whether an argument starts with `-` (works for arguments that are not valid UTF-8 too).
fn starts_with_dash(argument: &OsString) -> bool {
    argument
        .to_string_lossy()
        .chars()
        .next()
        .is_some_and(|c| c == '-')
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn cwd() -> PathBuf {
        std::env::temp_dir().join("la-cli-cwd")
    }

    fn os(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn absolute(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn no_arguments_ask_for_nothing() {
        let request = parse(Vec::<OsString>::new(), &cwd());
        assert!(request.is_empty());
    }

    #[test]
    fn one_absolute_file_is_kept_as_it_is() {
        let a = absolute("a.lasession");
        let request = parse(vec![a.clone().into_os_string()], &cwd());
        assert_eq!(request.paths, vec![a]);
        assert!(request.unknown.is_empty());
    }

    #[test]
    fn several_files_keep_their_order() {
        let (a, b, c) = (absolute("a"), absolute("b"), absolute("c"));
        let request = parse(
            vec![
                a.clone().into_os_string(),
                b.clone().into_os_string(),
                c.clone().into_os_string(),
            ],
            &cwd(),
        );
        assert_eq!(request.paths, vec![a, b, c]);
    }

    #[test]
    fn a_relative_file_is_taken_from_the_start_folder() {
        let request = parse(os(&["sub/x.lasession"]), &cwd());
        assert_eq!(request.paths, vec![cwd().join("sub/x.lasession")]);
        assert!(request.paths[0].is_absolute());
    }

    #[test]
    fn after_a_double_dash_a_dash_name_is_a_file() {
        let request = parse(os(&["--", "-file.lasession", "--"]), &cwd());
        assert_eq!(
            request.paths,
            vec![cwd().join("-file.lasession"), cwd().join("--")]
        );
        assert!(request.unknown.is_empty());
    }

    #[test]
    fn unknown_options_are_reported_and_files_still_kept() {
        let request = parse(os(&["-x", "a.lasession", "--help"]), &cwd());
        assert_eq!(request.unknown, ["-x", "--help"]);
        assert_eq!(request.paths, vec![cwd().join("a.lasession")]);
    }

    #[test]
    fn a_lone_dash_is_an_unknown_option_and_an_empty_argument_is_skipped() {
        let request = parse(os(&["-", ""]), &cwd());
        assert_eq!(request.unknown, ["-"]);
        assert!(request.paths.is_empty());
    }

    #[test]
    fn spaces_and_cyrillic_letters_are_kept() {
        let request = parse(os(&["Мої записи/Ж і є.lasession"]), &cwd());
        assert_eq!(
            request.paths,
            vec![cwd().join("Мої записи/Ж і є.lasession")]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_file_name_that_is_not_utf8_is_kept_exactly() {
        use std::os::unix::ffi::OsStringExt;
        let name = OsString::from_vec(vec![b'a', 0xff, b'.', b'l']);
        let request = parse(vec![name.clone()], &cwd());
        assert_eq!(request.paths, vec![cwd().join(name)]);
    }
}
