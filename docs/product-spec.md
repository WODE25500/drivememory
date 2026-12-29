# DriveMemory Product Specification

## Positioning

DriveMemory is a local read-only catalog for users who work with multiple
drives, external video media, and long-term cold storage.

Core promise:

> After a drive is unplugged, you can still search for a file and identify the
> drive and directory where it was last seen.

The first milestone does not replace Explorer and never moves, deletes,
uploads, or modifies source files.

## Target users

- Photographers, editors, and VJs with multiple external media drives.
- Music producers with large collections of samples, projects, and live recordings.
- Data hoarders maintaining hard drives, portable SSDs, and offline backups.
- Future users who want local AI agents to query catalogs of disconnected drives.

## First-milestone acceptance criteria

1. Scan a directory and persist file names, relative paths, sizes, and modification times.
2. Search continues to return indexed results and last-seen locations after the source is removed.
3. Reconnecting the same physical volume resolves its current mount point independently of drive-letter changes.
4. Rescanning a source adds new files, updates changed files, and removes missing entries.
5. Scanning two subdirectories on the same volume does not remove the other source.
6. Chinese file names, paths containing spaces, case-insensitive English, and three-or-more-character substring queries work.
7. Scan and permission errors, as well as empty directories, do not corrupt the catalog.
8. `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings` pass.

## Non-goals

- Copying or moving files.
- Becoming a full file manager.
- Reading file contents or generating thumbnails.
- Cloud synchronization.
- AI semantic search.
- Guaranteed external-volume identity compatibility on macOS or Linux.

## Roadmap

### Milestone 2: Desktop preview

- Tauri desktop interface.
- Search, filters, file details, and volume online status.
- Open an online file with one action.
- Tags, favorites, and scan progress.

### Milestone 3: Media catalog

- Video duration, resolution, frame rate, and basic thumbnails.
- Media-type filters and batch indexing.
- Portable catalog import and export.
- Rescan performance benchmarks and million-file stress tests.

### Milestone 4: Local AI agent

- Local image and text vector search.
- Local speech transcription and subtitle indexing.
- MCP server for querying catalogs of disconnected drives.
- Models remain optional; the base catalog stays fully useful without a model.

