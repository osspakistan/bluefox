//! The `bluefox` command. All its work is in the library of the crate.

use std::process::ExitCode;

fn main() -> ExitCode {
    // The command runs on a thread with the stack of a document's work, which the main thread
    // of some platforms does not have.
    let thread = std::thread::Builder::new()
        .name("bluefox".to_owned())
        .stack_size(bluefox_cli::WORK_STACK)
        .spawn(run);
    match thread {
        Ok(thread) => thread
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        Err(error) => {
            eprintln!("error: bluefox cannot start its thread: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the command of the process's arguments, with its environment, standard output and
/// standard error.
fn run() -> ExitCode {
    let environment = bluefox_cli::Environment::of_process();
    // Pass ANSI through unchanged (bluefox-cli decides color policy itself), while letting
    // anstream enable Windows virtual-terminal console processing when writing to a console.
    // Not locked: `bluefox mcp` writes its messages to stdout from another thread.
    let mut stdout = anstream::AutoStream::new(std::io::stdout(), anstream::ColorChoice::Always);
    let mut stderr = anstream::AutoStream::new(std::io::stderr(), anstream::ColorChoice::Always);
    let code = bluefox_cli::run(std::env::args_os(), &environment, &mut stdout, &mut stderr);
    ExitCode::from(code)
}
