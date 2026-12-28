# Agent review pilot results

## Decision

The pilot did not establish a reliable improvement from Nice Code. Keep the
current scope and investigate the few additional findings before expanding the
product. Both approaches found important defects, often the same ones. Nice
Code used more tokens and took slightly longer at the median.

## Method

We reviewed 12 historical changes, four each from Arqen, Open Envault and
GoodOne. Each snapshot contains the parent and changed tree as two local commits.
The original commit IDs are the case IDs below. We used fresh Codex CLI sessions
with GPT-6 Luna, high reasoning effort, read-only execution, no subagents and a
240 second limit per review. Both arms received the same review prompt and
project instructions. The guided arm also received the Nice Code skill location
and a changed-file scan with an explicit base. Review order alternated by case.
The reviews used the change as a proxy for the task because original task
descriptions were not supplied.

All 24 sessions completed successfully. This was a small exploratory comparison
with one run per arm per case. The Open Envault instructions already mentioned
Nice Code and one baseline review ran the scanner. We treat all four of those
cases as potentially contaminated and use the other eight for the cleaner
comparison. The local snapshots lack the original repository history. Read-only
execution also prevented some builds and tests. Review findings were compared
by the session operator, without a blind independent adjudicator. We have not
established a complete set of real defects or measured recall or precision.

## Measurements

| Measure                                          | Ordinary review | Nice Code review |
| ------------------------------------------------ | --------------: | ---------------: |
| Median time, all 12                              |         89.12 s |          94.43 s |
| Median time, 8 without known instruction overlap |         90.24 s |          94.43 s |
| Input tokens, all 12                             |       7,295,630 |       10,597,587 |
| Cached input tokens, all 12                      |       6,665,010 |        9,905,774 |
| Output tokens, all 12                            |          41,198 |           49,265 |

Times are wall time per CLI session and exclude the initial Nice Code scan.
Token counts come from Codex completion events and include cached input.
Actual billing was unavailable. The guided arm used about 45% more input
tokens across all cases, with substantial caching in both arms. The local
deterministic scans produced three advisory async findings and no blocking
findings. A clean scan does not demonstrate correctness or security.

## Case comparison

The table groups related findings by underlying behavior. Additional findings
are candidates from the review outputs, not independently confirmed defects.
Some may be pre-existing, speculative, or depend on an unavailable dependency.
Shared findings are summarized to make the overlap visible.

| Case                 | Shared findings                                                                                         | Additional ordinary findings                                                     | Additional guided findings                                            |
| -------------------- | ------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| Arqen 2d6bcc2        | Keyed retries, URL validation, search scope and bounds, cache invalidation                              | Cross-tenant field validation concern                                            | Persistent queue replay concern, exact dependency behavior unverified |
| Arqen 3715c3b        | Public struct compatibility, CLI documentation                                                          | None identified                                                                  | Migration source backend selection, requires runtime verification     |
| Arqen 976ceb6        | Shutdown descendants, terminal process groups, missing scanner dependency                               | Predictable test directory concern                                               | Bash 3.2 empty-array failure                                          |
| Arqen ada2d1e        | Query redaction, logging configuration, readiness docs                                                  | Application routes bypass logging                                                | Missing script referenced by docs                                     |
| GoodOne 74d4fba      | Cross-list authorization, deletion cleanup, voting and identity issues                                  | Invite rotation race, removed members rejoining, navigation and Watch Night gaps | Partial event creation after a failed candidate write                 |
| GoodOne c6b8dc1      | Save errors and sign-in form                                                                            | Guest migration errors and invite error handling                                 | Deleted candidates retain votes                                       |
| GoodOne 2903d04      | Search IDs, concurrent additions, stale search responses                                                | None identified                                                                  | None identified                                                       |
| GoodOne 601a94d      | Default admin signing key, blocking password verification, token revocation                             | None identified                                                                  | None identified                                                       |
| Open Envault c290917 | Key permissions, plaintext editing, reserved suffix, multiline values, key paths and invalid recipients | None identified                                                                  | YAML metadata loss and setup instructions                             |
| Open Envault 6f3e47f | Plaintext suffix, multiline values, invalid schemas, exit codes                                         | Merge behavior, signal forwarding, doctor validation                             | Empty fingerprint pepper and key lookup                               |
| Open Envault 0f96a97 | No actionable findings                                                                                  | None                                                                             | None                                                                  |
| Open Envault f827461 | Release lockfile bypass                                                                                 | None                                                                             | None                                                                  |

The last four rows have the instruction overlap described above. Some guided
reviews also reran a working-tree scan after receiving the explicit diff scan.
That rerun could report zero files because the snapshot was clean. It should
not be interpreted as coverage of the commit.

## Evidence and limits

The Bash 3.2 issue was reproduced locally with `/bin/bash -uc` using an empty
array and the script's expansion. The GoodOne event creation path writes an
event before awaiting individual candidate additions without recovery. A failed
addition can leave the event partially populated. These are two source-supported
guided-only candidates in the cleaner set. The partial event issue needs a
product decision about intended behavior. The queue replay and migration
claims require the exact dependency version and runtime tests before counting
them as confirmed. Other findings have not received complete independent
validation. In particular, the ordinary review identified risks that the guided
review missed, including the Arqen application logging boundary and GoodOne
invite behavior.

The pilot does not meet the plan's threshold of three independently confirmed
additional issues across two projects. It also cannot prove equivalence. A
follow-up should use fresh cases, remove instruction overlap through case
selection, provide actual task descriptions, and have a separate reviewer
adjudicate findings against tests or concrete code paths. Track false positives
and unique confirmed findings before deciding whether to add detectors.

## Records

Private snapshots, exact revisions, prompts used by the runner, raw session
events, findings and timing records are in `/private/tmp/nice-review-pilot`.
The runner is `/private/tmp/nice-review-run.py` and the local scan script is
`/private/tmp/nice-review-local.py`. These temporary files contain source code
and may be removed by the operating system. Preserve them in an approved
private location if needed for a later audit.
