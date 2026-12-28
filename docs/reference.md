# Quick reference

| Need            | Command                                                               |
| --------------- | --------------------------------------------------------------------- |
| Changed files   | `nice-code --changed --project .`                                     |
| Full scan       | `nice-code --all --project .`                                         |
| Agent output    | `nice-code --changed --agent --project .`                             |
| Include review  | `nice-code --all --agent --include-review --project .`                |
| Limit output    | `nice-code --all --max-findings 20 --project .`                       |
| New findings    | `nice-code --changed --new-only --baseline baseline.json --project .` |
| Explain a check | `nice-code --explain AP-LOG-001`                                      |
| CI SARIF        | `nice-code --changed --ci --format sarif --project .`                 |
| Review context  | `nice-code context --areas security,api`                              |

See the [API reference](./api.md) for the context helper and JSON report fields.
The [review cost benchmark](./review-cost-benchmark.md) covers usage and quality measurements.

The machine-readable report remains the source for automation; terminal output is a view of that report.
