# install-internal-esp-autostart.ps1 — 把 make-usbroot 生成的 tx 布局一键安装到本机
# 系统 ESP，并以固件 Boot#### 条目接管开机自动解锁（无需 U 盘）。
#
# 与 make-usbroot 的“非引导数据分区一键复制”不同，本脚本处理的是 ESP + NVRAM：
#   * 资产平铺到 ESP 根（booter_load_* / gsp_boot_* / fwimage_* / ...）
#   * loader 放到 \EFI\NVUNLOCK\BOOTX64.EFI
#   * 生成 \tx.ini（武装倒计时 + 链回目标 + chain_target_disk = 本 ESP 分区 GUID）
#   * 复用 Windows Boot Manager 条目的 HD 节点创建 Boot####，并置顶 BootOrder
#   * 全部写入逐项读回校验；状态与备份落在 StateDir（默认 ProgramData）
#
# 不做的事：不建/缩/改分区，不改 \EFI\Microsoft\... 或 \EFI\BOOT\bootx64.efi 等
# 既有引导文件，不写任何 NVIDIA 固件资产（资产来自本地 make-usbroot 输出）。
#
# 用法（必须在管理员 PowerShell 中运行）：
#   .\tools\windows\install-internal-esp-autostart.ps1 -SourceDir .\release\usbroot-tu11x
#   .\tools\windows\install-internal-esp-autostart.ps1 -SourceDir ... -Countdown 5
#   .\tools\windows\install-internal-esp-autostart.ps1 ... -OneShot   # 只设 BootNext 试一次
#   .\tools\windows\install-internal-esp-autostart.ps1 -Check
#   .\tools\windows\install-internal-esp-autostart.ps1 -Undo
#
# 前提：UEFI 启动、Secure Boot 已关（自编译 loader 未签名）、已用 make-usbroot 生成
# tx 布局（loader 带 TX BUILD 横幅；tx.ini 形态，非 legacy marker 形态）。
# 重新武装/更新时重复运行安装命令即可；-Undo 按状态文件回滚并读回校验。
#
# -Check 退出码：0 安装完好；2 未安装（无状态文件）；1 读回异常或其它错误。
# -Undo  退出码：0 回滚完成；1 有步骤失败（逐项列出）。
#
# SPDX-License-Identifier: GPL-2.0-only

[CmdletBinding()]
param(
    # 只读体检：校验状态文件、NVRAM 条目和 ESP 文件哈希（挂载 ESP 需要管理员）。
    [switch]$Check,
    # 按状态文件回滚：移除 Boot#### / 清除 BootNext / 去掉 BootOrder 里的本项 / 删除装入 ESP 的文件。
    [switch]$Undo,
    # 仅做一次引导演练：只写 BootNext 指向新条目，不改 BootOrder；之后正常安装即可转正。
    [switch]$OneShot,
    # make-usbroot 的输出目录（含 EFI\BOOT\BOOTX64.EFI、根级 .bin 资产与可选 tx.ini）。
    [string]$SourceDir = "",
    # 武装倒计时秒数（0..30）：倒计时内任意按键仍会零写中止。
    [ValidateRange(0, 30)]
    [int]$Countdown = 5,
    # 链回目标（卷相对 EFI 路径）；缺省沿用源 tx.ini 的 chain_target，再缺省为 Windows Boot Manager。
    [string]$ChainTarget = "",
    # 覆盖源 tx.ini 的 select_bdf（源里没有则新增）。
    [string]$SelectBdf = "",
    # 覆盖源 tx.ini 的 tpc_unlock（源里没有则新增；“all-off”只回收健康 [OFF] TPC）。
    [string]$TpcUnlock = "",
    # 覆盖固件启动项描述；缺省由 nvuu-stick.json 的 families 推导（或沿用已有同名条目）。
    [string]$Description = "",
    # 状态与备份目录；缺省 %ProgramData%\nv-uefi-unlocker\internal-autostart。
    [string]$StateDir = ""
)

$ErrorActionPreference = 'Stop'

function Say([string]$m) { Write-Host $m }

# ======================= pure helpers (spliced by tests) =======================
# 以下函数不访问文件系统、NVRAM 或系统状态，测试脚本直接 splice 这一段做单元校验。

function ConvertTo-GuidD {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) { throw 'empty GUID' }
    $g = [Guid]::Empty
    if (-not [Guid]::TryParse($Value.Trim(), [ref]$g)) { throw "invalid GUID: '$Value'" }
    return $g.ToString('D').ToLowerInvariant()
}

function ConvertTo-HexString {
    param([byte[]]$Bytes)
    if ($null -eq $Bytes) { return '' }
    return (($Bytes | ForEach-Object { $_.ToString('X2') }) -join '')
}

function Get-BytesSha256 {
    param([byte[]]$Bytes)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        return (ConvertTo-HexString ($sha.ComputeHash($Bytes)))
    } finally {
        $sha.Dispose()
    }
}

# 判断 loader 是否为 tx 构建：banner.rs 的 TX 横幅只出现在 --features tx 产物里。
function Test-TxLoaderBytes {
    param([byte[]]$Bytes)
    if ($null -eq $Bytes -or $Bytes.Length -eq 0) { return $false }
    $text = [Text.Encoding]::ASCII.GetString($Bytes)
    return $text.Contains('TX BUILD: CONTAINS GPU-WRITE PATHS')
}

# 取根级资产文件名：与加载器/制盘器的命名一致，排除 gsp_*.bin 原始 ELF 等中间产物。
function Select-AssetNames {
    param([string[]]$Names)
    $out = @()
    foreach ($n in @($Names)) {
        if ($n -match '^(booter_load_|gsp_boot_|fwimage_|fwsignature_|v67-|scrubber_|sec2_bl_).*\.bin$') {
            $out += $n
        }
    }
    return @($out | Sort-Object -Unique)
}

function Get-TxIniKey {
    param([string]$Line)
    if ($null -eq $Line) { return $null }
    $t = $Line.Trim()
    if ($t.Length -eq 0 -or $t.StartsWith('#')) { return $null }
    if ($t -match '^([A-Za-z0-9_]+)\s*(=.*)?$') { return $Matches[1] }
    return $null
}

function Get-TxIniValue {
    param([string]$Text, [string]$Key)
    if ([string]::IsNullOrEmpty($Text)) { return $null }
    $want = $Key.ToLowerInvariant()
    foreach ($raw in ($Text -split "`r?`n")) {
        $line = $raw.Trim()
        if ($line.Length -eq 0 -or $line.StartsWith('#')) { continue }
        $k = Get-TxIniKey $line
        if ($null -eq $k) { continue }
        if ($k.ToLowerInvariant() -ne $want) { continue }
        $eq = $line.IndexOf('=')
        if ($eq -lt 0) { return '' }
        return $line.Substring($eq + 1).Trim()
    }
    return $null
}

