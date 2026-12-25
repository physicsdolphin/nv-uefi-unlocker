//! NVIDIA RM PCIe-speed request over the already-loaded Windows kernel
//! driver (`nvlddmkm.sys`), without a third-party driver.
//!
//! GPL-2.0-only behavior port of Cyridd/cmpunlocker's proven Windows wire
//! logic (`windows/tools/40hxcore/{rm_wire.go,rm_windows.go}`, MIT):
//! `\\.\NvAdminDevice` (IOCTL 0x08DE0004 enum adapters, 0x08DE0008 escape,
//! NVOS21/NVOS62/NVOS63 envelopes), with a `D3DKMTEscape` (gdi32.dll,
//! D3DKMTEnumAdapters2) fallback.
//!
//! Flow per adapter: open NV01_ROOT_CLIENT, attach all GPU IDs, query
//! NV0000_CTRL_GPU_GET_ID_INFO + allocate NV01_DEVICE_0 / NV20_SUBDEVICE_0,
//! identify the CMP 40HX through NV2080_CTRL_CMD_BUS_GET_PCI_INFO
//! (`devID == 0x1F0B10DE`), read NV2080_CTRL_CMD_BUS_GET_INFO_V2 before and
//! after, and issue NV2080_CTRL_CMD_BUS_SET_PCIE_SPEED (`0x20801805`) with
//! speed 2 then 3, retrying transient RM statuses (0x03/0x55/0x63, and
//! 0x56 only while `SPEED_CHANGES_DISABLED` is clear). The verdict is the
//! post-switch `BUS_GET_INFO_V2` link speed/width read-back.
//!
//! This module only issues RM escapes; it never touches the ESP, scheduled
//! tasks, or any driver service. All packet builders/parsers are pure and
//! unit-tested; transports implement `RmTransport` so a mock can exercise the
//! 2 -> 3 sequence and retry logic without hardware.

use super::{last_err, wide, win};
use std::ffi::c_void;
use std::ptr;

pub const IOCTL_NVADMIN_ENUM_ADAPTERS: u32 = 0x08DE_0004;
pub const IOCTL_NVADMIN_ESCAPE: u32 = 0x08DE_0008;
const NVADMIN_MODE_WDDM: u32 = 1;
const NVADMIN_MODE_TCC: u32 = 2;
const NVADMIN_HEADER_BYTES: usize = 0x0C;

const NVL_ESC_SIGNATURE: u32 = 0x4E56_4441; // "NVDA"
const NVL_ESC_VERSION12: u32 = 0x0001_0002;
const NVL_ESC_CLIENT_SIGNATURE: u32 = 0x4E56_2A2A; // "NV**"
const NVL_ESC_HEADER_BYTES: usize = 0x30;

const ESC_RM_ALLOC_NVOS21: u32 = 0x0500_0003;
const ESC_RM_FREE: u32 = 0x0500_000C;
const ESC_RM_CONTROL: u32 = 0x0500_0024;
const ESC_RM_ALLOC_INLINE: u32 = 0x0500_002A; // NVOS62 + inline params
const ESC_RM_CONTROL_INLINE: u32 = 0x0500_002B; // NVOS63 + inline params
const RM_ALLOC_INLINE_HEADER_BYTES: usize = 24;
const RM_CONTROL_INLINE_HEADER_BYTES: usize = 20;
const RM_ALLOC21_BYTES: usize = 32;
const RM_CONTROL54_BYTES: usize = 32;
const RM_FREE_BYTES: usize = 16;

const NV01_ROOT_CLIENT: u32 = 0x0000_0041;
const NV01_DEVICE_0: u32 = 0x0000_0080;
const NV20_SUBDEVICE_0: u32 = 0x0000_2080;
pub const CMP40_PCI_DEV_ID: u32 = 0x1F0B_10DE;
const RM_INVALID_GPU_ID: u32 = 0xFFFF_FFFF;
const RM_ATTACH_ALL_IDS: u32 = 0x0000_FFFF;
const RM_MAX_GPU_IDS: usize = 32;
const RM_BUS_INFO_MAX_LEN: usize = 0x34;

const CMD_GPU_GET_ATTACHED_IDS: u32 = 0x0000_0201;
const CMD_GPU_GET_ID_INFO: u32 = 0x0000_0202;
const CMD_GPU_ATTACH_IDS: u32 = 0x0000_0215;
const CMD_GPU_GET_PCI_INFO: u32 = 0x0000_021B;
const CMD_BUS_GET_PCI_INFO: u32 = 0x2080_1801;
pub const CMD_BUS_SET_PCIE_SPEED: u32 = 0x2080_1805;
const CMD_BUS_GET_INFO_V2: u32 = 0x2080_1823;
const BUS_INFO_IDX_PCIE_GPU_LINK_CAPS: u32 = 3;
const BUS_INFO_IDX_PCIE_GPU_LINK_CTRL_STATUS: u32 = 7;
const BUS_INFO_IDX_PCIE_GEN_INFO: u32 = 0x2D;

pub const NV_ERR_BUSY_RETRY: u32 = 0x03;
pub const NV_ERR_NOT_READY: u32 = 0x55;
pub const NV_ERR_NOT_SUPPORTED: u32 = 0x56;
pub const NV_ERR_STATE_IN_USE: u32 = 0x63;

pub const GEN3_DEFAULT_RETRIES: u32 = 15;
pub const GEN3_DEFAULT_RETRY_DELAY_MS: u32 = 1000;
pub const GEN3_GEN2_SETTLE_MS: u32 = 200;

fn le16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(buf[off..off + 2].try_into().unwrap())
}

fn le32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

#[cfg(test)]
fn put16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(buf: &mut [u8], off: usize, v: u64) {
    buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

// ---------------------------------------------------------------- pure wire code

fn write_nvl_escape_header(buf: &mut [u8], escape_id: u32) {
    let len = buf.len() as u32;
    for byte in &mut buf[..NVL_ESC_HEADER_BYTES] {
        *byte = 0;
    }
    put32(buf, 0x00, NVL_ESC_SIGNATURE);
    put32(buf, 0x04, NVL_ESC_VERSION12);
    put32(buf, 0x08, len);
    put32(buf, 0x0C, NVL_ESC_CLIENT_SIGNATURE);
    put32(buf, 0x10, escape_id);
}

fn read_nvl_escape_result(buf: &[u8]) -> i32 {
    if buf.len() < NVL_ESC_HEADER_BYTES {
        return -1;
    }
    le32(buf, 0x2C) as i32
}

fn build_nvadmin_enum_adapters(mode: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 0x88];
    put32(&mut buf, 0x00, mode);
    buf
}

fn parse_nvadmin_enum_adapters(buf: &[u8]) -> Result<Vec<u32>, String> {
    if buf.len() < 0x88 {
        return Err("short NvAdminEnumAdapters buffer".into());
    }
    let count = le32(buf, 0x04).min(32);
    Ok((0..count).map(|i| le32(buf, 0x08 + i as usize * 4)).collect())
}

fn wrap_nvadmin_escape(adapter_id: u32, escape: &[u8]) -> Vec<u8> {
    let mut buf = vec![0u8; NVADMIN_HEADER_BYTES + escape.len()];
    put32(&mut buf, 0x00, adapter_id);
    put32(&mut buf, 0x04, 0);
    put32(&mut buf, 0x08, escape.len() as u32);
    buf[NVADMIN_HEADER_BYTES..].copy_from_slice(escape);
    buf
}

fn build_rm_alloc_inline_packet(
    h_root: u32,
    h_parent: u32,
    h_new: u32,
    class: u32,
    params: &[u8],
) -> Vec<u8> {
    let mut buf = vec![0u8; NVL_ESC_HEADER_BYTES + RM_ALLOC_INLINE_HEADER_BYTES + params.len()];
    write_nvl_escape_header(&mut buf, ESC_RM_ALLOC_INLINE);
    let p = NVL_ESC_HEADER_BYTES;
    put32(&mut buf, p + 0x00, h_root);
    put32(&mut buf, p + 0x04, h_parent);
    put32(&mut buf, p + 0x08, h_new);
    put32(&mut buf, p + 0x0C, class);
    put32(&mut buf, p + 0x10, params.len() as u32);
    put32(&mut buf, p + 0x14, 0);
    buf[p + RM_ALLOC_INLINE_HEADER_BYTES..].copy_from_slice(params);
    buf
}

