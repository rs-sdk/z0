//! `z0-compat` — compatibility fixture harness.
//!
//! Usage: `z0-compat [--fixtures DIR] [--json] [--list]`
//! See `docs/COMPAT-FIXTURES.md` for the fixture and results contract.

use std::path::PathBuf;
use std::process::ExitCode;

use z0_compat::{self, FixtureKind};
use z0_core::error::{AppError, ErrorCode};
use z0_core::output;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    match run(&args) {
        Ok(None) => ExitCode::SUCCESS, // --list already printed
        Ok(Some(report)) => {
            if json {
                match output::success_json(&report) {
                    Ok(json) => println!("{json}"),
                    Err(err) => {
                        return fail(
                            AppError::new(ErrorCode::InternalError, err.to_string()),
                            true,
                        );
                    }
                }
            } else {
                print!("{}", z0_compat::render_human(&report));
            }
            ExitCode::SUCCESS
        }
        Err(err) => fail(err, json),
    }
}

fn run(args: &[String]) -> Result<Option<z0_compat::CompatReport>, AppError> {
    let mut fixtures_dir: Option<PathBuf> = None;
    let mut list_only = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {}
            "--list" => list_only = true,
            "--fixtures" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err(AppError::usage("--fixtures requires a directory argument")
                        .with_hint("Usage: z0-compat [--fixtures DIR] [--json] [--list]"));
                };
                fixtures_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::usage(format!("unknown option '{other}'"))
                    .with_hint("Usage: z0-compat [--fixtures DIR] [--json] [--list]"));
            }
            other => {
                return Err(AppError::usage(format!("unexpected argument '{other}'"))
                    .with_hint("Usage: z0-compat [--fixtures DIR] [--json] [--list]"));
            }
        }
        i += 1;
    }

    let dir = match fixtures_dir {
        Some(d) => d,
        None => {
            let cwd = std::env::current_dir().map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("cannot determine cwd: {e}"),
                )
            })?;
            z0_compat::find_fixtures_dir(&cwd).ok_or_else(|| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!(
                        "could not locate '{}/' in any ancestor of {}",
                        z0_compat::DEFAULT_FIXTURES_DIR,
                        cwd.display()
                    ),
                )
                .with_hint("Pass --fixtures DIR or run from inside the repository.")
            })?
        }
    };

    let fixtures = z0_compat::discover_fixtures(&dir)?;
    if fixtures.is_empty() {
        return Err(AppError::new(
            ErrorCode::OperationError,
            format!("no fixtures found under '{}'", dir.display()),
        ));
    }
    if list_only {
        for f in &fixtures {
            println!("{}\t{}", f.manifest.id, kind_name(f.manifest.kind));
        }
        return Ok(None);
    }
    Ok(Some(z0_compat::run_all(&fixtures)))
}

fn kind_name(kind: FixtureKind) -> &'static str {
    match kind {
        FixtureKind::Javascript => "javascript",
        FixtureKind::Tsx => "tsx",
        FixtureKind::WebApi => "web-api",
        FixtureKind::NodeApi => "node-api",
        FixtureKind::PythonPackaging => "python-packaging",
    }
}

fn fail(err: AppError, json: bool) -> ExitCode {
    eprintln!(
        "z0-compat: error: {}",
        z0_core::redact::redact_secrets(&err.message)
    );
    if let Some(hint) = &err.hint {
        eprintln!("hint: {}", z0_core::redact::redact_secrets(hint));
    }
    if json {
        if let Ok(json) = output::failure_json(&err) {
            println!("{json}");
        }
    }
    ExitCode::from(err.exit_code())
}
