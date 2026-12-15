//! Occupancy intervals and aligned free-hole search.
//!
//! The platform pool is an inclusive `[start, end]` window (a root
//! bridge's 64-bit prefetchable MMIO window, or a parent bridge's
//! window). Every device BAR / bridge window is an occupied interval.
//! A ReBAR aperture of `size` must be placed at a `size`-aligned base
//! inside a free hole, so "total free bytes" is not enough: fragmentation
//! and alignment are first-class.

use alloc::vec::Vec;

/// Inclusive address window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Window {
    pub start: u64,
    pub end: u64,
}

impl Window {
    pub fn new(start: u64, end: u64) -> Option<Self> {
        if end < start {
            None
        } else {
            Some(Self { start, end })
        }
    }

    pub fn from_start_len(start: u64, len: u64) -> Option<Self> {
        if len == 0 {
            return None;
        }
        Self::new(start, start.checked_add(len - 1)?)
    }

    pub fn len(&self) -> u64 {
        self.end - self.start + 1
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn contains(&self, addr: u64) -> bool {
        addr >= self.start && addr <= self.end
    }

    pub fn contains_window(&self, other: &Window) -> bool {
        other.start >= self.start && other.end <= self.end
    }

    pub fn overlaps(&self, other: &Window) -> bool {
        !(self.end < other.start || other.end < self.start)
    }
}

/// Sort and coalesce overlapping/adjacent intervals.
pub fn merge_windows(windows: &[Window]) -> Vec<Window> {
    let mut v: Vec<Window> = windows.to_vec();
    v.sort_by_key(|w| (w.start, w.end));
    let mut out: Vec<Window> = Vec::with_capacity(v.len());
    for w in v {
        match out.last_mut() {
            Some(last) if w.start <= last.end.saturating_add(1) => {
                if w.end > last.end {
                    last.end = w.end;
                }
            }
            _ => out.push(w),
        }
    }
    out
}

/// Subtract the occupied intervals from `pool`; returns the free holes in
/// ascending order. Occupied intervals are clipped to the pool first.
pub fn free_holes(pool: Window, used: &[Window]) -> Vec<Window> {
    let clipped: Vec<Window> = used
        .iter()
        .filter_map(|w| {
            let start = w.start.max(pool.start);
            let end = w.end.min(pool.end);
            Window::new(start, end)
        })
        .collect();
    let merged = merge_windows(&clipped);
    let mut holes = Vec::new();
    let mut cursor = pool.start;
    for u in merged {
        if u.start > cursor {
            if let Some(h) = Window::new(cursor, u.start - 1) {
                holes.push(h);
            }
        }
        cursor = match u.end.checked_add(1) {
            Some(next) => next.max(cursor),
            None => {
                // The occupied interval runs through the top of the
                // address space: nothing can follow.
                return holes;
            }
        };
        if cursor > pool.end {
            return holes;
        }
    }
    if cursor <= pool.end {
        if let Some(h) = Window::new(cursor, pool.end) {
            holes.push(h);
        }
    }
    holes
}

/// Largest free hole with at least `min_len` bytes (ties: lowest start).
pub fn largest_hole(pool: Window, used: &[Window], min_len: u64) -> Option<Window> {
    free_holes(pool, used)
        .into_iter()
        .filter(|h| h.len() >= min_len)
        .max_by_key(|h| (h.len(), core::cmp::Reverse(h.start)))
}

/// Align `x` up to `align` (a power of two; 0/1 means no alignment).
pub fn align_up(x: u64, align: u64) -> Option<u64> {
    if align <= 1 {
        return Some(x);
    }
    let mask = align - 1;
    let add = x.checked_add(mask)?;
    Some(add & !mask)
}

/// First `size`-aligned base of a fitting free hole, scanning holes in
/// ascending order. `align` is the required base alignment (normally the
/// aperture size; a larger power of two is allowed).
pub fn aligned_hole(pool: Window, used: &[Window], size: u64, align: u64) -> Option<u64> {
    if size == 0 {
        return None;
    }
    let align = align.max(1);
    for h in free_holes(pool, used) {
        if h.len() < size {
            continue;
        }
        let start = align_up(h.start, align)?;
        let end = start.checked_add(size - 1)?;
        if end <= h.end {
            return Some(start);
        }
    }
    None
}

/// Largest power-of-two divisor of `x` (0 for 0). A BAR can only be
/// enlarged up to this factor without moving its base.
pub fn largest_pow2_factor(x: u64) -> u64 {
    if x == 0 {
        0
    } else {
        1u64 << x.trailing_zeros()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(start: u64, len: u64) -> Window {
        Window::from_start_len(start, len).unwrap()
    }

    #[test]
    fn merge_coalesces_overlap_and_adjacency() {
        let m = merge_windows(&[w(0x1000, 0x1000), w(0x2000, 0x1000), w(0x1800, 0x1000)]);
        assert_eq!(m, alloc::vec![w(0x1000, 0x2000)]);
    }

    #[test]
    fn holes_subtract_clipped_occupancy() {
        let pool = w(0x1000, 0x4000); // 0x1000..0x4fff
        let holes = free_holes(pool, &[w(0x2000, 0x1000)]);
        assert_eq!(holes, alloc::vec![w(0x1000, 0x1000), w(0x3000, 0x2000)]);
    }

    #[test]
    fn largest_hole_respects_min_len() {
        let pool = w(0x1000, 0x4000);
        let used = [w(0x2000, 0x1000)];
        assert_eq!(largest_hole(pool, &used, 0x1000), Some(w(0x3000, 0x2000)));
        assert_eq!(largest_hole(pool, &used, 0x2001), None);
    }

    #[test]
    fn aligned_hole_skips_misaligned_start() {
        let pool = w(0x1000, 0x8000); // start is not 2G-aligned
        let got = aligned_hole(pool, &[], 0x2000_0000, 0x2000_0000);
        assert_eq!(got, None);
        let pool2 = w(0x8000_0000, 0x8000_0000);
        let got2 = aligned_hole(pool2, &[], 0x2000_0000, 0x2000_0000);
        assert_eq!(got2, Some(0x8000_0000));
    }

    #[test]
    fn fragmentation_is_not_total_free_bytes() {
        let pool = w(0x1000, 0x4000);
        let used = [w(0x2000, 0x1000), w(0x3800, 0x1000)];
        // 0x1000..0x1fff, 0x3000..0x37ff and 0x4800..0x4fff are free.
        let holes = free_holes(pool, &used);
        assert_eq!(
            holes,
            alloc::vec![w(0x1000, 0x1000), w(0x3000, 0x800), w(0x4800, 0x800)]
        );
        assert_eq!(aligned_hole(pool, &used, 0x1000, 0x1000), Some(0x1000));
        assert_eq!(aligned_hole(pool, &used, 0x1001, 0x1001), None);
    }

    #[test]
    fn pow2_factor_is_the_floor_alignment() {
        assert_eq!(largest_pow2_factor(0x5000_0000), 0x1000_0000);
        assert_eq!(largest_pow2_factor(0x6000_0000_0), 0x2000_0000_0);
        assert_eq!(largest_pow2_factor(0), 0);
    }
}
