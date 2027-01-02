//! Terminal-on-target-GPU warning and temporary Windows Graphics preference.
//!
//! OVR race and Pascal unlock disable/reset a specific GPU. If the current
//! terminal window is rendered on that same GPU, the unlock may still complete
//! while the window disappears/freezes. This module detects the terminal host
//! in the current process ancestry, resolves its active display GPU, and (when
//! another GPU exists) offers to temporarily write the Windows Graphics
//! Settings per-app preference:
//!
//!   HKCU\Software\Microsoft\DirectX\UserGpuPreferences
//!     <terminal exe full path> = SpecificAdapter=<VEN>&<DEV>&<SUBSYS>;GpuPreference=1073741824;
//!
//! The "Specific GPU" format is VendorId&DeviceId&SubSysId (matching Windows
//! 11 22H2+ Settings), not a UUID or LUID. Windows applies the preference when
//! the terminal process starts, so after writing it ssdiag aborts the current
//! run and asks the user to restart the terminal and rerun the same command.
//! The original value is backed up to a temp file and restored when the
//! rerun exits (and from the panic/console cleanup hooks).

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

// Follow the ssdiag output convention through the shared log colorizer;
// module-local macro shadowing keeps plain/redirected output byte-identical.
macro_rules! println {
    () => { ::std::println!() };
    ($($arg:tt)*) => {{
        ::std::println!("{}", crate::colorize_log_line(&format!($($arg)*)));
    }};
}
macro_rules! eprintln {
    () => { ::std::eprintln!() };
    ($($arg:tt)*) => {{
        ::std::eprintln!("{}", crate::colorize_log_line(&format!($($arg)*)));
    }};
}
macro_rules! print {
    () => { ::std::print!() };
    ($($arg:tt)*) => {{
        ::std::print!("{}", crate::colorize_log_line(&format!($($arg)*)));
    }};
}

const HKEY_CURRENT_USER: isize = 0x8000_0001;
const KEY_READ: u32 = 0x0002_0019;
const KEY_READ_WRITE: u32 = 0x0002_001F;
const REG_SZ: u32 = 1;
const USER_GPU_PREFERENCES: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const SPECIFIC_PREFERENCE_CODE: &str = "1073741824";
const SPECIFIC_ADAPTER_SUPPORTED_BUILD: u32 = 22621;

static ASKED: AtomicBool = AtomicBool::new(false);

struct RestoreState {
    exe: String,
    previous: Option<String>,
}

static RESTORE: Mutex<Option<RestoreState>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AdapterKey {
    vendor: u16,
    device: u16,
    subsys: u32,
}

impl AdapterKey {
    fn parse_pnp_id(id: &str) -> Option<Self> {
        let up = id.to_uppercase();
        let hex_at = |tag: &str, digits: usize| -> Option<u32> {
            let start = up.find(tag)? + tag.len();
            let end = start + digits;
            let s = up.get(start..end)?;
            if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            u32::from_str_radix(s, 16).ok()
        };
        let vendor = u16::try_from(hex_at("VEN_", 4)?).ok()?;
        let device = u16::try_from(hex_at("DEV_", 4)?).ok()?;
        let subsys = hex_at("SUBSYS_", 8)?;
        Some(Self { vendor, device, subsys })
    }

    fn parse_specific(s: &str) -> Option<Self> {
        let mut it = s.trim().split('&');
        let vendor = u16::from_str_radix(it.next()?.trim(), 16).ok()?;
        let device = u16::from_str_radix(it.next()?.trim(), 16).ok()?;
        let subsys = u32::from_str_radix(it.next()?.trim(), 16).ok()?;
        if it.next().is_some() {
            return None;
        }
        Some(Self { vendor, device, subsys })
    }

    fn canonical(&self) -> String {
        // Settings strips leading zeroes from SubSysId (GPU_Preference_Manager
        // registry research; matches values Windows itself writes).
        format!("{:04X}&{:04X}&{:X}", self.vendor, self.device, self.subsys)
    }
}

#[derive(Clone, Debug)]
struct DisplayAdapter {
    key: AdapterKey,
    desc: String,
}

#[derive(Debug, PartialEq, Eq)]
enum GpuPreference {
    Auto,
    PowerSaving,
    HighPerformance,
    Specific(AdapterKey),
    Other(u64),
}

fn parse_user_gpu_pref(value: &str) -> GpuPreference {
    let mut code: Option<&str> = None;
    let mut specific: Option<AdapterKey> = None;
    for tok in value.split(';').map(str::trim).filter(|t| !t.is_empty()) {
        let Some((k, v)) = tok.split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case("GpuPreference") {
            code = Some(v.trim());
        } else if k.trim().eq_ignore_ascii_case("SpecificAdapter") {
            specific = AdapterKey::parse_specific(v.trim());
        }
    }
    match code {
        Some(c) if c == SPECIFIC_PREFERENCE_CODE => match specific {
            Some(k) => GpuPreference::Specific(k),
            None => GpuPreference::Other(SPECIFIC_PREFERENCE_CODE.parse().unwrap_or(0)),
        },
        Some("1") => GpuPreference::PowerSaving,
        Some("2") => GpuPreference::HighPerformance,
        Some("0") | None => GpuPreference::Auto,
        Some(other) => GpuPreference::Other(other.parse().unwrap_or(0)),
    }
}

