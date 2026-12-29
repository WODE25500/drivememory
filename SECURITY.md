# Security Policy

## Supported versions

Security fixes are applied to the latest published `0.1.x` release.

## Reporting a vulnerability

Please use GitHub's private vulnerability reporting for this repository. Do not
open a public issue containing a working exploit, access token, personal file
path, catalog database, or other sensitive information.

Include:

- the affected version and Windows build;
- a minimal reproduction using synthetic files;
- the expected and actual behavior;
- the potential impact;
- any suggested mitigation.

Reports should avoid attaching real `catalog.db` files because they contain
local file names and paths.

## Security model

- DriveMemory scans files but does not modify their contents.
- The current CLI performs no network requests and has no telemetry.
- The SQLite catalog is stored as plaintext in the current user's local data
  directory. It is not an encrypted vault.
- Scan targets and catalog paths are treated as untrusted input. Database
  queries use bound parameters, and search expressions are escaped before
  reaching FTS5 or `LIKE`.
- Windows volume inspection is isolated in `platform/windows.rs`; every
  `unsafe` call documents the buffer and API invariants that make it valid.
