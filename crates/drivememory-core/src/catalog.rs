use std::path::{Component, Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use walkdir::{DirEntry, WalkDir};

use crate::error::{CatalogError, Result};
use crate::model::{CatalogStats, FileMatch, ScanReport, SourceSummary, VolumeSummary};
use crate::platform::{self, PlatformVolume};

const SCHEMA_VERSION: i32 = 1;
const MAX_WARNINGS: usize = 50;

const SCHEMA: &str = r#"
CREATE TABLE volumes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    volume_key TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    file_system TEXT NOT NULL,
    last_seen_mount TEXT NOT NULL,
    last_seen_at INTEGER NOT NULL
);

CREATE TABLE sources (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    volume_id INTEGER NOT NULL REFERENCES volumes(id) ON DELETE CASCADE,
    root_relative TEXT NOT NULL,
    last_seen_mount TEXT NOT NULL,
    last_scan_generation INTEGER NOT NULL DEFAULT 0,
    last_scan_at INTEGER NOT NULL DEFAULT 0,
    UNIQUE(volume_id, root_relative)
);

CREATE TABLE files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    name TEXT NOT NULL,
    extension TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    modified_at INTEGER,
    last_seen_scan INTEGER NOT NULL,
    UNIQUE(source_id, relative_path)
);

CREATE INDEX files_source_id_idx ON files(source_id);
CREATE INDEX files_name_idx ON files(name);

CREATE VIRTUAL TABLE files_fts USING fts5(
    name,
    relative_path,
    content='files',
    content_rowid='id',
    tokenize='trigram'
);

CREATE TRIGGER files_after_insert AFTER INSERT ON files BEGIN
    INSERT INTO files_fts(rowid, name, relative_path)
    VALUES(new.id, new.name, new.relative_path);
END;

CREATE TRIGGER files_after_delete AFTER DELETE ON files BEGIN
    INSERT INTO files_fts(files_fts, rowid, name, relative_path)
    VALUES('delete', old.id, old.name, old.relative_path);
END;

CREATE TRIGGER files_after_update
AFTER UPDATE OF name, relative_path ON files BEGIN
    INSERT INTO files_fts(files_fts, rowid, name, relative_path)
    VALUES('delete', old.id, old.name, old.relative_path);
    INSERT INTO files_fts(rowid, name, relative_path)
    VALUES(new.id, new.name, new.relative_path);
END;
"#;

pub struct Catalog {
    connection: Connection,
}

