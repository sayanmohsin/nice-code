# Agent integration

The repository-local [`SKILL.md`](https://github.com/sayanmohsin/nice-code/blob/main/SKILL.md) is an optional routing layer for coding agents. The Rust engine performs the analysis; the skill supplies context and review guidance around its results.

1. Identify the changed area.
2. Load only its relevant pattern.
3. Run a changed-file check.
4. Use a baseline with `--new-only` when accepted findings should be hidden.
5. Pass only actionable findings to the agent.
6. Use `--explain CHECK_ID` when deeper guidance is needed.

```bash
nice-code --changed --format agent --project .
nice-code --changed --format agent --new-only --baseline .nice-code-baseline.json --project .
nice-code --changed --format agent --include-review --max-findings 20 --project .
```

The skill gives review guidance; it does not claim to prove architecture or correctness from text alone.
The CLI is still the execution interface. JSON and agent output are the
supported machine-facing formats; there is no MCP server or editor plugin yet.
CI runs the deterministic checker and native tools. See [CI](./ci.md) for
the optional design for a separate AI review job.

For each task, start with the project instructions and affected files. Load only the language,
framework, design, documentation, or engineering guidance relevant to the work, and expand when
investigation crosses a boundary. Detected profiles describe the project; they are not a request
to load every module. Use an explicit comparison base when reviewing a committed change, since a
clean working-tree scan can otherwise inspect no files. Include advisory findings when the task
calls for them and investigate them before reporting defects.

This routing is intended to reduce unnecessary context. The
[selective loading evaluation](./selective-loading-evaluation.md) found no
token savings in the pilot and could not establish equivalent review quality.
Token totals include repeated cached context and do not by themselves establish cost or causation.
For short guidance selected by area, use `nice-code context --areas security,api`.
See the [review cost benchmark](./review-cost-benchmark.md) for results and limits.

For a new repository, agents can begin with `nice-code advise --project .`.
The advisor reports detected ecosystems, the generic recommended skill, and missing
project guidance. `nice-code init --project .` previews setup files, while
`--apply` is required to create them. Existing design guidance is preserved.

When an agent changes product behavior, use the
[documentation governance guide](./documentation-governance.md) to update the
owning spec and maturity evidence. Run the project's documentation checks as
well as Nice Code's review.
