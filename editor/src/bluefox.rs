//! The Bluefox Reader desktop entry point.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = args.next();
    match path.as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("--version" | "-V") => {
            println!("Bluefox Reader {}", env!("CARGO_PKG_VERSION"));
        }
        Some("--help" | "-h") => {
            println!("Usage: bluefox-reader [document]");
        }
        _ if args.next().is_some() => {
            eprintln!("Usage: bluefox-reader [document]");
            std::process::exit(2);
        }
        _ => f_office_editor::viewer::run(path.map(PathBuf::from)),
    }
}
