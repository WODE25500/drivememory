# DriveMemory

English | [简体中文](README.zh-CN.md)

[![CI](https://github.com/WODE25500/drivememory/actions/workflows/ci.yml/badge.svg)](https://github.com/WODE25500/drivememory/actions/workflows/ci.yml)

**Remember what is on a drive that is no longer connected.**

DriveMemory is a local-first Windows catalog for external drives and media
libraries. It keeps a read-only index of file names, paths, sizes, timestamps,
and volume identity so you can search a disk even after unplugging it.

This is an early `0.1.2` preview. The first milestone provides the Rust core
and CLI; the desktop UI, media previews, local semantic search, and MCP server
are intentionally deferred.

## Features

- Scan a volume root or selected media folder into a read-only SQLite index.
- Identify Windows volumes by GUID instead of fragile drive letters.
- Search file names and relative paths while the source disk is disconnected.
- Map indexed paths to the current mount point when the same volume reconnects.
- Update changed files and remove missing entries on incremental rescans.
- Keep all catalog data local.

## Download

Windows binaries are available from [GitHub Releases](https://github.com/WODE25500/drivememory/releases).
The current binary is not code-signed, so Windows SmartScreen may show a prompt.

## Build

Rust 1.89 or newer is required.

```powershell
cargo build --release -p drivememory
```

## Use

Scan a directory:

```powershell
.\target\release\drivememory.exe scan "E:\Media"
```

Search the offline index:

```powershell
.\target\release\drivememory.exe search "blue lights"
```

Inspect remembered volumes, sources, and statistics:

```powershell
.\target\release\drivememory.exe volumes
.\target\release\drivememory.exe sources
.\target\release\drivememory.exe stats
```

The default catalog is stored at `DriveMemory/catalog.db` under the system
local data directory. Override it with the global `--catalog` option:

```powershell
.\target\release\drivememory.exe --catalog ".\catalog.db" search "performance"
```

## Structure

```text
crates/
  drivememory-core/   scanning, volume identity, SQLite indexing, and search
  drivememory-cli/    user-facing command-line interface
docs/
  product-spec.md     scope, users, and first-milestone acceptance criteria
```

## Current limitations

- The first milestone indexes file names and directory paths only. It does not read media content or create thumbnails.
- Windows volume identity uses volume GUIDs. Other platforms currently provide only a portable path identity and are not yet equivalent.
- Permission errors and disappearing files are reported as scan warnings instead of aborting the whole scan.
- FTS5 trigram search is used for queries of three or more characters. Shorter queries fall back to a local `LIKE` search.

## Data and privacy

- The CLI performs no network requests and includes no telemetry.
- The catalog is a plaintext SQLite file containing file names, relative paths, sizes, and timestamps.
- Do not publish `catalog.db`; it may reveal private directory structures and file names.
- Removing an index entry never deletes a source file. Until a cleanup command is added, close the program and delete the catalog to start over.
- The program reads only user-selected directories and does not request administrator privileges.

See [SECURITY.md](SECURITY.md) for vulnerability reporting and
[CHANGELOG.md](CHANGELOG.md) for release history.

