# Harness for tools/windows/install-internal-esp-autostart.ps1 pure helpers.
# Splices the pure-function block out of the installer (no filesystem, NVRAM
# or elevation needed) and checks tx.ini generation, marker-conflict mapping,
# Boot#### load-option parsing/building, BootOrder edits and asset filtering.
# Usage: powershell -File test-internal-autostart.ps1
$ErrorActionPreference = 'Stop'

$repo = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$srcPath = Join-Path $repo 'tools\windows\install-internal-esp-autostart.ps1'
if (-not (Test-Path -LiteralPath $srcPath)) { throw "installer not found: $srcPath" }
$src = Get-Content -LiteralPath $srcPath -Raw
$begin = $src.IndexOf('# ======================= pure helpers (spliced by tests)')
$end = $src.IndexOf('# ===================== end pure helpers =====================')
if ($begin -lt 0 -or $end -lt 0 -or $end -le $begin) { throw 'pure-helper splice markers not found' }
Invoke-Expression $src.Substring($begin, $end - $begin)

function Assert-True([bool]$Cond, [string]$Name) {
    if (-not $Cond) { Write-Host "FAIL: $Name"; exit 1 }
    Write-Host "ok: $Name"
}

# 1. GUID normalization / validation
Assert-True ((ConvertTo-GuidD '{17E46789-E168-49A4-8445-537A48222B20}') -eq '17e46789-e168-49a4-8445-537a48222b20') 'guid normalize'
$threw = $false; try { [void](ConvertTo-GuidD 'not-a-guid') } catch { $threw = $true }
Assert-True $threw 'guid rejects garbage'

# 2. asset filter excludes raw GSP ELFs and unrelated files
$picked = @(Select-AssetNames -Names @('booter_load_tu11x.bin', 'gsp_boot_tu11x.bin', 'gsp_boot_desc_tu11x.bin',
    'fwimage_tu11x.bin', 'fwsignature_tu11x.bin', 'v67-tu11x-four-plm.bin', 'sec2_bl_tu11x.bin', 'gsp_tu10x.bin',
    'gsp_ga10x.bin', 'tx.ini', 'nvuu-stick.json', 'gsp-gate.txt', 'scrubber_ad10x.bin'))
Assert-True (($picked -join ',') -eq 'booter_load_tu11x.bin,fwimage_tu11x.bin,fwsignature_tu11x.bin,gsp_boot_desc_tu11x.bin,gsp_boot_tu11x.bin,scrubber_ad10x.bin,sec2_bl_tu11x.bin,v67-tu11x-four-plm.bin') 'asset filter'

# 3. tx build banner detection
$fakeTx = [Text.Encoding]::ASCII.GetBytes('... TX BUILD: CONTAINS GPU-WRITE PATHS ...')
$fakeNonTx = [Text.Encoding]::ASCII.GetBytes('... READONLY BUILD ...')
Assert-True (Test-TxLoaderBytes -Bytes $fakeTx) 'tx banner accepted'
Assert-True (-not (Test-TxLoaderBytes -Bytes $fakeNonTx)) 'non-tx banner rejected'
Assert-True (-not (Test-TxLoaderBytes -Bytes ([byte[]]@()))) 'empty loader rejected'

# 4. marker mapping matches txini/src/lib.rs markers_for
$m = @(Get-TxMarkerNames -Key 'i_know_what_i_am_doing')
Assert-True ($m.Count -eq 1 -and $m[0] -eq 'i_know_what_i_am_doing.txt') 'marker map i_know_what_i_am_doing'
$m = @(Get-TxMarkerNames -Key 'chain_target')
Assert-True ($m[0] -eq 'chain-target.txt') 'marker map chain_target'
$m = @(Get-TxMarkerNames -Key 'output')
Assert-True ($m -contains 'tx-quiet.txt' -and $m -contains 'tx-ultrafast.txt') 'marker map output'
$m = @(Get-TxMarkerNames -Key 'tpc_unlock')
Assert-True ($m[0] -eq 'tx-tpc-unlock.txt') 'marker map tpc_unlock'
$m = @(Get-TxMarkerNames -Key 'select_bdf')
Assert-True ($m[0] -eq 'tx-select-bdf.txt') 'marker map select_bdf'

