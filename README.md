# GitLite

[Product guide and edition roadmap](docs/product-guide.md) — usage, limits and planned commercial tiers.

**A Rust model of content-addressed version-control primitives.**  
**Version:** 1.0.0-rc.1 · **Status:** Release candidate, not a Git replacement.

GitLite is an educational object store, staging index and commit/ref model. It demonstrates content-addressed storage and snapshot workflows without implementing Git's wire format or object model.

## Capabilities

- Typed content-addressed objects and deduplication.
- Persistent staging index, path validation and unstage support.
- Commit snapshots, refs, branch creation and ref switching.
- File-level commit diff by blob identity.
- Bounded UTF-8 line diff using LCS.
- Exclusive fresh-directory snapshot export with path/collision checks.

## Build and test

Requires stable Rust and Cargo.

\`\`\`bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo run --release --example diff_bench
\`\`\`

## CLI example

\`\`\`bash
cargo run -- init .
cargo run -- add README.md
cargo run -- status
cargo run -- commit -m "initial snapshot"
cargo run -- rev-parse HEAD
\`\`\`

## Architecture and limits

Object IDs use 64-bit FNV-1a, which is not cryptographically secure and must not be used for trust or adversarial integrity. GitLite is not compatible with Git repositories or protocols. It has no merge engine, packfiles, reflog, garbage collection or network protocol. Repository writes assume one writer at a time. Text diff is a bounded line comparison, not a unified patch or merge algorithm. Export requires a fresh destination directory and a trusted local parent; it does not claim adversarial symlink-race protection.

See [v0.9 implementation notes](docs/v0.9.md) and the [v1.0 release gate](docs/v1.0-release-checklist.md).

## License

MIT; see [LICENSE](LICENSE).