impl Catalog {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).map_err(|source| CatalogError::PathIo {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let connection = Connection::open(path).map_err(|source| CatalogError::DatabaseOpen {
            path: path.to_path_buf(),
            source,
        })?;
        configure_connection(&connection)?;
        migrate(&connection)?;
        Ok(Self { connection })
    }

    pub fn open_in_memory() -> Result<Self> {
        let connection = Connection::open_in_memory()?;
        configure_connection(&connection)?;
        migrate(&connection)?;
        Ok(Self { connection })
    }

    pub fn scan_root(&mut self, root: &Path) -> Result<ScanReport> {
        let started = Instant::now();
        let canonical_root = platform::canonicalize(root)?;
        let volume = platform::identify_volume(&canonical_root)?;
        let source_relative = relative_from_mount(&canonical_root, &volume.mount_root)?;
        let now = unix_timestamp();
        let transaction = self.connection.transaction()?;

        let registration = register_scan(&transaction, &volume, &source_relative, now)?;

        let mut report = ScanReport {
            source_id: registration.source_id,
            volume_key: volume.key.clone(),
            root: canonical_root.clone(),
            files_seen: 0,
            files_removed: 0,
            directories_seen: 0,
            warning_count: 0,
            warnings: Vec::new(),
            elapsed_ms: 0,
        };

        scan_entries(
            &transaction,
            &canonical_root,
            registration.source_id,
            registration.generation,
            &mut report,
        )?;
        finalize_scan(
            &transaction,
            &volume,
            registration.volume_id,
            registration.source_id,
            registration.generation,
            now,
            &mut report,
        )?;
        transaction.commit()?;
        report.elapsed_ms = elapsed_millis(started);
        Ok(report)
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<FileMatch>> {
        let query = query.trim();
        if query.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }

        let mut results = if query.chars().count() >= 3 {
            search_with_fts(&self.connection, query, limit)?
        } else {
            search_with_like(&self.connection, query, limit)?
        };
        for result in &mut results {
            resolve_online_path(result);
        }
        Ok(results)
    }

    pub fn list_volumes(&self) -> Result<Vec<VolumeSummary>> {
        let mut statement = self.connection.prepare(
            r#"
            SELECT id, volume_key, label, file_system,
                   last_seen_mount, last_seen_at
            FROM volumes
            ORDER BY last_seen_at DESC, id DESC
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            let last_seen_mount: String = row.get(4)?;
            let volume_key: String = row.get(1)?;
            Ok((VolumeSummary {
                id: row.get(0)?,
                volume_key,
                label: row.get(2)?,
                file_system: row.get(3)?,
                last_seen_mount: PathBuf::from(last_seen_mount),
                online_mount: None,
                last_seen_at: row.get(5)?,
            },))
        })?;
        let mut volumes = Vec::new();
        for row in rows {
            let mut volume = row?.0;
            volume.online_mount = platform::resolve_volume(&volume.volume_key);
            volumes.push(volume);
        }
        Ok(volumes)
    }

    pub fn list_sources(&self) -> Result<Vec<SourceSummary>> {
        let mut statement = self.connection.prepare(
            r#"
            SELECT s.id, v.volume_key, s.root_relative, s.last_seen_mount,
                   s.last_scan_at, COUNT(f.id)
            FROM sources s
            JOIN volumes v ON v.id = s.volume_id
            LEFT JOIN files f ON f.source_id = s.id
            GROUP BY s.id
            ORDER BY s.last_scan_at DESC, s.id DESC
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            Ok(SourceSummary {
                id: row.get(0)?,
                volume_key: row.get(1)?,
                root_relative: row.get(2)?,
                last_seen_mount: PathBuf::from(row.get::<_, String>(3)?),
                online_path: None,
                file_count: row.get::<_, i64>(5)?.max(0) as u64,
                last_scan_at: row.get(4)?,
            })
        })?;
        let mut sources = Vec::new();
        for row in rows {
            let mut source = row?;
            source.online_path = platform::resolve_volume(&source.volume_key)
                .map(|mount| mount_relative_path(&mount, &source.root_relative));
            sources.push(source);
        }
        Ok(sources)
    }

    pub fn stats(&self) -> Result<CatalogStats> {
        let volumes = count_table(&self.connection, "volumes")?;
        let sources = count_table(&self.connection, "sources")?;
        let files = count_table(&self.connection, "files")?;
        let total_size_bytes: i64 = self.connection.query_row(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM files",
            [],
            |row| row.get(0),
        )?;
        Ok(CatalogStats {
            volumes,
            sources,
            files,
            total_size_bytes: total_size_bytes.max(0) as u64,
        })
    }
}

fn configure_connection(connection: &Connection) -> Result<()> {
    connection.execute_batch(
        r#"
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA temp_store = MEMORY;
        "#,
    )?;
    Ok(())
}

fn migrate(connection: &Connection) -> Result<()> {
    let version: i32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(CatalogError::UnsupportedSchema {
            found: version,
            supported: SCHEMA_VERSION,
        });
    }
    if version == 0 {
        connection.execute_batch(SCHEMA)?;
        connection.execute_batch("PRAGMA user_version = 1;")?;
    }
    Ok(())
}

struct ScanRegistration {
    volume_id: i64,
    source_id: i64,
    generation: i64,
}

fn register_scan(
    connection: &Connection,
    volume: &PlatformVolume,
    source_relative: &str,
    now: i64,
) -> Result<ScanRegistration> {
    upsert_volume(connection, volume, now)?;
    let volume_id = query_volume_id(connection, &volume.key)?;
    upsert_source(
        connection,
        volume_id,
        source_relative,
        &volume.mount_root,
        now,
    )?;
    let (source_id, generation) = allocate_scan_generation(connection, volume_id, source_relative)?;
    Ok(ScanRegistration {
        volume_id,
        source_id,
        generation,
    })
}

