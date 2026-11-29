//! Command-line parsing, dispatch, and human-readable rendering for `z0`.
//!
//! This module owns CLI presentation only. Business logic belongs in library
//! crates; the contract implemented here is documented in `docs/CLI.md`.

use serde::Serialize;
use z0_core::error::AppError;

/// Output format selected by global flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    /// Human-readable text on stdout.
    Human,
    /// Single versioned JSON document on stdout.
    Json,
}

/// A resolved CLI invocation.
#[derive(Debug, PartialEq)]
pub struct Parsed {
    /// Selected output mode.
    pub mode: OutputMode,
    /// Resolved command.
    pub command: Command,
}

/// Commands implemented by this build. Planned product commands are not
/// listed here and are rejected as unknown.
#[derive(Debug, PartialEq)]
pub enum Command {
    /// `z0 help [command]` — general or command-specific help.
    Help(Option<String>),
    /// `z0 version` — print the product version.
    Version,
    /// `z0 doctor` — print host and build diagnostics.
    Doctor,
}

/// Machine-readable payload for a successful command.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Payload {
    /// Help text for `help`/`--help`.
    Help {
        /// The full help text.
        help: String,
    },
    /// Version information.
    Version {
        /// Product version string.
        version: String,
    },
    /// Host diagnostics from `doctor`.
    Doctor {
        /// Product version string.
        version: String,
        /// Operating system name (`std::env::consts::OS`).
        host_os: String,
        /// CPU architecture (`std::env::consts::ARCH`).
        host_arch: String,
        /// Implementation status summary.
        status: String,
        /// Discovered `z0.toml` config layers, lowest to highest precedence.
        config_files: Vec<String>,
        /// Discovered project root directory, if any.
        project_root: Option<String>,
        /// Resolved npm workspace member directories.
        workspace_members: Vec<String>,
        /// Project discovery error, if manifest parsing failed.
        project_error: Option<String>,
    },
}

/// Parses raw arguments (excluding the executable name) into a [`Parsed`].
///
/// Contract (see `docs/CLI.md`):
/// - Global flags `--json`, `--help`/`-h`, `--version`/`-V` may appear anywhere.
/// - The first non-flag token is the command; later non-flag tokens are
///   positional arguments for that command.
/// - `--version` takes precedence over `--help`, which takes precedence over
///   an explicit command. A bare `z0` behaves like `z0 help`.
pub fn parse(args: &[String]) -> Result<Parsed, AppError> {
    let mut json = false;
    let mut help_requested = false;
    let mut version_requested = false;
    let mut command: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--help" | "-h" => help_requested = true,
            "--version" | "-V" => version_requested = true,
            other if other.starts_with('-') => {
                return Err(AppError::usage(format!("unknown option '{other}'"))
                    .with_hint("Run `z0 --help` for usage."));
            }
            other => {
                if command.is_none() {
                    command = Some(other.to_owned());
                } else {
                    positionals.push(other.to_owned());
                }
            }
        }
    }

    let mode = if json {
        OutputMode::Json
    } else {
        OutputMode::Human
    };

    if version_requested {
        return Ok(Parsed {
            mode,
            command: Command::Version,
        });
    }

    if help_requested {
        return match command.as_deref() {
            None | Some("help") => Ok(Parsed {
                mode,
                command: Command::Help(positionals.first().cloned()),
            }),
            Some(topic) => Ok(Parsed {
                mode,
                command: Command::Help(Some(topic.to_owned())),
            }),
        };
    }

    let Some(name) = command else {
        return Ok(Parsed {
            mode,
            command: Command::Help(None),
        });
    };

    match name.as_str() {
        "help" => {
            let topic = positionals.first().cloned();
            if let Some(topic) = &topic {
                if !is_known_command(topic) {
                    return Err(unknown_help_topic(topic));
                }
            }
            if positionals.len() > 1 {
                return Err(unexpected_arguments(&positionals[1..]));
            }
            Ok(Parsed {
                mode,
                command: Command::Help(topic),
            })
        }
        "version" => {
            reject_positionals(&positionals)?;
            Ok(Parsed {
                mode,
                command: Command::Version,
            })
        }
        "doctor" => {
            reject_positionals(&positionals)?;
            Ok(Parsed {
                mode,
                command: Command::Doctor,
            })
        }
        other => Err(AppError::usage(format!("unknown command '{other}'"))
            .with_hint("Run `z0 --help` for usage.")),
    }
}