# 5. tx.ini generation: managed keys replaced, source keys kept, overrides win
$sourceIni = @(
    '# \tx.ini - consolidated stick config (docs/tx-ini.md; marker files stay valid for arms not set here)'
    'chain_target = \EFI\Microsoft\Boot\bootmgfw.efi'
    '# ASUS ROG Zephyrus G14 GA401IHR: target the RTX 1650 Mobile (TU117M, 10de:1f9d)'
    'select_bdf = 0000:01:00.0'
    '# Recover healthy harvested-off TPC (14 -> 16 SM / 896 -> 1024 CUDA); never unlocks [DEF] blocks'
    'tpc_unlock = all-off'
) -join "`r`n"
$out = New-TxIniText -SourceText $sourceIni -Countdown 5 -ChainTarget '\EFI\Microsoft\Boot\bootmgfw.efi' -ChainTargetDisk '17e46789-e168-49a4-8445-537a48222b20' -Overrides @{ select_bdf = '0000:01:00.0'; tpc_unlock = 'all-off' }
Assert-True ((Get-TxIniValue -Text $out -Key 'i_know_what_i_am_doing') -eq '5') 'ini countdown armed'
Assert-True ((Get-TxIniValue -Text $out -Key 'chain_target_disk') -eq '17e46789-e168-49a4-8445-537a48222b20') 'ini chain_target_disk'
Assert-True ((Get-TxIniValue -Text $out -Key 'select_bdf') -eq '0000:01:00.0') 'ini select_bdf preserved'
Assert-True ((Get-TxIniValue -Text $out -Key 'tpc_unlock') -eq 'all-off') 'ini tpc_unlock preserved'
$keyLines = @(($out -split "`r`n") | Where-Object { $_ -match '^\s*(select_bdf|tpc_unlock|chain_target|chain_target_disk|i_know_what_i_am_doing)\s*=' })
Assert-True ($keyLines.Count -eq 5) 'ini emits each managed key once'
Assert-True (-not ($out -match 'consolidated stick config')) 'old ini header dropped'
Assert-True ($out.EndsWith("`r`n")) 'ini CRLF terminated'
$out0 = New-TxIniText -SourceText '' -Countdown 0 -ChainTarget '\EFI\Microsoft\Boot\bootmgfw.efi' -ChainTargetDisk '17e46789-e168-49a4-8445-537a48222b20' -Overrides @{}
Assert-True ((Get-TxIniValue -Text $out0 -Key 'i_know_what_i_am_doing') -eq '0') 'ini countdown 0'
$threw = $false; try { [void](New-TxIniText -SourceText '' -Countdown 5 -ChainTarget 'EFI/no-leading-slash' -ChainTargetDisk '17e46789-e168-49a4-8445-537a48222b20' -Overrides @{}) } catch { $threw = $true }
Assert-True $threw 'ini rejects non-volume-relative chain target'
$threw = $false; try { [void](New-TxIniText -SourceText '' -Countdown 5 -ChainTarget '\EFI\Microsoft\Boot\bootmgfw.efi' -ChainTargetDisk '17e46789-e168-49a4-8445-537a48222b20' -Overrides @{ select_bdf = "a`nb" }) } catch { $threw = $true }
Assert-True $threw 'ini rejects newline in override'
$threw = $false; try { [void](New-TxIniText -SourceText '' -Countdown 31 -ChainTarget '\EFI\Microsoft\Boot\bootmgfw.efi' -ChainTargetDisk '17e46789-e168-49a4-8445-537a48222b20' -Overrides @{}) } catch { $threw = $true }
Assert-True $threw 'ini rejects countdown > 30'

# 6. HD load option round trip
$guid = '17e46789-e168-49a4-8445-537a48222b20'
$hd = New-Object byte[] 42
$hd[0] = 4; $hd[1] = 1
[BitConverter]::GetBytes([uint16]42).CopyTo($hd, 2)
[BitConverter]::GetBytes([uint32]1).CopyTo($hd, 4)      # partition number
[BitConverter]::GetBytes([uint64]0x800).CopyTo($hd, 8)   # partition start LBA
[BitConverter]::GetBytes([uint64]0x640).CopyTo($hd, 16)  # partition size LBA
([Guid]::Parse($guid)).ToByteArray().CopyTo($hd, 24)
Assert-True (Test-HdNodeMatchesGuid -HdNode $hd -GuidD $guid) 'hd node guid match'
Assert-True (-not (Test-HdNodeMatchesGuid -HdNode $hd -GuidD '50388cb8-c82f-4512-8fc4-08893badfcfa')) 'hd node guid mismatch'
$lo = New-HdLoadOption -HdNode $hd -FilePath '\EFI\NVUNLOCK\BOOTX64.EFI' -Description 'NV Unlock tu11x (autostart)' -Attributes 1
$p = ConvertFrom-LoadOption -Data $lo
Assert-True ($p.Attributes -eq 1) 'load option attributes'
Assert-True ($p.Description -eq 'NV Unlock tu11x (autostart)') 'load option description'
Assert-True ($p.FilePath -eq '\EFI\NVUNLOCK\BOOTX64.EFI') 'load option file path'
Assert-True (Test-HdNodeMatchesGuid -HdNode $p.HdNode -GuidD $guid) 'load option hd node preserved'
Assert-True ($lo.Length -eq (4 + 2 + ([Text.Encoding]::Unicode.GetByteCount('NV Unlock tu11x (autostart)' + [char]0)) + 42 + 4 + ([Text.Encoding]::Unicode.GetByteCount('\EFI\NVUNLOCK\BOOTX64.EFI' + [char]0)) + 4)) 'load option total length'
$threw = $false; try { [void](New-HdLoadOption -HdNode $hd -FilePath '\EFI\NVUNLOCK\BOOTX64.EFI' -Description "bad`ndesc") } catch { $threw = $true }
Assert-True $threw 'load option rejects newline in description'

# 7. BootOrder edits
$order = [byte[]](0x00, 0x00, 0x08, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04, 0x00, 0x01, 0x00, 0x07, 0x00, 0x05, 0x00)
Assert-True ((Format-BootOrder -Order $order) -eq '0000,0008,0002,0003,0004,0001,0007,0005') 'bootorder format'
$joined = Join-BootOrder -Order $order -Index 9
Assert-True ((Format-BootOrder -Order $joined) -eq '0009,0000,0008,0002,0003,0004,0001,0007,0005') 'bootorder prepend 0009'
$joined2 = Join-BootOrder -Order $joined -Index 9
Assert-True ((ConvertTo-HexString $joined2) -eq (ConvertTo-HexString $joined)) 'bootorder prepend idempotent'
$removed = Remove-BootOrderIndex -Order $joined -Index 9
Assert-True ((ConvertTo-HexString $removed) -eq (ConvertTo-HexString $order)) 'bootorder remove restores original'
Assert-True ((Format-BootOrder -Order (Remove-BootOrderIndex -Order $order -Index 0x77)) -eq '0000,0008,0002,0003,0004,0001,0007,0005') 'bootorder remove absent no-op'

Write-Host 'ALL INTERNAL-AUTOSTART HELPER TESTS PASSED'