fn parse_rm_alloc_inline_packet(
    buf: &[u8],
    params_out: &mut [u8],
) -> Result<(u32, u32, i32), String> {
    let need = NVL_ESC_HEADER_BYTES + RM_ALLOC_INLINE_HEADER_BYTES + params_out.len();
    if buf.len() < need {
        return Err(format!(
            "short RM_ALLOC_INLINE reply: {} < {need}",
            buf.len()
        ));
    }
    let esc_result = read_nvl_escape_result(buf);
    let p = NVL_ESC_HEADER_BYTES;
    let h_new = le32(buf, p + 0x08);
    let status = le32(buf, p + 0x14);
    params_out.copy_from_slice(
        &buf[p + RM_ALLOC_INLINE_HEADER_BYTES..p + RM_ALLOC_INLINE_HEADER_BYTES + params_out.len()],
    );
    Ok((h_new, status, esc_result))
}

fn build_rm_control_inline_packet(
    h_client: u32,
    h_object: u32,
    cmd: u32,
    params: &[u8],
) -> Vec<u8> {
    let mut buf = vec![0u8; NVL_ESC_HEADER_BYTES + RM_CONTROL_INLINE_HEADER_BYTES + params.len()];
    write_nvl_escape_header(&mut buf, ESC_RM_CONTROL_INLINE);
    let p = NVL_ESC_HEADER_BYTES;
    put32(&mut buf, p + 0x00, h_client);
    put32(&mut buf, p + 0x04, h_object);
    put32(&mut buf, p + 0x08, cmd);
    put32(&mut buf, p + 0x0C, params.len() as u32);
    put32(&mut buf, p + 0x10, 0);
    buf[p + RM_CONTROL_INLINE_HEADER_BYTES..].copy_from_slice(params);
    buf
}

fn parse_rm_control_inline_packet(
    buf: &[u8],
    params_out: &mut [u8],
) -> Result<(u32, i32), String> {
    let need = NVL_ESC_HEADER_BYTES + RM_CONTROL_INLINE_HEADER_BYTES + params_out.len();
    if buf.len() < need {
        return Err(format!(
            "short RM_CONTROL_INLINE reply: {} < {need}",
            buf.len()
        ));
    }
    let esc_result = read_nvl_escape_result(buf);
    let p = NVL_ESC_HEADER_BYTES;
    let status = le32(buf, p + 0x10);
    params_out.copy_from_slice(
        &buf[p + RM_CONTROL_INLINE_HEADER_BYTES
            ..p + RM_CONTROL_INLINE_HEADER_BYTES + params_out.len()],
    );
    Ok((status, esc_result))
}

fn build_rm_alloc21_packet(
    h_root: u32,
    h_parent: u32,
    h_new: u32,
    class: u32,
    params_ptr: u64,
) -> Vec<u8> {
    let mut buf = vec![0u8; NVL_ESC_HEADER_BYTES + RM_ALLOC21_BYTES];
    write_nvl_escape_header(&mut buf, ESC_RM_ALLOC_NVOS21);
    let p = NVL_ESC_HEADER_BYTES;
    put32(&mut buf, p + 0x00, h_root);
    put32(&mut buf, p + 0x04, h_parent);
    put32(&mut buf, p + 0x08, h_new);
    put32(&mut buf, p + 0x0C, class);
    put64(&mut buf, p + 0x10, params_ptr);
    put32(&mut buf, p + 0x18, 0);
    put32(&mut buf, p + 0x1C, 0);
    buf
}

fn parse_rm_alloc21_packet(buf: &[u8]) -> Result<(u32, u32, i32), String> {
    let need = NVL_ESC_HEADER_BYTES + RM_ALLOC21_BYTES;
    if buf.len() < need {
        return Err(format!(
            "short RM_ALLOC_NVOS21 reply: {} < {need}",
            buf.len()
        ));
    }
    let esc_result = read_nvl_escape_result(buf);
    let p = NVL_ESC_HEADER_BYTES;
    Ok((
        le32(buf, p + 0x08),
        le32(buf, p + 0x18),
        esc_result,
    ))
}

fn build_rm_control54_packet(
    h_client: u32,
    h_object: u32,
    cmd: u32,
    params_ptr: u64,
    params_size: u32,
) -> Vec<u8> {
    let mut buf = vec![0u8; NVL_ESC_HEADER_BYTES + RM_CONTROL54_BYTES];
    write_nvl_escape_header(&mut buf, ESC_RM_CONTROL);
    let p = NVL_ESC_HEADER_BYTES;
    put32(&mut buf, p + 0x00, h_client);
    put32(&mut buf, p + 0x04, h_object);
    put32(&mut buf, p + 0x08, cmd);
    put32(&mut buf, p + 0x0C, 0);
    put64(&mut buf, p + 0x10, params_ptr);
    put32(&mut buf, p + 0x18, params_size);
    put32(&mut buf, p + 0x1C, 0);
    buf
}

fn parse_rm_control54_packet(buf: &[u8]) -> Result<(u32, i32), String> {
    let need = NVL_ESC_HEADER_BYTES + RM_CONTROL54_BYTES;
    if buf.len() < need {
        return Err(format!(
            "short RM_CONTROL reply: {} < {need}",
            buf.len()
        ));
    }
    let esc_result = read_nvl_escape_result(buf);
    let p = NVL_ESC_HEADER_BYTES;
    Ok((le32(buf, p + 0x1C), esc_result))
}

fn build_rm_free_packet(h_root: u32, h_parent: u32, h_object: u32) -> Vec<u8> {
    let mut buf = vec![0u8; NVL_ESC_HEADER_BYTES + RM_FREE_BYTES];
    write_nvl_escape_header(&mut buf, ESC_RM_FREE);
    let p = NVL_ESC_HEADER_BYTES;
    put32(&mut buf, p + 0x00, h_root);
    put32(&mut buf, p + 0x04, h_parent);
    put32(&mut buf, p + 0x08, h_object);
    put32(&mut buf, p + 0x0C, 0);
    buf
}

fn build_attach_all_ids_params() -> Vec<u8> {
    let mut buf = vec![0u8; 132];
    put32(&mut buf, 0, RM_ATTACH_ALL_IDS);
    put32(&mut buf, 4, RM_INVALID_GPU_ID);
    buf
}

fn parse_attached_ids_params(buf: &[u8]) -> Vec<u32> {
    let mut ids = Vec::new();
    for i in 0..RM_MAX_GPU_IDS {
        if (i + 1) * 4 > buf.len() {
            break;
        }
        let id = le32(buf, i * 4);
        if id == RM_INVALID_GPU_ID || id == 0 {
            break;
        }
        ids.push(id);
    }
    ids
}

fn build_get_id_info_params(gpu_id: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 40];
    put32(&mut buf, 0, gpu_id);
    buf
}

fn parse_get_id_info_params(buf: &[u8]) -> Result<(u32, u32), String> {
    if buf.len() < 40 {
        return Err("short GET_ID_INFO buffer".into());
    }
    Ok((le32(buf, 8), le32(buf, 12)))
}

fn build_get_pci_info_params(gpu_id: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 12];
    put32(&mut buf, 0, gpu_id);
    buf
}

fn parse_get_pci_info_params(buf: &[u8]) -> Result<(u32, u16, u16), String> {
    if buf.len() < 12 {
        return Err("short GET_PCI_INFO buffer".into());
    }
    Ok((le32(buf, 4), le16(buf, 8), le16(buf, 10)))
}

fn build_nv0080_alloc_params(device_id: u32, h_client_share: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 56];
    put32(&mut buf, 0, device_id);
    put32(&mut buf, 4, h_client_share);
    buf
}

