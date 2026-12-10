# GitLite

## v0.9.0 development preview

`diff-text OLD NEW PATH` and `export COMMIT NEW_DIRECTORY` add bounded line diffs and exclusive snapshot export. See [milestones and limits](docs/v0.9.md). AI-assisted educational implementation.

## v0.4.0 milestone

`diff OLD NEW` compares complete commit file maps by blob identity and reports sorted added, removed and modified paths. It verifies referenced objects and rejects malformed entries. This is a file-level snapshot diff, not a line-based patch or merge engine. Existing single-writer and non-cryptographic identity limits apply.

## v0.3.0 milestone

`branch <name>` creates a ref at HEAD; `switch-ref <name>` changes HEAD only, with an empty staging index required. `log` prints up to 100 first-parent commit IDs. No worktree checkout, merging or multi-writer guarantee. Branch names are restricted to simple ASCII identifiers.

A tiny educational content-addressed object store, staging index and commit/ref model written in Rust. It is not a reimplementation of Git's wire format or cryptographic object model.

## Build and test

    cargo clippy --all-targets -- -D warnings
    cargo test --all-targets

## CLI

    cargo run -- init .
    cargo run -- add README.md
    cargo run -- status
    cargo run -- commit -m "initial snapshot"
    cargo run -- rev-parse HEAD

## v0.2.0

- Content-addressed typed objects with deterministic IDs and deduplication.
- Object length checks and read-time integrity verification.
- Persistent staging index with path validation and unstage support.
- Repository stage-file, stage-blob, status and commit-staged APIs.
- CLI add/status/commit commands.
- Canonical-path checks prevent staging symlinks that resolve outside the worktree.

Object IDs use 64-bit FNV-1a, which is not cryptographically secure and must never be used for trust, authentication or adversarial integrity. There is no Git-compatible object format, merge, packfile, reflog, garbage collection or network protocol. This is an educational model, not a Git replacement. Repository writes assume one writer at a time.
