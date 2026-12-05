# Nice Code security review: 2026-12-04

The review covered the engine and CLI entry points, package launcher, release workflow, dependency
lockfiles, and existing security guidance. It was a targeted review, not a penetration test.

- RustSec `cargo audit` reported no known vulnerabilities in the 57 locked Rust dependencies.
- Root `npm audit` reported no vulnerabilities; the root package has no npm dependencies.
- The documentation `pnpm audit` initially reported seven advisories, including high-severity
  `source-map-js` and Vite advisories. Updating the lockfile and Vite override resolved the reported
  advisories; the repeat audit reported no known vulnerabilities.
- The launcher compares binaries against a checksum obtained from the same release. This detects
  accidental corruption, but a compromised release can replace both. Independent signing or
  provenance verification remains future work.
- Release workflow actions use mutable version tags, and Bun and Rust toolchains track latest or
  stable versions. Review pinning and upgrade cadence as part of supply-chain hardening.
- VitePress emits Rolldown plugin compatibility warnings during the documentation build, which
  completes successfully. Review compatibility when upgrading VitePress or Vite.
- The source inventory includes 29 references without a documented human review date. The online
  report also returned unsuccessful HTTP responses for some sources, including 403, 404 and 503;
  these require individual investigation and may include access blocking or transient failures.

## Follow-up review

- Changed-file discovery followed symlinks outside the scanned project. It now resolves candidate
  paths before reading and excludes paths outside the canonical project root. A regression test
  covers external symlinks and ordinary files. This check does not protect against concurrent changes
  to the filesystem between path resolution and reading; scan untrusted projects in isolation.
- `--ci` intentionally executes native project tools, including project-provided Maven and Gradle
  wrappers; do not enable it for an untrusted checkout outside an isolated environment. Project
  configuration and the optional cache should likewise be treated as untrusted input.
- Workflow actions and the OSV reusable workflow are pinned to upstream commit IDs. Release build
  jobs produce provenance attestations; a real release is still required to validate publication
  and independent verification. Checksums alone remain insufficient to authenticate a release.
- The four AWS, Microsoft Rust, and SLF4J links that failed with 404 or network errors were replaced
  with relevant official sources. The Netflix reference returned HTTP 403 and remains unverified;
  Nice Code maintainers should investigate at the next monthly review. The 29 sources without a
  documented human review date remain overdue and must not be marked reviewed based on link checks.
- On 2026-12-04, GitHub reported private vulnerability reporting and Dependabot security updates
  disabled, with secret scanning and push protection enabled. The repository contains local
  Dependabot version-update and OSV workflow configuration, which has not yet run on GitHub.
  Nice Code maintainers should enable a private reporting route and review repository settings;
  this change does not modify remote settings.
- Follow-up owner: Nice Code maintainers. Review the reporting route, the 29 overdue sources,
  the Netflix 403, attestation verification, and documentation build warnings by 2027-01-04.

Run the scheduled review and vulnerability workflows after changes land. Review advisories for
affected usage and do not infer that a clean dependency audit proves the software is secure.
