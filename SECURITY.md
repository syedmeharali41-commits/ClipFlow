# Security reporting

Clipboard history can contain private information. Do not include real copied text, personal screenshots, databases, authentication codes, encryption keys or raw profiles in public issues.

Use GitHub's private vulnerability reporting option in the repository's Security tab when available. Otherwise ask the maintainer for a private reporting channel without posting the sensitive material. A report should describe the affected version, platform, reproduction steps using invented test content, and expected impact.

## Boundaries

- Clipboard history and search stay on the device. There is no telemetry service.
- Link metadata requests require opt-in; signed update checks require a configured endpoint and key.
- SQLCipher is optional and covers the active database. Images, readable HTML and JSON/ZIP exports are outside that scope.
- A copied rich-text fragment is untrusted. Keep sanitization, URL validation, archive bounds, image bounds, focus checks and clipboard sequence checks intact.
- Native QA must use an isolated `.artifacts` directory. Do not enable WebView debugging on an everyday installed instance.

Security fixes should include a regression case using non-sensitive test data. Do not treat a dependency audit alone as proof that the application is secure.
