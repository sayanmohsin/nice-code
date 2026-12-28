---
name: nice-code
description: Generic source-backed engineering guidance routed by Nice Code's detected languages and frameworks.
version: 0.3.2
license: MIT
---

# Nice Code

Use Nice Code as a generic engineering skill. Identify the task and affected files, then load the
project's relevant rules and the language, framework, and general guidance needed for that work.
Consult additional modules when a change crosses boundaries or investigation reveals a relevant risk.

Detection is additive: a polyglot repository may activate several profiles. A detected profile does
not by itself require loading its module for every task.

## Routing

- General engineering: `knowledge/general/engineering.md`
- Security and secrets: `patterns/security-and-secrets.md` for security-sensitive work
- Java: `skills/nice-code/languages/java.md`
- TypeScript and JavaScript: `skills/nice-code/languages/typescript.md`
- Rust: `skills/nice-code/languages/rust.md`
- Go: `skills/nice-code/languages/go.md`
- Dart: `skills/nice-code/languages/dart.md`
- Spring Boot: `skills/nice-code/frameworks/spring-boot.md`
- React: `skills/nice-code/frameworks/react.md`

Use only relevant modules. The Rust engine remains responsible for deterministic findings; this
skill supplies source-backed review guidance and context.

For routine reviews, use `nice-code context --areas security,api` with the areas relevant to the
task. Expand to full modules when investigation needs more context. For simple changes, review
from project instructions directly when additional guidance would add little.

For UI work, consult the project's `DESIGN.md` and relevant design guidance. For documentation
ownership or lifecycle work, consult the [documentation governance guide](https://sayanmohsin.github.io/nice-code/documentation-governance).
Read additional project context when needed to understand behavior and verify the change.

## Project rules

Project teams can add `.nice-code/rules/*.md` or `.nice-code/checks.json`. Only explicit rule
declarations become executable. Ordinary Markdown is advisory and is never guessed into a rule.

Use the rule authoring helper instead of hand-writing error-prone JSON:

```bash
nice-code rules init --project .
nice-code rules validate --project .
nice-code rules compile --project . --apply
```

It validates namespaced IDs, matchers, scopes, severities, and messages before compiling explicit
Markdown checks into `.nice-code/checks.json`. It never executes arbitrary commands or silently
overwrites an existing JSON rule file.

Run `nice-code --changed --project .` locally and `nice-code --changed --ci --format sarif --project .`
in CI. Pair it with the project's compiler, formatter, dependency, and test tooling.
