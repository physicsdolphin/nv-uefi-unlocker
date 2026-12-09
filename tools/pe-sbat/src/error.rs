//! Stable refusal codes and human-readable detail for the CLI.
//!
//! The `E_*` strings are part of the tool's contract: scripts and issue
//! reports grep them, so do not rename an existing code.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NotPe(&'static str),
    BadMagic(u16),
    Signed { offset: u32, size: u32 },
    SbatExists,
    NoHeaderRoom { need: usize, have: usize },
    BadAlign(&'static str),
    Overflow(&'static str),
    BadSbat(&'static str),
    OutputExists,
    SamePath,
    Truncated(&'static str),
    BadSectionCount(u16),
    BadLayout(&'static str),
    Verify(String),
    Io(String),
    Usage(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotPe(_) => "E_NOT_PE",
            Self::BadMagic(_) => "E_BAD_MAGIC",
            Self::Signed { .. } => "E_SIGNED",
            Self::SbatExists => "E_EXISTS",
            Self::NoHeaderRoom { .. } => "E_NO_HEADER_ROOM",
            Self::BadAlign(_) => "E_BAD_ALIGN",
            Self::Overflow(_) => "E_OVERFLOW",
            Self::BadSbat(_) => "E_BAD_SBAT",
            Self::OutputExists => "E_OUTPUT_EXISTS",
            Self::SamePath => "E_SAME_PATH",
            Self::Truncated(_) => "E_TRUNCATED",
            Self::BadSectionCount(_) => "E_BAD_SECTION_COUNT",
            Self::BadLayout(_) => "E_BAD_LAYOUT",
            Self::Verify(_) => "E_VERIFY",
            Self::Io(_) => "E_IO",
            Self::Usage(_) => "E_USAGE",
        }
    }

    pub fn is_usage(&self) -> bool {
        matches!(self, Self::Usage(_))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPe(why) => write!(f, "not a PE image: {why}"),
            Self::BadMagic(magic) => {
                write!(f, "unsupported PE optional-header magic 0x{magic:04x}")
            }
            Self::Signed { offset, size } => write!(
                f,
                "input is already signed (certificate table at 0x{offset:x}, size 0x{size:x}); patch before signing"
            ),
            Self::SbatExists => write!(f, "input already has a .sbat section"),
            Self::NoHeaderRoom { need, have } => write!(
                f,
                "no room for a 40-byte section entry: need 0x{need:x} bytes before raw data, have 0x{have:x}"
            ),
            Self::BadAlign(which) => write!(f, "{which} is zero or not a power of two"),
            Self::Overflow(what) => write!(f, "{what} overflows u32"),
            Self::BadSbat(why) => write!(f, "invalid SBAT text: {why}"),
            Self::OutputExists => write!(f, "output already exists (use --force to replace it)"),
            Self::SamePath => write!(f, "input and output are the same path"),
            Self::Truncated(what) => write!(f, "truncated PE: {what}"),
            Self::BadSectionCount(n) => {
                write!(f, "unsupported section count {n} (expected 1..=96)")
            }
            Self::BadLayout(why) => write!(f, "malformed PE layout: {why}"),
            Self::Verify(why) => write!(f, "verification failed: {why}"),
            Self::Io(why) => write!(f, "I/O error: {why}"),
            Self::Usage(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}
