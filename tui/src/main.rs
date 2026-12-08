use std::process::ExitCode;

fn main() -> ExitCode {
    match anth_tui::parse_args(std::env::args_os().skip(1)) {
        Ok(anth_tui::Invocation::Help) => {
            print!("{}", anth_tui::USAGE);
            ExitCode::SUCCESS
        }
        Ok(anth_tui::Invocation::Version) => {
            println!("anth-tui {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(anth_tui::Invocation::Run(options)) => match anth_tui::run(options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("anth-tui: {error}");
                ExitCode::from(1)
            }
        },
        Err(error) => {
            eprintln!("anth-tui: {error}");
            eprintln!();
            eprint!("{}", anth_tui::USAGE);
            ExitCode::from(2)
        }
    }
}
