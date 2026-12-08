//! Command-line parsing for `anth-tui`.

use std::ffi::OsString;
use std::path::PathBuf;

pub const USAGE: &str = "\
anth-tui — the terminal client for the Anthracite panel

Usage:
  anth-tui [--socket <path>]

Options:
  --socket <path>  engine Unix socket; then ANTH_SOCKET, then /run/anth/engine.sock
  -h, --help       show this message
  -V, --version    show the version

Keys:
  q / Ctrl+C       quit
  Tab / Shift+Tab  move focus
  j/k, arrows      move in the focused list or table
  Enter            open a directory or the selected view
  u / Backspace    parent directory
  r                refresh
  x                close the current tab
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub socket: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
    Run(Options),
    Help,
    Version,
}

pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Invocation, String> {
    let mut args = args.into_iter();
    let mut socket = None;
    while let Some(arg) = args.next() {
        let text = arg
            .to_str()
            .ok_or_else(|| "arguments must be valid UTF-8".to_string())?;
        match text {
            "-h" | "--help" => return Ok(Invocation::Help),
            "-V" | "--version" => return Ok(Invocation::Version),
            "--socket" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--socket needs a path".to_string())?;
                socket = Some(PathBuf::from(value));
            }
            _ if text.starts_with("--socket=") => {
                socket = Some(PathBuf::from(&text["--socket=".len()..]));
            }
            _ => return Err(format!("unknown argument `{text}`")),
        }
    }
    let socket = socket
        .or_else(|| std::env::var_os("ANTH_SOCKET").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/run/anth/engine.sock"));
    Ok(Invocation::Run(Options { socket }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn socket_flag_wins_over_the_default() {
        let invocation = parse_args(args(&["--socket", "/tmp/engine.sock"])).expect("parse");
        assert_eq!(
            invocation,
            Invocation::Run(Options {
                socket: PathBuf::from("/tmp/engine.sock")
            })
        );
    }

    #[test]
    fn socket_equals_form_is_accepted() {
        let invocation = parse_args(args(&["--socket=/tmp/engine.sock"])).expect("parse");
        match invocation {
            Invocation::Run(options) => {
                assert_eq!(options.socket, PathBuf::from("/tmp/engine.sock"))
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn help_and_version_short_circuit() {
        assert_eq!(
            parse_args(args(&["--help"])).expect("parse"),
            Invocation::Help
        );
        assert_eq!(
            parse_args(args(&["-V"])).expect("parse"),
            Invocation::Version
        );
    }

    #[test]
    fn unknown_flags_fail() {
        assert!(parse_args(args(&["--nope"])).is_err());
        assert!(parse_args(args(&["--socket"])).is_err());
    }
}
