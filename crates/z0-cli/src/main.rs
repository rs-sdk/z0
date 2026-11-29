use std::process::ExitCode;

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let Some(command) = args.next() else {
        print_help();
        return Ok(());
    };

    match command.as_str() {
        "help" | "--help" | "-h" => print_help(),
        "version" | "--version" | "-V" => {
            println!("z0 {}", z0_core::VERSION);
        }
        "doctor" => print_doctor(),
        unknown => return Err(format!("unknown command '{unknown}'. Run 'z0 --help' for usage.")),
    }

    Ok(())
}

fn print_help() {
    println!(
        "z0 {}\n\nOne Rust-powered toolchain for JavaScript, TypeScript, JSX, and Python.\n\nUSAGE:\n    z0 <COMMAND>\n\nAVAILABLE COMMANDS:\n    help       Show this help\n    version    Show version information\n    doctor     Show basic host and build information\n\nPlanned commands are documented in PRODUCT.md; they are not implemented yet.",
        z0_core::VERSION
    );
}

fn print_doctor() {
    println!("z0 {}", z0_core::VERSION);
    println!("host: {}-{}", std::env::consts::OS, std::env::consts::ARCH);
    println!("status: scaffold only; runtime/package/build subsystems are not implemented");
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn help_is_a_successful_command() {
        assert!(run(["help".to_owned()].into_iter()).is_ok());
    }

    #[test]
    fn unknown_command_is_rejected() {
        let error = run(["made-up".to_owned()].into_iter()).unwrap_err();
        assert!(error.contains("unknown command"));
    }
}
