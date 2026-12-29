mod catalog;
mod error;
mod model;
mod platform;

pub use catalog::Catalog;
pub use error::{CatalogError, Result};
pub use model::{CatalogStats, FileMatch, ScanReport, SourceSummary, VolumeSummary};
