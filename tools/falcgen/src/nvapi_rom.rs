//! Minimal direct NVAPI wrapper for reading the live VBIOS image.
//!
//! No external tool is invoked: on Windows this loads `nvapi64.dll` (with
//! `nvapi.dll` as a legacy fallback), resolves the handful of entry points
//! through `nvapi_QueryInterface`, enumerates physical GPUs, and calls
//! `NvAPI_GPU_GetVbiosImage` (ID `0xFC13EE11`) with the V2 16-byte request
//! struct. The capacity ladder mirrors the documented driver behaviour:
//! 621.40+ requires the exact V2 capacity 1,024,000 first; older/larger
//! variants accept one of the descending rungs (up to 4 MiB).
//!
//! Read-only: no registry, MMIO or device state is touched. The image is
//! returned in memory only; callers never persist it unless they choose to.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    const NVAPI_OK: i32 = 0;

    // nvapi_QueryInterface IDs (same contract as nvapi-rs / NVAPI docs).
    const ID_INITIALIZE: u32 = 0x0150_E828;
    const ID_UNLOAD: u32 = 0xD22B_DD7E;
    const ID_ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
    const ID_GPU_GET_VBIOS_IMAGE: u32 = 0xFC13_EE11;
    const ID_GPU_GET_BUS_ID: u32 = 0x1BE0_B8E5;
    const ID_GPU_GET_PCI_IDS: u32 = 0x2DDF_B66E;

    /// Literal V2 struct stamp accepted by NvAPI_GPU_GetVbiosImage.
    const VBIOS_IMAGE_V2_STAMP: u32 = 0x0002_0010;

    /// Buffer capacities attempted in order. 1,024,000 is first because
    /// 621.40+ requires that exact V2 capacity; later rungs cover older
    /// drivers and larger live images (up to 4 MiB).
    const VBIOS_IMAGE_CAPS: &[usize] = &[
        1_024_000,
        4 * 1024 * 1024,
        3 * 1024 * 1024,
        5 * 512 * 1024,
        2 * 1024 * 1024,
        2_048_000,
        3 * 512 * 1024,
        5 * 256 * 1024,
        1_048_576,
        3 * 256 * 1024,
        2 * 256 * 1024,
        256 * 1024,
        64 * 1024,
    ];

    type NvHandle = *mut c_void;
    type QueryInterfaceFn = unsafe extern "system" fn(u32) -> *mut c_void;
    type InitializeFn = unsafe extern "system" fn() -> i32;
    type UnloadFn = unsafe extern "system" fn() -> i32;
    type EnumPhysicalGpusFn = unsafe extern "system" fn(*mut NvHandle, *mut u32) -> i32;
    type GetBusIdFn = unsafe extern "system" fn(NvHandle, *mut u32) -> i32;
    type GetPciIdsFn =
        unsafe extern "system" fn(NvHandle, *mut u32, *mut u32, *mut u32, *mut u32) -> i32;

    /// NvAPI_GPU_GetVbiosImage wire struct (16 bytes on x64).
    #[repr(C)]
    struct NvVbiosImage {
        version: u32,
        size: u32,
        p_image: usize,
    }

    type GetVbiosImageFn = unsafe extern "system" fn(NvHandle, *mut NvVbiosImage) -> i32;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(h: *mut c_void, name: *const u8) -> *const c_void;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn query_interface(qi: QueryInterfaceFn, id: u32) -> Result<*mut c_void, String> {
        let p = unsafe { qi(id) };
        if p.is_null() {
            Err(format!("nvapi_QueryInterface({id:#010x}) returned null"))
        } else {
            Ok(p)
        }
    }

    #[derive(Clone, Debug)]
    pub struct LiveGpuInfo {
        pub index: usize,
        pub count: usize,
        pub bus_id: Option<u32>,
        pub device_id: Option<u32>,
        pub subsystem_id: Option<u32>,
    }

    impl LiveGpuInfo {
        pub fn pci_label(&self) -> String {
            match self.device_id {
                Some(raw) => {
                    let low = (raw & 0xFFFF) as u16;
                    let high = (raw >> 16) as u16;
                    if low == 0x10DE && high != 0 {
                        format!("10de:{high:04x}")
                    } else if high == 0x10DE && low != 0 {
                        format!("10de:{low:04x}")
                    } else {
                        format!("raw:{raw:#010x}")
                    }
                }
                None => "pci-id-unavailable".to_string(),
            }
        }

        pub fn label(&self) -> String {
            format!(
                "gpu {} (bus {}, pci{}{})",
                self.index,
                self.bus_id
                    .map(|b| format!(" {b:#x}"))
                    .unwrap_or_else(|| " unknown".to_string()),
                format_args!(" {}", self.pci_label()),
                self.subsystem_id
                    .map(|s| format!(", subsys {s:#010x}"))
                    .unwrap_or_default()
            )
        }
    }

    pub struct LiveVbios {
        pub bytes: Vec<u8>,
        pub gpu_index: usize,
        pub gpu_count: usize,
        pub bus_id: Option<u32>,
        pub pci: String,
        pub capacity: usize,
    }

    /// Read the live VBIOS image of a physical GPU. Selection is fail-closed:
    /// if NVAPI reports more than one GPU and neither `gpu_bus` nor
    /// `gpu_index` is given, refuse and list every GPU (index/bus/PCI ID).
    /// The returned bytes are copied into a fresh `Vec`; no file is written.
    pub fn read_live_vbios(
        gpu_index: Option<usize>,
        gpu_bus: Option<u32>,
    ) -> Result<LiveVbios, String> {
        unsafe {
            let mut lib = LoadLibraryW(wide("nvapi64.dll").as_ptr());
            if lib.is_null() {
                lib = LoadLibraryW(wide("nvapi.dll").as_ptr());
            }
            if lib.is_null() {
                return Err("nvapi64.dll / nvapi.dll not loadable (is the NVIDIA driver installed?)".into());
            }
            let qip = GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr());
            if qip.is_null() {
                return Err("nvapi_QueryInterface export missing".into());
            }
            let qi: QueryInterfaceFn = std::mem::transmute(qip);
            let init_ptr = query_interface(qi, ID_INITIALIZE)?;
            let init: InitializeFn = std::mem::transmute(init_ptr);
            let st = init();
            if st != NVAPI_OK {
                return Err(format!("NvAPI_Initialize failed (status {st})"));
            }
            let result = read_after_init(qi, gpu_index, gpu_bus);
            if let Ok(unload_ptr) = query_interface(qi, ID_UNLOAD) {
                let unload: UnloadFn = std::mem::transmute(unload_ptr);
                let _ = unload();
            }
            result
        }
    }

    unsafe fn enumerate_after_init(
        qi: QueryInterfaceFn,
    ) -> Result<Vec<(NvHandle, LiveGpuInfo)>, String> {
        let enum_ptr = query_interface(qi, ID_ENUM_PHYSICAL_GPUS)?;
        let enum_gpus: EnumPhysicalGpusFn = std::mem::transmute(enum_ptr);
        let mut handles = [std::ptr::null_mut::<c_void>(); 64];
        let mut count = 0u32;
        let st = enum_gpus(handles.as_mut_ptr(), &mut count);
        if st != NVAPI_OK {
            return Err(format!("NvAPI_EnumPhysicalGPUs failed (status {st})"));
        }
        let gpu_count = (count as usize).min(handles.len());
        if gpu_count == 0 {
            return Err("NVAPI reported no physical NVIDIA GPU".into());
        }
        let bus_fn: Option<GetBusIdFn> = query_interface(qi, ID_GPU_GET_BUS_ID)
            .ok()
            .map(|p| std::mem::transmute(p));
        let pci_fn: Option<GetPciIdsFn> = query_interface(qi, ID_GPU_GET_PCI_IDS)
            .ok()
            .map(|p| std::mem::transmute(p));
        let mut out = Vec::with_capacity(gpu_count);
        for (index, &handle) in handles[..gpu_count].iter().enumerate() {
            let bus_id = bus_fn.and_then(|f| {
                let mut bus = 0u32;
                if f(handle, &mut bus) == NVAPI_OK {
                    Some(bus)
                } else {
                    None
                }
            });
            let (device_id, subsystem_id) = match pci_fn {
                Some(f) => {
                    let (mut dev, mut sub, mut rev, mut ext) = (0u32, 0u32, 0u32, 0u32);
                    if f(handle, &mut dev, &mut sub, &mut rev, &mut ext) == NVAPI_OK {
                        (Some(dev), Some(sub))
                    } else {
                        (None, None)
                    }
                }
                None => (None, None),
            };
            out.push((
                handle,
                LiveGpuInfo {
                    index,
                    count: gpu_count,
                    bus_id,
                    device_id,
                    subsystem_id,
                },
            ));
        }
        Ok(out)
    }

    fn select_gpu<'a>(
        gpus: &'a [(NvHandle, LiveGpuInfo)],
        gpu_index: Option<usize>,
        gpu_bus: Option<u32>,
    ) -> Result<&'a (NvHandle, LiveGpuInfo), String> {
        let list = || {
            gpus.iter()
                .map(|(_, g)| g.label())
                .collect::<Vec<_>>()
                .join("; ")
        };
        if let Some(bus) = gpu_bus {
            if gpu_index.is_some() {
                return Err("pass only one of --gpu / --gpu-bus".into());
            }
            let hits: Vec<&(NvHandle, LiveGpuInfo)> =
                gpus.iter().filter(|(_, g)| g.bus_id == Some(bus)).collect();
            if hits.is_empty() {
                return Err(format!(
                    "no NVAPI GPU has PCI bus {bus:#x}; available: {}",
                    list()
                ));
            }
            if hits.len() > 1 {
                return Err(format!(
                    "PCI bus {bus:#x} matches {} NVAPI GPUs (bus id alone is ambiguous): {}",
                    hits.len(),
                    list()
                ));
            }
            return Ok(hits[0]);
        }
        if let Some(index) = gpu_index {
            return gpus.get(index).ok_or_else(|| {
                format!(
                    "GPU index {index} out of range (NVAPI reports {} physical GPU(s)): {}",
                    gpus.len(),
                    list()
                )
            });
        }
        if gpus.len() == 1 {
            return Ok(&gpus[0]);
        }
        Err(format!(
            "NVAPI reports {} physical GPUs - refusing to guess (multi-GPU safety); \
             pass --gpu-bus <bus> (preferred) or --gpu <index>; available: {}",
            gpus.len(),
            list()
        ))
    }

    unsafe fn read_after_init(
        qi: QueryInterfaceFn,
        gpu_index: Option<usize>,
        gpu_bus: Option<u32>,
    ) -> Result<LiveVbios, String> {
        let gpus = enumerate_after_init(qi)?;
        let (handle, info) = select_gpu(&gpus, gpu_index, gpu_bus)?;
        let handle = *handle;

        let get_ptr = query_interface(qi, ID_GPU_GET_VBIOS_IMAGE)?;
        let get_vbios_image: GetVbiosImageFn = std::mem::transmute(get_ptr);

        let mut last_err = String::new();
        for &cap in VBIOS_IMAGE_CAPS {
            let mut buf = vec![0u8; cap];
            let mut req = NvVbiosImage {
                version: VBIOS_IMAGE_V2_STAMP,
                size: cap as u32,
                p_image: buf.as_mut_ptr() as usize,
            };
            let st = get_vbios_image(handle, &mut req);
            if st != NVAPI_OK {
                last_err = format!("NvAPI_GPU_GetVbiosImage cap {cap} failed (status {st})");
                continue;
            }
            let actual = req.size as usize;
            if actual == 0 {
                last_err = format!("NvAPI_GPU_GetVbiosImage returned status 0 with length 0 (cap {cap})");
                continue;
            }
            if actual > cap {
                last_err = format!(
                    "NvAPI_GPU_GetVbiosImage reported {actual} bytes for a {cap}-byte buffer"
                );
                continue;
            }
            buf.truncate(actual);
            return Ok(LiveVbios {
                bytes: buf,
                gpu_index: info.index,
                gpu_count: info.count,
                bus_id: info.bus_id,
                pci: info.pci_label(),
                capacity: cap,
            });
        }
        Err(format!(
            "NvAPI_GPU_GetVbiosImage failed across the capacity ladder: {last_err}"
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn request_struct_and_capacity_ladder() {
            assert_eq!(std::mem::size_of::<NvVbiosImage>(), 16);
            assert_eq!(VBIOS_IMAGE_V2_STAMP, 0x20010);
            assert_eq!(VBIOS_IMAGE_CAPS[0], 1_024_000);
            assert!(VBIOS_IMAGE_CAPS.contains(&(4 * 1024 * 1024)));
            let mut seen = std::collections::BTreeSet::new();
            for &cap in VBIOS_IMAGE_CAPS {
                assert!(cap > 0 && cap <= u32::MAX as usize);
                assert!(seen.insert(cap), "duplicate capacity {cap}");
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    #[allow(dead_code)]
    pub struct LiveVbios {
        pub bytes: Vec<u8>,
        pub gpu_index: usize,
        pub gpu_count: usize,
        pub bus_id: Option<u32>,
        pub pci: String,
        pub capacity: usize,
    }

    pub fn read_live_vbios(
        _gpu_index: Option<usize>,
        _gpu_bus: Option<u32>,
    ) -> Result<LiveVbios, String> {
        Err("direct NVAPI VBIOS extraction is Windows-only; pass --rom <file>".into())
    }
}

#[allow(unused_imports)]
pub use imp::{read_live_vbios, LiveVbios};