fn build_nv2080_alloc_params(subdevice_id: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 4];
    put32(&mut buf, 0, subdevice_id);
    buf
}

fn build_set_pcie_speed_params(speed: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 4];
    put32(&mut buf, 0, speed);
    buf
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RmLinkInfo {
    pub max_speed: u32,
    pub max_width: u32,
    pub cur_speed: u32,
    pub cur_width: u32,
    pub cap_gen: u32,
    pub curr_gen: u32,
    pub gpu_gen: u32,
    pub speed_changes_disabled: bool,
}

impl RmLinkInfo {
    pub fn gen_info_string(&self) -> String {
        if self.cap_gen == 0 {
            "genInfo unavailable".into()
        } else {
            format!(
                "genInfo cap=Gen{} cur=Gen{} gpu=Gen{} speedChangesDisabled={}",
                self.cap_gen,
                self.curr_gen,
                self.gpu_gen,
                self.speed_changes_disabled
            )
        }
    }
}

fn build_bus_get_info_v2_params() -> Vec<u8> {
    let mut buf = vec![0u8; 4 + RM_BUS_INFO_MAX_LEN * 8];
    put32(&mut buf, 0, 3);
    put32(&mut buf, 4, BUS_INFO_IDX_PCIE_GPU_LINK_CAPS);
    put32(&mut buf, 12, BUS_INFO_IDX_PCIE_GPU_LINK_CTRL_STATUS);
    put32(&mut buf, 20, BUS_INFO_IDX_PCIE_GEN_INFO);
    buf
}

fn parse_bus_get_info_v2_params(buf: &[u8]) -> Option<RmLinkInfo> {
    if buf.len() < 4 + 3 * 8 {
        return None;
    }
    let caps = le32(buf, 8);
    let sta = le32(buf, 16);
    let gen = le32(buf, 24);
    Some(RmLinkInfo {
        max_speed: caps & 0xF,
        max_width: (caps >> 4) & 0x3F,
        cur_speed: (sta >> 16) & 0xF,
        cur_width: (sta >> 20) & 0x3F,
        cap_gen: ((gen >> 12) & 0xF) + 1,
        curr_gen: ((gen >> 16) & 0xF) + 1,
        gpu_gen: ((gen >> 20) & 0xF) + 1,
        speed_changes_disabled: gen & (1 << 24) != 0,
    })
}

pub fn gen3_reached(speed: u32) -> bool {
    (3..=6).contains(&speed)
}

pub fn retry_pcie_speed(status: u32, link: &RmLinkInfo) -> bool {
    if status == NV_ERR_NOT_SUPPORTED {
        return !link.speed_changes_disabled;
    }
    matches!(
        status,
        NV_ERR_NOT_READY | NV_ERR_BUSY_RETRY | NV_ERR_STATE_IN_USE
    )
}

fn pcie_speed_error(bdf: &str, target: u32, status: u32, link: &RmLinkInfo) -> String {
    if status == NV_ERR_NOT_SUPPORTED {
        format!(
            "GPU {bdf} SET_PCIE_SPEED({target}) failed: status=0x{status:x} (NV_ERR_NOT_SUPPORTED, {}). Check the driver/RM link status and RMPcieLinkSpeed=0x5",
            link.gen_info_string()
        )
    } else {
        format!("GPU {bdf} SET_PCIE_SPEED({target}) failed: status=0x{status:x}")
    }
}

// ---------------------------------------------------------------- transports

pub trait RmTransport {
    fn name(&self) -> String;
    fn escape(&mut self, buf: &mut [u8]) -> Result<(), String>;
}

impl<T: RmTransport + ?Sized> RmTransport for &mut T {
    fn name(&self) -> String {
        (**self).name()
    }

    fn escape(&mut self, buf: &mut [u8]) -> Result<(), String> {
        (**self).escape(buf)
    }
}

struct RmSession<T: RmTransport> {
    tr: T,
    use_ptr_esc: bool,
    h_client: u32,
}

impl<T: RmTransport> RmSession<T> {
    fn alloc(
        &mut self,
        h_root: u32,
        h_parent: u32,
        h_new: u32,
        class: u32,
        params: &mut [u8],
    ) -> Result<(u32, u32), String> {
        if !self.use_ptr_esc {
            let mut pkt = build_rm_alloc_inline_packet(h_root, h_parent, h_new, class, params);
            self.tr.escape(&mut pkt)?;
            let (mut out_handle, status, esc_result) =
                parse_rm_alloc_inline_packet(&pkt, params)?;
            if esc_result < 1 {
                return Err(format!("RM_ALLOC_INLINE rejected (escResult={esc_result})"));
            }
            if out_handle == 0 && class == NV01_ROOT_CLIENT && params.len() >= 4 {
                out_handle = le32(params, 0);
            }
            Ok((out_handle, status))
        } else {
            let ptr = if params.is_empty() {
                0
            } else {
                params.as_mut_ptr() as u64
            };
            let mut pkt = build_rm_alloc21_packet(h_root, h_parent, h_new, class, ptr);
            self.tr.escape(&mut pkt)?;
            let (mut out_handle, status, esc_result) = parse_rm_alloc21_packet(&pkt)?;
            if esc_result < 1 {
                return Err(format!("RM_ALLOC_NVOS21 rejected (escResult={esc_result})"));
            }
            if out_handle == 0 && class == NV01_ROOT_CLIENT && params.len() >= 4 {
                out_handle = le32(params, 0);
            }
            Ok((out_handle, status))
        }
    }

    fn control(&mut self, h_object: u32, cmd: u32, params: &mut [u8]) -> Result<u32, String> {
        if !self.use_ptr_esc {
            let mut pkt = build_rm_control_inline_packet(self.h_client, h_object, cmd, params);
            self.tr.escape(&mut pkt)?;
            let (status, esc_result) = parse_rm_control_inline_packet(&pkt, params)?;
            if esc_result < 1 {
                return Err(format!(
                    "RM_CONTROL_INLINE(0x{cmd:x}) rejected (escResult={esc_result})"
                ));
            }
            Ok(status)
        } else {
            let ptr = if params.is_empty() {
                0
            } else {
                params.as_mut_ptr() as u64
            };
            let size = params.len() as u32;
            let mut pkt = build_rm_control54_packet(self.h_client, h_object, cmd, ptr, size);
            self.tr.escape(&mut pkt)?;
            let (status, esc_result) = parse_rm_control54_packet(&pkt)?;
            if esc_result < 1 {
                return Err(format!(
                    "RM_CONTROL(0x{cmd:x}) rejected (escResult={esc_result})"
                ));
            }
            Ok(status)
        }
    }

    fn free(&mut self, h_parent: u32, h_object: u32) {
        if self.h_client == 0 || h_object == 0 {
            return;
        }
        let mut pkt = build_rm_free_packet(self.h_client, h_parent, h_object);
        let _ = self.tr.escape(&mut pkt);
    }
}

fn open_session<T: RmTransport>(tr: T, allow_ptr_fallback: bool) -> Result<RmSession<T>, String> {
    let mut session = RmSession {
        tr,
        use_ptr_esc: false,
        h_client: 0,
    };
    let mut root_params = [0u8; 4];
    let mut result = session.alloc(0, 0, 0, NV01_ROOT_CLIENT, &mut root_params);
    if result.is_err() && allow_ptr_fallback {
        session.use_ptr_esc = true;
        root_params = [0u8; 4];
        result = session.alloc(0, 0, 0, NV01_ROOT_CLIENT, &mut root_params);
    }
    let (h_client, status) = result?;
    if status != 0 || h_client == 0 {
        return Err(format!(
            "NV01_ROOT_CLIENT alloc failed: status=0x{status:x} hClient=0x{h_client:x}"
        ));
    }
    session.h_client = h_client;
    Ok(session)
}

// ---------------------------------------------------------------- real transports

struct NvAdminDevice {
    handle: win::Handle,
}

