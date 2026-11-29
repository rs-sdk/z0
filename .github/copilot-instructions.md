# GitHub Copilot Instructions for z0

Follow repository-wide instructions in `/AGENTS.md`. Read `/CONTEXT.md` before making changes and consult the relevant specifications and ADRs.

- z0 is a Rust-powered unified toolchain, but JavaScript and Python retain separate runtime and package semantics.
- Do not present roadmap items as implemented functionality.
- Do not claim universal 10–100× speedups.
- Keep CLI code thin; put reusable behavior in library crates.
- Add tests and update docs/backlog for behavior changes.
- Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` when applicable.
- Never commit secrets, caches, or downloaded runtime binaries.
