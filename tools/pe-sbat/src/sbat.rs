//! SBAT text input validation. The bytes are appended verbatim; the tool
//! never rewrites or normalizes the CSV.

use crate::error::Error;
use std::fs;
use std::path::Path;

pub const MAX_SBAT_LEN: usize = 1024 * 1024;

pub fn validate(bytes: &[u8]) -> Result<(), Error> {
    if bytes.is_empty() {
        return Err(Error::BadSbat("empty file"));
    }
    if bytes.len() > MAX_SBAT_LEN {
        return Err(Error::BadSbat("larger than 1 MiB"));
    }
    if bytes.contains(&0) {
        return Err(Error::BadSbat("contains a NUL byte"));
    }
    std::str::from_utf8(bytes).map_err(|_| Error::BadSbat("not valid UTF-8"))?;
    Ok(())
}

pub fn read(path: &Path) -> Result<Vec<u8>, Error> {
    let bytes =
        fs::read(path).map_err(|e| Error::Io(format!("cannot read '{}': {e}", path.display())))?;
    validate(&bytes)?;
    Ok(bytes)
}
