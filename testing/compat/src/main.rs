//! The compatibility report (issue #8): reads `ID VERDICT` result lines,
//! as the scripts write them to `$COMPAT_RESULTS`, from stdin and prints
//! the human view, or the JSON report with `--json`.
//!
//!   cat target/compat/*.txt | cargo run -q -p kubemu-compat [-- --json]

use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    let json = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--json") => true,
        Some(_) => {
            eprintln!("usage: kubemu-compat [--json] < RESULTS");
            return ExitCode::from(2);
        }
    };
    let mut input = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("kubemu-compat: reading results: {e}");
        return ExitCode::FAILURE;
    }
    let report = match kubemu_compat::parse_results(&input).and_then(|r| kubemu_compat::report(&r))
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("kubemu-compat: {e}");
            return ExitCode::FAILURE;
        }
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report).expect("JSON"));
    } else {
        print!("{}", kubemu_compat::render(&report));
    }
    ExitCode::SUCCESS
}