impl NvAdminDevice {
    fn open() -> Result<Self, String> {
        let path = wide(r"\\.\NvAdminDevice");
        let handle = unsafe {
            win::CreateFileW(
                path.as_ptr(),
                0xC000_0000, // GENERIC_READ | GENERIC_WRITE
                3,           // FILE_SHARE_READ | FILE_SHARE_WRITE
                ptr::null(),
                3, // OPEN_EXISTING
                0,
                ptr::null(),
            )
        };
        if handle as isize == -1 {
            return Err(format!("open failed: win32 {}", last_err()));
        }
        Ok(Self { handle })
    }

    fn enum_adapters(&self) -> Result<Vec<u32>, String> {
        let mut ids: Vec<u32> = Vec::new();
        for mode in [NVADMIN_MODE_WDDM, NVADMIN_MODE_TCC] {
            let mut buf = build_nvadmin_enum_adapters(mode);
            let mut returned = 0u32;
            let ok = unsafe {
                win::DeviceIoControl(
                    self.handle,
                    IOCTL_NVADMIN_ENUM_ADAPTERS,
                    buf.as_ptr().cast(),
                    buf.len() as u32,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut returned,
                    ptr::null(),
                )
            };
            if ok == 0 {
                continue;
            }
            if let Ok(parsed) = parse_nvadmin_enum_adapters(&buf) {
                for id in parsed {
                    if id != 0 && !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        if ids.is_empty() {
            Err("NvAdminDevice reported 0 adapters".into())
        } else {
            Ok(ids)
        }
    }

    fn transport(&self, adapter_id: u32) -> NvAdminTransport<'_> {
        NvAdminTransport {
            dev: self,
            adapter_id,
        }
    }
}

impl Drop for NvAdminDevice {
    fn drop(&mut self) {
        unsafe {
            win::CloseHandle(self.handle);
        }
    }
}

struct NvAdminTransport<'a> {
    dev: &'a NvAdminDevice,
    adapter_id: u32,
}

impl RmTransport for NvAdminTransport<'_> {
    fn name(&self) -> String {
        format!("NvAdminDevice(adapter=0x{:x})", self.adapter_id)
    }

