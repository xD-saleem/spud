use std::ops::{Bound, Range, RangeBounds};

#[derive(Clone, Copy, Debug)]
pub struct Bytes<'a> {
    data: &'a [u8],
    base: usize,
    file_len: u64,
}

impl<'a> Bytes<'a> {
    pub fn whole(data: &'a [u8]) -> Self {
        Self {
            data,
            base: 0,
            file_len: data.len() as u64,
        }
    }

    pub fn window(data: &'a [u8], base: u64, file_len: u64) -> Self {
        Self {
            data,
            base: usize::try_from(base).unwrap_or(usize::MAX),
            file_len,
        }
    }

    #[inline(always)]
    pub fn get(&self, abs: usize) -> Option<&'a u8> {
        self.data.get(abs.wrapping_sub(self.base))
    }

    #[inline(always)]
    pub fn range<R: RangeBounds<usize>>(&self, r: R) -> Option<&'a [u8]> {
        let start = match r.start_bound() {
            Bound::Included(&s) => s,
            Bound::Excluded(&s) => s + 1,
            Bound::Unbounded => self.base,
        };
        let s = start.checked_sub(self.base)?;
        let e = match r.end_bound() {
            Bound::Included(&e) => e.saturating_add(1),
            Bound::Excluded(&e) => e,
            Bound::Unbounded => self.end(),
        }
        .saturating_sub(self.base)
        .min(self.data.len());
        self.data.get(s..e.max(s))
    }

    #[inline(always)]
    pub fn end(&self) -> usize {
        self.base + self.data.len()
    }

    pub fn base(&self) -> usize {
        self.base
    }

    pub fn file_len(&self) -> u64 {
        self.file_len
    }

    #[inline]
    pub fn reaches_eof(&self) -> bool {
        self.end() as u64 >= self.file_len
    }

    pub fn slice(&self, r: Range<usize>) -> &'a [u8] {
        self.range(r).unwrap_or(&[])
    }
}

impl<'a> From<&'a [u8]> for Bytes<'a> {
    fn from(d: &'a [u8]) -> Self {
        Self::whole(d)
    }
}

impl<'a> From<&'a Vec<u8>> for Bytes<'a> {
    fn from(d: &'a Vec<u8>) -> Self {
        Self::whole(d)
    }
}

impl<'a, const N: usize> From<&'a [u8; N]> for Bytes<'a> {
    fn from(d: &'a [u8; N]) -> Self {
        Self::whole(d)
    }
}

pub enum Win<'a> {
    Borrowed(Bytes<'a>),
}

impl Win<'_> {
    pub fn bytes(&self) -> Bytes<'_> {
        match self {
            Self::Borrowed(b) => *b,
        }
    }
}

pub trait ByteSource {
    fn len(&self) -> u64;
    fn window(&self, start: u64, len: usize) -> Win<'_>;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl ByteSource for [u8] {
    fn len(&self) -> u64 {
        <[u8]>::len(self) as u64
    }
    #[inline]
    fn window(&self, _start: u64, _len: usize) -> Win<'_> {
        Win::Borrowed(Bytes::whole(self))
    }
}

impl ByteSource for Vec<u8> {
    fn len(&self) -> u64 {
        <[u8]>::len(self) as u64
    }
    fn window(&self, _start: u64, _len: usize) -> Win<'_> {
        Win::Borrowed(Bytes::whole(self))
    }
}

impl<const N: usize> ByteSource for [u8; N] {
    fn len(&self) -> u64 {
        N as u64
    }
    fn window(&self, _start: u64, _len: usize) -> Win<'_> {
        Win::Borrowed(Bytes::whole(self))
    }
}

#[cfg(test)]
mod tests;
