# Security and secrets

## Problem

Generated code can move secrets into client bundles, logs, source files, tests, or error responses,
or can trust input at a boundary without validating authorization and invariants.

## Pattern

Keep secrets server-side, validate at boundaries, authorize before access, minimize collected data,
and make redaction the default. Treat user-controlled identifiers, URLs, paths, and serialized
objects as untrusted input.

- Enforce authorization on every server-side operation and deny access by default.
- Use parameterized queries and context-aware output encoding; validate URLs and file paths before use.
- Use maintained authentication and cryptography libraries, least-privilege credentials, and secure defaults.
- Inventory dependencies, review advisories and patch affected versions; prioritize known exploitation,
  exposure, and impact. An advisory is not proof that a particular application is exploitable.
- Log security-relevant failures without secrets, limit error detail returned to clients, and review
  security-sensitive design and exceptional paths with an explicit threat model.
- For post-quantum migration, inventory public-key cryptography in TLS, certificates, signatures,
  key management, and backups. Prioritize data requiring long-term confidentiality, and track
  provider and library support, interoperability, and key rotation. Use maintained implementations.

## Avoid

- Logging tokens, passwords, authorization headers, or full private payloads.
- Embedding server credentials in frontend configuration.
- Treating authentication as authorization.
- Relying on client validation for a server-side invariant.

## Example

```ts
const apiKey = process.env.API_KEY;
if (!apiKey) throw new Error("API key is not configured");
```

## Enforcement

- Automated: scan changed files for common secret names and secret-bearing log expressions.
- Agent review: inspect trust boundaries, authorization, data minimization, and error disclosure.
- Human decision: define threat model, retention, and incident response.
- Post-quantum readiness requires contextual review; the presence of RSA or elliptic-curve
  cryptography alone is not evidence of an immediately exploitable vulnerability.
- Automated findings are indicators, not proof of vulnerability or comprehensive security coverage.
  Use dependency scanners, secret scanning, and application-specific security tests alongside review.

## Exceptions

Fixtures may contain clearly synthetic values, but must use unmistakable placeholders.

## Sources

- [AWS Well-Architected security](https://docs.aws.amazon.com/wellarchitected/latest/framework/security.html)
- [Cloudflare Workers documentation](https://developers.cloudflare.com/workers/)
- [OWASP Top 10:2025](https://owasp.org/projects/top-ten/)
- [NIST Secure Software Development Framework](https://csrc.nist.gov/Projects/SSDF)
- [NIST post-quantum transition guidance](https://csrc.nist.gov/pubs/ir/8547/final)
