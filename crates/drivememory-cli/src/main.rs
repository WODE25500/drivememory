use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use directories::BaseDirs;
use drivememory_core::Catalog;
use time::{OffsetDateTime, UtcOffset};

#[derive(Debug, Parser)]
#[command(name = "drivememory", version, about = "离线外置盘和素材目录索引器")]
struct Cli {
    /// SQLite 索引数据库位置；默认使用系统本地数据目录。
    #[arg(long, global = true)]
    catalog: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 扫描一个磁盘根目录或素材文件夹。
    Scan {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// 搜索已经建立的离线索引。
    Search {
        query: String,
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// 列出索引中记住的卷和在线状态。
    Volumes {
        #[arg(long)]
        json: bool,
    },
    /// 列出已经扫描的根目录。
    Sources {
        #[arg(long)]
        json: bool,
    },
    /// 显示索引统计。
    Stats {
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let catalog_path = cli.catalog.unwrap_or_else(default_catalog_path);
    let mut catalog = Catalog::open(&catalog_path)
        .with_context(|| format!("无法打开索引数据库 {}", catalog_path.display()))?;

    match cli.command {
        Command::Scan { path, json } => {
            let report = catalog
                .scan_root(&path)
                .with_context(|| format!("无法扫描 {}", path.display()))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("扫描完成: {}", report.root.display());
                println!("卷标识: {}", report.volume_key);
                println!("文件: {}", report.files_seen);
                println!("清理已删除: {}", report.files_removed);
                println!("目录: {}", report.directories_seen);
                println!("耗时: {} ms", report.elapsed_ms);
                if report.warning_count > 0 {
                    println!("警告: {}", report.warning_count);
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
                println!("没有找到匹配文件。");
            } else {
                for result in results {
                    let state = if result.volume_online {
                        "卷在线"
                    } else {
                        "卷离线"
                    };
                    println!(
                        "[{state}] #{} {} | {} | {}",
                        result.id,
                        result.name,
                        human_size(result.size_bytes),
                        result.volume_label
                    );
                    if let Some(path) = result.open_path {
                        println!("  当前路径: {}", path.display());
                    } else {
                        println!("  上次路径: {}", result.last_seen_path.display());
                    }
                }
            }
        }
        Command::Volumes { json } => {
            let volumes = catalog.list_volumes()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&volumes)?);
            } else if volumes.is_empty() {
                println!("尚未建立任何卷索引。");
            } else {
                for volume in volumes {
                    let state = match volume.online_mount {
                        Some(path) => format!("在线 {}", path.display()),
                        None => "离线".to_owned(),
                    };
                    println!(
                        "[{state}] {} | {} | {} | 上次挂载 {}",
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
                println!("尚未扫描任何目录。");
            } else {
                for source in sources {
                    let path = source.online_path.unwrap_or_else(|| {
                        join_relative(&source.last_seen_mount, &source.root_relative)
                    });
                    println!(
                        "#{} {} 个文件 | {} | 上次扫描 {}",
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
                println!("卷: {}", stats.volumes);
                println!("来源目录: {}", stats.sources);
                println!("文件: {}", stats.files);
                println!("索引总大小: {}", human_size(stats.total_size_bytes));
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
        "未命名卷"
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
        .unwrap_or_else(|| "未知".to_owned())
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