/// Preserve unrelated UserGpuPreferences tokens (AutoHDR, etc), replace only
/// the GPU routing tokens.
fn merge_gpu_preference(existing: &str, target: AdapterKey) -> String {
    let mut out = String::new();
    for tok in existing.split(';').map(str::trim).filter(|t| !t.is_empty()) {
        let key = tok.split('=').next().unwrap_or("");
        if key.eq_ignore_ascii_case("GpuPreference")
            || key.eq_ignore_ascii_case("SpecificAdapter")
        {
            continue;
        }
        out.push_str(tok);
        out.push(';');
    }
    out.push_str(&format!(
        "SpecificAdapter={};GpuPreference={};",
        target.canonical(),
        SPECIFIC_PREFERENCE_CODE
    ));
    out
}

mod w {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;

    #[repr(C)]
    pub struct ProcessEntry32W {
        pub dw_size: u32,
        pub cnt_usage: u32,
        pub th32_process_id: u32,
        pub th32_default_heap_id: usize,
        pub th32_module_id: u32,
        pub cnt_threads: u32,
        pub th32_parent_process_id: u32,
        pub pc_pri_class_base: i32,
        pub dw_flags: u32,
        pub sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    pub struct DisplayDeviceW {
        pub cb: u32,
        pub device_name: [u16; 32],
        pub device_string: [u16; 128],
        pub state_flags: u32,
        pub device_id: [u16; 128],
        pub device_key: [u16; 128],
    }

    impl Default for DisplayDeviceW {
        fn default() -> Self {
            Self {
                cb: 0,
                device_name: [0; 32],
                device_string: [0; 128],
                state_flags: 0,
                device_id: [0; 128],
                device_key: [0; 128],
            }
        }
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct MonitorInfoExW {
        pub cb_size: u32,
        pub rc_monitor: Rect,
        pub rc_work: Rect,
        pub flags: u32,
        pub sz_device: [u16; 32],
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        pub fn Process32FirstW(h: Handle, pe: *mut ProcessEntry32W) -> i32;
        pub fn Process32NextW(h: Handle, pe: *mut ProcessEntry32W) -> i32;
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        pub fn QueryFullProcessImageNameW(
            h: Handle,
            flags: u32,
            buf: *mut u16,
            size: *mut u32,
        ) -> i32;
        pub fn GetCurrentProcessId() -> u32;
        pub fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
        pub fn CloseHandle(h: Handle) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn EnumWindows(
            cb: unsafe extern "system" fn(Handle, isize) -> i32,
            lparam: isize,
        ) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: Handle, pid: *mut u32) -> u32;
        pub fn IsWindowVisible(hwnd: Handle) -> i32;
        pub fn GetWindowTextLengthW(hwnd: Handle) -> i32;
        pub fn GetWindowRect(hwnd: Handle, rect: *mut Rect) -> i32;
        pub fn GetClassNameW(hwnd: Handle, buf: *mut u16, len: i32) -> i32;
        pub fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
        pub fn GetMonitorInfoW(hmon: Handle, info: *mut MonitorInfoExW) -> i32;
        pub fn EnumDisplayDevicesW(
            device: *const u16,
            dev_num: u32,
            dd: *mut DisplayDeviceW,
            flags: u32,
        ) -> i32;
        pub fn GetConsoleWindow() -> Handle;
    }
}

fn utf16_string(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

fn process_image_path(pid: u32) -> Option<String> {
    let h = unsafe { w::OpenProcess(0x1000, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    let ok = unsafe { w::QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) };
    unsafe {
        w::CloseHandle(h);
    }
    if ok == 0 || len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

fn process_snapshot() -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    let snap = unsafe { w::CreateToolhelp32Snapshot(0x2, 0) };
    if snap.is_null() || snap as isize == -1 {
        return out;
    }
    let mut pe = w::ProcessEntry32W {
        dw_size: std::mem::size_of::<w::ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0; 260],
    };
    let mut ok = unsafe { w::Process32FirstW(snap, &mut pe) };
    while ok != 0 {
        out.push((
            pe.th32_process_id,
            pe.th32_parent_process_id,
            utf16_string(&pe.sz_exe_file),
        ));
        ok = unsafe { w::Process32NextW(snap, &mut pe) };
    }
    unsafe {
        w::CloseHandle(snap);
    }
    out
}

struct WindowSearch {
    pid: u32,
    best: usize,
    best_area: i64,
}

unsafe extern "system" fn enum_window_cb(hwnd: w::Handle, lparam: isize) -> i32 {
    let ctx = &mut *(lparam as *mut WindowSearch);
    let mut pid = 0u32;
    w::GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != ctx.pid || w::IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let mut class = [0u16; 128];
    w::GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    let cls = utf16_string(&class);
    if matches!(
        cls.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return 1;
    }
    let mut rect = w::Rect::default();
    if w::GetWindowRect(hwnd, &mut rect) == 0 {
        return 1;
    }
    let width = (rect.right - rect.left).max(0) as i64;
    let height = (rect.bottom - rect.top).max(0) as i64;
    let area = width * height;
    if area > 0 && area > ctx.best_area {
        let _ = w::GetWindowTextLengthW(hwnd);
        ctx.best = hwnd as usize;
        ctx.best_area = area;
    }
    1
}

fn visible_window_for_pid(pid: u32) -> Option<usize> {
    let mut ctx = WindowSearch { pid, best: 0, best_area: 0 };
    unsafe {
        w::EnumWindows(enum_window_cb, &mut ctx as *mut WindowSearch as isize);
    }
    (ctx.best != 0).then_some(ctx.best)
}

struct TerminalInfo {
    pid: u32,
    name: String,
    exe: String,
    hwnd: Option<usize>,
}

fn is_known_terminal_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "windowsterminal.exe"
            | "windowsterminalpreview.exe"
            | "openconsole.exe"
            | "conhost.exe"
            | "mintty.exe"
            | "alacritty.exe"
            | "wezterm-gui.exe"
            | "wezterm.exe"
            | "tabby.exe"
            | "hyper.exe"
    )
}

