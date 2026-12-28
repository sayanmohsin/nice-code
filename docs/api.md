# API reference

Nice Code exposes a CLI and machine-readable scan reports. The Node launcher
also provides a small JavaScript helper for selecting review guidance. There is
no hosted HTTP API or built-in model endpoint.

## Review context command

```bash
nice-code context --areas security,api
nice-code context --areas persistence,async --report nice-code-report.json
```

The Node launcher handles `context`. Direct Rust engine binaries do not
provide this subcommand. Supply comma-separated area names without spaces.
Supported areas are `security`, `api`, `persistence`, `async`, `logging`,
`performance`, and `maintainability`. Repeated names appear once in the output.

The command prints plain text. If `--report` is provided, it reads a Nice Code
JSON scan report and appends up to five findings with status `FAIL`, `WARN` or
`REVIEW`. Findings retain report order. Inspect the full report when more
findings may be relevant. The command does not run a scan or invoke a model.
Unknown areas, unreadable files and invalid JSON cause the command to fail.

## JavaScript helper

The launcher package includes `scripts/review-context.mjs`. Its named export
`reviewContext(areas, findings = [])` returns the same text synchronously.
Pass an array of area names and, optionally, the report's `findings` array.

```js
import { reviewContext } from "@sayanmohsin/nice-code/scripts/review-context.mjs";

const text = reviewContext(
  ["security", "api"],
  [
    {
      id: "AP-LOG-001",
      file: "src/login.ts",
      line: 12,
      message: "Log expression may expose a credential.",
      status: "FAIL",
    },
  ],
);
```

The helper throws for unknown areas. It selects findings by status and limits
them to five. It does not validate the entire report or establish that a
finding is a real defect. The module is shipped as a package subpath.

## Scan report

```bash
nice-code --changed --format json --project . > nice-code-report.json
nice-code --base <commit> --format json --project . > nice-code-report.json
```

The JSON report includes the following fields.

| Field                        | Meaning                                        |
| ---------------------------- | ---------------------------------------------- |
| `schemaVersion`              | Report schema version                          |
| `checkerVersion`             | Engine version                                 |
| `project`, `mode`            | Project path and scan mode                     |
| `comparison`                 | Comparison source and resolved base and target |
| `activeProfiles`, `detected` | Selected profiles and detected ecosystems      |
| `filesScanned`               | Supported files included in the scan           |
| `projectResources`           | Discovered project context resources           |
| `findings`, `customFindings` | Findings and project custom findings           |
| `nativeTools`                | Native tool commands, status and output        |
| `summary`, `exit`            | Counts and exit decision                       |

Each finding contains `id`, `title`, `category`, `severity`, `status`,
`file`, `line`, `message`, `fileClass` and `source`. Status values include
`FAIL`, `WARN` and `REVIEW`. Use the process exit code for CI decisions.
A blocked scan may return exit code 1 while still writing a valid report.
See [CLI](./cli.md), [output formats](./output-formats.md) and [CI](./ci.md)
for scan options and comparison behavior.

## Benchmark tools

The repository's benchmark scripts are development tools. They run Codex
sessions and record findings, usage and estimated costs. See the
[review cost benchmark](./review-cost-benchmark.md) for commands, rate
configuration, adjudication and measured results.
