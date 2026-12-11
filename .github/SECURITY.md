# Security Policy

## Supported versions

Kiseri is pre-1.0. Security fixes land in the latest release of each crate only.

## Reporting a vulnerability

Please do not open a public issue. Report it privately through GitHub's [private vulnerability reporting][report] (the "Report a vulnerability" button on the Security tab).

Include what is affected (the query builder, a dialect, a driver, the migrator, or the CLI), the crate version or commit, and the steps or a proof of concept. Once the report is confirmed, the fix is developed in a private fork and published with a [GitHub Security Advisory][advisories] that credits you, unless you prefer otherwise.

SQL injection through a value or an identifier passed to the builder is in scope. Raw SQL passed to `sql`, `raw`, or a `modify_*` escape hatch is the caller's responsibility, as it is in Kysely. The Postgres credentials in CI and `.env.example` are throwaway test values, not vulnerabilities.

[report]: https://github.com/riipandi/kiseri/security/advisories/new
[advisories]: https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/about-repository-security-advisories