fn is_shell_or_system_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "explorer.exe"
            | "svchost.exe"
            | "services.exe"
            | "wininit.exe"
            | "csrss.exe"
            | "smss.exe"
            | "runtimebroker.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "cmd.exe"
            | "bash.exe"
            | "wsl.exe"
            | "conhost.exe"
            | "openconsole.exe"
    )
}

fn find_terminal() -> Option<TerminalInfo> {
    let procs = process_snapshot();
    let me = unsafe { w::GetCurrentProcessId() };
    let lookup = |pid: u32| procs.iter().find(|(p, _, _)| *p == pid).cloned();
    let mut chain: Vec<(u32, u32, String)> = Vec::new();
    let mut pid = me;
    for _ in 0..32 {
        let Some((p, pp, name)) = lookup(pid) else { break };
        chain.push((p, pp, name));
        if pp == 0 || pp == p || pp == me {
            break;
        }
        pid = pp;
    }

    let mut candidates: Vec<(u32, String)> = Vec::new();
    // Windows Terminal UI process is the top-level renderer; prefer it over
    // its OpenConsole/ConPTY child because UserGpuPreferences is keyed by the
    // process that owns the swapchain.
    for prefer_wt in [true, false] {
        for (p, _, name) in &chain {
            if *p == me {
                continue;
            }
            let is_wt = matches!(
                name.to_ascii_lowercase().as_str(),
                "windowsterminal.exe" | "windowsterminalpreview.exe"
            );
            if (prefer_wt && is_wt) || (!prefer_wt && is_known_terminal_name(name) && !is_wt)
            {
                candidates.push((*p, name.clone()));
            }
        }
    }
    // Legacy conhost is often outside the parent chain; GetConsoleWindow's
    // owning process identifies it directly.
    let console_hwnd = unsafe { w::GetConsoleWindow() };
    let mut console_hwnd_usize = None;
    if !console_hwnd.is_null() {
        let mut cpid = 0u32;
        unsafe {
            w::GetWindowThreadProcessId(console_hwnd, &mut cpid);
        }
        console_hwnd_usize = Some(console_hwnd as usize);
        if cpid != 0 && !candidates.iter().any(|(p, _)| *p == cpid) {
            if let Some((_, _, name)) = lookup(cpid) {
                if is_known_terminal_name(&name) {
                    candidates.push((cpid, name));
                }
            }
        }
    }
    // Windows Terminal launched through a disconnected helper: if WT_SESSION
    // is set, find a visible WindowsTerminal process in this logon session.
    if std::env::var_os("WT_SESSION").is_some()
        && !candidates.iter().any(|(_, n)| {
            matches!(
                n.to_ascii_lowercase().as_str(),
                "windowsterminal.exe" | "windowsterminalpreview.exe"
            )
        })
    {
        let mut my_session = 0u32;
        if unsafe { w::ProcessIdToSessionId(me, &mut my_session) } != 0 {
            if let Some((p, _, name)) = procs.iter().find(|(p, _, name)| {
                let mut s = 0u32;
                let same_session = unsafe {
                    w::ProcessIdToSessionId(*p, &mut s) != 0 && s == my_session
                };
                same_session
                    && matches!(
                        name.to_ascii_lowercase().as_str(),
                        "windowsterminal.exe" | "windowsterminalpreview.exe"
                    )
                    && visible_window_for_pid(*p).is_some()
            }) {
                candidates.push((*p, name.clone()));
            }
        }
    }
    // Generic terminal/editor hosts (VS Code, etc.): nearest ancestor with a
    // visible top-level window.
    if candidates.is_empty() {
        for (p, _, name) in &chain {
            if *p == me || is_shell_or_system_name(name) {
                continue;
            }
            if visible_window_for_pid(*p).is_some() {
                candidates.push((*p, name.clone()));
                break;
            }
        }
    }
    // Last resort: console window owner even if its name is unusual.
    if candidates.is_empty() && console_hwnd_usize.is_some() {
        let mut cpid = 0u32;
        unsafe {
            w::GetWindowThreadProcessId(console_hwnd, &mut cpid);
        }
        if cpid != 0 {
            if let Some((_, _, name)) = lookup(cpid) {
                candidates.push((cpid, name));
            }
        }
    }

    for (p, name) in candidates {
        if let Some(exe) = process_image_path(p) {
            let hwnd = visible_window_for_pid(p).or(console_hwnd_usize);
            return Some(TerminalInfo { pid: p, name, exe, hwnd });
        }
    }
    None
}

