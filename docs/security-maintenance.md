# Security and source maintenance

Nice Code's source-backed patterns are review aids, not certification or a vulnerability scanner.
Run project-specific security tools and threat modeling as well as Nice Code.

## Source review

`sources/review-inventory.json` inventories URLs cited in the source index, knowledge registry,
skills, patterns, and knowledge Markdown. Each entry has a maintainer, last human review date (null
means unknown), and next review deadline. `npm run sources:check` validates metadata and coverage.
`npm run sources:review` reports overdue sources without network access. `npm run
sources:review:online` also checks links and tracked revisions; this command contacts external
websites and sends their servers a request from the caller's network. Network errors, rate limits,
and bot blocking need investigation and do not prove a link is broken.

The monthly workflow runs the online report. A successful HTTP response or matching revision does
not constitute a review. Awesome Design MD's default-branch commit is monitored against its recorded
baseline; other sources currently need human change review. A maintainer should review overdue or
changed guidance, evaluate applicability and licenses, update affected patterns and tests, record
the reviewed date and new deadline, and update a tracked revision only after review. Record conflicts
and reasons for accepted exceptions in the dated monthly audit. Do not copy whole external works.

## Vulnerability triage

The weekly OSV workflow scans the Rust, npm, and documentation lockfiles; Dependabot proposes
updates for those ecosystems and GitHub Actions. Review its pull requests and CI before merging.
Use `cargo audit --file engine/Cargo.lock`, `npm audit`, and `pnpm --dir docs audit` for additional
ecosystem coverage. These commands contact advisory services or registries. Treat a failed or stale
scan as unknown, not clean. Check affected versions, dependency paths, attack surface, and available
fixes; use the [CISA KEV catalog](https://www.cisa.gov/known-exploited-vulnerabilities-catalog)
to prioritize known exploitation. Document exceptions with rationale, owner, and a review date.
Do not upload private source code or secrets to advisory services.

## Release and skill updates

The launcher validates the downloaded engine against a checksum from the same GitHub release;
this detects corruption but is not independent authentication if the release is compromised.
Release builds now generate GitHub provenance attestations for each engine binary. For releases
that include attestations, independently verify a downloaded binary with:

```bash
gh attestation verify ./nice-code-engine-TARGET -R sayanmohsin/nice-code
```

Verification checks origin and build provenance, not whether the source or build is safe. The
launcher does not automatically verify attestations, and older releases may not have them. The
attestation workflow and real release verification must be tested on a subsequent authorized
release. Release publication remains a separate authorized action.

When bundled guidance changes, update its skill version and release Nice Code through the normal
reviewed process. Consumers install the new package, run `nice-code skills outdated --project .`,
then review and apply `nice-code skills update --project . --apply` where appropriate. This updates
the project's metadata lock; it does not fetch upstream guidance or edit project `DESIGN.md` files.
