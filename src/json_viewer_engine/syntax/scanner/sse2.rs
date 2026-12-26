use super::{BLOCK, Masks, StringMasks};
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8,
};

#[inline]
#[target_feature(enable = "sse2")]
fn eq(v: __m128i, c: u8) -> u64 {
    // movemask yields a 16-bit result in the low bits; the i32 → u16 truncation is intended.
    u64::from(_mm_movemask_epi8(_mm_cmpeq_epi8(v, _mm_set1_epi8(c as i8))) as u16)
}

/// SSE2 is part of the x86_64 baseline instruction set, so no runtime detection is needed.
#[inline]
#[target_feature(enable = "sse2")]
pub fn classify(block: &[u8; BLOCK]) -> Masks {
    let mut m = Masks::default();
    for (j, lane) in block.as_chunks::<16>().0.iter().enumerate() {
        // SAFETY: `lane` is a `[u8; 16]` array; loadu does not require alignment.
        let v = unsafe { _mm_loadu_si128(lane.as_ptr().cast::<__m128i>()) };
        let lower = _mm_or_si128(v, _mm_set1_epi8(0x20));
        let shift = 16 * j as u32;
        // b | 0x20 == '{' only for '{' and '['; == '}' only for '}' and ']'.
        let structural = eq(lower, b'{') | eq(lower, b'}') | eq(v, b',') | eq(v, b':');
        let newline = eq(v, b'\n');
        let ws = eq(v, b' ') | eq(v, b'\t') | eq(v, b'\r') | newline;
        m.quote |= eq(v, b'"') << shift;
        m.backslash |= eq(v, b'\\') << shift;
        m.structural |= structural << shift;
        m.ws |= ws << shift;
        m.newline |= newline << shift;
    }
    m
}

#[inline]
#[target_feature(enable = "sse2")]
pub fn classify_strings(block: &[u8; BLOCK]) -> StringMasks {
    let mut m = StringMasks::default();
    for (j, lane) in block.as_chunks::<16>().0.iter().enumerate() {
        // SAFETY: `lane` is a `[u8; 16]` array; loadu does not require alignment.
        let v = unsafe { _mm_loadu_si128(lane.as_ptr().cast::<__m128i>()) };
        let shift = 16 * j as u32;
        m.quote |= eq(v, b'"') << shift;
        m.backslash |= eq(v, b'\\') << shift;
        m.newline |= eq(v, b'\n') << shift;
    }
    m
}
