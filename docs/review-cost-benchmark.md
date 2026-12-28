# Review cost benchmark

Nice Code can supply a short set of review instructions for selected areas.
The benchmark compares ordinary Codex review, the current skill and scan,
compact guidance and filtered scan findings, and an optional low effort
version of compact review.

## Run the benchmark

Build the local engine and make sure the Codex CLI is authenticated. Running
the benchmark sends the synthetic fixtures and guidance to the configured model
provider and consumes model usage.

```bash
cargo build --manifest-path engine/Cargo.toml
node --test scripts/review-benchmark-cases.test.mjs scripts/review-context.test.mjs
npm run review:benchmark -- --split dev --out /tmp/nice-dev --rates scripts/review-benchmark-rates.json
npm run review:benchmark -- --split final --repeats 3 --economy --out /tmp/nice-final --rates scripts/review-benchmark-rates.json
node scripts/review-benchmark-score.mjs /tmp/nice-final --packet
node scripts/review-benchmark-judge.mjs /tmp/nice-final
```

The runner defaults to `gpt-6-luna`. Use `--model`, `--codex` and
`--engine` to select other local executables or models. Supply matching rates
when estimating cost. The benchmark rotates review order and uses fresh
sessions. Every arm receives the same task, code and available contract context.
The current arm receives a frozen copy of the skill and selected pattern documents with
the scan summary. Compact arms receive short instructions and up to five
findings. Areas are supplied by the fixture, so routing accuracy is outside
this experiment. The economy arm also changes reasoning effort from high to low.

The packet hides arm names. Review findings against the task and executable
behavior tests, then write `judgments.json` with each packet key mapped to
an array of issue IDs, `false`, or `unverified` in finding order. The separate
model judge writes `judge.json` as a second opinion. Record disagreements and
resolve them against the code and tests before scoring.

```bash
node scripts/review-benchmark-score.mjs /tmp/nice-final
```

Scores count distinct known issues per review. The report includes misses per
issue, false positives, unverified findings, precision, recall, median time,
and estimated cost per confirmed finding. Precision excludes unverified findings.
Unknown findings require investigation. Failed reviews are reported separately.
Cost estimates use input minus cached input, cached input and output at the
rates in the supplied file. They exclude judge usage and are separate from
actual subscription or API billing. The example rates use
[OpenAI API pricing](https://developers.openai.com/api/docs/pricing) for
GPT-6 Luna Standard short context as recorded on 2026-12-27. Refresh rates
when pricing changes.

## Results

The held-out, validation and final sets each contained four synthetic changes,
three with a known defect and one clean control. Each approach ran three times
per change. The following table shows the final set only.

| Approach | Input tokens | Uncached input | Confirmed | Missed | False positives | Estimated review cost |
| -------- | -----------: | -------------: | --------: | -----: | --------------: | --------------------: |
| Normal   |      148,689 |         18,385 |         9 |      0 |               0 |             $0.003676 |
| Current  |      167,154 |         52,722 |         9 |      0 |               0 |             $0.006989 |
| Compact  |      148,106 |         19,850 |         9 |      0 |               0 |             $0.003851 |
| Economy  |      152,046 |         96,110 |         9 |      0 |               0 |             $0.010621 |

Compact review used 11.4% fewer input tokens than the current workflow on the
final set. It found all three seeded issues in each repeat. Its estimated
review cost was lower on the final set, but higher on the preceding validation
set. Economy did not improve cost in the final set. Cache hits varied
substantially between runs. The model judge and operator agreed on the
final and validation finding labels. Tests verify the seeded behaviors.
The judge was a separate model session and the operator also authored the cases.

Across the three repeated sets, compact used about 10.6% fewer input tokens
and 18.6% less estimated review cost than current. Normal review had lower
aggregate estimated cost than compact. These are small synthetic cases with
repeated observations of the same defects. They cannot establish equivalent
quality or reliable savings on real repositories. Judge costs are excluded.

Each approach found 27 of 27 issue opportunities across those sets. Estimated
cost per confirmed finding was $0.000441 for normal review, $0.000565 for
current and $0.000460 for compact. Start with ordinary review for simple
changes and add compact guidance where project rules or scan findings warrant
it. The low effort option needs more evidence before wider use.

The development run informed the compact instructions. The held-out,
validation and final sets were evaluated without tuning their issue-specific
guidance after seeing results.

Versioned run records and judgments are in
`benchmarks/review-results/`. The development run used the earlier compact
scan summary before empty summaries were removed. The final set also tested
low reasoning effort. The first interrupted held-out attempt is excluded
because the runner failed before completing the comparison.

## Using compact guidance

For an agent reviewing a security-sensitive API change, request only the areas
needed for that change.

```bash
nice-code context --areas security,api
nice-code context --areas persistence,async --report nice-code-report.json
```

Create the report with `nice-code --changed --format json` or use an explicit
comparison base for committed changes. The context command includes up to five
actionable findings from the report. Inspect the full report when findings are
truncated or additional context is needed. Project instructions and security
boundaries still apply.

Use compact context as an option for scoped reviews. For consequential changes,
allow the agent to inspect relevant code and expand guidance. Before adopting
it as the default, evaluate fresh real changes with independent reviewers,
especially changes with multiple interacting defects and realistic tool output.
