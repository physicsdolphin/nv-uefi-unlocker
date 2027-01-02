# Integration harness for install-internal-esp-autostart.ps1.
# Loads the installer's function/Add-Type prefix (everything before main) and
# replaces only the ESP-mount and NVRAM-variable layer with an in-memory fake,
# then drives Invoke-Install / Invoke-Check / Invoke-Undo against a temporary
# ESP directory and fake BootOrder: install, rerun, one-shot promotion,
# evidence-level assertions, and undo with pre-existing file/marker restore.
# Usage: powershell -File test-internal-autostart-e2e.ps1
$ErrorActionPreference = 'Stop'

$repo = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$srcPath = Join-Path $repo 'tools\windows\install-internal-esp-autostart.ps1'
if (-not (Test-Path -LiteralPath $srcPath)) { throw "installer not found: $srcPath" }
$full = Get-Content -LiteralPath $srcPath -Raw
$mainIdx = $full.IndexOf('# ================================ main ================================')
if ($mainIdx -lt 0) { throw 'main marker not found' }
Invoke-Expression $full.Substring(0, $mainIdx)

function Assert-True([bool]$Cond, [string]$Name) {
    if (-not $Cond) { Write-Host "FAIL: $Name"; exit 1 }
    Write-Host "ok: $Name"
}

