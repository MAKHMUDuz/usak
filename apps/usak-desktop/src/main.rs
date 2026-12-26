mod app;
mod bridge;
mod control;
mod monitor;

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--toggle-listen") {
        return match control::toggle_listen_from_env() {
            Ok(message) => {
                println!("{message}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("usak-desktop: {error}");
                ExitCode::FAILURE
            }
        };
    }
    app::run()
}
