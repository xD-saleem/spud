//! Read-only JSON engine with sparse indexing and bounded viewport rendering.

pub mod indexing;
pub mod navigation;
pub mod presentation;
pub mod query;
pub mod session;
pub mod storage;
pub mod syntax;

pub use session::{JsonViewerEngine, OpenError};
pub use storage::options::{Format, IndexConfig};
pub use syntax::diagnostics::CoreError;
