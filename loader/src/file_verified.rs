//! Shared verified-write helper for boot-volume evidence files.
//!
//! UEFI `CreateReadWrite` does not truncate an existing file, and a
//! successful `write()`/`flush()` is not proof that the complete byte
//! sequence landed. Every evidence/report/dump write therefore follows
//! one sequence:
//! 1. zero any stale file via `FileInfo.SetInfo(size=0)`;
//! 2. write + flush;
//! 3. read back `FileInfo.file_size()` and require `data.len()`;
//! 4. on truncate failure or size mismatch, delete the stale/partial file
//!    and retry the write once (the normal path never deletes, keeping
//!    the vvfat-safe behavior).
//!
//! Success is returned only after the file-size readback matches.

use log::info;
use uefi::proto::media::file::{
    Directory, File as _, FileAttribute, FileInfo, FileMode,
};
use uefi::CStr16;

/// Aligned `FileInfo` scratch buffer (the protocol requires 8-byte alignment).
#[repr(align(8))]
struct InfoBuf([u8; 256]);

/// Zero a stale file via FileInfo SetInfo(size=0). Returns true when the
/// file is safe to write (including when no old file exists), false when
/// truncation failed and the caller must fall back to delete+retry.
fn truncate_file(
    root: &mut Directory,
    name: &CStr16,
    log_tag: &str,
) -> bool {
    match root.open(name, FileMode::ReadWrite, FileAttribute::empty()) {
        Ok(h) => {
            let Some(mut f) = h.into_regular_file() else {
                info!("{log_tag}: {name}: truncate skipped (not a regular file)");
                return false;
            };
            let mut read_buf = InfoBuf([0u8; 256]);
            match f.get_info::<FileInfo>(&mut read_buf.0) {
                Ok(info) => {
                    let attribute = info.attribute();
                    let new_name = uefi::CString16::from(name);
                    let mut info_buf = InfoBuf([0u8; 256]);
                    match FileInfo::new(
                        &mut info_buf.0,
                        0,
                        0,
                        uefi::runtime::Time::invalid(),
                        uefi::runtime::Time::invalid(),
                        uefi::runtime::Time::invalid(),
                        attribute,
                        &new_name,
                    ) {
                        Ok(new_info) => match f.set_info(new_info) {
                            Ok(()) => {
                                info!("{log_tag}: {name}: stale tail truncated (SetInfo size=0)");
                                true
                            }
                            Err(e) => {
                                info!(
                                    "{log_tag}: {name}: truncate FAILED (SetInfo: {:?})",
                                    e.status()
                                );
                                false
                            }
                        },
                        Err(_) => {
                            info!("{log_tag}: {name}: truncate FAILED (FileInfo build)");
                            false
                        }
                    }
                }
                Err(e) => {
                    info!(
                        "{log_tag}: {name}: truncate FAILED (get_info: {:?})",
                        e.status()
                    );
                    false
                }
            }
        }
        Err(e) if e.status() == uefi::Status::NOT_FOUND => {
            info!("{log_tag}: {name}: no existing file to truncate");
            true
        }
        Err(e) => {
            info!(
                "{log_tag}: {name}: no existing file to truncate (open: {:?})",
                e.status()
            );
            false
        }
    }
}

/// Delete a stale/partial evidence file (failure fallback only; normal
/// writes use SetInfo(size=0) and avoid delete for vvfat safety).
fn delete_file(root: &mut Directory, name: &CStr16, log_tag: &str) -> bool {
    match root.open(name, FileMode::ReadWrite, FileAttribute::empty()) {
        Ok(h) => {
            let Some(f) = h.into_regular_file() else {
                info!("{log_tag}: {name}: delete skipped (not a regular file)");
                return false;
            };
            match f.delete() {
                Ok(()) => {
                    info!("{log_tag}: {name}: stale file deleted for retry");
                    true
                }
                Err(e) => {
                    info!("{log_tag}: {name}: delete FAILED: {:?}", e.status());
                    false
                }
            }
        }
        Err(e) if e.status() == uefi::Status::NOT_FOUND => true,
        Err(e) => {
            info!("{log_tag}: {name}: delete open FAILED: {:?}", e.status());
            false
        }
    }
}

/// Write `data` to `name` on `root` and verify the post-write FileInfo
/// size equals `data.len()`. On truncate failure or size mismatch, delete
/// the stale/partial file and retry once. Returns `Ok(())` only after the
/// written length is verified; otherwise returns the final failure reason.
pub(crate) fn write_verified(
    root: &mut Directory,
    name: &CStr16,
    data: &[u8],
    log_tag: &str,
) -> Result<(), &'static str> {
    let mut fail_reason: &'static str = "write/size verify failed";
    for attempt in 0..2 {
        if !truncate_file(root, name, log_tag) {
            info!("{log_tag}: {name}: truncate failed - deleting old file and retrying");
            delete_file(root, name, log_tag);
        }
        let mut verified = false;
        {
            match root
                .open(name, FileMode::CreateReadWrite, FileAttribute::empty())
                .ok()
                .and_then(|h| h.into_regular_file())
            {
                Some(mut f) => match f.write(data) {
                    Ok(_) => match f.flush() {
                        Ok(_) => {
                            let mut info_buf = InfoBuf([0u8; 256]);
                            match f.get_info::<FileInfo>(&mut info_buf.0) {
                                Ok(info) if info.file_size() as usize == data.len() => {
                                    verified = true;
                                }
                                Ok(info) => {
                                    fail_reason = "size verify failed";
                                    info!(
                                        "{log_tag}: {name}: size verify FAILED (expected {} bytes, got {} bytes)",
                                        data.len(),
                                        info.file_size()
                                    );
                                }
                                Err(e) => {
                                    fail_reason = "size verify get_info failed";
                                    info!(
                                        "{log_tag}: {name}: size verify FAILED (get_info: {:?})",
                                        e.status()
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            fail_reason = "flush failed";
                            info!("{log_tag}: {name}: flush FAILED: {:?}", e.status());
                        }
                    },
                    Err(e) => {
                        fail_reason = "write failed";
                        info!("{log_tag}: {name}: write FAILED: {:?}", e.status());
                    }
                },
                None => {
                    fail_reason = "create failed";
                    info!("{log_tag}: {name}: create failed");
                }
            }
        }
        if verified {
            return Ok(());
        }
        if attempt == 0 {
            info!(
                "{log_tag}: {name}: write/size verify FAILED - deleting old file and retrying once"
            );
            delete_file(root, name, log_tag);
        } else {
            info!("{log_tag}: {name}: write/size verify FAILED after delete+retry");
            delete_file(root, name, log_tag);
        }
    }
    Err(fail_reason)
}