fn scan_entries(
    connection: &Connection,
    root: &Path,
    source_id: i64,
    generation: i64,
    report: &mut ScanReport,
) -> Result<()> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                add_warning(report, format!("scan error: {error}"));
                continue;
            }
        };

        if entry.file_type().is_dir() {
            report.directories_seen += 1;
        } else if entry.file_type().is_file()
            && index_file(connection, root, &entry, source_id, generation, report)?
        {
            report.files_seen += 1;
        }
    }
    Ok(())
}

fn index_file(
    connection: &Connection,
    root: &Path,
    entry: &DirEntry,
    source_id: i64,
    generation: i64,
    report: &mut ScanReport,
) -> Result<bool> {
    let metadata = match entry.metadata() {
        Ok(metadata) => metadata,
        Err(error) => {
            add_warning(
                report,
                format!("cannot read {}: {error}", entry.path().display()),
            );
            return Ok(false);
        }
    };
    let relative = match entry.path().strip_prefix(root) {
        Ok(relative) => normalize_relative(relative)?,
        Err(error) => {
            add_warning(
                report,
                format!(
                    "cannot compute relative path for {}: {error}",
                    entry.path().display()
                ),
            );
            return Ok(false);
        }
    };
    let name = entry.file_name().to_string_lossy().into_owned();
    let extension = Path::new(&name)
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let modified_at = metadata.modified().ok().and_then(system_time_to_unix);
    let size_bytes = metadata.len().min(i64::MAX as u64) as i64;

    upsert_file(
        connection,
        FileRecord {
            source_id,
            relative_path: &relative,
            name: &name,
            extension: &extension,
            size_bytes,
            modified_at,
            generation,
        },
    )?;
    Ok(true)
}

struct FileRecord<'a> {
    source_id: i64,
    relative_path: &'a str,
    name: &'a str,
    extension: &'a str,
    size_bytes: i64,
    modified_at: Option<i64>,
    generation: i64,
}