# ---- fake NVRAM + ESP mount layer (replaces the Win32/admin parts) ----
$script:TestGuid = '17e46789-e168-49a4-8445-537a48222b20'
$script:FwVars = @{}
function Mount-Esp {
    return [pscustomobject]@{ Letter = 'S'; Root = "$script:EspRoot\"; PartitionGuid = $script:TestGuid }
}
function Dismount-Esp { return $true }
function Test-IsAdmin { return $true }
function Assert-InstallPreconditions { param([switch]$ForInstall) }
function Get-FirmwareVar {
    param([string]$Name)
    if (-not $script:FwVars.ContainsKey($Name)) { return $null }
    return [pscustomobject]@{ Name = $Name; Data = [byte[]]$script:FwVars[$Name].Clone(); Attribute = [uint32]7 }
}
function Set-FirmwareVarRaw {
    param([string]$Name, [byte[]]$Data, [uint32]$Attribute = 7)
    $script:FwVars[$Name] = [byte[]]$Data.Clone()
}
function Remove-FirmwareVar {
    param([string]$Name)
    [void]$script:FwVars.Remove($Name)
}

function New-HdTestNode([string]$GuidD) {
    $hd = New-Object byte[] 42
    $hd[0] = 4; $hd[1] = 1
    [BitConverter]::GetBytes([uint16]42).CopyTo($hd, 2)
    [BitConverter]::GetBytes([uint32]1).CopyTo($hd, 4)
    [BitConverter]::GetBytes([uint64]0x800).CopyTo($hd, 8)
    [BitConverter]::GetBytes([uint64]0x640).CopyTo($hd, 16)
    ([Guid]::Parse($GuidD)).ToByteArray().CopyTo($hd, 24)
    return ,$hd
}

# ---- fixtures ----
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("nvuu-autostart-e2e-" + [Guid]::NewGuid().ToString('N').Substring(0, 8))
$srcDir = Join-Path $tmp 'src'
$script:EspRoot = Join-Path $tmp 'esp'
$stateDir = Join-Path $tmp 'state'
New-Item -ItemType Directory -Force -Path $srcDir, "$srcDir\EFI\BOOT", "$script:EspRoot\EFI\Microsoft\Boot" | Out-Null

$loaderText = "MZ fake PE`nTX BUILD: CONTAINS GPU-WRITE PATHS`n"
[IO.File]::WriteAllBytes("$srcDir\EFI\BOOT\BOOTX64.EFI", [Text.Encoding]::ASCII.GetBytes($loaderText))
foreach ($a in @('booter_load_tu11x.bin', 'fwimage_tu11x.bin', 'fwsignature_tu11x.bin', 'gsp_boot_tu11x.bin', 'gsp_boot_desc_tu11x.bin', 'gsp_tu10x.bin')) {
    [IO.File]::WriteAllBytes("$srcDir\$a", [Text.Encoding]::ASCII.GetBytes("data:$a"))
}
$sourceIni = @(
    '# \tx.ini - consolidated stick config (docs/tx-ini.md; marker files stay valid for arms not set here)'
    'chain_target = \EFI\Microsoft\Boot\bootmgfw.efi'
    'select_bdf = 0000:01:00.0'
    'tpc_unlock = all-off'
) -join "`r`n"
[IO.File]::WriteAllText("$srcDir\tx.ini", $sourceIni, [Text.Encoding]::UTF8)
[IO.File]::WriteAllText("$srcDir\nvuu-stick.json", '{"families":"tu11x"}', [Text.Encoding]::UTF8)

$winBootBytes = [Text.Encoding]::ASCII.GetBytes('WINDOWS-BOOT-FILES-DO-NOT-TOUCH')
[IO.File]::WriteAllBytes("$script:EspRoot\EFI\Microsoft\Boot\bootmgfw.efi", $winBootBytes)
[IO.File]::WriteAllText("$script:EspRoot\chain-target.txt", '\EFI\VENDOR\old.efi', [Text.Encoding]::ASCII)
[IO.File]::WriteAllText("$script:EspRoot\foreign-user.txt", 'keep me', [Text.Encoding]::ASCII)
$bootMgfwHash = Get-FileSha256 -Path "$script:EspRoot\EFI\Microsoft\Boot\bootmgfw.efi"

function Reset-FakeNvram {
    $script:FwVars = @{}
    $hd = New-HdTestNode $script:TestGuid
    $wbm = New-HdLoadOption -HdNode $hd -FilePath '\EFI\Microsoft\Boot\bootmgfw.efi' -Description 'Windows Boot Manager' -Attributes 1
    $script:FwVars['Boot0000'] = $wbm
    $script:FwVars['BootOrder'] = [byte[]](0x00, 0x00)
}

$SourceDir = $srcDir
$StateDir = $stateDir
$Countdown = 5
$ChainTarget = ''
$SelectBdf = ''
$TpcUnlock = ''
$Description = ''
$OneShot = $false

# ---- scenario 1: first install, rerun, check, undo ----
Reset-FakeNvram
Invoke-Install
Assert-True (Test-Path -LiteralPath "$script:EspRoot\EFI\NVUNLOCK\BOOTX64.EFI") 'loader installed at EFI\NVUNLOCK\BOOTX64.EFI'
Assert-True (-not (Test-Path -LiteralPath "$script:EspRoot\gsp_tu10x.bin")) 'raw GSP ELF not copied to ESP'
foreach ($a in @('booter_load_tu11x.bin', 'fwimage_tu11x.bin', 'fwsignature_tu11x.bin', 'gsp_boot_tu11x.bin', 'gsp_boot_desc_tu11x.bin')) {
    Assert-True (Test-Path -LiteralPath "$script:EspRoot\$a") "asset copied: $a"
}
Assert-True (-not (Test-Path -LiteralPath "$script:EspRoot\chain-target.txt")) 'conflicting legacy marker removed'
Assert-True (Test-Path -LiteralPath "$stateDir\backup\chain-target.txt") 'legacy marker backed up'
$txText = [IO.File]::ReadAllText("$script:EspRoot\tx.ini")
Assert-True ((Get-TxIniValue -Text $txText -Key 'i_know_what_i_am_doing') -eq '5') 'tx.ini armed countdown 5'
Assert-True ((Get-TxIniValue -Text $txText -Key 'chain_target_disk') -eq $script:TestGuid) 'tx.ini pins ESP GUID'
Assert-True ((Get-TxIniValue -Text $txText -Key 'chain_target') -eq '\EFI\Microsoft\Boot\bootmgfw.efi') 'tx.ini chain_target'
Assert-True ((Get-TxIniValue -Text $txText -Key 'select_bdf') -eq '0000:01:00.0') 'tx.ini select_bdf kept'
Assert-True ((Get-TxIniValue -Text $txText -Key 'tpc_unlock') -eq 'all-off') 'tx.ini tpc_unlock kept'
Assert-True ($script:FwVars.ContainsKey('Boot0001')) 'Boot0001 created'
$bo = ConvertFrom-LoadOption -Data $script:FwVars['Boot0001']
Assert-True ($bo.FilePath -eq '\EFI\NVUNLOCK\BOOTX64.EFI') 'Boot0001 points at loader'
Assert-True ($bo.Description -eq 'NV Unlock tu11x (autostart)') 'Boot0001 description from families'
Assert-True ((Test-HdNodeMatchesGuid -HdNode $bo.HdNode -GuidD $script:TestGuid)) 'Boot0001 HD node targets ESP'
Assert-True ((Format-BootOrder -Order $script:FwVars['BootOrder']) -eq '0001,0000') 'BootOrder = 0001,0000'
Assert-True (-not $script:FwVars.ContainsKey('BootNext')) 'no BootNext after permanent install'
Assert-True (Test-Path -LiteralPath "$stateDir\state.json") 'state.json written'
$state = Read-StateFile -StateDirPath $stateDir
Assert-True ($state.bootIndex -eq 1 -and @($state.savedFiles.PSObject.Properties).Count -eq 0) 'state records index and no pre-existing targets'
Assert-True ((Get-FileSha256 -Path "$script:EspRoot\EFI\Microsoft\Boot\bootmgfw.efi") -eq $bootMgfwHash) 'Windows bootmgfw untouched'

Assert-True ((Invoke-Check) -eq 0) 'Check passes after install'

# rerun: idempotent, reuses Boot0001, keeps original backup state
$stateBefore = [IO.File]::ReadAllText("$stateDir\state.json")
Invoke-Install
Assert-True ((Format-BootOrder -Order $script:FwVars['BootOrder']) -eq '0001,0000') 'rerun keeps BootOrder'
Assert-True ($script:FwVars.ContainsKey('Boot0001') -and -not $script:FwVars.ContainsKey('Boot0002')) 'rerun reuses Boot0001'
$state2 = Read-StateFile -StateDirPath $stateDir
Assert-True ($state2.bootIndex -eq 1 -and @($state2.savedFiles.PSObject.Properties).Count -eq 0) 'rerun does not snapshot its own files'
Assert-True ((Invoke-Check) -eq 0) 'Check passes after rerun'

# undo: removes files, restores marker, removes NVRAM entry and BootOrder element
Assert-True ((Invoke-Undo) -eq 0) 'Undo returns 0'
Assert-True (-not (Test-Path -LiteralPath "$script:EspRoot\EFI\NVUNLOCK\BOOTX64.EFI")) 'loader removed'
Assert-True (-not (Test-Path -LiteralPath "$script:EspRoot\EFI\NVUNLOCK")) 'empty NVUNLOCK dir removed'
Assert-True (-not (Test-Path -LiteralPath "$script:EspRoot\tx.ini")) 'tx.ini removed'
Assert-True (-not (Test-Path -LiteralPath "$script:EspRoot\booter_load_tu11x.bin")) 'assets removed'
Assert-True (Test-Path -LiteralPath "$script:EspRoot\chain-target.txt") 'legacy marker restored'
Assert-True (([IO.File]::ReadAllText("$script:EspRoot\chain-target.txt")) -eq '\EFI\VENDOR\old.efi') 'restored marker bytes match'
Assert-True (-not $script:FwVars.ContainsKey('Boot0001')) 'Boot0001 deleted'
Assert-True ((Format-BootOrder -Order $script:FwVars['BootOrder']) -eq '0000') 'BootOrder back to 0000'
Assert-True (-not (Test-Path -LiteralPath "$stateDir\state.json")) 'state.json removed after undo'
Assert-True (Test-Path -LiteralPath "$script:EspRoot\foreign-user.txt") 'foreign file untouched'
Assert-True ((Get-FileSha256 -Path "$script:EspRoot\EFI\Microsoft\Boot\bootmgfw.efi") -eq $bootMgfwHash) 'Windows bootmgfw still untouched'

# ---- scenario 2: one-shot BootNext, then promote to permanent ----
Reset-FakeNvram
$OneShot = $true
Invoke-Install
Assert-True ($script:FwVars.ContainsKey('BootNext')) 'one-shot sets BootNext'
Assert-True ((ConvertTo-HexString $script:FwVars['BootNext']) -eq '0100') 'BootNext=0001'
Assert-True ((Format-BootOrder -Order $script:FwVars['BootOrder']) -eq '0000') 'one-shot leaves BootOrder unchanged'
Assert-True ((Invoke-Check) -eq 1) 'Check flags pending BootNext'
$OneShot = $false
Invoke-Install
Assert-True (-not $script:FwVars.ContainsKey('BootNext')) 'promotion clears BootNext'
Assert-True ((Format-BootOrder -Order $script:FwVars['BootOrder']) -eq '0001,0000') 'promotion makes entry first'
Assert-True ((Invoke-Check) -eq 0) 'Check passes after promotion'
Assert-True ((Invoke-Undo) -eq 0) 'Undo after promotion returns 0'
Assert-True (-not $script:FwVars.ContainsKey('Boot0001') -and (Format-BootOrder -Order $script:FwVars['BootOrder']) -eq '0000') 'promotion cleanup complete'

# ---- scenario 3: Check with no state ----
$StateDir = Join-Path $tmp 'no-state'
Assert-True ((Invoke-Check) -eq 2) 'Check returns 2 when not installed'

Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
Write-Host 'ALL INTERNAL-AUTOSTART E2E TESTS PASSED'
