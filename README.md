# GitLite

A tiny educational content-addressed object store and commit/ref model written in Rust. It is not a reimplementation of Git's wire format or cryptographic object model.

## Build and test

    cargo fmt --all -- --check
    cargo clippy --all-targets -- -D warnings
    cargo test --all-targets

## CLI

    cargo run -- init .
    cargo run -- hash-object README.md
    cargo run -- rev-parse HEAD
    cargo run -- cat-object OBJECT_ID

The library API also supports immutable blob snapshots and advancing the main ref with a commit containing a sorted file map.

## v0.1.0

- Content-addressed typed objects with deterministic IDs and deduplication.
- Object header length validation and read-time integrity verification.
- Repository initialization, blob storage, commit snapshots and HEAD refs.
- Relative path validation and atomic ref-file replacement.
- Standard-library-only Rust implementation.

Important limitation: object IDs use 64-bit FNV-1a, which is not cryptographically secure and must never be used for trust, authentication or adversarial integrity. There is no Git-compatible SHA-1/SHA-256 format, index/staging area, merge, branch command, packfile, reflog, garbage collection or network protocol. This is an educational object-store model, not a Git replacement.
