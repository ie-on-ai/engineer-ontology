//! The stand-in for `Rscript` in ea's tests on Windows, where a shell script cannot be run as a
//! program: the tests copy it into their `bin/` as `Rscript.exe`. It does what the stand-in on Unix
//! does, a shell script in `tests/common/mod.rs`: asked for the data root, it answers with
//! `EA_DATA_ROOT`, else `EA_TEST_DATA_ROOT`, and fails when neither is set; asked anything else,
//! it runs its arguments with `sh`, since a fixture's `run.R` is a shell script.

use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg.contains("ea_data_root")) {
        let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        return match set("EA_DATA_ROOT").or_else(|| set("EA_TEST_DATA_ROOT")) {
            Some(root) => {
                print!("{root}");
                ExitCode::SUCCESS
            }
            None => ExitCode::from(1),
        };
    }
    match Command::new("sh").args(&args).status() {
        Ok(status) => ExitCode::from(status.code().map_or(1, |code| code as u8)),
        Err(e) => {
            eprintln!("stand-in Rscript: sh: {e}");
            ExitCode::from(127)
        }
    }
}
