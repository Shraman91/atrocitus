#[path = "../gui/mod.rs"]
mod gui;

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| "data/areas/forest.ron".into());
    if args.next().is_some() || path.as_os_str() == "--help" || path.as_os_str() == "-h" {
        println!("Usage: atrocitus-world-editor [area.ron]");
        return;
    }
    if let Err(error) = gui::run(&path) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