fn is_known_command(name: &str) -> bool {
    matches!(name, "help" | "version" | "doctor")
}

fn unknown_help_topic(topic: &str) -> AppError {
    AppError::usage(format!("unknown help topic '{topic}'"))
        .with_hint("Run `z0 help` to list commands.")
}

fn reject_positionals(positionals: &[String]) -> Result<(), AppError> {
    if positionals.is_empty() {
        Ok(())
    } else {
        Err(unexpected_arguments(positionals))
    }
}

fn unexpected_arguments(args: &[String]) -> AppError {
    AppError::usage(format!("unexpected argument '{}'", args[0]))
        .with_hint("Run `z0 --help` for usage.")
}

/// Executes a parsed command and returns its machine-readable payload.
pub fn dispatch(command: &Command) -> Payload {
    match command {
        Command::Help(topic) => Payload::Help {
            help: help_text(topic.as_deref()),
        },
        Command::Version => Payload::Version {
            version: z0_core::VERSION.to_owned(),
        },
        Command::Doctor => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| ".".into());
            let config_files =
                z0_config::discover(&cwd, z0_config::default_global_path().as_deref())
                    .into_iter()
                    .map(|layer| layer.path.display().to_string())
                    .collect();
            let (project_root, workspace_members, project_error) =
                match z0_workspace::discover(&cwd) {
                    Ok(Some(project)) => (
                        Some(project.root.dir.display().to_string()),
                        project
                            .members
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect(),
                        None,
                    ),
                    Ok(None) => (None, Vec::new(), None),
                    Err(err) => (None, Vec::new(), Some(err.to_string())),
                };
            Payload::Doctor {
                version: z0_core::VERSION.to_owned(),
                host_os: std::env::consts::OS.to_owned(),
                host_arch: std::env::consts::ARCH.to_owned(),
                status: "scaffold only; runtime/package/build subsystems are not implemented"
                    .to_owned(),
                config_files,
                project_root,
                workspace_members,
                project_error,
            }
        }
    }
}

/// Renders a payload as human-readable text for stdout.
pub fn human_text(payload: &Payload) -> String {
    match payload {
        Payload::Help { help } => help.clone(),
        Payload::Version { version } => format!("z0 {version}\n"),
        Payload::Doctor {
            version,
            host_os,
            host_arch,
            status,
            config_files,
            project_root,
            workspace_members,
            project_error,
        } => {
            let config = if config_files.is_empty() {
                "none".to_owned()
            } else {
                config_files.join(", ")
            };
            let project = project_root.clone().unwrap_or_else(|| "none".to_owned());
            let members = if workspace_members.is_empty() {
                "none".to_owned()
            } else {
                workspace_members.join(", ")
            };
            let mut out = format!(
                "z0 {version}\nhost: {host_os}-{host_arch}\nconfig: {config}\nproject: {project}\nworkspace members: {members}\nstatus: {status}\n"
            );
            if let Some(err) = project_error {
                out.push_str(&format!("project error: {err}\n"));
            }
            out
        }
    }
}

/// Returns the general help text, or command-specific help for `topic`.
pub fn help_text(topic: Option<&str>) -> String {
    match topic {
        None | Some("help") => general_help(),
        Some("version") => {
            "z0 version\n\nPrint the z0 version and exit.\n\nUSAGE:\n    z0 version\n\nALIASES:\n    z0 --version, z0 -V\n".to_owned()
        }
        Some("doctor") => {
            "z0 doctor\n\nPrint z0 version, host platform information, discovered z0.toml config layers, and project/workspace discovery.\n\nUSAGE:\n    z0 doctor\n".to_owned()
        }
        Some(other) => general_help().replace(
            "AVAILABLE COMMANDS:",
            &format!("NOTE: '{other}' is not a command.\n\nAVAILABLE COMMANDS:"),
        ),
    }
}

