# Changelog

All notable changes to DriveMemory are documented in this file.

## 0.1.2 - 2026-12-29

### Changed

- Make English the default language for CLI help, output, and project
  documentation.
- Keep the Chinese README and product specification as dedicated translated
  documents.

## 0.1.1 - 2026-12-29

### Security

- Upgrade `walkdir` from 2.5.1 to 3.1.1, adopting its TOCTOU-safe directory
  traversal implementation.
- Upgrade `windows-sys` from 0.61.2 to 0.101.0 and align the Windows API
  dependency used by the traversal layer.
- Re-run the RustSec advisory audit with no vulnerability or unmaintained
  dependency findings.

### Verification

- Windows release build, format check, Clippy with warnings denied, and all
  automated tests pass.

## 0.1.0 - 2026-12-29

### Added

- Initial Rust core and Windows CLI for read-only external-drive indexing.
- Windows volume GUID identity, offline search, SQLite FTS5 trigram search,
  incremental rescans, and reconnect path mapping.
- MIT license, security policy, Dependabot, and RustSec CI audit.
