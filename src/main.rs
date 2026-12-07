mod terminal;

use std::{env, io, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [] => terminal::run(false),
        [flag] if flag == "--fail-after-draw" => terminal::run(true),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("balatro-coach: interactive counter\nUsage: balatro-coach [--help | --fail-after-draw]\nKeys: + increment, - decrement, r reset, q quit\n--fail-after-draw checks terminal cleanup after an injected error.");
            Ok(())
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unknown arguments; use --help",
        )),
    }
}
