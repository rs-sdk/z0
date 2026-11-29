mod cli;

use std::io::Write;
use std::process::ExitCode;

use z0_core::diagnostics::{self, Diagnostic};
use z0_core::error::{AppError, ErrorCode};
use z0_core::output;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--json` is honored even when parsing fails, so error envelopes stay
    // machine-readable. It is only recognized as a whole-token flag.
    let json_requested = args.iter().any(|a| a == "--json");

    match run(&args) {
        Ok(payload) => {
            if json_requested {
                match output::success_json(&payload) {
                    Ok(json) => println!("{json}"),
                    Err(err) => return internal_error(&err.to_string()),
                }
            } else {
                print!("{}", cli::human_text(&payload));
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            report_error(&err, json_requested);
            ExitCode::from(err.exit_code())
        }
    }
}

fn run(args: &[String]) -> Result<cli::Payload, AppError> {
    let parsed = cli::parse(args)?;
    Ok(cli::dispatch(&parsed.command))
}

fn report_error(err: &AppError, json: bool) {
    // Diagnostics always go to stderr so stdout stays machine-readable.
    // Rendering applies secret redaction in both formats.
    let diagnostic = Diagnostic::from_error(err);
    if json {
        eprintln!("{}", diagnostics::render_diagnostic_json(&diagnostic));
    } else {
        eprint!("{}", diagnostics::render_diagnostic_human(&diagnostic));
    }
    if json {
        if let Err(ser_err) = output::failure_json(err).map(|json| println!("{json}")) {
            let _ = writeln!(
                std::io::stderr(),
                "z0: internal error: failed to serialize error envelope: {ser_err}"
            );
        }
    }
}

fn internal_error(message: &str) -> ExitCode {
    let err = AppError::new(ErrorCode::InternalError, message);
    report_error(&err, true);
    ExitCode::from(err.exit_code())
}
