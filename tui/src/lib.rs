//! The terminal client for the Anthracite panel.
//!
//! The shell renders the semantic tree with OpenTUI. It is a client of the same
//! engine API `anth` uses; it does not link the daemon.

pub mod args;
pub mod model;
pub mod ui;

use std::rc::Rc;

pub use args::{parse_args, Invocation, Options, USAGE};

/// Builds the shell and runs it until the operator quits.
pub fn run(options: Options) -> Result<(), String> {
    let source = Rc::new(model::SocketSource::new(options.socket));
    let app = opentui::App::new(opentui::AppOptions::default().with_title("Anthracite TUI"))
        .map_err(|error| error.to_string())?;
    ui::build(&app, source);
    app.run().map_err(|error| error.to_string())
}