# tx.ini 键与旧式 marker 文件的对应表（源自 txini/src/lib.rs markers_for）；
# 同一键在 INI 与 marker 同时出现时 loader 会 INI-REFUSED，因此安装前必须查冲突。
function Get-TxMarkerNames {
    param([Parameter(Mandatory = $true)][string]$Key)
    $k = $Key.Trim().ToLowerInvariant()
    $map = @{
        'i_know_what_i_am_doing' = @('i_know_what_i_am_doing.txt')
        'chain_target'           = @('chain-target.txt')
        'chain_target_disk'      = @('chain-target-disk.txt')
        'prom_sha256'            = @('tx-prom-sha256.txt')
        'select_bdf'             = @('tx-select-bdf.txt')
        'output'                 = @('tx-quiet.txt', 'tx-ultrafast.txt')
        'log_commit'             = @('tx-log-commit.txt', 'tx-log-commit-lines.txt')
        'reconnect'              = @('tx-no-reconnect.txt')
        'dry_run'                = @('tx-dry-run.txt')
        'agitate_only'           = @('tx-agitate-only.txt')
        'fwsec_only'             = @('tx-fwsec-only.txt')
        'exit_fw'                = @('tx-exit-fw.txt')
        'no_log'                 = @('tx-no-log.txt')
        'console'                = @('tx-no-console.txt')
        'no_console'             = @('tx-no-console.txt')
        'preserve_log'           = @('tx-preserve-log.txt')
        'relock'                 = @('tx-relock.txt')
        'force_continue'         = @('tx-force-continue.txt')
        'preload'                = @('tx-preload.txt')
        'ebs_watch'              = @('tx-ebs-watch.txt')
        'ebs_selftest'           = @('tx-ebs-selftest.txt')
        'host_probe'             = @('tx-host-probe.txt')
        'gop_no_reorder'         = @('tx-gop-no-reorder.txt')
        'rebar'                  = @('tx-rebar.txt', 'tx-rebar-read.txt', 'tx-rebar-scan.txt')
        'rebar_route'            = @('tx-rebar-ecam.txt')
        'rebar_gop'              = @('tx-rebar-gop.txt')
        'rebar_then_tx'          = @('tx-rebar-then-tx.txt', 'tx-rebar-only.txt')
        'rebar_force'            = @('tx-rebar-force.txt')
        'no_asset_cache'         = @('tx-no-asset-cache.txt')
        'cmp_gen3'               = @('tx-cmp-gen3.txt')
        'quadro'                 = @('tx-quadro.txt', 'tx-no-quadro.txt')
        'tpc_unlock'             = @('tx-tpc-unlock.txt')
        'tpc_lock'               = @('tx-tpc-lock.txt')
        'gpc_unlock'             = @('tx-gpc-unlock.txt')
        'ring_enum'              = @('tx-ring-enum.txt')
        'wpr'                    = @('tx-small-wpr.txt', 'tx-big-wpr.txt')
        'ignore_key'             = @('tx-ignore-key.txt')
        'input_reset'            = @('input-reset.txt')
        'gop_hide'               = @('tx-gop-hide.txt')
        'native_gop'             = @('tx-native-gop.txt')
        'fb_gb'                  = @('tu10x-fb-gb.txt')
        'flush_lines'            = @('tx-flush-lines.txt')
    }
    if ($map.ContainsKey($k)) { return @($map[$k]) }
    # 其余键按文档规则推导：tx-<key，下划线换连字符>.txt
    return @('tx-' + $k.Replace('_', '-') + '.txt')
}

