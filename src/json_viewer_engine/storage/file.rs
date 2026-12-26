//! File source for display, plus format / content detection.
//!
//! Zero-copy `mmap` mode: navigation works on a view of the whole file.

pub use super::detection::{Content, detect_format, sniff_content};
use crate::json_viewer_engine::storage::bytes::{ByteSource, Bytes, Win};
use crate::json_viewer_engine::syntax::diagnostics::CoreError;
use memmap2::Mmap;
use std::borrow::Cow;
use std::fs::File;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Mmap,
}

enum Inner {
    Mapped(Mmap),
    Empty,
}

pub struct Source {
    inner: Inner,
    len: u64,
}

impl Source {
    /// Opens the file in `mmap` mode.
    pub fn open(path: &Path, _mode: Mode) -> Result<Self, CoreError> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        if len == 0 {
            return Ok(Self {
                inner: Inner::Empty,
                len: 0,
            });
        }
        // SAFETY: the map is read-only. Known limitation: if ANOTHER process truncates the
        // file, reading the cut-off pages causes SIGBUS on Unix (Windows forbids truncation
        // while mapped). This is the crate's only such `unsafe`.
        let map = unsafe { Mmap::map(&file) }?;
        Ok(Self {
            inner: Inner::Mapped(map),
            len,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Slice of the whole file.
    #[cfg(test)]
    pub fn mapped_bytes(&self) -> Option<&[u8]> {
        match &self.inner {
            Inner::Mapped(m) => Some(m),
            Inner::Empty => Some(&[]),
        }
    }

    /// Borrowed bytes of `[a, b)`.
    pub fn read_range(&self, a: u64, b: u64) -> Cow<'_, [u8]> {
        let b = b.min(self.len);
        let (Ok(s), Ok(e)) = (usize::try_from(a), usize::try_from(b)) else {
            return Cow::Borrowed(&[]);
        };
        match &self.inner {
            Inner::Mapped(m) => Cow::Borrowed(m.get(s..e.max(s)).unwrap_or(&[])),
            Inner::Empty => Cow::Borrowed(&[]),
        }
    }
}

impl ByteSource for Source {
    fn len(&self) -> u64 {
        self.len
    }

    fn window(&self, _start: u64, _len: usize) -> Win<'_> {
        match &self.inner {
            Inner::Mapped(m) => Win::Borrowed(Bytes::whole(m)),
            Inner::Empty => Win::Borrowed(Bytes::whole(&[])),
        }
    }
}

#[cfg(test)]
mod tests;
