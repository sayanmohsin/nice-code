---
name: nice-code
description: Source-backed engineering guardrails for reviewing AI-generated code, especially logging, errors, async work, state, persistence, security, testing, performance, APIs, and reliability.
version: 0.5.0 # x-release-please-version
license: MIT
---

# Nice Code

Use this skill when writing or reviewing code where correctness depends on engineering judgment,
not only formatting or compiler feedback.

## Routing

Identify the current task and the affected files first. In a polyglot project, load language or
framework guidance for the parts being changed or investigated, rather than every detected profile.
Load additional guidance when the task crosses a boundary or the first pass reveals a relevant risk.
Use `nice-code advise --project .` when detection details are needed.
For routine reviews, start with `nice-code context --areas security,api` using only the areas
relevant to the task. When no guidance adds context, review directly from the project instructions.
Expand to the linked patterns when investigation requires them. Include scan findings with
`--report` when available.

Read project instructions and the relevant project-owned rules. For documentation changes, consult
the [documentation governance guide](https://sayanmohsin.github.io/nice-code/documentation-governance)
when documentation ownership or lifecycle is relevant. For UI
work, consult the project's `DESIGN.md` and the relevant design or web guidance. Preserve necessary
context even when it spans multiple languages or areas.

Read only the relevant pattern before making a recommendation:

- Logging or telemetry: `patterns/logging-and-observability.md`
- Branches and business conditions: `patterns/conditions-and-control-flow.md`
- Async work or concurrency: `patterns/async-and-concurrency.md`
- Errors and failure boundaries: `patterns/error-handling.md`
- APIs, schemas, or trust boundaries: `patterns/api-boundaries.md`
- State ownership or data flow: `patterns/state-and-data-flow.md`
- Storage, migrations, or durability: `patterns/persistence-and-data-integrity.md`
- Tests or verification: `patterns/testing-and-verification.md`
- Credentials, authorization, or privacy: `patterns/security-and-secrets.md`
- Performance claims or optimization: `patterns/performance-measurement.md`
- Availability, deployment, or recovery: `patterns/reliability-and-operations.md`
- React or UI behavior: `patterns/react-and-ui.md`
- AI-generated change review: `patterns/code-review-and-ai.md`
- Java or Spring Boot: `patterns/java-and-spring-boot.md`, `patterns/java-logging-and-coding-standards.md`, and the generic `nice-code` skill modules
- Public Java company practices: `patterns/java-company-practices.md`; use it as corroborating evidence, not a copied company blueprint

## Review discipline

1. Identify the behavior and failure mode being protected.
2. Check whether an existing compiler, formatter, linter, or framework tool already covers it.
3. Apply the source-backed pattern only where it adds judgment.
4. State evidence, uncertainty, exceptions, and validation performed.
5. Do not claim an architecture or performance property from text inspection alone.

The full source registry is in `sources/index.md`. The executable checker is
`scripts/nice-code.mjs`; use changed-file mode by default and `--all` for an explicit deeper scan. The launcher uses Node.js and does not require Bun.

The Nice Code repository's maintainer knowledge checks are separate from consumer scans. Project
teams may attach `.nice-code/checks.json`, `.nice-code/rules/*.md`, and advisory resources; see
`docs/knowledge.md` for the project-owned resource contract.
