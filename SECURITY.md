# Security policy

PHO Typeset is a local-first desktop editor and CLI prototype. It runs the TeX distribution or
`typst` you already have as separate programs, and it can optionally download official Typst /
TinyTeX / biber releases after you confirm. It has no server and no account.

## Reporting a vulnerability

Report privately through GitHub Security Advisories:
<https://github.com/pho-suite/typeset/security/advisories/new>

Do not open a public issue for a vulnerability. Please include:

- the affected version or commit (a `vX.Y.Z-preview.N` tag or the commit hash),
- the operating system and whether you used the desktop app, the CLI or the MCP server,
- exact steps or a minimal project/command that reproduces it,
- the impact you expect (data loss, path escape, command execution, secret exposure, ...).

Targets are best-effort, not a contract: acknowledgement within 72 hours and a fix or mitigation in
a preview release within 30 days when the report is confirmed. Please allow that time before
publishing.

## Supported versions

Only the latest published release preview and the current `main` branch receive fixes. Older
preview tags are not patched.

## In scope

- Path containment or data loss bugs in project, recovery, history, comments/snippets/settings,
  import/export, PDF export and MCP write tools.
- Command injection, argument injection, process-group cancellation and process escaping in build,
  setup and retex.
- Download or unpack flaws in `crates/setup` (checksum, size, archive extraction, install races).
- Path, token or roots bypass in the MCP server (`--allow-write`, `--allow-build`), and bypass of
  the build trust confirmation or `-shell-escape` gating.
- Secret exposure (AI provider keys must never be stored or logged).
- Denial of service that freezes the app or corrupts state from an untrusted project, log, `.bib`,
  SyncTeX file, comments/Templates/CSV/ZIP import or MCP request.

## Out of scope

- TeX, Typst, biber or TeX Live / MiKTeX / MacTeX themselves. Report them to their projects; approve
  build only for projects you trust.
- The fact that TeX or Typst can read and write files or use the network once a build is approved:
  approval is not a sandbox.
- Vulnerabilities in third-party dependencies without a PHO Typeset-specific exploit path; open an
  advisory upstream and tell us so we can move the pinned revision.
- Missing code signing or notarization of the preview packages, which the release notes state.
- Projects or files you explicitly export, share or push with Git.
