## Description
<!-- Summarize the change and the root cause or motivation. -->

## Type of Change
- [ ] Bug fix
- [ ] New feature
- [ ] Performance improvement
- [ ] UI styling / layout
- [ ] Build / CI / dependencies

## Verification Checklist
- [ ] Ran `npm run qc` (typecheck, Vitest unit tests, Vite build) with zero errors.
- [ ] Ran `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` with zero warnings.
- [ ] Ran `cargo test --manifest-path src-tauri/Cargo.toml` and all tests pass.
- [ ] Used `lucide-react` or SVG icons rather than raw OS emoji in UI markup.
- [ ] Confirmed vault data, attachments, and keys remain encrypted locally with no unrequested outbound network calls.
- [ ] Documented notable changes in `CHANGELOG.md` under `[Unreleased]`.
