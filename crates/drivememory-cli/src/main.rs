use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use directories::BaseDirs;
use drivememory_core::Catalog;
use time::{OffsetDateTime, UtcOffset};

#[derive(Debug, Parser)]
#[command(
    name = "drivememory",
    version,
    about = "Offline external-drive and media catalog"
)]
struct Cli {
    /// Path to the SQLite catalog; defaults to the system local data directory.
    #[arg(long, global = true)]
    catalog: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Scan a volume root or media directory.
    Scan {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Search the existing offline catalog.
    Search {
        query: String,
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// List remembered volumes and their online status.
    Volumes {
        #[arg(long)]
        json: bool,
    },
    /// List scanned source directories.
    Sources {
        #[arg(long)]
        json: bool,
    },
    /// Show catalog statistics.
    Stats {
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let catalog_path = cli.catalog.unwrap_or_else(default_catalog_path);
    let mut catalog = Catalog::open(&catalog_path)
        .with_context(|| format!("cannot open catalog {}", catalog_path.display()))?;

    match cli.command {
        Command::Scan { path, json } => {
            let report = catalog
                .scan_root(&path)
                .with_context(|| format!("cannot scan {}", path.display()))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("Scan complete: {}", report.root.display());
                println!("Volume ID: {}", report.volume_key);
                println!("Files: {}", report.files_seen);
                println!("Removed: {}", report.files_removed);
                println!("Directories: {}", report.directories_seen);
                println!("Elapsed: {} ms", report.elapsed_ms);
                if report.warning_count > 0 {
                    println!("Warnings: {}", report.warning_count);
                    for warning in &report.warnings {
                        println!("  - {warning}");
                    }
                }
            }
        }
        Command::Search { query, limit, json } => {
            let results = catalog.search(&query, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&results)?);
            } else if results.is_empty() {
                println!("No matching files.");
            } else {
                for result in results {
                    let state = if result.volume_online {
                        "volume online"
                    } else {
                        "volume offline"
                    };
                    println!(
                        "[{state}] #{} {} | {} | {}",
                        result.id,
                        result.name,
                        human_size(result.size_bytes),
                        result.volume_label
                    );
                    if let Some(path) = result.open_path {
                        println!("  Current path: {}", path.display());
                    } else {
                        println!("  Last seen: {}", result.last_seen_path.display());
                    }
                }
            }
        }
        Command::Volumes { json } => {
            let volumes = catalog.list_volumes()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&volumes)?);
            } else if volumes.is_empty() {
                println!("No volume indexes yet.");
            } else {
                for volume in volumes {
                    let state = match volume.online_mount {
                        Some(path) => format!("online {}", path.display()),
                        None => "offline".to_owned(),
                    };
                    println!(
                        "[{state}] {} | {} | {} | last mount {}",
                        volume.volume_key,
                        display_label(&volume.label),
                        volume.file_system,
                        volume.last_seen_mount.display()
                    );
                }
            }
        }
        Command::Sources { json } => {
            let sources = catalog.list_sources()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&sources)?);
            } else if sources.is_empty() {
                println!("No source directories have been scanned.");
            } else {
                for source in sources {
                    let path = source.online_path.unwrap_or_else(|| {
                        join_relative(&source.last_seen_mount, &source.root_relative)
                    });
                    println!(
                        "#{} {} files | {} | last scanned {}",
                        source.id,
                        source.file_count,
                        path.display(),
                        format_time(source.last_scan_at)
                    );
                }
            }
        }
        Command::Stats { json } => {
            let stats = catalog.stats()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&stats)?);
            } else {
                println!("Volumes: {}", stats.volumes);
                println!("Sources: {}", stats.sources);
                println!("Files: {}", stats.files);
                println!("Indexed size: {}", human_size(stats.total_size_bytes));
            }
        }
    }
    Ok(())
}

fn default_catalog_path() -> PathBuf {
    BaseDirs::new()
        .map(|directories| {
            directories
                .data_local_dir()
                .join("DriveMemory")
                .join("catalog.db")
        })
        .unwrap_or_else(|| PathBuf::from("drivememory-catalog.db"))
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn display_label(label: &str) -> &str {
    if label.is_empty() {
        "Unnamed volume"
    } else {
        label
    }
}

fn format_time(timestamp: i64) -> String {
    let format = time::macros::format_description!("[year]-[month]-[day] [hour]:[minute]");
    OffsetDateTime::from_unix_timestamp(timestamp)
        .ok()
        .map(|time| {
            let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
            time.to_offset(offset)
        })
        .and_then(|time| time.format(&format).ok())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn join_relative(mount: &Path, relative: &str) -> PathBuf {
    if relative.is_empty() {
        return mount.to_path_buf();
    }
    let mut path = mount.to_path_buf();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        path.push(part);
    }
    path
}
