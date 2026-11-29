mod cli;

use std::io::Write;
use std::process::ExitCode;

use z0_core::error::AppError;
use z0_core::output;
use z0_core::redact::redact_secrets;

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
    let message = redact_secrets(&err.message);
    eprintln!("z0: error: {message}");
    if let Some(hint) = &err.hint {
        eprintln!("hint: {}", redact_secrets(hint));
    }
    if json {
        match output::failure_json(err) {
            Ok(json) => println!("{json}"),
            Err(ser_err) => {
                let _ = writeln!(
                    std::io::stderr(),
                    "z0: internal error: failed to serialize error envelope: {ser_err}"
                );
            }
        }
    }
}

fn internal_error(message: &str) -> ExitCode {
    let err = AppError::new(z0_core::error::ErrorCode::InternalError, message);
    report_error(&err, true);
    ExitCode::from(err.exit_code())
}
