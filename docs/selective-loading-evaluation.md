# Selective loading evaluation

Selective loading did not reduce token usage in this follow-up. Review quality
varied between versions, so the trial cannot establish that quality was preserved.

## Method

We ran 24 fresh Codex CLI sessions across the same 12 historical snapshots used
in the [first pilot](agent-review-pilot-results.md). Both versions received the
same review prompt and changed-file scan output. The original skill came from
the repository's committed revision `ee41cae`. The selective skill came from
the working tree. The model was GPT-6 Luna with high reasoning effort, a
240-second limit and read-only execution. Order alternated by case. All 24
sessions completed. The same four Open Envault cases still have existing Nice
Code instructions, which limits the comparison.

The trial reused cases and ran each version once per case. Findings were compared
by the session operator using source inspection and review outputs. There was
no independent blind adjudication or complete set of known defects. The results
are exploratory and cannot establish equivalent review quality.

## Usage

| Measure               | Original skill | Selective skill | Change |
| --------------------- | -------------: | --------------: | -----: |
| Input tokens          |      9,667,920 |      10,300,393 |  +6.5% |
| Cached input tokens   |      9,009,933 |       9,613,993 |  +6.7% |
| Uncached input tokens |        657,987 |         686,400 |  +4.3% |
| Output tokens         |         48,490 |          51,971 |  +7.2% |
| Median session time   |       100.74 s |         97.43 s |  -3.3% |

Counts come from Codex completion events. Uncached input is total input minus
cached input. Actual billed cost was unavailable. Cache behavior, model choices,
and concurrent execution can affect these measurements. Scan time is excluded
from session time.

## Review quality

Both versions found important issues including the GoodOne cross-list
authorization bypass and the Arqen credential logging leak. On Arqen
`ada2d1e`, the original review also reported the missing application-route
logging coverage, while the selective review reported formatting failure.
On GoodOne `74d4fba`, selective review reported a possible CORS failure that
the original missed. On Arqen `3715c3b`, the versions reported different
storage concerns that still need dependency-specific validation.

These differences illustrate variation between individual runs. They cannot
be attributed to loading policy from this sample. No verified precision or
recall estimate is available.

## Recommendation

Keep selective routing as a simple instruction for now, with the measured
increase disclosed. To test actual savings, consider explicitly supplying a
short task-specific excerpt and limiting routine tool output while allowing
the agent to expand context when needed. Compare that version on fresh cases
with repeated runs and independent finding adjudication before claiming savings
or unchanged quality.

Private raw events, findings and timing records are in
`/private/tmp/nice-selective-results`. The runner is
`/private/tmp/nice-selective-eval.py`. These temporary artifacts contain source
context and may be removed by the operating system.
