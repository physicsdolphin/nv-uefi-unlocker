//! Native PE32/PE32+ `.sbat` append and verification for Secure Boot
//! Route B. Host-side only: no signing, no keys, no USB/NVRAM, no GPU.

pub mod error;
pub mod hash;
pub mod patch;
pub mod pe;
pub mod sbat;
