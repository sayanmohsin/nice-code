# Project guidance

Nice Code helps keep project rules and code aligned. Start by inspecting your
repository and selecting the templates that fit your existing documentation.

## Discover and initialize

```bash
nice-code guidance advise --project .
nice-code guidance catalog
nice-code guidance init --project . --select context,architecture --apply
```

Use `nice-code guidance init --checks` to preview suggested check settings.
Add `--apply` to create the configuration. Select and adjust checks before committing.

Initialization previews changes unless you pass `--apply`. Existing files
are preserved. Review recommendations and fill in project-specific details.
The catalog includes agent instructions, architecture, design, coding,
testing, security, release, contributing, decision records and an optional public
`llms.txt` index.

## Configure checks

Create `.nice-code/guidance.json` with the checks relevant to your project.
The default level is `review`. Set `error` to fail the command or `off` to
disable a check. Commit this file for repeatable local and CI runs.

```json
{
  "schemaVersion": 1,
  "checks": [
    {
      "id": "architecture",
      "type": "required-file",
      "path": "docs/architecture.md"
    },
    { "id": "links", "type": "markdown-links", "prefix": "docs" },
    {
      "id": "tests",
      "type": "required-script",
      "path": "package.json",
      "script": "test"
    },
    {
      "id": "ui",
      "type": "forbidden-import",
      "prefix": "apps",
      "specifier": "local-ui"
    }
  ]
}
```

Use `nice-code guidance check --project .` in CI. It returns 1 for configured
errors and 2 for invalid configuration. Link checks cover inline Markdown
links to local files outside fenced code. They skip URL schemes, fragments
and site-root links. Import checks scan source text for literal imports and
can require human review. Use `subpaths: true` to include package subpaths.
The checks do not prove architectural or visual correctness. Existing native
test, lint and security tools remain responsible for their own checks.

## Review with an agent

`nice-code guidance context --project .` emits project context, document
locations, findings and review instructions as JSON. Link the authoritative
documents from `NICE-CODE.md`. A coding agent can compare the diff with those
documents and cite the relevant rule and code location.

The optional Claude example in the package's `templates/claude-review.yml`
shows how to configure a GitHub Actions review. Configure credentials and
permissions in your repository. Choose triggers such as paths, labels or
manual dispatch. Review findings are advisory. Avoid sending sensitive
context and review Anthropic's action security guidance before enabling it.
See [Claude action security](https://github.com/anthropics/claude-code-action/blob/main/docs/security.md).

## Adopt incrementally

Compare findings with existing project scripts before removing any checks.
Use project paths for each app in a monorepo. Keep release evidence and
product-specific checks in the owning repository. Nice Code's templates
provide starting points and do not establish release or deployment status.