fn display_adapter_for_device(device_name: &str) -> Option<AdapterKey> {
    let mut i = 0u32;
    loop {
        let mut dd = w::DisplayDeviceW {
            cb: std::mem::size_of::<w::DisplayDeviceW>() as u32,
            ..Default::default()
        };
        let ok = unsafe { w::EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) };
        if ok == 0 {
            break;
        }
        let name = utf16_string(&dd.device_name);
        if name.eq_ignore_ascii_case(device_name) {
            if let Some(k) = AdapterKey::parse_pnp_id(&utf16_string(&dd.device_id)) {
                return Some(k);
            }
        }
        i += 1;
    }
    None
}

fn monitor_adapter_for_window(hwnd: usize) -> Option<AdapterKey> {
    if hwnd == 0 {
        return None;
    }
    let hmon = unsafe { w::MonitorFromWindow(hwnd as w::Handle, 2) };
    if hmon.is_null() {
        return None;
    }
    let mut info = w::MonitorInfoExW {
        cb_size: std::mem::size_of::<w::MonitorInfoExW>() as u32,
        ..Default::default()
    };
    if unsafe { w::GetMonitorInfoW(hmon, &mut info) } == 0 {
        return None;
    }
    display_adapter_for_device(&utf16_string(&info.sz_device))
}

fn primary_display_adapter() -> Option<AdapterKey> {
    let mut i = 0u32;
    loop {
        let mut dd = w::DisplayDeviceW {
            cb: std::mem::size_of::<w::DisplayDeviceW>() as u32,
            ..Default::default()
        };
        let ok = unsafe { w::EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) };
        if ok == 0 {
            break;
        }
        const DISPLAY_DEVICE_PRIMARY_DEVICE: u32 = 0x4;
        if dd.state_flags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
            if let Some(k) = AdapterKey::parse_pnp_id(&utf16_string(&dd.device_id)) {
                return Some(k);
            }
        }
        i += 1;
    }
    None
}

fn enumerate_display_adapters() -> Vec<DisplayAdapter> {
    const DISPLAY_CLASS: &str = "{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut out: Vec<DisplayAdapter> = Vec::new();
    unsafe {
        let filter = crate::wide(DISPLAY_CLASS);
        let mut len = 0u32;
        if crate::cm::CM_Get_Device_ID_List_SizeW(
            &mut len,
            filter.as_ptr(),
            crate::cm::CM_GETIDLIST_FILTER_CLASS,
        ) != crate::cm::CR_SUCCESS
        {
            return out;
        }
        let mut buf = vec![0u16; len as usize];
        if crate::cm::CM_Get_Device_ID_ListW(
            filter.as_ptr(),
            buf.as_mut_ptr(),
            len,
            crate::cm::CM_GETIDLIST_FILTER_CLASS,
        ) != crate::cm::CR_SUCCESS
        {
            return out;
        }
        let mut rest: &[u16] = &buf;
        while let Some(nul) = rest.iter().position(|&c| c == 0) {
            let id = String::from_utf16_lossy(&rest[..nul]);
            rest = &rest[nul + 1..];
            if id.is_empty() {
                break;
            }
            let Some(key) = AdapterKey::parse_pnp_id(&id) else {
                continue;
            };
            if out.iter().any(|a| a.key == key) {
                continue;
            }
            let mut idw = crate::wide(&id);
            let mut devinst = 0u32;
            if crate::cm::CM_Locate_DevNodeW(&mut devinst, idw.as_mut_ptr(), 0)
                != crate::cm::CR_SUCCESS
            {
                continue;
            }
            let mut status = 0u32;
            let mut problem = 0u32;
            let cr = crate::cm::CM_Get_DevNode_Status(&mut status, &mut problem, devinst, 0);
            if cr == crate::cm::CR_SUCCESS && problem != 0 {
                continue;
            }
            let desc = crate::cm_string(devinst, crate::cm::CM_DRP_DEVICEDESC)
                .unwrap_or_else(|| "display adapter".to_string());
            if desc.to_ascii_lowercase().contains("basic display") {
                continue;
            }
            let _ = id;
            out.push(DisplayAdapter { key, desc });
        }
    }
    out
}

fn windows_build_number() -> Option<u32> {
    crate::hklm_string(crate::OS_CURVER, "CurrentBuildNumber")
        .and_then(|s| s.trim().parse::<u32>().ok())
}

fn specific_adapter_supported() -> bool {
    windows_build_number().map_or(false, |b| b >= SPECIFIC_ADAPTER_SUPPORTED_BUILD)
}

