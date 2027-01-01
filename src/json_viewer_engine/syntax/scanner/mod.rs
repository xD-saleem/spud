#[cfg(test)]
pub mod reference;

pub const BLOCK: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Masks {
    pub quote: u64,
    pub backslash: u64,
    pub structural: u64,
    pub ws: u64,
    pub newline: u64,
}

#[inline]
pub fn classify(block: &[u8; BLOCK]) -> Masks {
    #[cfg(target_arch = "x86_64")]
    {
        unsafe { sse2::classify(block) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        classify_portable(block)
    }
}

pub fn classify_portable(block: &[u8; BLOCK]) -> Masks {
    let mut m = Masks::default();
    for (i, &b) in block.iter().enumerate() {
        let bit = 1u64 << i;
        match b {
            b'"' => m.quote |= bit,
            b'\\' => m.backslash |= bit,
            b'{' | b'}' | b'[' | b']' | b',' | b':' => m.structural |= bit,
            b' ' | b'\t' | b'\r' => m.ws |= bit,
            b'\n' => {
                m.ws |= bit;
                m.newline |= bit;
            }
            _ => {}
        }
    }
    m
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StringMasks {
    pub quote: u64,
    pub backslash: u64,
    pub newline: u64,
}

#[inline]
pub fn classify_strings(block: &[u8; BLOCK]) -> StringMasks {
    #[cfg(target_arch = "x86_64")]
    {
        unsafe { sse2::classify_strings(block) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        classify_strings_portable(block)
    }
}

pub fn classify_strings_portable(block: &[u8; BLOCK]) -> StringMasks {
    let m = classify_portable(block);
    StringMasks {
        quote: m.quote,
        backslash: m.backslash,
        newline: m.newline,
    }
}

#[cfg(target_arch = "x86_64")]
mod sse2;

pub fn skip_whitespace(s: &[u8]) -> (usize, Option<usize>) {
    let mut i = 0usize;
    let mut newline = None;
    while i < 16 {
        match s.get(i) {
            Some(&b @ (b' ' | b'\t' | b'\r' | b'\n')) => {
                if b == b'\n' && newline.is_none() {
                    newline = Some(i);
                }
                i += 1;
            }
            _ => return (i, newline),
        }
    }
    while let Some(block) = s
        .get(i..i + BLOCK)
        .and_then(|b| <&[u8; BLOCK]>::try_from(b).ok())
    {
        let m = classify(block);
        let non_ws = !m.ws;
        let n = if non_ws == 0 {
            BLOCK
        } else {
            non_ws.trailing_zeros() as usize
        };
        if newline.is_none() {
            let mask = if n == BLOCK { !0u64 } else { (1u64 << n) - 1 };
            let nl = m.newline & mask;
            if nl != 0 {
                newline = Some(i + nl.trailing_zeros() as usize);
            }
        }
        i += n;
        if n < BLOCK {
            return (i, newline);
        }
    }
    while let Some(&b) = s.get(i) {
        if !matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
            break;
        }
        if b == b'\n' && newline.is_none() {
            newline = Some(i);
        }
        i += 1;
    }
    (i, newline)
}

#[inline]
pub fn prefix_xor(mut x: u64) -> u64 {
    x ^= x << 1;
    x ^= x << 2;
    x ^= x << 4;
    x ^= x << 8;
    x ^= x << 16;
    x ^= x << 32;
    x
}

const ODD_BITS: u64 = 0xAAAA_AAAA_AAAA_AAAA;

#[derive(Clone, Copy, Debug, Default)]
pub struct EscapeScanner {
    next_is_escaped: u64,
}

impl EscapeScanner {
    pub fn new(entry_escaped: bool) -> Self {
        Self {
            next_is_escaped: u64::from(entry_escaped),
        }
    }

    #[inline]
    pub fn next(&mut self, backslash: u64) -> (u64, u64) {
        if backslash == 0 {
            let escaped = self.next_is_escaped;
            self.next_is_escaped = 0;
            return (escaped, 0);
        }
        let potential = backslash & !self.next_is_escaped;
        let maybe_escaped = potential << 1;
        let code = ((maybe_escaped | ODD_BITS).wrapping_sub(potential)) ^ ODD_BITS;
        let escaped = code ^ (backslash | self.next_is_escaped);
        let escape = code & backslash;
        self.next_is_escaped = escape >> 63;
        (escaped, escape)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanState {
    pub in_string: bool,
    pub escaped: bool,
    pub prev_scalar: bool,
}

#[inline]
pub fn is_scalar_byte(b: u8) -> bool {
    !matches!(
        b,
        b' ' | b'\t' | b'\r' | b'\n' | b'{' | b'}' | b'[' | b']' | b',' | b':' | b'"'
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    ObjOpen,
    ObjClose,
    ArrOpen,
    ArrClose,
    Comma,
    Colon,
    Str,
    Newline,
    Scalar,
}

#[inline]
pub fn tok_kind(b: u8) -> Tok {
    match b {
        b'{' => Tok::ObjOpen,
        b'}' => Tok::ObjClose,
        b'[' => Tok::ArrOpen,
        b']' => Tok::ArrClose,
        b',' => Tok::Comma,
        b':' => Tok::Colon,
        b'"' => Tok::Str,
        b'\n' => Tok::Newline,
        _ => Tok::Scalar,
    }
}

struct Blocks<'a> {
    chunk: &'a [u8],
    base: usize,
}

impl<'a> Iterator for Blocks<'a> {
    type Item = ([u8; BLOCK], usize);
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let rest = self.chunk.get(self.base..)?;
        if rest.is_empty() {
            return None;
        }
        let n = rest.len().min(BLOCK);
        let mut block = [b' '; BLOCK];
        if let (Some(dst), Some(src)) = (block.get_mut(..n), rest.get(..n)) {
            dst.copy_from_slice(src);
        }
        self.base += n;
        Some((block, n))
    }
}

#[inline]
fn valid_mask(n: usize) -> u64 {
    if n >= BLOCK { !0 } else { (1u64 << n) - 1 }
}

#[inline]
fn bit(mask: u64, i: usize) -> bool {
    i < BLOCK && (mask >> i) & 1 == 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkParity {
    pub len: usize,
    pub quote_odd: [bool; 2],
    pub exit_escaped: [bool; 2],
    pub ndjson_fixed: Option<(bool, bool)>,
    pub last_byte: u8,
}

impl ChunkParity {
    pub fn apply(&self, entry: ScanState) -> ScanState {
        if self.len == 0 {
            return entry;
        }
        let e = usize::from(entry.escaped);
        let (in_string, escaped) = match self.ndjson_fixed {
            Some(fixed) => fixed,
            None => (
                entry.in_string ^ self.quote_odd.get(e).copied().unwrap_or(false),
                self.exit_escaped.get(e).copied().unwrap_or(false),
            ),
        };
        ScanState {
            in_string,
            escaped,
            prev_scalar: !in_string && is_scalar_byte(self.last_byte),
        }
    }
}

fn parity_from_unescaped(seg: &[u8]) -> (bool, bool) {
    let mut esc = EscapeScanner::new(false);
    let mut odd = false;
    let mut exit_escaped = false;
    for (block, n) in (Blocks {
        chunk: seg,
        base: 0,
    }) {
        let m = classify(&block);
        let (escaped, escape) = esc.next(m.backslash);
        let quotes = m.quote & !escaped & valid_mask(n);
        odd ^= quotes.count_ones() & 1 == 1;
        exit_escaped = bit(escape, n - 1);
    }
    (odd, exit_escaped)
}

pub fn pass_a(chunk: &[u8], ndjson: bool) -> ChunkParity {
    let len = chunk.len();
    let Some(&last_byte) = chunk.last() else {
        return ChunkParity {
            len: 0,
            quote_odd: [false; 2],
            exit_escaped: [false, true],
            ndjson_fixed: None,
            last_byte: b' ',
        };
    };
    if ndjson && let Some(p) = memchr::memrchr(b'\n', chunk) {
        let tail = chunk.get(p + 1..).unwrap_or(&[]);
        let (odd, exit_escaped) = parity_from_unescaped(tail);
        return ChunkParity {
            len,
            quote_odd: [false; 2],
            exit_escaped: [false; 2],
            ndjson_fixed: Some((odd, exit_escaped)),
            last_byte,
        };
    }
    let (odd0, esc0) = parity_from_unescaped(chunk);
    let lead = chunk.iter().take_while(|&&b| b == b'\\').count();
    let (odd1, esc1) = match chunk.get(lead) {
        Some(&b) => (odd0 ^ (b == b'"'), esc0),
        None => (odd0, !esc0),
    };
    ChunkParity {
        len,
        quote_odd: [odd0, odd1],
        exit_escaped: [esc0, esc1],
        ndjson_fixed: None,
        last_byte,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkTokens {
    pub positions: Vec<u32>,
    pub string_resets: Vec<u32>,
}

impl ChunkTokens {
    pub fn clear(&mut self) {
        self.positions.clear();
        self.string_resets.clear();
    }
}

pub fn tokenize(chunk: &[u8], entry: ScanState, ndjson: bool, out: &mut ChunkTokens) -> ScanState {
    debug_assert!(u32::try_from(chunk.len()).is_ok());
    let mut esc = EscapeScanner::new(entry.escaped);
    let mut in_str_carry: u64 = if entry.in_string { !0 } else { 0 };
    let mut prev_scalar: u64 = u64::from(entry.prev_scalar);
    let mut exit = entry;
    let mut base = 0usize;
    for (block, n) in (Blocks { chunk, base: 0 }) {
        let m = classify(&block);
        let valid = valid_mask(n);
        let (escaped, escape) = esc.next(m.backslash);
        let quote = m.quote & !escaped;
        let mut in_string = prefix_xor(quote) ^ in_str_carry;
        let mut resets = 0u64;
        if ndjson {
            let mut bad = m.newline & in_string & valid;
            while bad != 0 {
                let p = bad.trailing_zeros();
                in_string ^= !0u64 << p;
                resets |= 1u64 << p;
                bad = m.newline & in_string & valid;
            }
        }
        let string_open = quote & in_string;
        let structural = m.structural & !in_string;
        let scalar = !(in_string | m.ws | m.structural | m.quote) & valid;
        let scalar_start = scalar & !((scalar << 1) | prev_scalar);
        let newline_tok = if ndjson { m.newline } else { 0 };
        let mut toks = (structural | string_open | scalar_start | newline_tok) & valid;
        while toks != 0 {
            let i = toks.trailing_zeros();
            toks &= toks - 1;
            let pos = u32::try_from(base + i as usize).unwrap_or(u32::MAX);
            out.positions.push(pos);
            if (resets >> i) & 1 == 1 {
                out.string_resets.push(pos);
            }
        }
        let last = n - 1;
        exit = ScanState {
            in_string: bit(in_string, last),
            escaped: bit(escape, last),
            prev_scalar: bit(scalar, last),
        };
        in_str_carry = ((in_string >> 63) & 1).wrapping_neg();
        prev_scalar = scalar >> 63;
        base += n;
    }
    exit
}

#[cfg(test)]
mod tests;
