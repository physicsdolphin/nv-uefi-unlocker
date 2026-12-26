//! Slow-console (GOP text mirror) detection / console-mode policy
//! reference logic (issue #360).
//!
//! `loader/src/console_auto_core.rs` mirrors this body textually (loader is
//! UEFI-target-only and cannot run host tests; sim is the test bench). Keep
//! the two bodies identical when changing window/threshold/median/mirror
//! semantics.
//!
//! Model: `DualLogger::log` measures ONLY the console mirror call of each
//! actually-mirrored line (ms via the rdtsc clock) and feeds the last
//! `WINDOW_LINES` samples into this sliding window. Once the window is full
//! (16 samples), a median above `threshold_ms` latches the trigger: the
//! caller disables the console mirror for the rest of the run (file log
//! continues). The median makes isolated slow outliers harmless: one 5 s
//! hiccup among fast lines does not move the median.
//!
//! Modes (`console = on|auto|off`):
//! - `On`: mirror always (auto detection disabled - `record` is a no-op);
//! - `Auto` (default): mirror until the detector latches a trigger;
//! - `Off`: never mirror from boot (manual silent mode).

pub const WINDOW_LINES: usize = 16;
pub const DEFAULT_THRESHOLD_MS: u64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleMode {
    On,
    Auto,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleAuto {
    window: [u64; WINDOW_LINES],
    next: usize,
    filled: usize,
    threshold_ms: u64,
    mode: ConsoleMode,
    triggered: bool,
}

impl ConsoleAuto {
    pub const fn new() -> Self {
        Self {
            window: [0; WINDOW_LINES],
            next: 0,
            filled: 0,
            threshold_ms: DEFAULT_THRESHOLD_MS,
            mode: ConsoleMode::Auto,
            triggered: false,
        }
    }

    pub fn set_mode(&mut self, mode: ConsoleMode) {
        self.mode = mode;
    }

    pub fn set_threshold_ms(&mut self, threshold_ms: u64) {
        self.threshold_ms = threshold_ms;
    }

    #[allow(dead_code)]
    pub fn mode(&self) -> ConsoleMode {
        self.mode
    }

    pub fn threshold_ms(&self) -> u64 {
        self.threshold_ms
    }

    /// Detection is active only in Auto mode and only until the trigger
    /// has latched.
    pub fn enabled(&self) -> bool {
        self.mode == ConsoleMode::Auto && !self.triggered
    }

    #[allow(dead_code)]
    pub fn triggered(&self) -> bool {
        self.triggered
    }

    #[allow(dead_code)]
    pub fn sample_count(&self) -> usize {
        self.filled
    }

    /// Feed one mirrored console line duration (milliseconds). Before 16
    /// samples this returns None; once the window is full the median of
    /// the last 16 samples is compared against `threshold_ms` and a strict
    /// `>` latches the trigger, returning the triggering median.
    /// Disabled (non-Auto) or already-triggered detectors ignore samples.
    pub fn record(&mut self, ms: u64) -> Option<u64> {
        if !self.enabled() {
            return None;
        }
        self.window[self.next] = ms;
        self.next = (self.next + 1) % WINDOW_LINES;
        if self.filled < WINDOW_LINES {
            self.filled += 1;
        }
        if self.filled < WINDOW_LINES {
            return None;
        }
        let median = self.median_ms()?;
        if median > self.threshold_ms {
            self.triggered = true;
            Some(median)
        } else {
            None
        }
    }

    /// Median of the last 16 samples (even count: floor average of the two
    /// middle values). None until the window is full.
    pub fn median_ms(&self) -> Option<u64> {
        if self.filled < WINDOW_LINES {
            return None;
        }
        let mut sorted = self.window;
        for i in 1..sorted.len() {
            let mut j = i;
            while j > 0 && sorted[j - 1] > sorted[j] {
                sorted.swap(j - 1, j);
                j -= 1;
            }
        }
        sorted_median(&sorted)
    }
}

/// Median of an already-sorted slice (even length: floor average of the two
/// middle values; odd length: the middle value). Empty -> None.
pub fn sorted_median(sorted: &[u64]) -> Option<u64> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    let mid = n / 2;
    if n % 2 == 1 {
        Some(sorted[mid])
    } else {
        let lo = sorted[mid - 1];
        let hi = sorted[mid];
        Some(lo + (hi - lo) / 2)
    }
}