fn reg_query_string(hk: isize, name: &str) -> Result<Option<String>, String> {
    let name_w = crate::wide(name);
    let mut typ = 0u32;
    let mut cb = 0u32;
    let rc = unsafe {
        crate::reg::RegQueryValueExW(
            hk,
            name_w.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            std::ptr::null_mut(),
            &mut cb,
        )
    };
    if rc == 2 {
        return Ok(None);
    }
    if rc != 0 {
        return Err(format!("RegQueryValueExW({name}, size) failed: win32 {rc}"));
    }
    if cb > 64 * 1024 {
        return Err(format!("{name}: implausible registry value size {cb} B"));
    }
    if typ != REG_SZ {
        return Err(format!("{name}: registry type {typ}, expected REG_SZ; refusing to modify"));
    }
    if cb == 0 {
        return Ok(Some(String::new()));
    }
    let mut buf = vec![0u16; (cb as usize + 1) / 2];
    let mut typ2 = 0u32;
    let mut cb2 = cb;
    let rc = unsafe {
        crate::reg::RegQueryValueExW(
            hk,
            name_w.as_ptr(),
            std::ptr::null_mut(),
            &mut typ2,
            buf.as_mut_ptr() as *mut u8,
            &mut cb2,
        )
    };
    if rc != 0 {
        return Err(format!("RegQueryValueExW({name}, data) failed: win32 {rc}"));
    }
    if typ2 != REG_SZ {
        return Err(format!("{name}: registry type {typ2}, expected REG_SZ"));
    }
    let chars = (cb2 as usize / 2).min(buf.len());
    let mut s = String::from_utf16_lossy(&buf[..chars]);
    while s.ends_with('\0') {
        s.pop();
    }
    Ok(Some(s))
}

fn pref_read(exe: &str) -> Result<Option<String>, String> {
    let sub = crate::wide(USER_GPU_PREFERENCES);
    let mut hk = 0isize;
    let rc = unsafe {
        crate::reg::RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut hk)
    };
    if rc == 2 {
        return Ok(None);
    }
    if rc != 0 {
        return Err(format!(
            "RegOpenKeyEx(HKCU\\{USER_GPU_PREFERENCES}) failed: win32 {rc}"
        ));
    }
    let res = reg_query_string(hk, exe);
    unsafe {
        crate::reg::RegCloseKey(hk);
    }
    res
}

fn pref_set_verified(exe: &str, value: &str) -> Result<(), String> {
    let sub = crate::wide(USER_GPU_PREFERENCES);
    let mut hk = 0isize;
    let rc = unsafe {
        crate::reg::RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_READ_WRITE,
            std::ptr::null(),
            &mut hk,
            std::ptr::null_mut(),
        )
    };
    if rc != 0 {
        return Err(format!(
            "RegCreateKeyEx(HKCU\\{USER_GPU_PREFERENCES}) failed: win32 {rc}"
        ));
    }
    let wname = crate::wide(exe);
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let rc = unsafe {
        crate::reg::RegSetValueExW(
            hk,
            wname.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr(),
            (data.len() * 2) as u32,
        )
    };
    if rc != 0 {
        unsafe {
            crate::reg::RegCloseKey(hk);
        }
        return Err(format!("RegSetValueExW({exe}) failed: win32 {rc}"));
    }
    let frc = unsafe { crate::reg::RegFlushKey(hk) };
    if frc != 0 {
        unsafe {
            crate::reg::RegCloseKey(hk);
        }
        return Err(format!("RegFlushKey({exe}) failed: win32 {frc}"));
    }
    let got = reg_query_string(hk, exe);
    unsafe {
        crate::reg::RegCloseKey(hk);
    }
    match got? {
        Some(v) if v == value => Ok(()),
        Some(v) => Err(format!(
            "read-back mismatch for {exe}: got {v:?}, want {value:?}"
        )),
        None => Err(format!("{exe} is absent after write (read-back)")),
    }
}

fn pref_delete_verified(exe: &str) -> Result<(), String> {
    let sub = crate::wide(USER_GPU_PREFERENCES);
    let mut hk = 0isize;
    let rc = unsafe {
        crate::reg::RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ_WRITE, &mut hk)
    };
    if rc == 2 {
        return Ok(());
    }
    if rc != 0 {
        return Err(format!(
            "RegOpenKeyEx(HKCU\\{USER_GPU_PREFERENCES}) failed: win32 {rc}"
        ));
    }
    let wname = crate::wide(exe);
    let drc = unsafe { crate::reg::RegDeleteValueW(hk, wname.as_ptr()) };
    if drc != 0 && drc != 2 {
        unsafe {
            crate::reg::RegCloseKey(hk);
        }
        return Err(format!("RegDeleteValueW({exe}) failed: win32 {drc}"));
    }
    let frc = unsafe { crate::reg::RegFlushKey(hk) };
    let got = reg_query_string(hk, exe);
    unsafe {
        crate::reg::RegCloseKey(hk);
    }
    if frc != 0 {
        return Err(format!("RegFlushKey({exe}) failed: win32 {frc}"));
    }
    if got?.is_some() {
        return Err(format!("{exe} still present after delete (read-back)"));
    }
    Ok(())
}

fn restore_state(state: &RestoreState) {
    let res = match &state.previous {
        Some(v) => pref_set_verified(&state.exe, v),
        None => pref_delete_verified(&state.exe),
    };
    match res {
        Ok(()) => {
            remove_pending();
            println!(
                "TERMINAL-GPU: restored HKCU\\{USER_GPU_PREFERENCES}\\{} ({})",
                state.exe,
                match &state.previous {
                    Some(v) => format!("original value {v:?}"),
                    None => "value was absent -> deleted".to_string(),
                }
            );
        }
        Err(e) => {
            eprintln!("TERMINAL-GPU: WARNING: automatic restore failed: {e}");
            eprintln!(
                "TERMINAL-GPU: backup kept at {}",
                pending_state_path().display()
            );
            eprintln!(
                "TERMINAL-GPU: restore manually: {}",
                match &state.previous {
                    Some(v) => format!(
                        "HKCU\\{USER_GPU_PREFERENCES}\\{} = {v:?}",
                        state.exe
                    ),
                    None => format!(
                        "delete HKCU\\{USER_GPU_PREFERENCES}\\{}",
                        state.exe
                    ),
                }
            );
        }
    }
}

