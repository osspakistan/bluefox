//! The Bluefox Reader desktop entry point.

use std::path::PathBuf;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|first| first.to_str()) {
        Some("--version" | "-V") => {
            println!("Bluefox Reader {}", env!("CARGO_PKG_VERSION"));
        }
        Some("--help" | "-h") => {
            println!("Usage: bluefox-reader [document…]");
        }
        _ => f_office_editor::viewer::run(args.into_iter().map(PathBuf::from).collect()),
    }
}
