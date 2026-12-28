# Agent review: focus and evaluation plan

Status: exploratory pilot completed. See the
[pilot results](agent-review-pilot-results.md) for findings and limitations.

## Decision to make

Should Nice Code focus on helping coding agents review a change with relevant
project context, existing tools, and evidence? Compare that workflow with a
competent ordinary agent review before adding a broader framework or more
detectors.

The intended user is a developer accepting an agent-assisted change. The first
use case is a read-only review of a concrete diff, producing actionable findings
and a short account of what was checked and what remains uncertain.

## Scope and existing foundation

Reuse the existing `SKILL.md`, relevant patterns, agent output, changed-file
scan, project resources, and native tooling. The skill and patterns guide agent
judgment; the engine's limited deterministic checks are not comprehensive
analysis of security, correctness, or architecture. Preserve that distinction
in all results.

Do not build a new platform, MCP server, extensive rule catalog, or security
scanner for this experiment. Do not require adopting a particular agent or
rewriting existing `AGENTS.md` files. Code smells count only when a reviewer
can explain a concrete consequence; style preferences alone are not findings.

## Phase 1: freeze the comparison

1. Select 12 real, reviewable changes across at least three available projects,
   aiming for a mix of API/auth boundaries, persistence or jobs, ordinary
   application changes, and low-risk changes. Include changes with and without
   known issues. Use immutable base and head commits or saved patches. Record
   selection criteria before seeing the trial reviews; do not choose only cases
   where Nice Code is expected to help. If 12 suitable changes are unavailable,
   record the shortfall and treat the results as exploratory.
2. Record the task or PR description, project instructions, relevant test
   commands, and any known follow-up fixes for each change. Exclude unrelated
   worktree changes. Avoid recording source code or sensitive findings in a
   public artifact without the project owner's authorization.
3. Fix the agent/model version, tool access, time or token budget, environment,
   and report format for both arms. Use fresh sessions and identical repository
   snapshots. Both arms can read the same project instructions and run the same
   native tools. Neither sees the other review or known follow-up fixes. Record
   model nondeterminism and any deviations.
4. Freeze the prompts and Nice Code version before trial reviews. Alternate
   which arm runs first across cases; ideally use a concealed random assignment.
   Keep the trial outputs separate until both reviews of each change are done.

### Baseline prompt

> Review this change against the task and project instructions. Find actionable
> correctness, security, compatibility, data-integrity, and operational risks.
> Inspect relevant context and run appropriate available checks within the
> agreed budget. For each finding provide location, consequence, and evidence;
> distinguish uncertainty from a demonstrated issue. State checks run and
> important gaps. Do not modify files.

### Nice Code prompt

Use the same baseline prompt, followed by:

> Use the Nice Code skill and relevant patterns, project resources, and
> changed-file findings to guide the review. Investigate tool findings in
> context; do not report them as defects without supporting evidence. State
> what Nice Code contributed and any setup or tool failures.

Provide Nice Code to this arm through a pinned local checkout or installed
version; record the exact revision and command used. Pass an explicit comparison
base where needed and confirm the actual files reviewed. The baseline does not
load Nice Code guidance or run its engine. Both arms still follow the project's
existing instructions. If those instructions already require Nice Code, choose
another case or disclose and handle the contamination before running either arm.

## Phase 2: run and adjudicate

1. Capture each arm's findings, evidence, commands and results, elapsed time,
   token or monetary usage where available, setup effort, and failures. Record
   actual measurements, not estimated costs presented as facts. Do not allow
   the reviewer to fix the change during the trial.
2. Merge equivalent findings by underlying issue and location. A reviewer who
   did not conduct the agent runs should assess anonymized findings without
   knowing the arm where practical. If that is not possible, disclose who
   adjudicated and the resulting bias.
3. Classify each finding as confirmed actionable, plausible but unverified,
   false positive, or duplicate. Record evidence: a reproducer, test, contract,
   concrete code path, or documented rationale. Record material impact and
   whether the finding was already caught by a native tool. Do not count
   unverified concerns as confirmed or absence of a report as proof of safety.
4. Compare confirmed findings unique to each arm, findings caught by both,
   false positives, and time and cost per review. Record whether Nice Code's
   unique findings came from a deterministic rule, a pattern, project context,
   or the agent's own investigation. Follow-up fixes and independent tests can
   supply known issues, but they are not necessarily a complete answer key;
   calculate recall only where a credible independently established set exists.
5. Preserve per-case records and a concise aggregate report. Use a private
   location for sensitive evidence. The report must say when setup failed,
   tools were unavailable, review budgets differed, or either arm could not
   complete a case. Do not silently discard inconvenient results.

## Phase 3: decide and follow through

Use these initial decision rules, agreed before running the trial:

- **Continue a focused pilot** if Nice Code identifies at least three distinct,
  confirmed actionable issues missed by baseline across at least two projects,
  while confirmed findings are at least half of its non-duplicate findings and
  median elapsed review time is no more than twice baseline. Also review any
  serious issues missed by Nice Code and caught by baseline.
- **Narrow and retest** if it provides useful unique findings but misses one of
  those thresholds, or if the evidence points to a particular pattern or check
  as the only useful part. Make one targeted change, freeze it, and use new
  cases for a follow-up comparison.
- **Do not expand the product yet** if it adds no confirmed unique issues, or
  its extra findings are mostly noise. Keep useful guidance as an optional
  skill and reassess whether maintaining the engine is justified.

These are practical pilot gates, not statistical proof. A 12-change sample is
small, and findings depend on the selected changes, model, and reviewer. Report
raw counts and individual cases alongside any percentages; do not generalize
to security coverage or defect rates. A serious regression, privacy issue, or
unsafe recommendation warrants investigation regardless of aggregate results.

## Deliverables

- A private or suitably redacted case manifest with base/head revisions, arm
  order, prompts, environment, and known limitations.
- Two independent review records per case and an adjudication table linking
  findings to evidence and classification.
- A short comparison report with counts, time and cost where measured,
  qualitative examples, limitations, and the decision taken.
- Only if the pilot supports it: an implementation proposal for the smallest
  changes to the existing skill, patterns, CLI, or documentation that address
  demonstrated gaps. Validate those changes on fresh cases rather than tuning
  to the pilot.

Suggested per-finding fields: case ID, anonymous arm, location, description,
impact, evidence, classification, duplicate group, native-tool overlap, and
Nice Code contribution where identifiable. Suggested per-case fields: project,
base/head, task description reference, risk area, review order, revision and
tool versions, budget, time, commands, failures, and adjudication notes.
