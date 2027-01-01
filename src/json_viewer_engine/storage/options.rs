use crate::json_viewer_engine::syntax::diagnostics::CoreError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Ndjson,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexConfig {
    pub format: Format,
    pub chunk_size: usize,
    pub first_chunk_size: usize,
    pub big_threshold: u64,
    pub checkpoint_gap: u64,
    pub line_stride: u64,
    pub max_errors: usize,
    pub delta_bytes: u64,
    pub in_flight: usize,
}

pub const KIB: usize = 1024;
pub const MIB: usize = 1024 * KIB;

pub const MAX_THRESHOLD: u64 = 256 * MIB as u64;

impl IndexConfig {
    pub fn new(format: Format) -> Self {
        Self {
            format,
            chunk_size: 512 * KIB,
            first_chunk_size: MIB,
            big_threshold: 256 * KIB as u64,
            checkpoint_gap: 64 * KIB as u64,
            line_stride: MIB as u64,
            max_errors: 1000,
            delta_bytes: 32 * MIB as u64,
            in_flight: crate::json_viewer_engine::indexing::workers::worker_threads().min(16) + 2,
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if self.chunk_size == 0 || self.first_chunk_size == 0 {
            return Err(CoreError::Config("chunk size cannot be 0"));
        }
        if u32::try_from(self.chunk_size).is_err() || u32::try_from(self.first_chunk_size).is_err()
        {
            return Err(CoreError::Config("chunk size can be at most u32::MAX"));
        }
        if self.checkpoint_gap == 0 || self.line_stride == 0 {
            return Err(CoreError::Config(
                "checkpoint_gap and line_stride cannot be 0",
            ));
        }
        if self.big_threshold < self.checkpoint_gap {
            return Err(CoreError::Config(
                "big_threshold >= checkpoint_gap is required",
            ));
        }
        if self.big_threshold > MAX_THRESHOLD || self.checkpoint_gap > MAX_THRESHOLD {
            return Err(CoreError::Config(
                "big_threshold / checkpoint_gap is at most 256 MiB",
            ));
        }
        if self.in_flight < 2 {
            return Err(CoreError::Config("in_flight must be at least 2"));
        }
        Ok(())
    }

    pub fn window_budget(&self) -> u32 {
        let b = 2 * (self.big_threshold + self.checkpoint_gap);
        u32::try_from(b).unwrap_or(u32::MAX)
    }
}

impl Default for IndexConfig {
    fn default() -> Self {
        Self::new(Format::Json)
    }
}