fn pending_state_path() -> std::path::PathBuf {
    std::env::temp_dir().join("ssdiag-terminal-gpu-restore.txt")
}

fn hex_encode(s: &str) -> String {
    s.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Option<String> {
    if s.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&s[i..i + 2], 16).ok()?);
    }
    String::from_utf8(bytes).ok()
}

/// Persist the one pending temporary preference across the required terminal
/// restart (the current terminal cannot switch GPU while running). The next
/// ssdiag invocation loads this file and restores the original value on exit.
fn save_pending(state: &RestoreState) -> Result<std::path::PathBuf, String> {
    let path = pending_state_path();
    let body = match &state.previous {
        Some(v) => format!(
            "ssdiag-terminal-gpu-restore v1
exe={}
prev_present=1
prev={}
",
            hex_encode(&state.exe),
            hex_encode(v)
        ),
        None => format!(
            "ssdiag-terminal-gpu-restore v1
exe={}
prev_present=0
prev=
",
            hex_encode(&state.exe)
        ),
    };
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, body.as_bytes())
        .map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("rename {} -> {}: {e}", tmp.display(), path.display())
    })?;
    Ok(path)
}

fn load_pending() -> Result<Option<RestoreState>, String> {
    let path = pending_state_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("read {}: {e}", path.display())),
    };
    let mut lines = text.lines();
    if lines.next() != Some("ssdiag-terminal-gpu-restore v1") {
        return Err(format!("{}: unrecognized header", path.display()));
    }
    let exe = lines
        .next()
        .and_then(|l| l.strip_prefix("exe="))
        .and_then(hex_decode)
        .ok_or_else(|| format!("{}: missing exe", path.display()))?;
    let present = lines
        .next()
        .and_then(|l| l.strip_prefix("prev_present="))
        .ok_or_else(|| format!("{}: missing prev_present", path.display()))?;
    let prev_hex = lines
        .next()
        .and_then(|l| l.strip_prefix("prev="))
        .ok_or_else(|| format!("{}: missing prev", path.display()))?;
    let previous = match present {
        "1" => Some(hex_decode(prev_hex).ok_or_else(|| format!("{}: bad prev hex", path.display()))?),
        "0" => None,
        _ => return Err(format!("{}: bad prev_present", path.display())),
    };
    Ok(Some(RestoreState { exe, previous }))
}

fn remove_pending() {
    let _ = std::fs::remove_file(pending_state_path());
}

/// Restore the saved per-app preference. Idempotent; called from normal exit,
/// panic hook and console control cleanup.
pub fn restore_terminal_gpu_preference() {
    let state = match RESTORE.try_lock() {
        Ok(mut g) => g.take(),
        Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner().take(),
        Err(std::sync::TryLockError::WouldBlock) => return,
    };
    if let Some(st) = state {
        restore_state(&st);
    }
}

fn bind_terminal_to(exe: &str, adapter: &DisplayAdapter) -> Result<(), String> {
    let previous_now = pref_read(exe)?;
    // Preserve the original pre-restart backup if a pending state file was
    // already loaded for this executable; otherwise back up the current value.
    let original_backup = {
        let g = RESTORE.lock().map_err(|_| "restore state lock poisoned".to_string())?;
        g.as_ref()
            .filter(|s| s.exe.eq_ignore_ascii_case(exe))
            .map(|s| s.previous.clone())
    };
    let had_matching_pending = pending_state_path().exists() && original_backup.is_some();
    if pending_state_path().exists() && !had_matching_pending {
        return Err(format!(
            "another temporary preference backup exists at {}; restore it before binding again",
            pending_state_path().display()
        ));
    }
    let state = RestoreState {
        exe: exe.to_string(),
        previous: original_backup.unwrap_or(previous_now),
    };
    let merge_source = if had_matching_pending {
        // Current value already points at the other GPU from the previous
        // run; keep any unrelated tokens from it.
        pref_read(exe)?.unwrap_or_default()
    } else {
        state.previous.clone().unwrap_or_default()
    };
    let merged = merge_gpu_preference(&merge_source, adapter.key);
    if !had_matching_pending {
        save_pending(&state)?;
    }
    if let Err(e) = pref_set_verified(exe, &merged) {
        if !had_matching_pending {
            // Undo any partial registry write; this also removes the pending
            // backup when the original value was restored.
            restore_state(&state);
        }
        return Err(e);
    }
    // This invocation must exit for the terminal restart; do not let the
    // normal cleanup restore the just-written value. The next invocation
    // reloads the pending backup file and restores it on exit.
    {
        let mut g = RESTORE.lock().map_err(|_| "restore state lock poisoned".to_string())?;
        *g = None;
    }
    println!(
        "TERMINAL-GPU: backed up HKCU\\{USER_GPU_PREFERENCES}\\{exe} = {}",
        match &state.previous {
            Some(v) => format!("{v:?}"),
            None => "(absent)".to_string(),
        }
    );
    println!(
        "TERMINAL-GPU: set HKCU\\{USER_GPU_PREFERENCES}\\{exe} = {merged:?} -> {} ({}) [read-back verified]",
        adapter.desc,
        adapter.key.canonical()
    );
    println!(
        "TERMINAL-GPU: if you do not rerun ssdiag, restore manually: {}",
        match &state.previous {
            Some(v) => format!("HKCU\\{USER_GPU_PREFERENCES}\\{exe} = {v:?}"),
            None => format!("delete HKCU\\{USER_GPU_PREFERENCES}\\{exe}"),
        }
    );
    Ok(())
}

