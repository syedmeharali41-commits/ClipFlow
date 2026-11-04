# Publication cleanup — 4 November 2026

## Changes

- Split the database repository into capture, query, maintenance and mapping modules while preserving its API and transaction behavior.
- Removed an unused clip-title helper, the unused quick-paste footer branch and obsolete CSS overrides. Kept the existing interface and native clipboard behavior.
- Added Prettier, EditorConfig, LF line-ending rules and strict TypeScript checks for unused declarations and parameters.
- Removed generated Tauri schemas from tracking; they are regenerated during native builds. Ignored credentials, databases, browser profiles, Python bytecode and build/test output.
- Added a shared native-QA storage guard, including canonical-path containment checks, before mutation tests. Regression cases reject parent traversal and sibling-prefix paths.
- Normalized personal filesystem paths in public QA summaries. Raw artifacts and local installers remain private to the workspace.
- Added contributor/security guidance, test-helper prerequisites, an actual native-app screenshot and CI formatting/safety checks.

## Local verification

| Check                                                            | Result                                                         |
| ---------------------------------------------------------------- | -------------------------------------------------------------- |
| Prettier and TypeScript build                                    | Passed                                                         |
| Frontend unit tests                                              | 39 passed                                                      |
| Browser tests                                                    | 3 passed                                                       |
| QA containment tests                                             | 2 passed                                                       |
| Rust unit tests, default features                                | 57 passed; 1 opt-in benchmark ignored                          |
| Rust unit tests, SQLCipher feature                               | 60 passed; 1 opt-in benchmark ignored                          |
| Rust formatting and strict Clippy                                | Passed                                                         |
| Actual Windows native workflows                                  | 10 groups passed; see `qa-results/windows-prepublication.json` |
| npm dependency audit                                             | 0 reported vulnerabilities at audit time                       |
| Credential-pattern scan of source and the existing seven commits | No matching credentials found                                  |
| Personal machine name in the publication candidate               | No matches found                                               |

The dependency and credential-pattern checks have a defined scope and do not replace a complete security assessment. Native capture/paste evidence is Windows-specific. Cross-platform compilation is configured in GitHub Actions; local Windows checks do not certify macOS/Linux native parity.

Existing commits retain their original authorship and dates. New commits describe actual changes; no empty or backdated activity is generated. This audit does not publish user clipboard history, keys, installers or raw browser profiles.
