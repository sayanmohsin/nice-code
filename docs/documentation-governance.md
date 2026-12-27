# Documentation governance

Keep product documentation aligned with implementation across each app in a
repository. Use a small set of authoritative documents and update them in the
same change as the behavior they describe.

## Choose the owning document

| Document                 | Responsibility                                      |
| ------------------------ | --------------------------------------------------- |
| Product overview         | Capabilities and product boundaries                 |
| Phase tracker or roadmap | Current maturity, evidence, blockers and next steps |
| Feature spec             | Detailed requirements and acceptance criteria       |
| Historical inventory     | Dated delivery records and earlier decisions        |

Reuse the project's existing paths. Link to the owning document from indexes
and keep private plans in the private repository. Separate local implementation,
verification, release, deployment and production evidence.

## Maintain the lifecycle

- Active plans name an owner, scope, status, evidence and next steps.
- Completed plans retain acceptance evidence and any remaining rollout gates.
- Superseded plans link to their replacement after unique decisions are consolidated.
- Archived records remain dated and clearly historical. Check incoming links
  before moving or removing a document.

## Apply the pattern in each app

1. Route agents through `AGENTS.md` to the product overview, tracker and relevant
   feature specs. Identify the app or package that owns each change.
2. Review affected documentation when behavior, contracts or maturity change.
   Update the tracker when the evidence changes and link to detailed evidence.
3. Run the repository's documentation checks alongside its native tests. Check
   internal links and referenced files, and validate identifiers and required
   metadata where the project defines them.
4. Review unreferenced or apparently stale plans and contradictory claims with
   their owners. Keep heuristic findings advisory until the error is confirmed.

Nice Code can complement these checks with its existing review workflow:

```bash
nice-code --changed --project . --include-review
```

Use project-owned validation for documentation links and metadata. Nice Code's
code findings do not establish that product claims are true or that a document
is obsolete. Confirm those claims against implementation and dated evidence.
Project rules and resources can provide additional context through
[project integration](./project-integration.md).

## Sources

The approach adapts the ownership, lifecycle, quality and access guidance in
[Docsio's documentation governance model](https://docsio.co/blog/documentation-governance).
[CodeRabbit's agent governance guide](https://www.coderabbit.ai/guides/ai-governance-coding-agents)
describes repository policy and verification, and
[GitHub's governance guidance](https://docs.github.com/en/enterprise-cloud@latest/admin/overview/establishing-a-governance-framework-for-your-enterprise)
covers review and required checks.
