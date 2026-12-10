mod conditions;
mod input;
mod macros;
mod model;
mod observe;
#[cfg(test)]
mod regression;
mod resolve;

use std::path::PathBuf;

fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    if arguments.len() != 2 {
        return Err(
            "usage: keeper-rust-source-facts ABSOLUTE_REPOSITORY_ROOT ABSOLUTE_OBSERVATIONS_JSON"
                .into(),
        );
    }
    let root = PathBuf::from(&arguments[0]);
    if !root.is_absolute() {
        return Err("the repository root must be absolute".into());
    }
    let input = input::Input::load(root, PathBuf::from(&arguments[1]))?;
    let report = observe::observe(input)?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
    println!();
    Ok(report.complete)
}

fn main() {
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(error) => {
            eprintln!("rust_source_facts_input_error: {error}");
            std::process::exit(2);
        }
    }
}