fn upsert_file(connection: &Connection, file: FileRecord<'_>) -> Result<()> {
    connection.execute(
        r#"
        INSERT INTO files (
            source_id, relative_path, name, extension,
            size_bytes, modified_at, last_seen_scan
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ON CONFLICT(source_id, relative_path) DO UPDATE SET
            last_seen_scan = excluded.last_seen_scan
        "#,
        params![
            file.source_id,
            file.relative_path,
            file.name,
            file.extension,
            file.size_bytes,
            file.modified_at,
            file.generation
        ],
    )?;

    // Keep the scan marker separate from searchable metadata. An unchanged file
    // on a full rescan therefore does not trigger a needless FTS delete/insert.
    connection.execute(
        r#"
        UPDATE files
        SET name = ?3
        WHERE source_id = ?1
          AND relative_path = ?2
          AND name IS NOT ?3
        "#,
        params![file.source_id, file.relative_path, file.name],
    )?;
    connection.execute(
        r#"
        UPDATE files
        SET extension = ?3, size_bytes = ?4, modified_at = ?5
        WHERE source_id = ?1
          AND relative_path = ?2
          AND (
              extension IS NOT ?3
              OR size_bytes IS NOT ?4
              OR modified_at IS NOT ?5
          )
        "#,
        params![
            file.source_id,
            file.relative_path,
            file.extension,
            file.size_bytes,
            file.modified_at
        ],
    )?;
    Ok(())
}

fn finalize_scan(
    connection: &Connection,
    volume: &PlatformVolume,
    volume_id: i64,
    source_id: i64,
    generation: i64,
    now: i64,
    report: &mut ScanReport,
) -> Result<()> {
    report.files_removed = connection.execute(
        "DELETE FROM files WHERE source_id = ?1 AND last_seen_scan <> ?2",
        params![source_id, generation],
    )? as u64;
    connection.execute(
        r#"
        UPDATE sources
        SET last_seen_mount = ?1, last_scan_generation = ?2, last_scan_at = ?3
        WHERE id = ?4
        "#,
        params![
            volume.mount_root.to_string_lossy(),
            generation,
            now,
            source_id
        ],
    )?;
    connection.execute(
        "UPDATE volumes SET last_seen_mount = ?1, last_seen_at = ?2 WHERE id = ?3",
        params![volume.mount_root.to_string_lossy(), now, volume_id],
    )?;
    Ok(())
}

fn upsert_volume(connection: &Connection, volume: &PlatformVolume, now: i64) -> Result<()> {
    connection.execute(
        r#"
        INSERT INTO volumes (
            volume_key, label, file_system, last_seen_mount, last_seen_at
        )
        VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(volume_key) DO UPDATE SET
            label = excluded.label,
            file_system = excluded.file_system,
            last_seen_mount = excluded.last_seen_mount,
            last_seen_at = excluded.last_seen_at
        "#,
        params![
            volume.key,
            volume.label,
            volume.file_system,
            volume.mount_root.to_string_lossy(),
            now
        ],
    )?;
    Ok(())
}

fn query_volume_id(connection: &Connection, volume_key: &str) -> Result<i64> {
    connection
        .query_row(
            "SELECT id FROM volumes WHERE volume_key = ?1",
            params![volume_key],
            |row| row.get(0),
        )
        .map_err(Into::into)
}

fn upsert_source(
    connection: &Connection,
    volume_id: i64,
    root_relative: &str,
    mount_root: &Path,
    now: i64,
) -> Result<()> {
    connection.execute(
        r#"
        INSERT INTO sources (
            volume_id, root_relative, last_seen_mount, last_scan_at
        )
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(volume_id, root_relative) DO UPDATE SET
            last_seen_mount = excluded.last_seen_mount,
            last_scan_at = excluded.last_scan_at
        "#,
        params![volume_id, root_relative, mount_root.to_string_lossy(), now],
    )?;
    Ok(())
}

fn allocate_scan_generation(
    connection: &Connection,
    volume_id: i64,
    root_relative: &str,
) -> Result<(i64, i64)> {
    let source_id: i64 = connection.query_row(
        r#"
        SELECT id FROM sources
        WHERE volume_id = ?1 AND root_relative = ?2
        "#,
        params![volume_id, root_relative],
        |row| row.get(0),
    )?;
    let generation: i64 = connection.query_row(
        "SELECT last_scan_generation + 1 FROM sources WHERE id = ?1",
        params![source_id],
        |row| row.get(0),
    )?;
    connection.execute(
        "UPDATE sources SET last_scan_generation = ?1 WHERE id = ?2",
        params![generation, source_id],
    )?;
    Ok((source_id, generation))
}

fn search_with_fts(connection: &Connection, query: &str, limit: usize) -> Result<Vec<FileMatch>> {
    let escaped = query.replace('"', "\"\"");
    let expression = format!("\"{escaped}\"");
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut statement = connection.prepare(SEARCH_SELECT_FTS)?;
    let rows = statement.query_map(params![expression, limit], map_search_row)?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn search_with_like(connection: &Connection, query: &str, limit: usize) -> Result<Vec<FileMatch>> {
    let pattern = format!("%{}%", escape_like(&query.to_lowercase()));
    let prefix = format!("{}%", escape_like(&query.to_lowercase()));
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut statement = connection.prepare(SEARCH_SELECT_LIKE)?;
    let rows = statement.query_map(params![pattern, prefix, limit], map_search_row)?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

const SEARCH_SELECT_FTS: &str = r#"
SELECT f.id, f.name, f.relative_path, f.extension, f.size_bytes,
       f.modified_at, v.volume_key, v.label, v.last_seen_mount,
       s.root_relative
FROM files_fts
JOIN files f ON f.id = files_fts.rowid
JOIN sources s ON s.id = f.source_id
JOIN volumes v ON v.id = s.volume_id
WHERE files_fts MATCH ?1
ORDER BY bm25(files_fts), f.name
LIMIT ?2
"#;

const SEARCH_SELECT_LIKE: &str = r#"
SELECT f.id, f.name, f.relative_path, f.extension, f.size_bytes,
       f.modified_at, v.volume_key, v.label, v.last_seen_mount,
       s.root_relative
FROM files f
JOIN sources s ON s.id = f.source_id
JOIN volumes v ON v.id = s.volume_id
WHERE lower(f.name) LIKE ?1 ESCAPE '\'
   OR lower(f.relative_path) LIKE ?1 ESCAPE '\'
ORDER BY CASE WHEN lower(f.name) LIKE ?2 ESCAPE '\' THEN 0 ELSE 1 END,
         f.name
LIMIT ?3
"#;

fn map_search_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FileMatch> {
    let last_seen_mount = PathBuf::from(row.get::<_, String>(8)?);
    let root_relative: String = row.get(9)?;
    let file_relative: String = row.get(2)?;
    let last_seen_path = mount_relative_path(&last_seen_mount, &root_relative)
        .join(file_relative.replace('/', std::path::MAIN_SEPARATOR_STR));
    Ok(FileMatch {
        id: row.get(0)?,
        name: row.get(1)?,
        relative_path: file_relative,
        extension: row.get(3)?,
        size_bytes: row.get::<_, i64>(4)?.max(0) as u64,
        modified_at: row.get(5)?,
        volume_key: row.get(6)?,
        volume_label: row.get(7)?,
        source_relative: root_relative,
        volume_online: false,
        open_path: None,
        last_seen_path,
    })
}

fn resolve_online_path(result: &mut FileMatch) {
    let Some(mount) = platform::resolve_volume(&result.volume_key) else {
        return;
    };
    let source_path = mount_relative_path(&mount, &result.source_relative);
    let candidate = source_path.join(
        result
            .relative_path
            .replace('/', std::path::MAIN_SEPARATOR_STR),
    );
    result.volume_online = true;
    result.open_path = Some(candidate);
}

fn relative_from_mount(path: &Path, mount_root: &Path) -> Result<String> {
    let relative = path.strip_prefix(mount_root).map_err(|error| {
        CatalogError::Volume(format!(
            "path {} is not inside volume root {}: {error}",
            path.display(),
            mount_root.display()
        ))
    })?;
    normalize_relative(relative)
}

fn normalize_relative(path: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(value) => parts.push(
                value
                    .to_str()
                    .ok_or_else(|| CatalogError::NonUtf8Path(path.to_path_buf()))?
                    .to_owned(),
            ),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(CatalogError::NonUtf8Path(path.to_path_buf()));
            }
        }
    }
    Ok(parts.join("/"))
}