fn general_help() -> String {
    format!(
        "z0 {}\n\nOne Rust-powered toolchain for JavaScript, TypeScript, JSX, and Python.\n\nUSAGE:\n    z0 [GLOBAL FLAGS] <COMMAND> [ARGS]\n\nGLOBAL FLAGS:\n    --json      Emit machine-readable JSON on stdout (see docs/CLI.md)\n    --help, -h  Show help\n    --version, -V  Show version\n\nCOMMANDS:\n    help [CMD]   Show general or command-specific help\n    version      Show version information\n    doctor       Show host and build information\n\nPlanned commands are documented in PRODUCT.md; they are not implemented yet.\n",
        z0_core::VERSION
    )
}

#[cfg(test)]
mod tests {
    use super::{Command, OutputMode, Payload, dispatch, human_text, parse};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_args_shows_help() {
        let p = parse(&[]).unwrap();
        assert_eq!(p.mode, OutputMode::Human);
        assert_eq!(p.command, Command::Help(None));
    }

    #[test]
    fn help_variants() {
        for argv in [
            vec!["help"],
            vec!["--help"],
            vec!["-h"],
            vec!["help", "doctor"],
            vec!["doctor", "--help"],
        ] {
            let p = parse(&args(&argv)).unwrap();
            assert!(matches!(p.command, Command::Help(_)), "{argv:?}");
        }
        let p = parse(&args(&["help", "doctor"])).unwrap();
        assert_eq!(p.command, Command::Help(Some("doctor".into())));
    }

    #[test]
    fn version_variants_and_precedence() {
        for argv in [vec!["version"], vec!["--version"], vec!["-V"]] {
            let p = parse(&args(&argv)).unwrap();
            assert_eq!(p.command, Command::Version, "{argv:?}");
        }
        // --version beats --help and an explicit command.
        let p = parse(&args(&["doctor", "--version"])).unwrap();
        assert_eq!(p.command, Command::Version);
    }

    #[test]
    fn json_flag_selects_json_mode() {
        let p = parse(&args(&["--json", "version"])).unwrap();
        assert_eq!(p.mode, OutputMode::Json);
        let p = parse(&args(&["version", "--json"])).unwrap();
        assert_eq!(p.mode, OutputMode::Json);
    }

    #[test]
    fn unknown_command_is_usage_error() {
        let err = parse(&args(&["frobnicate"])).unwrap_err();
        assert_eq!(err.exit_code(), 2);
        assert!(err.message.contains("unknown command 'frobnicate'"));
    }

    #[test]
    fn unknown_option_is_usage_error() {
        let err = parse(&args(&["--bogus"])).unwrap_err();
        assert_eq!(err.exit_code(), 2);
        assert!(err.message.contains("unknown option '--bogus'"));
    }

    #[test]
    fn unexpected_positional_arguments_are_rejected() {
        for argv in [
            vec!["doctor", "extra"],
            vec!["version", "extra"],
            vec!["help", "doctor", "extra"],
        ] {
            let err = parse(&args(&argv)).unwrap_err();
            assert_eq!(err.exit_code(), 2, "{argv:?}");
        }
    }

    #[test]
    fn unknown_help_topic_is_rejected() {
        let err = parse(&args(&["help", "frobnicate"])).unwrap_err();
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn dispatch_payloads_are_distinct() {
        let version = dispatch(&Command::Version);
        assert!(matches!(version, Payload::Version { .. }));
        let doctor = dispatch(&Command::Doctor);
        match doctor {
            Payload::Doctor { host_os, .. } => assert!(!host_os.is_empty()),
            _ => panic!("expected doctor payload"),
        }
        let _ = human_text(&version);
    }
}
