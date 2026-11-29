# Contributing to ArmoryVault

Contributions are welcome under the [BSD 3-Clause License](LICENSE).

## Guidelines

- Keep vault data local and encrypted. Never add telemetry, analytics, or unrequested outbound network calls.
- Fix bugs at the root cause rather than adding silent fallbacks or masking invalid state.
- Use `lucide-react` or crisp vector SVGs for UI iconography rather than raw OS emoji.
- Keep pull requests focused and include unit tests for backend or frontend behavior changes.

## Development Setup

```bash
git clone https://github.com/cook0001/armoryvault-source.git
cd armoryvault-source
npm install
npm run tauri:dev
```

## Verification Before Opening a PR

Run both frontend and Rust checks locally:

```bash
npm run qc
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Submitting Changes

1. Branch from `main`: `git checkout -b fix/short-description` or `feat/short-description`.
2. Add a concise entry under `## [Unreleased]` in `CHANGELOG.md`.
3. Open a pull request against `main` describing the root cause or motivation and the checks you ran.