fn mount_relative_path(mount: &Path, relative: &str) -> PathBuf {
    if relative.is_empty() {
        return mount.to_path_buf();
    }
    let mut path = mount.to_path_buf();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        path.push(part);
    }
    path
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn add_warning(report: &mut ScanReport, warning: String) {
    report.warning_count += 1;
    if report.warnings.len() < MAX_WARNINGS {
        report.warnings.push(warning);
    }
}

fn count_table(connection: &Connection, table: &str) -> Result<u64> {
    let query = match table {
        "volumes" => "SELECT COUNT(*) FROM volumes",
        "sources" => "SELECT COUNT(*) FROM sources",
        "files" => "SELECT COUNT(*) FROM files",
        _ => return Err(CatalogError::Database(rusqlite::Error::InvalidQuery)),
    };
    let count: i64 = connection.query_row(query, [], |row| row.get(0))?;
    Ok(count.max(0) as u64)
}

fn unix_timestamp() -> i64 {
    system_time_to_unix(SystemTime::now()).unwrap_or_default()
}

fn system_time_to_unix(time: SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
}

fn elapsed_millis(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::Catalog;

    #[test]
    fn scan_search_delete_and_rescan() {
        let directory = tempdir().expect("temporary directory");
        let media = directory.path().join("演出 素材");
        fs::create_dir_all(media.join("蓝色灯光")).expect("create fixture directory");
        fs::write(media.join("蓝色灯光").join("Stage Intro 01.mp4"), b"video")
            .expect("write video fixture");
        fs::write(media.join("README.txt"), b"notes").expect("write text fixture");

        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        let first = catalog.scan_root(&media).expect("first scan");
        assert_eq!(first.files_seen, 2);
        assert_eq!(first.files_removed, 0);

        let by_chinese = catalog.search("蓝色灯光", 10).expect("Chinese search");
        assert_eq!(by_chinese.len(), 1);
        assert_eq!(by_chinese[0].name, "Stage Intro 01.mp4");

        let by_substring = catalog
            .search("intro", 10)
            .expect("case-insensitive search");
        assert_eq!(by_substring.len(), 1);
        assert!(
            by_substring[0]
                .open_path
                .as_ref()
                .is_some_and(|path| path.ends_with("蓝色灯光/Stage Intro 01.mp4"))
        );

        let video = media.join("蓝色灯光").join("Stage Intro 01.mp4");
        fs::write(&video, b"updated-video-content").expect("update video fixture");
        let updated = catalog.scan_root(&media).expect("update scan");
        assert_eq!(updated.files_seen, 2);
        let after_update = catalog.search("intro", 10).expect("search updated file");
        assert_eq!(
            after_update[0].size_bytes,
            fs::metadata(&video).expect("updated metadata").len()
        );

        fs::remove_file(media.join("README.txt")).expect("remove fixture");
        let second = catalog.scan_root(&media).expect("second scan");
        assert_eq!(second.files_seen, 1);
        assert_eq!(second.files_removed, 1);
        assert!(
            catalog
                .search("README", 10)
                .expect("search removed")
                .is_empty()
        );
    }

    #[test]
    fn short_search_treats_sql_wildcards_as_literal_text() {
        let directory = tempdir().expect("temporary directory");
        let media = directory.path().join("media");
        fs::create_dir_all(&media).expect("create media directory");
        fs::write(media.join("100%.txt"), b"literal").expect("write fixture");

        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        catalog.scan_root(&media).expect("scan media");

        let results = catalog.search("%", 10).expect("literal wildcard search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "100%.txt");
    }

    #[test]
    fn scanning_an_empty_directory_is_valid() {
        let directory = tempdir().expect("temporary directory");
        let media = directory.path().join("empty-media");
        fs::create_dir_all(&media).expect("create empty media directory");

        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        let report = catalog.scan_root(&media).expect("scan empty directory");

        assert_eq!(report.files_seen, 0);
        assert_eq!(report.directories_seen, 1);
        assert_eq!(catalog.stats().expect("stats").sources, 1);
        assert_eq!(catalog.stats().expect("stats").files, 0);
    }

    #[test]
    fn search_survives_when_source_is_removed() {
        let directory = tempdir().expect("temporary directory");
        let media = directory.path().join("offline-media");
        fs::create_dir_all(&media).expect("create media directory");
        fs::write(media.join("night-show.mov"), b"video").expect("write fixture");

        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        catalog.scan_root(&media).expect("scan media");
        fs::remove_dir_all(&media).expect("remove source directory");

        let results = catalog.search("night", 10).expect("offline search");
        assert_eq!(results.len(), 1);
        assert!(results[0].last_seen_path.ends_with("night-show.mov"));
    }

    #[test]
    fn two_subdirectories_on_same_volume_do_not_remove_each_other() {
        let directory = tempdir().expect("temporary directory");
        let music = directory.path().join("music");
        let videos = directory.path().join("videos");
        fs::create_dir_all(&music).expect("create music directory");
        fs::create_dir_all(&videos).expect("create videos directory");
        fs::write(music.join("kick.wav"), b"audio").expect("write audio");
        fs::write(videos.join("stage.mp4"), b"video").expect("write video");

        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        catalog.scan_root(&music).expect("scan music");
        catalog.scan_root(&videos).expect("scan videos");

        assert_eq!(catalog.search("kick", 10).expect("find audio").len(), 1);
        assert_eq!(catalog.search("stage", 10).expect("find video").len(), 1);
    }
}
