# GitLite — product guide and edition specification

**Public engineering preview; no paid edition is available.** Product focus: Offline repository history and integrity review. Existing core and merged preview are implemented; remaining tiers are proposed requirements.

## Setup and first workflow

Stable Rust and Cargo. Run `cargo clippy --all-targets -- -D warnings` and `cargo test --all-targets`.

Open a trusted local GitLite repository with `Repository::open(path)` and call `repo.inspect_history(100)`. The report counts inspected first-parent commits and distinct blob IDs and indicates whether the history limit was reached. It validates traversed snapshots but does not enumerate other refs or garbage-collect objects. Limits are 1–1000 commits and 100000 unique blobs.

## Verification and troubleshooting

- Run README verification commands on the checked-out revision, where permitted.
- [Post-merge CI evidence](https://github.com/srikarreddy-dev/GitLite/actions/runs/48640433930) is historical, not a warranty.
- Use synthetic inputs. Report revision, environment, configuration and sanitized errors; never submit secrets.
- Do not infer safety or correctness from a missing finding or failed report.

## Edition specification

| Edition | Scope | Release requirement |
|---|---|---|
| Community | Existing documented core | Available; version and limitations in README |
| Pro | First-parent reachability inspection and JSON CLI; bounded all-ref inspection and storage diagnostics | Preview implemented; remaining features require documented API, positive and negative tests, clean-install verification and versioned outputs |
| Team | Shared repository review and branch policy configuration | Planned; demonstrate scope isolation, authorized collaboration, configuration history and conflict handling |
| Enterprise | Authenticated repository service, cryptographic integrity design, durable audit and independent security review | Planned; threat model, least privilege, recovery/retention tests, independent review and support terms |
| Commercial/OEM | Support, integration and separately negotiated add-ons | Not offered; ownership, dependency and written agreement review required |

## Security and operational boundaries

Educational FNV-1a identity, not a cryptographic hash or Git-compatible repository. Only trusted local repositories; single writer. No service-level agreement, hosted service or compliance certification is promised.

## Licensing and distribution

Existing MIT grants remain unchanged. Publicly released preview code is not proprietary or paywalled. Future paid offerings may provide support, managed services or separately developed add-ons after rights and dependency review. This guide sets no commercial terms, pricing, or entitlement service and grants no additional rights.

## Release checklist

- [ ] Confirm ownership and approved license/notices.
- [ ] Complete remaining Pro functionality with end-to-end tests.
- [ ] Complete Team and Enterprise isolation, governance and audit controls.
- [ ] Publish versioned artifacts, user/administrator guides and upgrade/rollback notes.
- [ ] Independently review release and document support/security contact arrangements.

## Repository inspection CLI preview

Build with `cargo build`, then run the resulting gitlite binary from a trusted GitLite repository: `gitlite inspect 100`. The optional limit is 1–1000, default 100. JSON includes schema_version, commits, unique_blobs and history_limit_reached; errors exit nonzero. The command never edits refs or removes objects. A truncated traversal is not an all-object integrity report.

## Versioned review profile (local collaboration preview)

Use `Repository::review_history(&InspectionPolicy { schema_version: 1, revision: 2, max_commits: 100, max_unique_blobs: 10000, require_complete: true })` (type in `gitlite::inspection`). An empty findings list means the first-parent report meets the configured limits. Completeness refers only to HEAD's first-parent traversal, not other refs or all objects. The operation is read-only; no garbage collection or authorization. Store the reviewed typed policy alongside its report.

## Audit evidence preview

Call `repo.inspection_evidence(&policy)` to export a bounded binary metadata record of the reviewed first-parent commit IDs, limits, counts and findings. Write bytes to a trusted local file and hash using `sha256sum evidence.bin` or an approved SHA-256 utility; retain the digest separately. Requires no concurrent writer. GitLite object IDs are noncryptographic, so this is not full cryptographic object verification or all-ref completeness. No new Rust dependency or embedded verifier.

## Release source inventory

Run `python3 tools/release_inventory.py > /tmp/source-inventory.json` from a clean repository root and `python3 tools/release_inventory.py --verify /tmp/source-inventory.json` against the same revision. CI tests the inventory tool and archives a bounded, deterministic manifest of tracked regular files, Git blob IDs and SHA-256 hashes of checkout bytes. Dirty tracked files and unsupported file types fail closed; untracked files are intentionally excluded. This requires a trusted checkout with no concurrent writer, and line-ending conversion can change hashes. It is a source inventory, not a dependency SBOM, signed provenance, reproducible binary build or security certification. Retain the manifest independently.

## Package verification

CI lists packaged files, runs `cargo package` with Cargo's default verification build enabled, and archives the `.crate` and SHA-256 checksum. No registry publication, version promotion or reproducible-build claim. The core remains dependency-free. Inspect the package contents before distribution.