    fn escape(&mut self, buf: &mut [u8]) -> Result<(), String> {
        if buf.is_empty() {
            return Err("empty escape buffer".into());
        }
        let mut wrapped = wrap_nvadmin_escape(self.adapter_id, buf);
        let mut returned = 0u32;
        let ptr = wrapped.as_mut_ptr();
        let ok = unsafe {
            win::DeviceIoControl(
                self.dev.handle,
                IOCTL_NVADMIN_ESCAPE,
                ptr.cast(),
                wrapped.len() as u32,
                ptr.cast(),
                wrapped.len() as u32,
                &mut returned,
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(format!(
                "DeviceIoControl(NvAdminEscape) failed: win32 {}",
                last_err()
            ));
        }
        let n = buf
            .len()
            .min(wrapped.len().saturating_sub(NVADMIN_HEADER_BYTES));
        buf[..n].copy_from_slice(&wrapped[NVADMIN_HEADER_BYTES..NVADMIN_HEADER_BYTES + n]);
        Ok(())
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3dkmtLuid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3dkmtAdapterInfo {
    h_adapter: u32,
    adapter_luid: D3dkmtLuid,
    num_of_sources: u32,
    b_present_move_regions_preferred: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3dkmtEnumAdapters2 {
    num_adapters: u32,
    pad: u32,
    p_adapters: *mut D3dkmtAdapterInfo,
}

impl Default for D3dkmtEnumAdapters2 {
    fn default() -> Self {
        Self {
            num_adapters: 0,
            pad: 0,
            p_adapters: ptr::null_mut(),
        }
    }
}

#[repr(C)]
struct D3dkmtEscape {
    h_adapter: u32,
    h_device: u32,
    ty: u32,
    flags: u32,
    p_private_driver_data: *mut c_void,
    private_driver_data_size: u32,
    h_context: u32,
}

#[repr(C)]
struct D3dkmtCloseAdapter {
    h_adapter: u32,
}

const _: () = assert!(core::mem::size_of::<D3dkmtAdapterInfo>() == 20);
const _: () = assert!(core::mem::size_of::<D3dkmtEnumAdapters2>() == 16);
const _: () = assert!(core::mem::size_of::<D3dkmtEscape>() == 32);
const _: () = assert!(core::mem::size_of::<D3dkmtCloseAdapter>() == 4);

type D3dkmtEnumAdapters2Fn = unsafe extern "system" fn(*mut D3dkmtEnumAdapters2) -> i32;
type D3dkmtEscapeFn = unsafe extern "system" fn(*mut D3dkmtEscape) -> i32;
type D3dkmtCloseAdapterFn = unsafe extern "system" fn(*mut D3dkmtCloseAdapter) -> i32;

#[derive(Clone, Copy)]
struct Gdi32Fns {
    enum_adapters: D3dkmtEnumAdapters2Fn,
    escape: D3dkmtEscapeFn,
    close_adapter: D3dkmtCloseAdapterFn,
}

fn load_gdi32() -> Result<Gdi32Fns, String> {
    let lib_name = wide("gdi32.dll");
    let lib = unsafe { win::LoadLibraryW(lib_name.as_ptr()) };
    if lib.is_null() {
        return Err("gdi32.dll not loadable".into());
    }
    let sym = |name: &[u8]| -> Result<*const c_void, String> {
        let p = unsafe { win::GetProcAddress(lib, name.as_ptr()) };
        if p.is_null() {
            Err(format!(
                "gdi32 export {} missing",
                String::from_utf8_lossy(&name[..name.len() - 1])
            ))
        } else {
            Ok(p)
        }
    };
    let enum_p = sym(b"D3DKMTEnumAdapters2\0")?;
    let escape_p = sym(b"D3DKMTEscape\0")?;
    let close_p = sym(b"D3DKMTCloseAdapter\0")?;
    unsafe {
        Ok(Gdi32Fns {
            enum_adapters: std::mem::transmute(enum_p),
            escape: std::mem::transmute(escape_p),
            close_adapter: std::mem::transmute(close_p),
        })
    }
}

struct D3dkmtAdapterList {
    handles: Vec<u32>,
    fns: Gdi32Fns,
}

impl D3dkmtAdapterList {
    fn enumerate() -> Result<Self, String> {
        let fns = load_gdi32()?;
        let mut query = D3dkmtEnumAdapters2::default();
        let status = unsafe { (fns.enum_adapters)(&mut query) };
        if status < 0 {
            return Err(format!(
                "D3DKMTEnumAdapters2(count) failed: NTSTATUS=0x{:08x}",
                status as u32
            ));
        }
        let count = query.num_adapters as usize;
        if count == 0 {
            return Ok(Self {
                handles: Vec::new(),
                fns,
            });
        }
        let mut infos = vec![D3dkmtAdapterInfo::default(); count];
        query.p_adapters = infos.as_mut_ptr();
        let status = unsafe { (fns.enum_adapters)(&mut query) };
        if status < 0 {
            return Err(format!(
                "D3DKMTEnumAdapters2(list) failed: NTSTATUS=0x{:08x}",
                status as u32
            ));
        }
        let handles = infos
            .iter()
            .take(count)
            .filter(|info| info.h_adapter != 0)
            .map(|info| info.h_adapter)
            .collect();
        Ok(Self { handles, fns })
    }

    fn transport(&self, h_adapter: u32) -> D3dkmtTransport {
        D3dkmtTransport {
            h_adapter,
            escape: self.fns.escape,
        }
    }
}

impl Drop for D3dkmtAdapterList {
    fn drop(&mut self) {
        for &h_adapter in &self.handles {
            let mut req = D3dkmtCloseAdapter { h_adapter };
            let _ = unsafe { (self.fns.close_adapter)(&mut req) };
        }
    }
}

struct D3dkmtTransport {
    h_adapter: u32,
    escape: D3dkmtEscapeFn,
}

impl RmTransport for D3dkmtTransport {
    fn name(&self) -> String {
        format!("D3DKMTEscape(adapter=0x{:x})", self.h_adapter)
    }

    fn escape(&mut self, buf: &mut [u8]) -> Result<(), String> {
        if buf.is_empty() {
            return Err("empty escape buffer".into());
        }
        let mut req = D3dkmtEscape {
            h_adapter: self.h_adapter,
            h_device: 0,
            ty: 0,
            flags: 0,
            p_private_driver_data: buf.as_mut_ptr().cast(),
            private_driver_data_size: buf.len() as u32,
            h_context: 0,
        };
        let status = unsafe { (self.escape)(&mut req) };
        if status < 0 {
            return Err(format!(
                "D3DKMTEscape failed: NTSTATUS=0x{:08x}",
                status as u32
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- training

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrainOptions {
    pub retries: u32,
    pub retry_delay_ms: u32,
    pub gen2_settle_ms: u32,
}

impl Default for TrainOptions {
    fn default() -> Self {
        Self {
            retries: GEN3_DEFAULT_RETRIES,
            retry_delay_ms: GEN3_DEFAULT_RETRY_DELAY_MS,
            gen2_settle_ms: GEN3_GEN2_SETTLE_MS,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TrainReport {
    pub transport: String,
    pub gpu_id: u32,
    pub domain: u32,
    pub bus: u16,
    pub slot: u16,
    pub before: RmLinkInfo,
    pub after: RmLinkInfo,
    pub already_gen3: bool,
}

impl TrainReport {
    pub fn bdf_string(&self) -> String {
        format!(
            "{:04x}:{:02x}:{:02x}.0",
            self.domain, self.bus, self.slot
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct TrainSummary {
    pub transport: String,
    pub reports: Vec<TrainReport>,
    pub transport_errors: Vec<String>,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

impl TrainSummary {
    pub fn ok(&self) -> bool {
        self.error.is_none()
            && !self.reports.is_empty()
            && self
                .reports
                .iter()
                .all(|report| gen3_reached(report.after.cur_speed))
    }
}

#[derive(Clone, Debug, Default)]
pub struct AdapterOutcome {
    pub transport: String,
    pub matched: usize,
    pub reports: Vec<TrainReport>,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

fn train_gpu<T: RmTransport>(
    session: &mut RmSession<T>,
    h_sub: u32,
    gpu_id: u32,
    bdf: &str,
    info: &RmLinkInfo,
    opts: &TrainOptions,
    sleep: &mut dyn FnMut(u32),
    notes: &mut Vec<String>,
) -> Result<(RmLinkInfo, bool), String> {
    notes.push(format!(
        "{bdf} (gpu_id=0x{gpu_id:x}): before cur=Gen{} x{} max=Gen{} x{} ({})",
        info.cur_speed,
        info.cur_width,
        info.max_speed,
        info.max_width,
        info.gen_info_string()
    ));
    if gen3_reached(info.cur_speed) {
        notes.push(format!(
            "{bdf} already running at Gen{} x{}",
            info.cur_speed, info.cur_width
        ));
        return Ok((*info, true));
    }
    if info.max_speed < 3 && info.cap_gen < 3 {
        return Err(format!(
            "GPU {bdf} does not advertise Gen3 capability (max=Gen{} cap=Gen{}). Verify the pre-driver EFI cmp_gen3 stage and RMPcieLinkSpeed=0x5",
            info.max_speed, info.cap_gen
        ));
    }
    for target in [2u32, 3u32] {
        if target == 2 && info.cur_speed == 2 {
            continue;
        }
        let mut attempt = 0u32;
        let status;
        loop {
            let mut params = build_set_pcie_speed_params(target);
            let cur_status = session
                .control(h_sub, CMD_BUS_SET_PCIE_SPEED, &mut params)
                .map_err(|e| format!("GPU {bdf} SET_PCIE_SPEED({target}) transport error: {e}"))?;
            if cur_status == 0 || attempt >= opts.retries || !retry_pcie_speed(cur_status, info) {
                status = cur_status;
                break;
            }
            notes.push(format!(
                "{bdf} SET_PCIE_SPEED({target}) status=0x{cur_status:x}; retry {}/{} in {} ms",
                attempt + 1,
                opts.retries,
                opts.retry_delay_ms
            ));
            if opts.retry_delay_ms > 0 {
                sleep(opts.retry_delay_ms);
            }
            attempt += 1;
        }
        notes.push(format!(
            "{bdf} gpu_id=0x{gpu_id:x} SET_PCIE_SPEED({target}) -> status=0x{status:x}"
        ));
        if status != 0 {
            return Err(pcie_speed_error(bdf, target, status, info));
        }
        if target == 2 && opts.gen2_settle_ms > 0 {
            sleep(opts.gen2_settle_ms);
        }
    }
    let mut after_buf = build_bus_get_info_v2_params();
    let status = session
        .control(h_sub, CMD_BUS_GET_INFO_V2, &mut after_buf)
        .map_err(|e| format!("GPU {bdf} post-switch BUS_GET_INFO_V2 transport error: {e}"))?;
    if status != 0 {
        return Err(format!(
            "GPU {bdf} post-switch BUS_GET_INFO_V2 failed (st=0x{status:x})"
        ));
    }
    let after = parse_bus_get_info_v2_params(&after_buf)
        .ok_or_else(|| format!("GPU {bdf} short BUS_GET_INFO_V2 reply"))?;
    notes.push(format!(
        "{bdf} after: cur=Gen{} x{} max=Gen{} x{}",
        after.cur_speed, after.cur_width, after.max_speed, after.max_width
    ));
    if !gen3_reached(after.cur_speed) {
        return Err(format!(
            "GPU {bdf} link stayed at Gen{} x{} after SET_PCIE_SPEED(3)",
            after.cur_speed, after.cur_width
        ));
    }
    Ok((after, false))
}

fn run_session<T: RmTransport>(
    session: &mut RmSession<T>,
    target_bdf: Option<(u32, u32)>,
    opts: &TrainOptions,
    sleep: &mut dyn FnMut(u32),
) -> AdapterOutcome {
    let mut outcome = AdapterOutcome {
        transport: session.tr.name(),
        ..Default::default()
    };
    let h_client = session.h_client;
    let mut attached = vec![0u8; 128];
    let mut ids = match session.control(h_client, CMD_GPU_GET_ATTACHED_IDS, &mut attached) {
        Ok(0) => parse_attached_ids_params(&attached),
        Ok(status) => {
            outcome
                .notes
                .push(format!("GET_ATTACHED_IDS status=0x{status:x}"));
            Vec::new()
        }
        Err(e) => {
            outcome
                .notes
                .push(format!("GET_ATTACHED_IDS transport error: {e}"));
            session.free(h_client, h_client);
            return outcome;
        }
    };
    if ids.is_empty() {
        let mut attach = build_attach_all_ids_params();
        let _ = session.control(h_client, CMD_GPU_ATTACH_IDS, &mut attach);
        attached.fill(0);
        match session.control(h_client, CMD_GPU_GET_ATTACHED_IDS, &mut attached) {
            Ok(0) => ids = parse_attached_ids_params(&attached),
            Ok(status) => {
                outcome
                    .notes
                    .push(format!("GET_ATTACHED_IDS after attach status=0x{status:x}"));
                session.free(h_client, h_client);
                return outcome;
            }
            Err(e) => {
                outcome.notes.push(format!(
                    "GET_ATTACHED_IDS after attach transport error: {e}"
                ));
                session.free(h_client, h_client);
                return outcome;
            }
        }
    }

    let mut seen: Vec<u32> = Vec::new();
    for (idx, gpu_id) in ids.into_iter().enumerate() {
        if seen.contains(&gpu_id) {
            continue;
        }
        let mut pci_buf = build_get_pci_info_params(gpu_id);
        let pci_parsed = match session.control(h_client, CMD_GPU_GET_PCI_INFO, &mut pci_buf) {
            Ok(0) => parse_get_pci_info_params(&pci_buf).ok(),
            _ => None,
        };
        let (pci_ok, domain, bus, slot) = match pci_parsed {
            Some((domain, bus, slot)) => (true, domain, bus, slot),
            None => (false, 0, 0, 0),
        };
        let mut id_buf = build_get_id_info_params(gpu_id);
        let id_info = match session.control(h_client, CMD_GPU_GET_ID_INFO, &mut id_buf) {
            Ok(0) => parse_get_id_info_params(&id_buf).ok(),
            _ => None,
        };
        let Some((device_instance, subdevice_instance)) = id_info else {
            continue;
        };
        let h_dev = 0x1000_0001u32.wrapping_add(idx as u32);
        let h_sub = 0x2000_0001u32.wrapping_add(idx as u32);
        let mut dev_params = build_nv0080_alloc_params(device_instance, h_client);
        match session.alloc(h_client, h_client, h_dev, NV01_DEVICE_0, &mut dev_params) {
            Ok((_, 0)) => {}
            _ => continue,
        }
        let mut sub_params = build_nv2080_alloc_params(subdevice_instance);
        match session.alloc(h_client, h_dev, h_sub, NV20_SUBDEVICE_0, &mut sub_params) {
            Ok((_, 0)) => {}
            _ => {
                session.free(h_client, h_dev);
                continue;
            }
        }

        let mut dev_pci = vec![0u8; 16];
        let dev_id = match session.control(h_sub, CMD_BUS_GET_PCI_INFO, &mut dev_pci) {
            Ok(0) => le32(&dev_pci, 0),
            _ => 0,
        };
        let bdf_matches = match target_bdf {
            Some((target_bus, target_dev)) if pci_ok => {
                u32::from(bus) == target_bus && u32::from(slot) == target_dev
            }
            _ => true,
        };
        if dev_id == CMP40_PCI_DEV_ID && bdf_matches {
            seen.push(gpu_id);
            outcome.matched += 1;
            let mut before_buf = build_bus_get_info_v2_params();
            let before = match session.control(h_sub, CMD_BUS_GET_INFO_V2, &mut before_buf) {
                Ok(0) => parse_bus_get_info_v2_params(&before_buf).unwrap_or_default(),
                Ok(status) => {
                    outcome.notes.push(format!(
                        "gpu_id=0x{gpu_id:x} before BUS_GET_INFO_V2 status=0x{status:x}"
                    ));
                    RmLinkInfo::default()
                }
                Err(e) => {
                    outcome.notes.push(format!(
                        "gpu_id=0x{gpu_id:x} before BUS_GET_INFO_V2 transport error: {e}"
                    ));
                    RmLinkInfo::default()
                }
            };
            let bdf = format!("{domain:04x}:{bus:02x}:{slot:02x}.0");
            match train_gpu(
                session,
                h_sub,
                gpu_id,
                &bdf,
                &before,
                opts,
                sleep,
                &mut outcome.notes,
            ) {
                Ok((after, already_gen3)) => outcome.reports.push(TrainReport {
                    transport: outcome.transport.clone(),
                    gpu_id,
                    domain,
                    bus,
                    slot,
                    before,
                    after,
                    already_gen3,
                }),
                Err(error) => {
                    if outcome.error.is_none() {
                        outcome.error = Some(error);
                    }
                    outcome.reports.push(TrainReport {
                        transport: outcome.transport.clone(),
                        gpu_id,
                        domain,
                        bus,
                        slot,
                        before,
                        after: before,
                        already_gen3: false,
                    });
                }
            }
        }
        // Mirrors upstream's defer order (free device handle, then subdevice).
        session.free(h_client, h_dev);
        session.free(h_dev, h_sub);
    }
    session.free(h_client, h_client);
    outcome
}

/// Train one transport's adapters (used by the real transports and by the mock
/// transport tests). A session-open error is `Err`; per-GPU training errors are
/// captured in `AdapterOutcome.error`.
pub fn train_on_transport<T: RmTransport>(
    transport: T,
    target_bdf: Option<(u32, u32)>,
    opts: &TrainOptions,
    sleep: &mut dyn FnMut(u32),
    allow_ptr_fallback: bool,
) -> Result<AdapterOutcome, String> {
    let mut session = open_session(transport, allow_ptr_fallback)?;
    Ok(run_session(&mut session, target_bdf, opts, sleep))
}

/// Real OS-side path: `\\.\NvAdminDevice` first, `D3DKMTEscape` fallback when
/// NvAdminDevice yields no matching CMP 40HX. Never touches ESP/tasks/drivers.
pub fn train_pcie_gen3(
    target_bdf: Option<(u32, u32)>,
    opts: &TrainOptions,
    sleep: &mut dyn FnMut(u32),
) -> TrainSummary {
    let mut summary = TrainSummary::default();
    let mut found = false;

    let mut nvadmin_errors = Vec::new();
    match NvAdminDevice::open() {
        Ok(dev) => match dev.enum_adapters() {
            Ok(ids) => {
                for id in ids {
                    let tr = dev.transport(id);
                    match train_on_transport(tr, target_bdf, opts, sleep, true) {
                        Ok(outcome) => {
                            if outcome.matched > 0 {
                                if !found {
                                    summary.transport = outcome.transport.clone();
                                }
                                found = true;
                                summary.reports.extend(outcome.reports);
                                summary.notes.extend(outcome.notes);
                                if summary.error.is_none() {
                                    summary.error = outcome.error;
                                }
                            }
                        }
                        Err(e) => nvadmin_errors.push(format!(
                            "NvAdminDevice(adapter=0x{id:x}): {e}"
                        )),
                    }
                }
            }
            Err(e) => nvadmin_errors.push(format!("NvAdminDevice: {e}")),
        },
        Err(e) => nvadmin_errors.push(format!("NvAdminDevice: {e}")),
    }
    if found {
        return finalize_summary(summary);
    }
    summary.transport_errors.extend(nvadmin_errors);

    match D3dkmtAdapterList::enumerate() {
        Ok(list) => {
            if list.handles.is_empty() {
                summary
                    .transport_errors
                    .push("D3DKMTEnumAdapters2 returned 0 adapters".into());
            }
            for &h_adapter in &list.handles {
                let tr = list.transport(h_adapter);
                match train_on_transport(tr, target_bdf, opts, sleep, false) {
                    Ok(outcome) => {
                        if outcome.matched > 0 {
                            if !found {
                                summary.transport = outcome.transport.clone();
                            }
                            found = true;
                            summary.reports.extend(outcome.reports);
                            summary.notes.extend(outcome.notes);
                            if summary.error.is_none() {
                                summary.error = outcome.error;
                            }
                        }
                    }
                    Err(e) => summary
                        .transport_errors
                        .push(format!("D3DKMTEscape(adapter=0x{h_adapter:x}): {e}")),
                }
            }
        }
        Err(e) => summary
            .transport_errors
            .push(format!("D3DKMTEnumAdapters2: {e}")),
    }

    if !found {
        summary.error = Some(
            "no CMP 40HX (NV2080_CTRL_CMD_BUS_GET_PCI_INFO devID 0x1f0b10de) found through NvAdminDevice or D3DKMTEscape"
                .into(),
        );
    }
    finalize_summary(summary)
}

fn finalize_summary(mut summary: TrainSummary) -> TrainSummary {
    if summary.error.is_none()
        && summary
            .reports
            .iter()
            .any(|report| !gen3_reached(report.after.cur_speed))
    {
        summary.error = Some("one or more CMP 40HX GPUs did not reach Gen3".into());
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn rm_escape_packet_layouts_match_reference() {
        let root_params = vec![0u8; 4];
        let mut alloc_pkt = build_rm_alloc_inline_packet(0, 0, 0, NV01_ROOT_CLIENT, &root_params);
        assert_eq!(alloc_pkt.len(), 0x4C);
        assert_eq!(le32(&alloc_pkt, 0x08), alloc_pkt.len() as u32);
        assert_eq!(le32(&alloc_pkt, 0x10), ESC_RM_ALLOC_INLINE);
        put32(&mut alloc_pkt, 0x2C, 1);
        put32(&mut alloc_pkt, 0x38, 0xC1D0_0001);
        put32(&mut alloc_pkt, 0x44, 0);
        put32(&mut alloc_pkt, 0x48, 0xC1D0_0001);
        let mut out = [0u8; 4];
        let (h_new, status, esc_result) =
            parse_rm_alloc_inline_packet(&alloc_pkt, &mut out).unwrap();
        assert_eq!((h_new, status, esc_result), (0xC1D0_0001, 0, 1));
        assert_eq!(le32(&out, 0), 0xC1D0_0001);

        let speed_params = build_set_pcie_speed_params(3);
        let mut ctrl_pkt =
            build_rm_control_inline_packet(0xC1D0_0001, 0x2000_0001, CMD_BUS_SET_PCIE_SPEED, &speed_params);
        assert_eq!(ctrl_pkt.len(), 0x48);
        assert_eq!(le32(&ctrl_pkt, 0x38), CMD_BUS_SET_PCIE_SPEED);
        put32(&mut ctrl_pkt, 0x2C, 1);
        put32(&mut ctrl_pkt, 0x40, 0);
        let mut ctrl_out = [0u8; 4];
        let (status, esc_result) =
            parse_rm_control_inline_packet(&ctrl_pkt, &mut ctrl_out).unwrap();
        assert_eq!((status, esc_result), (0, 1));
        assert_eq!(le32(&ctrl_out, 0), 3);

        let free_pkt = build_rm_free_packet(0xC1D0_0001, 0x1000_0001, 0x2000_0001);
        assert_eq!(free_pkt.len(), 0x40);

        let alloc21 = build_rm_alloc21_packet(1, 2, 3, 4, 0x1122_3344_5566_7788);
        assert_eq!(alloc21.len(), 0x50);
        assert_eq!(le32(&alloc21, 0x10), ESC_RM_ALLOC_NVOS21);
        assert_eq!(le32(&alloc21, 0x30 + 0x10), 0x5566_7788);
        let mut alloc21_reply = alloc21;
        put32(&mut alloc21_reply, 0x2C, 1);
        put32(&mut alloc21_reply, 0x30 + 0x08, 0xAB);
        put32(&mut alloc21_reply, 0x30 + 0x18, 0);
        let (h_new, status, esc_result) = parse_rm_alloc21_packet(&alloc21_reply).unwrap();
        assert_eq!((h_new, status, esc_result), (0xAB, 0, 1));

        let ctrl54 = build_rm_control54_packet(1, 2, 3, 0x1122_3344_5566_7788, 16);
        assert_eq!(ctrl54.len(), 0x50);
        assert_eq!(le32(&ctrl54, 0x10), ESC_RM_CONTROL);
        assert_eq!(le32(&ctrl54, 0x30 + 0x18), 16);
        let mut ctrl54_reply = ctrl54;
        put32(&mut ctrl54_reply, 0x2C, 1);
        put32(&mut ctrl54_reply, 0x30 + 0x1C, 0);
        let (status, esc_result) = parse_rm_control54_packet(&ctrl54_reply).unwrap();
        assert_eq!((status, esc_result), (0, 1));
    }

    #[test]
    fn wire_helpers_parse_expected_shapes() {
        let enum_buf = build_nvadmin_enum_adapters(NVADMIN_MODE_WDDM);
        assert_eq!(enum_buf.len(), 0x88);
        assert_eq!(le32(&enum_buf, 0), 1);
        let mut reply = vec![0u8; 0x88];
        put32(&mut reply, 0x04, 2);
        put32(&mut reply, 0x08, 0xC1D0_0001);
        put32(&mut reply, 0x0C, 0xC1D0_0002);
        assert_eq!(
            parse_nvadmin_enum_adapters(&reply).unwrap(),
            vec![0xC1D0_0001, 0xC1D0_0002]
        );
        assert!(parse_nvadmin_enum_adapters(&reply[..0x80]).is_err());

        let wrapped = wrap_nvadmin_escape(0xABCD, &[1, 2, 3, 4]);
        assert_eq!(wrapped.len(), 0x0C + 4);
        assert_eq!(le32(&wrapped, 0), 0xABCD);
        assert_eq!(le32(&wrapped, 8), 4);
        assert_eq!(&wrapped[0x0C..], &[1, 2, 3, 4]);

        let attach = build_attach_all_ids_params();
        assert_eq!(attach.len(), 132);
        let mut attached = vec![0u8; 128];
        put32(&mut attached, 0, 7);
        put32(&mut attached, 4, 8);
        assert_eq!(parse_attached_ids_params(&attached), vec![7, 8]);

        let id_info = build_get_id_info_params(9);
        assert_eq!(id_info.len(), 40);
        let mut id_reply = id_info;
        put32(&mut id_reply, 8, 11);
        put32(&mut id_reply, 12, 22);
        assert_eq!(parse_get_id_info_params(&id_reply).unwrap(), (11, 22));

        let pci_info = build_get_pci_info_params(9);
        assert_eq!(pci_info.len(), 12);
        let mut pci_reply = pci_info;
        put32(&mut pci_reply, 4, 0x0000_0000);
        put16(&mut pci_reply, 8, 0x02);
        put16(&mut pci_reply, 10, 0x05);
        assert_eq!(
            parse_get_pci_info_params(&pci_reply).unwrap(),
            (0, 2, 5)
        );

        assert_eq!(build_nv0080_alloc_params(11, 22).len(), 56);
        assert_eq!(le32(&build_nv2080_alloc_params(33), 0), 33);
        assert_eq!(le32(&build_set_pcie_speed_params(3), 0), 3);

        let mut info = build_bus_get_info_v2_params();
        assert_eq!(info.len(), 420);
        put32(&mut info, 8, (16 << 4) | 3);
        put32(&mut info, 16, (16 << 20) | (3 << 16));
        put32(&mut info, 24, (2 << 20) | (2 << 16) | (2 << 12));
        let link = parse_bus_get_info_v2_params(&info).unwrap();
        assert_eq!(link.max_speed, 3);
        assert_eq!(link.max_width, 16);
        assert_eq!(link.cur_speed, 3);
        assert_eq!(link.cur_width, 16);
        assert_eq!(link.cap_gen, 3);
        assert_eq!(link.curr_gen, 3);
        assert_eq!(link.gpu_gen, 3);
        assert!(!link.speed_changes_disabled);
        assert!(parse_bus_get_info_v2_params(&info[..20]).is_none());

        assert!(gen3_reached(3) && gen3_reached(4) && gen3_reached(6));
        assert!(!gen3_reached(2) && !gen3_reached(7));
    }

    #[test]
    fn retry_pcie_speed_matrix() {
        let mut link = RmLinkInfo::default();
        assert!(retry_pcie_speed(NV_ERR_NOT_READY, &link));
        assert!(retry_pcie_speed(NV_ERR_BUSY_RETRY, &link));
        assert!(retry_pcie_speed(NV_ERR_STATE_IN_USE, &link));
        assert!(retry_pcie_speed(NV_ERR_NOT_SUPPORTED, &link));
        link.speed_changes_disabled = true;
        assert!(!retry_pcie_speed(NV_ERR_NOT_SUPPORTED, &link));
        assert!(!retry_pcie_speed(0, &link));
        assert!(!retry_pcie_speed(0x56 ^ 0x100, &link));
    }

    struct MockRm {
        h_client: u32,
        gpu_id: u32,
        domain: u32,
        bus: u16,
        slot: u16,
        cur_speed: u32,
        max_speed: u32,
        max_width: u32,
        cap_gen: u32,
        speed_changes_disabled: bool,
        speed_failures: VecDeque<u32>,
        speed_requests: Vec<u32>,
    }

    impl MockRm {
        fn new() -> Self {
            Self {
                h_client: 0xC1D0_0001,
                gpu_id: 1,
                domain: 0,
                bus: 2,
                slot: 0,
                cur_speed: 1,
                max_speed: 3,
                max_width: 16,
                cap_gen: 3,
                speed_changes_disabled: false,
                speed_failures: VecDeque::new(),
                speed_requests: Vec::new(),
            }
        }

        fn write_gen_info(&self, gen_off: &mut [u8]) {
            let curr_gen = self.cur_speed.max(1);
            let gen = (((3 - 1) & 0xf) << 20)
                | (((curr_gen - 1) & 0xf) << 16)
                | (((self.cap_gen - 1) & 0xf) << 12)
                | if self.speed_changes_disabled {
                    1 << 24
                } else {
                    0
                };
            put32(gen_off, 0, gen);
        }
    }

    impl RmTransport for MockRm {
        fn name(&self) -> String {
            "mock-rm".into()
        }

        fn escape(&mut self, buf: &mut [u8]) -> Result<(), String> {
            if buf.len() < NVL_ESC_HEADER_BYTES {
                return Err("short escape".into());
            }
            let escape_id = le32(buf, 0x10);
            put32(buf, 0x2C, 1);
            match escape_id {
                ESC_RM_ALLOC_INLINE => {
                    let h_new = le32(buf, 0x30 + 0x08);
                    let class = le32(buf, 0x30 + 0x0C);
                    put32(buf, 0x30 + 0x14, 0);
                    if class == NV01_ROOT_CLIENT {
                        put32(buf, 0x30 + 0x08, self.h_client);
                        put32(buf, 0x30 + RM_ALLOC_INLINE_HEADER_BYTES, self.h_client);
                    } else {
                        put32(buf, 0x30 + 0x08, h_new);
                    }
                }
                ESC_RM_CONTROL_INLINE => {
                    let cmd = le32(buf, 0x30 + 0x08);
                    let param_len = le32(buf, 0x30 + 0x0C) as usize;
                    let params = 0x30 + RM_CONTROL_INLINE_HEADER_BYTES;
                    let mut status = 0u32;
                    match cmd {
                        CMD_GPU_GET_ATTACHED_IDS => {
                            if param_len >= 4 {
                                put32(buf, params, self.gpu_id);
                                if param_len >= 8 {
                                    put32(buf, params + 4, 0);
                                }
                            }
                        }
                        CMD_GPU_GET_ID_INFO => {
                            if param_len >= 40 {
                                put32(buf, params + 8, 0x1111_1111);
                                put32(buf, params + 12, 0x2222_2222);
                            }
                        }
                        CMD_GPU_GET_PCI_INFO => {
                            if param_len >= 12 {
                                put32(buf, params + 4, self.domain);
                                put16(buf, params + 8, self.bus);
                                put16(buf, params + 10, self.slot);
                            }
                        }
                        CMD_BUS_GET_PCI_INFO => {
                            if param_len >= 16 {
                                put32(buf, params, CMP40_PCI_DEV_ID);
                            }
                        }
                        CMD_BUS_GET_INFO_V2 => {
                            if param_len >= 28 {
                                put32(
                                    buf,
                                    params + 8,
                                    (self.max_width << 4) | self.max_speed,
                                );
                                put32(
                                    buf,
                                    params + 16,
                                    (16 << 20) | (self.cur_speed << 16),
                                );
                                let mut gen_bytes = [0u8; 4];
                                self.write_gen_info(&mut gen_bytes);
                                put32(buf, params + 24, le32(&gen_bytes, 0));
                            }
                        }
                        CMD_BUS_SET_PCIE_SPEED => {
                            let speed = if param_len >= 4 {
                                le32(buf, params)
                            } else {
                                0
                            };
                            self.speed_requests.push(speed);
                            if let Some(fail) = self.speed_failures.pop_front() {
                                status = fail;
                            } else {
                                match speed {
                                    2 => self.cur_speed = 2,
                                    3 => self.cur_speed = 3,
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                    put32(buf, 0x30 + 0x10, status);
                }
                ESC_RM_FREE => {
                    // result already set; free packets carry no status field
                }
                _ => {}
            }
            Ok(())
        }
    }

    #[test]
    fn mock_transport_trains_gen2_then_gen3_with_transient_retry() {
        let mut mock = MockRm::new();
        mock.speed_failures.push_back(NV_ERR_BUSY_RETRY);
        mock.speed_failures.push_back(NV_ERR_STATE_IN_USE);
        mock.speed_failures.push_back(NV_ERR_NOT_READY);
        let opts = TrainOptions {
            retries: 3,
            retry_delay_ms: 0,
            gen2_settle_ms: 0,
        };
        let mut sleeps = Vec::new();
        let outcome = train_on_transport(
            &mut mock,
            Some((2, 0)),
            &opts,
            &mut |ms| sleeps.push(ms),
            true,
        )
        .expect("mock session");
        assert_eq!(outcome.matched, 1);
        assert!(outcome.error.is_none(), "unexpected error: {:?}", outcome.error);
        assert_eq!(outcome.reports.len(), 1);
        let report = &outcome.reports[0];
        assert_eq!(report.before.cur_speed, 1);
        assert_eq!(report.after.cur_speed, 3);
        assert_eq!(report.after.cur_width, 16);
        assert_eq!(report.bdf_string(), "0000:02:00.0");
        assert!(!report.already_gen3);
        assert_eq!(mock.speed_requests, vec![2, 2, 2, 2, 3]);
        assert!(sleeps.is_empty(), "zero delays must not sleep");
    }

    #[test]
    fn mock_transport_retries_not_supported_while_speed_changes_enabled() {
        let mut mock = MockRm::new();
        mock.speed_failures.push_back(NV_ERR_NOT_SUPPORTED);
        let opts = TrainOptions {
            retries: 1,
            retry_delay_ms: 0,
            gen2_settle_ms: 0,
        };
        let outcome = train_on_transport(
            &mut mock,
            Some((2, 0)),
            &opts,
            &mut |_| {},
            true,
        )
        .expect("session");
        assert!(outcome.error.is_none(), "unexpected error: {:?}", outcome.error);
        assert_eq!(outcome.reports[0].after.cur_speed, 3);
        assert_eq!(mock.speed_requests, vec![2, 2, 3]);
    }

    #[test]
    fn mock_transport_skips_gen2_when_already_gen2_and_does_not_retry_locked_not_supported() {
        let mut mock = MockRm::new();
        mock.cur_speed = 2;
        let opts = TrainOptions {
            retries: 2,
            retry_delay_ms: 0,
            gen2_settle_ms: 0,
        };
        let mut sleeps = Vec::new();
        let outcome = train_on_transport(
            &mut mock,
            Some((2, 0)),
            &opts,
            &mut |ms| sleeps.push(ms),
            true,
        )
        .expect("session");
        assert!(outcome.error.is_none());
        assert_eq!(outcome.reports[0].after.cur_speed, 3);
        assert_eq!(mock.speed_requests, vec![3]);

        let mut mock = MockRm::new();
        mock.speed_changes_disabled = true;
        mock.speed_failures.push_back(NV_ERR_NOT_SUPPORTED);
        let outcome = train_on_transport(
            &mut mock,
            Some((2, 0)),
            &opts,
            &mut |_| {},
            true,
        )
        .expect("session");
        assert_eq!(outcome.matched, 1);
        assert!(outcome.error.as_deref().unwrap_or("").contains("NV_ERR_NOT_SUPPORTED"));
        assert_eq!(mock.speed_requests, vec![2]);
    }

    #[test]
    fn mock_transport_already_gen3_issues_no_speed_request() {
        let mut mock = MockRm::new();
        mock.cur_speed = 3;
        let opts = TrainOptions::default();
        let outcome = train_on_transport(
            &mut mock,
            Some((2, 0)),
            &opts,
            &mut |_| {},
            true,
        )
        .expect("session");
        assert!(outcome.error.is_none());
        assert_eq!(outcome.reports.len(), 1);
        assert!(outcome.reports[0].already_gen3);
        assert_eq!(outcome.reports[0].after.cur_speed, 3);
        assert!(mock.speed_requests.is_empty());
    }
}
