//! Pure slow-console (GOP text mirror) detection and console-mode policy
//! logic (issue #360).
//!
//! Mirrored textually in `sim/src/console_auto.rs` (loader is UEFI-target-
//! only and cannot run host tests; sim is the test bench). Keep the two
//! bodies identical when changing window/threshold/median/mirror semantics.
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