# 生成最终 \tx.ini：接管 i_know_what_i_am_doing / chain_target / chain_target_disk
# 以及显式覆盖的键，其余源配置（select_bdf / tpc_unlock / output / gpc_unlock ...）原样保留。
function New-TxIniText {
    param(
        [string]$SourceText,
        [int]$Countdown,
        [string]$ChainTarget,
        [string]$ChainTargetDisk,
        [hashtable]$Overrides
    )
    if ($Countdown -lt 0 -or $Countdown -gt 30) { throw "countdown out of range: $Countdown" }
    if ([string]::IsNullOrEmpty($ChainTarget)) { throw 'empty chain target' }
    if (-not $ChainTarget.StartsWith('\') -or $ChainTarget.Contains('/') -or $ChainTarget.Length -gt 240) {
        throw "chain target is not a volume-relative EFI path: '$ChainTarget'"
    }
    [void](ConvertTo-GuidD $ChainTargetDisk)
    $managed = @('i_know_what_i_am_doing', 'chain_target', 'chain_target_disk')
    $drop = @($managed)
    if ($null -ne $Overrides) {
        foreach ($k in @($Overrides.Keys)) { $drop += ([string]$k).ToLowerInvariant() }
    }
    $kept = New-Object System.Collections.Generic.List[string]
    if (-not [string]::IsNullOrEmpty($SourceText)) {
        foreach ($raw in ($SourceText -split "`r?`n")) {
            $line = $raw.TrimEnd()
            if ($line -match '^\s*$') { continue }
            if ($line -match '^\s*#') {
                # 丢弃源文件的 \tx.ini 头注释，避免与新头重复；其余注释保留。
                if ($line -match '^#\s*\\tx\.ini\s*-') { continue }
                [void]$kept.Add($line)
                continue
            }
            $key = Get-TxIniKey $line
            if ($null -eq $key) { [void]$kept.Add($line); continue }
            if ($drop -contains $key.ToLowerInvariant()) { continue }
            [void]$kept.Add($line)
        }
    }
    $out = New-Object System.Collections.Generic.List[string]
    [void]$out.Add('# \tx.ini - internal ESP autostart (nv-uefi-unlocker tools/windows/install-internal-esp-autostart.ps1)')
    [void]$out.Add("# Armed countdown: $Countdown s auto-run; ANY key during countdown aborts with zero GPU writes.")
    [void]$out.Add("i_know_what_i_am_doing = $Countdown")
    [void]$out.Add("chain_target = $ChainTarget")
    [void]$out.Add("chain_target_disk = $ChainTargetDisk")
    if ($null -ne $Overrides) {
        foreach ($k in @($Overrides.Keys | Sort-Object)) {
            $v = [string]$Overrides[$k]
            if ($v -match "[`r`n]") { throw "override value for $k contains a newline" }
            [void]$out.Add("$k = $v")
        }
    }
    foreach ($l in $kept) { [void]$out.Add($l) }
    return (($out -join "`r`n") + "`r`n")
}

# 解析 UEFI load option：Attributes(4) + FilePathListLength(2) + UTF-16 描述(NUL 结尾)
# + 设备路径（HD 节点 / FilePath 节点 / End 节点）。
function ConvertFrom-LoadOption {
    param([byte[]]$Data)
    if ($null -eq $Data -or $Data.Length -lt 8) { throw 'load option too short' }
    [uint32]$attrs = [BitConverter]::ToUInt32($Data, 0)
    [int]$fpl = [BitConverter]::ToUInt16($Data, 4)
    $sb = New-Object System.Text.StringBuilder
    $p = 6
    $terminated = $false
    while ($p + 1 -lt $Data.Length) {
        [uint16]$c = [BitConverter]::ToUInt16($Data, $p)
        $p += 2
        if ($c -eq 0) { $terminated = $true; break }
        [void]$sb.Append([char]$c)
    }
    if (-not $terminated) { throw 'load option description is not NUL-terminated' }
    if ($fpl -le 0) { throw 'load option has no device path' }
    if ($p + $fpl -gt $Data.Length) { throw 'load option device path is truncated' }
    $dp = New-Object byte[] $fpl
    [Array]::Copy($Data, $p, $dp, 0, $fpl)
    $hd = $null
    $filePath = ''
    $o = 0
    $nodes = 0
    $endSeen = $false
    while ($o + 4 -le $fpl) {
        $nodes++
        if ($nodes -gt 128) { throw 'device path has too many nodes' }
        [byte]$type = $dp[$o]
        [byte]$sub = $dp[$o + 1]
        [int]$len = [BitConverter]::ToUInt16($dp, $o + 2)
        if ($len -lt 4 -or ($o + $len) -gt $fpl) { throw "invalid device path node length at offset $o" }
        if ($type -eq 0x7F -and $sub -eq 0xFF) { $endSeen = $true; break }
        if ($type -eq 0x04 -and $sub -eq 0x01 -and $null -eq $hd) {
            $hd = New-Object byte[] $len
            [Array]::Copy($dp, $o, $hd, 0, $len)
        } elseif ($type -eq 0x04 -and $sub -eq 0x04) {
            $s = [Text.Encoding]::Unicode.GetString($dp, $o + 4, $len - 4)
            $z = $s.IndexOf([char]0)
            if ($z -ge 0) { $s = $s.Substring(0, $z) }
            $filePath = $s
        }
        $o += $len
    }
    if (-not $endSeen) { throw 'device path end node missing' }
    return [pscustomobject]@{
        Attributes         = $attrs
        FilePathListLength = $fpl
        Description        = $sb.ToString()
        HdNode             = $hd
        FilePath           = $filePath
        DevicePath         = $dp
    }
}

# HD 节点（type 4 / subtype 1，42 字节）偏移 24..39 是 GPT 分区 GUID（混合端序）。
function Test-HdNodeMatchesGuid {
    param([byte[]]$HdNode, [string]$GuidD)
    if ($null -eq $HdNode -or $HdNode.Length -lt 42) { return $false }
    if ($HdNode[0] -ne 4 -or $HdNode[1] -ne 1) { return $false }
    [int]$len = [BitConverter]::ToUInt16($HdNode, 2)
    if ($len -ne $HdNode.Length) { return $false }
    $want = ([Guid]::Parse((ConvertTo-GuidD $GuidD))).ToByteArray()
    for ($i = 0; $i -lt 16; $i++) {
        if ($HdNode[24 + $i] -ne $want[$i]) { return $false }
    }
    return $true
}

# 用现有 Windows Boot Manager 的 HD 节点拼新条目：attrs=1(ACTIVE)，设备路径 = HD + FilePath + End。
function New-HdLoadOption {
    param(
        [Parameter(Mandatory = $true)][byte[]]$HdNode,
        [Parameter(Mandatory = $true)][string]$FilePath,
        [Parameter(Mandatory = $true)][string]$Description,
        [uint32]$Attributes = 1
    )
    if ($null -eq $HdNode -or $HdNode.Length -lt 42 -or $HdNode[0] -ne 4 -or $HdNode[1] -ne 1) { throw 'invalid HD node' }
    [int]$hdLen = [BitConverter]::ToUInt16($HdNode, 2)
    if ($hdLen -ne $HdNode.Length) { throw 'HD node length mismatch' }
    if (-not $FilePath.StartsWith('\') -or $FilePath.Contains('/') -or $FilePath.Length -gt 240) {
        throw "invalid EFI path: '$FilePath'"
    }
    if ([string]::IsNullOrEmpty($Description) -or $Description -match "[`r`n]") { throw 'invalid load option description' }
    $descBytes = [Text.Encoding]::Unicode.GetBytes($Description + [char]0)
    $pathBytes = [Text.Encoding]::Unicode.GetBytes($FilePath + [char]0)
    [int]$fileNodeLen = 4 + $pathBytes.Length
    [int]$dpLen = $HdNode.Length + $fileNodeLen + 4
    if ($fileNodeLen -gt 65535 -or $dpLen -gt 65535) { throw 'device path too long' }
    [int]$total = 4 + 2 + $descBytes.Length + $dpLen
    $out = New-Object byte[] $total
    [BitConverter]::GetBytes([uint32]$Attributes).CopyTo($out, 0)
    [BitConverter]::GetBytes([uint16]$dpLen).CopyTo($out, 4)
    [Array]::Copy($descBytes, 0, $out, 6, $descBytes.Length)
    $o = 6 + $descBytes.Length
    [Array]::Copy($HdNode, 0, $out, $o, $HdNode.Length)
    $o += $HdNode.Length
    $out[$o] = 4
    $out[$o + 1] = 4
    [BitConverter]::GetBytes([uint16]$fileNodeLen).CopyTo($out, $o + 2)
    [Array]::Copy($pathBytes, 0, $out, $o + 4, $pathBytes.Length)
    $o += $fileNodeLen
    $out[$o] = 0x7F
    $out[$o + 1] = 0xFF
    $out[$o + 2] = 0x04
    $out[$o + 3] = 0x00
    return ,$out
}

function Format-BootOptionId {
    param([int]$Index)
    if ($Index -lt 0 -or $Index -gt 0xFFFF) { throw "boot index out of range: $Index" }
    return ('Boot{0:X4}' -f $Index)
}

function Get-BootOrderIndexes {
    param([byte[]]$Order)
    if ($null -eq $Order) { return @() }
    if (($Order.Length % 2) -ne 0) { throw 'BootOrder length is odd' }
    $list = New-Object System.Collections.Generic.List[int]
    for ($i = 0; $i -lt $Order.Length; $i += 2) {
        [void]$list.Add([int][BitConverter]::ToUInt16($Order, $i))
    }
    return $list.ToArray()
}

function Format-BootOrder {
    param([byte[]]$Order)
    $ids = @(Get-BootOrderIndexes -Order $Order)
    if ($ids.Count -eq 0) { return '' }
    return (($ids | ForEach-Object { '{0:X4}' -f $_ }) -join ',')
}

function Remove-BootOrderIndex {
    param([byte[]]$Order, [int]$Index)
    if ($null -eq $Order) { return ,([byte[]]@()) }
    if (($Order.Length % 2) -ne 0) { throw 'BootOrder length is odd' }
    if ($Index -lt 0 -or $Index -gt 0xFFFF) { throw "boot index out of range: $Index" }
    $list = New-Object System.Collections.Generic.List[byte]
    for ($i = 0; $i -lt $Order.Length; $i += 2) {
        $v = [BitConverter]::ToUInt16($Order, $i)
        if ([int]$v -eq $Index) { continue }
        [void]$list.Add($Order[$i])
        [void]$list.Add($Order[$i + 1])
    }
    return ,$list.ToArray()
}

# 把 Index 放到 BootOrder 首位，同时删掉原有重复项（保留其余项相对顺序）。
function Join-BootOrder {
    param([byte[]]$Order, [int]$Index)
    if ($Index -lt 0 -or $Index -gt 0xFFFF) { throw "boot index out of range: $Index" }
    $rest = [byte[]](Remove-BootOrderIndex -Order $Order -Index $Index)
    $out = New-Object byte[] (2 + $rest.Length)
    [BitConverter]::GetBytes([uint16]$Index).CopyTo($out, 0)
    if ($rest.Length -gt 0) { [Array]::Copy($rest, 0, $out, 2, $rest.Length) }
    return ,$out
}

# ===================== end pure helpers =====================

# --- 固件环境变量（UEFI global variable GUID）与本机权限 ---

if (-not ('NvuuFw' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class NvuuFw {
    private const string EfiGlobal = "{8be4df61-93ca-11d2-aa0d-00e098032b8c}";

    [StructLayout(LayoutKind.Sequential)]
    private struct LUID { public uint LowPart; public int HighPart; }

    [StructLayout(LayoutKind.Sequential)]
    private struct TOKEN_PRIVILEGES { public uint PrivilegeCount; public LUID Luid; public uint Attributes; }

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool OpenProcessToken(IntPtr ProcessHandle, uint DesiredAccess, out IntPtr TokenHandle);

    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool LookupPrivilegeValueW(string lpSystemName, string lpName, out LUID lpLuid);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool AdjustTokenPrivileges(IntPtr TokenHandle, bool DisableAllPrivileges,
        ref TOKEN_PRIVILEGES NewState, uint BufferLength, IntPtr PreviousState, IntPtr ReturnLength);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool CloseHandle(IntPtr hObject);

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern uint GetFirmwareEnvironmentVariableExW(string lpName, string lpGuid,
        [Out] byte[] pBuffer, uint nSize, out uint pdwAttributes);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool SetFirmwareEnvironmentVariableExW(string lpName, string lpGuid,
        IntPtr pValue, uint nSize, uint dwAttributes);

    public static string EnableSystemEnvironmentPrivilege() {
        IntPtr tok;
        if (!OpenProcessToken(GetCurrentProcess(), 0x28, out tok)) return "OpenProcessToken failed win32=" + Marshal.GetLastWin32Error();
        try {
            LUID luid;
            if (!LookupPrivilegeValueW(null, "SeSystemEnvironmentPrivilege", out luid)) return "LookupPrivilegeValue failed win32=" + Marshal.GetLastWin32Error();
            TOKEN_PRIVILEGES tp = new TOKEN_PRIVILEGES();
            tp.PrivilegeCount = 1;
            tp.Luid = luid;
            tp.Attributes = 2; // SE_PRIVILEGE_ENABLED
            if (!AdjustTokenPrivileges(tok, false, ref tp, 0, IntPtr.Zero, IntPtr.Zero)) return "AdjustTokenPrivileges failed win32=" + Marshal.GetLastWin32Error();
            int err = Marshal.GetLastWin32Error();
            return err == 0 ? "ok" : "AdjustTokenPrivileges win32=" + err;
        } finally {
            CloseHandle(tok);
        }
    }

    public static byte[] GetVar(string name, out uint attr, out int err) {
        byte[] buf = new byte[65536];
        uint a;
        uint n = GetFirmwareEnvironmentVariableExW(name, EfiGlobal, buf, (uint)buf.Length, out a);
        err = Marshal.GetLastWin32Error();
        attr = a;
        if (n == 0 || n > (uint)buf.Length) return null;
        byte[] r = new byte[n];
        Array.Copy(buf, r, (int)n);
        return r;
    }

    public static int SetVar(string name, byte[] data, uint attr, out int err) {
        bool ok;
        if (data == null) {
            ok = SetFirmwareEnvironmentVariableExW(name, EfiGlobal, IntPtr.Zero, 0, 0);
        } else if (data.Length == 0) {
            ok = SetFirmwareEnvironmentVariableExW(name, EfiGlobal, IntPtr.Zero, 0, attr);
        } else {
            IntPtr p = Marshal.AllocHGlobal(data.Length);
            try {
                Marshal.Copy(data, 0, p, data.Length);
                ok = SetFirmwareEnvironmentVariableExW(name, EfiGlobal, p, (uint)data.Length, attr);
            } finally {
                Marshal.FreeHGlobal(p);
            }
        }
        err = Marshal.GetLastWin32Error();
        if (ok) return 0;
        return err == 0 ? -1 : err;
    }
}
'@
}

$script:EspLetter = $null
$script:EspMounted = $false
$script:UnmountFailed = $false
$script:ExitCode = 0

function Test-IsAdmin {
    $ident = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($ident)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Test-IsUefiBoot {
    if ($env:firmware_type) { return ($env:firmware_type -ieq 'UEFI') }
    try {
        $v = (Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control' -Name PEFirmwareType -ErrorAction Stop).PEFirmwareType
        return ([int]$v -eq 2)
    } catch {
        return $true   # 无法判定时不阻断，挂载 ESP 的步骤仍会失败关闭
    }
}

function Get-FirmwareVar {
    param([Parameter(Mandatory = $true)][string]$Name)
    [uint32]$attr = 0
    [int]$err = 0
    $data = [NvuuFw]::GetVar($Name, [ref]$attr, [ref]$err)
    if ($null -eq $data) { return $null }
    return [pscustomobject]@{ Name = $Name; Data = $data; Attribute = $attr }
}

function Set-FirmwareVarRaw {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][byte[]]$Data,
        [uint32]$Attribute = 7
    )
    [int]$err = 0
    [int]$rc = [NvuuFw]::SetVar($Name, $Data, $Attribute, [ref]$err)
    if ($rc -ne 0) { throw "set firmware variable $Name failed (win32=$err)" }
}

function Remove-FirmwareVar {
    param([Parameter(Mandatory = $true)][string]$Name)
    [int]$err = 0
    [int]$rc = [NvuuFw]::SetVar($Name, $null, [uint32]0, [ref]$err)
    if ($rc -ne 0) { throw "delete firmware variable $Name failed (win32=$err)" }
}

function Get-FileSha256 {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

function Read-AllBytesOrNull {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    return ,([IO.File]::ReadAllBytes($Path))
}

function Write-Utf8NoBom {
    param([string]$Path, [string]$Text)
    $dir = Split-Path -Path $Path -Parent
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding($false)))
}

# --- ESP 挂载 / 卸载 ---

function Find-FreeDriveLetter {
    foreach ($c in @('S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', 'R', 'Q', 'P', 'O', 'N', 'M', 'L', 'K', 'J', 'I', 'H', 'G', 'F', 'E', 'D')) {
        if (-not (Test-Path -LiteralPath "${c}:\")) { return [string]$c }
    }
    throw 'no free drive letter available to mount the ESP'
}

# 挂载当前启动盘的 ESP 到空闲盘符，并用 GptType 校验它确实是 EFI System Partition。
function Mount-Esp {
    $letter = Find-FreeDriveLetter
    $root = "${letter}:\"
    $out = (& mountvol.exe "${letter}:" /S 2>&1 | Out-String).Trim()
    Start-Sleep -Milliseconds 1200
    if (-not (Test-Path -LiteralPath $root)) { throw "mountvol ${letter}: /S failed: $out" }
    $script:EspLetter = $letter
    $script:EspMounted = $true
    $part = $null
    try {
        $part = Get-Partition -DriveLetter $letter -ErrorAction Stop
    } catch {
        throw "cannot query partition for ${letter}: (Get-Partition failed): $($_.Exception.Message)"
    }
    $gpt = "$($part.GptType)".ToLowerInvariant()
    if ($gpt -ne '{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}') {
        throw "volume ${letter}: is not an EFI System Partition (GptType=$gpt)"
    }
    return [pscustomobject]@{
        Letter        = $letter
        Root          = $root
        PartitionGuid = (ConvertTo-GuidD ([string]$part.Guid))
    }
}

function Dismount-Esp {
    if (-not $script:EspMounted -or -not $script:EspLetter) { return $true }
    $letter = $script:EspLetter
    for ($try = 1; $try -le 6; $try++) {
        & mountvol.exe "${letter}:" /D 2>&1 | Out-Null
        Start-Sleep -Milliseconds 500
        if (-not (Test-Path -LiteralPath "${letter}:\")) {
            $script:EspMounted = $false
            return $true
        }
    }
    return $false
}

# --- 状态文件（默认 %ProgramData%\nv-uefi-unlocker\internal-autostart） ---

function Resolve-StateDir {
    param([string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) {
        return (Join-Path $env:ProgramData 'nv-uefi-unlocker\internal-autostart')
    }
    return [IO.Path]::GetFullPath($Value)
}

function Read-StateFile {
    param([string]$StateDirPath)
    $path = Join-Path $StateDirPath 'state.json'
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { return $null }
    $raw = [IO.File]::ReadAllText($path, [Text.Encoding]::UTF8)
    if ([string]::IsNullOrWhiteSpace($raw)) { return $null }
    try {
        $obj = $raw | ConvertFrom-Json
    } catch {
        throw "state file is not valid JSON: $path ($($_.Exception.Message))"
    }
    if ($null -eq $obj -or $obj.schema -ne 1) { throw "unsupported state file schema: $path" }
    return $obj
}

function Convert-StateToJson {
    param($State)
    return ($State | ConvertTo-Json -Depth 6)
}

# --- 源布局（make-usbroot 输出）读取 ---

function Resolve-SourceDir {
    param([string]$Value)
    if (-not [string]::IsNullOrWhiteSpace($Value)) {
        $p = [IO.Path]::GetFullPath($Value)
        if (-not (Test-Path -LiteralPath $p -PathType Container)) { throw "source layout not found: $p" }
        return $p.TrimEnd('\')
    }
    $repoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
    $candidates = @()
    foreach ($c in @(
        (Join-Path $repoRoot 'release\usbroot'),
        (Join-Path $repoRoot 'usbroot'),
        (Join-Path (Get-Location).Path 'usbroot'),
        (Join-Path (Get-Location).Path 'release\usbroot'))) {
        if (Test-Path -LiteralPath $c -PathType Container) {
            $candidates += [IO.Path]::GetFullPath($c).TrimEnd('\')
        }
    }
    $candidates = @($candidates | Select-Object -Unique)
    if ($candidates.Count -eq 0) {
        $foundDirs = @(Get-ChildItem -LiteralPath (Join-Path $repoRoot 'release') -Directory -Filter 'usbroot*' -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)
        if ($foundDirs.Count -eq 1) {
            $candidates += $foundDirs[0].TrimEnd('\')
        } elseif ($foundDirs.Count -gt 1) {
            throw "multiple usbroot layouts under release\; pass -SourceDir explicitly: $($foundDirs -join ', ')"
        }
    }
    if ($candidates.Count -eq 0) { throw 'no usbroot layout found; build one with release/make-usbroot.ps1 or pass -SourceDir' }
    if ($candidates.Count -gt 1) { throw "multiple usbroot layouts found; pass -SourceDir explicitly: $($candidates -join ', ')" }
    return $candidates[0]
}

function Read-SourceLayout {
    param([string]$SourceDirPath)
    $src = [IO.Path]::GetFullPath($SourceDirPath).TrimEnd('\')
    if (-not (Test-Path -LiteralPath $src -PathType Container)) { throw "source layout not found: $src" }
    $loaderPath = Join-Path $src 'EFI\BOOT\BOOTX64.EFI'
    if (-not (Test-Path -LiteralPath $loaderPath -PathType Leaf)) { throw "source layout is missing EFI\BOOT\BOOTX64.EFI: $src" }
    $loaderBytes = [IO.File]::ReadAllBytes($loaderPath)
    if (-not (Test-TxLoaderBytes -Bytes $loaderBytes)) {
        throw 'source loader is not a tx build (no TX BUILD banner); build with make-usbroot.ps1 (cargo efi-tx) first'
    }
    $rootNames = @(Get-ChildItem -LiteralPath $src -File -ErrorAction Stop | ForEach-Object { $_.Name })
    $assets = @(Select-AssetNames -Names $rootNames)
    if ($assets.Count -eq 0) { throw "source layout has no root .bin assets: $src" }
    $legacyNames = @('i_know_what_i_am_doing.txt', 'chain-target.txt', 'chain-target-disk.txt',
        'tx-quiet.txt', 'tx-ultrafast.txt', 'tx-tpc-unlock.txt', 'tx-tpc-lock.txt',
        'tx-gpc-unlock.txt', 'tx-select-bdf.txt')
    $legacy = @($legacyNames | Where-Object { Test-Path -LiteralPath (Join-Path $src $_) })
    if ($legacy.Count -gt 0) {
        throw ("source layout uses legacy marker files ({0}); rebuild with make-usbroot.ps1 without -LegacyMarkers (tx.ini layout)" -f ($legacy -join ', '))
    }
    $txPath = Join-Path $src 'tx.ini'
    $txText = ''
    if (Test-Path -LiteralPath $txPath -PathType Leaf) {
        $txText = [IO.File]::ReadAllText($txPath, [Text.Encoding]::UTF8)
    }
    return [pscustomobject]@{
        Path        = $src
        LoaderPath  = $loaderPath
        LoaderBytes = $loaderBytes
        AssetNames  = $assets
        TxIniText   = $txText
    }
}

function Get-DefaultDescription {
    param([string]$SourceDirPath)
    $families = ''
    $jsonPath = Join-Path $SourceDirPath 'nvuu-stick.json'
    if (Test-Path -LiteralPath $jsonPath -PathType Leaf) {
        try {
            $j = ([IO.File]::ReadAllText($jsonPath, [Text.Encoding]::UTF8)) | ConvertFrom-Json
            if ($null -ne $j.families) {
                if ($j.families -is [string]) { $families = $j.families }
                else { $families = (@($j.families) -join ',') }
            }
        } catch {
            $families = ''
        }
    }
    $families = ("$families").Trim().ToLowerInvariant()
    if ($families -match '^[a-z0-9]+(,[a-z0-9]+)*$') {
        $cand = "NV Unlock $families (autostart)"
        if ($cand.Length -le 48) { return $cand }
    }
    return 'NV Unlock (autostart)'
}

# --- 固件 Boot#### 条目枚举与筛选 ---

# 扫描 Boot0000..Boot00FF，返回可解析的条目对象（Index / Variable / LoadOption）。
function Get-AllBootEntries {
    $list = @()
    for ($i = 0; $i -lt 256; $i++) {
        $v = Get-FirmwareVar -Name (Format-BootOptionId -Index $i)
        if ($null -eq $v) { continue }
        $lo = $null
        try { $lo = ConvertFrom-LoadOption -Data $v.Data } catch { continue }
        $list += [pscustomobject]@{ Index = $i; Variable = $v; LoadOption = $lo }
    }
    return @($list)
}

# 选一个 Windows Boot Manager 条目作模板：HD 节点必须指向本 ESP 分区 GUID；
# 优先路径为 \EFI\Microsoft\Boot\bootmgfw.efi 的条目，其次描述为 Windows Boot Manager 的条目。
function Select-WindowsBootManagerEntry {
    param([object[]]$Entries, [byte[]]$BootOrder, [string]$EspGuid)
    $byIndex = @{}
    foreach ($e in @($Entries)) { $byIndex[[int]$e.Index] = $e }
    $ordered = @(Get-BootOrderIndexes -Order $BootOrder)
    $scan = @($ordered) + @(0..255 | Where-Object { $ordered -notcontains $_ })
    $fallback = $null
    foreach ($idx in $scan) {
        if (-not $byIndex.ContainsKey([int]$idx)) { continue }
        $lo = $byIndex[[int]$idx].LoadOption
        if ($null -eq $lo -or $null -eq $lo.HdNode) { continue }
        if (-not (Test-HdNodeMatchesGuid -HdNode $lo.HdNode -GuidD $EspGuid)) { continue }
        if ($lo.FilePath -ieq '\EFI\Microsoft\Boot\bootmgfw.efi') { return $byIndex[[int]$idx] }
        if ($null -eq $fallback -and $lo.Description -ieq 'Windows Boot Manager') { $fallback = $byIndex[[int]$idx] }
    }
    return $fallback
}

# 找出所有已指向 \EFI\NVUNLOCK\BOOTX64.EFI 且 HD 节点是本 ESP 的条目（旧的手工安装或本脚本旧安装）。
function Select-LoaderEntries {
    param([object[]]$Entries, [string]$EspGuid)
    $found = @()
    foreach ($e in @($Entries)) {
        $lo = $e.LoadOption
        if ($null -eq $lo -or $null -eq $lo.HdNode) { continue }
        if ($lo.FilePath -ine '\EFI\NVUNLOCK\BOOTX64.EFI') { continue }
        if (-not (Test-HdNodeMatchesGuid -HdNode $lo.HdNode -GuidD $EspGuid)) { continue }
        $found += $e
    }
    return @($found)
}

# 读 BootNext（2 字节小端索引）；不存在返回 $null。
function Get-BootNextIndex {
    $v = Get-FirmwareVar -Name 'BootNext'
    if ($null -eq $v -or $null -eq $v.Data -or $v.Data.Length -ne 2) { return $null }
    return [int][BitConverter]::ToUInt16($v.Data, 0)
}

# --- 状态与备份 ---

function Get-BackupDir {
    param([string]$StateDirPath)
    return (Join-Path $StateDirPath 'backup')
}

function Backup-EspFile {
    param([string]$EspRoot, [string]$RelativePath, [string]$BackupDir)
    $rel = $RelativePath.TrimStart('\')
    $src = Join-Path $EspRoot $rel
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { return $false }
    $dst = Join-Path $BackupDir ($rel -replace '[\\/:*?"<>|]', '_')
    $dstDir = Split-Path -Path $dst -Parent
    if (-not (Test-Path -LiteralPath $dstDir)) { New-Item -ItemType Directory -Force -Path $dstDir | Out-Null }
    Copy-Item -LiteralPath $src -Destination $dst -Force
    return $true
}

# 记录 ESP 上与本脚本管理范围重叠的已有文件（换装/手工安装的旧产物），
# 以便 -Undo 时恢复；返回相对路径 -> 备份文件名 的映射。
function Save-ExistingTargets {
    param([string]$EspRoot, [string]$BackupDir, [string[]]$Targets)
    $saved = @{}
    foreach ($rel in @($Targets)) {
        $full = Join-Path $EspRoot ($rel.TrimStart('\'))
        if (Test-Path -LiteralPath $full -PathType Leaf) {
            if (Backup-EspFile -EspRoot $EspRoot -RelativePath $rel -BackupDir $BackupDir) {
                $saved[$rel] = ($rel.TrimStart('\') -replace '[\\/:*?"<>|]', '_')
            }
        }
    }
    return $saved
}

function Restore-EspFile {
    param([string]$EspRoot, [string]$RelativePath, [string]$BackupDir)
    $rel = $RelativePath.TrimStart('\')
    $src = Join-Path $BackupDir ($rel -replace '[\\/:*?"<>|]', '_')
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { return $false }
    $dst = Join-Path $EspRoot $rel
    $dir = Split-Path -Path $dst -Parent
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    Copy-Item -LiteralPath $src -Destination $dst -Force
    return $true
}

# ESP 根目录上会与 tx.ini 键冲突的旧式 marker 文件。
function Get-ConflictMarkerNames {
    param([string[]]$IniKeys)
    $names = New-Object System.Collections.Generic.List[string]
    foreach ($k in @($IniKeys)) {
        foreach ($m in @(Get-TxMarkerNames -Key $k)) {
            if (-not $names.Contains($m)) { $names.Add($m) }
        }
    }
    return @($names)
}

# --- 管理员 / 平台门槛 ---

function Assert-InstallPreconditions {
    param([switch]$ForInstall)
    if (-not (Test-IsAdmin)) {
        throw 'this script must run from an elevated PowerShell (Run as Administrator): ESP mount and Boot#### NVRAM writes need admin'
    }
    if (-not (Test-IsUefiBoot)) {
        throw "this system is not booted in UEFI mode (firmware_type=$($env:firmware_type)); legacy BIOS boot cannot use Boot#### entries"
    }
    if ($ForInstall) {
        try {
            $sb = Confirm-SecureBootUEFI -ErrorAction Stop
            if ($sb) {
                throw 'Secure Boot is ON. The unsigned loader will be refused; disable Secure Boot in firmware setup first (this script never changes Secure Boot).'
            }
        } catch {
            $msg = $_.Exception.Message
            if ($msg -like 'Secure Boot is ON*') { throw }
            # Confirm-SecureBootUEFI throws "Cmdlet not supported on this platform" on some firmware; not fatal.
        }
    }
    $null = [NvuuFw]::EnableSystemEnvironmentPrivilege()
    $probe = Get-FirmwareVar -Name 'BootOrder'
    if ($null -eq $probe) {
        throw 'cannot read UEFI firmware variables (BootOrder): SeSystemEnvironmentPrivilege or firmware variable access unavailable'
    }
}

# --- 安装 ---

function Invoke-Install {
    Assert-InstallPreconditions -ForInstall
    $srcDir = Resolve-SourceDir -Value $SourceDir
    $layout = Read-SourceLayout -SourceDirPath $srcDir
    $stateDirPath = Resolve-StateDir -Value $StateDir
    if (-not (Test-Path -LiteralPath $stateDirPath)) { New-Item -ItemType Directory -Force -Path $stateDirPath | Out-Null }
    $backupDir = Get-BackupDir -StateDirPath $stateDirPath
    $oldState = Read-StateFile -StateDirPath $stateDirPath

    $mounted = $null
    try {
        $mounted = Mount-Esp
        $espRoot = $mounted.Root
        $espGuid = $mounted.PartitionGuid
        Say ("[esp] mounted at {0} (partition GUID {1})" -f $espRoot, $espGuid)

        $bootOrderVar = Get-FirmwareVar -Name 'BootOrder'
        if ($null -eq $bootOrderVar) { throw 'BootOrder variable is missing' }
        $origOrder = $bootOrderVar.Data
        $entries = @(Get-AllBootEntries)
        $wbm = Select-WindowsBootManagerEntry -Entries $entries -BootOrder $origOrder -EspGuid $espGuid
        if ($null -eq $wbm) {
            throw "no Windows Boot Manager entry with an HD node for ESP $espGuid was found; refusing to synthesize a device path"
        }
        Say ("[template] Boot{0:X4} '{1}' -> {2}" -f $wbm.Index, $wbm.LoadOption.Description, $wbm.LoadOption.FilePath)

        # 复用已有 loader 条目（手工安装或本脚本旧安装），否则挑最小空闲 Boot#### 号。
        $existing = @(Select-LoaderEntries -Entries $entries -EspGuid $espGuid)
        $bootIndex = -1
        if ($existing.Count -ge 1) {
            $bootIndex = [int]$existing[0].Index
            if ($oldState -and $null -ne $oldState.bootIndex) {
                foreach ($e in $existing) { if ([int]$e.Index -eq [int]$oldState.bootIndex) { $bootIndex = [int]$oldState.bootIndex } }
            }
        } elseif ($oldState -and $null -ne $oldState.bootIndex) {
            $cand = [int]$oldState.bootIndex
            if (-not ($entries | Where-Object { [int]$_.Index -eq $cand })) { $bootIndex = $cand }
        }
        if ($bootIndex -lt 0) {
            $used = @($entries | ForEach-Object { [int]$_.Index })
            for ($i = 0; $i -le 0xFF; $i++) {
                if ($used -notcontains $i) { $bootIndex = $i; break }
            }
        }
        if ($bootIndex -lt 0) { throw 'no free Boot#### variable slot in Boot0000..Boot00FF' }
        $bootVar = Format-BootOptionId -Index $bootIndex
        Say ("[nvram] target entry {0}" -f $bootVar)

        $desc = if (-not [string]::IsNullOrWhiteSpace($Description)) { $Description }
                elseif ($oldState -and -not [string]::IsNullOrWhiteSpace($oldState.description) -and $existing.Count -ge 1) { [string]$oldState.description }
                else { Get-DefaultDescription -SourceDirPath $srcDir }

        $chain = if (-not [string]::IsNullOrWhiteSpace($ChainTarget)) { $ChainTarget.Trim() }
                 elseif (-not [string]::IsNullOrWhiteSpace($(Get-TxIniValue -Text $layout.TxIniText -Key 'chain_target'))) { (Get-TxIniValue -Text $layout.TxIniText -Key 'chain_target') }
                 else { '\EFI\Microsoft\Boot\bootmgfw.efi' }
        if (-not $chain.StartsWith('\')) { $chain = '\' + $chain }

        $overrides = @{}
        $srcSelect = Get-TxIniValue -Text $layout.TxIniText -Key 'select_bdf'
        $srcTpc = Get-TxIniValue -Text $layout.TxIniText -Key 'tpc_unlock'
        if (-not [string]::IsNullOrWhiteSpace($SelectBdf)) {
            $overrides['select_bdf'] = $SelectBdf.Trim()
        } elseif ($null -ne $srcSelect -and $srcSelect -ne '') {
            $overrides['select_bdf'] = $srcSelect
        }
        if (-not [string]::IsNullOrWhiteSpace($TpcUnlock)) {
            $overrides['tpc_unlock'] = $TpcUnlock.Trim()
        } elseif ($null -ne $srcTpc -and $srcTpc -ne '') {
            $overrides['tpc_unlock'] = $srcTpc
        }
        # 去掉与上面重复的键以免输出两遍；New-TxIniText 会丢弃源文件中被覆盖的键。
        $txText = New-TxIniText -SourceText $layout.TxIniText -Countdown $Countdown -ChainTarget $chain -ChainTargetDisk $espGuid -Overrides $overrides

        $loaderRel = '\EFI\NVUNLOCK\BOOTX64.EFI'
        $txRel = '\tx.ini'
        $targets = New-Object System.Collections.Generic.List[string]
        $targets.Add($loaderRel)
        $targets.Add($txRel)
        foreach ($a in $layout.AssetNames) { $targets.Add('\' + $a) }

        # 冲突 marker：留在 ESP 根会让 tx.ini 整个被拒（INI-REFUSED），先备份再移除。
        $iniKeys = @('i_know_what_i_am_doing', 'chain_target', 'chain_target_disk', 'select_bdf', 'tpc_unlock')
        $conflictMarkers = @(Get-ConflictMarkerNames -IniKeys $iniKeys)
        $removedMarkers = @()
        if (-not $oldState) {
            # 首次安装才备份旧文件；重复运行保持最初备份不变。
            $savedFiles = Save-ExistingTargets -EspRoot $espRoot -BackupDir $backupDir -Targets $targets
        } else {
            $savedFiles = @{}
            if ($oldState.savedFiles) { foreach ($p in $oldState.savedFiles.PSObject.Properties) { $savedFiles[$p.Name] = [string]$p.Value } }
            if ($oldState.removedMarkers) { $removedMarkers = @($oldState.removedMarkers) }
        }
        foreach ($m in $conflictMarkers) {
            $mp = Join-Path $espRoot $m
            if (-not (Test-Path -LiteralPath $mp -PathType Leaf)) { continue }
            if ($removedMarkers -notcontains $m) {
                # 首次出现即备份原文件，-Undo 时按备份恢复。
                [void](Backup-EspFile -EspRoot $espRoot -RelativePath $m -BackupDir $backupDir)
                $removedMarkers += $m
            }
            Remove-Item -LiteralPath $mp -Force
        }

        # 写入文件
        $loaderDest = Join-Path $espRoot ($loaderRel.TrimStart('\'))
        $loaderDir = Split-Path -Path $loaderDest -Parent
        if (-not (Test-Path -LiteralPath $loaderDir)) { New-Item -ItemType Directory -Force -Path $loaderDir | Out-Null }
        [IO.File]::WriteAllBytes($loaderDest, $layout.LoaderBytes)
        foreach ($a in $layout.AssetNames) {
            Copy-Item -LiteralPath (Join-Path $srcDir $a) -Destination (Join-Path $espRoot $a) -Force
        }
        Write-Utf8NoBom -Path (Join-Path $espRoot 'tx.ini') -Text $txText

        # 逐项读回校验
        $fileHashes = @{}
        $bad = @()
        foreach ($rel in $targets) {
            $full = Join-Path $espRoot ($rel.TrimStart('\'))
            if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { $bad += "$rel (missing)"; continue }
            $h = Get-FileSha256 -Path $full
            $fileHashes[$rel] = $h
            if ($rel -ieq $loaderRel) {
                if (-not (Test-TxLoaderBytes -Bytes ([IO.File]::ReadAllBytes($full)))) { $bad += "$rel (not a tx build)" }
                if ($h -ne (Get-BytesSha256 -Bytes $layout.LoaderBytes)) { $bad += "$rel (hash mismatch)" }
            } elseif ($rel -ieq $txRel) {
                if ($h -ne (Get-BytesSha256 -Bytes ([Text.Encoding]::UTF8.GetBytes($txText)))) { $bad += "$rel (hash mismatch)" }
            } else {
                if ($h -ne (Get-FileSha256 -Path (Join-Path $srcDir (Split-Path $rel -Leaf)))) { $bad += "$rel (hash mismatch)" }
            }
        }
        if ($bad.Count -gt 0) { throw ("ESP readback failed: {0}" -f ($bad -join '; ')) }
        Say ("[esp] wrote {0} files, all readback SHA-256 match" -f $targets.Count)

        # Boot#### 条目
        $newOption = New-HdLoadOption -HdNode $wbm.LoadOption.HdNode -FilePath $loaderRel -Description $desc -Attributes 1
        Set-FirmwareVarRaw -Name $bootVar -Data $newOption -Attribute 7
        $readback = Get-FirmwareVar -Name $bootVar
        if ($null -eq $readback -or (ConvertTo-HexString $readback.Data) -ne (ConvertTo-HexString $newOption)) {
            throw "NVRAM readback mismatch for $bootVar"
        }
        $parsed = ConvertFrom-LoadOption -Data $readback.Data
        if ($parsed.FilePath -ine $loaderRel) { throw "NVRAM readback $bootVar file path mismatch: $($parsed.FilePath)" }
        if (-not (Test-HdNodeMatchesGuid -HdNode $parsed.HdNode -GuidD $espGuid)) { throw "NVRAM readback $bootVar HD node GUID mismatch" }
        Say ("[nvram] {0} written and readback verified: '{1}' -> {2} (attr=0x{3:X})" -f $bootVar, $parsed.Description, $parsed.FilePath, $readback.Attribute)

        if ($OneShot) {
            $bnBytes = [BitConverter]::GetBytes([uint16]$bootIndex)
            Set-FirmwareVarRaw -Name 'BootNext' -Data $bnBytes -Attribute 7
            $bn = Get-FirmwareVar -Name 'BootNext'
            if ($null -eq $bn -or (ConvertTo-HexString $bn.Data) -ne (ConvertTo-HexString $bnBytes)) { throw 'BootNext readback mismatch' }
            Say ("[oneshot] BootNext={0:X4} set (BootOrder unchanged); reboot to try once, then rerun without -OneShot to make it permanent" -f $bootIndex)
        } else {
            $newOrder = Join-BootOrder -Order $origOrder -Index $bootIndex
            Set-FirmwareVarRaw -Name 'BootOrder' -Data $newOrder -Attribute 7
            $orderReadback = Get-FirmwareVar -Name 'BootOrder'
            if ($null -eq $orderReadback -or (ConvertTo-HexString $orderReadback.Data) -ne (ConvertTo-HexString $newOrder)) {
                throw 'BootOrder readback mismatch'
            }
            $ids = @(Get-BootOrderIndexes -Order $orderReadback.Data)
            if ($ids.Count -eq 0 -or $ids[0] -ne $bootIndex) { throw 'BootOrder readback does not start with the new entry' }
            Say ("[nvram] BootOrder written and readback verified: {0} ({1} entries)" -f (Format-BootOrder -Order $orderReadback.Data), $ids.Count)
            $bn = Get-BootNextIndex
            if ($null -ne $bn -and [int]$bn -eq $bootIndex) {
                Remove-FirmwareVar -Name 'BootNext'
                if ($null -ne (Get-BootNextIndex)) { throw 'BootNext cleanup readback failed' }
                Say '[nvram] cleared BootNext that pointed at this entry'
            }
        }

        # 写状态
        $state = [ordered]@{
            schema       = 1
            tool         = 'tools/windows/install-internal-esp-autostart.ps1'
            installedAt  = (Get-Date).ToString('o')
            sourceDir    = $srcDir
            espGuid      = $espGuid
            bootIndex    = $bootIndex
            bootVariable = $bootVar
            description  = $desc
            chainTarget  = $chain
            countdown    = $Countdown
            bootOrderBefore = (ConvertTo-HexString $origOrder)
            savedFiles   = $savedFiles
            removedMarkers = @($removedMarkers)
            files        = $fileHashes
        }
        Write-Utf8NoBom -Path (Join-Path $stateDirPath 'state.json') -Text ($state | ConvertTo-Json -Depth 6)
        Say ("[state] saved {0}" -f (Join-Path $stateDirPath 'state.json'))
        Say ("[done] reboot to arm the loader; keep a USB recovery stick and the F12 boot menu path available")
    } finally {
        if ($mounted) {
            if (-not (Dismount-Esp)) { $script:UnmountFailed = $true; Write-Warning 'ESP dismount did not complete; run mountvol <letter>: /D' }
        }
    }
}

# --- 体检 ---

function Invoke-Check {
    $stateDirPath = Resolve-StateDir -Value $StateDir
    $state = Read-StateFile -StateDirPath $stateDirPath
    if ($null -eq $state) { Say "[check] not installed (no state file under $stateDirPath)"; return 2 }
    $errors = New-Object System.Collections.Generic.List[string]
    if (-not (Test-IsAdmin)) {
        Say '[check] needs an elevated PowerShell to mount the ESP for hash verification'
        $errors.Add('not elevated')
    } else {
        [void][NvuuFw]::EnableSystemEnvironmentPrivilege()
        $mounted = $null
        try {
            $mounted = Mount-Esp
            $espRoot = $mounted.Root
            if ($mounted.PartitionGuid -ne [string]$state.espGuid) { $errors.Add("ESP GUID changed: state=$($state.espGuid) now=$($mounted.PartitionGuid)") }
            foreach ($p in $state.files.PSObject.Properties) {
                $rel = $p.Name.TrimStart('\')
                $full = Join-Path $espRoot $rel
                if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { $errors.Add("missing file: $rel"); continue }
                $h = Get-FileSha256 -Path $full
                if ($h -ne [string]$p.Value) { $errors.Add("hash mismatch: $rel") }
            }
            $loaderBytes = Read-AllBytesOrNull -Path (Join-Path $espRoot 'EFI\NVUNLOCK\BOOTX64.EFI')
            if ($null -eq $loaderBytes -or -not (Test-TxLoaderBytes -Bytes $loaderBytes)) { $errors.Add('ESP loader is not a tx build') }
            $txOnEsp = Read-AllBytesOrNull -Path (Join-Path $espRoot 'tx.ini')
            if ($null -ne $txOnEsp) {
                $txt = [Text.Encoding]::UTF8.GetString($txOnEsp)
                $armed = Get-TxIniValue -Text $txt -Key 'i_know_what_i_am_doing'
                $ct = Get-TxIniValue -Text $txt -Key 'chain_target'
                $cd = Get-TxIniValue -Text $txt -Key 'chain_target_disk'
                if ($null -eq $armed) { $errors.Add('tx.ini has no i_know_what_i_am_doing (unarmed)') }
                if ($ct -ine [string]$state.chainTarget) { $errors.Add("tx.ini chain_target=$ct != state $($state.chainTarget)") }
                if ($cd -ine [string]$state.espGuid) { $errors.Add("tx.ini chain_target_disk=$cd != ESP GUID") }
            }
            foreach ($m in @($state.removedMarkers)) {
                if (Test-Path -LiteralPath (Join-Path $espRoot $m)) { $errors.Add("conflicting marker present on ESP: $m") }
            }
        } catch {
            $errors.Add("ESP verification failed: $($_.Exception.Message)")
        } finally {
            if ($mounted) { if (-not (Dismount-Esp)) { $errors.Add('ESP dismount failed') } }
        }
    }
    $bootVar = [string]$state.bootVariable
    $idx = [int]$state.bootIndex
    $opt = Get-FirmwareVar -Name $bootVar
    if ($null -eq $opt) {
        $errors.Add("missing NVRAM entry $bootVar")
    } else {
        try {
            $lo = ConvertFrom-LoadOption -Data $opt.Data
            if ($lo.FilePath -ine '\EFI\NVUNLOCK\BOOTX64.EFI') { $errors.Add("$bootVar file path is $($lo.FilePath)") }
            if (-not (Test-HdNodeMatchesGuid -HdNode $lo.HdNode -GuidD ([string]$state.espGuid))) { $errors.Add("$bootVar HD node GUID does not match ESP") }
            if ($lo.Description -ne [string]$state.description) { $errors.Add("$bootVar description is '$($lo.Description)' != '$($state.description)'") }
        } catch { $errors.Add("$bootVar parse failed: $($_.Exception.Message)") }
    }
    $order = Get-FirmwareVar -Name 'BootOrder'
    if ($null -eq $order) {
        $errors.Add('BootOrder missing')
    } else {
        $ids = @(Get-BootOrderIndexes -Order $order.Data)
        if ($ids.Count -eq 0 -or $ids[0] -ne $idx) {
            $errors.Add("BootOrder does not start with $('{0:X4}' -f $idx): $(Format-BootOrder -Order $order.Data)")
        }
    }
    $bn = Get-BootNextIndex
    if ($null -ne $bn) { $errors.Add("BootNext={0:X4} is set (one-shot pending or stale)" -f $bn) }
    if ($errors.Count -eq 0) {
        Say ("[check] OK: {0} '{1}' first in BootOrder, {2} files hash-match, tx.ini armed" -f $bootVar, $state.description, @($state.files.PSObject.Properties).Count)
        return 0
    }
    foreach ($e in $errors) { Say "[check] FAIL: $e" }
    return 1
}

# --- 回滚 ---

function Invoke-Undo {
    Assert-InstallPreconditions
    $stateDirPath = Resolve-StateDir -Value $StateDir
    $state = Read-StateFile -StateDirPath $stateDirPath
    if ($null -eq $state) { Say "[undo] nothing to undo: no state file under $stateDirPath"; return 0 }
    $errors = New-Object System.Collections.Generic.List[string]
    $backupDir = Get-BackupDir -StateDirPath $stateDirPath
    $idx = [int]$state.bootIndex
    $bootVar = [string]$state.bootVariable
    $mounted = $null
    try {
        $mounted = Mount-Esp
        $espRoot = $mounted.Root
        # 1. 删除装入的文件，恢复安装前备份
        $saved = @{}
        if ($state.savedFiles) { foreach ($p in $state.savedFiles.PSObject.Properties) { $saved[$p.Name] = [string]$p.Value } }
        $fileRels = @($state.files.PSObject.Properties | ForEach-Object { $_.Name })
        foreach ($rel in $fileRels) {
            $full = Join-Path $espRoot ($rel.TrimStart('\'))
            if (Test-Path -LiteralPath $full -PathType Leaf) { Remove-Item -LiteralPath $full -Force }
            if ($saved.ContainsKey($rel)) {
                if (Restore-EspFile -EspRoot $espRoot -RelativePath $rel -BackupDir $backupDir) {
                    Say "[undo] restored pre-existing $rel"
                } else { $errors.Add("backup missing for $rel") }
            }
            if ($saved.ContainsKey($rel)) {
                if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { $errors.Add("restore failed: $rel") }
            } elseif (Test-Path -LiteralPath $full -PathType Leaf) { $errors.Add("delete failed: $rel") }
        }
        # 清空 EFI\NVUNLOCK 目录（只删空目录，不碰 EFI\Microsoft）
        $nvDir = Join-Path $espRoot 'EFI\NVUNLOCK'
        if (Test-Path -LiteralPath $nvDir) {
            try {
                $left = @(Get-ChildItem -LiteralPath $nvDir -Force -ErrorAction Stop)
                if ($left.Count -eq 0) { Remove-Item -LiteralPath $nvDir -Force -ErrorAction Stop }
            } catch { $errors.Add("could not remove $nvDir : $($_.Exception.Message)") }
        }
        # 恢复被移除的 marker
        foreach ($m in @($state.removedMarkers)) {
            if (Restore-EspFile -EspRoot $espRoot -RelativePath $m -BackupDir $backupDir) { Say "[undo] restored marker $m" }
        }
        # 2. 清 BootNext（若指向本项）
        $bn = Get-BootNextIndex
        if ($null -ne $bn -and [int]$bn -eq $idx) {
            Remove-FirmwareVar -Name 'BootNext'
            if ($null -ne (Get-BootNextIndex)) { $errors.Add('BootNext delete readback failed') }
        }
        # 3. BootOrder 去掉本项，读回不含本项
        $order = Get-FirmwareVar -Name 'BootOrder'
        if ($null -ne $order) {
            $newOrder = [byte[]](Remove-BootOrderIndex -Order $order.Data -Index $idx)
            if ((ConvertTo-HexString $newOrder) -ne (ConvertTo-HexString $order.Data)) {
                Set-FirmwareVarRaw -Name 'BootOrder' -Data $newOrder -Attribute 7
                $rb = Get-FirmwareVar -Name 'BootOrder'
                if ($null -eq $rb -or (ConvertTo-HexString $rb.Data) -ne (ConvertTo-HexString $newOrder)) { $errors.Add('BootOrder readback mismatch after removal') }
                elseif ((@(Get-BootOrderIndexes -Order $rb.Data) -contains $idx)) { $errors.Add('BootOrder readback still contains the entry') }
                else { Say ("[undo] BootOrder now: {0}" -f (Format-BootOrder -Order $rb.Data)) }
            }
        } else { $errors.Add('BootOrder missing') }
        # 4. 删除 Boot####，读回不存在
        if ($null -ne (Get-FirmwareVar -Name $bootVar)) {
            Remove-FirmwareVar -Name $bootVar
            if ($null -ne (Get-FirmwareVar -Name $bootVar)) { $errors.Add("$bootVar still present after delete") }
            else { Say "[undo] removed NVRAM entry $bootVar" }
        }
    } catch {
        $errors.Add($_.Exception.Message)
    } finally {
        if ($mounted) { if (-not (Dismount-Esp)) { $errors.Add('ESP dismount failed') } }
    }
    if ($errors.Count -gt 0) {
        foreach ($e in $errors) { Say "[undo] FAIL: $e" }
        Say '[undo] state file kept so you can fix and rerun -Undo'
        return 1
    }
    Remove-Item -LiteralPath (Join-Path $stateDirPath 'state.json') -Force
    Say '[undo] done: ESP files removed/restored, NVRAM entry removed, BootOrder verified; Windows boot files untouched'
    return 0
}

# ================================ main ================================

try {
    if ($Check -and $Undo) { throw 'use either -Check or -Undo, not both' }
    if ($Check) { $script:ExitCode = Invoke-Check }
    elseif ($Undo) { $script:ExitCode = Invoke-Undo }
    else { Invoke-Install; $script:ExitCode = 0 }
} catch {
    Say ("[error] {0}" -f $_.Exception.Message)
    $script:ExitCode = 1
}
if ($script:UnmountFailed -and $script:ExitCode -eq 0) { $script:ExitCode = 1 }
exit $script:ExitCode