fn render_pref_on_target(
    pref: Option<&str>,
    target_keys: &[AdapterKey],
    other_exists: bool,
) -> Option<bool> {
    let value = pref?;
    match parse_user_gpu_pref(value) {
        GpuPreference::Specific(k) => Some(target_keys.contains(&k)),
        GpuPreference::PowerSaving => Some(!other_exists),
        GpuPreference::HighPerformance => {
            // High-performance selects the discrete GPU. The targets here are
            // Ada/Pascal NVIDIA adapters; with an iGPU as the other adapter
            // this is the target. If another NVIDIA is present, keep the
            // conservative "may be target" result.
            Some(target_keys.iter().any(|k| k.vendor == 0x10DE))
        }
        GpuPreference::Auto | GpuPreference::Other(_) => None,
    }
}

/// Check whether the current terminal appears to render on any target GPU;
/// print the warning and, with another distinct GPU available, offer the
/// temporary UserGpuPreferences override. Returns true when the caller must
/// abort this invocation because the terminal must be restarted to apply the
/// newly written preference (no OVR/Pascal unlock writes were performed).
pub fn maybe_warn_and_bind_terminal(target_pnp_ids: &[&str], flow: &str) -> bool {
    if ASKED.swap(true, Ordering::SeqCst) {
        return false;
    }
    // If a previous invocation left a temporary preference pending for the
    // required terminal restart, load the original backup so this invocation
    // restores it on exit.
    match load_pending() {
        Ok(Some(st)) => {
            let mut g = match RESTORE.lock() {
                Ok(g) => g,
                Err(_) => return false,
            };
            if g.is_none() {
                println!(
                    "TERMINAL-GPU: loaded pending preference backup from {} (will restore on exit)",
                    pending_state_path().display()
                );
                *g = Some(st);
            }
        }
        Ok(None) => {}
        Err(e) => {
            println!(
                "TERMINAL-GPU: note: pending preference backup unreadable ({e}); leaving it in place"
            );
        }
    }
    let mut target_keys: Vec<AdapterKey> = Vec::new();
    for id in target_pnp_ids {
        if let Some(k) = AdapterKey::parse_pnp_id(id) {
            if !target_keys.contains(&k) {
                target_keys.push(k);
            }
        }
    }
    if target_keys.is_empty() {
        return false;
    }
    let Some(term) = find_terminal() else {
        return false;
    };
    let adapters = enumerate_display_adapters();
    let other_adapters: Vec<DisplayAdapter> = adapters
        .iter()
        .filter(|a| !target_keys.contains(&a.key))
        .cloned()
        .collect();
    let only_target = adapters.is_empty()
        || adapters.iter().all(|a| target_keys.contains(&a.key));

    let pref = match pref_read(&term.exe) {
        Ok(v) => v,
        Err(e) => {
            println!(
                "  TERMINAL-GPU: note: cannot read Windows Graphics preference for {}: {e}",
                term.exe
            );
            None
        }
    };
    let render_target = render_pref_on_target(
        pref.as_deref(),
        &target_keys,
        !other_adapters.is_empty(),
    );
    let display_key = term
        .hwnd
        .and_then(monitor_adapter_for_window)
        .or_else(primary_display_adapter);
    let display_target = display_key.map(|k| target_keys.contains(&k));
    let on_target = if only_target {
        true
    } else {
        match render_target {
            Some(v) => v,
            None => display_target.unwrap_or(false),
        }
    };
    if !on_target {
        return false;
    }
    let target_keys_s: Vec<String> = target_keys.iter().map(|k| k.canonical()).collect();
    println!(
        "  TERMINAL-GPU: WARNING: this terminal {} ({}, pid {}) appears to be running on the target GPU {} ({}) during {flow}.",
        term.name,
        term.exe,
        term.pid,
        target_keys_s.join(", "),
        if pref.is_some() {
            "Windows Graphics preference matched"
        } else {
            "display/default GPU matched"
        }
    );
    println!(
        "  TERMINAL-GPU: the unlock may complete, but this terminal window may disappear or freeze while the GPU is disabled/reset."
    );
    if other_adapters.is_empty() {
        println!(
            "  TERMINAL-GPU: no distinct other GPU is available to bind this terminal to; continue headless/remote or accept the window risk."
        );
        return false;
    }
    let other = &other_adapters[0];
    if !specific_adapter_supported() {
        println!(
            "  TERMINAL-GPU: Windows 11 22H2+ (build {SPECIFIC_ADAPTER_SUPPORTED_BUILD}+) is required for SpecificAdapter GPU binding; leaving the preference unchanged."
        );
        return false;
    }
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        println!(
            "  TERMINAL-GPU: stdin/stdout is not interactive; not modifying HKCU\\{USER_GPU_PREFERENCES}. Other GPU available: {} ({})",
            other.desc,
            other.key.canonical()
        );
        return false;
    }
    print!(
        "  TERMINAL-GPU: temporarily bind {} to the non-target GPU {} ({}) in HKCU\\{USER_GPU_PREFERENCES}? [y/N] ",
        term.exe, other.desc, other.key.canonical()
    );
    let _ = std::io::stdout().flush();
    let mut ans = String::new();
    if std::io::stdin().read_line(&mut ans).is_err() {
        println!();
        return false;
    }
    let ans = ans.trim().to_ascii_lowercase();
    if ans != "y" && ans != "yes" {
        println!("  TERMINAL-GPU: preference not modified (continuing with the window risk).");
        return false;
    }
    match bind_terminal_to(&term.exe, other) {
        Ok(()) => {
            println!(
                "  TERMINAL-GPU: ACTION REQUIRED: Windows applies UserGpuPreferences when the terminal process starts. Close this terminal, open a new terminal (it should start on the other GPU), and rerun the same ssdiag command."
            );
            println!(
                "  TERMINAL-GPU: no OVR/Pascal unlock writes were performed by this run; the original preference is backed up at {} and will be restored when the next run exits.",
                pending_state_path().display()
            );
            println!(
                "  TERMINAL-GPU: note: if the monitor showing the window is physically driven by the target GPU, disabling that GPU may still blank that monitor."
            );
            true
        }
        Err(e) => {
            eprintln!("  TERMINAL-GPU: WARNING: could not set preference: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_key_parses_pnp_and_specific_forms() {
        let k = AdapterKey::parse_pnp_id(
            r"PCI\VEN_10DE&DEV_1B06&SUBSYS_376B1458&REV_A1\4&1&0&0008",
        )
        .unwrap();
        assert_eq!(k, AdapterKey { vendor: 0x10de, device: 0x1b06, subsys: 0x376b_1458 });
        assert_eq!(k.canonical(), "10DE&1B06&376B1458");
        assert_eq!(AdapterKey::parse_specific("10de&1b06&376b1458"), Some(k));
        assert_eq!(
            AdapterKey::parse_specific("10DE&1B06&376B1459"),
            Some(AdapterKey { vendor: 0x10de, device: 0x1b06, subsys: 0x376b_1459 })
        );
        // Leading zeroes in SubSysId are canonicalized.
        let z = AdapterKey::parse_pnp_id(
            r"PCI\VEN_8086&DEV_3E9B&SUBSYS_00001EFE&REV_02",
        )
        .unwrap();
        assert_eq!(z.canonical(), "8086&3E9B&1EFE");
        assert_eq!(AdapterKey::parse_specific("8086&3E9B&1EFE"), Some(z));
        assert!(AdapterKey::parse_pnp_id("ROOT\\DISPLAY\\0000").is_none());
    }

    #[test]
    fn user_gpu_pref_parse_and_merge_preserve_unrelated_tokens() {
        let other = AdapterKey { vendor: 0x8086, device: 0x3e9b, subsys: 0x8694_1043 };
        assert_eq!(parse_user_gpu_pref("GpuPreference=1;"), GpuPreference::PowerSaving);
        assert_eq!(parse_user_gpu_pref("GpuPreference=2;"), GpuPreference::HighPerformance);
        assert_eq!(
            parse_user_gpu_pref("AutoHDREnable=2097;SpecificAdapter=8086&3E9B&86941043;GpuPreference=1073741824;"),
            GpuPreference::Specific(other)
        );
        let merged = merge_gpu_preference(
            "AppStatus=1;AutoHDREnable=2097;GpuPreference=1;",
            other,
        );
        assert_eq!(
            merged,
            "AppStatus=1;AutoHDREnable=2097;SpecificAdapter=8086&3E9B&86941043;GpuPreference=1073741824;"
        );
        assert_eq!(
            parse_user_gpu_pref(&merged),
            GpuPreference::Specific(other)
        );
    }

    #[test]
    fn pending_backup_encoding_roundtrips_paths_and_values() {
        for s in ["", "C:\\Program Files\\WindowsApps\\WindowsTerminal.exe", "AutoHDREnable=1;GpuPreference=2;"] {
            assert_eq!(hex_decode(&hex_encode(s)).as_deref(), Some(s));
        }
        assert!(hex_decode("abc").is_none());
        assert!(hex_decode("zz").is_none());
    }

    #[test]
    fn render_preference_matching_is_fail_safe() {
        let target = AdapterKey { vendor: 0x10de, device: 0x1f07, subsys: 0x8671_1043 };
        let other = AdapterKey { vendor: 0x8086, device: 0x3e9b, subsys: 0x8694_1043 };
        let targets = [target];
        assert_eq!(
            render_pref_on_target(Some(&format!("SpecificAdapter={};GpuPreference=1073741824;", target.canonical())), &targets, true),
            Some(true)
        );
        assert_eq!(
            render_pref_on_target(Some(&format!("SpecificAdapter={};GpuPreference=1073741824;", other.canonical())), &targets, true),
            Some(false)
        );
        assert_eq!(render_pref_on_target(Some("GpuPreference=1;"), &targets, true), Some(false));
        assert_eq!(render_pref_on_target(Some("GpuPreference=2;"), &targets, true), Some(true));
        assert_eq!(render_pref_on_target(Some("GpuPreference=0;"), &targets, true), None);
        assert_eq!(render_pref_on_target(None, &targets, true), None);
    }
}
