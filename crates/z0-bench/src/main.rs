//! `z0-bench` — benchmark harness.
//!
//! Usage: `z0-bench [--fixtures DIR] [--mode cold|warm|both]
//!                  [--repetitions N] [--json] [--list]`
//! See `docs/BENCH.md` for the fixture and results contract.

use std::path::PathBuf;
use std::process::ExitCode;

use z0_bench::{self, BenchMode};
use z0_core::diagnostics::{self, Diagnostic};
use z0_core::error::{AppError, ErrorCode};
use z0_core::output;

const USAGE: &str = "Usage: z0-bench [--fixtures DIR] [--mode cold|warm|both] \
                     [--repetitions N] [--json] [--list]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == z0_bench::SELFTEST_FLAG) {
        println!("z0-bench selftest ok");
        return ExitCode::SUCCESS;
    }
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
                print!("{}", z0_bench::render_human(&report));
            }
            ExitCode::SUCCESS
        }
        Err(err) => fail(err, json),
    }
}

fn fail(err: AppError, json: bool) -> ExitCode {
    let diag = Diagnostic::from_error(&err);
    if json {
        eprintln!("{}", diagnostics::render_diagnostic_json(&diag));
    } else {
        eprintln!("{}", diagnostics::render_diagnostic_human(&diag));
    }
    ExitCode::from(err.exit_code())
}

struct Options {
    fixtures_dir: Option<PathBuf>,
    modes: Vec<BenchMode>,
    repetitions: Option<u32>,
    list_only: bool,
}

fn parse_args(args: &[String]) -> Result<Options, AppError> {
    let mut opts = Options {
        fixtures_dir: None,
        modes: vec![BenchMode::Cold, BenchMode::Warm],
        repetitions: None,
        list_only: false,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" | "--selftest" => {}
            "--list" => opts.list_only = true,
            "--fixtures" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err(usage_err("--fixtures requires a directory argument"));
                };
                opts.fixtures_dir = Some(PathBuf::from(value));
            }
            "--mode" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err(usage_err("--mode requires cold, warm, or both"));
                };
                opts.modes = match value.as_str() {
                    "cold" => vec![BenchMode::Cold],
                    "warm" => vec![BenchMode::Warm],
                    "both" => vec![BenchMode::Cold, BenchMode::Warm],
                    other => {
                        return Err(usage_err(&format!(
                            "invalid mode '{other}' (expected cold, warm, or both)"
                        )));
                    }
                };
            }
            "--repetitions" => {
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err(usage_err("--repetitions requires a count"));
                };
                let n: u32 = value.parse().map_err(|_| {
                    usage_err(&format!(
                        "invalid repetitions '{value}' (expected integer >= 1)"
                    ))
                })?;
                if n == 0 {
                    return Err(usage_err("--repetitions must be >= 1"));
                }
                opts.repetitions = Some(n);
            }
            other if other.starts_with('-') => {
                return Err(usage_err(&format!("unknown option '{other}'")));
            }
            other => {
                return Err(usage_err(&format!("unexpected argument '{other}'")));
            }
        }
        i += 1;
    }
    Ok(opts)
}

fn usage_err(msg: &str) -> AppError {
    AppError::usage(msg).with_hint(USAGE)
}

fn run(args: &[String]) -> Result<Option<z0_bench::BenchReport>, AppError> {
    let opts = parse_args(args)?;
    let dir = match opts.fixtures_dir {
        Some(d) => d,
        None => {
            let cwd = std::env::current_dir().map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed to determine current directory: {e}"),
                )
            })?;
            z0_bench::find_fixtures_dir(&cwd).ok_or_else(|| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!(
                        "no '{}' directory found in '{}' or any ancestor",
                        z0_bench::DEFAULT_FIXTURES_DIR,
                        cwd.display()
                    ),
                )
                .with_hint(format!(
                    "Pass --fixtures {} or run from inside the repository",
                    z0_bench::DEFAULT_FIXTURES_DIR
                ))
            })?
        }
    };
    let fixtures = z0_bench::discover_fixtures(&dir)?;
    if opts.list_only {
        for f in &fixtures {
            println!("{}\t{}", f.manifest.id, f.dir.display());
        }
        return Ok(None);
    }
    if fixtures.is_empty() {
        return Err(AppError::new(
            ErrorCode::OperationError,
            format!("no bench fixtures found in '{}'", dir.display()),
        )
        .with_hint("Each fixture needs a bench.toml manifest; see docs/BENCH.md"));
    }
    let report = z0_bench::run_all(&fixtures, &opts.modes, opts.repetitions)?;
    Ok(Some(report))
}