/// Whether the console mirror may be called at all. `detach_muted` is the
/// console-disconnect gate (#122/#170); `auto_muted` is the latched
/// CONSOLE-AUTO trigger. Off never mirrors; On ignores auto_muted (the
/// detector never runs in On); Auto mirrors until the trigger latches.
pub fn mirror_enabled(mode: ConsoleMode, detach_muted: bool, auto_muted: bool) -> bool {
    match mode {
        ConsoleMode::Off => false,
        ConsoleMode::On => !detach_muted,
        ConsoleMode::Auto => !detach_muted && !auto_muted,
    }
}

/// Full per-line mirror decision, including the quiet whitelist.
pub fn should_mirror(
    mode: ConsoleMode,
    detach_muted: bool,
    auto_muted: bool,
    quiet: bool,
    line_visible: bool,
) -> bool {
    mirror_enabled(mode, detach_muted, auto_muted) && (!quiet || line_visible)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fewer_than_16_samples_does_nothing() {
        let mut a = ConsoleAuto::new();
        for _ in 0..WINDOW_LINES - 1 {
            assert_eq!(a.record(500), None);
        }
        assert_eq!(a.sample_count(), 15);
        assert_eq!(a.median_ms(), None);
        assert!(!a.triggered());
        assert!(a.enabled());
    }

    #[test]
    fn sixteen_slow_lines_trigger_once() {
        let mut a = ConsoleAuto::new();
        for i in 0..WINDOW_LINES - 1 {
            assert_eq!(a.record(422), None, "sample {i}");
        }
        assert_eq!(a.record(422), Some(422));
        assert!(a.triggered());
        assert!(!a.enabled());
        assert_eq!(a.sample_count(), WINDOW_LINES);
        // Latched: further samples are ignored and no second trigger.
        assert_eq!(a.record(5), None);
        assert_eq!(a.record(5000), None);
        assert_eq!(a.median_ms(), Some(422));
    }

    #[test]
    fn single_outlier_among_fast_lines_does_not_trigger() {
        let mut a = ConsoleAuto::new();
        assert_eq!(a.record(5000), None);
        for _ in 0..WINDOW_LINES - 1 {
            assert_eq!(a.record(5), None);
        }
        assert!(!a.triggered());
        assert_eq!(a.median_ms(), Some(5));
        // The outlier ages out as later fast lines slide through.
        for _ in 0..WINDOW_LINES {
            assert_eq!(a.record(5), None);
        }
        assert!(!a.triggered());
        assert_eq!(a.median_ms(), Some(5));
    }

    #[test]
    fn slow_prefix_then_fast_lines_recovers_window() {
        // 7 slow lines never fill the window; the remaining 9 fast samples
        // make the full-window median fast (indices 7/8 are both 5).
        let mut a = ConsoleAuto::new();
        for _ in 0..7 {
            assert_eq!(a.record(500), None);
        }
        for _ in 0..9 {
            assert_eq!(a.record(5), None);
        }
        assert!(!a.triggered());
        assert_eq!(a.median_ms(), Some(5));
        // 8 slow + 8 fast is 50/50 and the even median crosses the
        // threshold ((5+500)/2 = 252) - documents the boundary shape.
        let mut b = ConsoleAuto::new();
        for _ in 0..8 {
            assert_eq!(b.record(500), None);
        }
        for _ in 0..7 {
            assert_eq!(b.record(5), None);
        }
        assert_eq!(b.record(5), Some(252));
        assert!(b.triggered());
    }

    #[test]
    fn threshold_override_changes_trigger_and_is_strict() {
        let mut a = ConsoleAuto::new();
        a.set_threshold_ms(200);
        assert_eq!(a.threshold_ms(), 200);
        for _ in 0..WINDOW_LINES - 1 {
            assert_eq!(a.record(200), None);
        }
        // Median == threshold does not trigger (strict >).
        assert_eq!(a.record(200), None);
        assert!(!a.triggered());
        let mut b = ConsoleAuto::new();
        b.set_threshold_ms(200);
        for _ in 0..WINDOW_LINES - 1 {
            assert_eq!(b.record(201), None);
        }
        assert_eq!(b.record(201), Some(201));
        assert!(b.triggered());
        let c = ConsoleAuto::new();
        assert_eq!(c.threshold_ms(), 100);
    }

    #[test]
    fn mode_on_never_triggers_and_mirrors() {
        let mut a = ConsoleAuto::new();
        a.set_mode(ConsoleMode::On);
        assert!(!a.enabled());
        for _ in 0..(WINDOW_LINES * 4) {
            assert_eq!(a.record(5000), None);
        }
        assert!(!a.triggered());
        assert_eq!(a.sample_count(), 0);
        assert!(mirror_enabled(ConsoleMode::On, false, false));
        assert!(mirror_enabled(ConsoleMode::On, false, true), "On ignores auto_muted");
        assert!(!mirror_enabled(ConsoleMode::On, true, false), "detach gate still applies");
        assert!(should_mirror(ConsoleMode::On, false, false, false, false));
    }

    #[test]
    fn mode_auto_triggers_and_then_mute_latches() {
        let mut a = ConsoleAuto::new();
        assert_eq!(a.mode(), ConsoleMode::Auto);
        assert!(mirror_enabled(ConsoleMode::Auto, false, false));
        for _ in 0..WINDOW_LINES - 1 {
            assert_eq!(a.record(150), None);
        }
        assert_eq!(a.record(150), Some(150));
        // The trigger is latched in the detector; the caller latches the
        // mirror decision (auto_muted) and never re-enables it.
        assert!(mirror_enabled(ConsoleMode::Auto, false, false));
        assert!(!mirror_enabled(ConsoleMode::Auto, false, true));
        assert!(!should_mirror(ConsoleMode::Auto, false, true, false, true));
        // Detach gate still mutes before any trigger.
        assert!(!mirror_enabled(ConsoleMode::Auto, true, false));
    }

    #[test]
    fn mode_off_never_mirrors_and_never_triggers() {
        let mut a = ConsoleAuto::new();
        a.set_mode(ConsoleMode::Off);
        assert!(!a.enabled());
        for _ in 0..(WINDOW_LINES * 4) {
            assert_eq!(a.record(5000), None);
        }
        assert!(!a.triggered());
        assert_eq!(a.sample_count(), 0);
        assert!(!mirror_enabled(ConsoleMode::Off, false, false));
        assert!(!should_mirror(ConsoleMode::Off, false, false, false, true));
    }

    #[test]
    fn quiet_whitelist_gates_mirroring() {
        assert!(!should_mirror(ConsoleMode::Auto, false, false, true, false));
        assert!(should_mirror(ConsoleMode::Auto, false, false, true, true));
        assert!(should_mirror(ConsoleMode::Auto, false, false, false, false));
    }

    #[test]
    fn median_math_even_and_odd_counts() {
        assert_eq!(sorted_median(&[]), None);
        assert_eq!(sorted_median(&[10]), Some(10));
        assert_eq!(sorted_median(&[10, 20]), Some(15));
        assert_eq!(sorted_median(&[10, 20, 30]), Some(20));
        // Floor average of the two middle values for an even count.
        assert_eq!(sorted_median(&[1, 2, 3, 4]), Some(2));
        assert_eq!(sorted_median(&[10, 10, 20, 30]), Some(15));
        // Overflow-safe even average.
        assert_eq!(sorted_median(&[u64::MAX - 1, u64::MAX]), Some(u64::MAX - 1));
        // Full 16-value window median (even count: 8th/9th values 8 and 9).
        let mut a = ConsoleAuto::new();
        a.set_threshold_ms(1000);
        for v in 1..=(WINDOW_LINES as u64) {
            assert_eq!(a.record(v), None);
        }
        assert_eq!(a.median_ms(), Some(8));
    }
}
